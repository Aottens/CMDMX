import Combine
import CoreGraphics
import Foundation

// ZON-15, ZON-17: zones and the media library as the engine reports them, and their live previews. The app draws
// no picture of its own: the engine's 64 x 64 previews are shown as they come (UI-71: through subjects, not SwiftUI).

/// Any JSON value, so a content can go back to the engine exactly as it came.
enum JSONValue: Decodable, Equatable {
    case null, bool(Bool), number(Double), string(String), array([JSONValue]), object([String: JSONValue])

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let v = try? c.decode(Bool.self) { self = .bool(v) }
        else if let v = try? c.decode(Double.self) { self = .number(v) }
        else if let v = try? c.decode(String.self) { self = .string(v) }
        else if let v = try? c.decode([JSONValue].self) { self = .array(v) }
        else { self = .object(try c.decode([String: JSONValue].self)) }
    }

    var any: Any {
        switch self {
        case .null: return NSNull()
        case .bool(let v): return v
        case .number(let v): return v
        case .string(let v): return v
        case .array(let v): return v.map(\.any)
        case .object(let v): return v.mapValues(\.any)
        }
    }
}

struct ZoneRGB: Decodable, Equatable {
    var r = 1.0, g = 1.0, b = 1.0
}

/// A generator's mapping onto the zone canvas (ZON-06).
struct ZoneMap: Decodable, Equatable {
    var angle = 0.0, zoom = 1.0, repeatCount = 1.0
    var pan = 0.0, tilt = 0.0   // ZON-27: a Generator3's orientation
    var centre: [Double] = [0.5, 0.5]
    var text: String?
    var image: Int?
    private enum CodingKeys: String, CodingKey { case angle, pan, tilt, zoom, centre, repeatCount = "repeat", text, image }
    init() {}
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        angle = (try? c.decode(Double.self, forKey: .angle)) ?? 0
        pan = (try? c.decode(Double.self, forKey: .pan)) ?? 0
        tilt = (try? c.decode(Double.self, forKey: .tilt)) ?? 0
        zoom = (try? c.decode(Double.self, forKey: .zoom)) ?? 1
        repeatCount = (try? c.decode(Double.self, forKey: .repeatCount)) ?? 1
        centre = (try? c.decode([Double].self, forKey: .centre)) ?? [0.5, 0.5]
        text = try? c.decode(String.self, forKey: .text)
        image = try? c.decode(Int.self, forKey: .image)
    }
}

/// One entry of a layer's content list (ZON-04): `Solid`, `Generator`, `Video` or `Ndi`. `json` is the whole entry,
/// to send back unchanged (`zone.layer_set content`, `zone.content_add`).
struct ZoneContent: Decodable, Equatable {
    var kind = ""
    var colour: ZoneRGB?
    var palette: Int?
    var source: String?   // a generator's source, or an NDI source's name
    var map: ZoneMap?
    var colours: [ZoneRGB] = []
    var crossfade: Double?
    var media: Int?
    var mode: String?
    private(set) var raw: JSONValue = .object([:])

    var json: [String: Any] { (raw.any as? [String: Any]) ?? [:] }

    private enum CodingKeys: String, CodingKey { case kind, colour, palette, source, map, colours, crossfade, media, mode }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        kind = try c.decode(String.self, forKey: .kind)
        colour = try? c.decode(ZoneRGB.self, forKey: .colour)
        palette = try? c.decode(Int.self, forKey: .palette)
        source = try? c.decode(String.self, forKey: .source)
        map = try? c.decode(ZoneMap.self, forKey: .map)
        colours = (try? c.decode([Tolerant<ZoneRGB>].self, forKey: .colours))?.compactMap(\.value) ?? []
        crossfade = try? c.decode(Double.self, forKey: .crossfade)
        media = try? c.decode(Int.self, forKey: .media)
        mode = try? c.decode(String.self, forKey: .mode)
        raw = (try? JSONValue(from: decoder)) ?? .object([:])
    }
}

struct ZoneRect: Decodable, Equatable {
    var x = 0.0, y = 0.0, z = 0.0, w = 1.0, h = 1.0, rot = 0.0
    init(x: Double, y: Double, z: Double = 0, w: Double, h: Double, rot: Double) { self.x = x; self.y = y; self.z = z; self.w = w; self.h = h; self.rot = rot }
    private enum CodingKeys: String, CodingKey { case x, y, z, w, h, rot }
    // z is absent from the wire at 0 (ZON-21), and the app hands it back untouched on every edit.
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        x = try c.decode(Double.self, forKey: .x); y = try c.decode(Double.self, forKey: .y)
        z = try c.decodeIfPresent(Double.self, forKey: .z) ?? 0
        w = try c.decode(Double.self, forKey: .w); h = try c.decode(Double.self, forKey: .h)
        rot = try c.decode(Double.self, forKey: .rot)
    }
    var json: [String: Any] { ["x": x, "y": y, "z": z, "w": w, "h": h, "rot": rot] }
}

/// ZON-21: the plane a zone's canvas stands on. Unknown wire values read as `Top`.
enum ZonePlane: Decodable, Equatable {
    case top, front, side, volume
    case tilted(pan: Double, tilt: Double)

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let s = try? c.decode(String.self) {
            switch s { case "Front": self = .front; case "Side": self = .side; case "Volume": self = .volume; default: self = .top }
        } else if let o = try? c.decode([String: [String: Double]].self), let t = o["Tilted"] {
            self = .tilted(pan: t["pan"] ?? 0, tilt: t["tilt"] ?? 0)
        } else { self = .top }
    }

    /// The wire form, for `zone.set`, `zone.create` and `zone.from_selection`.
    var json: Any {
        switch self {
        case .top: return "Top"
        case .front: return "Front"
        case .side: return "Side"
        case .volume: return "Volume"
        case .tilted(let pan, let tilt): return ["Tilted": ["pan": pan, "tilt": tilt]]
        }
    }
}

/// ZON-22: the depth range of a flat zone; either end may be absent.
struct ZoneDepth: Decodable, Equatable {
    var near: Double?, far: Double?
    var json: [String: Any] {
        var f: [String: Any] = [:]
        if let near { f["near"] = near }
        if let far { f["far"] = far }
        return f
    }
}

/// ZON-23: a volume's box: centre (x, y, z), size w across, d deep, h high, and rot about the vertical.
struct ZoneBox: Decodable, Equatable {
    var x = 0.0, y = 0.0, z = 0.0, w = 1.0, d = 1.0, h = 1.0, rot = 0.0
    var json: [String: Any] { ["x": x, "y": y, "z": z, "w": w, "d": d, "h": h, "rot": rot] }
}

struct ZoneLayer: Decodable, Equatable {
    var contents: [ZoneContent] = []
    var blend = "Over"
    var contrast = 0.0
    var maskKind = "None"
    var mask: JSONValue = .null
    // The rest of ZON-04's parameters; present when the engine sends them.
    var opacity: Double?, scale: Double?, rotation: Double?, speed: Double?, brightness: Double?
    var content: Int?
    var offset: [Double]?
    var tint: ZoneRGB?

    private enum CodingKeys: String, CodingKey { case contents, blend, contrast, mask, opacity, scale, rotation, speed, brightness, content, offset, tint }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        contents = (try? c.decode([Tolerant<ZoneContent>].self, forKey: .contents))?.compactMap(\.value) ?? []
        blend = (try? c.decode(String.self, forKey: .blend)) ?? "Over"
        contrast = (try? c.decode(Double.self, forKey: .contrast)) ?? 0
        mask = (try? c.decode(JSONValue.self, forKey: .mask)) ?? .null
        if case .object(let m) = mask, case .string(let k)? = m["kind"] { maskKind = k }
        opacity = try? c.decode(Double.self, forKey: .opacity)
        scale = try? c.decode(Double.self, forKey: .scale)
        rotation = try? c.decode(Double.self, forKey: .rotation)
        speed = try? c.decode(Double.self, forKey: .speed)
        brightness = try? c.decode(Double.self, forKey: .brightness)
        content = try? c.decode(Int.self, forKey: .content)
        offset = try? c.decode([Double].self, forKey: .offset)
        tint = try? c.decode(ZoneRGB.self, forKey: .tint)
    }
}

/// A member of a zone: `[fixture, cell|null, u, v]`.
struct ZoneMember: Decodable, Equatable {
    var fixture = 0
    var cell: Int?
    var u = 0.0, v = 0.0
    init(from decoder: Decoder) throws {
        var c = try decoder.unkeyedContainer()
        fixture = try c.decode(Int.self)
        if (try? c.decodeNil()) != true { cell = try? c.decode(Int.self) }   // null stays nil and is skipped
        u = (try? c.decode(Double.self)) ?? 0
        v = (try? c.decode(Double.self)) ?? 0
    }
}

/// One zone (ZON-15). Every field but `id` falls back to a default so a malformed entry cannot drop a snapshot.
struct ZoneInfo: Decodable, Identifiable, Equatable {
    let id: Int
    var name = ""
    var handle: FixtureInfo.Handle?
    var rect = ZoneRect(x: 0, y: 0, w: 1, h: 1, rot: 0)
    var order = 0
    var members: [ZoneMember] = []
    var exclude: JSONValue = .null
    var bpm: Double?
    var output: String?
    var top: Double?
    var gamma: Double?
    var fixture = -1
    var layers: [ZoneLayer] = []
    var status: [String] = []
    // ZON-21..24: where the canvas stands. `corners` (x, y, z) of a Tilted zone only.
    var plane = ZonePlane.top
    var depth = ZoneDepth()
    var box: ZoneBox?
    var slice = "Front"
    /// ZON-27: the width over the height of the canvas the previews show: a flat zone's rect, a Volume's slice of its box.
    var canvasAspect: Double {
        guard plane == .volume, let b = box else { return max(rect.w, 0.01) / max(rect.h, 0.01) }
        let (w, h) = slice == "Top" ? (b.w, b.d) : slice == "Side" ? (b.d, b.h) : (b.w, b.h)
        return max(w, 0.01) / max(h, 0.01)
    }
    var corners: [[Double]]?

    private enum CodingKeys: String, CodingKey { case id, name, handle, rect, order, members, exclude, bpm, output, top, gamma, fixture, layers, status, plane, depth, box, slice, corners }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        name = (try? c.decode(String.self, forKey: .name)) ?? ""
        handle = try? c.decode(FixtureInfo.Handle.self, forKey: .handle)
        rect = (try? c.decode(ZoneRect.self, forKey: .rect)) ?? rect
        order = (try? c.decode(Int.self, forKey: .order)) ?? 0
        members = (try? c.decode([Tolerant<ZoneMember>].self, forKey: .members))?.compactMap(\.value) ?? []
        exclude = (try? c.decode(JSONValue.self, forKey: .exclude)) ?? .null
        bpm = try? c.decode(Double.self, forKey: .bpm)
        output = try? c.decode(String.self, forKey: .output)
        top = try? c.decode(Double.self, forKey: .top)
        gamma = try? c.decode(Double.self, forKey: .gamma)
        fixture = (try? c.decode(Int.self, forKey: .fixture)) ?? -1
        layers = (try? c.decode([Tolerant<ZoneLayer>].self, forKey: .layers))?.compactMap(\.value) ?? []
        status = (try? c.decode([String].self, forKey: .status)) ?? []
        plane = (try? c.decode(ZonePlane.self, forKey: .plane)) ?? .top
        depth = (try? c.decode(ZoneDepth.self, forKey: .depth)) ?? ZoneDepth()
        box = try? c.decode(ZoneBox.self, forKey: .box)
        slice = (try? c.decode(String.self, forKey: .slice)) ?? "Front"
        corners = try? c.decode([[Double]].self, forKey: .corners)
    }
}

/// ZON-14: the daemon's answer to `ndi.sources`.
struct NdiState: Decodable, Equatable {
    var available = false
    var sources: [String] = []
    init() {}
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        available = (try? c.decode(Bool.self, forKey: .available)) ?? false
        sources = (try? c.decode([String].self, forKey: .sources)) ?? []
    }
    private enum CodingKeys: String, CodingKey { case available, sources }
}

/// MED-09: one place that uses a media entry; `zone` and `layer` are set for a Layer or Mask user.
struct MediaUser: Decodable, Equatable {
    var kind = "", label = ""
    var zone: Int?, layer: Int?, playback: Int?, cue: Int?, palette: Int?
}

/// One entry of the media library (ZON-13). `thumbnail` is a base64 PNG, absent for some.
struct MediaInfo: Decodable, Identifiable, Equatable {
    let id: Int
    var name = "", file = "", sha256 = ""
    var width = 0, height = 0
    var duration = 0.0, fps = 0.0
    var thumbnail: String?
    var missing = false
    var kind = "", ndiName = ""   // kind "Source" is an NDI source entry
    var live = false
    var tags: [String] = []
    var bytes = 0
    var codec = ""
    var users: [MediaUser] = []

    private enum CodingKeys: String, CodingKey {
        case id, name, file, sha256, width, height, duration, fps, thumbnail, missing, kind, live, tags, bytes, codec, users
        case ndiName = "ndi_name"
    }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        name = (try? c.decode(String.self, forKey: .name)) ?? ""
        file = (try? c.decode(String.self, forKey: .file)) ?? ""
        sha256 = (try? c.decode(String.self, forKey: .sha256)) ?? ""
        width = (try? c.decode(Int.self, forKey: .width)) ?? 0
        height = (try? c.decode(Int.self, forKey: .height)) ?? 0
        duration = (try? c.decode(Double.self, forKey: .duration)) ?? 0
        fps = (try? c.decode(Double.self, forKey: .fps)) ?? 0
        thumbnail = try? c.decode(String.self, forKey: .thumbnail)
        missing = (try? c.decode(Bool.self, forKey: .missing)) ?? false
        kind = (try? c.decode(String.self, forKey: .kind)) ?? ""
        ndiName = (try? c.decode(String.self, forKey: .ndiName)) ?? ""
        live = (try? c.decode(Bool.self, forKey: .live)) ?? false
        tags = (try? c.decode([String].self, forKey: .tags)) ?? []
        bytes = (try? c.decode(Int.self, forKey: .bytes)) ?? 0
        codec = (try? c.decode(String.self, forKey: .codec)) ?? ""
        users = (try? c.decode([MediaUser].self, forKey: .users)) ?? []
    }
}

// MARK: - Live previews (ZON-15)

/// One `zone_preview` message, decoded: the images are CGImages ready for a layer's `contents`.
struct ZonePreview {
    struct Layer {
        var image: CGImage?
        var opacity = 1.0, scale = 1.0, rotation = 0.0, speed = 1.0, brightness = 0.0
        var content = 0
        var offset: [Double] = [0, 0]
        var tint = ZoneRGB()
    }
    var intensity = 0.0
    var composite: CGImage?
    var layers: [Layer] = []
}

/// The wire form of `zone_preview`; small and lenient.
struct ZonePreviewMessage: Decodable {
    struct Layer: Decodable {
        var image: String?
        var opacity: Double?, scale: Double?, rotation: Double?, speed: Double?, brightness: Double?
        var content: Int?
        var offset: [Double]?
        var tint: ZoneRGB?
    }
    let zone: Int
    var size: Int?
    var intensity: Double?
    var composite: String?
    var layers: [Layer]?

    /// 64 x 64 straight (non-premultiplied) RGBA, rows top first, in the linear sRGB space the plan's colours use.
    static func image(_ base64: String?, size: Int) -> CGImage? {
        guard let base64, size > 0, size <= 256, let data = Data(base64Encoded: base64), data.count == size * size * 4,
              let provider = CGDataProvider(data: data as CFData), let space = CGColorSpace(name: CGColorSpace.linearSRGB)
        else { return nil }
        return CGImage(width: size, height: size, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: size * 4, space: space,
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider, decode: nil,
                       shouldInterpolate: true, intent: .defaultIntent)
    }

    var preview: ZonePreview {
        let n = size ?? 64
        return ZonePreview(
            intensity: intensity ?? 0, composite: Self.image(composite, size: n),
            layers: (layers ?? []).map {
                ZonePreview.Layer(image: Self.image($0.image, size: n), opacity: $0.opacity ?? 1, scale: $0.scale ?? 1,
                                  rotation: $0.rotation ?? 0, speed: $0.speed ?? 1, brightness: $0.brightness ?? 0,
                                  content: $0.content ?? 0, offset: $0.offset ?? [0, 0], tint: $0.tint ?? ZoneRGB())
            })
    }
}

/// UI-71: not observed by SwiftUI. A view subscribes to `subject(zone)` and sets its layers' contents directly; a preview
/// reaches the engine's `zone.preview` only while somebody has retained the zone (reference counted).
final class LiveZones {
    private var subjects: [Int: CurrentValueSubject<ZonePreview?, Never>] = [:]
    private var counts: [Int: Int] = [:]
    /// Set by EngineClient: sends a command that is not an edit.
    var send: (String, [String: Any]) -> Void = { _, _ in }

    func subject(_ zone: Int) -> CurrentValueSubject<ZonePreview?, Never> {
        if let s = subjects[zone] { return s }
        let s = CurrentValueSubject<ZonePreview?, Never>(nil); subjects[zone] = s; return s
    }

    func retain(_ zone: Int) {
        counts[zone, default: 0] += 1
        if counts[zone] == 1 { send("zone.preview", ["zone": zone, "on": true]) }
    }

    func release(_ zone: Int) {
        guard let n = counts[zone] else { return }   // dropped with its zone, or never retained
        if n <= 1 {
            counts[zone] = nil
            send("zone.preview", ["zone": zone, "on": false])
            if subjects[zone]?.value != nil { subjects[zone]?.send(nil) }
        } else { counts[zone] = n - 1 }
    }

    func set(_ message: ZonePreviewMessage) {
        guard counts[message.zone] != nil else { return }   // one that arrives after the last release
        subject(message.zone).send(message.preview)
    }

    /// The zone list changed: a zone that is gone loses its count and its picture (no `off`: the engine dropped it too).
    func prune(keeping ids: Set<Int>) {
        for z in counts.keys where !ids.contains(z) { counts[z] = nil }
        for (z, s) in subjects where !ids.contains(z) && s.value != nil { s.send(nil) }
    }

    /// A new connection starts with no watch: ask again for every zone that has a subscriber.
    func resubscribe() {
        for s in subjects.values where s.value != nil { s.send(nil) }
        for z in counts.keys.sorted() { send("zone.preview", ["zone": z, "on": true]) }
    }

    /// Offline: nothing is shown; the counts stay for the next snapshot.
    func reset() {
        for s in subjects.values where s.value != nil { s.send(nil) }
    }
}
