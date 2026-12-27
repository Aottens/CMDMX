import AppKit
import SwiftUI

// Playback area (UI-21..24): pages column, one strip per fader on the page, the Go block and
// the Grand Master. Pages, strips, their two handle buttons, GM and DBO are live (PBK-01..05,
// PBK-37, PBK-41, IPC-09, CUE-44); the Go block is in CueLists.swift. What a tap on a legend does
// by the armed function button is in PlaybackViews.swift (HandleTaps).

func percent(_ v: Double) -> String {
    "\(Int((v * 100).rounded())) %"
}

/// 232 pt zone along the bottom.
struct PlaybackArea: View {
    var body: some View {
        HStack(spacing: 0) {
            PagesColumn().frame(width: 64)
            VLine()
            StripsRow()
            VLine()
            GoBlock().frame(width: 210)
            VLine()
            GrandMaster().frame(width: 70)
        }
        .frame(maxWidth: .infinity)
    }
}

/// UI-21, PBK-05: one button per page with its legend (PBK-08), the current one highlighted; a click
/// sends `page.set`. With Set Legend armed a click edits the page's legend (PBK-38).
private struct PagesColumn: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var livePlaybacks: LivePlaybacks

    var body: some View {
        // UI-87: pages with a playback that is not off (only the stored part and state, not per tick).
        let running = Set(livePlaybacks.playbacks.filter(\.isRunning).map(\.stored.page))
        let unfolded = engine.page.unfold != nil   // UI-98: the buttons are the cue pages "Q1" … "Qn"
        VStack(alignment: .leading, spacing: 2) {
            // Compact so all ten fit the 232 pt zone with the "per page" read-out.
            ForEach(1...max(1, engine.page.count), id: \.self) { number in
                let current = number == engine.page.number
                let legend = unfolded ? "" : engine.pages.first { $0.number == number }?.legend ?? ""
                Button {
                    ui.learnOrRun("page \(number)", engine) {
                        if unfolded { engine.setPage(number) }
                        else if ui.function == .legend { ui.pageLegendEditing = PageRef(number: number) }
                        else if ui.function == .release {   // UI-66: pick the page, the softkeys release it
                            ui.releasePage = number
                            engine.say("Release: page \(number) on the softkeys.")
                        } else { engine.setPage(number) }
                    }
                } label: {
                    HStack(spacing: 3) {
                        Text(unfolded ? "Q\(number)" : String(number)).font(Typo.mono(Typo.small))
                        Text(legend).font(Typo.legend(9)).lineLimit(1)
                        Spacer(minLength: 0)
                    }
                    .foregroundStyle(current ? t.bg : t.fg2)
                    .padding(.horizontal, 5).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
                    .background(RoundedRectangle(cornerRadius: radius).fill(current ? t.fg : Color.clear))
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(ui.function == .legend ? t.red : t.line, lineWidth: 1))
                    .overlay(alignment: .bottom) {
                        if !unfolded && running.contains(number) {
                            RoundedRectangle(cornerRadius: 1).fill(t.green).frame(height: 3).padding(.horizontal, 2).padding(.bottom, 1)
                        }
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain).frame(height: 16)
                .deckDrag("page \(number)")   // CTL-58: onto a deck key
                .help(unfolded ? "Cue page \(number)" : legend.isEmpty ? "Page \(number)" : "Page \(number): \(legend)")
            }
            Spacer(minLength: 0)
            Text("per page").font(Typo.mono(9)).foregroundStyle(t.fg3)
            Text(String(engine.fadersPerPage)).font(Typo.mono(Typo.small)).foregroundStyle(t.fg)
                .padding(.horizontal, 4).padding(.vertical, 2).frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: radius).fill(t.surf))
                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line, lineWidth: 1))
        }
        .padding(4)
    }
}

/// UI-22: `faders_per_page` strips side by side; a bank frame comes with a control surface (VS1-07).
private struct StripsRow: View {
    @Environment(EngineClient.self) private var engine

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 2) { ForEach(engine.livePlaybacks.slotCells) { StripCell(cell: $0) } }
                .padding(.top, 13).padding([.horizontal, .bottom], 3)
                .frame(maxHeight: .infinity)
                .padding(4)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay(alignment: .topLeading) { if let u = engine.page.unfold { UnfoldBar(unfold: u).padding(.leading, 7).padding(.top, 3) } }
    }
}

/// UI-98: which list is unfolded and the way out. Rides in the 13 pt above the strips.
private struct UnfoldBar: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let unfold: PageState.Unfold

    var body: some View {
        let list = engine.playback(unfold.playback)
        let legend = list.map { $0.stored.legend.isEmpty ? "" : " " + $0.stored.legend } ?? ""
        HStack(spacing: 6) {
            Text("Unfolded: \(list?.homeHandle ?? "?")\(legend) · cue page \(unfold.cuePage) of \(unfold.cuePages)")
                .font(Typo.mono(9)).foregroundStyle(t.amber).lineLimit(1)
            Button { engine.setUnfold(nil) } label: {
                Text("Exit Unfold").font(Typo.legend(9)).foregroundStyle(t.fg)
                    .padding(.horizontal, 5).frame(height: 11)
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, lineWidth: 1))
            }
            .buttonStyle(.plain)
        }
    }
}

/// UI-69: observes only its own slot, then draws it.
private struct StripCell: View {
    @ObservedObject var cell: SlotCell
    var body: some View { StripCellBody(slot: cell.slot) }
}

private struct StripCellBody: View {
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui
    @EnvironmentObject private var line: TokenLine
    let slot: PlaybackSlot

    /// CUE-44, 55: a handle button presses and releases `playback.button`; the engine does what the
    /// setting `handle_buttons` assigns. Latch armed (or a latched playback) turns a Flash press
    /// into `playback.latch` (PBK-28); armed, Flash and Swop are a legend tap (UI-43).
    private func hold(_ index: Int) -> HoldActions {
        let function = slot.info?.stored.buttons[safe: index] ?? "None"
        let which = index == 0 ? "upper" : "lower"
        // CTL-42: in Learn mode the press arms Learn (a one-shot, nothing to release); the button is live
        // even on an empty handle.
        return HoldActions(press: { id in
                               var oneShot = true
                               ui.learnOrRun("\(which) \(slot.id + 1)", engine) {
                                   oneShot = HandleTaps.buttonPress(id, which: which, function: function, slot: slot.id + 1, info: slot.info, engine: engine, ui: ui, line: line)
                               }
                               return oneShot
                           },
                           release: { engine.pressButton($0, which, on: false) })
    }

    /// UI-98, CUE-72: an unfolded cue's buttons both flash it, `playback.button` with `cue`. UI-43: armed, a press is a legend tap.
    private func holdCue(_ u: UnfoldedSlot, _ index: Int) -> HoldActions {
        let which = index == 0 ? "upper" : "lower"
        return HoldActions(press: { id in
                               if ui.learnMode { return true }
                               if ui.function == .latch { engine.say("Latch: that strip holds a cue."); return true }
                               if ui.recordArmed || ui.function != nil { HandleTaps.unfoldedTap(u, engine: engine, ui: ui); return true }
                               engine.pressButton(id, which, on: true, cue: u.cue)
                               return false
                           },
                           release: { engine.pressButton($0, which, on: false, cue: u.cue) })
    }

    var body: some View {
        FaderStrip(slot: slot, page: engine.page.number,
                   picked: slot.playback.map { ui.isPicked(.handle, $0) } ?? false,
                   connected: slot.playback != nil && slot.playback == engine.connected,
                   armed: ui.recordArmed || (ui.function != nil && ui.function != .latch),
                   onChange: { level in
                       if let u = slot.unfolded { if let cue = u.cue, !ui.learnMode { engine.setFader(playback: u.list, cue: cue, level: level) } }
                       else if let id = slot.playback, !ui.learnMode { engine.setFader(playback: id, level: level) }
                   },
                   onTouch: { held in
                       if slot.unfolded != nil { return }   // UI-98: no motor-fader settle for a cue's fader

                       // CTL-42: touching the fader arms Learn for it; the level does not move.
                       if held { ui.learnOrRun("fader \(slot.id + 1)", engine) { if let id = slot.playback { engine.touchFader(playback: id, held: true) } } }
                       else if !ui.learnMode, let id = slot.playback { engine.touchFader(playback: id, held: false) }
                   },
                   onScroll: { steps, flags in
                       if let u = slot.unfolded {
                           if let cue = u.cue, !ui.learnMode {
                               engine.setFader(playback: u.list, cue: cue, level: engine.livePlaybacks.cueTick(slot.id).value.level + Double(steps) * faderScrollStep(flags))
                           }
                           return
                       }
                       if let id = slot.playback, !ui.learnMode { engine.nudgeFader(playback: id, by: Double(steps) * faderScrollStep(flags)) }
                   },
                   onLegendTap: {
                       // UI-98: unfolded, a strip is a cue (or nothing); an unarmed tap does nothing.
                       if engine.page.unfold != nil { HandleTaps.unfoldedTap(slot.unfolded, engine: engine, ui: ui) }
                       else { HandleTaps.tap(slot: slot.id + 1, info: slot.info, engine: engine, ui: ui, line: line) }
                   },
                   onRightClick: { HandleTaps.rightClick(info: slot.info, engine: engine, ui: ui) },
                   upper: slot.unfolded.map { holdCue($0, 0) } ?? hold(0), lower: slot.unfolded.map { holdCue($0, 1) } ?? hold(1), learn: ui.learnMode)
    }
}

/// Level change per scroll step: Option fine, Shift coarse (UI-22, as the wheels' IPC-16).
private func faderScrollStep(_ flags: NSEvent.ModifierFlags) -> Double {
    switch resolution(flags) {
    case .fine: return 0.005
    case .coarse: return 0.1
    case .normal: return 0.02
    }
}

/// Press and hold for Swop and Flash (PBK-37). `press` returns true when the press was a one-shot
/// (Latch), so there is nothing to send on release.
struct HoldActions {
    let press: (Int) -> Bool
    let release: (Int) -> Void
}

/// An empty slot (PBK-05) is a strip without a cap or a level, its Swop and Flash disabled; its
/// legend area still takes taps (Record, Copy, Move onto an empty handle, PBK-38).
private struct FaderStrip: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let slot: PlaybackSlot
    let page: Int
    /// UI-64: picked by Copy, Move or Delete: red border and tint.
    let picked: Bool
    /// CUE-26: the strip of the connected list has a 2 pt blue frame (UI-03).
    let connected: Bool
    /// A function button is armed: the legends get a red hairline (the sketch's `.armed .leg`).
    let armed: Bool
    let onChange: (Double) -> Void
    let onTouch: (Bool) -> Void
    let onScroll: (Int, NSEvent.ModifierFlags) -> Void
    let onLegendTap: () -> Void
    let onRightClick: () -> Void
    let upper: HoldActions
    let lower: HoldActions
    /// CTL-42: Learn mode lights the handle buttons even on an empty handle.
    var learn = false

    var body: some View {
        let empty = slot.playback == nil && slot.unfolded == nil
        let flash = slot.unfolded?.cue != nil   // UI-98: a cue's two buttons both flash it (CUE-72); the append slot has none
        let functions = slot.info?.stored.buttons ?? ["None", "None"]
        VStack(spacing: 2) {
            StripLegend(info: slot.info, unfolded: slot.unfolded, page: page)
                .overlay { if armed { Rectangle().strokeBorder(t.red, lineWidth: 1) } }
                .overlay { if picked { Rectangle().fill(t.red.opacity(0.18)).overlay(Rectangle().strokeBorder(t.red, lineWidth: 2)) } }
                .onTapGesture(perform: onLegendTap)
                .deckDrag("upper \(slot.id + 1)")   // CTL-58: onto a deck key
                .overlay { RightClickCatcher(action: onRightClick) }
                .help(empty ? "Empty handle \(page).\(slot.id + 1)" as String : "Right-click: Playback Options")
            if let info = slot.info {
                LevelBar(tick: engine.livePlaybacks.tick(info.id), set: onChange, running: slot.isActive, warn: info.levelWarns,
                         showsProgress: slot.isActive && (info.live.cue.map { $0.current != nil && $0.progress < 1 } ?? false),
                         onTouch: onTouch, onScroll: onScroll)
            } else if let u = slot.unfolded, u.cue != nil {
                LevelBar(tick: engine.livePlaybacks.cueTick(slot.id), set: onChange, running: u.active, onTouch: onTouch, onScroll: onScroll)
            } else {
                Rectangle().fill(t.bg)
            }
            ForEach(0..<2, id: \.self) { index in
                let function = slot.unfolded != nil ? (flash ? "Flash" : "None") : functions[safe: index] ?? "None"
                let target = slot.unfolded?.list ?? slot.playback
                HoldKey(label: function == "None" ? "" : function, target: learn ? (target ?? -1) : function == "None" ? nil : target,
                        inverted: function == "Flash" && slot.info?.live.latched == true, actions: index == 0 ? upper : lower)
            }
        }
        .padding(2)
        .frame(width: 92)
        .background(RoundedRectangle(cornerRadius: radius).fill(empty ? Color.clear : t.surf))
        .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(connected ? t.blue : t.line, lineWidth: connected ? 2 : 1))
        .overlay(alignment: .bottom) {
            // UI-03: green = running, amber = releasing.
            if slot.isActive || slot.isReleasing {
                Rectangle().fill(slot.isActive ? t.green : t.amber).frame(height: 3).padding(.horizontal, 2)
            }
        }
    }
}

/// The legend area (44 pt, PBK-37): halo as a 3 pt top bar, the icon, the legend (else `page.slot`),
/// and the lock mark with the home page when a lock shows the playback away from home.
private struct StripLegend: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    let info: PlaybackInfo?
    /// UI-98: the cue this strip holds while a list is unfolded.
    let unfolded: UnfoldedSlot?
    let page: Int

    var body: some View {
        ZStack(alignment: .topLeading) {
            t.bg
            if let u = unfolded {
                VStack(alignment: .leading, spacing: 1) {
                    Text(u.title).font(Typo.legend()).foregroundStyle(u.cue == nil ? t.fg2 : t.fg).lineLimit(1)
                    Text(u.legend).font(Typo.legend(9)).foregroundStyle(t.fg2).lineLimit(2)
                }
                .padding(.horizontal, 5).padding(.top, 5)
            } else if let info {
                // Text left, a 26 pt icon right (owner, VS2-22 run: the icon above the text was too small);
                // with neither a picked nor an automatic icon the legend gets the full width (GRP-05, PBK-37).
                // The meta line takes the full width under the icon (VS3-05 run: "BPM 1 · 120 ×1" was cut off).
                VStack(alignment: .leading, spacing: 1) {
                    HStack(alignment: .top, spacing: 3) {
                        Text(engine.shownLegend(info)).font(Typo.legend()).foregroundStyle(t.fg).lineLimit(1)
                            .frame(maxWidth: .infinity, alignment: .leading)
                        if info.stored.icon != nil || info.stored.autoIcon != nil {
                            icon(info).frame(width: 26, height: 22)
                        }
                    }
                    meta(info)
                }
                .padding(.horizontal, 5).padding(.top, 5)
                if let halo = info.stored.halo {
                    Rectangle().fill(Color(red: halo.r, green: halo.g, blue: halo.b)).frame(height: 3)
                }
            } else {
                Text("empty").font(Typo.legend()).foregroundStyle(t.fg3).padding(.horizontal, 5).padding(.top, 6)
            }
        }
        .frame(maxWidth: .infinity).frame(height: 44)
        .clipped()
        .contentShape(Rectangle())
    }

    private func icon(_ info: PlaybackInfo) -> some View { PlaybackIcon(info: info) }

    /// "page 2" with a lock for Locked / TransparentLock away from the home page, else the home
    /// handle when a legend hides it.
    @ViewBuilder private func meta(_ info: PlaybackInfo) -> some View {
        let paging = info.stored.options.paging
        HStack(spacing: 3) {
            if info.live.dips {   // FX-110
                Text("DIPS").foregroundStyle(t.amber).fixedSize()
            } else if info.stored.holdsDip && info.live.state == "off" {
                Text("▼").accessibilityLabel("Holds an effect that dips")
            }
            if paging != "Unlocked" && info.stored.page != page {
                Image(systemName: paging == "Locked" ? "lock.fill" : "lock").font(.system(size: 8))
                Text(verbatim: "page \(info.stored.page)")
            } else if let m = info.stored.master, info.stored.isSizeMaster {
                // FX-60, UI-71: the engine's factor, Flash included, live.
                LiveLabel(tick: engine.livePlaybacks.tick(info.id), text: { "SIZE \(m.number) · \(Int((($0.size ?? 0) * 100).rounded()))%" },
                          size: 9, color: t.fg2, sample: "SIZE 9 · 200%")
            } else if let m = info.stored.master, !info.stored.isGroupMaster, let scale = m.rateScale {
                // UI-71: the level moves, so the number is a live label.
                LiveLabel(tick: engine.livePlaybacks.tick(info.id), text: { "RATE \(m.number) · ×" + String(format: "%.1f", $0.level * Double(scale) / 100) },
                          size: 9, color: t.fg2, sample: "RATE 99 · ×99.9")
            } else if let summary = cueSummary(info) {
                Text(summary).foregroundStyle(info.isLocked ? t.amber : t.fg2)
                if (info.live.cue?.midMoving ?? 0) > 0 { Text("MID").foregroundStyle(t.cyan) }   // CUE-78
            } else if !info.stored.legend.isEmpty {
                Text(info.homeHandle)
            }
        }
        .font(Typo.mono(9)).foregroundStyle(t.fg2).lineLimit(1).minimumScaleFactor(0.75)
    }
}

/// PBK-37: the playback's picked icon, else its automatic one (strips, Easy tiles).
struct PlaybackIcon: View {
    @Environment(\.theme) private var t
    let info: PlaybackInfo

    var body: some View {
        if let id = info.stored.icon, let entry = PaletteIcons.entry(id) {
            IconGlyph(entry: entry, size: 15).foregroundStyle(t.fg)
        } else {
            AutoIconView(icon: info.stored.autoIcon).clipped()
        }
    }
}

/// CUE-44: the legend's second line on a list ("Q3 › 4"), a chase ("2/8 · 120") or a master
/// ("BPM 1 · 120 ×1", "GRP·SCALE 100%"); nil for a memory. A rate master's "RATE 2 · ×1.0" is a live label (UI-71).
private func cueSummary(_ info: PlaybackInfo) -> String? {
    if let m = info.stored.master {
        if info.stored.isSizeMaster { return nil }   // FX-60: its live label is in `meta`
        if info.stored.isGroupMaster {
            // Short enough for a 92 pt strip; disabled shows the level it is locked at (VS3-07 run).
            if info.isLocked { return "LOCKED \(Int(((m.level ?? 0) * 100).rounded()))%" }
            let mode = ["Scale": "SCALE \(m.scale ?? 100)%", "Htp": "HTP", "Limit": "LIMIT", "TakeOver": "TAKE OVER"][m.mode ?? ""] ?? "?"
            return "GRP·" + mode
        }
        return "BPM \(m.number) · \(Int((info.live.bpm ?? m.bpm ?? 0).rounded())) ×\(plain(info.live.multiplier ?? m.multiplier ?? 1))"
    }
    guard let cue = info.live.cue else { return nil }
    if info.isChase {
        return "\(cue.current.map(plain) ?? "–")/\(info.stored.cues.count) · \(Int((info.live.bpm ?? info.stored.chase.bpm).rounded()))"
    }
    return "Q\(cue.current.map(plain) ?? "–") › \(cue.next.map(plain) ?? "–")"
}

/// A handle button: `press` on mouse down, `release` on mouse up (PBK-37). Disabled without a
/// playback or a function (UI-28). A latched Flash is drawn inverted.
private struct HoldKey: View {
    @Environment(\.theme) private var t
    let label: String
    let target: Int?
    let inverted: Bool
    let actions: HoldActions
    @State private var held: Int?
    @State private var oneShot = false
    @GestureState private var pressing = false

    var body: some View {
        let down = held != nil
        Text(label.uppercased()).font(Typo.legend(11)).tracking(0.7).foregroundStyle(inverted ? t.bg : t.fg)
            .frame(maxWidth: .infinity).frame(height: 24)
            .background(inverted ? t.fg : down ? t.line2 : t.surf2)
            .overlay(Rectangle().strokeBorder(t.line, lineWidth: 1))
            .opacity(target == nil ? t.disabled : 1)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .updating($pressing) { _, state, _ in state = true }
                    .onChanged { _ in
                        guard held == nil, let target else { return }
                        held = target
                        oneShot = actions.press(target)
                    }
                    .onEnded { _ in end() }
            )
            // UI-41: GestureState resets on end and on cancel (the lock cover disables the view mid-press,
            // and a cancelled gesture never calls onEnded), so the release is sent either way.
            .onChange(of: pressing) { _, on in if !on { end() } }
            .onDisappear { end() }   // a strip that goes away mid-press must not leave Flash on
            .help(target == nil ? (label.isEmpty ? "No function" : "Empty handle") : "\(label): hold")
    }

    private func end() {
        guard let id = held else { return }
        held = nil
        if !oneShot { actions.release(id) }
        oneShot = false
    }
}

/// Catches a right click without taking left clicks, scrolls or drags from the view below.
struct RightClickCatcher: NSViewRepresentable {
    let action: () -> Void

    func makeNSView(context: Context) -> CatcherView { CatcherView() }
    func updateNSView(_ view: CatcherView, context: Context) { view.action = action }

    final class CatcherView: NSView {
        var action: () -> Void = {}

        override func hitTest(_ point: NSPoint) -> NSView? {
            guard let event = NSApp.currentEvent, event.type == .rightMouseDown else { return nil }
            return super.hitTest(point)
        }

        override func rightMouseDown(with event: NSEvent) { action() }
    }
}

/// Vertical level bar with a cap and the % in SF Mono, drawn by `LiveBar` outside SwiftUI (UI-71). A drag moves the level by the distance dragged from the level at the press; a press changes nothing (UI-37).
/// The engine's delta stays authoritative.
struct LevelBar: View {
    @Environment(\.theme) var t
    /// A playback's live level; nil for the Grand Master, which draws `level`.
    var tick: TickSubject?
    var level = 0.0
    let set: (Double) -> Void
    var running = false
    /// Grand Master turns amber below 100 % (UI-24).
    var warnBelowFull = false
    /// GRM-16: amber for any reason the caller knows (a group master that darkens or lights its group).
    var warn = false
    /// CUE-44: the running transition of a cue list is a green line along the bottom.
    var showsProgress = false
    /// UI-22 / IPC-05: true on the first drag event, false on release (motor-fader touch).
    var onTouch: (Bool) -> Void = { _ in }
    /// UI-22: scroll over the bar moves the level (whole steps, modifiers as for the wheels).
    var onScroll: ((Int, NSEvent.ModifierFlags) -> Void)?
    @State var pressLevel: Double?   // UI-37: the level at the press; nil = not touched

    /// The level now: the press reads it here, not from what the last redraw saw.
    private var now: Double { tick?.value.level ?? level }

    var body: some View {
        GeometryReader { geo in
            let height = geo.size.height
            LiveBar(tick: tick, level: level, running: running, fillWarn: warn || (warnBelowFull && level < 1), textWarn: warn,
                    showsProgress: showsProgress, theme: t)
                .overlay {
                    Rectangle().fill(Color.clear)
                        .contentShape(Rectangle())
                        .gesture(
                            DragGesture(minimumDistance: 0)
                                .onChanged { drag in
                                    if pressLevel == nil { pressLevel = now; onTouch(true) }
                                    guard height > 0 else { return }
                                    let new = ((pressLevel ?? now) - drag.translation.height / height).clamped01
                                    if new != now { set(new) }   // UI-37: a press without movement sends nothing
                                }
                                .onEnded { _ in pressLevel = nil; onTouch(false) }
                        )
                }
        }
        .background { if let onScroll { ScrollCatcher(onSteps: onScroll) } }
        .clipped()
    }
}

/// UI-24: a level bar like a strip, amber below 100 %; DBO under it toggles `dbo.set`, amber while
/// the engine reports it on (PBK-41).
private struct GrandMaster: View {
    @Environment(\.theme) private var t
    @Environment(EngineClient.self) private var engine
    @Environment(UIState.self) private var ui

    var body: some View {
        VStack(spacing: 3) {
            Text("GM").font(Typo.legend(11)).foregroundStyle(t.fg2).frame(height: 18)
                .deckDrag("gm")   // CTL-58: onto a deck key
            // CTL-42: in Learn mode touching the GM arms Learn for `gm`; the level does not move.
            LevelBar(level: engine.grandMaster, set: { if !ui.learnMode { engine.setGrandMaster($0) } }, warnBelowFull: true,
                     onTouch: { held in
                         if held { ui.learnOrRun("gm", engine) { engine.touchGrandMaster(held: true) } }
                         else if !ui.learnMode { engine.touchGrandMaster(held: false) }
                     })
            KeyButton(label: "DBO", spec: "Dead Black Out: all intensity to 0 (toggle)", height: 30,
                      lit: engine.dbo, action: { ui.learnOrRun("dbo", engine) { engine.setDBO(!engine.dbo) } })
        }
        .padding(4)
    }
}
