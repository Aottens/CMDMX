// cmdmx-media (ZON-13): the daemon's video helper. Protocol and ring layout: the doc comment at the
// top of subprojects/engine/cmdmx-daemon/src/media.rs.
//   cmdmx-media --probe <path>   one JSON line with the file's facts
//   cmdmx-media --sound          plays the song of a timeline (TML-16..18, Sound.swift)
//   cmdmx-media --probe-sound <path>  one JSON line: duration and codec of an audio file
//   cmdmx-media --waveform <path>     one JSON line: byte peaks of an audio file (TML-19, Sound.swift)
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
    var tf: CGAffineTransform  // preferredTransform: the frames are turned upright with it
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
        box.value = Probe(track: track, asset: asset, natural: size, tf: tf, width: Int(abs(r.width)), height: Int(abs(r.height)),
                          duration: dur.seconds.isFinite ? dur.seconds : 0, fps: Double(fps), codec: codec)
    }
    sem.wait()
    return box.value
}

/// MED-08: base64 PNG of the frame at a tenth of the length fitted into 96 x 96 (aspect kept); nil when it cannot be made.
func thumbnail(of asset: AVURLAsset) -> String? {
    let box = Box<String>()
    let sem = DispatchSemaphore(value: 0)
    Task {
        defer { sem.signal() }
        let g = AVAssetImageGenerator(asset: asset)
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 96, height: 96)
        let tol = CMTime(seconds: 0.1, preferredTimescale: 600)
        g.requestedTimeToleranceBefore = tol
        g.requestedTimeToleranceAfter = tol
        var at = CMTime.zero
        if let d = try? await asset.load(.duration), d.seconds.isFinite, d.seconds > 0 {
            at = CMTime(seconds: d.seconds / 10, preferredTimescale: 600)
        }
        var got = try? await g.image(at: at)
        if got == nil { got = try? await g.image(at: .zero) }
        guard let (image, _) = got else { return }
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
        // Upright: map each source pixel through the preferredTransform's 90-degree matrix (and mirror).
        let a = Int(p.tf.a.rounded()), b = Int(p.tf.b.rounded()), c = Int(p.tf.c.rounded()), d = Int(p.tf.d.rounded())
        let ow = abs(a) * fw + abs(c) * fh, oh = abs(b) * fw + abs(d) * fh
        guard ow > 0, oh > 0 else { return next() }
        let corners = [(0, 0), (fw - 1, 0), (0, fh - 1), (fw - 1, fh - 1)]
        let minX = corners.map { a * $0.0 + c * $0.1 }.min() ?? 0, minY = corners.map { b * $0.0 + d * $0.1 }.min() ?? 0
        var out = [UInt8](repeating: 255, count: ow * oh * 4)
        out.withUnsafeMutableBufferPointer { o in
            for y in 0..<fh {
                let row = base.advanced(by: y * bpr).assumingMemoryBound(to: UInt8.self)
                for x in 0..<fw {
                    let i = ((b * x + d * y - minY) * ow + (a * x + c * y - minX)) * 4
                    guard i >= 0, i + 2 < o.count else { continue }
                    o[i] = row[x * 4 + 2]; o[i + 1] = row[x * 4 + 1]; o[i + 2] = row[x * 4]
                }
            }
        }
        return Frame(pts: sb.presentationTimeStamp.seconds, w: ow, h: oh, rgba: out)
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

// MARK: - NDI (ZON-14): runtime loaded with dlopen, C structs laid out by hand (64-bit macOS ABI)

final class Ndi {
    typealias P = UnsafeMutableRawPointer
    let findCreate: @convention(c) (P?) -> P?
    let findWait: @convention(c) (P?, UInt32) -> Bool
    let findCurrent: @convention(c) (P?, UnsafeMutablePointer<UInt32>) -> UnsafeRawPointer?
    let findDestroy: @convention(c) (P?) -> Void
    let create: @convention(c) (P?) -> P?
    let capture: @convention(c) (P?, P?, P?, P?, UInt32) -> Int32
    let free: @convention(c) (P?, P?) -> Void
    let destroy: @convention(c) (P?) -> Void
    let connections: @convention(c) (P?) -> Int32

    static let shared: Ndi? = Ndi()

    init?() {
        let env = ProcessInfo.processInfo.environment
        let dirs = [env["NDI_RUNTIME_DIR_V6"], env["NDI_RUNTIME_DIR_V5"], "/usr/local/lib", "/Library/NDI SDK for Apple/lib/macOS"]
        var h: UnsafeMutableRawPointer?
        var files = dirs.compactMap { $0.map { $0 + "/libndi.dylib" } }
        // NDI Tools on the Mac installs no shared runtime: each of its apps carries its own copy.
        let apps = ((try? FileManager.default.contentsOfDirectory(atPath: "/Applications")) ?? []).filter { $0.hasPrefix("NDI ") }.sorted()
        for app in apps { for lib in ["libndi.dylib", "libndi_advanced.dylib"] { files.append("/Applications/\(app)/Contents/Frameworks/\(lib)") } }
        for f in files where h == nil { h = dlopen(f, RTLD_NOW | RTLD_LOCAL) }
        guard let h = h else { return nil }
        func sym<T>(_ n: String, _ t: T.Type) -> T? { dlsym(h, n).map { unsafeBitCast($0, to: t) } }
        guard let ini = sym("NDIlib_initialize", (@convention(c) () -> Bool).self), ini(),
              let a = sym("NDIlib_find_create_v2", (@convention(c) (P?) -> P?).self),
              let b = sym("NDIlib_find_wait_for_sources", (@convention(c) (P?, UInt32) -> Bool).self),
              let c = sym("NDIlib_find_get_current_sources", (@convention(c) (P?, UnsafeMutablePointer<UInt32>) -> UnsafeRawPointer?).self),
              let d = sym("NDIlib_find_destroy", (@convention(c) (P?) -> Void).self),
              let e = sym("NDIlib_recv_create_v3", (@convention(c) (P?) -> P?).self),
              let f = sym("NDIlib_recv_capture_v2", (@convention(c) (P?, P?, P?, P?, UInt32) -> Int32).self),
              let g = sym("NDIlib_recv_free_video_v2", (@convention(c) (P?, P?) -> Void).self),
              let i = sym("NDIlib_recv_destroy", (@convention(c) (P?) -> Void).self),
              let j = sym("NDIlib_recv_get_no_connections", (@convention(c) (P?) -> Int32).self) else { return nil }
        findCreate = a; findWait = b; findCurrent = c; findDestroy = d; create = e; capture = f; free = g; destroy = i
        connections = j
    }

    /// Source names found right now (NDIlib_source_t is 16 bytes: p_ndi_name, p_url_address).
    func names(_ find: P?, wait: UInt32) -> [String] {
        _ = findWait(find, wait)
        var n: UInt32 = 0
        guard let list = findCurrent(find, &n) else { return [] }
        return (0..<Int(n)).compactMap { i in
            list.load(fromByteOffset: i * 16, as: UnsafePointer<CChar>?.self).map { String(cString: $0) }
        }.sorted()
    }

    /// NDIlib_find_create_t: show_local_sources bool @0, p_groups @8, p_extra_ips @16 (24 bytes).
    func findInstance() -> P? {
        let s = P.allocate(byteCount: 24, alignment: 8); defer { s.deallocate() }
        memset(s, 0, 24); s.storeBytes(of: true, as: Bool.self)
        return findCreate(s)
    }

    /// NDIlib_recv_create_v3_t (40 bytes): source {name @0, url @8}, color_format @16 (RGBX_RGBA = 2),
    /// bandwidth @20 (lowest = 0), allow_video_fields @24, p_ndi_recv_name @32.
    func recvCreate(name: String) -> P? {
        let s = P.allocate(byteCount: 40, alignment: 8); defer { s.deallocate() }
        memset(s, 0, 40)
        guard let cn = strdup(name), let rn = strdup("CMDMX") else { return nil }
        defer { Darwin.free(cn); Darwin.free(rn) }
        s.storeBytes(of: UnsafePointer(cn), as: UnsafePointer<CChar>.self)
        s.storeBytes(of: Int32(2), toByteOffset: 16, as: Int32.self)
        s.storeBytes(of: UnsafePointer(rn), toByteOffset: 32, as: UnsafePointer<CChar>.self)
        return create(s)
    }
    func recvCapture(_ rx: P, _ video: P, _ ms: UInt32) -> Int32 { capture(rx, video, nil, nil, ms) }
    func recvFree(_ rx: P, _ video: P) { free(rx, video) }
    func recvDestroy(_ rx: P) { destroy(rx) }

    /// NDIlib_video_frame_v2_t: xres @0, yres @4, FourCC @8, p_data @40, line_stride @48 (72 bytes).
    /// RGBA rows top first, nearest-sampled into maxSide; RGBX gets alpha 255.
    func convert(_ v: P, maxSide: Int) -> Frame? {
        let xr = Int(v.load(as: Int32.self)), yr = Int(v.load(fromByteOffset: 4, as: Int32.self))
        let cc = v.load(fromByteOffset: 8, as: UInt32.self)
        let stride = Int(v.load(fromByteOffset: 48, as: Int32.self))
        guard xr > 0, yr > 0, stride >= xr * 4, let data = v.load(fromByteOffset: 40, as: UnsafeRawPointer?.self) else { return nil }
        let rgbx: UInt32 = 0x58424752  // 'R' 'G' 'B' 'X', little-endian
        let s = min(1.0, Double(maxSide) / Double(max(xr, yr)))
        let w = max(1, Int(Double(xr) * s)), h = max(1, Int(Double(yr) * s))
        var out = [UInt8](repeating: 255, count: w * h * 4)
        out.withUnsafeMutableBufferPointer { o in
            for y in 0..<h {
                let row = data.advanced(by: min(yr - 1, y * yr / h) * stride)
                for x in 0..<w {
                    let sx = min(xr - 1, x * xr / w) * 4, i = (y * w + x) * 4
                    o[i] = row.load(fromByteOffset: sx, as: UInt8.self)
                    o[i + 1] = row.load(fromByteOffset: sx + 1, as: UInt8.self)
                    o[i + 2] = row.load(fromByteOffset: sx + 2, as: UInt8.self)
                    if cc != rgbx { o[i + 3] = row.load(fromByteOffset: sx + 3, as: UInt8.self) }
                }
            }
        }
        return Frame(pts: 0, w: w, h: h, rgba: out)
    }
}

/// `--ndi-find`: one JSON line a second until stdout closes; no runtime prints available false once.
func ndiFind() -> Never {
    signal(SIGPIPE, SIG_IGN)
    func emit(_ available: Bool, _ names: [String]) -> Bool {
        let j: [String: Any] = ["available": available, "sources": names]
        let d = (try? JSONSerialization.data(withJSONObject: j, options: [.sortedKeys])) ?? Data()
        return Darwin.write(1, Array(d + [10]), d.count + 1) > 0
    }
    guard let n = Ndi.shared, let find = n.findInstance() else { _ = emit(false, []); exit(0) }
    while emit(true, n.names(find, wait: 1000)) {
        Thread.sleep(forTimeInterval: 0.05)  // wait_for_sources returns at once when nothing changed
    }
    n.findDestroy(find)
    exit(0)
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
    func setStatus(_ v: UInt32) { base.storeBytes(of: v, toByteOffset: 24, as: UInt32.self) }
    func fail() { setStatus(1) }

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
            if source["kind"] as? String == "ndi" { runNdi(name: source["name"] as? String ?? "", maxSide: maxSide); return }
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

    /// ZON-14: receive an NDI source. No runtime or no receiver: status 1, nothing written, thread kept until stopped.
    func runNdi(name: String, maxSide: Int) {
        guard let n = Ndi.shared, let rx = n.recvCreate(name: name) else {
            fail()
            while !stop { Thread.sleep(forTimeInterval: 0.1) }
            return
        }
        var seq: UInt64 = 0, slot = 0
        var lastFrame = ProcessInfo.processInfo.systemUptime, lastWrite = 0.0
        var last: Frame?   // a sender with a still picture sends it once: it is republished while connected
        let vf = UnsafeMutableRawPointer.allocate(byteCount: 72, alignment: 8)
        defer { vf.deallocate(); n.recvDestroy(rx) }
        func put(_ f: Frame) {
            seq += 1; write(f, slot: slot, seq: seq); slot = (slot + 1) % max(slots, 1)
            lastWrite = ProcessInfo.processInfo.systemUptime
        }
        while !stop {
            memset(vf, 0, 72)
            let t = n.recvCapture(rx, vf, 100)
            let now = ProcessInfo.processInfo.systemUptime
            if t == 1 {
                lastFrame = now
                if now - lastWrite >= 1.0 / 30, let f = n.convert(vf, maxSide: maxSide) { put(f); last = f; setStatus(0) }
                n.recvFree(rx, vf)
            } else if now - lastWrite >= 0.5 {
                // Silent: no connection to the source for 1 s, or no picture yet after 1 s.
                if let f = last, n.connections(rx) > 0 { put(f); setStatus(0) }
                else if now - lastFrame >= 1.0 { last = nil; setStatus(2); put(Frame(pts: 0, w: 1, h: 1, rgba: [0, 0, 0, 0])) }
            }
        }
    }

    func shutdown() { stop = true; done.wait(); munmap(base, size) }
}

// MARK: - Main

let args = CommandLine.arguments
if args.count >= 2 && args[1] == "--ndi-find" { ndiFind() }
if args.count >= 2 && args[1] == "--sound" { soundMain() }
if args.count >= 3 && args[1] == "--probe-sound" { probeSound(args[2]) }
if args.count >= 3 && args[1] == "--waveform" { waveform(args[2]) }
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
