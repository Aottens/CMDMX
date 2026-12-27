import Foundation

// Wire mirrors of the effect state (FX-32, FX-33, FX-39). Decoding is tolerant per field, so an
// older daemon (no `effects`, no `runnable_looks`) leaves the Shapes workspace empty, not broken.

/// `{"Wave":"Square"}`, `{"Path":"Circle"}`, `{"Colour":"Rainbow"}` or the bare string `"Steps"` (FX-75).
struct EffectShape: Codable, Hashable {
    enum Kind: String { case wave = "Wave", path = "Path", colour = "Colour", steps = "Steps", map = "Map" }
    let kind: Kind
    let name: String

    init(_ kind: Kind, _ name: String) { self.kind = kind; self.name = name }

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let bare = try? c.decode(String.self), bare == Kind.steps.rawValue { self.init(.steps, bare); return }   // FX-75
        let raw = try c.decode([String: String].self)
        guard let (key, name) = raw.first, let kind = Kind(rawValue: key) else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "not a shape")
        }
        self.init(kind, name)
    }

    func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        if kind == .steps { try c.encode(name) } else { try c.encode([kind.rawValue: name]) }
    }

    /// The command field form.
    var json: [String: String] { [kind.rawValue: name] }   // not for Steps: that one is made by effect.steps

    /// Display name: "RampUp" → "Ramp up".
    var title: String { Self.spaced(name) }

    static func spaced(_ text: String) -> String {
        var out = ""
        for ch in text {
            if ch.isUppercase, !out.isEmpty { out += " " + ch.lowercased() } else { out.append(ch) }
        }
        return out
    }
}

/// FX-32: one look of the gallery. `id` is 1-based (the `runnable_looks` ids).
struct EffectLook: Decodable, Identifiable, Equatable {
    let id: Int
    let name: String
    let group: String
    let shape: EffectShape
    let attribute: String?
}

/// FX-32: the look gallery and the raw shapes per kind; constant, so only in the snapshot.
struct EffectCatalogue: Decodable, Equatable {
    var looks: [EffectLook] = []
    var wave: [String] = []
    var path: [String] = []
    var colour: [String] = []
    var steps: [String] = []   // FX-75
    var map: [EffectShape] = []   // FX-90: the six sources

    init() {}

    private enum CodingKeys: String, CodingKey { case looks, shapes }
    private struct Shapes: Decodable { let wave, path, colour: [String]; let steps: [String]?; let map: [Tolerant<EffectShape>]? }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        looks = ((try? c.decode([Tolerant<EffectLook>].self, forKey: .looks)) ?? []).compactMap(\.value)
        if let s = try? c.decode(Shapes.self, forKey: .shapes) { wave = s.wave; path = s.path; colour = s.colour; steps = s.steps ?? []; map = (s.map ?? []).compactMap(\.value) }
    }

    /// FX-39: the attribute group of an entry: its look's, else a look with the same shape, else by kind.
    func group(look: String?, shape: EffectShape) -> String {
        if let look, let l = looks.first(where: { $0.name == look }) { return l.group }
        if let l = looks.first(where: { $0.shape == shape }) { return l.group }
        switch shape.kind { case .wave: return "I"; case .path: return "P"; case .colour: return "C"; case .steps: return "FX"; case .map: return "Pixel" }
    }
}

/// FX-75: what one attribute holds in a step: a level, a colour, or a palette reference.
indirect enum EffectStepValue: Decodable, Equatable {
    case level(Double)
    case colour(EffectColour)
    case palette(id: Int, fallback: EffectStepValue)

    private struct Ref: Decodable { let palette: Int; let value: EffectStepValue }

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let n = try? c.decode(Double.self) { self = .level(n) }
        else if let r = try? c.decode(Ref.self) { self = .palette(id: r.palette, fallback: r.value) }
        else { self = .colour(try c.decode(EffectColour.self)) }
    }
}

/// FX-75: one step of a `Steps` entry.
struct EffectStep: Decodable, Equatable {
    var time = 1, fade = 1.0, ease = "Linear"
    var values: [String: EffectStepValue] = [:]

    private enum CodingKeys: String, CodingKey { case time, fade, ease, values }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        time = (try? c.decode(Int.self, forKey: .time)) ?? 1
        fade = (try? c.decode(Double.self, forKey: .fade)) ?? 1
        ease = (try? c.decode(String.self, forKey: .ease)) ?? "Linear"
        values = ((try? c.decode([String: Tolerant<EffectStepValue>].self, forKey: .values)) ?? [:]).compactMapValues(\.value)
    }
}

/// A colour of a `ColourMix` list, as the engine stores it (`{r, g, b}`, 0...1).
struct EffectColour: Codable, Equatable {
    var r: Double
    var g: Double
    var b: Double
    var json: [String: Double] { ["r": r, "g": g, "b": b] }
}

/// FX-06 / FX-09: where the tempo comes from.
enum EffectSpeedSource: Equatable {
    case free
    case bpm(Int)
    case rate(Int)

    /// The `effect.set` value.
    var json: Any {
        switch self {
        case .free: return "Free"
        case .bpm(let n): return ["Bpm": n]
        case .rate(let n): return ["Rate": n]
        }
    }
}

/// FX-60: where the size comes from; `Own` is the entry's own size.
enum EffectSizeSource: Equatable {
    case own
    case size(Int)

    var json: Any {
        switch self {
        case .own: return "Own"
        case .size(let n): return ["Size": n]
        }
    }
}

/// FX-06: the parameters of one entry; a missing field keeps the engine's default.
struct EffectParams: Decodable, Equatable {
    var size = 0.5, top = 1.0, bpm = 120.0, beats = 1.0
    /// FX-78: the engine's "Spread" or "Steps" when `beats` is not a number.
    var beatsName: String?
    /// FX-76: size and speed factor at the last position (1 when absent).
    var sizeTo = 1.0, speedTo = 1.0
    var speedSource = EffectSpeedSource.free
    var sizeSource = EffectSizeSource.own   // FX-60: absent when Own
    var spread = 0.0, phase = 0.0, width = 0.5, crossfade = 0.0
    /// FX-61: 0 is endless.
    var cycles = 0.0
    /// `Forward`, `Backward` or `Bounce`.
    var direction = "Forward"
    var wings = 1, groups = 0, blocks = 1
    var flip = false
    /// `Relative` or `Absolute`.
    var mode = "Relative"

    init() {}

    private enum CodingKeys: String, CodingKey {
        case size, top, bpm, beats, cycles, spread, phase, width, crossfade, direction, wings, groups, blocks, mode, flip
        case speedSource = "speed_source", sizeSource = "size_source", sizeTo = "size_to", speedTo = "speed_to"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        func num(_ k: CodingKeys, _ d: Double) -> Double { (try? c.decode(Double.self, forKey: k)) ?? d }
        func int(_ k: CodingKeys, _ d: Int) -> Int { (try? c.decode(Int.self, forKey: k)) ?? d }
        size = num(.size, size); top = num(.top, top); bpm = num(.bpm, bpm); beats = num(.beats, beats)
        beatsName = try? c.decode(String.self, forKey: .beats)
        sizeTo = num(.sizeTo, sizeTo); speedTo = num(.speedTo, speedTo)
        spread = num(.spread, spread); phase = num(.phase, phase); width = num(.width, width)
        crossfade = num(.crossfade, crossfade); cycles = num(.cycles, cycles)
        direction = (try? c.decode(String.self, forKey: .direction)) ?? direction
        mode = (try? c.decode(String.self, forKey: .mode)) ?? mode
        flip = (try? c.decode(Bool.self, forKey: .flip)) ?? false
        wings = int(.wings, wings); groups = int(.groups, groups); blocks = int(.blocks, blocks)
        if let text = try? c.decode(String.self, forKey: .speedSource), text == "Free" {
            speedSource = .free
        } else if let one = try? c.decode([String: Int].self, forKey: .speedSource), let (key, n) = one.first {
            speedSource = key == "Bpm" ? .bpm(n) : key == "Rate" ? .rate(n) : .free
        }
        if let one = try? c.decode([String: Int].self, forKey: .sizeSource), let (key, n) = one.first, key == "Size" { sizeSource = .size(n) }
    }
}

/// FX-90: a map entry's picture on the canvas; the engine computes it, the app only shows and sets it.
struct EffectMap: Decodable, Equatable {
    var source = "Linear", output = "Colour"
    var angle = 0.0, zoom = 1.0, crossfade = 0.0
    var centre: [Double] = [0.5, 0.5]
    var repeatCount = 1
    var colours: [EffectColour] = []
    var text = ""
    var image: Int?
    /// One `[u, v]` per member of the entry, nil without a place.
    var points: [[Double]?] = []

    private enum CodingKeys: String, CodingKey { case source, output, angle, zoom, centre, colours, crossfade, text, image, points
        case repeatCount = "repeat" }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        source = (try? c.decode(String.self, forKey: .source)) ?? source
        output = (try? c.decode(String.self, forKey: .output)) ?? output
        angle = (try? c.decode(Double.self, forKey: .angle)) ?? angle
        zoom = (try? c.decode(Double.self, forKey: .zoom)) ?? zoom
        crossfade = (try? c.decode(Double.self, forKey: .crossfade)) ?? crossfade
        centre = (try? c.decode([Double].self, forKey: .centre)) ?? centre
        repeatCount = (try? c.decode(Int.self, forKey: .repeatCount)) ?? repeatCount
        colours = (try? c.decode([EffectColour].self, forKey: .colours)) ?? []
        text = (try? c.decode(String.self, forKey: .text)) ?? ""
        image = try? c.decode(Int.self, forKey: .image)
        points = (try? c.decode([[Double]?].self, forKey: .points)) ?? []
    }
}

/// FX-33: one programmer effect entry as the engine reports it.
struct EffectEntry: Decodable, Identifiable, Equatable {
    let id: Int
    let look: String?
    let shape: EffectShape
    let attributes: [String]
    let members: [Item]
    /// FX-07: k/N per member, 0...1.
    let positions: [Double]
    let params: EffectParams
    /// FX-104: seconds of one cycle at the effective speed; nil when stopped.
    let roundS: Double?
    let palette: Int?
    let current: Bool
    /// FX-38: the `ColourMix` list, empty for other shapes.
    let colours: [EffectColour]
    /// FX-42: a Hue shift on a white base shows nothing.
    let whiteBase: Bool
    /// FX-42: a colour effect on a base with intensity 0 shows nothing.
    let dark: Bool
    /// FX-61: ran all its cycles and rests at its base.
    let finished: Bool
    /// FX-62, FX-68: "Replace" (the default) or "Add" (a layer on what acts below it).
    let stack: String
    var adds: Bool { stack == "Add" }
    /// FX-92: "Over" (the default), "Add", "Max" or "Multiply".
    let blend: String
    /// FX-111: "Adds", "Dips" or "Other"; nil when the entry cannot be a dip.
    let light: String?
    var dips: Bool { light == "Dips" }
    /// The look, else the shape; a map reads as its source ("Radial map").
    var title: String { look ?? (shape.kind == .map ? "\(shape.title) map" : shape.title) }
    /// FX-75: the steps of a `Steps` entry, and whether it is still being recorded (it does not act then).
    let steps: [EffectStep]
    let recording: Bool
    /// FX-90: set for a map entry; `unplaced` members have no point on its canvas.
    let map: EffectMap?
    let unplaced: Int

    private enum CodingKeys: String, CodingKey {
        case id, look, finished, stack, blend, light, steps, recording, map, unplaced, shape, attributes, members, positions, params, palette, current, colours, dark
        case roundS = "round_s"
        case whiteBase = "white_base"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        shape = try c.decode(EffectShape.self, forKey: .shape)
        look = try? c.decode(String.self, forKey: .look)
        attributes = (try? c.decode([String].self, forKey: .attributes)) ?? []
        members = (try? c.decode([Item].self, forKey: .members)) ?? []
        positions = (try? c.decode([Double].self, forKey: .positions)) ?? []
        params = (try? c.decode(EffectParams.self, forKey: .params)) ?? EffectParams()
        roundS = try? c.decode(Double.self, forKey: .roundS)
        palette = try? c.decode(Int.self, forKey: .palette)
        current = (try? c.decode(Bool.self, forKey: .current)) ?? false
        colours = (try? c.decode([EffectColour].self, forKey: .colours)) ?? []
        whiteBase = (try? c.decode(Bool.self, forKey: .whiteBase)) ?? false
        dark = (try? c.decode(Bool.self, forKey: .dark)) ?? false
        finished = (try? c.decode(Bool.self, forKey: .finished)) ?? false
        stack = (try? c.decode(String.self, forKey: .stack)) ?? "Replace"
        blend = (try? c.decode(String.self, forKey: .blend)) ?? "Over"
        light = try? c.decode(String.self, forKey: .light)
        steps = ((try? c.decode([Tolerant<EffectStep>].self, forKey: .steps)) ?? []).compactMap(\.value)
        recording = (try? c.decode(Bool.self, forKey: .recording)) ?? false
        map = try? c.decode(EffectMap.self, forKey: .map)
        unplaced = (try? c.decode(Int.self, forKey: .unplaced)) ?? 0
    }
}

/// FX-39: the effect a palette holds, for its pool tile.
struct PaletteEffect: Decodable, Equatable {
    let look: String?
    let shape: EffectShape

    private enum CodingKeys: String, CodingKey { case look, shape }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        look = try? c.decode(String.self, forKey: .look)
        shape = try c.decode(EffectShape.self, forKey: .shape)
    }
}
