import AppKit
import SwiftUI

// Playbacks in the app (PBK-37..41): what a tap on a handle's legend does by the armed function
// button, the legend editors (handle and page) and the Active playbacks window. Rendering and
// command sending only: the engine records, copies, releases and latches; this file decides which
// command a tap sends.

// MARK: - Taps on handles (PBK-38)

@MainActor
enum HandleTaps {
    /// PBK-07: the slot shows a playback that Record, Copy and Move address. A `TransparentLock`
    /// playback from another page is only shown there; a record onto it makes a new playback.
    // ponytail: display copy of the engine's handle rule; the engine decides what a record or copy addresses.
    static func isUsed(_ info: PlaybackInfo?, page: Int) -> Bool {
        guard let info else { return false }
        return !(info.stored.options.paging == "TransparentLock" && info.stored.page != page)
    }

    /// UI-18, FXB-10: the lowest slot (1...fadersPerPage) of `page` that no playback fills (PBK-07):
    /// one stored there, or a `Locked` one of another page with that slot. nil: the page is full.
    // ponytail: display copy of the engine's handle rule, like `isUsed`; the engine still decides on record.
    static func lowestEmptySlot(page: Int, engine: EngineClient) -> Int? {
        (1...max(engine.fadersPerPage, 1)).first { slot in
            !engine.playbacks.contains {
                $0.stored.slot == slot && ($0.stored.page == page || $0.stored.options.paging == "Locked")
            }
        }
    }

    /// A tap on the legend area of the strip for `slot` (1-based) on the current page.
    /// `page` is the shown page unless a surface taps another one (UI-84).
    static func tap(slot: Int, info: PlaybackInfo?, engine: EngineClient, ui: UIState, line: TokenLine, page: Int? = nil) {
        guard ui.armedAllows(.handle, engine) else { return }   // UI-42
        let page = page ?? engine.page.playbackPage
        let used = isUsed(info, page: page)
        if let info { ui.lastHandle = info.id }

        // CUE-69: while picked cues wait for Copy or Move, a list's or chase's handle is the target.
        if ui.cueBlockPicking, let function = ui.function {
            guard let info, used, info.hasCues, !info.isMemory else { return engine.say("\(function.rawValue): tap a cue list or chase handle, or type the first number.") }
            ui.cueBlockTarget = info.id
            let n = ui.cuePicks.count
            engine.say("\(function.rawValue) \(n) cue\(n == 1 ? "" : "s") to \(info.homeHandle): type the first number, then Enter or End.")
            return
        }

        if ui.recordArmed {
            if let building = ui.building {
                return build(building, page: page, slot: slot, info: info, used: used, engine: engine, ui: ui, line: line)
            }
            // CUE-45: BPM Master / Rate Master armed: an empty handle gets the master (IPC-26).
            if let kind = ui.recordMaster {
                guard !(info != nil && used) else { return engine.say("Pick an empty handle for the master.") }
                // GRM-15: a Group master needs its group first (picked in the Groups window).
                if kind == "Group", ui.recordMasterGroup == nil { return engine.say("Tap a group first.") }
                engine.recordMaster(page: page, slot: slot, kind: kind, group: ui.recordMasterGroup)
                ui.recordArmed = false
                return
            }
            // CUE-45: Record, a cue number, then a handle records to that cue (CUE-04) and empties the line.
            let cue = line.onlyNumber
            // CUE-45: the number is a cue this handle already holds: the engine would refuse, so ask as a cue tap does.
            if let info, used, let held = info.cue(cue) {
                line.clear()
                return CueTaps.tap(info, held, engine: engine, ui: ui)
            }
            guard let info, used, cue == nil else {
                engine.recordPlayback(page: page, slot: slot, mask: ui.orderedRecordMask, recordBy: ui.recordBy,
                                      cue: cue, updateMode: ui.updateMode)
                if cue != nil { line.clear() }
                ui.recordArmed = false
                return
            }
            // A used handle needs Replace, Merge, Append or Insert (PBK-13, CUE-45): the softkeys ask.
            ui.usedCell = nil
            ui.maskMenu = false
            ui.usedHandle = UsedHandle(page: page, slot: slot, playback: info.id)
            engine.say("Handle \(page).\(slot) is used: Replace, Merge, Append or Insert on the softkeys.")
            return
        }
        guard let function = ui.function else {
            // The Options screen follows the handle tapped.
            if ui.screen == .options, let info, used { ui.optionsFor = info.id; ui.optionsCue = nil }
            // UI-53: a memory has no Go: its cue shows in the Cue list window, nothing goes to the engine.
            else if let info, used, info.isMemory {
                if ui.screen == nil, Workspace.all[safe: ui.workspace]?.windows.contains(.cues) == true {
                    ui.cueView = nil; ui.cueValue = nil; ui.cueRemoveConfirm = false; ui.timeCells = nil
                    ui.cueMenu = nil; ui.cueDelete = false
                    ui.cueMemory = info.id
                } else {
                    engine.say("\(info.homeHandle) holds one cue: the Playbacks workspace shows it.")
                }
            }
            // CUE-44: a plain tap on a list's or chase's legend connects it (CUE-26).
            else if let info, used, info.hasCues { ui.endCueMemory(); engine.cuelist("connect", id: info.id) }
            return
        }
        let name = function.rawValue
        switch function {
        case .copy, .move, .delete:   // UI-64
            switch ui.pickTap(.handle, item: used ? info?.id : nil, order: engine.slots.compactMap { isUsed($0.info, page: page) ? $0.info?.id : nil }) {
            case .picked: engine.sayPicks(ui)
            case .target:
                ui.sendPicks(engine) {
                    function == .copy ? engine.copyPlaybacks(ui.picks, page: page, slot: slot, layout: ui.layoutWire)
                                      : engine.movePlaybacks(ui.picks, page: page, slot: slot, layout: ui.layoutWire, swap: ui.swapIfRequired)
                }
            case .empty: engine.say(function == .delete ? "\(name): that handle is empty." : "Tap a recorded playback as the source.")
            }
        default:
            if function == .unfold {   // UI-98, CUE-70: only a list or chase unfolds
                let at = "\(page).\(slot)"
                guard let info, used else { return engine.say("Unfold needs a cue list or chase: \(at) is empty.") }
                if info.stored.isMaster { return engine.say("Unfold needs a cue list or chase: \(at) is a master.") }
                guard info.hasCues, !info.isMemory else { return engine.say("Unfold needs a cue list or chase: \(at) holds one cue.") }
                engine.setUnfold(info.id)
                ui.cancelModes()
                return
            }
            guard let info, used else { return engine.say("\(name): that handle is empty.") }
            switch function {
            case .update:
                engine.recordPlayback(page: page, slot: slot, mode: "Update")
                ui.cancelModes()
            case .release:
                engine.releasePlayback(info.id)
                ui.cancelModes()
            case .options:
                ui.openOptions(info.id)
            case .legend:
                ui.playbackLegendEditing = PlaybackRef(id: info.id)
            case .include:
                engine.includePlayback(info.id, mask: ui.orderedRecordMask)   // PBK-48
                // PBK-48: the engine refuses a list that is off; stay armed with its rows on show.
                if info.hasCues, info.live.cue?.current == nil {
                    ui.endCueMemory(); engine.cuelist("connect", id: info.id)
                } else {
                    ui.cancelModes()
                }
            case .copy, .move, .delete, .latch, .unfold, .edit:
                break
            }
        }
    }

    /// UI-98: a tap on an unfolded strip's legend. Only an armed Record or function does anything: a cue is what the cue row's
    /// tap does (CUE-45), the append slot records at once, anything else (the empty strips too) holds no cue.
    static func unfoldedTap(_ u: UnfoldedSlot?, engine: EngineClient, ui: UIState) {
        guard ui.recordArmed || ui.function != nil else { return }
        let list = u.flatMap { engine.playback($0.list) }
        if let list, let n = u?.cue, let cue = list.cue(n) { return CueTaps.tap(list, cue, engine: engine, ui: ui) }
        if let list, u != nil, u?.cue == nil, ui.recordArmed, ui.building == nil {
            engine.recordPlayback(page: list.stored.page, slot: list.stored.slot, mask: ui.orderedRecordMask, recordBy: ui.recordBy,
                                  mode: "Append", updateMode: ui.updateMode)
            ui.recordArmed = false
            return
        }
        engine.say("\(ui.recordArmed ? "Record" : ui.function?.rawValue ?? ""): that strip holds no cue.")
    }

    /// CUE-62: a handle tap (or the Append softkey) while building. The first tap on an empty handle stores
    /// the first cue as `kind`; the same handle again appends, or records to the number on the line (CUE-45).
    /// Record stays armed. The engine's refusals (PBK-09, master handle) arrive as warnings after the hint.
    static func build(_ b: Building, page: Int, slot: Int, info: PlaybackInfo?, used: Bool, engine: EngineClient, ui: UIState, line: TokenLine) {
        let hint = "Building \(page).\(slot): tap it or Append for the next cue, Exit ends."
        if let bp = b.page, let bs = b.slot, bp != page || bs != slot {
            return engine.say("Building \(bp).\(bs): tap it or Append for the next cue, Exit ends.")
        }
        let cue = line.onlyNumber
        var chosen = b
        if let info, used {
            if b.slot == nil, b.kind == "Chase", !info.isChase, !info.stored.isMaster {
                return engine.say("Create Chase: \(page).\(slot) is not a chase. Tap an empty handle or a chase.")
            }
            engine.recordPlayback(page: page, slot: slot, mask: ui.orderedRecordMask, recordBy: ui.recordBy,
                                  mode: cue == nil ? "Append" : nil, cue: cue, updateMode: ui.updateMode)
            if !info.stored.isMaster { chosen.page = page; chosen.slot = slot }
        } else {
            engine.recordPlayback(page: page, slot: slot, mask: ui.orderedRecordMask, recordBy: ui.recordBy,
                                  cue: cue, updateMode: ui.updateMode, kind: b.kind)
            chosen.page = page; chosen.slot = slot
        }
        if cue != nil { line.clear() }
        ui.building = chosen
        if chosen.slot != nil { engine.say(hint) }
    }

    /// UI-18: a right-click on a strip's legend opens Playback Options.
    static func rightClick(info: PlaybackInfo?, engine: EngineClient, ui: UIState) {
        guard let info else { return }
        ui.lastHandle = info.id
        ui.openOptions(info.id)
    }

    /// CUE-44, 55: a press of the handle button `which` (upper / lower) that does `function`. UI-43: with
    /// Record or a function armed, a Swop, or a Flash unless Latch is armed, is a tap on the legend and
    /// sends nothing. A Flash with Latch armed, or on a latched playback, is `playback.latch` (on, or off
    /// again, PBK-28); true = one-shot, nothing to send on release. Everything else is `playback.button`.
    static func buttonPress(_ id: Int, which: String, function: String, slot: Int, info: PlaybackInfo?, engine: EngineClient, ui: UIState, line: TokenLine) -> Bool {
        if (ui.recordArmed || ui.function != nil), function == "Swop" || (function == "Flash" && ui.function != .latch) {
            tap(slot: slot, info: info, engine: engine, ui: ui, line: line)
            return true
        }
        if function == "Flash", ui.function == .latch || info?.live.latched == true {
            engine.latchPlayback(id)
            if ui.function == .latch { ui.cancelModes() }
            return true
        }
        engine.pressButton(id, which, on: true)
        return false
    }
}

// MARK: - Legend editors (PAL-29, PBK-38, PRG-94)

/// sRGB 0...1 of a SwiftUI colour, for the halo picker.
private func srgb(_ color: Color) -> AutoIcon.RGB {
    let c = NSColor(color).usingColorSpace(.sRGB) ?? .white
    return AutoIcon.RGB(r: Double(c.redComponent), g: Double(c.greenComponent), b: Double(c.blueComponent))
}

/// Legend text, icon and halo of one playback (PBK-31). "Auto" is the automatic icon and halo.
struct PlaybackLegendEditor: View {
    @Environment(\.theme) private var t
    @Environment(\.dismiss) private var dismiss
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    let id: Int
    @State private var legend = ""
    @State private var icon: String?
    @State private var halo: AutoIcon.RGB?
    @State private var pickerColor = Color.white
    @State private var loaded = false

    private var playback: PlaybackInfo? { engine.playback(id) }

    /// A few fixed halo colours; the picker covers the rest.
    private static let swatches: [(name: String, rgb: AutoIcon.RGB)] = [
        ("Red", .init(r: 1, g: 0.25, b: 0.25)), ("Orange", .init(r: 1, g: 0.55, b: 0)),
        ("Yellow", .init(r: 1, g: 0.85, b: 0.2)), ("Green", .init(r: 0.2, g: 0.8, b: 0.3)),
        ("Cyan", .init(r: 0.2, g: 0.8, b: 0.9)), ("Blue", .init(r: 0.25, g: 0.5, b: 1)),
        ("Violet", .init(r: 0.6, g: 0.35, b: 0.9)), ("White", .init(r: 1, g: 1, b: 1)),
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("SET LEGEND · PLAYBACK \(playback?.homeHandle ?? "")").font(Typo.legend(Typo.body, .semibold)).tracking(0.7)

            HStack(spacing: 8) {
                TextField("Legend", text: $legend).textFieldStyle(.roundedBorder).onSubmit(apply)
                    .onChange(of: legend) { _, new in if new.count > 32 { legend = String(new.prefix(32)) } }
                Text(verbatim: "\(legend.count)/32").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            }

            IconPicker(icon: $icon, autoIcon: playback?.stored.autoIcon)

            VStack(alignment: .leading, spacing: 6) {
                Text("HALO").font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3)
                HStack(spacing: 4) {
                    Button { halo = nil } label: {
                        Text("Auto").font(Typo.legend(Typo.small))
                            .frame(width: 44, height: 24)
                            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(halo == nil ? t.blue : t.line, lineWidth: halo == nil ? 2 : 1))
                    }
                    .buttonStyle(.plain)
                    ForEach(Self.swatches, id: \.name) { swatch in
                        Button { halo = swatch.rgb } label: {
                            Rectangle().fill(Color(red: swatch.rgb.r, green: swatch.rgb.g, blue: swatch.rgb.b))
                                .frame(width: 24, height: 24)
                                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(halo == swatch.rgb ? t.blue : t.line, lineWidth: halo == swatch.rgb ? 2 : 1))
                        }
                        .buttonStyle(.plain)
                        .help(swatch.name)
                    }
                    ColorPicker("Pick", selection: $pickerColor, supportsOpacity: false).labelsHidden()
                        .onChange(of: pickerColor) { _, new in halo = srgb(new) }
                }
            }

            HStack {
                Spacer()
                Button("Cancel") { close() }.keyboardShortcut(.cancelAction)
                Button("Set") { apply() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(14)
        .frame(width: 420)
        .background(t.bg)
        .foregroundStyle(t.fg)
        .onAppear {
            guard !loaded, let playback else { return }
            loaded = true
            legend = playback.stored.legend
            icon = playback.stored.icon
            halo = pickedHalo(playback.stored)
            if let halo { pickerColor = Color(red: halo.r, green: halo.g, blue: halo.b) }
        }
    }

    /// The wire carries the effective halo only (PBK-35): one equal to the automatic icon's first
    /// colour counts as Auto, anything else as picked.
    private func pickedHalo(_ stored: PlaybackStored) -> AutoIcon.RGB? {
        guard let halo = stored.halo else { return nil }
        if case .colours(let colours)? = stored.autoIcon, let first = colours.first,
           abs(first.r - halo.r) + abs(first.g - halo.g) + abs(first.b - halo.b) < 1e-4 {
            return nil
        }
        return halo
    }

    private func apply() {
        engine.setPlaybackLegend(id, legend: legend, icon: icon, halo: halo)
        close()
    }

    private func close() {
        ui.cancelModes()
        ui.playbackLegendEditing = nil
        dismiss()
    }
}

/// The legend of one page (PBK-08), 0–32 characters.
struct PageLegendEditor: View {
    @Environment(\.theme) private var t
    @Environment(\.dismiss) private var dismiss
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    let page: Int
    @State private var legend = ""
    @State private var loaded = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(verbatim: "SET LEGEND · PAGE \(page)").font(Typo.legend(Typo.body, .semibold)).tracking(0.7)
            HStack(spacing: 8) {
                TextField("Legend", text: $legend).textFieldStyle(.roundedBorder).onSubmit(apply)
                    .onChange(of: legend) { _, new in if new.count > 32 { legend = String(new.prefix(32)) } }
                Text(verbatim: "\(legend.count)/32").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            }
            HStack {
                Spacer()
                Button("Cancel") { close() }.keyboardShortcut(.cancelAction)
                Button("Set") { apply() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(14)
        .frame(width: 360)
        .background(t.bg)
        .foregroundStyle(t.fg)
        .onAppear {
            guard !loaded else { return }
            loaded = true
            legend = engine.pages.first { $0.number == page }?.legend ?? ""
        }
    }

    private func apply() {
        engine.setPageLegend(page, legend: legend)
        close()
    }

    private func close() {
        ui.cancelModes()
        ui.pageLegendEditing = nil
        dismiss()
    }
}

/// The legend of one group (PRG-94), 0–32 characters.
struct GroupLegendEditor: View {
    @Environment(\.theme) private var t
    @Environment(\.dismiss) private var dismiss
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    let group: Int
    @State private var legend = ""
    @State private var loaded = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(verbatim: "SET LEGEND · GROUP \(group)").font(Typo.legend(Typo.body, .semibold)).tracking(0.7)
            HStack(spacing: 8) {
                TextField("Legend", text: $legend).textFieldStyle(.roundedBorder).onSubmit(apply)
                    .onChange(of: legend) { _, new in if new.count > 32 { legend = String(new.prefix(32)) } }
                Text(verbatim: "\(legend.count)/32").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2)
            }
            HStack {
                Spacer()
                Button("Cancel") { close() }.keyboardShortcut(.cancelAction)
                Button("Set") { apply() }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(14)
        .frame(width: 360)
        .background(t.bg)
        .foregroundStyle(t.fg)
        .onAppear {
            guard !loaded else { return }
            loaded = true
            legend = engine.groups.first { $0.id == group }?.legend ?? ""
        }
    }

    private func apply() {
        engine.setGroupLegend(group, legend: legend)
        close()
    }

    private func close() {
        ui.cancelModes()
        ui.groupLegendEditing = nil
        dismiss()
    }
}

// MARK: - Active playbacks (UI-13, PBK-40)

/// Every playback that is active or releasing, in fire order (PBK-40); a tap on a row releases it.
struct ActivePlaybacksWindow: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @EnvironmentObject private var livePlaybacks: LivePlaybacks   // UI-69: shows live values
    @Environment(UIState.self) private var ui

    private static let widths: [CGFloat?] = [44, nil, 54, 70, 66]

    var body: some View {
        // PBK-40: fire order; releasing ones (no `fired`) after the active ones, in engine order.
        // `sorted` is stable, so equal keys keep the engine's order.
        let running = engine.playbacks.filter(\.isRunning).sorted { ($0.live.fired ?? .max) < ($1.live.fired ?? .max) }
        let holding = engine.holdingMasters   // UI-56
        PanelWindow(title: "Active playbacks", info: "\(running.count) running", accessory: { EmptyView() }) {
            VStack(spacing: 0) {
                HStack(spacing: 0) {
                    ForEach(Array(["Handle", "Playback", "Level", "State", "Groups"].enumerated()), id: \.offset) { index, name in
                        Text(name.uppercased()).font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3)
                            .frame(width: Self.widths[index], alignment: .leading)
                            .frame(maxWidth: Self.widths[index] == nil ? .infinity : nil, alignment: .leading)
                    }
                }
                .padding(.horizontal, 7).padding(.vertical, 2)
                HLine()
                if running.isEmpty && holding.isEmpty {
                    Text("Nothing running. Raise a fader.").font(Typo.ui(11)).foregroundStyle(t.fg2)
                        .frame(maxWidth: .infinity, alignment: .leading).padding(8)
                }
                ScrollView {
                    VStack(spacing: 0) {
                        ForEach(running) { row($0) }
                        ForEach(holding) { holdingRow($0) }
                    }
                }
            }
        }
    }

    /// UI-56: a master that holds its group; a tap goes to its page, it never releases.
    private func holdingRow(_ p: PlaybackInfo) -> some View {
        Button {
            guard ui.armedAllows(.activeRow, engine) else { return }
            engine.setPage(p.stored.page)
        } label: {
            HStack(spacing: 0) {
                Text(p.homeHandle).font(Typo.mono(Typo.body)).frame(width: Self.widths[0], alignment: .leading)
                Text(engine.shownLegend(p)).font(Typo.legend()).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                Group {
                    if p.locked {
                        Text("LOCKED \(percent(p.masterLevel))").font(Typo.mono(Typo.small))
                    } else {
                        LiveLabel(tick: engine.livePlaybacks.tick(p.id), text: { "GRP · \(percent($0.level))" }, color: t.amber, sample: "GRP · 100 %")   // UI-71
                    }
                }
                .frame(width: (Self.widths[2] ?? 0) + (Self.widths[3] ?? 0), alignment: .leading)
                Spacer().frame(width: Self.widths[4])
            }
            .foregroundStyle(t.amber)
            .padding(.horizontal, 7).frame(height: 26)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .overlay(alignment: .bottom) { HLine() }
        .help("Tap to go to its page")
    }

    private func row(_ p: PlaybackInfo) -> some View {
        let releasing = p.live.state == "releasing"
        return Button {
            guard ui.armedAllows(.activeRow, engine) else { return }   // UI-42
            engine.releasePlayback(p.id)
            if ui.function == .release { ui.cancelModes() }
        } label: {
            HStack(spacing: 0) {
                Text(p.homeHandle).font(Typo.mono(Typo.body)).foregroundStyle(t.fg2).frame(width: Self.widths[0], alignment: .leading)
                HStack(spacing: 5) {
                    Text(engine.shownLegend(p)).font(Typo.legend()).foregroundStyle(t.fg).lineLimit(1)
                    if p.live.dips { Text("DIPS").font(Typo.mono(Typo.small)).foregroundStyle(t.amber).fixedSize() }   // FX-110
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                LiveLabel(tick: engine.livePlaybacks.tick(p.id), text: { percent($0.level) }, size: Typo.body, color: t.fg, sample: "100 %")   // UI-71
                    .frame(width: Self.widths[2], alignment: .leading)
                Text(releasing ? "releasing" : "active").font(Typo.mono(Typo.small))
                    .foregroundStyle(releasing ? t.amber : t.green).frame(width: Self.widths[3], alignment: .leading)
                Text(attributeGroupOrder.filter(p.stored.groups.contains).joined()).font(Typo.mono(Typo.small))
                    .foregroundStyle(t.fg2).frame(width: Self.widths[4], alignment: .leading)
            }
            .padding(.horizontal, 7).frame(height: 26)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .overlay(alignment: .bottom) { HLine() }
        .help("Tap to release")
    }
}
