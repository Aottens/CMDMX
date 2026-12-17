// cmdmx-media --sound / --probe-sound / --waveform (TML-16..19): plays the song of a timeline. Protocol: the doc comment at the top of
// subprojects/engine/cmdmx-daemon/src/sound.rs. Times are whole nanoseconds of CLOCK_UPTIME_RAW; a `position` is what is HEARD then.
//   TML-16  start in step: a host time a little ahead, the position that belongs to the moment it is heard
//   TML-17  the reported (position, at) is the sound card's own pair (lastRenderTime + output latency), never stamped "now"
//   TML-19  --waveform: one JSON line of byte peaks (100 a second, at most 120,000 in all) for the timeline's song
//   TML-18  the output is the chosen device or none: a lost device stops the engine and nothing falls back to another one
import AVFoundation
import CoreAudio
import AudioToolbox
import Darwin
import Foundation

// MARK: - Clock and Core Audio helpers

let timebase: mach_timebase_info_data_t = { var t = mach_timebase_info_data_t(); mach_timebase_info(&t); return t }()
func toNs(_ t: UInt64) -> Int64 { Int64(t / UInt64(timebase.denom) * UInt64(timebase.numer) + t % UInt64(timebase.denom) * UInt64(timebase.numer) / UInt64(timebase.denom)) }
func toTicks(_ n: Int64) -> UInt64 { let n = UInt64(max(n, 0)); return n / UInt64(timebase.numer) * UInt64(timebase.denom) + n % UInt64(timebase.numer) * UInt64(timebase.denom) / UInt64(timebase.numer) }
func nowNs() -> Int64 { Int64(clock_gettime_nsec_np(CLOCK_UPTIME_RAW)) }

func hal(_ s: AudioObjectPropertySelector, _ scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress(mSelector: s, mScope: scope, mElement: kAudioObjectPropertyElementMain)
}
let sys = AudioObjectID(kAudioObjectSystemObject)

func halGet<T>(_ o: AudioObjectID, _ s: AudioObjectPropertySelector, _ v: inout T, scope: AudioObjectPropertyScope = kAudioObjectPropertyScopeGlobal) -> Bool {
    var a = hal(s, scope), n = UInt32(MemoryLayout<T>.size)
    return AudioObjectGetPropertyData(o, &a, 0, nil, &n, &v) == noErr
}

func outputChannels(_ d: AudioDeviceID) -> Int {
    var a = hal(kAudioDevicePropertyStreamConfiguration, kAudioObjectPropertyScopeOutput), n: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(d, &a, 0, nil, &n) == noErr, n >= UInt32(MemoryLayout<AudioBufferList>.size) else { return 0 }
    let p = UnsafeMutableRawPointer.allocate(byteCount: Int(n), alignment: 16); defer { p.deallocate() }
    guard AudioObjectGetPropertyData(d, &a, 0, nil, &n, p) == noErr else { return 0 }
    return UnsafeMutableAudioBufferListPointer(p.assumingMemoryBound(to: AudioBufferList.self)).reduce(0) { $0 + Int($1.mNumberChannels) }
}

/// Devices with at least one output channel, not hidden.
func outputDevices() -> [[String: String]] {
    var a = hal(kAudioHardwarePropertyDevices), n: UInt32 = 0
    guard AudioObjectGetPropertyDataSize(sys, &a, 0, nil, &n) == noErr else { return [] }
    var ids = [AudioDeviceID](repeating: 0, count: Int(n) / MemoryLayout<AudioDeviceID>.size)
    guard AudioObjectGetPropertyData(sys, &a, 0, nil, &n, &ids) == noErr else { return [] }
    return ids.compactMap { d in
        var hidden: UInt32 = 0, uid: CFString? = nil, name: CFString? = nil
        _ = halGet(d, kAudioDevicePropertyIsHidden, &hidden)
        guard hidden == 0, outputChannels(d) > 0, halGet(d, kAudioDevicePropertyDeviceUID, &uid), let u = uid,
              !(u as String).hasPrefix("CADefaultDeviceAggregate") else { return nil }  // that one is the engine's own
        _ = halGet(d, kAudioObjectPropertyName, &name)
        return ["uid": u as String, "name": (name as String?) ?? (u as String)]
    }
}

/// The device a uid (nil: the system default) names right now; 0 when there is none or it has no output.
func outputDevice(uid: String?) -> AudioDeviceID {
    var d = AudioDeviceID(0)
    if var u = uid as CFString? {
        var a = hal(kAudioHardwarePropertyTranslateUIDToDevice), n = UInt32(MemoryLayout<AudioDeviceID>.size)
        guard AudioObjectGetPropertyData(sys, &a, UInt32(MemoryLayout<CFString>.size), &u, &n, &d) == noErr else { return 0 }
    } else if !halGet(sys, kAudioHardwarePropertyDefaultOutputDevice, &d) { return 0 }
    return d != 0 && outputChannels(d) > 0 ? d : 0
}

func unitDevice(_ au: AudioUnit) -> AudioDeviceID {
    var d = AudioDeviceID(0), n = UInt32(MemoryLayout<AudioDeviceID>.size)
    return AudioUnitGetProperty(au, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &d, &n) == noErr ? d : 0
}

// MARK: - --probe-sound

func isRegular(_ path: String) -> Bool { var st = stat(); return stat(path, &st) == 0 && (st.st_mode & S_IFMT) == S_IFREG }

func probeSound(_ path: String) -> Never {
    guard isRegular(path) else { warn("not a file"); exit(1) }
    do {
        let f = try AVAudioFile(forReading: URL(fileURLWithPath: path))
        let rate = f.fileFormat.sampleRate
        guard rate > 0, f.length > 0, f.fileFormat.channelCount > 0 else { warn("there is no sound in it"); exit(1) }
        let id = (f.fileFormat.settings[AVFormatIDKey] as? NSNumber)?.uint32Value ?? 0
        var codec = fourcc(id).trimmingCharacters(in: .whitespaces)
        if codec == ".mp3" || codec == ".mp2" { codec = "mp3" } else if codec.hasPrefix("aac") { codec = "aac" }
        let j: [String: Any] = ["duration": Double(f.length) / rate, "codec": codec]
        print(String(data: (try? JSONSerialization.data(withJSONObject: j, options: [.sortedKeys])) ?? Data(), encoding: .utf8) ?? "{}")
        exit(0)
    } catch { warn("not a sound macOS can play (\((error as NSError).code))"); exit(1) }
}

// MARK: - --waveform (TML-19)

/// One JSON line `{per_second, peaks}`: per piece of the song one byte, the largest |sample| of any channel, 0...255.
/// Read once in blocks, so memory stays flat for an hour of audio.
func waveform(_ path: String) -> Never {
    guard isRegular(path) else { warn("not a file"); exit(1) }
    do {
        let f = try AVAudioFile(forReading: URL(fileURLWithPath: path))
        let rate = f.fileFormat.sampleRate, total = Int(f.length), ch = Int(f.fileFormat.channelCount)
        guard rate > 0, total > 0, (1...8).contains(ch) else { warn("there is no sound in it"); exit(1) }
        let dur = Double(total) / rate
        // Over 20 minutes the resolution drops so that the whole file stays within 120,000 peaks.
        let long = dur > 1200
        let perSecond = long ? 120_000 / dur : 100
        let n = max(1, min(120_000, Int((dur * perSecond).rounded(.up))))
        // The boundaries come from the frame count, never from a summed step, so they cannot drift over an hour.
        func edge(_ i: Int) -> Int { long ? Int(Double(i) * Double(total) / 120_000) : Int((Double(i) * rate / 100).rounded(.down)) }
        var top = [Float](repeating: 0, count: n), p = 0, pos = 0
        guard let buf = AVAudioPCMBuffer(pcmFormat: f.processingFormat, frameCapacity: 65_536) else { warn("no memory"); exit(1) }
        // A read error or an early end keeps what was read; the rest stays 0.
        while (try? f.read(into: buf)) != nil, buf.frameLength > 0, let data = buf.floatChannelData {
            let m = Int(buf.frameLength), end = pos + m
            var i = pos
            while i < end && p < n {
                while p < n && edge(p + 1) <= i { p += 1 }
                if p >= n { break }
                let stop = min(edge(p + 1), end)
                var mx = top[p]
                for c in 0..<min(ch, Int(buf.format.channelCount)) {
                    let d = data[c]
                    for k in (i - pos)..<(stop - pos) { let a = abs(d[k]); if a > mx { mx = a } }  // NaN never wins: it counts as 0
                }
                top[p] = mx
                i = stop
            }
            pos = end
        }
        let peaks = top.map { UInt8((min($0, 1) * 255).rounded()) }
        let j: [String: Any] = ["per_second": perSecond, "peaks": Data(peaks).base64EncodedString()]
        print(String(data: (try? JSONSerialization.data(withJSONObject: j, options: [.sortedKeys])) ?? Data(), encoding: .utf8) ?? "{}")
        exit(0)
    } catch { warn("not a sound macOS can play (\((error as NSError).code))"); exit(1) }
}

// MARK: - --sound

/// One start of a song. It has its file to itself until it is silent: two nodes reading one AVAudioFile would move each other's place.
final class Voice {
    let node = AVAudioPlayerNode(), file: AVAudioFile, key: String
    var fades = 0  // the newest fade wins
    var start = 0.0  // the file position of its first scheduled frame
    init(_ f: AVAudioFile, _ k: String) { file = f; key = k }
}

final class Sound {
    let q = DispatchQueue(label: "cmdmx.sound.audio")   // all audio and file work; may block for long
    let beat = DispatchQueue(label: "cmdmx.sound.beat") // the ten reports a second; never waits for q or Core Audio
    let lk = NSLock(), wl = NSLock()
    // shared under lk
    var seq = 0, state = "starting", why: String?, pos: Double?, at: Int64?
    // q only
    var uid: String?, eng: AVAudioEngine?, bound = AudioDeviceID(0), observer: NSObjectProtocol?
    var cur: Voice?, fading: [Voice] = [], spare: [AVAudioFile] = [], spareKey = "", lastTry: Int64 = 0, outs: [[String: String]] = []
    // The engine renders the first sample no sooner than ~35 ms after play(at:) (measured, warm); a host time nearer than that
    // is kept late, but the player's clock still says it was on time. So the start is 50 ms ahead.
    let lead: Int64 = 50_000_000

    func emit(_ j: [String: Any]) {
        guard let d = try? JSONSerialization.data(withJSONObject: j) else { return }
        wl.lock(); defer { wl.unlock() }
        let b = [UInt8](d) + [10]
        if Darwin.write(1, b, b.count) != b.count { exit(1) }
    }

    func report() {
        lk.lock()
        var j: [String: Any] = ["seq": seq, "state": state]
        if state == "playing", let p = pos, let a = at { j["position"] = p; j["at"] = a }
        if let w = why, state == "no_file" || state == "no_output" { j["why"] = w }
        lk.unlock()
        emit(j)
    }

    /// A state change is reported at once; `seq` only moves when a play or stop is taken up.
    func set(_ st: String, seq s: Int? = nil, why w: String? = nil) {
        lk.lock()
        let changed = st != state || (s ?? seq) != seq || w != why
        state = st; seq = s ?? seq; why = w; pos = nil; at = nil
        lk.unlock()
        if changed { report() }
    }

    func publish(_ p: Double, _ a: Int64) {
        lk.lock(); let first = state != "playing"; state = "playing"; why = nil; pos = p; at = a; lk.unlock()
        if first { report() }
    }

    func run() -> Never {
        signal(SIGPIPE, SIG_IGN)
        report()  // at once, before anything touches Core Audio
        let t = DispatchSource.makeTimerSource(queue: beat)
        t.schedule(deadline: .now() + 0.1, repeating: 0.1, leeway: .milliseconds(2))
        t.setEventHandler { [self] in report() }
        t.resume()
        let u = DispatchSource.makeTimerSource(queue: q)
        u.schedule(deadline: .now() + 0.05, repeating: 0.05, leeway: .milliseconds(5))
        u.setEventHandler { [self] in tick() }
        u.resume()
        for sel in [kAudioHardwarePropertyDevices, kAudioHardwarePropertyDefaultOutputDevice] {
            var a = hal(sel)
            AudioObjectAddPropertyListenerBlock(sys, &a, q) { [self] _, _ in refreshOutputs(); reconcile() }
        }
        q.async { [self] in refreshOutputs() }
        q.asyncAfter(deadline: .now() + 0.2) { [self] in reconcile() }  // an `output` op sent first gets there before this
        while let line = readLine() { handle(line) }
        exit(0)
    }

    func handle(_ line: String) {
        guard let m = (try? JSONSerialization.jsonObject(with: Data(line.utf8))) as? [String: Any], let op = m["op"] as? String else { return warn("ignored: \(line)") }
        func num(_ k: String) -> Double? { (m[k] as? NSNumber).map { $0.doubleValue }.flatMap { $0.isFinite ? $0 : nil } }
        switch op {
        case "output":
            guard let v = m["uid"], v is NSNull || v is String else { return warn("ignored: \(line)") }
            q.async { [self] in
                let u = v as? String
                if u != uid || eng == nil { uid = u; reconcile() }
            }
        case "play":
            guard let s = num("seq"), s >= 0, s < 9e15, let path = m["path"] as? String, let p = num("position"), abs(p) <= 1e7,
                  let a = num("at"), a >= 0, a < 9.2e18 else { return warn("ignored: \(line)") }
            q.async { [self] in play(Int(s), path, p, Int64(a)) }
        case "stop":
            guard let s = num("seq"), s >= 0, s < 9e15, let f = num("fade"), f >= 0 else { return warn("ignored: \(line)") }
            q.async { [self] in
                fade(cur, min(f, 3600)); cur = nil
                if eng?.isRunning == true { set("idle", seq: Int(s)) } else { bump(Int(s)) }
            }
        default: warn("ignored: \(line)")
        }
    }

    func bump(_ s: Int) { lk.lock(); seq = s; lk.unlock(); report() }

    // MARK: output (TML-18)

    func refreshOutputs() {
        let o = outputDevices()
        if o != outs { outs = o; emit(["outputs": o]) }
    }

    func stopEngine() {
        cur = nil; fading = []
        if let o = observer { NotificationCenter.default.removeObserver(o); observer = nil }
        eng?.stop(); eng = nil; bound = 0
    }

    /// Brings the engine to the chosen device, or stops it when there is none. `force`: rebuild even when it still runs.
    func reconcile(force: Bool = false) {
        lastTry = nowNs()
        let d = outputDevice(uid: uid)
        guard d != 0 else { stopEngine(); return set("no_output", why: uid == nil ? "no output device" : "device not found") }
        if !force, bound == d, eng?.isRunning == true { return }
        let played = cur != nil
        stopEngine()
        if played { set("starting") }  // a slow device may take seconds: nothing is `playing` meanwhile
        let e = AVAudioEngine()
        var dev = d
        // The device goes on the output unit before anything is connected or started; it is checked again after the start.
        guard let au = e.outputNode.audioUnit,
              AudioUnitSetProperty(au, kAudioOutputUnitProperty_CurrentDevice, kAudioUnitScope_Global, 0, &dev, UInt32(MemoryLayout<AudioDeviceID>.size)) == noErr,
              unitDevice(au) == d else { return set("no_output", why: "cannot select the device") }
        let f = e.outputNode.outputFormat(forBus: 0)
        guard f.sampleRate > 0, f.channelCount > 0 else { return set("no_output", why: "the device has no usable format") }
        _ = e.mainMixerNode
        do { try e.start() } catch { return set("no_output", why: "cannot start: \(error.localizedDescription)") }
        guard unitDevice(au) == d else { e.stop(); return set("no_output", why: "the engine left the chosen device") }
        eng = e; bound = d
        observer = NotificationCenter.default.addObserver(forName: .AVAudioEngineConfigurationChange, object: e, queue: nil) { [self] _ in
            e.stop()
            q.async { if self.eng === e { self.reconcile(force: true) } }
        }
        set("idle")
    }

    // MARK: playing (TML-16, TML-17)

    /// The file of `path`, open and free: one that a silent voice gave back, or opened now.
    func openFile(_ path: String) -> (voice: Voice?, why: String) {
        var st = stat()
        guard stat(path, &st) == 0, (st.st_mode & S_IFMT) == S_IFREG else { return (nil, "not a file") }
        let key = "\(path)|\(st.st_size)|\(st.st_mtimespec.tv_sec).\(st.st_mtimespec.tv_nsec)"
        if key != spareKey { spare = []; spareKey = key }
        if let f = spare.popLast() { return (Voice(f, key), "") }
        do {
            let f = try AVAudioFile(forReading: URL(fileURLWithPath: path)), fm = f.processingFormat
            guard fm.sampleRate > 0, fm.channelCount >= 1, fm.channelCount <= 8, f.length > 0 else { return (nil, "no usable audio") }
            return (Voice(f, key), "")
        } catch { return (nil, "cannot open: \(error.localizedDescription)") }
    }

    /// The voice is silent: its node goes, its file is free again.
    func drop(_ v: Voice, _ e: AVAudioEngine) {
        v.node.stop(); e.detach(v.node)
        fading.removeAll { $0 === v }
        if v.key == spareKey { spare.append(v.file) }
    }

    func play(_ s: Int, _ path: String, _ position: Double, _ at: Int64) {
        fade(cur, 0.01); cur = nil
        guard let e = eng, e.isRunning else { return bump(s) }
        let (opened, w) = openFile(path)
        guard let v = opened else { return set("no_file", seq: s, why: w) }
        for old in fading where old.key == v.key { fade(old, 0.01) }  // never the same song twice at once (Release, then Play)
        let f = v.file
        let rate = f.processingFormat.sampleRate, lat = Int64(max(0, min(e.outputNode.presentationLatency, 1)) * 1e9)
        e.attach(v.node)
        e.connect(v.node, to: e.mainMixerNode, format: f.processingFormat)
        // The host time h is as late as possible (after the work above); the sample played at h is heard at h + latency.
        let heard0 = nowNs() + lead + lat
        var p = position + Double(heard0 - at) / 1e9, heard = heard0
        if p < 0 { heard = heard0 + Int64(-p * 1e9); p = 0 }                     // not yet: the first sample at its moment
        else if position < 0.05 && heard0 - at < 500_000_000 { p = 0 }            // a start from the beginning a little late
        let from = AVAudioFramePosition(p * rate)
        guard from < f.length else { drop(v, e); return set("ended", seq: s) }
        v.start = Double(from) / rate
        v.node.scheduleSegment(f, startingFrame: from, frameCount: AVAudioFrameCount(min(f.length - from, Int64(UInt32.max))), at: nil,
                               completionCallbackType: .dataPlayedBack) { [self] _ in
            q.async {
                guard self.cur === v, let e = self.eng else { return }
                self.cur = nil; self.drop(v, e); self.set("ended")
            }
        }
        guard e.isRunning else { drop(v, e); return bump(s) }
        cur = v
        set("starting", seq: s)
        v.node.play(at: AVAudioTime(hostTime: toTicks(heard - lat)))
    }

    /// Ramps the volume to silence in `secs` (at least 10 ms), then stops and detaches the node.
    func fade(_ v: Voice?, _ secs: Double) {
        guard let v = v, let e = eng else { return }
        let secs = max(secs, 0.01), n = min(Int(secs / 0.005), 200), v0 = v.node.volume
        v.fades += 1
        let mine = v.fades
        if !fading.contains(where: { $0 === v }) { fading.append(v) }
        func step(_ i: Int) {
            guard eng === e, v.fades == mine else { return }
            if i >= n { return drop(v, e) }
            v.node.volume = v0 * Float(1 - Double(i + 1) / Double(n))
            q.asyncAfter(deadline: .now() + secs / Double(n)) { step(i + 1) }
        }
        step(0)
    }

    /// 20 times a second on q: the card's own (position, at) of the current voice, and a retry when the engine is down.
    func tick() {
        if let v = cur, let e = eng, let nt = v.node.lastRenderTime, nt.isHostTimeValid, nt.isSampleTimeValid,
           let pt = v.node.playerTime(forNodeTime: nt), pt.isSampleTimeValid, pt.sampleTime >= 0, pt.sampleRate > 0 {
            let lat = Int64(max(0, min(e.outputNode.presentationLatency, 1)) * 1e9)
            publish(v.start + Double(pt.sampleTime) / pt.sampleRate, toNs(nt.hostTime) + lat)
        }
        if eng?.isRunning != true, nowNs() - lastTry > 1_000_000_000 { reconcile() }
    }
}

func soundMain() -> Never { Sound().run() }
