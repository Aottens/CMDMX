import AppKit
import Combine
import SwiftUI

// The Plan view of the Fixtures window (PLN-10..12). Every placed fixture is a symbol of fixed size on one layer-backed
// NSView; live colours reach the layers through the OutputCells (UI-71), so a tick never touches SwiftUI.

// MARK: - Window (PLN-10)

struct PlanWindow: View {
    var switcher: Binding<FixturesView>?
    /// PLN-13: Edit is per window, kept in `UIState.planEdit` under this workspace's name.
    var workspace = ""
    @EnvironmentObject private var engine: EngineClient
    @EnvironmentObject private var ui: UIState
    @Environment(\.theme) private var t
    /// PLN-10: Fit bumps this; the canvas fits when it changes.
    @State private var fitRequest = 0
    /// PLN-16: "Other…" asks for a grid size typed.
    @State private var askGrid = false
    @State private var gridText = ""

    var body: some View {
        let programmer = engine.programmer
        // The same marks as a Fixtures tile (UI-05, UI-11).
        let order = FixturesWindow.order(programmer.selection, positions: programmer.positions)
        let subSelection = programmer.targets != programmer.selection
        let targets = Set(programmer.targets)
        let inProgrammer = Set(programmer.inProgrammer)

        var symbols: [PlanSymbol] = []
        var marks: [Int: PlanMarks] = [:]
        var unplaced: [(handle: Int, f: FixtureInfo)] = []
        for f in engine.fixtures {
            let item = Item(fixture: f.id)
            let o = order[item]
            marks[f.id] = PlanMarks(order: o, current: subSelection && targets.contains(item),
                                    dimmed: subSelection && o != nil && !targets.contains(item),
                                    inProgrammer: inProgrammer.contains(item))
            guard let p = f.place else {
                let h: Int = f.handle.map { $0.page * 1000 + $0.slot } ?? Int.max   // PLN-14: handle order, the rest after by number
                unplaced.append((handle: h, f: f))
                continue
            }
            symbols.append(PlanSymbol(id: f.id, number: f.number, x: p.x, y: p.y, rot: p.rot, cells: f.cells, parked: f.parked))
        }
        let strip: [PlanUnplaced] = unplaced
            .sorted { $0.handle != $1.handle ? $0.handle < $1.handle : $0.f.number < $1.f.number }
            .map { PlanUnplaced(id: $0.f.id, number: $0.f.number, parked: $0.f.parked) }
        let editing = ui.planEdit == workspace
        let colours = PlanColours(blue: NSColor(t.blue).cgColor, red: NSColor(t.red).cgColor, amber: NSColor(t.amber).cgColor,
                                  fg2: NSColor(t.fg2).cgColor, fg3: NSColor(t.fg3).cgColor, line: NSColor(t.line).cgColor)
        let placed = symbols.count

        return PanelWindow(
            title: "Plan",   // as Groups shows its own title (UI-88)
            info: "Plan · \(placed) placed · \(engine.fixtures.count - placed) not placed",
            accessory: {
                if let switcher { WindowSwitch(view: switcher) }
                // PLN-16: the plan grid.
                Menu("Grid \(planNumber(engine.planGrid)) m") {
                    ForEach([0.1, 0.25, 0.5, 1, 2], id: \.self) { g in
                        Button("\(planNumber(g)) m") { engine.settingsPlan(grid: g) }
                    }
                    Button("Other…") { gridText = planNumber(engine.planGrid); askGrid = true }
                }
                .menuStyle(.borderlessButton).fixedSize()
                // PLN-13: Edit unlocks the plan; it changes nothing in the programmer.
                Button("Edit") { ui.planEdit = editing ? nil : workspace }
                    .buttonStyle(FlatButton(fill: editing ? .blue : nil, compact: true))
                Button("Fit") { fitRequest += 1 }.buttonStyle(FlatButton(compact: true))
            }
        ) {
            ZStack {
                PlanCanvas(symbols: symbols, unplaced: strip, marks: marks, colours: colours, fitRequest: fitRequest,
                           edit: editing, grid: engine.planGrid,
                           cell: { engine.live.cell($0) }, onTap: tap, onBox: box,
                           onMove: { engine.patchPlaceEach($0) }, onUnplace: { engine.patchUnplace(ids: $0) },
                           onPlace: { engine.patchPlace(ids: [$0], x: $1, y: $2) })
                if placed == 0 {
                    // Above the strip, which is 44 pt high when it shows.
                    Text("No fixture is placed yet.").font(Typo.ui()).foregroundStyle(t.fg3).allowsHitTesting(false)
                        .padding(.bottom, strip.isEmpty ? 0 : 44)
                }
            }
        }
        .alert("Plan grid (m)", isPresented: $askGrid) {
            TextField("metres", text: $gridText)
            Button("Set") {
                if let g = Double(gridText.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: ",", with: ".")), g > 0 {
                    engine.settingsPlan(grid: g)
                }
            }
            Button("Cancel", role: .cancel) {}
        }
        .onDisappear { if ui.planEdit == workspace { ui.planEdit = nil } }   // PLN-13
    }

    /// PLN-12: a tap on a symbol is a tile tap (UI-11).
    private func tap(_ id: Int) {
        if ui.function == .move { return engine.say("Move: tap the fixture buttons in Fixtures.") }
        guard let f = engine.fixtures.first(where: { $0.id == id }) else { return }
        FixturesWindow.tapFixture(id, cells: f.cells, ui: ui, engine: engine)
    }

    /// PLN-12: one `programmer.select` per fixture in the given order, skipping one already selected (as UI-83).
    private func box(_ ids: [Int]) {
        guard !ids.isEmpty, ui.armedAllows(.fixture, engine), ui.function != .move, ui.function != .unfold else { return }
        let selected = Set(engine.programmer.selection)
        for id in ids where !selected.contains(Item(fixture: id)) { engine.selectFixture(id) }
    }
}

// MARK: - Data handed to the canvas

/// PLN-14: a fixture in the Not placed strip.
struct PlanUnplaced: Equatable {
    let id, number: Int
    let parked: Bool
}

struct PlanSymbol: Equatable {
    let id, number: Int
    let x, y, rot: Double
    let cells: Int
    let parked: Bool
}

/// UI-11 marks of one symbol; selected = has an order.
struct PlanMarks: Equatable {
    var order: Int?
    var current = false, dimmed = false, inProgrammer = false
}

struct PlanColours: Equatable {
    let blue, red, amber, fg2, fg3, line: CGColor
}

struct PlanCanvas: NSViewRepresentable {
    let symbols: [PlanSymbol]
    let unplaced: [PlanUnplaced]
    let marks: [Int: PlanMarks]
    let colours: PlanColours
    let fitRequest: Int
    let edit: Bool
    let grid: Double
    let cell: (Item) -> OutputCell
    let onTap: (Int) -> Void
    let onBox: ([Int]) -> Void
    let onMove: ([(id: Int, x: Double, y: Double)]) -> Void
    let onUnplace: ([Int]) -> Void
    let onPlace: (Int, Double, Double) -> Void

    func makeNSView(context: Context) -> PlanCanvasView { PlanCanvasView() }
    func updateNSView(_ v: PlanCanvasView, context: Context) {
        v.cellFor = cell; v.onTap = onTap; v.onBox = onBox
        v.onMove = onMove; v.onUnplace = onUnplace; v.onPlace = onPlace
        v.update(symbols, unplaced: unplaced, marks: marks, colours: colours, fitRequest: fitRequest, edit: edit, grid: grid)
    }
}

// MARK: - One symbol (PLN-11)

/// The layers of one fixture's symbol and their subscriptions. Rebuilt only when `symbol`'s cells, parked or number change.
final class PlanNode {
    static let circle: CGFloat = 20, barHeight: CGFloat = 10, segment: CGFloat = 10

    var symbol: PlanSymbol
    let container = CALayer()
    private let body = CALayer()
    private let rings = [CALayer(), CALayer()]
    private let redBar = CALayer()
    private let numberText = PlanNode.text(.center), orderText = PlanNode.text(.left), effectText = PlanNode.text(.right)
    private var subs: [AnyCancellable] = []
    private var halfW: CGFloat = 0, halfH: CGFloat = 0
    private var applied: (PlanMarks, PlanColours)?
    /// The symbol's frame on screen, set when it is positioned (hit test, box, accessibility).
    private(set) var hit = CGRect.zero

    var texts: [CATextLayer] { [numberText, orderText, effectText] }

    private static func text(_ align: CATextLayerAlignmentMode) -> CATextLayer {
        let t = CATextLayer()
        t.alignmentMode = align
        t.fontSize = 10
        t.font = NSFont.monospacedSystemFont(ofSize: 10, weight: .regular)
        return t
    }

    init(_ symbol: PlanSymbol, cell: (Item) -> OutputCell, scale: CGFloat) {
        self.symbol = symbol
        let cells = symbol.cells
        let w = cells == 0 ? Self.circle : CGFloat(cells) * Self.segment
        let h = cells == 0 ? Self.circle : Self.barHeight
        body.bounds = CGRect(x: 0, y: 0, width: w, height: h)
        container.addSublayer(body)
        if cells > 0 { body.borderWidth = 1 }
        // One segment per cell in cell order, cell 1 at the left end; a plain fixture is one round segment.
        for n in 0..<max(cells, 1) {
            let seg = CALayer()
            seg.frame = cells == 0 ? body.bounds : CGRect(x: CGFloat(n) * Self.segment, y: 0, width: Self.segment, height: h)
            seg.name = "seg"
            if cells == 0 { seg.cornerRadius = Self.circle / 2; seg.borderWidth = 1 }
            body.addSublayer(seg)
            if !symbol.parked {
                let item = Item(fixture: symbol.id, cell: cells == 0 ? nil : n + 1)
                subs.append(cell(item).subject.sink { out in
                    CATransaction.begin(); CATransaction.setDisableActions(true)
                    seg.backgroundColor = LampStripe.colour(out)
                    CATransaction.commit()
                })
            }
        }
        for (i, ring) in rings.enumerated() {
            let inset: CGFloat = i == 0 ? -2 : -5
            ring.frame = body.bounds.insetBy(dx: inset, dy: inset)
            ring.borderWidth = i == 0 ? 2 : 1
            ring.cornerRadius = cells == 0 ? (Self.circle - 2 * inset) / 2 : 0
            ring.isHidden = true
            body.addSublayer(ring)
        }
        for layer in [redBar, numberText, orderText, effectText] { container.addSublayer(layer) }
        redBar.isHidden = true; orderText.isHidden = true; effectText.isHidden = true
        numberText.string = String(symbol.number)
        effectText.string = "~"
        // PLN-11: the effect mark follows the fixture's own output.
        subs.append(cell(Item(fixture: symbol.id)).subject.sink { [effectText] out in
            CATransaction.begin(); CATransaction.setDisableActions(true)
            effectText.isHidden = out?.effect != true
            CATransaction.commit()
        })
        for t in texts { t.contentsScale = scale }
        setPlace(symbol)
    }

    /// Rot turns the body clockwise on screen (the layer space is y-up); the marks sit around its bounding box.
    func setPlace(_ s: PlanSymbol) {
        symbol = s
        let a = CGFloat(s.rot) * .pi / 180
        body.transform = CATransform3DMakeRotation(-a, 0, 0, 1)
        let w = body.bounds.width, h = body.bounds.height
        halfW = (abs(w * cos(a)) + abs(h * sin(a))) / 2
        halfH = (abs(w * sin(a)) + abs(h * cos(a))) / 2
        CATransaction.begin(); CATransaction.setDisableActions(true)
        numberText.frame = CGRect(x: -30, y: -halfH - 14, width: 60, height: 12)
        orderText.frame = CGRect(x: halfW + 3, y: halfH - 10, width: 34, height: 12)
        effectText.frame = CGRect(x: -halfW - 16, y: -6, width: 12, height: 12)
        redBar.frame = CGRect(x: -halfW, y: halfH + 3, width: 2 * halfW, height: 3)
        CATransaction.commit()
    }

    /// PLN-12: taps and boxes test the turned body, not `hit`.
    func touches(_ p: CGPoint) -> Bool {
        PlanHit.contains(p, centre: container.position, size: body.bounds.size, rot: symbol.rot, round: symbol.cells == 0)
    }
    func touches(_ box: CGRect) -> Bool {
        PlanHit.intersects(box, centre: container.position, size: body.bounds.size, rot: symbol.rot, round: symbol.cells == 0)
    }

    func position(_ p: CGPoint) {
        container.position = p
        hit = CGRect(x: p.x - halfW, y: p.y - halfH, width: 2 * halfW, height: 2 * halfH)
    }

    /// PLN-11: selected, target and in-programmer marks as on a tile (UI-11).
    func apply(_ m: PlanMarks, _ c: PlanColours) {
        if let a = applied, a.0 == m, a.1 == c { return }
        applied = (m, c)
        CATransaction.begin(); CATransaction.setDisableActions(true)
        let blue = m.dimmed ? (c.blue.copy(alpha: 0.4) ?? c.blue) : c.blue
        let selected = m.order != nil
        rings[0].isHidden = !(selected || m.current)
        rings[1].isHidden = !m.current
        for r in rings { r.borderColor = blue }
        body.borderColor = c.line
        for seg in body.sublayers ?? [] where seg.name == "seg" {
            if symbol.cells == 0 { seg.borderColor = c.line }
            if symbol.parked { seg.backgroundColor = c.fg3 }   // PAT-35: grey, no live colour
        }
        redBar.isHidden = !m.inProgrammer; redBar.backgroundColor = c.red
        numberText.foregroundColor = selected ? blue : c.fg2
        effectText.foregroundColor = c.amber
        if symbol.parked {
            orderText.isHidden = false; orderText.string = "PARK"; orderText.foregroundColor = c.fg2
        } else if let o = m.order {
            orderText.isHidden = false; orderText.string = String(o); orderText.foregroundColor = blue
            orderText.font = NSFont.monospacedSystemFont(ofSize: 10, weight: .semibold)
        } else {
            orderText.isHidden = true
        }
        CATransaction.commit()
    }
}

// MARK: - The canvas (PLN-10, PLN-11, PLN-12)

final class PlanCanvasView: NSView {
    // The view transform lives here, not in SwiftUI state. The layer space is y-up, so the front of the stage
    // (small y) is at the bottom without any flip.
    private var scale: CGFloat = 60
    private var centre = CGPoint.zero
    private var didFit = false
    private var lastFit = 0
    private var nodes: [Int: PlanNode] = [:]
    private var drawOrder: [Int] = []
    private var colours: PlanColours?
    private let boxLayer = CAShapeLayer()
    // The plan area (clipped above the strip) and the Not placed strip (PLN-14) are two layers of the one view.
    private let planLayer = CALayer(), planMask = CALayer(), gridLayer = CAShapeLayer()
    private let stripLayer = CALayer(), stripLine = CALayer()
    private static let stripHeight: CGFloat = 44, slot: CGFloat = 40
    private var stripNodes: [Int: PlanNode] = [:]
    private var stripOrder: [Int] = []
    private var stripScroll: CGFloat = 0
    private var edit = false
    private var grid = 0.5
    private var marks: [Int: PlanMarks] = [:]
    /// PLN-13: places (metres) shown while dragging and until the engine's delta arrives.
    private var local: [Int: CGPoint] = [:]
    /// The symbols a move drags, at where they were, and the one held.
    private var moving: [Int: CGPoint] = [:]
    private var heldID = 0
    /// A strip symbol being dragged onto the plan.
    private var placing: Int?

    var cellFor: (Item) -> OutputCell = { _ in OutputCell() }
    var onTap: (Int) -> Void = { _ in }
    var onBox: ([Int]) -> Void = { _ in }
    var onMove: ([(id: Int, x: Double, y: Double)]) -> Void = { _ in }
    var onUnplace: ([Int]) -> Void = { _ in }
    var onPlace: (Int, Double, Double) -> Void = { _, _, _ in }

    private enum Drag { case tap(Int), pan, box, move, strip(Int) }
    private var drag: Drag?
    private var start = CGPoint.zero, last = CGPoint.zero
    private var moved = false

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.masksToBounds = true   // a symbol panned past the edge must not draw over the title row
        boxLayer.isHidden = true
        boxLayer.lineWidth = 1
        planMask.backgroundColor = NSColor.black.cgColor
        planLayer.mask = planMask
        gridLayer.fillColor = nil
        gridLayer.lineWidth = 1
        gridLayer.isHidden = true
        planLayer.addSublayer(gridLayer)
        planLayer.addSublayer(boxLayer)
        layer?.addSublayer(planLayer)
        stripLayer.masksToBounds = true
        stripLayer.addSublayer(stripLine)
        layer?.addSublayer(stripLayer)
        setAccessibilityRole(.group)
        setAccessibilityLabel("Plan")
    }
    required init?(coder: NSCoder) { nil }

    private var backing: CGFloat { window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2 }
    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        for n in nodes.values { for t in n.texts { t.contentsScale = backing } }
        for n in stripNodes.values { for t in n.texts { t.contentsScale = backing } }
    }

    // MARK: Update from SwiftUI

    func update(_ symbols: [PlanSymbol], unplaced: [PlanUnplaced], marks: [Int: PlanMarks], colours: PlanColours,
                fitRequest: Int, edit: Bool, grid: Double) {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        self.marks = marks; self.edit = edit; self.grid = grid
        let ids = Set(symbols.map(\.id))
        let structureChanged = ids != Set(nodes.keys)
        for id in nodes.keys where !ids.contains(id) { nodes[id]?.container.removeFromSuperlayer(); nodes[id] = nil }
        drawOrder = symbols.map(\.id)
        for s in symbols {
            if let n = nodes[s.id], (n.symbol.cells, n.symbol.parked, n.symbol.number) != (s.cells, s.parked, s.number) {
                n.container.removeFromSuperlayer(); nodes[s.id] = nil   // structure changed: rebuild
            }
            if let n = nodes[s.id] {
                // The engine moved it (or confirmed our drag): the local place is done with.
                if case .move? = drag {} else if n.symbol.x != s.x || n.symbol.y != s.y { local[s.id] = nil }
                if n.symbol != s { n.setPlace(s) }
            } else {
                let n = PlanNode(s, cell: cellFor, scale: backing)
                nodes[s.id] = n
                planLayer.insertSublayer(n.container, below: boxLayer)
            }
            if let o = local[s.id], abs(o.x - CGFloat(s.x)) < 0.0005, abs(o.y - CGFloat(s.y)) < 0.0005 { local[s.id] = nil }
            nodes[s.id]?.apply(marks[s.id] ?? PlanMarks(), colours)
        }
        for id in local.keys where nodes[id] == nil { local[id] = nil }
        // PLN-14: the strip's symbols are plain round ones with the number below.
        let uIds = Set(unplaced.map(\.id))
        for id in stripNodes.keys where !uIds.contains(id) { stripNodes[id]?.container.removeFromSuperlayer(); stripNodes[id] = nil }
        stripOrder = unplaced.map(\.id)
        for u in unplaced {
            if let n = stripNodes[u.id], n.symbol.number != u.number || n.symbol.parked != u.parked {
                n.container.removeFromSuperlayer(); stripNodes[u.id] = nil
            }
            if stripNodes[u.id] == nil {
                let sym = PlanSymbol(id: u.id, number: u.number, x: 0, y: 0, rot: 0, cells: 0, parked: u.parked)
                stripNodes[u.id] = PlanNode(sym, cell: cellFor, scale: backing)
            }
            stripNodes[u.id]?.apply(marks[u.id] ?? PlanMarks(), colours)
        }
        self.colours = colours
        gridLayer.strokeColor = colours.line
        stripLine.backgroundColor = colours.line
        boxLayer.fillColor = colours.blue.copy(alpha: 0.12)
        boxLayer.strokeColor = colours.blue
        // PLN-10: fit once when there is something to fit and a size, and when Fit is pressed.
        if fitRequest != lastFit { lastFit = fitRequest; fit() } else if !didFit { fit() }
        reposition()
        CATransaction.commit()
        if structureChanged { NSAccessibility.post(element: self, notification: .layoutChanged) }
    }

    // MARK: View transform

    /// The strip's height; 0 when every fixture is placed (PLN-14).
    private var stripH: CGFloat { stripOrder.isEmpty ? 0 : Self.stripHeight }
    /// The plan area: the bounds above the strip. The layer space is y-up, so the strip is at y 0.
    private var planRect: CGRect { CGRect(x: 0, y: stripH, width: bounds.width, height: max(bounds.height - stripH, 0)) }
    private var mid: CGPoint { CGPoint(x: planRect.midX, y: planRect.midY) }

    private func point(_ s: PlanSymbol) -> CGPoint {
        let p: CGPoint = local[s.id] ?? CGPoint(x: s.x, y: s.y)
        let x: CGFloat = mid.x + (p.x - centre.x) * scale
        let y: CGFloat = mid.y + (p.y - centre.y) * scale
        return CGPoint(x: x, y: y)
    }

    private func reposition() {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        planLayer.frame = bounds
        planMask.frame = planRect
        stripLayer.frame = CGRect(x: 0, y: 0, width: bounds.width, height: stripH)
        stripLayer.isHidden = stripH == 0
        stripLine.frame = CGRect(x: 0, y: stripH - 1, width: bounds.width, height: 1)
        for n in nodes.values { n.position(point(n.symbol)) }
        layoutStrip()
        drawGrid()
        CATransaction.commit()
    }

    /// PLN-14: the strip's symbols in a row, scrolled sideways; one being dragged out follows the pointer instead.
    private func layoutStrip() {
        let contentW: CGFloat = CGFloat(stripOrder.count) * Self.slot
        stripScroll = min(max(stripScroll, 0), max(contentW - bounds.width, 0))
        for (i, id) in stripOrder.enumerated() where id != placing {
            guard let n = stripNodes[id] else { continue }
            if n.container.superlayer !== stripLayer { n.container.removeFromSuperlayer(); stripLayer.addSublayer(n.container) }
            n.position(CGPoint(x: Self.slot / 2 + CGFloat(i) * Self.slot - stripScroll, y: 26))
        }
    }

    /// PLN-13: grid lines every `grid` metres over the plan area while Edit is on; none when they would be under 8 pt apart.
    private func drawGrid() {
        let step: CGFloat = CGFloat(grid) * scale
        guard edit, grid > 0, step >= 8, scale > 0 else { gridLayer.isHidden = true; return }
        let r = planRect, g = CGFloat(grid)
        let path = CGMutablePath()
        let kx0 = Int(((centre.x + (r.minX - mid.x) / scale) / g).rounded(.down))
        let kx1 = Int(((centre.x + (r.maxX - mid.x) / scale) / g).rounded(.up))
        for k in kx0...max(kx0, kx1) {
            let x: CGFloat = mid.x + (CGFloat(k) * g - centre.x) * scale
            path.move(to: CGPoint(x: x, y: r.minY)); path.addLine(to: CGPoint(x: x, y: r.maxY))
        }
        let ky0 = Int(((centre.y + (r.minY - mid.y) / scale) / g).rounded(.down))
        let ky1 = Int(((centre.y + (r.maxY - mid.y) / scale) / g).rounded(.up))
        for k in ky0...max(ky0, ky1) {
            let y: CGFloat = mid.y + (CGFloat(k) * g - centre.y) * scale
            path.move(to: CGPoint(x: r.minX, y: y)); path.addLine(to: CGPoint(x: r.maxX, y: y))
        }
        gridLayer.path = path
        gridLayer.isHidden = false
    }

    override func layout() {
        super.layout()
        if !didFit { fit() }
        reposition()
    }

    /// PLN-10: the bounding box of the placed fixtures with a 40 pt margin; one fixture, or none apart, centres at 60 pt/m.
    private func fit() {
        guard !nodes.isEmpty, bounds.width > 0, planRect.height > 0 else { return }
        let xs = nodes.values.map { CGFloat($0.symbol.x) }, ys = nodes.values.map { CGFloat($0.symbol.y) }
        guard let x0 = xs.min(), let x1 = xs.max(), let y0 = ys.min(), let y1 = ys.max() else { return }
        centre = CGPoint(x: (x0 + x1) / 2, y: (y0 + y1) / 2)
        let aw = max(bounds.width - 80, 1), ah = max(planRect.height - 80, 1)
        let sx = x1 > x0 ? aw / (x1 - x0) : .infinity, sy = y1 > y0 ? ah / (y1 - y0) : .infinity
        scale = min(sx, sy).isFinite ? min(sx, sy) : 60
        scale = min(max(scale, 5), 1000)
        didFit = true
    }

    private func zoom(by factor: CGFloat, at p: CGPoint) {
        let m = CGPoint(x: centre.x + (p.x - mid.x) / scale, y: centre.y + (p.y - mid.y) / scale)
        scale = min(max(scale * factor, 5), 1000)
        centre = CGPoint(x: m.x - (p.x - mid.x) / scale, y: m.y - (p.y - mid.y) / scale)
        reposition()
    }

    /// The content follows the movement of (dx, dy) view points.
    private func pan(dx: CGFloat, dy: CGFloat) {
        centre = CGPoint(x: centre.x - dx / scale, y: centre.y - dy / scale)
        reposition()
    }

    override func scrollWheel(with event: NSEvent) {
        if stripH > 0, convert(event.locationInWindow, from: nil).y < stripH {
            // PLN-14: over the strip, a wheel or a swipe scrolls it sideways.
            let d: CGFloat = abs(event.scrollingDeltaX) > abs(event.scrollingDeltaY) ? event.scrollingDeltaX : event.scrollingDeltaY
            stripScroll -= event.hasPreciseScrollingDeltas ? d : d * Self.slot   // a wheel tick moves one symbol
            CATransaction.begin(); CATransaction.setDisableActions(true)
            layoutStrip()
            CATransaction.commit()
            return
        }
        if event.hasPreciseScrollingDeltas {
            pan(dx: event.scrollingDeltaX, dy: -event.scrollingDeltaY)   // event deltas run y-down
        } else {
            zoom(by: pow(1.1, min(max(event.scrollingDeltaY, -5), 5)), at: convert(event.locationInWindow, from: nil))
        }
    }

    override func magnify(with event: NSEvent) {
        zoom(by: 1 + event.magnification, at: convert(event.locationInWindow, from: nil))
    }

    // MARK: Mouse (PLN-12)

    /// Topmost (last drawn) symbol under `p`.
    private func node(at p: CGPoint) -> PlanNode? {
        for id in drawOrder.reversed() { if let n = nodes[id], n.touches(p) { return n } }
        return nil
    }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        start = p; last = p; moved = false
        moving = [:]
        if !local.isEmpty { local = [:]; reposition() }   // a drag the engine refused shows its real place again
        if event.modifierFlags.contains(.option) { drag = .pan }
        else if stripH > 0, p.y < stripH {
            drag = stripOrder.first(where: { stripNodes[$0]?.touches(p) == true }).map { Drag.strip($0) }
        }
        else if let n = node(at: p) { drag = .tap(n.symbol.id) }
        else { drag = .box }
    }

    /// PLN-13: the symbol held and, when it is selected, every selected placed fixture start moving.
    private func beginMove(_ held: Int) {
        let ids: [Int] = marks[held]?.order != nil ? drawOrder.filter { marks[$0]?.order != nil } : [held]
        var at: [Int: CGPoint] = [:]
        for id in ids {
            guard let n = nodes[id] else { continue }
            at[id] = local[id] ?? CGPoint(x: n.symbol.x, y: n.symbol.y)
        }
        moving = at
        heldID = held
        drag = .move
    }

    /// PLN-13: the held symbol snaps to the plan grid (⌘: not) and the others keep their distance to it.
    private func dragMove(_ p: CGPoint, snap: Bool) {
        guard let h = moving[heldID] else { return }
        let drop = CGPoint(x: h.x + (p.x - start.x) / scale, y: h.y + (p.y - start.y) / scale)
        let off = PlanSnap.offset(held: h, drop: drop, grid: grid, snap: snap)
        for (id, from) in moving { local[id] = PlanSnap.place(from, by: off) }
        reposition()
    }

    /// PLN-14: a strip symbol follows the pointer over the plan.
    private func follow(_ id: Int, _ p: CGPoint) {
        placing = id
        guard let n = stripNodes[id] else { return }
        CATransaction.begin(); CATransaction.setDisableActions(true)
        if n.container.superlayer !== planLayer { n.container.removeFromSuperlayer(); planLayer.addSublayer(n.container) }
        n.position(p)
        CATransaction.commit()
    }

    override func mouseDragged(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        if hypot(p.x - start.x, p.y - start.y) > 4 { moved = true }
        switch drag {
        case .pan: pan(dx: p.x - last.x, dy: p.y - last.y)
        case .box where moved:
            CATransaction.begin(); CATransaction.setDisableActions(true)
            boxLayer.path = CGPath(rect: Self.rect(start, p), transform: nil)
            boxLayer.isHidden = false
            CATransaction.commit()
        case .tap(let id) where moved && edit:
            beginMove(id)
            dragMove(p, snap: !event.modifierFlags.contains(.command))
        case .move: dragMove(p, snap: !event.modifierFlags.contains(.command))
        case .strip(let id) where moved && edit: follow(id, p)
        default: break
        }
        last = p
    }

    override func mouseUp(with event: NSEvent) {
        defer { drag = nil; boxLayer.isHidden = true }
        let p = convert(event.locationInWindow, from: nil)
        switch drag {
        case .tap(let id) where !moved:
            if nodes[id]?.symbol.parked == false { onTap(id) }   // PAT-35: a parked fixture is not tappable
        case .move:
            let ids: [Int] = moving.keys.sorted()
            if stripH > 0, p.y < stripH {
                // PLN-14: dropped on the strip, they are unplaced.
                for id in ids { local[id] = nil }
                onUnplace(ids)
            } else {
                // PLN-13: one `patch.place_each`, so the drag is one undo step.
                let places: [(id: Int, x: Double, y: Double)] = ids.compactMap { id in
                    local[id].map { (id: id, x: Double($0.x), y: Double($0.y)) }
                }
                onMove(places)
            }
            moving = [:]
            reposition()
        case .strip(let id):
            if !moved {
                if stripNodes[id]?.symbol.parked == false { onTap(id) }
            } else if edit, placing == id, p.y >= stripH {
                // PLN-14: the drop point on the plan, snapped (⌘: not).
                let m = CGPoint(x: centre.x + (p.x - mid.x) / scale, y: centre.y + (p.y - mid.y) / scale)
                let off = PlanSnap.offset(held: .zero, drop: m, grid: grid, snap: !event.modifierFlags.contains(.command))
                let q = PlanSnap.place(.zero, by: off)
                onPlace(id, Double(q.x), Double(q.y))
            }
            placing = nil
            CATransaction.begin(); CATransaction.setDisableActions(true)
            layoutStrip()   // back to its slot until the engine's delta moves it to the plan
            CATransaction.commit()
        case .box where moved:
            let box = Self.rect(start, p)
            let hits = drawOrder.compactMap { nodes[$0] }.filter { !$0.symbol.parked && $0.touches(box) }
            onBox(Self.dragOrder(hits.map { (id: $0.symbol.id, number: $0.symbol.number, at: $0.container.position) }, from: start, to: p))
        default: break
        }
    }

    private static func rect(_ a: CGPoint, _ b: CGPoint) -> CGRect {
        CGRect(x: min(a.x, b.x), y: min(a.y, b.y), width: abs(a.x - b.x), height: abs(a.y - b.y))
    }

    /// PLN-12: the fixtures in the direction of the drag: ordered by where each centre lies along the line from
    /// `start` to `end` (its projection on end − start), ties by user number. Left→right gives a row left to right,
    /// right→left the same row reversed.
    static func dragOrder(_ items: [(id: Int, number: Int, at: CGPoint)], from start: CGPoint, to end: CGPoint) -> [Int] {
        let dx: CGFloat = end.x - start.x, dy: CGFloat = end.y - start.y
        let len: CGFloat = max(hypot(dx, dy), 0.000_001)
        // Rounded to 0.01 pt, so float noise still ties.
        func key(_ p: CGPoint) -> CGFloat {
            let along: CGFloat = (p.x - start.x) * dx + (p.y - start.y) * dy
            return (along / len * 100).rounded()
        }
        let keyed: [(id: Int, number: Int, key: CGFloat)] = items.map { (id: $0.id, number: $0.number, key: key($0.at)) }
        return keyed.sorted { $0.key != $1.key ? $0.key < $1.key : $0.number < $1.number }.map { $0.id }
    }

    // MARK: Accessibility

    private final class Element: NSAccessibilityElement {
        var press: () -> Void = {}
        override func accessibilityPerformPress() -> Bool { press(); return true }
    }

    override func accessibilityChildren() -> [Any]? {
        // PLN-14: the strip's symbols, not placed.
        let notPlaced: [Element] = stripOrder.compactMap { stripNodes[$0] }.map { n in
            let e = Element()
            e.setAccessibilityRole(.button)
            e.setAccessibilityLabel("Fixture \(n.symbol.number), not placed")
            e.setAccessibilityParent(self)
            e.setAccessibilityFrameInParentSpace(n.hit)
            let id = n.symbol.id, parked = n.symbol.parked, tap = onTap
            e.press = { if !parked { tap(id) } }
            return e
        }
        let placed: [Element] = drawOrder.compactMap { nodes[$0] }.map { n in
            let e = Element()
            e.setAccessibilityRole(.button)
            e.setAccessibilityLabel("Fixture \(n.symbol.number)")
            e.setAccessibilityParent(self)
            e.setAccessibilityFrameInParentSpace(n.hit)
            let id = n.symbol.id, parked = n.symbol.parked, tap = onTap
            e.press = { if !parked { tap(id) } }
            return e
        }
        return placed + notPlaced
    }
}
