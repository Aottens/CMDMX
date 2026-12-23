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
    /// PLN-28: in the Plan window; its Edit is `UIState.planWindowEdit`, and it has no switch, Expand or Pop out.
    var popOut = false
    @Environment(\.openWindow) private var openWindow
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    /// PLN-10: Fit bumps this; the canvas fits when it changes.
    @State private var fitRequest = 0
    /// PLN-16: "Other…" asks for a grid size typed.
    @State private var askGrid = false
    @State private var gridText = ""
    /// ZON-17: Zone is on; the next drag on an empty plan draws a zone.
    @State private var drawZone = false
    /// ZON-26: which view of the rig the canvas shows; per window, not remembered.
    @State private var side = PlanSide.top

    var body: some View {
        // The same marks as a Fixtures tile (UI-05, UI-11).
        let order = FixturesWindow.order(programmer.selection, positions: programmer.positions)
        let subSelection = programmer.targets != programmer.selection
        let targets = Set(programmer.targets)
        let inProgrammer = Set(programmer.inProgrammer)

        var placedList: [(handle: Int, f: FixtureInfo, p: Place)] = []
        var marks: [Int: PlanMarks] = [:]
        var unplaced: [(handle: Int, f: FixtureInfo)] = []
        for f in engine.fixtures {
            let item = Item(fixture: f.id)
            let o = order[item]
            marks[f.id] = PlanMarks(order: o, current: subSelection && targets.contains(item),
                                    dimmed: subSelection && o != nil && !targets.contains(item),
                                    inProgrammer: inProgrammer.contains(item))
            let h: Int = f.handle.map { $0.page * 1000 + $0.slot } ?? Int.max   // PLN-14: handle order, the rest after by number
            guard let p = f.place else { unplaced.append((handle: h, f: f)); continue }
            placedList.append((handle: h, f: f, p: p))
        }
        func before(_ a: (handle: Int, f: FixtureInfo), _ b: (handle: Int, f: FixtureInfo)) -> Bool {
            a.handle != b.handle ? a.handle < b.handle : a.f.number < b.f.number
        }
        // PLN-23: drawn in handle order, a later one on top.
        // ZON-26: the canvas gets view coordinates, whatever the view.
        let symbols: [PlanSymbol] = placedList.sorted { before(($0.handle, $0.f), ($1.handle, $1.f)) }.map { item -> PlanSymbol in
            let v = side.view(x: item.p.x, y: item.p.y, z: item.p.z)
            return PlanSymbol(id: item.f.id, number: item.f.number, x: v.a, y: v.b, rot: side.symbolRot(item.p.rot), cells: item.f.cells,
                              kind: item.f.kind, parked: item.f.parked)
        }
        let strip: [PlanUnplaced] = unplaced.sorted(by: before)
            .map { PlanUnplaced(id: $0.f.id, number: $0.f.number, cells: $0.f.cells, kind: $0.f.kind, parked: $0.f.parked) }
        let editing = popOut ? ui.planWindowEdit : ui.planEdit == workspace
        let expanded = ui.planExpand == workspace
        let colours = PlanColours(blue: NSColor(t.blue).cgColor, red: NSColor(t.red).cgColor, amber: NSColor(t.amber).cgColor,
                                  fg2: NSColor(t.fg2).cgColor, fg3: NSColor(t.fg3).cgColor, line: NSColor(t.line).cgColor,
                                  bg: NSColor(t.bg).cgColor)
        let placed = symbols.count
        let selectedItems = Set(programmer.selection)
        let planZones: [PlanZone] = engine.zones.sorted { $0.order < $1.order }.compactMap {
            PlanZoneMap.zone($0, side: side, selected: selectedItems.contains(Item(fixture: $0.fixture)))
        }

        // The switch and the buttons never shrink; the info gives way first (the Plan's row is the fullest).
        // FIX-33, FIX-141: the switch, Edit and Fit stay in the row; the rest goes in one ⋯ menu, so the title keeps
        // its room at the usual widths.
        // FIX-141: the Composer button shows on the row when the row fits with the title whole, else it is in ⋯.
        @ViewBuilder func accessoryRow(composerInRow: Bool) -> some View {
            HStack(spacing: 8) {
                if !popOut, let switcher { WindowSwitch(view: switcher) }
                // ZON-26: Top, Front or Side.
                PlanSideSwitch(side: $side)
                // PLN-13: Edit unlocks the plan; it changes nothing in the programmer.
                Button("Edit") { if popOut { ui.planWindowEdit = !editing } else { ui.planEdit = editing ? nil : workspace } }
                    .buttonStyle(FlatButton(fill: editing ? .blue : nil, compact: true))
                Button("Fit") { fitRequest += 1 }.buttonStyle(FlatButton(compact: true))
                // ZON-18 (FIX-141): the Composer, visible on the title row; it opens a window of its own.
                if composerInRow {
                    Button("Composer") { openWindow(id: "composer") }.buttonStyle(FlatButton(compact: true))
                        .help("Open the Composer: zones, layers and media (⌥⌘Z)")
                }
                Menu("⋯") {
                    if editing {
                        // ZON-17: draw a zone with a drag, or make one around the selection.
                        Toggle("Draw Zone", isOn: $drawZone)
                        Button("Zone from Selection") { engine.zoneFromSelection(name: nextZoneName(), plane: side.plane) }
                            .disabled(programmer.selection.isEmpty)
                        // PLN-16: the plan grid; it only matters while placing, so it shows in Edit.
                        Menu("Grid \(planNumber(engine.planGrid)) m") {
                            ForEach([0.1, 0.25, 0.5, 1, 2], id: \.self) { g in
                                Button("\(planNumber(g)) m") { engine.settingsPlan(grid: g) }
                            }
                            Button("Other…") { gridText = planNumber(engine.planGrid); askGrid = true }
                        }
                        Divider()
                    }
                    // ZON-18: the Composer, in a window of its own, when the row has no room for its button.
                    if !composerInRow { Button("Composer") { openWindow(id: "composer") } }
                    if !popOut {
                        // PLN-25: the Plan takes the whole window grid of this workspace.
                        Toggle("Expand", isOn: Binding(get: { expanded }, set: { ui.planExpand = $0 ? workspace : nil }))
                        // PLN-28: the Plan window; open already, this brings it to the front.
                        Button("Pop Out") { openWindow(id: "plan") }
                    }
                }
                .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize()
                .help(composerInRow ? "Zones, grid, Expand and Pop Out" : "Zones, grid, Composer, Expand and Pop Out")
                // ZON-17: while a zone is being drawn, the row says so (the toggle is in the menu).
                if editing && drawZone {
                    Button("Zone") { drawZone = false }.buttonStyle(FlatButton(fill: .blue, compact: true))
                }
            }
            .fixedSize()
        }

        return PanelWindow(
            title: "Plan",   // as Groups shows its own title (UI-88)
            info: "Plan · \(placed) placed · \(engine.fixtures.count - placed) not placed",
            accessory: {
                ViewThatFits(in: .horizontal) {
                    accessoryRow(composerInRow: true)
                    accessoryRow(composerInRow: false)
                }
                .layoutPriority(1)
            }
        ) {
            ZStack {
                PlanCanvas(symbols: symbols, unplaced: strip, marks: marks, colours: colours, fitRequest: fitRequest,
                           edit: editing, grid: engine.planGrid, side: side,
                           zones: planZones, previews: engine.liveZones, zoneDraw: editing && drawZone,
                           onZoneTap: zoneTap, onZoneSet: zoneSet,
                           onZoneCreate: zoneCreate,
                           cell: { engine.live.cell($0) }, onTap: tap, onBox: box, onEmpty: deselect,
                           onMove: move, onUnplace: { engine.patchUnplace(ids: $0) },
                           onPlace: place)
                if placed == 0 {
                    // Above the strip, which is 44 pt high when it shows.
                    Text("No fixture is placed yet.").font(Typo.ui()).foregroundStyle(t.fg3).allowsHitTesting(false)
                        .padding(.bottom, strip.isEmpty ? 0 : 44)
                }
            }
        }
        .alert("Plan grid (m)", isPresented: $askGrid) {
            TextField("metres", text: $gridText).numberEntry()
            Button("Set") {
                if let g = PlanSnap.number(gridText), g > 0 {
                    engine.settingsPlan(grid: g)
                }
            }
            Button("Cancel", role: .cancel) {}
        }
        .onDisappear {   // PLN-13, PLN-25: switching this window to Fixtures or Groups gives the grid back
            if popOut { ui.planWindowEdit = false; return }   // PLN-29
            if ui.planEdit == workspace { ui.planEdit = nil }
            if ui.planExpand == workspace { ui.planExpand = nil }
        }
    }

    /// ZON-26: a drag in a view changes the two coordinates it shows; the third is the fixture's own.
    private func move(_ places: [(id: Int, x: Double, y: Double)]) {
        let own = Dictionary(engine.fixtures.compactMap { f in f.place.map { (f.id, $0) } }, uniquingKeysWith: { a, _ in a })
        engine.patchPlaceEach(places.map { p in
            let o = own[p.id]
            switch side {
            case .top: return (id: p.id, x: p.x, y: p.y, z: nil)
            case .front: return (id: p.id, x: p.x, y: o?.y ?? 0, z: p.y)
            case .side: return (id: p.id, x: o?.x ?? 0, y: p.x, z: p.y)
            }
        })
    }

    /// ZON-26: from the strip: only the two coordinates of the view; the engine keeps the third at 0.
    private func place(_ id: Int, _ a: Double, _ b: Double) {
        switch side {
        case .top: engine.patchPlace(ids: [id], x: a, y: b)
        case .front: engine.patchPlace(ids: [id], x: a, z: b)
        case .side: engine.patchPlace(ids: [id], y: a, z: b)
        }
    }

    /// ZON-26: a zone drawn in a view stands on its plane, 0 on the third coordinate.
    private func zoneCreate(_ r: ZoneRect) {
        drawZone = false
        let o = side.back(a: r.x, b: r.y, x: 0, y: 0, z: 0)
        engine.zoneCreate(name: nextZoneName(), rect: ZoneRect(x: o.x, y: o.y, z: o.z, w: r.w, h: r.h, rot: r.rot), plane: side.plane)
    }

    /// ZON-26: an edit of a zone as the view shows it, turned into the zone's own rect or box.
    private func zoneSet(_ id: Int, _ r: ZoneRect) {
        guard let z = engine.zones.first(where: { $0.id == id }) else { return }
        let change = PlanZoneMap.back(z, r, side: side)
        if let box = change.box { engine.zoneSet(id, box: box) } else if let rect = change.rect { engine.zoneSet(id, rect: rect) }
    }

    /// ZON-17: "Zone N", N the lowest number no zone is named so.
    private func nextZoneName() -> String {
        let names = Set(engine.zones.map(\.name))
        var n = 1
        while names.contains("Zone \(n)") { n += 1 }
        return "Zone \(n)"
    }

    /// ZON-17: a tap on a zone's name selects its fixture, as a tap on a symbol would.
    private func zoneTap(_ fixture: Int) {
        if ui.function == .move { return engine.say("Move: tap the fixture buttons in Fixtures.") }
        engine.selectFixture(fixture)
    }

    /// PLN-12: a tap on a symbol is a tile tap (UI-11).
    private func tap(_ id: Int) {
        if ui.function == .move { return engine.say("Move: tap the fixture buttons in Fixtures.") }
        guard let f = engine.fixtures.first(where: { $0.id == id }) else { return }
        FixturesWindow.tapFixture(id, cells: f.cells, ui: ui, engine: engine)
    }

    /// PLN-34: a click on empty plan empties the selection; not while Record or a function is armed.
    private func deselect() {
        guard !ui.recordArmed, ui.function == nil, !engine.programmer.selection.isEmpty else { return }
        engine.deselect()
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
    let id, number, cells: Int
    let kind: PlanKind
    let parked: Bool
}

struct PlanSymbol: Equatable {
    let id, number: Int
    let x, y, rot: Double
    let cells: Int
    let kind: PlanKind
    let parked: Bool
}

/// UI-11 marks of one symbol; selected = has an order.
struct PlanMarks: Equatable {
    var order: Int?
    var current = false, dimmed = false, inProgrammer = false
}

struct PlanColours: Equatable {
    let blue, red, amber, fg2, fg3, line, bg: CGColor
}

/// ZON-26: Top · Front · Side; a view of its own, so it redraws only when the view changes (UI-70).
private struct PlanSideSwitch: View {
    @Binding var side: PlanSide
    var body: some View {
        HStack(spacing: 2) {
            ForEach(PlanSide.allCases, id: \.self) { s in
                Button(s.rawValue) { side = s }.buttonStyle(FlatButton(fill: side == s ? .blue : nil, compact: true))
            }
        }.fixedSize()
    }
}

struct PlanCanvas: NSViewRepresentable {
    let symbols: [PlanSymbol]
    let unplaced: [PlanUnplaced]
    let marks: [Int: PlanMarks]
    let colours: PlanColours
    let fitRequest: Int
    let edit: Bool
    let grid: Double
    let side: PlanSide
    let zones: [PlanZone]
    let previews: LiveZones
    let zoneDraw: Bool
    let onZoneTap: (Int) -> Void
    let onZoneSet: (Int, ZoneRect) -> Void
    let onZoneCreate: (ZoneRect) -> Void
    let cell: (Item) -> OutputCell
    let onTap: (Int) -> Void
    let onBox: ([Int]) -> Void
    let onEmpty: () -> Void
    let onMove: ([(id: Int, x: Double, y: Double)]) -> Void
    let onUnplace: ([Int]) -> Void
    let onPlace: (Int, Double, Double) -> Void

    func makeNSView(context: Context) -> PlanCanvasView { PlanCanvasView() }
    func updateNSView(_ v: PlanCanvasView, context: Context) {
        v.cellFor = cell; v.onTap = onTap; v.onBox = onBox; v.onEmpty = onEmpty
        v.onMove = onMove; v.onUnplace = onUnplace; v.onPlace = onPlace
        v.onZoneTap = onZoneTap; v.onZoneSet = onZoneSet; v.onZoneCreate = onZoneCreate
        v.previews = previews
        v.update(symbols, unplaced: unplaced, marks: marks, colours: colours, fitRequest: fitRequest, edit: edit, grid: grid,
                 side: side, zones: zones, zoneDraw: zoneDraw)
    }
}

// MARK: - One symbol (PLN-11, PLN-20..23)

/// The layers of one fixture's symbol and their subscriptions. Rebuilt only when `symbol`'s kind, cells, parked or number
/// change. The paths are centred on the container and rebuilt when the zoom (its size) or the rot changes, never per tick.
final class PlanNode {
    var symbol: PlanSymbol
    let container = CALayer()
    private let body = CALayer()   // turned by rot; the marks stay upright around it
    /// A bar has one part per cell (fill and rim are one layer); any other kind has one part (a fill layer and a rim layer).
    private var parts: [(fill: CAShapeLayer, rim: CAShapeLayer)] = []
    private var live: [(fill: [Double]?, rim: [Double])] = []
    private let ring = CAShapeLayer(), badge = CAShapeLayer(), dot = CAShapeLayer()
    private let numberText = PlanNode.text(12, .semibold), badgeText = PlanNode.text(9, .semibold), effectText = PlanNode.text(10, .regular)
    private var subs: [AnyCancellable] = []
    private var applied: (PlanMarks, PlanColours)?
    private var colours: PlanColours?
    private let fixed: CGFloat?
    private var scale: CGFloat = 0
    /// The symbol's size on screen (PLN-20) and its frame, set when it is positioned (hit test, box, accessibility).
    private(set) var size = CGSize.zero
    private(set) var hit = CGRect.zero
    private var half = CGSize.zero

    var texts: [CATextLayer] { [numberText, badgeText, effectText] }
    private var isBar: Bool { symbol.kind == .bar }
    private var isRound: Bool { symbol.kind == .mover || symbol.kind == .wash || symbol.kind == .other }

    private static func text(_ size: CGFloat, _ weight: NSFont.Weight) -> CATextLayer {
        let t = CATextLayer()
        t.alignmentMode = .center
        t.fontSize = size
        t.font = NSFont.monospacedSystemFont(ofSize: size, weight: weight)
        t.isHidden = true
        return t
    }

    /// `fixed`: the Not placed strip draws every symbol that many pt across (a bar as a square), whatever the zoom.
    init(_ symbol: PlanSymbol, cell: (Item) -> OutputCell, scale: CGFloat, fixed: CGFloat? = nil) {
        self.symbol = symbol
        self.fixed = fixed
        container.addSublayer(body)
        let n = isBar ? max(symbol.cells, 1) : 1
        live = Array(repeating: (fill: nil, rim: [1, 1, 1]), count: n)
        for k in 0..<n {
            let fill = CAShapeLayer(), rim = isBar ? fill : CAShapeLayer()
            rim.lineWidth = 2
            rim.lineDashPattern = symbol.parked ? [3, 3] : nil   // PLN-23: a parked fixture has a dashed rim
            if !isBar { fill.strokeColor = nil; rim.fillColor = nil }
            body.addSublayer(fill)
            if rim !== fill { body.addSublayer(rim) }
            parts.append((fill: fill, rim: rim))
            if !symbol.parked {
                // A bar's cell has its own colour; any other kind shows the fixture's own (PLN-22).
                let item = Item(fixture: symbol.id, cell: isBar && symbol.cells > 0 ? k + 1 : nil)
                subs.append(cell(item).subject.sink { [weak self] out in self?.liveChanged(k, out) })
            }
        }
        ring.fillColor = nil
        for layer in [ring, badge, dot, numberText, badgeText, effectText] { container.addSublayer(layer) }
        ring.isHidden = true; badge.isHidden = true; dot.isHidden = true
        numberText.string = String(symbol.number)
        effectText.string = "~"
        badgeText.foregroundColor = NSColor.white.cgColor
        // PLN-11: the effect mark follows the fixture's own output.
        subs.append(cell(Item(fixture: symbol.id)).subject.sink { [effectText] out in
            CATransaction.begin(); CATransaction.setDisableActions(true)
            effectText.isHidden = out?.effect != true
            CATransaction.commit()
        })
        for t in texts { t.contentsScale = scale }
        CATransaction.begin(); CATransaction.setDisableActions(true)
        relayout()
        CATransaction.commit()
    }

    private static func cg(_ c: [Double]) -> CGColor {
        guard c.count == 3, let space = CGColorSpace(name: CGColorSpace.linearSRGB),
              let col = CGColor(colorSpace: space, components: [c[0], c[1], c[2], 1]) else { return CGColor(gray: 0, alpha: 1) }
        return col
    }

    /// UI-71: the live colour goes straight to the layers.
    private func liveChanged(_ k: Int, _ out: FixtureOutput?) {
        let i = out?.i ?? 0
        live[k] = (fill: PlanLook.fill(out?.rgb, i: i), rim: PlanLook.rim(out?.rgb, i: i))
        CATransaction.begin(); CATransaction.setDisableActions(true)
        paint(k)
        CATransaction.commit()
    }

    /// PLN-22: fill = colour at its intensity (the plan's background at 0 %), rim = the colour at full or a lighter tint.
    private func paint(_ k: Int) {
        guard let c = colours, parts.indices.contains(k), live.indices.contains(k) else { return }
        let p = parts[k], l = live[k]
        if symbol.parked {
            p.fill.fillColor = nil; p.rim.strokeColor = c.fg3   // PAT-35: grey, no live colour
        } else {
            p.fill.fillColor = l.fill.map(Self.cg) ?? c.bg
            p.rim.strokeColor = Self.cg(l.rim)
        }
        if k == parts.count / 2 {   // PLN-23: the number reads on the (middle) fill
            // A bar's number sits on a small plate of the plan's background, so it reads over any cell.
            numberText.backgroundColor = isBar ? c.bg : nil
            numberText.foregroundColor = symbol.parked || isBar ? c.fg2
                : l.fill.map { PlanLook.darkText($0) ? CGColor(gray: 0.07, alpha: 1) : CGColor(gray: 1, alpha: 1) } ?? c.fg2
        }
    }

    // MARK: Paths

    /// The symbol's outline, grown by `outset` (negative: inside).
    private func outline(_ outset: CGFloat) -> CGPath {
        let r = CGRect(x: -size.width / 2, y: -size.height / 2, width: size.width, height: size.height).insetBy(dx: -outset, dy: -outset)
        if isRound { return CGPath(ellipseIn: r, transform: nil) }
        let radius = min(symbol.kind == .dimmer ? 0.22 * min(size.width, size.height) : 3, r.width / 2, r.height / 2)
        return CGPath(roundedRect: r, cornerWidth: radius, cornerHeight: radius, transform: nil)
    }

    /// PLN-21: size, paths and the marks' places; for a new zoom or rot.
    private func relayout() {
        size = fixed.map { CGSize(width: $0, height: $0) } ?? PlanLook.size(kind: symbol.kind, cells: symbol.cells, scale: scale)
        let across = min(size.width, size.height)
        if isBar {
            let cw = size.width / CGFloat(parts.count), inset = min(1, cw / 4)
            for (k, p) in parts.enumerated() {
                let r = CGRect(x: -size.width / 2 + CGFloat(k) * cw, y: -size.height / 2, width: cw, height: size.height)
                    .insetBy(dx: inset, dy: 1)
                p.fill.path = CGPath(roundedRect: r, cornerWidth: min(3, r.width / 2), cornerHeight: min(3, r.height / 2), transform: nil)
            }
        } else if let p = parts.first {
            let fillPath = outline(-1)
            p.fill.path = fillPath
            if symbol.kind == .mover {
                // A yoke seen from above: the rim open for 70° at its back, a tick at its front (rot 0 is up).
                let rr = across / 2 - 1, m = CGMutablePath()
                m.addArc(center: .zero, radius: rr, startAngle: -55 * .pi / 180, endAngle: -125 * .pi / 180, clockwise: false)
                m.move(to: CGPoint(x: 0, y: rr - 3)); m.addLine(to: CGPoint(x: 0, y: rr + 3))
                p.rim.path = m
            } else {
                p.rim.path = fillPath
            }
        }
        let a = CGFloat(symbol.rot) * .pi / 180
        body.transform = CATransform3DMakeRotation(-a, 0, 0, 1)   // rot turns clockwise on screen (the layer space is y-up)
        half = CGSize(width: (abs(size.width * cos(a)) + abs(size.height * sin(a))) / 2,
                      height: (abs(size.width * sin(a)) + abs(size.height * cos(a))) / 2)
        let b = PlanLook.badge(size: size, rot: symbol.rot)
        badge.path = CGPath(ellipseIn: b, transform: nil)
        badgeText.frame = CGRect(x: b.minX, y: b.midY - 5.5, width: b.width, height: 11)
        dot.path = CGPath(ellipseIn: PlanLook.dot(size: size, rot: symbol.rot), transform: nil)
        effectText.frame = CGRect(x: -6, y: -half.height - 1, width: 12, height: 12)
        let font = PlanLook.numberFont(size, digits: String(symbol.number).count)
        numberText.fontSize = font
        numberText.font = NSFont.monospacedSystemFont(ofSize: font, weight: .semibold)
        let textW = isBar ? 0.6 * font * CGFloat(String(symbol.number).count) + 6 : 64
        numberText.frame = CGRect(x: -textW / 2, y: -font * 0.62, width: textW, height: font * 1.25)
        numberText.cornerRadius = 3
        numberText.isHidden = false   // PLN-23 (owner, 2026-12-06): always, inside the symbol
        if applied != nil { ring.path = outline(1 + ringWidth / 2) }
    }

    private var ringWidth: CGFloat { applied?.0.current == true ? 3.5 : 2 }

    /// PLN-20: a new zoom; the paths are rebuilt only when the size changes.
    func setScale(_ s: CGFloat) {
        guard fixed == nil, s != scale else { return }
        scale = s
        relayout()
    }

    func setPlace(_ s: PlanSymbol) {
        let turned = s.rot != symbol.rot
        symbol = s
        if turned { CATransaction.begin(); CATransaction.setDisableActions(true); relayout(); CATransaction.commit() }
    }

    /// PLN-12: taps and boxes test the turned body, not `hit`.
    func touches(_ p: CGPoint) -> Bool {
        PlanHit.contains(p, centre: container.position, size: size, rot: symbol.rot, round: isRound)
    }
    func touches(_ box: CGRect) -> Bool {
        PlanHit.intersects(box, centre: container.position, size: size, rot: symbol.rot, round: isRound)
    }

    func position(_ p: CGPoint) {
        container.position = p
        hit = CGRect(x: p.x - half.width, y: p.y - half.height, width: 2 * half.width, height: 2 * half.height)
    }

    /// PLN-23: selected, target and in-programmer marks as on a tile (UI-11).
    func apply(_ m: PlanMarks, _ c: PlanColours) {
        if let a = applied, a.0 == m, a.1 == c { return }
        applied = (m, c)
        colours = c
        CATransaction.begin(); CATransaction.setDisableActions(true)
        let blue = m.dimmed ? (c.blue.copy(alpha: 0.4) ?? c.blue) : c.blue
        // The current target gets a thick blue ring tight to the rim, a selected fixture a thin one.
        ring.isHidden = !(m.order != nil || m.current)
        ring.strokeColor = blue
        ring.lineWidth = ringWidth
        ring.path = outline(1 + ringWidth / 2)
        badge.isHidden = m.order == nil
        badge.fillColor = blue
        badgeText.isHidden = m.order == nil
        badgeText.string = m.order.map(String.init)
        dot.isHidden = !m.inProgrammer
        dot.fillColor = c.red
        effectText.foregroundColor = c.amber
        for k in parts.indices { paint(k) }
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
    private var side = PlanSide.top
    private var marks: [Int: PlanMarks] = [:]
    /// PLN-13: places (metres) shown while dragging and until the engine's delta arrives.
    private var local: [Int: CGPoint] = [:]
    /// The symbols a move drags, at where they were, and the one held.
    private var moving: [Int: CGPoint] = [:]
    private var heldID = 0
    /// A strip symbol being dragged onto the plan.
    private var placing: Int?

    // ZON-17: zones, below the symbols. `localZone`: rects (metres) shown while dragging and until the engine's delta arrives.
    private var zoneNodes: [Int: PlanZoneNode] = [:]
    private var zoneList: [PlanZone] = []
    private var zoneRects: [Int: ZoneRect] = [:]
    private var localZone: [Int: ZoneRect] = [:]
    private var zoneDraw = false
    private var retained: Set<Int> = []
    private var zoneStart = ZoneRect(x: 0, y: 0, w: 1, h: 1, rot: 0)
    var previews = LiveZones()
    var onZoneTap: (Int) -> Void = { _ in }
    var onZoneSet: (Int, ZoneRect) -> Void = { _, _ in }
    var onZoneCreate: (ZoneRect) -> Void = { _ in }

    var cellFor: (Item) -> OutputCell = { _ in OutputCell() }
    var onTap: (Int) -> Void = { _ in }
    var onBox: ([Int]) -> Void = { _ in }
    var onEmpty: () -> Void = {}
    var onMove: ([(id: Int, x: Double, y: Double)]) -> Void = { _ in }
    var onUnplace: ([Int]) -> Void = { _ in }
    var onPlace: (Int, Double, Double) -> Void = { _, _, _ in }

    private enum Drag { case tap(Int), pan, box, move, strip(Int), zoneLabel(Int), zoneMove(Int), zoneResize(Int, Int), zoneTurn(Int), zoneDraw }
    private var drag: Drag?
    private var start = CGPoint.zero, last = CGPoint.zero
    private var moved = false

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.masksToBounds = true   // a symbol panned past the edge must not draw over the title row
        boxLayer.isHidden = true
        boxLayer.lineWidth = 1
        boxLayer.zPosition = 1_000_000   // above every symbol (their zPosition is their handle order)
        planMask.backgroundColor = NSColor.black.cgColor
        planLayer.mask = planMask
        gridLayer.fillColor = nil
        gridLayer.lineWidth = 1
        gridLayer.isHidden = true
        gridLayer.zPosition = -20_000   // under the zones
        planLayer.addSublayer(gridLayer)
        planLayer.addSublayer(boxLayer)
        layer?.addSublayer(planLayer)
        stripLayer.masksToBounds = true
        stripLayer.addSublayer(stripLine)
        layer?.addSublayer(stripLayer)
        setAccessibilityRole(.group)
        setAccessibilityLabel("Plan, top view")
    }
    required init?(coder: NSCoder) { nil }

    private var backing: CGFloat { window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2 }
    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        for n in nodes.values { for t in n.texts { t.contentsScale = backing } }
        for n in stripNodes.values { for t in n.texts { t.contentsScale = backing } }
        for n in zoneNodes.values { n.setContentsScale(backing) }
    }

    /// ZON-17: the previews of the zones on the plan run while this canvas is in a window.
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        syncPreviews()
    }

    private func syncPreviews() {
        let wanted: Set<Int> = window == nil ? [] : Set(zoneNodes.keys)
        for id in wanted.subtracting(retained) { previews.retain(id) }
        for id in retained.subtracting(wanted) { previews.release(id) }
        retained = wanted
    }

    // MARK: Update from SwiftUI

    func update(_ symbols: [PlanSymbol], unplaced: [PlanUnplaced], marks: [Int: PlanMarks], colours: PlanColours,
                fitRequest: Int, edit: Bool, grid: Double, side: PlanSide, zones: [PlanZone], zoneDraw: Bool) {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        // ZON-26: another view: what was local, being dragged or placed was in the old one's coordinates; fit again below.
        let sideChanged = side != self.side
        if sideChanged {
            self.side = side
            local = [:]; localZone = [:]; moving = [:]; placing = nil; drag = nil
            setAccessibilityLabel("Plan, \(side.rawValue.lowercased()) view")
        }
        self.marks = marks; self.edit = edit; self.grid = grid; self.zoneDraw = zoneDraw
        updateZones(zones)
        let ids = Set(symbols.map(\.id))
        let structureChanged = ids != Set(nodes.keys)
        for id in nodes.keys where !ids.contains(id) { nodes[id]?.container.removeFromSuperlayer(); nodes[id] = nil }
        drawOrder = symbols.map(\.id)
        for (z, s) in symbols.enumerated() {
            if let n = nodes[s.id], (n.symbol.cells, n.symbol.parked, n.symbol.number, n.symbol.kind) != (s.cells, s.parked, s.number, s.kind) {
                n.container.removeFromSuperlayer(); nodes[s.id] = nil   // structure changed: rebuild
            }
            if let n = nodes[s.id] {
                // The engine moved it (or confirmed our drag): the local place is done with.
                if case .move? = drag {} else if n.symbol.x != s.x || n.symbol.y != s.y { local[s.id] = nil }
                if n.symbol != s { n.setPlace(s) }
            } else {
                let n = PlanNode(s, cell: cellFor, scale: backing)
                n.setScale(scale)
                nodes[s.id] = n
                planLayer.insertSublayer(n.container, below: boxLayer)
            }
            if let o = local[s.id], abs(o.x - CGFloat(s.x)) < 0.0005, abs(o.y - CGFloat(s.y)) < 0.0005 { local[s.id] = nil }
            nodes[s.id]?.container.zPosition = CGFloat(z)   // PLN-23: later in handle order on top
            nodes[s.id]?.apply(marks[s.id] ?? PlanMarks(), colours)
        }
        for id in local.keys where nodes[id] == nil { local[id] = nil }
        // PLN-14: the strip's symbols are drawn by kind, 30 pt across.
        let uIds = Set(unplaced.map(\.id))
        for id in stripNodes.keys where !uIds.contains(id) { stripNodes[id]?.container.removeFromSuperlayer(); stripNodes[id] = nil }
        stripOrder = unplaced.map(\.id)
        for u in unplaced {
            if let n = stripNodes[u.id], (n.symbol.number, n.symbol.parked, n.symbol.cells, n.symbol.kind) != (u.number, u.parked, u.cells, u.kind) {
                n.container.removeFromSuperlayer(); stripNodes[u.id] = nil
            }
            if stripNodes[u.id] == nil {
                let sym = PlanSymbol(id: u.id, number: u.number, x: 0, y: 0, rot: 0, cells: u.cells, kind: u.kind, parked: u.parked)
                stripNodes[u.id] = PlanNode(sym, cell: cellFor, scale: backing, fixed: 30)
            }
            stripNodes[u.id]?.apply(marks[u.id] ?? PlanMarks(), colours)
        }
        self.colours = colours
        gridLayer.strokeColor = colours.line
        stripLine.backgroundColor = colours.line
        boxLayer.fillColor = colours.blue.copy(alpha: 0.12)
        boxLayer.strokeColor = colours.blue
        // PLN-10: fit once when there is something to fit and a size, and when Fit is pressed.
        if fitRequest != lastFit { lastFit = fitRequest; fit() } else if !didFit || sideChanged { fit() }   // after the nodes took their new places
        reposition()
        CATransaction.commit()
        if structureChanged { NSAccessibility.post(element: self, notification: .layoutChanged) }
    }

    private func updateZones(_ zones: [PlanZone]) {
        zoneList = zones
        let ids = Set(zones.map(\.id))
        for id in zoneNodes.keys where !ids.contains(id) { zoneNodes[id]?.container.removeFromSuperlayer(); zoneNodes[id] = nil; localZone[id] = nil; zoneRects[id] = nil }
        for (z, zone) in zones.enumerated() {
            if let n = zoneNodes[zone.id] { n.update(zone) } else {
                let n = PlanZoneNode(zone, preview: previews.subject(zone.id), scale: backing)
                zoneNodes[zone.id] = n
                planLayer.addSublayer(n.container)
            }
            zoneNodes[zone.id]?.container.zPosition = CGFloat(z) - 10_000   // under every symbol; a later zone over an earlier one
            // The engine moved it (or confirmed our drag): the local rect is done with.
            var dragging = false
            switch drag { case .zoneMove(zone.id)?, .zoneResize(zone.id, _)?, .zoneTurn(zone.id)?: dragging = true; default: break }
            if !dragging, let l = localZone[zone.id], l == zone.rect || zoneRects[zone.id].map({ $0 != zone.rect }) == true { localZone[zone.id] = nil }
            zoneRects[zone.id] = zone.rect
        }
        syncPreviews()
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

    private func screen(_ m: CGPoint) -> CGPoint { CGPoint(x: mid.x + (m.x - centre.x) * scale, y: mid.y + (m.y - centre.y) * scale) }
    private func metres(_ p: CGPoint) -> CGPoint { CGPoint(x: centre.x + (p.x - mid.x) / scale, y: centre.y + (p.y - mid.y) / scale) }

    private func reposition() {
        CATransaction.begin(); CATransaction.setDisableActions(true)
        planLayer.frame = bounds
        planMask.frame = planRect
        stripLayer.frame = CGRect(x: 0, y: 0, width: bounds.width, height: stripH)
        stripLayer.isHidden = stripH == 0
        stripLine.frame = CGRect(x: 0, y: stripH - 1, width: bounds.width, height: 1)
        for n in nodes.values { n.setScale(scale); n.position(point(n.symbol)) }   // PLN-20: sizes follow the zoom
        if let c = colours {
            for (id, n) in zoneNodes {
                let r = localZone[id] ?? n.zone.rect
                n.place(r, centre: screen(CGPoint(x: r.x, y: r.y)), scale: scale, edit: edit, colours: c)
            }
        }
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

    /// PLN-24: every symbol with its badge inside the plan area with a 24 pt margin; one spot centres at 60 pt/m.
    private func fit() {
        let items = nodes.values.map { (x: $0.symbol.x, y: $0.symbol.y, kind: $0.symbol.kind, cells: $0.symbol.cells, rot: $0.symbol.rot) }
        guard let f = PlanLook.fit(items, view: planRect.size) else { return }
        scale = f.scale; centre = f.centre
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

    /// ZON-17: zones, topmost (last) first.
    private var zonesTopDown: [PlanZoneNode] { zoneList.reversed().compactMap { zoneNodes[$0.id] } }

    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        start = p; last = p; moved = false
        moving = [:]
        if !local.isEmpty || !localZone.isEmpty { local = [:]; localZone = [:]; reposition() }   // a drag the engine refused shows its real place again
        if event.modifierFlags.contains(.option) { drag = .pan }
        else if stripH > 0, p.y < stripH {
            drag = stripOrder.first(where: { stripNodes[$0]?.touches(p) == true }).map { Drag.strip($0) }
        }
        else if let (n, h) = zonesTopDown.lazy.compactMap({ n in n.handle(at: p).map { (n, $0) } }).first {
            // ZON-17: handles come first (Edit only).
            zoneStart = n.zone.rect
            switch h { case .corner(let i): drag = .zoneResize(n.zone.id, i); case .turn: drag = .zoneTurn(n.zone.id) }
        }
        else if let n = node(at: p) { drag = .tap(n.symbol.id) }
        else if let z = zonesTopDown.first(where: { $0.labelRect.contains(p) }) { zoneStart = z.zone.rect; drag = .zoneLabel(z.zone.id) }
        else if edit, let z = zonesTopDown.first(where: { $0.nearOutline(p) }) { zoneStart = z.zone.rect; drag = .zoneMove(z.zone.id) }
        else if edit, zoneDraw { drag = .zoneDraw }
        else { drag = .box }
    }

    /// ZON-17: the zone follows the drag; shown locally, sent once on mouse-up.
    private func dragZone(_ drag: Drag, _ p: CGPoint, _ event: NSEvent) {
        let r0 = zoneStart
        var r: ZoneRect
        switch drag {
        case .zoneMove(let id):
            let m = CGPoint(x: r0.x + Double(p.x - start.x) / Double(scale), y: r0.y + Double(p.y - start.y) / Double(scale))
            let q = PlanSnap.place(.zero, by: PlanSnap.offset(held: .zero, drop: m, grid: grid, snap: !event.modifierFlags.contains(.command)))
            r = ZoneRect(x: Double(q.x), y: Double(q.y), z: r0.z, w: r0.w, h: r0.h, rot: r0.rot)
            localZone[id] = r
        case .zoneResize(let id, let corner):
            localZone[id] = PlanZoneGeom.rounded(PlanZoneGeom.resized(r0, corner: corner, to: metres(p)))
        case .zoneTurn(let id):
            let m = metres(p)
            var deg = atan2(Double(m.x) - r0.x, Double(m.y) - r0.y) * 180 / .pi
            if event.modifierFlags.contains(.shift) { deg = (deg / 15).rounded() * 15 }
            deg = deg.truncatingRemainder(dividingBy: 360); if deg < 0 { deg += 360 }
            r = ZoneRect(x: r0.x, y: r0.y, z: r0.z, w: r0.w, h: r0.h, rot: (deg * 10).rounded() / 10)
            localZone[id] = r
        default: return
        }
        reposition()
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
        n.container.zPosition = 999_999   // over the placed symbols while it is dragged in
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
        case .zoneLabel(let id) where moved && edit:
            drag = .zoneMove(id)
            dragZone(.zoneMove(id), p, event)
        case .zoneMove, .zoneResize, .zoneTurn:
            if let d = drag { dragZone(d, p, event) }
        case .zoneDraw where moved:
            CATransaction.begin(); CATransaction.setDisableActions(true)
            boxLayer.path = CGPath(rect: Self.rect(start, p), transform: nil)
            boxLayer.isHidden = false
            CATransaction.commit()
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
        case .zoneLabel(let id) where !moved:
            if let z = zoneNodes[id]?.zone { onZoneTap(z.fixture) }
        case .zoneMove(let id), .zoneResize(let id, _), .zoneTurn(let id):
            // ZON-17: one `zone.set`, so the drag is one undo step.
            if moved, let r = localZone[id], r != zoneStart { onZoneSet(id, PlanZoneGeom.rounded(r)) } else { localZone[id] = nil; reposition() }
        case .zoneDraw where moved:
            // Both corners snap to the plan grid (⌘: not); at least 0.1 m a side.
            let snap = !event.modifierFlags.contains(.command)
            func at(_ q: CGPoint) -> CGPoint { PlanSnap.place(.zero, by: PlanSnap.offset(held: .zero, drop: metres(q), grid: grid, snap: snap)) }
            let a = at(start), b = at(p)
            let w = max(Double(abs(a.x - b.x)), 0.1), h = max(Double(abs(a.y - b.y)), 0.1)
            onZoneCreate(PlanZoneGeom.rounded(ZoneRect(x: Double(a.x + b.x) / 2, y: Double(a.y + b.y) / 2, w: w, h: h, rot: 0)))
        case .box where moved:
            let box = Self.rect(start, p)
            let hits = drawOrder.compactMap { nodes[$0] }.filter { !$0.symbol.parked && $0.touches(box) }
            onBox(Self.dragOrder(hits.map { (id: $0.symbol.id, number: $0.symbol.number, at: $0.container.position) }, from: start, to: p))
        case .box:   // PLN-34
            if event.modifierFlags.isDisjoint(with: [.shift, .command]) { onEmpty() }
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
        // ZON-17: a zone is a button that selects its fixture.
        let zones: [Element] = zoneList.compactMap { z in zoneNodes[z.id] }.map { n in
            let e = Element()
            e.setAccessibilityRole(.button)
            e.setAccessibilityLabel("Zone \(n.zone.name)")
            e.setAccessibilityParent(self)
            e.setAccessibilityFrameInParentSpace(n.hit)
            let fixture = n.zone.fixture, tap = onZoneTap
            e.press = { tap(fixture) }
            return e
        }
        return placed + notPlaced + zones
    }
}

// MARK: - The Plan in a window of its own (PLN-28..31)

/// The content of the "plan" window scene. Observes no live value: the canvas draws colours on layers (PLN-31, UI-71).
struct PlanScreen: View {
    @AppStorage("dayTheme") private var day = false
    @Environment(EngineClient.self) private var engine

    var body: some View {
        let t: Theme = day ? .day : .dark   // set below for the content, so read here, not from the environment
        return PlanWindow(popOut: true)
            .disabled(engine.locked)   // PLN-31: no input under the cover
            .accessibilityHidden(engine.locked)
            .overlay { if engine.locked { LockCover() } }
            .background(t.bg)
            .foregroundStyle(t.fg)
            .navigationTitle(engine.show.name.isEmpty ? "Plan" : "Plan · \(engine.show.name)")
            .background(PlanWindowMemory())
            .environment(\.theme, t)
            .preferredColorScheme(day ? .light : .dark)
    }
}

/// PLN-30: where the Plan window was, per Mac in UserDefaults: open or closed, frame (AppKit's frame autosave, which also
/// moves a window whose screen is gone onto a visible one), full screen. Also tags the window for Esc (PLN-29).
struct PlanWindowMemory: NSViewRepresentable {
    static let identifier = NSUserInterfaceItemIdentifier("cmdmx.plan")
    static let composerIdentifier = NSUserInterfaceItemIdentifier("cmdmx.composer")
    // What differs per window; the defaults are the Plan's. ZON-18: the Composer remembers itself the same way.
    var tag = PlanWindowMemory.identifier
    var autosave = "PlanWindow"
    var openKey = "planWindowOpen"
    var fullScreenKey = "planWindowFullScreen"
    static var composer: PlanWindowMemory {
        PlanWindowMemory(tag: composerIdentifier, autosave: "ComposerWindow", openKey: "composerWindowOpen", fullScreenKey: "composerWindowFullScreen")
    }
    /// Set when a quit is going ahead: the windows close then, but the Plan window was still open.
    nonisolated(unsafe) static var quitting = false

    final class Coordinator { var observers: [NSObjectProtocol] = []; var window: NSWindow?; var open = false; var behaviour: NSKeyValueObservation? }
    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> NSView {
        let view = Probe()
        let (tag, autosave, openKey, fullScreenKey) = (tag, autosave, openKey, fullScreenKey)
        view.onWindow = { [coordinator = context.coordinator] w in
            guard coordinator.window !== w else { return }
            coordinator.window = w
            let d = UserDefaults.standard, center = NotificationCenter.default
            w.identifier = tag
            Self.allowFullScreen(w)
            w.setFrameAutosaveName(autosave)
            _ = w.setFrameUsingName(autosave)   // SwiftUI sized it first
            d.set(true, forKey: openKey); coordinator.open = true
            if d.bool(forKey: fullScreenKey), !w.styleMask.contains(.fullScreen) { w.toggleFullScreen(nil) }
            // SwiftUI makes the window auxiliary again a moment after it opens again (PLB-06 run).
            coordinator.behaviour = w.observe(\.collectionBehavior) { w, _ in MainActor.assumeIsolated { Self.allowFullScreen(w) } }
            coordinator.observers = [
                // SwiftUI reuses the window when it opens again, without a new attach (PLB-06 run): open again when it shows.
                center.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: w, queue: .main) { [weak w] _ in
                    MainActor.assumeIsolated {
                        if !coordinator.open, w?.isVisible == true { coordinator.open = true; d.set(true, forKey: openKey) }
                    }
                },
                center.addObserver(forName: NSWindow.didEnterFullScreenNotification, object: w, queue: .main) { _ in d.set(true, forKey: fullScreenKey) },
                center.addObserver(forName: NSWindow.didExitFullScreenNotification, object: w, queue: .main) { _ in d.set(false, forKey: fullScreenKey) },
                center.addObserver(forName: NSWindow.willCloseNotification, object: w, queue: .main) { _ in
                    coordinator.open = false
                    if !Self.quitting { d.set(false, forKey: openKey) }
                },
            ]
        }
        return view
    }

    func updateNSView(_ view: NSView, context: Context) {}

    @MainActor static func allowFullScreen(_ w: NSWindow) {
        // SwiftUI makes a second Window scene auxiliary, which cannot go full screen (PLN-28).
        var b = w.collectionBehavior
        b.remove([.auxiliary, .fullScreenNone, .fullScreenAuxiliary])
        b.insert([.primary, .fullScreenPrimary])
        if b != w.collectionBehavior { w.collectionBehavior = b }   // one set, so the observer of it sees it done
    }

    private final class Probe: NSView {
        var onWindow: ((NSWindow) -> Void)?
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window { DispatchQueue.main.async { self.onWindow?(window) } }
        }
    }
}
