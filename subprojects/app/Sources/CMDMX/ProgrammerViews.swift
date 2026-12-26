import AppKit
import SwiftUI

// Shared controls and the attribute bar (UI-20, IPC-16, IPC-17, IPC-19). Pure rendering of
// `EngineClient` state plus command sending: no selection order, targets or wheel layout
// is computed here. The Fixtures and Groups windows live in Windows.swift.

let hairline: CGFloat = 1
let radius: CGFloat = 2

/// Flat 1 px button; `fill` is a state tone (blue = selected, red = armed / touched).
struct FlatButton: ButtonStyle {
    enum Tone { case blue, red }
    var fill: Tone?
    /// Small variant for title rows.
    var compact = false

    func makeBody(configuration: Configuration) -> some View {
        FlatButtonBody(configuration: configuration, tone: fill, compact: compact)
    }
}

private struct FlatButtonBody: View {
    @Environment(\.theme) private var t
    @Environment(\.isEnabled) private var enabled
    let configuration: ButtonStyle.Configuration
    let tone: FlatButton.Tone?
    let compact: Bool

    var body: some View {
        let fill = tone.map { $0 == .blue ? t.blue : t.red }
        configuration.label
            .font(Typo.ui(compact ? Typo.small : 11))
            .padding(.horizontal, compact ? 6 : 8).padding(.vertical, compact ? 1 : 3)
            .foregroundStyle(fill == nil ? t.fg : Color.white)
            .background(RoundedRectangle(cornerRadius: radius).fill(fill ?? t.surf2))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, lineWidth: hairline))
            .opacity(!enabled ? t.disabled : configuration.isPressed ? 0.7 : 1)
    }
}

/// A window with a 22 pt title row (UI-09): uppercase condensed title on the left, an optional
/// accessory (e.g. Record, page tabs) and SF Mono info on the right. Content scrolls inside.
struct PanelWindow<Accessory: View, Content: View>: View {
    @Environment(\.theme) private var t
    let title: String
    var info = ""
    /// Draws a hairline around the window (side panels of the Patch screen).
    var framed = false
    @ViewBuilder var accessory: Accessory
    @ViewBuilder var content: Content

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Text(title.uppercased()).font(Typo.legend(Typo.body, .semibold)).tracking(0.7)
                    .foregroundStyle(t.fg).lineLimit(1).fixedSize()   // FIX-33: the title never gives way
                Spacer(minLength: 0)
                accessory
                Text(info).font(Typo.mono(Typo.small)).foregroundStyle(t.fg2).lineLimit(1)
            }
            .padding(.horizontal, 8).frame(height: 22)
            HLine()
            content
        }
        .background(t.bg)
        .overlay { if framed { Rectangle().strokeBorder(t.line, lineWidth: hairline) } }
    }
}

// MARK: - Attribute bar (UI-20, IPC-16, IPC-17, IPC-19)

/// 96 pt zone in two rows: tabs, colour model and wheels (64 pt); command line, message, interim
/// and programmer summary (32 pt).
struct AttributeBar: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var line: TokenLine

    var body: some View {
        let programmer = engine.programmer
        VStack(spacing: 0) {
            wheelsRow(programmer).frame(height: 64)
            commandRow(programmer).frame(height: 32)
        }
        .padding(.horizontal, 8)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(t.bg)
    }

    /// UI-20 row 1. The wheels share what the tabs and the colour switch leave: 168 pt each when
    /// there is room, down to 110 pt (eight fit at the 1280 pt minimum window), 88 pt when there are more than eight (ten effect wheels, FX-81).
    private func wheelsRow(_ programmer: ProgrammerState) -> some View {
        HStack(spacing: 10) {
            HStack(spacing: 2) {
                // FX-17: in the Shapes workspace the FX tab stands for the effect wheels.
                let shapes = ui.screen == nil && ui.workspace == Workspace.shapes
                ForEach(programmer.attributeGroups) { tab in
                    let fx = shapes && tab.group == "FX"
                    AttributeTab(tab: tab,
                                 active: fx ? programmer.effectWheels
                                     : tab.group == programmer.activeGroup && !(shapes && programmer.effectWheels),
                                 enabled: fx ? !programmer.effects.isEmpty : tab.available) {
                        if fx { engine.setEffectWheels(true) } else { engine.setAttributeGroup(tab.group) }
                    }
                }
            }
            .fixedSize()

            if programmer.activeGroup == "C" {
                // IPC-19: wire values are the engine's ColourModel names.
                // Two by two: four stacked buttons do not fit the bar's height (UI-31).
                Grid(horizontalSpacing: 2, verticalSpacing: 2) {
                    let models = [("HSI", "Hsi"), ("RGB", "Rgb"), ("CMY", "Cmy"), ("K", "Kelvin")]
                    ForEach([0, 2], id: \.self) { i in
                        GridRow {
                            ForEach(models[i...(i + 1)], id: \.1) { label, model in
                                Button { engine.setColourModel(model) } label: { Text(label).frame(minWidth: 18) }
                                    .buttonStyle(ModeButton(on: programmer.colourModel == model))
                            }
                        }
                    }
                }
                .fixedSize()
            }

            if let fan = programmer.fan {   // UI-30
                Text("FAN \(fan.uppercased())").font(Typo.mono(11)).foregroundStyle(t.bg)
                    .padding(.horizontal, 6).padding(.vertical, 2)
                    .background(RoundedRectangle(cornerRadius: 3).fill(t.amber))
                    .fixedSize()
            }

            if let grid = programmer.grid {   // UI-33: a tap turns the grid off
                Button { engine.grid() } label: {
                    Text("GRID \(grid.name) · " + (programmer.stage.map { "\($0 + 1)/\(programmer.positionCount)" } ?? "ALL"))
                        .font(Typo.mono(11)).foregroundStyle(t.bg)
                        .padding(.horizontal, 6).padding(.vertical, 2)
                        .background(RoundedRectangle(cornerRadius: 3).fill(t.amber))
                }
                .buttonStyle(.plain).fixedSize()
            }

            GeometryReader { geo in
                // At least three slots like the encoders.
                let slots = max(3, programmer.wheels.count)
                let width = min(168, max(slots > 8 ? 88 : 110, (geo.size.width - 6 * CGFloat(slots - 1)) / CGFloat(slots)))
                HStack(spacing: 6) {
                    ForEach(Array(programmer.wheels.enumerated()), id: \.element.id) { index, wheel in
                        WheelView(wheel: wheel, slot: index + 1, width: width)
                    }
                    ForEach(programmer.wheels.count..<slots, id: \.self) { index in
                        WheelFace(name: programmer.selection.isEmpty ? "select fixtures" : "", slot: index + 1,
                                  text: "—", value: nil, touched: false, width: width)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            }
        }
    }

    /// UI-20 row 2.
    private func commandRow(_ programmer: ProgrammerState) -> some View {
        let dirty = !programmer.selection.isEmpty || !programmer.inProgrammer.isEmpty
        let touchedGroups = programmer.attributeGroups.filter(\.hasValues).map(\.group).joined(separator: " ")
        return HStack(spacing: 10) {
            HStack(spacing: 8) {
                Text("›").font(Typo.mono(13)).foregroundStyle(t.fg3)
                // UI-19: tokens and a cursor; the keypad and the Mac keys fill the line.
                Text((line.surface.map { "\($0) › " } ?? "") + line.tokens.joined(separator: " ")).font(Typo.mono(13)).foregroundStyle(t.fg)
                    .lineLimit(1).truncationMode(.head)
                BlinkingCursor()
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 8).frame(height: 26)
            .frame(minWidth: 200, maxWidth: .infinity)
            .background(RoundedRectangle(cornerRadius: radius).fill(t.field))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
            // UI-49: with Keys off a click on the line says why the Mac keys do nothing.
            .contentShape(Rectangle())
            .onTapGesture { if !UserDefaults.standard.bool(forKey: "keysLive") { engine.sayKeysOff() } }

            // Warnings, errors and notices land here (IPC-17); UI-39: the count and a click open the Messages sheet.
            if engine.unseenMessages > 0 {
                Button { ui.messagesOpen = true } label: {
                    Text("\(engine.unseenMessages)").font(Typo.ui(11, .semibold)).foregroundStyle(t.amber)
                        .padding(.horizontal, 7).padding(.vertical, 2)
                        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.amber, lineWidth: 1))
                }.buttonStyle(.plain).fixedSize().help("Warnings since Messages was last open")
            }
            Text(engine.lastMessage ?? " ").font(Typo.ui(11))
                .foregroundStyle(engine.lastMessageLevel == "notice" ? t.fg : engine.lastMessageLevel == "error" ? t.red : t.amber)
                .lineLimit(1)
                .truncationMode(.tail).frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle()).onTapGesture { ui.messagesOpen = true }

            HStack(spacing: 4) {
                Text(verbatim: !programmer.inProgrammer.isEmpty ? "\(Set(programmer.inProgrammer.map(\.fixture)).count) fx · \(touchedGroups)" : "empty")
                    .font(Typo.mono(13, .medium)).foregroundStyle(programmer.inProgrammer.isEmpty ? t.fg3 : t.red)
                    .lineLimit(1).padding(.horizontal, 8).frame(minWidth: 90, alignment: .leading)
                Button("Undo") { ui.learnOrRun("key undo", engine) { engine.undo() } }.disabled(engine.undoLabel == nil && !ui.learnMode).help(engine.undoLabel.map { "Undo\(engine.undoEarlier ? " (earlier)" : ""): \($0) · ⌘Z" } ?? "Nothing to undo")
                Button("Redo") { ui.learnOrRun("key redo", engine) { engine.redo() } }.disabled(engine.redoLabel == nil && !ui.learnMode).help(engine.redoLabel.map { "Redo: \($0) · ⇧⌘Z" } ?? "Nothing to redo")
                Button("Clear") { ui.learnOrRun("key clear", engine) { line.clearProgrammer(engine); if ui.building == nil { ui.cancelModes() }; ui.pendingOverlap = nil } }.buttonStyle(ZoneKeyStyle(ring: dirty))
            }
            .buttonStyle(ZoneKeyStyle(ring: false))
            .fixedSize()
        }
    }
}

/// Block cursor after the tokens; it stays on under Reduce Motion. UI-71: the render server runs the blink.
private struct BlinkingCursor: NSViewRepresentable {
    @Environment(\.theme) private var t
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    final class CursorView: NSView {
        var blink = true
        override init(frame: NSRect) { super.init(frame: frame); wantsLayer = true }
        required init?(coder: NSCoder) { nil }
        override var intrinsicContentSize: NSSize { NSSize(width: 7, height: 14) }
        func apply() {
            guard let layer else { return }
            if blink {
                guard layer.animation(forKey: "blink") == nil else { return }
                let a = CAKeyframeAnimation(keyPath: "opacity")
                a.values = [1, 0]; a.keyTimes = [0, 0.5]; a.calculationMode = .discrete
                a.duration = 1; a.repeatCount = .infinity
                layer.add(a, forKey: "blink")
            } else {
                layer.removeAnimation(forKey: "blink")
            }
        }
        override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); apply() }
    }

    func makeNSView(context: Context) -> CursorView { CursorView() }
    func updateNSView(_ v: CursorView, context: Context) {
        v.layer?.backgroundColor = NSColor(t.fg).cgColor
        v.blink = !reduceMotion
        v.apply()
    }
    func sizeThatFits(_ proposal: ProposedViewSize, nsView: CursorView, context: Context) -> CGSize? { CGSize(width: 7, height: 14) }
}

private struct AttributeTab: View {
    @Environment(\.theme) private var t
    let tab: AttributeGroupState
    let active: Bool
    let enabled: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(tab.group).font(Typo.legend(13, .semibold))
                .foregroundStyle(active ? t.bg : enabled ? t.fg : t.fg2)
                .frame(width: 30, height: 34)
                .background(RoundedRectangle(cornerRadius: radius).fill(active ? t.fg : t.surf))
                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
                .overlay(alignment: .bottom) {
                    Rectangle().fill(Theme.groupHue(tab.group).opacity(0.7)).frame(height: 2).padding(.horizontal, 4).padding(.bottom, 3)
                }
                .overlay(alignment: .topTrailing) {
                    if tab.hasValues { Circle().fill(t.red).frame(width: 5, height: 5).padding(3) }
                }
                .opacity(enabled ? 1 : t.disabled)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
    }
}

/// HSI / RGB / CMY switch next to the wheels.
struct ModeButton: ButtonStyle {
    @Environment(\.theme) private var t
    let on: Bool
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(Typo.mono(9))
            .foregroundStyle(on ? t.bg : t.fg2)
            .padding(.horizontal, 5).frame(height: 16)
            .background(RoundedRectangle(cornerRadius: radius).fill(on ? t.fg : Color.clear))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// Undo and Clear: 52 x 26 pt; the red ring means there is something to clear.
private struct ZoneKeyStyle: ButtonStyle {
    @Environment(\.theme) private var t
    @Environment(\.isEnabled) private var enabled
    let ring: Bool

    func makeBody(configuration: Configuration) -> some View {
        let down = configuration.isPressed
        configuration.label
            .font(Typo.legend(12, .medium))
            .foregroundStyle(down ? t.bg : ring ? t.red : t.fg)
            .frame(width: 52, height: 26)
            .background(RoundedRectangle(cornerRadius: radius).fill(down ? t.fg : t.surf))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(ring ? t.red : t.line, lineWidth: ring ? 2 : hairline))
            .opacity(enabled ? 1 : t.disabled)
    }
}

/// The face of a rolling encoder (the sketch's .wh): name, "enc n", value, roller strip and
/// position tick. `value` nil = an empty slot.
private struct WheelFace: View {
    @Environment(\.theme) private var t
    let name: String
    let slot: Int
    let text: String
    /// FX-99, FX-101: a second small line under the value (the Speed effect wheel).
    var note: String?
    let value: Double?
    let touched: Bool
    /// IPC-46: the emitter is auto-mixed (LIB-36).
    var auto = false
    /// The value comes from a palette: cyan (UI-03, PAL-30).
    var fromPalette = false
    let width: CGFloat
    /// UI-26, UI-82: a click on the name only (never the wheel, so a drag cannot trigger it),
    /// with its own click count (1 or 2).
    var onNameClick: ((Int) -> Void)?

    var body: some View {
        ZStack(alignment: .topLeading) {
            Text(name.uppercased()).font(Typo.legend(11)).tracking(0.6).foregroundStyle(t.fg2).lineLimit(1)
                .padding(.leading, 6).padding(.top, 4)
                .contentShape(Rectangle())
                .onTapGesture { onNameClick?(NSApp.currentEvent?.clickCount ?? 1) }
            Text(verbatim: "enc \(slot)").font(Typo.mono(9)).foregroundStyle(t.fg3)
                .frame(maxWidth: .infinity, alignment: .trailing).padding(.trailing, 6).padding(.top, 4)
            if auto {
                Text(verbatim: "+AUTO").font(Typo.mono(8)).foregroundStyle(t.cyan)
                    .frame(maxWidth: .infinity, alignment: .trailing).padding(.trailing, 6).padding(.top, 22)
                    .help("Mixed from the RGB colour (auto-mix)")
            }
            VStack(alignment: .leading, spacing: -2) {
                Text(text).font(Typo.mono(note == nil ? 15 : 12, .medium))
                    .foregroundStyle(value == nil ? t.fg3 : fromPalette ? t.cyan : touched ? t.red : t.fg).lineLimit(1)
                if let note { Text(note).font(Typo.mono(9)).foregroundStyle(t.fg2).lineLimit(1).minimumScaleFactor(0.8) }
            }
            .padding(.horizontal, 6).padding(.top, note == nil ? 17 : 15)
        }
        .frame(width: width, height: 46, alignment: .topLeading)
        .overlay(alignment: .bottom) { roller }
        .background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
        .clipShape(RoundedRectangle(cornerRadius: radius))
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: hairline))
    }

    /// 8 pt strip: hairline ticks every 6 pt that scroll with the value (-value x 300 pt, like the
    /// sketch's --x), plus a 2 pt tick at value x width.
    private var roller: some View {
        Canvas { ctx, size in
            var x = ((-(value ?? 0)) * 300).truncatingRemainder(dividingBy: 6)
            while x < size.width {
                ctx.fill(Path(CGRect(x: x, y: 0, width: 1, height: size.height)), with: .color(t.line2))
                x += 6
            }
            if let value {
                let p = min(max(value, 0), 1) * size.width
                ctx.fill(Path(CGRect(x: min(p, size.width - 2), y: 0, width: 2, height: size.height)), with: .color(t.fg))
            }
        }
        .frame(height: 8)
    }
}

/// One wheel: drag or scroll to send `programmer.wheel` (IPC-16).
private struct WheelView: View {
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var line: TokenLine
    let wheel: WheelState
    let slot: Int
    let width: CGFloat
    /// UI-82: the first click of a double-click typed the number, so the second must not send Off.
    @State private var typedAt: Date?
    /// Whole steps already sent during the current drag (remainder stays in the translation).
    @State private var sentSteps = 0

    /// PRG-101: 1 step per point of vertical movement (0 to full = 255 pt).
    private let pointsPerStep: CGFloat = 1

    /// IPC-46: the engine's reading, "3200 K"; "—" for black.
    private var kelvinText: String {
        engine.programmer.colour?.kelvin.map { "\(Int($0.rounded())) K" } ?? "—"
    }

    /// FX-40: while the effect wheels are on, the real parameter of the current entry; nil elsewhere.
    private var effectText: String? {
        guard engine.programmer.effectWheels, let p = engine.programmer.currentEffect?.params else { return nil }
        switch wheel.attribute {
        case "Size": return percent(p.size)
        case "Top": return percent(p.top)
        case "Width": return percent(p.width)
        case "Crossfade": return percent(p.crossfade)
        case "Speed": return speedWheel?.value
        case "Spread": return "\(Int(p.spread.rounded()))°"
        case "Phase": return "\(Int(p.phase.rounded()))°"
        case "Beats": return p.beatsName ?? beatsLabel(p.beats)
        case "Size →": return percent(p.sizeTo)   // FX-81
        case "Speed →": return percent(p.speedTo)   // FX-81
        case "Wings": return String(p.wings)
        case "Angle": return engine.programmer.currentEffect?.map.map { "\(Int($0.angle.rounded()))°" }   // FX-93
        case "Zoom": return engine.programmer.currentEffect?.map.map { "\(Int(($0.zoom * 100).rounded())) %" }
        case "Repeat": return engine.programmer.currentEffect?.map.map { String($0.repeatCount) }
        default: return nil
        }
    }

    /// FX-99, FX-101: the Speed wheel reads as the Effect window; a followed BPM master shows its own tempo.
    private var speedWheel: (value: String, note: String?)? {
        guard wheel.attribute == "Speed", engine.programmer.effectWheels, let e = engine.programmer.currentEffect else { return nil }
        let path = e.shape.kind == .path
        // The wheel carries the master's tempo up to its end, 600 BPM.
        let tempo = wheel.follows.flatMap { wheel.value < 1 ? wheel.value * 600 : engine.master("BpmMaster", $0)?.live.bpm }
        let r = speedReading(path: path, roundS: e.roundS, bpm: tempo ?? e.params.bpm)
        if let n = wheel.follows { return (r.value, "follows BPM \(n)") }
        return (r.value, path ? r.note : nil)
    }

    /// UI-82: a click with a lone number on the line types it; UI-26: a double-click is Off. The click
    /// count is not trusted for the typing click: clicks elsewhere just before (the keypad) can raise it.
    /// Only a click right after a typing click on this name is that double-click's second half, and is dropped.
    private func nameClick(_ count: Int) {
        if typedAt.map({ Date().timeIntervalSince($0) <= NSEvent.doubleClickInterval }) ?? false {
            typedAt = nil
            return
        }
        if let n = line.onlyNumber {
            typedAt = Date()
            if ui.armedAllows(.fixture, engine) {
                engine.programmerType(attribute: wheel.attribute, value: n)
                line.clear()
            }
        } else if count == 2 {
            engine.programmerOff(attribute: wheel.attribute)
        }
    }

    var body: some View {
        WheelFace(name: line.onlyNumber == nil ? wheel.attribute : "\(wheel.attribute) = \(line.tokens[0])", slot: slot,
                  text: effectText ?? (wheel.attribute == "Kelvin" ? kelvinText
                  : wheel.attribute == "Hue" ? String(format: "%.0f°", wheel.value * 360)
                  : wheel.sixteenBit && engine.fineUsed.contains(wheel.attribute)
                  ? String(format: "%.1f %%", wheel.value * 100) : percent(wheel.value)),
                  note: speedWheel?.note,
                  value: wheel.value, touched: wheel.touched, auto: wheel.auto, fromPalette: wheel.palette != nil, width: width,
                  onNameClick: nameClick)
        .background(ScrollCatcher { steps, flags in
            engine.wheel(attribute: wheel.attribute, steps: steps, resolution: resolution(flags))
        })
        .gesture(
            DragGesture(minimumDistance: 0)
                .onChanged { drag in
                    // Up = positive; Int() truncates toward zero, so the remainder is kept.
                    let total = Int(-drag.translation.height / pointsPerStep)
                    engine.wheel(attribute: wheel.attribute, steps: total - sentSteps,
                                 resolution: resolution(NSEvent.modifierFlags))
                    sentSteps = total
                }
                .onEnded { _ in sentSteps = 0 }
        )
    }
}

/// Option = Fine, Shift = Coarse (IPC-16).
func resolution(_ flags: NSEvent.ModifierFlags) -> WheelResolution {
    flags.contains(.option) ? .fine : flags.contains(.shift) ? .coarse : .normal
}

/// Reports scroll-wheel / trackpad scrolling over its bounds as whole steps.
/// A local event monitor instead of `scrollWheel(with:)` so it works behind
/// SwiftUI content that would otherwise take the hit test.
struct ScrollCatcher: NSViewRepresentable {
    let onSteps: (Int, NSEvent.ModifierFlags) -> Void

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        let view = NSView()
        context.coordinator.install(on: view)
        return view
    }

    func updateNSView(_ view: NSView, context: Context) { context.coordinator.onSteps = onSteps }

    static func dismantleNSView(_ view: NSView, coordinator: Coordinator) { coordinator.remove() }

    final class Coordinator {
        var onSteps: (Int, NSEvent.ModifierFlags) -> Void = { _, _ in }
        private var monitor: Any?
        private var remainder = 0.0

        func install(on view: NSView) {
            monitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { [weak self, weak view] event in
                guard let self, let view, event.window === view.window,
                      view.bounds.contains(view.convert(event.locationInWindow, from: nil))
                else { return event }
                // Ignore momentum so a flick does not keep turning the wheel.
                if event.momentumPhase.isEmpty {
                    // Up = positive whatever the "natural scrolling" setting is.
                    let sign = event.isDirectionInvertedFromDevice ? -1.0 : 1.0
                    // Mouse wheel: 1 per tick. Trackpad (precise): 1 per 4 pt, like a drag.
                    let unit = event.hasPreciseScrollingDeltas ? 4.0 : 1.0
                    remainder += sign * Double(event.scrollingDeltaY) / unit
                    let whole = Int(remainder)   // truncates toward zero
                    if whole != 0 {
                        remainder -= Double(whole)
                        onSteps(whole, event.modifierFlags)
                    }
                }
                return nil
            }
        }

        func remove() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}
