import AppKit
import Combine
import SwiftUI

// The main screen (UI-01): six zones, flush, separated by 1 px hairlines. Only the window grid
// resizes with the window; the other zones keep their size. Everything shown comes from
// `EngineClient`; nothing is computed here.

/// UI-64: what a Copy / Move / Delete pick is of.
enum PickKind { case handle, palette, group }
/// UI-64: what a tap did: picked it, is the Copy / Move target, or hit an empty cell.
enum PickTap { case picked, target, empty }

/// UI-64: ⇧ picks the range from the last pick (the anchor) in `order`; ⌘, or an anchor outside `order`, adds or drops one.
func extended<T: Equatable>(_ picks: [T], with item: T, in order: [T], range: Bool) -> [T] {
    if range, let last = picks.last, let a = order.firstIndex(of: last), let b = order.firstIndex(of: item) {
        let span = a <= b ? Array(order[a...b]) : Array(order[b...a].reversed())
        return picks.filter { !span.contains($0) } + span
    }
    return picks.contains(item) ? picks.filter { $0 != item } : picks + [item]
}

/// A function button armed for palettes and playback handles (UI-16, PAL-29, PBK-38); the next
/// palette or handle tap uses it. Release, Options and Latch only mean something on handles.
enum PaletteFunction: String {
    case update = "Update", edit = "Edit", include = "Include", copy = "Copy", move = "Move", delete = "Delete", legend = "Set Legend"
    case release = "Release", options = "Options", latch = "Latch", unfold = "Unfold"
}

/// What a tap can land on while Record or a function is armed (UI-42).
/// `fixtureButton`: a fixture's own tile in the Fixtures window (UI-77: Move takes it); `fixture` is any other place a fixture is tapped.
enum ArmedTarget { case group, fixture, fixtureButton, cell, palette, handle, cue, effectCell, activeRow }

/// CUE-62: Record stays armed while a list or chase is built; the handle is known after its first tap.
struct Building: Equatable {
    let kind: String   // "Cues" or "Chase"
    var page: Int?
    var slot: Int?
}

/// A used handle tapped while Record is armed (PBK-38): the softkeys ask how to record onto it.
struct UsedHandle: Equatable {
    let page: Int
    let slot: Int
    let playback: Int
}

/// The playback whose legend editor is open (PBK-38).
struct PlaybackRef: Identifiable {
    let id: Int
}

/// The page whose legend editor is open (PBK-38).
struct PageRef: Identifiable {
    let number: Int
    var id: Int { number }
}

/// The group whose legend editor is open (PRG-94).
struct GroupRef: Identifiable {
    let number: Int
    var id: Int { number }
}

/// A used cell tapped while Record is armed (PAL-29): the softkeys ask how to record onto it.
struct UsedCell: Equatable {
    let window: String
    let handle: Int
    let number: Int
}

/// The palette whose legend editor is open.
struct PaletteRef: Identifiable {
    let number: Int
    var id: Int { number }
}

/// A cue of a cue list (CUE-43): what the Cue softkeys, Record on a row, the Cue view and the cue
/// legend editor act on.
struct CueRef: Equatable, Identifiable {
    let playback: Int
    let cue: Double
    var id: String { "\(playback)/\(cue)" }
}

/// What was last right-clicked in the Cue view (CUE-54, 59, 60): what Remove takes out.
enum CuePick: Equatable {
    case value(fixture: Int, cell: Int?, attribute: String?)   // attribute nil = the whole item (CUE-60)
    case effect(entry: Int, name: String)
    case dormant(fixture: Int, cell: Int?, attribute: String)   // CUE-61: a value that is off
}

/// UI-51: cues (list order) selected in one time column; `column` is the `cue.times` key, `anchor` the Shift-tap start.
struct TimeCells: Equatable {
    var playback: Int
    var column: String
    var title: String
    var cues: [Double]
    var anchor: Double
}

/// UI-only state shared by the zones. None of this reaches the engine.
@MainActor
final class UIState: ObservableObject {
    enum Screen { case patch, views, output, control, show, remote, network, assistant, options, easy }

    @Published var workspace = UserDefaults.standard.integer(forKey: "workspace") {   // launch arg -workspace n (UI-70's app-cpu.sh --plan)
        didSet { if workspace != oldValue { planEdit = nil; planExpand = nil } }   // PLN-13, PLN-25: Edit and Expand end when the workspace is left
    }
    /// PLN-13: the name of the workspace whose Plan is in Edit.
    @Published var planEdit: String?
    /// FX-68: the Looks window's Add layer switch; off when the Shapes workspace closes.
    @Published var addLayer = false
    /// FX-75: the step the Effect editor's strip and the Update step key act on (clamp where used).
    @Published var selectedStep: Int?
    /// PLN-29: Edit of the Plan window, apart from the Fixtures Plan's; ends when that window closes, not with the workspace.
    @Published var planWindowEdit = false
    /// PLN-25: the name of the workspace whose Plan takes the whole window grid.
    @Published var planExpand: String?
    /// UI-86: what softkeys A...G show now (nil = empty or disabled); set by the Softkeys view, read by the Console menu.
    @Published var softkeyNames: [String?] = []
    /// UI-86: ⌥1...⌥7 and the menu press a softkey through the view that holds its context.
    let softkeyPress = PassthroughSubject<Int, Never>()
    /// UI-39: the Messages sheet.
    @Published var messagesOpen = false
    /// LNK-13: the Connect to a Mac sheet, and the address it opens with (nil = empty).
    @Published var linkOpen = false
    var linkPrefill: String?
    /// UI-103: the MVR the plan sheet is about; the sheet opens when its plan arrives.
    @Published var mvrFile: URL?
    @Published var mvrOpen = false
    /// UI-90: the question before Blind is left with values in the programmer.
    @Published var blindLeave: BlindLeave?
    /// UI-38: the Lock prompt, and the digits typed into it or into the cover.
    @Published var lockPrompt = false
    @Published var lockCode = ""
    /// UI-85: the prompt's "Save as this console's code" box; off each time it opens.
    @Published var lockSave = false
    /// UI-38: Enter on the prompt locks, on the cover unlocks; the engine judges the code.
    func enterLockCode(_ engine: EngineClient) {
        if !engine.locked && lockSave { engine.saveLockCode(lockCode) }   // UI-85
        engine.setLock(!engine.locked, code: lockCode)
        lockCode = ""; lockPrompt = false
    }
    /// UI-48: the Lock softkey and the status-bar Lock button (⌘L) both open the prompt; Learn ends first.
    func openLockPrompt(_ engine: EngineClient) {
        if learnMode { setLearnMode(false, engine) }
        lockCode = ""; lockSave = false; lockPrompt = true
    }
    /// EZY-09: the app is in Easy mode (a state of this app only; output and playbacks are never touched by it).
    @Published var easy = false { didSet { AppDelegate.easyOn = easy } }
    /// EZY-10: the launch chooser, and whether the launch choice was made (once, after the first snapshot).
    @Published var easyChoose = false
    var easyLaunchDone = false
    /// EZY-13: the Leave Easy prompt and the digits typed into it.
    @Published var easyLeaving = false
    @Published var easyCode = ""
    /// EZY-10: the choice kept per Mac for the chooser's default (Return).
    static let easyChoiceKey = "easyChoice"
    /// EZY-10, EZY-12: enters Easy; open modes end, nothing else (output and playbacks stay as they are).
    /// FIX-83: only the launch (`atLaunch`, EZY-10/EZY-11) may enter while the engine is locked; the lock cover then covers
    /// Easy (EZY-15), so a crash or restart never leaves the volunteer the full console after the unlock. Every other caller is refused while locked.
    func enterEasy(_ engine: EngineClient, line: TokenLine, atLaunch: Bool = false) {
        guard engine.hasEasyView, atLaunch || !engine.locked, !easy else { return }
        line.clear(); cancelModes(); messagesOpen = false; lockPrompt = false; lockCode = ""; engine.clearMessage()
        if learnMode { setLearnMode(false, engine) }
        easyChoose = false; easyLeaving = false; easyCode = ""; easy = true
    }
    /// EZY-10: the chooser's answer is kept per Mac as the next default.
    func easyChosen(_ easy: Bool, _ engine: EngineClient, line: TokenLine) {
        UserDefaults.standard.set(easy ? "easy" : "regular", forKey: Self.easyChoiceKey)
        easyChoose = false
        if easy { enterEasy(engine, line: line) }
    }
    /// EZY-13, EZY-15: Leave Easy opens the prompt; a show without a view leaves at once.
    func leaveEasy(_ engine: EngineClient) {
        if engine.hasEasyView { easyCode = ""; easyLeaving = true } else { easy = false }
    }
    /// EZY-13: Enter on the prompt; the engine judges the code and answers `easy.leave` when it is right.
    func enterEasyCode(_ engine: EngineClient) {
        engine.easyLeave(code: engine.easy.hasCode ? easyCode : nil)
        easyCode = ""
    }
    /// A full screen (Patch UI-10, Show SHW-17, Playback Options PBK-39) replaces the grid, side column and attribute bar;
    /// nil = the workspace windows. The screens exclude each other.
    /// UI-45: opening a screen disarms Record and every function, as hiding the keys must not leave one live.
    @Published var screen: Screen? = UserDefaults.standard.string(forKey: "screen") == "views" ? .views : nil { didSet { if screen != nil { cancelModes() } } }
    /// UI-75: the first range of an armed Swap addresses; a new selection and Confirm send it.
    @Published var patchSwapFrom: [Int]?
    /// UI-44: any armed mode or open menu that Esc cancels first.
    var modesOpen: Bool { patchSwapFrom != nil || recordArmed || function != nil || cueMenu != nil || cueRemoveConfirm || paletteMenu || selectionMenu != nil || alignOpen }   // PRG-116: Esc closes Align
    /// UI-44: Esc just left a text field, so a field that commits on losing focus restores instead.
    var fieldEscaped = false
    /// Record armed with the Record function button (UI-16); the next group or palette tap records.
    /// Disarming forgets the record choices below (they hold for one record only, PAL-29).
    @Published var recordArmed = false { didSet { if recordArmed { timeCells = nil; storedMark = nil } else { resetRecord() } } }
    /// Record + tap on a used cell: waiting for Replace / Merge / Quick Merge (PAL-06).
    @Published var usedCell: UsedCell? { didSet { if usedCell != nil { usedCue = nil; usedGroup = nil } } }
    /// Record + tap on a used handle: waiting for Replace / Merge (PBK-38).
    @Published var usedHandle: UsedHandle? { didSet { if usedHandle != nil { usedCue = nil; usedGroup = nil } } }
    /// CUE-62: Create List / Create Chase; cleared with the rest of Record (resetRecord), so Exit, Esc and a screen end it.
    @Published var building: Building?
    /// CUE-62: Record's tap on a group, palette or the command line; while building those do their normal action.
    var recordTargets: Bool { recordArmed && building == nil }
    /// Record + tap on a used group: waiting for Replace / Merge (PRG-97).
    @Published var usedGroup: Int?
    /// Record choices for this record only (PAL-29); nil = the window's mask / the engine's setting.
    @Published var recordMask: Set<String>?
    @Published var recordBy: String?
    @Published var recordAs = "Auto"
    /// The Mask softkeys (IPCGBES toggles) are showing instead of the Record softkeys.
    @Published var maskMenu = false
    /// Update, Include, Copy, Move, Delete or Set Legend armed (PAL-29).
    @Published var function: PaletteFunction? { didSet { if function != nil { timeCells = nil } } }
    /// UI-29: fixtures (ids) whose cells show in the Fixtures window. View state only.
    @Published var unfolded = Set<Int>()
    /// UI-64: what Copy, Move and Delete have picked: playback ids, palette numbers or group numbers in tap order (the last is the ⇧ anchor).
    @Published var pickKind: PickKind?
    @Published var picks: [Int] = []
    /// UI-77: the fixture (id) Move has taken in the Fixtures window.
    @Published var moveFixture: Int?
    /// UI-66: the page picked while Release is armed; the softkeys then offer the page scopes.
    @Published var releasePage: Int?
    /// UI-64: the cue rows picked for Delete in the Cue list window.
    @Published var cuePicks: [Double] = []
    /// UI-64: Bunch up as last used (kept over cancelModes); Swap if required is off when armed.
    @Published var bunchUp = false
    @Published var swapIfRequired = false
    /// UI-65: Menu latch keeps Copy, Move or Delete armed after each action; not saved.
    @Published var menuLatch = false
    private var answerPending = false
    @Published var legendEditing: PaletteRef?
    /// UI-57: the fixture whose info sheet is open.
    @Published var fixtureInfo: FixtureRef?
    @Published var playbackLegendEditing: PlaybackRef?
    @Published var pageLegendEditing: PageRef?
    @Published var groupLegendEditing: GroupRef?
    /// The handle last tapped (a playback id): the Playback Options and Edit Times softkeys open it.
    @Published var lastHandle: Int?
    /// The playback shown on the Playback Options screen and its tab (PBK-39).
    @Published var optionsFor: Int?
    @Published var optionsTab = PlaybackOptionsTab.fader
    /// Cue lists (CUE-43..45, 54): the row a right-click opened the Cue softkeys on, Delete waiting
    /// for its confirmation on softkey A, the row tapped while Record is armed, this record's update
    /// mode (nil = the setting) and a master record armed ("Bpm" / "Rate" / "Size" / "Group").
    @Published var cueMenu: CueRef?
    @Published var cueDelete = false
    /// CUE-69: the list or chase a Copy or Move of picked cues goes to; nil = the list they are in.
    @Published var cueBlockTarget: Int?
    @Published var usedCue: CueRef? { didSet { if usedCue != nil { usedGroup = nil } } }
    @Published var updateMode: String?
    /// PBK-49: the Update softkeys; playback keys ("id/cue") unticked, palettes ticked, the softkey page.
    @Published var updateOff = Set<String>()
    @Published var updateOn = Set<Int>()
    @Published var updatePage = 0
    @Published var recordMaster: String?
    /// The group picked for a Group master record (GRM-15), waiting for an empty handle.
    @Published var recordMasterGroup: Int?
    /// The Cue view shown in place of the Cue list window, the hard value last right-clicked in it
    /// and Remove waiting for its confirmation.
    @Published var cueView: CueRef?
    /// UI-51: the Cue list window shows the timing columns; the cells selected in one column of them.
    @Published var cueTimesView = false
    /// UI-53: the memory (one-cue playback) the Cue list window shows in place of the connected list.
    @Published var cueMemory: Int?
    /// UI-53: the memory shown, while it still is one (deleted or appended into a list, it stops showing).
    func liveCueMemory(_ engine: EngineClient) -> PlaybackInfo? {
        cueMemory.flatMap { engine.playback($0) }.flatMap { $0.isMemory ? $0 : nil }
    }
    /// UI-53: leave the memory, and its Cue view with it.
    func endCueMemory() {
        if cueMemory != nil, cueView?.playback == cueMemory { cueView = nil; cueValue = nil; cueRemoveConfirm = false }
        cueMemory = nil
    }
    @Published var timeCells: TimeCells?
    @Published var cueValue: CuePick?
    @Published var cueRemoveConfirm = false
    @Published var cueLegendEditing: CueRef?
    /// PBK-54: what the last record may have created (page, slot, the cue numbers there before); the Legend softkey opens its editor.
    @Published var storedMark: (page: Int, slot: Int, before: Set<Double>)?
    /// The cue the Times tab opens on (Edit Times on a row).
    @Published var optionsCue: Double?
    /// Set Overlap (PAL-29): the overlap in % for the next palette tap only.
    @Published var pendingOverlap: Double?
    /// CTL-42: Learn mode. A click on a fader, handle button, Go block key, page button, GM or
    /// programmer key arms `control.learn` for that control's action instead of using it.
    @Published var learnMode = false
    /// The Palette softkeys (PAL-29): opened by the Palette key on an empty line, they stay open
    /// until Cancel, Exit or another context is chosen.
    @Published var paletteMenu = false
    /// UI-33: the Selection sub-context on show, "Order" or "Pattern"; nil = Selection itself.
    @Published var selectionMenu: String?
    /// PRG-116: the Align panel is open while `alignOpen`; `alignFrom` is the tapped source (nil until tapped).
    /// The choices below outlive the panel until the app quits.
    @Published var alignOpen = false
    @Published var alignFrom: AlignSource?
    @Published var alignGroups: Set<String> = ["I", "P", "C", "G", "B", "E", "S"]
    @Published var alignAll = false
    @Published var alignSpread = false
    @Published var alignValues = false
    func openAlign() { cancelModes(); alignOpen = true }

    /// Wraps a control's click: in Learn mode it arms Learn for `action` (nil: this control has none, so
    /// it runs), else it runs. The mode stays on after `Learned: …`.
    func learnOrRun(_ action: String?, _ engine: EngineClient, run: () -> Void) {
        guard learnMode, let action else { return run() }
        engine.controlLearn(action)
        engine.say("Move a control for \(action) … (Esc cancels)")
    }

    func setLearnMode(_ on: Bool, _ engine: EngineClient) {
        learnMode = on
        if !on { engine.controlLearnCancel(); engine.clearMessage() }
    }

    func resetRecord() {
        usedCell = nil; usedHandle = nil; usedGroup = nil; recordMask = nil; recordBy = nil; recordAs = "Auto"; maskMenu = false
        usedCue = nil; updateMode = nil; recordMaster = nil; recordMasterGroup = nil; building = nil
    }

    /// UI-42: the one table. nil = the tap may go on (allowed, or nothing armed); else the message that
    /// names where the armed Record or function works.
    func refusal(on target: ArmedTarget) -> String? {
        if recordArmed, let b = building {
            // CUE-62: only a handle stores; a cue row is refused, everything else does its normal action.
            guard target == .cue || target == .activeRow else { return nil }
            let at = b.slot.map { " \(b.page ?? 0).\($0)" } ?? ""
            return "Building\(at): tap a handle, Exit ends."
        }
        if recordArmed {
            let ok: [ArmedTarget] = [.group, .palette, .handle, .cue]
            return ok.contains(target) ? nil : "Record: tap a group, palette, cue or handle."
        }
        guard let function else { return nil }
        let name = function.rawValue
        if function == .latch { return "Latch: press Flash on a handle." }
        if function == .release, target == .activeRow { return nil }
        let places: [ArmedTarget]
        switch function {
        case .update: places = [.palette, .handle, .cue]
        case .edit: places = [.palette]   // UI-91
        case .include: places = [.palette, .handle, .cue]
        case .copy, .delete, .legend: places = [.group, .palette, .handle, .cue]
        case .move: places = [.group, .palette, .handle, .cue, .fixtureButton]   // UI-77
        case .options: places = [.handle, .cue]
        case .release: places = [.handle]
        case .unfold: places = [.fixture, .handle]   // UI-98: a cue list or chase
        case .latch: places = []
        }
        if places.contains(target) { return nil }
        if target == .cell, function == .move { return "Move: tap the fixture's own button." }
        if target == .fixture || target == .fixtureButton || target == .cell, [.delete, .copy, .move, .legend].contains(function) {
            return "\(name): fixtures are changed on the Patch screen."
        }
        if target == .effectCell, places.contains(.palette) { return "\(name): tap the palette in its own window." }
        let names: [ArmedTarget: String] = [.group: "groups", .fixture: "fixtures", .palette: "palettes", .handle: "playback handles", .cue: "cues"]
        let list = places.compactMap { names[$0] }
        let joined = list.count > 1 ? list.dropLast().joined(separator: ", ") + " and " + list[list.count - 1] : list.joined()
        let hint = function == .update && target == .group ? " To add to a group: Record, then Merge." : ""
        return "\(name) works on \(joined).\(hint)"
    }

    /// UI-42: true when the tap on `target` may go on. A refusal is said and nothing else happens. An allowed
    /// tap off a cue closes the Cue softkeys, which win over the function softkeys in the side column.
    func armedAllows(_ target: ArmedTarget, _ engine: EngineClient) -> Bool {
        if let message = refusal(on: target) {
            engine.say(message)
            return false
        }
        // CUE-69: a handle tap while cues wait for Copy or Move picks the target list, so the picks stay.
        if (recordArmed || function != nil), target != .cue, !(target == .handle && cueBlockPicking) {
            cueMenu = nil; cueDelete = false; cuePicks = []; cueBlockTarget = nil
        }
        return true
    }

    /// CUE-69: Copy or Move is armed and cue rows are picked.
    var cueBlockPicking: Bool { (function == .copy || function == .move) && cueMenu != nil && !cuePicks.isEmpty }

    /// CUE-69: sends the picked cues to `to` (nil = End); done like Delete's picks, kept when the engine refuses.
    func sendCueBlock(_ engine: EngineClient, to: Double?) {
        guard cueBlockPicking, let ref = cueMenu, let f = function else { return }
        let cues = cuePicks, target = cueBlockTarget
        sendPicks(engine) {
            if f == .copy { engine.copyCues(ref.playback, cues: cues, to: to, target: target) }
            else { engine.moveCues(ref.playback, cues: cues, to: to, target: target) }
        }
    }

    func isPicked(_ kind: PickKind, _ item: Int) -> Bool { pickKind == kind && picks.contains(item) }
    var layoutWire: String { bunchUp ? "bunch" : "retain" }

    /// UI-64: the page all picked playbacks are stored on, nil when they differ.
    func pickedPage(_ engine: EngineClient) -> Int? {
        let pages = Set(picks.compactMap { engine.playback($0)?.stored.page })
        return pages.count == 1 ? pages.first : nil
    }

    /// PBK-53: "page 2 Pasen" when the picks are every playback of their page (legend left out when empty), else nil.
    func wholePagePhrase(_ engine: EngineClient) -> String? {
        guard let page = pickedPage(engine) else { return nil }
        let all = engine.playbacks.filter { $0.stored.page == page }
        guard all.count == Set(picks).count else { return nil }
        let legend = engine.pages.first { $0.number == page }?.legend ?? ""
        return legend.isEmpty ? "page \(page)" : "page \(page) \(legend)"
    }

    /// UI-64: a tap with Copy, Move or Delete armed. ⇧ extends the picks over `order`, ⌘ adds or drops one; a plain tap on
    /// Copy / Move with picks is the target. The engine decides what the target may be.
    func pickTap(_ kind: PickKind, item: Int?, order: @autoclosure () -> [Int]) -> PickTap {
        let flags = NSApp.currentEvent?.modifierFlags ?? []
        let shift = flags.contains(.shift), command = flags.contains(.command)
        if pickKind == kind, !picks.isEmpty {
            if shift || command {
                guard let item else { return .empty }
                picks = extended(picks, with: item, in: order(), range: shift)
                if picks.isEmpty { pickKind = nil }
                return .picked
            }
            if function == .copy || function == .move { return .target }
        }
        guard let item else { return .empty }
        pickKind = kind; picks = [item]
        return .picked
    }

    /// UI-64: the All softkey: every used item on the page (handles) or in the window (palettes) of the first pick; every group.
    func pickAll(_ engine: EngineClient) {
        guard let first = picks.first, let kind = pickKind else { return }
        switch kind {
        case .handle:
            guard let page = engine.playback(first)?.stored.page else { return }
            picks = engine.playbacks.filter { $0.stored.page == page }.sorted { $0.stored.slot < $1.stored.slot }.map(\.id)
        case .palette:
            guard let window = engine.palettes.first(where: { $0.number == first })?.window else { return }
            picks = engine.palettes.filter { $0.window == window }.sorted { $0.handle < $1.handle }.map(\.number)
        case .group:
            picks = engine.groups.map(\.id).sorted()
        }
        engine.sayPicks(self)
    }

    /// UI-64: sends the picks; done when the engine stays silent for 250 ms, kept when it refuses.
    func sendPicks(_ engine: EngineClient, _ send: () -> Void) {
        guard !answerPending else { return }   // a double tap sends once
        answerPending = true
        let sent = function, before = engine.refusals
        send()
        // ponytail: the engine has no ack; a refusal is a warning within one tick, so 250 ms of silence means done. A later refusal only drops the picks. An IPC reply id if that ever matters.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [weak self] in
            guard let self else { return }
            self.answerPending = false
            if engine.refusals == before, self.function == sent { self.endAction(engine) }
        }
    }

    /// UI-65: an action is done: Menu latch keeps Copy, Move or Delete armed with the picks cleared, else everything disarms.
    func endAction(_ engine: EngineClient) {
        if menuLatch, let f = function, [.copy, .move, .delete].contains(f) {
            picks = []; pickKind = nil; cuePicks = []; cueMenu = nil; cueDelete = false; cueBlockTarget = nil; moveFixture = nil
            engine.say("Menu latch: \(f.rawValue) stays armed, tap the next item.")
        } else {
            cancelModes()
        }
    }

    /// UI-46: the one place a waiting Delete is confirmed (softkey A and Enter). false = nothing was waiting.
    @discardableResult
    func confirmDelete(_ engine: EngineClient) -> Bool {
        if cueDelete, let ref = cueMenu {
            let cues = cuePicks.isEmpty ? [ref.cue] : cuePicks
            sendPicks(engine) { engine.deleteCues(ref.playback, cues: cues) }
        } else if function == .delete, let kind = pickKind, !picks.isEmpty {
            let picks = picks
            sendPicks(engine) {
                switch kind {
                case .handle: engine.deletePlaybacks(picks)
                case .palette: engine.deletePalettes(picks)
                case .group: engine.deleteGroups(picks)
                }
            }
        } else {
            return false
        }
        return true
    }

    /// PRG-94: a function the Groups window answers to.
    var groupFunctionArmed: Bool {
        function == .delete || function == .copy || function == .move || function == .legend
    }

    /// UI-51: the selected time cells while the Times view is the one on show.
    func liveTimeCells(_ engine: EngineClient) -> TimeCells? {
        guard let cells = timeCells, screen == nil, cueView == nil, cells.playback == engine.connected, engine.connectedList?.isChase != true,
              Workspace.all[safe: workspace]?.windows.contains(.cues) == true else { return nil }
        return cells
    }
    /// UI-51: Set (a number) or As In (NSNull) on the selected cells: one `cue.times` (IPC-56).
    func setTimes(_ engine: EngineClient, _ value: Any) {
        guard let cells = liveTimeCells(engine) else { return }
        engine.setCueTimes(cells.playback, cues: cells.cues, [cells.column: value])
    }

    /// Disarms Record and every palette function.
    func cancelModes() {
        storedMark = nil
        patchSwapFrom = nil
        recordArmed = false
        function = nil; pickKind = nil; picks = []; moveFixture = nil; cuePicks = []; swapIfRequired = false; releasePage = nil
        cueMenu = nil; cueDelete = false; cueBlockTarget = nil; cueRemoveConfirm = false
        paletteMenu = false
        selectionMenu = nil
        alignOpen = false; alignFrom = nil
        recordMask = nil; maskMenu = false
        updateOff = []; updateOn = []; updatePage = 0
    }

    /// PBK-49: Store on the Update softkeys sends the ticked targets.
    func updateStore(_ engine: EngineClient) {
        let targets = engine.updateTargets
        let playbacks = (targets?.playbacks ?? []).filter { !updateOff.contains("\($0.id)/\($0.cue)") }.map { ($0.id, $0.cue) }
        let palettes = (targets?.palettes ?? []).filter(updateOn.contains)
        if playbacks.isEmpty && palettes.isEmpty {
            engine.say("Update: no targets; tap a palette, playback handle or cue.")
            return
        }
        engine.update(playbacks: playbacks, palettes: palettes)
        cancelModes()
    }

    /// PBK-39: open the Playback Options screen on a playback.
    func openOptions(_ playback: Int, tab: PlaybackOptionsTab = .fader, cue: Double? = nil) {
        optionsFor = playback
        optionsCue = cue
        optionsTab = tab
        screen = .options
    }

    /// A function button: arms it (disarming the others), or disarms it when it is the armed one.
    func arm(_ f: PaletteFunction) {
        let on = function != f
        cancelModes()
        if on { function = f }
    }

    /// The Record choices as the command wants them: console order.
    var orderedRecordMask: [String]? {
        recordMask.map { mask in attributeGroupOrder.filter(mask.contains) }
    }

    /// Rail entries and the workspace keys (F1–F5, ⌘1–⌘5) all come here.
    func show(workspace index: Int) {
        workspace = index
        screen = nil
        selectionMenu = nil   // UI-33a: an open Order/Pattern would otherwise hide the Shapes softkeys
    }
}

/// Applies the app's own theme (UI-02), then lays out the zones.
struct MainScreen: View {
    @AppStorage("dayTheme") private var day = false
    @AppStorage("consoleMode") private var console = true
    @EnvironmentObject private var ui: UIState
    var body: some View {
        Frame()
            .environment(\.theme, day ? .day : .dark)
            .preferredColorScheme(day ? .light : .dark)   // native controls follow the app, not macOS
            .background(WindowConfigurator(console: console || ui.easy, easy: ui.easy))   // EZY-12: Easy is full screen whatever the toggle says
    }
}

private struct Frame: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var ui: UIState
    @EnvironmentObject private var line: TokenLine
    @EnvironmentObject private var engine: EngineClient
    @Environment(\.openWindow) private var openWindow
    @AppStorage("keypadVisible") private var keypad = true
    @AppStorage("dayTheme") private var day = false
    @State private var keyMonitor: Any?

    var body: some View {
        GeometryReader { geo in
            Group {
            if ui.easy {
                EasyScreen()   // EZY-09: fills the window; the Regular tree is not built, so it costs nothing (EZY-17)
            } else {
            VStack(spacing: 0) {
                StatusBar().frame(height: 26)
                    .allowsHitTesting(!engine.locked)   // UI-38: readable (`.disabled` would dim the dots), not clickable
                HLine()
                Group {
                    // UI-94: one row for both cases, so Workspaces keeps its identity under a full screen
                    // and each window keeps its view state; it is hidden as a hidden workspace is (UI-81, UI-86).
                    HStack(spacing: 0) {
                        Rail().frame(width: 78)
                        VLine()
                        VStack(spacing: 0) {
                        AssistantBanner()   // AST-08: above every workspace and screen
                        ZStack {
                            HStack(spacing: 0) {
                                Workspaces(hidden: ui.screen != nil)
                                if ui.screen == nil {
                                    VLine()
                                    SideColumn(showKeypad: keypad, narrow: geo.size.width < 1440)
                                }
                            }
                            if let screen = ui.screen {
                                Group {
                                    switch screen {
                                    case .patch: PatchView()
                                    case .views: ViewsScreen()
                                    case .output: OutputView()
                                    case .control: ControlView()
                                    case .show: ShowView()
                                    case .remote: RemoteView()
                                    case .network: NetworkView()
                                    case .assistant: AssistantView()
                                    case .options: PlaybackOptionsView()
                                    case .easy: EasyEditor()
                                    }
                                }
                                .frame(maxWidth: .infinity, maxHeight: .infinity)
                            }
                        }
                        }
                    }
                    .frame(minHeight: 0, maxHeight: .infinity).clipped()   // UI-63: the row takes what is left; it never pushes the zones below off screen
                    if ui.screen == nil {
                        HLine()
                        AttributeBar().frame(height: 96)
                    }
                    HLine()
                    PlaybackArea().frame(height: 232)
                }
                .disabled(engine.locked)   // UI-38: workspaces and shortcuts stop under the cover
                .accessibilityHidden(engine.locked)
            }
            }
            }
            .disabled(ui.easyChoose).accessibilityHidden(ui.easyChoose)   // EZY-10: nothing under the chooser is pressed, not even by accessibility
            .overlay(alignment: .bottomLeading) { if ui.alignOpen { AlignPanel().padding(.leading, 86).padding(.bottom, 336) } }   // PRG-116: non-modal, above the attribute bar, clear of softkeys and Undo
            .overlay { if engine.blind { Rectangle().strokeBorder(t.violet, lineWidth: 3).allowsHitTesting(false) } }   // UI-90
            .overlay { if ui.easyChoose { EasyChooser() } }   // EZY-10: under the lock cover
            .overlay { if engine.locked { LockCover().padding(.top, ui.easy ? 0 : 27) } }   // status bar + hairline stay visible; EZY-15: Easy has no bar to keep
        }
        .background(t.bg)
        .foregroundStyle(t.fg)
        .onChange(of: ui.workspace) { _, _ in engine.endNotice() }   // UI-80
        .onChange(of: ui.screen) { _, _ in engine.endNotice() }
        // FX-17, FX-36: the effect wheels are on exactly while the Shapes workspace shows.
        .onChange(of: ui.screen == nil && ui.workspace == Workspace.shapes && !ui.easy) { _, on in
            engine.setEffectWheels(on)
            if !on { ui.addLayer = false }   // FX-68
        }
        .overlay { if ui.learnMode { Rectangle().strokeBorder(t.amber, lineWidth: 2).allowsHitTesting(false) } }   // CTL-42
        .sheet(item: $ui.legendEditing, onDismiss: { ui.cancelModes() }) { ref in
            LegendEditor(number: ref.number)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.playbackLegendEditing, onDismiss: { ui.cancelModes() }) { ref in
            PlaybackLegendEditor(id: ref.id)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.pageLegendEditing, onDismiss: { ui.cancelModes() }) { ref in
            PageLegendEditor(page: ref.number)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.groupLegendEditing, onDismiss: { ui.cancelModes() }) { ref in
            GroupLegendEditor(group: ref.number)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.cueLegendEditing, onDismiss: { ui.cancelModes() }) { ref in
            CueLegendEditor(ref: ref)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.fixtureInfo) { ref in
            FixtureInfoSheet(id: ref.id)
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .navigationTitle(engine.linkConsole.map { "CMDMX — On \($0.name)" } ?? "CMDMX")   // LNK-13
        .onChange(of: engine.linkNeedsPassword, initial: true) { _, need in   // LNK-14: no password in the Keychain
            if need { ui.linkPrefill = engine.linkConsole?.account; ui.linkOpen = true }
        }
        .sheet(isPresented: $ui.linkOpen) {
            ConnectSheet(prefill: ui.linkPrefill)
                .environmentObject(engine)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .onChange(of: engine.mvrPlan) { _, plan in if plan != nil && ui.mvrFile != nil { ui.mvrOpen = true } }   // UI-103
        .sheet(isPresented: $ui.mvrOpen, onDismiss: { ui.mvrFile = nil }) {
            if let file = ui.mvrFile {
                MvrImportSheet(file: file)
                    .environmentObject(engine)
                    .environment(\.theme, t)
                    .preferredColorScheme(day ? .light : .dark)
            }
        }
        .sheet(isPresented: $ui.messagesOpen) {
            MessagesSheet()
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $ui.blindLeave) { ask in
            BlindLeaveSheet(ask: ask)
                .environmentObject(engine).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(item: $engine.onStageAsk) { ask in
            OnStageSheet(ask: ask)
                .environmentObject(engine)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(isPresented: $ui.lockPrompt) {
            LockPrompt()
                .environmentObject(engine).environmentObject(engine.livePlaybacks).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .sheet(isPresented: $ui.easyLeaving, onDismiss: { ui.easyCode = "" }) {   // EZY-13
            EasyLeavePrompt()
                .environmentObject(engine).environmentObject(ui)
                .environment(\.theme, t)
                .preferredColorScheme(day ? .light : .dark)
        }
        .onReceive(engine.easyLeft) { ui.easyLeaving = false; ui.easyCode = ""; ui.easy = false }   // EZY-13: Regular returns as it was
        // EZY-10: once, after the first snapshot (not on a reconnect or a show switch): `--easy` opens Easy, else the chooser asks.
        .onChange(of: engine.connection, initial: true) { _, now in
            guard now == .online, !ui.easyLaunchDone else { return }
            ui.easyLaunchDone = true
            guard engine.hasEasyView else { return }
            // EZY-11: "always start in Easy" on this Mac skips the chooser like --easy.
            if CommandLine.arguments.contains("--easy") || UserDefaults.standard.bool(forKey: "easyAlwaysStart") { ui.enterEasy(engine, line: line, atLaunch: true) } else { ui.easyChoose = true }
        }
        // UI-38: locking takes the console's open modes with it; Learn ends in the Lock softkey (the engine refuses commands while locked).
        .onChange(of: engine.locked) { _, on in
            ui.lockPrompt = false; ui.lockCode = ""; ui.easyLeaving = false; ui.easyCode = ""   // EZY-15
            guard on else { return }
            line.clear(); ui.cancelModes(); ui.messagesOpen = false; engine.clearMessage()
            if ui.learnMode { ui.setLearnMode(false, engine) }
        }
        // UI-50: a message said because a function was armed goes when the arming ends (Esc, Exit, a screen, a job done).
        .onChange(of: ui.modesOpen) { _, open in if !open { engine.endArmedMessage() } }
        // UI-84: surfaces follow what is armed, and their keys come in here.
        .onChange(of: SurfaceKeys.armedName(ui)) { _, name in engine.surfaceArmed(name) }
        .onReceive(engine.surfaceEvents) { SurfaceKeys.handle($0, ui: ui, line: line, engine: engine) }
        .onAppear {
            // PLN-30: the Plan window was open when the app last ran.
            if UserDefaults.standard.bool(forKey: "planWindowOpen") { openWindow(id: "plan") }
            if UserDefaults.standard.bool(forKey: "composerWindowOpen") { openWindow(id: "composer") }   // ZON-18
            if UserDefaults.standard.bool(forKey: "mediaWindowOpen") { openWindow(id: "media") }   // MED-09: app-cpu.sh --media
            engine.isArmed = { [ui] in MainActor.assumeIsolated { ui.modesOpen } }
            engine.onStore = { [ui] page, slot, before in MainActor.assumeIsolated { ui.storedMark = (page, slot, before) } }
            // Mac keys (UI-19): the monitor stays installed; the handler checks the Keys toggle.
            keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [ui, line, engine] event in
                MainActor.assumeIsolated { MacKeys.handle(event, ui: ui, line: line, engine: engine) } ? nil : event
            }
        }
        .onDisappear { keyMonitor.map(NSEvent.removeMonitor) }
    }
}

/// All five workspaces stay alive, only one is visible: switching never rebuilds a window, so each
/// keeps its scroll position (UI-08). `.accessibilityHidden` alone leaves the children of a hidden
/// workspace in the macOS accessibility tree, so `.accessibilityElement(children: .ignore)` removes them (UI-81, IDEA-38).
/// Under a full screen (`hidden`) all five are hidden the same way but stay built, so a visit keeps their view state (UI-94).
private struct Workspaces: View {
    @EnvironmentObject private var ui: UIState
    let hidden: Bool

    var body: some View {
        ZStack {
            ForEach(Array(Workspace.all.enumerated()), id: \.offset) { index, workspace in
                let visible = index == ui.workspace && !hidden
                WindowGrid(workspace: workspace)
                    .opacity(visible ? 1 : 0)
                    .allowsHitTesting(visible)
                    // UI-86: a text field in a hidden workspace (Fixtures' Find) must not hold the keyboard, or Keys
                    // and the ⌥ keys type into it; disabled, it can neither take focus at launch nor keep it.
                    .disabled(!visible)
                    .accessibilityElement(children: visible ? .contain : .ignore)
                    .accessibilityHidden(!visible)
            }
        }
    }
}

// MARK: - Status bar (UI-06)

/// UI-56, UI-69: the GRP tag apart from the status bar, so a live delta redraws only it.
private struct HoldingTag: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient
    @EnvironmentObject private var livePlaybacks: LivePlaybacks

    var body: some View {
        if !engine.holdingMasters.isEmpty {
            Button { engine.say(engine.holdingMasters.map(engine.holdingText).joined(separator: " · ")) } label: {
                Text("GRP").font(Typo.ui(11, .semibold)).foregroundStyle(t.amber)
                    .padding(.horizontal, 7).padding(.vertical, 2)
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.amber, lineWidth: 1))
            }
            .buttonStyle(.plain)
            .help("A group master holds its group: click to see which")
        }
    }
}

struct StatusBar: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient
    @AppStorage("dayTheme") private var day = false
    @AppStorage("consoleMode") private var console = true
    @AppStorage("keypadVisible") private var keypad = true
    @AppStorage("keysLive") private var keys = false
    @EnvironmentObject private var ui: UIState
    @EnvironmentObject private var line: TokenLine
    @ObservedObject private var daemon = DaemonLauncher.shared

    static let clock: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm:ss"
        return f
    }()

    /// CTL-43: one dot for the enabled control devices and OSC, coloured by the worst state.
    @ViewBuilder private var controlDot: some View {
        let c = engine.control
        let devices = c.devices.filter(\.enabled)
        if !devices.isEmpty || c.osc.enabled {
            let oscError = c.osc.enabled ? c.osc.error : nil
            let issues = devices.filter { $0.state != .ok }.map { "\($0.name): " + ($0.state == .missing ? "not connected" : $0.state.word.lowercased()) }
                + (oscError.map { ["OSC: \($0)"] } ?? [])
            let missing = devices.contains { $0.state != .ok && $0.state != .disabled }
            Button { ui.screen = .control } label: {   // UI-40
                Dot(color: oscError != nil ? t.red : missing ? t.amber : t.green, label: "Control \(devices.count + (c.osc.enabled ? 1 : 0))",
                    warn: oscError != nil || missing)
            }.buttonStyle(.plain).help(issues.joined(separator: "\n"))
        }
    }

    var body: some View {
        HStack(spacing: 14) {
            ShowLabel()

            Dot(color: engine.connection == .online ? t.green : t.fg3, label: "Engine")
            if let c = engine.linkConsole, engine.connection == .online {
                Text("On \(c.name)").foregroundStyle(Color.accentColor)   // LNK-13
            }
            if engine.connection != .online {
                Text(engine.protocolMismatch.map { "Engine speaks protocol \($0), this app speaks v\(EngineClient.protocolVersion): install the app and engine from the same release." }
                    ?? (engine.linkConsole.map { engine.linkError ?? "\($0.name) offline: retrying" })   // LNK-14
                    ?? (engine.connection == .connecting ? "Connecting to engine…" : "Engine offline — faders are not driving output"))
                    .foregroundStyle(t.amber)
                // LNK-14 (FIX-142): the way back, on the offline state itself; same as File › Use this Mac's engine.
                if engine.linkConsole != nil {
                    Button("Use this Mac's engine") { engine.useLocalEngine() }.buttonStyle(FlatButton(compact: true))
                        .help("Leave the other Mac and start this Mac's own engine (File › Use this Mac's engine)")
                }
            }
            if let note = daemon.note { Text(note).foregroundStyle(t.amber) }

            ForEach(ProtocolDot.all, id: \.0) { ProtocolDot(kind: $0.0, name: $0.1) { ui.screen = .output } }   // UI-40: a click opens the Output screen
            controlDot

            if ui.learnMode {
                BarToggle(title: "LEARN", on: true) { ui.setLearnMode(false, engine) }
                    .help("Learn mode: click a control on the main screen to bind a hardware control to it · Esc ends")
            }

            // UI-06, PBK-41: the engine's DBO.
            if engine.dbo {
                Text("DBO").font(Typo.ui(11, .semibold)).foregroundStyle(t.amber)
                    .padding(.horizontal, 7).padding(.vertical, 2)
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.amber, lineWidth: 1))
            }

            // UI-91: a palette is being edited.
            if let e = engine.editing {
                Text("EDIT \(e.number)\(e.legend.flatMap { $0.isEmpty ? nil : " " + $0 } ?? "")").font(Typo.ui(11, .semibold)).foregroundStyle(t.cyan)
                    .padding(.horizontal, 7).padding(.vertical, 2)
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.cyan, lineWidth: 1))
            }

            // UI-90: the programmer is Blind.
            if engine.blind {
                Text("BLIND").font(Typo.ui(11, .semibold)).foregroundStyle(t.violet)
                    .padding(.horizontal, 7).padding(.vertical, 2)
                    .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.violet, lineWidth: 1))
            }

            // UI-56: a group master holds its group; a click says which.
            HoldingTag()

            Spacer(minLength: 0)
            if engine.hasEasyView {   // EZY-10: absent, not disabled, without a view
                BarToggle(title: "Easy", on: false, enabled: engine.connection == .online) { ui.enterEasy(engine, line: line) }
                    .help("Easy mode: only the tiles of the Easy view · ⌘E")
            }
            BarToggle(title: "Lock", on: false, enabled: engine.connection == .online) {
                if !engine.locked { ui.openLockPrompt(engine) }   // UI-48: ⌘ chords pass the lock block
            }
            .keyboardShortcut("l", modifiers: .command)
            .help("Lock the console with a code · ⌘L")

            BarToggle(title: "Console", on: console) { console.toggle() }
                .help("Full screen, Dock and menu bar hidden, asks before quitting")
            BarToggle(title: "Keys", on: keys) { keys.toggle() }
                .help("Mac keyboard drives the keypad and the command line · ⌘1–⌘5 always switch workspaces")
            BarToggle(title: "Keypad", on: keypad) { keypad.toggle() }
                .help("Below 1440 pt the keypad takes the place of the softkeys")
            BarToggle(title: day ? "Night" : "Day", on: false) { day.toggle() }

            LayerClock(text: { Self.clock.string(from: $0) }, font: .monospacedSystemFont(ofSize: 11, weight: .regular), color: NSColor(t.fg))
        }
        .font(Typo.ui(11))
        .foregroundStyle(t.fg2)
        .lineLimit(1)
        .padding(.horizontal, 10)
        .frame(maxWidth: .infinity)
        .background(t.bg)
    }
}

/// OUT-36: one dot per protocol, counting enabled nodes only, coloured by the worst node state. `open` nil = read only (Easy, EZY-09).
struct ProtocolDot: View {
    static let all = [("artnet", "Art-Net"), ("sacn", "sACN"), ("serial", "Serial")]
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient
    let kind: String
    let name: String
    var open: (() -> Void)?

    var body: some View {
        let nodes = engine.outputs.filter { $0.kind == kind && $0.enabled }
        if !nodes.isEmpty {
            let rank: (OutputNode.State) -> Int = { [.ok: 0, .disabled: 1, .degraded: 2, .stopped: 3][$0] ?? 0 }
            let worst = nodes.map(\.state).max { rank($0) < rank($1) } ?? .ok
            let color = [OutputNode.State.ok: t.green, .disabled: t.fg3, .degraded: t.amber, .stopped: t.red][worst] ?? t.green
            let issues = nodes.filter { $0.state != .ok }.map { n in
                "\(n.label) universe \(n.line)" + (n.detail.map { ": \($0)" } ?? "")
            }
            let dot = Dot(color: color, label: "\(name) \(nodes.count)", warn: worst == .degraded || worst == .stopped)
            if let open {
                Button(action: open) { dot }.buttonStyle(.plain).help(issues.joined(separator: "\n"))
            } else {
                dot.help(issues.joined(separator: "\n"))
            }
        }
    }
}

/// SHW-16: show name and autosave age. Before the first snapshot and while offline the last known
/// name stays, greyed, and the age is hidden (it would only count up on stale data).
private struct ShowLabel: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient

    var body: some View {
        let show = engine.show
        let online = engine.connection == .online
        HStack(spacing: 8) {
            // SHW-16 (FIX-137): one line, tail ellipsis, and a minimum width so a short name like "Kerk"
            // is never squeezed to one letter; a long name still gives way before the age and dots.
            Text(show.name.isEmpty ? "—" : show.name).font(Typo.legend(Typo.body, .semibold))
                .foregroundStyle(online ? t.fg : t.fg3)
                .lineLimit(1).truncationMode(.tail)
                .frame(minWidth: 52, alignment: .leading)
            if online {
                LayerClock(text: { show.ageText(now: $0) }, font: .systemFont(ofSize: 11), color: NSColor(show.autosaveOk ? t.fg2 : t.amber))
            }
        }
    }
}

struct Dot: View {
    @Environment(\.theme) private var t
    let color: Color
    let label: String
    var warn = false
    var body: some View {
        HStack(spacing: 5) {
            Circle().fill(color).frame(width: 6, height: 6)
            Text(label).foregroundStyle(warn ? t.amber : t.fg2)
        }
    }
}

struct BarToggle: View {
    @Environment(\.theme) private var t
    let title: String
    let on: Bool
    var enabled = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Text(title).font(Typo.ui(11)).foregroundStyle(on ? t.fg : t.fg2)
                .padding(.horizontal, 7).padding(.vertical, 2)
                .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(on ? t.fg2 : t.line, lineWidth: 1))
                .opacity(enabled ? 1 : t.disabled)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!enabled)
    }
}

// MARK: - Rail (UI-07)

private struct Rail: View {
    @Environment(\.theme) private var t
    @Environment(\.openWindow) private var openWindow
    @EnvironmentObject private var ui: UIState

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {   // UI-63: scrolls when the items do not fit
            VStack(spacing: 1) {
                ForEach(Array(Workspace.all.enumerated()), id: \.offset) { index, workspace in
                    RailItem(title: workspace.name, small: "F\(index + 1)", on: ui.screen == nil && ui.workspace == index) {
                        ui.show(workspace: index)
                    }
                    // F1–F5 follow the Keys toggle (MacKeys); ⌘1–⌘5 always work (UI-19).
                    .keyboardShortcut(KeyEquivalent(Character("\(index + 1)")), modifiers: .command)
                }
                divider
                RailItem(title: "Patch", small: "screen", on: ui.screen == .patch) { ui.screen = ui.screen == .patch ? nil : .patch }
                RailItem(title: "Views", small: "screen", on: ui.screen == .views) { ui.screen = ui.screen == .views ? nil : .views }
                RailItem(title: "Output", small: "screen", on: ui.screen == .output) { ui.screen = ui.screen == .output ? nil : .output }
                RailItem(title: "Control", small: "screen", on: ui.screen == .control) { ui.screen = ui.screen == .control ? nil : .control }
                RailItem(title: "Macros", small: "later")
                RailItem(title: "Show", small: "screen", on: ui.screen == .show) { ui.screen = ui.screen == .show ? nil : .show }
                RailItem(title: "Easy", small: "screen", on: ui.screen == .easy) { ui.screen = ui.screen == .easy ? nil : .easy }
                RailItem(title: "Remote", small: "screen", on: ui.screen == .remote) { ui.screen = ui.screen == .remote ? nil : .remote }
                RailItem(title: "Network", small: "screen", on: ui.screen == .network) { ui.screen = ui.screen == .network ? nil : .network }
                RailItem(title: "Assistant", small: "screen", on: ui.screen == .assistant) { ui.screen = ui.screen == .assistant ? nil : .assistant }
                RailItem(title: "Media", small: "window") { openWindow(id: "media") }
                divider
                RailItem(title: "Composer", small: "window", help: "The Composer: zones and their pictures, CMDMX's pixel mapper (⌥⌘Z)") { openWindow(id: "composer") }
                RailItem(title: "Keystone", small: "later")
                Spacer(minLength: 0)
            }
            .padding(4)
        }
        .background(t.bg)
    }

    private var divider: some View { HLine().padding(.vertical, 4) }
}

/// A rail entry; without an `action` it is disabled and its small text says what it waits for.
private struct RailItem: View {
    @Environment(\.theme) private var t
    let title: String
    let small: String
    var on = false
    var help: String?
    var action: (() -> Void)?

    var body: some View {
        Button { action?() } label: {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(Typo.legend()).foregroundStyle(on ? t.fg : t.fg2)
                    .multilineTextAlignment(.leading).lineLimit(2).minimumScaleFactor(0.75)
                    .fixedSize(horizontal: false, vertical: true)
                Text(small).font(Typo.mono(9)).foregroundStyle(t.fg3)
            }
            .padding(.horizontal, 6).padding(.vertical, 5)
            .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
            .background(RoundedRectangle(cornerRadius: radius).fill(on ? t.surf2 : Color.clear))
            .overlay(alignment: .leading) { if on { Rectangle().fill(t.fg).frame(width: 2) } }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(action == nil)
        .opacity(action == nil ? t.disabled : 1)
        .help(action == nil ? "\(title) · \(small)" : help ?? title)
    }
}

/// UI-39: the history of warnings, errors and notices, newest first.
private struct MessagesSheet: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient

    private static let clock: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm:ss"
        return f
    }()

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Messages").font(.headline)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 4) {
                    if engine.messageLog.isEmpty { Text("No messages").foregroundStyle(t.fg3) }
                    ForEach(engine.messageLog.reversed()) { m in
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text(Self.clock.string(from: m.at)).font(Typo.mono(11)).foregroundStyle(t.fg3)
                            Text(m.level).font(Typo.mono(11)).frame(width: 52, alignment: .leading)
                            Text(m.message).font(Typo.ui(12)).fixedSize(horizontal: false, vertical: true)
                        }
                        .foregroundStyle(m.level == "error" ? t.red : m.level == "warning" ? t.amber : t.fg)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            HStack { Button("Show engine log") { DaemonLauncher.shared.revealLog() }.disabled(engine.mac1 != nil).help(engine.mac1.map { "Do this on \($0)" } ?? "")   // LNK-12
                Spacer(); Button("Done") { dismiss() }.keyboardShortcut(.defaultAction) }
        }
        // Escape closes like Done; zero-size rather than .hidden(), which disables the shortcut.
        .background(Button("") { dismiss() }.keyboardShortcut(.cancelAction).frame(width: 0, height: 0).opacity(0))
        .padding(16)
        .frame(width: 640, height: 420)
        // Arrivals while open leave no count.
        .onAppear { engine.messagesSeen() }
        .onDisappear { engine.messagesSeen() }
    }
}

// MARK: - Lock (UI-38)

/// The code keypad of the lock (UI-38) and of Leave Easy (EZY-13): `code` is what is typed, `enter` what Enter does.
struct CodeKeypad: View {
    @EnvironmentObject private var engine: EngineClient
    let code: Binding<String>
    let enter: () -> Void

    var body: some View {
        let digit = { (d: String) in KeyButton(label: d, spec: "", style: .number, height: 52) { code.wrappedValue += d; engine.clearMessage() } }
        Grid(horizontalSpacing: 6, verticalSpacing: 6) {
            GridRow { digit("7"); digit("8"); digit("9") }
            GridRow { digit("4"); digit("5"); digit("6") }
            GridRow { digit("1"); digit("2"); digit("3") }
            GridRow {
                KeyButton(label: "Back", spec: "", height: 52) { _ = code.wrappedValue.popLast() }
                digit("0")
                KeyButton(label: "Enter", spec: "", style: .enter, height: 52) { enter() }
            }
        }
        .frame(width: 3 * 64 + 12)
    }
}

/// The code as typed: dots on the cover, digits in the prompt.
struct CodeBox: View {
    @Environment(\.theme) private var t
    let text: String

    var body: some View {
        Text(text).font(Typo.mono(Typo.large)).foregroundStyle(t.fg)
            .frame(width: 204, height: 36)
            .background(RoundedRectangle(cornerRadius: radius).fill(t.surf2))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(t.line2, lineWidth: 1))
    }
}

struct LockCover: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient
    @EnvironmentObject private var ui: UIState

    var body: some View {
        VStack(spacing: 14) {
            Text("Locked").font(Typo.legend(32, .semibold))
            Text(engine.show.name.isEmpty ? "—" : engine.show.name).font(Typo.legend(Typo.large)).foregroundStyle(t.fg2)
            LayerClock(text: { StatusBar.clock.string(from: $0) }, font: .monospacedSystemFont(ofSize: Typo.large, weight: .regular), color: NSColor(t.fg2))
            CodeBox(text: String(repeating: "•", count: ui.lockCode.count))
            Text(engine.lastMessage ?? "").font(Typo.ui()).foregroundStyle(t.amber).frame(height: 16)
            CodeKeypad(code: $ui.lockCode) { ui.enterLockCode(engine) }
        }
        .foregroundStyle(t.fg)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(t.bg)
    }
}

/// UI-90: what leaving Blind asks when the programmer holds values.
struct BlindLeave: Identifiable { let id = UUID(); let fixtures: Int; let fade: Double }

private struct BlindLeaveSheet: View {
    @EnvironmentObject private var engine: EngineClient
    @EnvironmentObject private var ui: UIState
    @Environment(\.dismiss) private var dismiss
    let ask: BlindLeave

    var body: some View {
        let over = ask.fade > 0 ? " (over \(ask.fade.formatted()) s)" : ""
        VStack(spacing: 12) {
            Text("Leave Blind: \(ask.fixtures) \(ask.fixtures == 1 ? "fixture" : "fixtures") in the programmer \(ask.fixtures == 1 ? "goes" : "go") on stage\(over)").font(.headline)
            HStack {
                Button("Stay blind") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Clear, then go live") { engine.blind(on: false, fade: ask.fade, clear: true); dismiss() }
                Button("Go live") { engine.blind(on: false, fade: ask.fade); dismiss() }
            }
        }
        .padding(16)
        .frame(width: 460)
    }
}

/// UI-92: the engine says a change reaches the stage; Change it now resends the command with `confirm`.
private struct OnStageSheet: View {
    @EnvironmentObject private var engine: EngineClient
    @Environment(\.dismiss) private var dismiss
    let ask: EngineClient.OnStageAsk

    var body: some View {
        VStack(spacing: 12) {
            Text(ask.message).font(.headline)
            HStack {
                Button("Cancel") { dismiss() }.keyboardShortcut(.cancelAction)
                Button("Change it now") { engine.confirmOnStage(ask); dismiss() }
            }
        }
        .padding(16)
        .frame(width: 460)
    }
}

private struct LockPrompt: View {
    @Environment(\.theme) private var t
    @EnvironmentObject private var engine: EngineClient
    @EnvironmentObject private var ui: UIState

    var body: some View {
        VStack(spacing: 12) {
            Text("Lock the console").font(.headline)
            Text("Enter a code, or nothing for no code. Unlocking needs the same code.").foregroundStyle(t.fg2)
            CodeBox(text: ui.lockCode)
            CodeKeypad(code: $ui.lockCode) { ui.enterLockCode(engine) }
            Toggle("Save as this console's code", isOn: $ui.lockSave)   // UI-85
            if engine.lockCodeSaved {
                HStack {
                    Text("A code is saved for surfaces").foregroundStyle(t.fg2)
                    Button("Forget") { engine.saveLockCode(nil) }
                }
            }
            Button("Cancel") { ui.lockPrompt = false; ui.lockCode = "" }.keyboardShortcut(.cancelAction)
        }
        .padding(16)
        .frame(width: 360)
    }
}

/// UI-71: a once-a-second label that sets its own string, so a tick costs no SwiftUI update.
struct LayerClock: NSViewRepresentable {
    let text: (Date) -> String
    let font: NSFont
    let color: NSColor

    final class Coordinator {
        var timer: Timer?
        var text: (Date) -> String = { _ in "" }
        weak var label: NSTextField?
        func tick() {
            let s = text(Date())
            if let l = label, l.stringValue != s { l.stringValue = s }
        }
        deinit { timer?.invalidate() }
    }

    func makeCoordinator() -> Coordinator { Coordinator() }
    func makeNSView(context: Context) -> NSTextField {
        let l = NSTextField(labelWithString: "")
        l.setContentHuggingPriority(.required, for: .horizontal)
        l.setContentCompressionResistancePriority(.required, for: .horizontal)
        let c = context.coordinator
        c.label = l
        let timer = Timer(timeInterval: 1, repeats: true) { [weak c] _ in c?.tick() }
        RunLoop.main.add(timer, forMode: .common)
        c.timer = timer
        return l
    }
    func updateNSView(_ l: NSTextField, context: Context) {
        l.font = font; l.textColor = color
        context.coordinator.text = text
        context.coordinator.tick()
    }
    static func dismantleNSView(_ l: NSTextField, coordinator: Coordinator) { coordinator.timer?.invalidate() }
    func sizeThatFits(_ proposal: ProposedViewSize, nsView: NSTextField, context: Context) -> CGSize? { nsView.intrinsicContentSize }
}
