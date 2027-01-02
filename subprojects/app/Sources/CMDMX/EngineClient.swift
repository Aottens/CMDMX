import AppKit
import Foundation
import Combine
import QuartzCore

/// Connection state to cmdmx-daemon.
enum EngineConnection: Equatable {
    case offline
    case connecting
    case online
}

/// What the UI knows about one slot on the current page. The engine says which playback a slot
/// holds (PBK-03); level and state mirror its `PlaybackState`. The app never computes these.
struct PlaybackSlot: Identifiable, Equatable {
    let id: Int              // 0-based slot index on the page
    var info: PlaybackInfo?  // nil: an empty slot (PBK-05), and an unfolded one: `unfolded` says what it holds
    /// UI-98: while a list is unfolded the slot is one of its cues (`info` stays nil, so no playback command can come from it).
    var unfolded: UnfoldedSlot?
    var playback: Int? { info?.id }
    var level: Double { info?.live.level ?? 0 }
    /// In the merge (green strip, UI-22); a releasing playback is not (amber strip).
    var isActive: Bool { unfolded?.active ?? (info?.live.state == "active") }
    var isReleasing: Bool { info?.live.state == "releasing" }
}

/// UI-98, IPC-70: an unfolded strip. `cue` nil is the append slot. The level is not part of it (it goes by `LivePlaybacks.cueTick`).
struct UnfoldedSlot: Equatable {
    let list: Int
    let cue: Double?
    /// "Q2.5", or "+ Q8" on the append slot; `legend` is the cue's own.
    var title = ""
    var legend = ""
    var active = false
}

/// CUE-40: a cue list's or chase's current and next cue (a chase: the step numbers) and the running
/// transition. `nil` for a memory or a master.
struct CueLive: Decodable, Equatable {
    var current: Double?
    var next: Double?
    var progress = 0.0
    var paused = false
    /// CUE-78: fixtures moving in the dark now.
    var midMoving = 0

    private enum CodingKeys: String, CodingKey { case current, next, progress, paused, midMoving = "mid_moving" }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        current = try? c.decode(Double.self, forKey: .current)
        next = try? c.decode(Double.self, forKey: .next)
        progress = ((try? c.decode(Double.self, forKey: .progress)) ?? 0).clamped01
        paused = (try? c.decode(Bool.self, forKey: .paused)) ?? false
        midMoving = (try? c.decode(Int.self, forKey: .midMoving)) ?? 0
    }
}

/// PBK-35: the live part of a playback entry, sent alone in the small `playback` delta.
struct PlaybackLive: Decodable, Equatable {
    var level = 0.0
    /// `off`, `active` or `releasing`.
    var state = "off"
    /// Held or latched.
    var flash = false
    var latched = false
    /// PBK-35, EZY-09: active and its intensity is still fading in or out.
    var fading = false
    /// FX-110: it dips now, a released dip on its way out included.
    var dips = false
    /// Orders the active playbacks by when they fired; nil while off or releasing.
    var fired: Int?
    /// CUE-40, IPC-28: lists and chases only.
    var cue: CueLive?
    /// The effective BPM of a chase or BPM master.
    var bpm: Double?
    /// CUE-44: the effective multiplier of a BPM master (the fader's zone included).
    var multiplier: Double?
    /// UI-56: a group master that holds its group; the engine decides, the app only reads it.
    var holding: Bool?
    /// FX-54, FX-60: a size master's factor now (Flash included); the engine decides.
    var size: Double?

    init() {}

    /// UI-71: the level and the cue progress change every tick and are drawn outside SwiftUI; this is the rest.
    var withoutTicks: PlaybackLive {
        var copy = self
        copy.level = 0
        copy.size = nil
        copy.cue?.progress = 0
        return copy
    }

    private enum CodingKeys: String, CodingKey { case level, state, fading, dips, flash, latched, fired, cue, bpm, multiplier, holding, size }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        level = ((try? c.decode(Double.self, forKey: .level)) ?? 0).clamped01
        state = (try? c.decode(String.self, forKey: .state)) ?? "off"
        flash = (try? c.decode(Bool.self, forKey: .flash)) ?? false
        latched = (try? c.decode(Bool.self, forKey: .latched)) ?? false
        fading = (try? c.decode(Bool.self, forKey: .fading)) ?? false
        dips = (try? c.decode(Bool.self, forKey: .dips)) ?? false
        fired = try? c.decode(Int.self, forKey: .fired)
        cue = try? c.decode(CueLive.self, forKey: .cue)
        bpm = try? c.decode(Double.self, forKey: .bpm)
        multiplier = try? c.decode(Double.self, forKey: .multiplier)
        holding = try? c.decode(Bool.self, forKey: .holding)
        size = try? c.decode(Double.self, forKey: .size)
    }
}

/// CUE-20: how a cue follows the one before it; `Wait`, `After` or `With`, offset in seconds.
struct CueLink: Decodable, Equatable {
    var type = "Wait"
    var offset = 0.0

    init() {}

    private enum CodingKeys: String, CodingKey { case type, offset }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        type = (try? c.decode(String.self, forKey: .type)) ?? "Wait"
        offset = (try? c.decode(Double.self, forKey: .offset)) ?? 0
    }
}

/// CUE-14: delay and fade of one attribute group in a cue.
struct GroupTime: Decodable, Equatable {
    var delay = 0.0
    var fade = 0.0
}

/// CUE-40: a stored cue without its values.
struct StoredCue: Decodable, Identifiable, Equatable {
    var number = 1.0
    var legend = ""
    var delay = 0.0
    var fadeIn = 0.0
    var fadeOut = 0.0
    /// CUE-56: the out times in force, and whether each is As In.
    var delayOut = 0.0
    var fadeOutAsIn = false
    var delayOutAsIn = false
    var overlap = 100.0
    var link = CueLink()
    /// `Track`, `Block`, `CueOnly` or `Solo` (CUE-51).
    var track = "Track"
    var groupTimes: [String: GroupTime] = [:]
    var groups: [String] = []
    /// CUE-75, 79: `List` follows the list's Move in dark, `Never` holds it off for this cue.
    var mid = "List"
    var id: Double { number }

    private enum CodingKeys: String, CodingKey {
        case number, legend, delay, overlap, link, track, groups, mid
        case fadeIn = "fade_in", fadeOut = "fade_out", groupTimes = "group_times"
        case delayOut = "delay_out", fadeOutAsIn = "fade_out_as_in", delayOutAsIn = "delay_out_as_in"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        number = try c.decode(Double.self, forKey: .number)
        legend = (try? c.decode(String.self, forKey: .legend)) ?? ""
        delay = (try? c.decode(Double.self, forKey: .delay)) ?? 0
        fadeIn = (try? c.decode(Double.self, forKey: .fadeIn)) ?? 0
        fadeOut = (try? c.decode(Double.self, forKey: .fadeOut)) ?? 0
        delayOut = (try? c.decode(Double.self, forKey: .delayOut)) ?? delay
        fadeOutAsIn = (try? c.decode(Bool.self, forKey: .fadeOutAsIn)) ?? false
        delayOutAsIn = (try? c.decode(Bool.self, forKey: .delayOutAsIn)) ?? false
        overlap = (try? c.decode(Double.self, forKey: .overlap)) ?? 100
        link = (try? c.decode(CueLink.self, forKey: .link)) ?? CueLink()
        track = (try? c.decode(String.self, forKey: .track)) ?? "Track"
        groupTimes = (try? c.decode([String: GroupTime].self, forKey: .groupTimes)) ?? [:]
        groups = (try? c.decode([String].self, forKey: .groups)) ?? []
        mid = (try? c.decode(String.self, forKey: .mid)) ?? "List"
    }
}

/// CUE-38: the options of a cue list.
struct ListOptions: Decodable, Equatable {
    var tracking = true
    /// `KillWithOff` or `KillAtZero` (CUE-15).
    var fader = "KillWithOff"
    var fireFirstCue = true
    /// `StopOnFinal` or `Loop`.
    var loop = "StopOnFinal"
    /// CUE-75: `Off`, `Early` or `Late`, and its delay and fade in seconds.
    var moveInDark = "Off"
    var midDelay = 1.0
    var midFade = 2.0

    init() {}

    private enum CodingKeys: String, CodingKey {
        case tracking, fader, loop
        case moveInDark = "move_in_dark", midDelay = "mid_delay", midFade = "mid_fade"
        case fireFirstCue = "fire_first_cue"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        tracking = (try? c.decode(Bool.self, forKey: .tracking)) ?? true
        fader = (try? c.decode(String.self, forKey: .fader)) ?? "KillWithOff"
        fireFirstCue = (try? c.decode(Bool.self, forKey: .fireFirstCue)) ?? true
        loop = (try? c.decode(String.self, forKey: .loop)) ?? "StopOnFinal"
        moveInDark = (try? c.decode(String.self, forKey: .moveInDark)) ?? "Off"
        midDelay = (try? c.decode(Double.self, forKey: .midDelay)) ?? 1
        midFade = (try? c.decode(Double.self, forKey: .midFade)) ?? 2
    }
}

/// CUE-29: where a chase gets its tempo: `Free`, `Bpm` n or `Rate` n (wire: "Free", {"Bpm":n}).
struct SpeedSource: Decodable, Equatable {
    var kind = "Free"
    var number = 1

    init() {}
    init(kind: String) { self.kind = kind }

    init(from decoder: Decoder) throws {
        if let text = try? decoder.singleValueContainer().decode(String.self) {
            kind = text
        } else if let pair = try? decoder.singleValueContainer().decode([String: Int].self), let first = pair.first {
            kind = first.key
            number = first.value
        }
    }

    /// The wire form of `playback.options`.
    var wire: Any { ["Free", "Entry"].contains(kind) ? kind : [kind: number] }
}

/// CUE-29, CUE-38: the options of a chase.
struct ChaseOptions: Decodable, Equatable {
    var bpm = 120.0
    var crossfade = 0.0
    var direction = "Forward"
    var loop = "Loop"
    var speedSource = SpeedSource()

    init() {}

    private enum CodingKeys: String, CodingKey {
        case bpm, crossfade, direction, loop
        case speedSource = "speed_source"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        bpm = (try? c.decode(Double.self, forKey: .bpm)) ?? 120
        crossfade = (try? c.decode(Double.self, forKey: .crossfade)) ?? 0
        direction = (try? c.decode(String.self, forKey: .direction)) ?? "Forward"
        loop = (try? c.decode(String.self, forKey: .loop)) ?? "Loop"
        speedSource = (try? c.decode(SpeedSource.self, forKey: .speedSource)) ?? SpeedSource()
    }
}

/// CUE-35, CUE-36: a speed master's settings; a BPM master has `bpm` and friends, a Rate master
/// `rateScale`.
struct MasterInfo: Decodable, Equatable {
    var number = 1
    var bpm: Double?
    var multiplier: Double?
    /// `None`, `Bpm` or `Multiplier`.
    var fader: String?
    var faderMax: Double?
    var rateScale: Int?
    /// FX-60: a size master's scale (%); nil on every other master.
    var sizeScale: Int?
    /// GRM-15: a group master has `group`, `mode` (`Scale`, `Htp`, `Limit`, `TakeOver`), `scale` (%),
    /// `enabled` and `level` (the saved level, what the strip shows while disabled).
    var group: Int?
    var mode: String?
    var scale: Int?
    var enabled: Bool?
    var level: Double?

    private enum CodingKeys: String, CodingKey {
        case number, bpm, multiplier, fader, group, mode, scale, enabled, level
        case faderMax = "fader_max", rateScale = "rate_scale", sizeScale = "size_scale"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        number = (try? c.decode(Int.self, forKey: .number)) ?? 1
        bpm = try? c.decode(Double.self, forKey: .bpm)
        multiplier = try? c.decode(Double.self, forKey: .multiplier)
        fader = try? c.decode(String.self, forKey: .fader)
        faderMax = try? c.decode(Double.self, forKey: .faderMax)
        rateScale = try? c.decode(Int.self, forKey: .rateScale)
        sizeScale = try? c.decode(Int.self, forKey: .sizeScale)
        group = try? c.decode(Int.self, forKey: .group)
        mode = try? c.decode(String.self, forKey: .mode)
        scale = try? c.decode(Int.self, forKey: .scale)
        enabled = try? c.decode(Bool.self, forKey: .enabled)
        level = try? c.decode(Double.self, forKey: .level)
    }
}

/// PBK-35: what a playback has stored; changes only by an edit.
struct PlaybackStored: Decodable, Identifiable, Equatable {
    struct Options: Decodable, Equatable {
        var priority = "Normal"
        var faderMode = 0
        var killPoint = "FadeOutComplete"
        var shapeSize = "Fader"
        /// FX-60: where the shapes' speed and size come from, and whether the fader sets the speed.
        var shapeSpeedSource = SpeedSource(kind: "Entry")
        var shapeSizeSource = SpeedSource(kind: "Entry")
        var shapeSpeed = "Fixed"
        var maskShapes: [String] = []
        /// FX-66: "Overlay" or "Ltp".
        var shapeBehaviour = "Overlay"
        /// nil = the global release mask (PBK-20).
        var releaseMask: [String]?
        /// nil = the global release time.
        var releaseTime: Double?
        var paging = "Unlocked"
        var group: Int?

        init() {}

        private enum CodingKeys: String, CodingKey {
            case priority, paging, group
            case shapeSpeedSource = "shape_speed_source", shapeSizeSource = "shape_size_source", shapeSpeed = "shape_speed"
            case faderMode = "fader_mode", killPoint = "kill_point", shapeSize = "shape_size"
            case maskShapes = "mask_shapes", shapeBehaviour = "shape_behaviour"
            case releaseMask = "release_mask", releaseTime = "release_time"
        }

        init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            priority = (try? c.decode(String.self, forKey: .priority)) ?? "Normal"
            faderMode = (try? c.decode(Int.self, forKey: .faderMode)) ?? 0
            killPoint = (try? c.decode(String.self, forKey: .killPoint)) ?? "FadeOutComplete"
            shapeSize = (try? c.decode(String.self, forKey: .shapeSize)) ?? "Fader"
            shapeSpeedSource = (try? c.decode(SpeedSource.self, forKey: .shapeSpeedSource)) ?? SpeedSource(kind: "Entry")
            shapeSizeSource = (try? c.decode(SpeedSource.self, forKey: .shapeSizeSource)) ?? SpeedSource(kind: "Entry")
            shapeSpeed = (try? c.decode(String.self, forKey: .shapeSpeed)) ?? "Fixed"
            maskShapes = (try? c.decode([String].self, forKey: .maskShapes)) ?? []
            shapeBehaviour = (try? c.decode(String.self, forKey: .shapeBehaviour)) ?? "Overlay"
            releaseMask = try? c.decode([String].self, forKey: .releaseMask)
            releaseTime = try? c.decode(Double.self, forKey: .releaseTime)
            paging = (try? c.decode(String.self, forKey: .paging)) ?? "Unlocked"
            group = try? c.decode(Int.self, forKey: .group)
        }
    }

    /// The first cue's times (PBK-34).
    struct Times: Decodable, Equatable {
        var delay = 0.0
        var fadeIn = 0.0
        var fadeOut = 0.0
        var delayOut = 0.0
        var fadeOutAsIn = false
        var delayOutAsIn = false
        var overlap = 100.0

        init() {}

        private enum CodingKeys: String, CodingKey {
            case delay, overlap
            case fadeIn = "fade_in", fadeOut = "fade_out"
            case delayOut = "delay_out", fadeOutAsIn = "fade_out_as_in", delayOutAsIn = "delay_out_as_in"
        }

        init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            delay = (try? c.decode(Double.self, forKey: .delay)) ?? 0
            fadeIn = (try? c.decode(Double.self, forKey: .fadeIn)) ?? 0
            fadeOut = (try? c.decode(Double.self, forKey: .fadeOut)) ?? 0
            delayOut = (try? c.decode(Double.self, forKey: .delayOut)) ?? delay
            fadeOutAsIn = (try? c.decode(Bool.self, forKey: .fadeOutAsIn)) ?? false
            delayOutAsIn = (try? c.decode(Bool.self, forKey: .delayOutAsIn)) ?? false
            overlap = (try? c.decode(Double.self, forKey: .overlap)) ?? 100
        }
    }

    let id: Int
    /// The home handle (PBK-06).
    let page: Int
    let slot: Int
    let legend: String
    /// A picked icon id of the app's library, else nil (the auto icon is drawn).
    let icon: String?
    let autoIcon: AutoIcon?
    /// The effective halo (PBK-33): picked, else the automatic icon's first colour, else nil.
    let halo: AutoIcon.RGB?
    let options: Options
    let times: Times
    /// Attribute groups all cues hold, in I P C G B E S FX order.
    let groups: [String]
    /// CUE-40: `Cues` (a memory or a cue list), `Chase`, `BpmMaster`, `RateMaster` or `GroupMaster`.
    let kind: String
    let cues: [StoredCue]
    let list: ListOptions
    let chase: ChaseOptions
    let master: MasterInfo?
    /// CUE-25, IPC-28: what the two handle buttons do now (upper, lower); `None` = no function.
    let buttons: [String]
    /// FX-110: a stored cue holds a dip.
    let holdsDip: Bool

    private enum CodingKeys: String, CodingKey {
        case id, page, slot, legend, icon, halo, options, times, groups, kind, cues, list, chase, master, buttons
        case autoIcon = "auto_icon", holdsDip = "holds_dip"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        page = (try? c.decode(Int.self, forKey: .page)) ?? 1
        slot = (try? c.decode(Int.self, forKey: .slot)) ?? 1
        legend = (try? c.decode(String.self, forKey: .legend)) ?? ""
        icon = try? c.decode(String.self, forKey: .icon)
        autoIcon = try? c.decode(AutoIcon.self, forKey: .autoIcon)
        halo = try? c.decode(AutoIcon.RGB.self, forKey: .halo)
        options = (try? c.decode(Options.self, forKey: .options)) ?? Options()
        times = (try? c.decode(Times.self, forKey: .times)) ?? Times()
        groups = (try? c.decode([String].self, forKey: .groups)) ?? []
        kind = (try? c.decode(String.self, forKey: .kind)) ?? "Cues"
        cues = ((try? c.decode([Tolerant<StoredCue>].self, forKey: .cues)) ?? []).compactMap(\.value)
        list = (try? c.decode(ListOptions.self, forKey: .list)) ?? ListOptions()
        chase = (try? c.decode(ChaseOptions.self, forKey: .chase)) ?? ChaseOptions()
        master = try? c.decode(MasterInfo.self, forKey: .master)
        let pair = (try? c.decode([String].self, forKey: .buttons)) ?? []
        buttons = pair.count == 2 ? pair : ["None", "None"]
        holdsDip = (try? c.decode(Bool.self, forKey: .holdsDip)) ?? false
    }

    var isMaster: Bool { kind == "BpmMaster" || kind == "RateMaster" || isSizeMaster || isGroupMaster }
    var isSizeMaster: Bool { kind == "SizeMaster" }
    var isGroupMaster: Bool { kind == "GroupMaster" }
}

/// One `playbacks` entry (PBK-35): the stored part and the live part in one JSON object.
struct PlaybackEntry: Decodable {
    let stored: PlaybackStored
    let live: PlaybackLive

    init(from decoder: Decoder) throws {
        stored = try PlaybackStored(from: decoder)
        live = (try? PlaybackLive(from: decoder)) ?? PlaybackLive()
    }
}

/// The `playback` delta: an id and the live part, flattened.
private struct PlaybackLiveDelta: Decodable {
    let id: Int
    let live: PlaybackLive

    private enum CodingKeys: String, CodingKey { case id }

    init(from decoder: Decoder) throws {
        id = try decoder.container(keyedBy: CodingKeys.self).decode(Int.self, forKey: .id)
        live = try PlaybackLive(from: decoder)
    }
}

/// A playback as the UI draws it: stored part plus the live values the app shows (a held fader
/// parks the engine's level, UI-22).
struct PlaybackInfo: Identifiable, Equatable {
    let stored: PlaybackStored
    var live: PlaybackLive

    var id: Int { stored.id }
    var homeHandle: String { "\(stored.page).\(stored.slot)" }
    /// UI-56: a disabled group master, and the level it masters at (the saved one while disabled).
    var locked: Bool { stored.master?.enabled == false }
    var masterLevel: Double { locked ? (stored.master?.level ?? live.level) : live.level }
    /// PBK-37: the legend, else the home handle ("2.3").
    /// GRM-16: a group master without a legend is "Group 6".
    var shownLegend: String {
        if !stored.legend.isEmpty { return stored.legend }
        if stored.isGroupMaster, let group = stored.master?.group { return "Group \(group)" }
        return homeHandle
    }
    /// GRM-11: a disabled group master; the strip shows the fader and "LOCKED 50%" (VS3-07 run).
    var isLocked: Bool { stored.isGroupMaster && stored.master?.enabled == false }
    /// GRM-16: a Scale or Limit group master below 100 %, an Htp one above 0, shows its level in amber.
    var levelWarns: Bool {
        guard stored.isGroupMaster, !isLocked, let m = stored.master else { return false }
        switch m.mode {
        case "Scale", "Limit": return live.level < 1
        case "Htp": return live.level > 0
        default: return false
        }
    }
    var isRunning: Bool { live.state != "off" }
    /// A cue list or a chase: the engine sends live cue state for these only (CUE-40).
    var hasCues: Bool { live.cue != nil }
    var isChase: Bool { stored.kind == "Chase" }
    /// One cue, no Go: the Cue list window shows it on a tap (UI-53).
    var isMemory: Bool { stored.kind == "Cues" && stored.cues.count == 1 }
    /// A cue list: kind Cues with two or more cues; fewer is a memory (CUE-46).
    var isCueList: Bool { stored.kind == "Cues" && stored.cues.count >= 2 }
    /// The stored cue with this number.
    func cue(_ number: Double?) -> StoredCue? { number.flatMap { n in stored.cues.first { $0.number == n } } }
}

/// PBK-35: a page's number and legend.
struct PageLegend: Decodable, Equatable, Identifiable {
    let number: Int
    let legend: String
    var id: Int { number }
}

/// PBK-35: the cue and release settings (PBK-12, PBK-20). `releaseMask` and `releaseTime` are the
/// global ones.
struct PlaybackSettings: Decodable, Equatable {
    let recordBy: String
    let delay: Double
    let fadeIn: Double
    let fadeOut: Double
    /// CUE-57: the new-cue out times in force, and whether each is As In.
    let delayOut: Double
    let fadeOutAsIn: Bool
    let delayOutAsIn: Bool
    let overlap: Double
    let releaseMask: [String]
    let releaseTime: Double
    /// CUE-38: Auto connect, the fader of new lists (`KillWithOff` / `KillAtZero`), the default
    /// update mode (`Forwards` / `CueOnly` / `Backwards` / `Both`) and the handle buttons (CUE-25).
    let autoConnect: Bool
    let cueListFader: String
    let updateMode: String
    let handleButtons: HandleButtons
    /// CUE-68: seconds a second Go on a list is ignored (0 = no guard).
    let goGuard: Double
    /// PBK-54: a cue a record creates gets an automatic legend.
    let autoLegend: Bool
    /// FX-47: which shapes a held Swop stops, "All" or "Intensity".
    let swopShapes: String

    private enum CodingKeys: String, CodingKey {
        case delay, overlap
        case goGuard = "go_guard", autoLegend = "auto_legend", swopShapes = "swop_shapes"
        case recordBy = "record_by", fadeIn = "fade_in", fadeOut = "fade_out"
        case releaseMask = "release_mask", releaseTime = "release_time"
        case autoConnect = "auto_connect", cueListFader = "cue_list_fader"
        case updateMode = "update_mode", handleButtons = "handle_buttons"
        case delayOut = "delay_out", fadeOutAsIn = "fade_out_as_in", delayOutAsIn = "delay_out_as_in"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        recordBy = (try? c.decode(String.self, forKey: .recordBy)) ?? "Channel"
        delay = (try? c.decode(Double.self, forKey: .delay)) ?? 0
        fadeIn = (try? c.decode(Double.self, forKey: .fadeIn)) ?? 0
        fadeOut = (try? c.decode(Double.self, forKey: .fadeOut)) ?? 0
        delayOut = (try? c.decode(Double.self, forKey: .delayOut)) ?? delay
        fadeOutAsIn = (try? c.decode(Bool.self, forKey: .fadeOutAsIn)) ?? false
        delayOutAsIn = (try? c.decode(Bool.self, forKey: .delayOutAsIn)) ?? false
        overlap = (try? c.decode(Double.self, forKey: .overlap)) ?? 100
        releaseMask = (try? c.decode([String].self, forKey: .releaseMask)) ?? []
        releaseTime = (try? c.decode(Double.self, forKey: .releaseTime)) ?? 0
        autoConnect = (try? c.decode(Bool.self, forKey: .autoConnect)) ?? true
        cueListFader = (try? c.decode(String.self, forKey: .cueListFader)) ?? "KillWithOff"
        updateMode = (try? c.decode(String.self, forKey: .updateMode)) ?? "Forwards"
        handleButtons = (try? c.decode(HandleButtons.self, forKey: .handleButtons)) ?? HandleButtons()
        goGuard = (try? c.decode(Double.self, forKey: .goGuard)) ?? 0.5
        autoLegend = (try? c.decode(Bool.self, forKey: .autoLegend)) ?? true
        swopShapes = (try? c.decode(String.self, forKey: .swopShapes)) ?? "All"
    }
}

/// CUE-25: the setting `handle_buttons`: `BestPractice`, `Titan` or `Custom` with a pair
/// [upper, lower] per kind (wire: "Titan", {"Custom":{"CueList":["Go","Back"]}}).
struct HandleButtons: Decodable, Equatable {
    var mode = "BestPractice"
    var custom: [String: [String]] = [:]

    init() {}

    init(from decoder: Decoder) throws {
        if let text = try? decoder.singleValueContainer().decode(String.self) {
            mode = text
        } else if let wrapped = try? decoder.singleValueContainer().decode([String: [String: [String]]].self),
                  let pairs = wrapped["Custom"] {
            mode = "Custom"
            custom = pairs
        }
    }
}

/// CUE-54, IPC-24: one value of a cue's state; `from` is the cue it is hard in.
struct CueViewValue: Decodable, Equatable {
    let value: ProgrammerValue
    let from: Double
    /// The palette id when the value is a palette reference.
    let palette: Int?
}

/// IPC-42: a selection item, a whole fixture (`cell == nil`, wire: an integer) or one cell of it
/// (wire: the string `"901.2"`, cells are 1-based).
struct Item: Hashable, Decodable {
    let fixture: Int
    let cell: Int?

    init(fixture: Int, cell: Int? = nil) {
        self.fixture = fixture
        self.cell = cell
    }

    /// Parses `"901"` or `"901.2"`; also the form of a `located` key.
    init?(_ text: String) {
        let parts = text.split(separator: ".", omittingEmptySubsequences: false)
        guard parts.count <= 2, let f = Int(parts[0]) else { return nil }
        if parts.count == 2 {
            guard let c = Int(parts[1]) else { return nil }
            self.init(fixture: f, cell: c)
        } else {
            self.init(fixture: f)
        }
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if let f = try? c.decode(Int.self) {
            self.init(fixture: f)
        } else if let s = try? c.decode(String.self), let item = Item(s) {
            self = item
        } else {
            throw DecodingError.dataCorruptedError(in: c, debugDescription: "not an item")
        }
    }
}

/// Display order of programmer / cue rows: the engine's fixture order, a fixture's cell rows right
/// after its own row (UI-29). Rows of unknown fixtures go last.
func cellsAfterFixtures<T>(_ rows: [T], _ fixtures: [FixtureInfo], item: (T) -> Item) -> [T] {
    let place = Dictionary(fixtures.enumerated().map { ($1.id, $0) }, uniquingKeysWith: { a, _ in a })
    return rows.sorted {
        let (a, b) = (item($0), item($1))
        return (place[a.fixture] ?? .max, a.cell ?? 0) < (place[b.fixture] ?? .max, b.cell ?? 0)
    }
}

struct CueViewFixture: Decodable, Identifiable, Equatable {
    let item: Item
    let values: [String: CueViewValue]
    /// CUE-61: the cue's own values that are off.
    let dormant: [String: CueViewDormant]
    var id: Item { item }
    var fixture: Int { item.fixture }

    private enum CodingKeys: String, CodingKey { case fixture, values, dormant }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        item = try c.decode(Item.self, forKey: .fixture)
        values = ((try? c.decode([String: Tolerant<CueViewValue>].self, forKey: .values)) ?? [:]).compactMapValues(\.value)
        dormant = ((try? c.decode([String: Tolerant<CueViewDormant>].self, forKey: .dormant)) ?? [:]).compactMapValues(\.value)
    }
}

/// CUE-61: a hard value the cue holds but does not play.
struct CueViewDormant: Decodable, Equatable {
    let value: ProgrammerValue
    let palette: Int?
}

/// CUE-59: an effect entry of the cue's state; `from` is the cue it is hard in.
struct CueViewEffect: Decodable, Identifiable, Equatable {
    let entry: Int
    let look: String?
    let shape: EffectShape
    let attributes: [String]
    let members: [Item]
    let from: Double
    var id: Int { entry }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        entry = try c.decode(Int.self, forKey: .entry)
        look = try? c.decode(String.self, forKey: .look)
        shape = try c.decode(EffectShape.self, forKey: .shape)
        attributes = (try? c.decode([String].self, forKey: .attributes)) ?? []
        members = (try? c.decode([Item].self, forKey: .members)) ?? []
        from = try c.decode(Double.self, forKey: .from)
    }
    private enum CodingKeys: String, CodingKey { case entry, look, shape, attributes, members, from }
}

/// CUE-54: the answer to `cue.view` (this client only).
struct CueViewReply: Decodable, Equatable {
    let playback: Int
    let cue: Double
    let fixtures: [CueViewFixture]
    let effects: [CueViewEffect]
    /// UI-34: item → 0-based position in the cue's fixture order; empty when the cue has none.
    let order: [Item: Int]

    private enum CodingKeys: String, CodingKey { case playback, cue, fixtures, effects, order }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        playback = try c.decode(Int.self, forKey: .playback)
        cue = try c.decode(Double.self, forKey: .cue)
        fixtures = ((try? c.decode([Tolerant<CueViewFixture>].self, forKey: .fixtures)) ?? []).compactMap(\.value)
        effects = ((try? c.decode([Tolerant<CueViewEffect>].self, forKey: .effects)) ?? []).compactMap(\.value)
        let wire = (try? c.decode([String: Tolerant<Int>].self, forKey: .order)) ?? [:]
        order = Dictionary(wire.compactMap { key, step in Item(key).flatMap { item in step.value.map { (item, $0) } } }, uniquingKeysWith: { a, _ in a })
    }
}

/// IPC-57: the answer to `update.targets` (this client only): what the Update softkeys offer.
struct UpdateTargetsAnswer: Decodable, Equatable {
    struct Playback: Decodable, Equatable { let id: Int; let cue: Double }
    var playbacks: [Playback] = []
    var palettes: [Int] = []
}

/// IPC-54: the answer to `usage` (this client only). The daemon counts; `patchText` only words it.
struct UsageReply: Decodable, Equatable {
    /// IPC-66: a binding of a mapping that names the object; a deck key has `deckPage` and `key`.
    struct Control: Decodable, Equatable {
        let mapping: String, control: String, action: String
        var deckPage: Int?, key: Int?
        private enum CodingKeys: String, CodingKey { case mapping, control, action, deckPage = "deck_page", key }
        /// "BCF2000 Note 32 ch 1", or "deck key 1/3" (page/key).
        var shown: String { deckPage.flatMap { p in key.map { "deck key \(p)/\($0)" } } ?? "\(mapping) \(control)" }
    }
    var palette: Int?
    var group: Int?
    var playback: Int?
    var controls: [Control] = []
    var fixtures: [Int]?
    var groups = 0, cues = 0, playbacks = 0, palettes = 0, emptyGroups = 0, emptyCues = 0

    private enum CodingKeys: String, CodingKey {
        case palette, group, playback, controls, fixtures, groups, cues, playbacks, palettes
        case emptyGroups = "empty_groups", emptyCues = "empty_cues"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        palette = try? c.decode(Int.self, forKey: .palette)
        group = try? c.decode(Int.self, forKey: .group)
        playback = try? c.decode(Int.self, forKey: .playback)
        controls = (try? c.decode([Control].self, forKey: .controls)) ?? []
        fixtures = try? c.decode([Int].self, forKey: .fixtures)
        groups = (try? c.decode(Int.self, forKey: .groups)) ?? 0
        cues = (try? c.decode(Int.self, forKey: .cues)) ?? 0
        playbacks = (try? c.decode(Int.self, forKey: .playbacks)) ?? 0
        palettes = (try? c.decode(Int.self, forKey: .palettes)) ?? 0
        emptyGroups = (try? c.decode(Int.self, forKey: .emptyGroups)) ?? 0
        emptyCues = (try? c.decode(Int.self, forKey: .emptyCues)) ?? 0
    }

    /// UI-47: what removing the fixtures touches, for the Patch screen. UI-72: an exchange empties nothing,
    /// so `withEmpties: false` leaves that sentence out.
    func patchText(withEmpties: Bool = true) -> String {
        func list(_ parts: [String]) -> String {
            parts.count < 2 ? parts.joined() : parts.dropLast().joined(separator: ", ") + " and " + (parts.last ?? "")
        }
        if groups == 0 && cues == 0 && palettes == 0 { return "Not used anywhere." }
        var used: [String] = []
        if groups > 0 { used.append("\(groups) \(groups == 1 ? "group" : "groups")") }
        if cues > 0 { used.append("\(cues) \(cues == 1 ? "cue" : "cues") on \(playbacks) \(playbacks == 1 ? "playback" : "playbacks")") }
        if palettes > 0 { used.append("\(palettes) \(palettes == 1 ? "palette" : "palettes")") }
        var text = "In \(list(used))."
        var empty: [String] = []
        if emptyGroups > 0 { empty.append("\(emptyGroups) \(emptyGroups == 1 ? "group" : "groups")") }
        if emptyCues > 0 { empty.append("\(emptyCues) \(emptyCues == 1 ? "cue" : "cues")") }
        if withEmpties && !empty.isEmpty {
            text += " \(list(empty)) \(emptyGroups + emptyCues == 1 ? "ends" : "end") up empty and \(emptyGroups + emptyCues == 1 ? "stays" : "stay")."
        }
        return text + " Undo brings it all back."
    }
}

/// The current page of playbacks (PBK-03): snapshot object or `page` delta (flattened).
/// Fields missing from a message fall back to a single empty page.
struct PageState: Decodable, Equatable {
    struct Slot: Decodable, Equatable {
        let slot: Int          // 1-based
        let playback: Int?
        /// UI-98, IPC-70: while unfolded, the cue of this strip (nil on the append slot), its level and state.
        let cue: Double?
        let level: Double?
        let active: Bool?
    }

    /// UI-98, IPC-70: the unfolded list; then `number` and `count` are the cue page and cue pages and `slots` are its cues.
    struct Unfold: Decodable, Equatable {
        let playback: Int
        /// The playback page shown before Unfold; optional so an older daemon still decodes.
        let page: Int?
        let cuePage: Int
        let cuePages: Int
        private enum CodingKeys: String, CodingKey { case playback; case page; case cuePage = "cue_page"; case cuePages = "cue_pages" }
    }

    var number = 1
    var count = 1
    var slots: [Slot] = []
    var unfold: Unfold?

    /// UI-98, IPC-70: the playback page; `number` is the cue page while unfolded.
    var playbackPage: Int { unfold?.page ?? number }

    init() {}

    /// UI-70/71: the page without the unfolded levels and states, so a level change alone does not republish `page`.
    var withoutLevels: PageState {
        var copy = self
        copy.slots = slots.map { Slot(slot: $0.slot, playback: $0.playback, cue: $0.cue, level: nil, active: nil) }
        return copy
    }

    private enum CodingKeys: String, CodingKey { case number, count, slots, unfold }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        number = (try? c.decode(Int.self, forKey: .number)) ?? 1
        count = (try? c.decode(Int.self, forKey: .count)) ?? 1
        slots = (try? c.decode([Slot].self, forKey: .slots)) ?? []
        unfold = try? c.decode(Unfold.self, forKey: .unfold)
    }
}

/// PLN-06: a fixture's place on the plan, metres and degrees clockwise from above (0 = facing the back of the stage).
struct Place: Decodable, Equatable {
    let x, y, z, rot: Double
    /// PLN-27: the metres between a bar's cells; absent = 0.1.
    let cellPitch: Double

    private enum CodingKeys: String, CodingKey { case x, y, z, rot, cellPitch = "cell_pitch" }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        x = try c.decode(Double.self, forKey: .x); y = try c.decode(Double.self, forKey: .y)
        z = try c.decode(Double.self, forKey: .z); rot = try c.decode(Double.self, forKey: .rot)
        cellPitch = (try? c.decode(Double.self, forKey: .cellPitch)) ?? 0.1
    }
}

/// One patched fixture (IPC-10, PAT-09). `id` is the internal id, `number` the user number.
/// Every field but `id` falls back to a default so a malformed entry cannot drop a snapshot.
struct FixtureInfo: Decodable, Identifiable, Equatable {
    struct Handle: Decodable, Equatable {
        let page: Int
        let slot: Int
    }

    let id: Int
    let number: Int
    let name: String
    let profile: String
    let mode: String
    let universe: Int
    let address: Int
    let footprint: Int
    /// PAT-29: parked fixtures keep their number and remembered address but make no output.
    let parked: Bool
    /// IPC-42: the mode's cell count, 0 without cells.
    let cells: Int
    let virtualDimmer: Bool
    let handle: Handle?
    /// PLN-06: nil = not placed.
    let place: Place?
    /// Attribute name → group letter (IPC-21); places programmer values in the I/P/C/B columns.
    let attributes: [String: String]
    /// IPC-42: the same for a cell item's values; empty without cells.
    let cellAttributes: [String: String]
    /// Every mode name of the fixture's profile (PAT-09), for the Change Mode dropdown.
    let modes: [String]
    /// PTC-07: attribute → the behaviour that is not default; absent attributes are default.
    let behaviour: [String: FixtureBehaviour]
    let swapPanTilt: Bool
    /// PAT-55: the Grand Master and blackout leave this fixture as it is.
    let ignoreMasters: Bool
    /// IPC-69: the lamp macros its mode has ("lamp_on", "lamp_off", "reset"); empty without.
    let macros: [String]
    /// PLN-19: the engine's kind of fixture; an older engine sends none (bars have cells).
    let kind: PlanKind

    private enum CodingKeys: String, CodingKey {
        case id, number, name, profile, mode, universe, address, footprint, parked, cells, handle, place, attributes, modes, behaviour, macros, kind
        case swapPanTilt = "swap_pan_tilt"
        case ignoreMasters = "ignore_masters"
        case virtualDimmer = "virtual_dimmer"
        case cellAttributes = "cell_attributes"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        number = (try? c.decode(Int.self, forKey: .number)) ?? id
        name = (try? c.decode(String.self, forKey: .name)) ?? ""
        profile = (try? c.decode(String.self, forKey: .profile)) ?? ""
        mode = (try? c.decode(String.self, forKey: .mode)) ?? ""
        universe = (try? c.decode(Int.self, forKey: .universe)) ?? 0
        address = (try? c.decode(Int.self, forKey: .address)) ?? 0
        footprint = (try? c.decode(Int.self, forKey: .footprint)) ?? 0
        parked = (try? c.decode(Bool.self, forKey: .parked)) ?? false
        cells = (try? c.decode(Int.self, forKey: .cells)) ?? 0
        virtualDimmer = (try? c.decode(Bool.self, forKey: .virtualDimmer)) ?? false
        handle = try? c.decode(Handle.self, forKey: .handle)
        place = try? c.decode(Place.self, forKey: .place)
        attributes = (try? c.decode([String: String].self, forKey: .attributes)) ?? [:]
        cellAttributes = (try? c.decode([String: String].self, forKey: .cellAttributes)) ?? [:]
        modes = (try? c.decode([String].self, forKey: .modes)) ?? []
        behaviour = (try? c.decode([String: FixtureBehaviour].self, forKey: .behaviour)) ?? [:]
        swapPanTilt = (try? c.decode(Bool.self, forKey: .swapPanTilt)) ?? false
        ignoreMasters = (try? c.decode(Bool.self, forKey: .ignoreMasters)) ?? false
        macros = (try? c.decode([String].self, forKey: .macros)) ?? []
        kind = (try? c.decode(String.self, forKey: .kind)).flatMap(PlanKind.init(rawValue:)) ?? (cells >= 2 ? .bar : .other)
    }
}

/// PTC-07: how one attribute of a fixture is shaped at the output; every field falls back to its default.
struct FixtureBehaviour: Decodable, Equatable {
    let invert: Bool
    let low: Double
    let high: Double
    let offset: Double
    /// PAT-49: output curve name; "linear" when absent.
    let curve: String
    /// PAT-48: the attribute is frozen (the value may be a number or an {r,g,b} object; the app only needs to know it is there).
    let frozen: Bool

    private enum CodingKeys: String, CodingKey { case invert, low, high, offset, curve, frozen }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        invert = (try? c.decode(Bool.self, forKey: .invert)) ?? false
        low = (try? c.decode(Double.self, forKey: .low)) ?? 0
        high = (try? c.decode(Double.self, forKey: .high)) ?? 1
        offset = (try? c.decode(Double.self, forKey: .offset)) ?? 0
        curve = (try? c.decode(String.self, forKey: .curve)) ?? "linear"
        frozen = c.contains(.frozen)
    }

    var limits: Bool { low != 0 || high != 1 || offset != 0 }
}

/// One manufacturer in a `library.manufacturers` reply (LIB-20), with its model count.
struct LibraryManufacturer: Decodable, Equatable {
    let name: String
    let models: Int
}

/// One mode of a library model: `channels` in a `library.models` reply, `footprint` in a `patch.profile` reply.
struct LibraryMode: Decodable, Equatable {
    let name: String
    let channels: Int

    private enum CodingKeys: String, CodingKey { case name, channels, footprint }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        channels = (try? c.decode(Int.self, forKey: .channels)) ?? (try? c.decode(Int.self, forKey: .footprint)) ?? 0
    }
}

/// One fixture type from `library.models` (LIB-21) or `patch.profile`. The patch profile key is `manufacturer/model`.
struct LibraryModel: Decodable, Equatable {
    let manufacturer: String
    let model: String
    let modes: [LibraryMode]
    let source: String
    var profileKey: String { "\(manufacturer)/\(model)" }

    private enum CodingKeys: String, CodingKey { case manufacturer, model, modes, source }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        manufacturer = try c.decode(String.self, forKey: .manufacturer)
        model = try c.decode(String.self, forKey: .model)
        modes = (try? c.decode([LibraryMode].self, forKey: .modes)) ?? []
        source = (try? c.decode(String.self, forKey: .source)) ?? ""
    }
}

/// OUT-44 / UI-97: one device of an `rdm` reply; the engine's list, shown as sent.
struct RdmDevice: Decodable, Identifiable, Equatable {
    let uid: String
    let node: Int
    let universe: Int
    let manufacturer: String
    let model: String
    let address: Int?
    let footprint: Int?
    let personality: Int?
    let personalities: Int?
    let identify: Bool
    let patched: Int?
    var id: String { uid }
}

private struct RdmReply: Decodable { let devices: [RdmDevice] }

private struct ManufacturersReply: Decodable {
    let query: String?
    let items: [LibraryManufacturer]
}

private struct ModelsReply: Decodable {
    let manufacturer: String?
    let query: String?
    let items: [LibraryModel]
    let truncated: Bool?
}

/// A profile for the editor, and the key (`manufacturer/model`) it was asked under.
struct EditorProfile: Equatable {
    let key: String
    let doc: ProfileDoc
}

struct ProfileSaved: Equatable {
    let manufacturer: String
    let model: String
    let token: Int
}

/// LIB-35: the `library.imported` reply; `token` changes with every reply.
struct GdtfImported: Decodable, Equatable, Identifiable {
    struct Line: Decodable, Equatable {
        let mode: String
        let channel: Int
        let sourceName: String
        let became: String
        private enum CodingKeys: String, CodingKey { case mode, channel, sourceName = "source_name", became }
    }
    struct Report: Decodable, Equatable {
        let channels: [Line]
        let warnings: [String]
    }
    let manufacturer: String
    let model: String
    let modes: [LibraryMode]
    let replaced: Bool
    let report: Report
    var token = 0
    var id: Int { token }
    private enum CodingKeys: String, CodingKey { case manufacturer, model, modes, replaced, report }
}

private struct SavedReply: Decodable {
    let manufacturer: String
    let model: String
}

private struct DocReply: Decodable {
    let profile: ProfileDoc
    let profileKey: String?
    private enum CodingKeys: String, CodingKey { case profileKey = "profile_key", profile }
}

private struct ProfileReply: Decodable {
    let profileKey: String
    let profile: LibraryModel
    private enum CodingKeys: String, CodingKey { case profileKey = "profile_key", profile }
}

/// UI-68: live output (IPC-58) and the watched Views data (IPC-59) apart from EngineClient, so a delta redraws only its readers.
final class LiveOutput: ObservableObject {
    // UI-71 / SNP-06: the moving values are plain (readable by press handlers) and reach the screen through the subjects;
    // only the coarse structure below is published, and only when it changes.
    private(set) var output: [Item: FixtureOutput] = [:]
    private(set) var grid: [Item: [String: GridValue]] = [:]
    private(set) var dmx: (line: Int, channels: [Int])?
    /// The items with output above 0 (the Stage filter).
    @Published private(set) var lit: Set<Item> = []
    /// Per grid row: its attributes and the palette each refers to (the columns, UI-62's one-palette row).
    @Published private(set) var gridShape: [Item: [String: Int?]] = [:]
    /// The watched line's channels, with the line they belong to.
    let dmxSubject = CurrentValueSubject<(line: Int, channels: [Int])?, Never>(nil)
    private var gridRows: [Item: CurrentValueSubject<[String: GridValue]?, Never>] = [:]

    /// UI-68: one observable cell per item, so a tile stripe redraws only when its own output changes.
    private var cells: [Item: OutputCell] = [:]
    func cell(_ item: Item) -> OutputCell {
        if let c = cells[item] { return c }
        let c = OutputCell(); cells[item] = c; return c
    }
    /// The live values of one grid row (nil: none yet).
    func gridRow(_ item: Item) -> CurrentValueSubject<[String: GridValue]?, Never> {
        if let s = gridRows[item] { return s }
        let s = CurrentValueSubject<[String: GridValue]?, Never>(grid[item]); gridRows[item] = s; return s
    }
    /// Sets `output` and the cells of the entries that differ.
    func set(_ entries: [FixtureOutput], replacing: Bool = false) {
        var next = replacing ? [] : lit
        // UI-70, UI-71: the cells' sinks set layers; one outer transaction makes that one commit per message.
        CATransaction.begin(); CATransaction.setDisableActions(true)
        if replacing { output = [:]; for c in cells.values where c.value != nil { c.value = nil } }
        for e in entries {
            output[e.item] = e
            if e.i > 0 { next.insert(e.item) } else { next.remove(e.item) }
            let c = cell(e.item)
            if c.value != e { c.value = e }
        }
        CATransaction.commit()
        if next != lit { lit = next }
    }
    /// IPC-59: rows come whole; the shape is published once, and only when a row's attributes or palettes changed.
    func setGrid(_ rows: [(Item, [String: GridValue])]) {
        var shape = gridShape
        for (item, values) in rows {
            grid[item] = values
            gridRow(item).send(values)
            shape[item] = values.mapValues { $0.palette }
        }
        if shape != gridShape { gridShape = shape }
    }
    func setDMX(line: Int, channels: [Int]) {
        dmx = (line, channels)
        dmxSubject.send((line, channels))
    }
    /// A new watch (or a lost connection): nothing of the old one stays.
    func resetWatched() {
        grid = [:]; dmx = nil
        for s in gridRows.values where s.value != nil { s.send(nil) }
        dmxSubject.send(nil)
        if !gridShape.isEmpty { gridShape = [:] }
    }
}

/// UI-71: not observed by SwiftUI; the tile stripe's layer subscribes to `subject` and sets its colour directly.
final class OutputCell {
    let subject = CurrentValueSubject<FixtureOutput?, Never>(nil)
    var value: FixtureOutput? {
        get { subject.value }
        set { subject.send(newValue) }
    }
}

/// UI-71: the two values that change every tick, sent straight to the AppKit views that draw them.
struct LiveTick: Equatable {
    var level: Double
    /// The running cue transition (raw `live.cue?.progress`; each reader applies its own condition).
    var progress: Double?
    /// FX-60: a size master's factor now.
    var size: Double? = nil
}

/// UI-71: what SwiftUI must still see of a playback: everything but the ticks, plus the coarse thresholds views branch on.
struct LiveKey: Equatable {
    var info: PlaybackInfo?
    /// UI-98: an unfolded strip redraws when its cue or state changes; its level goes by `cueTick`.
    var unfolded: UnfoldedSlot?
    var belowFull = false, warns = false, progressPositive = false, progressBelowOne = false

    init(_ slot: PlaybackSlot) {
        self.init(slot.info)
        unfolded = slot.unfolded
    }

    init(_ info: PlaybackInfo?) {
        self.info = info.map { PlaybackInfo(stored: $0.stored, live: $0.live.withoutTicks) }
        guard let info else { return }
        belowFull = info.live.level < 0.995
        warns = info.levelWarns
        let p = info.live.cue?.progress ?? 0
        progressPositive = p > 0
        progressBelowOne = p < 1
    }
}

/// UI-69: every playback with its live part, and the strips' slots, apart from EngineClient, so a `playback` delta redraws only its readers.
/// UI-71: the published copies change only when something other than a tick does; `current` and `currentSlots` are always fresh.
final class LivePlaybacks: ObservableObject {
    @Published private(set) var playbacks: [PlaybackInfo] = []
    @Published private(set) var slots: [PlaybackSlot] = []
    private(set) var current: [PlaybackInfo] = []
    private(set) var currentSlots: [PlaybackSlot] = []
    private var keys: [LiveKey] = []
    private var slotKeys: [LiveKey] = []
    private var cellKeys: [LiveKey] = []
    /// One cell per strip, so a moving fader redraws only its strip (plain var: the count follows `fadersPerPage`).
    private(set) var slotCells: [SlotCell] = []
    private var ticks: [Int: CurrentValueSubject<LiveTick, Never>] = [:]
    /// UI-98: the level of each unfolded strip (0-based slot index), as `ticks` is for a playback.
    private var cueTicks: [Int: CurrentValueSubject<LiveTick, Never>] = [:]

    func cueTick(_ slot: Int) -> CurrentValueSubject<LiveTick, Never> {
        if let subject = cueTicks[slot] { return subject }
        let subject = CurrentValueSubject<LiveTick, Never>(LiveTick(level: 0, progress: nil))
        cueTicks[slot] = subject
        return subject
    }

    /// The live level and progress of a playback; the AppKit views subscribe, SwiftUI does not.
    func tick(_ id: Int) -> CurrentValueSubject<LiveTick, Never> {
        if let subject = ticks[id] { return subject }
        let live = current.first { $0.id == id }?.live
        let subject = CurrentValueSubject<LiveTick, Never>(LiveTick(level: live?.level ?? 0, progress: live?.cue?.progress, size: live?.size))
        ticks[id] = subject
        return subject
    }

    func sync(playbacks new: [PlaybackInfo], slots newSlots: [PlaybackSlot], cueLevels: [Int: Double] = [:]) {
        current = new
        currentSlots = newSlots
        for p in new {
            let value = LiveTick(level: p.live.level, progress: p.live.cue?.progress, size: p.live.size)
            let subject = tick(p.id)
            if subject.value != value { subject.send(value) }
        }
        for index in newSlots.indices {
            let value = LiveTick(level: cueLevels[index] ?? 0, progress: nil)
            let subject = cueTick(index)
            if subject.value != value { subject.send(value) }
        }
        let newKeys = new.map { LiveKey($0) }
        if newKeys != keys { keys = newKeys; playbacks = new }
        let newSlotKeys = newSlots.map { LiveKey($0) }
        if newSlotKeys != slotKeys { slotKeys = newSlotKeys; slots = newSlots }
        if slotCells.count != newSlots.count {
            slotCells = newSlots.map { SlotCell($0) }
            cellKeys = newSlotKeys
        }
        for (index, cell) in slotCells.enumerated() where cellKeys[index] != newSlotKeys[index] {
            cellKeys[index] = newSlotKeys[index]
            cell.slot = newSlots[index]
        }
    }
}

final class SlotCell: ObservableObject, Identifiable {
    @Published var slot: PlaybackSlot
    var id: Int { slot.id }
    init(_ slot: PlaybackSlot) { self.slot = slot }
}

/// One output node as reported by the daemon (OUT-33, IPC-20). Every field falls back to a default,
/// so an odd entry cannot drop the snapshot it came in.
struct OutputNode: Decodable, Identifiable, Equatable {
    enum State { case ok, degraded, stopped, disabled }

    let id: Int
    let line: Int
    let enabled: Bool
    let name: String
    let kind: String
    let portAddress: Int?
    let target: String?
    let universe: Int?
    let priority: Int?
    let unicast: String?
    let port: String?
    let state: State
    let detail: String?

    private enum CodingKeys: String, CodingKey {
        case id, line, enabled, name, kind, target, universe, priority, unicast, port, state, detail
        case portAddress = "port_address"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = (try? c.decode(Int.self, forKey: .id)) ?? 0
        line = (try? c.decode(Int.self, forKey: .line)) ?? 1
        enabled = (try? c.decode(Bool.self, forKey: .enabled)) ?? true
        name = (try? c.decode(String.self, forKey: .name)) ?? ""
        kind = (try? c.decode(String.self, forKey: .kind)) ?? "?"
        portAddress = try? c.decode(Int.self, forKey: .portAddress)
        target = try? c.decode(String.self, forKey: .target)
        universe = try? c.decode(Int.self, forKey: .universe)
        priority = try? c.decode(Int.self, forKey: .priority)
        unicast = try? c.decode(String.self, forKey: .unicast)
        port = try? c.decode(String.self, forKey: .port)
        switch try? c.decode(String.self, forKey: .state) {
        case "Ok": state = .ok
        case "Stopped": state = .stopped
        case "Disabled": state = .disabled
        default: state = .degraded   // "Degraded" or something newer: show it as a warning
        }
        detail = try? c.decode(String.self, forKey: .detail)
    }

    /// OUT-42: how a node is named for a person, the engine's rule: `serial #3`, `Kerk Eurolite (serial #3)`.
    var label: String {
        let k = kind == "artnet" ? "art-net" : kind
        return name.isEmpty ? "\(k) #\(id)" : "\(name) (\(k) #\(id))"
    }
}

/// A serial port the daemon found (OUT-35). `enttec` is OUT-09's product-string test.
struct SerialPort: Decodable, Identifiable, Equatable {
    let path: String
    let product: String?
    let vid: String?
    let pid: String?
    let enttec: Bool
    var id: String { path }

    private enum CodingKeys: String, CodingKey { case path, product, vid, pid, enttec }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        path = (try? c.decode(String.self, forKey: .path)) ?? ""
        product = try? c.decode(String.self, forKey: .product)
        vid = try? c.decode(String.self, forKey: .vid)
        pid = try? c.decode(String.self, forKey: .pid)
        enttec = (try? c.decode(Bool.self, forKey: .enttec)) ?? false
    }
}

/// Decodes to nil instead of throwing, for fields that must never drop a whole message.
struct Tolerant<T: Decodable>: Decodable {
    let value: T?
    init(from decoder: Decoder) throws { value = try? T(from: decoder) }
}

/// IPC-31: the snapshot nests this under `undo`; the delta carries it at top level.
private struct UndoLabels: Decodable {
    let undo: String?
    let redo: String?
    /// The step Undo would take back, the highest number given, the daemon's run and who made the step;
    /// all nil from an older engine.
    let step: Int?
    let last: Int?
    let run: String?
    let by: String?
}

private struct SnapshotUndo: Decodable { let undo: Tolerant<UndoLabels>? }

/// IPC-58 / UI-60: what one fixture (or cell) outputs now. `rgb` is linear 0..1, nil without colour.
struct FixtureOutput: Decodable, Equatable {
    let item: Item
    let i: Double
    let rgb: [Double]?
    let source: String?
    let tracked: Bool
    let effect: Bool

    private enum CodingKeys: String, CodingKey { case id, i, rgb, source, tracked, effect }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        if let n = try? c.decode(Int.self, forKey: .id) {
            item = Item(fixture: n)
        } else if let t = try? c.decode(String.self, forKey: .id), let it = Item(t) {
            item = it
        } else {
            throw DecodingError.dataCorruptedError(forKey: .id, in: c, debugDescription: "bad output id")
        }
        i = try c.decode(Double.self, forKey: .i)
        rgb = try? c.decode([Double].self, forKey: .rgb)
        source = try? c.decode(String.self, forKey: .source)
        tracked = (try? c.decode(Bool.self, forKey: .tracked)) ?? false
        effect = (try? c.decode(Bool.self, forKey: .effect)) ?? false
    }
}

/// IPC-59: one attribute of one grid row: the value, the palette's number if it is a reference, the source label.
struct GridValue: Decodable {
    let v: ProgrammerValue
    let palette: Int?
    let source: String?
    let tracked: Bool

    private enum CodingKeys: String, CodingKey { case v, palette, source, tracked }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        v = try c.decode(ProgrammerValue.self, forKey: .v)
        palette = try? c.decode(Int.self, forKey: .palette)
        source = try? c.decode(String.self, forKey: .source)
        tracked = (try? c.decode(Bool.self, forKey: .tracked)) ?? false
    }
}

/// IPC-59: the one view this client watches (UI-61).
enum OutputWatch: Equatable {
    case grid
    case dmx(Int)
}

private struct GridMessage: Decodable {
    struct Entry: Decodable {
        let id: Item
        let values: [String: Tolerant<GridValue>]
    }
    let fixtures: [Tolerant<Entry>]
}

private struct DMXMessage: Decodable {
    let line: Int
    let channels: [Int]
}

/// The snapshot carries `output`, the delta `fixtures` (changed entries only).
private struct OutputEntries: Decodable {
    let output: [Tolerant<FixtureOutput>]?
    let fixtures: [Tolerant<FixtureOutput>]?
}

/// One recorded group; `fixtures` are in group order (IPC-10).
struct GroupInfo: Decodable, Identifiable, Equatable {
    let id: Int
    let fixtures: [Item]
    /// PRG-90: absent when empty.
    let legend: String?
    /// UI-12: the legend, else "Group 5".
    var shownLegend: String { legend.flatMap { $0.isEmpty ? nil : $0 } ?? "Group \(id)" }
    /// PRG-90: "Group 5 Pars outside in", or "Group 5" without a legend.
    var title: String { legend.flatMap { $0.isEmpty ? nil : "Group \(id) \($0)" } ?? "Group \(id)" }
}

/// One attribute-group tab I P C G B E S FX (IPC-11).
struct AttributeGroupState: Decodable, Identifiable, Equatable {
    let group: String
    let available: Bool
    let hasValues: Bool
    var id: String { group }

    enum CodingKeys: String, CodingKey {
        case group, available
        case hasValues = "has_values"
    }
}

/// One wheel of the current layout; `value` is 0.0...1.0 (IPC-11).
struct WheelState: Decodable, Identifiable, Equatable {
    let attribute: String
    let value: Double
    let touched: Bool
    let sixteenBit: Bool
    /// PAL-26: the palette the value comes from (first target), nil for a manual or output value.
    let palette: Int?
    /// IPC-46: a target auto-mixes this emitter (LIB-36).
    let auto: Bool
    /// FX-101: the BPM master the Speed wheel's entry follows; absent otherwise.
    let follows: Int?
    var id: String { attribute }

    private enum CodingKeys: String, CodingKey {
        case attribute, value, touched, palette, auto, follows
        case sixteenBit = "sixteen_bit"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        attribute = try c.decode(String.self, forKey: .attribute)
        value = try c.decode(Double.self, forKey: .value)
        touched = try c.decode(Bool.self, forKey: .touched)
        sixteenBit = (try? c.decode(Bool.self, forKey: .sixteenBit)) ?? false
        palette = try? c.decode(Int.self, forKey: .palette)
        auto = (try? c.decode(Bool.self, forKey: .auto)) ?? false
        follows = try? c.decode(Int.self, forKey: .follows)
    }
}

/// One programmer value (IPC-21): a level 0...1 or an sRGB colour 0...1.
enum ProgrammerValue: Decodable, Equatable {
    case level(Double)
    case colour(r: Double, g: Double, b: Double)

    private struct RGB: Decodable { let r, g, b: Double }

    init(from decoder: Decoder) throws {
        if let level = try? decoder.singleValueContainer().decode(Double.self) {
            self = .level(level)
        } else {
            let c = try RGB(from: decoder)
            self = .colour(r: c.r, g: c.g, b: c.b)
        }
    }
}

/// The programmer values of one fixture, by attribute name (IPC-21).
struct ProgrammerContent: Decodable, Identifiable, Equatable {
    let item: Item
    let values: [String: ProgrammerValue]
    /// PAL-26: attribute name → palette id, for the values that are palette references.
    let palettes: [String: Int]
    /// PAL-26: attribute name → progress 0...1 of a palette fade still running; absent once done.
    let fading: [String: Double]
    var id: Item { item }
    var fixture: Int { item.fixture }

    private enum CodingKeys: String, CodingKey { case fixture, values, palettes, fading }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        item = try c.decode(Item.self, forKey: .fixture)
        let raw = (try? c.decode([String: Tolerant<ProgrammerValue>].self, forKey: .values)) ?? [:]
        values = raw.compactMapValues(\.value)
        palettes = (try? c.decode([String: Int].self, forKey: .palettes)) ?? [:]
        fading = (try? c.decode([String: Double].self, forKey: .fading)) ?? [:]
    }
}

/// LIB-39: the `profile.emitter` reply. `status` is `auto`, `no_colour` or `outside_gamut`.
struct EmitterInfo: Decodable, Equatable {
    let name: String
    let cie: [Double]?
    let defaultCie: [Double]?
    let status: String

    private enum CodingKeys: String, CodingKey {
        case name, cie, status
        case defaultCie = "default_cie"
    }
}

/// The first target's colour as HSI hue and saturation plus sRGB, all 0...1 (IPC-22).
struct TargetColour: Decodable, Equatable {
    let hue: Double
    let saturation: Double
    let r: Double
    let g: Double
    let b: Double
    /// IPC-46: correlated colour temperature in K (rounded to 10 by the engine), nil for black.
    var kelvin: Double?
    /// IPC-47: the LEE gel the colour reads as (PRG-69), nil when it matches none.
    var gel: GelRef?
}

/// IPC-47: a gel named by the engine, for the colour reading.
struct GelRef: Decodable, Equatable {
    let range: String
    let number: Int
    let name: String
}

/// IPC-47: one row of `library.gels`; r g b are the engine's colour (drawing only).
struct Gel: Decodable, Equatable, Identifiable {
    let number: Int
    let name: String
    let r: Double
    let g: Double
    let b: Double
    var id: Int { number }
}

private struct GelsReply: Decodable { let gels: [Gel] }

/// PAL-26: `in_use` = palettes the programmer references, `relevant` = palettes that resolve
/// something for a target (all of them when nothing is selected).
struct PaletteUse: Decodable, Equatable {
    var inUse: [Int] = []
    var relevant: [Int] = []

    init() {}

    private enum CodingKeys: String, CodingKey {
        case inUse = "in_use"
        case relevant
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        inUse = (try? c.decode([Int].self, forKey: .inUse)) ?? []
        relevant = (try? c.decode([Int].self, forKey: .relevant)) ?? []
    }
}

/// The automatic icon the engine computes from a palette's values (PAL-21): colours as sRGB 0...1,
/// pan/tilt points 0...1, or the first stored attribute with its value.
enum AutoIcon: Decodable, Equatable {
    struct RGB: Decodable, Equatable { let r, g, b: Double }
    struct Point: Equatable { let pan, tilt: Double }

    case colours([RGB])
    case position([Point])
    case value(attribute: String, value: Double)

    private struct Raw: Decodable {
        struct Value: Decodable { let attribute: String; let value: Double }
        let colours: [RGB]?
        let position: [[Double]]?
        let value: Value?
    }

    init(from decoder: Decoder) throws {
        let raw = try Raw(from: decoder)
        if let colours = raw.colours, !colours.isEmpty {
            self = .colours(colours)
        } else if let points = raw.position, !points.isEmpty {
            self = .position(points.compactMap { $0.count == 2 ? Point(pan: $0[0], tilt: $0[1]) : nil })
        } else if let v = raw.value {
            self = .value(attribute: v.attribute, value: v.value)
        } else {
            throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "no auto icon"))
        }
    }
}

/// One palette (PAL-25). `id` is the engine's internal id (references use it), `number` the user
/// number (commands use it). `window` is `Colours`, `Positions` or `Beams`; `handle` is 1-based.
struct PaletteInfo: Decodable, Identifiable, Equatable {
    let id: Int
    let number: Int
    let window: String
    let handle: Int
    let legend: String
    /// A picked icon id of the app's library, else nil (the auto icon is drawn).
    let icon: String?
    let autoIcon: AutoIcon?
    /// `G`, `S` or `N`.
    let kind: String
    /// Attribute groups the palette holds, in I P C G B E S FX order.
    let groups: [String]
    /// FX-39: the effect entries the palette holds (key absent when none).
    let effects: [PaletteEffect]

    private enum CodingKeys: String, CodingKey {
        case id, number, window, handle, legend, icon, kind, groups, effects
        case autoIcon = "auto_icon"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(Int.self, forKey: .id)
        number = try c.decode(Int.self, forKey: .number)
        window = try c.decode(String.self, forKey: .window)
        handle = try c.decode(Int.self, forKey: .handle)
        legend = (try? c.decode(String.self, forKey: .legend)) ?? ""
        icon = try? c.decode(String.self, forKey: .icon)
        autoIcon = try? c.decode(AutoIcon.self, forKey: .autoIcon)
        kind = (try? c.decode(String.self, forKey: .kind)) ?? "N"
        groups = (try? c.decode([String].self, forKey: .groups)) ?? []
        effects = ((try? c.decode([Tolerant<PaletteEffect>].self, forKey: .effects)) ?? []).compactMap(\.value)
    }
}

/// PLN-06: the plan grid in metres.
struct PlanSettings: Decodable, Equatable {
    let planGrid: Double
    private enum CodingKeys: String, CodingKey { case planGrid = "plan_grid" }
}

/// PAL-25: master fade time (s), master overlap (%) and the default Record By (`Channel` / `Mixed`).
struct PaletteSettings: Decodable, Equatable {
    let time: Double
    let overlap: Double
    let recordBy: String

    private enum CodingKeys: String, CodingKey {
        case time, overlap
        case recordBy = "record_by"
    }
}

/// PRG-43: how Clear unwinds, what it does to LTP attributes, and the Rem Dim level (IPC-33).
struct ProgrammerSettings: Decodable, Equatable {
    let clearPrecedence: String
    let clearLtp: String
    let lowlightLevel: Double
    let channelLevels: String

    private enum CodingKeys: String, CodingKey {
        case clearPrecedence = "clear_precedence", clearLtp = "clear_ltp", lowlightLevel = "lowlight_level"
        case channelLevels = "channel_levels"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        clearPrecedence = try c.decode(String.self, forKey: .clearPrecedence)
        clearLtp = try c.decode(String.self, forKey: .clearLtp)
        lowlightLevel = try c.decode(Double.self, forKey: .lowlightLevel)
        channelLevels = try c.decodeIfPresent(String.self, forKey: .channelLevels) ?? "TwoDigit"
    }
}

/// UI-33: the selection grid of IPC-48. The name is derived for display only, from the PRG-75 mapping.
struct GridState: Decodable, Equatable {
    var wings = 1, groups = 0, blocks = 1
    var flip = false

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        wings = (try? c.decode(Int.self, forKey: .wings)) ?? 1
        groups = (try? c.decode(Int.self, forKey: .groups)) ?? 0
        blocks = (try? c.decode(Int.self, forKey: .blocks)) ?? 1
        flip = (try? c.decode(Bool.self, forKey: .flip)) ?? false
    }
    private enum CodingKeys: String, CodingKey { case wings, groups, blocks, flip }

    /// The shortcut this grid matches (`Divide` shows as `Blocks`); nil = none.
    var shortcut: String? {
        if wings == 2 && groups == 0 && blocks == 1 { return flip ? "InsideOut" : "OutsideIn" }
        guard wings == 1, !flip else { return nil }
        if groups == 0 && blocks > 1 { return "Blocks" }
        if groups == 2 && blocks == 1 { return "OddEven" }
        if groups >= 2 && blocks == 1 { return "OneIn" }
        if groups >= 2 && blocks > 1 { return "NIn" }
        return nil
    }

    /// The tag text: `1 IN 3`, `ODD/EVEN`, `2 IN 4`, `BLOCKS 2`, `OUTSIDE IN`, `INSIDE OUT`, else `W2 G3 B1`.
    var name: String {
        switch shortcut {
        case "InsideOut": return "INSIDE OUT"
        case "OutsideIn": return "OUTSIDE IN"
        case "Blocks": return "BLOCKS \(blocks)"
        case "OddEven": return "ODD/EVEN"
        case "OneIn": return "1 IN \(groups)"
        case "NIn": return "\(blocks) IN \(groups)"
        default: return "W\(wings) G\(groups) B\(blocks)"
        }
    }
}

/// Mirror of the engine's programmer state (IPC-11). Fields missing from a
/// message fall back to empty so a malformed message cannot drop a snapshot.
struct ProgrammerState: Decodable, Equatable {
    var selection: [Item] = []
    var targets: [Item] = []
    var activeGroup: String = ""
    var attributeGroups: [AttributeGroupState] = []
    var wheels: [WheelState] = []
    var inProgrammer: [Item] = []
    /// `Hsi`, `Rgb` or `Cmy` (IPC-11, PRG-30).
    var colourModel: String = "Hsi"
    /// IPC-21: programmer values per fixture; IPC-22: the first target's colour, nil without one.
    var contents: [ProgrammerContent] = []
    var colour: TargetColour?
    /// PAL-26: palette ids referenced in the programmer, and those relevant to the selection.
    var palettes = PaletteUse()
    /// IPC-32: fixture id → attributes that Locate drives; Highlight on or off.
    var located: [Item: [String]] = [:]
    var highlight = false
    /// IPC-43: the Fan curve while Fan is on (nil = off) and the last curve used.
    var fan: String?
    var fanCurve = "Line"
    /// FX-33: the programmer's effect entries; FX-17: the wheels are the effect wheels; FX-37: the
    /// 1-based catalogue ids of the looks some target can run.
    var effects: [EffectEntry] = []
    var effectWheels = false
    var runnableLooks: [Int] = []
    /// IPC-48: the selection grid (nil = off), the stage (nil = all), each selection item's grid position
    /// (0-based, in selection order) and the number of positions.
    var grid: GridState?
    var stage: Int?
    var positions: [Int] = []
    var positionCount = 0

    init() {}

    enum CodingKeys: String, CodingKey {
        case selection, targets, wheels, contents, colour, palettes, located, highlight, fan, effects, grid, stage, positions
        case positionCount = "position_count"
        case effectWheels = "effect_wheels"
        case runnableLooks = "runnable_looks"
        case activeGroup = "active_group"
        case attributeGroups = "attribute_groups"
        case inProgrammer = "in_programmer"
        case colourModel = "colour_model"
        case fanCurve = "fan_curve"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        selection = (try? c.decode([Item].self, forKey: .selection)) ?? []
        targets = (try? c.decode([Item].self, forKey: .targets)) ?? []
        activeGroup = (try? c.decode(String.self, forKey: .activeGroup)) ?? ""
        attributeGroups = (try? c.decode([AttributeGroupState].self, forKey: .attributeGroups)) ?? []
        wheels = (try? c.decode([WheelState].self, forKey: .wheels)) ?? []
        inProgrammer = (try? c.decode([Item].self, forKey: .inProgrammer)) ?? []
        colourModel = (try? c.decode(String.self, forKey: .colourModel)) ?? "Hsi"
        contents = ((try? c.decode([Tolerant<ProgrammerContent>].self, forKey: .contents)) ?? []).compactMap(\.value)
        colour = try? c.decode(TargetColour.self, forKey: .colour)
        palettes = (try? c.decode(PaletteUse.self, forKey: .palettes)) ?? PaletteUse()
        let rawLocated = (try? c.decode([String: [String]].self, forKey: .located)) ?? [:]
        located = Dictionary(rawLocated.compactMap { key, value in Item(key).map { ($0, value) } }, uniquingKeysWith: { a, _ in a })
        highlight = (try? c.decode(Bool.self, forKey: .highlight)) ?? false
        fan = try? c.decode(String.self, forKey: .fan)
        fanCurve = (try? c.decode(String.self, forKey: .fanCurve)) ?? "Line"
        effects = ((try? c.decode([Tolerant<EffectEntry>].self, forKey: .effects)) ?? []).compactMap(\.value)
        effectWheels = (try? c.decode(Bool.self, forKey: .effectWheels)) ?? false
        runnableLooks = (try? c.decode([Int].self, forKey: .runnableLooks)) ?? []
        grid = try? c.decode(GridState.self, forKey: .grid)
        stage = try? c.decode(Int.self, forKey: .stage)
        positions = (try? c.decode([Int].self, forKey: .positions)) ?? []
        positionCount = (try? c.decode(Int.self, forKey: .positionCount)) ?? 0
    }

    /// FX-18: the entry the editor shows.
    var currentEffect: EffectEntry? { effects.first(where: \.current) }
}

/// `programmer.wheel` resolution (IPC-13); raw values are the wire strings.
enum WheelResolution: String {
    case normal = "Normal", fine = "Fine", coarse = "Coarse"
}

/// ISO-8601 UTC as the daemon writes it, with or without fractional seconds (SHW-15).
private func parseISODate(_ text: String) -> Date? {
    (try? Date(text, strategy: .iso8601)) ?? (try? Date(text, strategy: Date.ISO8601FormatStyle(includingFractionalSeconds: true)))
}

/// AST-04: the assistant switch and the number of connected assistants.
struct AssistantState: Decodable, Equatable { let allowed: Bool; let connected: Int }

/// RMT-15: the phone remote's state as the engine reports it; the password is never part of it.
struct RemoteState: Decodable, Equatable {
    var on = false
    var username: String?
    var port = 7320
    var addresses: [String] = []
    var clients = 0
    /// RMT-31: the Easy page's own switch and tablet count.
    struct Easy: Decodable, Equatable { var on = false; var clients = 0 }
    var easy: Easy?
}

/// LNK-04: Mac 1's network login as the engine reports it; the password is never part of it.
struct LinkState: Decodable, Equatable {
    struct Client: Decodable, Equatable { var name: String; var address: String }
    var on = false
    var port = 7322
    var name = ""
    var addresses: [String] = []
    var clients: [Client] = []
}

/// The Easy view (EZY-04): the snapshot's `easy` and the `easy` delta. Tolerant like the rest: an odd tile or section
/// stays as an empty placeholder, so the indexes `easy.tap` and `easy.level` count by still match the engine's.
struct EasyState: Decodable, Equatable {
    struct Tile: Decodable, Equatable {
        /// `look`, `list`, `fader`, `grand_master`, `blackout`; anything else is drawn greyed and does nothing.
        var kind = ""
        var playback: Int?
        /// Percent 1...100; nil = 100.
        var max: Double?
        var legend: String?

        init() {}
        private enum CodingKeys: String, CodingKey { case kind, playback, max, legend }
        init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            kind = (try? c.decode(String.self, forKey: .kind)) ?? ""
            playback = try? c.decode(Int.self, forKey: .playback)
            max = try? c.decode(Double.self, forKey: .max)
            legend = try? c.decode(String.self, forKey: .legend)
        }
    }
    struct Section: Decodable, Equatable {
        var name = ""
        var solo = false
        var tiles: [Tile] = []

        init() {}
        private enum CodingKeys: String, CodingKey { case name, solo, tiles }
        init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            name = (try? c.decode(String.self, forKey: .name)) ?? ""
            solo = (try? c.decode(Bool.self, forKey: .solo)) ?? false
            tiles = ((try? c.decode([Tolerant<Tile>].self, forKey: .tiles)) ?? []).map { $0.value ?? Tile() }
        }
    }
    var sections: [Section] = []
    var hasCode = false

    init() {}
    private enum CodingKeys: String, CodingKey { case sections, hasCode = "has_code" }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        sections = ((try? c.decode([Tolerant<Section>].self, forKey: .sections)) ?? []).map { $0.value ?? Section() }
        hasCode = (try? c.decode(Bool.self, forKey: .hasCode)) ?? false
    }
}

/// The open show (SHW-15): name, last successful autosave and whether autosave works. An empty
/// name means no snapshot has arrived yet.
struct ShowState: Decodable, Equatable {
    var name = ""
    var savedAt: Date?
    var autosaveOk = true

    init() {}

    private enum CodingKeys: String, CodingKey {
        case name
        case savedAt = "saved_at"
        case autosaveOk = "autosave_ok"
    }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = (try? c.decode(String.self, forKey: .name)) ?? ""
        savedAt = (try? c.decode(String.self, forKey: .savedAt)).flatMap(parseISODate)
        autosaveOk = (try? c.decode(Bool.self, forKey: .autosaveOk)) ?? true
    }

    /// SHW-16: "not saved yet", "saved 4 s ago", above 59 s "saved 2 min ago".
    func ageText(now: Date) -> String {
        guard let savedAt else { return "not saved yet" }
        let s = max(0, Int(now.timeIntervalSince(savedAt)))
        return s < 60 ? "saved \(s) s ago" : "saved \(s / 60) min ago"
    }
}

/// One saved show in the shows folder (SHW-15 `show.list`).
struct ShowEntry: Decodable, Identifiable, Equatable {
    let name: String
    let modified: Date?
    var id: String { name }

    private enum CodingKeys: String, CodingKey { case name, modified }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        modified = (try? c.decode(String.self, forKey: .modified)).flatMap(parseISODate)
    }
}

/// UI-89, SHW-27: what another show offers to merge; `to` is the engine's proposed fixture map.
struct MergeContents: Decodable, Equatable {
    struct Fixture: Decodable, Equatable, Identifiable {
        let number: Int, name: String, profile: String, mode: String?, to: Int?
        var id: Int { number }
    }
    struct Group: Decodable, Equatable, Identifiable { let number: Int, legend: String; var id: Int { number } }
    struct Palette: Decodable, Equatable, Identifiable { let number: Int, window: String, legend: String; var id: Int { number } }
    struct Playback: Decodable, Equatable, Identifiable {
        let page: Int, slot: Int, legend: String, kind: String, cues: Int
        var id: String { "\(page).\(slot)" }
    }
    let name: String
    var fixtures: [Fixture] = []
    var groups: [Group] = []
    var palettes: [Palette] = []
    var playbacks: [Playback] = []

    private enum CodingKeys: String, CodingKey { case name, fixtures, groups, palettes, playbacks }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        fixtures = (try? c.decode([Fixture].self, forKey: .fixtures)) ?? []
        groups = (try? c.decode([Group].self, forKey: .groups)) ?? []
        palettes = (try? c.decode([Palette].self, forKey: .palettes)) ?? []
        playbacks = (try? c.decode([Playback].self, forKey: .playbacks)) ?? []
    }
}

/// UI-89, SHW-28..31: where the engine would put (dry run) or put the ticked objects.
struct MergePlan: Decodable, Equatable {
    struct Placed: Decodable, Equatable, Identifiable {
        let kind: String, from: String, to: String, brought: Bool
        var id: String { kind + from }
    }
    var dryRun = true
    var placed: [Placed] = []
    var leftOutFixtures: [Int] = []
    var leftOutValues = 0

    private enum CodingKeys: String, CodingKey { case dryRun = "dry_run", placed, leftOut = "left_out" }
    private enum LeftKeys: String, CodingKey { case fixtures, values }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        dryRun = (try? c.decode(Bool.self, forKey: .dryRun)) ?? true
        placed = (try? c.decode([Placed].self, forKey: .placed)) ?? []
        if let l = try? c.nestedContainer(keyedBy: LeftKeys.self, forKey: .leftOut) {
            leftOutFixtures = (try? l.decode([Int].self, forKey: .fixtures)) ?? []
            leftOutValues = (try? l.decode(Int.self, forKey: .values)) ?? 0
        }
    }
}

/// UI-104, PAT-53: what the engine would patch from an MVR (a dry run); the app computes none of it.
struct MvrPlan: Decodable, Equatable {
    struct Place: Decodable, Equatable { let x: Double, y: Double, z: Double }
    struct Fixture: Decodable, Equatable, Identifiable {
        let uuid: String, name: String, number: Int, mode: String
        let profile: String?, universe: Int?, address: Int?, place: Place?, clash: String?
        var id: String { uuid }
    }
    let fixtures: [Fixture]
    var profiles: [String] = []
    var stage = false

    private enum CodingKeys: String, CodingKey { case fixtures, profiles, stage }
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        fixtures = try c.decode([Fixture].self, forKey: .fixtures)
        profiles = try c.decodeIfPresent([String].self, forKey: .profiles) ?? []
        stage = try c.decodeIfPresent(Bool.self, forKey: .stage) ?? false
    }
}

/// UI-39: one line of the Messages sheet; `level` is "warning", "notice" or "error".
struct MessageLine: Identifiable {
    let id = UUID()
    let at: Date
    let level: String
    let message: String
}

/// Thin IPC client: WebSocket to cmdmx-daemon (specs/modules/ipc.md, IPC-03..09).
/// Holds no lighting logic; local state is a mirror of the engine's snapshot and deltas.
@MainActor
@Observable
final class EngineClient {
    private(set) var connection: EngineConnection = .offline
    /// Attributes a Fine step was sent on since the app started (IPC-16: one decimal).
    private(set) var fineUsed: Set<String> = []
    /// From the engine's settings snapshot. Never hard-code 8 or 10.
    private(set) var fadersPerPage: Int = 8
    /// PBK-03: the current page and the playback each slot holds; `slots` is derived from it.
    private(set) var page = PageState()
    /// UI-98: `page` with the unfolded levels, which `page` leaves out so a fader move does not redraw its readers (UI-70).
    private var pageLive = PageState()
    /// UI-69: the playbacks and slots live in `livePlaybacks`; these read the current value (press handlers, stored reads).
    /// A view that shows a live value declares `@EnvironmentObject LivePlaybacks` too.
    let livePlaybacks = LivePlaybacks()
    /// UI-69, UI-110: the getters read `storedRevision` so a view without `LivePlaybacks` still redraws on a stored change.
    var slots: [PlaybackSlot] { _ = storedRevision; return livePlaybacks.currentSlots }
    /// PBK-35: every playback, sorted by id (the engine's order); `slots` and the Active
    /// playbacks window are derived from it.
    var playbacks: [PlaybackInfo] { _ = storedRevision; return livePlaybacks.current }
    /// PBK-35: the ten pages' legends, `dbo` and the cue / release settings; nil until the snapshot.
    private(set) var pages: [PageLegend] = []
    private(set) var dbo = false
    private(set) var playbackSettings: PlaybackSettings?
    /// CUE-26: the connected list (the Go block, Space and the Cue list window act on it), or nil.
    private(set) var connected: Int?
    /// CUE-54: the last `cue.view` reply (this client only), and a counter that goes up with every
    /// stored change (snapshot, `playbacks` delta) so an open Cue view asks again.
    private(set) var cueView: CueViewReply?
    /// IPC-54: the answer to the last `usage` ask.
    private(set) var usage: UsageReply?
    /// UI-57, IPC-60: the answers to the last `why` and `usage` detail asks.
    private(set) var why: WhyReply?
    private(set) var usageDetail: UsageDetail?
    /// IPC-57: the answer to the last `update.targets` ask.
    private(set) var updateTargets: UpdateTargetsAnswer?
    /// UI-47: the palette delete message still waiting for its count, and the text it showed.
    private var pendingDelete: (key: String, shown: String, named: String)?
    /// IPC-66: a single group or playback being moved, with the controls that name it (once `usage` answers).
    private var pendingMove: (group: Int?, playback: Int?, to: String, from: String, controls: [UsageReply.Control])?
    /// CTL-74: the groups, palettes and playbacks the shown mapping was last asked against.
    private var objectsKey = ""
    private var objectsSeen = false
    private(set) var storedRevision = 0
    /// Stored part and shown live part per playback id, so a page switch shows the right values at once.
    private var playbackStored: [Int: PlaybackStored] = [:]
    private var playbackLive: [Int: PlaybackLive] = [:]
    private(set) var grandMaster: Double = 1.0
    /// Latest `warning` / `error` / `notice` message from the engine; cleared when a
    /// `programmer.command` is sent (IPC-17).
    private(set) var lastMessage: String? { didSet { lastMessageLevel = nil } }
    /// UI-99: the engine's level of `lastMessage` ("notice", "warning", "error"); nil for the app's own texts (amber).
    private(set) var lastMessageLevel: String?
    /// UI-38, IPC-50: the engine's lock; the cover follows it.
    private(set) var locked = false
    /// UI-90, IPC-67: the programmer is Blind (frozen for the stage).
    private(set) var blind = false
    /// UI-91, PAL-36: the palette being edited (the programmer is set aside), else nil.
    struct Editing: Decodable, Equatable { let number: Int; let legend: String? }
    private(set) var editing: Editing?
    /// UI-91: the engine's refusal text while editing; the function buttons it refuses carry it as their tooltip.
    var editingTip: String? { editing.map { "Editing palette \($0.number)\($0.legend.flatMap { $0.isEmpty ? nil : " " + $0 } ?? ""): Save or Cancel first" } }
    /// UI-92: the engine's question before a change reaches the stage; the command to resend with `confirm`.
    struct OnStageAsk: Identifiable { let id = UUID(); let message: String; let cmd: String; let fields: [String: Any] }
    var onStageAsk: OnStageAsk?
    /// UI-92: this app's latest edit sent in Blind. The daemon guards every edit command (`Engine::guarded`), not only
    /// IPC-67's list, so every one is kept and the newest wins.
    private var lastGuarded: (cmd: String, fields: [String: Any], at: Date)?
    /// UI-85: whether the engine keeps a lock code for surfaces; never the code.
    private(set) var lockCodeSaved = false
    /// AST-04, AST-08: whether an assistant may change the show, and how many are connected.
    private(set) var assistantAllowed = false
    private(set) var assistantConnected = 0
    static let shared = EngineClient()
    /// UI-39: the Messages sheet's history, oldest first, at most `messageCap` lines. Merged from the
    /// engine's snapshot (IPC-51) plus the app's own lines; `unseenMessages` counts warnings and errors
    /// since the sheet was last open.
    private(set) var messageLog: [MessageLine] = []
    private(set) var unseenMessages = 0
    private static let messageCap = 500
    private var launcherNotes: AnyCancellable?
    private var launcherStops: AnyCancellable?
    /// IPC-31: what Undo / Redo would do now; nil when there is nothing.
    private(set) var undoLabel: String?
    /// UI-79: this app has sent an edit of its own; until then the undo history may hold earlier work.
    private(set) var ownEdit = false
    private var editSent = false
    /// UI-79: the step (its number, else its label) and author a first Undo asked to confirm.
    private var undoAsked: String?
    /// IPC-31: `step`, `by` and `last` of the step Undo would take back; no view reads them.
    @ObservationIgnored private var undoStep: Int?
    @ObservationIgnored private var undoBy: String?
    @ObservationIgnored private var undoLast: Int?
    /// UI-79: the daemon's run, and `last` of the first snapshot; 0 once the run has changed.
    @ObservationIgnored private var undoOpened: (run: String?, last: Int?)?
    /// UI-79: the step Undo would take back was made while this app was open.
    private var undoSinceOpen = false
    /// UI-79: the Undo key reads "(earlier)" until this app has edited, unless the step is newer than this app.
    var undoEarlier: Bool { !ownEdit && undoLabel != nil && !undoSinceOpen }
    /// UI-80: the text of the last engine notice, so a change of workspace or screen can end it.
    private var noticeText: String?
    private(set) var redoLabel: String?
    /// IPC-10..12: all straight from the snapshot / deltas.
    private(set) var fixtures: [FixtureInfo] = []
    /// IPC-58 / UI-60: live output per fixture or cell; the app draws it and animates nothing (FX-41).
    let live = LiveOutput()
    /// ZON-15: the zones and the media library; their previews are not published (UI-71), they go through `liveZones`.
    private(set) var zones: [ZoneInfo] = []
    private(set) var media: [MediaInfo] = []
    /// MED-07: progress of a running collect; nil when none runs.
    private(set) var collect: (done: Int, total: Int)?
    /// ZON-14: the NDI runtime and the sources the daemon found; `ndi.sources` asks for 10 s more.
    private(set) var ndi = NdiState()
    let liveZones = LiveZones()
    /// IPC-59 / UI-61: the watched view's last replies, cleared when the watch changes and when offline.
    private var watching: OutputWatch?
    /// `patch.profile` replies in full, by profile key: the DMX view names a channel from them (UI-61).
    private(set) var profileDocs: [String: ProfileDoc] = [:]
    private(set) var groups: [GroupInfo] = []
    /// PAL-25: all palettes, sorted by number.
    private(set) var palettes: [PaletteInfo] = []
    /// FX-32: the look gallery and raw shapes; snapshot only.
    private(set) var effectCatalogue = EffectCatalogue()
    /// FX-17: the Shapes workspace is on show; sent again after a reconnect.
    private var effectWheelsWanted = false
    /// PAL-25: the engine's master time, overlap and default Record By; nil until the snapshot.
    private(set) var paletteSettings: PaletteSettings?
    /// PLN-16: the plan grid in metres (`plan_settings`, snapshot and delta).
    private(set) var planGrid: Double = 0.5
    /// PRG-43: Clear order, LTP on Clear and the Rem Dim level; nil until the snapshot.
    private(set) var programmerSettings: ProgrammerSettings?
    /// Replies to the last `library.manufacturers` / `library.models` (this client only, LIB-20..21).
    private(set) var libraryManufacturers: [LibraryManufacturer] = []
    private(set) var libraryModels: [LibraryModel] = []
    private(set) var libraryModelsTruncated = false
    /// `patch.profile` replies by profile key, for the "In this show" modes (LIB-22).
    private(set) var profileCache: [String: LibraryModel] = [:]
    /// LIB-23: the full profile the editor asked for (`patch.profile` or `library.profile`), and the last
    /// `library.saved` reply (the token changes with every reply so repeated saves fire `onChange`).
    private(set) var editorProfile: EditorProfile?
    private(set) var profileSaved: ProfileSaved?
    private(set) var gdtfImported: GdtfImported?
    /// LIB-41: the last `library.deleted` reply (token as in `profileSaved`).
    private(set) var profileDeleted: ProfileSaved?
    /// LIB-39: latest `profile.emitter` reply per emitter name.
    private(set) var emitterInfo: [String: EmitterInfo] = [:]
    /// IPC-47 / UI-32: the LEE table, asked once per connection.
    private(set) var gels: [Gel] = []
    /// UI-97: the last `rdm` reply (the whole list, replaced each time) and whether a Discover is out.
    private(set) var rdmDevices: [RdmDevice] = []
    private(set) var rdmDiscovering = false
    private var editorAsk: String?
    /// What was asked last (empty = nil); a reply that echoes something else is stale and dropped.
    private var lastManufacturersQuery: String?
    private var lastModelsAsk: [String?] = [nil, nil]
    private(set) var programmer = ProgrammerState()
    /// IPC-20: one entry per output node; empty while offline (the state is unknown then).
    private(set) var outputs: [OutputNode] = []
    private(set) var serialPorts: [SerialPort] = []
    /// CTL-39: devices, mappings, Learn, the last input, OSC and the unit order; empty while offline.
    private(set) var control = ControlState()
    /// The mapping the Control screen shows (reply to `control.mapping`, CTL-40); nil until asked.
    private(set) var controlMapping: ControlMappingDoc?
    private var shownMapping: String?
    /// SHW-15: the open show; keeps the last known value while offline. `shows` is the reply to the
    /// last `show.list` (this client only).
    private(set) var show = ShowState()
    /// EZY-04: the show's Easy view; a view with no tiles counts as none (`hasEasyView`).
    private(set) var easy = EasyState()
    var hasEasyView: Bool { easy.sections.contains { !$0.tiles.isEmpty } }
    /// EZY-13: the engine accepted `easy.leave` (answered to this app only).
    let easyLeft = PassthroughSubject<Void, Never>()
    private(set) var shows: [ShowEntry] = []
    /// UI-89: the merge sheet's contents of the other show and the latest plan (this client only).
    private(set) var mergeContents: MergeContents?
    private(set) var mergePlan: MergePlan?
    /// UI-104: the latest plan of the MVR import sheet (this client only).
    private(set) var mvrPlan: MvrPlan?
    /// SHW-22: the shows folder's absolute path, from the last `show.list`.
    private(set) var showsDir: String?
    /// MED-09: the media folder's absolute path, from the last `show.list`.
    private(set) var mediaDir: String?
    /// RMT-15: the phone remote; default off until the snapshot says otherwise.
    private(set) var remote = RemoteState()
    /// LNK-04: Mac 1's network login; default off until the snapshot says otherwise.
    private(set) var link = LinkState()
    /// LNK-10..12, 16: Mac 1's name when this app operates another Mac's engine.
    var mac1: String? { linkConsole.map { $0.name.isEmpty ? "Mac 1" : $0.name } }

    /// UI-22 / IPC-05 "touch": playback ids and the GM held by this client's pointer. While held,
    /// engine levels are parked here (not shown) so the bar follows the finger. After release the
    /// parking goes on until the engine echoes the level sent last (or `settleTimeout` passes), so
    /// older echoes still in flight never show; then the parked level is shown.
    private var heldFaders: [Int: Double?] = [:]
    private var settling: Set<Int> = []
    private var lastSent: [Int: Double] = [:]
    private var gmHeld = false
    private var gmSettling = false
    private var gmLastSent: Double?
    private var gmEngineLevel: Double?
    private var releaseTasks: [Int: Task<Void, Never>] = [:]  // key 0 = GM, else playback id
    private let settleTimeout: UInt64 = 1_000_000_000
    private let echoEpsilon = 0.001

    /// LNK-13: the other Mac's console this app operates, or nil for this Mac's own engine (LNK-14).
    private(set) var linkConsole: LinkConsole?
    /// LNK-03: the login's refusal ("Wrong password", ...), shown in the status bar; cleared by a snapshot.
    private(set) var linkError: String?
    /// LNK-14: the Keychain holds no password for the console, so the main screen opens the Connect sheet.
    private(set) var linkNeedsPassword = false
    /// LNK-13: a logged-in socket from `connect(to:password:)`; the next attempt takes it instead of opening one.
    private var handover: URLSessionWebSocketTask?
    private var url: URL? { linkConsole.map(\.url) ?? URL(string: "ws://127.0.0.1:\(EngineClient.ipcPort)") }
    private var socket: URLSessionWebSocketTask?

    /// The engine's WebSocket port (IPC-08): `--ipc-port <n>` (1...65535), else 7319.
    nonisolated static let ipcPort: Int = {
        let args = CommandLine.arguments
        guard let i = args.firstIndex(of: "--ipc-port") else { return 7319 }
        if i + 1 < args.count, let n = Int(args[i + 1]), (1...65535).contains(n) { return n }
        FileHandle.standardError.write(Data("ignoring invalid --ipc-port, using 7319\n".utf8))
        return 7319
    }()

    /// The protocol version this app speaks (IPC-41); the one place to bump.
    nonisolated static let protocolVersion = 1
    /// The engine's version ("v1", or "no version") while its snapshot named another; nothing
    /// from it is shown.
    private(set) var protocolMismatch: String?

    init() {
        // LNK-14: `--connect <address>[:port]` for the run, else the choice kept per Mac; saved only once a login succeeds.
        let args = CommandLine.arguments
        if let i = args.firstIndex(of: "--connect"), i + 1 < args.count, let c = LinkConsole.parse(args[i + 1]) {
            linkConsole = c
        } else {
            linkConsole = LinkConsole.saved
        }
        rebuildSlots()
        liveZones.send = { [weak self] cmd, fields in self?.sendJSON(cmd, fields, ask: true) }   // ZON-15: not an edit
        // UI-39: the launcher's notes (REL-12, 24..28); the sheet gets a line per change of text, not per attempt (REL-28).
        launcherNotes = DaemonLauncher.shared.$note.removeDuplicates().compactMap { $0 }
            .sink { [weak self] in self?.addMessage(level: "warning", message: $0, at: Date()) }
        launcherStops = DaemonLauncher.shared.stopLine.removeDuplicates()   // REL-30: an engine that keeps failing alike, one line (REL-28)
            .sink { [weak self] in self?.addMessage(level: "error", message: $0, at: Date()) }
        Task { await connectForever() }
    }

    func messagesSeen() { unseenMessages = 0 }

    private func addMessage(level: String, message: String, at: Date) {
        messageLog.append(MessageLine(at: at, level: level, message: message))
        if messageLog.count > Self.messageCap { messageLog.removeFirst(messageLog.count - Self.messageCap) }
        if level != "notice" { unseenMessages += 1 }
    }

    /// IPC-51: a missing or unparsable timestamp counts as now.
    private static let isoDates = ISO8601DateFormatter()
    private static func messageDate(_ at: String?) -> Date {
        at.flatMap { isoDates.date(from: $0) } ?? Date()
    }

    // MARK: - Commands (app → engine)

    /// `page.set` (PBK-03). No local update: the engine's `page` delta changes the strips.
    func setPage(_ number: Int) { sendJSON("page.set", ["page": number]) }

    /// `fader.set` for the playback a slot holds (PBK-03) — optimistic local update; the engine's
    /// delta is authoritative.
    /// UI-98, CUE-72: the fader of an unfolded cue; the engine's `page` delta shows the level.
    func setFader(playback id: Int, cue: Double, level: Double) {
        sendJSON("fader.set", ["playback": id, "cue": cue, "level": level.clamped01])
    }

    func setUnfold(_ id: Int?) { sendJSON("unfold.set", ["id": id ?? NSNull()]) }

    func setFader(playback id: Int, level: Double) {
        var live = playbackLive[id] ?? PlaybackLive()
        live.level = level.clamped01 // the state (active, releasing) is always the engine's
        playbackLive[id] = live
        lastSent[id] = level.clamped01
        rebuildSlots()
        send(FaderSet(playback: id, level: level.clamped01))
    }

    /// UI-22: a scroll step is a short touch, so the engine's echo of the previous step cannot
    /// pull the bar back while the wheel is still turning.
    func nudgeFader(playback id: Int, by delta: Double) {
        touchFader(playback: id, held: true)
        setFader(playback: id, level: (playbackLive[id]?.level ?? 0) + delta)
        touchFader(playback: id, held: false)
    }

    /// UI-22 / IPC-05: pointer down/up on a fader. Down holds (and cancels a pending release); up
    /// starts the settle wait: the parked level is shown once the engine echoes `lastSent`, or after
    /// `settleTimeout`.
    func touchFader(playback id: Int, held: Bool) {
        releaseTasks.removeValue(forKey: id)?.cancel()
        if held {
            if heldFaders[id] == nil { heldFaders[id] = .some(nil) }
            settling.remove(id); lastSent[id] = nil
            return
        }
        settling.insert(id)
        if releaseIfEchoed(id) { return }
        releaseTasks[id] = Task {
            try? await Task.sleep(nanoseconds: settleTimeout)
            guard !Task.isCancelled else { return }
            releaseFader(id)
        }
    }

    /// Ends the settle wait for `id` when the parked level matches the last sent one (or none was sent).
    @discardableResult
    private func releaseIfEchoed(_ id: Int) -> Bool {
        guard settling.contains(id), let parked = heldFaders[id] else { return false }
        if let sent = lastSent[id] {
            guard let level = parked, abs(level - sent) < echoEpsilon else { return false }
        }
        releaseFader(id)
        return true
    }

    private func releaseFader(_ id: Int) {
        releaseTasks.removeValue(forKey: id)?.cancel()
        settling.remove(id)
        if let parked = heldFaders.removeValue(forKey: id), let level = parked, playbackLive[id] != nil {
            playbackLive[id]?.level = level
            rebuildSlots()
        }
    }

    /// Same for the Grand Master.
    func touchGrandMaster(held: Bool) {
        releaseTasks.removeValue(forKey: 0)?.cancel()
        if held { gmHeld = true; gmSettling = false; gmLastSent = nil; return }
        gmSettling = true
        if releaseGMIfEchoed() { return }
        releaseTasks[0] = Task {
            try? await Task.sleep(nanoseconds: settleTimeout)
            guard !Task.isCancelled else { return }
            releaseGM()
        }
    }

    @discardableResult
    private func releaseGMIfEchoed() -> Bool {
        guard gmSettling, gmHeld else { return false }
        if let sent = gmLastSent {
            guard let level = gmEngineLevel, abs(level - sent) < echoEpsilon else { return false }
        }
        releaseGM()
        return true
    }

    private func releaseGM() {
        releaseTasks.removeValue(forKey: 0)?.cancel()
        gmHeld = false; gmSettling = false
        if let level = gmEngineLevel { grandMaster = level }
        gmEngineLevel = nil
    }

    /// `grand_master.set`
    func setGrandMaster(_ level: Double) {
        grandMaster = level.clamped01
        gmLastSent = level.clamped01
        send(GrandMasterSet(level: level.clamped01))
    }

    // Programmer commands (IPC-13). One-liners; the engine decides what they mean.

    func selectFixture(_ id: Int) { sendJSON("programmer.select", ["fixture": id]) }
    func selectCell(_ fixture: Int, cell: Int) { sendJSON("programmer.select", ["fixture": fixture, "cell": cell]) }
    func selectGroup(_ id: Int) { sendJSON("programmer.select_group", ["group": id]) }
    func step(_ direction: Int) { sendJSON("programmer.step", ["direction": direction]) }
    func pattern(_ stages: Int) { sendJSON("programmer.pattern", ["stages": stages]) }
    func selectAll() { sendJSON("programmer.all") }
    func deselect() { sendJSON("programmer.deselect") }
    /// IPC-48: `Reverse`, `Shuffle`, `Sort` or `Revert`.
    func order(_ op: String) { sendJSON("programmer.order", ["op": op]) }
    /// IPC-48: a grid shortcut with its numbers; no shortcut = grid off.
    func grid(shortcut: String? = nil, n: Int? = nil, m: Int? = nil) {
        var f: [String: Any] = [:]
        if let shortcut { f["shortcut"] = shortcut }
        if let n { f["n"] = n }
        if let m { f["m"] = m }
        sendJSON("programmer.grid", f)
    }
    /// A time fades the Clear out (ENG-10, IPC-32); nil = the plain Clear (PRG-29).
    func clearProgrammer(time: Double? = nil) { lastMessage = nil; sendJSON("programmer.clear", time.map { ["time": $0] } ?? [:]) }
    /// UI-26: Locate (no groups = all), Highlight, Off (no field = the active group; or one attribute)
    /// and Rem Dim; the `programmer` delta shows the result.
    func locate() { sendJSON("programmer.locate") }
    /// IPC-43: Fan key (no curve = toggle), a curve ("Line", "Mirror", "Wings", "Arrow") or off.
    func fanToggle() { sendJSON("programmer.fan") }
    func fan(curve: String) { sendJSON("programmer.fan", ["curve": curve]) }
    func fanOff() { sendJSON("programmer.fan", ["curve": NSNull()]) }
    func setHighlight(_ on: Bool) { sendJSON("programmer.highlight", ["on": on]) }
    func programmerOff(attribute: String? = nil) {
        sendJSON("programmer.off", attribute.map { ["attribute": $0] } ?? [:])
    }
    func remDim() { sendJSON("programmer.rem_dim") }
    /// XTR-03, UI-96: the other yoke side; the engine does the maths.
    func flip() { sendJSON("programmer.flip") }
    /// PRG-116: Align; `source` is `["fixture": number]` or `["group": id]`, the engine does the copying.
    func align(source: [String: Int], groups: [String], attributes: String, count: String, palettes: String) {
        sendJSON("programmer.align", ["source": source, "groups": groups, "attributes": attributes, "count": count, "palettes": palettes])
    }
    /// UI-96: Flip is offered while a selected fixture has both Pan and Tilt.
    var canFlip: Bool {
        let ids = Set(programmer.selection.map(\.fixture))
        return fixtures.contains { ids.contains($0.id) && $0.attributes["Pan"] != nil && $0.attributes["Tilt"] != nil }
    }
    /// XTR-05, UI-96: run a lamp macro ("lamp_on", "lamp_off", "reset") on the selected fixtures; the engine skips those without it.
    func runMacro(_ macro: String) {
        var seen = Set<Int>()
        let ids = programmer.selection.map(\.fixture).filter { seen.insert($0).inserted }
        sendJSON("patch.macro", ["ids": ids, "macro": macro])
    }
    /// How many selected fixtures have this macro.
    func macroCount(_ macro: String) -> Int {
        let ids = Set(programmer.selection.map(\.fixture))
        return fixtures.filter { ids.contains($0.id) && $0.macros.contains(macro) }.count
    }
    var canMacro: Bool {
        let ids = Set(programmer.selection.map(\.fixture))
        return fixtures.contains { ids.contains($0.id) && !$0.macros.isEmpty }
    }
    /// `settings.programmer`: only the given field changes.
    func setProgrammerSettings(_ fields: [String: Any]) { patch("settings.programmer", fields) }
    func setAttributeGroup(_ group: String) { sendJSON("programmer.attribute_group", ["group": group]) }
    func setColourModel(_ model: String) { sendJSON("programmer.colour_model", ["model": model]) }
    /// IPC-23: hue and saturation 0...1 under the pointer; the engine maps them to every colour target.
    func setColour(hue: Double, saturation: Double) {
        sendJSON("programmer.colour", ["hue": hue.clamped01, "saturation": saturation.clamped01])
    }
    /// IPC-46: step the target colour along the colour-temperature locus (`cto_half`, `ctb_full`, …).
    func ctStep(_ step: String) { sendJSON("programmer.ct_step", ["step": step]) }
    /// IPC-47: set the target colour to a LEE gel by number.
    func gel(_ number: Int) { sendJSON("programmer.gel", ["range": "Lee", "number": number]) }
    /// PRG-97: `mode` is Replace or Merge, needed when the group is used.
    func recordGroup(_ id: Int, mode: String? = nil) {
        var body: [String: Any] = ["group": id]
        if let mode { body["mode"] = mode }
        sendJSON("group.record", body)
    }
    // UI-64: the list forms (IPC-61); the engine places, refuses and undoes as one step.
    func deleteGroups(_ groups: [Int]) { patch("group.delete", ["groups": groups]) }
    func copyGroups(_ groups: [Int], to: Int, layout: String) { patch("group.copy", ["groups": groups, "to": to, "layout": layout]) }
    func moveGroups(_ groups: [Int], to: Int, layout: String, swap: Bool) {
        let one = groups.count == 1 ? groups.first : nil
        if let one { sendJSON("usage", ["group": one]) }   // IPC-66: asked first, so the answer comes before the move's delta
        patch("group.move", ["groups": groups, "to": to, "layout": layout, "swap": swap])
        pendingMove = one.map { (group: $0, playback: nil, to: String(to), from: "group \($0)", controls: []) }
    }
    func setGroupLegend(_ id: Int, legend: String) { patch("group.legend", ["group": id, "legend": legend]) }
    /// GRM-16, PRG-90: a group master without its own legend shows its group's.
    func shownLegend(_ p: PlaybackInfo) -> String {
        if p.stored.legend.isEmpty, p.stored.isGroupMaster, let g = p.stored.master?.group,
           let group = groups.first(where: { $0.id == g }) { return group.shownLegend }
        return p.shownLegend
    }

    // Effect commands (FX-34). The engine validates ranges and refuses with a warning.

    /// FX-68: `add` stacks the entry as an Add layer; absent = Replace.
    func applyLook(_ name: String, add: Bool = false) {
        var m: [String: Any] = ["look": name]
        if add { m["stack"] = "Add" }
        sendJSON("effect.apply", m)
    }
    func applyShape(_ shape: EffectShape, add: Bool = false) {
        var m: [String: Any] = ["shape": shape.json]
        if add { m["stack"] = "Add" }
        sendJSON("effect.apply", m)
    }
    func applyEffectPalette(_ number: Int, add: Bool = false) {
        var m: [String: Any] = ["palette": number]
        if add { m["stack"] = "Add" }
        sendJSON("effect.apply", m)
    }
    func setEffect(_ param: String, _ value: Any) { sendJSON("effect.set", ["param": param, "value": value]) }
    func selectEffect(_ entry: Int) { sendJSON("effect.select", ["entry": entry]) }
    func removeEffect(_ entry: Int) { sendJSON("effect.remove", ["entry": entry]) }   // FX-68
    /// FX-72 / FX-75: a step op; `group` is the active attribute group when it is one of I P C G B E S.
    func effectSteps(_ op: String, _ fields: [String: Any] = [:]) {
        var m = fields.merging(["op": op]) { a, _ in a }
        if attributeGroupOrder.prefix(7).contains(programmer.activeGroup) { m["group"] = programmer.activeGroup }
        sendJSON("effect.steps", m)
    }
    func stopEffects() { sendJSON("effect.stop") }
    func restartEffects() { sendJSON("effect.restart") }
    func tapEffect() { sendJSON("effect.tap") }
    func setEffectWheels(_ on: Bool) {
        effectWheelsWanted = on
        sendJSON("effect.wheels", ["on": on])
    }

    func wheel(attribute: String, steps: Int, resolution: WheelResolution) {
        guard steps != 0 else { return }
        if resolution == .fine { fineUsed.insert(attribute) }
        sendJSON("programmer.wheel", ["attribute": attribute, "steps": steps, "resolution": resolution.rawValue])
    }

    /// UI-84, IPC-64: what a surface did, for the app to act on.
    struct SurfaceEvent: Decodable {
        struct Tap: Decodable { let page: Int; let slot: Int }
        let device: String
        let keypad: String?
        let key: String?
        let tap: Tap?
        let group: Int?
        let palette: Int?
    }
    let surfaceEvents = PassthroughSubject<SurfaceEvent, Never>()
    private var armedSent: String?

    /// UI-84: the armed function's name (or nil); sent when it changed, and again after each snapshot.
    func surfaceArmed(_ name: String?) {
        guard name != armedSent else { return }
        armedSent = name
        guard linkConsole == nil else { return }   // LNK-09
        sendJSON("surface.armed", ["function": name as Any? ?? NSNull()])
    }

    /// Sends the words plus `Enter` and clears the previous message (IPC-17).
    /// `end` is `Enter`, or `Locate` for a selection line that locates (UI-26).
    func command(words: [String], end: String = "Enter") {
        lastMessage = nil
        sendJSON("programmer.command", ["tokens": words + [end]])
    }

    // Patch commands (PAT-09, LIB-14). All take internal ids; the engine checks and may refuse
    // with a warning/error, which lands in `lastMessage`.

    private func trimmedOrNil(_ text: String?) -> String? {
        let trimmed = text?.trimmingCharacters(in: .whitespaces) ?? ""
        return trimmed.isEmpty ? nil : trimmed
    }

    func requestManufacturers(query: String) {
        let q = trimmedOrNil(query)
        lastManufacturersQuery = q
        sendJSON("library.manufacturers", q.map { ["query": $0] } ?? [:])
    }

    /// With neither a manufacturer nor a query nothing is sent and the list is empty (LIB-21).
    func requestModels(manufacturer: String?, query: String) {
        let m = trimmedOrNil(manufacturer), q = trimmedOrNil(query)
        lastModelsAsk = [m, q]
        guard m != nil || q != nil else { libraryModels = []; libraryModelsTruncated = false; return }
        var fields: [String: Any] = [:]
        if let m { fields["manufacturer"] = m }
        if let q { fields["query"] = q }
        sendJSON("library.models", fields)
    }

    /// LIB-39: ask the engine for an emitter's default CIE and whether this CIE would auto-mix.
    func profileEmitter(name: String, cie: [Double]?) {
        var fields: [String: Any] = ["name": name]
        if let cie { fields["cie"] = cie }
        sendJSON("profile.emitter", fields)
    }

    /// UI-61, IPC-59: watch one view, or none (nil); the daemon forgets it with the connection, so views send it again once online.
    func watchOutput(_ view: OutputWatch?) {
        watching = view
        live.resetWatched()
        switch view {
        case .grid?: sendJSON("output.watch", ["view": "grid"])
        case .dmx(let line)?: sendJSON("output.watch", ["view": "dmx", "line": line])
        case nil: sendJSON("output.watch", ["view": NSNull()])
        }
    }

    func requestProfile(key: String) { sendJSON("patch.profile", ["profile": key]) }

    // Profile editor (LIB-23..27, IPC-37..39). The engine validates and refuses with a warning.

    func clearEditorProfile() { editorProfile = nil; editorAsk = nil }

    /// The show's own copy of a profile (IPC-37).
    func requestShowProfile(key: String) { editorAsk = key; sendJSON("patch.profile", ["profile": key]) }

    func requestLibraryProfile(manufacturer: String, model: String) {
        editorAsk = "\(manufacturer)/\(model)"
        sendJSON("library.profile", ["manufacturer": manufacturer, "model": model])
    }

    func saveProfile(_ doc: ProfileDoc) {
        guard let data = try? JSONEncoder().encode(doc),
              let object = try? JSONSerialization.jsonObject(with: data) else { return }
        lastMessage = nil
        sendJSON("profile.save", ["profile": object])
    }

    /// `channels` are LIB-11 channel types as JSON values (a string, `{"Emitter": name}` or `{"Other": {...}}`).
    func saveChannelList(manufacturer: String, model: String, mode: String, channels: [Any]) {
        lastMessage = nil
        sendJSON("library.save_channel_list",
                 ["manufacturer": manufacturer, "model": model, "mode": mode, "channels": channels])
    }

    /// LIB-34: a refused file comes back as an `error`, which lands in `lastMessage`.
    func importGdtf(path: String) {
        lastMessage = nil
        // LNK-11: a remote app sends the file's bytes; Mac 1 cannot read this Mac's disk.
        guard let mac1 else { sendJSON("library.import_gdtf", ["path": path]); return }
        let url = URL(fileURLWithPath: path)
        do {
            let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
            if size > 30 * 1024 * 1024 { lastMessage = "Import files over 30 MB on \(mac1)"; return }
            let data = try Data(contentsOf: url)
            sendJSON("library.import_gdtf", ["name": url.lastPathComponent, "data": data.base64EncodedString()])
        } catch {
            lastMessage = "Could not read \(url.lastPathComponent): \(error.localizedDescription)"
        }
    }

    /// IPC-39: an ordinary programmer value for the selected fixtures that have the attribute.
    func programmerSet(attribute: String, value: Double) {
        sendJSON("programmer.set", ["attribute": attribute, "value": value])
    }

    /// IPC-63: a typed value in the wheel's own unit (or a slot number) for the selected fixtures.
    func programmerType(attribute: String, value: Double) {
        sendJSON("programmer.type", ["attribute": attribute, "value": value])
    }

    private func acceptEditorProfile(_ data: Data) {
        guard let ask = editorAsk else { return }
        guard let reply = try? JSONDecoder().decode(DocReply.self, from: data) else {
            lastMessage = "Could not read the profile"
            return
        }
        let key = reply.profileKey ?? "\(reply.profile.manufacturer)/\(reply.profile.model)"
        guard key == ask else { return }
        editorAsk = nil
        editorProfile = EditorProfile(key: key, doc: reply.profile)
    }

    /// `address` / `number` nil = omitted, the engine picks (PAT-03).
    func patchAdd(profile: String, mode: String, count: Int, universe: Int, address: Int?, number: Int?, autoGroups: Bool = false) {
        var fields: [String: Any] = ["profile": profile, "mode": mode, "count": count, "universe": universe]
        if let address { fields["address"] = address }
        if let number { fields["number"] = number }
        if autoGroups { fields["auto_groups"] = true }
        patch("patch.add", fields)
    }
    func patchMove(ids: [Int], universe: Int, address: Int, parkConflicting: Bool = false) {
        var fields: [String: Any] = ["ids": ids, "universe": universe, "address": address]
        if parkConflicting { fields["park_conflicting"] = true }
        patch("patch.move", fields)
    }
    func rdmDiscover() { rdmDiscovering = true; patch("rdm.discover", [:]) }
    func rdmIdentify(uid: String, on: Bool) { patch("rdm.identify", ["uid": uid, "on": on]) }
    func rdmAddress(uid: String, address: Int) { patch("rdm.address", ["uid": uid, "address": address]) }
    func rdmPersonality(uid: String, personality: Int) { patch("rdm.personality", ["uid": uid, "personality": personality]) }
    func patchRdm(uids: [String], profile: String? = nil, mode: String? = nil) {
        var fields: [String: Any] = ["uids": uids]
        if let profile { fields["profile"] = profile }
        if let mode { fields["mode"] = mode }
        patch("patch.rdm", fields)
        // ponytail: the daemon does not push the list on a patch change, so "Patched as" is stale after an undo until the next Discover; a daemon push would fix it.
        sendJSON("rdm.discover")
    }
    func patchPark(ids: [Int]) { patch("patch.park", ["ids": ids]) }
    func patchUnpark(ids: [Int]) { patch("patch.unpark", ["ids": ids]) }
    func patchRemove(ids: [Int]) { patch("patch.remove", ["ids": ids]) }
    func patchRenumber(ids: [Int], number: Int) { patch("patch.renumber", ["ids": ids, "number": number]) }
    func patchName(ids: [Int], name: String) { patch("patch.name", ["ids": ids, "name": name]) }
    /// PLN-13..17: the rig plan. The engine validates ranges and refuses with a warning.
    func patchPlace(ids: [Int], x: Double? = nil, y: Double? = nil, z: Double? = nil, rot: Double? = nil) {
        var fields: [String: Any] = ["ids": ids]
        if let x { fields["x"] = x }
        if let y { fields["y"] = y }
        if let z { fields["z"] = z }
        if let rot { fields["rot"] = rot }
        patch("patch.place", fields)
    }
    /// PLN-27: the metres between a bar's cells (0.01...2).
    func patchPlace(ids: [Int], cellPitch: Double) { patch("patch.place", ["ids": ids, "cell_pitch": cellPitch]) }
    /// ZON-26: `z` is given by a drag in Front or Side.
    func patchPlaceEach(_ places: [(id: Int, x: Double, y: Double, z: Double?)]) {
        patch("patch.place_each", ["places": places.map { p -> [String: Any] in
            var f: [String: Any] = ["id": p.id, "x": p.x, "y": p.y]
            if let z = p.z { f["z"] = z }
            return f
        }])
    }
    func patchUnplace(ids: [Int]) { patch("patch.unplace", ["ids": ids]) }
    func patchArrange(ids: [Int], shape: String, fields: [String: Any]) {
        var f: [String: Any] = ["ids": ids, "shape": shape]
        for (k, v) in fields { f[k] = v }
        patch("patch.arrange", f)
    }
    func patchAlign(ids: [Int], edge: String) { patch("patch.align", ["ids": ids, "edge": edge]) }
    func patchDistribute(ids: [Int], axis: String) { patch("patch.distribute", ["ids": ids, "axis": axis]) }
    func settingsPlan(grid: Double) { patch("settings.plan", ["plan_grid": grid]) }

    // ZON-01..19: zones. Edits like `patch.place`; `zone.preview` is not an edit and goes through `liveZones`.
    func zoneCreate(name: String, rect: ZoneRect? = nil, plane: ZonePlane? = nil, template: String? = nil, media: Int? = nil, ndi: String? = nil) {
        var f: [String: Any] = ["name": name]
        if let rect { f["rect"] = rect.json }
        if let plane, plane != .top { f["plane"] = plane.json }
        if let template { f["template"] = template }
        if let media { f["media"] = media }
        if let ndi { f["ndi"] = ndi }
        patch("zone.create", f)
    }
    func zoneFromSelection(name: String, plane: ZonePlane? = nil, template: String? = nil, ndi: String? = nil) {
        var f: [String: Any] = ["name": name]
        if let plane, plane != .top { f["plane"] = plane.json }
        if let template { f["template"] = template }
        if let ndi { f["ndi"] = ndi }
        patch("zone.from_selection", f)
    }
    /// One `zone.set` carries the given fields only (a drag on the Plan is one undo step).
    func zoneSet(_ zone: Int, rect: ZoneRect? = nil, plane: ZonePlane? = nil, depth: [String: Any]? = nil, box: ZoneBox? = nil,
                 slice: String? = nil, bpm: Double? = nil, output: String? = nil, top: Double? = nil,
                 gamma: Double? = nil, intensity: Double? = nil) {
        var f: [String: Any] = ["zone": zone]
        if let rect { f["rect"] = rect.json }
        if let plane { f["plane"] = plane.json }
        if let depth { f["depth"] = depth }
        if let box { f["box"] = box.json }
        if let slice { f["slice"] = slice }
        if let bpm { f["bpm"] = bpm }
        if let output { f["output"] = output == "Auto" ? NSNull() : output }   // "Auto" is the engine's null
        if let top { f["top"] = top }
        if let gamma { f["gamma"] = gamma }
        if let intensity { f["intensity"] = intensity }
        patch("zone.set", f)
    }
    func zoneRename(_ zone: Int, name: String) { patch("zone.rename", ["zone": zone, "name": name]) }
    func zoneOrder(_ zone: Int, before: Int) { patch("zone.order", ["zone": zone, "before": before]) }
    func zoneDelete(_ zone: Int) { patch("zone.delete", ["zone": zone]) }
    func zoneLayerAdd(_ zone: Int, content: [String: Any], at: Int? = nil) {
        var f: [String: Any] = ["zone": zone, "content": content]
        if let at { f["at"] = at }
        patch("zone.layer_add", f)
    }
    func zoneLayerRemove(_ zone: Int, layer: Int) { patch("zone.layer_remove", ["zone": zone, "layer": layer]) }
    func zoneLayerMove(_ zone: Int, layer: Int, to: Int) { patch("zone.layer_move", ["zone": zone, "layer": layer, "to": to]) }
    /// `param`: content, opacity, blend, offset [u, v], scale, rotation, tint {r, g, b}, brightness, contrast, speed, mask.
    func zoneLayerSet(_ zone: Int, layer: Int, param: String, value: Any) {
        patch("zone.layer_set", ["zone": zone, "layer": layer, "param": param, "value": value])
    }
    func zoneContentAdd(_ zone: Int, layer: Int, content: [String: Any]) {
        patch("zone.content_add", ["zone": zone, "layer": layer, "content": content])
    }
    func ndiSources() { sendJSON("ndi.sources") }
    func mediaImport(path: String) { mediaImport(paths: [path]) }
    /// MED-09: several files in one command (one undo step).
    func mediaImport(paths: [String]) { patch("media.import", ["paths": paths]) }
    func mediaRename(_ id: Int, name: String) { patch("media.rename", ["media": id, "name": name]) }
    func mediaTag(_ id: Int, tags: [String]) { patch("media.tag", ["media": id, "tags": tags]) }
    func mediaRemove(_ id: Int) { patch("media.remove", ["media": id]) }
    func mediaRemoveUnused() { patch("media.remove_unused", [:]) }
    /// MED-07: copies the show's media into a folder; not an edit, so not through `patch`.
    func showCollect(path: String) { sendJSON("show.collect", ["path": path]) }
    func mediaReplace(_ id: Int, path: String) { patch("media.replace", ["media": id, "path": path]) }
    func mediaSourceAdd(ndiName: String, name: String? = nil) {
        var f: [String: Any] = ["ndi_name": ndiName]
        if let name { f["name"] = name }
        patch("media.source_add", f)
    }

    func patchChangeMode(ids: [Int], mode: String) { patch("patch.change_mode", ["ids": ids, "mode": mode]) }

    /// PTC-01: universe and address go along only when both are given (else the engine keeps each fixture's own).
    func patchExchange(ids: [Int], profile: String, mode: String, universe: Int?, address: Int?) {
        var fields: [String: Any] = ["ids": ids, "profile": profile, "mode": mode]
        if let universe, let address { fields["universe"] = universe; fields["address"] = address }
        patch("patch.exchange", fields)
    }

    func patchCopy(ids: [Int], number: Int?) {
        var fields: [String: Any] = ["ids": ids]
        if let number { fields["number"] = number }
        patch("patch.copy", fields)
    }

    /// PTC-07: only the fields given are sent; the engine keeps the rest.
    func patchBehaviour(ids: [Int], attribute: String, invert: Bool? = nil, low: Double? = nil, high: Double? = nil, offset: Double? = nil, curve: String? = nil) {
        var fields: [String: Any] = ["ids": ids, "attribute": attribute]
        if let invert { fields["invert"] = invert }
        if let low { fields["low"] = low }
        if let high { fields["high"] = high }
        if let offset { fields["offset"] = offset }
        if let curve { fields["curve"] = curve }
        patch("patch.behaviour", fields)
    }

    /// PAT-48: `attributes` nil freezes (or unfreezes) every attribute of the fixtures, Colour included.
    func patchFreeze(ids: [Int], attributes: [String]?, frozen: Bool) {
        var fields: [String: Any] = ["ids": ids, "frozen": frozen]
        if let attributes { fields["attributes"] = attributes }
        patch("patch.freeze", fields)
    }

    func patchBehaviourReset(ids: [Int]) { patch("patch.behaviour_reset", ["ids": ids]) }

    func patchSwapPanTilt(ids: [Int], swapped: Bool) { patch("patch.swap_pan_tilt", ["ids": ids, "swapped": swapped]) }

    func patchIgnoreMasters(ids: [Int], on: Bool) { patch("patch.ignore_masters", ["ids": ids, "on": on]) }

    /// PAT-42: the engine fetches the library's copy of `profile` itself.
    func patchUpdateProfile(profile: String) { patch("patch.update_profile", ["profile": profile]) }

    /// LIB-41, LIB-42: a refusal comes back as an `error`, which lands in `lastMessage`.
    func libraryDeleteProfile(manufacturer: String, model: String) {
        lastMessage = nil
        sendJSON("library.delete_profile", ["manufacturer": manufacturer, "model": model])
    }

    func libraryDuplicateProfile(manufacturer: String, model: String, newModel: String) {
        lastMessage = nil
        sendJSON("library.duplicate_profile", ["manufacturer": manufacturer, "model": model, "new_model": newModel])
    }

    /// PAT-14, UI-77: moves a fixture to a handle (1-based page and slot); the engine swaps with the occupant.
    func patchHandle(id: Int, page: Int, slot: Int) { patch("patch.handle", ["id": id, "page": page, "slot": slot]) }
    func patchSwapAddresses(ids: [Int], with: [Int]) { patch("patch.swap_addresses", ["ids": ids, "with": with]) }

    // Palette commands (PAL-27). Numbers and cells, never ids; a refusal comes back as a warning.

    func recordPalette(window: String, handle: Int, mask: [String]? = nil, recordBy: String? = nil,
                       recordAs: String? = nil, mode: String? = nil) {
        var fields: [String: Any] = ["window": window, "handle": handle]
        if let mask { fields["mask"] = mask }
        if let recordBy { fields["record_by"] = recordBy }
        if let recordAs, recordAs != "Auto" { fields["record_as"] = recordAs }
        if let mode { fields["mode"] = mode }
        patch("palette.record", fields)
    }
    func applyPalette(_ number: Int, time: Double? = nil, overlap: Double? = nil) {
        var fields: [String: Any] = ["number": number]
        if let time { fields["time"] = time }
        if let overlap { fields["overlap"] = overlap }
        patch("palette.apply", fields)
    }
    func includePalette(_ number: Int) { patch("palette.include", ["number": number]) }
    /// PBK-48: a cue's own values and effects into the programmer; no cue = the playback's current one.
    func includePlayback(_ id: Int, cue: Double? = nil, mask: [String]? = nil) {
        var fields: [String: Any] = ["id": id]
        if let cue { fields["cue"] = cue }
        if let mask { fields["mask"] = mask }
        patch("playback.include", fields)
    }
    func copyPalettes(_ numbers: [Int], window: String, handle: Int, layout: String) {
        patch("palette.copy", ["numbers": numbers, "to": ["window": window, "handle": handle], "layout": layout])
    }
    func movePalettes(_ numbers: [Int], window: String, handle: Int, layout: String, swap: Bool) {
        patch("palette.move", ["numbers": numbers, "to": ["window": window, "handle": handle], "layout": layout, "swap": swap])
    }
    func renumberPalette(_ number: Int, to: Int) { patch("palette.renumber", ["number": number, "to": to]) }
    func deletePalettes(_ numbers: [Int]) { patch("palette.delete", ["numbers": numbers]) }
    /// `icon` nil = the automatic icon.
    func setPaletteLegend(_ number: Int, legend: String, icon: String?) {
        patch("palette.legend", ["number": number, "legend": legend, "icon": icon.map { $0 as Any } ?? NSNull()])
    }
    /// `settings.palette`: master fade time (s) and/or overlap (%). The `palette_settings` delta
    /// shows the result.
    func setPaletteMaster(time: Double? = nil, overlap: Double? = nil) {
        var fields: [String: Any] = [:]
        if let time { fields["time"] = time }
        if let overlap { fields["overlap"] = overlap }
        patch("settings.palette", fields)
    }

    // Playback commands (PBK-36). Ids, and pages and slots for handles; a refusal comes back as a warning.

    /// `mode` is Replace, Merge, Update, Append or Insert; `cue` records onto that cue number
    /// (CUE-04, not with Append / Insert); `updateMode` is Forwards, CueOnly, Backwards or Both (CUE-52).
    func recordPlayback(page: Int, slot: Int, mask: [String]? = nil, recordBy: String? = nil, mode: String? = nil,
                        cue: Double? = nil, before: Double? = nil, updateMode: String? = nil, kind: String? = nil) {
        var fields: [String: Any] = ["page": page, "slot": slot]
        if let kind { fields["kind"] = kind }
        if let mask { fields["mask"] = mask }
        if let recordBy { fields["record_by"] = recordBy }
        if let mode { fields["mode"] = mode }
        if let cue { fields["cue"] = cue }
        if let before { fields["before"] = before }   // CUE-74: with mode Insert
        if let updateMode { fields["update_mode"] = updateMode }
        // PBK-54: a record that may create a playback or a cue is remembered for the Legend softkey.
        if mode == nil || mode == "Append" || mode == "Insert" {
            let before = playbacks.first { $0.stored.page == page && $0.stored.slot == slot }
            // PBK-54: a cue number the playback already holds is refused: nothing to legend.
            if mode != nil || before?.cue(cue) == nil {
                onStore?(page, slot, Set(before?.stored.cues.map(\.number) ?? []))
            }
        }
        patch("playback.record", fields)
    }
    /// IPC-26: `kind` is Bpm or Rate; the engine picks the master's number.
    func recordMaster(page: Int, slot: Int, kind: String, group: Int? = nil) {
        var fields: [String: Any] = ["page": page, "slot": slot, "kind": kind]
        if let group { fields["group"] = group }
        patch("master.record", fields)
    }
    /// GRM-21: point a group master at another group.
    func setMasterGroup(id: Int, group: Int) { patch("master.group", ["id": id, "group": group]) }
    /// Press and hold: `on: true` on press, `false` on release (PBK-37).
    func flashPlayback(_ id: Int, on: Bool) { sendJSON("playback.flash", ["id": id, "on": on]) }
    func swopPlayback(_ id: Int, on: Bool) { sendJSON("playback.swop", ["id": id, "on": on]) }
    func latchPlayback(_ id: Int) { sendJSON("playback.latch", ["id": id]) }
    func releasePlayback(_ id: Int) { sendJSON("playback.release", ["id": id]) }
    func deletePlaybacks(_ ids: [Int]) { patch("playback.delete", ["ids": ids]) }
    func copyPlaybacks(_ ids: [Int], page: Int, slot: Int, layout: String) {
        patch("playback.copy", ["ids": ids, "to": ["page": page, "slot": slot], "layout": layout])
    }
    func movePlaybacks(_ ids: [Int], page: Int, slot: Int, layout: String, swap: Bool) {
        let one = ids.count == 1 ? ids.first : nil
        if let one { sendJSON("usage", ["playback": one]) }   // IPC-66
        patch("playback.move", ["ids": ids, "to": ["page": page, "slot": slot], "layout": layout, "swap": swap])
        pendingMove = one.flatMap { id in playback(id).map { (group: nil, playback: id, to: "\(page).\(slot)", from: $0.homeHandle, controls: []) } }
    }
    /// `playback.options` (PBK-36): only the given fields change; `NSNull()` clears a nullable one.
    func setPlaybackOptions(_ id: Int, _ fields: [String: Any]) { patch("playback.options", fields.merging(["id": id]) { a, _ in a }) }
    /// `playback.times`: delay, delay_out, fade_in, fade_out (s) and overlap (%) of the first cue; `fade_out` and `delay_out` also take NSNull for As In (CUE-56).
    func setPlaybackTimes(_ id: Int, _ fields: [String: Any]) { patch("playback.times", fields.merging(["id": id]) { a, _ in a }) }
    /// `icon` and `halo` nil = automatic (PBK-31, PBK-33).
    func setPlaybackLegend(_ id: Int, legend: String, icon: String?, halo: AutoIcon.RGB?) {
        patch("playback.legend", ["id": id, "legend": legend, "icon": icon.map { $0 as Any } ?? NSNull(),
                                  "halo": halo.map { ["r": $0.r, "g": $0.g, "b": $0.b] as [String: Any] } ?? NSNull()])
    }
    // Cue list commands (CUE-41). Without an `id` the connected list acts (CUE-27); a refusal comes
    // back as a warning.

    /// `action` is go, back, stop, goto, next or connect (connect needs an id; goto and next a cue).
    func cuelist(_ action: String, id: Int? = nil, cue: Double? = nil) {
        var fields: [String: Any] = [:]
        if let id { fields["id"] = id }
        if let cue { fields["cue"] = cue }
        patch("cuelist.\(action)", fields)
    }
    /// `playback.release` without an id releases the connected list.
    func releaseConnected() { sendJSON("playback.release") }
    /// PBK-52: `scope` is all, page or other_pages; the two page scopes need `page`. The engine counts and says it.
    func releaseScope(_ scope: String, page: Int? = nil) {
        sendJSON("playback.release", page.map { ["scope": scope, "page": $0] } ?? ["scope": scope])
    }
    /// CUE-55: `which` is upper or lower; the engine does what `handle_buttons` assigns. Held
    /// functions follow `on`, the others act on the press.
    func pressButton(_ id: Int, _ which: String, on: Bool, cue: Double? = nil) {
        var fields: [String: Any] = ["id": id, "button": which, "on": on]
        if let cue { fields["cue"] = cue }   // UI-98, CUE-72
        sendJSON("playback.button", fields)
    }
    func tapPlayback(_ id: Int) { sendJSON("playback.tap", ["id": id]) }
    func setBPM(_ id: Int, _ bpm: Double) { patch("playback.bpm", ["id": id, "bpm": bpm]) }
    /// `fields` as `cue.times`: delay, delay_out, fade_in, fade_out (the out times also NSNull for As In, CUE-56), overlap, link, group_times (CUE-07, 14, 20), mid ("List" or "Never", CUE-79).
    func setCueTimes(_ id: Int, cue: Double, _ fields: [String: Any]) {
        patch("cue.times", fields.merging(["id": id, "cue": cue]) { a, _ in a })
    }
    /// IPC-56: the same fields to every cue in `cues`, one undo step.
    func setCueTimes(_ id: Int, cues: [Double], _ fields: [String: Any]) {
        patch("cue.times", fields.merging(["id": id, "cues": cues]) { a, _ in a })
    }
    /// UI-34, PRG-81: item → 0-based step; items left out follow after the given ones (the engine does that).
    func setCueOrder(_ id: Int, cue: Double, order: [Item: Int]) {
        let wire = Dictionary(uniqueKeysWithValues: order.map { item, step in
            (item.cell.map { "\(item.fixture).\($0)" } ?? "\(item.fixture)", step)
        })
        patch("cue.order", ["list": id, "cue": cue, "order": wire])
    }
    func setCueLegend(_ id: Int, cue: Double, legend: String) { patch("cue.legend", ["id": id, "cue": cue, "legend": legend]) }
    func setCueTrack(_ id: Int, cue: Double, track: String) { patch("cue.track", ["id": id, "cue": cue, "track": track]) }
    func deleteCues(_ id: Int, cues: [Double]) { patch("cue.delete", ["id": id, "cues": cues]) }
    func renumberCue(_ id: Int, cue: Double, to: Double) { patch("cue.renumber", ["id": id, "cue": cue, "to": to]) }
    func renumberAllCues(_ id: Int) { patch("cue.renumber_all", ["id": id]) }
    func copyCue(_ id: Int, cue: Double, to: Double) { patch("cue.copy", ["id": id, "cue": cue, "to": to]) }
    /// CUE-69: a block of cues to a number (nil = after the target's last cue), of this list or of `target`.
    func copyCues(_ id: Int, cues: [Double], to: Double?, target: Int?) { cueBlock("cue.copy", id, cues, to, target) }
    func moveCues(_ id: Int, cues: [Double], to: Double?, target: Int?) { cueBlock("cue.move", id, cues, to, target) }
    private func cueBlock(_ cmd: String, _ id: Int, _ cues: [Double], _ to: Double?, _ target: Int?) {
        var fields: [String: Any] = ["id": id, "cues": cues, "to": to.map { $0 as Any } ?? "end"]
        if let target, target != id { fields["target"] = target }
        patch(cmd, fields)
    }
    /// CUE-54: the reply lands in `cueView`.
    func viewCue(_ id: Int, cue: Double) { sendJSON("cue.view", ["id": id, "cue": cue]) }
    func removeCueValue(_ id: Int, cue: Double, fixture: Int, cell: Int? = nil, attribute: String?) {
        // IPC-42: an integer for the whole fixture, "<id>.<cell>" for one cell.
        var fields: [String: Any] = ["id": id, "cue": cue, "fixture": cell.map { "\(fixture).\($0)" as Any } ?? fixture]
        if let attribute { fields["attribute"] = attribute }
        patch("cue.remove", fields)
    }
    /// CUE-61: moves a hard value (or all of an item's) off the cue's output, or back on.
    func setCueOff(_ id: Int, cue: Double, fixture: Int, cell: Int? = nil, attribute: String?, off: Bool) {
        var fields: [String: Any] = ["id": id, "cue": cue, "fixture": cell.map { "\(fixture).\($0)" as Any } ?? fixture, "off": off]
        if let attribute { fields["attribute"] = attribute }
        patch("cue.off", fields)
    }
    /// CUE-59: takes a hard effect entry out of the cue.
    func removeCueEffect(_ id: Int, cue: Double, entry: Int) { patch("cue.remove_effect", ["id": id, "cue": cue, "entry": entry]) }
    /// `settings.playback` (show-wide): only the given fields change.
    func setPlaybackSettings(_ fields: [String: Any]) { patch("settings.playback", fields) }

    func setPageLegend(_ page: Int, legend: String) { patch("page.legend", ["page": page, "legend": legend]) }
    /// `dbo.set` (PBK-41); the engine's `dbo` delta shows the result.
    func setDBO(_ on: Bool) { sendJSON("dbo.set", ["on": on]) }
    /// UI-90, IPC-67: Blind on, or off over `fade` seconds, optionally clearing the programmer first.
    func blind(on: Bool, fade: Double = 0, clear: Bool = false) {
        var f: [String: Any] = ["on": on]
        if !on { f["fade"] = fade; if clear { f["clear"] = true } }
        sendJSON("programmer.blind", f)
    }
    /// UI-91, PAL-36/37: Edit a palette; Save merges it back, Cancel drops the edit. The `editing` delta shows the result.
    func editPalette(_ number: Int) { sendJSON("palette.edit", ["number": number]) }
    func saveEdit() { sendJSON("palette.edit_save", [:]) }
    func cancelEdit() { sendJSON("palette.edit_cancel", [:]) }
    /// UI-92: resend the guarded command the engine asked about, now confirmed.
    func confirmOnStage(_ ask: OnStageAsk) { sendJSON(ask.cmd, ask.fields.merging(["confirm": true]) { a, _ in a }) }

    // MARK: Outputs (OUT-33..35): the engine fills defaults and refuses bad edits with a warning.
    func addOutput(line: Int, kind: String) { patch("output.add", ["line": line, "kind": kind]) }
    /// `NSNull()` as a value clears it (e.g. `unicast` back to multicast).
    func editOutput(_ id: Int, _ fields: [String: Any]) { patch("output.edit", fields.merging(["id": id]) { a, _ in a }) }
    func removeOutputs(ids: [Int]) { patch("output.remove", ["ids": ids]) }
    func listPorts() { sendJSON("output.ports") }

    // MARK: Control (CTL-40): the engine owns every rule; a refusal arrives as a warning.
    func controlEnable(_ device: String, on: Bool) { patch("control.enable", ["device": device, "on": on]) }
    func controlAssign(_ device: String, mapping: String) { patch("control.assign", ["device": device, "mapping": mapping]) }
    func controlOrder(_ devices: [String]) { patch("control.order", ["devices": devices]) }
    /// Arms Learn for `action`; the next input of an enabled device (or OSC message) is bound to it.
    /// No `mapping`: the input lands in its own device's mapping, or the OSC mapping (CTL-25, 35).
    func controlLearn(_ action: String) { sendJSON("control.learn", ["action": action]) }
    func controlLearnCancel() { sendJSON("control.learn_cancel") }
    /// `fields` are the changed ones (`action`, `invert`, `pickup`, …); `input` is the binding's own JSON.
    func controlBinding(_ mapping: String, input: Any, _ fields: [String: Any]) {
        patch("control.binding", fields.merging(["mapping": mapping, "input": input]) { a, _ in a })
    }
    /// `deckPage` picks among the pages of a deck key (CTL-67); nil = the daemon's default, page 1.
    func controlUnbind(_ mapping: String, input: Any, deckPage: Int? = nil) {
        var fields: [String: Any] = ["mapping": mapping, "input": input]
        if let deckPage { fields["deck_page"] = deckPage }
        patch("control.unbind", fields)
    }
    /// CTL-71: removes every deck key of one page in one write.
    func controlDeckClear(_ mapping: String, page: Int) { patch("control.deck_clear", ["mapping": mapping, "deck_page": page]) }
    /// CTL-53, 67: a Stream Deck's brightness 0...100, or the deck page it shows.
    func controlDeck(_ device: String, brightness: Int) { patch("control.deck", ["device": device, "brightness": brightness]) }
    func controlDeck(_ device: String, page: Int) { patch("control.deck", ["device": device, "page": page]) }
    func controlMappingNew(_ name: String, device: String) { patch("control.mapping_new", ["name": name, "device": device]) }
    func controlMappingRename(_ name: String, to: String) { patch("control.mapping_rename", ["name": name, "to": to]) }
    func controlMappingDuplicate(_ name: String, to: String) { patch("control.mapping_duplicate", ["name": name, "to": to]) }
    func controlMappingDevice(_ name: String, device: String) { patch("control.mapping_device", ["name": name, "device": device]) }
    func controlMappingDelete(_ name: String) { patch("control.mapping_delete", ["name": name]) }
    func controlMappingImport(json: String, replace: Bool = false) {
        patch("control.mapping_import", replace ? ["json": json, "replace": true] : ["json": json])
    }
    /// Only the given settings change; a bad value refuses the whole command.
    func controlOsc(_ fields: [String: Any]) { patch("control.osc", fields) }
    /// Shows this mapping's bindings; the reply replaces `controlMapping`.
    func showMapping(_ name: String?) {
        shownMapping = name
        if name == nil { controlMapping = nil } else if controlMapping?.name != name { controlMapping = nil }
        if let name { sendJSON("control.mapping", ["name": name]) }
    }

    /// UI-56: the group masters that hold their group, by page and slot.
    var holdingMasters: [PlaybackInfo] {
        playbacks.filter { $0.live.holding == true }.sorted { ($0.stored.page, $0.stored.slot) < ($1.stored.page, $1.stored.slot) }
    }

    /// UI-56: what the GRP tag says for one holding master.
    func holdingText(_ p: PlaybackInfo) -> String {
        "\(p.stored.legend.isEmpty ? "Master" : p.stored.legend) (\(p.homeHandle)) holds Group \(p.stored.master?.group ?? 0) at \(percent(p.masterLevel))"
            + (p.locked ? ", locked" : "")
    }

    /// A hint for the operator in the message zone (the app's own, not an engine warning).
    func say(_ text: String) { lastMessage = text; armedMessage = isArmed() ? text : nil }

    /// UI-55: the copy inside the app (REL-29), else the website (a local build). Changes nothing on stage.
    func openManual() {
        guard !locked else { return }
        let url = Bundle.main.url(forResource: "index", withExtension: "html", subdirectory: "manual")
            ?? URL(string: "https://aottens.github.io/CMDMX/manual/")
        guard let url, NSWorkspace.shared.open(url) else { say("The manual could not be opened."); return }
    }
    /// UI-50: set by the Frame; whether a function is armed when the app says something.
    var isArmed: () -> Bool = { false }
    /// PBK-54: told (page, slot, the cue numbers there before) when a record may create something; the UI keeps it.
    var onStore: ((Int, Int, Set<Double>) -> Void)?
    /// UI-64: counts warnings and errors, so a send can tell whether the engine refused it (UI-110: the Groups window watches it).
    private(set) var refusals = 0
    /// UI-50: the text the app said because a function was armed.
    private var armedMessage: String?
    /// UI-50: the function disarmed. Comparing the text means an engine message, or a later one that replaced it, stays.
    func endArmedMessage() { if lastMessage == armedMessage { lastMessage = nil }; armedMessage = nil }
    /// UI-49: Keys off and a key it would act on (or a click on the command line); not in the Messages sheet, so not `addMessage`.
    func sayKeysOff() { lastMessage = "The Mac keyboard is off: turn on Keys or Keypad in the status bar." }

    func askUsage(fixtures: [Int]) { usage = nil; sendJSON("usage", ["fixtures": fixtures]) }

    /// UI-57: asked again every second while Fixture info is open, so the answer is not cleared between asks.
    func askWhy(fixture: Int) { sendJSON("why", ["fixture": fixture]) }
    func askUsageDetail(fixture: Int) { usageDetail = nil; sendJSON("usage", ["fixtures": [fixture], "detail": true]) }

    /// PBK-49, IPC-57: the reply lands in `updateTargets`.
    func askUpdateTargets() { updateTargets = nil; sendJSON("update.targets", [:]) }
    func update(playbacks: [(Int, Double)], palettes: [Int]) {
        patch("update", ["playbacks": playbacks.map { ["id": $0.0, "cue": $0.1] as [String: Any] }, "palettes": palettes])
    }

    /// UNDO-19: confirm with the label the key showed; a refusal arrives as a warning and overwrites.
    /// UI-79: until this app has edited, the step may be someone else's or older, so the first Undo asks twice.
    func undo() {
        if !ownEdit, let label = undoLabel {
            let asked = "\(undoStep.map(String.init) ?? label)|\(undoBy ?? "")"
            if undoAsked != asked {
                undoAsked = asked
                say("Undo \(label), \(undoSinceOpen ? undoWho : "done before this app opened")? Undo again to go ahead")
                return
            }
        }
        undoAsked = nil
        lastMessage = undoLabel.map { "Undone: \($0)" }; sendJSON("undo")
    }
    /// UI-79: who made a step that is newer than this app.
    private var undoWho: String {
        switch undoBy {
        case "mac": "done on the other Mac"
        case "app" where linkConsole != nil: "done on the other Mac"
        case "remote": "done on a phone or tablet"
        case "assistant": "done by the assistant"
        case "surface": "done from a surface"
        default: "done outside this app"
        }
    }

    /// IPC-31: snapshot and delta alike. Views are only told what changed (UI-70).
    private func setUndo(_ labels: UndoLabels?) {
        if undoLabel != labels?.undo { undoLabel = labels?.undo }
        if redoLabel != labels?.redo { redoLabel = labels?.redo }
        undoStep = labels?.step; undoBy = labels?.by; undoLast = labels?.last
        let since = if let step = undoStep, let opened = undoOpened?.last { step > opened } else { false }
        if undoSinceOpen != since { undoSinceOpen = since }
    }

    /// UI-80: a notice goes when the workspace or the screen changes; a warning or error stays.
    func endNotice() { if lastMessage == noticeText { lastMessage = nil }; noticeText = nil }
    func redo() { lastMessage = redoLabel.map { "Redone: \($0)" }; sendJSON("redo") }

    // Show commands (SHW-15). The engine checks names and refuses with a warning.

    func listShows() { sendJSON("show.list") }
    /// SHW-25: the daemon writes the report and answers its path.
    func showReport() { sendJSON("show.report") }
    /// `keep`: nil (empty), "patch" or "looks" (SHW-19/20).
    func newShow(_ name: String, keep: String? = nil) {
        patch("show.new", keep.map { ["name": name, "keep": $0] } ?? ["name": name])
    }
    func openShow(_ name: String, keepOutput: Bool) {
        var args: [String: Any] = ["name": name]
        if keepOutput { args["output"] = "keep" }
        patch("show.open", args)
    }
    func saveShowAs(_ name: String) { patch("show.save_as", ["name": name]) }
    /// SHW-21: a copy under a new name; the open show stays open.
    func saveShowCopy(_ name: String) { patch("show.save_copy", ["name": name]) }
    func renameShow(_ name: String, to: String) { patch("show.rename", ["name": name, "to": to]) }
    func deleteShow(_ name: String) { patch("show.delete", ["name": name]) }

    /// Hides the last engine message (e.g. when the operator selects another row).
    func clearMessage() { lastMessage = nil }

    /// UI-89, SHW-27: read what another show offers; a refusal lands in `lastMessage`.
    func readMerge(_ name: String) {
        mergeContents = nil; mergePlan = nil; lastMessage = nil
        sendJSON("show.merge.read", ["name": name])
    }

    private static func mvrFields(_ path: String, _ offset: [Double], _ skip: [String]) -> [String: Any] {
        var f: [String: Any] = ["path": path]
        if offset.contains(where: { $0 != 0 }) { f["offset"] = ["x": offset[0], "y": offset[1], "z": offset[2]] }
        if !skip.isEmpty { f["skip"] = skip }
        return f
    }

    /// UI-103, UI-104: the plan for a file with this offset (metres) and skip; a read error lands in `lastMessage`.
    func readMvr(path: String, offset: [Double] = [0, 0, 0], skip: [String] = [], fresh: Bool = false) {
        if fresh { mvrPlan = nil; lastMessage = nil }
        sendJSON("patch.import_mvr.read", Self.mvrFields(path, offset, skip))
    }
    /// UI-105: an edit; the engine answers with a notice or a refusal.
    func importMvr(path: String, offset: [Double], skip: [String]) {
        lastMessage = nil
        sendJSON("patch.import_mvr", Self.mvrFields(path, offset, skip))
    }
    /// UI-107, SHW-49.
    func exportMvr(path: String) { sendJSON("show.export_mvr", ["path": path]) }

    /// UI-89, SHW-28..31: `map` holds only the lines the operator changed (nil = leave out).
    /// A dry run is an ask, not an edit (REL-27, UI-79).
    func merge(_ name: String, map: [Int: Int?], groups: [Int], palettes: [Int], playbacks: [(page: Int, slot: Int)], dryRun: Bool) {
        mergePlan = nil; lastMessage = nil
        var m: [String: Any] = [:]
        for (k, v) in map { m[String(k)] = v.map { $0 as Any } ?? NSNull() }
        sendJSON("show.merge", [
            "name": name, "map": m, "groups": groups, "palettes": palettes,
            "playbacks": playbacks.map { ["page": $0.page, "slot": $0.slot] }, "dry_run": dryRun,
        ], ask: dryRun)
    }
    /// UI-38: the engine checks the code; a wrong one comes back as a warning.
    /// UI-85: keep (a string) or forget (nil) this console's lock code.
    func saveLockCode(_ code: String?) { sendJSON("lock.save_code", ["code": code ?? NSNull()]) }
    /// EZY-06..08, 13: the engine decides what a tap, a level or a leave means; a refusal comes back as a warning.
    func easyTap(section: Int, tile: Int, button: String? = nil) {
        var m: [String: Any] = ["section": section, "tile": tile]
        if let button { m["button"] = button }
        sendJSON("easy.tap", m)
    }
    func easyLevel(section: Int, tile: Int, level: Double) { sendJSON("easy.level", ["section": section, "tile": tile, "level": level.clamped01]) }
    /// EZY-14: replaces the whole view (the code is kept); the engine validates and refuses with a warning.
    func easySet(_ sections: [EasyState.Section]) {
        lastMessage = nil
        sendJSON("easy.set", ["sections": sections.map { s -> [String: Any] in
            var m: [String: Any] = ["name": s.name, "tiles": s.tiles.map { t -> [String: Any] in
                var d: [String: Any] = ["kind": t.kind]
                if let p = t.playback { d["playback"] = p }
                if let l = t.legend, !l.isEmpty { d["legend"] = l }
                if let x = t.max, x < 100 { d["max"] = x }
                return d
            }]
            if s.solo { m["solo"] = true }
            return m
        }])
    }
    /// EZY-04, EZY-14: nil clears the code.
    func easyCode(_ code: String?) { lastMessage = nil; sendJSON("easy.code", ["code": code ?? NSNull()]) }
    func easyLeave(code: String?) { lastMessage = nil; sendJSON("easy.leave", code.map { ["code": $0 as Any] } ?? [:]) }
    func setLock(_ on: Bool, code: String) { lastMessage = nil; sendJSON("lock.set", ["on": on, "code": code]) }

    /// RMT-15: the engine validates (1-64 characters, port 1024-65535) and refuses with a message.
    func setRemoteLogin(username: String, password: String, port: Int) {
        patch("remote.set_login", ["username": username, "password": password, "port": port])
    }
    func remoteOff() { patch("remote.off", [:]) }
    /// RMT-31: the Easy page; the engine validates (8-64 characters) and refuses with a message.
    func setRemoteEasy(password: String, port: Int) { patch("remote.set_easy", ["password": password, "port": port]) }
    func remoteEasyOff() { patch("remote.easy_off", [:]) }
    /// LNK-05: the daemon validates (8-64 characters, port 1024-65535) and refuses from a network client.
    func setLink(password: String, port: Int) { patch("link.set", ["password": password, "port": port]) }
    func linkOff() { patch("link.off", [:]) }
    /// AST-04: the engine starts with it off and tells every client when it changes.
    func assistantAllow(_ on: Bool) { sendJSON("assistant.allow", ["on": on]) }

    private func patch(_ cmd: String, _ fields: [String: Any]) {
        lastMessage = nil
        sendJSON(cmd, fields)
    }

    /// The app's own reads, not the operator's commands (REL-27).
    private static let asks: Set<String> = ["cue.view", "usage", "why", "update.targets", "show.list", "show.merge.read", "show.report", "patch.import_mvr.read", "library.manufacturers", "library.models", "library.profile", "library.gels", "patch.profile", "profile.emitter", "output.ports", "ndi.sources", "output.watch", "easy.leave", "control.mapping", "effect.wheels", "surface.follow", "surface.armed", "rdm.discover"]

    private func sendJSON(_ cmd: String, _ fields: [String: Any] = [:], ask: Bool = false) {
        let isAsk = ask || Self.asks.contains(cmd)
        let object = fields.merging(["v": Self.protocolVersion, "cmd": cmd]) { a, _ in a }
        // a NaN or ∞ raises an Objective-C exception that try? cannot catch (FIX-17, FIX-18)
        guard let socket, JSONSerialization.isValidJSONObject(object),
              let data = try? JSONSerialization.data(withJSONObject: object),
              let text = String(data: data, encoding: .utf8) else { return }
        if !isAsk && cmd != "undo" && cmd != "redo" { editSent = true; undoAsked = nil }   // UI-79
        if !isAsk { DaemonLauncher.shared.commandGiven() }   // REL-27
        if blind, !isAsk { lastGuarded = (cmd, fields, Date()) }   // UI-92
        socket.send(.string(text)) { error in
            if error != nil { socket.cancel(with: .goingAway, reason: nil) }
        }
    }

    private struct FaderSet: Encodable {
        let v = EngineClient.protocolVersion
        let cmd = "fader.set"
        let playback: Int
        let level: Double
    }

    private struct GrandMasterSet: Encodable {
        let v = EngineClient.protocolVersion
        let cmd = "grand_master.set"
        let level: Double
    }

    /// Fire and forget; a failed send cancels the socket, which triggers the reconnect path.
    private func send(_ command: some Encodable) {
        guard let socket,
              let data = try? JSONEncoder().encode(command),
              let text = String(data: data, encoding: .utf8) else { return }
        DaemonLauncher.shared.commandGiven()   // REL-27
        socket.send(.string(text)) { error in
            if error != nil { socket.cancel(with: .goingAway, reason: nil) }
        }
    }

    // MARK: - Connection (IPC-08)

    /// One connection attempt after another, 1 s apart (2 s to another Mac, LNK-14), for the life of the app.
    private func connectForever() async {
        while !Task.isCancelled {
            await runOneConnection()
            socket = nil
            if connection == .online && handover == nil {
                addMessage(level: "warning", message: linkConsole.map { "\($0.name) offline: retrying" } ?? "Engine offline", at: Date())
                if linkConsole == nil { DaemonLauncher.shared.engineLost() }   // REL-27; LNK-14: REL-31 never fires for a remote app
            }
            connection = .offline
            outputs = []; live.resetWatched(); liveZones.reset()
            control = ControlState(); controlMapping = nil; remote = RemoteState()
            assistantAllowed = false; assistantConnected = 0
            if handover == nil { try? await Task.sleep(nanoseconds: linkConsole == nil ? 1_000_000_000 : 2_000_000_000) }
        }
    }

    /// LNK-13: logs in to `console` on a probe socket; returns the error text, nil on success. On an error nothing else changes.
    /// On success this Mac's own engine stops (as Quit does, REL-13), the console and its password are kept, and the
    /// next attempt of the connection loop takes over the probe socket.
    func connect(to console: LinkConsole, password: String) async -> String? {
        guard let url = console.url, let text = LinkConsole.loginText(password) else { return "Not an address" }
        let task = URLSession.shared.webSocketTask(with: url)
        task.resume()
        var timedOut = false
        // FIX-75: a cancelled sleep (the success path's `defer`) must not cancel the socket just handed over.
        let timeout = Task { guard (try? await Task.sleep(nanoseconds: 10_000_000_000)) != nil else { return }; timedOut = true; task.cancel(with: .goingAway, reason: nil) }
        defer { timeout.cancel() }
        do {
            try await task.send(.string(text))
            guard case .string(let reply) = try await task.receive(),
                  let login = try? JSONDecoder().decode(Incoming.self, from: Data(reply.utf8)), login.type == "login" else {
                task.cancel(with: .goingAway, reason: nil)
                return "\(console.name) is not a CMDMX console"
            }
            if let error = login.error ?? (login.ok == true ? nil : "Login refused") {
                task.cancel(with: .goingAway, reason: nil)
                return error
            }
        } catch {
            task.cancel(with: .goingAway, reason: nil)
            return timedOut ? "No answer from \(console.name)" : "Could not reach \(console.name)"
        }
        DaemonLauncher.shared.stop()   // REL-13: only Mac 1 sends DMX
        console.savePassword(password)
        LinkConsole.persist(console)
        handover = task
        linkConsole = console
        linkError = nil; linkNeedsPassword = false
        socket?.cancel(with: .goingAway, reason: nil)
        return nil
    }

    /// LNK-14: File › Use this Mac's engine; the Keychain item stays.
    func useLocalEngine() {
        linkConsole = nil
        linkError = nil; linkNeedsPassword = false
        LinkConsole.forget()
        handover?.cancel(with: .goingAway, reason: nil); handover = nil
        socket?.cancel(with: .goingAway, reason: nil)
        DaemonLauncher.shared.resume()
    }

    /// UI-110: received, not yet handled.
    @ObservationIgnored private var inbox: [URLSessionWebSocketTask.Message] = []

    /// UI-110: what arrived within 2 ms is handled in one turn, in order, so the answers to one selection make one screen update.
    private func drainInbox() {
        let batch = inbox; inbox = []
        batch.forEach(handle)
    }

    /// Returns when the socket fails or closes. No `Origin` header is set (IPC-02).
    private func runOneConnection() async {
        inbox = []   // nothing of an old connection reaches this one
        guard let url else { return }
        let task: URLSessionWebSocketTask
        if let h = handover {
            task = h; handover = nil   // already logged in: its snapshot is buffered
            connection = .connecting
            socket = task
        } else {
            var login: String?
            if let c = linkConsole {   // LNK-03, LNK-14: the first message is the login, with the Keychain's password
                if linkNeedsPassword { return }   // LNK-14 (FIX-76): no login until connect(to:) or useLocalEngine() resets it
                let pw = await c.loadPassword()
                guard linkConsole == c else { return }   // switched away while the Keychain asked
                guard let pw, let text = LinkConsole.loginText(pw) else {
                    if !linkNeedsPassword { linkNeedsPassword = true }
                    return
                }
                login = text
            }
            connection = .connecting
            task = URLSession.shared.webSocketTask(with: url)
            socket = task
            task.resume()
            if let login { task.send(.string(login)) { if $0 != nil { task.cancel(with: .goingAway, reason: nil) } } }
        }
        do {
            while true {
                inbox.append(try await task.receive())
                if inbox.count == 1 {
                    Task { @MainActor [weak self] in
                        try? await Task.sleep(nanoseconds: 2_000_000)
                        self?.drainInbox()
                    }
                }
            }
        } catch {
            drainInbox()   // before the loss: a refused login arrives just before the close (LNK-14, FIX-76)
            task.cancel(with: .goingAway, reason: nil)
        }
    }

    // MARK: - Messages (engine → app)

    private struct LinkInfo: Decodable { let name: String? }   // only the name; `link` is also decoded as LinkState
    private struct LinkEnvelope: Decodable { let link: Tolerant<LinkState>? }
    private struct WireMessage: Decodable { let at: String?; let level: String; let message: String }

    /// Union of all server message shapes; unused fields stay nil.
    private struct Incoming: Decodable {
        let type: String
        let v: Int?
        let pid: Int?
        fileprivate let page: Tolerant<PageState>?
        let fadersPerPage: Int?
        let grandMaster: Double?
        fileprivate let playbacks: Tolerant<[Tolerant<PlaybackEntry>]>?
        fileprivate let pages: Tolerant<[PageLegend]>?
        let dbo: Bool?
        let on: Bool?
        let locked: Bool?
        let blind: Bool?
        let editing: Editing?
        let lockCodeSaved: Bool?
        fileprivate let playbackSettings: Tolerant<PlaybackSettings>?
        let level: Double?
        let message: String?
        let at: String?
        /// IPC-51: the snapshot's history.
        fileprivate let messages: Tolerant<[Tolerant<WireMessage>]>?
        fileprivate let fixtures: Tolerant<[FixtureInfo]>?   // a `cue.view` reply has other fixtures
        fileprivate let groups: Tolerant<[GroupInfo]>?   // a `usage` reply has a count
        /// The snapshot's `connected` (an id or null) and the `connected` delta's `id`.
        fileprivate let connected: Tolerant<Int>?
        fileprivate let id: Tolerant<Int>?
        fileprivate let palettes: Tolerant<[Tolerant<PaletteInfo>]>?
        fileprivate let zones: Tolerant<[Tolerant<ZoneInfo>]>?
        fileprivate let media: Tolerant<[Tolerant<MediaInfo>]>?
        fileprivate let ndi: Tolerant<NdiState>?
        fileprivate let paletteSettings: Tolerant<PaletteSettings>?
        fileprivate let planSettings: Tolerant<PlanSettings>?
        fileprivate let planGrid: Double?   // the `plan_settings` delta carries it at top level
        fileprivate let programmerSettings: Tolerant<ProgrammerSettings>?
        let programmer: ProgrammerState?
        fileprivate let effectCatalogue: Tolerant<EffectCatalogue>?
        fileprivate let outputs: Tolerant<[OutputNode]>?
        fileprivate let control: Tolerant<ControlState>?
        fileprivate let ports: Tolerant<[Tolerant<SerialPort>]>?
        fileprivate let show: Tolerant<ShowState>?
        fileprivate let easy: Tolerant<EasyState>?
        fileprivate let remote: Tolerant<RemoteState>?
        fileprivate let assistant: Tolerant<AssistantState>?
        fileprivate let shows: Tolerant<[Tolerant<ShowEntry>]>?
        fileprivate let dir: String?
        fileprivate let mediaDir: String?
        fileprivate let path: String?
        /// LNK-03: the login reply; LNK-04: the snapshot's `link`.
        let ok: Bool?
        let error: String?
        fileprivate let link: Tolerant<LinkInfo>?

        enum CodingKeys: String, CodingKey {
            case type, v, pid, page, pages, playbacks, dbo, on, locked, blind, editing, lockCodeSaved = "lock_code_saved", level, message, at, messages, fixtures, groups, connected, id, palettes, zones, media, ndi, programmer, outputs, control, ports, show, easy, shows, dir, path, remote, assistant, ok, error, link
            case fadersPerPage = "faders_per_page"
            case mediaDir = "media_dir"
            case grandMaster = "grand_master"
            case paletteSettings = "palette_settings"
            case planSettings = "plan_settings"
            case planGrid = "plan_grid"
            case programmerSettings = "programmer_settings"
            case playbackSettings = "playback_settings"
            case effectCatalogue = "effect_catalogue"
        }
    }

    private func handle(_ message: URLSessionWebSocketTask.Message) {
        guard case .string(let text) = message,
              case let data = Data(text.utf8),
              let incoming = try? JSONDecoder().decode(Incoming.self, from: data)
        else { return }

        // IPC-41: after a version mismatch nothing but a matching snapshot is applied.
        if incoming.type != "snapshot", protocolMismatch != nil { return }
        switch incoming.type {
        case "snapshot":
            if incoming.v != Self.protocolVersion {
                protocolMismatch = incoming.v.map { "v\($0)" } ?? "no version"
                let task = socket
                socket = nil
                task?.cancel(with: .goingAway, reason: nil)
                return
            }
            protocolMismatch = nil
            // UI-84, IPC-64: follow surfaces on every (re)connect and tell the daemon what is armed.
            if linkConsole == nil {   // LNK-09: a remote app never sends them
                sendJSON("surface.follow", ["on": true])
                sendJSON("surface.armed", ["function": armedSent as Any? ?? NSNull()])
            } else {   // LNK-13: a snapshot means the login held; the console is named by Mac 1 and kept
                if let n = incoming.link?.value?.name, !n.isEmpty { linkConsole?.name = n }
                linkConsole.map(LinkConsole.persist)
                linkError = nil
            }
            releaseTasks.values.forEach { $0.cancel() }; releaseTasks = [:]
            heldFaders = [:]; settling = []; lastSent = [:]
            gmHeld = false; gmSettling = false; gmLastSent = nil; gmEngineLevel = nil
            fadersPerPage = max(1, incoming.fadersPerPage ?? fadersPerPage)
            pageLive = incoming.page?.value ?? PageState()
            page = pageLive.withoutLevels
            playbackStored = [:]; playbackLive = [:]
            storePlaybackList(incoming.playbacks?.value)
            objectsChanged()
            pages = incoming.pages?.value ?? []
            dbo = incoming.dbo ?? false
            locked = incoming.locked ?? false
            blind = incoming.blind ?? false
            editing = incoming.editing
            onStageAsk = nil
            lockCodeSaved = incoming.lockCodeSaved ?? false
            playbackSettings = incoming.playbackSettings?.value
            connected = incoming.connected?.value
            cueView = nil
            usage = nil
            rdmDevices = []; rdmDiscovering = false
            updateTargets = nil
            grandMaster = (incoming.grandMaster ?? grandMaster).clamped01
            fixtures = incoming.fixtures?.value ?? []
            groups = incoming.groups?.value ?? []
            palettes = (incoming.palettes?.value ?? []).compactMap(\.value)
            paletteSettings = incoming.paletteSettings?.value
            planGrid = incoming.planSettings?.value?.planGrid ?? 0.5
            programmerSettings = incoming.programmerSettings?.value
            programmer = incoming.programmer ?? ProgrammerState()
            effectCatalogue = incoming.effectCatalogue?.value ?? EffectCatalogue()
            zones = (incoming.zones?.value ?? []).compactMap(\.value)
            media = (incoming.media?.value ?? []).compactMap(\.value)
            ndi = incoming.ndi?.value ?? NdiState()
            liveZones.prune(keeping: Set(zones.map(\.id)))
            liveZones.resubscribe()   // ZON-15: a new connection watches nothing yet
            if effectWheelsWanted { sendJSON("effect.wheels", ["on": true]) }   // FX-17: a new daemon starts with them off
            sendJSON("library.gels", ["range": "Lee"])   // IPC-47
            outputs = incoming.outputs?.value ?? []
            control = incoming.control?.value ?? ControlState()
            if let name = shownMapping { sendJSON("control.mapping", ["name": name]) }
            if let show = incoming.show?.value { self.show = show }
            easy = incoming.easy?.value ?? EasyState()
            remote = incoming.remote?.value ?? RemoteState()
            link = (try? JSONDecoder().decode(LinkEnvelope.self, from: data))?.link?.value ?? LinkState()
            assistantAllowed = incoming.assistant?.value?.allowed ?? false
            assistantConnected = incoming.assistant?.value?.connected ?? 0
            let labels = (try? JSONDecoder().decode(SnapshotUndo.self, from: data))?.undo?.value
            // UI-79: every step of another run (a restart, or another Mac's engine) is made since this app opened.
            if let opened = undoOpened {
                if opened.run != labels?.run { undoOpened = (labels?.run, 0); undoAsked = nil }
            } else {
                undoOpened = (labels?.run, labels?.last)
            }
            setUndo(labels)
            let entries = (try? JSONDecoder().decode(OutputEntries.self, from: data))?.output ?? []
            live.set(entries.compactMap(\.value), replacing: true)
            // UI-39: merge, the app keeps earlier lines across a daemon restart; known lines are skipped.
            var known = Set(messageLog.map { "\($0.at.timeIntervalSince1970)|\($0.level)|\($0.message)" })
            var added = false
            for m in (incoming.messages?.value ?? []).compactMap(\.value) {
                let at = Self.messageDate(m.at)
                guard known.insert("\(at.timeIntervalSince1970)|\(m.level)|\(m.message)").inserted else { continue }
                addMessage(level: m.level, message: m.message, at: at); added = true
            }
            if added { messageLog.sort { $0.at < $1.at } }
            if connection != .online { addMessage(level: "notice", message: "Engine connected", at: Date()) }
            connection = .online
            DaemonLauncher.shared.engineConnected(show: incoming.show?.value?.name, pid: incoming.pid)   // REL-26
            listShows()
        case "login":
            // LNK-03: only a refusal reaches here (the reply to a good login is `ok`); the listener closes the socket.
            if let e = incoming.error {
                linkError = e
                if e == "Wrong password" { linkNeedsPassword = true }   // LNK-14 (FIX-76): stop retrying, ask for a new password
                socket?.cancel(with: .goingAway, reason: nil)
            }
        case "page":
            // PBK-03: the delta carries the page fields at top level.
            if let state = try? JSONDecoder().decode(PageState.self, from: data) {
                pageLive = state
                if page != state.withoutLevels { page = state.withoutLevels }   // UI-98: a level alone does not republish
                rebuildSlots()
            }
        case "undo":
            if let labels = try? JSONDecoder().decode(UndoLabels.self, from: data) {
                // UI-79: a new step, or one somebody added to; an Undo or Redo gives another step and no new number.
                let edit = labels.last == nil || labels.last != undoLast || labels.step == undoStep
                // ponytail: `by` names a kind of client: an edit in CMDMXVIZ on this Mac after a fader move here still
                // counts as this app's. Not reset on reconnect.
                let mine = labels.by == nil || labels.by == (linkConsole == nil ? "app" : "mac")
                if editSent, edit, mine, !ownEdit { ownEdit = true }
                setUndo(labels)
            }
        case "programmer":
            // IPC-12: the delta carries the IPC-11 fields at top level.
            if let state = try? JSONDecoder().decode(ProgrammerState.self, from: data) { programmer = state }
        case "fixtures":
            if let fixtures = incoming.fixtures?.value { self.fixtures = fixtures }
        case "output":
            // IPC-58: changed entries only, merged; an entry is never removed by a delta.
            live.set(((try? JSONDecoder().decode(OutputEntries.self, from: data))?.fixtures ?? []).compactMap(\.value))
        case "output_grid":
            guard watching == .grid, let msg = try? JSONDecoder().decode(GridMessage.self, from: data) else { break }
            live.setGrid(msg.fixtures.compactMap(\.value).map { ($0.id, $0.values.compactMapValues(\.value)) })   // each changed row comes whole
        case "output_dmx":
            if let msg = try? JSONDecoder().decode(DMXMessage.self, from: data), watching == .dmx(msg.line) { live.setDMX(line: msg.line, channels: msg.channels) }
        case "outputs":
            if let outputs = incoming.outputs?.value { self.outputs = outputs }
        case "control":
            // CTL-39: the delta carries the section at top level. The shown mapping is asked for again
            // (Learn and edits change it), except after a delta that is only a new last input.
            if let state = try? JSONDecoder().decode(ControlState.self, from: data) {
                var rest = state; rest.lastInput = control.lastInput
                let onlyInput = rest == control && state.lastInput != control.lastInput
                control = state
                // A renamed or deleted mapping is not asked for: the screen moves on to the new name.
                if !onlyInput, let name = shownMapping, state.mappings.contains(where: { $0.name == name }) {
                    sendJSON("control.mapping", ["name": name])
                }
            }
        case "control.mapping":
            if let doc = ControlMappingDoc(data), doc.name == shownMapping { controlMapping = doc }
        case "ports":
            if let ports = incoming.ports?.value { serialPorts = ports.compactMap(\.value) }
        case "show":
            // SHW-15: the delta carries the show fields at top level. A switch or save changes the
            // list too, so ask again.
            if let state = try? JSONDecoder().decode(ShowState.self, from: data) { show = state }
            listShows()
        case "easy":   // EZY-04: the delta carries the whole view under `easy`
            if let state = incoming.easy?.value { easy = state }
        case "easy.leave":   // EZY-13: the asker only
            if incoming.ok == true { easyLeft.send() }
        case "remote":
            // RMT-15: the delta carries the whole section under `remote`.
            if let state = incoming.remote?.value { remote = state }
        case "link":
            // LNK-04: the delta carries the whole section under `link`.
            if let state = (try? JSONDecoder().decode(LinkEnvelope.self, from: data))?.link?.value { link = state }
        case "assistant":
            // AST-08: the delta carries `allowed` and `connected` at top level (`connected` is also the snapshot's own key).
            if let state = try? JSONDecoder().decode(AssistantState.self, from: data) {
                assistantAllowed = state.allowed; assistantConnected = state.connected
            }
        case "show.list":
            if let shows = incoming.shows?.value { self.shows = shows.compactMap(\.value) }
            showsDir = incoming.dir
            mediaDir = incoming.mediaDir
        case "show.merge.contents":
            mergeContents = try? JSONDecoder().decode(MergeContents.self, from: data)
        case "show.merge.plan":
            mergePlan = try? JSONDecoder().decode(MergePlan.self, from: data)
        case "patch.import_mvr.plan":
            mvrPlan = try? JSONDecoder().decode(MvrPlan.self, from: data)
        case "show.export_mvr":   // UI-107
            if let path = incoming.path { addMessage(level: "notice", message: "MVR written: \(path)", at: Date()); lastMessage = "MVR written: \(path)"; lastMessageLevel = "notice" }
        case "show.report":
            if let mac1, let path = incoming.path {   // LNK-12: the path is on Mac 1's disk
                addMessage(level: "notice", message: "Report written on \(mac1): \(path)", at: Date()); break
            }
            if let path = incoming.path, NSWorkspace.shared.open(URL(fileURLWithPath: path)) { break }
            say("The report could not be opened.")
        case "library.manufacturers":
            if let reply = try? JSONDecoder().decode(ManufacturersReply.self, from: data),
               trimmedOrNil(reply.query) == lastManufacturersQuery { libraryManufacturers = reply.items }
        case "library.models":
            if let reply = try? JSONDecoder().decode(ModelsReply.self, from: data),
               [trimmedOrNil(reply.manufacturer), trimmedOrNil(reply.query)] == lastModelsAsk {
                libraryModels = reply.items
                libraryModelsTruncated = reply.truncated ?? false
            }
        case "patch.profile":
            if let reply = try? JSONDecoder().decode(ProfileReply.self, from: data) { profileCache[reply.profileKey] = reply.profile }
            if let doc = try? JSONDecoder().decode(DocReply.self, from: data) {
                profileDocs[doc.profileKey ?? "\(doc.profile.manufacturer)/\(doc.profile.model)"] = doc.profile
            }
            acceptEditorProfile(data)
        case "library.profile":
            acceptEditorProfile(data)
        case "library.gels":
            if let reply = try? JSONDecoder().decode(GelsReply.self, from: data) { gels = reply.gels }
        case "profile.emitter":
            if let info = try? JSONDecoder().decode(EmitterInfo.self, from: data) { emitterInfo[info.name] = info }
        case "library.saved":
            if let saved = try? JSONDecoder().decode(SavedReply.self, from: data) {
                profileSaved = ProfileSaved(manufacturer: saved.manufacturer, model: saved.model, token: (profileSaved?.token ?? 0) + 1)
            }
        case "library.deleted":
            if let gone = try? JSONDecoder().decode(SavedReply.self, from: data) {
                profileDeleted = ProfileSaved(manufacturer: gone.manufacturer, model: gone.model, token: (profileDeleted?.token ?? 0) + 1)
            }
        case "library.imported":
            if var done = try? JSONDecoder().decode(GdtfImported.self, from: data) {
                done.token = (gdtfImported?.token ?? 0) + 1
                gdtfImported = done
            }
        case "groups":
            if let groups = incoming.groups?.value { self.groups = groups; objectsChanged() }
        case "palette_settings":
            // The delta carries the settings at top level.
            if let state = try? JSONDecoder().decode(PaletteSettings.self, from: data) { paletteSettings = state }
        case "plan_settings":
            if let g = incoming.planGrid { planGrid = g }
        case "programmer_settings":
            if let state = try? JSONDecoder().decode(ProgrammerSettings.self, from: data) { programmerSettings = state }
        case "zones":
            if let list = incoming.zones?.value {
                zones = list.compactMap(\.value)
                liveZones.prune(keeping: Set(zones.map(\.id)))
            }
        case "collect":
            struct Progress: Decodable { let done: Int; let total: Int }
            if let p = try? JSONDecoder().decode(Progress.self, from: data) { collect = p.done >= p.total ? nil : (p.done, p.total) }
        case "media":
            if let list = incoming.media?.value { media = list.compactMap(\.value) }
        case "ndi":
            if let n = incoming.ndi?.value, n != ndi { ndi = n }
        case "zone_preview":
            // ZON-15: up to 10 a second per watched zone; straight to the layers, nothing is republished.
            if let msg = try? JSONDecoder().decode(ZonePreviewMessage.self, from: data) { liveZones.set(msg) }
        case "palettes":
            if let list = incoming.palettes?.value { palettes = list.compactMap(\.value); objectsChanged() }
        case "playback":
            // PBK-35: the small live delta; the stored part stays.
            if let delta = try? JSONDecoder().decode(PlaybackLiveDelta.self, from: data), playbackStored[delta.id] != nil {
                storeLive(id: delta.id, delta.live)
                scheduleRebuild()
            }
        case "playbacks":
            // PBK-35: the whole list after a stored change; a playback that is gone disappears.
            storePlaybackList(incoming.playbacks?.value)
            objectsChanged()   // IPC-66, CTL-74
        case "pages":
            if let list = incoming.pages?.value { pages = list }
        case "connected":
            connected = incoming.id?.value
        case "cue.view":
            if let reply = try? JSONDecoder().decode(CueViewReply.self, from: data) { cueView = reply }
        case "update.targets":
            if let reply = try? JSONDecoder().decode(UpdateTargetsAnswer.self, from: data) { updateTargets = reply }
        case "why":
            if let reply = try? JSONDecoder().decode(WhyReply.self, from: data) { why = reply }
        case "usage":
            // UI-57: the detail answer has lists where the plain one has counts.
            if let detail = try? JSONDecoder().decode(UsageDetail.self, from: data) { usageDetail = detail; break }
            if let reply = try? JSONDecoder().decode(UsageReply.self, from: data) {
                usage = reply
                if let m = pendingMove, m.group != nil && m.group == reply.group || m.playback != nil && m.playback == reply.playback {
                    // Only a `page.slot` binding stops following a moved playback; an id binding follows it.
                    pendingMove?.controls = reply.playback == nil ? reply.controls : reply.controls.filter { $0.action.hasSuffix(" " + m.from) }
                    sayMoved()   // the move's delta may have come first
                }
                let key = reply.palette.map { "palette \($0)" } ?? reply.group.map { "group \($0)" } ?? reply.playback.map { "playback \($0)" }
                if let p = pendingDelete, p.key == key {
                    if lastMessage == p.shown {
                        let what = p.shown.dropLast(" Confirm on softkey A.".count)
                        var said = what + ""
                        if reply.palette != nil {
                            said += reply.cues == 0 ? " No cue uses it."
                                : " \(reply.cues) \(reply.cues == 1 ? "cue" : "cues") on \(reply.playbacks) \(reply.playbacks == 1 ? "playback" : "playbacks") \(reply.cues == 1 ? "uses" : "use") it and \(reply.cues == 1 ? "keeps" : "keep") its values."
                        }
                        if !reply.controls.isEmpty { said += " \(Self.names(reply.controls)) \(reply.controls.count == 1 ? "says" : "say") \(p.named) and will do nothing." }
                        lastMessage = said + " Confirm on softkey A."
                        if armedMessage == p.shown { armedMessage = lastMessage }   // UI-50: still the function's own
                    }
                    pendingDelete = nil
                }
            }
        case "dbo":
            if let on = incoming.on { dbo = on }
        case "playback_settings":
            if let state = try? JSONDecoder().decode(PlaybackSettings.self, from: data) { playbackSettings = state }
        case "blind":
            if let on = incoming.blind { blind = on }
        case "editing":
            editing = incoming.editing
        case "on_stage":
            // ponytail: the reply carries no command id and goes to every client, so match by time (2 s); upgrade if the daemon gets reply ids.
            if let sent = lastGuarded, Date().timeIntervalSince(sent.at) < 2, let m = incoming.message {
                onStageAsk = OnStageAsk(message: m, cmd: sent.cmd, fields: sent.fields)
            }
            lastGuarded = nil
        case "locked":
            if let on = incoming.locked { locked = on }
        case "lock_code_saved":   // UI-85
            if let on = incoming.lockCodeSaved { lockCodeSaved = on }
        case "surface":   // UI-84: not published state, so a surface key re-renders nothing by itself
            if let event = try? JSONDecoder().decode(SurfaceEvent.self, from: data) { surfaceEvents.send(event) }
        case "grand_master":
            if let level = incoming.level {
                if gmHeld { gmEngineLevel = level.clamped01; releaseGMIfEchoed() } else { grandMaster = level.clamped01 }
            }
        case "rdm":
            if let reply = try? JSONDecoder().decode(RdmReply.self, from: data) { rdmDevices = reply.devices }
            rdmDiscovering = false
        case "notice", "warning", "error": // PRG-96: a notice is informational; UI-39: all three go to the Messages list
            rdmDiscovering = false
            lastMessage = incoming.message
            lastMessageLevel = incoming.type
            if incoming.type == "notice" { noticeText = incoming.message }   // UI-80
            addMessage(level: incoming.type, message: incoming.message ?? "", at: Self.messageDate(incoming.at))
            if incoming.type != "notice" { refusals += 1; print("engine \(incoming.type): \(incoming.message ?? "")") }
        default:
            break
        }
    }

    /// Keeps the engine's live values per playback id. A held fader parks only the level (UI-22);
    /// the state is always shown as the engine reports it, so a mode-1 fade-out stays green.
    private func storeLive(id: Int, _ new: PlaybackLive) {
        var state = new
        if heldFaders[id] != nil {
            heldFaders[id] = .some(new.level)
            state.level = playbackLive[id]?.level ?? 0
        }
        playbackLive[id] = state
        releaseIfEchoed(id)
    }

    /// Replaces the stored part of every playback (snapshot, `playbacks` delta).
    private func storePlaybackList(_ list: [Tolerant<PlaybackEntry>]?) {
        let entries = (list ?? []).compactMap(\.value)
        playbackStored = Dictionary(entries.map { ($0.stored.id, $0.stored) }, uniquingKeysWith: { _, last in last })
        playbackLive = playbackLive.filter { playbackStored[$0.key] != nil }
        for entry in entries { storeLive(id: entry.stored.id, entry.live) }
        storedRevision += 1
        rebuildSlots()
    }

    private var rebuildPending = false

    /// Live deltas come up to 40 Hz per running list or chase; the views redraw from them at most
    /// every 1/30 s (VS3-05 run: a running list and a chase kept the main thread at 100 % and the
    /// screen seconds behind the engine). ponytail: a published change of `LivePlaybacks` still redraws every zone
    /// that observes it; split the live state per zone if that matters.
    private func scheduleRebuild() {
        guard !rebuildPending else { return }
        rebuildPending = true
        Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: 33_000_000)
            self?.rebuildPending = false
            self?.rebuildSlots()
        }
    }

    /// PBK-01/05: the strips show the current page's slots; the engine decides which playback each holds.
    private func rebuildSlots() {
        let playbacks = playbackStored.values.sorted { $0.id < $1.id }.map {
            PlaybackInfo(stored: $0, live: playbackLive[$0.id] ?? PlaybackLive())
        }
        let byId = Dictionary(playbacks.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        // UI-98: unfolded, a slot's `playback` is the list for every cue, so it is not a playback of the slot.
        let isUnfolded = pageLive.unfold != nil
        let bySlot = Dictionary(pageLive.slots.map { ($0.slot, $0) }, uniquingKeysWith: { first, _ in first })
        var levels: [Int: Double] = [:]
        livePlaybacks.sync(playbacks: playbacks, slots: (0..<fadersPerPage).map { index in
            guard let s = bySlot[index + 1] else { return PlaybackSlot(id: index, info: nil) }
            guard isUnfolded else { return PlaybackSlot(id: index, info: s.playback.flatMap { byId[$0] }) }
            guard let list = s.playback else { return PlaybackSlot(id: index, info: nil) }
            levels[index] = s.level ?? 0
            let info = byId[list]
            let chase = info?.isChase ?? false
            if let n = s.cue {
                return PlaybackSlot(id: index, info: nil, unfolded: UnfoldedSlot(list: list, cue: n, title: cueName(n, chase: chase),
                                                                              legend: info?.cue(n)?.legend ?? "", active: s.active ?? false))
            }
            // ponytail: display copy of CUE-03's append number (the engine numbers the cue).
            let next = floor(info?.stored.cues.map(\.number).max() ?? 0) + 1
            return PlaybackSlot(id: index, info: nil, unfolded: UnfoldedSlot(list: list, cue: nil, title: "+ " + cueName(next, chase: chase)))
        }, cueLevels: levels)
    }

    /// The playback with this id, if it still exists.
    func playback(_ id: Int) -> PlaybackInfo? { playbacks.first { $0.id == id } }
}

extension Double {
    var clamped01: Double { Swift.min(1, Swift.max(0, self)) }
}

/// UI-47: a delete says what it does before the confirmation.
extension EngineClient {
    func sayDelete(palette p: PaletteInfo) {
        let shown = "Delete palette \(p.number)\(p.legend.isEmpty ? "" : " " + p.legend)? Confirm on softkey A."
        say(shown)
        pendingDelete = ("palette \(p.number)", shown, "palette \(p.number)")
        sendJSON("usage", ["palette": p.number])
    }

    /// IPC-66, CTL-74: a delete names the controls that will then do nothing.
    func sayDelete(group g: GroupInfo) {
        let shown = "Delete \(g.title)? Confirm on softkey A."
        say(shown)
        pendingDelete = ("group \(g.id)", shown, "group \(g.id)")
        sendJSON("usage", ["group": g.id])
    }

    /// "BCF2000 Note 32 ch 1 and deck key 1/3".
    fileprivate static func names(_ controls: [UsageReply.Control]) -> String {
        let list = controls.map(\.shown)
        return list.count < 2 ? list.joined() : list.dropLast().joined(separator: ", ") + " and " + (list.last ?? "")
    }

    /// IPC-66: after a move, the controls that still say the old place.
    private func sayMoved() {
        guard let m = pendingMove, !m.controls.isEmpty else { return }
        let moved: Bool
        let text: String
        if let g = m.group {
            moved = !groups.contains { $0.id == g } && groups.contains { String($0.id) == m.to }
            text = "Group \(g) is now \(m.to). "
        } else {
            moved = m.playback.flatMap { playback($0) }.map { $0.homeHandle != m.from } ?? false
            text = "Playback \(m.from) is now \(m.to). "
        }
        guard moved else { return }
        pendingMove = nil
        // Not the armed function's own line: Move disarms right after and would take it away (UI-50).
        lastMessage = text + "\(Self.names(m.controls)) still \(m.controls.count == 1 ? "says" : "say") \(m.group.map { "group \($0)" } ?? m.from)."
        armedMessage = nil
    }

    /// CTL-74: the shown mapping marks bindings to nothing, so ask again when the objects change.
    private func objectsChanged() {
        sayMoved()
        guard let name = shownMapping else { return }
        let key = groups.map { String($0.id) }.joined(separator: ",") + "|" + palettes.map { String($0.number) }.joined(separator: ",")
            + "|" + playbackStored.values.sorted { $0.id < $1.id }.map { "\($0.id):\($0.page).\($0.slot)" }.joined(separator: ",")
        if key != objectsKey { objectsKey = key; if objectsSeen { sendJSON("control.mapping", ["name": name]) }; objectsSeen = true }
    }

    func sayDelete(playback info: PlaybackInfo) {
        var text = "Delete playback \(info.homeHandle)\(info.stored.legend.isEmpty ? "" : " " + info.stored.legend)?"
        if info.isRunning { text += " It is running: its output ends at once." }
        if info.stored.cues.count > 1 { text += " \(info.stored.cues.count) cues go with it." }
        say(text + " Confirm on softkey A.")
        pendingDelete = ("playback \(info.id)", text + " Confirm on softkey A.", "playback \(info.homeHandle)")
        sendJSON("usage", ["playback": info.id])
    }

    func sayDelete(cue: StoredCue, of list: PlaybackInfo) {
        var text = "Delete cue \(plain(cue.number))\(cue.legend.isEmpty ? "" : " " + cue.legend)?"
        if list.isRunning && list.live.cue?.current == cue.number { text += " It is the live cue: the output stays until the next Go." }
        say(text + " Confirm on softkey A.")
    }
}

/// UI-64: what the message zone says about the picks.
extension EngineClient {
    func sayPicks(_ ui: UIState) {
        let name = ui.function?.rawValue ?? "", n = ui.picks.count, del = ui.function == .delete
        guard let kind = ui.pickKind, let first = ui.picks.first else { return say("\(name): nothing picked.") }
        if n == 1 {
            switch kind {
            case .handle:
                guard let info = playback(first) else { return }
                if del { sayDelete(playback: info) } else { say("\(name) playback \(info.homeHandle): tap an empty handle.") }
            case .palette:
                guard let p = palettes.first(where: { $0.number == first }) else { return }
                if del { sayDelete(palette: p) } else { say("\(name) palette \(first): tap an empty cell.") }
            case .group:
                guard let g = groups.first(where: { $0.id == first }) else { return }
                if del { sayDelete(group: g) } else { say("\(name) group \(first): tap an empty cell.") }
            }
            return
        }
        let noun = kind == .handle ? "playbacks" : kind == .palette ? "palettes" : "groups"
        guard del else { return say("\(name) \(n) \(noun): tap the target") }
        var text = "Delete \(n) \(noun)"
        if kind == .handle, let whole = ui.wholePagePhrase(self) { text += " of \(whole)" }
        else if kind == .handle, let page = ui.pickedPage(self) { text += " on page \(page)" }
        text += "?"
        let running = kind == .handle ? ui.picks.filter { playback($0)?.isRunning == true }.count : 0
        if running > 0 { text += running == 1 ? " 1 is running: its output ends at once." : " \(running) are running: their output ends at once." }
        say(text + " Confirm on softkey A.")
    }
}
