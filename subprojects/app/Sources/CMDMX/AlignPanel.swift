import SwiftUI

/// PRG-116: where Align copies from, a fixture's user number or a group id.
struct AlignSource: Equatable {
    let fixture: Int?
    let group: Int?
    let label: String
}

/// PRG-116: the small non-modal Align panel; the engine does all the copying.
struct AlignPanel: View {
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @Environment(\.theme) private var t
    private static let letters = ["I", "P", "C", "G", "B", "E", "S"]

    var body: some View {
        @Bindable var ui = ui
        VStack(alignment: .leading, spacing: 8) {
            Text("ALIGN").font(Typo.mono(9, .medium)).tracking(0.5).foregroundStyle(t.fg2)
            HStack(spacing: 4) {
                ForEach(Self.letters, id: \.self) { l in
                    let on = ui.alignGroups.contains(l)
                    Button(l) { if on { ui.alignGroups.remove(l) } else { ui.alignGroups.insert(l) } }
                        .buttonStyle(.plain).font(Typo.mono(Typo.small, .semibold))
                        .frame(width: 28, height: 24)
                        .background(on ? t.blue.opacity(0.35) : t.bg).foregroundStyle(on ? t.fg : t.fg2)
                        .overlay(Rectangle().strokeBorder(t.fg2.opacity(0.4)))
                }
            }
            twoWay("Programmer", "All", $ui.alignAll)
            twoWay("Repeat", "Spread", $ui.alignSpread)
            twoWay("Keep palettes", "Values", $ui.alignValues)
            Text(ui.alignFrom.map { from in let n = engine.programmer.selection.count; return "Align \(n) fixture\(n == 1 ? "" : "s") from \(from.label)" }
                 ?? "Touch the fixture or group to align from")
                .font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            HStack {
                Button("Cancel") { ui.cancelModes() }
                Button("Align") { go() }.disabled(ui.alignFrom == nil || ui.alignGroups.isEmpty)
            }
        }
        .padding(10).frame(width: 260)
        .background(t.bg).overlay(Rectangle().strokeBorder(t.fg2.opacity(0.5)))
    }

    private func twoWay(_ a: String, _ b: String, _ flag: Binding<Bool>) -> some View {
        Picker("", selection: flag) { Text(a).tag(false); Text(b).tag(true) }
            .pickerStyle(.segmented).labelsHidden()
    }

    private func go() {
        guard let from = ui.alignFrom else { return }
        let source: [String: Int] = from.fixture.map { ["fixture": $0] } ?? ["group": from.group ?? 0]
        engine.align(source: source, groups: Self.letters.filter(ui.alignGroups.contains),
                     attributes: ui.alignAll ? "All" : "Programmer", count: ui.alignSpread ? "Spread" : "Repeat",
                     palettes: ui.alignValues ? "Values" : "Keep")
        ui.cancelModes()
    }
}
