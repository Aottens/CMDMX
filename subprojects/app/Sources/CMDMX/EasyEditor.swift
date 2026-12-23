import SwiftUI

// EZY-14: the Easy editor. Every change builds the full new section list from `engine.easy` plus the edit and sends
// `easy.set`; there is no local copy of the view, so the engine's delta is what redraws. No lighting logic here:
// the engine validates and refuses with a warning (`engine.lastMessage`).

struct EasyEditor: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var line: TokenLine
    @AppStorage("easyAlwaysStart") private var alwaysStart = false   // EZY-11: per Mac, not in the show
    /// The section Add goes to, and the selected tile (section, tile).
    @State private var target = 0
    @State private var sel: [Int]?
    @State private var page = 1
    @State private var code = ""

    private var sections: [EasyState.Section] { engine.easy.sections }
    private var pages: [Int] { Array(Set(engine.playbacks.map(\.stored.page))).sorted() }
    private var sorted: [PlaybackInfo] {
        engine.playbacks.sorted { ($0.stored.page, $0.stored.slot) < ($1.stored.page, $1.stored.slot) }
    }

    /// Builds the new view from the current one plus the edit, and sends it.
    private func edit(_ change: (inout [EasyState.Section]) -> Void) {
        var s = sections
        change(&s)
        engine.easySet(s)
    }

    private func newTile(_ p: PlaybackInfo) -> EasyState.Tile {
        var tile = EasyState.Tile()
        tile.playback = p.id
        tile.kind = p.isCueList || p.isChase ? "list" : p.stored.isGroupMaster ? "fader" : "look"
        return tile
    }

    private func add(_ tiles: [EasyState.Tile]) {
        edit { s in
            if s.isEmpty { var n = EasyState.Section(); n.name = "Section 1"; s.append(n) }
            s[min(target, s.count - 1)].tiles += tiles
        }
        if sections.isEmpty { target = 0 }
    }

    private func addSection() {
        edit { s in var n = EasyState.Section(); n.name = "Section \(s.count + 1)"; s.append(n) }
        target = sections.count   // the new one (the delta has not arrived yet)
    }

    /// "s:t" payload: inserts before tile `at` of section `to`, or appends when `at` is nil.
    private func move(_ payload: String, to: Int, at: Int?) {
        let p = payload.split(separator: ":").compactMap { Int($0) }
        guard p.count == 2 else { return }
        edit { s in
            guard s.indices.contains(p[0]), s[p[0]].tiles.indices.contains(p[1]), s.indices.contains(to) else { return }
            let tile = s[p[0]].tiles.remove(at: p[1])
            var i = at ?? s[to].tiles.count
            if p[0] == to, p[1] < i { i -= 1 }
            s[to].tiles.insert(tile, at: min(max(i, 0), s[to].tiles.count))
        }
        sel = nil
    }

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            PanelWindow(title: "Easy view", framed: true, accessory: {
                Button("Add section") { addSection() }.buttonStyle(FlatButton(compact: true))
            }) {
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        if sections.isEmpty {
                            Text("No Easy view yet. Add a section, or add a tile and a section is made for it.")
                                .font(Typo.ui(11)).foregroundStyle(t.fg2)
                        }
                        ForEach(Array(sections.enumerated()), id: \.offset) { s, section in
                            sectionView(s, section)
                        }
                    }
                    .padding(8).frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            PanelWindow(title: "Add to \(sections.indices.contains(target) ? sections[target].name : "Section 1")", framed: true,
                        accessory: { EmptyView() }) { sidePanel }
                .frame(width: 320)
        }
        .padding(8)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(t.bg)
        .disabled(engine.locked)
        .onAppear { if let p = pages.first { page = p } }
    }

    // MARK: sections and tiles

    private func sectionView(_ s: Int, _ section: EasyState.Section) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                SectionNameField(name: section.name) { n in edit { $0[s].name = n } }
                Toggle("Solo", isOn: Binding(get: { section.solo }, set: { v in edit { $0[s].solo = v } }))
                Button("↑") { edit { $0.swapAt(s, s - 1) }; target = s - 1 }.disabled(s == 0)
                Button("↓") { edit { $0.swapAt(s, s + 1) }; target = s + 1 }.disabled(s == sections.count - 1)
                Button("Delete") { edit { $0.remove(at: s) }; target = 0; sel = nil }
                Spacer(minLength: 0)
            }
            .buttonStyle(FlatButton(compact: true)).font(Typo.ui(11))
            LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 8)], alignment: .leading, spacing: 8) {
                ForEach(Array(section.tiles.enumerated()), id: \.offset) { i, tile in
                    tileCard(s, i, tile)
                        .draggable("\(s):\(i)")
                        .dropDestination(for: String.self) { items, _ in
                            items.first.map { move($0, to: s, at: i) } != nil
                        }
                }
            }
            .frame(minHeight: 40)
            if let sel, sel.count == 2, sel[0] == s, section.tiles.indices.contains(sel[1]) {
                TileEditor(tile: section.tiles[sel[1]], playback: section.tiles[sel[1]].playback.flatMap { engine.playback($0) },
                           change: { c in edit { c(&$0[s].tiles[sel[1]]) } },
                           delete: { edit { $0[s].tiles.remove(at: sel[1]) }; self.sel = nil })
                .id(sel)   // a fresh legend field for each tile selected
            }
        }
        .padding(8)
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(target == s ? t.fg2 : t.line, lineWidth: 1))
        .contentShape(Rectangle())
        .onTapGesture { target = s }
        .dropDestination(for: String.self) { items, _ in items.first.map { move($0, to: s, at: nil) } != nil }
    }

    private func tileCard(_ s: Int, _ i: Int, _ tile: EasyState.Tile) -> some View {
        let p = tile.playback.flatMap { engine.playback($0) }
        let name = tile.legend.flatMap { $0.isEmpty ? nil : $0 } ?? p.map { engine.shownLegend($0) }
            ?? (tile.kind == "blackout" ? "Blackout" : "Grand Master")
        let on = sel == [s, i]
        return VStack(alignment: .leading, spacing: 2) {
            Text(name).font(Typo.legend(Typo.large, .semibold)).lineLimit(2)
            Text(tile.kind.replacingOccurrences(of: "_", with: " ") + (tile.max.map { $0 < 100 ? " · max \(Int($0))%" : "" } ?? ""))
                .font(Typo.mono(9)).foregroundStyle(t.fg3)
        }
        .frame(maxWidth: .infinity, minHeight: 56, alignment: .topLeading).padding(6)
        .background(RoundedRectangle(cornerRadius: radius).fill(on ? t.surf2 : t.surf))
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(on ? t.fg : t.line, lineWidth: 1))
        .contentShape(Rectangle())
        .onTapGesture { sel = [s, i]; target = s }
    }

    // MARK: side panel

    private var sidePanel: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Picker("Page", selection: $page) { ForEach(pages, id: \.self) { Text("Page \($0)").tag($0) } }
                    .labelsHidden().frame(width: 100)
                Button("Add page \(page)") {
                    add(sorted.filter { $0.stored.page == page }.map(newTile))
                }.buttonStyle(FlatButton(compact: true)).disabled(pages.isEmpty)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 2) {
                    entry("Grand Master", "") { var x = EasyState.Tile(); x.kind = "grand_master"; add([x]) }
                    entry("Blackout", "") { var x = EasyState.Tile(); x.kind = "blackout"; add([x]) }
                    ForEach(sorted) { p in
                        entry("\(p.homeHandle)  \(p.stored.legend)",
                              p.stored.isGroupMaster ? "Group master" : p.isChase ? "Chase" : p.isCueList ? "Cue list" : "Look") { add([newTile(p)]) }
                    }
                }
            }
            .frame(maxHeight: .infinity)
            HLine()
            HStack {
                Text(engine.easy.hasCode ? "Code set" : "No code").font(Typo.ui(11)).foregroundStyle(engine.easy.hasCode ? t.green : t.fg2)
                TextField("1 to 8 digits", text: $code).textFieldStyle(.roundedBorder)
                    .onChange(of: code) { _, v in code = String(v.filter(\.isASCII).filter(\.isNumber).prefix(8)) }
            }
            HStack(spacing: 8) {
                Button("Set code") { engine.easyCode(code); code = "" }.disabled(code.isEmpty)
                Button("Clear code") { engine.easyCode(nil) }.disabled(!engine.easy.hasCode)
                Spacer(minLength: 0)
                Button("Try Easy") { ui.enterEasy(engine, line: line) }.disabled(!engine.hasEasyView)
            }.buttonStyle(FlatButton())
            Toggle("On this Mac, always start in Easy", isOn: $alwaysStart).font(Typo.ui(11))
            if let m = engine.lastMessage { Text(m).font(Typo.ui(11)).foregroundStyle(t.amber) }
        }
        .padding(8).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }

    private func entry(_ title: String, _ kind: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack {
                Text(title).font(Typo.ui(12)).lineLimit(1)
                Spacer(minLength: 0)
                Text(kind).font(Typo.mono(9)).foregroundStyle(t.fg3)
            }
            .padding(.vertical, 4).padding(.horizontal, 6).contentShape(Rectangle())
        }.buttonStyle(.plain)
    }
}

/// A name that commits on Return; an empty name is refused here (the engine would refuse it too).
private struct SectionNameField: View {
    let name: String
    let commit: (String) -> Void
    @State private var text = ""
    var body: some View {
        TextField("Section name", text: $text).textFieldStyle(.roundedBorder).frame(width: 160)
            .onSubmit { if text.isEmpty { text = name } else if text != name { commit(String(text.prefix(32))) } }
            .onAppear { text = name }
            .onChange(of: name) { _, n in text = n }
    }
}

/// The selected tile: legend, kind, cap, delete.
private struct TileEditor: View {
    @Environment(\.theme) private var t
    let tile: EasyState.Tile
    let playback: PlaybackInfo?
    let change: ((inout EasyState.Tile) -> Void) -> Void
    let delete: () -> Void
    @State private var legend = ""

    private var kinds: [String] {
        guard let p = playback else { return [] }
        return ["look"] + (p.isCueList || p.isChase ? ["list"] : []) + ["fader"]
    }

    var body: some View {
        HStack(spacing: 8) {
            TextField("Legend", text: $legend).textFieldStyle(.roundedBorder).frame(width: 160)
                .onSubmit { let l = String(legend.prefix(24)); legend = l; change { $0.legend = l.isEmpty ? nil : l } }
            if !kinds.isEmpty {
                Picker("Kind", selection: Binding(get: { tile.kind }, set: { k in change { $0.kind = k; if k != "fader" { $0.max = nil } } })) {
                    ForEach(kinds, id: \.self) { Text($0).tag($0) }
                }.labelsHidden().frame(width: 90)
            }
            if tile.kind == "fader" || tile.kind == "grand_master" {
                let cap = Binding(get: { tile.max ?? 100 }, set: { (v: Double) in change { $0.max = min(100, max(1, v.rounded())) } })
                Text("Max").font(Typo.ui(11))
                TextField("", value: cap, format: .number).textFieldStyle(.roundedBorder).numberEntry().frame(width: 44)   // any value 1...100
                Stepper("%", value: cap, in: 1...100, step: 5).font(Typo.ui(11))
            }
            Button("Delete tile", action: delete).buttonStyle(FlatButton(compact: true))
            Spacer(minLength: 0)
        }
        .onAppear { legend = tile.legend ?? "" }
        .onChange(of: tile.legend) { _, l in legend = l ?? "" }
    }
}
