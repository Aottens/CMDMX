import AppKit
import Combine
import SwiftUI

// The windows of the 2x2 grid (UI-08..13) and the one cell view they share (UI-05).
// Pure rendering of `EngineClient` state plus command sending: selection order, targets and
// groups come from the engine; the only thing computed here is display order and lookups.

/// The programmer for a window of a workspace. A hidden workspace stays built (UI-08); it keeps the state it last showed
/// and does not read the engine's, so a selection does not rebuild it. Shown again, it reads the engine's at once.
@MainActor @propertyWrapper
struct ShownProgrammer: DynamicProperty {
    private final class Last { var value = ProgrammerState() }
    @Environment(EngineClient.self) private var engine
    @Environment(\.onShow) private var onShow
    @State private var last = Last()

    var wrappedValue: ProgrammerState {
        if onShow { last.value = engine.programmer }
        return last.value
    }
}

// MARK: - Cell (UI-05)

/// One button of the fixed 6-column grid: 72 pt high, number top-left, tag or selection order
/// top-right, condensed legend. State never changes the fill.
/// UI-60 / UI-68: the only reader of live output in a tile, so a delta redraws the stripes and not the window.
struct LampStripe: NSViewRepresentable {
    let cell: OutputCell

    /// The stripe shows the output colour at its intensity; black at 0 (IPC-58).
    static func colour(_ out: FixtureOutput?) -> CGColor {
        guard let o = out, o.i > 0 else { return CGColor(gray: 0, alpha: 1) }
        let c = o.rgb ?? [1, 1, 1]
        guard c.count == 3, let space = CGColorSpace(name: CGColorSpace.linearSRGB),
              let col = CGColor(colorSpace: space, components: [c[0] * o.i, c[1] * o.i, c[2] * o.i, 1])
        else { return CGColor(gray: 0, alpha: 1) }
        return col
    }

    final class StripeView: NSView {
        var bound: ObjectIdentifier?
        var sub: AnyCancellable?
        override init(frame: NSRect) { super.init(frame: frame); wantsLayer = true }
        required init?(coder: NSCoder) { nil }
        func bind(_ cell: OutputCell) {
            bound = ObjectIdentifier(cell)
            sub = cell.subject.sink { [weak self] out in
                CATransaction.begin(); CATransaction.setDisableActions(true)
                self?.layer?.backgroundColor = LampStripe.colour(out)
                CATransaction.commit()
            }
        }
    }

    func makeNSView(context: Context) -> StripeView { let v = StripeView(); v.bind(cell); return v }
    func updateNSView(_ v: StripeView, context: Context) {
        if v.bound != ObjectIdentifier(cell) { v.bind(cell) }
    }
}

struct Cell: View, Equatable {
    enum Icon: Equatable { case palette(PaletteInfo), effect(EffectShape, tint: Color) }
    @Environment(\.theme) private var t
    /// nil: no number (an empty palette cell gets its number when it is recorded).
    let number: Int?
    var tag: String?
    var legend = ""
    /// UI-59: the profile's model on a second small line under the legend.
    var model = ""
    /// 1-based selection order, shown top-right in blue (replaces the tag).
    var order: Int?
    /// UI-26: fixture is located; `LOC` shows under the order number, whatever the order/tag shows.
    var located = false
    var empty = false
    var selected = false
    /// UI-64: picked by Copy, Move or Delete: the function's colour (red) outline and tint.
    var picked = false
    /// Current target during a sub-selection: a double blue border.
    var current = false
    /// Selected but not a target during a sub-selection: blue at 40 %.
    var dimmed = false
    var inProgrammer = false
    /// Record armed: empty cells show a red number.
    var armed = false
    /// Disabled output lamp stripe (fixtures, IDEA-10) / empty IPCGBES mask strip (groups).
    var lamp = false
    /// UI-60 / IPC-58: with `lamp`, the item whose output the stripe shows; nil = black stripe.
    var lampCell: OutputCell?
    var mask = false
    /// With `mask`: the attribute groups that are lit in the IPCGBES strip (palettes, PAL-28).
    var maskGroups: [String] = []
    /// Not relevant to the selection: 38 % opacity (UI-05).
    var faded = false
    /// A palette's icon, between the number row and the legend.
    var icon: Icon?
    var action: (() -> Void)?

    /// UI-110: an equal cell is not built again and keeps its OLD `action`. So everything the action needs must be
    /// compared here, be the tile's identity, or be read when tapped (never captured data that can change).
    static func == (a: Cell, b: Cell) -> Bool {
        a.number == b.number && a.tag == b.tag && a.legend == b.legend && a.model == b.model && a.order == b.order
            && a.located == b.located && a.empty == b.empty && a.selected == b.selected && a.picked == b.picked
            && a.current == b.current && a.dimmed == b.dimmed && a.inProgrammer == b.inProgrammer && a.armed == b.armed
            && a.lamp == b.lamp && a.lampCell === b.lampCell && a.mask == b.mask && a.maskGroups == b.maskGroups
            && a.faded == b.faded && a.icon == b.icon && (a.action == nil) == (b.action == nil)
    }

    var body: some View {
        ZStack(alignment: .topLeading) {
            Rectangle().fill(empty ? Color.clear : t.surf)

            if let number {
                Text(String(number)).font(Typo.mono(Typo.small))
                    .foregroundStyle(selected ? t.blue.opacity(dimmed ? 0.4 : 1) : empty ? (armed ? t.red : t.fg3) : t.fg2)
                    .padding(.leading, 4).padding(.top, 4)
            } else if armed {
                // Record armed: an empty palette cell shows a red mark where its number will be.
                Text("+").font(Typo.mono(Typo.small)).foregroundStyle(t.red).padding(.leading, 4).padding(.top, 4)
            }

            if !empty {
                VStack(spacing: 0) {
                    Spacer(minLength: 0)
                    Text(legend).font(Typo.legend()).foregroundStyle(t.fg)
                        .lineLimit(model.isEmpty ? 2 : 1).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 4).padding(.bottom, model.isEmpty ? 10 : 0)
                    if !model.isEmpty {
                        Text(model).font(Typo.mono(9)).foregroundStyle(t.fg2).lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 4).padding(.bottom, 10)
                    }
                }
            }
            if lamp {
                LampStripe(cell: lampCell ?? OutputCell()).frame(height: 4)
                    .overlay(Rectangle().strokeBorder(t.line, lineWidth: 1))
                    .padding(.horizontal, 4).padding(.bottom, 3)
                    .frame(maxHeight: .infinity, alignment: .bottom)
            }
            if let icon {
                Group {
                    switch icon {
                    case .palette(let p): PaletteIconView(palette: p)
                    case let .effect(shape, tint): ShapeIcon(shape: shape, tint: tint).frame(height: 22)
                    }
                }
                    .padding(.horizontal, 4).padding(.top, 19)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
            if mask {
                HStack(spacing: 1) {
                    ForEach(attributeGroupOrder, id: \.self) { group in
                        Rectangle().fill(maskGroups.contains(group) ? Theme.groupHue(group) : t.line).frame(height: 3)
                    }
                }
                    .padding(.horizontal, 3).padding(.bottom, 2)
                    .frame(maxHeight: .infinity, alignment: .bottom)
            }
        }
        .frame(maxWidth: .infinity).frame(height: 72)
        .overlay(alignment: .topTrailing) {
            if let order {
                Text(String(order)).font(Typo.mono(Typo.small, .semibold)).foregroundStyle(t.blue.opacity(dimmed ? 0.4 : 1)).padding(4)
            } else if let tag {
                Text(tag.uppercased()).font(Typo.mono(9, .medium)).tracking(0.5).foregroundStyle(t.fg2).padding(4)
            }
        }
        .overlay(alignment: .top) {
            if inProgrammer { Rectangle().fill(t.red).frame(height: 3) }
        }
        .overlay(alignment: .topTrailing) {   // UI-26
            if located {
                Text("LOC").font(Typo.mono(9, .medium)).tracking(0.5).foregroundStyle(t.amber).padding(.horizontal, 4).padding(.top, 17)
            }
        }
        .overlay {
            if current {
                // inset 2 blue, 2 background, 1 blue (the sketch's .cur)
                ZStack {
                    Rectangle().strokeBorder(t.blue, lineWidth: 2)
                    Rectangle().inset(by: 2).strokeBorder(t.bg, lineWidth: 2)
                    Rectangle().inset(by: 4).strokeBorder(t.blue, lineWidth: 1)
                }
            } else {
                Rectangle().strokeBorder(selected ? t.blue.opacity(dimmed ? 0.4 : 1) : t.line, lineWidth: selected ? 2 : 1)
            }
        }
        .overlay { if picked { Rectangle().fill(t.red.opacity(0.18)).overlay(Rectangle().strokeBorder(t.red, lineWidth: 2)) } }   // UI-64
        .clipShape(RoundedRectangle(cornerRadius: radius))
        .opacity(faded ? 0.38 : 1)
        .contentShape(Rectangle())
        .onTapGesture { action?() }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(action == nil ? [] : .isButton)
    }
}

/// A scrolling area holding the 8-column cell grid with 2 pt gaps.
private struct CellScroll<Content: View>: View {
    @Environment(\.theme) private var t
    /// UI-83: with `onBox`, a drag of more than 4 pt draws a box and reports the indices of the tiles it touches.
    var tileCount = 0
    var onBox: (([Int]) -> Void)?
    @ViewBuilder var content: Content
    @State private var gridWidth: CGFloat = 0
    @State private var boxStart: CGPoint?
    @State private var boxEnd: CGPoint?

    /// UI-83: tile i sits at row i/6, column i%6 (padding 3, gap 2, height 72); the width is measured once per resize.
    private func touched(_ box: CGRect) -> [Int] {
        let w = (gridWidth - 6 - 10) / 6
        guard w > 0 else { return [] }
        return (0..<tileCount).filter { i in
            let frame = CGRect(x: 3 + CGFloat(i % 6) * (w + 2), y: 3 + CGFloat(i / 6) * 74, width: w, height: 72)
            return frame.intersects(box)
        }
    }

    var body: some View {
        ScrollView {
            let grid = LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 6), spacing: 2) { content }
                .padding(3)
            if onBox == nil {
                grid
            } else {
                grid
                    .background(GeometryReader { g in Color.clear.onAppear { gridWidth = g.size.width }.onChange(of: g.size.width) { _, w in gridWidth = w } })
                    .coordinateSpace(name: "cellGrid")
                    .overlay(alignment: .topLeading) {
                        if let a = boxStart, let b = boxEnd {
                            Rectangle().fill(t.blue.opacity(0.12)).overlay(Rectangle().stroke(t.blue, lineWidth: 1))
                                .frame(width: abs(b.x - a.x), height: abs(b.y - a.y))
                                .offset(x: min(a.x, b.x), y: min(a.y, b.y)).allowsHitTesting(false)
                        }
                    }
                    .simultaneousGesture(DragGesture(minimumDistance: 4, coordinateSpace: .named("cellGrid"))
                        .onChanged { v in boxStart = v.startLocation; boxEnd = v.location }
                        .onEnded { v in
                            let box = CGRect(x: min(v.startLocation.x, v.location.x), y: min(v.startLocation.y, v.location.y),
                                             width: abs(v.location.x - v.startLocation.x), height: abs(v.location.y - v.startLocation.y))
                            boxStart = nil; boxEnd = nil
                            onBox?(touched(box))
                        })
            }
        }
    }
}

// MARK: - Fixtures (UI-11)

/// UI-88, PLN-10: what the Fixtures window's slot shows.
enum FixturesView: String { case fixtures, groups, plan }

/// UI-88, PLN-10: the Fixtures | Groups | Plan switch in the title row.
struct WindowSwitch: View {
    @Binding var view: FixturesView
    var body: some View {
        HStack(spacing: 2) {
            ForEach([(FixturesView.fixtures, "Fixtures"), (.groups, "Groups"), (.plan, "Plan")], id: \.0) { v, label in
                Button(label) { view = v }.buttonStyle(FlatButton(fill: view == v ? .blue : nil, compact: true))
            }
        }.fixedSize() // FIX-27, UI-88: the switch never truncates; Find gives way first
    }
}

/// UI-88: the Fixtures window's place in a workspace; the switch is remembered per workspace.
struct FixturesSlot: View {
    @AppStorage private var view: FixturesView
    private let workspace: String
    init(workspace: String) {
        self.workspace = workspace
        // PLN-10: a Groups remembered under the old Bool key survives.
        let old = UserDefaults.standard.bool(forKey: "fixturesShowsGroups.\(workspace)")
        _view = AppStorage(wrappedValue: old ? .groups : .fixtures, "fixturesView.\(workspace)")
    }
    var body: some View {
        switch view {
        case .fixtures: FixturesWindow(switcher: $view)
        case .groups: GroupsWindow(switcher: $view)
        case .plan: PlanWindow(switcher: $view, workspace: workspace)
        }
    }
}

struct FixturesWindow: View {
    /// UI-88: nil = no switch.
    var switcher: Binding<FixturesView>?
    /// A tile of the grid: a fixture or one of its cells, or the empty handle slot (UI-77).
    fileprivate enum Tile: Hashable { case item(Item), empty(Int) }

    @Environment(EngineClient.self) private var engine
    @ShownProgrammer private var programmer

    @Environment(UIState.self) private var ui
    @State private var page = 0
    /// UI-110: what the body last showed, for a tap on a tile that kept its old closure. Not observed.
    private final class Latest { var rows: [Row] = []; var page = 1 }
    @State private var latest = Latest()
    @Environment(\.theme) private var t
    /// UI-83: the anchor of a ⇧-range: the item last tapped or ⇧-clicked in this window.
    @State private var anchor: Item?
    /// UI-58, UI-83: the items this window itself sent (a tap or a range); the engine's reply arrives a moment later.
    @State private var sent: Set<Item> = []
    @State private var scrollTarget: Item?
    /// UI-59: the find field.
    @State private var find = ""
    @FocusState private var findFocused: Bool

    // ponytail: `handles_per_page` is a setting (PAT-14) that is not on the wire yet; 40 is its default.
    private let handlesPerPage = 40

    /// Display order only: by handle (page, slot); fixtures without a handle last, by number.
    private static func handleOrder(_ a: FixtureInfo, _ b: FixtureInfo) -> Bool {
        switch (a.handle, b.handle) {
        case let (x?, y?): return (x.page, x.slot) < (y.page, y.slot)
        case (_?, nil): return true
        case (nil, _?): return false
        case (nil, nil): return a.number < b.number
        }
    }

    /// The legend is the fixture's name, else the model part of `manufacturer/model`.
    static func legend(_ f: FixtureInfo) -> String { f.name.isEmpty ? model(f) : f.name }

    /// The model part of `manufacturer/model`.
    static func model(_ f: FixtureInfo) -> String {
        guard let slash = f.profile.firstIndex(of: "/") else { return f.profile }
        return String(f.profile[f.profile.index(after: slash)...])
    }

    /// UI-59: number (prefix), name or model (contains, case-insensitive); an empty query matches all.
    private func matches(_ f: FixtureInfo) -> Bool { Self.matches(f, find) }

    static func matches(_ f: FixtureInfo, _ query: String) -> Bool {
        let q = query.trimmingCharacters(in: .whitespaces)
        return q.isEmpty || String(f.number).hasPrefix(q)
            || f.name.localizedCaseInsensitiveContains(q) || Self.model(f).localizedCaseInsensitiveContains(q)
    }

    /// One tile with its fixture (nil for an empty slot) and its handle slot.
    fileprivate struct Row { let tile: Tile; let fixture: FixtureInfo?; let slot: Int }

    /// UI-58, UI-77: what the window shows, worked out from the display-ordered fixtures.
    private struct Layout {
        var pageCount = 1
        var shown = 0
        var pageOf: [Int: Int] = [:]
        var selectedPages: Set<Int> = []
        var onShown = 0
        var rows: [Row] = []
    }

    private static func layout(sorted: [FixtureInfo], selection: [Item], page: Int, moving: Bool,
                               handlesPerPage: Int, unfolded: Set<Int>) -> Layout {
        var out = Layout()
        let handles: [FixtureInfo.Handle] = sorted.compactMap { $0.handle }
        let lastPage: Int = max(1, handles.map { $0.page }.max() ?? 1)
        out.pageCount = lastPage + (moving ? 1 : 0)
        let shown: Int = min(page, out.pageCount - 1)
        out.shown = shown

        var bySlot: [Int: FixtureInfo] = [:]
        for f in sorted {
            guard let h = f.handle else { continue }
            let key: Int = h.page * 1000 + h.slot
            if bySlot[key] == nil { bySlot[key] = f }
        }
        let onThisPage: [Int] = handles.filter { $0.page == shown + 1 }.map { $0.slot }
        let lastSlot: Int = moving ? handlesPerPage : (onThisPage.max() ?? 0)

        // UI-58: the page each selected fixture sits on (0-based handle page).
        var pageOf: [Int: Int] = [:]
        for f in sorted where pageOf[f.id] == nil { pageOf[f.id] = (f.handle?.page ?? lastPage) - 1 }
        out.pageOf = pageOf
        for item in selection {
            guard let p = pageOf[item.fixture] else { continue }
            out.selectedPages.insert(p)
            if p == shown { out.onShown += 1 }
        }

        // UI-77: a gap is an empty tile; a fixture without a handle goes after the slots of the last real page.
        var rows: [Row] = []
        for slot in 0..<lastSlot {
            let f: FixtureInfo? = bySlot[(shown + 1) * 1000 + slot + 1]
            rows.append(contentsOf: Self.rows(for: f, slot: slot + 1, unfolded: unfolded))
        }
        if shown == lastPage - 1 {
            for f in sorted where f.handle == nil { rows.append(contentsOf: Self.rows(for: f, slot: 0, unfolded: unfolded)) }
        }
        out.rows = rows
        return out
    }

    /// A fixture's tile, then its cells when it is unfolded (UI-29); an empty slot is one empty tile.
    private static func rows(for f: FixtureInfo?, slot: Int, unfolded: Set<Int>) -> [Row] {
        guard let f else { return [Row(tile: .empty(slot), fixture: nil, slot: slot)] }
        var out: [Row] = [Row(tile: .item(Item(fixture: f.id)), fixture: f, slot: slot)]
        if unfolded.contains(f.id) {
            for c in 0..<f.cells { out.append(Row(tile: .item(Item(fixture: f.id, cell: c + 1)), fixture: f, slot: slot)) }
        }
        return out
    }

    /// The 1-based position of each selected item; the first occurrence wins.
    static func order(_ selection: [Item], positions: [Int]) -> [Item: Int] {
        var out: [Item: Int] = [:]
        for (i, item) in selection.enumerated() where out[item] == nil {
            out[item] = (positions[safe: i] ?? i) + 1
        }
        return out
    }

    var body: some View {
        // Display lookups only: 1-based position in the engine's selection order.
        // PRG-55: a fixture button speaks for its whole-fixture item; cells show with VS2-34.
        // UI-33: the grid position the engine reports (0-based), else the index.
        let order: [Item: Int] = Self.order(programmer.selection, positions: programmer.positions)
        // Double outline only while the engine's targets differ from its selection (sub-selection).
        let subSelection = programmer.targets != programmer.selection
        let targets = Set(programmer.targets)
        let inProgrammer = Set(programmer.inProgrammer)

        let sorted = engine.fixtures.sorted(by: Self.handleOrder)
        // UI-77: tiles sit in their handle slots, so a gap is an empty tile. While Move holds a fixture every slot shows,
        // plus one empty page after the last. A fixture without a handle goes after the slots of the last real page.
        let moving = ui.function == .move && ui.moveFixture != nil
        let layout = Self.layout(sorted: sorted, selection: programmer.selection, page: page, moving: moving,
                                 handlesPerPage: handlesPerPage, unfolded: ui.unfolded)
        let pageCount = layout.pageCount, shown = layout.shown, pageOf = layout.pageOf
        let selectedPages = layout.selectedPages, onShown = layout.onShown, rows = layout.rows
        let _ = (latest.rows = rows, latest.page = shown + 1)   // UI-110

        PanelWindow(
            title: "Fixtures",
            info: programmer.selection.isEmpty ? counted(sorted.count, "fixture")
                : onShown == programmer.selection.count ? "\(programmer.selection.count) selected · order shown"
                : "\(programmer.selection.count) selected · \(onShown) on page \(shown + 1)",
            accessory: {
                if let switcher { WindowSwitch(view: switcher) }
                TextField("Find", text: $find).textFieldStyle(.plain).font(Typo.mono(Typo.small))
                    .frame(minWidth: 40, idealWidth: 110, maxWidth: 110).focused($findFocused)
                    .onSubmit { selectMatches(sorted) }
                    .onChange(of: find) { _, _ in
                        // UI-59: the window goes to the first match's page, in display order, and scrolls it into view.
                        if !find.isEmpty, let m = sorted.first(where: matches) { page = pageOf[m.id] ?? 0; scrollTarget = Item(fixture: m.id) }
                    }
                    .onChange(of: findFocused) { _, now in if !now, ui.fieldEscaped { find = "" } }   // UI-44: Esc empties it
                if pageCount > 1 {
                    HStack(spacing: 2) {
                        ForEach(0..<pageCount, id: \.self) { p in
                            Button(String(p + 1)) { page = p }.buttonStyle(FlatButton(fill: p == shown ? .blue : nil, compact: true))
                                .overlay(alignment: .topTrailing) {
                                    if selectedPages.contains(p) { Circle().fill(p == shown ? Color.white : t.blue).frame(width: 5, height: 5).padding(1) }   // UI-58
                                }
                        }
                    }
                }
            }
        ) {
            ScrollViewReader { proxy in
            CellScroll(tileCount: rows.count, onBox: { boxSelect($0.compactMap { rows[safe: $0] }) }) {
                // UI-29: one button per item, the cells of an unfolded fixture right after it. A flat
                // list, so the lazy grid sees every button as its own element.
                ForEach(rows, id: \.tile) { row in
                    let slot = row.slot
                    if case let .item(item) = row.tile, let fixture = row.fixture {
                        let o: Int? = order[item]
                        let isTaken: Bool = moving && ui.moveFixture == fixture.id && item.cell == nil   // UI-77
                        fixtureTile(fixture, item, order: o, current: subSelection && targets.contains(item),
                                    dimmed: subSelection && o != nil && !targets.contains(item),
                                    inProgrammer: inProgrammer.contains(item), located: programmer.located[item] != nil, taken: isTaken)
                    } else {
                        emptyTile(slot: slot)
                    }
                }
            }
            .onChange(of: scrollTarget) { _, t in if let t { proxy.scrollTo(t, anchor: .center); scrollTarget = nil } }
            }
        }
        // UI-58: a selection change that did not come from a tap here brings the first fixture into view.
        // A change of only the tapped item is that tap.
        .onChange(of: programmer.selection) { old, sel in
            let diff = Set(old).symmetricDifference(sel)
            guard diff.isEmpty || !diff.isSubset(of: sent), let first = sel.first, let p = pageOf[first.fixture] else { return }
            page = p
            scrollTarget = Item(fixture: first.fixture)
        }
    }
}

extension FixturesWindow {
    /// UI-59: Return selects the matches in number order; one already selected is skipped (a tap would deselect it).
    fileprivate func selectMatches(_ fixtures: [FixtureInfo]) {
        defer { find = ""; findFocused = false }   // done: the field empties and the keys go back to the console
        guard !find.isEmpty, ui.armedAllows(.fixture, engine) else { return }
        let selected = Set(engine.programmer.selection)
        for f in fixtures.filter(matches).sorted(by: { $0.number < $1.number }) where !selected.contains(Item(fixture: f.id)) {
            engine.selectFixture(f.id)
        }
    }

    /// One whole-fixture tile or one of its cells (UI-29).
    fileprivate func fixtureTile(_ fixture: FixtureInfo, _ item: Item, order: Int?, current: Bool, dimmed: Bool,
                                 inProgrammer: Bool, located: Bool, taken: Bool) -> some View {
        let model: String = item.cell == nil && !fixture.name.isEmpty ? Self.model(fixture) : ""   // UI-59
        let faded: Bool = !matches(fixture) || fixture.parked   // UI-59, PAT-35
        return Cell(number: item.cell == nil ? fixture.number : nil,
             tag: fixture.parked ? "PARK" : item.cell == nil && fixture.cells > 0 ? "\(fixture.cells)" : nil,   // PAT-35
             legend: item.cell.map { "\(fixture.number).\($0)" } ?? Self.legend(fixture),
             model: model,
             order: order,
             located: located,   // UI-26
             selected: order != nil,
             picked: taken,
             current: current,
             dimmed: dimmed,
             inProgrammer: inProgrammer,
             lamp: true,
             lampCell: fixture.parked ? nil : engine.live.cell(item),
             faded: faded) { tileTap(item) }.equatable()
        // UI-57: a right-click on a whole-fixture tile opens Fixture info.
        .overlay { if item.cell == nil { SecondaryClick { ui.fixtureInfo = FixtureRef(id: fixture.id) } } }
    }

    /// A tap on a fixture tile. UI-110: the fixture and the rows are looked up now, not captured by the tile.
    fileprivate func tileTap(_ item: Item) {
        let rows = latest.rows
        guard let fixture = rows.first(where: { $0.tile == .item(item) })?.fixture else { return }
        if fixture.parked && ui.function != .move {
            return   // PAT-35: a parked fixture is not selectable (Move can take it, UI-77)
        } else if NSApp.currentEvent?.modifierFlags.contains(.shift) == true, ui.function != .move, ui.function != .unfold,
                  let a = anchor, let from = rows.firstIndex(where: { $0.tile == .item(a) }),
                  let to = rows.firstIndex(where: { $0.tile == .item(item) }) {
            // UI-83: ⇧-click selects from the anchor to this tile in window order, backwards when it comes first.
            anchor = item
            sendTiles(from <= to ? Array(rows[from...to]) : Array(rows[to...from].reversed()))
        } else if let n = item.cell {
            anchor = item; sent = [item]
            if ui.armedAllows(.cell, engine) { engine.selectCell(fixture.id, cell: n) }
        } else {
            anchor = item; sent = [item]
            tap(fixture)
        }
    }

    /// UI-83: a box selects the tiles it touches; with Move or Unfold armed it only passes the gate.
    fileprivate func boxSelect(_ rows: [Row]) {
        guard !rows.isEmpty, ui.armedAllows(.fixture, engine), ui.function != .move, ui.function != .unfold else { return }
        sendTiles(rows, gated: false)
    }

    /// UI-83: one `programmer.select` per tile in the given order; a selected tile, an empty slot or a parked fixture is skipped.
    fileprivate func sendTiles(_ rows: [Row], gated: Bool = true) {
        guard !gated || ui.armedAllows(.fixture, engine) else { return }
        let selected = Set(engine.programmer.selection)
        sent = []
        for row in rows {
            guard case let .item(item) = row.tile, let f = row.fixture, !f.parked, !selected.contains(item) else { continue }
            sent.insert(item)
            if let n = item.cell { engine.selectCell(f.id, cell: n) } else { engine.selectFixture(f.id) }
        }
    }

    /// UI-77: an empty handle slot reacts only while Move is armed.
    fileprivate func emptyTile(slot: Int) -> some View {
        let reacts = ui.function == .move
        let action: (() -> Void)? = reacts ? { moveTap(nil, page: latest.page, slot: slot) } : nil   // UI-110: the page shown at the tap
        return Cell(number: nil, empty: true, armed: reacts, action: action).equatable()
    }

    /// UI-77: Move on a fixture tile or an empty slot (`fixture` nil): the first fixture tapped is taken, the next tile is the target.
    fileprivate func moveTap(_ fixture: FixtureInfo?, page: Int, slot: Int) {
        guard ui.armedAllows(.fixtureButton, engine) else { return }   // UI-42
        guard let taken = ui.moveFixture else {
            guard let fixture else { return engine.say("Move: tap the fixture to move first.") }
            ui.moveFixture = fixture.id
            return engine.say("Move fixture \(fixture.number): tap an empty button, or a fixture to swap with.")
        }
        if fixture?.id == taken {
            ui.moveFixture = nil
            return engine.say("Move: tap the fixture to move.")
        }
        guard page > 0, slot > 0 else { return }   // a target without a handle cannot happen
        ui.sendPicks(engine) { engine.patchHandle(id: taken, page: page, slot: slot) }
    }

    /// While Unfold is armed a tap folds or unfolds instead of selecting (UI-29), then disarms.
    fileprivate func tap(_ fixture: FixtureInfo) {
        if ui.function == .move { return moveTap(fixture, page: fixture.handle?.page ?? 0, slot: fixture.handle?.slot ?? 0) }   // UI-77
        Self.tapFixture(fixture.id, cells: fixture.cells, ui: ui, engine: engine)
    }

    /// The tile tap of a whole fixture without Move (the Plan view's tap shares it, PLN-12).
    static func tapFixture(_ id: Int, cells: Int, ui: UIState, engine: EngineClient) {
        if ui.alignOpen {   // PRG-116: the tap picks the source and does not select
            if let f = engine.fixtures.first(where: { $0.id == id }) { ui.alignFrom = AlignSource(fixture: f.number, group: nil, label: "\(f.number)") }
            return
        }
        guard ui.armedAllows(.fixture, engine) else { return }   // UI-42
        guard ui.function == .unfold else { return engine.selectFixture(id) }
        if cells == 0 {
            engine.say("Unfold: this fixture has no cells.")
        } else if !ui.unfolded.insert(id).inserted {
            ui.unfolded.remove(id)
        }
        ui.cancelModes()
    }
}

// MARK: - Groups (UI-12)

struct GroupsWindow: View {
    /// UI-88: nil = no switch.
    var switcher: Binding<FixturesView>?
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    /// UI-110: the group just tapped, lit until the engine answers.
    @State private var tapped: Int?

    var body: some View {
        let byId = Dictionary(engine.groups.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        // 24 cells, or more (whole rows of 6) when the show has higher group numbers.
        let cells = max(24, ((engine.groups.map(\.id).max() ?? 0) + 5) / 6 * 6)
        let selection = Set(programmer.selection)
        // FIX-159 (PAT-30): the engine leaves parked fixtures out of a group's selection.
        let parked = Set(engine.fixtures.filter(\.parked).map(\.id))

        PanelWindow(
            title: "Groups",
            info: counted(engine.groups.count, "group"),
            accessory: { if let switcher { WindowSwitch(view: switcher) } }   // Record is a function button now (UI-16)
        ) {
            CellScroll {
                ForEach(1...cells, id: \.self) { id in
                    if let group = byId[id] {
                        let hanging = group.fixtures.filter { !parked.contains($0.fixture) }   // FIX-159
                        Cell(number: id, tag: "\(group.fixtures.count)", legend: group.shownLegend,
                             selected: !hanging.isEmpty && (tapped == id || hanging.allSatisfy(selection.contains)),
                             picked: ui.isPicked(.group, id),
                             mask: true) { if GroupTaps.tap(id, group, engine: engine, ui: ui), !group.fixtures.isEmpty { tapped = id } }.equatable()
                    } else {
                        // Empty cells only react while Record or a group function is armed; any other
                        // armed function gets its refusal said (UI-42).
                        let reacts = ui.recordTargets || ui.groupFunctionArmed
                        Cell(number: id, empty: true, armed: reacts,
                             action: ui.recordTargets || ui.function != nil ? { GroupTaps.tap(id, nil, engine: engine, ui: ui) } : nil).equatable()
                    }
                }
            }
        }
        // UI-110: the engine's selection decides from its next answer; a refusal or no change ends the light too.
        .onChange(of: programmer.selection) { _, _ in tapped = nil }
        .onChange(of: engine.refusals) { _, _ in tapped = nil }
        .task(id: tapped) {
            guard tapped != nil, (try? await Task.sleep(nanoseconds: 500_000_000)) != nil else { return }
            tapped = nil
        }
    }
}

/// UI-46: the armed tap on a group, called by the Groups window and by the command line (`Group n`).
@MainActor
enum GroupTaps {
    /// While armed, the next group tap records instead of selecting. UI-110: true only when it asked the engine to select.
    @discardableResult
    static func tap(_ id: Int, _ group: GroupInfo?, engine: EngineClient, ui: UIState) -> Bool {
        if ui.alignOpen {   // PRG-116
            guard group != nil else { engine.say("Align: tap a recorded group."); return false }
            ui.alignFrom = AlignSource(fixture: nil, group: id, label: "group \(id)")
        } else if ui.recordTargets, ui.recordMaster == "Group" {
            // GRM-15: this tap picks the group of a group master; the handle tap records it.
            guard group != nil else { engine.say("Group Master: tap an existing group."); return false }
            ui.recordMasterGroup = id
            engine.say("Group Master: tap an empty handle.")
        } else if ui.recordTargets {
            // PRG-97: a used group asks Replace or Merge on the softkeys; a free one records at once.
            guard group != nil else {
                engine.recordGroup(id)
                ui.recordArmed = false
                return false
            }
            ui.usedCell = nil
            ui.usedHandle = nil
            ui.usedCue = nil
            ui.maskMenu = false
            ui.usedGroup = id
            engine.say("Group \(id) is used: Replace or Merge on the softkeys.")
        } else if !ui.armedAllows(.group, engine) {
            return false
        } else if let function = ui.function, ui.groupFunctionArmed {
            perform(function, id, group, engine: engine, ui: ui)
        } else if group != nil {
            engine.selectGroup(id)
            return true
        }
        return false
    }

    /// PRG-94: Copy, Move, Delete and Set Legend on a group; the engine refuses a bad target (PRG-89).
    private static func perform(_ function: PaletteFunction, _ id: Int, _ group: GroupInfo?, engine: EngineClient, ui: UIState) {
        switch function {
        case .copy, .move, .delete:   // UI-64
            switch ui.pickTap(.group, item: group != nil ? id : nil, order: engine.groups.map(\.id).sorted()) {
            case .picked: engine.sayPicks(ui)
            case .target:
                ui.sendPicks(engine) {
                    function == .copy ? engine.copyGroups(ui.picks, to: id, layout: ui.layoutWire)
                                      : engine.moveGroups(ui.picks, to: id, layout: ui.layoutWire, swap: ui.swapIfRequired)
                }
            case .empty: engine.say(function == .delete ? "Group \(id) is empty" : "Tap a recorded group as the source.")
            }
        case .legend:
            guard group != nil else { return engine.say("Group \(id) is empty") }
            ui.groupLegendEditing = GroupRef(number: id)
        default:
            break
        }
    }
}

// MARK: - Workspaces (UI-08)

enum WindowKind {
    case groups, fixtures, colours, positions, beams, programmer, picker, cues, active
    /// FX-36: the Shapes workspace.
    case looks, effect

    /// The palette window this is, if it is one.
    var paletteKind: PaletteWindowKind? {
        switch self {
        case .colours: return .colours
        case .positions: return .positions
        case .beams: return .beams
        default: return nil
        }
    }

    @ViewBuilder func view(workspace: String) -> some View {
        switch self {
        case .groups: GroupsWindow()
        case .fixtures: FixturesSlot(workspace: workspace)
        case .colours: PaletteWindow(kind: .colours)
        case .positions: PaletteWindow(kind: .positions)
        case .beams: PaletteWindow(kind: .beams)
        case .programmer: ProgrammerWindow()
        case .picker: ColourPickerWindow()
        case .cues: CueWindow()
        case .active: ActivePlaybacksWindow()
        case .looks: LooksWindow()
        case .effect: EffectWindow()
        }
    }
}

struct Workspace {
    let name: String
    let windows: [WindowKind]

    static let all = [
        Workspace(name: "Groups + Palettes", windows: [.groups, .colours, .positions, .beams]),
        Workspace(name: "Fixtures + Groups", windows: [.fixtures, .groups, .colours, .programmer]),
        Workspace(name: "Colour", windows: [.fixtures, .picker, .colours, .programmer]),
        Workspace(name: "Playbacks", windows: [.cues, .active, .fixtures, .programmer]),
        Workspace(name: "Shapes", windows: [.looks, .effect, .fixtures]),
    ]
    /// FX-36: its index (F5); the effect wheels are on while it shows.
    static let shapes = 4
    /// FX-103: Groups + Palettes (F1).
    static let palettes = 0
}

/// The fixed 2x2 grid of one workspace, separated by 1 px hairlines; with three windows the second takes the whole right
/// half (FX-95). PLN-25: Expand gives the Fixtures window the whole
/// grid. The four cells stay in one fixed structure (each only changes its frame and offset), so no window is rebuilt and the
/// Plan keeps its zoom and pan.
struct WindowGrid: View {
    let workspace: Workspace
    @Environment(UIState.self) private var ui

    var body: some View {
        GeometryReader { geo in
            let w = (geo.size.width - 1) / 2, h = (geo.size.height - 1) / 2
            let big: Int? = ui.planExpand == workspace.name ? workspace.windows.firstIndex(of: .fixtures) : nil
            let three = workspace.windows.count == 3
            ZStack(alignment: .topLeading) {
                ForEach(0..<4, id: \.self) { i in cell(i, w, h, geo.size, big) }
                VLine().frame(height: geo.size.height).offset(x: w).opacity(big == nil ? 1 : 0)
                HLine().frame(width: three ? w : geo.size.width).offset(y: h).opacity(big == nil ? 1 : 0)
            }
        }
    }

    @ViewBuilder private func cell(_ i: Int, _ w: CGFloat, _ h: CGFloat, _ whole: CGSize, _ big: Int?) -> some View {
        if let kind = workspace.windows[safe: i] {
            let isBig = big == i, hidden = big != nil && !isBig
            let tall = i == 1 && workspace.windows.count == 3
            kind.view(workspace: workspace.name)
                .frame(width: isBig ? whole.width : max(0, w), height: isBig || tall ? whole.height : max(0, h)).clipped()
                .offset(x: isBig ? 0 : CGFloat(i % 2) * (w + 1), y: isBig ? 0 : CGFloat(i / 2) * (h + 1))
                .opacity(hidden ? 0 : 1)
                .allowsHitTesting(!hidden)
                .disabled(hidden)   // as a hidden workspace: no text field keeps the keyboard (UI-86)
                .accessibilityElement(children: hidden ? .ignore : .contain)
                .accessibilityHidden(hidden)
        }
    }
}

extension Array {
    subscript(safe index: Int) -> Element? { indices.contains(index) ? self[index] : nil }
}
