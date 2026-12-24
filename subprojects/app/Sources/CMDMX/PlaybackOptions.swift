import SwiftUI

// Playback Options screen (UI-10, PBK-39, CUE-46): the options and times of one playback. Every
// control shows the engine's value and sends its change at once (`playback.options`, `cue.times`,
// `cue.order`, `settings.playback`); nothing is computed here, and a refused value simply stays as
// it was (the warning shows below). The tabs follow the kind: a master has Handle and Master only.

enum PlaybackOptionsTab: String, CaseIterable {
    case fader = "Fader", times = "Times", release = "Release", playback = "Playback", handle = "Handle"
    case cueList = "Cue list", chase = "Chase", master = "Master", settings = "Settings"

    /// The tab's label; the Settings tab says it is show-wide (CUE-46).
    var title: String { self == .settings ? "Settings · show-wide" : rawValue }

    static func tabs(for playback: PlaybackInfo) -> [PlaybackOptionsTab] {
        if playback.stored.isMaster { return [.handle, .master, .settings] }
        let memory = !playback.isChase && !playback.isCueList // CUE-15, 31: no fader modes on lists
        return (memory ? [.fader] : []) + [.times, .release, .playback, .handle, .cueList] + (playback.isChase ? [.chase] : []) + [.settings]
    }
}

struct PlaybackOptionsView: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @EnvironmentObject private var livePlaybacks: LivePlaybacks   // UI-69: shows live values
    @Environment(UIState.self) private var ui

    var body: some View {
        let playback = ui.optionsFor.flatMap { engine.playback($0) }
        PanelWindow(
            title: "Playback options",
            info: playback.map { "\($0.homeHandle) · \($0.stored.legend.isEmpty ? "no legend" : $0.stored.legend)" } ?? "—",
            framed: true,
            accessory: { EmptyView() }
        ) {
            if let playback {
                let tabs = PlaybackOptionsTab.tabs(for: playback)
                let shown = tabs.contains(ui.optionsTab) ? ui.optionsTab : tabs[0]
                VStack(alignment: .leading, spacing: 0) {
                    HStack(spacing: 2) {
                        ForEach(tabs, id: \.self) { tab in
                            Button(tab.title) { ui.optionsTab = tab }
                                .buttonStyle(FlatButton(fill: shown == tab ? .blue : nil))
                        }
                        Spacer(minLength: 0)
                        // Full size and blue, at the end of the tabs (VS3-05 run: the title-row Exit was hard to find).
                        Button("Exit") { ui.screen = nil }.buttonStyle(FlatButton(fill: .blue))
                    }
                    .padding(8)
                    HLine()
                    ScrollView {
                        VStack(alignment: .leading, spacing: 14) {
                            switch shown {
                            case .fader: FaderTab(playback: playback)
                            case .times: TimesTab(playback: playback)
                            case .release: ReleaseTab(playback: playback)
                            case .playback: PlaybackTab(playback: playback)
                            case .handle: HandleTab(playback: playback)
                            case .cueList: CueListTab(playback: playback)
                            case .chase: ChaseTab(playback: playback)
                            case .master: MasterTab(playback: playback)
                            case .settings: SettingsTab()
                            }
                        }
                        .frame(maxWidth: 560, alignment: .leading)
                        .padding(14)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    // Outside the ScrollView so a refused value's warning is never below the fold.
                    if let message = engine.lastMessage {
                        Text(message).font(Typo.ui(11)).foregroundStyle(t.amber)
                            .padding(.horizontal, 14).padding(.vertical, 6)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
                .id(playback.id)
                // The "Options: tap a playback handle" prompt is done once the screen is open (VS3-05 run).
                .onAppear { engine.clearMessage() }
            } else {
                Text("This playback no longer exists.").font(Typo.ui(11)).foregroundStyle(t.fg2).padding(14)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }
        .padding(8)
        .background(t.bg)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }
}

// MARK: - Controls

/// A label over its control, with an optional note under it.
private struct OptionRow<Content: View>: View {
    @Environment(\.theme) private var t
    let label: String
    var note = ""
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label.uppercased()).font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3)
            content
            if !note.isEmpty { Text(note).font(Typo.ui(11)).foregroundStyle(t.fg2) }
        }
    }
}

/// A row of exclusive choices; the selected one is the engine's value.
private struct Choice<Value: Hashable>: View {
    let options: [(label: String, value: Value)]
    let selected: Value
    let pick: (Value) -> Void

    var body: some View {
        HStack(spacing: 2) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                Button(option.label) { pick(option.value) }
                    .buttonStyle(FlatButton(fill: option.value == selected ? .blue : nil))
            }
        }
    }
}

/// A number the operator types; it is sent on Return or when the field loses focus. The field shows
/// what was sent, and half a second later what the engine holds (UI-52): the same number when
/// accepted, the old one when refused, focused or not unless the operator typed on.
private struct NumberField: View {
    @Environment(\.theme) private var t
    let value: Double
    let unit: String
    var width: CGFloat = 90
    /// CUE-56, 57: an out time; As In shows an empty field saying "as in", and emptying the field sends `clear`.
    var asIn = false
    var clear: (() -> Void)? = nil
    let commit: (Double) -> Void
    @Environment(UIState.self) private var ui
    @State private var text = ""
    @State private var held = ""     // what the engine holds now, for the look back below
    @State private var sent = 0
    @FocusState private var focused: Bool
    private var shown: String { asIn ? "" : plain(value) }

    var body: some View {
        HStack(spacing: 6) {
            TextField(clear == nil ? "" : "as in", text: $text).textFieldStyle(.roundedBorder).numberEntry().frame(width: width)
                .font(Typo.mono()).focused($focused).onSubmit(send)
                .onChange(of: focused) { _, now in if !now { if ui.fieldEscaped { text = shown } else { send() } } }   // UI-44
            Text(unit).font(Typo.ui(11)).foregroundStyle(t.fg2)
        }
        .onAppear { text = shown; held = shown }
        // UI-92: a field still showing the engine's value follows it while focused too (Change it now after a refusal).
        .onChange(of: shown) { old, new in held = new; if !focused || text == old { text = new } }
        .task(id: sent) {   // UI-52
            guard sent > 0 else { return }
            let typed = text
            try? await Task.sleep(nanoseconds: 500_000_000)
            if !Task.isCancelled, text == typed { text = held }
        }
    }

    /// Shows what was sent (VS3-05 run: showing the old value until the engine answered looked
    /// like the field had jumped back); UI-52 then shows what the engine holds.
    private func send() {
        let typed = text.trimmingCharacters(in: .whitespaces)
        if typed.isEmpty, let clear {
            if !asIn { clear(); sent += 1 }
        } else if let n = Double(typed.replacingOccurrences(of: ",", with: ".")), n != value || asIn {
            commit(n)
            text = plain(n)
            sent += 1
        } else {
            text = shown
        }
    }
}

// MARK: - Tabs

private struct FaderTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    private var options: PlaybackStored.Options { playback.stored.options }

    var body: some View {
        OptionRow(label: "Fader mode", note: [
            0: "Mode 0: the intensity follows the fader; position, colour and beam move over the fade in time when the fader goes up.",
            1: "Mode 1: as mode 0, and pulling the fader down fades the intensity out over the fade out time.",
            2: "Mode 2: times are ignored; the fader crossfades every value from what was there to the cue.",
        ][options.faderMode] ?? "") {
            Choice(options: [("0", 0), ("1", 1), ("2", 2)], selected: options.faderMode) {
                engine.setPlaybackOptions(playback.id, ["fader_mode": $0])
            }
        }
        OptionRow(label: "Kill point", note: "When the playback leaves the merge after the fader reaches 0.") {
            Choice(options: [("Fade out complete", "FadeOutComplete"), ("Fader at 0", "FaderAtZero")], selected: options.killPoint) {
                engine.setPlaybackOptions(playback.id, ["kill_point": $0])
            }
        }
    }
}

/// The times, link and track of one cue, its group times and its fixture order (CUE-07, 14, 20, 51,
/// 46, UI-34, PRG-81). The cue is picked here; it starts on the one Edit Times was opened for,
/// else the current, else the first.
private struct TimesTab: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    let playback: PlaybackInfo
    @State private var picked: Double?

    private var cue: StoredCue? {
        let cues = playback.stored.cues
        return [picked, ui.optionsCue, playback.live.cue?.current].compactMap { $0 }.lazy.compactMap { playback.cue($0) }.first ?? cues.first
    }

    var body: some View {
        if let cue {
            picker(cue)
            Text("Times of \(cueName(cue.number)): 0 to 600 s, overlap 0 to 100 %.").font(Typo.ui(11)).foregroundStyle(.secondary)
            times(cue)
            linkAndTrack(cue)
            groupTimes(cue)
            FixtureOrder(playback: playback, cue: cue.number).id(cue.number)   // a new cue starts a fresh draft
        } else {
            Text("This playback holds no cues.").font(Typo.ui(11)).foregroundStyle(t.fg2)
        }
    }

    private func picker(_ cue: StoredCue) -> some View {
        OptionRow(label: "Cue") {
            Picker("Cue", selection: Binding(get: { cue.number }, set: { picked = $0 })) {
                ForEach(playback.stored.cues) { c in
                    Text(c.legend.isEmpty ? cueName(c.number) : "\(cueName(c.number)) \(c.legend)").tag(c.number)
                }
            }
            .labelsHidden().pickerStyle(.menu).frame(width: 220)
        }
    }

    @ViewBuilder private func times(_ cue: StoredCue) -> some View {
        let id = playback.id
        OptionRow(label: "Delay") { NumberField(value: cue.delay, unit: "s") { engine.setCueTimes(id, cue: cue.number, ["delay": $0]) } }
        if playback.stored.cues.count >= 2 && !playback.isChase {   // CUE-56: a memory has no delay out, a chase ignores it
            OptionRow(label: "Delay out") {
                NumberField(value: cue.delayOut, unit: "s", asIn: cue.delayOutAsIn,
                            clear: { engine.setCueTimes(id, cue: cue.number, ["delay_out": NSNull()]) }) { engine.setCueTimes(id, cue: cue.number, ["delay_out": $0]) }
            }
        }
        OptionRow(label: "Fade in") { NumberField(value: cue.fadeIn, unit: "s") { engine.setCueTimes(id, cue: cue.number, ["fade_in": $0]) } }
        OptionRow(label: "Fade out") {
            NumberField(value: cue.fadeOut, unit: "s", asIn: cue.fadeOutAsIn,
                        clear: { engine.setCueTimes(id, cue: cue.number, ["fade_out": NSNull()]) }) { engine.setCueTimes(id, cue: cue.number, ["fade_out": $0]) }
        }
        OptionRow(label: "Overlap") { NumberField(value: cue.overlap, unit: "%") { engine.setCueTimes(id, cue: cue.number, ["overlap": $0]) } }
    }

    @ViewBuilder private func linkAndTrack(_ cue: StoredCue) -> some View {
        let id = playback.id
        let link = cue.link
        OptionRow(label: "Link", note: "Wait: starts on Go. After: N s after the cue before has finished. With: N s after it started.") {
            Choice(options: [("Wait", "Wait"), ("After", "After"), ("With", "With")], selected: link.type) { type in
                let wire: [String: Any] = type == "Wait" ? ["type": type] : ["type": type, "offset": link.offset]
                engine.setCueTimes(id, cue: cue.number, ["link": wire])
            }
            if link.type != "Wait" {
                NumberField(value: link.offset, unit: "s") {
                    engine.setCueTimes(id, cue: cue.number, ["link": ["type": link.type, "offset": $0] as [String: Any]])
                }
            }
        }
        if !playback.isChase {
            OptionRow(label: "Track", note: "What the cue does with the values before it (tracking lists).") {
                Choice(options: [("Track", "Track"), ("Block", "Block"), ("Cue only", "CueOnly"), ("Solo", "Solo")], selected: cue.track) {
                    engine.setCueTrack(id, cue: cue.number, track: $0)
                }
            }
            if playback.stored.cues.count >= 2 {
                OptionRow(label: "No move in dark", note: "On: nothing moves in the dark while this cue is current.") {
                    Choice(options: [("On", "Never"), ("Off", "List")], selected: cue.mid) {
                        engine.setCueTimes(id, cue: cue.number, ["mid": $0])
                    }
                }
            }
        }
    }

    private func groupTimes(_ cue: StoredCue) -> some View {
        OptionRow(label: "Group times", note: "Delay and fade per attribute group; — uses the cue's own times.") {
            HStack(alignment: .top, spacing: 6) {
                if !cue.groupTimes.isEmpty {
                    VStack(alignment: .trailing, spacing: 3) {
                        Text("").frame(height: 14)
                        Text("delay").frame(height: 24)
                        Text("fade").frame(height: 24)
                    }
                    .font(Typo.ui(11)).foregroundStyle(t.fg2)
                }
                ForEach(Array(attributeGroupOrder.prefix(7)), id: \.self) { group in groupColumn(cue, group) }
            }
        }
    }

    private func groupColumn(_ cue: StoredCue, _ group: String) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(group).font(Typo.mono(Typo.small, .semibold)).foregroundStyle(Theme.groupHue(group)).frame(height: 14)
            if let time = cue.groupTimes[group] {
                NumberField(value: time.delay, unit: "", width: 54) { send(cue, group, GroupTime(delay: $0, fade: time.fade)) }.frame(height: 24)
                HStack(spacing: 2) {
                    NumberField(value: time.fade, unit: "", width: 54) { send(cue, group, GroupTime(delay: time.delay, fade: $0)) }
                    Button("×") { send(cue, group, nil) }.buttonStyle(FlatButton(compact: true)).fixedSize().help("Back to the cue's own times")
                }
                .frame(height: 24)
            } else {
                Button("—") { send(cue, group, GroupTime(delay: cue.delay, fade: cue.fadeIn)) }
                    .buttonStyle(FlatButton()).help("Give \(group) its own times")
                if !cue.groupTimes.isEmpty { Spacer().frame(height: 24) }
            }
        }
    }

    /// `group_times` replaces the cue's whole map; a nil time takes the group out of it.
    private func send(_ cue: StoredCue, _ group: String, _ time: GroupTime?) {
        var map = cue.groupTimes.mapValues { ["delay": $0.delay, "fade": $0.fade] }
        map[group] = time.map { ["delay": $0.delay, "fade": $0.fade] }
        engine.setCueTimes(playback.id, cue: cue.number, ["group_times": map])
    }
}

/// UI-34, PRG-81: the order a timed Go with overlap runs the fixtures in. The cue's hard items are
/// drawn as Fixtures window cells; Edit lets the operator tap them into steps, Done sends `cue.order`.
/// UI-34a: Edit starts from the cue's current steps and Done sends the whole draft, only after a tap.
/// UI-34b: a "Saved" note shows for ~2 s after Done; the new order comes back through the cue view.
/// UI-34c: Auto increment reads On/Off and every Edit starts with it On.
private struct FixtureOrder: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    let cue: Double
    @State private var editing = false
    @State private var draft: [Item: Int] = [:]
    @State private var next = 0
    @State private var autoIncrement = true
    @State private var tapped = false
    @State private var saved = false

    var body: some View {
        let reply = engine.cueView.flatMap { $0.playback == playback.id && $0.cue == cue ? $0 : nil }
        // Only hard items can be ordered; tracked rows of the view belong to an earlier cue.
        let rows = cellsAfterFixtures(reply?.fixtures.filter { $0.values.values.contains { $0.from == cue } } ?? [], engine.fixtures) { $0.item }
        OptionRow(label: "Fixture order", note: "The order a timed Go with overlap runs the fixtures in (step 1 first). Without an order: by fixture number.") {
            if reply == nil {
                Text("Asking the engine for this cue…").font(Typo.ui(11)).foregroundStyle(t.fg2)
            } else if rows.isEmpty {
                Text("This cue holds no fixtures.").font(Typo.ui(11)).foregroundStyle(t.fg2)
            } else {
                grid(rows.map(\.item), steps: editing ? draft : reply?.order ?? [:])
                controls(reply?.order ?? [:])
            }
        }
        .task(id: "\(playback.id)-\(cue)-\(engine.storedRevision)") { engine.viewCue(playback.id, cue: cue) }
    }

    private func grid(_ items: [Item], steps: [Item: Int]) -> some View {
        let fixtures = Dictionary(engine.fixtures.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        return LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 6), spacing: 2) {
            ForEach(items, id: \.self) { item in
                let fixture = fixtures[item.fixture]
                Cell(number: item.cell == nil ? fixture?.number : nil,
                     legend: item.cell.map { "\(fixture?.number ?? item.fixture).\($0)" } ?? fixture.map(FixturesWindow.legend) ?? "",
                     order: steps[item].map { $0 + 1 },
                     selected: steps[item] != nil,
                     action: editing ? { tap(item) } : nil)
            }
        }
    }

    @ViewBuilder private func controls(_ current: [Item: Int]) -> some View {
        if editing {
            HStack(spacing: 6) {
                Button("Auto increment: \(autoIncrement ? "On" : "Off")") { autoIncrement.toggle() }.buttonStyle(FlatButton(fill: autoIncrement ? .blue : nil))
                Button("Next step") { next += 1 }.buttonStyle(FlatButton())
                Text("Next tap: step \(next + 1)").font(Typo.ui(11)).foregroundStyle(t.fg2)
                Spacer(minLength: 0)
                Button("Done") {
                    if tapped {
                        engine.setCueOrder(playback.id, cue: cue, order: draft)
                        saved = true
                    }
                    stop()
                }.buttonStyle(FlatButton(fill: .blue))
                Button("Cancel") { stop() }.buttonStyle(FlatButton())
            }
            Text("Tap a fixture to give it the next step; untapped fixtures keep their step.").font(Typo.ui(11)).foregroundStyle(t.fg2)
        } else {
            HStack(spacing: 6) {
                Button("Edit") {
                    draft = current
                    next = 0
                    tapped = false
                    autoIncrement = true
                    saved = false
                    editing = true
                }.buttonStyle(FlatButton())
                if saved { Text("Saved").font(Typo.ui(11)).foregroundStyle(t.fg2) }
            }
            .task(id: saved) {
                guard saved else { return }
                try? await Task.sleep(nanoseconds: 2_000_000_000)
                saved = false
            }
        }
    }

    private func tap(_ item: Item) {
        draft[item] = next
        tapped = true
        if autoIncrement { next += 1 }
    }

    private func stop() {
        editing = false
        draft = [:]
        next = 0
    }
}

private struct ReleaseTab: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    private var options: PlaybackStored.Options { playback.stored.options }
    private var global: PlaybackSettings? { engine.playbackSettings }

    var body: some View {
        let local = options.releaseMask != nil
        OptionRow(label: "Release mask", note: local ? "" : "Global: \(maskText(global?.releaseMask ?? [])) (Settings).") {
            Choice(options: [("Global", false), ("Local", true)], selected: local) { toLocal in
                // Local starts from the global mask; Global gives the playback's own mask up.
                engine.setPlaybackOptions(playback.id, ["release_mask": toLocal ? (global?.releaseMask ?? []) as Any : NSNull()])
            }
            if let mask = options.releaseMask {
                HStack(spacing: 2) {
                    ForEach(attributeGroupOrder, id: \.self) { group in
                        let on = mask.contains(group)
                        Button(group) {
                            let next = attributeGroupOrder.filter { $0 == group ? !on : mask.contains($0) }
                            engine.setPlaybackOptions(playback.id, ["release_mask": next])
                        }
                        .buttonStyle(FlatButton(fill: on ? .blue : nil))
                    }
                }
            }
        }
        OptionRow(label: "Release time",
                  note: options.releaseTime == nil ? "Global: \(plain(global?.releaseTime ?? 0)) s (Settings)." : "") {
            Choice(options: [("Global", false), ("Own", true)], selected: options.releaseTime != nil) { own in
                engine.setPlaybackOptions(playback.id, ["release_time": own ? (global?.releaseTime ?? 0) as Any : NSNull()])
            }
            if let time = options.releaseTime {
                NumberField(value: time, unit: "s") { engine.setPlaybackOptions(playback.id, ["release_time": $0]) }
            }
        }
    }

    private func maskText(_ mask: [String]) -> String { mask.isEmpty ? "nothing releases" : attributeGroupOrder.filter(mask.contains).joined() }
}

private struct PlaybackTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    private var options: PlaybackStored.Options { playback.stored.options }

    var body: some View {
        OptionRow(label: "Priority", note: "Merges as Titan's priority levels; a change applies from the next tick.") {
            Choice(options: [("Low", "Low"), ("Normal", "Normal"), ("High", "High"), ("Programmer", "Programmer"), ("Very high", "VeryHigh")],
                   selected: options.priority) { engine.setPlaybackOptions(playback.id, ["priority": $0]) }
        }
        OptionRow(label: "Playback group", note: "Raising one playback of a group takes the others of that group out.") {
            Picker("Group", selection: Binding(get: { options.group ?? 0 },
                                               set: { engine.setPlaybackOptions(playback.id, ["group": $0 == 0 ? NSNull() : $0 as Any]) })) {
                Text("None").tag(0)
                ForEach(1...99, id: \.self) { Text("\($0)").tag($0) }
            }
            .labelsHidden().pickerStyle(.menu).frame(width: 110)
        }
    }
}

private struct HandleTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo

    var body: some View {
        OptionRow(label: "Handle paging", note: [
            "Unlocked": "Shown on its home page only.",
            "TransparentLock": "Shown at its slot on every page whose own slot is empty.",
            "Locked": "Shown at its slot on every page.",
        ][playback.stored.options.paging] ?? "") {
            Choice(options: [("Unlocked", "Unlocked"), ("Transparent lock", "TransparentLock"), ("Locked", "Locked")],
                   selected: playback.stored.options.paging) { engine.setPlaybackOptions(playback.id, ["paging": $0]) }
        }
        if !playback.stored.isMaster {
            OptionRow(label: "Shape size", note: [
                "Fader": "The fader scales the size of the shapes.",
                "Fixed": "The shapes keep the size they were recorded with.",
                "HtpFader": "The fader scales shapes on intensity; the others keep their size.",
            ][playback.stored.options.shapeSize] ?? "") {
                Choice(options: [("Fader", "Fader"), ("Fixed", "Fixed"), ("Dimmer shapes on fader", "HtpFader")],
                       selected: playback.stored.options.shapeSize) { engine.setPlaybackOptions(playback.id, ["shape_size": $0]) }
            }
            ShapeSourceRows(playback: playback)
            OptionRow(label: "Mask shapes", note: "Holds the shapes of earlier playbacks still on its fixtures, in these groups.") {
                HStack(spacing: 2) {
                    ForEach(Array(attributeGroupOrder.prefix(7)), id: \.self) { group in
                        let mask = playback.stored.options.maskShapes
                        let on = mask.contains(group)
                        Button(group) {
                            let next = attributeGroupOrder.prefix(7).filter { $0 == group ? !on : mask.contains($0) }
                            engine.setPlaybackOptions(playback.id, ["mask_shapes": next])
                        }
                        .buttonStyle(FlatButton(fill: on ? .blue : nil))
                    }
                }
            }
            OptionRow(label: "Shape behaviour", note: [   // FX-66
                "Overlay": "The shapes keep running whatever later sets their attributes.",
                "Ltp": "A later change of the same or higher priority stops the shapes on that attribute until the next cue.",
            ][playback.stored.options.shapeBehaviour] ?? "") {
                Choice(options: [("Overlay", "Overlay"), ("LTP", "Ltp")], selected: playback.stored.options.shapeBehaviour) {
                    engine.setPlaybackOptions(playback.id, ["shape_behaviour": $0])
                }
            }
        }
        Text("Home handle \(playback.homeHandle).").font(Typo.ui(11)).foregroundStyle(.secondary)
    }
}

// MARK: - Cue list, chase, master and show-wide settings (CUE-46)

private func yesNo(_ on: Bool) -> [(label: String, value: Bool)] { [("On", true), ("Off", false)] }

/// The kind of the playback, and the options of a cue list (CUE-38); Renumber All (CUE-08).
private struct CueListTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    private var list: ListOptions { playback.stored.list }

    var body: some View {
        let id = playback.id
        OptionRow(label: "Kind", note: "A chase steps through its cues by itself (Chase tab).") {
            Choice(options: [("Cues", "Cues"), ("Chase", "Chase")], selected: playback.stored.kind) {
                engine.setPlaybackOptions(id, ["kind": $0])
            }
        }
        if !playback.isChase {
            OptionRow(label: "Tracking", note: "On: a cue holds only what changed. Off: every cue holds everything.") {
                Choice(options: yesNo(true), selected: list.tracking) { engine.setPlaybackOptions(id, ["list": ["tracking": $0]]) }
            }
            OptionRow(label: "Fader", note: "What 0 means: Kill with Off keeps the cue and only the intensity goes out.") {
                Choice(options: [("Kill with Off", "KillWithOff"), ("Kill at 0", "KillAtZero")], selected: list.fader) {
                    engine.setPlaybackOptions(id, ["list": ["fader": $0]])
                }
            }
            OptionRow(label: "Fire first cue", note: "Raising the fader of a list that is off runs its first cue.") {
                Choice(options: yesNo(true), selected: list.fireFirstCue) { engine.setPlaybackOptions(id, ["list": ["fire_first_cue": $0]]) }
            }
            OptionRow(label: "Loop") {
                Choice(options: [("Stop on final", "StopOnFinal"), ("Loop", "Loop")], selected: list.loop) {
                    engine.setPlaybackOptions(id, ["list": ["loop": $0]])
                }
            }
            OptionRow(label: "Move in dark", note: "A fixture that is dark moves to where its next lit cue wants it. Early: as soon as the cue is complete. Late: only in the cue right before.") {
                Choice(options: [("Off", "Off"), ("Early", "Early"), ("Late", "Late")], selected: list.moveInDark) {
                    engine.setPlaybackOptions(id, ["list": ["move_in_dark": $0]])
                }
            }
            if list.moveInDark != "Off" {
                OptionRow(label: "MID delay", note: "The wait after the cue is complete, 0 to 60 s.") {
                    NumberField(value: list.midDelay, unit: "s") { engine.setPlaybackOptions(id, ["list": ["mid_delay": $0]]) }
                }
                OptionRow(label: "MID fade", note: "The time the move takes, 0 to 60 s.") {
                    NumberField(value: list.midFade, unit: "s") { engine.setPlaybackOptions(id, ["list": ["mid_fade": $0]]) }
                }
            }
        }
        OptionRow(label: "Cue numbers", note: "Renumber All makes the cues Q1, Q2, Q3 … in their order.") {
            Button("Renumber All") { engine.renumberAllCues(id) }.buttonStyle(FlatButton())
        }
    }
}

/// The options of a chase (CUE-29, 30, 38).
private struct ChaseTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo
    private var chase: ChaseOptions { playback.stored.chase }

    var body: some View {
        let id = playback.id
        OptionRow(label: "Kind") {
            Choice(options: [("Cues", "Cues"), ("Chase", "Chase")], selected: playback.stored.kind) {
                engine.setPlaybackOptions(id, ["kind": $0])
            }
        }
        OptionRow(label: "BPM", note: "Used while the speed source is Free (1 to 600).") {
            NumberField(value: chase.bpm, unit: "BPM") { engine.setPlaybackOptions(id, ["chase": ["bpm": $0]]) }
        }
        OptionRow(label: "Crossfade", note: "0 snaps each step; 100 fades over the whole step.") {
            NumberField(value: chase.crossfade, unit: "%") { engine.setPlaybackOptions(id, ["chase": ["crossfade": $0]]) }
        }
        OptionRow(label: "Direction") {
            Choice(options: ["Forward", "Backward", "Bounce", "Random"].map { ($0, $0) }, selected: chase.direction) {
                engine.setPlaybackOptions(id, ["chase": ["direction": $0]])
            }
        }
        OptionRow(label: "Loop") {
            Choice(options: [("Loop", "Loop"), ("Stop on final step", "StopOnFinal"), ("Release after one round", "Release")], selected: chase.loop) {
                engine.setPlaybackOptions(id, ["chase": ["loop": $0]])
            }
        }
        OptionRow(label: "Speed source", note: "Free uses the BPM above; a BPM or Rate master drives the chase.") {
            Choice(options: [("Free", "Free"), ("BPM master", "Bpm"), ("Rate master", "Rate")], selected: chase.speedSource.kind) { kind in
                var source = SpeedSource()
                source.kind = kind
                source.number = kind == chase.speedSource.kind ? chase.speedSource.number : 1
                engine.setPlaybackOptions(id, ["chase": ["speed_source": source.wire]])
            }
            if chase.speedSource.kind != "Free" {
                let kind = chase.speedSource.kind
                Picker("Master", selection: Binding(get: { chase.speedSource.number }, set: {
                    var source = chase.speedSource
                    source.number = $0
                    engine.setPlaybackOptions(id, ["chase": ["speed_source": source.wire]])
                })) {
                    ForEach(1...(kind == "Bpm" ? 8 : 4), id: \.self) { Text("\(kind == "Bpm" ? "BPM" : "Rate") \($0)").tag($0) }
                }
                .labelsHidden().pickerStyle(.menu).frame(width: 110)
            }
        }
    }
}

/// FX-60: where a playback's shapes take their speed and size from, and whether the fader sets the speed.
private struct ShapeSourceRows: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo

    var body: some View {
        let id = playback.id
        let o = playback.stored.options
        OptionRow(label: "Speed source", note: "Entry: each shape's own source. Free: each shape at its own BPM, no master. A BPM or Rate master drives every shape of the playback.") {
            source(o.shapeSpeedSource, [("Entry", "Entry"), ("Free", "Free"), ("BPM master", "Bpm"), ("Rate master", "Rate")], "shape_speed_source")
        }
        OptionRow(label: "Size source", note: "Entry: each shape's own size. A Size master scales it.") {
            source(o.shapeSizeSource, [("Entry", "Entry"), ("Size master", "Size")], "shape_size_source")
        }
        OptionRow(label: "Speed on fader", note: [
            "Fixed": "The fader does not change the shape speed.",
            "Fader": "The fader runs the speed from 0 up to the recorded speed.",
            "Fader200": "The fader runs the speed from 0 up to twice the recorded speed.",
        ][o.shapeSpeed] ?? "") {
            Choice(options: [("Off", "Fixed"), ("Up to recorded", "Fader"), ("Up to twice", "Fader200")], selected: o.shapeSpeed) {
                engine.setPlaybackOptions(id, ["shape_speed": $0])
            }
        }
    }

    @ViewBuilder private func source(_ current: SpeedSource, _ options: [(String, String)], _ key: String) -> some View {
        let id = playback.id
        Choice(options: options, selected: current.kind) { kind in
            var next = SpeedSource(kind: kind)
            next.number = kind == current.kind ? current.number : 1
            engine.setPlaybackOptions(id, [key: next.wire])
        }
        if !["Entry", "Free"].contains(current.kind) {
            Picker("Master", selection: Binding(get: { current.number }, set: {
                var next = current
                next.number = $0
                engine.setPlaybackOptions(id, [key: next.wire])
            })) {
                ForEach(1...(current.kind == "Bpm" ? 8 : 4), id: \.self) { Text("\(current.kind == "Bpm" ? "BPM" : current.kind) \($0)").tag($0) }
            }
            .labelsHidden().pickerStyle(.menu).frame(width: 110)
        }
    }
}

/// A master's settings: multiplier and fader for a BPM master, scale for a Rate master (CUE-35, 36),
/// mode, scale and Disabled for a group master (GRM-17).
private struct MasterTab: View {
    @Environment(EngineClient.self) private var engine
    let playback: PlaybackInfo

    var body: some View {
        let id = playback.id
        if let m = playback.stored.master, playback.stored.isGroupMaster {
            let mode = m.mode ?? "Scale"
            OptionRow(label: "Group", note: "The group this master masters. A number that is no group goes back.") {   // GRM-21
                HStack(spacing: 8) {
                    NumberField(value: Double(m.group ?? 0), unit: "", width: 54) { if let group = Int(exactly: $0) { engine.setMasterGroup(id: id, group: group) } }
                    Text(verbatim: engine.groups.first { $0.id == m.group }?.title ?? "Group \(m.group ?? 0)").font(Typo.mono())
                }
            }
            OptionRow(label: "Mode", note: "Scale: the fader scales the group's intensity. HTP: it is a floor. Limit: it is a ceiling. Take Over: it puts a fixture in the programmer once the level reaches its intensity.") {
                Choice(options: [("Scale", "Scale"), ("HTP", "Htp"), ("Limit", "Limit"), ("Take Over", "TakeOver")], selected: mode) {
                    engine.setPlaybackOptions(id, ["master": ["mode": $0]])
                }
            }
            if mode == "Scale" {
                OptionRow(label: "Scale", note: "The fader runs the group from 0 to this many % of its level.") {
                    Choice(options: [100, 200, 400, 600, 1000].map { ("\($0) %", $0) }, selected: m.scale ?? 100) {
                        engine.setPlaybackOptions(id, ["master": ["scale": $0]])
                    }
                }
            }
            OptionRow(label: "Disabled", note: "Disabled locks the group at the master's last level; the fader is ignored until it is enabled again.") {
                Choice(options: yesNo(true), selected: m.enabled == false) { engine.setPlaybackOptions(id, ["master": ["enabled": !$0]]) }
            }
        } else if let m = playback.stored.master {
            OptionRow(label: "Master") {
                Text(verbatim: "\(playback.stored.isSizeMaster ? "Size" : m.rateScale == nil ? "BPM" : "Rate") \(m.number)").font(Typo.mono())
            }
            if playback.stored.isSizeMaster {
                OptionRow(label: "Size scale", note: "Full on the fader is this many % of the recorded size.") {   // FX-60
                    Choice(options: [("100 %", 100), ("200 %", 200)], selected: m.sizeScale ?? 100) {
                        engine.setPlaybackOptions(id, ["master": ["size_scale": $0]])
                    }
                }
            } else if let rate = m.rateScale {
                OptionRow(label: "Rate scale", note: "The fader runs a chase at 0 to this many % of its speed.") {
                    Choice(options: [("100 %", 100), ("200 %", 200)], selected: rate) {
                        engine.setPlaybackOptions(id, ["master": ["rate_scale": $0]])
                    }
                }
            } else {
                OptionRow(label: "Multiplier", note: "Scales the tempo this master gives the chases that follow it.") {
                    Choice(options: [("/4", 0.25), ("/2", 0.5), ("×1", 1.0), ("×2", 2.0), ("×4", 4.0)], selected: m.multiplier ?? 1) {
                        engine.setPlaybackOptions(id, ["master": ["multiplier": $0]])
                    }
                }
                OptionRow(label: "Fader", note: "None: the fader does nothing. Bpm: it sets the tempo. Multiplier: its zones pick the multiplier.") {
                    Choice(options: [("None", "None"), ("Bpm", "Bpm"), ("Multiplier", "Multiplier")], selected: m.fader ?? "None") {
                        engine.setPlaybackOptions(id, ["master": ["fader": $0]])
                    }
                }
                OptionRow(label: "Fader maximum", note: "The tempo at fader 100 % (1 to 600).") {
                    NumberField(value: m.faderMax ?? 240, unit: "BPM") { engine.setPlaybackOptions(id, ["master": ["fader_max": $0]]) }
                }
            }
        }
    }
}

/// The show-wide playback settings (CUE-38, CUE-25): they apply to every playback, not this one.
private struct SettingsTab: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine

    private static let kinds = [("Memory", "Memory"), ("CueList", "Cue list"), ("Chase", "Chase"), ("BpmMaster", "BPM master"), ("SizeMaster", "Size master"), ("GroupMaster", "Group master")]
    // ponytail: display copy of CUE-25's BestPractice pairs and of what each kind may have; it only
    // seeds the Custom editor, the engine decides what a handle's buttons do.
    private static let best = ["Memory": ["Swop", "Flash"], "CueList": ["Go", "Flash"], "Chase": ["Tap", "Flash"], "BpmMaster": ["None", "Tap"], "SizeMaster": ["None", "Flash"], "GroupMaster": ["None", "Flash"]]
    private static let allowed = ["Memory": ["Flash", "Swop", "Release"], "CueList": ["Go", "Back", "Stop", "Flash", "Swop", "Release"],
                                  "Chase": ["Tap", "Flash", "Swop", "Release"], "BpmMaster": ["Tap"], "SizeMaster": ["Flash"], "GroupMaster": ["Flash", "Swop"]]

    var body: some View {
        if let s = engine.playbackSettings {
            Text("These settings are show-wide: they apply to every playback.").font(Typo.ui(11)).foregroundStyle(t.fg2)
            OptionRow(label: "Auto connect", note: "A list that fires or gets Go from its own handle becomes the connected list.") {
                Choice(options: yesNo(true), selected: s.autoConnect) { engine.setPlaybackSettings(["auto_connect": $0]) }
            }
            OptionRow(label: "Cue list fader", note: "The fader option new lists start with.") {
                Choice(options: [("Kill with Off", "KillWithOff"), ("Kill at 0", "KillAtZero")], selected: s.cueListFader) {
                    engine.setPlaybackSettings(["cue_list_fader": $0])
                }
            }
            OptionRow(label: "Update mode", note: "Where Update stores a changed value on a tracking list.") {
                Choice(options: [("Forwards", "Forwards"), ("Cue only", "CueOnly"), ("Backwards", "Backwards"), ("Both", "Both")],
                       selected: s.updateMode) { engine.setPlaybackSettings(["update_mode": $0]) }
            }
            OptionRow(label: "Ignore a second Go within", note: "0 to 2 s; 0 = no guard, as Titan. Space and a mouse repeat easily in the dark.") {
                NumberField(value: s.goGuard, unit: "s") { engine.setPlaybackSettings(["go_guard": $0]) }
            }
            OptionRow(label: "Automatic legends", note: "A new playback or cue is named after its group and palettes, else its fixture numbers.") {
                Choice(options: yesNo(true), selected: s.autoLegend) { engine.setPlaybackSettings(["auto_legend": $0]) }
            }
            OptionRow(label: "Swop stops", note: "While a Swop is held, the shapes of the other playbacks stop: all of them, or only those on intensity.") {
                Choice(options: [("All shapes", "All"), ("Dimmer shapes", "Intensity")], selected: s.swopShapes) { engine.setPlaybackSettings(["swop_shapes": $0]) }
            }
            OptionRow(label: "Handle buttons", note: "Best practice: Go on lists, Tap on chases. Titan: Swop / Flash everywhere. Custom: a pair per kind.") {
                Choice(options: [("Best practice", "BestPractice"), ("Titan", "Titan"), ("Custom", "Custom")], selected: s.handleButtons.mode) { mode in
                    engine.setPlaybackSettings(["handle_buttons": mode == "Custom" ? ["Custom": s.handleButtons.custom] : mode])
                }
                if s.handleButtons.mode == "Custom" {
                    VStack(alignment: .leading, spacing: 4) {
                        ForEach(Self.kinds, id: \.0) { kind, title in
                            let pair = s.handleButtons.custom[kind] ?? Self.best[kind] ?? ["None", "None"]
                            HStack(spacing: 6) {
                                Text(title).font(Typo.ui(11)).foregroundStyle(t.fg2).frame(width: 80, alignment: .leading)
                                ForEach(0..<2, id: \.self) { index in
                                    Picker(index == 0 ? "Upper" : "Lower", selection: Binding(get: { pair[index] }, set: {
                                        var next = pair
                                        next[index] = $0
                                        var custom = s.handleButtons.custom
                                        custom[kind] = next
                                        engine.setPlaybackSettings(["handle_buttons": ["Custom": custom]])
                                    })) {
                                        ForEach((Self.allowed[kind] ?? []) + ["None"], id: \.self) { Text($0).tag($0) }
                                    }
                                    .labelsHidden().pickerStyle(.menu).frame(width: 100)
                                }
                            }
                        }
                    }
                }
            }
            Text("NEW CUE TIMES").font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3).padding(.top, 8)
            Text("Cues recorded from now on take these times; an existing cue keeps its own.").font(Typo.ui(11)).foregroundStyle(t.fg2)
            OptionRow(label: "Delay") { NumberField(value: s.delay, unit: "s") { engine.setPlaybackSettings(["delay": $0]) } }
            OptionRow(label: "Delay out") {
                NumberField(value: s.delayOut, unit: "s", asIn: s.delayOutAsIn,
                            clear: { engine.setPlaybackSettings(["delay_out": NSNull()]) }) { engine.setPlaybackSettings(["delay_out": $0]) }
            }
            OptionRow(label: "Fade in") { NumberField(value: s.fadeIn, unit: "s") { engine.setPlaybackSettings(["fade_in": $0]) } }
            OptionRow(label: "Fade out") {
                NumberField(value: s.fadeOut, unit: "s", asIn: s.fadeOutAsIn,
                            clear: { engine.setPlaybackSettings(["fade_out": NSNull()]) }) { engine.setPlaybackSettings(["fade_out": $0]) }
            }
            OptionRow(label: "Overlap") { NumberField(value: s.overlap, unit: "%") { engine.setPlaybackSettings(["overlap": $0]) } }
        } else {
            Text("Waiting for the engine.").font(Typo.ui(11)).foregroundStyle(t.fg2)
        }
        programmerSection
    }

    /// UI-26 / PRG-43: the show-wide programmer settings; each change sends only its own field.
    @ViewBuilder private var programmerSection: some View {
        if let p = engine.programmerSettings {
            Text("PROGRAMMER").font(Typo.legend(Typo.small)).tracking(0.8).foregroundStyle(t.fg3).padding(.top, 8)
            OptionRow(label: "Clear order", note: "What the first Clear presses release, in turn.") {
                Picker("Clear order", selection: Binding(get: { p.clearPrecedence }, set: { engine.setProgrammerSettings(["clear_precedence": $0]) })) {
                    Text("Selection, then programmer").tag("SelectionThenProgrammer")
                    Text("Selection with programmer").tag("SelectionWithProgrammer")
                    Text("Programmer, then selection").tag("ProgrammerThenSelection")
                }
                .labelsHidden().pickerStyle(.menu).frame(width: 240)
            }
            OptionRow(label: "LTP on Clear", note: "Release: LTP attributes fall back to the playbacks. Freeze: they hold their value.") {
                Choice(options: [("Release", "Release"), ("Freeze", "Freeze")], selected: p.clearLtp) {
                    engine.setProgrammerSettings(["clear_ltp": $0])
                }
            }
            OptionRow(label: "Lowlight level", note: "The level Rem Dim gives the fixtures that are not selected.") {
                NumberField(value: (p.lowlightLevel * 100).rounded(), unit: "%") {
                    engine.setProgrammerSettings(["lowlight_level": min(max($0, 0), 100) / 100])
                }
            }
            OptionRow(label: "Channel levels", note: "One digit: @ 5 is 50 %. Two or more digits, @ @ and @ + n are the same in both.") {
                Choice(options: [("Two digits", "TwoDigit"), ("One digit", "SingleDigit")], selected: p.channelLevels) {
                    engine.setProgrammerSettings(["channel_levels": $0])
                }
            }
        }
    }
}
