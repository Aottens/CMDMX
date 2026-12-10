// cmdmx-media (ZON-13): the daemon's video helper. Protocol and ring layout: the doc comment at the
// top of subprojects/engine/cmdmx-daemon/src/media.rs.
//   cmdmx-media --probe <path>   one JSON line with the file's facts
//   cmdmx-media                  JSON lines on stdin (open / close); frames go into each stream's ring
import AVFoundation
import CoreVideo
import ImageIO
import UniformTypeIdentifiers
import Darwin
import Foundation

func warn(_ s: String) { FileHandle.standardError.write(Data((s + "\n").utf8)) }

// MARK: - Probe

final class Box<T>: @unchecked Sendable { var value: T?; init() {} }

struct Probe {
    var track: AVAssetTrack
    var asset: AVURLAsset
    var natural: CGSize   // as stored, what the reader delivers
    var width: Int, height: Int  // after preferredTransform
    var duration: Double, fps: Double
    var codec: String
}

func fourcc(_ v: UInt32) -> String {
    String(bytes: [24, 16, 8, 0].map { UInt8((v >> UInt32($0)) & 255) }, encoding: .ascii)?.lowercased() ?? "????"
}

func probe(path: String) -> Probe? {
    let box = Box<Probe>()
    let sem = DispatchSemaphore(value: 0)
    Task {
        defer { sem.signal() }
        let asset = AVURLAsset(url: URL(fileURLWithPath: path))
        guard let track = try? await asset.loadTracks(withMediaType: .video).first,
              let (size, tf, fps, fds) = try? await track.load(.naturalSize, .preferredTransform, .nominalFrameRate, .formatDescriptions),
              let dur = try? await asset.load(.duration) else { return }
        let r = size.applying(tf)
        var codec = "unknown"
        if let f = fds.first, CFGetTypeID(f as CFTypeRef) == CMFormatDescriptionGetTypeID() {
            let code = fourcc(CMFormatDescriptionGetMediaSubType(f as! CMFormatDescription))
            switch code {
            case "avc1", "avc3": codec = "h264"
            case "hvc1", "hev1": codec = "hevc"
            case "ap4h", "ap4x", "apch", "apcn", "apcs", "apco": codec = "prores"
            default: codec = code
            }
        }
        box.value = Probe(track: track, asset: asset, natural: size, width: Int(abs(r.width)), height: Int(abs(r.height)),
                          duration: dur.seconds.isFinite ? dur.seconds : 0, fps: Double(fps), codec: codec)
    }
    sem.wait()
    return box.value
}

/// ZON-15: base64 PNG of the first frame fitted into 64 x 64 (aspect kept); nil when it cannot be made.
func thumbnail(of asset: AVURLAsset) -> String? {
    let box = Box<String>()
    let sem = DispatchSemaphore(value: 0)
    Task {
        defer { sem.signal() }
        let g = AVAssetImageGenerator(asset: asset)
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 64, height: 64)
        guard let (image, _) = try? await g.image(at: .zero) else { return }
        let data = NSMutableData()
        guard let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else { return }
        CGImageDestinationAddImage(dest, image, nil)
        guard CGImageDestinationFinalize(dest) else { return }
        box.value = (data as Data).base64EncodedString()
    }
    sem.wait()
    return box.value
}

// MARK: - Decoder: forward reader + a small cache for backwards play

struct Frame { var pts: Double; var w: Int; var h: Int; var rgba: [UInt8] }

final class Decoder {
    let p: Probe
    let w: Int, h: Int
    var reader: AVAssetReader?
    var output: AVAssetReaderTrackOutput?
    var cache: [Frame] = []   // ascending pts, at most ~2 s
    var look: Frame?          // first sample past the last want
    var eof = false

    init(_ p: Probe, maxSide: Int) {
        self.p = p
        let s = Double(maxSide) / max(p.natural.width, p.natural.height, 1)
        w = max(2, Int(p.natural.width * s) & ~1)
        h = max(2, Int(p.natural.height * s) & ~1)
    }

    func restart(at t: Double) {
        reader?.cancelReading()
        reader = nil; output = nil; cache = []; look = nil; eof = false
        guard let r = try? AVAssetReader(asset: p.asset) else { eof = true; return }
        let o = AVAssetReaderTrackOutput(track: p.track, outputSettings: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: w, kCVPixelBufferHeightKey as String: h])
        o.alwaysCopiesSampleData = false
        guard r.canAdd(o) else { eof = true; return }
        r.add(o)
        r.timeRange = CMTimeRange(start: CMTime(seconds: t, preferredTimescale: 600), duration: .positiveInfinity)
        guard r.startReading() else { warn("cannot start reading: \(String(describing: r.error))"); eof = true; return }
        reader = r; output = o
    }

    /// Next decoded frame (BGRA to RGBA), nil at the end.
    func next() -> Frame? {
        guard let o = output, let sb = o.copyNextSampleBuffer() else { eof = true; return nil }
        guard let pb = CMSampleBufferGetImageBuffer(sb) else { return next() }
        CVPixelBufferLockBaseAddress(pb, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(pb, .readOnly) }
        let fw = CVPixelBufferGetWidth(pb), fh = CVPixelBufferGetHeight(pb), bpr = CVPixelBufferGetBytesPerRow(pb)
        guard let base = CVPixelBufferGetBaseAddress(pb), fw > 0, fh > 0 else { return next() }
        var out = [UInt8](repeating: 255, count: fw * fh * 4)
        out.withUnsafeMutableBufferPointer { d in
            for y in 0..<fh {
                let row = base.advanced(by: y * bpr).assumingMemoryBound(to: UInt8.self)
                for x in 0..<fw {
                    d[(y * fw + x) * 4] = row[x * 4 + 2]; d[(y * fw + x) * 4 + 1] = row[x * 4 + 1]
                    d[(y * fw + x) * 4 + 2] = row[x * 4]
                }
            }
        }
        return Frame(pts: sb.presentationTimeStamp.seconds, w: fw, h: fh, rgba: out)
    }

    /// The frame showing at `t` (the last one with pts <= t; the first one after a jump when none is).
    func frame(at t: Double) -> Frame? {
        if let f = cache.first, let l = cache.last, t >= f.pts, t <= l.pts {  // inside the cache: backwards play
            return cache.last { $0.pts <= t }
        }
        let behind = cache.first.map { t < $0.pts } ?? true
        let ahead = cache.last.map { t - $0.pts > 1.0 } ?? true
        if reader == nil || behind || ahead {
            if eof, let l = cache.last, t >= l.pts, !behind, !ahead { return l }
            restart(at: max(0, t - (behind && !cache.isEmpty ? 1.0 : 0)))
        }
        while true {
            if look == nil { look = next() }
            guard let n = look else { break }
            if n.pts > t && !cache.isEmpty { break }
            cache.append(n); look = nil
            if n.pts > t { break }  // first frame after a restart is later than t: show it anyway
        }
        while let f = cache.first, let l = cache.last, l.pts - f.pts > 2.0 { cache.removeFirst() }
        return cache.last { $0.pts <= t } ?? cache.first
    }
}

// MARK: - Streams

let magic: UInt32 = 0x47524D43

final class Stream {
    let id: Int
    let base: UnsafeMutableRawPointer
    let size: Int
    let done = DispatchSemaphore(value: 0)
    let lock = NSLock()
    var stopped = false
    var stop: Bool { get { lock.lock(); defer { lock.unlock() }; return stopped }
                     set { lock.lock(); stopped = newValue; lock.unlock() } }

    init?(id: Int, ring: String) {
        let fd = open(ring, O_RDWR)
        guard fd >= 0 else { warn("cannot open ring \(ring)"); return nil }
        defer { Darwin.close(fd) }
        var st = stat()
        guard fstat(fd, &st) == 0, st.st_size >= 64,
              let m = mmap(nil, Int(st.st_size), PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0), m != MAP_FAILED else { return nil }
        self.id = id; base = m; size = Int(st.st_size)
        let ok = base.load(as: UInt32.self) == magic && base.load(fromByteOffset: 4, as: UInt32.self) == 1
            && size >= 64 + Int(base.load(fromByteOffset: 8, as: UInt32.self)) * (32 + Int(base.load(fromByteOffset: 12, as: UInt32.self)))
        if !ok { warn("bad ring header \(ring)"); munmap(m, size); return nil }
    }

    var slots: Int { Int(base.load(fromByteOffset: 8, as: UInt32.self)) }
    var slotBytes: Int { Int(base.load(fromByteOffset: 12, as: UInt32.self)) }
    var want: Double { base.load(fromByteOffset: 16, as: Double.self) }
    func fail() { base.storeBytes(of: UInt32(1), toByteOffset: 24, as: UInt32.self) }

    func write(_ f: Frame, slot: Int, seq: UInt64) {
        let o = 64 + slot * (32 + slotBytes)
        guard f.rgba.count <= slotBytes else { return }
        base.storeBytes(of: UInt64(0), toByteOffset: o, as: UInt64.self)
        OSMemoryBarrier()
        base.storeBytes(of: UInt32(f.w), toByteOffset: o + 8, as: UInt32.self)
        base.storeBytes(of: UInt32(f.h), toByteOffset: o + 12, as: UInt32.self)
        base.storeBytes(of: f.pts, toByteOffset: o + 16, as: Double.self)
        base.storeBytes(of: UInt32(f.rgba.count), toByteOffset: o + 24, as: UInt32.self)
        _ = f.rgba.withUnsafeBytes { memcpy(base.advanced(by: o + 32), $0.baseAddress, f.rgba.count) }
        OSMemoryBarrier()
        base.storeBytes(of: seq, toByteOffset: o, as: UInt64.self)
    }

    func run(source: [String: Any], maxSide: Int) {
        Thread.detachNewThread { [self] in
            defer { done.signal() }
            // The source-kind switch: `ndi` joins here (ZNB-05).
            guard source["kind"] as? String == "file", let path = source["path"] as? String,
                  let p = probe(path: path) else { fail(); return }
            let dec = Decoder(p, maxSide: maxSide)
            var seq: UInt64 = 0, slot = 0, last: Double? = nil, lastWrite = 0.0
            while !stop {
                let t = want
                if let f = dec.frame(at: t.isFinite ? t : 0) {
                    let now = ProcessInfo.processInfo.systemUptime
                    if last != f.pts || now - lastWrite >= 0.5 {
                        seq += 1
                        write(f, slot: slot, seq: seq)
                        slot = (slot + 1) % max(slots, 1); last = f.pts; lastWrite = now
                    }
                } else { fail() }
                Thread.sleep(forTimeInterval: 1.0 / 30)
            }
        }
    }

    func shutdown() { stop = true; done.wait(); munmap(base, size) }
}

// MARK: - Main

let args = CommandLine.arguments
if args.count >= 3 && args[1] == "--probe" {
    guard let p = probe(path: args[2]) else { warn("cannot read a video track from \(args[2])"); exit(1) }
    var j: [String: Any] = ["width": p.width, "height": p.height, "duration": p.duration, "fps": p.fps, "codec": p.codec]
    if let t = thumbnail(of: p.asset) { j["thumbnail"] = t }
    print(String(data: (try? JSONSerialization.data(withJSONObject: j, options: [.sortedKeys])) ?? Data(), encoding: .utf8) ?? "{}")
    exit(0)
}

var streams: [Int: Stream] = [:]
while let line = readLine() {
    guard let m = (try? JSONSerialization.jsonObject(with: Data(line.utf8))) as? [String: Any],
          let op = m["op"] as? String, let id = m["stream"] as? Int else { warn("ignored: \(line)"); continue }
    if op == "open", let ring = m["ring"] as? String, let src = m["source"] as? [String: Any] {
        streams.removeValue(forKey: id)?.shutdown()
        if let s = Stream(id: id, ring: ring) {
            streams[id] = s
            s.run(source: src, maxSide: min(max(m["max_side"] as? Int ?? 256, 2), 256))
        }
    } else if op == "close" {
        streams.removeValue(forKey: id)?.shutdown()
    } else { warn("ignored: \(line)") }
}
for s in streams.values { s.shutdown() }
