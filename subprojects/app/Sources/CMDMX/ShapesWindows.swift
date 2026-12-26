import SwiftUI
import UniformTypeIdentifiers

// The Shapes workspace (FX-36..42): Looks, Effect, Effects. Pure rendering of the engine's effect
// state plus command sending. The curves drawn here are stills for the eye (a tile, the spread
// strip); no output is computed in the app, the engine owns every effect value.

// MARK: - Stills

/// Static pictures of the shapes. Only a drawing, never an output (the engine evaluates, FX-04).
enum ShapePicture {
    /// 0...1 over one cycle `x` in 0...1.
    static func wave(_ name: String, _ x: Double, width: Double = 0.5) -> Double {
        switch name {
        case "Sine": return 0.5 - 0.5 * cos(2 * .pi * x)
        case "Triangle": return x < 0.5 ? 2 * x : 2 - 2 * x
        case "RampUp": return x
        case "RampDown": return 1 - x
        case "Square": return x < width ? 1 : 0
        case "Pulse": return x < width ? 0.5 - 0.5 * cos(2 * .pi * x / width) : 0
        case "HalfSine": return abs(sin(.pi * x))
        case "Flicker":   // a fixed smooth wobble, cosine-eased between fixed points
            let pts = [0.8, 0.45, 0.95, 0.6, 1.0, 0.4, 0.85, 0.8]
            let f = x * Double(pts.count - 1)
            let i = min(pts.count - 2, max(0, Int(f)))
            return pts[i] + (pts[i + 1] - pts[i]) * (0.5 - 0.5 * cos(.pi * (f - Double(i))))
        case "Lightning": return (0.30..<0.33).contains(x) || (0.37..<0.40).contains(x) ? 1 : 0
        case "Burst": return x < width && (6 * x / width).truncatingRemainder(dividingBy: 1) < 0.5 ? 1 : 0
        default:   // Random: a fixed scatter
            let steps = [0.3, 0.8, 0.1, 0.6, 0.95, 0.4, 0.2, 0.7]
            return steps[min(steps.count - 1, max(0, Int(x * Double(steps.count))))]
        }
    }

    static func wavePath(_ name: String, in r: CGRect, width: Double = 0.5) -> Path {
        var p = Path()
        let n = 120
        for i in 0...n {
            let x = Double(i) / Double(n)
            let pt = CGPoint(x: r.minX + x * r.width, y: r.maxY - wave(name, x, width: width) * r.height)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        return p
    }

    /// The outline of a position path, -1...1 on both axes.
    private static func points(_ name: String) -> [CGPoint] {
        switch name {
        case "Circle":
            return (0...48).map { let t = 2 * Double.pi * Double($0) / 48; return CGPoint(x: cos(t), y: sin(t)) }
        case "Eight":
            return (0...64).map { let t = 2 * Double.pi * Double($0) / 64; return CGPoint(x: cos(t), y: sin(2 * t)) }
        case "Square": return [CGPoint(x: -1, y: -1), CGPoint(x: 1, y: -1), CGPoint(x: 1, y: 1), CGPoint(x: -1, y: 1), CGPoint(x: -1, y: -1)]
        case "Triangle": return [CGPoint(x: -1, y: 1), CGPoint(x: 1, y: 1), CGPoint(x: 0, y: -1), CGPoint(x: -1, y: 1)]
        case "LinePan": return [CGPoint(x: -1, y: 0), CGPoint(x: 1, y: 0)]
        case "Ballyhoo":
            return (0...96).map { let t = Double($0) / 96; return CGPoint(x: sin(2 * .pi * t), y: sin(6 * .pi * t)) }
        case "Spiral":
            return (0...160).map { let t = Double($0) / 160; let r = 1 - abs(2 * t - 1); return CGPoint(x: r * sin(8 * .pi * t), y: r * cos(8 * .pi * t)) }
        case "Star":   // y is screen-down, so the first corner is at the top
            return (0...5).map { let a = 4 * Double.pi / 5 * Double($0); return CGPoint(x: sin(a), y: -cos(a)) }
        case "RandomPosition":
            return [(-0.8, 0.3), (0.2, -0.7), (0.7, 0.6), (-0.4, -0.5), (0.9, -0.1), (-0.6, 0.8)].map { CGPoint(x: $0.0, y: $0.1) }
        default: return [CGPoint(x: 0, y: -1), CGPoint(x: 0, y: 1)]   // LineTilt
        }
    }

    static func outline(_ name: String, in r: CGRect) -> Path {
        let scale = min(r.width, r.height) / 2
        var p = Path()
        for (i, q) in points(name).enumerated() {
            let pt = CGPoint(x: r.midX + q.x * scale, y: r.midY + q.y * scale)
            if i == 0 { p.move(to: pt) } else { p.addLine(to: pt) }
        }
        return p
    }

    static func rainbow(_ steps: Int = 6) -> [Color] {
        (0...steps).map { Color(hue: Double($0) / Double(steps), saturation: 0.7, brightness: 0.9) }
    }

    /// The colours a colour shape is drawn with: a Mix its own list, else a hue ramp.
    static func colours(_ shape: EffectShape, _ list: [EffectColour]) -> [Color] {
        switch shape.name {
        case "ColourMix":
            let own = list.map { Color(red: $0.r, green: $0.g, blue: $0.b) }
            return own.isEmpty ? [Color(hue: 0, saturation: 0.7, brightness: 0.9), Color(hue: 0.55, saturation: 0.7, brightness: 0.9)] : own
        case "HueShift": return (0...3).map { Color(hue: 0.55 + Double($0) * 0.08, saturation: 0.7, brightness: 0.9) }
        case "Fire": return [Color(hue: 0.014, saturation: 1, brightness: 0.5), Color(hue: 0.05, saturation: 1, brightness: 0.8), Color(hue: 0.125, saturation: 1, brightness: 1)]
        case "Water": return [Color(hue: 0.64, saturation: 0.9, brightness: 0.6), Color(hue: 0.57, saturation: 0.8, brightness: 0.85), Color(hue: 0.51, saturation: 0.5, brightness: 1)]
        default: return rainbow()
        }
    }
}

/// A small still drawing of a shape: a curve for a wave, the outline for a path, a gradient (blocks
/// for Colour mix) for a colour shape.
struct ShapeIcon: View {
    @Environment(\.theme) private var t
    let shape: EffectShape
    var tint: Color?
    var colours: [EffectColour] = []

    var body: some View {
        let ink = tint ?? t.fg
        switch shape.kind {
        case .wave:
            Canvas { ctx, size in
                let r = CGRect(origin: .zero, size: size).insetBy(dx: 2, dy: 3)
                ctx.stroke(ShapePicture.wavePath(shape.name, in: r), with: .color(ink), lineWidth: 1.5)
            }
        case .path:
            Canvas { ctx, size in
                let r = CGRect(origin: .zero, size: size).insetBy(dx: 3, dy: 3)
                ctx.stroke(ShapePicture.outline(shape.name, in: r), with: .color(ink), lineWidth: 1.5)
            }
        case .steps:   // FX-75: four stepped bars
            Canvas { ctx, size in
                let r = CGRect(origin: .zero, size: size).insetBy(dx: 4, dy: 4)
                let heights: [CGFloat] = [0.4, 0.8, 0.55, 1.0]
                let w = r.width / CGFloat(heights.count)
                for (i, h) in heights.enumerated() {
                    ctx.fill(Path(CGRect(x: r.minX + CGFloat(i) * w + 1, y: r.maxY - h * r.height, width: w - 2, height: h * r.height)), with: .color(ink))
                }
            }
        case .map:   // FX-90: a small grid fading across, as the canvas
            Canvas { ctx, size in
                let r = CGRect(origin: .zero, size: size).insetBy(dx: 3, dy: 4)
                let (cols, rows) = (5, 3)
                let (w, h) = (r.width / CGFloat(cols), r.height / CGFloat(rows))
                for i in 0..<cols {
                    for j in 0..<rows {
                        let a = 0.15 + 0.85 * Double(i + j) / Double(cols + rows - 2)
                        ctx.fill(Path(CGRect(x: r.minX + CGFloat(i) * w + 0.5, y: r.minY + CGFloat(j) * h + 0.5, width: w - 1, height: h - 1)), with: .color(ink.opacity(a)))
                    }
                }
            }
        case .colour:
            let list = ShapePicture.colours(shape, colours)
            RoundedRectangle(cornerRadius: 2)
                .fill(shape.name == "ColourMix" ? AnyShapeStyle(blocks(list)) : AnyShapeStyle(LinearGradient(colors: list, startPoint: .leading, endPoint: .trailing)))
                .padding(.vertical, 5).padding(.horizontal, 2)
        }
    }

    /// Hard-edged blocks, one per colour.
    private func blocks(_ list: [Color]) -> LinearGradient {
        let n = Double(list.count)
        let stops = list.enumerated().flatMap { i, c in
            [Gradient.Stop(color: c, location: Double(i) / n), Gradient.Stop(color: c, location: Double(i + 1) / n)]
        }
        return LinearGradient(stops: stops, startPoint: .leading, endPoint: .trailing)
    }
}

/// FX-40: "¼" … "16" for the beats values the engine allows.
func beatsLabel(_ beats: Double) -> String {
    switch beats {
    case 0.25: return "¼"
    case 0.5: return "½"
    default: return String(Int(beats.rounded()))
    }
}

/// FX-99: BPM with one decimal below 100 when not whole, whole numbers above.
private func bpmText(_ v: Double) -> String {
    v >= 100 ? String(Int(v.rounded())) : numberText((v * 10).rounded() / 10)
}

/// FX-99: one reading of a speed: a path as seconds a round with its tempo beside it, else the tempo.
func speedReading(path: Bool, roundS: Double?, bpm: Double) -> (value: String, note: String?) {
    guard let s = roundS, s > 0 else { return ("stopped", nil) }
    if path { return ("\(numberText(s)) s", "\(bpmText(bpm)) BPM") }
    return ("\(bpmText(bpm)) BPM", nil)
}

extension EngineClient {
    /// FX-101: the speed or size master of this kind ("BpmMaster", "RateMaster", "SizeMaster") and number, if the show has it.
    func master(_ kind: String, _ n: Int) -> PlaybackInfo? {
        playbacks.first { $0.stored.kind == kind && $0.stored.master?.number == n }
    }

    /// FX-39 / FX-40: how an entry's speed reads in the Effects window: a followed master by name, else the reading.
    func speedLabel(_ e: EffectEntry) -> String {
        switch e.params.speedSource {
        case .bpm(let n) where master("BpmMaster", n) != nil: return "BPM \(n)"
        case .rate(let n) where master("RateMaster", n) != nil: return "Rate \(n)"
        default:
            let r = speedReading(path: e.shape.kind == .path, roundS: e.roundS, bpm: e.params.bpm)
            return [r.value, r.note].compactMap { $0 }.joined(separator: " · ")
        }
    }
}

/// UI-71: only what it holds redraws when a master's tempo changes, not the whole Effect window.
private struct WithMasters<Content: View>: View {
    @EnvironmentObject private var livePlaybacks: LivePlaybacks
    @ViewBuilder let content: () -> Content
    var body: some View { content() }
}

/// FX-100: where the Speed knob sits (x from 0, left, to 1). Only the knob's place is the app's;
/// the engine takes the seconds or the BPM.
enum SpeedTravel {
    /// Path: 0.25 * 240^x rounds a minute; the first hundredth is stopped (0 s).
    static func seconds(_ x: Double) -> Double {
        if x < 0.01 { return 0 }
        let s = 60 / (0.25 * pow(240, x))
        return s >= 10 ? (s * 10).rounded() / 10 : (s * 100).rounded() / 100
    }

    static func knob(seconds s: Double?) -> Double {
        guard let s, s > 0 else { return 0 }
        return min(1, max(0, log(60 / s / 0.25) / log(240)))
    }

    /// Every other shape: 600 * x^3 BPM.
    static func bpm(_ x: Double) -> Double {
        let b = 600 * x * x * x
        return b < 100 ? (b * 10).rounded() / 10 : b.rounded()
    }

    static func knob(bpm: Double) -> Double { min(1, cbrt(max(0, bpm) / 600)) }
}

private let groupNames = ["I": "Intensity", "P": "Position", "C": "Colour", "G": "Gobo", "B": "Beam", "E": "Effect", "S": "Shape", "FX": "FX"]

// MARK: - Looks (FX-37)

struct LooksWindow: View {
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    /// The Looks | Shapes switch (as Mix | Gels, UI-32): view state only.
    @State private var raw = false

    var body: some View {
        let catalogue = engine.effectCatalogue
        let runnable = Set(programmer.runnableLooks)
        PanelWindow(
            title: "Looks",
            info: raw ? "raw shapes" : "\(runnable.count) of \(catalogue.looks.count) fit",
            accessory: {
                HStack(spacing: 2) {
                    Button("Looks") { raw = false }.buttonStyle(ModeButton(on: !raw))
                    Button("Shapes") { raw = true }.buttonStyle(ModeButton(on: raw))
                    Button("Add layer") { ui.addLayer.toggle() }.buttonStyle(ModeButton(on: ui.addLayer))   // FX-68
                }
            }
        ) {
            ScrollView {
                VStack(alignment: .leading, spacing: 8) {
                    if raw {   // (the Steps section below is shown in both modes)
                        rawRow("Wave", catalogue.wave.map { EffectShape(.wave, $0) }, "I")
                        rawRow("Path", catalogue.path.map { EffectShape(.path, $0) }, "P")
                        rawRow("Colour", catalogue.colour.map { EffectShape(.colour, $0) }, "C")
                        rawRow("Pixel", catalogue.map, "Pixel")   // FX-90
                    } else {
                        // IPCGBES order; only the groups that have looks.
                        ForEach(attributeGroupOrder.filter { g in catalogue.looks.contains { $0.group == g } }, id: \.self) { group in
                            section(groupNames[group] ?? group, group) {
                                ForEach(catalogue.looks.filter { $0.group == group }) { look in
                                    tile(look.name, look.shape, group, dimmed: !runnable.contains(look.id)) { engine.applyLook(look.name, add: ui.addLayer); engine.setEffectWheels(true) }
                                }
                            }
                        }
                        if catalogue.looks.contains(where: { $0.group == "Pixel" }) {   // FX-90: after Beam, a map's looks
                            section("Pixel", "Pixel") {
                                ForEach(catalogue.looks.filter { $0.group == "Pixel" }) { look in
                                    tile(look.name, look.shape, "Pixel", dimmed: !runnable.contains(look.id)) { engine.applyLook(look.name, add: ui.addLayer); engine.setEffectWheels(true) }
                                }
                            }
                        }
                    }
                    // FX-75: starts recording a step effect, in both modes.
                    section("Steps", "FX") {
                        tile("Step effect", EffectShape(.steps, "Steps"), "FX", dimmed: false) {
                            engine.effectSteps("add"); engine.setEffectWheels(true); ui.selectedStep = nil
                        }
                    }
                }
                .padding(6)
            }
        }
    }

    private func rawRow(_ title: String, _ shapes: [EffectShape], _ group: String) -> some View {
        section(title, group) {
            // A wave on the raw switch drives Dimmer: no attribute is sent (FX-14).
            ForEach(shapes, id: \.self) { shape in
                tile(shape.title, shape, group, dimmed: false) { engine.applyShape(shape, add: ui.addLayer) }
            }
        }
    }

    private func section<C: View>(_ title: String, _ group: String, @ViewBuilder _ content: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(title.uppercased()).font(Typo.legend(11, .semibold)).tracking(1.1).foregroundStyle(t.fg2)
            Rectangle().fill(Theme.groupHue(group)).frame(height: 1)
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 84), spacing: 2)], spacing: 2) { content() }
        }
    }

    private func tile(_ name: String, _ shape: EffectShape, _ group: String, dimmed: Bool, action: @escaping () -> Void) -> some View {
        let hue = Theme.groupHue(group)
        return Button(action: action) {
            VStack(spacing: 2) {
                ShapeIcon(shape: shape, tint: hue).frame(height: 30)
                Text(name).font(Typo.legend(11)).foregroundStyle(t.fg).lineLimit(1).minimumScaleFactor(0.7)
            }
            .padding(.horizontal, 4).padding(.top, 5).padding(.bottom, 4)
            .frame(maxWidth: .infinity)
            .background(t.surf)
            .overlay(alignment: .top) { Rectangle().fill(hue).frame(height: 2) }
            .overlay(Rectangle().strokeBorder(t.line, lineWidth: 1))
            .clipShape(RoundedRectangle(cornerRadius: radius))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .opacity(dimmed ? 0.35 : 1)   // FX-31: no target can run it; a tap still gets the engine's reason
    }
}

// MARK: - Controls of the editor

/// A larger variant of `ModeButton` for the editor's chips.
private struct ChipStyle: ButtonStyle {
    @Environment(\.theme) private var t
    let on: Bool
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(Typo.mono(11))
            .foregroundStyle(on ? t.bg : t.fg2)
            .padding(.horizontal, 7).frame(minWidth: 26, minHeight: 22)
            .background(RoundedRectangle(cornerRadius: radius).fill(on ? t.fg : Color.clear))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

private struct Chips<T: Equatable>: View {
    let items: [(String, T)]
    let selected: T?
    let pick: (T) -> Void
    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                Button(item.0) { pick(item.1) }.buttonStyle(ChipStyle(on: selected == item.1))
            }
        }
    }
}

/// Title, readout and a slider. Sends on every change (the engine coalesces undo per parameter,
/// FX-34); while dragging, the slider shows its own value so the echo cannot make it jump.
private struct FxSlider: View {
    @Environment(\.theme) private var t
    let title: String
    let value: Double
    let range: ClosedRange<Double>
    let readout: (Double) -> String
    /// false: send once, when the drag ends (for edits that do not coalesce in undo, FX-72).
    var live = true
    let set: (Double) -> Void
    @State private var drag: Double?

    var body: some View {
        let v = drag ?? value
        VStack(alignment: .leading, spacing: 1) {
            HStack {
                Text(title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Text(readout(v)).font(Typo.mono(Typo.body)).foregroundStyle(t.fg)
            }
            DragSlider(value: value, range: range, live: live, drag: $drag, set: set)
        }
    }
}

/// The slider itself: sends while dragging (or once, at the end) and shows its own value meanwhile.
private struct DragSlider: View {
    let value: Double
    let range: ClosedRange<Double>
    var live = true
    @Binding var drag: Double?
    let set: (Double) -> Void

    var body: some View {
        Slider(value: Binding(get: { drag ?? value }, set: { drag = $0; if live { set($0) } }), in: range) { editing in
            if !editing { if !live, let d = drag { set(d) }; drag = nil }
        }
    }
}

/// FX-99: one of the three big controls: title, slider, number field, unit and reading.
private struct BigControl<Extra: View>: View {
    @Environment(\.theme) private var t
    let title: String
    let number: Double
    let numberRange: ClosedRange<Double>
    let unit: String
    let knob: Double
    let knobRange: ClosedRange<Double>
    let typed: (Double) -> Void
    let slid: (Double) -> Void
    /// FX-101: false greys the field and the slider (a followed master); `extra` stays live.
    var live = true
    /// Speed's reading is long, so its slider has a row of its own.
    var ownRow = false
    @ViewBuilder let extra: Extra
    @State private var drag: Double?

    private var slider: some View { DragSlider(value: knob, range: knobRange, drag: $drag, set: slid).disabled(!live) }

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 8) {
                Text(title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2).frame(minWidth: 44, alignment: .leading)
                if ownRow { Spacer(minLength: 4) } else { slider }
                NumberField(value: number, range: numberRange, set: typed).disabled(!live)
                Text(unit).font(Typo.mono(Typo.small)).foregroundStyle(t.fg2).lineLimit(1).minimumScaleFactor(0.7)
                extra
            }
            if ownRow { slider }
        }
    }
}

/// Up to two decimals, trailing zeros trimmed (FX-61).
private func numberText(_ v: Double) -> String {
    v.rounded() == v ? String(Int(v)) : String(format: "%.2f", v).replacingOccurrences(of: #"\.?0+$"#, with: "", options: .regularExpression)
}

/// A typed number, clamped to `range`: sent on Return or when the field is left with a changed text
/// (FX-99); Esc puts the value back (UI-44).
private struct NumberField: View {
    @Environment(\.theme) private var t
    @Environment(\.isEnabled) private var enabled
    let value: Double
    let range: ClosedRange<Double>
    var zeroEmpty = false
    let set: (Double) -> Void
    @Environment(UIState.self) private var ui
    @State private var text = ""
    @State private var held = ""   // what the engine holds now, for the look back below
    @State private var sent = 0
    @FocusState private var focused: Bool

    // CYC-05 (FX-61): zeroEmpty shows 0 (endless) as an empty field.
    private func format(_ v: Double) -> String { zeroEmpty && v == 0 ? "" : numberText(v) }

    var body: some View {
        TextField("", text: $text)
            .textFieldStyle(.plain).numberEntry().font(Typo.mono(16, .medium)).multilineTextAlignment(.trailing)
            .focused($focused)
            .padding(.horizontal, 6).frame(width: 64, height: 26)
            .background(RoundedRectangle(cornerRadius: radius).fill(t.field))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(focused ? t.blue : t.line2, lineWidth: 1))
            .opacity(enabled ? 1 : t.disabled)
            .onAppear { text = format(value); held = text }
            .onChange(of: value) { old, v in
                held = format(v)
                // CYC-05 (FX-61): a focused field still follows the engine unless the user typed something.
                if !focused || text == format(old) { text = held }
            }
            .onChange(of: focused) { _, now in if !now { if ui.fieldEscaped { text = format(value) } else { send() } } }   // UI-44
            .onSubmit(send)
            .task(id: sent) {   // UI-52: half a second later the field shows what the engine holds
                guard sent > 0 else { return }
                let typed = text
                try? await Task.sleep(nanoseconds: 500_000_000)
                if !Task.isCancelled, text == typed { text = held }
            }
    }

    private func send() {
        guard text != format(value), let v = Double(text.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")) else {
            text = format(value)
            return
        }
        // The engine answers later, so show what was sent, not the old value.
        let clamped = min(range.upperBound, max(range.lowerBound, v))
        set(clamped)
        text = format(clamped)
        sent += 1
    }
}

private struct StepRow: View {
    @Environment(\.theme) private var t
    let title: String
    let text: String
    let dec: () -> Void
    let inc: () -> Void
    var body: some View {
        HStack(spacing: 4) {
            Text(title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
            Spacer()
            Button("−", action: dec).buttonStyle(ChipStyle(on: false))
            Text(text).font(Typo.mono(Typo.body)).frame(minWidth: 40)
            Button("+", action: inc).buttonStyle(ChipStyle(on: false))
        }
    }
}

// MARK: - Effect editor (FX-38, FX-42)

struct EffectWindow: View {
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @State private var more = false
    @State private var followsOpen = false

    var body: some View {
        let entry = programmer.currentEffect
        PanelWindow(
            title: "Effect",
            info: entry.map { "\($0.members.count) fixtures" } ?? "",
            accessory: {
                if let entry {
                    HStack(spacing: 4) {
                        ShapeIcon(shape: entry.shape, tint: Theme.groupHue(engine.effectCatalogue.group(look: entry.look, shape: entry.shape)), colours: entry.colours)
                            .frame(width: 30, height: 16)
                        Text(entry.title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg)
                    }
                }
            }
        ) {
            if let entry {
                ScrollView { editor(entry).padding(10) }
            } else {
                Text("Tap a look to start an effect").font(Typo.ui(Typo.body)).foregroundStyle(t.fg3)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
    }

    /// FX-81: a percent field for the factor at the last position (`size_to` / `speed_to`).
    private func spreadRow(_ title: String, _ value: Double, _ range: ClosedRange<Double>, _ key: String, _ help: String) -> some View {
        HStack(spacing: 8) {
            Text(title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
            Spacer()
            NumberField(value: value, range: range) { engine.setEffect(key, $0 / 100) }
            Text("%").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
        }
        .help(help)
    }

    private func editor(_ e: EffectEntry) -> some View {
        let p = e.params
        let mix = e.shape == EffectShape(.colour, "ColourMix")
        let square = e.shape.kind == .wave && ["Square", "Pulse", "Burst"].contains(e.shape.name)   // the shapes with a width
        let cat = engine.effectCatalogue
        let kindShapes = (e.shape.kind == .wave ? cat.wave : e.shape.kind == .path ? cat.path : e.shape.kind == .colour ? cat.colour : []).map { EffectShape(e.shape.kind, $0) }
        // FX-99, FX-101: the three controls and the Follows line top every kind; the list replaces the rest.
        // `.id`: a number half typed never goes to another effect.
        return VStack(alignment: .leading, spacing: 12) {
            topControls(e)
            WithMasters { followsLine(e) }
            warnings(e)
            if followsOpen {
                WithMasters { followsList(e) }
            } else if let m = e.map {
                mapEditor(e, m)   // FX-90
            } else {
                shapeEditor(e, p: p, mix: mix, square: square, cat: cat, kindShapes: kindShapes)
            }
        }
        .id(e.id)
    }

    private func shapeEditor(_ e: EffectEntry, p: EffectParams, mix: Bool, square: Bool, cat: EffectCatalogue, kindShapes: [EffectShape]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            if e.shape.kind == .steps { stepsEditor(e) }   // FX-75
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 44), spacing: 2)], spacing: 2) {   // FX-53: another form of the same kind
                ForEach(kindShapes, id: \.self) { s in
                    Button { engine.setEffect("shape", s.json) } label: {
                        ShapeIcon(shape: s, tint: Theme.groupHue(cat.group(look: nil, shape: s)), colours: e.colours).frame(width: 28, height: 16)
                    }
                    .buttonStyle(ChipStyle(on: s == e.shape)).help(s.title)
                }
            }
            spreadRow("Size →", p.sizeTo * 100, 0...200, "size_to", "Size at the last position")   // FX-81
            spreadRow("Speed →", p.speedTo * 100, 25...400, "speed_to", "Speed at the last position")   // FX-81

            VStack(alignment: .leading, spacing: 4) {   // Spread
                HStack(spacing: 6) {
                    Chips(items: [0, 90, 180, 360].map { ("\($0)°", Double($0)) }, selected: p.spread) { engine.setEffect("spread", $0) }
                    Spacer()
                    Text("Every n").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
                    groupsStepper(p.groups)
                }
                SpreadStrip(entry: e).frame(height: 56)   // FX-42
            }

            Button { more.toggle() } label: {
                Text(more ? "▾ More" : "▸ More").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
            }
            .buttonStyle(.plain)
            if more { moreControls(e, mix: mix, square: square) }
        }
    }

    // MARK: The three controls (FX-99, FX-100)

    private func topControls(_ e: EffectEntry) -> some View {
        let p = e.params
        return VStack(alignment: .leading, spacing: 8) {
            WithMasters { speedControl(e) }
            BigControl(title: "Size", number: p.size * 100, numberRange: 0...100, unit: "%", knob: p.size, knobRange: 0...1,
                       typed: { engine.setEffect("size", $0 / 100) }, slid: { engine.setEffect("size", ($0 * 100).rounded() / 100) }) { EmptyView() }
            if let m = e.map {
                degreesControl("Angle", m.angle, 0...360, "angle")
            } else {
                degreesControl("Spread", p.spread, 0...1440, "spread")
            }
        }
    }

    private func degreesControl(_ title: String, _ value: Double, _ range: ClosedRange<Double>, _ key: String) -> some View {
        BigControl(title: title, number: value, numberRange: range, unit: "°", knob: value, knobRange: range,
                   typed: { engine.setEffect(key, $0) }, slid: { engine.setEffect(key, $0.rounded()) }) { EmptyView() }
    }

    private func speedControl(_ e: EffectEntry) -> some View {
        let path = e.shape.kind == .path
        // FX-101: a followed BPM master that exists sets the tempo; its number and tempo show, greyed.
        var followed: (n: Int, bpm: Double)?
        if case .bpm(let n) = e.params.speedSource, let m = engine.master("BpmMaster", n) { followed = (n, m.live.bpm ?? 0) }
        let bpm = followed?.bpm ?? e.params.bpm
        var reading: String
        if path {
            let r = speedReading(path: true, roundS: e.roundS, bpm: bpm)
            reading = r.note.map { "s a round · \($0)" } ?? r.value
        } else {
            reading = e.roundS.map { "BPM · \(numberText($0)) s a cycle" } ?? "stopped"
        }
        if let followed { reading += " · follows BPM \(followed.n)" }
        return BigControl(
            title: "Speed",
            number: path ? (e.roundS ?? 0) : bpm,
            numberRange: path ? 0...86400 : 0...600,
            unit: reading,
            knob: path ? SpeedTravel.knob(seconds: e.roundS) : SpeedTravel.knob(bpm: bpm),
            knobRange: 0...1,
            typed: { engine.setEffect(path ? "round_s" : "bpm", $0) },
            slid: { engine.setEffect(path ? "round_s" : "bpm", path ? SpeedTravel.seconds($0) : SpeedTravel.bpm($0)) },
            live: followed == nil,
            ownRow: true
        ) {
            // Tap stays live while following: it taps the master (FX-10).
            Button("Tap") { ui.learnOrRun("effect tap", engine) { engine.tapEffect() } }.buttonStyle(FlatButton())
        }
    }

    // MARK: Follows (FX-101)

    private func followsLine(_ e: EffectEntry) -> some View {
        Button { followsOpen.toggle() } label: {
            HStack(spacing: 5) {
                Text("Follows:").foregroundStyle(t.fg2)
                switch e.params.speedSource {
                case .free: Text("own tempo")
                case .bpm(let n): masterText("BpmMaster", n, "BPM", missing: "own tempo")
                case .rate(let n): masterText("RateMaster", n, "Rate", missing: "own tempo")
                }
                Text("·").foregroundStyle(t.fg2)
                switch e.params.sizeSource {
                case .own: Text("own size")
                case .size(let n): masterText("SizeMaster", n, "Size", missing: "own size")
                }
                Spacer(minLength: 4)
                Image(systemName: followsOpen ? "chevron.down" : "chevron.right").foregroundStyle(t.fg2)
            }
            .font(Typo.mono(Typo.body)).foregroundStyle(t.fg).lineLimit(1)
            .padding(.horizontal, 8).frame(maxWidth: .infinity, minHeight: 28)
            .background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// "BPM 1, Drums, 96 BPM", "Rate 1, Name, 50 %", "Size 2, 50 %", or what counts when it is not there.
    /// Rate and size levels tick every frame, so they are drawn by a `LiveLabel` (UI-71).
    @ViewBuilder private func masterText(_ kind: String, _ n: Int, _ word: String, missing: String) -> some View {
        if let m = engine.master(kind, n) {
            let name = m.stored.legend.isEmpty ? "\(word) \(n)" : "\(word) \(n), \(m.stored.legend)"
            if kind == "BpmMaster" {
                Text(verbatim: "\(name), \(bpmText(m.live.bpm ?? 0)) BPM")
            } else {
                let scale = Double(m.stored.master?.rateScale ?? 100) / 100
                let isRate = kind == "RateMaster"
                LiveLabel(tick: engine.livePlaybacks.tick(m.id), text: { "\(name), \(percent(isRate ? $0.level * scale : $0.size ?? 0))" },
                          size: Typo.body, color: t.fg, sample: "\(name), 200 %")
            }
        } else {
            Text(verbatim: "\(word) \(n), not there: \(missing)")
        }
    }

    private func followsList(_ e: EffectEntry) -> some View {
        let p = e.params
        let tempos: [(String, String, Int, EffectSpeedSource)] = (1...8).map { ("BpmMaster", "BPM", $0, .bpm($0)) }
            + (1...4).map { ("RateMaster", "Rate", $0, .rate($0)) }
        let there = tempos.filter { engine.master($0.0, $0.2) != nil }
        let gone = tempos.filter { engine.master($0.0, $0.2) == nil }
        let sizes = Array(1...4)
        let sized = sizes.filter { engine.master("SizeMaster", $0) != nil } + sizes.filter { engine.master("SizeMaster", $0) == nil }
        return VStack(alignment: .leading, spacing: 2) {
            listTitle("Tempo")
            choiceRow(p.speedSource == .free, { engine.setEffect("speed_source", EffectSpeedSource.free.json) }) { Text("own tempo") }
            ForEach(Array((there + gone).enumerated()), id: \.offset) { _, item in
                choiceRow(p.speedSource == item.3, { engine.setEffect("speed_source", item.3.json) }) {
                    listMaster(item.0, item.2, item.1)
                }
            }
            listTitle("Size")
            choiceRow(p.sizeSource == .own, { engine.setEffect("size_source", EffectSizeSource.own.json) }) { Text("own size") }
            ForEach(sized, id: \.self) { n in
                choiceRow(p.sizeSource == .size(n), { engine.setEffect("size_source", EffectSizeSource.size(n).json) }) {
                    listMaster("SizeMaster", n, "Size")
                }
            }
            listTitle("Beats")
            beatsChips(e)
        }
    }

    @ViewBuilder private func listMaster(_ kind: String, _ n: Int, _ word: String) -> some View {
        if engine.master(kind, n) != nil {
            masterText(kind, n, word, missing: "")
        } else {
            Text(verbatim: "\(word) \(n)").foregroundStyle(t.fg3)
        }
    }

    private func listTitle(_ title: String) -> some View {
        Text(title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2).padding(.top, 6)
    }

    private func choiceRow<C: View>(_ on: Bool, _ pick: @escaping () -> Void, @ViewBuilder _ label: () -> C) -> some View {
        Button(action: pick) {
            HStack {
                label()
                Spacer(minLength: 4)
                if on { Image(systemName: "checkmark").foregroundStyle(t.blue) }
            }
            .font(Typo.mono(Typo.body)).foregroundStyle(t.fg).lineLimit(1)
            .padding(.horizontal, 8).frame(maxWidth: .infinity, minHeight: 24)
            .background(t.surf)
            .overlay(Rectangle().strokeBorder(on ? t.blue : t.line, lineWidth: on ? 2 : hairline))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    /// FX-06, FX-78: numbers or the names "Spread" / "Steps" (keys: the number as text, or the name).
    private func beatsChips(_ e: EffectEntry) -> some View {
        let named = e.shape.kind == .map ? [] : ["Spread"] + (e.shape.kind == .steps ? ["Steps"] : [])
        let items = [0.25, 0.5, 1, 2, 4, 8, 16].map { (beatsLabel($0), String($0)) } + named.map { ($0, $0) }
        return FlowChips(items: items, selected: e.params.beatsName ?? String(e.params.beats)) { key in
            if let n = Double(key) { engine.setEffect("beats", n) } else { engine.setEffect("beats", key) }
        }
    }

    /// FX-42, FX-90: why this effect shows nothing, or not on every fixture.
    @ViewBuilder private func warnings(_ e: EffectEntry) -> some View {
        if e.whiteBase {
            Text("The base colour is white: Hue shift shows nothing").font(Typo.ui(Typo.body)).foregroundStyle(t.amber)
        }
        if e.dark {
            Text("Intensity is 0: this effect shows nothing").font(Typo.ui(Typo.body)).foregroundStyle(t.amber)
        }
        if e.map != nil, e.unplaced > 0 {
            Text(e.unplaced == 1 ? "1 fixture has no place on the plan" : "\(e.unplaced) fixtures have no place on the plan")
                .font(Typo.ui(Typo.body)).foregroundStyle(t.amber)
        }
    }

    // MARK: Map (FX-90)

    private static let mapSources = ["Linear", "Radial", "Sweep", "Noise", "Text", "Image"]

    /// FX-82: a map has no positions, spread, wings, groups, blocks, flip, phase or size/speed ramps.
    private func mapEditor(_ e: EffectEntry, _ m: EffectMap) -> some View {
        let cat = engine.effectCatalogue.map.map(\.name)
        let sources = cat.isEmpty ? Self.mapSources : cat
        return VStack(alignment: .leading, spacing: 12) {
            VStack(alignment: .leading, spacing: 4) {
                Text("Source").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                FlowChips(items: sources.map { ($0, $0) }, selected: m.source) { engine.setEffect("source", $0) }
                if m.source == "Image" { imagePicker(m) }
                if m.source == "Text" { MapTextField(text: m.text) { engine.setEffect("text", $0) } }
            }
            HStack {
                Text("Output").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Chips(items: ["Colour", "Dimmer", "Both"].map { ($0, $0) }, selected: m.output) { engine.setEffect("output", $0) }
            }
            HStack {   // FX-68
                Text("Stack").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Chips(items: [("Replace", "Replace"), ("Add", "Add")], selected: e.stack) { engine.setEffect("stack", $0) }
            }
            blendRow(e)   // FX-92: a map is absolute, never a path
            FxSlider(title: "Zoom", value: m.zoom * 100, range: 10...1000, readout: { "\(Int($0.rounded())) %" }) { engine.setEffect("zoom", $0 / 100) }
            FxSlider(title: "Repeat", value: Double(m.repeatCount), range: 1...16, readout: { String(Int($0.rounded())) }) { engine.setEffect("repeat", Int($0.rounded())) }
            FxSlider(title: "Crossfade", value: m.crossfade, range: 0...1, readout: percent) { engine.setEffect("crossfade", $0) }
            colourList(e.colours)
            MapCanvas(map: m) { engine.setEffect("centre", [$0, $1]) }
        }
    }

    /// FX-84: the library's stills as thumbnails, and Import….
    private func imagePicker(_ m: EffectMap) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    ForEach(engine.stills) { img in
                        Button { engine.setEffect("image", img.id) } label: {
                            VStack(spacing: 1) {
                                ImageThumb(image: img).frame(width: 40, height: 40)
                                Text(img.name).font(Typo.mono(Typo.small)).lineLimit(1).frame(width: 44)
                            }
                        }
                        .buttonStyle(ChipStyle(on: m.image == img.id))
                        .mediaMenu(img, stillsOnly: true)
                    }
                }
            }
            Button("Import…") { importMedia(engine, stillsOnly: true) }.buttonStyle(FlatButton())
                .disabled(engine.mac1 != nil).help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
        }
        // MED-09: a still dragged from the Media window is the effect's image.
        .onDrop(of: [.plainText], isTargeted: nil) { providers in
            takeContent(providers) { c in
                if c["kind"] as? String == "Generator", c["source"] as? String == "Image",
                   let id = (c["map"] as? [String: Any])?["image"] as? Int { engine.setEffect("image", id) }
            }
        }
    }

    // MARK: Steps (FX-75)

    /// A short reading of a step: the first attribute's value and "+n" for the others.
    @ViewBuilder private func stepCell(_ s: EffectStep) -> some View {
        let keys = s.values.keys.sorted()
        if let first = keys.first, let v = s.values[first] {
            HStack(spacing: 2) {
                switch v {
                case .colour(let c):
                    RoundedRectangle(cornerRadius: 2).fill(Color(red: c.r, green: c.g, blue: c.b)).frame(width: 22, height: 14)
                case .level(let n):
                    Text(percent(n)).font(Typo.mono(Typo.small)).foregroundStyle(t.fg)
                case .palette(let id, _):
                    let p = engine.palettes.first { $0.id == id }
                    Text(p.map { $0.legend.isEmpty ? "P\($0.number)" : $0.legend } ?? "P?").font(Typo.mono(Typo.small)).foregroundStyle(t.fg).lineLimit(1).minimumScaleFactor(0.6)
                }
                if keys.count > 1 { Text("+\(keys.count - 1)").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2) }
            }
        } else {
            Text("–").font(Typo.mono(Typo.small)).foregroundStyle(t.fg3)
        }
    }

    /// The strip's cell width; the drag counts whole cells of it (plus the 4 pt spacing).
    private let stepWidth: CGFloat = 64

    private func stepsEditor(_ e: EffectEntry) -> some View {
        let n = e.steps.count
        let sel: Int? = n == 0 ? nil : min(ui.selectedStep ?? n - 1, n - 1)   // the last step by default, as Update step
        return VStack(alignment: .leading, spacing: 8) {
            if e.recording {
                Text("Recording: the effect runs after Finish").font(Typo.ui(Typo.body)).foregroundStyle(t.amber)
            }
            if n == 0 {
                Text("No steps yet").font(Typo.ui(Typo.body)).foregroundStyle(t.fg3)
            }
            ScrollView(.horizontal) {
                HStack(spacing: 4) {
                    ForEach(Array(e.steps.enumerated()), id: \.offset) { i, s in
                        VStack(spacing: 3) {
                            Text(String(i + 1)).font(Typo.mono(Typo.small, .semibold)).foregroundStyle(t.fg2)
                            stepCell(s)
                        }
                        .frame(width: stepWidth, height: 40)
                        .background(t.surf)
                        .overlay(Rectangle().strokeBorder(i == sel ? t.blue : t.line, lineWidth: i == sel ? 2 : 1))
                        .clipShape(RoundedRectangle(cornerRadius: radius))
                        .contentShape(Rectangle())
                        .onTapGesture { ui.selectedStep = i }
                        // FX-75: a sideways drag reorders by whole cells, a vertical swipe removes.
                        .highPriorityGesture(DragGesture(minimumDistance: 20).onEnded { g in
                            let (dx, dy) = (g.translation.width, g.translation.height)
                            if abs(dy) > 40, abs(dy) > abs(dx) {
                                engine.effectSteps("remove", ["index": i])
                            } else if abs(dx) > abs(dy) {
                                let to = min(n - 1, max(0, i + Int((dx / (stepWidth + 4)).rounded())))
                                if to != i { ui.selectedStep = to; engine.effectSteps("move", ["index": i, "to": to]) }
                            }
                        })
                        .contextMenu { Button("Remove") { engine.effectSteps("remove", ["index": i]) } }
                    }
                }
            }
            if let i = sel {
                let s = e.steps[i]
                HStack(spacing: 4) {   // the accessible path to reorder and remove
                    Text("Step \(i + 1)").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                    Spacer()
                    Button("◂") { ui.selectedStep = i - 1; engine.effectSteps("move", ["index": i, "to": i - 1]) }
                        .buttonStyle(ChipStyle(on: false)).disabled(i == 0)
                    Button("▸") { ui.selectedStep = i + 1; engine.effectSteps("move", ["index": i, "to": i + 1]) }
                        .buttonStyle(ChipStyle(on: false)).disabled(i == n - 1)
                    Button("Insert") { engine.effectSteps("insert", ["index": i]) }.buttonStyle(ChipStyle(on: false))
                    Button("×") { engine.effectSteps("remove", ["index": i]) }.buttonStyle(ChipStyle(on: false))
                }
                StepRow(title: "Time", text: String(s.time), dec: { engine.effectSteps("set", ["index": i, "time": max(1, s.time - 1)]) },
                        inc: { engine.effectSteps("set", ["index": i, "time": min(16, s.time + 1)]) })
                FxSlider(title: "Fade", value: s.fade, range: 0...1, readout: percent, live: false) { engine.effectSteps("set", ["index": i, "fade": $0]) }
                HStack {
                    Text("Ease").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                    Spacer()
                    Chips(items: ["Linear", "Smooth", "In", "Out"].map { ($0, $0) }, selected: s.ease) { engine.effectSteps("set", ["index": i, "ease": $0]) }
                }
            }
        }
    }

    /// FX-06: groups is 0 (off) or 2...32.
    private func groupsStepper(_ g: Int) -> some View {
        HStack(spacing: 4) {
            Button("−") { engine.setEffect("groups", g <= 2 ? 0 : g - 1) }.buttonStyle(ChipStyle(on: false))
            Text(g == 0 ? "off" : String(g)).font(Typo.mono(Typo.body)).frame(minWidth: 30)
            Button("+") { engine.setEffect("groups", g == 0 ? 2 : min(32, g + 1)) }.buttonStyle(ChipStyle(on: false))
        }
    }

    /// FX-92: how an absolute entry joins the layers below it.
    private func blendRow(_ e: EffectEntry) -> some View {
        HStack {
            Text("Blend").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
            Spacer()
            Chips(items: [("Over", "Over"), ("Add", "Add"), ("Max", "Max"), ("Multiply", "Multiply")], selected: e.blend) { engine.setEffect("blend", $0) }
        }
    }

    /// "No control the shape does not use is shown" (FX-38).
    @ViewBuilder private func moreControls(_ e: EffectEntry, mix: Bool, square: Bool) -> some View {
        let p = e.params
        VStack(alignment: .leading, spacing: 10) {
            HStack {   // FX-68
                Text("Stack").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Chips(items: [("Replace", "Replace"), ("Add", "Add")], selected: e.stack) { engine.setEffect("stack", $0) }
            }
            if p.mode == "Absolute", e.shape.kind != .path, e.shape != EffectShape(.colour, "HueShift") {   // FX-92
                blendRow(e)
            }
            HStack {
                Text("Direction").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Chips(items: [("→", "Forward"), ("←", "Backward"), ("↔", "Bounce")], selected: p.direction) { engine.setEffect("direction", $0) }
            }
            HStack(spacing: 8) {   // FX-61
                Text("Cycles").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Button("∞") { engine.setEffect("cycles", 0.0) }.buttonStyle(ChipStyle(on: p.cycles == 0))
                NumberField(value: p.cycles, range: 0.1...1000, zeroEmpty: true) { engine.setEffect("cycles", $0) }
            }
            FxSlider(title: "Phase", value: p.phase, range: 0...360, readout: { "\(Int($0.rounded()))°" }) { engine.setEffect("phase", $0) }
            StepRow(title: "Wings", text: String(p.wings), dec: { engine.setEffect("wings", max(1, p.wings - 1)) },
                    inc: { engine.setEffect("wings", min(8, p.wings + 1)) })
            HStack {
                Text("Flip").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Button(p.flip ? "On" : "Off") { engine.setEffect("flip", !p.flip) }.buttonStyle(ChipStyle(on: p.flip))
            }
            StepRow(title: "Groups", text: p.groups == 0 ? "off" : String(p.groups),
                    dec: { engine.setEffect("groups", p.groups <= 2 ? 0 : p.groups - 1) },
                    inc: { engine.setEffect("groups", p.groups == 0 ? 2 : min(32, p.groups + 1)) })
            StepRow(title: "Blocks", text: String(p.blocks), dec: { engine.setEffect("blocks", max(1, p.blocks - 1)) },
                    inc: { engine.setEffect("blocks", min(32, p.blocks + 1)) })
            HStack {
                Text("Order").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                ForEach(["Reverse", "Shuffle", "Sort"], id: \.self) { op in
                    Button(op) { engine.setEffect("order", op) }.buttonStyle(ChipStyle(on: false))
                }
            }
            HStack {
                Text("Mode").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
                Spacer()
                Chips(items: [("Rel", "Relative"), ("Abs", "Absolute")], selected: p.mode) { engine.setEffect("mode", $0) }
            }
            if p.mode == "Absolute" {
                FxSlider(title: "Top", value: p.top, range: 0...1, readout: percent) { engine.setEffect("top", $0) }
            }
            if square {
                FxSlider(title: "Width", value: p.width, range: 0.01...1, readout: percent) { engine.setEffect("width", $0) }
            }
            if mix {
                FxSlider(title: "Crossfade", value: p.crossfade, range: 0...1, readout: percent) { engine.setEffect("crossfade", $0) }
                colourList(e.colours)
            }
        }
    }

    /// FX-38: the ColourMix list (2...8, FX-03). Every change sends the whole list. Adding takes the
    /// programmer's current colour; adding from a Colours palette is not offered (the app does not
    /// hold the palettes' values).
    private func colourList(_ list: [EffectColour]) -> some View {
        let send = { (new: [EffectColour]) in engine.setEffect("colours", new.map(\.json)) }
        return VStack(alignment: .leading, spacing: 4) {
            Text("Colours").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg2)
            ScrollView(.horizontal) {
                HStack(spacing: 6) {
                    ForEach(Array(list.enumerated()), id: \.offset) { i, c in
                        VStack(spacing: 2) {
                            RoundedRectangle(cornerRadius: radius).fill(Color(red: c.r, green: c.g, blue: c.b))
                                .frame(width: 34, height: 26)
                                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, lineWidth: 1))
                            HStack(spacing: 1) {
                                Button("◂") { var l = list; l.swapAt(i, i - 1); send(l) }
                                    .buttonStyle(ChipStyle(on: false)).disabled(i == 0)
                                Button("×") { var l = list; l.remove(at: i); send(l) }
                                    .buttonStyle(ChipStyle(on: false)).disabled(list.count <= 2)
                                Button("▸") { var l = list; l.swapAt(i, i + 1); send(l) }
                                    .buttonStyle(ChipStyle(on: false)).disabled(i == list.count - 1)
                            }
                        }
                    }
                }
            }
            Button("Add current colour") {
                if let c = engine.programmer.colour { send(list + [EffectColour(r: c.r, g: c.g, b: c.b)]) }
            }
            .buttonStyle(FlatButton())
            .disabled(programmer.colour == nil || list.count >= 8)
        }
    }
}

/// A text of 1...64 characters, sent with Return.
private struct MapTextField: View {
    @Environment(\.theme) private var t
    let text: String
    let set: (String) -> Void
    @State private var draft = ""
    var body: some View {
        TextField("Text", text: $draft).textFieldStyle(.roundedBorder).font(Typo.mono(Typo.body))
            .onAppear { draft = text }
            .onChange(of: text) { _, v in draft = v }
            .onSubmit {
                let v = String(draft.prefix(64))
                if v.isEmpty { draft = text } else { set(v) }
            }
    }
}

/// The library entry's PNG thumbnail; only drawn while the Image source is picked.
private struct ImageThumb: View {
    let image: MediaInfo
    var body: some View {
        if let ns = image.thumbnail.flatMap({ Data(base64Encoded: $0) }).flatMap(NSImage.init(data:)) {
            Image(nsImage: ns).resizable().interpolation(.none).aspectRatio(contentMode: .fit)
        } else {
            Color.clear
        }
    }
}

/// FX-90: the unit square of a map with a dot per member at the engine's point; a drag moves the
/// centre. v runs front to back, so the front is at the bottom, as on the plan (PLN).
private struct MapCanvas: View {
    @Environment(\.theme) private var t
    let map: EffectMap
    let setCentre: (Double, Double) -> Void
    @State private var drag: [Double]?

    var body: some View {
        let centre = drag ?? map.centre
        let (line, dot, back) = (t.line2, t.fg, t.surf)
        Canvas { ctx, size in
            let side = min(size.width, size.height)
            let sq = CGRect(x: (size.width - side) / 2, y: (size.height - side) / 2, width: side, height: side)
            func pt(_ u: Double, _ v: Double) -> CGPoint { CGPoint(x: sq.minX + CGFloat(u) * sq.width, y: sq.maxY - CGFloat(v) * sq.height) }
            ctx.fill(Path(sq), with: .color(back))
            ctx.stroke(Path(sq), with: .color(line), lineWidth: 1)
            for p in map.points {
                guard let p, p.count == 2 else { continue }
                let c = pt(p[0], p[1])
                ctx.fill(Path(ellipseIn: CGRect(x: c.x - 3, y: c.y - 3, width: 6, height: 6)), with: .color(dot))
            }
            if centre.count == 2 {
                let c = pt(centre[0], centre[1])
                var cross = Path()
                cross.move(to: CGPoint(x: c.x - 7, y: c.y)); cross.addLine(to: CGPoint(x: c.x + 7, y: c.y))
                cross.move(to: CGPoint(x: c.x, y: c.y - 7)); cross.addLine(to: CGPoint(x: c.x, y: c.y + 7))
                ctx.stroke(cross, with: .color(.red), lineWidth: 1.5)
            }
        }
        .frame(width: 160, height: 120)
        .gesture(DragGesture(minimumDistance: 0).onChanged { g in
            let side: CGFloat = 120
            let x0: CGFloat = (160 - side) / 2
            let u = Double(min(1, max(0, (g.location.x - x0) / side)))
            let v = Double(min(1, max(0, 1 - g.location.y / side)))
            drag = [u, v]
            setCentre(u, v)
        }.onEnded { _ in drag = nil })
        .accessibilityLabel("Map canvas, drag to move the centre")
    }
}

/// Chips that wrap onto more rows when the window is narrow.
private struct FlowChips<T: Equatable>: View {
    let items: [(String, T)]
    let selected: T?
    let pick: (T) -> Void
    var body: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 64), spacing: 2, alignment: .leading)], alignment: .leading, spacing: 2) {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                Button { pick(item.1) } label: { Text(item.0).lineLimit(1).fixedSize() }.buttonStyle(ChipStyle(on: selected == item.1)).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
    }
}

/// FX-42: one cycle of the shape with a dot per member at x = frac(spread/360 · k/N), its phase
/// offset (FX-07). Positions come from the engine; only the dot's place is derived here.
private struct SpreadStrip: View {
    @Environment(\.theme) private var t
    let entry: EffectEntry

    var body: some View {
        let (line, dot, back, border) = (t.fg3, t.fg, t.bg, t.surf)
        let shape = entry.shape, spread = entry.params.spread, width = entry.params.width
        Canvas { ctx, size in
            let r = CGRect(origin: .zero, size: size).insetBy(dx: 6, dy: 8)
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(border))
            // A wave draws itself, a path as its sine, a colour shape as its colours.
            let curve: (Double) -> Double
            switch shape.kind {
            case .wave:
                curve = { ShapePicture.wave(shape.name, $0, width: width) }
                ctx.stroke(ShapePicture.wavePath(shape.name, in: r, width: width), with: .color(line), lineWidth: 1.5)
            case .path:
                curve = { ShapePicture.wave("Sine", $0) }
                ctx.stroke(ShapePicture.wavePath("Sine", in: r), with: .color(line), lineWidth: 1.5)
            case .steps:   // FX-75: a block per step, as wide as its time share
                curve = { _ in 0.5 }
                let total = CGFloat(max(1, entry.steps.reduce(0) { $0 + $1.time }))
                var x = r.minX
                for s in entry.steps {
                    let w = r.width * CGFloat(s.time) / total
                    let block = CGRect(x: x, y: r.minY, width: max(1, w - 1), height: r.height)
                    let v = s.values.keys.sorted().first.flatMap { s.values[$0] }
                    switch v {
                    case .colour(let c)?: ctx.fill(Path(block), with: .color(Color(red: c.r, green: c.g, blue: c.b)))
                    case .level(let n)?: ctx.fill(Path(CGRect(x: block.minX, y: block.maxY - CGFloat(n) * block.height, width: block.width, height: CGFloat(n) * block.height)), with: .color(line))
                    default: ctx.fill(Path(CGRect(x: block.minX, y: block.midY - 1, width: block.width, height: 2)), with: .color(line))
                    }
                    x += w
                }
            case .map:   // not shown for a map (FX-82), only here for completeness
                curve = { _ in 0.5 }
            case .colour:
                curve = { _ in 0.5 }
                let g = Gradient(colors: ShapePicture.colours(shape, entry.colours))
                ctx.fill(Path(CGRect(x: r.minX, y: r.midY - 3, width: r.width, height: 6)),
                         with: .linearGradient(g, startPoint: CGPoint(x: r.minX, y: 0), endPoint: CGPoint(x: r.maxX, y: 0)))
            }
            let maxPos = entry.positions.max() ?? 0
            for k in entry.positions {
                let phase = spread / 360 * k
                let x = phase - phase.rounded(.down)
                let c = CGPoint(x: r.minX + x * r.width, y: r.maxY - curve(x) * r.height)
                // FX-42/FX-81: display only, the size factor at this position scales the dot.
                let f = maxPos > 0 ? k / maxPos : 0
                let dia = CGFloat(max(2, 7 * (1 + (entry.params.sizeTo - 1) * f)))
                let d = CGRect(x: c.x - dia / 2, y: c.y - dia / 2, width: dia, height: dia)
                ctx.fill(Path(ellipseIn: d), with: .color(dot))
                ctx.stroke(Path(ellipseIn: d), with: .color(back), lineWidth: 1)
            }
        }
        .clipShape(RoundedRectangle(cornerRadius: radius))
        .accessibilityLabel("Spread strip, \(entry.positions.count) fixtures")
    }
}

// MARK: - Effects (FX-39)

struct EffectsWindow: View {
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @State private var palettes = false

    var body: some View {
        let entries = programmer.effects
        let pool = engine.palettes.filter { !$0.effects.isEmpty }
        PanelWindow(
            title: "Effects",
            info: palettes ? "\(pool.count) palettes" : "\(entries.count) entries",
            accessory: {
                HStack(spacing: 2) {
                    Button("Entries") { palettes = false }.buttonStyle(ModeButton(on: !palettes))
                    Button("Palettes") { palettes = true }.buttonStyle(ModeButton(on: palettes))
                }
            }
        ) {
            if palettes {
                if pool.isEmpty {
                    hint("No effect palettes yet")
                } else {
                    ScrollView {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 6), spacing: 2) {
                            ForEach(pool) { p in
                                let first = p.effects.first
                                Cell(number: p.number,
                                     legend: p.legend.isEmpty ? (first?.look ?? first?.shape.title ?? "") : p.legend,
                                     icon: first.map { f in
                                         .effect(f.shape, tint: Theme.groupHue(engine.effectCatalogue.group(look: f.look, shape: f.shape)))
                                     }) { if ui.armedAllows(.effectCell, engine) { engine.applyEffectPalette(p.number) } }
                            }
                        }
                        .padding(3)
                    }
                }
            } else if entries.isEmpty {
                hint("No effects in the programmer")
            } else {
                ScrollView {
                    VStack(spacing: 2) { ForEach(entries.reversed()) { row($0) } }.padding(3)   // FX-68: the top layer first
                }
            }
        }
    }

    private func hint(_ text: String) -> some View {
        Text(text).font(Typo.ui(Typo.body)).foregroundStyle(t.fg3).frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    private func row(_ e: EffectEntry) -> some View {
        let hue = Theme.groupHue(engine.effectCatalogue.group(look: e.look, shape: e.shape))
        return HStack(spacing: 8) {
            Rectangle().fill(hue).frame(width: 3)
            ShapeIcon(shape: e.shape, tint: hue, colours: e.colours).frame(width: 40, height: 24)
            if e.adds { Text("+").font(Typo.mono(Typo.body, .semibold)).foregroundStyle(hue) }   // FX-68
            Text(e.title).font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.fg).lineLimit(1)
            if e.shape.kind == .steps {   // FX-75
                Text("· \(e.steps.count) \(e.steps.count == 1 ? "step" : "steps")").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
                if e.recording { Text("REC").font(Typo.mono(Typo.small, .semibold)).foregroundStyle(t.red) }
            }
            Spacer(minLength: 4)
            Text("\(e.members.count)").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            Text(engine.speedLabel(e)).font(Typo.mono(Typo.small)).foregroundStyle(t.fg2).frame(minWidth: 56, alignment: .trailing)
            if e.params.cycles > 0 {   // FX-61
                Text("\(numberText(e.params.cycles))×").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            }
            // Stop (FX-19) removes the current targets from their entries, so it is offered on the
            // current row only: that entry is what the selection runs.
            if e.current {
                Button("Stop") { ui.learnOrRun("effect stop", engine) { engine.stopEffects() } }.buttonStyle(FlatButton(fill: .red, compact: true))
            }
        }
        .opacity(e.finished ? 0.45 : 1)   // FX-61
        .padding(.trailing, 6).frame(height: 34)
        .background(t.surf)
        .overlay(Rectangle().strokeBorder(e.current ? t.blue : t.line, lineWidth: e.current ? 2 : 1))
        .clipShape(RoundedRectangle(cornerRadius: radius))
        .contentShape(Rectangle())
        .onTapGesture { engine.selectEffect(e.id); engine.setEffectWheels(true) }   // FX-18, FX-17
        .simultaneousGesture(DragGesture(minimumDistance: 20).onEnded { g in   // FX-68: a swipe removes the entry
            if abs(g.translation.width) > 60, abs(g.translation.width) > abs(g.translation.height) { engine.removeEffect(e.id) }
        })
        .contextMenu { Button("Remove") { engine.removeEffect(e.id) } }
    }
}
