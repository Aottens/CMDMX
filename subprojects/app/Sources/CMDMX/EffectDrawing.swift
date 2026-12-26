import SwiftUI

/// FX-97: the current entry drawn as large as its place allows, with a dot per member at its phase with
/// the clock at 0 (FX-08). A still; positions and map points come from the engine.
struct EffectDrawing: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    let entry: EffectEntry
    /// Map: the centre while it is dragged, so the echo cannot make it jump.
    @State private var drag: [Double]?

    /// More than 64 members show 64, evenly picked.
    private static func some<T>(_ all: [T]) -> [T] {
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
        // The warnings have lines of their own, so they hide no dot.
        return VStack(alignment: .leading, spacing: 0) {
            warnings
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
                .contentShape(Rectangle())
                .gesture(DragGesture(minimumDistance: 0)
                    .onChanged { g in
                        guard entry.map != nil else { return }
                        let sq = square(geo.size)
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
                .accessibilityLabel(entry.map != nil ? "Map canvas, drag to move the centre" : "Effect drawing, \(entry.members.count) fixtures")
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
        if entry.dark { lines.append("Intensity is 0: this effect shows nothing") }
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

    // MARK: Dots

    private func dot(_ ctx: inout GraphicsContext, _ c: CGPoint, _ dia: CGFloat) {
        let d = Path(ellipseIn: CGRect(x: c.x - dia / 2, y: c.y - dia / 2, width: dia, height: dia))
        ctx.fill(d, with: .color(t.fg))
        ctx.stroke(d, with: .color(t.bg), lineWidth: 1)
    }

    /// One dot per member at `place(theta)`; FX-81: the size factor at its position scales it.
    private func dots(_ ctx: inout GraphicsContext, _ place: (Double) -> CGPoint) {
        let p = entry.params
        let maxPos = entry.positions.max() ?? 0
        for k in Self.some(entry.positions) {
            let phase = p.phase / 360 - p.spread / 360 * k
            let f = maxPos > 0 ? k / maxPos : 0
            dot(&ctx, place(phase - phase.rounded(.down)), CGFloat(max(3, 9 * (1 + (p.sizeTo - 1) * f))))
        }
    }

    // MARK: Kinds

    private func path(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 10, dy: 10)
        let scale = min(r.width, r.height) / 2
        ctx.stroke(ShapePicture.outline(entry.shape.name, in: r), with: .color(t.fg3), lineWidth: 1.5)
        dots(&ctx) { theta in
            let q = ShapePicture.path(entry.shape.name, theta)
            return CGPoint(x: r.midX + q.x * scale, y: r.midY - q.y * scale)
        }
    }

    private func wave(_ ctx: inout GraphicsContext, _ size: CGSize) {
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 10, dy: 10)
        let (name, width) = (entry.shape.name, entry.params.width)
        ctx.stroke(ShapePicture.wavePath(name, in: r, width: width), with: .color(t.fg3), lineWidth: 1.5)
        dots(&ctx) { CGPoint(x: r.minX + $0 * r.width, y: r.maxY - ShapePicture.wave(name, $0, width: width) * r.height) }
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
        dots(&ctx) { CGPoint(x: r.minX + $0 * r.width, y: r.midY) }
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
        let r = CGRect(origin: .zero, size: size).insetBy(dx: 6, dy: 6)
        dots(&ctx) { CGPoint(x: r.minX + $0 * r.width, y: r.midY) }
    }

    /// FX-90: the unit square of a map; v runs front to back, so the front is at the bottom, as on the plan (PLN).
    private func square(_ size: CGSize) -> CGRect {
        let side = max(0, min(size.width, size.height) - 12)
        return CGRect(x: (size.width - side) / 2, y: (size.height - side) / 2, width: side, height: side)
    }

    private func map(_ ctx: inout GraphicsContext, _ size: CGSize) {
        guard let m = entry.map else { return }
        let sq = square(size)
        func pt(_ u: Double, _ v: Double) -> CGPoint { CGPoint(x: sq.minX + CGFloat(u) * sq.width, y: sq.maxY - CGFloat(v) * sq.height) }
        ctx.stroke(Path(sq), with: .color(t.line2), lineWidth: 1)
        for p in Self.some(m.points.compactMap { $0 }) where p.count == 2 { dot(&ctx, pt(p[0], p[1]), 9) }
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
