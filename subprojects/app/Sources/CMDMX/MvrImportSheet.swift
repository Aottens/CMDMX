import SwiftUI

// UI-104..106: the plan sheet of Import MVR…. Pure rendering of the engine's plan: the numbers, places and
// problems are the engine's, and every checkbox or offset change asks the plan again (PAT-53).

struct MvrImportSheet: View {
    let file: URL
    @Environment(\.theme) private var t
    @Environment(\.dismiss) private var dismiss
    @Environment(EngineClient.self) private var engine
    /// UI-104: the first plan's rows, so a skipped row stays in the table.
    @State private var rows: [MvrPlan.Fixture] = []
    @State private var skip: Set<String> = []
    @State private var offset = ["0", "0", "0"]
    @State private var importing = false
    @State private var refusal: String?

    private var latest: [String: MvrPlan.Fixture] {
        Dictionary((engine.mvrPlan?.fixtures ?? []).map { ($0.uuid, $0) }, uniquingKeysWith: { _, l in l })
    }
    private var offsetMetres: [Double] { offset.map { Double($0.trimmingCharacters(in: .whitespaces)) ?? 0 } }
    private var clashes: Int { latest.values.filter { $0.clash != nil }.count }
    private var nothing: Bool { skip.count >= rows.count }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Import \(file.lastPathComponent)").font(Typo.legend(Typo.large, .semibold))
            ScrollView {
                VStack(alignment: .leading, spacing: 3) {
                    ForEach(rows) { r in row(r) }
                }.frame(maxWidth: .infinity, alignment: .leading).padding(4)
            }
            .frame(maxHeight: .infinity).background(t.bg)
            if let refusal { Text(refusal).foregroundStyle(t.red) }
            HStack {
                Text("Offset (m)").foregroundStyle(t.fg2)
                ForEach(0..<3, id: \.self) { i in
                    Text(["X", "Y", "Z"][i]).foregroundStyle(t.fg2)
                    TextField("0", text: $offset[i]).textFieldStyle(.roundedBorder).numberEntry().frame(width: 60)
                }
            }
            if engine.mvrPlan?.stage == true { Text("The file becomes this show's stage").foregroundStyle(t.fg2) }
            if clashes > 0 {
                Text("\(clashes) \(clashes == 1 ? "fixture cannot" : "fixtures cannot") be patched: skip them or change the patch first")
                    .foregroundStyle(t.red)
            } else if nothing {
                Text("Nothing to import").foregroundStyle(t.fg2)
            }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }.disabled(importing)
                Button(importing ? "Importing…" : "Import") {
                    importing = true; refusal = nil
                    engine.importMvr(path: file.path, offset: offsetMetres, skip: skip.sorted())
                }.disabled(importing || clashes > 0 || nothing)
            }.buttonStyle(FlatButton())
        }
        .font(Typo.ui(11))
        .padding(12)
        .frame(width: 860, height: 520)
        .onAppear { rows = engine.mvrPlan?.fixtures ?? [] }
        // UI-106: while importing, the import's notice means done; a warning or an error is the refusal, and the
        // plan is asked again. Other messages are left to the message zone.
        .onChange(of: engine.messageLog.last?.id) { _, _ in
            guard importing, let m = engine.messageLog.last else { return }
            if m.level == "notice" {
                if m.message.hasPrefix("Imported ") { dismiss() }
            } else {
                refusal = m.message; importing = false; ask()
            }
        }
        .onChange(of: offset) { _, _ in refusal = nil; ask() }   // UI-104: every change asks again
    }

    private func row(_ r: MvrPlan.Fixture) -> some View {
        let skipped = skip.contains(r.uuid)
        let f = latest[r.uuid] ?? r
        return HStack(spacing: 8) {
            Toggle("", isOn: Binding(get: { !skipped }, set: { on in
                if on { skip.remove(r.uuid) } else { skip.insert(r.uuid) }
                refusal = nil; ask()
            })).toggleStyle(.checkbox).labelsHidden().frame(width: 24)
            Text(skipped ? "—" : "\(f.number)").frame(width: 40, alignment: .leading)
            Text(r.name).lineLimit(1).frame(width: 120, alignment: .leading)
            HStack(spacing: 4) {
                Text(r.profile.map { $0.replacingOccurrences(of: "/", with: " ") } ?? "—").lineLimit(1)
                if let p = r.profile, engine.mvrPlan?.profiles.contains(p) == true { Text("new").foregroundStyle(t.cyan) }
            }.frame(width: 200, alignment: .leading)
            Text(r.mode).lineLimit(1).frame(width: 70, alignment: .leading)
            Text(r.universe.flatMap { u in r.address.map { "\(u).\($0)" } } ?? "—").frame(width: 60, alignment: .leading)
            Text(skipped ? "—" : place(f.place)).frame(width: 120, alignment: .leading)
            Text(skipped ? "—" : (f.clash ?? "")).foregroundStyle(skipped ? t.fg2 : t.red).lineLimit(1).truncationMode(.middle)
                .help(skipped ? "" : (f.clash ?? ""))
        }
        .foregroundStyle(skipped ? t.fg2 : t.fg)
        .opacity(skipped ? 0.5 : 1)
    }

    private func place(_ p: MvrPlan.Place?) -> String {
        p.map { String(format: "%.2f, %.2f, %.2f", $0.x, $0.y, $0.z) } ?? "unplaced"
    }

    private func ask() {
        engine.readMvr(path: file.path, offset: offsetMetres, skip: skip.sorted())
    }
}
