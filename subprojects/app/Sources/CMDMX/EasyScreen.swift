import AppKit
import SwiftUI

// The Easy screen (EZY-09): what a volunteer sees instead of the console. It renders `engine.easy` and sends
// `easy.tap` / `easy.level`; the engine decides what a tap means, so nothing here is lighting logic.
// UI-70, EZY-17: tiles read `LivePlaybacks.playbacks` (published when state, cue or legend change) and live levels
// are drawn by `LevelBar` / `LiveLabel` on layers, so nothing in here updates per tick.

struct EasyScreen: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui

    var body: some View {
        VStack(spacing: 0) {
            EasyBar()
            HLine()
            if engine.hasEasyView {
                ScrollView {
                    VStack(alignment: .leading, spacing: 22) {
                        ForEach(Array(engine.easy.sections.enumerated()), id: \.offset) { s, section in
                            if !section.tiles.isEmpty { EasySectionView(index: s, section: section) }
                        }
                    }
                    .padding(20).frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                // EZY-15: the show was switched under Easy (from Mac 2); Leave Easy then asks no code.
                Text("\(engine.show.name.isEmpty ? "This show" : engine.show.name) has no Easy view.")
                    .font(Typo.legend(26, .semibold)).foregroundStyle(t.fg2)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .background(t.bg).foregroundStyle(t.fg)
        .disabled(engine.locked).accessibilityHidden(engine.locked)   // EZY-15: under the lock cover, not clickable, not even by accessibility
    }
}

/// EZY-09: the thin bar: show name, output dots (read only), the engine's message, the clock, Leave Easy.
private struct EasyBar: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui

    var body: some View {
        HStack(spacing: 14) {
            Text(engine.show.name.isEmpty ? "—" : engine.show.name).font(Typo.legend(Typo.large, .semibold))
            ForEach(ProtocolDot.all, id: \.0) { ProtocolDot(kind: $0.0, name: $0.1) }
            Spacer(minLength: 0)
            Text(engine.lastMessage ?? "").font(Typo.ui(Typo.body)).foregroundStyle(t.amber).lineLimit(1)
            LayerClock(text: { StatusBar.clock.string(from: $0) }, font: .monospacedSystemFont(ofSize: 12, weight: .regular), color: NSColor(t.fg2))
            BarToggle(title: "Leave Easy", on: false) { ui.leaveEasy(engine) }
        }
        .font(Typo.ui(11)).foregroundStyle(t.fg2).lineLimit(1)
        .padding(.horizontal, 12).frame(height: 32).frame(maxWidth: .infinity)
        .background(t.bg)
    }
}

private struct EasySectionView: View {
    @Environment(\.theme) private var t
    let index: Int
    let section: EasyState.Section

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if !section.name.isEmpty { Text(section.name).font(Typo.legend(Typo.large, .semibold)).foregroundStyle(t.fg2) }
            EasyFlow {
                ForEach(Array(section.tiles.enumerated()), id: \.offset) { i, tile in
                    EasyTileView(section: index, index: i, tile: tile).easyWide(tile.kind == "list")
                }
            }
        }
    }
}

/// Equal tiles, at least 160 pt wide and 110 pt high, wrapping; a wide tile (a list) takes two columns.
private struct EasyFlow: Layout {
    struct Wide: LayoutValueKey { static let defaultValue = false }
    let spacing: CGFloat = 10, minWidth: CGFloat = 160, height: CGFloat = 110

    private func frames(_ width: CGFloat, _ subviews: Subviews) -> [CGRect] {
        let n = max(1, Int((width + spacing) / (minWidth + spacing)))
        let cell = (width - CGFloat(n - 1) * spacing) / CGFloat(n)
        var col = 0, row = 0
        return subviews.map { sub in
            let span = min(sub[Wide.self] ? 2 : 1, n)
            if col + span > n { col = 0; row += 1 }
            let r = CGRect(x: CGFloat(col) * (cell + spacing), y: CGFloat(row) * (height + spacing),
                           width: cell * CGFloat(span) + spacing * CGFloat(span - 1), height: height)
            col += span
            return r
        }
    }

    private func width(_ proposal: ProposedViewSize) -> CGFloat { proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? 640 }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = width(proposal)
        return CGSize(width: w, height: frames(w, subviews).map(\.maxY).max() ?? 0)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (sub, r) in zip(subviews, frames(bounds.width, subviews)) {
            sub.place(at: CGPoint(x: bounds.minX + r.minX, y: bounds.minY + r.minY), anchor: .topLeading,
                      proposal: ProposedViewSize(width: r.width, height: r.height))
        }
    }
}

private extension View {
    func easyWide(_ on: Bool) -> some View { layoutValue(key: EasyFlow.Wide.self, value: on) }
}

private struct EasyTileView: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @EnvironmentObject private var livePlaybacks: LivePlaybacks
    let section: Int
    let index: Int
    let tile: EasyState.Tile

    private var info: PlaybackInfo? { tile.playback.flatMap { id in livePlaybacks.playbacks.first { $0.id == id } } }
    private var legend: String {
        if let l = tile.legend, !l.isEmpty { return l }
        if let info { return engine.shownLegend(info) }
        return tile.playback.map { "Playback \($0)" } ?? "—"
    }

    var body: some View {
        switch tile.kind {
        case "look": look
        case "list": list
        case "fader", "grand_master": fader
        case "blackout": blackout
        default: frame(color: t.fg3, filled: false) { Text(legend).font(Typo.legend(22, .semibold)).foregroundStyle(t.fg3).lineLimit(2) }
        }
    }

    /// The tile's face: surface, outline in `color`, optionally a strip along the bottom (UI-03).
    private func frame<Content: View>(color: Color, filled: Bool, strip: Bool = false, @ViewBuilder _ content: () -> Content) -> some View {
        content()
            .padding(10).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(t.surf)
            .overlay(alignment: .top) {
                if let halo = info?.stored.halo, tile.kind == "look" { Rectangle().fill(Color(red: halo.r, green: halo.g, blue: halo.b)).frame(height: 3) }
            }
            .overlay(alignment: .bottom) { if strip { Rectangle().fill(color).frame(height: 4) } }
            .clipShape(RoundedRectangle(cornerRadius: radius))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(color, lineWidth: filled ? 2 : 1))
    }

    /// FX-110: the playback takes light away now.
    @ViewBuilder private var dipsMark: some View {
        if info?.live.dips == true { Text("DIPS").font(Typo.legend(Typo.body, .semibold)).foregroundStyle(t.amber).fixedSize() }
    }

    /// EZY-09: green while active, amber while it fades or releases, grey when off.
    private var look: some View {
        let state = info?.live.state
        let fading = state == "releasing" || (state == "active" && info?.live.fading == true)
        let color = fading ? t.amber : state == "active" ? t.green : t.fg3
        return Button { engine.easyTap(section: section, tile: index) } label: {
            frame(color: color, filled: state == "active" || state == "releasing", strip: state == "active" || state == "releasing") {
                HStack(alignment: .top, spacing: 6) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(legend).font(Typo.legend(22, .semibold)).foregroundStyle(info == nil ? t.fg3 : t.fg).lineLimit(3)
                        dipsMark
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    if let info, info.stored.icon != nil || info.stored.autoIcon != nil { PlaybackIcon(info: info).frame(width: 26, height: 22) }
                }
            }
        }
        .buttonStyle(.plain)
    }

    /// CUE-42: the list's legend, the current cue large, "Next: …" small and grey, Go and Back, and the amber fader note.
    private var list: some View {
        let cue = info?.live.cue
        let chase = info?.isChase ?? false
        let running = info.map { $0.live.state == "active" } ?? false
        return frame(color: running ? t.green : t.fg3, filled: running) {
            HStack(alignment: .top, spacing: 10) {
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 8) {
                        Text(legend).font(Typo.legend(Typo.large, .semibold)).foregroundStyle(info == nil ? t.fg3 : t.fg2).lineLimit(1)
                        dipsMark
                    }
                    if let info, let current = cue?.current {
                        Text(cueName(current, chase: chase) + " " + (info.cue(current)?.legend ?? "")).font(Typo.legend(22, .semibold))
                            .foregroundStyle(t.green).lineLimit(1)
                    } else {
                        Text("—").font(Typo.legend(22, .semibold)).foregroundStyle(t.fg3)
                    }
                    if let info, let next = cue?.next {
                        Text("Next: " + cueName(next, chase: chase) + " " + (info.cue(next)?.legend ?? "")).font(Typo.legend(Typo.body))
                            .foregroundStyle(t.fg2).lineLimit(1)
                    }
                    if let info, info.live.level < 0.995 {   // CUE-42: a Go at a low fader is explained
                        LiveLabel(tick: livePlaybacks.tick(info.id), text: { percent($0.level) == "0 %" ? "fader 0 % \u{00B7} no output" : "fader \(percent($0.level))" },
                                  color: t.amber, sample: "fader 0 % \u{00B7} no output")
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                VStack(spacing: 6) {
                    KeyButton(label: "GO", spec: "Go to the next cue", style: .enter, height: 52) { engine.easyTap(section: section, tile: index, button: "go") }
                    KeyButton(label: "Back", spec: "Back one cue", height: 30) { engine.easyTap(section: section, tile: index, button: "back") }
                }
                .frame(width: 110)
            }
        }
    }

    /// EZY-09: a level bar as UI-22 / UI-24, dragged as UI-37, with the cap marked.
    private var fader: some View {
        let gm = tile.kind == "grand_master"
        let cap = min(1, max(0.01, (tile.max ?? 100) / 100))
        return frame(color: t.line2, filled: false) {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    HStack(spacing: 8) {
                        Text(gm && (tile.legend ?? "").isEmpty ? "Grand Master" : legend).font(Typo.legend(Typo.large, .semibold))
                            .foregroundStyle(gm || info != nil ? t.fg : t.fg3).lineLimit(1)
                        if !gm { dipsMark }
                    }
                    Spacer(minLength: 0)
                    if cap < 1 { Text("max \(Int((cap * 100).rounded())) %").font(Typo.mono(Typo.small)).foregroundStyle(t.fg2) }
                }
                LevelBar(tick: gm ? nil : tile.playback.map { livePlaybacks.tick($0) }, level: engine.grandMaster,
                         set: { engine.easyLevel(section: section, tile: index, level: $0) },
                         running: info.map { $0.live.state == "active" } ?? false, warnBelowFull: gm)
                    .overlay {
                        GeometryReader { geo in
                            if cap < 1 { Rectangle().fill(t.amber).frame(height: 2).offset(y: geo.size.height * (1 - cap) - 1) }
                        }.allowsHitTesting(false)
                    }
            }
            .padding(-4)
        }
    }

    private var blackout: some View {
        let on = engine.dbo
        return Button { engine.easyTap(section: section, tile: index) } label: {
            frame(color: on ? t.amber : t.fg3, filled: on, strip: on) {
                Text(tile.legend.flatMap { $0.isEmpty ? nil : $0 } ?? "Blackout").font(Typo.legend(22, .semibold)).foregroundStyle(on ? t.amber : t.fg).lineLimit(2)
            }
        }
        .buttonStyle(.plain)
    }
}

/// EZY-10: the launch chooser. Return takes the button chosen last on this Mac (the monitor in MacKeys sends it).
struct EasyChooser: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var line: TokenLine

    var body: some View {
        let easyDefault = UserDefaults.standard.string(forKey: UIState.easyChoiceKey) == "easy"
        VStack(spacing: 18) {
            Text(engine.show.name.isEmpty ? "—" : engine.show.name).font(Typo.legend(32, .semibold))
            Text("Start in").foregroundStyle(t.fg2)
            HStack(spacing: 14) {
                KeyButton(label: "Easy", spec: "Only the tiles of the Easy view", style: easyDefault ? .enter : .normal, height: 90) {
                    ui.easyChosen(true, engine, line: line)
                }.frame(width: 220)
                KeyButton(label: "Regular", spec: "The whole console", style: easyDefault ? .normal : .enter, height: 90) {
                    ui.easyChosen(false, engine, line: line)
                }.frame(width: 220)
            }
            Text("Return: \(easyDefault ? "Easy" : "Regular")").font(Typo.mono(Typo.small)).foregroundStyle(t.fg3)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(t.bg).foregroundStyle(t.fg)
    }
}

/// EZY-13: Leave Easy. With a code: the keypad, Enter sends it, "Wrong code" stays; without: "Leave Easy?", Cancel the default.
struct EasyLeavePrompt: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui

    var body: some View {
        @Bindable var ui = ui
        VStack(spacing: 12) {
            if engine.easy.hasCode {
                Text("Leave Easy").font(.headline)
                Text("Enter the Easy code.").foregroundStyle(t.fg2)
                CodeBox(text: String(repeating: "•", count: ui.easyCode.count))
                Text(engine.lastMessage ?? "").font(Typo.ui()).foregroundStyle(t.amber).frame(height: 16)
                CodeKeypad(code: $ui.easyCode) { ui.enterEasyCode(engine) }
                Button("Cancel") { ui.easyLeaving = false }.keyboardShortcut(.cancelAction)
            } else {
                Text("Leave Easy?").font(.headline)
                HStack {
                    Button("Leave") { ui.enterEasyCode(engine) }
                    Button("Cancel") { ui.easyLeaving = false }.keyboardShortcut(.defaultAction)   // Return must not leave by accident
                }
            }
        }
        .padding(16)
        .frame(width: 360)
    }
}
