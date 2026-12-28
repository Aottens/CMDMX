import AppKit
import Combine
import SwiftUI

/// FX-97: the current entry drawn as large as its place allows, with a dot per member at its phase (FX-08).
/// The Canvas draws the still background; `EffectDots` lays the dots over it and moves them (FX-98).
/// Positions and map points come from the engine.
struct EffectDrawing: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @Environment(\.onShow) private var onShow
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    let entry: EffectEntry
    /// Map: the centre while it is dragged, so the echo cannot make it jump.
    @State private var drag: [Double]?

    /// More than 64 members show 64, evenly picked.
    fileprivate static func some<T>(_ all: [T]) -> [T] {
        all.count <= 64 ? all : (0..<64).map { all[$0 * all.count / 64] }
    }

    /// The picked step: the last by default, as Update step.
    private var picked: Int? {
        entry.steps.isEmpty ? nil : max(0, min(ui.selectedStep ?? entry.steps.count - 1, entry.steps.count - 1))
    }

    var body: some View {
        // Read here, not while drawing: only steps need the palettes' names.
        var names: [Int: String] = [:]
        if entry.shape.kind == .steps {
            for p in engine.palettes { names[p.id] = p.legend.isEmpty ? "P\(p.number)" : p.legend }
        }
        // The warnings and the switch have a row of their own, so they hide no dot.
        return VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .top, spacing: 4) {
                warnings
                Spacer(minLength: 0)
                if entry.light != nil { lightSwitch }
            }
            GeometryReader { geo in
                Canvas { ctx, size in
                    switch entry.shape.kind {
                    case .path: path(&ctx, size)
                    case .wave: wave(&ctx, size)
                    case .colour: colour(&ctx, size)
                    case .steps: steps(&ctx, size, names)
                    case .map: map(&ctx, size)
                    }
                }
                .overlay(EffectDots(entry: entry, live: engine.live, theme: t, onShow: onShow,
                                    // The launch argument `-reduceMotion YES` is for scripts/app-cpu.sh --effect (FX-98).
                                    reduceMotion: reduceMotion || UserDefaults.standard.bool(forKey: "reduceMotion"))
                    .allowsHitTesting(false))
                .contentShape(Rectangle())
                .gesture(DragGesture(minimumDistance: 0)
                    .onChanged { g in
                        guard entry.map != nil else { return }
                        let sq = Self.square(geo.size)
                        guard sq.width > 0 else { return }
                        let u = Double(min(1, max(0, (g.location.x - sq.minX) / sq.width)))
                        let v = Double(min(1, max(0, (sq.maxY - g.location.y) / sq.height)))
                        drag = [u, v]
                        engine.setEffect("centre", [u, v])
                    }
                    .onEnded { g in
                        drag = nil
                        if entry.shape.kind == .steps { stepGesture(g, geo.size) }
                    })
                .accessibilityLabel(entry.map != nil ? "Map canvas, drag to move the centre" : "Effect drawing, \(counted(entry.members.count, "fixture"))")
                .accessibilityChildren {   // only a step effect has steps
                    ForEach(entry.steps.indices, id: \.self) { i in Button("Step \(i + 1)") { ui.selectedStep = i } }
                }
            }
        }
        .background(t.surf)
        .clipShape(RoundedRectangle(cornerRadius: radius))
    }

    /// FX-75: a sideways drag moves the step to the block it ends on, a vertical swipe removes it; less is a tap that picks.
    private func stepGesture(_ g: DragGesture.Value, _ size: CGSize) {
        let blocks = blocks(size)
        func at(_ x: CGFloat) -> Int? { blocks.firstIndex { x < $0.maxX } }
        let (dx, dy) = (abs(g.translation.width), abs(g.translation.height))
        let from = at(g.startLocation.x)
        if dy > 40, dy > dx {
            if let from { engine.effectSteps("remove", ["index": from]) }
        } else if dx >= 20, dx > dy {
            let to = at(g.location.x) ?? blocks.count - 1
            if let from, to != from { ui.selectedStep = to; engine.effectSteps("move", ["index": from, "to": to]) }
        } else if let i = at(g.location.x) {
            ui.selectedStep = i
        }
    }

    // MARK: Warnings (FX-42, FX-78, FX-90)

    private var warningLines: [String] {
        var lines: [String] = []
        if entry.recording { lines.append("Recording: the effect runs after Finish") }
        if entry.whiteBase { lines.append("The base colour is white: Hue shift shows nothing") }
        if entry.dark {
            lines.append(entry.dips ? "No light here to dip: bring up a look first" : "Intensity is 0: this effect shows nothing")
        }
        if entry.map != nil, entry.unplaced > 0 {
            lines.append(entry.unplaced == 1 ? "1 fixture has no place on the plan" : "\(entry.unplaced) fixtures have no place on the plan")
        }
        if entry.map == nil, entry.params.beatsName == "Spread", entry.params.spread == 0 {
            lines.append("Spread is 0: Beats from spread runs as 1")
        }
        return lines
    }

    @ViewBuilder private var warnings: some View {
        let lines = warningLines
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: 2) {
                ForEach(lines, id: \.self) { line in
                    Text(line).font(Typo.ui(Typo.body)).foregroundStyle(t.amber)
                }
            }
            .padding(.horizontal, 6).padding(.top, 2)
        }
    }

    /// FX-111: neither side is lit for another blend or mode ("Other").
    private var lightSwitch: some View {
        HStack(spacing: 2) {
            ForEach(["Adds", "Dips"], id: \.self) { value in
                let on = entry.light == value
                Button("\(value) light") { engine.setEffect("light", value) }
                    .buttonStyle(ChipStyle(on: on))
                    .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .fixedSize()
        .padding(.horizontal, 6).padding(.top, 2)
    }

    // MARK: Kinds

    private func path(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 10, dy: 10)
        ctx.stroke(ShapePicture.outline(entry.shape.name, in: r), with: .color(t.fg3), lineWidth: 1.5)
    }

    private func wave(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 10, dy: 10)
        let (name, width) = (entry.shape.name, entry.params.width)
        let curve = ShapePicture.wavePath(name, in: r, width: width)
        if entry.dips {   // FX-111: light taken from a full field; under the curve is what is left
            ctx.fill(Path(r), with: .color(t.bg))
            ctx.stroke(Path(r), with: .color(t.line2), lineWidth: 1)
            var left = curve
            left.addLine(to: CGPoint(x: r.maxX, y: r.maxY))
            left.addLine(to: CGPoint(x: r.minX, y: r.maxY))
            left.closeSubpath()
            ctx.fill(left, with: .color(t.fg3.opacity(0.75)))
        }
        ctx.stroke(curve, with: .color(t.fg3), lineWidth: 1.5)
    }

    private func colour(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 10, dy: 8)
        let list = ShapePicture.colours(entry.shape, entry.colours)
        var gradient = Gradient(colors: list)
        if entry.shape.name == "ColourMix" {   // as the engine's colour_mix: hold, then fade to the next
            let n = Double(list.count), hold = 1 - min(1, max(0, entry.params.crossfade))
            gradient = Gradient(stops: list.enumerated().flatMap { i, c in
                [Gradient.Stop(color: c, location: Double(i) / n), Gradient.Stop(color: c, location: (Double(i) + hold) / n),
                 Gradient.Stop(color: list[(i + 1) % list.count], location: Double(i + 1) / n)]
            })
        }
        ctx.fill(Path(r), with: .linearGradient(gradient, startPoint: CGPoint(x: r.minX, y: 0), endPoint: CGPoint(x: r.maxX, y: 0)))
    }

    /// FX-70: a block per step, as wide as its time share.
    private func blocks(_ size: CGSize) -> [CGRect] {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 6, dy: 6)
        let total = CGFloat(max(1, entry.steps.reduce(0) { $0 + $1.time }))
        var x = r.minX
        return entry.steps.map { s in
            let w = r.width * CGFloat(s.time) / total
            defer { x += w }
            return CGRect(x: x, y: r.minY, width: max(1, w - 2), height: r.height)
        }
    }

    private func steps(_ ctx: inout GraphicsContext, _ size: CGSize, _ names: [Int: String]) {
        let small = Typo.mono(Typo.small)
        if entry.steps.isEmpty {
            ctx.draw(Text("No steps yet").font(Typo.ui(Typo.body)).foregroundStyle(t.fg3), at: CGPoint(x: size.width / 2, y: size.height / 2))
        }
        for (i, (s, block)) in zip(entry.steps, blocks(size)).enumerated() {
            var c = ctx
            c.clip(to: Path(block))   // text stays in its block
            func label(_ text: String, _ y: CGFloat, _ ink: Color) {
                c.draw(Text(text).font(small).foregroundStyle(ink), at: CGPoint(x: block.midX, y: y))
            }
            label(String(i + 1), block.minY + 8, t.fg2)
            let keys = s.values.keys.sorted()
            var value = keys.first.flatMap { s.values[$0] }
            var text: String?
            if case .palette(let id, let fallback)? = value { (value, text) = (fallback, names[id] ?? "P?") }
            if case .level(let n)? = value { text = text.map { "\($0) \(percent(n))" } ?? percent(n) }
            // Room below the body only for what is written there.
            let line: CGFloat = text == nil ? 0 : 14, more: CGFloat = keys.count > 1 ? 12 : 0
            let body = CGRect(x: block.minX + 2, y: block.minY + 16, width: max(0, block.width - 4), height: max(0, block.height - 18 - line - more))
            switch value {
            case .colour(let col)?: c.fill(Path(body), with: .color(Color(red: col.r, green: col.g, blue: col.b)))
            case .level(let n)?:
                let h = body.height * CGFloat(min(1, max(0, n)))
                c.fill(Path(CGRect(x: body.minX, y: body.maxY - h, width: body.width, height: h)), with: .color(t.fg3))
            default: break
            }
            if let text { label(text, body.maxY + 7, t.fg) }
            if keys.isEmpty { label("–", block.midY, t.fg3) }
            if keys.count > 1 { label("+\(keys.count - 1)", body.maxY + line + 6, t.fg2) }
            let on = i == picked
            ctx.stroke(Path(block.insetBy(dx: on ? 1 : 0.5, dy: on ? 1 : 0.5)), with: .color(on ? t.blue : t.line), lineWidth: on ? 2 : 1)
        }
    }

    /// FX-90: the unit square of a map; v runs front to back, so the front is at the bottom, as on the plan (PLN).
    fileprivate static func square(_ size: CGSize) -> CGRect {
        let side = max(0, min(size.width, size.height) - 12)
        return CGRect(x: (size.width - side) / 2, y: (size.height - side) / 2, width: side, height: side)
    }

    fileprivate static func point(_ u: Double, _ v: Double, in sq: CGRect) -> CGPoint {
        CGPoint(x: sq.minX + CGFloat(u) * sq.width, y: sq.maxY - CGFloat(v) * sq.height)
    }

    private func map(_ ctx: inout GraphicsContext, _ size: CGSize) {
        guard let m = entry.map else { return }
        let sq = Self.square(size)
        func pt(_ u: Double, _ v: Double) -> CGPoint { Self.point(u, v, in: sq) }
        ctx.stroke(Path(sq), with: .color(t.line2), lineWidth: 1)
        let centre = drag ?? m.centre
        if centre.count == 2 {
            let c = pt(centre[0], centre[1])
            var cross = Path()
            cross.move(to: CGPoint(x: c.x - 7, y: c.y)); cross.addLine(to: CGPoint(x: c.x + 7, y: c.y))
            cross.move(to: CGPoint(x: c.x, y: c.y - 7)); cross.addLine(to: CGPoint(x: c.x, y: c.y + 7))
            ctx.stroke(cross, with: .color(.red), lineWidth: 1.5)
        }
    }
}

/// FX-97, FX-98: the dots of the drawing, moved by Core Animation alone (UI-71): no timer, no SwiftUI update
/// per frame. The container layer's local time is θ_total in rounds, so a speed change only retimes it.
private struct EffectDots: NSViewRepresentable {
    let entry: EffectEntry
    let live: LiveOutput
    let theme: Theme
    let onShow: Bool
    let reduceMotion: Bool

    func makeNSView(context: Context) -> View { View() }
    func updateNSView(_ v: View, context: Context) { v.input = self; v.refresh() }

    /// Everything the dots and their animations are built from; the speed is not in it.
    struct Key: Equatable {
        var size: CGSize, shape: EffectShape, params: [Double], direction: String, positions: [Double]
        var items: [Item], points: [[Double]], theme: [CGColor], scale: CGFloat
        /// θ while still; nil while it moves.
        var still: Double?
    }

    final class View: LiveLayerView<Void> {
        var input: EffectDots?
        private let box = CALayer()
        private var dots: [CAShapeLayer] = []
        private var key: Key?
        /// θ while nothing moves; while it runs the box's local time is θ.
        private var theta = 0.0
        private var roundS: Double?
        /// A map's live colours (PLN-22) and whom they are of.
        private var lit: [(fill: [Double]?, rim: [Double])?] = []
        private var litItems: [Item] = []
        private var watched: [Item] = []
        private var subs: [AnyCancellable] = []
        private var occlusion: AnyCancellable?

        override init(frame: NSRect) { super.init(frame: frame); layer?.addSublayer(box) }
        required init?(coder: NSCoder) { nil }
        override var isFlipped: Bool { true }   // as the Canvas
        override func layout() { super.layout(); refresh() }
        override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); refresh() }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            occlusion = window.map { w in
                NotificationCenter.default.publisher(for: NSWindow.didChangeOcclusionStateNotification, object: w)
                    .sink { [weak self] _ in self?.refresh() }
            }
            key = nil   // a layer that left its window may have lost its animations
            refresh()
        }

        private func clock() -> Double { roundS == nil ? theta : box.convertTime(CACurrentMediaTime(), from: nil) }

        /// `round` nil stops the clock at θ; else θ runs on from where it is, one round in `round` seconds.
        private func time(_ round: Double?) {
            guard round != roundS, let parent = layer else { return }
            let now = clock()
            roundS = round
            theta = now
            box.speed = round.map { Float(1 / $0) } ?? 1
            box.timeOffset = round == nil ? 0 : now
            box.beginTime = round == nil ? 0 : parent.convertTime(CACurrentMediaTime(), from: nil)
        }

        func refresh() {
            guard let input else { return }
            let e = input.entry, p = e.params
            let seen = input.onShow && window?.occlusionState.contains(.visible) == true
            var items: [Item] = [], points: [[Double]] = [], positions: [Double] = []
            if let map = e.map {
                let pairs = EffectDrawing.some(zip(e.members, map.points).compactMap { item, point in
                    point.flatMap { $0.count == 2 ? (item, $0) : nil }
                })
                items = pairs.map(\.0); points = pairs.map(\.1)
            } else {
                positions = EffectDrawing.some(e.positions)
            }
            plain {
                watch(items, seen)
                let round = e.roundS.flatMap { $0 > 0 ? $0 : nil }
                let moving = round != nil && seen && !e.recording && !e.finished && !input.reduceMotion && e.map == nil && !bounds.isEmpty
                time(moving ? round : nil)
                if e.recording || input.reduceMotion { theta = 0 }   // they stand at their offsets
                let new = Key(size: bounds.size, shape: e.shape,
                              params: [p.phase, p.spread, p.width, p.sizeTo, p.speedTo, e.positions.max() ?? 0],
                              direction: p.direction, positions: positions, items: items, points: points,
                              theme: [NSColor(input.theme.fg).cgColor, NSColor(input.theme.bg).cgColor],
                              scale: window?.backingScaleFactor ?? 2, still: moving ? nil : theta)
                guard new != key else { return }
                key = new
                build(new)
            }
        }

        private func build(_ k: Key) {
            let count = k.shape.kind == .map ? k.points.count : k.positions.count
            while dots.count > count { dots.removeLast().removeFromSuperlayer() }
            while dots.count < count {
                let d = CAShapeLayer(); d.lineWidth = 1
                box.addSublayer(d); dots.append(d)
            }
            let maxPos = k.params[5]
            let place = Self.place(k.shape, width: k.params[2], size: k.size)
            for (i, d) in dots.enumerated() {
                let f = k.shape.kind == .map || maxPos <= 0 ? 0 : k.positions[safe: i] ?? 0
                let part = maxPos > 0 ? f / maxPos : 0
                let dia = k.shape.kind == .map ? 9 : CGFloat(max(3, 9 * (1 + (k.params[3] - 1) * part)))
                d.contentsScale = k.scale
                d.path = CGPath(ellipseIn: CGRect(x: -dia / 2, y: -dia / 2, width: dia, height: dia), transform: nil)
                d.removeAnimation(forKey: "move")
                paint(i)
                if k.shape.kind == .map {
                    let u = k.points[safe: i] ?? [0, 0]
                    d.position = EffectDrawing.point(u[0], u[1], in: EffectDrawing.square(k.size))
                    continue
                }
                let off = Self.frac(k.params[0] / 360 - k.params[1] / 360 * f)
                let rate = 1 + (k.params[4] - 1) * part   // FX-76
                var t = theta * rate
                if k.direction == "Backward" { t = -t }
                if k.direction == "Bounce" { t = t - 2 * (t / 2).rounded(.down); if t > 1 { t = 2 - t } }
                d.position = place(Self.frac(t + off))
                if k.still == nil, rate > 0 { d.add(Self.animation(off: off, rate: rate, direction: k.direction, place), forKey: "move") }
            }
        }

        private static func frac(_ x: Double) -> Double { x - x.rounded(.down) }

        /// Where phase 0...1 stands in the background the Canvas draws.
        private static func place(_ shape: EffectShape, width: Double, size: CGSize) -> (Double) -> CGPoint {
            let all = CGRect(origin: .zero, size: size)
            let r = all.insetBy(dx: 10, dy: 10)
            switch shape.kind {
            case .path:
                let scale = min(r.width, r.height) / 2
                return { let q = ShapePicture.path(shape.name, $0); return CGPoint(x: r.midX + q.x * scale, y: r.midY - q.y * scale) }
            case .wave:
                return { CGPoint(x: r.minX + $0 * r.width, y: r.maxY - ShapePicture.wave(shape.name, $0, width: width) * r.height) }
            case .colour, .map:
                return { CGPoint(x: r.minX + $0 * r.width, y: all.midY) }
            case .steps:
                return { CGPoint(x: 6 + $0 * (size.width - 12), y: all.midY) }
            }
        }

        /// One round from phase `off`, from local time 0. Where the phase wraps, two keyframes share a time, so the
        /// dot jumps and does not sweep back. Bounce plays it there and back (FX-08).
        private static func animation(off: Double, rate: Double, direction: String, _ place: (Double) -> CGPoint) -> CAAnimation {
            let back = direction == "Backward"
            let wrap = back ? off : 1 - off, end = 1 - 1e-9
            var times: [NSNumber] = [], values: [NSValue] = []
            func add(_ s: Double, _ phase: Double) {
                times.append(NSNumber(value: s)); values.append(NSValue(point: place(min(end, max(0, phase)))))
            }
            var wrapped = false
            for n in 0...120 {
                let s = Double(n) / 120
                if !wrapped, s >= wrap {
                    add(wrap, back ? 0 : end); add(wrap, back ? end : 0)
                    wrapped = true
                    if s == wrap { continue }
                }
                add(s, (back ? off - s : off + s) + (wrapped ? (back ? 1 : -1) : 0))
            }
            let a = CAKeyframeAnimation(keyPath: "position")
            a.values = values; a.keyTimes = times
            a.duration = 1 / rate
            a.beginTime = 1e-9   // 0 would mean now
            a.repeatCount = .infinity
            a.autoreverses = direction == "Bounce"
            a.isRemovedOnCompletion = false
            return a
        }

        /// A map's dots follow their lamps' output, only while they can be seen (UI-81).
        private func watch(_ items: [Item], _ seen: Bool) {
            if items != litItems { litItems = items; lit = Array(repeating: nil, count: items.count) }
            let want = seen ? items : []
            guard want != watched, let live = input?.live else { return }
            watched = want
            subs = want.enumerated().map { i, item in
                live.cell(item).subject.sink { [weak self] out in
                    guard let self, self.lit.indices.contains(i) else { return }
                    let level = out?.i ?? 0
                    let new = (fill: PlanLook.fill(out?.rgb, i: level), rim: PlanLook.rim(out?.rgb, i: level))
                    if let old = self.lit[i], old.fill == new.fill, old.rim == new.rim { return }
                    self.lit[i] = new
                    self.plain { self.paint(i) }
                }
            }
        }

        private func paint(_ i: Int) {
            guard let t = input?.theme, dots.indices.contains(i) else { return }
            let bg = NSColor(t.bg).cgColor
            if input?.entry.map != nil {
                let c = lit.indices.contains(i) ? lit[i] : nil
                dots[i].fillColor = c?.fill.map(PlanNode.cg) ?? bg
                dots[i].strokeColor = c.map { PlanNode.cg($0.rim) } ?? NSColor(t.fg).cgColor
            } else {
                dots[i].fillColor = NSColor(t.fg).cgColor
                dots[i].strokeColor = bg
            }
        }
    }
}
