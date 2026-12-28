import AppKit
import SwiftUI

// The Programmer table (UI-14) and the Colour picker (UI-15). Pure rendering of the engine's
// programmer state (IPC-21, IPC-22) plus command sending: the picker sends the hue and saturation
// under the pointer (IPC-23) and wheel steps (IPC-13), and draws what the engine reports.

/// A window's one-line note on an empty state (the sketch's .note).
struct NoteText: View {
    @Environment(\.theme) private var t
    let note: String

    var body: some View {
        ScrollView {
            Text(note).font(Typo.ui()).foregroundStyle(t.fg2)
                .frame(maxWidth: 330, alignment: .leading).padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

// MARK: - Programmer (UI-14)

struct ProgrammerWindow: View {
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine

    private static let columns = ["I", "P", "C", "B"]
    /// UI-62: the cells ("item+group") a right-click opened to show their values.
    @State private var open: Set<String> = []

    var body: some View {
        let rows = cellsAfterFixtures(programmer.contents, engine.fixtures) { $0.item }
        let fixtures = Dictionary(engine.fixtures.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })

        PanelWindow(title: engine.blind ? "Programmer · Blind" : "Programmer", info: rows.isEmpty ? "empty" : counted(Set(rows.map(\.fixture)).count, "fixture"), accessory: { EmptyView() }) {
            if rows.isEmpty {
                NoteText(note: "Only attributes you touch land here, in red. Values from a palette show the palette name in cyan. Locate and Highlight never land here.")
            } else {
                ScrollView {
                    LazyVStack(spacing: 0, pinnedViews: .sectionHeaders) {
                        Section {
                            ForEach(rows) { row in
                                let fixture = fixtures[row.fixture]
                                line(number: Text(Self.number(row.item, fixture)).foregroundStyle(t.fg2),
                                     name: Text(row.item.cell == nil ? fixture.map(Self.title) ?? "" : "").foregroundStyle(t.fg)) { group in
                                    cell(row, fixture, group)
                                }
                                HLine()
                            }
                        } header: {
                            VStack(spacing: 0) {
                                line(number: header("#"), name: header("Fixture")) { header($0) }
                                HLine()
                            }
                            .background(t.bg)
                        }
                    }
                }
            }
        }
    }

    private func header(_ s: String) -> some View {
        Text(s.uppercased()).font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3)
    }

    /// One table line: # and Fixture, then the I, P, C and B columns.
    private func line(number: some View, name: some View, column: @escaping (String) -> some View) -> some View {
        HStack(alignment: .top, spacing: 0) {
            number.frame(width: 34, alignment: .leading)
            name.lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
            ForEach(Self.columns, id: \.self) { group in
                column(group).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .font(Typo.mono(11))
        .padding(.horizontal, 7).padding(.vertical, 3)
    }

    /// `#` of a row: the fixture number, `901.2` for a cell item.
    static func number(_ item: Item, _ fixture: FixtureInfo?) -> String {
        let n = String(fixture?.number ?? item.fixture)
        return item.cell.map { "\(n).\($0)" } ?? n
    }

    /// The fixture's name, else the model part of `manufacturer/model`.
    private static func title(_ f: FixtureInfo) -> String {
        if !f.name.isEmpty { return f.name }
        return f.profile.split(separator: "/").last.map(String.init) ?? f.profile
    }

    /// The values of one row that the fixture's `attributes` map places in `group`; "·" if none.
    @ViewBuilder private func cell(_ row: ProgrammerContent, _ fixture: FixtureInfo?, _ group: String) -> some View {
        let mine = row.values.filter { (row.item.cell == nil ? fixture?.attributes : fixture?.cellAttributes)?[$0.key] == group }.sorted { $0.key < $1.key }
        let key = "\(row.item.fixture).\(row.item.cell ?? 0)\(group)"
        if mine.isEmpty {
            Text("·").foregroundStyle(t.fg3)
        } else if !open.contains(key), let id = Self.onePalette(mine.map { row.palettes[$0.key] }) {
            // UI-62: one palette for the whole group shows once; a right-click shows the values.
            let legend = engine.palettes.first { $0.id == id }?.shownLegend ?? "palette"
            let line = Self.paletteLine(mine.map(\.value), legend, t)
            // A fade still running adds the amber bar of the lowest progress.
            if let progress = mine.compactMap({ row.fading[$0.key] }).min() {
                Text("\(line) \(Text(Self.bar(progress)).foregroundStyle(t.amber))").overlay { RightClickCatcher { open.insert(key) } }
            } else {
                line.overlay { RightClickCatcher { open.insert(key) } }
            }
        } else {
            // Red = touched by hand; cyan + the palette's legend = referenced from a palette (PAL-30).
            let items = mine.map { name, value -> Text in
                let text: Text
                switch value {
                case .level(let v):
                    text = Text(mine.count > 1 ? "\(name) \(percent(v))" : percent(v))
                case .colour(let r, let g, let b):
                    text = Text("\(Text(Image(systemName: "square.fill")).font(.system(size: 8)).foregroundStyle(Color(red: r, green: g, blue: b))) \(Self.hex(r, g, b))")
                }
                guard let id = row.palettes[name] else { return text.foregroundStyle(t.red) }
                let legend = engine.palettes.first { $0.id == id }?.shownLegend ?? "palette"
                let target = Text("\(text) \(legend)").foregroundStyle(t.cyan)
                // A fade still running keeps its target and adds an amber bar filling up (PAL-30).
                guard let progress = row.fading[name] else { return target }
                return Text("\(target) \(Text(Self.bar(progress)).foregroundStyle(t.amber))")
            }
            items.dropFirst().reduce(items[0]) { Text("\($0) · \($1)") }
                .overlay { if Self.onePalette(mine.map { row.palettes[$0.key] }) != nil { RightClickCatcher { open.remove(key) } } }
        }
    }

    /// The amber fade bar, ▰▰▱▱▱.
    static func bar(_ progress: Double) -> String {
        let filled = Int((progress.clamped01 * 5).rounded(.down))
        return String(repeating: "▰", count: filled) + String(repeating: "▱", count: 5 - filled)
    }

    /// UI-62: the palette all of a group's values refer to; nil without values, by hand, or with different palettes.
    static func onePalette<P: Hashable>(_ refs: [P?]) -> P? {
        guard let first = refs.first, let p = first, refs.allSatisfy({ $0 == p }) else { return nil }
        return p
    }

    /// UI-62: the palette's legend in cyan, a swatch first when one of the values is a colour ("■ Warm").
    static func paletteLine(_ values: [ProgrammerValue], _ legend: String, _ t: Theme) -> Text {
        for case .colour(let r, let g, let b) in values {
            return Text("\(Text(Image(systemName: "square.fill")).font(.system(size: 8)).foregroundStyle(Color(red: r, green: g, blue: b))) \(legend)").foregroundStyle(t.cyan)
        }
        return Text(legend).foregroundStyle(t.cyan)
    }

    /// #RRGGBB from sRGB 0...1; formatting only.
    static func hex(_ r: Double, _ g: Double, _ b: Double) -> String {
        func byte(_ v: Double) -> Int { Int((v.clamped01 * 255).rounded()) }
        return String(format: "#%02X%02X%02X", byte(r), byte(g), byte(b))
    }
}

// MARK: - Colour picker (UI-15)

struct ColourPickerWindow: View {
    @Environment(\.theme) private var t
    @ShownProgrammer private var programmer
    @Environment(EngineClient.self) private var engine
    @State private var gelQuery = ""
    @State private var showGels = false
    @FocusState private var gelFocus: Bool

    var body: some View {
        PanelWindow(title: "Colour picker",
                    info: programmer.colour == nil ? "select colour fixtures" : programmer.colourModel.uppercased(),
                    accessory: { EmptyView() }) {
            if let colour = programmer.colour {
                if showGels {
                    // UI-32: Gels takes the whole window: switch, LEE tab and search on one row, the reading, the grid.
                    VStack(alignment: .leading, spacing: 4) {
                        HStack(spacing: 6) {
                            modeSwitch.frame(width: 100)
                            Text("LEE").font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg)
                                .padding(.horizontal, 5).padding(.vertical, 1)
                                .background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
                            TextField("number or name", text: $gelQuery).textFieldStyle(.roundedBorder).font(Typo.mono(Typo.small))
                                .focused($gelFocus)
                                .onSubmit { gelFocus = false }      // Return and Esc leave the field, keeping the query
                        }
                        if let gel = colour.gel { gelReading(gel) }
                        gelGrid
                    }
                    .padding(6)
                } else {
                    HStack(spacing: 6) {
                        VStack(alignment: .leading, spacing: 3) {
                            // UI-32: the gel the colour reads as, above the field.
                            if let gel = colour.gel { gelReading(gel) }
                            HueSaturationField(colour: colour)
                        }
                        VStack(alignment: .leading, spacing: 3) {
                            modeSwitch
                            ScrollView {
                                VStack(alignment: .leading, spacing: 3) {
                                    if programmer.activeGroup == "C" {
                                        ForEach(programmer.wheels) { MixBar(wheel: $0) }
                                    } else {
                                        Text("pick the C tab for the bars").font(Typo.ui(11)).foregroundStyle(t.fg3)
                                    }
                                    ctRow
                                }
                            }
                        }
                        .frame(width: 150)
                    }
                    .padding(6)
                }
            } else {
                NoteText(note: "Select fixtures that mix colour. The picker sets one target colour; each fixture type maps it to its own emitters (RGBW, RGB+Lime, RGB). Gel book: LEE first.")
            }
        }
    }

    /// IPC-46: CTO/CTB steps on the target colour, whatever the colour model. One row per gel kind.
    private var ctRow: some View {
        VStack(spacing: 3) {
            ForEach(["cto", "ctb"], id: \.self) { kind in
                HStack(spacing: 3) {
                    Text(kind.uppercased()).font(Typo.mono(Typo.small)).foregroundStyle(t.fg3).fixedSize()
                    ForEach([("⅛", "eighth"), ("¼", "quarter"), ("½", "half"), ("Full", "full")], id: \.1) { label, size in
                        Button { engine.ctStep("\(kind)_\(size)") } label: {
                            Text(label).font(Typo.mono(Typo.body)).lineLimit(1).fixedSize().frame(maxWidth: .infinity)
                        }
                        .buttonStyle(FlatButton())
                    }
                }
            }
        }
        .padding(.top, 4)
    }

    /// Mix | Gels (the app's own view choice); a tap also drops the search field's focus.
    private var modeSwitch: some View {
        HStack(spacing: 2) {
            ForEach([("Mix", false), ("Gels", true)], id: \.0) { label, gels in
                Button { showGels = gels; gelFocus = false } label: { Text(label).frame(maxWidth: .infinity) }
                    .buttonStyle(ModeButton(on: showGels == gels))
            }
        }
    }

    private func gelReading(_ gel: GelRef) -> some View {
        Text(verbatim: "\(gel.range.uppercased()) \(gel.number) \(gel.name)")
            .font(Typo.mono(Typo.small)).foregroundStyle(t.fg2).lineLimit(1)
    }

    /// UI-32: the gel book's swatches (IPC-47), in the engine's order; as many per row as the width allows.
    private var gelGrid: some View {
        let current = programmer.colour?.gel?.number
        return Group {
            if engine.gels.isEmpty {
                Text("No gels in this build (LEE table pending)").font(Typo.ui(11)).foregroundStyle(t.fg3)
            } else {
                ScrollView {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 64), spacing: 3)], spacing: 3) {
                        ForEach(filteredGels) { gel in
                            Button { gelFocus = false; engine.gel(gel.number) } label: {
                                VStack(alignment: .leading, spacing: 1) {
                                    RoundedRectangle(cornerRadius: radius).fill(Color(red: gel.r, green: gel.g, blue: gel.b)).frame(height: 16)
                                    Text(verbatim: "\(gel.number)").font(Typo.mono(Typo.small)).foregroundStyle(t.fg)
                                    Text(gel.name).font(Typo.ui(9)).foregroundStyle(t.fg3).lineLimit(1).truncationMode(.tail)
                                }
                                .padding(2)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .overlay(RoundedRectangle(cornerRadius: radius)
                                    .strokeBorder(gel.number == current ? t.blue : t.line, lineWidth: gel.number == current ? 2 : hairline))
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                            .help("LEE \(gel.number) \(gel.name)")
                        }
                    }
                }
            }
        }
    }

    /// Number prefix or case-insensitive name substring; empty search shows all (UI-32).
    private var filteredGels: [Gel] {
        let q = gelQuery.trimmingCharacters(in: .whitespaces).lowercased()
        guard !q.isEmpty else { return engine.gels }
        return engine.gels.filter { String($0.number).hasPrefix(q) || $0.name.lowercased().contains(q) }
    }
}

/// The hue/saturation field of the sketch's drawPicker(): hue left to right, white fading in
/// towards the bottom. The marker sits at the colour the engine reports (IPC-22).
private struct HueSaturationField: View {
    let colour: TargetColour
    @Environment(EngineClient.self) private var engine
    @State private var lastSend = Date.distantPast

    var body: some View {
        GeometryReader { geo in
            ZStack {
                LinearGradient(colors: (0...6).map { Color(hue: Double($0) / 6, saturation: 1, brightness: 1) },
                               startPoint: .leading, endPoint: .trailing)
                LinearGradient(colors: [.white.opacity(0), .white], startPoint: .top, endPoint: .bottom)
                ZStack {
                    Circle().strokeBorder(.black, lineWidth: 3)
                    Circle().strokeBorder(.white, lineWidth: 1.5).padding(0.75)
                }
                .frame(width: 18, height: 18)
                .position(x: colour.hue.clamped01 * geo.size.width, y: (1 - colour.saturation.clamped01) * geo.size.height)
            }
            .clipShape(RoundedRectangle(cornerRadius: radius))
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { send($0.location, in: geo.size, throttled: true) }
                    .onEnded { send($0.location, in: geo.size, throttled: false) }
            )
        }
        .frame(minHeight: 80)
    }

    /// At most one send per 25 ms while dragging; the final position always goes out.
    private func send(_ p: CGPoint, in size: CGSize, throttled: Bool) {
        let now = Date()
        guard size.width > 0, size.height > 0,
              !throttled || now.timeIntervalSince(lastSend) >= 0.025 else { return }
        lastSend = now
        engine.setColour(hue: p.x / size.width, saturation: 1 - p.y / size.height)
    }
}

/// One bar of the picker's mix column: letter, draggable bar, value. Drag steps like a wheel.
private struct MixBar: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @ShownProgrammer private var programmer
    let wheel: WheelState
    @State private var sentSteps = 0

    /// Bar colour is drawing only (the sketch's per-channel hues).
    private var tint: Color {
        switch wheel.attribute {
        case "Red": return t.red
        case "Green": return t.green
        case "Blue": return t.blue
        case "Cyan": return t.cyan
        case "Magenta": return Color(hex: 0xD6409F)
        case "Yellow": return Color(hex: 0xE5C20A)
        case "White": return t.fg
        case "Lime": return Color(hex: 0xA6D608)
        case "Amber": return t.amber
        default: return t.fg2
        }
    }

    /// IPC-46: the engine's reading in K, "—" for black.
    private var kelvinText: String {
        programmer.colour?.kelvin.map { "\(Int($0.rounded()))" } ?? "—"
    }

    var body: some View {
        HStack(spacing: 4) {
            Text(String(wheel.attribute.prefix(1)).uppercased()).frame(width: 14, alignment: .leading)
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    Rectangle().fill(t.surf)
                    Rectangle().fill(tint).frame(width: geo.size.width * wheel.value.clamped01)
                    if wheel.auto {   // IPC-46
                        Text(verbatim: "+AUTO").font(Typo.mono(8)).foregroundStyle(t.cyan).padding(.leading, 3)
                    }
                }
                .overlay(Rectangle().strokeBorder(t.line, lineWidth: hairline))
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { drag in
                            // Right = positive; same 1 step per point as the wheels (PRG-101).
                            let total = Int(drag.translation.width)
                            engine.wheel(attribute: wheel.attribute, steps: total - sentSteps,
                                         resolution: resolution(NSEvent.modifierFlags))
                            sentSteps = total
                        }
                        .onEnded { _ in sentSteps = 0 }
                )
            }
            .frame(height: 14)
            Text(wheel.attribute == "Kelvin" ? kelvinText
                 : wheel.attribute == "Hue" ? String(format: "%.0f", wheel.value * 360) : "\(Int((wheel.value * 100).rounded()))")
                .frame(width: wheel.attribute == "Kelvin" ? 40 : 26, alignment: .trailing)
        }
        .font(Typo.mono(Typo.small))
        .foregroundStyle(t.fg2)
        .background(ScrollCatcher { steps, flags in
            engine.wheel(attribute: wheel.attribute, steps: steps, resolution: resolution(flags))
        })
        .help(wheel.attribute)
    }
}
