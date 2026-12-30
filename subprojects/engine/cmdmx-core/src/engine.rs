//! The merge: active sources → one frame per universe per tick.
//!
//! Implements the phase-1 subset of `specs/modules/engine-merge.md`:
//! ENG-01 (HTP highest wins), ENG-02 (LTP latest wins), ENG-03 (priority),
//! ENG-04 (programmer at `Priority::Programmer`), ENG-05 (fader mode 0
//! scaling / LTP snap), ENG-06 (Grand Master), ENG-11 (determinism), ENG-12
//! (never stops on bad input).
//!
//! Colour is one value mapped nominally onto each fixture's mixing channels, with the
//! virtual dimmer and cells (ADR-005, LIB-03/04/07).
//!
//! Palette references (PAL-07, 11) resolve in the merge, every tick.
//!
//! Playback behaviour on the frame (VS2-21, PBK-15..23, 25..30): fader modes with times, kill
//! point, release, Release, playback groups, Flash/Swop/Latch and DBO. Actions change the
//! inputs; `tick` starts the timers and moves the intensity master before the merge.
//!
//! Locate, Highlight, Off, Rem Dim and Clear (VS2-05, PRG-23..29, 38..44, ENG-10): the located
//! set joins the merge under the programmer value, Highlight replaces the merged value before the
//! group masters, and a timed Clear leaves fades behind in the programmer.
//!
//! Not yet here, by design (each lands with its spec): chases, masters other than GM.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod merge;
mod mvr;
mod new_dimmer;
pub(crate) use new_dimmer::Lamp;
mod timeline;
mod timeline_run;
mod zones;

use crate::attribute::{AttributeDef, AttributeGroup, AttributeKind};
use crate::colour::{self, ColourModel, CtStep, TargetColour};
use crate::command::{self, Cells, Kind};
use crate::cuelist::{Ctx, Env, ListRun};
use crate::easy::{EasyButton, EasyView, Section, TileKind};
use crate::effect::{self, Beats, Clock, EffectApply, EffectSet, EntryId, StepsOp};
use crate::gel::{GelRef, GelTable};
use crate::image::{self, Image, ImageId};
use crate::output::{self, Node, NodeId, NodeKind};
use crate::palette::{
    self, Cell, Detected, Entry, GlobalValue, Limit, Palette, PaletteId, Record, RecordBy,
    RecordMode, Timing,
};
use crate::patch::{
    Arrangement, Axis, Behaviour, BehaviourEdit, Edge, Fixture, FixtureId, Handle, PatchAdd, Place,
    PlaceEdit,
};
use crate::playback::{
    check_bpm, fade_progress, merge_order, of_item, stagger_ranks, AddCue, BlockTo, BpmFader,
    BpmMaster, Button, ButtonKind, CellLimit, ChaseOptions, Covers, Cue, CueChange, CueEffect,
    CueNumber, CueValue, CueView, Direction, FaderMode, GroupMaster, GroupMode, GroupTime,
    HandleButton, HandleButtons, KillPoint, Kind as PlaybackKind, Layout, Link, ListAction,
    ListFader, ListLive, LoopAction, Master, MasterKind, Origin, Origins, Paging, Playback,
    PlaybackChange, PlaybackId, PlaybackRecord, PlaybackState, Priority, Release, ShapeSize,
    ShapeSizeSource, ShapeSpeed, ShapeSpeedSource, SizeMaster, SpeedSource, SwopShapes, Track,
    Unfold, UnfoldSlot, UpdateMode, UpdateTarget, UpdateTargets, Values, GROUP_SCALES, PAGES,
};
use crate::profile::{
    ColourMixing, ColourSystem, LogicalAttribute, Macro, Mode, Profile, COLOUR, DIMMER,
};
use crate::programmer::{
    default_lowlight, fan_factors, Align, AlignAttributes, AlignCount, AlignPalettes, AlignSource,
    AttributeGroupState, ChannelLevels, ClearLtp, ClearPrecedence, ColourView, EditPart,
    EffectView, Fade, FanCurve, FixtureValues, Grid, GridShortcut, GroupId, GroupRecordMode, Item,
    Order, PaletteUse, Programmer, ProgrammerSettingsChange, ProgrammerView, Resolution,
    WheelState,
};
use crate::show::{
    Meta, Show, ShowGroup, ShowNode, ShowOutput, ShowPage, ShowPalette, ShowPalettes, ShowPatch,
    ShowPlaybacks, ShowSettings, SCHEMA_VERSION,
};
use crate::value::{Reference, Stored, Value};
use crate::zone::{
    zone_profile, Live as ZoneLive, Media, MediaId, MediaKind, Zone, ZoneId, ZoneVals, ZONE_PROFILE,
};
use timeline_run::{set_held, TimelineRun};

/// MED-02: the copies of a still's pixels, and the hash of the file they were made from.
#[derive(Debug, Clone)]
struct StillCopies {
    sha256: String,
    zone: Image,
    fx: Image,
}
use crate::{CoreError, Timestamp, UniverseId, Warning, UNIVERSE_SIZE};

/// One universe's output, 512 slots. Start code is added by the transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    slots: [u8; UNIVERSE_SIZE],
}

impl Default for Frame {
    fn default() -> Self {
        Frame {
            slots: [0; UNIVERSE_SIZE],
        }
    }
}

impl Frame {
    pub fn slots(&self) -> &[u8; UNIVERSE_SIZE] {
        &self.slots
    }

    /// Slot by 1-based DMX address. Out-of-range reads give `None`, never a panic.
    pub fn channel(&self, address: u16) -> Option<u8> {
        address
            .checked_sub(1)
            .and_then(|i| self.slots.get(usize::from(i)).copied())
    }

    /// Write one attribute (coarse and optional fine byte) of a fixture at `address`.
    fn set_attribute(&mut self, address: u16, attr: &AttributeDef, value: f32) {
        // ENG-27: the byte of a split Dimmer is made after the merge (`settle_split`).
        if attr.range.is_some() {
            return;
        }
        let (coarse, fine) = attr.to_dmx(value);
        self.set_bytes(address, attr.channel, attr.fine_channel, coarse, fine);
    }

    /// Write a colour onto one mixing system, nominally (ADR-005): RGB as is, CMY inverted.
    fn set_mixing(&mut self, address: u16, mixing: &ColourMixing, colour: TargetColour) {
        let rgb = [colour.r, colour.g, colour.b];
        for (component, value) in mixing.components.iter().zip(rgb) {
            let value = match mixing.system {
                ColourSystem::Rgb => value,
                ColourSystem::Cmy => 1.0 - value,
            };
            let (coarse, fine) = component.to_dmx(value);
            self.set_bytes(
                address,
                component.channel,
                component.fine_channel,
                coarse,
                fine,
            );
        }
    }

    fn set_bytes(
        &mut self,
        address: u16,
        channel: u16,
        fine_channel: Option<u16>,
        coarse: u8,
        fine: Option<u8>,
    ) {
        let base = address.saturating_sub(1);
        self.set(base.saturating_add(channel), coarse);
        if let (Some(fine_ch), Some(fine_v)) = (fine_channel, fine) {
            self.set(base.saturating_add(fine_ch), fine_v);
        }
    }

    /// Zero `footprint` slots from `address` (a fixture left this place).
    fn clear(&mut self, address: u16, footprint: u16) {
        for a in address..address.saturating_add(footprint) {
            self.set(a, 0);
        }
    }

    fn set(&mut self, address: u16, value: u8) {
        if let Some(slot) = address
            .checked_sub(1)
            .and_then(|i| self.slots.get_mut(usize::from(i)))
        {
            *slot = value;
        }
    }
}

/// IPC-54: what deleting a palette touches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaletteUsage {
    pub cues: u32,
    pub playbacks: u32,
}

/// IPC-54: what removing a set of fixtures from the patch touches.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FixtureUsage {
    pub groups: u32,
    pub cues: u32,
    pub playbacks: u32,
    pub palettes: u32,
    pub empty_groups: u32,
    pub empty_cues: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Fader level at which LTP attributes of a mode-0/1 playback are asserted.
    pub ltp_trigger_level: f32,
    /// Faders per page (configuration, never hard-coded; default 8).
    pub faders_per_page: u16,
    /// Fixture buttons per page of the Fixtures window (PAT-14).
    pub handles_per_page: u16,
    /// Wheel step sizes as fractions of the full range (PRG-21).
    pub wheel_step_normal: f32,
    pub wheel_step_fine: f32,
    pub wheel_step_coarse: f32,
    /// Master fade time (s) and overlap (%) of palettes (PAL-15).
    pub palette_time: f32,
    pub palette_overlap: f32,
    /// Default Record By of palettes (PAL-02).
    pub record_by: RecordBy,
    /// Default Record By of playbacks, and the times of a new cue (PBK-10, PBK-12).
    pub cue_record_by: RecordBy,
    pub cue_delay: f32,
    pub cue_fade_in: f32,
    /// CUE-57: `None` = As In.
    pub cue_fade_out: Option<f32>,
    pub cue_delay_out: Option<f32>,
    pub cue_overlap: f32,
    /// The global release mask and time (PBK-20).
    pub release_mask: Vec<AttributeGroup>,
    pub release_time: f32,
    /// CUE-26, CUE-15, CUE-52, CUE-25.
    pub auto_connect: bool,
    pub cue_list_fader: ListFader,
    pub update_mode: UpdateMode,
    pub handle_buttons: HandleButtons,
    /// PRG-29, PRG-43, PRG-26 (`settings.programmer`, PRG-42).
    pub clear_precedence: ClearPrecedence,
    pub clear_ltp: ClearLtp,
    pub lowlight_level: f32,
    /// PRG-103.
    pub channel_levels: ChannelLevels,
    /// CUE-68: seconds a Go on a list is ignored after the last Go it accepted (0 = no guard).
    pub go_guard: f32,
    /// PLN-02: metres, the plan's snap and the default line spacing.
    pub plan_grid: f32,
    /// PBK-54: a cue a record creates gets an automatic legend.
    pub auto_legend: bool,
    /// FX-47.
    pub swop_shapes: SwopShapes,
}

/// CUE-68: the Go guard's default and upper limit, in seconds.
pub(crate) const DEFAULT_GO_GUARD: f32 = 0.5;
pub(crate) const DEFAULT_PLAN_GRID: f32 = 0.5;
pub(crate) const MAX_GO_GUARD: f32 = 2.0;

/// PBK-12, PBK-20 (`settings.playback`): every field optional, all or nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackSettingsChange {
    pub record_by: Option<RecordBy>,
    pub delay: Option<f32>,
    pub fade_in: Option<f32>,
    /// CUE-57: `Some(None)` = As In.
    pub fade_out: Option<Option<f32>>,
    pub delay_out: Option<Option<f32>>,
    pub overlap: Option<f32>,
    pub release_mask: Option<Vec<AttributeGroup>>,
    pub release_time: Option<f32>,
    pub auto_connect: Option<bool>,
    pub cue_list_fader: Option<ListFader>,
    pub update_mode: Option<UpdateMode>,
    pub handle_buttons: Option<HandleButtons>,
    /// CUE-68: 0..=2 s.
    pub go_guard: Option<f32>,
    /// PBK-54.
    pub auto_legend: Option<bool>,
    /// FX-47.
    pub swop_shapes: Option<SwopShapes>,
}

/// PBK-09: the default record mask, every group.
pub const ALL_GROUPS: [AttributeGroup; 8] = [
    AttributeGroup::I,
    AttributeGroup::P,
    AttributeGroup::C,
    AttributeGroup::G,
    AttributeGroup::B,
    AttributeGroup::E,
    AttributeGroup::S,
    AttributeGroup::Fx,
];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            ltp_trigger_level: 0.02,
            faders_per_page: 8,
            handles_per_page: 40,
            wheel_step_normal: 1.0 / 255.0,
            wheel_step_fine: 1.0 / 65535.0,
            wheel_step_coarse: 1.0 / 25.0,
            palette_time: 0.0,
            palette_overlap: 100.0,
            record_by: RecordBy::Mixed,
            cue_record_by: RecordBy::Channel,
            cue_delay: 0.0,
            cue_fade_in: 0.0,
            cue_fade_out: None,
            cue_delay_out: None,
            cue_overlap: 100.0,
            release_mask: Vec::new(),
            release_time: 2.0,
            auto_connect: true,
            cue_list_fader: ListFader::KillWithOff,
            update_mode: UpdateMode::Forwards,
            handle_buttons: HandleButtons::BestPractice,
            clear_precedence: ClearPrecedence::default(),
            clear_ltp: ClearLtp::default(),
            lowlight_level: default_lowlight(),
            channel_levels: ChannelLevels::default(),
            go_guard: DEFAULT_GO_GUARD,
            plan_grid: DEFAULT_PLAN_GRID,
            auto_legend: true,
            swop_shapes: SwopShapes::default(),
        }
    }
}

/// PAL-36: an edit of a palette in progress.
#[derive(Debug)]
struct Editing {
    palette: PaletteId,
    set_aside: EditPart,
}

/// The engine. Deterministic: the same sequence of calls yields the same frames.
#[derive(Debug)]
pub struct Engine {
    settings: Settings,
    profiles: BTreeMap<String, Profile>,
    fixtures: BTreeMap<FixtureId, Fixture>,
    /// User number -> id (PAT-06, PAT-12).
    numbers: BTreeMap<u32, FixtureId>,
    /// Above every id ever patched, so ids are never reused (PAT-12).
    next_id: FixtureId,
    playbacks: BTreeMap<PlaybackId, Playback>,
    states: BTreeMap<PlaybackId, PlaybackState>,
    /// Above every playback id ever used, so ids are never reused (PBK, Definitions).
    playback_next_id: PlaybackId,
    /// Legends of the `PAGES` pages (PBK-08).
    page_legends: Vec<String>,
    grand_master: f32,
    /// PBK-30: Dead Black Out. Live state, not in the show.
    dbo: bool,
    /// PBK-27: the playback whose Swop wins, set by the last tick.
    swop_owner: Option<PlaybackId>,
    /// Current page of playbacks, 1..=PAGES (PBK-02). Live state, not in the show.
    page: u16,
    activation_seq: u64,
    /// FX-108: `activation_seq` at the end of the last tick: a playback activated later was not on stage.
    tick_seq: u64,
    /// ENG-30: the hand was let go since the last tick: the next one notes how far each fall is covered (a Release
    /// does so at once).
    let_go_pending: bool,
    /// CUE-76: the fixtures an intensity attribute lights in this tick's output, in id order.
    mid_lit: Vec<FixtureId>,
    /// PRG-72: seeds the next Shuffle. Live state: not saved, not undone.
    shuffle_seq: u64,
    frames: BTreeMap<UniverseId, Frame>,
    warnings: Vec<Warning>,
    /// PAT-50: lamp macros on their way. Live state: not saved, not undone.
    macros: BTreeMap<FixtureId, RunningMacro>,
    notices: Vec<String>,
    last_tick: Option<Timestamp>,
    programmer: Programmer,
    /// PRG-49: a group holds items, whole fixtures and cells.
    groups: BTreeMap<GroupId, Vec<Item>>,
    /// PRG-79: the grid a group was recorded with; absent = grid off.
    group_grids: BTreeMap<GroupId, Grid>,
    /// PRG-90: a group's legend; an empty legend has no entry.
    group_legends: BTreeMap<GroupId, String>,
    palettes: BTreeMap<PaletteId, Palette>,
    /// Above every palette id ever used, so ids are never reused (PAL, Definitions).
    palette_next_id: PaletteId,
    /// FX-86, MED-02: the 256 copies of the stills that are not missing, in id order. Derived
    /// from `still_copies`: see `media_changed`.
    images: Vec<Image>,
    /// MED-02: the 512 copies the zones sample, as `images`.
    zone_images: Vec<Image>,
    /// MED-02: the stills' pixels. Live state: not saved, not undone. An entry stays when its
    /// still is removed, so an undo brings the pixels back.
    still_copies: BTreeMap<MediaId, StillCopies>,
    /// Counts the copies made, so a pixel effect notices new pixels under an old id.
    still_epoch: u64,
    /// MED-01: above every media id ever used, so ids are never reused (UNDO-11); 0: none yet.
    media_next_id: MediaId,
    /// EZY-01: the Easy view; in the show and in undo, not carried by a merge or a new show.
    easy: EasyView,
    /// MED-04: counts the edits (undo steps, undo, redo); live, so the daemon works out the
    /// media users only when one happened.
    edits: u64,
    /// ZON-01: the zones, in zone order.
    zones: Vec<Zone>,
    /// Above every zone id ever used, so ids are never reused.
    zone_next_id: ZoneId,
    /// SHW-43: the video files of the show.
    media: Vec<Media>,
    /// ZON-12: media whose file the daemon cannot find. Live state: not saved, not undone.
    media_missing: BTreeSet<MediaId>,
    /// ZON-14: NDI sources that send nothing. Live state: not saved, not undone.
    ndi_silent: BTreeSet<String>,
    /// ZON-14: what the finder found (runtime available, source names). Live state.
    ndi_found: (bool, Vec<String>),
    /// ZON-02: members, clocks and composites. Live state: not saved, not undone.
    zone_live: ZoneLive,
    /// ZON-08: the values of the zones' fixtures this tick (the buffer is kept, so a tick
    /// allocates nothing).
    zone_vals: Vec<(ZoneId, ZoneVals)>,
    /// FX-108: scratch of `limit_cells`.
    cell_lights: Vec<CellLight>,
    /// PRG-67: the gel table `Lee n` reads.
    gels: GelTable,
    /// OUT-13: where each line is sent, by id.
    nodes: BTreeMap<NodeId, Node>,
    /// Above every node id ever used, so ids are never reused (OUT-13).
    node_next_id: NodeId,
    /// Attribute group the wheels show (PRG-17/18).
    active_group: AttributeGroup,
    /// How the Colour wheels are shown (PRG-17, PRG-30).
    colour_model: ColourModel,
    /// Last value of every LTP logical attribute per fixture: what it outputs while
    /// nothing proposes it, and where a wheel starts (LIB-03, PRG-20).
    /// PRG-51: a cell has its own entry only when the tick merges it on its own (a cell without
    /// an entry follows the fixture's held value).
    /// ENG-29: the covers in the output of the last tick; live state.
    covers: Covers,
    held: BTreeMap<Item, BTreeMap<String, Value>>,
    /// CUE-26: the list the Go block acts on. Live state, not in the show.
    connected: Option<PlaybackId>,
    /// PRG-26: Highlight. Live state, not in the show or the edit state.
    highlight: bool,
    /// PRG-105: Blind. The programmer as the stage sees it, frozen when Blind began; `None` =
    /// Live. Live state, not in the show or the edit state (PRG-109).
    blind: Option<Programmer>,
    /// PAL-36: the palette being edited and the programmer set aside for it. Live state.
    editing: Option<Editing>,
    /// PRG-56: Fan mode and the last curve; live state, not undoable, not saved.
    fan: Option<FanCurve>,
    fan_curve: FanCurve,
    /// Above every programmer effect entry id ever made, so ids and seeds are never reused
    /// (FX-01, FX-14). Not in the edit state.
    effect_next_id: EntryId,
    /// FX-09: the clocks of the programmer entries. Live state: undo does not rewind them (FX-20).
    effect_live: BTreeMap<EntryId, EffectLive>,
    /// FX-17: the wheels act on the current effect entry. Live state.
    effect_wheels: bool,
    /// FX-24: the effects of each active playback's cue. Live state.
    cue_fx: BTreeMap<PlaybackId, CueFx>,
    /// FX-108: what was let go since the last tick, as it was just before: releases within one tick go as one.
    /// `None` while a tick runs: what happens in it has its own moment.
    gone: Option<BTreeMap<PlaybackId, WasOn>>,
    /// CUE-70: the unfolded list and the cue page its faders show. Live state: not in the show or
    /// the edit state.
    unfold: Option<(PlaybackId, u16)>,
    /// CUE-72: the source of each raised cue of the unfolded list, a hidden memory in `playbacks`
    /// and `states` (ids from `UNFOLD_BASE`) that lives while the cue is up or releasing.
    unfold_cues: BTreeMap<CueNumber, PlaybackId>,
    /// TML-11: the one timeline that is on. Live state: not in the show or the edit state.
    timeline: Option<TimelineRun>,
    /// TML-05: what the clock says for the next tick; `None` is the internal clock.
    timeline_reading: Option<crate::timeline::Reading>,
    /// TML-06: where Play starts, per timeline that is off or paused at it.
    timeline_start: BTreeMap<PlaybackId, f64>,
    /// TML-10: the muted tracks, by timeline.
    timeline_muted: BTreeMap<PlaybackId, BTreeSet<PlaybackId>>,
    /// `timeline_substeps`' steps; the buffer is kept, so a playing tick allocates nothing.
    timeline_steps: Vec<(PlaybackId, f32, Timestamp, usize)>,
}

/// CUE-72: ids from here on are the sources of unfolded cues; no user playback has one.
const UNFOLD_BASE: PlaybackId = 0xFFF0_0000;

fn hidden(id: PlaybackId) -> bool {
    id >= UNFOLD_BASE
}

/// CUE-72: the cue at `at` of `list` as a memory `id`: its state (tracked values included), its
/// times and effects, the list's priority and release.
fn unfold_source(list: &Playback, at: usize, id: PlaybackId) -> Option<Playback> {
    let cue = list.cues.get(at)?;
    let mut values = Values::new();
    for (fixture, attributes) in list.cue_state(at) {
        for (name, (stored, _)) in attributes {
            values
                .entry(fixture)
                .or_default()
                .insert(name.to_string(), stored);
        }
    }
    let mut source = Playback::new(id, 0, 0, Values::new());
    source.priority = list.priority;
    source.release_mask = list.release_mask.clone();
    source.release_time = list.release_time;
    source.cues = vec![Cue {
        values,
        effects: list.effect_state(at),
        link: Link::Wait,
        track: Track::Track,
        dormant: BTreeMap::new(),
        ..cue.clone()
    }];
    Some(source)
}

/// FX-14: what [`Engine::effect_make`] makes an entry from.
struct EntrySpec {
    look: Option<String>,
    shape: effect::Shape,
    attributes: Vec<String>,
    params: Option<effect::Params>,
    one_per_position: bool,
    colours: Vec<TargetColour>,
    palette: Option<PaletteId>,
    /// FX-62, 64: `None` takes the palette entry's own.
    stack: Option<effect::Stack>,
    /// FX-91: a palette entry's blend, copied.
    blend: effect::Blend,
    /// FX-73: a palette's steps, copied.
    steps: Vec<effect::Step>,
    /// FX-72: a step effect still being recorded.
    recording: bool,
    /// FX-82: the map of a `Map` entry; `None` makes the default one.
    map: Option<effect::Map>,
}

/// FX-108: a playback as it was just before it was let go, and the time its fall got (`None`: no fall).
#[derive(Debug)]
struct WasOn {
    state: PlaybackState,
    fx: Option<CueFx>,
    duration: Option<f32>,
    /// Its fall holds levels, so it is among those of the playback.
    fell: bool,
}

/// FX-24: the index of the cue a playback runs now, if any.
fn cue_index(playback: &Playback, state: Option<&PlaybackState>) -> Option<usize> {
    if is_list(playback) {
        let current = state.and_then(|s| s.run.current);
        current.and_then(|n| playback.cues.iter().position(|c| c.number == n))
    } else {
        (!playback.cues.is_empty() && !playback.kind.is_master()).then_some(0)
    }
}

/// What [`CueFx::start`] asks of the engine.
type StartsWith<'a> = (
    bool,
    &'a dyn Fn(&effect::Entry) -> bool,
    &'a dyn Fn(Item, &str) -> bool,
    &'a dyn Fn(Item, &str) -> f32,
);

/// FX-24: the effects a playback's current cue runs. Live state, never saved.
#[derive(Debug, Clone, Default)]
struct CueFx {
    /// The playback's activation this was built for: a new one starts over.
    activated: u64,
    /// The cue the runs were built for; `None` before the first.
    cue: Option<CueNumber>,
    /// FX-66: the engine's activation sequence when the current cue's runs were built.
    started: u64,
    /// The [`Run::key`] of the next new run.
    next_key: u32,
    runs: Vec<Run>,
    /// FX-26, ENG-29: per lamp and attribute, what each Go made its intensity shapes show.
    shown: ShownOn,
    /// FX-108: released dips on their way out; they outlive the activation.
    falling: Vec<DipFall>,
}

/// FX-108: a released dip: its run goes on while its depth falls from `m` to 0.
#[derive(Debug, Clone)]
struct DipFall {
    run: Run,
    m: f32,
    /// Set by the first tick after the release, as a `Release`'s.
    start: Option<Timestamp>,
    duration: f32,
    /// The fader level at the release, for FX-57, and the activation, for FX-48.
    level: f32,
    activated: u64,
}

impl DipFall {
    fn depth(&self, now: Timestamp) -> f32 {
        let elapsed = self.start.map_or(-1.0, |s| (now - s) as f32);
        self.m * (1.0 - fade_progress(elapsed, self.duration))
    }

    fn finished(&self, now: Timestamp) -> bool {
        self.start
            .is_some_and(|s| (now - s) as f32 >= self.duration)
    }
}

type ShownOn = BTreeMap<Item, BTreeMap<String, Shown>>;

/// FX-26, ENG-29: the intensity shapes of a list on one attribute of a lamp, as its Gos brought them: each change
/// fades in over what was there. Level and cover both come from here, so the light never steps.
#[derive(Debug, Clone)]
struct Shown {
    /// ENG-29, *Changing over*: what was covered when the first shape came.
    from_cover: f32,
    /// Oldest first.
    changes: Vec<Change>,
}

impl Shown {
    /// With more fades than this over each other the oldest shows no more.
    const MOST: usize = 64;
}

#[derive(Debug, Clone)]
struct Change {
    /// The [`Run::key`] of the shape to show; `None`: no shape, the stored level.
    to: Option<u32>,
    /// The fade to it, `(start, seconds)`; `None`: at once.
    ramp: Option<(Timestamp, f32)>,
}

/// Does `r` still show on one of its lamps at `now`: no change after the one to it is all the way in.
fn shows(shown: &ShownOn, r: &Run, now: Timestamp) -> bool {
    let on = |s: &Shown| {
        for c in s.changes.iter().rev() {
            if c.to == Some(r.key) {
                return true;
            }
            if ramp_progress(c.ramp, now) >= 1.0 {
                break;
            }
        }
        false
    };
    r.entry.members.iter().any(|m| {
        shown
            .get(m)
            .is_some_and(|of| (r.entry.attributes.iter()).any(|name| of.get(name).is_some_and(on)))
    })
}

/// FX-24, 26: one entry of a playback's cue, with its own clock.
#[derive(Debug, Clone)]
struct Run {
    /// Unique in its [`CueFx`]; a run that continues over a Go keeps it.
    key: u32,
    /// [`is_level`] when the tops were last worked out: a live palette edit may change it.
    level: bool,
    /// FX-105: [`effect::Entry::htp_only`], worked out when the run is built.
    htp_only: bool,
    /// The entry as the cue state gives it, members cut to those this run drives.
    entry: effect::Entry,
    clock: Clock,
    /// FX-77: a clock per position, empty while every member runs on `clock`.
    members: Vec<Clock>,
    /// The clock runs from here (the cue's start plus its delay).
    start: Timestamp,
    last: Timestamp,
    /// FX-26: the parameters of the cue before, fading to the entry's from `(start, seconds)`.
    blend: Option<(effect::Params, Timestamp, f32)>,
    /// FX-26: the output fades in (weight 0 to 1) or, `leaving`, out over `(start, seconds)`.
    ramp: Option<(Timestamp, f32)>,
    leaving: bool,
    /// FX-87: the map and colours of the cue before, fading to the entry's over `blend`'s time.
    map_blend: Option<MapBlend>,
}

/// FX-87: a map's picture and colours between two cues.
#[derive(Debug, Clone)]
struct MapBlend {
    from: effect::Map,
    /// Empty when the lists differ in length: the new list shows at once.
    from_colours: Vec<TargetColour>,
    to: effect::Map,
    to_colours: Vec<TargetColour>,
}

impl MapBlend {
    /// Put the picture `k` (0..=1) of the way on `entry`. Allocation-free.
    fn apply(&self, entry: &mut effect::Entry, k: f32) {
        // The entry starts as `to`: only what fades is written, in place (text and image stay).
        let Some(map) = entry.map.as_mut() else {
            return;
        };
        if k >= 1.0 {
            (map.angle, map.zoom, map.centre) = (self.to.angle, self.to.zoom, self.to.centre);
            entry.colours.clone_from(&self.to_colours);
            return;
        }
        let mix = |a: f32, b: f32| a + (b - a) * k;
        map.angle = mix(self.from.angle, self.to.angle);
        map.zoom = mix(self.from.zoom, self.to.zoom);
        map.centre = [
            mix(self.from.centre[0], self.to.centre[0]),
            mix(self.from.centre[1], self.to.centre[1]),
        ];
        if self.from_colours.len() == self.to_colours.len() {
            let pairs = self.from_colours.iter().zip(&self.to_colours);
            for (c, (a, b)) in entry.colours.iter_mut().zip(pairs) {
                *c = TargetColour {
                    r: mix(a.r, b.r),
                    g: mix(a.g, b.g),
                    b: mix(a.b, b.b),
                };
            }
        }
    }
}

impl Run {
    /// When a leaving run is gone.
    fn gone(&self) -> Option<Timestamp> {
        let (start, fade) = self.ramp.filter(|_| self.leaving)?;
        Some(start + f64::from(fade))
    }

    /// TML-34: its times move along with a jump that skips rounds.
    fn skip_time(&mut self, by: f64) {
        self.start += by;
        self.last += by;
        if let Some(b) = &mut self.blend {
            b.1 += by;
        }
        if let Some(r) = &mut self.ramp {
            r.0 += by;
        }
    }
}

impl CueFx {
    /// The runs of the cue, then the falling dips.
    fn all(&self) -> impl Iterator<Item = &Run> {
        (self.runs.iter()).chain(self.falling.iter().map(|f| &f.run))
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut Run> {
        (self.runs.iter_mut()).chain(self.falling.iter_mut().map(|f| &mut f.run))
    }

    /// TML-34: falling dips and the fades of the shapes move along with a jump.
    fn skip_time(&mut self, by: f64) {
        self.runs.iter_mut().for_each(|r| r.skip_time(by));
        let changes = (self.shown.values_mut())
            .flat_map(BTreeMap::values_mut)
            .flat_map(|s| &mut s.changes);
        for ramp in changes.filter_map(|c| c.ramp.as_mut()) {
            ramp.0 += by;
        }
        for f in &mut self.falling {
            f.run.skip_time(by);
            f.start = f.start.map(|s| s + by);
        }
    }

    /// FX-26: push a change wherever the top shape of a lamp (the last one in the cue's order that is not
    /// leaving) is no longer the one shown. `ramp` gets the new top and the run shown before. `covered`: what a lamp
    /// that gets its first shape starts from (ENG-29).
    fn show_tops(
        &mut self,
        htp: &dyn Fn(Item, &str) -> bool,
        covered: &dyn Fn(Item, &str) -> f32,
        ramp: impl Fn(Option<&Run>, Option<&Run>) -> Option<(Timestamp, f32)>,
    ) {
        let Self { runs, shown, .. } = self;
        for r in runs.iter().filter(|r| r.level && !r.leaving) {
            for name in &r.entry.attributes {
                for &m in r.entry.members.iter().filter(|m| htp(**m, name)) {
                    let of = shown.entry(m).or_default();
                    if !of.contains_key(name) {
                        let from_cover = covered(m, name);
                        let changes = Vec::new();
                        of.insert(
                            name.clone(),
                            Shown {
                                from_cover,
                                changes,
                            },
                        );
                    }
                }
            }
        }
        for (&item, of) in shown.iter_mut() {
            for (name, s) in of.iter_mut() {
                let holds = |r: &&Run| r.index(item, name).is_some();
                let top = (runs.iter().rev())
                    .filter(holds)
                    .find(|r| r.level && !r.leaving);
                let to = top.map(|r| r.key);
                let was = s.changes.last().and_then(|c| c.to);
                if to != was {
                    let was = runs.iter().filter(holds).find(|r| Some(r.key) == was);
                    let ramp = ramp(top, was);
                    s.changes.push(Change { to, ramp });
                }
            }
        }
    }

    /// FX-26: forget what a later change, all the way in, has taken the place of, then the leaving shapes that show
    /// on no lamp any more. So a chase whose fades never end keeps a few, not one per step. Allocation-free.
    fn prune(&mut self, now: Timestamp) {
        let Self { runs, shown, .. } = self;
        shown.retain(|_, of| {
            of.retain(|_, s| {
                let whole = |c: &Change| ramp_progress(c.ramp, now) >= 1.0;
                let settled = s.changes.iter().rposition(whole).unwrap_or(0);
                let over = s.changes.len().saturating_sub(Shown::MOST);
                s.changes.drain(..settled.max(over));
                match s.changes.as_slice() {
                    [] => false,
                    [only] => only.to.is_some() || !whole(only),
                    _ => true,
                }
            });
            !of.is_empty()
        });
        // One that also drives other attributes runs its own fade out there first.
        let over = |r: &Run| r.htp_only || r.weight(now) <= 0.0;
        runs.retain(|r| !(r.leaving && r.level && over(r) && !shows(shown, r, now)));
    }

    /// FX-26, ENG-29: from `under` (given the cover the first shape came on) through the changes of a lamp's
    /// attribute, with `left` where no shape that `counts` is; `None` when there is none at all.
    fn shown_mix<'a, V: Copy>(
        &'a self,
        (item, attribute): (Item, &str),
        now: Timestamp,
        (under, left): (impl FnOnce(f32) -> V, V),
        (counts, value): (impl Fn(&Run) -> bool, impl Fn(&'a Run, usize) -> V),
        lerp: impl Fn(V, V, f32) -> V,
    ) -> Option<V> {
        let shown = self.shown.get(&item)?.get(attribute)?;
        let (mut out, mut any) = (under(shown.from_cover), false);
        for c in &shown.changes {
            let shape = |key| {
                let run = |r: &&Run| r.key == key && r.level && counts(r);
                let on = |r| Some(value(r, r.index(item, attribute)?));
                self.runs.iter().filter(run).find_map(on)
            };
            let to = c.to.and_then(shape);
            any |= to.is_some();
            out = lerp(out, to.unwrap_or(left), ramp_progress(c.ramp, now));
        }
        any.then_some(out)
    }

    /// PAT-26: the runs that are not leaving take members, positions and count from the cue state
    /// `incoming` as it is now; clocks, starts, blends and ramps stay. A run left empty stays, so
    /// an undo brings its entry back on its clock; a member no run holds joins the first run of
    /// its entry (none: it shows at the next start).
    fn follow(&mut self, incoming: &[effect::Entry]) {
        let same = |a: &effect::Entry, b: &effect::Entry| {
            // FX-73: step entries pair only with the same steps.
            a.id == b.id && a.shape == b.shape && a.attributes == b.attributes && a.steps == b.steps
        };
        for r in self.runs.iter_mut().filter(|r| !r.leaving) {
            let hold: Vec<&effect::Entry> = incoming.iter().filter(|e| same(&r.entry, e)).collect();
            r.entry
                .drop_members(|m| !hold.iter().any(|e| e.members.contains(m)));
        }
        for e in incoming {
            let live: Vec<usize> = (0..self.runs.len())
                .filter(|&i| {
                    self.runs
                        .get(i)
                        .is_some_and(|r| !r.leaving && same(&r.entry, e))
                })
                .collect();
            let held = |m: &Item| {
                live.iter().any(|&i| {
                    self.runs
                        .get(i)
                        .is_some_and(|r| r.entry.members.contains(m))
                })
            };
            let missing: Vec<Item> = e.members.iter().filter(|m| !held(m)).cloned().collect();
            let sharing = live.iter().copied().find(|&i| {
                self.runs
                    .get(i)
                    .is_some_and(|r| r.entry.members.iter().any(|m| e.members.contains(m)))
            });
            let target = sharing.or(live.first().copied());
            if let Some(run) = target.and_then(|i| self.runs.get_mut(i)) {
                run.entry.members.extend(missing);
            }
        }
        for r in self.runs.iter_mut().filter(|r| !r.leaving) {
            let hold: Vec<&effect::Entry> = incoming.iter().filter(|e| same(&r.entry, e)).collect();
            let at = |m: &Item| {
                hold.iter()
                    .find_map(|e| e.members.iter().position(|x| x == m).map(|k| (*e, k)))
            };
            r.entry.positions = (r.entry.members.iter())
                .map(|m| {
                    at(m)
                        .and_then(|(e, k)| e.positions.get(k).copied())
                        .unwrap_or(0)
                })
                .collect();
            if let Some((e, _)) = r.entry.members.first().and_then(at) {
                r.entry.count = e.count;
            }
        }
    }

    /// FX-26: the runs of `cue` (its state `incoming`) at `now`, from the runs of the cue before.
    /// Per member and attribute: an entry of the same shape continues the clock and fades size,
    /// top and BPM over the fade time; otherwise the outputs crossfade (an effect the cue lacks
    /// fades out, one it starts fades in), and the first cue of a playback just starts.
    fn start(
        &mut self,
        incoming: Vec<effect::Entry>,
        cue: &Cue,
        palettes: &BTreeMap<PaletteId, Palette>,
        now: Timestamp,
        chase_fade: Option<f32>,
        // FX-105: a list or chase, and `Entry::htp_only`. FX-63: an `Htp` attribute. ENG-29: what its priority covers.
        (list, htp_only, htp, covered): StartsWith,
    ) {
        let fresh = self.cue.is_none();
        // CUE-56: delay, fade in, delay out, fade out. CUE-81: a chase step takes its crossfade.
        let times = |group: AttributeGroup| match (chase_fade, cue.group_times.get(&group)) {
            (Some(f), _) => (0.0, f, 0.0, f),
            (None, Some(g)) => (g.delay, g.fade, g.delay, g.fade),
            (None, None) => (
                cue.delay,
                cue.fade_in,
                cue.delay_out_in_force(),
                cue.fade_out_in_force(),
            ),
        };
        let first_new = self.next_key;
        let mut before = std::mem::take(&mut self.runs);
        let mut runs: Vec<Run> = Vec::new();
        for entry in incoming {
            let (delay, fade, _, _) = times(entry.group);
            let start = now + f64::from(delay);
            let mut rest = entry;
            let dip = is_dip(palettes, &rest, htp_only(&rest));
            for a in &mut before {
                let same = a.entry.shape == rest.shape
                    && a.entry.attributes == rest.attributes
                    && a.entry.steps == rest.steps // FX-73
                    && is_dip(palettes, &a.entry, a.htp_only) == dip; // FX-108
                if a.leaving || !same || !rest.members.iter().any(|m| a.entry.members.contains(m)) {
                    continue;
                }
                let mut taken = rest.clone();
                taken.drop_members(|m| !a.entry.members.contains(m));
                rest.drop_members(|m| a.entry.members.contains(m));
                let (was, to) = (a.params(palettes, now), pointed(palettes, &taken));
                let differs = (was.size, was.top, was.bpm, was.size_to, was.speed_to)
                    != (to.size, to.top, to.bpm, to.size_to, to.speed_to);
                // FX-87: a map continues too; its angle, zoom, centre and colours fade.
                let map_blend = match (&a.entry.map, &taken.map) {
                    (Some(from), Some(to))
                        if fade > 0.0 && (from != to || a.entry.colours != taken.colours) =>
                    {
                        let same_len = a.entry.colours.len() == taken.colours.len();
                        Some(MapBlend {
                            from: from.clone(),
                            from_colours: if same_len {
                                a.entry.colours.clone()
                            } else {
                                Vec::new()
                            },
                            to: to.clone(),
                            to_colours: taken.colours.clone(),
                        })
                    }
                    _ => None,
                };
                let hold = taken.members.clone();
                runs.push(Run {
                    key: a.key,
                    level: false,
                    htp_only: htp_only(&taken),
                    blend: ((differs || map_blend.is_some()) && fade > 0.0)
                        .then_some((was, start, fade)),
                    map_blend,
                    entry: taken,
                    clock: a.clock,
                    members: a.members.clone(),
                    start: a.start,
                    last: a.last,
                    ramp: a.ramp,
                    leaving: false,
                });
                a.entry.drop_members(|m| hold.contains(m));
            }
            if !rest.members.is_empty() {
                // FX-108: fired again during a fall, a dip keeps its clock.
                let fall = self.falling.iter().map(|f| &f.run).find(|f| {
                    dip && f.entry.shape == rest.shape
                        && f.entry.attributes == rest.attributes
                        && f.entry.steps == rest.steps
                        && rest.members.iter().any(|m| f.entry.members.contains(m))
                });
                // FX-107: a list's dip fades in on its first cue too, and waits out its delay.
                let ramp = if dip && list {
                    fade > 0.0 || delay > 0.0
                } else {
                    !fresh && fade > 0.0
                };
                let key = self.next_key;
                self.next_key += 1;
                runs.push(Run {
                    key,
                    level: false,
                    htp_only: htp_only(&rest),
                    entry: rest,
                    clock: fall.map_or_else(Clock::new, |f| f.clock),
                    members: fall.map_or_else(Vec::new, |f| f.members.clone()),
                    start: fall.map_or(start, |f| f.start),
                    last: fall.map_or(start, |f| f.last),
                    blend: None,
                    ramp: ramp.then_some((start, fade)),
                    leaving: false,
                    map_blend: None,
                });
            }
        }
        for mut a in before {
            if a.entry.members.is_empty() {
                continue;
            }
            if !a.leaving {
                let (_, _, delay, fade) = times(a.entry.group);
                // FX-108: a dip with only a delay waits it out.
                let waits = delay > 0.0 && is_dip(palettes, &a.entry, a.htp_only);
                // An intensity shape may have to stay under the one that follows it: `prune` tells.
                let cut = fade <= 0.0 && !waits;
                if cut && !is_level(palettes, &a) {
                    continue;
                }
                a.leaving = true;
                // A cut is no fade that waits, on what is no intensity shape.
                let delay = if cut && !a.htp_only { 0.0 } else { delay };
                a.ramp = Some((now + f64::from(delay), fade));
            }
            runs.push(a);
        }
        for r in &mut runs {
            r.level = is_level(palettes, r);
        }
        self.runs = runs;
        // FX-26: a shape this cue starts comes over its own fade in, else what was shown goes over its fade out.
        self.show_tops(htp, covered, |top, was| match top {
            Some(r) if r.key >= first_new => r.ramp,
            _ => was.or(top).map(|r| {
                let (_, _, delay, fade) = times(r.entry.group);
                (now + f64::from(delay), fade)
            }),
        });
        self.prune(now);
        self.cue = Some(cue.number);
    }
}

impl Run {
    /// FX-23, 26: the parameters now: the palette's while it exists, size, top and BPM faded.
    fn params(&self, palettes: &BTreeMap<PaletteId, Palette>, now: Timestamp) -> effect::Params {
        let mut p = pointed(palettes, &self.entry);
        if let Some((from, start, fade)) = self.blend {
            let k = fade_progress((now - start) as f32, fade);
            p.size = from.size + (p.size - from.size) * k;
            p.top = from.top + (p.top - from.top) * k;
            p.bpm = from.bpm + (p.bpm - from.bpm) * k;
            p.size_to = from.size_to + (p.size_to - from.size_to) * k;
            p.speed_to = from.speed_to + (p.speed_to - from.speed_to) * k;
        }
        p
    }

    /// Weight of the run's output: 0 to 1 coming in, 1 to 0 leaving.
    fn weight(&self, now: Timestamp) -> f32 {
        let Some((start, fade)) = self.ramp else {
            return 1.0;
        };
        let k = fade_progress((now - start) as f32, fade);
        if self.leaving {
            1.0 - k
        } else {
            k
        }
    }

    fn index(&self, item: Item, attribute: &str) -> Option<usize> {
        self.entry
            .attributes
            .iter()
            .any(|a| a == attribute)
            .then_some(())?;
        self.entry.members.iter().position(|m| *m == item)
    }
}

/// FX-06: the master an entry takes its tempo from.
fn speed_source(source: effect::SpeedSource) -> Option<(MasterKind, u8)> {
    match source {
        effect::SpeedSource::Free => None,
        effect::SpeedSource::Bpm(n) => Some((MasterKind::Bpm, n)),
        effect::SpeedSource::Rate(n) => Some((MasterKind::Rate, n)),
    }
}

/// FX-23: the entry's parameters, or those of the palette entry it points at while that exists.
fn pointed(palettes: &BTreeMap<PaletteId, Palette>, e: &effect::Entry) -> effect::Params {
    (e.palette.and_then(|id| palettes.get(&id)))
        .and_then(|p| {
            (p.effects.iter()).find(|x| x.shape == e.shape && x.attributes == e.attributes)
        })
        .map_or(e.params, |x| x.params)
}

/// FX-77: the θ member `i` of `e` runs on: its position's clock, else the entry's.
fn clock_of(e: &effect::Entry, members: &[Clock], entry: &Clock, i: usize) -> f64 {
    (e.positions.get(i))
        .and_then(|&k| members.get(k as usize))
        .unwrap_or(entry)
        .theta()
}

/// FX-77: one clock per position once `speed_to` asks for it (new ones start on the entry's);
/// allocates only then or when the number of positions changed.
fn size_member_clocks(members: &mut Vec<Clock>, entry: &Clock, speed_to: f32, count: u32) {
    let n = count as usize;
    if (!members.is_empty() || speed_to != 1.0) && members.len() != n {
        members.resize(n, *entry);
    }
}

/// FX-77: every position clock by `dt` at `rate`, the last position at `speed_to` times it.
fn advance_member_clocks(members: &mut [Clock], dt: f64, rate: f64, speed_to: f32) {
    let last = members.len().saturating_sub(1).max(1) as f64;
    for (k, c) in members.iter_mut().enumerate() {
        let f = k as f64 / last;
        c.advance(dt, rate * (1.0 + (f64::from(speed_to) - 1.0) * f));
    }
}

/// FX-09, 10, 19: what runs for a programmer entry besides its parameters.
#[derive(Debug, Default)]
struct EffectLive {
    clock: Clock,
    /// FX-77: a clock per position, empty while every member runs on `clock`.
    members: Vec<Clock>,
    /// The tick that last advanced the clock; `None` before the entry's first tick.
    last: Option<Timestamp>,
    /// FX-10: the current tap series.
    taps: Vec<Timestamp>,
    /// FX-19: a timed Clear fades the entry out; at the end the entry goes.
    fade: Option<Fade>,
}

/// UNDO (ADR-008): everything an edit command changes, as one snapshot. Not in it, so live or
/// never-reused: fades, `activated`, id counters, playback states, GM, DBO, page, held values,
/// the wheels' group and colour model, the connected list, frames.
#[derive(Debug, Clone, PartialEq)]
pub struct EditState {
    settings: Settings,
    profiles: BTreeMap<String, Profile>,
    fixtures: BTreeMap<FixtureId, Fixture>,
    numbers: BTreeMap<u32, FixtureId>,
    playbacks: BTreeMap<PlaybackId, Playback>,
    page_legends: Vec<String>,
    groups: BTreeMap<GroupId, Vec<Item>>,
    group_grids: BTreeMap<GroupId, Grid>,
    /// PRG-90: a group's legend; an empty legend has no entry.
    group_legends: BTreeMap<GroupId, String>,
    palettes: BTreeMap<PaletteId, Palette>,
    zones: Vec<Zone>,
    media: Vec<Media>,
    easy: EasyView,
    nodes: BTreeMap<NodeId, Node>,
    programmer: EditPart,
}

/// PAL-08: what applying a palette puts in the programmer: fixture, attribute, resolved value.
type PalettePlan = Vec<(Item, String, Value)>;

/// The priorities from the lowest up: the places in [`Light`].
const PRIORITIES: [Priority; 5] = [
    Priority::Low,
    Priority::Normal,
    Priority::High,
    Priority::Programmer,
    Priority::VeryHigh,
];

/// ENG-28: the light of one `Htp` attribute: per priority the highest level and the widest cover.
#[derive(Clone, Copy, Default)]
struct Light {
    /// (level, cover) per [`Priority`].
    slots: [(f32, f32); 5],
    /// ENG-30: per [`Priority`] the cover of the falls alone, which is what a fall below notes.
    fell: [f32; 5],
    /// ENG-10, of the virtual cell Dimmer and an attribute whose default is not 0 only (FIX-289): the value a
    /// timed Clear fades out; the higher of it and the light up to Programmer.
    clearing: f32,
}

impl Light {
    fn put(&mut self, priority: Priority, level: f32, cover: f32) {
        if let Some(slot) = self.slots.get_mut(priority as usize) {
            *slot = (slot.0.max(level), slot.1.max(cover));
        }
    }

    fn join(&mut self, other: &Light) {
        for (slot, o) in self.slots.iter_mut().zip(other.slots) {
            *slot = (slot.0.max(o.0), slot.1.max(o.1));
        }
        self.fell = widest(self.fell, other.fell);
        self.clearing = self.clearing.max(other.clearing);
    }

    fn level(&self, priority: Priority) -> f32 {
        self.slots.get(priority as usize).map_or(0.0, |s| s.0)
    }

    fn cover(&self, priority: Priority) -> f32 {
        self.slots.get(priority as usize).map_or(0.0, |s| s.1)
    }

    fn covers(&self) -> [f32; 5] {
        self.slots.map(|s| s.1)
    }

    /// ENG-28: the one rule, from the lowest priority up.
    fn fold(&self) -> f32 {
        let mut light = 0.0;
        for (priority, (level, cover)) in PRIORITIES.into_iter().zip(self.slots) {
            light = (level + (1.0 - cover) * light).min(1.0);
            if priority == Priority::Programmer {
                light = light.max(self.clearing);
            }
        }
        light
    }

    /// FX-106: each priority's level times the dips that reach it; returns the lowest factor that took light
    /// that shows.
    fn dip(
        &mut self,
        dip: impl Fn(Priority) -> Option<(PlaybackId, f32)>,
    ) -> Option<(PlaybackId, f32)> {
        let mut by: Option<(PlaybackId, f32)> = None;
        let mut over = 0.0_f32;
        for (priority, slot) in PRIORITIES.into_iter().zip(&mut self.slots).rev() {
            if let Some(d) = dip(priority) {
                let takes = d.1 < 1.0 && slot.0 > 0.0 && over < 1.0;
                if takes && by.is_none_or(|b| d.1 < b.1) {
                    by = Some(d);
                }
                slot.0 *= d.1;
            }
            over = 1.0 - (1.0 - over) * (1.0 - slot.1);
        }
        by
    }
}

/// ENG-29: the widest covers of each priority of `covers` and `more`.
fn widest(mut covers: [f32; 5], more: [f32; 5]) -> [f32; 5] {
    for (c, m) in covers.iter_mut().zip(more) {
        *c = c.max(m);
    }
    covers
}

/// ENG-28: how far the priorities above `priority` cover it.
fn over(covers: [f32; 5], priority: Priority) -> f32 {
    let above = covers.into_iter().skip(priority as usize + 1);
    1.0 - above.fold(1.0, |open, c| open * (1.0 - c))
}

/// ENG-30: the level a fall is put in its slot with, so that [`Light::fold`] gives it `level * (1 - max(over,
/// under))`.
fn let_go_level(level: f32, under: f32, covers: [f32; 5], priority: Priority) -> f32 {
    if under <= 0.0 {
        return level;
    }
    let over = over(covers, priority);
    if under <= over {
        level
    } else {
        level * (1.0 - under) / (1.0 - over)
    }
}

/// ENG-30: the share of its cover a fall keeps: the measure in which it still counts, under the covers above it now.
fn still_counts(under: f32, covers: [f32; 5], priority: Priority) -> f32 {
    let over = over(covers, priority);
    if over >= 1.0 - 1e-6 {
        1.0
    } else {
        ((1.0 - under) / (1.0 - over)).clamp(0.0, 1.0)
    }
}

/// ENG-29: keep an attribute's covers for the next tick; allocates only when the names are new.
fn keep_covers(covers: &mut Covers, item: Item, name: &str, now: [f32; 5]) {
    match covers.get_mut(&item).and_then(|a| a.get_mut(name)) {
        Some(slot) => *slot = now,
        None if now.iter().any(|c| *c > 0.0) => {
            (covers.entry(item).or_default()).insert(name.to_string(), now);
        }
        None => {}
    }
}

/// ENG-29: the cover of a memory: its fader, and its fade in from the cover it started on.
fn memory_cover(state: &PlaybackState, start: f32) -> f32 {
    let h = state.came_in;
    let cover = if h > 0.0 {
        (start + (1.0 - start) * h) * state.out_master() / h
    } else {
        start * state.out_level()
    };
    cover.clamp(0.0, 1.0)
}

/// ENG-29: the cover of playback `l`'s intensity shape on an attribute: that of the playback.
fn shape_cover(
    src: &EffectSources,
    l: &PlaybackLayer,
    (item, attribute): (Item, &str),
    now: Timestamp,
) -> f32 {
    let (Some(playback), Some(state)) = (src.playbacks.get(&l.id), src.states.get(&l.id)) else {
        return 1.0;
    };
    // FX-46: a shape that does not follow the master covers like its level: all of it. ponytail:
    // a timeline drives at cover 1 until it follows ENG-33 (LGT-03).
    let loose = !matches!(playback.shape_size, ShapeSize::Fader | ShapeSize::HtpFader)
        || state.over.is_some();
    if !is_list(playback) {
        if loose {
            return 1.0;
        }
        let start = of_item(&state.start_covers, item, attribute);
        return memory_cover(state, start.unwrap_or(0.0));
    }
    // In a list only the fader is left out, and only of the shape: the cue's own fades go on.
    let fader = state.out_master();
    let stored = state.run.cover(item, attribute, now).unwrap_or(0.0);
    let by = (fader, if loose { 1.0 } else { fader });
    let of = (item, attribute);
    shapes_cover(l.fx, of, stored, by, now).unwrap_or(fader * stored)
}

/// A candidate value for one attribute from one source, during a merge.
#[derive(Clone, Copy)]
struct Candidate {
    priority: Priority,
    activated: u64,
    value: Value,
    via: Via,
    /// ENG-28: of an `Htp` merge's result, what `value` is folded from.
    light: Light,
}

/// ENG-25: where a candidate came from. `Copy`, so the merge carries it at no cost.
#[derive(Clone, Copy, Default)]
struct Via {
    /// The playback and whether it is a list; `None`: the programmer.
    playback: Option<(PlaybackId, bool)>,
    /// The palette the stored value referred to.
    palette: Option<PaletteId>,
    /// The programmer's winning value was a located one (PRG-25).
    located: bool,
}

/// ENG-25: what the shared attribute code reports to `explain` (the tick passes none).
#[derive(Default)]
struct Trace {
    /// The merge winner, `None` when nobody proposed.
    winner: Option<Candidate>,
    /// The HTP proposals that lost.
    others: Vec<Candidate>,
    /// What the attribute gives while nobody proposes: the held value or default (LTP), 0 (HTP).
    unproposed: Option<Value>,
    modifiers: Vec<Modifier>,
}

/// ENG-25: the value `explain` gives for one attribute and how it got there.
#[derive(Debug, Clone, PartialEq)]
pub struct Explanation {
    pub name: String,
    /// `Some(n)` for the attribute of cell `n` (LIB-07), `None` for the fixture's own.
    pub cell: Option<u16>,
    /// What the tick writes for the attribute (before a virtual dimmer scales it, and before
    /// behaviour, PAT-45).
    pub value: Value,
    pub base: Base,
    /// HTP sources that proposed a value and lost.
    pub others: Vec<Proposal>,
    pub modifiers: Vec<Modifier>,
}

/// ENG-25: the merge winner (ENG-01..10) and its value before any modifier.
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    pub source: Source,
    pub value: Value,
    /// The value is not hard in the list's current cue (CUE-50); false for anything but a list.
    pub tracked: bool,
    /// ENG-26: the cue that holds the value hard (a tracked value's origin); `None` outside a list.
    pub from: Option<CueNumber>,
    /// The palette the value refers to (PAL-07).
    pub palette: Option<PaletteId>,
}

/// ENG-25: who gave a value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Programmer,
    /// A playback; `cue` is the current cue of a list or chase, `None` for a memory.
    Playback {
        id: PlaybackId,
        cue: Option<CueNumber>,
    },
    /// An LTP attribute nobody proposes keeps its last value.
    Held,
    /// An HTP attribute nobody proposes is 0.
    Default,
}

/// ENG-25: an HTP source that proposed a value and lost.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub source: Source,
    pub value: Value,
}

/// ENG-25: what changed the value after the merge, in the order the tick applies it.
#[derive(Debug, Clone, PartialEq)]
pub enum Modifier {
    /// FX-110: the deepest dip that took light away; `factor` is its *d*.
    Dip {
        playback: PlaybackId,
        factor: f32,
    },
    Effect,
    /// A group master holding the fixture (GRM-06..10), also at full; `level` is what it applies.
    Master {
        playback: PlaybackId,
        mode: GroupMode,
        level: f32,
        enabled: bool,
    },
    /// The Grand Master, below full only.
    GrandMaster(f32),
    Dbo,
    /// The programmer's value is a located one (PRG-25).
    Locate,
    Highlight,
    /// ENG-21: the colour mix wrote this emitter or RGB attribute.
    AutoMix,
    /// PAT-48: the output holds this value instead of the merge's; behaviour still applies.
    Frozen(Value),
    /// PAT-50: a lamp macro's raw slot value holds the attribute until `until`.
    Macro {
        kind: Macro,
        until: Timestamp,
    },
}

/// PAT-50: one lamp macro running on a fixture.
#[derive(Debug, Clone)]
struct RunningMacro {
    attribute: String,
    dmx: u8,
    kind: Macro,
    until: Timestamp,
}

/// PRG-108: the live cues and the palettes on stage, as they were.
type OnStage = (Vec<(PlaybackId, CueNumber, Cue)>, Vec<(PaletteId, Palette)>);

/// A programmer or located value that was taken out (Off, Clear), for PRG-43 and ENG-10.
struct Gone {
    item: Item,
    name: String,
    kind: AttributeKind,
    default: Value,
    value: Value,
}

/// SHW-19/20: what a new show takes over from the open one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Nothing,
    Patch,
    Looks,
}

impl Engine {
    pub fn new(settings: Settings) -> Self {
        Engine {
            settings,
            profiles: BTreeMap::from([(ZONE_PROFILE.to_string(), zone_profile())]),
            fixtures: BTreeMap::new(),
            numbers: BTreeMap::new(),
            next_id: 1,
            playbacks: BTreeMap::new(),
            states: BTreeMap::new(),
            playback_next_id: 1,
            page_legends: vec![String::new(); usize::from(PAGES)],
            grand_master: 1.0,
            dbo: false,
            swop_owner: None,
            page: 1,
            activation_seq: 0,
            tick_seq: 0,
            let_go_pending: false,
            mid_lit: Vec::new(),
            shuffle_seq: 1,
            frames: BTreeMap::new(),
            warnings: Vec::new(),
            macros: BTreeMap::new(),
            notices: Vec::new(),
            last_tick: None,
            programmer: Programmer::default(),
            groups: BTreeMap::new(),
            group_grids: BTreeMap::new(),
            group_legends: BTreeMap::new(),
            palettes: BTreeMap::new(),
            palette_next_id: 1,
            images: Vec::new(),
            zone_images: Vec::new(),
            still_copies: BTreeMap::new(),
            still_epoch: 0,
            media_next_id: 0,
            easy: EasyView::default(),
            edits: 0,
            zones: Vec::new(),
            zone_next_id: 1,
            media: Vec::new(),
            media_missing: BTreeSet::new(),
            ndi_silent: BTreeSet::new(),
            ndi_found: (false, Vec::new()),
            zone_live: ZoneLive::default(),
            zone_vals: Vec::new(),
            cell_lights: Vec::new(),
            gels: GelTable::lee(),
            // OUT-25: line 1 goes out on Art-Net, sACN and the first serial interface.
            nodes: [
                NodeKind::default_artnet(1),
                NodeKind::default_sacn(1),
                NodeKind::Serial {
                    port: "auto".into(),
                },
            ]
            .into_iter()
            .zip(1..)
            .map(|(kind, id)| {
                let node = Node {
                    id,
                    line: 1,
                    enabled: true,
                    name: String::new(),
                    kind,
                };
                (id, node)
            })
            .collect(),
            node_next_id: 4,
            active_group: AttributeGroup::I,
            colour_model: ColourModel::default(),
            held: BTreeMap::new(),
            covers: Covers::new(),
            connected: None,
            highlight: false,
            blind: None,
            editing: None,
            fan: None,
            fan_curve: FanCurve::default(),
            effect_next_id: 1,
            effect_live: BTreeMap::new(),
            effect_wheels: false,
            cue_fx: BTreeMap::new(),
            gone: Some(BTreeMap::new()),
            unfold: None,
            unfold_cues: BTreeMap::new(),
            timeline: None,
            timeline_reading: None,
            timeline_start: BTreeMap::new(),
            timeline_muted: BTreeMap::new(),
            timeline_steps: Vec::new(),
        }
    }

    // ---- setup -----------------------------------------------------------

    /// PAT-09: does the show already hold a profile under this key?
    pub fn has_profile(&self, key: &str) -> bool {
        self.profiles.contains_key(key)
    }

    /// PAT-09: the profile the show holds under this key (its modes feed Change Mode).
    pub fn profile(&self, key: &str) -> Option<&Profile> {
        self.profiles.get(key)
    }

    /// LIB-02: an invalid profile is refused and never reaches the patch.
    pub fn add_profile(
        &mut self,
        key: impl Into<String>,
        profile: Profile,
    ) -> Result<(), CoreError> {
        let key = key.into();
        if key == ZONE_PROFILE {
            return Err(CoreError::InvalidOption(format!(
                "profile {key} (reserved for zones)"
            )));
        }
        profile.validate()?;
        let mut profile = profile;
        profile.gdtf_file = None;
        profile.mark_passes();
        self.profiles.insert(key, profile);
        Ok(())
    }

    /// LIB-25: replace the show's copy of a profile, all or nothing. A mode a fixture uses keeps
    /// its name and footprint, and an attribute the programmer, a cue or a palette stores for a
    /// fixture of this type stays. Returns how many patched fixtures use the profile.
    pub fn save_profile(&mut self, key: &str, profile: Profile) -> Result<usize, CoreError> {
        profile.validate_for_save()?;
        self.install_profile(key, profile)
    }

    /// PAT-42: replace the show's copy of a profile with the library's, under the same fit
    /// checks as `save_profile` but with `validate` only (a QLC+ file may overlap slots).
    /// An identical copy changes nothing and says so.
    pub fn update_profile(&mut self, key: &str, profile: Profile) -> Result<usize, CoreError> {
        let Some(current) = self.profiles.get(key) else {
            return Err(CoreError::UnknownProfile(key.to_string()));
        };
        profile.validate()?;
        if *current == profile {
            self.notices
                .push(format!("{} is already up to date", profile.model));
            return Ok(self.fixtures.values().filter(|f| f.profile == key).count());
        }
        self.install_profile(key, profile)
    }

    /// The fit checks of `install_profile`, without installing: the fixtures of `key` with the
    /// mode of `profile` each would run, or why the copy does not fit.
    fn check_fit<'a>(
        &'a self,
        key: &str,
        profile: &'a Profile,
    ) -> Result<BTreeMap<FixtureId, &'a Mode>, CoreError> {
        let users: Vec<&Fixture> = self
            .fixtures
            .values()
            .filter(|f| f.profile == key)
            .collect();
        let mut modes: BTreeMap<FixtureId, &Mode> = BTreeMap::new();
        let mut olds: BTreeMap<FixtureId, &Mode> = BTreeMap::new();
        for f in &users {
            let old = lookup_mode(&self.profiles, key, f.mode.as_deref())?;
            let same = profile
                .mode(Some(&old.name))
                .filter(|m| m.footprint == old.footprint)
                .filter(|m| {
                    profile
                        .mode(f.mode.as_deref())
                        .is_some_and(|n| n.name == m.name)
                });
            let Some(new) = same else {
                return Err(CoreError::ProfileInUse(format!(
                    "mode '{}' is used by fixture {} and must keep {} channels",
                    old.name, f.number, old.footprint
                )));
            };
            modes.insert(f.id, new);
            olds.insert(f.id, old);
        }
        // PRG-53: a cell the new mode lacks is kept, so only a cell that stays can lose a name.
        // PAT-54: a name that sat on a channel the new mode makes a ranged Dimmer's (LIB-49, 50)
        // is gone too, unless it was a Dimmer there already: its old byte means something else.
        let lists = |m: &'a Mode, cell: Option<u16>| -> Vec<&'a AttributeDef> {
            match cell {
                Some(c) => (m.cell(c).into_iter().flat_map(|c| &c.attributes)).collect(),
                None => (m.attributes.iter())
                    .chain(m.cells.iter().flat_map(|c| &c.attributes))
                    .collect(),
            }
        };
        let split = |item: &Item, name: &String| {
            let (Some(new), Some(old)) = (modes.get(&item.fixture), olds.get(&item.fixture)) else {
                return false;
            };
            let (old, new) = (lists(old, item.cell), lists(new, item.cell));
            (old.iter().filter(|a| a.name == *name)).any(|a| {
                let at = |o: &&&AttributeDef| o.channel == a.channel;
                new.iter()
                    .filter(|n| n.range.is_some())
                    .any(|n| n.channel == a.channel)
                    && !old.iter().filter(at).any(|o| o.range.is_some())
                    && !(a.name == DIMMER && a.kind == AttributeKind::Htp)
            })
        };
        let gone = |item: &Item, name: &String| {
            split(item, name)
                || (modes.get(&item.fixture)).is_some_and(|m| {
                    item.cell.is_none_or(|c| m.cell(c).is_some())
                        && m.item_logical(item.cell, name).is_none()
                })
        };
        let used = |name: &str, by: String| {
            Err(CoreError::ProfileInUse(format!("{name} is used by {by}")))
        };
        let programmer = (self.programmer.values().iter())
            .flat_map(|(id, v)| v.keys().map(move |n| (id, n)))
            .chain(
                (self.programmer.located().iter())
                    .flat_map(|(id, v)| v.keys().map(move |n| (id, n))),
            );
        for (id, name) in programmer {
            if gone(id, name) {
                return used(name, "the programmer".into());
            }
        }
        for playback in self.playbacks.values() {
            for cue in &playback.cues {
                for (id, values) in cue.stored_items() {
                    if let Some(name) = values.keys().find(|n| gone(id, n)) {
                        return used(name, format!("cue {} of list {}", cue.number, playback.id));
                    }
                }
            }
        }
        for palette in self.palettes.values() {
            let by_fixture = palette
                .fixtures
                .iter()
                .find_map(|(id, v)| v.keys().find(|n| gone(id, n)));
            let shared = palette.shared.get(key).and_then(|v| {
                (v.keys()).find(|n| modes.keys().any(|&id| gone(&Item::fixture(id), n)))
            });
            let shared_cells = (palette.shared_cells.get(key).into_iter().flatten())
                .flat_map(|(&c, v)| v.keys().map(move |n| (c, n)))
                .find(|&(c, n)| modes.keys().any(|&id| gone(&Item::cell(id, c), n)))
                .map(|(_, n)| n);
            if let Some(name) = by_fixture.or(shared).or(shared_cells) {
                return used(name, format!("palette {}", palette.number));
            }
        }
        Ok(modes)
    }

    /// The fit checks and the install shared by `save_profile` and `update_profile`.
    fn install_profile(&mut self, key: &str, profile: Profile) -> Result<usize, CoreError> {
        let ids: Vec<FixtureId> = self.check_fit(key, &profile)?.keys().copied().collect();
        let mut profile = profile;
        profile.gdtf_file = None;
        profile.mark_passes();
        let old = self.profiles.insert(key.to_string(), profile);
        let old: BTreeMap<String, Profile> =
            old.map(|p| (key.to_string(), p)).into_iter().collect();
        for id in &ids {
            let old_mode = self.fixtures.get(id).and_then(|f| resolve_mode(&old, f));
            self.refresh_held(*id, old_mode);
        }
        self.keep_looks(&ids, &old); // PAT-54
        Ok(ids.len())
    }

    /// PAT-54: the profile keys and modes in use that blackout cannot darken, with their lamps.
    pub fn undimmed(&self) -> BTreeMap<(String, String), BTreeSet<FixtureId>> {
        let mut out: BTreeMap<(String, String), BTreeSet<FixtureId>> = BTreeMap::new();
        for f in self.fixtures.values().filter(|f| !f.is_zone()) {
            if let Some(mode) = resolve_mode(&self.profiles, f).filter(|m| m.undimmed()) {
                out.entry((f.profile.clone(), mode.name.clone()))
                    .or_default()
                    .insert(f.id);
            }
        }
        out
    }

    /// PAT-54: the sentence for one profile and mode, with what Update profile would do about it
    /// when `library` holds the library's copy. `None` when no lamp is left undimmed.
    pub fn undimmed_notice(
        &self,
        key: &str,
        mode: &str,
        library: Option<&Profile>,
    ) -> Option<String> {
        let profile = self.profiles.get(key)?;
        if !profile.mode(Some(mode)).is_some_and(Mode::undimmed) {
            return None;
        }
        let mut numbers: Vec<u32> = (self.fixtures.values())
            .filter(|f| !f.is_zone() && f.profile == key)
            .filter(|f| resolve_mode(&self.profiles, f).is_some_and(|m| m.name == mode))
            .map(|f| f.number)
            .collect();
        numbers.sort_unstable();
        let mut ranges: Vec<String> = Vec::new();
        let mut at = 0;
        while let Some(&first) = numbers.get(at) {
            let mut last = first;
            at += 1;
            while numbers
                .get(at)
                .is_some_and(|&n| n == last.saturating_add(1))
            {
                last = last.saturating_add(1);
                at += 1;
            }
            ranges.push(if last == first {
                first.to_string()
            } else {
                format!("{first}–{last}")
            });
        }
        if ranges.is_empty() {
            return None;
        }
        let mut text = format!(
            "{}, {mode} ({}): blackout and the masters do not darken it: its profile has no dimmer.",
            profile.model,
            ranges.join(", ")
        );
        if let Some(new) = library.filter(|l| l.mode(Some(mode)).is_some_and(|m| !m.undimmed())) {
            match new
                .validate()
                .and_then(|()| self.check_fit(key, new).map(drop))
            {
                Ok(()) => text.push_str(" Update from library mends it."),
                Err(e) => text.push_str(&format!(" Update from library would mend it, but {e}.")),
            }
        }
        Some(text)
    }

    /// LIB-25: after a profile copy changed, a fixture's held values follow it: names the mode
    /// lost go, new LTP attributes start at their default, and a value still at the old default
    /// takes the new one (a value a source proposed stays).
    fn refresh_held(&mut self, id: FixtureId, old: Option<&Mode>) {
        let (Some(fixture), Some(held)) =
            (self.fixtures.get(&id), self.held.get(&Item::fixture(id)))
        else {
            return;
        };
        let Some(new) = resolve_mode(&self.profiles, fixture) else {
            return;
        };
        let item = Item::fixture(id);
        let now = self.last_tick.unwrap_or(0.0);
        // A look under its trigger point and a cue in its delay have proposed nothing yet.
        let proposed = |l: &LogicalAttribute| {
            (self.states.iter()).any(|(p, s)| {
                (self.playbacks.get(p))
                    .and_then(|p| taken(p, s, item, l.name, l.group, now))
                    .is_some_and(|(k, ..)| k > 0.0)
            })
        };
        let next: BTreeMap<String, Value> = new
            .logical_attributes()
            .filter(|l| l.kind == AttributeKind::Ltp)
            .map(|l| {
                let old_default = old.and_then(|m| m.logical(l.name)).map(|o| o.default);
                let value = (held.get(l.name).copied())
                    .filter(|v| l.default.same_kind(v) && (Some(*v) != old_default || proposed(&l)))
                    .unwrap_or(l.default);
                (l.name.to_string(), value)
            })
            .collect();
        self.held.insert(Item::fixture(id), next);
    }

    /// Patch a fixture under its own id (scenario files, test rigs, the show file later).
    /// Rejected (not panicking) when the id or number is taken, the profile or mode is
    /// unknown, or the footprint runs past slot 512 or onto another fixture (PAT-02).
    /// `number == 0` means "same as the id". LTP attributes start at their default (LIB-03).
    pub fn patch(&mut self, mut fixture: Fixture) -> Result<(), CoreError> {
        if fixture.number == 0 {
            fixture.number = fixture.id;
        }
        if self.fixtures.contains_key(&fixture.id) {
            return Err(CoreError::DuplicateFixture(fixture.id));
        }
        let footprint =
            lookup_mode(&self.profiles, &fixture.profile, fixture.mode.as_deref())?.footprint;
        // PAT-34: a parked fixture holds no channels, so it has no clash to check.
        if !fixture.parked {
            self.check_place(
                fixture.number,
                fixture.universe,
                u32::from(fixture.address),
                footprint,
                &[],
            )?;
        } else if fixture.address == 0 || u32::from(fixture.address) > UNIVERSE_SIZE as u32 {
            return Err(CoreError::AddressOutOfRange {
                fixture: fixture.number,
                universe: fixture.universe,
                address: fixture.address,
            });
        }
        if self.numbers.contains_key(&fixture.number) {
            return Err(CoreError::NumberInUse(fixture.number));
        }
        self.install(fixture)
    }

    /// PAT-01..03, 07: patch `count` fixtures back to back. The whole placement is computed and
    /// checked first; a refused add changes nothing. Returns the new ids in patch order.
    pub fn patch_add(&mut self, add: &PatchAdd) -> Result<Vec<FixtureId>, CoreError> {
        self.add_fixtures(add, false)
    }

    /// PAT-32: as [`Engine::patch_add`], but the fixtures the new ones overlap are parked in the
    /// same command and a notice names them; a used number still refuses with nothing parked.
    pub fn patch_add_parking(&mut self, add: &PatchAdd) -> Result<Vec<FixtureId>, CoreError> {
        self.add_fixtures(add, true)
    }

    fn add_fixtures(&mut self, add: &PatchAdd, park: bool) -> Result<Vec<FixtureId>, CoreError> {
        if add.count == 0 {
            return Err(CoreError::InvalidCount(0));
        }
        // ponytail: a zero-channel mode is treated as one channel wide when placing.
        let footprint = lookup_mode(&self.profiles, &add.profile, add.mode.as_deref())?
            .footprint
            .max(1);
        if add.number == Some(0) {
            return Err(CoreError::InvalidNumber);
        }
        let first_number = match (add.number, self.numbers.keys().next_back()) {
            (Some(n), _) => n,
            (None, None) => 1,
            (None, Some(max)) => max.checked_add(1).ok_or(CoreError::NoFreeNumbers)?,
        };
        let first_id = self.next_id;
        first_id
            .checked_add(add.count)
            .ok_or(CoreError::NoFreeNumbers)?;
        let first_address = match add.address {
            Some(a) => u32::from(a),
            None => self
                .first_free_run(add.universe, u64::from(add.count) * u64::from(footprint))
                .ok_or(CoreError::NoFreeAddresses {
                    universe: add.universe,
                })?,
        };
        // Refused at the first fixture that does not fit, so this stays within a universe.
        let mut placed = Vec::new();
        let mut address = first_address;
        for i in 0..add.count {
            let number = first_number
                .checked_add(i)
                .ok_or(CoreError::NoFreeNumbers)?;
            if park {
                self.check_range(number, add.universe, address, footprint)?;
            } else {
                self.check_place(number, add.universe, address, footprint, &[])?;
            }
            if self.numbers.contains_key(&number) {
                return Err(CoreError::NumberInUse(number));
            }
            placed.push((first_id + i, number, address));
            address += u32::from(footprint);
        }
        let clashing = if park {
            self.overlapped(add.universe, first_address, address, &[])
        } else {
            Vec::new()
        };
        self.park_ids(&clashing);
        let first_on_universe = self.universe_is_empty(add.universe);
        let mut ids = Vec::new();
        for (id, number, address) in placed {
            self.install(Fixture {
                parked: false,
                behaviour: Default::default(),
                swap_pan_tilt: false,
                frozen_cells: Default::default(),
                place: None,
                uuid: None,
                id,
                number,
                name: String::new(),
                profile: add.profile.clone(),
                mode: add.mode.clone(),
                universe: add.universe,
                address: u16::try_from(address).unwrap_or(u16::MAX),
                handle: None,
            })?;
            ids.push(id);
        }
        self.add_default_nodes(add.universe, first_on_universe);
        if let (Some(first), false) = (ids.first(), clashing.is_empty()) {
            let parked = self.numbers_of(&clashing);
            let place = self.fixtures.get(first).map_or(0, |f| f.address);
            let what = match ids.len() {
                1 => format!("Added {}", self.fixtures.get(first).map_or(0, |f| f.number)),
                many => format!("Added {many} fixtures"),
            };
            self.notices.push(format!(
                "{what} at {}.{place}, parked {parked}",
                add.universe
            ));
        }
        Ok(ids)
    }

    fn universe_is_empty(&self, universe: UniverseId) -> bool {
        self.fixtures.values().all(|f| f.universe != universe)
    }

    /// OUT-26: the first fixture on a universe that has no node yet adds that line's default
    /// Art-Net and sACN nodes (each only if its destination is free), with one warning.
    fn add_default_nodes(&mut self, line: UniverseId, was_empty: bool) {
        if !was_empty || self.nodes.values().any(|n| n.line == line) {
            return;
        }
        let mut names = Vec::new();
        let port_address = line.saturating_sub(1);
        for (kind, label) in [
            (
                NodeKind::default_artnet(line),
                format!("Art-Net {}", output::artnet_address(port_address)),
            ),
            (NodeKind::default_sacn(line), format!("sACN {line}")),
        ] {
            if self.output_add(line, true, kind).is_ok() {
                names.push(label);
            }
        }
        if !names.is_empty() {
            let at = self.last_tick.unwrap_or(0.0);
            self.warnings.push(Warning {
                at,
                message: format!("Universe {line} now goes out on {}", names.join(" and ")),
            });
        }
    }

    /// OUT-28: add a node; refused with a reason, nothing changes.
    pub fn output_add(
        &mut self,
        line: UniverseId,
        enabled: bool,
        kind: NodeKind,
    ) -> Result<NodeId, CoreError> {
        self.output_add_named(line, enabled, String::new(), kind)
    }

    /// OUT-42: `output_add` with a name.
    pub fn output_add_named(
        &mut self,
        line: UniverseId,
        enabled: bool,
        name: String,
        kind: NodeKind,
    ) -> Result<NodeId, CoreError> {
        let id = self.node_next_id;
        let node = Node {
            id,
            line,
            enabled,
            name,
            kind,
        };
        output::check(&node, self.nodes.values())?;
        self.node_next_id = id.saturating_add(1);
        self.nodes.insert(id, node);
        Ok(id)
    }

    /// OUT-28: replace a node by id; its kind cannot change.
    pub fn output_edit(&mut self, node: Node) -> Result<(), CoreError> {
        let old = self
            .nodes
            .get(&node.id)
            .ok_or(CoreError::UnknownNode(node.id))?;
        if std::mem::discriminant(&old.kind) != std::mem::discriminant(&node.kind) {
            return Err(CoreError::NodeKindChanged(node.id));
        }
        output::check(&node, self.nodes.values())?;
        self.nodes.insert(node.id, node);
        Ok(())
    }

    /// OUT-28: remove nodes; all ids are checked first.
    pub fn output_remove(&mut self, ids: &[NodeId]) -> Result<(), CoreError> {
        if let Some(&unknown) = ids.iter().find(|id| !self.nodes.contains_key(id)) {
            return Err(CoreError::UnknownNode(unknown));
        }
        for id in ids {
            self.nodes.remove(id);
        }
        Ok(())
    }

    /// OUT-13: the nodes sorted by id.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// PAT-04: give a fixture a new place. Its own old channels do not count as a clash; they
    /// drop to 0 and the new ones are written at the next tick. References follow the id.
    pub fn patch_move(
        &mut self,
        id: FixtureId,
        universe: UniverseId,
        address: u16,
    ) -> Result<(), CoreError> {
        let fixture = self
            .fixtures
            .get(&id)
            .ok_or(CoreError::UnknownFixture(id))?;
        let footprint = self.footprint_of(fixture)?;
        self.check_place(
            fixture.number,
            universe,
            u32::from(address),
            footprint,
            &[id],
        )?;
        let (old_universe, old_address, was_parked) =
            (fixture.universe, fixture.address, fixture.parked);
        if !was_parked {
            self.clear_channels(old_universe, old_address, footprint);
        }
        self.frames.entry(universe).or_default();
        let was_empty = self.universe_is_empty(universe);
        if let Some(f) = self.fixtures.get_mut(&id) {
            f.universe = universe;
            f.address = address;
            f.parked = false; // PAT-31
        }
        if was_parked {
            self.parking_changed();
        }
        self.add_default_nodes(universe, was_empty);
        Ok(())
    }

    /// PAT-29: take fixtures off the output map; the place is remembered. A range command
    /// (PAT-19); one already parked stays as it is. They leave the selection, the programmer, the
    /// located set and the programmer's effects as in PAT-05; groups, palettes and cues are
    /// untouched and their channels drop to 0.
    pub fn patch_park(&mut self, ids: &[FixtureId]) -> Result<(), CoreError> {
        self.range_ids(ids)?;
        self.park_ids(ids);
        Ok(())
    }

    fn park_ids(&mut self, ids: &[FixtureId]) {
        for &id in ids {
            let Some(f) = self.fixtures.get(&id).filter(|f| !f.parked) else {
                continue;
            };
            let (universe, address) = (f.universe, f.address);
            let footprint = self.footprint_of(f).unwrap_or(0);
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.parked = true;
            }
            self.clear_channels(universe, address, footprint);
            self.programmer.remove_fixture(id);
        }
        self.parking_changed();
        self.follow_active_group();
    }

    /// PAT-30: after a fixture was parked or unparked, effect positions are worked out over the
    /// members that hang, in every cue and palette, and the running cues follow.
    fn parking_changed(&mut self) {
        let parked: BTreeSet<FixtureId> = (self.fixtures.values())
            .filter(|f| f.parked)
            .map(|f| f.id)
            .collect();
        let is_parked = |m: &Item| parked.contains(&m.fixture);
        let cue_effects = (self.playbacks.values_mut())
            .flat_map(|pb| &mut pb.cues)
            .flat_map(|c| &mut c.effects);
        let palette_effects = (self.palettes.values_mut()).flat_map(|p| &mut p.effects);
        for e in cue_effects.chain(palette_effects) {
            e.refresh_over(is_parked);
        }
        self.follow_cue_effects();
    }

    /// PAT-31: put parked fixtures back at their remembered place. Each is checked against the
    /// fixtures that hang (and against the others being unparked); the first clash refuses the
    /// whole command. One already unparked stays as it is.
    pub fn patch_unpark(&mut self, ids: &[FixtureId]) -> Result<(), CoreError> {
        let wake: Vec<&Fixture> = (self.range_ids(ids)?.iter())
            .filter_map(|id| self.fixtures.get(id))
            .filter(|f| f.parked)
            .collect();
        for (i, f) in wake.iter().enumerate() {
            let footprint = self.footprint_of(f)?;
            let clash = match self.check_place(
                f.number,
                f.universe,
                u32::from(f.address),
                footprint,
                &[],
            ) {
                Err(CoreError::PatchOverlap {
                    number,
                    other,
                    universe,
                    address,
                }) => Some((number, other, universe, address)),
                Err(e) => return Err(e),
                Ok(()) => wake.iter().take(i).find_map(|o| {
                    let (a, b) = (u32::from(f.address), u32::from(o.address));
                    let (wa, wb) = (footprint, self.footprint_of(o).ok()?);
                    (o.universe == f.universe && a < b + u32::from(wb) && b < a + u32::from(wa))
                        .then_some((f.number, o.number, f.universe, f.address.max(o.address)))
                }),
            };
            if let Some((number, other, universe, address)) = clash {
                return Err(CoreError::UnparkOverlap {
                    number,
                    other,
                    universe,
                    address,
                });
            }
        }
        let wake: Vec<FixtureId> = wake.iter().map(|f| f.id).collect();
        for id in wake {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.parked = false;
            }
        }
        self.parking_changed();
        Ok(())
    }

    /// PAT-32: as [`Engine::patch_move_range`], but a fixture outside the range whose channels
    /// the new places overlap is parked in the same command and a notice says so. A move past
    /// slot 512 is still refused, with nothing parked.
    pub fn patch_move_parking(
        &mut self,
        ids: &[FixtureId],
        universe: UniverseId,
        address: u16,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let mut end = u32::from(address);
        for f in sorted.iter().filter_map(|id| self.fixtures.get(id)) {
            let footprint = self.footprint_of(f)?;
            self.check_range(f.number, universe, end, footprint)?;
            end += u32::from(footprint.max(1));
        }
        let clashing = self.overlapped(universe, u32::from(address), end, &sorted);
        self.park_ids(&clashing);
        self.patch_move_range(&sorted, universe, address)?;
        if !clashing.is_empty() {
            let what = match sorted[..] {
                [id] => format!("Moved {}", self.fixtures.get(&id).map_or(0, |f| f.number)),
                _ => format!("Moved {} fixtures", sorted.len()),
            };
            let parked = self.numbers_of(&clashing);
            self.notices
                .push(format!("{what} to {universe}.{address}, parked {parked}"));
        }
        Ok(())
    }

    /// The non-parked fixtures outside `own` with a channel in `first..end` on `universe`.
    fn overlapped(
        &self,
        universe: UniverseId,
        first: u32,
        end: u32,
        own: &[FixtureId],
    ) -> Vec<FixtureId> {
        (self.fixtures.values())
            .filter(|f| f.universe == universe && !f.parked && !own.contains(&f.id))
            .filter(|f| {
                let at = u32::from(f.address);
                let width = self.footprint_of(f).map_or(0, u32::from);
                at < end && first < at + width
            })
            .map(|f| f.id)
            .collect()
    }

    /// The user numbers of `ids` in number order, for a notice.
    fn numbers_of(&self, ids: &[FixtureId]) -> String {
        let mut numbers: Vec<u32> = (ids.iter())
            .filter_map(|id| self.fixtures.get(id))
            .map(|f| f.number)
            .collect();
        numbers.sort_unstable();
        let words: Vec<String> = numbers.iter().map(u32::to_string).collect();
        words.join(", ")
    }

    /// PAT-05: remove fixtures from the patch, the selection, the programmer, every group and
    /// every palette (PAL-19) and every cue of every playback (PBK-14). PAT-26: the fixture and
    /// its cells also leave the effects of every cue and palette (positions worked out again, an
    /// entry this emptied goes) and the runs of the cues playing. All ids are checked first.
    pub fn patch_remove(&mut self, ids: &[FixtureId]) -> Result<(), CoreError> {
        self.range_ids(ids)?;
        for &id in ids {
            let footprint = self
                .fixtures
                .get(&id)
                .and_then(|f| self.footprint_of(f).ok())
                .unwrap_or(0);
            let Some(fixture) = self.fixtures.remove(&id) else {
                continue;
            };
            if !fixture.parked {
                self.clear_channels(fixture.universe, fixture.address, footprint);
            }
            if !fixture.is_zone() {
                self.numbers.remove(&fixture.number);
            }
            self.held.retain(|i, _| i.fixture != id);
            self.programmer.remove_fixture(id);
            for members in self.groups.values_mut() {
                members.retain(|i| i.fixture != id);
            }
            for palette in self.palettes.values_mut() {
                palette.fixtures.retain(|i, _| i.fixture != id); // PAL-19
                effect::Entry::retire(&mut palette.effects, |m| m.fixture == id);
                // PAT-26
            }
            for cue in self.playbacks.values_mut().flat_map(|pb| &mut pb.cues) {
                cue.values.retain(|i, _| i.fixture != id); // PBK-14
                cue.dormant.retain(|i, _| i.fixture != id); // CUE-61
                cue.order.retain(|i, _| i.fixture != id);
                effect::Entry::retire(&mut cue.effects, |m| m.fixture == id); // PAT-26
            }
        }
        self.parking_changed(); // PAT-30: positions over the members that hang; runs follow
        self.follow_active_group();
        Ok(())
    }

    /// PAT-06: change the user number; everything else refers to the id.
    pub fn patch_renumber(&mut self, id: FixtureId, number: u32) -> Result<(), CoreError> {
        if number == 0 {
            return Err(CoreError::InvalidNumber);
        }
        let old = self
            .fixtures
            .get(&id)
            .ok_or(CoreError::UnknownFixture(id))?
            .number;
        if self.numbers.get(&number).is_some_and(|&other| other != id) {
            return Err(CoreError::NumberInUse(number));
        }
        self.numbers.remove(&old);
        self.numbers.insert(number, id);
        if let Some(f) = self.fixtures.get_mut(&id) {
            f.number = number;
        }
        Ok(())
    }

    /// PAT-09: the legend only; id, number and place stay.
    pub fn patch_name(&mut self, id: FixtureId, name: &str) -> Result<(), CoreError> {
        let f = self
            .fixtures
            .get_mut(&id)
            .ok_or(CoreError::UnknownFixture(id))?;
        f.name = name.to_string();
        Ok(())
    }

    /// PAT-13: give a fixture another mode of its profile. Attributes are matched by name;
    /// programmer and playback values the new mode cannot take are dropped with a warning,
    /// held values of attributes that remain are kept. The fixture leaves effect entries the new
    /// mode has no attribute of (PAT-27); palettes keep theirs and warn (PAT-28). A bigger
    /// footprint is checked like a move.
    pub fn patch_change_mode(&mut self, id: FixtureId, mode: &str) -> Result<(), CoreError> {
        let fixture = self
            .fixtures
            .get(&id)
            .ok_or(CoreError::UnknownFixture(id))?;
        let new = lookup_mode(&self.profiles, &fixture.profile, Some(mode))?;
        self.check_place(
            fixture.number,
            fixture.universe,
            u32::from(fixture.address),
            new.footprint,
            &[id],
        )?;
        let at = self.last_tick.unwrap_or(0.0);
        let palette_lines = self.palette_mode_warnings(&[id], None, mode);
        self.warnings.extend(
            palette_lines
                .into_iter()
                .map(|message| Warning { at, message }),
        );
        let dropped = self.apply_mode(id, None, mode)?;
        self.warnings.extend(
            dropped
                .into_iter()
                .map(|(message, _)| Warning { at, message }),
        );
        Ok(())
    }

    /// The value- and effect-dropping half of a mode change (PAT-13, 27); returns
    /// `(warning, attribute)` per dropped value or effect attribute. `exchange` is the new
    /// profile key of a Fixture Exchange (PAT-37): values then follow PAT-38's carry rule and the
    /// fixture takes the profile too.
    fn apply_mode(
        &mut self,
        id: FixtureId,
        exchange: Option<&str>,
        mode: &str,
    ) -> Result<Vec<(String, String)>, CoreError> {
        let fixture = self
            .fixtures
            .get(&id)
            .ok_or(CoreError::UnknownFixture(id))?;
        let old = lookup_mode(&self.profiles, &fixture.profile, fixture.mode.as_deref())?;
        let old_footprint = old.footprint;
        let key = exchange.map_or_else(|| fixture.profile.clone(), str::to_string);
        let new = lookup_mode(&self.profiles, &key, Some(mode))?;
        let (number, universe, address) = (fixture.number, fixture.universe, fixture.address);
        let parked = fixture.parked;
        // PAT-47: behaviour stays for the level attributes the new mode has; swap needs both.
        let mut behaviour = fixture.behaviour.clone();
        behaviour.retain(|n, _| new.logical(n).is_some());
        // PAT-48: a frozen cell value stays for the cells and attributes the new mode has.
        let mut frozen_cells = fixture.frozen_cells.clone();
        frozen_cells.retain(|c, m| {
            new.cell(*c).is_some() && {
                m.retain(|n, _| new.logical(n).is_some());
                !m.is_empty()
            }
        });
        let swapped = fixture.swap_pan_tilt
            && new.logical(palette::PAN).is_some()
            && new.logical(palette::TILT).is_some();
        // What the new mode makes of a stored value: PAT-38's rule on an exchange; otherwise it
        // stays only when the new mode has that attribute with the same kind of value (PAT-13).
        let change = |name: &str, value: &Stored| -> Option<Stored> {
            if exchange.is_some() {
                carry_stored(name, value, old, new)
            } else {
                new.logical(name)
                    .is_some_and(|l| l.default.same_kind(&value.value()))
                    .then_some(*value)
            }
        };
        let mut warnings: Vec<(String, String)> = Vec::new();
        let mut dropped_programmer = Vec::new();
        let mut carried_programmer = Vec::new();
        // PRG-53: a cell item's values stay in every mode; only the fixture's own are checked.
        for (name, value) in (self.programmer.values_of(Item::fixture(id)))
            .into_iter()
            .flatten()
        {
            if let Some(carried) = change(name, value) {
                if carried != *value {
                    carried_programmer.push((name.clone(), carried));
                }
            } else {
                dropped_programmer.push(name.clone());
                warnings.push((
                    format!(
                        "fixture {number}: programmer value '{name}' dropped, mode '{mode}' has no such attribute"
                    ),
                    name.clone(),
                ));
            }
        }
        for playback in self.playbacks.values_mut() {
            for cue in &mut playback.cues {
                for values in [&mut cue.values, &mut cue.dormant] // CUE-61
                    .into_iter()
                    .filter_map(|v| v.get_mut(&Item::fixture(id)))
                {
                    values.retain(|name, value| {
                        let carried = change(name, value);
                        let keep = carried.is_some();
                        if let Some(carried) = carried {
                            *value = carried;
                        } else {
                            warnings.push((
                                format!(
                                    "fixture {number}: playback {} value '{name}' dropped, mode '{mode}' has no such attribute",
                                    playback.id
                                ),
                                name.clone(),
                            ));
                        }
                        keep
                    });
                }
            }
        }
        // PAT-27: a whole-fixture member leaves an entry the new mode has none of the attributes of.
        let item = Item::fixture(id);
        let gone = |e: &effect::Entry| e.attributes.iter().all(|a| new.logical(a).is_none());
        for playback in self.playbacks.values_mut() {
            let pid = playback.id;
            for cue in &mut playback.cues {
                cue.effects.retain_mut(|e| {
                    if !gone(e) || !e.members.contains(&item) {
                        return true;
                    }
                    for a in &e.attributes {
                        warnings.push((
                            format!(
                                "fixture {number}: playback {pid} effect '{a}' dropped, mode '{mode}' has no such attribute"
                            ),
                            a.clone(),
                        ));
                    }
                    e.drop_members(|m| *m == item);
                    e.refresh();
                    !e.members.is_empty()
                });
            }
        }
        let leaving: Vec<_> = (self.programmer.effects.iter())
            .filter(|e| gone(e) && e.members.contains(&item))
            .map(|e| (e.id, e.attributes.clone()))
            .collect();
        for (_, attributes) in &leaving {
            for a in attributes {
                warnings.push((
                    format!(
                        "fixture {number}: programmer effect '{a}' dropped, mode '{mode}' has no such attribute"
                    ),
                    a.clone(),
                ));
            }
        }
        self.held.retain(|i, _| i.cell.is_none() || i.fixture != id);
        let old_held = self.held.remove(&Item::fixture(id)).unwrap_or_default();
        let held: BTreeMap<String, Value> = new
            .logical_attributes()
            .filter(|l| l.kind == AttributeKind::Ltp)
            .map(|l| {
                let value = old_held
                    .get(l.name)
                    .copied()
                    .and_then(|v| match exchange {
                        // An untouched value is the default, not a slot to carry.
                        Some(_) if old.logical(l.name).is_some_and(|o| o.default == v) => None,
                        Some(_) => carry(l.name, v, old, new),
                        None => l.default.same_kind(&v).then_some(v),
                    })
                    .unwrap_or(l.default);
                (l.name.to_string(), value)
            })
            .collect();
        for name in dropped_programmer {
            self.programmer.remove_value(Item::fixture(id), &name);
        }
        for (name, stored) in carried_programmer {
            self.programmer
                .replace_value(Item::fixture(id), &name, stored);
        }
        self.held.insert(Item::fixture(id), held);
        if !parked {
            self.clear_channels(universe, address, old_footprint);
        }
        if let Some(f) = self.fixtures.get_mut(&id) {
            f.mode = Some(mode.to_string());
            f.profile = key;
            f.behaviour = behaviour;
            f.frozen_cells = frozen_cells;
            f.swap_pan_tilt = swapped;
        }
        if !leaving.is_empty() {
            self.effects_leave(|e, m| *m == item && leaving.iter().any(|(i, _)| *i == e.id));
        }
        self.follow_cue_effects();
        Ok(warnings)
    }

    /// PAT-28: per palette (number order) the attributes it holds for the `ids` that `mode` lacks
    /// while their old mode has them; global values, cells and memberless entries say nothing.
    /// An exchange (PAT-39) asks about `mode` of its new profile and says "type".
    fn palette_mode_warnings(
        &self,
        ids: &[FixtureId],
        exchange: Option<&str>,
        mode: &str,
    ) -> Vec<String> {
        let mut palettes: Vec<_> = self.palettes.values().collect();
        palettes.sort_by_key(|p| p.number);
        let mut lines = Vec::new();
        for p in palettes {
            let (mut lost, mut count) = (BTreeSet::new(), 0);
            for &id in ids {
                let Some(f) = self.fixtures.get(&id) else {
                    continue;
                };
                let (Some(old), Ok(new)) = (
                    resolve_mode(&self.profiles, f),
                    lookup_mode(&self.profiles, exchange.unwrap_or(&f.profile), Some(mode)),
                ) else {
                    continue;
                };
                let item = Item::fixture(id);
                let held = (p.fixtures.get(&item).into_iter())
                    .chain(p.shared.get(&f.profile))
                    .flat_map(|m| m.keys().cloned())
                    .chain(
                        (p.effects.iter().filter(|e| e.members.contains(&item)))
                            .flat_map(|e| e.attributes.iter().cloned()),
                    );
                let mut any = false;
                for a in held {
                    if old.logical(&a).is_some() && new.logical(&a).is_none() {
                        lost.insert(a);
                        any = true;
                    }
                }
                count += usize::from(any);
            }
            if count > 0 {
                let name = if p.legend.is_empty() {
                    format!("Palette {}", p.number)
                } else {
                    format!("Palette {} {}", p.number, p.legend)
                };
                let attrs: Vec<_> = lost.into_iter().collect();
                let s = if count == 1 { "" } else { "s" };
                lines.push(format!(
                    "{name}: no {} on {count} fixture{s} in this {}, the value stays",
                    attrs.join(", "),
                    if exchange.is_some() { "type" } else { "mode" }
                ));
            }
        }
        lines
    }

    /// PAT-44: set the fields given of `attribute`'s behaviour on every fixture of the range;
    /// all or nothing.
    pub fn patch_behaviour(
        &mut self,
        ids: &[FixtureId],
        attribute: &str,
        edit: &BehaviourEdit,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let in_range = |v: Option<f32>, lo: f32, what: &str| match v {
            Some(v) if !(lo..=1.0).contains(&v) => Err(CoreError::InvalidBehaviour(format!(
                "{what} {v} is out of range ({lo} to 1)"
            ))),
            _ => Ok(()),
        };
        in_range(edit.low, 0.0, "Low")?;
        in_range(edit.high, 0.0, "High")?;
        in_range(edit.offset, -1.0, "Offset")?;
        let mut plan = Vec::new();
        for &id in &sorted {
            let f = (self.fixtures.get(&id)).ok_or(CoreError::UnknownFixture(id))?;
            let mode = lookup_mode(&self.profiles, &f.profile, f.mode.as_deref())?;
            let Some(l) = mode.logical(attribute) else {
                return Err(CoreError::UnknownAttribute {
                    fixture: f.number,
                    attribute: attribute.to_string(),
                });
            };
            if l.is_colour() {
                return Err(CoreError::InvalidBehaviour(
                    "Colour cannot be inverted: use its channels".to_string(),
                ));
            }
            let mut b = f.behaviour.get(attribute).copied().unwrap_or_default();
            b.invert = edit.invert.unwrap_or(b.invert);
            b.low = edit.low.unwrap_or(b.low);
            b.high = edit.high.unwrap_or(b.high);
            b.offset = edit.offset.unwrap_or(b.offset);
            b.curve = edit.curve.unwrap_or(b.curve);
            if b.low > b.high {
                return Err(CoreError::InvalidBehaviour(format!(
                    "Low {} is above High {} on fixture {}",
                    b.low, b.high, f.number
                )));
            }
            plan.push((id, b));
        }
        for (id, b) in plan {
            if let Some(f) = self.fixtures.get_mut(&id) {
                if b == Behaviour::default() {
                    f.behaviour.remove(attribute);
                } else {
                    f.behaviour.insert(attribute.to_string(), b);
                }
            }
        }
        Ok(())
    }

    /// PAT-44: every behaviour field of the range back to default; the swap stays (PAT-46).
    pub fn patch_behaviour_reset(&mut self, ids: &[FixtureId]) -> Result<(), CoreError> {
        for id in self.range_ids(ids)? {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.behaviour.clear();
                f.frozen_cells.clear();
            }
        }
        Ok(())
    }

    /// PAT-50: run a lamp macro on each fixture that has one: the middle of the first slot with
    /// that macro goes out raw for its hold, counted from `now`. Fixtures without it are named
    /// in one warning.
    pub fn patch_macro(
        &mut self,
        ids: &[FixtureId],
        kind: Macro,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let mut missing = Vec::new();
        for id in sorted {
            let Some(f) = self.fixtures.get(&id) else {
                continue;
            };
            let found = resolve_mode(&self.profiles, f).and_then(|mode| {
                mode.attributes.iter().find_map(|a| {
                    let s = a.slots.iter().find(|s| s.r#macro == Some(kind))?;
                    Some(RunningMacro {
                        attribute: a.name.clone(),
                        dmx: ((u16::from(s.from) + u16::from(s.to)) / 2) as u8,
                        kind,
                        until: now + f64::from(s.hold.unwrap_or(5.0)),
                    })
                })
            });
            match found {
                Some(m) => {
                    self.macros.insert(id, m);
                }
                None => missing.push(f.number),
            }
        }
        let what = match missing.as_slice() {
            [] => return Ok(()),
            [n] => format!("fixture {n}"),
            more => format!("{} fixtures", more.len()),
        };
        self.warnings.push(Warning {
            at: now,
            message: format!("No {}: {what}", kind.label()),
        });
        Ok(())
    }

    /// PAT-50: the attribute a running macro holds explains as its raw slot value.
    fn macro_explanation(&self, id: FixtureId, mut x: Explanation) -> Explanation {
        if let Some(m) = self.macros.get(&id).filter(|m| m.attribute == x.name) {
            x.value = Value::Level(f32::from(m.dmx) / 255.0);
            x.modifiers = vec![Modifier::Macro {
                kind: m.kind,
                until: m.until,
            }];
        }
        x
    }

    /// PAT-48: hold (or release) the values the output writes now, for `attributes` or every
    /// attribute of the range; all or nothing. Colour freezes whole.
    pub fn patch_freeze(
        &mut self,
        ids: &[FixtureId],
        attributes: Option<&[String]>,
        frozen: bool,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let wanted = |n: &str| attributes.is_none_or(|a| a.iter().any(|x| x == n));
        let mut plan = Vec::new();
        for &id in &sorted {
            let f = (self.fixtures.get(&id)).ok_or(CoreError::UnknownFixture(id))?;
            let mode = lookup_mode(&self.profiles, &f.profile, f.mode.as_deref())?;
            for a in attributes.unwrap_or_default() {
                if mode.logical(a).is_none() {
                    return Err(CoreError::UnknownAttribute {
                        fixture: f.number,
                        attribute: a.clone(),
                    });
                }
            }
            let rows = if frozen {
                (self.explain(id).unwrap_or_default().into_iter())
                    .filter(|x| wanted(&x.name))
                    .map(|x| (x.cell, x.name, x.value))
                    .collect()
            } else {
                Vec::new()
            };
            plan.push((id, rows));
        }
        for (id, rows) in plan {
            let Some(f) = self.fixtures.get_mut(&id) else {
                continue;
            };
            if frozen {
                for (cell, name, value) in rows {
                    match cell {
                        Some(c) => {
                            f.frozen_cells.entry(c).or_default().insert(name, value);
                        }
                        None => f.behaviour.entry(name).or_default().frozen = Some(value),
                    }
                }
            } else {
                f.behaviour.retain(|n, b| {
                    if wanted(n) {
                        b.frozen = None;
                    }
                    *b != Behaviour::default()
                });
                f.frozen_cells.retain(|_, m| {
                    m.retain(|n, _| !wanted(n));
                    !m.is_empty()
                });
            }
        }
        Ok(())
    }

    /// PAT-46: send Pan to Tilt's channels and Tilt to Pan's, or back; all or nothing.
    pub fn patch_swap_pan_tilt(
        &mut self,
        ids: &[FixtureId],
        swapped: bool,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        for &id in &sorted {
            let f = (self.fixtures.get(&id)).ok_or(CoreError::UnknownFixture(id))?;
            let mode = lookup_mode(&self.profiles, &f.profile, f.mode.as_deref())?;
            for attribute in [palette::PAN, palette::TILT] {
                if mode.logical(attribute).is_none() {
                    return Err(CoreError::UnknownAttribute {
                        fixture: f.number,
                        attribute: attribute.to_string(),
                    });
                }
            }
        }
        for id in sorted {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.swap_pan_tilt = swapped;
            }
        }
        Ok(())
    }

    /// PLN-02: the plan's grid in metres, 0.05 to 5.
    pub fn set_plan_grid(&mut self, grid: f32) -> Result<(), CoreError> {
        if !(0.05..=5.0).contains(&grid) {
            return Err(CoreError::InvalidPlace(format!(
                "plan_grid {grid} is out of range (0.05 to 5 m)"
            )));
        }
        self.settings.plan_grid = grid;
        Ok(())
    }

    /// PLN-01: the place a fixture holds now, as a start for an edit.
    fn place_of(&self, id: FixtureId) -> Option<Place> {
        self.fixtures.get(&id)?.place
    }

    /// PLN-01: x, y and z within 500 m, rot finite and taken modulo 360 (never 360 itself).
    fn valid_place(p: Place) -> Result<Place, CoreError> {
        for (name, v) in [("x", p.x), ("y", p.y), ("z", p.z)] {
            if !(-500.0..=500.0).contains(&v) {
                return Err(CoreError::InvalidPlace(format!(
                    "{name} {v} is out of range (-500 to 500 m)"
                )));
            }
        }
        if !p.rot.is_finite() {
            return Err(CoreError::InvalidPlace(format!(
                "rot {} is out of range (a finite angle)",
                p.rot
            )));
        }
        for (name, v) in [("tilt", p.tilt), ("roll", p.roll)] {
            if !v.is_finite() {
                return Err(CoreError::InvalidPlace(format!(
                    "{name} {v} is out of range (a finite angle)"
                )));
            }
        }
        let wrap = |v: f32| {
            let w = (v + 180.0).rem_euclid(360.0) - 180.0;
            if w == -180.0 && v > 0.0 {
                180.0
            } else {
                w
            }
        };
        if !(0.01..=2.0).contains(&p.cell_pitch) {
            return Err(CoreError::InvalidPlace(format!(
                "cell_pitch {} is out of range (0.01 to 2 m)",
                p.cell_pitch
            )));
        }
        let rot = p.rot.rem_euclid(360.0);
        Ok(Place {
            rot: if rot >= 360.0 { 0.0 } else { rot },
            tilt: wrap(p.tilt),
            roll: wrap(p.roll),
            ..p
        })
    }

    /// Check every computed place, then write them all: all or nothing.
    fn write_places(&mut self, plan: Vec<(FixtureId, Place)>) -> Result<(), CoreError> {
        let plan = plan
            .into_iter()
            .map(|(id, p)| Ok((id, Self::valid_place(p)?)))
            .collect::<Result<Vec<_>, CoreError>>()?;
        for (id, p) in plan {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.place = Some(p);
            }
        }
        Ok(())
    }

    fn edited(&self, id: FixtureId, e: &PlaceEdit) -> (FixtureId, Place) {
        let p = self.place_of(id).unwrap_or_default();
        (
            id,
            Place {
                x: e.x.unwrap_or(p.x),
                y: e.y.unwrap_or(p.y),
                z: e.z.unwrap_or(p.z),
                rot: e.rot.unwrap_or(p.rot),
                tilt: e.tilt.unwrap_or(p.tilt),
                roll: e.roll.unwrap_or(p.roll),
                cell_pitch: e.cell_pitch.unwrap_or(p.cell_pitch),
            },
        )
    }

    /// PLN-03: set the fields given on every fixture of the range; all or nothing.
    pub fn patch_place(&mut self, ids: &[FixtureId], edit: &PlaceEdit) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let plan = sorted.iter().map(|&id| self.edited(id, edit)).collect();
        self.write_places(plan)
    }

    /// PLN-03: the same with an edit per fixture.
    pub fn patch_place_each(&mut self, places: &[(FixtureId, PlaceEdit)]) -> Result<(), CoreError> {
        let ids: Vec<_> = places.iter().map(|(id, _)| *id).collect();
        self.range_ids(&ids)?;
        let plan = places.iter().map(|(id, e)| self.edited(*id, e)).collect();
        self.write_places(plan)
    }

    /// PLN-03: back to unplaced.
    pub fn patch_unplace(&mut self, ids: &[FixtureId]) -> Result<(), CoreError> {
        for id in self.range_ids(ids)? {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.place = None;
            }
        }
        Ok(())
    }

    /// PLN-04: lay the fixtures out in the order given; all or nothing.
    pub fn patch_arrange(
        &mut self,
        ids: &[FixtureId],
        shape: &Arrangement,
    ) -> Result<(), CoreError> {
        self.range_ids(ids)?;
        let param = |name: &str, v: f32| {
            if (0.05..=100.0).contains(&v) {
                Ok(v)
            } else {
                Err(CoreError::InvalidPlace(format!(
                    "{name} {v} is out of range (0.05 to 100 m)"
                )))
            }
        };
        let first = ids
            .first()
            .and_then(|&id| self.place_of(id))
            .unwrap_or_default();
        let n = ids.len() as f32;
        let mut plan = Vec::new();
        match *shape {
            Arrangement::Line { spacing } => {
                let s = param("spacing", spacing.unwrap_or(self.settings.plan_grid))?;
                for (i, &id) in ids.iter().enumerate() {
                    plan.push((
                        id,
                        Place {
                            x: first.x + i as f32 * s,
                            ..first
                        },
                    ));
                }
            }
            Arrangement::Grid {
                columns,
                spacing_x,
                spacing_y,
            } => {
                if !(1..=64).contains(&columns) {
                    return Err(CoreError::InvalidPlace(format!(
                        "columns {columns} is out of range (1 to 64)"
                    )));
                }
                let (sx, sy) = (
                    param("spacing_x", spacing_x)?,
                    param("spacing_y", spacing_y)?,
                );
                for (i, &id) in ids.iter().enumerate() {
                    let (col, row) = (i % usize::from(columns), i / usize::from(columns));
                    plan.push((
                        id,
                        Place {
                            x: first.x + col as f32 * sx,
                            y: first.y + row as f32 * sy,
                            ..first
                        },
                    ));
                }
            }
            Arrangement::Height { first, last } => {
                let placed: Vec<(FixtureId, Place)> = ids
                    .iter()
                    .filter_map(|&id| Some((id, self.place_of(id)?)))
                    .collect();
                if placed.is_empty() {
                    return Err(CoreError::InvalidPlace(
                        "Height needs a placed fixture".into(),
                    ));
                }
                let steps = placed.len().saturating_sub(1) as f32;
                for (i, (id, p)) in placed.into_iter().enumerate() {
                    let z = match last {
                        Some(last) if steps > 0.0 => first + (last - first) * i as f32 / steps,
                        _ => first,
                    };
                    plan.push((id, Place { z, ..p }));
                }
            }
            Arrangement::Circle { radius } => {
                let r = param("radius", radius)?;
                let placed: Vec<Place> = ids.iter().filter_map(|&id| self.place_of(id)).collect();
                let (cx, cy) = if placed.is_empty() {
                    (0.0, 0.0)
                } else {
                    let m = placed.len() as f32;
                    (
                        placed.iter().map(|p| p.x).sum::<f32>() / m,
                        placed.iter().map(|p| p.y).sum::<f32>() / m,
                    )
                };
                for (i, &id) in ids.iter().enumerate() {
                    let theta = std::f32::consts::TAU * i as f32 / n;
                    plan.push((
                        id,
                        Place {
                            x: cx - r * theta.sin(),
                            y: cy - r * theta.cos(),
                            z: first.z,
                            rot: 180.0 + 360.0 * i as f32 / n,
                            tilt: first.tilt,
                            roll: first.roll,
                            cell_pitch: self.place_of(id).map_or(0.1, |p| p.cell_pitch),
                        },
                    ));
                }
            }
        }
        self.write_places(plan)
    }

    /// PLN-05: the placed fixtures of the range, with their places, in the order given.
    fn placed_of(&self, ids: &[FixtureId]) -> Result<Vec<(FixtureId, Place)>, CoreError> {
        let sorted = self.range_ids(ids)?;
        Ok(sorted
            .into_iter()
            .filter_map(|id| Some((id, self.place_of(id)?)))
            .collect())
    }

    /// PLN-05: put the placed fixtures on one edge or middle line; the others stay.
    pub fn patch_align(&mut self, ids: &[FixtureId], edge: Edge) -> Result<(), CoreError> {
        let placed = self.placed_of(ids)?;
        if placed.len() < 2 {
            return Err(CoreError::InvalidPlace(
                "Align needs two placed fixtures".into(),
            ));
        }
        let xs = || placed.iter().map(|(_, p)| p.x);
        let ys = || placed.iter().map(|(_, p)| p.y);
        let m = placed.len() as f32;
        let plan = placed
            .iter()
            .map(|&(id, p)| {
                let q = match edge {
                    Edge::Left => Place {
                        x: xs().fold(f32::INFINITY, f32::min),
                        ..p
                    },
                    Edge::Right => Place {
                        x: xs().fold(f32::NEG_INFINITY, f32::max),
                        ..p
                    },
                    Edge::Front => Place {
                        y: ys().fold(f32::INFINITY, f32::min),
                        ..p
                    },
                    Edge::Back => Place {
                        y: ys().fold(f32::NEG_INFINITY, f32::max),
                        ..p
                    },
                    Edge::MiddleX => Place {
                        x: xs().sum::<f32>() / m,
                        ..p
                    },
                    Edge::MiddleY => Place {
                        y: ys().sum::<f32>() / m,
                        ..p
                    },
                };
                (id, q)
            })
            .collect();
        self.write_places(plan)
    }

    /// PLN-05: space the placed fixtures evenly along an axis between the outermost two.
    pub fn patch_distribute(&mut self, ids: &[FixtureId], axis: Axis) -> Result<(), CoreError> {
        let mut placed = self.placed_of(ids)?;
        if placed.len() < 3 {
            return Err(CoreError::InvalidPlace(
                "Distribute needs three placed fixtures".into(),
            ));
        }
        let at = |p: &Place| if axis == Axis::X { p.x } else { p.y };
        // `placed` is in number order and the sort is stable: ties go by user number.
        placed.sort_by(|a, b| at(&a.1).total_cmp(&at(&b.1)));
        let (lo, hi) = match (placed.first(), placed.last()) {
            (Some(a), Some(b)) => (at(&a.1), at(&b.1)),
            _ => return Ok(()),
        };
        let steps = (placed.len() - 1) as f32;
        let plan = placed
            .iter()
            .enumerate()
            .map(|(i, &(id, p))| {
                let v = lo + (hi - lo) * i as f32 / steps;
                let q = if axis == Axis::X {
                    Place { x: v, ..p }
                } else {
                    Place { y: v, ..p }
                };
                (id, q)
            })
            .collect();
        self.write_places(plan)
    }

    /// PAT-19: the range's ids sorted by user number; empty, unknown or repeated ids refuse.
    fn range_ids(&self, ids: &[FixtureId]) -> Result<Vec<FixtureId>, CoreError> {
        if ids.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut seen = BTreeSet::new();
        for &id in ids {
            if !self.fixtures.contains_key(&id) {
                return Err(CoreError::UnknownFixture(id));
            }
            if !seen.insert(id) {
                return Err(CoreError::RepeatedFixture(id));
            }
        }
        let mut sorted = ids.to_vec();
        sorted.sort_by_key(|id| self.fixtures.get(id).map_or(0, |f| f.number));
        Ok(sorted)
    }

    /// PAT-20: the range back to back from `address` in number order; all or nothing.
    pub fn patch_move_range(
        &mut self,
        ids: &[FixtureId],
        universe: UniverseId,
        address: u16,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        if let [id] = sorted[..] {
            return self.patch_move(id, universe, address);
        }
        let mut places = Vec::new();
        let mut next = u32::from(address);
        for &id in &sorted {
            let fixture = self
                .fixtures
                .get(&id)
                .ok_or(CoreError::UnknownFixture(id))?;
            let footprint = self.footprint_of(fixture)?;
            self.check_place(fixture.number, universe, next, footprint, &sorted)?;
            places.push((id, next, fixture.universe, fixture.address, footprint));
            next += u32::from(footprint.max(1));
        }
        self.frames.entry(universe).or_default();
        let was_empty = self.universe_is_empty(universe);
        let mut unparked = false;
        for (id, new_address, old_universe, old_address, footprint) in places {
            if self.fixtures.get(&id).is_some_and(|f| f.parked) {
                unparked = true; // PAT-31: its remembered channels are not its own now
            } else {
                self.clear_channels(old_universe, old_address, footprint);
            }
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.universe = universe;
                f.address = u16::try_from(new_address).unwrap_or(f.address);
                f.parked = false;
            }
        }
        if unparked {
            self.parking_changed();
        }
        self.add_default_nodes(universe, was_empty);
        Ok(())
    }

    /// PAT-21: consecutive user numbers from `number` in number order; all or nothing.
    pub fn patch_renumber_range(
        &mut self,
        ids: &[FixtureId],
        number: u32,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        if let [id] = sorted[..] {
            return self.patch_renumber(id, number);
        }
        if number == 0 {
            return Err(CoreError::InvalidNumber);
        }
        let mut new = Vec::new();
        for (i, &id) in sorted.iter().enumerate() {
            let n = u32::try_from(i)
                .ok()
                .and_then(|i| number.checked_add(i))
                .ok_or(CoreError::NoFreeNumbers)?;
            if self
                .numbers
                .get(&n)
                .is_some_and(|other| !sorted.contains(other))
            {
                return Err(CoreError::NumberInUse(n));
            }
            new.push((id, n));
        }
        for f in sorted.iter().filter_map(|id| self.fixtures.get(id)) {
            self.numbers.remove(&f.number);
        }
        for (id, n) in new {
            self.numbers.insert(n, id);
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.number = n;
            }
        }
        Ok(())
    }

    /// PAT-23: a trailing number in `name` counts up in number order, zero padding kept.
    pub fn patch_name_range(&mut self, ids: &[FixtureId], name: &str) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        if let [id] = sorted[..] {
            return self.patch_name(id, name);
        }
        let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
        let digits = name.get(prefix.len()..).unwrap_or_default();
        let start = digits.parse::<u64>().ok();
        for (i, &id) in sorted.iter().enumerate() {
            let label = match start.and_then(|n| n.checked_add(i as u64)) {
                Some(n) => format!("{prefix}{n:0width$}", width = digits.len()),
                None => name.to_string(),
            };
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.name = label;
            }
        }
        Ok(())
    }

    /// PAT-22: every fixture of the range takes `mode` in place; one warning for dropped values.
    pub fn patch_change_mode_range(
        &mut self,
        ids: &[FixtureId],
        mode: &str,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        if let [id] = sorted[..] {
            return self.patch_change_mode(id, mode);
        }
        // (id, number, universe, first, end) of each fixture's new footprint.
        let mut spans = Vec::new();
        for &id in &sorted {
            let f = self
                .fixtures
                .get(&id)
                .ok_or(CoreError::UnknownFixture(id))?;
            let new = lookup_mode(&self.profiles, &f.profile, Some(mode)).map_err(|e| match e {
                CoreError::UnknownMode { .. } => CoreError::FixtureLacksMode {
                    fixture: f.number,
                    mode: mode.to_string(),
                },
                other => other,
            })?;
            let first = u32::from(f.address);
            spans.push((
                f.number,
                f.universe,
                first,
                first + u32::from(new.footprint),
            ));
        }
        for &(number, universe, first, end) in &spans {
            self.check_place(number, universe, first, (end - first) as u16, &sorted)?;
            let clash = spans
                .iter()
                .filter(|&&(other, u, f, e)| {
                    other != number && u == universe && first < e && f < end
                })
                .map(|&(other, _, f, _)| (first.max(f), other))
                .min();
            if let Some((channel, other)) = clash {
                return Err(CoreError::PatchOverlap {
                    number,
                    other,
                    universe,
                    address: u16::try_from(channel).unwrap_or(u16::MAX),
                });
            }
        }
        let at = self.last_tick.unwrap_or(0.0);
        let palette_lines = self.palette_mode_warnings(&sorted, None, mode);
        self.warnings.extend(
            palette_lines
                .into_iter()
                .map(|message| Warning { at, message }),
        );
        let mut attrs = BTreeSet::new();
        let mut affected = 0;
        for &id in &sorted {
            let dropped = self.apply_mode(id, None, mode)?;
            affected += usize::from(!dropped.is_empty());
            attrs.extend(dropped.into_iter().map(|(_, attr)| attr));
        }
        if affected > 0 {
            let attrs: Vec<_> = attrs.into_iter().collect();
            self.warnings.push(Warning {
                at,
                message: format!("Dropped {} on {affected} fixtures", attrs.join(", ")),
            });
        }
        Ok(())
    }

    /// PAT-40: copy the range as parked fixtures with the next free numbers (or from `number`);
    /// palettes, groups and cues that hold an original hold its copy too.
    pub fn patch_copy(
        &mut self,
        ids: &[FixtureId],
        number: Option<u32>,
    ) -> Result<Vec<FixtureId>, CoreError> {
        let sorted = self.range_ids(ids)?;
        if number == Some(0) {
            return Err(CoreError::InvalidNumber);
        }
        let first = match (number, self.numbers.keys().next_back()) {
            (Some(n), _) => n,
            (None, None) => 1,
            (None, Some(max)) => max.checked_add(1).ok_or(CoreError::NoFreeNumbers)?,
        };
        let mut plan = Vec::new();
        for (i, &old) in sorted.iter().enumerate() {
            let i = u32::try_from(i).map_err(|_| CoreError::NoFreeNumbers)?;
            let n = first.checked_add(i).ok_or(CoreError::NoFreeNumbers)?;
            let id = (self.next_id.checked_add(i)).ok_or(CoreError::NoFreeNumbers)?;
            if self.numbers.contains_key(&n) {
                return Err(CoreError::NumberInUse(n));
            }
            let f = (self.fixtures.get(&old)).ok_or(CoreError::UnknownFixture(old))?;
            plan.push((
                old,
                Fixture {
                    parked: true,
                    id,
                    number: n,
                    handle: None,
                    place: None,
                    uuid: None,
                    ..f.clone()
                },
            ));
        }
        let mut pairs = BTreeMap::new();
        let mut copies = Vec::new();
        for (old, fixture) in plan {
            pairs.insert(old, fixture.id);
            copies.push(fixture.id);
            self.install(fixture)?;
        }
        for p in self.palettes.values_mut() {
            copy_rows(&mut p.fixtures, &pairs);
        }
        for cue in self.playbacks.values_mut().flat_map(|p| p.cues.iter_mut()) {
            copy_rows(&mut cue.values, &pairs);
            copy_rows(&mut cue.dormant, &pairs);
            copy_rows(&mut cue.order, &pairs);
            for entry in &mut cue.effects {
                copy_members(&mut entry.members, &pairs);
            }
        }
        for members in self.groups.values_mut() {
            copy_members(members, &pairs);
        }
        self.parking_changed();
        self.notices.push(match copies.len() {
            1 => "Copied 1 fixture, parked: give it an address".to_string(),
            n => format!("Copied {n} fixtures, parked: give them an address"),
        });
        Ok(copies)
    }

    /// PAT-41: two equal-sized ranges trade places, number order against number order.
    pub fn patch_swap_addresses(
        &mut self,
        ids: &[FixtureId],
        with: &[FixtureId],
    ) -> Result<(), CoreError> {
        self.range_ids(&[ids, with].concat())?;
        if ids.len() != with.len() {
            return Err(CoreError::SwapSizes {
                ids: ids.len(),
                with: with.len(),
            });
        }
        let (left, right) = (self.range_ids(ids)?, self.range_ids(with)?);
        let all = [left.as_slice(), right.as_slice()].concat();
        // (id, number, footprint, old place, new place)
        let mut moves = Vec::new();
        for (&a, &b) in left.iter().zip(&right).chain(right.iter().zip(&left)) {
            let f = (self.fixtures.get(&a)).ok_or(CoreError::UnknownFixture(a))?;
            let g = (self.fixtures.get(&b)).ok_or(CoreError::UnknownFixture(b))?;
            moves.push((
                a,
                f.number,
                self.footprint_of(f)?,
                (f.universe, f.address),
                (g.universe, g.address),
            ));
        }
        for &id in &all {
            if let Some(f) = self.fixtures.get(&id).filter(|f| f.parked) {
                return Err(CoreError::Parked(f.number));
            }
        }
        for &(_, number, footprint, _, (universe, address)) in &moves {
            self.check_place(number, universe, u32::from(address), footprint, &all)?;
        }
        for &(_, number, footprint, _, (universe, address)) in &moves {
            let (first, end) = (
                u32::from(address),
                u32::from(address) + u32::from(footprint),
            );
            let clash = moves
                .iter()
                .filter(|&&(_, other, f, _, (u, a))| {
                    other != number
                        && u == universe
                        && first < u32::from(a) + u32::from(f)
                        && u32::from(a) < end
                })
                .map(|&(_, other, _, _, (_, a))| (first.max(u32::from(a)), other))
                .min();
            if let Some((channel, other)) = clash {
                return Err(CoreError::PatchOverlap {
                    number,
                    other,
                    universe,
                    address: u16::try_from(channel).unwrap_or(u16::MAX),
                });
            }
        }
        for &(_, _, footprint, (universe, address), _) in &moves {
            self.clear_channels(universe, address, footprint);
        }
        for &(id, _, _, _, (universe, address)) in &moves {
            if let Some(f) = self.fixtures.get_mut(&id) {
                f.universe = universe;
                f.address = address;
            }
        }
        Ok(())
    }

    /// PAT-37: give the range another profile and mode (PAT-38, 39), in place or placed back to
    /// back from `place`; all or nothing, one line for what dropped.
    pub fn patch_exchange(
        &mut self,
        ids: &[FixtureId],
        profile: &str,
        mode: &str,
        place: Option<(UniverseId, u16)>,
    ) -> Result<(), CoreError> {
        let sorted = self.range_ids(ids)?;
        let new = lookup_mode(&self.profiles, profile, Some(mode))?;
        let footprint = new.footprint;
        if let Some((universe, address)) = place {
            let mut next = u32::from(address);
            for &id in &sorted {
                let f = (self.fixtures.get(&id)).ok_or(CoreError::UnknownFixture(id))?;
                self.check_place(f.number, universe, next, footprint, &sorted)?;
                next += u32::from(footprint.max(1));
            }
        } else {
            // (number, universe, first, end) of each unparked fixture's new footprint.
            let spans: Vec<_> = (sorted.iter().filter_map(|id| self.fixtures.get(id)))
                .filter(|f| !f.parked)
                .map(|f| {
                    let first = u32::from(f.address);
                    (f.number, f.universe, first, first + u32::from(footprint))
                })
                .collect();
            for &(number, universe, first, end) in &spans {
                self.check_place(number, universe, first, footprint, &sorted)?;
                let clash = spans
                    .iter()
                    .filter(|&&(other, u, f, e)| {
                        other != number && u == universe && first < e && f < end
                    })
                    .map(|&(other, _, f, _)| (first.max(f), other))
                    .min();
                if let Some((channel, other)) = clash {
                    return Err(CoreError::PatchOverlap {
                        number,
                        other,
                        universe,
                        address: u16::try_from(channel).unwrap_or(u16::MAX),
                    });
                }
            }
        }
        let at = self.last_tick.unwrap_or(0.0);
        let palette_lines = self.palette_mode_warnings(&sorted, Some(profile), mode);
        self.warnings.extend(
            palette_lines
                .into_iter()
                .map(|message| Warning { at, message }),
        );
        let (mut attrs, mut affected) = (BTreeSet::new(), BTreeSet::new());
        self.exchange_palettes(&sorted, profile, mode, &mut attrs, &mut affected)?;
        let was_empty = place.is_some_and(|(u, _)| {
            self.frames.entry(u).or_default();
            self.universe_is_empty(u)
        });
        let (mut unparked, mut next) = (false, place.map_or(0, |(_, a)| u32::from(a)));
        for &id in &sorted {
            let was_parked = self.fixtures.get(&id).is_some_and(|f| f.parked);
            let dropped = self.apply_mode(id, Some(profile), mode)?;
            if !dropped.is_empty() {
                affected.insert(id);
                attrs.extend(dropped.into_iter().map(|(_, attr)| attr));
            }
            if let Some((universe, _)) = place {
                unparked |= was_parked; // PAT-31
                if let Some(f) = self.fixtures.get_mut(&id) {
                    f.universe = universe;
                    f.address = u16::try_from(next).unwrap_or(f.address);
                    f.parked = false;
                }
                next += u32::from(footprint.max(1));
            }
        }
        if unparked {
            self.parking_changed();
        }
        if let Some((universe, _)) = place {
            self.add_default_nodes(universe, was_empty);
        }
        if !affected.is_empty() {
            let attrs: Vec<_> = attrs.into_iter().collect();
            let n = affected.len();
            let s = if n == 1 { "" } else { "s" };
            self.warnings.push(Warning {
                at,
                message: format!("Dropped {} on {n} fixture{s}", attrs.join(", ")),
            });
        }
        Ok(())
    }

    /// PAT-39: palettes follow an exchange, using the old modes (so before `apply_mode`).
    fn exchange_palettes(
        &mut self,
        sorted: &[FixtureId],
        profile: &str,
        mode: &str,
        attrs: &mut BTreeSet<String>,
        affected: &mut BTreeSet<FixtureId>,
    ) -> Result<(), CoreError> {
        let new = lookup_mode(&self.profiles, profile, Some(mode))?;
        let mut fixtures = Vec::new();
        let mut types: Vec<(&str, &Mode, Vec<FixtureId>)> = Vec::new();
        for &id in sorted {
            let f = (self.fixtures.get(&id)).ok_or(CoreError::UnknownFixture(id))?;
            let old = lookup_mode(&self.profiles, &f.profile, f.mode.as_deref())?;
            fixtures.push((id, old));
            match types.iter_mut().find(|(k, _, _)| *k == f.profile) {
                Some((_, _, of)) => of.push(id),
                None => types.push((&f.profile, old, vec![id])),
            }
        }
        for p in self.palettes.values_mut() {
            for &(id, old) in &fixtures {
                let Some(own) = p.fixtures.get_mut(&Item::fixture(id)) else {
                    continue;
                };
                own.retain(|name, value| match carry_value(name, *value, old, new) {
                    Carry::To(v) => {
                        *value = v;
                        true
                    }
                    Carry::Missing => true, // named by the warning, the value stays
                    Carry::NoSlot => {
                        attrs.insert(name.clone());
                        affected.insert(id);
                        false
                    }
                });
            }
            if p.shared.contains_key(profile) || p.shared_cells.contains_key(profile) {
                continue;
            }
            for &(key, old, ref of) in &types {
                if let Some(shared) = p.shared.get(key) {
                    let mut copy = BTreeMap::new();
                    for (name, value) in shared {
                        match carry_value(name, *value, old, new) {
                            Carry::To(v) => {
                                copy.insert(name.clone(), v);
                            }
                            Carry::Missing => {}
                            Carry::NoSlot => {
                                attrs.insert(name.clone());
                                affected.extend(of.iter().copied());
                            }
                        }
                    }
                    if !copy.is_empty() {
                        p.shared.entry(profile.to_string()).or_insert(copy);
                    }
                }
                if let Some(cells) = p.shared_cells.get(key).filter(|c| !c.is_empty()) {
                    let cells = cells.clone();
                    p.shared_cells.entry(profile.to_string()).or_insert(cells);
                }
            }
        }
        Ok(())
    }

    /// PAT-14: move a fixture's button to a free slot, or swap with whoever holds it.
    pub fn patch_handle(&mut self, id: FixtureId, handle: Handle) -> Result<(), CoreError> {
        let old = self
            .fixtures
            .get(&id)
            .ok_or(CoreError::UnknownFixture(id))?
            .handle;
        if handle.page == 0 || handle.slot == 0 || handle.slot > self.settings.handles_per_page {
            return Err(CoreError::InvalidHandle {
                page: handle.page,
                slot: handle.slot,
            });
        }
        let occupant = self
            .fixtures
            .values()
            .find(|f| f.id != id && f.handle == Some(handle))
            .map(|f| f.id);
        if let Some(other) = occupant.and_then(|o| self.fixtures.get_mut(&o)) {
            other.handle = old;
        }
        if let Some(f) = self.fixtures.get_mut(&id) {
            f.handle = Some(handle);
        }
        self.sync_zone_handles(); // ZON-08: a zone has its fixture's handle
        Ok(())
    }

    /// Store a checked fixture: number index, handle, held defaults and frame (LIB-03).
    fn install(&mut self, mut fixture: Fixture) -> Result<(), CoreError> {
        lookup_mode(&self.profiles, &fixture.profile, fixture.mode.as_deref())?;
        if fixture.handle.is_none() {
            fixture.handle = self.first_free_handle();
        }
        self.init_held(&fixture)?;
        if !fixture.is_zone() {
            self.numbers.insert(fixture.number, fixture.id);
        }
        self.next_id = self.next_id.max(fixture.id.saturating_add(1));
        self.fixtures.insert(fixture.id, fixture);
        Ok(())
    }

    /// Held LTP values and frame slots of a fixture start at the mode defaults (LIB-03).
    fn init_held(&mut self, fixture: &Fixture) -> Result<(), CoreError> {
        let mode = lookup_mode(&self.profiles, &fixture.profile, fixture.mode.as_deref())?;
        // ZON-08: a zone's fixture has no output, so no frame.
        let mut none = Frame::default();
        let frame = if fixture.is_zone() {
            &mut none
        } else {
            self.frames.entry(fixture.universe).or_default()
        };
        let held = self.held.entry(Item::fixture(fixture.id)).or_default();
        held.clear();
        // A virtual dimmer starts dark: its Dimmer is HTP, so nothing proposes it yet.
        let scale = if mode.has_virtual_dimmer() { 0.0 } else { 1.0 };
        for l in mode
            .logical_attributes()
            .filter(|l| l.kind == AttributeKind::Ltp)
        {
            held.insert(l.name.to_string(), l.default);
            if !fixture.parked {
                write_value(frame, fixture.address, mode, &l, l.default, scale);
            }
        }
        // ENG-27: a split channel starts dark, whatever its partner's default says.
        if !fixture.parked {
            settle_split(frame, fixture.address, &mode.attributes, 0.0);
            for cell in &mode.cells {
                settle_split(frame, fixture.address, &cell.attributes, 0.0);
            }
        }
        Ok(())
    }

    fn footprint_of(&self, fixture: &Fixture) -> Result<u16, CoreError> {
        lookup_mode(&self.profiles, &fixture.profile, fixture.mode.as_deref()).map(|m| m.footprint)
    }

    fn clear_channels(&mut self, universe: UniverseId, address: u16, footprint: u16) {
        if let Some(frame) = self.frames.get_mut(&universe) {
            frame.clear(address, footprint);
        }
    }

    /// Channel spans `(first, last, number)` of the fixtures on a universe, except `own`.
    fn spans(&self, universe: UniverseId, own: &[FixtureId]) -> Vec<(u32, u32, u32)> {
        self.fixtures
            .values()
            .filter(|f| f.universe == universe && !f.parked && !own.contains(&f.id))
            .filter_map(|f| {
                let first = u32::from(f.address);
                let width = u32::from(self.footprint_of(f).ok()?);
                Some((first, (first + width).saturating_sub(1), f.number))
            })
            .collect()
    }

    /// PAT-02: `footprint` channels from `address` must lie within 1..=512.
    fn check_range(
        &self,
        number: u32,
        universe: UniverseId,
        address: u32,
        footprint: u16,
    ) -> Result<(), CoreError> {
        let end = address.saturating_add(u32::from(footprint)); // first channel after
        if address == 0 || end > UNIVERSE_SIZE as u32 + 1 {
            return Err(CoreError::AddressOutOfRange {
                fixture: number,
                universe,
                address: u16::try_from(address).unwrap_or(u16::MAX),
            });
        }
        Ok(())
    }

    /// PAT-02: `footprint` channels from `address` must lie within 1..=512 and clear every other
    /// fixture; the error names the first clashing channel.
    fn check_place(
        &self,
        number: u32,
        universe: UniverseId,
        address: u32,
        footprint: u16,
        own: &[FixtureId],
    ) -> Result<(), CoreError> {
        self.check_range(number, universe, address, footprint)?;
        let at = u16::try_from(address).unwrap_or(u16::MAX);
        let end = address.saturating_add(u32::from(footprint)); // first channel after
        let clash = self
            .spans(universe, own)
            .into_iter()
            .filter(|&(first, last, _)| address <= last && first < end)
            .map(|(first, _, other)| (address.max(first), other))
            .min();
        match clash {
            Some((channel, other)) => Err(CoreError::PatchOverlap {
                number,
                other,
                universe,
                address: u16::try_from(channel).unwrap_or(at),
            }),
            None => Ok(()),
        }
    }

    /// PAT-03: the first address on the universe with `total` free channels in a row.
    fn first_free_run(&self, universe: UniverseId, total: u64) -> Option<u32> {
        let total = u32::try_from(total)
            .ok()
            .filter(|t| *t <= UNIVERSE_SIZE as u32)?;
        let mut spans = self.spans(universe, &[]);
        spans.sort();
        let mut candidate = 1;
        for (first, last, _) in spans {
            if first >= candidate + total {
                break;
            }
            candidate = candidate.max(last + 1);
        }
        (candidate + total <= UNIVERSE_SIZE as u32 + 1).then_some(candidate)
    }

    /// PAT-14: the first free slot, page by page.
    fn first_free_handle(&self) -> Option<Handle> {
        let taken: BTreeSet<(u16, u16)> = self
            .fixtures
            .values()
            .filter_map(|f| f.handle)
            .chain(self.zone_handles())
            .map(|h| (h.page, h.slot))
            .collect();
        (1..=u16::MAX)
            .flat_map(|page| (1..=self.settings.handles_per_page).map(move |slot| (page, slot)))
            .find(|key| !taken.contains(key))
            .map(|(page, slot)| Handle { page, slot })
    }

    /// Place a playback as it is (tests, scenarios, the show file): nothing is checked, and the
    /// next playback id is raised above its id.
    pub fn add_playback(&mut self, mut playback: Playback) {
        for cue in &mut playback.cues {
            self.settle_entries(&mut cue.effects);
        }
        self.playback_next_id = self.playback_next_id.max(playback.id.saturating_add(1));
        let state = self.states.entry(playback.id).or_default();
        match &playback.master {
            // GRM-05, FX-54: the fader starts at the saved level
            Some(Master::Group(GroupMaster { level, .. }))
            | Some(Master::Size(SizeMaster { level, .. })) => state.level = *level,
            _ => {}
        }
        self.playbacks.insert(playback.id, playback);
    }

    // ---- undo (UNDO, ADR-008) ----------------------------------------------

    pub fn edit_state(&self) -> EditState {
        EditState {
            settings: self.settings.clone(),
            profiles: self.profiles.clone(),
            fixtures: self.fixtures.clone(),
            numbers: self.numbers.clone(),
            playbacks: (self.playbacks.iter())
                .filter(|(id, _)| !hidden(**id))
                .map(|(id, p)| (*id, p.clone()))
                .collect(),
            page_legends: self.page_legends.clone(),
            groups: self.groups.clone(),
            group_grids: self.group_grids.clone(),
            group_legends: self.group_legends.clone(),
            palettes: self.palettes.clone(),
            zones: self.zones.clone(),
            media: self.media.clone(),
            easy: self.easy.clone(),
            nodes: self.nodes.clone(),
            // PAL-36: while editing, the programmer set aside is the operator's.
            programmer: match &self.editing {
                Some(e) => e.set_aside.clone(),
                None => self.programmer.edit_part(),
            },
        }
    }

    /// MED-04: how many edits the engine has had.
    pub fn edits(&self) -> u64 {
        self.edits
    }

    /// MED-04: one more edit (`History::edit` calls it).
    pub fn note_edit(&mut self) {
        self.edits = self.edits.wrapping_add(1);
    }

    /// UNDO-10..12. Infallible: a whole-snapshot swap cannot fail to apply (UNDO-17). PRG-45: an
    /// LTP value the restored programmer no longer holds is let go of as Clear does.
    pub fn restore_edit_state(&mut self, s: EditState) {
        self.note_edit();
        let same_place = |a: &Fixture, b: &Fixture| {
            (a.universe, a.address, &a.profile, &a.mode, a.parked)
                == (b.universe, b.address, &b.profile, &b.mode, b.parked)
        };
        // Old channels of removed or changed fixtures go dark (old profiles still in place).
        let gone: Vec<(UniverseId, u16, u16)> = self
            .fixtures
            .values()
            .filter(|f| !f.parked && s.fixtures.get(&f.id).is_none_or(|n| !same_place(f, n)))
            .filter(|f| !f.is_zone())
            .map(|f| (f.universe, f.address, self.footprint_of(f).unwrap_or(0)))
            .collect();
        for (universe, address, footprint) in gone {
            self.clear_channels(universe, address, footprint);
        }
        self.settings = s.settings;
        let old_profiles = std::mem::replace(&mut self.profiles, s.profiles);
        self.numbers = s.numbers;
        self.page_legends = s.page_legends;
        self.groups = s.groups;
        self.group_grids = s.group_grids;
        self.group_legends = s.group_legends;
        self.palettes = s.palettes;
        self.zones = s.zones;
        self.media = s.media;
        self.easy = s.easy;
        self.media_refresh();
        self.nodes = s.nodes;
        let old_fixtures = std::mem::replace(&mut self.fixtures, s.fixtures);
        let patched = old_fixtures.len() != self.fixtures.len()
            || old_fixtures.iter().any(|(id, o)| {
                self.fixtures
                    .get(id)
                    .is_none_or(|n| (&o.profile, &o.mode) != (&n.profile, &n.mode))
            });
        self.held
            .retain(|item, _| self.fixtures.contains_key(&item.fixture));
        let fixtures: Vec<Fixture> = self.fixtures.values().cloned().collect();
        for f in fixtures {
            if !f.is_zone() {
                self.frames.entry(f.universe).or_default();
            }
            let kept = old_fixtures
                .get(&f.id)
                .is_some_and(|o| (&o.profile, &o.mode) == (&f.profile, &f.mode));
            if !kept && self.init_held(&f).is_err() {
                self.held.remove(&Item::fixture(f.id));
            } else if kept {
                // LIB-25: undoing a profile edit moves the defaults back on the output too.
                let old = old_fixtures
                    .get(&f.id)
                    .and_then(|o| resolve_mode(&old_profiles, o));
                self.refresh_held(f.id, old);
            }
        }
        // Playbacks: removed ones are killed, returned ones start fresh, changed ones keep
        // running and snap to their contents; a group master keeps its current level.
        let mut new = s.playbacks;
        self.states
            .retain(|id, _| new.contains_key(id) || hidden(*id));
        self.restore_origins(&old_profiles, &old_fixtures, &new);
        for pb in new.values_mut() {
            let old = self.playbacks.get(&pb.id);
            match (&mut pb.master, old.and_then(|o| o.master.as_ref())) {
                (Some(Master::Group(m)), Some(Master::Group(o))) => m.level = o.level,
                (Some(Master::Size(m)), Some(Master::Size(o))) => m.level = o.level,
                _ => {}
            }
            let state = self.states.entry(pb.id).or_default();
            match old {
                Some(o) => {
                    state.run.edited |= o != &*pb;
                    if is_list(pb) {
                        state.run.restored(o, pb); // UNDO-21
                    }
                }
                None => match &pb.master {
                    Some(Master::Group(GroupMaster { level, .. }))
                    | Some(Master::Size(SizeMaster { level, .. })) => state.level = *level,
                    _ => {}
                },
            }
        }
        // CUE-70, 73: Unfold is not undone; the raised cues stay, unless the list is gone.
        new.extend((self.playbacks.range(UNFOLD_BASE..)).map(|(id, p)| (*id, p.clone())));
        self.playbacks = new;
        if self
            .unfold
            .is_some_and(|(list, _)| !self.playbacks.contains_key(&list))
        {
            self.leave_unfold();
        }
        if patched {
            self.follow_cue_effects(); // PAT-26: a fixture came, went or changed mode
        }
        match &mut self.editing {
            Some(e) => e.set_aside = s.programmer,
            None => self.swap_programmer_part(s.programmer),
        }
        self.rebuild_zones(); // ZON-01: the members follow the zones and places as they are now
        self.follow_active_group();
    }

    /// UNDO-12, PRG-45: put a saved programmer part back; an LTP value it no longer holds is let
    /// go of as Clear does.
    fn swap_programmer_part(&mut self, part: EditPart) {
        let p = &self.programmer;
        let mut held_before: Vec<(Item, String)> = Vec::new();
        for item in p.touched_items() {
            let values = p.values_of(item).into_iter().flat_map(|a| a.keys());
            let located = p.located_of(item).into_iter().flat_map(|a| a.keys());
            held_before.extend(values.chain(located).map(|n| (item, n.clone())));
        }
        self.programmer.restore_edit_part(part);
        let gone: Vec<Gone> = held_before
            .into_iter()
            .filter(|(i, n)| {
                self.programmer.stored_item(*i, n).is_none()
                    && self.programmer.located_value(*i, n).is_none()
            })
            .filter_map(|(item, name)| {
                let l = self.mode_of(item.fixture)?.item_logical(item.cell, &name)?;
                Some(Gone {
                    item,
                    name,
                    kind: l.kind,
                    default: l.default,
                    value: l.default, // unused: give_up(.., 0.0) never fades
                })
            })
            .collect();
        self.give_up(gone, 0.0);
    }

    // ---- show file (SHW-01..08) --------------------------------------------

    /// SHW-01..06: the show data as a `Show`; live state (faders, GM, programmer, selection,
    /// held values, the wheels' group) is not part of it. Collections come out sorted by id,
    /// only profiles in use are kept (SHW-05), and playback values for fixtures that are no
    /// longer patched are left out, so what is saved loads clean (SHW-07).
    pub fn to_show(&self, meta: Meta) -> Show {
        let s = &self.settings;
        Show {
            schema_version: SCHEMA_VERSION,
            meta,
            settings: ShowSettings {
                faders_per_page: s.faders_per_page,
                handles_per_page: s.handles_per_page,
                ltp_trigger_level: s.ltp_trigger_level,
                wheel_step_normal: s.wheel_step_normal,
                wheel_step_fine: s.wheel_step_fine,
                wheel_step_coarse: s.wheel_step_coarse,
                colour_model: self.colour_model,
                palette_time: s.palette_time,
                palette_overlap: s.palette_overlap,
                record_by: s.record_by,
                cue_record_by: s.cue_record_by,
                cue_delay: s.cue_delay,
                cue_fade_in: s.cue_fade_in,
                cue_fade_out: s.cue_fade_out,
                cue_delay_out: s.cue_delay_out,
                cue_overlap: s.cue_overlap,
                release_mask: s.release_mask.clone(),
                release_time: s.release_time,
                auto_connect: s.auto_connect,
                cue_list_fader: s.cue_list_fader,
                update_mode: s.update_mode,
                handle_buttons: s.handle_buttons.clone(),
                clear_precedence: s.clear_precedence,
                clear_ltp: s.clear_ltp,
                lowlight_level: s.lowlight_level,
                channel_levels: s.channel_levels,
                go_guard: s.go_guard,
                plan_grid: s.plan_grid,
                auto_legend: s.auto_legend,
                swop_shapes: s.swop_shapes,
            },
            profiles: self
                .profiles
                .iter()
                .filter(|(key, _)| self.fixtures().any(|f| &f.profile == *key))
                .map(|(key, profile)| (key.clone(), profile.clone()))
                .collect(),
            patch: ShowPatch {
                next_id: self.next_id,
                fixtures: self.fixtures().cloned().collect(),
            },
            groups: self
                .groups
                .iter()
                .map(|(&id, items)| ShowGroup {
                    id,
                    items: items.clone(),
                    grid: self.group_grids.get(&id).copied(),
                    legend: self.group_legends.get(&id).cloned().unwrap_or_default(),
                })
                .collect(),
            palettes: ShowPalettes {
                next_id: self.palette_next_id,
                palettes: self
                    .palettes
                    .values()
                    .cloned()
                    .map(ShowPalette::Palette)
                    .collect(),
            },
            pages: (1..=PAGES)
                .zip(&self.page_legends)
                .filter(|(_, legend)| !legend.is_empty())
                .map(|(number, legend)| ShowPage {
                    number,
                    legend: legend.clone(),
                })
                .collect(),
            playbacks: ShowPlaybacks {
                next_id: self.playback_next_id,
                playbacks: self
                    .playbacks
                    .values()
                    .filter(|pb| !hidden(pb.id))
                    .map(|pb| {
                        let mut pb = pb.clone();
                        for cue in &mut pb.cues {
                            cue.values
                                .retain(|item, _| self.fixtures.contains_key(&item.fixture));
                            cue.dormant
                                .retain(|item, _| self.fixtures.contains_key(&item.fixture));
                        }
                        pb
                    })
                    .collect(),
            },
            output: ShowOutput {
                next_node_id: self.node_next_id,
                nodes: self.nodes.values().cloned().map(ShowNode::Node).collect(),
            },
            images: self.media_unwritten().into_iter().map(|(_, i)| i).collect(),
            zones: self.zones.clone(),
            media: self.media.clone(),
            media_next_id: self.media_next_id,
            easy: self.easy.clone(),
        }
    }

    /// SHW-24: take the output nodes of `other` (kinds, lines, names, ports, enabled and the
    /// next node id, so ids are never reused) in place of this engine's own.
    pub fn use_output_of(&mut self, other: &Engine) {
        self.nodes = other.nodes.clone();
        self.node_next_id = other.node_next_id;
    }

    /// SHW-19/20: a new engine that keeps, per `keep`, nothing, the patch (profiles, output,
    /// settings) or also the groups and palettes. Playbacks and programmer start empty.
    /// Warnings are those of `from_show`.
    pub fn new_keeping(&self, keep: Keep) -> (Engine, Vec<String>) {
        if keep == Keep::Nothing {
            let mut new = Engine::new(Settings::default());
            new.use_output_of(self); // SHW-24
            return (new, Vec::new());
        }
        let meta = || Meta {
            name: String::new(),
            created: String::new(),
            modified: String::new(),
            app_version: String::new(),
        };
        let blank = Engine::new(Settings::default()).to_show(meta());
        let mine = self.to_show(meta());
        let (groups, palettes) = if keep == Keep::Looks {
            (mine.groups.clone(), mine.palettes.clone())
        } else {
            (blank.groups, blank.palettes)
        };
        let show = Show {
            groups,
            palettes,
            pages: blank.pages,
            playbacks: blank.playbacks,
            easy: EasyView::default(),
            ..mine
        };
        Engine::from_show(&show)
    }

    /// SHW-07: build an engine from a show. Never fails: a profile that does not validate, a
    /// fixture the patch refuses, a group member or playback value without a fixture is left
    /// out with one warning. A fixture left out for another reason takes its references with it
    /// silently; a reference to an id the file never patched gets its own warning.
    pub fn from_show(show: &Show) -> (Engine, Vec<String>) {
        let s = &show.settings;
        let mut engine = Engine::new(Settings {
            ltp_trigger_level: s.ltp_trigger_level,
            faders_per_page: s.faders_per_page,
            handles_per_page: s.handles_per_page,
            wheel_step_normal: s.wheel_step_normal,
            wheel_step_fine: s.wheel_step_fine,
            wheel_step_coarse: s.wheel_step_coarse,
            palette_time: s.palette_time,
            palette_overlap: s.palette_overlap,
            record_by: s.record_by,
            cue_record_by: s.cue_record_by,
            cue_delay: s.cue_delay,
            cue_fade_in: s.cue_fade_in,
            cue_fade_out: s.cue_fade_out,
            cue_delay_out: s.cue_delay_out,
            cue_overlap: s.cue_overlap,
            release_mask: s.release_mask.clone(),
            release_time: s.release_time,
            auto_connect: s.auto_connect,
            cue_list_fader: s.cue_list_fader,
            update_mode: s.update_mode,
            handle_buttons: s.handle_buttons.clone(),
            clear_precedence: s.clear_precedence,
            clear_ltp: s.clear_ltp,
            lowlight_level: s.lowlight_level,
            channel_levels: s.channel_levels,
            go_guard: s.go_guard,
            plan_grid: s.plan_grid,
            auto_legend: s.auto_legend,
            swop_shapes: s.swop_shapes,
        });
        engine.colour_model = s.colour_model;
        let mut warnings = Vec::new();
        // PRG-42: a lowlight level out of range is left at its default.
        if !(0.0..=1.0).contains(&s.lowlight_level) {
            engine.settings.lowlight_level = default_lowlight();
            warnings.push(format!(
                "lowlight_level {} is out of range, set to {}",
                s.lowlight_level,
                default_lowlight()
            ));
        }
        // CUE-68: a guard out of range is left at its default.
        if !(0.0..=MAX_GO_GUARD).contains(&s.go_guard) {
            engine.settings.go_guard = DEFAULT_GO_GUARD;
            warnings.push(format!(
                "go_guard {} is out of range, set to {DEFAULT_GO_GUARD}",
                s.go_guard
            ));
        }
        // PLN-02: a plan grid out of range is left at its default.
        if !(0.05..=5.0).contains(&s.plan_grid) {
            engine.settings.plan_grid = DEFAULT_PLAN_GRID;
            warnings.push(format!(
                "plan_grid {} is out of range, set to {DEFAULT_PLAN_GRID}",
                s.plan_grid
            ));
        }
        // CUE-39: a button a kind cannot have becomes the kind's BestPractice button.
        if let HandleButtons::Custom(pairs) = &mut engine.settings.handle_buttons {
            for (kind, pair) in pairs {
                let mut fixed = false;
                for (button, best) in pair.iter_mut().zip(kind.best_practice()) {
                    if !kind.allows(*button) {
                        (*button, fixed) = (best, true);
                    }
                }
                if fixed {
                    warnings.push(format!(
                        "handle_buttons: a button {kind:?} cannot have is set to its best practice"
                    ));
                }
            }
        }
        let mut invalid = BTreeSet::new();
        for (key, profile) in &show.profiles {
            if let Err(e) = engine.add_profile(key.clone(), profile.clone()) {
                warnings.push(format!("profile '{key}' left out with its fixtures: {e}"));
                invalid.insert(key.as_str());
            }
        }
        let mut fixtures: Vec<&Fixture> = show.patch.fixtures.iter().collect();
        fixtures.sort_by_key(|f| f.id);
        let in_file: BTreeSet<FixtureId> = fixtures.iter().map(|f| f.id).collect();
        for f in fixtures {
            if invalid.contains(f.profile.as_str()) {
                continue;
            }
            let mut f = f.clone();
            // PLN-01: a place out of range is left out, the fixture loads unplaced.
            if let Some(p) = f.place {
                match Self::valid_place(p) {
                    Ok(p) => f.place = Some(p),
                    Err(e) => {
                        warnings.push(format!("fixture {}: place left out, {e}", f.id));
                        f.place = None;
                    }
                }
            }
            let id = f.id;
            if let Err(e) = engine.patch(f) {
                warnings.push(format!("fixture {id} left out: {e}"));
            }
        }
        engine.next_id = engine.next_id.max(show.patch.next_id);
        engine.load_zones(show, &mut warnings); // SHW-43, ZON-08: their fixtures come first
        for group in &show.groups {
            let mut members = Vec::new();
            for &item in &group.items {
                let id = item.fixture;
                if engine.fixtures.contains_key(&id) {
                    members.push(item);
                } else if !in_file.contains(&id) {
                    warnings.push(format!(
                        "group {}: fixture {id} is not in the patch, left out",
                        group.id
                    ));
                }
            }
            engine.groups.insert(group.id, members);
            match group.grid.map(|g| g.validate().map(|()| g)) {
                Some(Ok(grid)) => {
                    engine.group_grids.insert(group.id, grid);
                }
                Some(Err(e)) => warnings.push(format!("group {}: grid left out, {e}", group.id)),
                None => {}
            }
            if !group.legend.is_empty() {
                match check_legend(&group.legend) {
                    Ok(()) => {
                        engine.group_legends.insert(group.id, group.legend.clone());
                    }
                    Err(e) => warnings.push(format!("group {}: legend left out, {e}", group.id)),
                }
            }
        }
        for entry in &show.palettes.palettes {
            let mut palette = match entry {
                ShowPalette::Palette(p) => p.clone(),
                ShowPalette::Unreadable(v) => {
                    warnings.push(format!("palette entry left out, not readable: {v}"));
                    continue;
                }
            };
            palette.fixtures.retain(|item, _| {
                let id = item.fixture;
                let keep = engine.fixtures.contains_key(&id);
                if !keep && !in_file.contains(&id) {
                    warnings.push(format!(
                        "palette {}: fixture {id} is not in the patch, its values are left out",
                        palette.number
                    ));
                }
                keep
            });
            // PAT-26: like cue effects, members that are not patched are left out.
            effect::Entry::retire(&mut palette.effects, |m| {
                !engine.fixtures.contains_key(&m.fixture)
            });
            let number = palette.number;
            if let Err(e) = engine.add_palette(palette) {
                warnings.push(format!("palette {number} left out: {e}"));
            }
        }
        engine.palette_next_id = engine.palette_next_id.max(show.palettes.next_id);
        engine.load_images(show, &mut warnings);
        engine.rebuild_zones(); // the images and palettes are there now
        engine.nodes.clear();
        for entry in &show.output.nodes {
            let node = match entry {
                ShowNode::Node(node) => node,
                ShowNode::Unreadable(v) => {
                    warnings.push(format!("output node left out, not readable: {v}"));
                    continue;
                }
            };
            if engine.nodes.contains_key(&node.id) {
                warnings.push(format!(
                    "output node {} left out: the id is already used",
                    node.id
                ));
            } else if let Err(e) = output::check(node, engine.nodes.values()) {
                warnings.push(format!("output node {} left out: {e}", node.id));
            } else {
                engine.nodes.insert(node.id, node.clone());
            }
        }
        let highest = engine
            .nodes
            .keys()
            .next_back()
            .map_or(1, |id| id.saturating_add(1));
        engine.node_next_id = show.output.next_node_id.max(highest);
        for page in &show.pages {
            if let Err(e) = engine.set_page_legend(page.number, &page.legend) {
                warnings.push(format!("page {} legend left out: {e}", page.number));
            }
        }
        for playback in &show.playbacks.playbacks {
            if let Some(playback) = engine.lenient_playback(playback, &in_file, &mut warnings) {
                engine.add_playback(playback);
            }
        }
        engine.playback_next_id = engine.playback_next_id.max(show.playbacks.next_id);
        // TML-04: they name playbacks, so after all of those are in.
        engine.check_timelines(&mut warnings);
        // EZY-01: a tile whose playback the file lacks is left out, with one warning.
        engine.easy = show.easy.clone();
        let mut dropped = 0;
        for section in &mut engine.easy.sections {
            let before = section.tiles.len();
            section.tiles.retain(|t| match t.kind {
                TileKind::Unknown => false,
                TileKind::GrandMaster | TileKind::Blackout => true,
                _ => t
                    .playback
                    .is_some_and(|id| engine.playbacks.contains_key(&id)),
            });
            dropped += before - section.tiles.len();
        }
        if dropped > 0 {
            warnings.push(format!(
                "Easy view: {dropped} tile(s) left out, playback missing"
            ));
        }
        engine.parking_changed();
        engine.notice_holding_masters();
        (engine, warnings)
    }

    /// PBK-44: a playback of a show file as the engine takes it: left out (`None`) for an id or
    /// home handle an earlier one holds or a handle outside the pages; an option or time out of
    /// range at its default, a second `Locked` on a slot `Unlocked`, cue values for a fixture
    /// that is not patched or a palette that does not exist as in SHW-07 and PAL-24; one
    /// warning for each.
    fn lenient_playback(
        &self,
        playback: &Playback,
        in_file: &BTreeSet<FixtureId>,
        warnings: &mut Vec<String>,
    ) -> Option<Playback> {
        let Playback { id, page, slot, .. } = *playback;
        if self.playbacks.contains_key(&id) {
            warnings.push(format!("playback {id} left out: the id is already used"));
            return None;
        }
        if !(1..=PAGES).contains(&page) || slot == 0 {
            warnings.push(format!(
                "playback {id} left out: handle {page}.{slot} does not exist"
            ));
            return None;
        }
        if let Some(other) = self
            .playbacks
            .values()
            .find(|p| (p.page, p.slot) == (page, slot))
        {
            warnings.push(format!(
                "playback {id} left out: handle {page}.{slot} is used by playback {}",
                other.id
            ));
            return None;
        }
        let mut playback = playback.clone();
        for cue in &mut playback.cues {
            // Like cue values (SHW-07): members that are not patched are left out.
            cue.effects.retain_mut(|e| {
                e.drop_members(|m| !self.fixtures.contains_key(&m.fixture));
                !e.members.is_empty()
            });
        }
        if playback
            .release_time
            .is_some_and(|t| check_time(t).is_err())
        {
            warnings.push(format!(
                "playback {id}: release time is out of range, set to the global one"
            ));
            playback.release_time = None;
        }
        if playback.group.is_some_and(|g| !(1..=99).contains(&g)) {
            warnings.push(format!("playback {id}: group is out of range, set to none"));
            playback.group = None;
        }
        if playback.paging == Paging::Locked
            && self
                .playbacks
                .values()
                .any(|p| p.slot == slot && p.paging == Paging::Locked)
        {
            warnings.push(format!(
                "playback {id}: slot {slot} already holds a Locked playback, loaded Unlocked"
            ));
            playback.paging = Paging::Unlocked;
        }
        let master_kind = match playback.kind {
            PlaybackKind::BpmMaster => Some(MasterKind::Bpm),
            PlaybackKind::RateMaster => Some(MasterKind::Rate),
            PlaybackKind::SizeMaster => Some(MasterKind::Size),
            _ => None,
        };
        if playback.kind == PlaybackKind::GroupMaster {
            // GRM-14: a missing group is kept (it masters nothing), anything out of range gets
            // its default, cues are dropped; one warning each.
            let Some(Master::Group(mut m)) = playback.master.take() else {
                warnings.push(format!(
                    "playback {id} left out: it is a master without its options"
                ));
                return None;
            };
            if !self.groups.contains_key(&m.group) {
                warnings.push(format!(
                    "playback {id}: group {} is not in the show, the master masters nothing",
                    m.group
                ));
            }
            if m.mode == GroupMode::Unknown {
                warnings.push(format!(
                    "playback {id}: unknown group master mode, set to Scale"
                ));
                m.mode = GroupMode::Scale;
            }
            if !(0.0..=1.0).contains(&m.level) {
                m.level = GroupMaster::neutral_level(m.mode);
                warnings.push(format!(
                    "playback {id}: group master level is out of range, set to {}",
                    m.level
                ));
            }
            if !GROUP_SCALES.contains(&m.scale) {
                m.scale = 100;
                warnings.push(format!(
                    "playback {id}: group master scale is out of range, set to 100"
                ));
            }
            playback.master = Some(Master::Group(m));
            if !playback.cues.is_empty() {
                warnings.push(format!("playback {id}: a master has no cues, left out"));
                playback.cues.clear();
            }
        } else {
            match (master_kind, playback.master.take()) {
                (None, None) => {}
                (None, Some(_)) => {
                    warnings.push(format!(
                        "playback {id}: only a master has master options, left out"
                    ));
                }
                (Some(kind), Some(mut master)) if master.kind() == Some(kind) => {
                    let number = master.number();
                    if let Err(e) = kind.check_number(number) {
                        warnings.push(format!("playback {id} left out: {e}"));
                        return None;
                    }
                    if self.master_in_use(kind, number) {
                        warnings.push(format!(
                            "playback {id} left out: {master} is already used by an earlier master"
                        ));
                        return None;
                    }
                    if master.check().is_err() {
                        warnings.push(format!(
                            "playback {id}: master options are out of range, set to their defaults"
                        ));
                        master = Master::new(kind, number);
                    }
                    playback.master = Some(master);
                    if !playback.cues.is_empty() {
                        warnings.push(format!("playback {id}: a master has no cues, left out"));
                        playback.cues.clear();
                    }
                }
                (Some(_), _) => {
                    warnings.push(format!(
                        "playback {id} left out: it is a master without its options"
                    ));
                    return None;
                }
            }
        }
        if playback.kind == PlaybackKind::Timeline {
            if playback.timeline.is_none() {
                warnings.push(format!(
                    "playback {id} left out: it is a timeline without its options"
                ));
                return None;
            }
            playback.cues.clear(); // TML-01: a timeline has no cues
        } else if playback.timeline.take().is_some() {
            warnings.push(format!(
                "playback {id}: only a timeline has timeline options, left out"
            ));
        }
        if playback.chase.check().is_err() {
            warnings.push(format!(
                "playback {id}: chase options are out of range, set to their defaults"
            ));
            playback.chase = ChaseOptions::default();
        }
        let mut position = 0;
        let mut seen = BTreeSet::new();
        playback.cues.retain(|cue| {
            position += 1;
            let keep = cue.number.is_valid() && seen.insert(cue.number);
            if !keep {
                warnings.push(format!(
                    "playback {id}: cue {position} left out, its number is out of range or used before"
                ));
            }
            keep
        });
        playback.cues.sort_by_key(|cue| cue.number);
        for cue in &mut playback.cues {
            if check_link(&cue.link).is_err() {
                warnings.push(format!(
                    "playback {id}: Q{} link is out of range, set to Wait",
                    cue.number
                ));
                cue.link = Link::Wait;
            }
            if check_group_times(&cue.group_times).is_err() {
                warnings.push(format!(
                    "playback {id}: Q{} group times are out of range, left out",
                    cue.number
                ));
                cue.group_times.clear();
            }
            for (name, value, max, default) in [
                ("delay", &mut cue.delay, 600.0, 0.0),
                ("fade in", &mut cue.fade_in, 600.0, 0.0),
                ("overlap", &mut cue.overlap, 100.0, 100.0),
            ] {
                if !(0.0..=max).contains(value) {
                    warnings.push(format!(
                        "playback {id}: {name} {value} is out of range, set to {default}"
                    ));
                    *value = default;
                }
            }
            // CUE-56, 58: an out-of-range out time becomes As In.
            for (name, value) in [
                ("fade out", &mut cue.fade_out),
                ("delay out", &mut cue.delay_out),
            ] {
                if let Some(v) = value.filter(|v| !(0.0..=600.0).contains(v)) {
                    warnings.push(format!(
                        "playback {id}: {name} {v} is out of range, set to As In"
                    ));
                    *value = None;
                }
            }
            for values in [&mut cue.values, &mut cue.dormant] {
                // CUE-61: what is off is left out and checked alike.
                values.retain(|item, _| {
                    let fixture = item.fixture;
                    let keep = self.fixtures.contains_key(&fixture);
                    if !keep && !in_file.contains(&fixture) {
                        warnings.push(format!(
                            "playback {id}: fixture {fixture} is not in the patch, its values are left out"
                        ));
                    }
                    keep
                });
            }
            for stored in (cue.values.values_mut().chain(cue.dormant.values_mut()))
                .flat_map(|a| a.values_mut())
            {
                if let Stored::Reference(r) = *stored {
                    if !self.palettes.contains_key(&r.palette) {
                        warnings.push(format!(
                            "playback {id}: palette {} does not exist, its value is kept",
                            r.palette
                        ));
                        *stored = Stored::Value(r.value);
                    }
                }
            }
        }
        Some(playback)
    }

    // ---- actions ---------------------------------------------------------

    /// Move a playback fader. The playback fires when the effective level rises above 0 and its
    /// LTP values trigger at the trigger point (PBK, Definitions); it is killed by the next tick
    /// once its kill point is reached (PBK-19). Every time counts from that tick (PBK, Timing),
    /// so `_now` is not needed. A master never fires (CUE-37): its level is read when asked.
    pub fn set_fader(
        &mut self,
        id: PlaybackId,
        level: f32,
        _now: Timestamp,
    ) -> Result<(), CoreError> {
        if !(0.0..=1.0).contains(&level) || level.is_nan() {
            return Err(CoreError::InvalidLevel(level));
        }
        let master = self.playbacks.get(&id).is_some_and(|p| p.kind.is_master());
        self.live_state(id)?;
        self.timeline_hand(id); // TML-10
        let state = self.live_state(id)?;
        state.level = level;
        if master {
            state.fader_moved = true; // CUE-35: the fader's tempo counts again
        } else {
            self.settle(id);
        }
        // GRM-05, 11: an enabled group master saves the fader; a disabled one is locked.
        match (self.playbacks.get_mut(&id)).and_then(|p| p.master.as_mut()) {
            Some(Master::Group(m)) if m.enabled => m.level = level,
            Some(Master::Size(m)) => m.level = level, // FX-54: no enabled flag
            _ => {}
        }
        Ok(())
    }

    /// PBK-26: Flash held (`on`) or released. Pressing it fires the playback at full.
    pub fn set_flash(
        &mut self,
        id: PlaybackId,
        on: bool,
        _now: Timestamp,
    ) -> Result<(), CoreError> {
        self.not_a_master(id, on)?;
        self.live_state(id)?;
        self.timeline_hand(id); // TML-10
        let state = self.live_state(id)?;
        state.flash = on;
        state.blocked &= !on; // a press is a deliberate fire
        self.settle(id);
        Ok(())
    }

    /// PBK-27: Swop held or released; the later of two held Swops wins.
    pub fn set_swop(&mut self, id: PlaybackId, on: bool, _now: Timestamp) -> Result<(), CoreError> {
        self.not_a_master(id, on)?;
        self.live_state(id)?;
        self.timeline_hand(id); // TML-10
        self.activation_seq = self.activation_seq.saturating_add(1);
        let seq = self.activation_seq;
        let state = self.live_state(id)?;
        state.swop = on;
        state.blocked &= !on;
        if on {
            state.swop_seq = seq;
        }
        self.settle(id);
        Ok(())
    }

    /// PBK-28: latch Flash on, or off again (the engine toggles; arming Latch is the UI's).
    pub fn latch_flash(&mut self, id: PlaybackId, _now: Timestamp) -> Result<(), CoreError> {
        let latches = !self.states.get(&id).is_some_and(|s| s.latched);
        self.not_a_master(id, latches)?;
        self.live_state(id)?;
        self.timeline_hand(id); // TML-10
        let state = self.live_state(id)?;
        state.latched = !state.latched;
        state.blocked &= !state.latched;
        self.settle(id);
        Ok(())
    }

    /// PBK-22, 23, 47: kill the playback at once, ignoring `fade_out` and the kill point, and
    /// release every LTP attribute it holds over its release time; each HTP attribute it
    /// outputs falls to 0 over the same time. A fader still up has to go to 0 before it fires
    /// again. An inactive playback is left alone.
    pub fn release_playback(&mut self, id: PlaybackId, now: Timestamp) -> Result<(), CoreError> {
        self.live_state(id)?;
        // TML-06: a timeline's Release ends it, on or off; TML-10: for a driven playback it is a hand.
        if self
            .playbacks
            .get(&id)
            .is_some_and(|p| p.kind == PlaybackKind::Timeline)
        {
            self.timeline_start.remove(&id);
            if self.timeline.as_ref().is_some_and(|t| t.id == id) {
                self.timeline_release(now);
            }
            return Ok(());
        }
        self.timeline_hand(id);
        self.release_inner(id, now);
        Ok(())
    }

    fn release_inner(&mut self, id: PlaybackId, now: Timestamp) {
        self.let_go(&[id], now);
    }

    /// PBK-52: release several playbacks at one moment. FX-108: all their falls are worked out before the first
    /// goes, so each is judged with the effects of the others.
    fn let_go(&mut self, ids: &[PlaybackId], now: Timestamp) {
        if ids.is_empty() {
            return;
        }
        let any = self.any_active(ids);
        let mut falls = self.release_falls(ids, now);
        for &id in ids {
            self.release_now(id, falls.remove(&id), true, now);
        }
        if any {
            self.judge_at(now);
        }
    }

    fn any_active(&self, ids: &[PlaybackId]) -> bool {
        let active = |id| self.states.get(id).is_some_and(PlaybackState::is_active);
        ids.iter().any(active)
    }

    /// The falls of a Release of `ids`, each with its own release time.
    fn release_falls(
        &mut self,
        ids: &[PlaybackId],
        now: Timestamp,
    ) -> BTreeMap<PlaybackId, Release> {
        let going: Vec<(PlaybackId, Option<f32>)> = (ids.iter())
            .map(|&id| {
                let own = self.playbacks.get(&id).and_then(|p| p.release_time);
                (id, Some(own.unwrap_or(self.settings.release_time)))
            })
            .collect();
        self.falls_of(&going, now)
    }

    /// One playback goes, with the fall `falls_of` worked out for it (`None`: it has none).
    fn release_now(&mut self, id: PlaybackId, fall: Option<Release>, all: bool, now: Timestamp) {
        if let Some(gone) = &mut self.gone {
            if let Some(state) = self.states.get(&id).filter(|s| s.is_active()) {
                let was = WasOn {
                    state: state.clone(),
                    fx: self.cue_fx.get(&id).cloned(),
                    duration: fall.as_ref().map(|f| f.duration),
                    fell: fall.as_ref().is_some_and(|f| !f.entries.is_empty()),
                };
                gone.insert(id, was);
            }
        }
        let mut dips = Vec::new();
        if let Some(fall) = fall {
            // FX-108: the dips leave the runs.
            dips = self.take_dips(id, fall.duration, now);
            if let Some(state) = (self.states.get_mut(&id)).filter(|_| !fall.entries.is_empty()) {
                state.falls.push(fall);
            }
        }
        self.kill_playback(id, all, None);
        self.keep_dips(id, dips, now);
    }

    /// PBK-52: release every active playback in the scope, each as its own Release. Masters are
    /// left alone. A page shows what `playback_at` finds on its slots (locks included).
    pub fn release_scope(
        &mut self,
        scope: crate::playback::ReleaseScope,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        use crate::playback::ReleaseScope::{All, OtherPages, Page};
        if let Page { page } | OtherPages { page } = scope {
            if !(1..=PAGES).contains(&page) {
                return Err(CoreError::InvalidPage(page));
            }
        }
        let shown = |e: &Self, id: PlaybackId, page: u16| {
            (1..=e.settings.faders_per_page).any(|s| e.playback_at(page, s, true) == Some(id))
        };
        let ids: Vec<PlaybackId> = (self.playbacks.values())
            .filter(|p| p.master.is_none())
            .filter(|p| self.states.get(&p.id).is_some_and(|s| s.is_active()))
            .filter(|p| match scope {
                All => true,
                Page { page } => shown(self, p.id, page),
                OtherPages { page } => !shown(self, p.id, page),
            })
            .map(|p| p.id)
            .collect();
        // FX-108: what goes, the playbacks a released timeline drives included.
        let timeline = |e: &Self, id| e.timeline.as_ref().is_some_and(|t| t.id == id);
        let mut going = ids.clone();
        if let Some(run) = self.timeline.as_ref().filter(|r| ids.contains(&r.id)) {
            going.extend(run.driven().filter(|d| !ids.contains(d)));
        }
        // TML-10: the hands on what goes before its timeline, ahead of the falls: they move the masters.
        for &id in &ids {
            if timeline(self, id) {
                break;
            }
            self.timeline_hand(id);
        }
        going.retain(|&id| !timeline(self, id));
        let mut falls = self.release_falls(&going, now);
        // CUE-72: the sources of unfolded cues are released too, though no command names them.
        for &id in &ids {
            if timeline(self, id) {
                // TML-06: the song and what it drives
                if let Some(run) = self.timeline.take() {
                    self.timeline_release_with(run, now, None, &mut falls);
                }
                continue;
            }
            self.release_now(id, falls.remove(&id), true, now);
        }
        if !ids.is_empty() {
            self.judge_at(now);
        }
        let text = match (ids.len(), scope) {
            (0, _) => "Nothing to release".to_string(),
            (n, scope) => {
                let what = match scope {
                    All => "Release all".to_string(),
                    Page { page } => format!("Release page {page}"),
                    OtherPages { page } => format!("Release all but page {page}"),
                };
                format!("{what}: {n} playback{}", if n == 1 { "" } else { "s" })
            }
        };
        self.notices.push(text);
        Ok(())
    }

    /// PBK-47, PBK-25: before a Release or a group kill takes playbacks out, the HTP levels each outputs now
    /// (master included), which `merge_attribute` lets fall to 0 in its `duration`, counted from the next tick.
    /// `going` are all that go at this moment; one without a duration gets no fall (nor do its dips) but its
    /// effects still count as going. FX-108: each from the level on stage. The falls already running start anew
    /// from there too. What was let go since the last tick goes along: it is put back as it was for the
    /// calculation, and its own fall is worked out anew.
    fn falls_of(
        &mut self,
        going: &[(PlaybackId, Option<f32>)],
        now: Timestamp,
    ) -> BTreeMap<PlaybackId, Release> {
        let active = |id: &PlaybackId| self.states.get(id).is_some_and(PlaybackState::is_active);
        let going: Vec<_> = going.iter().copied().filter(|g| active(&g.0)).collect();
        let mut ids: Vec<PlaybackId> = going.iter().map(|g| g.0).collect();
        if ids.is_empty() {
            return BTreeMap::new();
        }
        let mut gone = self.gone.take();
        // FX-108: `None` during a tick, where no activation is ignored.
        let on_stage = gone.is_some().then_some(self.tick_seq);
        // (playback, fall time, place of its fall, its own state and effects, kept aside)
        let mut back = Vec::new();
        for (&id, was) in gone.iter().flatten() {
            if ids.contains(&id) || !self.playbacks.contains_key(&id) {
                continue;
            }
            let Some(state) = self.states.get_mut(&id).filter(|s| !s.is_active()) else {
                continue;
            };
            let mut before = was.state.clone();
            before.falls = state.falls.clone();
            // The fall it got then, if any, is the last that has not started; an empty one shows its dips and stays.
            let got = |f: &Release| f.start.is_none() && !f.entries.is_empty();
            let at = before.falls.iter().rposition(got);
            if let Some(at) = at.filter(|_| was.fell) {
                before.falls.remove(at);
            }
            let at = at.unwrap_or(before.falls.len());
            let own = std::mem::replace(state, before);
            let own_fx = match &was.fx {
                Some(fx) => self.cue_fx.insert(id, fx.clone()),
                None => self.cue_fx.remove(&id),
            };
            back.push((id, was.duration, at, own, own_fx));
        }
        ids.extend(back.iter().map(|b| b.0));
        self.run_clocks_to(&ids, now);
        // What goes, and what may dip or cover it (a list's fades are read at `now` as they are).
        let others = (self.states.iter())
            .filter(|(id, s)| s.is_active() && !self.playbacks.get(id).is_some_and(is_list));
        let at: Vec<PlaybackId> = (ids.iter().copied())
            .chain(others.map(|(id, _)| *id))
            .collect();
        self.looks_to(&at, now);
        let (falls, anew, lowered) = {
            let none = Programmer::default();
            let cx = self.letting_go(&ids, &none, on_stage, now);
            let falls: BTreeMap<PlaybackId, Release> = (going.iter())
                .filter_map(|&(id, duration)| Some((id, cx.fall_of(id, duration?)?)))
                .collect();
            let anew: Vec<Option<Release>> = (back.iter()).map(|b| cx.fall_of(b.0, b.1?)).collect();
            (falls, anew, cx.lowered())
        };
        for (id, n, fall) in lowered {
            if let Some(slot) = self.states.get_mut(&id).and_then(|s| s.falls.get_mut(n)) {
                *slot = fall;
            }
        }
        for ((id, _, at, mut own, own_fx), fall) in back.into_iter().zip(anew) {
            let Some(state) = self.states.get_mut(&id) else {
                continue;
            };
            own.falls = std::mem::take(&mut state.falls);
            let fall = fall.filter(|f| !f.entries.is_empty());
            if let Some(was) = gone.as_mut().and_then(|g| g.get_mut(&id)) {
                was.fell = fall.is_some();
            }
            if let Some(fall) = fall {
                own.falls.insert(at.min(own.falls.len()), fall);
            }
            *state = own;
            match own_fx {
                Some(fx) => self.cue_fx.insert(id, fx),
                None => self.cue_fx.remove(&id),
            };
        }
        self.gone = gone;
        falls
    }

    fn letting_go<'a>(
        &'a self,
        going: &'a [PlaybackId],
        none: &'a Programmer,
        on_stage: Option<u64>,
        now: Timestamp,
    ) -> LetGo<'a> {
        // Without effects, a Swop or a difference in priority, what a lamp without cells shows of a playback is
        // its own level: nothing to merge (a timeline jump releases many, TML-09).
        let mut priorities = (self.states.iter())
            .filter(|(_, s)| s.is_active() || !s.falls.is_empty())
            .filter_map(|(id, _)| self.playbacks.get(id).map(|p| p.priority));
        let first = priorities.next();
        let plain = self.swop_owner.is_none()
            && (self.cue_fx.values()).all(|f| f.runs.is_empty() && f.falling.is_empty())
            && priorities.all(|p| Some(p) == first);
        LetGo {
            engine: self,
            sources: MergeSources {
                playbacks: &self.playbacks,
                states: &self.states,
                programmer: none,
                palettes: &self.palettes,
                swop_owner: self.swop_owner,
                only: None,
                above: [0.0; 5],
                no_falls: false,
            },
            effects: EffectSources {
                programmer: &[],
                live: &self.effect_live,
                programmer_activated: 0,
                palettes: &self.palettes,
                playbacks: &self.playbacks,
                states: &self.states,
                cue_fx: &self.cue_fx,
                swop_owner: self.swop_owner,
                swop_shapes: self.settings.swop_shapes,
                size_factors: self.size_factors(),
                only: Some(going),
                on_stage,
            },
            cells: std::cell::OnceCell::new(),
            plain,
            now,
        }
    }

    /// FX-108: "on stage at that moment": before a release reads the effects, their clocks run on
    /// to `now`: all intensity effects of what goes, the dips and shapes of the others.
    fn run_clocks_to(&mut self, going: &[PlaybackId], now: Timestamp) {
        let mut fx = std::mem::take(&mut self.cue_fx);
        for (pid, f) in fx.iter_mut() {
            let owner = self.playbacks.get(pid);
            let state = self.states.get(pid);
            let level = state.map_or(0.0, PlaybackState::effective_level);
            let own = going.contains(pid);
            for r in f.runs.iter_mut().filter(|r| now > r.last) {
                let intensity = r.htp_only || r.entry.attributes.iter().any(|a| a == DIMMER);
                let absolute = || pointed(&self.palettes, &r.entry).mode == effect::Mode::Absolute;
                if intensity && (own || absolute()) {
                    self.advance_run(r, owner, level, now);
                }
            }
            let again = state.is_some_and(PlaybackState::is_active);
            for fall in f.falling.iter_mut().filter(|f| now > f.run.last) {
                let level = if again { level } else { fall.level };
                self.advance_run(&mut fall.run, owner, level, now);
            }
        }
        self.cue_fx = fx;
    }

    /// FX-108, ENG-30: "at that moment" for what `ids` show and cover: a memory's master as a tick at `now` has it,
    /// and a list on the step it is on then, not as the last tick left them.
    fn looks_to(&mut self, ids: &[PlaybackId], now: Timestamp) {
        for &id in ids {
            let chase = self.playbacks.get(&id).map(|p| &p.chase);
            let bpm = chase.map_or(0.0, |c| self.chase_bpm(c));
            let (Some(state), Some(p)) = (self.states.get_mut(&id), self.playbacks.get(&id)) else {
                continue;
            };
            if !state.is_active() || state.over.is_some() || p.kind == PlaybackKind::Timeline {
                continue;
            }
            let holding = state.flash || state.swop || state.latched;
            if is_list(p) {
                if holding {
                    state.master = state.effective_level();
                }
                let shapes = own_shapes(self.cue_fx.get(&id), state.activated, now);
                let mut cx = Ctx {
                    playback: p,
                    from: &mut state.from,
                    env: Env {
                        fixtures: &self.fixtures,
                        profiles: &self.profiles,
                        palettes: &self.palettes,
                        held: &self.held,
                        covers: &self.covers,
                        shapes: &shapes,
                    },
                    seq: &mut self.activation_seq,
                    now,
                    bpm,
                };
                // Not twice at one time: a chase would count the step twice.
                if self.last_tick != Some(now) {
                    state.run.tick(&mut cx);
                }
                continue;
            }
            let times = p.times();
            let coming = p.fader_mode != FaderMode::Mode2 && !state.faded_in && state.came_in < 1.0;
            if holding || p.fader_mode == FaderMode::Mode2 {
                state.came_in = 1.0;
            } else if coming {
                let since = now - state.fired_at.unwrap_or(now);
                state.came_in = fade_progress(since as f32 - times.delay, times.fade_in);
            }
            let target = state.effective_level() * state.came_in;
            if let Some((since, from)) = state.fall.filter(|_| times.fade_out > 0.0) {
                state.master = target.max(from - (now - since) as f32 / times.fade_out);
            } else if holding || coming {
                state.master = target;
            }
        }
    }

    /// FX-108: move the dips of a playback that is about to go into falls of `duration`; the
    /// falls it already had come along. After a timeline jump effects start at their beginning
    /// (TML-09), so there is no run to take then.
    fn take_dips(&mut self, id: PlaybackId, duration: f32, now: Timestamp) -> Vec<DipFall> {
        let (Some(state), Some(fx)) = (self.states.get(&id), self.cue_fx.get_mut(&id)) else {
            return Vec::new();
        };
        let mut falling = std::mem::take(&mut fx.falling);
        let (dips, rest): (Vec<Run>, Vec<Run>) = std::mem::take(&mut fx.runs)
            .into_iter()
            .partition(|r| is_dip(&self.palettes, &r.entry, r.htp_only));
        fx.runs = rest;
        for mut run in dips {
            let mut m = state.out_master() * run.weight(now);
            // Released twice: the deeper one counts, the older ramp is dropped.
            falling.retain(|old| {
                let e = &old.run.entry;
                let same = e.shape == run.entry.shape
                    && e.attributes == run.entry.attributes
                    && e.steps == run.entry.steps
                    && e.members == run.entry.members;
                if same {
                    m = m.max(old.depth(now));
                }
                !same
            });
            (run.ramp, run.leaving) = (None, false);
            if m > 0.0 {
                falling.push(DipFall {
                    run,
                    m,
                    start: None,
                    duration,
                    level: state.effective_level(),
                    activated: fx.activated,
                });
            }
        }
        falling
    }

    /// FX-108: the falls of `take_dips` go on after the kill. An empty `Release` shows the
    /// playback as releasing while they do.
    fn keep_dips(&mut self, id: PlaybackId, falling: Vec<DipFall>, now: Timestamp) {
        let left = |f: &DipFall| f.duration - f.start.map_or(0.0, |s| (now - s) as f32);
        let Some(longest) = falling.iter().map(left).reduce(f32::max) else {
            return;
        };
        self.cue_fx.entry(id).or_default().falling = falling;
        if let Some(state) = self.states.get_mut(&id) {
            state.falls.push(Release {
                start: None,
                duration: longest.max(0.0),
                entries: BTreeMap::new(),
                under: BTreeMap::new(),
                cells: BTreeMap::new(),
            });
        }
    }

    /// CUE-10..12, 18, 19, 27, 32: Go, Back, Stop, Go to cue, Set next or Release on a cue list or
    /// a chase; `None` is the connected list. Go and Go to cue fire a list that is off at once
    /// (even at fader 0);
    /// the others only record what to do and the next tick performs it. A refused action changes
    /// nothing (CUE-49).
    pub fn cuelist(
        &mut self,
        id: Option<PlaybackId>,
        action: ListAction,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        let id = match id {
            Some(id) => id,
            None => self.connected().ok_or(CoreError::NoCueListConnected)?,
        };
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        if playback.kind == PlaybackKind::Timeline {
            return self.timeline_action(id, action, now); // TML-13
        }
        if !is_list(playback) {
            return Err(CoreError::NotACueList(id));
        }
        let idle = ListRun::default();
        let run = self.states.get(&id).map_or(&idle, |s| &s.run);
        let cue_name = |n: CueNumber| match playback.cues.iter().find(|c| c.number == n) {
            Some(c) if !c.legend.is_empty() => format!("Q{n} {}", c.legend),
            _ => format!("Q{n}"),
        };
        let list_name = || match playback.legend.as_str() {
            "" => format!("{}.{}", playback.page, playback.slot),
            legend => legend.to_string(),
        };
        let name = |current: Option<CueNumber>| current.map_or_else(list_name, cue_name);
        // CUE-66: Go and Back on a running Forward or Backward chase step in the new direction.
        // Go on a Forward chase keeps its CUE-32 path, so a step set with Set next still counts.
        let forward = matches!(action, ListAction::Go);
        let turns = matches!(action, ListAction::Go | ListAction::Back)
            && playback.kind == PlaybackKind::Chase
            && match playback.chase.direction {
                Direction::Forward => !forward,
                Direction::Backward => true,
                _ => false,
            }
            && !run.paused()
            && run.current.is_some()
            // CUE-80: Go on an ended round starts a new one instead of turning the chase (Go only).
            && (!forward || run.next.is_some())
            && self.states.get(&id).is_some_and(|s| s.is_active());
        let turn_to = turns.then(|| run.step_by(playback, forward));
        match action {
            ListAction::Release => return self.release_playback(id, now),
            ListAction::Go | ListAction::Back if turn_to == Some(None) => {
                let what = if forward { "last" } else { "first" };
                let msg = format!("{} is the {what} cue", name(run.current));
                return Err(CoreError::ListRefused(msg));
            }
            ListAction::Go
                if turn_to.is_none()
                    && !run.paused()
                    && playback.kind != PlaybackKind::Chase
                    && run.next_cue(playback).is_none() =>
            {
                let last = format!("{} is the last cue", name(run.current));
                return Err(CoreError::ListRefused(last));
            }
            ListAction::Go if !run.paused() => {
                if let Some(last) = self.states.get(&id).and_then(|s| s.last_go) {
                    let guard = f64::from(self.settings.go_guard);
                    if now - last < guard {
                        return Err(CoreError::ListRefused(format!(
                            "Go ignored: {:.1} s after the last Go (guard {:.1} s)",
                            now - last,
                            self.settings.go_guard
                        )));
                    }
                }
            }
            ListAction::Back if run.current.is_none() => {
                let off = format!("{} is not running", name(None));
                return Err(CoreError::ListRefused(off));
            }
            ListAction::Back if turn_to.is_none() && run.back_cue(playback).is_none() => {
                let first = format!("{} is the first cue", name(run.current));
                return Err(CoreError::ListRefused(first));
            }
            ListAction::Goto(n) | ListAction::Next(n)
                if !playback.cues.iter().any(|c| c.number == n) =>
            {
                return Err(CoreError::UnknownCue(n));
            }
            _ => {}
        }
        self.timeline_hand(id); // TML-10
        let connects = matches!(
            action,
            ListAction::Go | ListAction::Goto(_) | ListAction::Next(_)
        );
        if connects && self.settings.auto_connect {
            self.connected = Some(id);
        }
        if matches!(action, ListAction::Go | ListAction::Goto(_)) {
            self.fire(id);
        }
        if turn_to.is_some_and(|t| t.is_some()) {
            let direction = if forward {
                Direction::Forward
            } else {
                Direction::Backward
            };
            self.playback_mut(id)?.chase.direction = direction;
        }
        let state = self.live_state(id)?;
        if matches!(action, ListAction::Go) {
            state.last_go = Some(now);
        }
        match action {
            ListAction::Next(n) => state.run.next = Some(n),
            // Back and Stop need a list that runs.
            ListAction::Back | ListAction::Stop if !state.is_active() => {}
            _ => state
                .run
                .pending
                .push(turn_to.flatten().map_or(action, ListAction::Goto)),
        }
        Ok(())
    }

    /// CUE-26: the Go block follows this list (a cue list or a chase). Nothing on stage changes.
    pub fn connect_list(&mut self, id: PlaybackId) -> Result<(), CoreError> {
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        if !is_list(playback) && playback.kind != PlaybackKind::Timeline {
            return Err(CoreError::NotACueList(id));
        }
        self.connected = Some(id);
        Ok(())
    }

    /// CUE-26: the connected list, else the first list in handle order (page, then slot).
    pub fn connected(&self) -> Option<PlaybackId> {
        // TML-13: a stored timeline counts; the fallback below never picks one.
        let stored = (self.connected).filter(|id| {
            let p = self.playbacks.get(id);
            p.is_some_and(|p| is_list(p) || p.kind == PlaybackKind::Timeline)
        });
        stored.or_else(|| {
            (self.playbacks.values().filter(|p| is_list(p)))
                .min_by_key(|p| (p.page, p.slot))
                .map(|p| p.id)
        })
    }

    /// CUE-40: the live state of a cue list or a chase; `None` for anything else.
    pub fn list_live(&self, id: PlaybackId) -> Option<ListLive> {
        let playback = self.playbacks.get(&id).filter(|p| is_list(p))?;
        let run = self.states.get(&id).map(|s| &s.run);
        Some(run.unwrap_or(&ListRun::default()).live(playback))
    }

    /// CUE-25: the two functions of a playback's handle buttons now; `None` for an unknown id.
    pub fn handle_buttons(&self, id: PlaybackId) -> Option<[Button; 2]> {
        self.playbacks.get(&id).map(|p| self.button_pair(p))
    }

    fn button_pair(&self, playback: &Playback) -> [Button; 2] {
        let kind = button_kind(playback);
        let best = kind.best_practice();
        if playback.kind == PlaybackKind::Timeline {
            return best;
        }
        match &self.settings.handle_buttons {
            HandleButtons::BestPractice => best,
            HandleButtons::Titan => match kind {
                ButtonKind::BpmMaster
                | ButtonKind::RateMaster
                | ButtonKind::GroupMaster
                | ButtonKind::SizeMaster => best,
                _ => [Button::Swop, Button::Flash],
            },
            HandleButtons::Custom(pairs) => pairs.get(&kind).copied().unwrap_or(best),
        }
    }

    /// CUE-55: press or release a handle button; it does what `handle_buttons` assigns to the
    /// kind of playback on the handle (CUE-25). Flash and Swop follow `on`, the others act on the
    /// press, on this playback's own list.
    pub fn press_button(
        &mut self,
        id: PlaybackId,
        button: HandleButton,
        on: bool,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let pair = self.button_pair(playback);
        let function = match button {
            HandleButton::Upper => pair[0],
            HandleButton::Lower => pair[1],
        };
        match function {
            Button::Flash => self.set_flash(id, on, now),
            Button::Swop => self.set_swop(id, on, now),
            _ if !on => Ok(()),
            Button::Go => self.cuelist(Some(id), ListAction::Go, now),
            Button::Back => self.cuelist(Some(id), ListAction::Back, now),
            Button::Stop => self.cuelist(Some(id), ListAction::Stop, now),
            Button::Release => self.release_playback(id, now),
            Button::Tap => self.tap(id, now),
            Button::None => Ok(()),
        }
    }

    /// IPC-53: whether the handle button is down now (Flash or Swop held).
    pub fn button_held(&self, id: PlaybackId, button: HandleButton) -> bool {
        let Some(playback) = self.playbacks.get(&id) else {
            return false;
        };
        let pair = self.button_pair(playback);
        let function = match button {
            HandleButton::Upper => pair[0],
            HandleButton::Lower => pair[1],
        };
        let Some(state) = self.playback_state(id) else {
            return false;
        };
        match function {
            Button::Flash => state.flash,
            Button::Swop => state.swop,
            _ => false,
        }
    }

    /// CUE-33: a tap of a chase or a BPM master, timed `at` the moment the daemon received it.
    /// The first tap, or one more than 2 s after the last, starts a series and changes nothing;
    /// each further tap sets the BPM from the mean of the series' last three intervals (1–600,
    /// rounded to 0.1) and beat-syncs. Refused on a memory, a cue list and a Rate master.
    pub fn tap(&mut self, id: PlaybackId, at: Timestamp) -> Result<(), CoreError> {
        if !at.is_finite() {
            return Err(CoreError::InvalidCommand(format!("tap time {at}")));
        }
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        if !has_tempo(playback) {
            return Err(CoreError::InvalidCommand(format!(
                "playback {id} has no tempo to tap"
            )));
        }
        let state = self.live_state(id)?;
        let Some(bpm) = tap_bpm(&mut state.taps, at) else {
            return Ok(());
        };
        self.set_tempo(id, bpm, Some(at))
    }

    /// CUE-34: type a tempo (1–600) for a chase or a BPM master. It changes no running step.
    pub fn set_bpm(&mut self, id: PlaybackId, bpm: f32) -> Result<(), CoreError> {
        check_bpm(bpm)?;
        self.set_tempo(id, bpm, None)
    }

    /// CUE-65: move a connected chase's tempo `steps` BPM (1–600), where a typed tempo goes
    /// (CUE-34). `None` is the connected list. Refused on anything but a chase.
    pub fn nudge_speed(&mut self, id: Option<PlaybackId>, steps: i32) -> Result<(), CoreError> {
        let id = self.chase_id(id)?;
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let followed = match playback.chase.speed_source {
            SpeedSource::Bpm(n) => self.find_master(MasterKind::Bpm, n),
            _ => None,
        };
        // The tempo the master gives now before its multiplier (a fader move may have set it).
        let current = match followed {
            Some((mid, Master::Bpm(m))) => match self.master_multiplier(mid, m) {
                x if x > 0.0 => self.master_tempo(mid, m) / x,
                _ => m.bpm,
            },
            _ => playback.chase.bpm,
        };
        self.set_tempo(id, (current + steps as f32).clamp(1.0, 600.0), None)
    }

    /// CUE-65: move a chase's crossfade `steps` percent (0–100). `None` is the connected list.
    /// Refused on anything but a chase.
    pub fn nudge_crossfade(&mut self, id: Option<PlaybackId>, steps: i32) -> Result<(), CoreError> {
        let id = self.chase_id(id)?;
        let chase = &mut self.playback_mut(id)?.chase;
        chase.crossfade = (chase.crossfade + steps as f32).clamp(0.0, 100.0);
        Ok(())
    }

    /// CUE-66: set a chase's direction. `None` is the connected list. Refused on anything but a
    /// chase.
    pub fn set_chase_direction(
        &mut self,
        id: Option<PlaybackId>,
        direction: Direction,
    ) -> Result<(), CoreError> {
        let id = self.chase_id(id)?;
        self.playback_mut(id)?.chase.direction = direction;
        self.redirect_chase(id);
        Ok(())
    }

    /// CUE-66: a running chase takes the very next step in its new direction.
    fn redirect_chase(&mut self, id: PlaybackId) {
        let chase = self
            .playbacks
            .get(&id)
            .filter(|p| p.kind == PlaybackKind::Chase);
        if let (Some(playback), Some(state)) = (chase, self.states.get_mut(&id)) {
            state.run.redirect(playback);
        }
    }

    /// CUE-65: `id`, or the connected list, when it is a chase.
    fn chase_id(&self, id: Option<PlaybackId>) -> Result<PlaybackId, CoreError> {
        let id = match id {
            Some(id) => id,
            None => self.connected().ok_or(CoreError::NoCueListConnected)?,
        };
        match self.playbacks.get(&id) {
            Some(p) if p.kind == PlaybackKind::Chase => Ok(id),
            Some(_) => Err(CoreError::InvalidCommand(format!(
                "playback {id} is not a chase"
            ))),
            None => Err(CoreError::UnknownPlayback(id)),
        }
    }

    /// CUE-33, 34: a tempo for `id` goes to the BPM master a chase follows, else to the chase's
    /// own `bpm`, or to the BPM master itself; it clears the master's "fader moved last" (CUE-35).
    /// With `sync` the running chases on it start their next step at that tap time.
    fn set_tempo(
        &mut self,
        id: PlaybackId,
        bpm: f32,
        sync: Option<Timestamp>,
    ) -> Result<(), CoreError> {
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let master = match (&playback.master, playback.kind) {
            (Some(Master::Bpm(m)), _) => Some((id, m.number)),
            (_, PlaybackKind::Chase) => match playback.chase.speed_source {
                SpeedSource::Bpm(n) => self.find_master(MasterKind::Bpm, n).map(|(m, _)| (m, n)),
                _ => None,
            },
            _ => {
                return Err(CoreError::InvalidCommand(format!(
                    "playback {id} has no tempo to set"
                )))
            }
        };
        if let Some((master, number)) = master {
            let stored = (self.playbacks.get_mut(&master)).and_then(|p| p.master.as_mut());
            if let Some(Master::Bpm(m)) = stored {
                m.bpm = bpm;
            }
            self.live_state(master)?.fader_moved = false;
            if let Some(at) = sync {
                for (other, state) in &mut self.states {
                    let follows = self.playbacks.get(other).is_some_and(|p| {
                        p.kind == PlaybackKind::Chase
                            && p.chase.speed_source == SpeedSource::Bpm(number)
                    });
                    if follows && state.is_active() && !state.run.paused() {
                        state.run.sync = Some(at);
                    }
                }
                // FX-10: so do the programmer entries that follow this master.
                for e in &self.programmer.effects {
                    if e.params.speed_source == effect::SpeedSource::Bpm(number) {
                        if let Some(live) = self.effect_live.get_mut(&e.id) {
                            let beats = e.cycle_beats(&e.params);
                            live.clock.beat_sync(beats);
                            live.members.iter_mut().for_each(|c| c.beat_sync(beats));
                        }
                    }
                }
            }
        } else {
            self.playback_mut(id)?.chase.bpm = bpm;
            let state = self.live_state(id)?;
            if sync.is_some() && state.is_active() && !state.run.paused() {
                state.run.sync = sync;
            }
        }
        Ok(())
    }

    /// CUE-29, 35: a chase's tempo after its speed source, a BPM master's tempo; `None` for
    /// anything else.
    pub fn effective_bpm(&self, id: PlaybackId) -> Option<f32> {
        let playback = self.playbacks.get(&id)?;
        match &playback.master {
            Some(Master::Bpm(m)) => Some(self.master_tempo(id, m)),
            Some(Master::Rate(_) | Master::Group(_) | Master::Size(_)) => None,
            None => (playback.kind == PlaybackKind::Chase).then(|| self.chase_bpm(&playback.chase)),
        }
    }

    /// CUE-44: the multiplier of a BPM master; `None` for anything else.
    pub fn effective_multiplier(&self, id: PlaybackId) -> Option<f32> {
        match &self.playbacks.get(&id)?.master {
            Some(Master::Bpm(m)) => Some(self.master_multiplier(id, m)),
            _ => None,
        }
    }

    /// FX-54, FX-60: a size master's factor now, Flash included; `None` for any other playback.
    pub fn effective_size(&self, id: PlaybackId) -> Option<f32> {
        match &self.playbacks.get(&id)?.master {
            Some(Master::Size(m)) => {
                let level = self
                    .states
                    .get(&id)
                    .map_or(m.level, |s| s.effective_level());
                Some(level * f32::from(m.size_scale) / 100.0)
            }
            _ => None,
        }
    }

    /// CUE-29: a source whose master does not exist runs as `Free`.
    fn chase_bpm(&self, chase: &ChaseOptions) -> f32 {
        self.speed(
            chase.bpm,
            match chase.speed_source {
                SpeedSource::Free => None,
                SpeedSource::Bpm(n) => Some((MasterKind::Bpm, n)),
                SpeedSource::Rate(n) => Some((MasterKind::Rate, n)),
            },
        )
    }

    /// CUE-29, FX-09: `bpm` after its speed master; a missing master runs as `Free`.
    fn speed(&self, bpm: f32, source: Option<(MasterKind, u8)>) -> f32 {
        let Some((kind, number)) = source else {
            return bpm;
        };
        match self.find_master(kind, number) {
            Some((id, Master::Bpm(m))) => self.master_tempo(id, m),
            Some((id, Master::Rate(m))) => {
                let level = self.states.get(&id).map_or(0.0, |s| s.level);
                bpm * (level * f32::from(m.rate_scale) / 100.0) // CUE-36
            }
            None | Some((_, Master::Group(_) | Master::Size(_))) => bpm,
        }
    }

    /// FX-101, 104: the BPM master that exists and `source` follows, with its tempo.
    fn followed_bpm(&self, source: effect::SpeedSource) -> Option<(u8, f32)> {
        let effect::SpeedSource::Bpm(n) = source else {
            return None;
        };
        match self.find_master(MasterKind::Bpm, n)? {
            (id, Master::Bpm(m)) => Some((n, self.master_tempo(id, m))),
            _ => None,
        }
    }

    /// FX-104: the own `bpm` that makes the current entry's `round_s` read `seconds` back.
    fn round_bpm(&self, seconds: f64) -> Result<f32, CoreError> {
        const FASTEST: f64 = 600.0; // FX-06
        let e = self.current_entry().ok_or_else(Self::no_current_effect)?;
        if !(0.0..=86400.0).contains(&seconds) {
            return Err(CoreError::InvalidOption(format!(
                "round_s {seconds} (expected 0 to 86400)"
            )));
        }
        let p = pointed(&self.palettes, e);
        if let Some((n, _)) = self.followed_bpm(p.speed_source) {
            let message = format!("The effect follows BPM {n}");
            return Err(CoreError::ValueRefused(message));
        }
        // What a Rate master makes of 1 BPM is its factor; 1 without one.
        let factor = f64::from(self.speed(1.0, speed_source(p.speed_source)));
        if let (effect::SpeedSource::Rate(n), true) = (p.speed_source, factor <= 0.0) {
            return Err(CoreError::ValueRefused(format!("Rate {n} stands at 0")));
        }
        if seconds == 0.0 {
            return Ok(0.0);
        }
        let beats = f64::from(e.cycle_beats(&p));
        let bpm = 60.0 * beats / (seconds * factor);
        // The tolerance lets the fastest round that is named be typed.
        if bpm > FASTEST * (1.0 + 1e-5) {
            let fastest = six_digits(60.0 * beats / (FASTEST * factor));
            let message = format!("The fastest here is {fastest} s a round");
            return Err(CoreError::ValueRefused(message));
        }
        Ok(bpm.min(FASTEST) as f32)
    }

    /// CUE-35: the BPM master's tempo: its fader's or its `bpm`, times its multiplier (or the
    /// fader's zone).
    fn master_tempo(&self, id: PlaybackId, m: &BpmMaster) -> f32 {
        let state = self.states.get(&id);
        let level = state.map_or(0.0, |s| s.level);
        let bpm = match m.fader {
            BpmFader::Bpm if state.is_some_and(|s| s.fader_moved) => level * m.fader_max,
            _ => m.bpm,
        };
        bpm * self.master_multiplier(id, m)
    }

    /// CUE-44: the multiplier a BPM master applies: its own, or the fader's zone.
    fn master_multiplier(&self, id: PlaybackId, m: &BpmMaster) -> f32 {
        match m.fader {
            BpmFader::Multiplier => {
                let level = self.states.get(&id).map_or(0.0, |s| s.level);
                let zone = ((level * 5.0) as usize).min(4); // /4 /2 ×1 ×2 ×4
                [0.25, 0.5, 1.0, 2.0, 4.0].get(zone).copied().unwrap_or(1.0)
            }
            _ => m.multiplier,
        }
    }

    /// The playback holding speed master `kind` `number`.
    fn find_master(&self, kind: MasterKind, number: u8) -> Option<(PlaybackId, &Master)> {
        self.playbacks.values().find_map(|p| {
            let master = p.master.as_ref();
            master
                .filter(|m| m.kind() == Some(kind) && m.number() == number)
                .map(|m| (p.id, m))
        })
    }

    /// PBK-30: Dead Black Out on or off. Live state: not in the show.
    pub fn set_dbo(&mut self, on: bool) {
        self.dbo = on;
    }

    pub fn dbo(&self) -> bool {
        self.dbo
    }

    /// The live state of a playback that exists.
    fn live_state(&mut self, id: PlaybackId) -> Result<&mut PlaybackState, CoreError> {
        // CUE-72: an unfolded cue's source is reached through its cue, never by id.
        if hidden(id) || !self.playbacks.contains_key(&id) {
            return Err(CoreError::UnknownPlayback(id));
        }
        Ok(self.states.entry(id).or_default())
    }

    /// CUE-55, GRM-12: Flash, Swop and Latch are for playbacks that output something, not for
    /// speed masters; a group master has them unless it is in Take Over or disabled. `on` is
    /// false for a release, which is never refused (nothing stays stuck).
    fn not_a_master(&self, id: PlaybackId, on: bool) -> Result<(), CoreError> {
        match self.playbacks.get(&id) {
            Some(p) if p.kind.is_master() => match &p.master {
                Some(Master::Group(m)) if !on || (m.enabled && m.mode != GroupMode::TakeOver) => {
                    Ok(())
                }
                Some(Master::Group(_)) => Err(CoreError::InvalidCommand(format!(
                    "playback {id} is a group master in Take Over or disabled: \
                     Flash, Swop and Latch are refused"
                ))),
                Some(Master::Size(_)) => Ok(()), // FX-54
                _ => Err(CoreError::InvalidCommand(format!(
                    "playback {id} is a master: Flash, Swop and Latch are not for it"
                ))),
            },
            // TML-01: Play and Stop on its handle come with the transport.
            Some(p) if p.kind == PlaybackKind::Timeline && on => refuse_timeline(p),
            _ => Ok(()),
        }
    }

    /// After an input changed: fire an inactive playback whose effective level is above 0
    /// (killing the rest of its group, PBK-25), trigger its LTP values at the trigger point.
    /// An effective level of 0 lets a blocked playback fire again (PBK-22, 25) and kills a cue
    /// list with `KillAtZero` (CUE-15) or a chase (CUE-31).
    fn settle(&mut self, id: PlaybackId) {
        // CUE-37, GRM-03: a master never fires.
        // TML-08: nor does a timeline; its fader only sets its level.
        let silent = |p: &Playback| p.kind.is_master() || p.kind == PlaybackKind::Timeline;
        if (self.playbacks.get(&id)).is_some_and(silent) {
            return;
        }
        let trigger = self.settings.ltp_trigger_level;
        let Some(state) = self.states.get_mut(&id) else {
            return;
        };
        let level = state.effective_level();
        let was = std::mem::replace(&mut state.settled, level);
        if level <= 0.0 {
            state.blocked = false;
            // CUE-15, 31: a chase or a `KillAtZero` list is killed when its level falls to 0, not
            // by a 0 sent again (a touched fader) after Go at fader 0.
            let list = self.playbacks.get(&id).filter(|p| is_list(p));
            let kills = |p: &Playback| {
                p.kind == PlaybackKind::Chase || p.list.fader == ListFader::KillAtZero
            };
            if was > 0.0 && list.is_some_and(kills) {
                self.kill_playback(id, false, None);
            }
            return;
        }
        if !state.is_active() && state.blocked {
            return;
        }
        let fired = self.fire(id);
        if let Some(state) = self.states.get_mut(&id) {
            if state.triggered.is_none() && level >= trigger {
                self.activation_seq = self.activation_seq.saturating_add(1);
                state.triggered = Some(self.activation_seq);
            }
        }
        if fired {
            self.list_fired(id);
        }
    }

    /// Put an inactive playback in the merge, killing the rest of its group (PBK-25). False when
    /// it was active already.
    fn fire(&mut self, id: PlaybackId) -> bool {
        if !self.states.get(&id).is_some_and(|s| !s.is_active()) {
            return false;
        }
        let group = self.playbacks.get(&id).and_then(|p| p.group);
        let others: Vec<PlaybackId> = (self.playbacks.iter())
            .filter(|(other, p)| **other != id && group.is_some() && p.group == group)
            .map(|(other, _)| *other)
            .collect();
        // PBK-25: in mode 1 a look's intensity falls as if its fader had gone to 0, full scale per
        // fade-out from where its master is.
        let going: Vec<(PlaybackId, Option<f32>)> = (others.iter())
            .map(|&other| {
                let fall = (self.playbacks.get(&other))
                    .filter(|p| {
                        !is_list(p)
                            && p.fader_mode == FaderMode::Mode1
                            && p.kill_point != KillPoint::FaderAtZero
                    })
                    .map(|p| p.times().fade_out)
                    .filter(|fade_out| *fade_out > 0.0)
                    .zip(self.states.get(&other));
                (other, fall.map(|(fade_out, state)| fade_out * state.master))
            })
            .collect();
        let now = self.last_tick.unwrap_or_default();
        // FX-108: what it was before an earlier release in this tick is no longer put back.
        if let Some(gone) = &mut self.gone {
            gone.remove(&id);
        }
        let any = self.any_active(&others);
        // FX-108: before this one is in: its Mask Shapes does not count for what was on stage.
        let mut falls = self.falls_of(&going, now);
        let Some(state) = self.states.get_mut(&id) else {
            return false;
        };
        self.activation_seq = self.activation_seq.saturating_add(1);
        state.activated = Some(self.activation_seq);
        state.release = None; // PBK-21: firing again stops the release

        // ENG-29, *Changing over*: it starts from the widest its priority has now.
        state.start_covers.clear();
        if let Some(priority) = self.playbacks.get(&id).map(|p| p.priority as usize) {
            for (item, attributes) in &self.covers {
                for (name, covers) in attributes {
                    // A cell in play that is not covered keeps its 0: its fixture's cover is not its own.
                    let in_play = covers.iter().any(|c| *c > 0.0);
                    if let Some(&c) = covers.get(priority).filter(|_| in_play) {
                        (state.start_covers.entry(*item).or_default()).insert(name.clone(), c);
                    }
                }
            }
        }
        for other in others {
            self.release_now(other, falls.remove(&other), false, now);
        }
        if any {
            self.judge_at(now);
        }
        true
    }

    /// CUE-16, 26, 28: a cue list or chase fired by its fader or Flash connects and starts its
    /// next cue (a chase always starts its first step).
    fn list_fired(&mut self, id: PlaybackId) {
        let Some(list) = self.playbacks.get(&id).filter(|p| is_list(p)) else {
            return;
        };
        let fire_first = list.kind == PlaybackKind::Chase || list.list.fire_first_cue;
        if self.settings.auto_connect {
            self.connected = Some(id);
        }
        if let Some(state) = self.states.get_mut(&id) {
            state.run.fire_first = fire_first;
        }
    }

    /// PBK-19, 20, 22: the playback leaves the merge: its HTP values are gone, its LTP values
    /// are held except those that release (the release mask's groups, or all when `all`), which
    /// fade from their current output to what is underneath. `start` is the tick the release
    /// clock starts at; `None` = the next tick. PBK-17: a Mode 2 playback killed at fader 0
    /// leaves the LTP values it does not release at their origin.
    fn kill_playback(&mut self, id: PlaybackId, all: bool, start: Option<Timestamp>) {
        // TML-06: the running timeline goes with what it drives (a group kill, Release all).
        if self.timeline.as_ref().is_some_and(|t| t.id == id) {
            self.timeline_release(self.last_tick.unwrap_or_default());
        }
        let (Some(state), Some(playback)) = (self.states.get_mut(&id), self.playbacks.get(&id))
        else {
            return;
        };
        if !state.is_active() {
            return;
        }
        // FX-109: a kill ends its dips at once, older falls too.
        if self
            .cue_fx
            .remove(&id)
            .is_some_and(|f| !f.falling.is_empty())
        {
            state.falls.retain(|f| !f.entries.is_empty());
        }
        add_merged_origins(playback, state, &self.fixtures, &self.profiles, &self.held);
        // Cleared below anyway: its names move into the release.
        let from = std::mem::take(&mut state.from);
        let mask =
            (playback.release_mask.as_deref()).unwrap_or(self.settings.release_mask.as_slice());
        // PBK-17: `held` still has the output of the tick before, not where the fader now is.
        let to_origin = playback.fader_mode == FaderMode::Mode2
            && !is_list(playback)
            && state.effective_level() <= 0.0;
        let mut entries: BTreeMap<Item, BTreeMap<String, (Value, Value)>> = BTreeMap::new();
        // The group of a name is looked up once per distinct name.
        let mut groups: Vec<(String, AttributeGroup)> = Vec::new();
        for (item, attributes) in from {
            let mut kept = BTreeMap::new();
            for (name, origin) in attributes {
                if !all {
                    let group = match groups.iter().find(|(n, _)| *n == name) {
                        Some(&(_, g)) => g,
                        None => {
                            let g = self.attribute_group(&name);
                            groups.push((name.clone(), g));
                            g
                        }
                    };
                    if !mask.contains(&group) {
                        // PBK-19: what the cue lost since the fire stays held.
                        let holds = || {
                            (playback.values().and_then(|v| v.get(&item)))
                                .is_some_and(|a| a.contains_key(&name))
                        };
                        if to_origin && holds() {
                            set_held(&mut self.held, item, &name, Some(origin.value));
                            // Cells in play hold their own output; a cell's own origin comes
                            // later in `from` and wins.
                            if item.cell.is_none() {
                                let cells = Item::cell(item.fixture, 0)
                                    ..=Item::cell(item.fixture, u16::MAX);
                                for (_, attributes) in self.held.range_mut(cells) {
                                    if let Some(value) = attributes.get_mut(&name) {
                                        *value = origin.value;
                                    }
                                }
                            }
                        }
                        continue;
                    }
                }
                let current = held_value(&self.held, item, &name).unwrap_or(origin.value);
                kept.insert(name, (current, origin.value));
            }
            if !kept.is_empty() {
                entries.insert(item, kept);
            }
        }
        let release = (!entries.is_empty()).then(|| Release {
            start,
            duration: (playback.release_time).unwrap_or(self.settings.release_time),
            entries,
            under: BTreeMap::new(),
            cells: BTreeMap::new(),
        });
        if let Some(state) = self.states.get_mut(&id) {
            state.blocked = state.effective_level() > 0.0;
            state.activated = None;
            state.triggered = None;
            state.fired_at = None;
            state.trigger_at = None;
            state.master = 0.0;
            state.fall = None;
            state.faded_in = false;
            state.came_in = 0.0;
            state.start_covers.clear();
            state.was_holding = false;
            state.from.clear();
            state.before = None;
            state.release = release;
            state.run = ListRun::default(); // CUE-17
        }
    }

    /// Before the merge of a tick: start the timers of what the actions since the last tick did,
    /// move every active playback's intensity master (PBK-15..17, 26) and kill what has reached
    /// its kill point (PBK-19).
    fn update_playbacks(&mut self, now: Timestamp) {
        let mut done = Updated::default();
        for f in self.cue_fx.values_mut().flat_map(|f| &mut f.falling) {
            f.start.get_or_insert(now); // FX-108: as a release's clock
        }
        // The tempo of every chase, before the states are borrowed (CUE-29).
        let tempos: BTreeMap<PlaybackId, f32> = (self.playbacks.values())
            .filter(|p| p.kind == PlaybackKind::Chase)
            .map(|p| (p.id, self.chase_bpm(&p.chase)))
            .collect();
        let mut cx = Update {
            playbacks: &self.playbacks,
            fixtures: &self.fixtures,
            profiles: &self.profiles,
            palettes: &self.palettes,
            held: &self.held,
            covers: &self.covers,
            cue_fx: &self.cue_fx,
            seq: &mut self.activation_seq,
            tempos: &tempos,
            copy: true,
            before: None,
        };
        for (id, state) in &mut self.states {
            update_state(&mut cx, *id, state, now, &mut done);
        }
        self.swop_owner = done.swop.map(|(_, id)| id);
        // FX-107, 108: settled before anything goes, so a fall starts at the level under the Swop that counts.
        self.settle_swop();
        // PBK-17: of two Mode 2 looks reaching 0 together, the one that fired first writes last.
        done.kills.sort_unstable_by_key(|id| {
            std::cmp::Reverse(self.states.get(id).and_then(|s| s.activated))
        });
        for id in done.kills {
            self.kill_playback(id, false, Some(now));
        }
        // CUE-80: a `Release` chase whose last step is over goes as a Release (CUE-17, 32).
        self.let_go(&done.releases, now);
    }

    /// `update_playbacks` for one playback at `now`, which may lie before the tick: what a
    /// timeline event does at its own moment (TML-05). The Swop owner is left to the tick.
    fn update_one(&mut self, id: PlaybackId, now: Timestamp) {
        let mut done = Updated::default();
        for f in self
            .cue_fx
            .get_mut(&id)
            .into_iter()
            .flat_map(|f| &mut f.falling)
        {
            f.start.get_or_insert(now);
        }
        let tempos: BTreeMap<PlaybackId, f32> = (self.playbacks.get(&id).into_iter())
            .filter(|p| p.kind == PlaybackKind::Chase)
            .map(|p| (p.id, self.chase_bpm(&p.chase)))
            .collect();
        let mut cx = Update {
            playbacks: &self.playbacks,
            fixtures: &self.fixtures,
            profiles: &self.profiles,
            palettes: &self.palettes,
            held: &self.held,
            covers: &self.covers,
            cue_fx: &self.cue_fx,
            seq: &mut self.activation_seq,
            tempos: &tempos,
            copy: false,
            before: None,
        };
        if let Some(state) = self.states.get_mut(&id) {
            update_state(&mut cx, id, state, now, &mut done);
        }
        for id in done.kills {
            self.kill_playback(id, false, Some(now));
        }
        self.let_go(&done.releases, now);
    }

    /// Grand Master, 0.0..=1.0. Scales all HTP output after the merge (ENG-06).
    pub fn set_grand_master(&mut self, level: f32) -> Result<(), CoreError> {
        if !(0.0..=1.0).contains(&level) || level.is_nan() {
            return Err(CoreError::InvalidLevel(level));
        }
        self.grand_master = level;
        Ok(())
    }

    // ---- pages and playbacks (PBK-02, PBK-06..14, 24, 31..33) ---------------

    /// PBK-02: show another page. 0 or a page above `PAGES` is refused and nothing changes;
    /// playback levels and active state are never touched.
    pub fn set_page(&mut self, page: u16) -> Result<(), CoreError> {
        // CUE-71: while a list is unfolded the pages are its cue pages.
        if let Some((list, _)) = self.unfold {
            let pages = self.cue_pages(list);
            if page == 0 || page > pages {
                let handle = (self.playbacks.get(&list)).map(|p| format!("{}.{}", p.page, p.slot));
                return Err(CoreError::InvalidCuePage {
                    page,
                    pages,
                    list: handle.unwrap_or_default(),
                });
            }
            self.unfold = Some((list, page));
            return Ok(());
        }
        if page == 0 || page > PAGES {
            return Err(CoreError::InvalidPage(page));
        }
        self.page = page;
        Ok(())
    }

    /// PBK-02: the current page, 1..=`PAGES`.
    pub fn page(&self) -> u16 {
        self.page
    }

    // ---- unfold (CUE-70..73) -------------------------------------------------

    /// CUE-70: the unfolded list and its cue page; the page never exceeds the cue pages (a cue
    /// deleted under it).
    pub fn unfold(&self) -> Option<Unfold> {
        let (playback, page) = self.unfold?;
        let cue_pages = self.cue_pages(playback);
        Some(Unfold {
            playback,
            cue_page: page.clamp(1, cue_pages),
            cue_pages,
        })
    }

    /// CUE-71: ⌈(cues + 1) / `faders_per_page`⌉, at least 1.
    fn cue_pages(&self, list: PlaybackId) -> u16 {
        let cues = self.playbacks.get(&list).map_or(0, |p| p.cues.len());
        let per_page = usize::from(self.settings.faders_per_page.max(1));
        u16::try_from((cues + 1).div_ceil(per_page)).map_or(u16::MAX, |n| n.max(1))
    }

    /// CUE-71: what the `faders_per_page` slots of the current cue page show; empty while nothing
    /// is unfolded.
    pub fn unfold_slots(&self) -> Vec<UnfoldSlot> {
        let Some(unfold) = self.unfold() else {
            return Vec::new();
        };
        let cues = (self.playbacks.get(&unfold.playback)).map_or(&[][..], |p| p.cues.as_slice());
        let per_page = usize::from(self.settings.faders_per_page);
        let first = usize::from(unfold.cue_page.saturating_sub(1)) * per_page;
        (0..per_page)
            .map(|slot| {
                let at = first + slot;
                match at.cmp(&cues.len()) {
                    std::cmp::Ordering::Less => cues
                        .get(at)
                        .map_or(UnfoldSlot::Empty, |c| UnfoldSlot::Cue(c.number)),
                    std::cmp::Ordering::Equal => UnfoldSlot::Append,
                    std::cmp::Ordering::Greater => UnfoldSlot::Empty,
                }
            })
            .collect()
    }

    /// CUE-70, 73: unfold a cue list or chase (leaving the one unfolded before), or leave. A
    /// refused call changes nothing. Entering touches no playback.
    pub fn set_unfold(&mut self, id: Option<PlaybackId>, _now: Timestamp) -> Result<(), CoreError> {
        let Some(id) = id else {
            self.leave_unfold();
            return Ok(());
        };
        let playback = (self.playbacks.get(&id))
            .filter(|_| !hidden(id))
            .ok_or(CoreError::UnknownPlayback(id))?;
        if playback.kind == PlaybackKind::Timeline {
            return refuse_timeline(playback);
        }
        if !is_list(playback) {
            let holds = if playback.kind.is_master() {
                "a master"
            } else {
                "one cue"
            };
            return Err(CoreError::ListRefused(format!(
                "Unfold needs a cue list or chase: {}.{} holds {holds}",
                playback.page, playback.slot
            )));
        }
        if self.unfold.is_none_or(|(list, _)| list != id) {
            self.leave_unfold();
            self.unfold = Some((id, 1));
        }
        Ok(())
    }

    /// CUE-73: every raised unfolded cue is pulled to 0, so the next tick kills and releases it as
    /// PBK-19, 20 do.
    fn leave_unfold(&mut self) {
        self.unfold = None;
        for source in std::mem::take(&mut self.unfold_cues).into_values() {
            self.pull_down(source);
        }
    }

    fn pull_down(&mut self, source: PlaybackId) {
        if let Some(state) = self.states.get_mut(&source) {
            state.level = 0.0;
            state.flash = false;
            state.latched = false;
        }
        self.settle(source);
    }

    /// CUE-72: the source of `cue` of the unfolded list `id`, made from the list when `raise`
    /// (`None` when it is not up and `raise` is not asked). Refused when `id` is not the unfolded
    /// list or has no such cue.
    fn unfolded_cue(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        raise: bool,
    ) -> Result<Option<PlaybackId>, CoreError> {
        if self.unfold.is_none_or(|(list, _)| list != id) {
            return Err(CoreError::ListRefused(format!(
                "playback {id} is not unfolded"
            )));
        }
        let list = self
            .playbacks
            .get(&id)
            .ok_or(CoreError::UnknownPlayback(id))?;
        let at =
            (list.cues.iter().position(|c| c.number == cue)).ok_or(CoreError::UnknownCue(cue))?;
        let up = self.unfold_cues.get(&cue).copied();
        if !raise {
            return Ok(up);
        }
        let source = up.unwrap_or_else(|| {
            (UNFOLD_BASE..)
                .find(|n| !self.playbacks.contains_key(n))
                .unwrap_or(UNFOLD_BASE)
        });
        let playback = unfold_source(list, at, source).ok_or(CoreError::UnknownCue(cue))?;
        self.playbacks.insert(source, playback);
        self.states.entry(source).or_default();
        self.unfold_cues.insert(cue, source);
        Ok(Some(source))
    }

    /// CUE-72: the fader of an unfolded cue. A cue plays beside its list, as a memory in fader
    /// mode 0 (PBK-15..20); 0 kills and releases it.
    pub fn set_cue_fader(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        level: f32,
        _now: Timestamp,
    ) -> Result<(), CoreError> {
        if !(0.0..=1.0).contains(&level) || level.is_nan() {
            return Err(CoreError::InvalidLevel(level));
        }
        if let Some(source) = self.unfolded_cue(id, cue, level > 0.0)? {
            if let Some(state) = self.states.get_mut(&source) {
                state.level = level;
            }
            self.settle(source);
        }
        Ok(())
    }

    /// CUE-72: either button of an unfolded strip flashes its cue (PBK-26), whatever
    /// `handle_buttons` say; the release is never refused.
    pub fn press_cue_button(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        _button: HandleButton,
        on: bool,
        _now: Timestamp,
    ) -> Result<(), CoreError> {
        if let Some(source) = self.unfolded_cue(id, cue, on)? {
            if let Some(state) = self.states.get_mut(&source) {
                state.flash = on;
                state.blocked &= !on;
            }
            self.settle(source);
        }
        Ok(())
    }

    /// CUE-72: the live state of the raised (or releasing) source of an unfolded cue.
    pub fn cue_state(&self, id: PlaybackId, cue: CueNumber) -> Option<&PlaybackState> {
        self.unfold.filter(|(list, _)| *list == id)?;
        self.unfold_cues
            .get(&cue)
            .and_then(|source| self.states.get(source))
    }

    /// Before the tick's playbacks move: a raised cue its list no longer has is pulled down
    /// (CUE-73); a playing one follows an edit of the cue. ponytail: rebuilt every tick while up
    /// (a few small maps per raised cue); flag the edits if that ever shows in a profile.
    fn sync_unfold(&mut self) {
        let Some((list, _)) = self.unfold else {
            return;
        };
        let raised: Vec<(CueNumber, PlaybackId)> =
            self.unfold_cues.iter().map(|(c, s)| (*c, *s)).collect();
        for (cue, source) in raised {
            let at = (self.playbacks.get(&list))
                .and_then(|p| p.cues.iter().position(|c| c.number == cue));
            let Some(at) = at else {
                self.unfold_cues.remove(&cue);
                self.pull_down(source);
                continue;
            };
            if self
                .states
                .get(&source)
                .is_some_and(PlaybackState::is_active)
            {
                let rebuilt = self
                    .playbacks
                    .get(&list)
                    .and_then(|p| unfold_source(p, at, source));
                if let Some(playback) = rebuilt {
                    self.playbacks.insert(source, playback);
                }
            }
        }
    }

    /// CUE-72: a source that is down, finished releasing and not held up goes.
    fn drop_idle_sources(&mut self) {
        let idle: Vec<PlaybackId> = (self.states.range(UNFOLD_BASE..))
            .filter(|(_, s)| !s.is_active() && !s.is_releasing() && s.effective_level() <= 0.0)
            .map(|(id, _)| *id)
            .collect();
        for id in idle {
            self.states.remove(&id);
            self.playbacks.remove(&id);
            self.unfold_cues.retain(|_, source| *source != id);
        }
    }

    /// PBK-06, 07: what slot *s* (index *s* − 1) of the current page shows, for the
    /// `faders_per_page` slots.
    pub fn page_slots(&self) -> Vec<Option<PlaybackId>> {
        (1..=self.settings.faders_per_page)
            .map(|slot| self.playback_at(self.page, slot, true))
            .collect()
    }

    /// PBK-07: a `Locked` playback on the slot, else the playback whose home is the handle, else
    /// (`transparent`) a `TransparentLock` one from another page.
    fn playback_at(&self, page: u16, slot: u16, transparent: bool) -> Option<PlaybackId> {
        let find = |keep: &dyn Fn(&Playback) -> bool| {
            self.playbacks.values().find(|p| keep(p)).map(|p| p.id)
        };
        find(&|p| p.slot == slot && p.paging == Paging::Locked)
            .or_else(|| find(&|p| (p.page, p.slot) == (page, slot)))
            .or_else(|| {
                find(&|p| transparent && p.slot == slot && p.paging == Paging::TransparentLock)
            })
    }

    /// PBK-07, 13, 14: the playback a record, copy or move onto this handle addresses, if any.
    /// A handle outside the pages and `faders_per_page` is refused.
    fn handle_target(&self, page: u16, slot: u16) -> Result<Option<PlaybackId>, CoreError> {
        if !(1..=PAGES).contains(&page) || !(1..=self.settings.faders_per_page).contains(&slot) {
            return Err(CoreError::InvalidHandle { page, slot });
        }
        Ok(self.playback_at(page, slot, false))
    }

    fn check_empty_handle(&self, page: u16, slot: u16) -> Result<(), CoreError> {
        match self.handle_target(page, slot)? {
            Some(_) => Err(CoreError::HandleUsed { page, slot }),
            None => Ok(()),
        }
    }

    /// PBK-08: the page's legend; `None` for a page that does not exist.
    pub fn page_legend(&self, page: u16) -> Option<&str> {
        let index = usize::from(page).checked_sub(1)?;
        self.page_legends.get(index).map(String::as_str)
    }

    /// PBK-08: 0–32 characters.
    pub fn set_page_legend(&mut self, page: u16, legend: &str) -> Result<(), CoreError> {
        check_legend(legend)?;
        let slot = usize::from(page)
            .checked_sub(1)
            .and_then(|i| self.page_legends.get_mut(i))
            .ok_or(CoreError::InvalidPage(page))?;
        *slot = legend.to_string();
        Ok(())
    }

    /// PBK-12, 20: the cue time and release settings, refused as a whole when one is out of range.
    pub fn set_playback_settings(
        &mut self,
        change: &PlaybackSettingsChange,
    ) -> Result<(), CoreError> {
        for time in [
            change.delay,
            change.fade_in,
            change.fade_out.flatten(),
            change.delay_out.flatten(),
            change.release_time,
        ]
        .into_iter()
        .flatten()
        {
            check_time(time)?;
        }
        if let Some(overlap) = change.overlap {
            check_overlap(overlap)?;
        }
        if let Some(g) = change.go_guard {
            if !(0.0..=MAX_GO_GUARD).contains(&g) {
                return Err(CoreError::InvalidTime(g));
            }
        }
        if let Some(v) = &change.handle_buttons {
            v.check()?;
        }
        let s = &mut self.settings;
        if let Some(v) = change.record_by {
            s.cue_record_by = v;
        }
        if let Some(v) = change.auto_connect {
            s.auto_connect = v;
        }
        if let Some(v) = change.cue_list_fader {
            s.cue_list_fader = v;
        }
        if let Some(v) = change.update_mode {
            s.update_mode = v;
        }
        if let Some(v) = &change.handle_buttons {
            s.handle_buttons = v.clone();
        }
        if let Some(v) = change.delay {
            s.cue_delay = v;
        }
        if let Some(v) = change.fade_in {
            s.cue_fade_in = v;
        }
        if let Some(v) = change.fade_out {
            s.cue_fade_out = v;
        }
        if let Some(v) = change.delay_out {
            s.cue_delay_out = v;
        }
        if let Some(v) = change.overlap {
            s.cue_overlap = v;
        }
        if let Some(v) = &change.release_mask {
            s.release_mask = v.clone();
        }
        if let Some(v) = change.release_time {
            s.release_time = v;
        }
        if let Some(v) = change.go_guard {
            s.go_guard = v;
        }
        if let Some(v) = change.auto_legend {
            s.auto_legend = v;
        }
        if let Some(v) = change.swop_shapes {
            s.swop_shapes = v;
        }
        Ok(())
    }

    /// PBK-09..13, CUE-03..06: record the programmer's contents in the mask onto a handle. An
    /// empty handle gets a new playback; a used one (or the playback a lock puts on it, PBK-07)
    /// needs a mode, or `add` (a new cue at the end), or a `cue` number (a new cue, or a mode
    /// for a held one). Palette references stay references with the value they resolve to now
    /// as fallback (PBK-11). Refused records change nothing.
    pub fn record_playback(&mut self, record: &PlaybackRecord) -> Result<PlaybackId, CoreError> {
        self.record_playback_except(record, &BTreeSet::new())
    }

    /// `record_playback` without the attributes `skip` names (PBK-49: a ticked palette takes them).
    fn record_playback_except(
        &mut self,
        record: &PlaybackRecord,
        skip: &BTreeSet<(Item, String)>,
    ) -> Result<PlaybackId, CoreError> {
        let (page, slot) = (record.page, record.slot);
        let existing = self.handle_target(page, slot)?;
        let held = existing.and_then(|id| self.playbacks.get(&id));
        if let Some(master) = held.and_then(|p| p.master.as_ref()) {
            return Err(CoreError::HoldsMaster {
                page,
                slot,
                master: master.to_string(),
            });
        }
        if let Some(p) = held.filter(|p| p.kind == PlaybackKind::Timeline) {
            return refuse_timeline(p);
        }
        if record.kind == Some(PlaybackKind::Timeline) {
            return Err(CoreError::TimelineRefused(
                "A timeline is made with Timeline, not recorded".into(),
            ));
        }
        if record.add.is_some() && (record.mode.is_some() || record.cue.is_some()) {
            return Err(CoreError::InvalidCommand(
                "Append and Insert take no mode and no cue number".into(),
            ));
        }
        if record.cue.is_some_and(|n| !n.is_valid()) {
            return Err(CoreError::InvalidCueNumber);
        }
        // CUE-74: Insert Step puts the new cue right before cue `before`, halfway to the one before.
        let halfway = match (record.before, record.add) {
            (None, _) => None,
            (Some(n), Some(AddCue::Insert)) => {
                let cues = held.map_or(&[][..], |p| p.cues.as_slice());
                if !cues.iter().any(|c| c.number == n) {
                    return Err(CoreError::UnknownCue(n));
                }
                let before = cues.iter().map(|c| c.number).rev().find(|&c| c < n);
                Some(
                    CueNumber::halfway_before(n, before)
                        .ok_or_else(|| CoreError::NoCueRoom(format!("before Q{n}")))?,
                )
            }
            (Some(_), _) => {
                return Err(CoreError::InvalidCommand(
                    "before goes with Insert only".into(),
                ))
            }
        };
        // CUE-06: the cue of a running list that is current, by position.
        let running =
            (held.zip(existing).filter(|(pb, _)| pb.is_cue_list())).and_then(|(pb, id)| {
                let current = self.states.get(&id)?.run.current?;
                pb.cues.iter().position(|c| c.number == current)
            });
        // The cue a mode acts on; `None` is a new cue.
        let target = match (held, record.add, record.cue) {
            (Some(pb), None, Some(n)) => {
                let at = pb.cues.iter().position(|c| c.number == n);
                if at.is_some() && record.mode.is_none() {
                    return Err(CoreError::CueExists(n));
                }
                at
            }
            (Some(pb), None, None) => {
                if record.mode.is_none() {
                    return Err(CoreError::HandleUsedRecord { page, slot });
                }
                if pb.cues.len() > 1 && running.is_none() {
                    let name = if pb.legend.is_empty() {
                        format!("{page}.{slot}")
                    } else {
                        pb.legend.clone()
                    };
                    return Err(CoreError::NameACue(name));
                }
                Some(running.unwrap_or(0))
            }
            _ => None,
        };
        // CUE-03, 05: Append goes after the last cue, Insert after the current one.
        let insert_after = match (held, existing, record.add) {
            (Some(pb), Some(id), Some(AddCue::Insert)) if pb.is_cue_list() && halfway.is_none() => {
                self.states.get(&id).and_then(|s| s.run.current)
            }
            _ => None,
        };
        let new_number = match (held, target) {
            (Some(pb), None) => Some(match (record.cue, insert_after, pb.cues.last()) {
                (Some(n), _, _) => n,
                _ if halfway.is_some() => halfway.unwrap_or_default(),
                (None, Some(current), _) => {
                    let after = pb.cues.iter().map(|c| c.number).find(|&n| n > current);
                    CueNumber::between(current, after).ok_or_else(|| {
                        CoreError::NoCueRoom(match after {
                            Some(after) => format!("between Q{current} and Q{after}"),
                            None => format!("after Q{current}"),
                        })
                    })?
                }
                (None, None, Some(last)) => CueNumber::between(last.number, None)
                    .ok_or_else(|| CoreError::NoCueRoom(format!("after Q{}", last.number)))?,
                (None, None, None) => CueNumber::default(),
            }),
            _ => None,
        };
        let was_list = held.is_some_and(Playback::is_cue_list);
        let mask = (record.mask.clone()).unwrap_or_else(|| ALL_GROUPS.to_vec());
        let mut values = self.contents(&mask);
        if !skip.is_empty() {
            for (item, attrs) in &mut values {
                attrs.retain(|name, _| !skip.contains(&(*item, name.clone())));
            }
            values.retain(|_, attrs| !attrs.is_empty());
        }
        let effects = self.recorded_effects(&mask);
        for (&item, attrs) in &mut values {
            for (name, stored) in attrs {
                if let Stored::Reference(r) = stored {
                    r.value = self.resolve_stored(item, name, Stored::Reference(*r));
                }
            }
        }
        if record.record_by.unwrap_or(self.settings.cue_record_by) == RecordBy::Mixed {
            let mut plain: BTreeMap<Item, BTreeMap<String, Value>> = values
                .iter()
                .map(|(&id, attrs)| {
                    let now = attrs.iter().map(|(n, s)| (n.clone(), s.value()));
                    (id, now.collect())
                })
                .collect();
            self.mix_groups(&mut plain);
            for (id, attrs) in plain {
                let entry = values.entry(id).or_default();
                for (name, value) in attrs {
                    entry.entry(name).or_insert(Stored::Value(value));
                }
            }
        }
        // Update takes what the cue holds; on a tracking list its state, tracked values included
        // (CUE-52).
        let tracking = held.is_some_and(|p| p.is_cue_list() && p.list.tracking);
        if let (Some(at), Some(RecordMode::QuickMerge)) = (target, record.mode) {
            let state = held.filter(|_| tracking).map(|p| p.cue_state(at));
            let own = held.and_then(|p| p.cues.get(at)).map(|c| &c.values);
            values.retain(|fixture, attrs| {
                attrs.retain(|name, _| match &state {
                    Some(state) => {
                        (state.get(fixture)).is_some_and(|a| a.contains_key(name.as_str()))
                    }
                    None => own
                        .and_then(|h| h.get(fixture))
                        .is_some_and(|h| h.contains_key(name)),
                });
                !attrs.is_empty()
            });
        }
        if values.is_empty() && effects.is_empty() {
            return Err(CoreError::NothingToRecordPlayback);
        }
        let order = self.recorded_order(&values);
        let Some(id) = existing else {
            let number = record.cue.unwrap_or_default();
            let mut playback = Playback::new(self.playback_next_id, page, slot, Values::new());
            if let Some(kind @ (PlaybackKind::Chase | PlaybackKind::Cues)) = record.kind {
                playback.kind = kind;
            }
            let legend = self.auto_legend(&values);
            playback.cues = vec![Cue {
                effects,
                order,
                legend: legend.clone(),
                ..self.new_cue(values, number)
            }];
            playback.legend = legend;
            let id = playback.id;
            self.add_playback(playback);
            return Ok(id);
        };
        if let Some(number) = new_number {
            // CUE-15: a playback that becomes a cue list takes the setting.
            let fader = self.settings.cue_list_fader;
            let cue = Cue {
                effects,
                order,
                legend: self.auto_legend(&values),
                ..self.new_cue(values, number)
            };
            if let Some(playback) = self.playbacks.get_mut(&id) {
                playback.cues.push(cue);
                playback.cues.sort_by_key(|c| c.number);
                if !was_list && playback.is_cue_list() {
                    playback.list.fader = fader;
                }
            }
        } else if let Some(playback) = self.playbacks.get_mut(&id) {
            if playback.cues.is_empty() {
                playback.cues.push(Cue::new(Values::new()));
            }
            let merging = matches!(
                record.mode,
                Some(RecordMode::Merge | RecordMode::QuickMerge)
            );
            if let Some(cue) = target.and_then(|at| playback.cues.get_mut(at)) {
                // PRG-80: Replace records a fresh order, Merge and Update extend the cue's.
                cue.order = if merging {
                    let numbered = |i: &Item| Some((self.fixtures.get(&i.fixture)?.number, *i));
                    let selected = !self.programmer.items().is_empty();
                    let base = match (cue.order.is_empty(), selected) {
                        (false, _) => cue.order.clone(),
                        (true, true) => {
                            stagger_ranks(&cue.order, cue.values.keys().filter_map(numbered))
                        }
                        (true, false) => BTreeMap::new(),
                    };
                    if base.is_empty() && !selected {
                        BTreeMap::new()
                    } else if selected {
                        merge_order(base, &order)
                    } else {
                        let rest =
                            stagger_ranks(&BTreeMap::new(), values.keys().filter_map(numbered));
                        merge_order(base, &rest)
                    }
                } else {
                    order
                };
            }
            let tracked = tracking && !matches!(record.mode, Some(RecordMode::Replace) | None);
            if let (true, Some(at)) = (tracked, target) {
                // CUE-52: each attribute goes where the update mode says.
                let mode = record.update_mode.unwrap_or(self.settings.update_mode);
                let (fixtures, profiles) = (&self.fixtures, &self.profiles);
                let htp = |item: Item, name: &str| {
                    let mode = resolve_mode(profiles, fixtures.get(&item.fixture)?)?;
                    Some(mode.item_logical(item.cell, name)?.kind == AttributeKind::Htp)
                };
                playback.store_tracked(at, values, mode, htp);
            } else if let Some(cue) = target.and_then(|at| playback.cues.get_mut(at)) {
                match record.mode {
                    Some(RecordMode::Replace) | None => {
                        // PAT-33: a parked fixture is not in the programmer; its data stays.
                        let parked =
                            |i: &Item| self.fixtures.get(&i.fixture).is_some_and(|f| f.parked);
                        let kept: Vec<_> = (cue.values.iter())
                            .filter(|(i, _)| parked(i))
                            .map(|(i, v)| (*i, v.clone()))
                            .collect();
                        cue.values = values;
                        for (item, attrs) in kept {
                            cue.values.entry(item).or_insert(attrs);
                        }
                        cue.dormant.retain(|i, _| parked(i)); // CUE-61
                    }
                    Some(RecordMode::Merge | RecordMode::QuickMerge) => {
                        for (fixture, attrs) in values {
                            cue.values.entry(fixture).or_default().extend(attrs);
                        }
                    }
                }
            }
            // CUE-61: a value stored now is on; an attribute is never both on and off.
            for cue in &mut playback.cues {
                let on = &cue.values;
                cue.dormant.retain(|item, attrs| {
                    if let Some(held) = on.get(item) {
                        attrs.retain(|name, _| !held.contains_key(name));
                    }
                    !attrs.is_empty()
                });
            }
            // FX-21: Merge and Update replace the effect per member and attribute, Replace all.
            if let Some(cue) = target.and_then(|at| playback.cues.get_mut(at)) {
                match record.mode {
                    Some(RecordMode::Replace) | None => cue.effects = effects,
                    Some(RecordMode::Merge | RecordMode::QuickMerge) => {
                        for e in &effects {
                            for o in &mut cue.effects {
                                if o.attributes.iter().any(|a| e.attributes.contains(a)) {
                                    o.drop_members(|m| e.members.contains(m));
                                    o.refresh();
                                }
                            }
                        }
                        cue.effects.retain(|o| !o.members.is_empty());
                        cue.effects.extend(effects);
                    }
                }
            }
        }
        // CUE-53: a running list shows the edit at the next tick; CUE-03, 05: the new cue is next.
        let added = new_number.filter(|_| record.cue.is_none());
        // CUE-01, 03: a memory on stage that becomes a list stands on its cue, so it keeps its output.
        let became = (self.playbacks.get(&id))
            .filter(|p| !was_list && p.is_cue_list())
            .and_then(|p| p.cues.first().map(|c| (c.number, p.cue_after(c.number))));
        if let Some(state) = self.states.get_mut(&id) {
            if let (Some((first, after)), true) = (became, state.is_active()) {
                state.run.current = Some(first);
                state.run.next = after;
            }
            let run = &mut state.run;
            run.edited = true;
            match (record.add, added) {
                (Some(AddCue::Insert), Some(n)) if run.current.is_some() && halfway.is_none() => {
                    run.next = Some(n); // CUE-05; CUE-74 leaves it
                }
                (Some(AddCue::Append), Some(n)) if run.current.is_some() && run.next.is_none() => {
                    run.next = Some(n);
                }
                _ => {}
            }
        }
        Ok(id)
    }

    /// PBK-49: does the palette hold a value for this attribute of this item?
    fn palette_resolves(&self, palette: &Palette, item: Item, name: &str) -> bool {
        let (Some(fixture), Some(mode)) =
            (self.fixtures.get(&item.fixture), self.mode_of(item.fixture))
        else {
            return false;
        };
        palette.resolve(item, fixture, mode, name).is_some()
    }

    /// PBK-49: the active playbacks whose current cue holds something the programmer touches, and
    /// the palettes that hold it; those the listed cues reference come first. What the cue holds
    /// is what Update would merge into it (CUE-52), so what is off is never read.
    pub fn update_targets(&self) -> UpdateTargets {
        let touched = self.contents(&ALL_GROUPS);
        let mut out = UpdateTargets::default();
        let mut referenced = BTreeSet::new();
        let mut ordered: Vec<&Playback> = self.playbacks().collect();
        ordered.sort_by_key(|p| (p.page, p.slot));
        for p in ordered {
            let state = self.states.get(&p.id);
            if !state.is_some_and(PlaybackState::is_active) {
                continue;
            }
            let Some((at, cue)) = cue_index(p, state).and_then(|at| Some((at, p.cues.get(at)?)))
            else {
                continue;
            };
            let held: Vec<(Item, String, Stored)> = if p.is_cue_list() && p.list.tracking {
                (p.cue_state(at).into_iter())
                    .flat_map(|(i, a)| a.into_iter().map(move |(n, (s, _))| (i, n.to_string(), s)))
                    .collect()
            } else {
                (cue.values.iter())
                    .flat_map(|(i, a)| a.iter().map(|(n, s)| (*i, n.clone(), *s)))
                    .collect()
            };
            if held
                .iter()
                .any(|(i, n, _)| touched.get(i).is_some_and(|a| a.contains_key(n)))
            {
                out.playbacks.push(UpdateTarget {
                    id: p.id,
                    cue: cue.number,
                });
                referenced.extend(held.iter().filter_map(|(_, _, s)| match s {
                    Stored::Reference(r) => Some(r.palette),
                    Stored::Value(_) => None,
                }));
            }
        }
        let mut palettes: Vec<&Palette> = (self.palettes.values())
            .filter(|p| {
                (touched.iter()).any(|(&i, a)| a.keys().any(|n| self.palette_resolves(p, i, n)))
            })
            .collect();
        palettes.sort_by_key(|p| (!referenced.contains(&p.id), p.number));
        out.palettes = palettes.into_iter().map(|p| p.number).collect();
        out
    }

    /// PBK-49: store what the programmer holds into the ticked palettes (what each holds for
    /// that fixture) and cues (QuickMerge, CUE-52), a palette first and its attributes left out of
    /// the cues so a reference stays. One undo step; a refusal changes nothing.
    pub fn update(
        &mut self,
        playbacks: &[UpdateTarget],
        palettes: &[u32],
        update_mode: Option<UpdateMode>,
    ) -> Result<(), CoreError> {
        let touched = self.contents(&ALL_GROUPS);
        if touched.is_empty() && self.programmer.effects.is_empty() {
            return Err(CoreError::NothingToRecordPlayback);
        }
        if playbacks.is_empty() && palettes.is_empty() {
            return Err(CoreError::ListRefused("Update: no targets".into()));
        }
        for &n in palettes {
            self.palette(n).ok_or(CoreError::UnknownPalette(n))?;
        }
        for t in playbacks {
            let p = (self.playbacks.get(&t.id)).ok_or(CoreError::UnknownPlayback(t.id))?;
            if !p.cues.iter().any(|c| c.number == t.cue) {
                return Err(CoreError::UnknownCue(t.cue));
            }
        }
        let mut taken = BTreeSet::new();
        for palette in palettes.iter().filter_map(|&n| self.palette(n)) {
            for (&item, attrs) in &touched {
                for name in attrs.keys() {
                    if self.palette_resolves(palette, item, name) {
                        taken.insert((item, name.clone()));
                    }
                }
            }
        }
        let before = self.edit_state();
        let result = self.update_stores(playbacks, palettes, update_mode, &taken);
        if result.is_err() {
            self.restore_edit_state(before);
        }
        result
    }

    fn update_stores(
        &mut self,
        playbacks: &[UpdateTarget],
        palettes: &[u32],
        update_mode: Option<UpdateMode>,
        taken: &BTreeSet<(Item, String)>,
    ) -> Result<(), CoreError> {
        let mut stored = false;
        let mut nothing = CoreError::NothingToRecordPlayback;
        let mut note = |r: Result<PlaybackId, CoreError>| match r {
            Ok(_) => {
                stored = true;
                Ok(())
            }
            Err(e @ (CoreError::NothingToRecord(_) | CoreError::NothingToRecordPlayback)) => {
                nothing = e;
                Ok(())
            }
            Err(e) => Err(e),
        };
        for &n in palettes {
            let Some(cell) = self.palette(n).map(Palette::cell) else {
                continue;
            };
            let record = Record {
                mask: Some(ALL_GROUPS.to_vec()),
                record_by: Some(RecordBy::Channel),
                mode: Some(RecordMode::QuickMerge),
                ..Record::at(cell)
            };
            note(self.record_palette_with(&record, true))?;
        }
        for t in playbacks {
            let Some((page, slot)) = self.playbacks.get(&t.id).map(|p| (p.page, p.slot)) else {
                continue;
            };
            let record = PlaybackRecord {
                mode: Some(RecordMode::QuickMerge),
                cue: Some(t.cue),
                update_mode,
                ..PlaybackRecord::at(page, slot)
            };
            note(self.record_playback_except(&record, taken))?;
        }
        if stored {
            Ok(())
        } else {
            Err(nothing)
        }
    }

    /// PBK-54: the legend of a cue a record creates; empty when `auto_legend` is off.
    fn auto_legend(&self, values: &Values) -> String {
        const SEP: &str = " · ";
        const MAX: usize = palette::MAX_LEGEND;
        if !self.settings.auto_legend {
            return String::new();
        }
        let fixtures: BTreeSet<FixtureId> = values.keys().map(|i| i.fixture).collect();
        if fixtures.is_empty() {
            return String::new();
        }
        let mut parts: Vec<String> = Vec::new();
        let group = self.groups.iter().find(|(id, members)| {
            let set: BTreeSet<FixtureId> = members.iter().map(|i| i.fixture).collect();
            set == fixtures && self.group_legends.get(id).is_some_and(|l| !l.is_empty())
        });
        if let Some((id, _)) = group {
            parts.extend(self.group_legends.get(id).cloned());
        }
        // (lowest attribute group it is referenced from, palette number) per palette.
        let mut keyed: BTreeMap<PaletteId, (AttributeGroup, u32)> = BTreeMap::new();
        for attrs in values.values() {
            for (name, stored) in attrs {
                let Stored::Reference(r) = stored else {
                    continue;
                };
                let Some(pal) = self.palettes.get(&r.palette) else {
                    continue;
                };
                let key = (self.attribute_group(name), pal.number);
                let slot = keyed.entry(r.palette).or_insert(key);
                *slot = (*slot).min(key);
            }
        }
        let mut keyed: Vec<_> = keyed.into_iter().collect();
        keyed.sort_by_key(|(_, k)| *k);
        for (id, _) in keyed {
            if let Some(pal) = self.palettes.get(&id).filter(|p| !p.legend.is_empty()) {
                parts.push(pal.legend.clone());
            }
        }
        if parts.is_empty() {
            let numbers: BTreeSet<u32> = fixtures
                .iter()
                .filter_map(|f| self.fixtures.get(f).map(|f| f.number))
                .collect();
            return if numbers.len() <= 3 {
                numbers
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            } else {
                format!("{} fixtures", fixtures.len())
            };
        }
        let joined = parts.join(SEP);
        if joined.chars().count() <= MAX {
            return joined;
        }
        while parts.len() > 1 {
            parts.pop();
            let cut = format!("{}…", parts.join(SEP));
            if cut.chars().count() <= MAX {
                return cut;
            }
        }
        let first: String = parts.concat().chars().take(MAX - 1).collect();
        format!("{first}…")
    }

    /// PBK-12: a new cue with the times of the settings and link `Wait`.
    fn new_cue(&self, values: Values, number: CueNumber) -> Cue {
        let s = &self.settings;
        Cue {
            delay: s.cue_delay,
            fade_in: s.cue_fade_in,
            fade_out: s.cue_fade_out,
            delay_out: s.cue_delay_out,
            overlap: s.cue_overlap,
            number,
            ..Cue::new(values)
        }
    }

    /// FX-54: the factor of size masters 1–4: the fader (Flash lifts it to full) times the scale.
    fn size_factors(&self) -> [f32; 4] {
        let mut out = [1.0; 4];
        for (id, p) in &self.playbacks {
            let Some(Master::Size(m)) = &p.master else {
                continue;
            };
            let slot = usize::from(m.number).checked_sub(1);
            if let Some(f) = slot.and_then(|i| out.get_mut(i)) {
                *f = self.effective_size(*id).unwrap_or(1.0);
            }
        }
        out
    }

    /// CUE-35, 36: is a master of this kind with this number on a handle?
    fn master_in_use(&self, kind: MasterKind, number: u8) -> bool {
        (self.playbacks.values())
            .filter_map(|p| p.master.as_ref())
            .any(|m| m.kind() == Some(kind) && m.number() == number)
    }

    /// CUE-35, 36, IPC-26: the lowest number of this kind no master uses; `None` when all are.
    pub fn free_master_number(&self, kind: MasterKind) -> Option<u8> {
        (1..=kind.max()).find(|&n| !self.master_in_use(kind, n))
    }

    /// CUE-35, 36: put a speed master on an empty handle. The number is 1–8 for BPM and 1–4 for
    /// Rate, and not used by another master of its kind.
    pub fn record_master(
        &mut self,
        page: u16,
        slot: u16,
        kind: MasterKind,
        number: u8,
    ) -> Result<PlaybackId, CoreError> {
        kind.check_number(number)?;
        let master = Master::new(kind, number);
        if self.master_in_use(kind, number) {
            return Err(CoreError::InvalidCommand(format!(
                "{master} is already in use"
            )));
        }
        self.check_empty_handle(page, slot)?;
        let id = self.playback_next_id;
        self.add_playback(Playback {
            kind: match kind {
                MasterKind::Bpm => PlaybackKind::BpmMaster,
                MasterKind::Rate => PlaybackKind::RateMaster,
                MasterKind::Size => PlaybackKind::SizeMaster,
            },
            master: Some(master),
            cues: Vec::new(),
            ..Playback::new(id, page, slot, Values::new())
        });
        Ok(id)
    }

    /// GRM-01: put a group master of `group` on an empty handle. A group may have several.
    pub fn record_group_master(
        &mut self,
        page: u16,
        slot: u16,
        group: GroupId,
    ) -> Result<PlaybackId, CoreError> {
        if !self.groups.contains_key(&group) {
            return Err(CoreError::UnknownGroup(group));
        }
        self.check_empty_handle(page, slot)?;
        let id = self.playback_next_id;
        self.add_playback(Playback {
            kind: PlaybackKind::GroupMaster,
            master: Some(Master::Group(GroupMaster::new(group))),
            cues: Vec::new(),
            ..Playback::new(id, page, slot, Values::new())
        });
        Ok(id)
    }

    /// GRM-21: point a group master at another group; everything else of it stays. Taken
    /// fixtures outside the new group are let go by the next tick (`follow_take_over`).
    pub fn set_master_group(&mut self, id: PlaybackId, group: GroupId) -> Result<(), CoreError> {
        let known = self.groups.contains_key(&group);
        let playback = self.playback_mut(id)?;
        let Some(Master::Group(m)) = &mut playback.master else {
            return Err(CoreError::NotAGroupMaster(id));
        };
        if !known {
            return Err(CoreError::UnknownGroup(group));
        }
        m.group = group;
        Ok(())
    }

    fn playback_mut(&mut self, id: PlaybackId) -> Result<&mut Playback, CoreError> {
        self.playbacks
            .get_mut(&id)
            .filter(|_| !hidden(id))
            .ok_or(CoreError::UnknownPlayback(id))
    }

    /// CUE-07: remove a cue; the last one stays.
    pub fn delete_cue(&mut self, id: PlaybackId, cue: CueNumber) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let at = (playback.cues.iter().position(|c| c.number == cue))
            .ok_or(CoreError::UnknownCue(cue))?;
        if playback.cues.len() == 1 {
            return Err(CoreError::LastCue(cue));
        }
        playback.cues.remove(at);
        // The cue after the deleted one is next when that was (CUE-07); tracking follows (CUE-53).
        let after = playback.cue_after(cue);
        if let Some(run) = self.states.get_mut(&id).map(|s| &mut s.run) {
            if run.next == Some(cue) {
                run.next = after;
            }
            run.edited = true;
        }
        self.timeline_follow_cues(id, |n| (n != cue).then_some(n)); // TML-03
        Ok(())
    }

    /// CUE-63: remove several cues; refused as a whole when one is unknown or when they are
    /// every cue of the playback.
    pub fn delete_cues(&mut self, id: PlaybackId, cues: &[CueNumber]) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let cues: BTreeSet<_> = cues.iter().copied().collect();
        let first = *cues
            .first()
            .ok_or_else(|| CoreError::InvalidCommand("expected at least one cue".to_string()))?;
        if let Some(&c) = cues
            .iter()
            .find(|c| !playback.cues.iter().any(|x| x.number == **c))
        {
            return Err(CoreError::UnknownCue(c));
        }
        if cues.len() >= playback.cues.len() {
            return Err(CoreError::LastCue(cues.last().copied().unwrap_or(first)));
        }
        for c in cues {
            self.delete_cue(id, c)?;
        }
        Ok(())
    }

    /// CUE-08: give a cue a free number; it moves to its place in the order.
    pub fn renumber_cue(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        to: CueNumber,
    ) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        check_new_cue_number(playback, to)?;
        (playback.cues.iter_mut().find(|c| c.number == cue))
            .ok_or(CoreError::UnknownCue(cue))?
            .number = to;
        playback.cues.sort_by_key(|c| c.number);
        if let Some(run) = self.states.get_mut(&id).map(|s| &mut s.run) {
            run.renumbered(|n| if n == cue { to } else { n }); // CUE-08
            run.edited = true;
        }
        self.timeline_follow_cues(id, |n| Some(if n == cue { to } else { n })); // TML-03
        Ok(())
    }

    /// CUE-08: number every cue 1, 2, 3 … in their order.
    pub fn renumber_cues(&mut self, id: PlaybackId) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let numbers: Option<Vec<CueNumber>> = (1u32..)
            .map(|n| CueNumber::new(f64::from(n)))
            .take(playback.cues.len())
            .collect();
        let numbers = numbers.ok_or(CoreError::InvalidCueNumber)?;
        let old: Vec<CueNumber> = playback.cues.iter().map(|c| c.number).collect();
        for (cue, &number) in playback.cues.iter_mut().zip(&numbers) {
            cue.number = number;
        }
        if let Some(run) = self.states.get_mut(&id).map(|s| &mut s.run) {
            let to = |n: CueNumber| {
                old.iter()
                    .position(|&o| o == n)
                    .and_then(|i| numbers.get(i))
            };
            run.renumbered(|n| to(n).copied().unwrap_or(n)); // CUE-08
            run.edited = true;
        }
        self.timeline_follow_cues(id, |n| {
            Some(
                (old.iter().position(|&o| o == n))
                    .and_then(|i| numbers.get(i))
                    .copied()
                    .unwrap_or(n),
            )
        }); // TML-03
        Ok(())
    }

    /// CUE-08: copy a cue to a free number of the same playback.
    pub fn copy_cue(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        to: CueNumber,
    ) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        check_new_cue_number(playback, to)?;
        let copy = Cue {
            number: to,
            ..(playback.cues.iter().find(|c| c.number == cue))
                .ok_or(CoreError::UnknownCue(cue))?
                .clone()
        };
        playback.cues.push(copy);
        playback.cues.sort_by_key(|c| c.number);
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true; // CUE-53
        }
        Ok(())
    }

    /// CUE-69: move a block of cues to `to`, `to` + 1, … (or after the last cue) of this list
    /// or of `target`; refused as a whole, changing nothing.
    pub fn move_cues(
        &mut self,
        id: PlaybackId,
        cues: &[CueNumber],
        to: BlockTo,
        target: Option<PlaybackId>,
    ) -> Result<(), CoreError> {
        self.block_cues(id, cues, to, target, false)
    }

    /// CUE-69: copy a block of cues whole to `to`, `to` + 1, … (or after the last cue).
    pub fn copy_cues(
        &mut self,
        id: PlaybackId,
        cues: &[CueNumber],
        to: BlockTo,
        target: Option<PlaybackId>,
    ) -> Result<(), CoreError> {
        self.block_cues(id, cues, to, target, true)
    }

    /// CUE-69: what `move_cues` and `copy_cues` share; everything is checked before anything
    /// changes.
    fn block_cues(
        &mut self,
        id: PlaybackId,
        cues: &[CueNumber],
        to: BlockTo,
        target: Option<PlaybackId>,
        copy: bool,
    ) -> Result<(), CoreError> {
        let source = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let block: BTreeSet<_> = cues.iter().copied().collect();
        if block.is_empty() {
            return Err(CoreError::InvalidCommand(
                "expected at least one cue".to_string(),
            ));
        }
        if let Some(&c) = block
            .iter()
            .find(|c| !source.cues.iter().any(|x| x.number == **c))
        {
            return Err(CoreError::UnknownCue(c));
        }
        let tid = target.unwrap_or(id);
        let dest = (self.playbacks.get(&tid)).ok_or(CoreError::UnknownPlayback(tid))?;
        if !is_list(dest) {
            return Err(CoreError::NotACueList(tid));
        }
        let start = match to {
            BlockTo::Number(n) => n,
            BlockTo::End => {
                let last = dest.cues.last().map_or(0.0, |c| c.number.as_f64());
                CueNumber::new(last.floor() + 1.0).ok_or(CoreError::InvalidCueNumber)?
            }
        };
        if !start.is_valid() {
            return Err(CoreError::InvalidCueNumber);
        }
        let numbers = (0..block.len())
            .map(|i| CueNumber::new(start.as_f64() + i as f64).filter(|n| n.is_valid()))
            .collect::<Option<Vec<_>>>()
            .ok_or(CoreError::InvalidCueNumber)?;
        let same = tid == id;
        let moving = !copy && same;
        if let Some(n) = numbers.iter().find(|n| {
            (dest.cues.iter()).any(|c| c.number == **n && !(moving && block.contains(&c.number)))
        }) {
            return Err(CoreError::ListRefused(format!(
                "Q{n} is in the way: renumber or pick another number"
            )));
        }
        if !copy && !same {
            if block.len() >= source.cues.len() {
                let last = block.last().copied().unwrap_or_default();
                return Err(CoreError::LastCue(last));
            }
            let live = self.states.get(&id).and_then(|s| s.run.current);
            if let Some(c) = live.filter(|c| block.contains(c)) {
                return Err(CoreError::ListRefused(format!(
                    "Q{c} is live on {}.{}",
                    source.page, source.slot
                )));
            }
        }
        let renamed: Vec<Cue> = (source.cues.iter().filter(|c| block.contains(&c.number)))
            .zip(&numbers)
            .map(|(c, &number)| Cue {
                number,
                ..c.clone()
            })
            .collect();
        let map: BTreeMap<CueNumber, CueNumber> =
            block.iter().copied().zip(numbers.iter().copied()).collect();
        if !copy {
            let playback = self.playback_mut(id)?;
            playback.cues.retain(|c| !block.contains(&c.number));
        }
        let playback = self.playback_mut(tid)?;
        playback.cues.extend(renamed);
        playback.cues.sort_by_key(|c| c.number);
        if moving {
            if let Some(run) = self.states.get_mut(&id).map(|s| &mut s.run) {
                run.renumbered(|n| map.get(&n).copied().unwrap_or(n));
            }
            // TML-03
            self.timeline_follow_cues(id, |n| Some(map.get(&n).copied().unwrap_or(n)));
        } else if !copy {
            // TML-03
            self.timeline_follow_cues(id, |n| (!block.contains(&n)).then_some(n));
            // The cue after a moved-out next cue is next (as `delete_cue`).
            let after =
                (self.playbacks.get(&id)).zip(self.states.get(&id).and_then(|s| s.run.next));
            let after = after
                .filter(|(_, next)| block.contains(next))
                .and_then(|(p, next)| p.cue_after(next));
            if let Some(run) = self.states.get_mut(&id).map(|s| &mut s.run) {
                if run.next.is_some_and(|n| block.contains(&n)) {
                    run.next = after;
                }
            }
        }
        for touched in [id, tid] {
            if let Some(state) = self.states.get_mut(&touched) {
                state.run.edited = true; // CUE-53
            }
        }
        Ok(())
    }

    /// CUE-54: the state of a cue per fixture and attribute, with the cue each value is hard in.
    pub fn cue_view(&self, id: PlaybackId, cue: CueNumber) -> Result<CueView, CoreError> {
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let at = (playback.cues.iter().position(|c| c.number == cue))
            .ok_or(CoreError::UnknownCue(cue))?;
        let mut view = CueView::new();
        for (fixture, attributes) in playback.cue_state(at) {
            for (name, (value, i)) in attributes {
                let from = playback.cues.get(i).map_or(cue, |c| c.number);
                (view.entry(fixture).or_default())
                    .insert(name.to_string(), CueValue { value, from });
            }
        }
        Ok(view)
    }

    /// CUE-59: the effect entries of a cue's state (FX-27) with the cue each is hard in.
    pub fn cue_effects(&self, id: PlaybackId, cue: CueNumber) -> Result<Vec<CueEffect>, CoreError> {
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let at = (playback.cues.iter().position(|c| c.number == cue))
            .ok_or(CoreError::UnknownCue(cue))?;
        let hard = |entry: &effect::Entry| {
            (playback.cues.iter().take(at + 1).rev())
                .find(|c| c.effects.iter().any(|e| e.id == entry.id))
                .map_or(cue, |c| c.number)
        };
        Ok(playback
            .effect_state(at)
            .into_iter()
            .map(|entry| CueEffect {
                from: hard(&entry),
                entry,
            })
            .collect())
    }

    /// CUE-59: take a hard effect entry out of a cue; refused, changing nothing, when the cue
    /// does not hold it. On stage at once (CUE-53).
    pub fn remove_cue_effect(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        entry: EntryId,
    ) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let cue = (playback.cues.iter_mut())
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        let before = cue.effects.len();
        cue.effects.retain(|e| e.id != entry);
        if cue.effects.len() == before {
            return Err(CoreError::InvalidCommand(format!(
                "Q{} holds no effect {entry} of its own",
                cue.number
            )));
        }
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true;
        }
        self.follow_cue_effects();
        Ok(())
    }

    /// CUE-54: take a hard value (or all of a fixture's) out of a cue so it tracks from earlier
    /// cues again; refused, changing nothing, when the cue does not hold it. On stage at once
    /// (CUE-53).
    pub fn remove_cue_value(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        item: Item,
        attribute: Option<&str>,
    ) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let cue = (playback.cues.iter_mut())
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        let held = cue.values.get_mut(&item);
        let removed = match (held, attribute) {
            (Some(_), None) => cue.values.remove(&item).is_some(),
            (Some(attributes), Some(name)) => {
                let removed = attributes.remove(name).is_some();
                if attributes.is_empty() {
                    cue.values.remove(&item);
                }
                removed
            }
            (None, _) => false,
        };
        // CUE-60: a whole item also leaves the members of the cue's own effect entries.
        let member = attribute.is_none() && cue.effects.iter().any(|e| e.members.contains(&item));
        if member {
            effect::Entry::retire(&mut cue.effects, |m| *m == item);
        }
        if !(removed || member) {
            let what = match (attribute, item.cell) {
                (Some(name), _) => name.to_string(),
                (None, Some(_)) => item.to_string(),
                (None, None) => format!("fixture {item}"),
            };
            return Err(CoreError::InvalidCommand(format!(
                "Q{} holds no {what} of its own",
                cue.number
            )));
        }
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true;
        }
        self.follow_cue_effects();
        Ok(())
    }

    /// CUE-61: move one attribute (or all of an item's) between the cue's values and what is off.
    pub fn set_cue_off(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        item: Item,
        attribute: Option<&str>,
        off: bool,
    ) -> Result<(), CoreError> {
        let playback = self.playback_mut(id)?;
        let cue = (playback.cues.iter_mut())
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        let (from, to) = match off {
            true => (&mut cue.values, &mut cue.dormant),
            false => (&mut cue.dormant, &mut cue.values),
        };
        let moved = match (from.get_mut(&item), attribute) {
            (Some(_), None) => from.remove(&item),
            (Some(attributes), Some(name)) => {
                let one = attributes.remove_entry(name);
                let rest = attributes.is_empty();
                if rest {
                    from.remove(&item);
                }
                one.map(|(k, v)| BTreeMap::from([(k, v)]))
            }
            (None, _) => None,
        };
        let Some(moved) = moved else {
            let what = match (attribute, item.cell) {
                (Some(name), _) => name.to_string(),
                (None, Some(_)) => item.to_string(),
                (None, None) => format!("fixture {item}"),
            };
            let tail = if off { "of its own" } else { "that is off" };
            return Err(CoreError::InvalidCommand(format!(
                "Q{} holds no {what} {tail}",
                cue.number
            )));
        };
        to.entry(item).or_default().extend(moved);
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true;
        }
        Ok(())
    }

    /// CUE-49, IPC-56: the same change to several cues; one unknown cue or bad value refuses all.
    pub fn change_cues(
        &mut self,
        id: PlaybackId,
        cues: &[CueNumber],
        change: &CueChange,
    ) -> Result<(), CoreError> {
        let pb = self.playback(id).ok_or(CoreError::UnknownPlayback(id))?;
        if let Some(n) = cues
            .iter()
            .find(|n| !pb.cues.iter().any(|c| c.number == **n))
        {
            return Err(CoreError::UnknownCue(*n));
        }
        // change_cue validates before it mutates and the change is the same each time, so a bad value refuses on the first cue.
        cues.iter()
            .try_for_each(|n| self.change_cue(id, *n, change))
    }

    /// CUE-09, 51: change one cue's legend, times, link, tracking and group times; refused as a
    /// whole when one is out of range.
    pub fn change_cue(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        change: &CueChange,
    ) -> Result<(), CoreError> {
        if let Some(legend) = &change.legend {
            check_legend(legend)?;
        }
        for time in [
            change.delay,
            change.fade_in,
            change.fade_out.flatten(),
            change.delay_out.flatten(),
        ]
        .into_iter()
        .flatten()
        {
            check_time(time)?;
        }
        if let Some(overlap) = change.overlap {
            check_overlap(overlap)?;
        }
        if let Some(link) = &change.link {
            check_link(link)?;
        }
        if let Some(times) = &change.group_times {
            check_group_times(times)?;
        }
        let cue = (self.playback_mut(id)?.cues.iter_mut())
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        if let Some(v) = &change.legend {
            cue.legend = v.clone();
        }
        if let Some(v) = change.delay {
            cue.delay = v;
        }
        if let Some(v) = change.fade_in {
            cue.fade_in = v;
        }
        if let Some(v) = change.fade_out {
            cue.fade_out = v;
        }
        if let Some(v) = change.delay_out {
            cue.delay_out = v;
        }
        if let Some(v) = change.overlap {
            cue.overlap = v;
        }
        if let Some(v) = change.link {
            cue.link = v;
        }
        if let Some(v) = change.track {
            cue.track = v;
        }
        if let Some(v) = &change.group_times {
            cue.group_times = v.clone();
        }
        if let Some(v) = change.mid {
            cue.mid = v;
        }
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true; // CUE-53: a track change shows on the next tick
        }
        Ok(())
    }

    /// PRG-81: the positions of the cue's items; its order, or the user-number order if it has none.
    fn cue_ranks(&self, cue: &Cue) -> BTreeMap<Item, u32> {
        stagger_ranks(
            &cue.order,
            (cue.values.keys()).filter_map(|i| Some((self.fixtures.get(&i.fixture)?.number, *i))),
        )
    }

    /// PRG-80: the order a record stores for `values`: the selection's positions under its grid,
    /// then the recorded items outside it in user-number order. No selection, no order.
    fn recorded_order(&self, values: &Values) -> BTreeMap<Item, u32> {
        let selection = self.programmer.items();
        if selection.is_empty() {
            return BTreeMap::new();
        }
        let mut order: BTreeMap<Item, u32> = (selection.iter().zip(self.programmer.positions()))
            .filter(|(i, _)| values.contains_key(i))
            .map(|(&i, &k)| (i, k))
            .collect();
        let mut rest: Vec<(u32, Item)> = (values.keys())
            .filter(|i| !order.contains_key(i))
            .filter_map(|i| Some((self.fixtures.get(&i.fixture)?.number, *i)))
            .collect();
        rest.sort_unstable();
        let n = self.programmer.position_count();
        for (k, (_, item)) in (n..).zip(rest) {
            order.insert(item, k);
        }
        order
    }

    /// PRG-81: put the cue's items in a new order. The given items take their positions, the
    /// others follow in their old order. An item the cue lacks or a negative position is refused.
    pub fn set_cue_order(
        &mut self,
        id: PlaybackId,
        cue: CueNumber,
        order: &BTreeMap<Item, i64>,
    ) -> Result<(), CoreError> {
        let found = (self.playbacks.get(&id))
            .ok_or(CoreError::UnknownPlayback(id))?
            .cues
            .iter()
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        let mut new = BTreeMap::new();
        for (&item, &k) in order {
            if !found.values.contains_key(&item) {
                return Err(CoreError::InvalidCommand(format!(
                    "{item} is not in cue {cue}"
                )));
            }
            let k = u32::try_from(k).map_err(|_| {
                CoreError::InvalidCommand(format!("{item}: position {k} is out of range"))
            })?;
            new.insert(item, k);
        }
        let old = self.cue_ranks(found);
        let ranks: BTreeSet<u32> = (old.iter())
            .filter(|(i, _)| !new.contains_key(i))
            .map(|(_, &k)| k)
            .collect();
        let first = new.values().max().map_or(0, |m| m.saturating_add(1));
        for (&item, k) in &old {
            if let (false, Some(rank)) =
                (new.contains_key(&item), ranks.iter().position(|r| r == k))
            {
                new.insert(
                    item,
                    first.saturating_add(u32::try_from(rank).unwrap_or(u32::MAX)),
                );
            }
        }
        let target = (self.playback_mut(id)?.cues.iter_mut())
            .find(|c| c.number == cue)
            .ok_or(CoreError::UnknownCue(cue))?;
        target.order = new;
        if let Some(state) = self.states.get_mut(&id) {
            state.run.edited = true;
        }
        Ok(())
    }

    /// PBK-14, CUE-23, CUE-37: a new playback (new id) on an empty handle with the same cues,
    /// legend, icon, halo and options. A master gets the next free number of its kind.
    pub fn copy_playback(
        &mut self,
        id: PlaybackId,
        page: u16,
        slot: u16,
    ) -> Result<PlaybackId, CoreError> {
        let mut source = self
            .playbacks
            .get(&id)
            .ok_or(CoreError::UnknownPlayback(id))?
            .clone();
        self.check_empty_handle(page, slot)?;
        // A group master keeps its group and options; a speed master gets a free number.
        if let Some((kind, master)) = (source.master.as_mut()).and_then(|m| Some((m.kind()?, m))) {
            let free = self.free_master_number(kind);
            master.set_number(free.ok_or_else(|| {
                CoreError::InvalidCommand(format!("no free {master} number left"))
            })?);
        }
        let new = self.playback_next_id;
        self.add_playback(Playback {
            id: new,
            page,
            slot,
            ..source
        });
        Ok(new)
    }

    /// PBK-14: change only the home handle, so a running playback keeps running.
    pub fn move_playback(&mut self, id: PlaybackId, page: u16, slot: u16) -> Result<(), CoreError> {
        if !self.playbacks.contains_key(&id) {
            return Err(CoreError::UnknownPlayback(id));
        }
        self.check_empty_handle(page, slot)?;
        if let Some(playback) = self.playbacks.get_mut(&id) {
            playback.page = page;
            playback.slot = slot;
        }
        Ok(())
    }

    /// PBK-14: remove a playback; it leaves the merge with its state. The id is never reused.
    pub fn delete_playback(&mut self, id: PlaybackId) -> Result<(), CoreError> {
        if hidden(id) {
            return Err(CoreError::UnknownPlayback(id));
        }
        if !self.playbacks.contains_key(&id) {
            return Err(CoreError::UnknownPlayback(id));
        }
        self.timeline_deleted(id); // TML-14: the running one is released first
        self.playbacks.remove(&id);
        self.states.remove(&id);
        self.timeline_forget(id); // TML-03
        if self.unfold.is_some_and(|(list, _)| list == id) {
            self.leave_unfold(); // CUE-73
        }
        // EZY-03: its tiles go, the sections stay.
        for section in &mut self.easy.sections {
            section.tiles.retain(|t| t.playback != Some(id));
        }
        Ok(())
    }

    /// EZY-01.
    pub fn easy(&self) -> &EasyView {
        &self.easy
    }

    /// EZY-02: replace the sections, keep the code. Checks everything first; a refusal changes
    /// nothing.
    pub fn set_easy(&mut self, sections: Vec<Section>) -> Result<(), CoreError> {
        let bad = |m: &str| Err(CoreError::InvalidEasy(m.to_string()));
        if sections.len() > 8 {
            return bad("An Easy view has at most 8 sections");
        }
        if sections.iter().map(|s| s.tiles.len()).sum::<usize>() > 48 {
            return bad("An Easy view has at most 48 tiles");
        }
        for section in &sections {
            if !(1..=32).contains(&section.name.chars().count()) {
                return bad("A section name is 1 to 32 characters");
            }
            if section.tiles.len() > 24 {
                return bad("A section has at most 24 tiles");
            }
            for tile in &section.tiles {
                if tile.legend.as_ref().is_some_and(|l| l.chars().count() > 24) {
                    return bad("A tile legend is at most 24 characters");
                }
                if tile.max.is_some_and(|m| !(1.0..=100.0).contains(&m)) {
                    return bad("A tile max is 1 to 100 percent");
                }
                match tile.kind {
                    TileKind::Unknown => return bad("Unknown tile kind"),
                    TileKind::GrandMaster | TileKind::Blackout => {}
                    kind => {
                        let Some(p) = tile.playback.and_then(|id| self.playbacks.get(&id)) else {
                            return bad("A tile needs a playback that exists");
                        };
                        if p.kind == PlaybackKind::Timeline {
                            return bad("A timeline cannot be on a tile yet");
                        }
                        if kind == TileKind::List && !is_list(p) {
                            return bad("A list tile needs a cue list or a chase");
                        }
                    }
                }
            }
        }
        self.easy.sections = sections;
        Ok(())
    }

    /// EZY-06..08: the tile at (section, tile), copied out.
    fn easy_tile(&self, section: usize, tile: usize) -> Result<crate::easy::Tile, CoreError> {
        (self.easy.sections.get(section))
            .and_then(|s| s.tiles.get(tile))
            .cloned()
            .ok_or_else(|| CoreError::InvalidEasy("No such Easy tile".to_string()))
    }

    /// EZY-06, 07, 08: a tap on a tile. Look: on or off (a solo section turns its other looks
    /// off); list: Go (a list at fader 0 gets its fader raised) or Back; Blackout: toggles DBO.
    pub fn easy_tap(
        &mut self,
        section: usize,
        tile: usize,
        button: Option<EasyButton>,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        let t = self.easy_tile(section, tile)?;
        let bad = |m: &str| Err(CoreError::InvalidEasy(m.to_string()));
        let id = t.playback.unwrap_or_default();
        match t.kind {
            TileKind::Look => {
                let on =
                    (self.states.get(&id)).is_some_and(|s| s.activated.is_some() && s.level > 0.0);
                if on {
                    return self.set_fader(id, 0.0, now);
                }
                // FX-112: a dip leaves the looks up, the one it dips may be among them.
                let solo = self.easy.sections.get(section).is_some_and(|s| s.solo)
                    && !self.fires_only_dips(id);
                let others: Vec<PlaybackId> = (self.easy.sections.get(section))
                    .filter(|_| solo)
                    .map(|s| {
                        (s.tiles.iter())
                            .filter(|o| o.kind == TileKind::Look)
                            .filter_map(|o| o.playback)
                            .filter(|&p| p != id)
                            .collect()
                    })
                    .unwrap_or_default();
                for other in others {
                    self.set_fader(other, 0.0, now)?;
                }
                self.set_fader(id, 1.0, now)
            }
            TileKind::List => match button {
                None => bad("A list tile needs a button"),
                Some(EasyButton::Back) => self.cuelist(Some(id), ListAction::Back, now),
                Some(EasyButton::Go) => {
                    let off = self.states.get(&id).is_none_or(|s| s.level <= 0.0);
                    self.cuelist(Some(id), ListAction::Go, now)?;
                    if off {
                        self.set_fader(id, 1.0, now)?;
                    }
                    Ok(())
                }
            },
            TileKind::Blackout => {
                self.set_dbo(!self.dbo());
                Ok(())
            }
            _ => bad("This tile is not tapped"),
        }
    }

    /// EZY-08: a level on a Fader or Grand Master tile, capped at the tile's max.
    pub fn easy_level(
        &mut self,
        section: usize,
        tile: usize,
        level: f32,
        now: Timestamp,
    ) -> Result<(), CoreError> {
        let t = self.easy_tile(section, tile)?;
        if !(0.0..=1.0).contains(&level) {
            return Err(CoreError::InvalidLevel(level));
        }
        let level = level.min(t.max.map_or(1.0, |m| m / 100.0));
        match (t.kind, t.playback) {
            (TileKind::Fader, Some(id)) => self.set_fader(id, level, now),
            (TileKind::GrandMaster, _) => self.set_grand_master(level),
            _ => Err(CoreError::InvalidEasy("This tile has no level".to_string())),
        }
    }

    /// EZY-04: `None` clears the code.
    pub fn set_easy_code(&mut self, code: Option<&str>) -> Result<(), CoreError> {
        if code
            .is_some_and(|c| !(1..=8).contains(&c.len()) || !c.chars().all(|c| c.is_ascii_digit()))
        {
            return Err(CoreError::InvalidEasy(
                "The Easy code is 1 to 8 digits".to_string(),
            ));
        }
        self.easy.code = code.map(str::to_string);
        Ok(())
    }

    /// PBK-50: the sources in handle order with the handle each lands on. Refuses an empty or
    /// unknown list, `Retain` over several pages and any target outside the pages.
    fn playback_block(
        &self,
        ids: &[PlaybackId],
        page: u16,
        slot: u16,
        layout: Layout,
    ) -> Result<Vec<(PlaybackId, u16, u16)>, CoreError> {
        let mut src = Vec::new();
        for &id in ids {
            let p = self
                .playbacks
                .get(&id)
                .ok_or(CoreError::UnknownPlayback(id))?;
            src.push((p.page, p.slot, id));
        }
        src.sort_unstable();
        src.dedup_by_key(|s| s.2);
        let first = src.first().ok_or_else(|| {
            CoreError::InvalidCommand("expected at least one playback".to_string())
        })?;
        let pages = src.iter().map(|s| s.0).collect::<BTreeSet<_>>().len();
        if layout == Layout::Retain && pages > 1 {
            return Err(CoreError::SourcesOnPages(pages));
        }
        let lowest = first.1;
        let mut block = Vec::new();
        for (i, &(_, s, id)) in src.iter().enumerate() {
            let offset = match layout {
                Layout::Retain => s.saturating_sub(lowest),
                Layout::Bunch => u16::try_from(i).unwrap_or(u16::MAX),
            };
            let target = slot.saturating_add(offset);
            self.handle_target(page, target)?;
            block.push((id, page, target));
        }
        Ok(block)
    }

    /// PBK-50: copy several playbacks onto empty handles; the new ids come back in handle
    /// order. All or nothing.
    pub fn copy_playbacks(
        &mut self,
        ids: &[PlaybackId],
        page: u16,
        slot: u16,
        layout: Layout,
    ) -> Result<Vec<PlaybackId>, CoreError> {
        let block = self.playback_block(ids, page, slot, layout)?;
        for &(_, p, s) in &block {
            self.check_empty_handle(p, s)?;
        }
        // PBK-53: a whole page copied onto a page without a legend brings its legend.
        let ids_set: BTreeSet<_> = ids.iter().copied().collect();
        let whole = self.whole_pages(&ids_set);
        let legend = match whole.as_slice() {
            [p] if *p != page && self.page_legend(page) == Some("") => {
                self.page_legend(*p).unwrap_or("").to_string()
            }
            _ => String::new(),
        };
        let next = self.playback_next_id;
        let mut new = Vec::new();
        for (id, p, s) in block {
            match self.copy_playback(id, p, s) {
                Ok(n) => new.push(n),
                Err(e) => {
                    for n in new {
                        self.playbacks.remove(&n);
                        self.states.remove(&n);
                    }
                    self.playback_next_id = next;
                    return Err(e);
                }
            }
        }
        // Checked above to be an empty legend of a real page; nothing can refuse it now.
        if let Some(l) = (!legend.is_empty())
            .then(|| usize::from(page).checked_sub(1))
            .flatten()
            .and_then(|i| self.page_legends.get_mut(i))
        {
            *l = legend;
        }
        Ok(new)
    }

    /// PBK-53: the pages all of whose playbacks are in `ids`.
    fn whole_pages(&self, ids: &BTreeSet<PlaybackId>) -> Vec<u16> {
        let mut pages: BTreeSet<u16> = ids
            .iter()
            .filter_map(|id| self.playbacks.get(id).map(|p| p.page))
            .collect();
        pages.retain(|&pg| {
            self.playbacks
                .iter()
                .all(|(id, p)| p.page != pg || ids.contains(id))
        });
        pages.into_iter().collect()
    }

    /// PBK-50, 51: move several playbacks (ids and running state kept). With `swap` a playback
    /// in the way takes a handle the block leaves free. All or nothing.
    pub fn move_playbacks(
        &mut self,
        ids: &[PlaybackId],
        page: u16,
        slot: u16,
        layout: Layout,
        swap: bool,
    ) -> Result<(), CoreError> {
        let block = self.playback_block(ids, page, slot, layout)?;
        let moving: BTreeSet<_> = block.iter().map(|b| b.0).collect();
        let mut in_way = Vec::new();
        for &(_, p, s) in &block {
            let Some(o) = self.handle_target(p, s)?.filter(|o| !moving.contains(o)) else {
                continue;
            };
            let home = self.playbacks.get(&o).map_or((p, s), |x| (x.page, x.slot));
            if !swap {
                return Err(CoreError::HandleUsed { page: p, slot: s });
            }
            if home != (p, s) {
                return Err(CoreError::HandleLocked {
                    page: p,
                    slot: s,
                    by_page: home.0,
                    by_slot: home.1,
                });
            }
            in_way.push((home, o));
        }
        in_way.sort_unstable();
        let mut freed = Vec::new();
        for id in &moving {
            if let Some(h) = self.playbacks.get(id).map(|x| (x.page, x.slot)) {
                if !block.iter().any(|&(_, p, s)| (p, s) == h) {
                    freed.push(h);
                }
            }
        }
        freed.sort_unstable();
        if in_way.len() > freed.len() {
            let ((p, s), _) = in_way.get(freed.len()).copied().unwrap_or_default();
            return Err(CoreError::HandleUsed { page: p, slot: s });
        }
        let moves = block.into_iter().map(|(id, p, s)| (id, (p, s)));
        let swaps = in_way.into_iter().map(|(_, o)| o).zip(freed);
        for (id, (p, s)) in moves.chain(swaps) {
            if let Some(pb) = self.playbacks.get_mut(&id) {
                pb.page = p;
                pb.slot = s;
            }
        }
        Ok(())
    }

    /// PBK-50: delete several playbacks; refused as a whole when one is unknown.
    pub fn delete_playbacks(&mut self, ids: &[PlaybackId]) -> Result<(), CoreError> {
        let ids: BTreeSet<_> = ids.iter().copied().collect();
        if ids.is_empty() {
            return Err(CoreError::InvalidCommand(
                "expected at least one playback".to_string(),
            ));
        }
        if let Some(&id) = ids.iter().find(|id| !self.playbacks.contains_key(id)) {
            return Err(CoreError::UnknownPlayback(id));
        }
        let whole = self.whole_pages(&ids);
        for id in ids {
            self.delete_playback(id)?;
        }
        for page in whole {
            if let Some(l) = usize::from(page)
                .checked_sub(1)
                .and_then(|i| self.page_legends.get_mut(i))
            {
                l.clear();
            }
        }
        Ok(())
    }

    /// PBK-24, 36, CUE-01, 29, 35, 38: change options and the first cue's times; refused as a
    /// whole when one is out of range or a second `Locked` would share a slot (PBK-07).
    pub fn change_playback(
        &mut self,
        id: PlaybackId,
        change: &PlaybackChange,
    ) -> Result<(), CoreError> {
        let playback = self
            .playbacks
            .get(&id)
            .ok_or(CoreError::UnknownPlayback(id))?;
        let slot = playback.slot;
        if let Some(kind) = change.kind {
            let timeline = PlaybackKind::Timeline;
            if kind != playback.kind && (kind == timeline || playback.kind == timeline) {
                return Err(CoreError::TimelineRefused(
                    "A timeline keeps its kind, and nothing becomes one".into(),
                ));
            }
            if kind != playback.kind && (kind.is_master() || playback.kind.is_master()) {
                return Err(CoreError::InvalidOption(
                    "kind (a master stays one, and a playback cannot become one)".into(),
                ));
            }
        }
        if let Some(chase) = &change.chase {
            chase.check()?;
        }
        // CUE-75: the Move In Dark delay and fade run from 0 to 60 s.
        if let Some(list) = &change.list {
            // CUE-80: Release is a chase's loop only.
            if list.looping == LoopAction::Release {
                return Err(CoreError::InvalidOption(
                    "loop (Release is for chases only)".into(),
                ));
            }
            for time in [list.mid_delay, list.mid_fade] {
                if !(0.0..=60.0).contains(&time) {
                    return Err(CoreError::InvalidMidTime(time));
                }
            }
        }
        if let Some(master) = &change.master {
            master.check()?;
            let same = match (playback.master.as_ref(), master) {
                (Some(Master::Group(old)), Master::Group(new)) => old.group == new.group,
                (Some(old), new) => {
                    old.kind().is_some() && old.kind() == new.kind() && old.number() == new.number()
                }
                (None, _) => false,
            };
            if !same {
                return Err(CoreError::InvalidOption(
                    "master (it keeps its kind and number, a group master its group)".into(),
                ));
            }
        }
        for time in [
            change.delay,
            change.fade_in,
            change.fade_out.flatten(),
            change.delay_out.flatten(),
            change.release_time.flatten(),
        ]
        .into_iter()
        .flatten()
        {
            check_time(time)?;
        }
        if let Some(overlap) = change.overlap {
            check_overlap(overlap)?;
        }
        if let Some(group) = change.group.flatten().filter(|g| !(1..=99).contains(g)) {
            return Err(CoreError::InvalidGroup(group));
        }
        if change.paging == Some(Paging::Locked)
            && self
                .playbacks
                .values()
                .any(|p| p.id != id && p.slot == slot && p.paging == Paging::Locked)
        {
            return Err(CoreError::SlotAlreadyLocked { slot });
        }
        // FX-56, 57: not on a master; the numbers are those of the masters they name.
        if playback.kind.is_master()
            && (change.shape_speed_source.is_some()
                || change.shape_size_source.is_some()
                || change.shape_speed.is_some())
        {
            return Err(CoreError::InvalidOption(
                "shape speed and size (a master has no shapes)".into(),
            ));
        }
        match change.shape_speed_source {
            Some(ShapeSpeedSource::Bpm(n)) => MasterKind::Bpm.check_number(n)?,
            Some(ShapeSpeedSource::Rate(n)) => MasterKind::Rate.check_number(n)?,
            _ => {}
        }
        if let Some(ShapeSizeSource::Size(n)) = change.shape_size_source {
            MasterKind::Size.check_number(n)?;
        }
        let Some(playback) = self.playbacks.get_mut(&id) else {
            return Ok(());
        };
        if let Some(v) = change.shape_speed_source {
            playback.shape_speed_source = v;
        }
        if let Some(v) = change.shape_size_source {
            playback.shape_size_source = v;
        }
        if let Some(v) = change.shape_speed {
            playback.shape_speed = v;
        }
        if let Some(v) = change.priority {
            playback.priority = v;
        }
        if let Some(v) = change.fader_mode {
            playback.fader_mode = v;
        }
        if let Some(v) = change.kill_point {
            playback.kill_point = v;
        }
        if let Some(v) = change.shape_size {
            playback.shape_size = v;
        }
        if let Some(v) = &change.mask_shapes {
            playback.mask_shapes = v.clone();
        }
        if let Some(v) = change.shape_behaviour {
            playback.shape_behaviour = v;
        }
        if let Some(v) = &change.release_mask {
            playback.release_mask = v.clone();
        }
        if let Some(v) = change.release_time {
            playback.release_time = v;
        }
        if let Some(v) = change.paging {
            playback.paging = v;
        }
        if let Some(v) = change.group {
            playback.group = v;
        }
        if let Some(v) = change.kind {
            playback.kind = v;
        }
        if let Some(v) = &change.list {
            playback.list = v.clone();
        }
        let mut redirect = false;
        if let Some(v) = &change.chase {
            redirect = playback.chase.direction != v.direction;
            playback.chase = v.clone();
        }
        if let Some(v) = &change.master {
            // GRM-04, 11: the level in a change is ignored; enabling takes the fader.
            let new = match (v, playback.master.as_ref()) {
                (Master::Group(new), Some(Master::Group(old))) => {
                    let fader = self.states.get(&id).map_or(old.level, |s| s.level);
                    // GRM-20: a new mode puts the master where it changes nothing.
                    let level = if new.mode != old.mode {
                        let neutral = GroupMaster::neutral_level(new.mode);
                        if let Some(state) = self.states.get_mut(&id) {
                            state.level = neutral;
                        }
                        neutral
                    } else if new.enabled && !old.enabled {
                        fader
                    } else {
                        old.level
                    };
                    Master::Group(GroupMaster {
                        level,
                        ..new.clone()
                    })
                }
                // FX-54: the level follows the fader, not the change.
                (Master::Size(new), Some(Master::Size(old))) => Master::Size(SizeMaster {
                    level: old.level,
                    ..new.clone()
                }),
                _ => v.clone(),
            };
            playback.master = Some(new);
        }
        if let Some(cue) = playback.cues.first_mut() {
            if let Some(v) = change.delay {
                cue.delay = v;
            }
            if let Some(v) = change.fade_in {
                cue.fade_in = v;
            }
            if let Some(v) = change.fade_out {
                cue.fade_out = v;
            }
            if let Some(v) = change.delay_out {
                cue.delay_out = v;
            }
            if let Some(v) = change.overlap {
                cue.overlap = v;
            }
        }
        // GRM-12: Take Over and Disabled have no Flash, Swop or Latch; let go of what is held.
        let no_flash = matches!(&change.master, Some(Master::Group(m)) if !m.enabled || m.mode == GroupMode::TakeOver);
        if let (true, Some(state)) = (no_flash, self.states.get_mut(&id)) {
            (state.flash, state.swop, state.latched) = (false, false, false);
        }
        if redirect {
            self.redirect_chase(id);
        }
        Ok(())
    }

    /// PBK-31: legend (at most 32 characters), icon id (`None` = automatic) and halo (`None` =
    /// automatic, components 0..=1).
    pub fn set_playback_legend(
        &mut self,
        id: PlaybackId,
        legend: &str,
        icon: Option<&str>,
        halo: Option<TargetColour>,
    ) -> Result<(), CoreError> {
        if !self.playbacks.contains_key(&id) {
            return Err(CoreError::UnknownPlayback(id));
        }
        check_legend(legend)?;
        if let Some(icon) = icon.filter(|i| !palette::valid_icon(i)) {
            return Err(CoreError::InvalidIcon(icon.to_string()));
        }
        if halo.is_some_and(|h| ![h.r, h.g, h.b].iter().all(|c| (0.0..=1.0).contains(c))) {
            return Err(CoreError::InvalidHalo);
        }
        if let Some(playback) = self.playbacks.get_mut(&id) {
            playback.legend = legend.to_string();
            playback.icon = icon.map(str::to_string);
            playback.halo = halo;
        }
        Ok(())
    }

    /// PBK-32: the icon drawn when none was picked, from the first cue; a reference counts with
    /// what it resolves to now.
    pub fn playback_auto_icon(&self, id: PlaybackId) -> Option<palette::AutoIcon> {
        let resolved: Vec<BTreeMap<String, Value>> = (self.playbacks.get(&id)?.values()?)
            .iter()
            .map(|(&item, attrs)| {
                (attrs.iter())
                    .map(|(name, stored)| (name.clone(), self.resolve_stored(item, name, *stored)))
                    .collect()
            })
            .collect();
        let sets: Vec<_> = resolved.iter().map(palette::as_set).collect();
        palette::auto_icon_of(&sets, |name| self.attribute_group(name))
    }

    /// PBK-33: the picked halo, else the first colour of the automatic icon.
    pub fn playback_halo(&self, id: PlaybackId) -> Option<TargetColour> {
        self.playbacks
            .get(&id)?
            .halo
            .or_else(|| match self.playback_auto_icon(id) {
                Some(palette::AutoIcon::Colours(colours)) => colours.first().copied(),
                _ => None,
            })
    }

    // ---- programmer (PRG-01..07) ------------------------------------------

    /// PRG-01/03: toggle a patched fixture in the selection.
    pub fn select_fixture(&mut self, id: FixtureId) -> Result<(), CoreError> {
        self.select_item(Item::fixture(id))
    }

    /// PRG-46: toggle a whole fixture or one of its cells; a cell the mode lacks is refused.
    pub fn select_item(&mut self, item: Item) -> Result<(), CoreError> {
        match self.fixtures.get(&item.fixture) {
            None => return Err(CoreError::UnknownFixture(item.fixture)),
            Some(f) if f.parked => return Err(CoreError::Parked(f.number)), // PAT-30
            Some(_) => {}
        }
        if let Some(cell) = item.cell {
            if cell == 0 || usize::from(cell) > self.cell_count(item.fixture) {
                return Err(CoreError::UnknownCell {
                    fixture: item.fixture,
                    cell,
                });
            }
        }
        self.fan = None; // PRG-56
        self.programmer.toggle(item);
        self.follow_active_group();
        self.select_entry_of_selection();
        Ok(())
    }

    /// PRG-02/03: append a group's fixtures, keeping the ones already selected in place;
    /// a fully selected group is removed instead (IDEA-11). Typed `Group n` replaces, see PRG-08.
    pub fn select_group(&mut self, id: GroupId) -> Result<(), CoreError> {
        let members = self.group_members(id).unwrap_or_default();
        if members.is_empty() {
            // PAT-30: a group of only parked fixtures selects nothing and says so.
            let hung_up = (self.groups.get(&id).into_iter().flatten())
                .any(|i| self.fixtures.get(&i.fixture).is_some_and(|f| f.parked));
            if !hung_up {
                return Err(CoreError::GroupEmpty(id));
            }
            let at = self.last_tick.unwrap_or(0.0);
            self.warnings.push(Warning {
                at,
                message: format!("Group {id}: every fixture is parked"),
            });
            return Ok(());
        }
        self.fan = None; // PRG-56
        self.programmer
            .add_group(&members, self.group_grids.get(&id).copied());
        self.follow_active_group();
        self.select_entry_of_selection();
        self.group_notice(id);
        Ok(())
    }

    /// PRG-96: tell the clients which group was selected, with its legend.
    fn group_notice(&mut self, id: GroupId) {
        let text = self.group_name(id);
        self.notices.push(text);
    }

    /// `Group 6` or `Group 6 Front`.
    fn group_name(&self, id: GroupId) -> String {
        match self.group_legend(id) {
            Some(l) => format!("Group {id} {l}"),
            None => format!("Group {id}"),
        }
    }

    /// GRM-22: a Scale or Limit master whose group is in the patch and whose level, with its
    /// scale, is below full. Disabled counts at its saved level.
    pub fn holding(&self, id: PlaybackId) -> bool {
        let Some(Master::Group(m)) = self.playbacks.get(&id).and_then(|p| p.master.as_ref()) else {
            return false;
        };
        let g = self.group_master_level(id, m);
        let level = match m.mode {
            GroupMode::Scale => g * f32::from(m.scale) / 100.0,
            GroupMode::Limit => g,
            _ => return false,
        };
        level < 1.0 && self.group_members(m.group).is_some_and(|f| !f.is_empty())
    }

    /// GRM-22: the level *g* of a group master, as `GroupMasters::holding` reads it.
    fn group_master_level(&self, id: PlaybackId, m: &GroupMaster) -> f32 {
        let fader = self
            .states
            .get(&id)
            .map_or(m.level, PlaybackState::effective_level);
        if m.enabled {
            fader
        } else {
            m.level
        }
    }

    /// GRM-23: one notice per holding master as a show opens, by handle.
    fn notice_holding_masters(&mut self) {
        let mut held: Vec<_> = self
            .playbacks
            .values()
            .filter(|p| self.holding(p.id))
            .collect();
        held.sort_by_key(|p| (p.page, p.slot));
        let texts: Vec<String> = held
            .iter()
            .filter_map(|p| {
                let Some(Master::Group(m)) = &p.master else {
                    return None;
                };
                let label = if p.legend.is_empty() {
                    "Master"
                } else {
                    &p.legend
                };
                let lock = if m.enabled { "" } else { ", locked" };
                let pct = (self.group_master_level(p.id, m) * 100.0).round();
                Some(format!(
                    "{label} ({}.{}) holds {} at {pct} %{lock}",
                    p.page,
                    p.slot,
                    self.group_name(m.group)
                ))
            })
            .collect();
        self.notices.extend(texts);
    }

    /// PRG-08: a typed selection.
    fn replace_selection(&mut self, list: Vec<Item>) {
        self.fan = None; // PRG-56
        self.programmer.replace_selection(list);
        self.follow_active_group();
        self.select_entry_of_selection();
    }

    /// PRG-79: a typed selection, with the grid of the one group it names.
    fn replace_typed(&mut self, list: Vec<Item>, grid: Option<Grid>) {
        self.replace_selection(list);
        if let Some(grid) = grid {
            self.programmer.restore_grid(grid);
        }
    }

    fn cell_count(&self, id: FixtureId) -> usize {
        self.mode_of(id).map_or(0, |m| m.cells.len())
    }

    /// PRG-49, 52: a group's items as stored, whole fixtures and cells.
    pub fn group_items(&self, id: GroupId) -> Option<Vec<Item>> {
        self.groups.get(&id).cloned()
    }

    /// PRG-53: a group's items that exist now; a cell the mode lacks is kept in the group but
    /// not selected.
    fn group_members(&self, id: GroupId) -> Option<Vec<Item>> {
        // PAT-30: a parked fixture is left out of every live list.
        let exists = |i: &Item| {
            let hangs = self.fixtures.get(&i.fixture).is_some_and(|f| !f.parked);
            hangs
                && match i.cell {
                    None => true,
                    Some(c) => self.mode_of(i.fixture).is_some_and(|m| m.cell(c).is_some()),
                }
        };
        Some(
            self.groups
                .get(&id)?
                .iter()
                .copied()
                .filter(exists)
                .collect(),
        )
    }

    pub fn clear_selection(&mut self) {
        self.fan = None; // PRG-56
        self.programmer.clear_selection();
        self.follow_active_group();
    }

    /// PRG-29, PRG-42: Clear by `clear_precedence` (default: the first Clear deselects, the next
    /// empties the programmer and the located set).
    pub fn clear(&mut self) {
        let selected = !self.programmer.items().is_empty();
        let has_content = !self.programmer.is_empty()
            || self.programmer.has_located()
            || !self.programmer.effects.is_empty();
        match self.settings.clear_precedence {
            ClearPrecedence::SelectionThenProgrammer => {
                if selected {
                    self.clear_selection();
                } else {
                    self.clear_matching(None, 0.0);
                }
            }
            ClearPrecedence::SelectionWithProgrammer => {
                self.clear_selection();
                self.clear_matching(None, 0.0);
            }
            ClearPrecedence::ProgrammerThenSelection => {
                if has_content {
                    self.clear_matching(None, 0.0);
                } else {
                    self.clear_selection();
                }
            }
        }
    }

    /// PRG-29: a masked Clear removes the values and located values in `mask` for all fixtures
    /// and leaves the selection.
    pub fn clear_mask(&mut self, mask: &[AttributeGroup]) -> Result<(), CoreError> {
        self.clear_matching(Some(mask), 0.0);
        Ok(())
    }

    /// ENG-10: Clear with a time (0 = at once); `mask` `None` = everything. The selection stays.
    pub fn clear_timed(
        &mut self,
        time: f32,
        mask: Option<&[AttributeGroup]>,
    ) -> Result<(), CoreError> {
        check_time(time)?;
        self.clear_matching(mask, time);
        Ok(())
    }

    /// Take the values and located values in `mask` (all when `None`) out of the programmer and
    /// let go of them (PRG-43, ENG-10).
    fn clear_matching(&mut self, mask: Option<&[AttributeGroup]>, time: f32) {
        let items = self.programmer.touched_items();
        let gone = self.take_out(&items, |l| mask.is_none_or(|m| m.contains(&l.group)));
        if mask.is_none() {
            self.programmer.clear_values(); // also what no mode can name any more
        }
        self.give_up(gone, time);
        // FX-19: the entries in `mask` go, at once or fading out over `time`.
        let hit = |e: &effect::Entry| mask.is_none_or(|m| m.contains(&e.group));
        // PRG-105: in Blind the entries were never on stage, and a fade by entry id would also
        // fade the frozen copy that is.
        if time > 0.0 && self.blind.is_none() {
            for e in self.programmer.effects.iter().filter(|e| hit(e)) {
                let fade = Fade {
                    from: Value::Level(0.0),
                    delay: 0.0,
                    duration: time,
                    start: None,
                };
                self.effect_live.entry(e.id).or_default().fade = Some(fade);
            }
        } else {
            self.effects_leave(|e, _| hit(e));
        }
    }

    /// Remove the programmer values and located values of `items` (each one's own, PRG-51) whose
    /// attribute `keep` accepts; what was removed, with its value, is returned for
    /// [`Engine::give_up`].
    fn take_out(&mut self, items: &[Item], keep: impl Fn(&LogicalAttribute) -> bool) -> Vec<Gone> {
        let mut gone = Vec::new();
        for &item in items {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            let values = self.programmer.values_of(item);
            let located = self.programmer.located_of(item);
            let names: BTreeSet<&String> = (values.into_iter().flat_map(|a| a.keys()))
                .chain(located.into_iter().flat_map(|a| a.keys()))
                .collect();
            for name in names {
                let Some(l) = mode.item_logical(item.cell, name).filter(|l| keep(l)) else {
                    continue;
                };
                let value = match self.programmer.stored_item(item, name) {
                    Some(stored) => self.resolve_stored(item, name, stored),
                    None => match self.programmer.located_value(item, name) {
                        Some(v) => v,
                        None => continue,
                    },
                };
                gone.push(Gone {
                    item,
                    name: name.clone(),
                    kind: l.kind,
                    default: l.default,
                    value,
                });
            }
        }
        for g in &gone {
            self.programmer.remove_value(g.item, &g.name);
            self.programmer.remove_located(g.item, &g.name);
        }
        gone
    }

    /// PRG-43, ENG-10: what the removed values output next. An HTP value fades to 0 over `time`
    /// (the playbacks still compete); an LTP one, with `Release`, goes to the default (the merge
    /// lets a playback take it) over `time`; with `Freeze` it keeps its held value.
    /// ponytail: an HTP value fades from its value, not from its output (a palette fade running
    /// at the moment of Clear is not continued).
    fn give_up(&mut self, gone: Vec<Gone>, time: f32) {
        for g in gone {
            let fade = |from| Fade {
                from,
                delay: 0.0,
                duration: time,
                start: None,
            };
            match g.kind {
                AttributeKind::Htp if time > 0.0 => {
                    let fade = fade(g.value);
                    self.programmer.set_clearing(g.item, &g.name, fade);
                    self.let_go_pending = true;
                }
                AttributeKind::Htp => self.let_go_pending = true,
                AttributeKind::Ltp if self.settings.clear_ltp == ClearLtp::Freeze => {}
                // PRG-51: a cell lets go back to the fixture's value, not to the default.
                // ponytail: with Freeze a cell is not kept at its output; it follows the fixture.
                AttributeKind::Ltp if g.item.cell.is_some() => {
                    let current = held_value(&self.held, g.item, &g.name).unwrap_or(g.value);
                    if time > 0.0 {
                        self.programmer.set_clearing(g.item, &g.name, fade(current));
                    } else if let Some(held) = self.held.get_mut(&g.item) {
                        held.remove(&g.name);
                    }
                }
                AttributeKind::Ltp => {
                    let held = self.held.entry(g.item).or_default();
                    let current = held.get(&g.name).copied().unwrap_or(g.value);
                    if time > 0.0 {
                        let fade = fade(current);
                        self.programmer.set_clearing(g.item, &g.name, fade);
                    } else {
                        held.insert(g.name, g.default);
                    }
                }
            }
        }
    }

    /// PRG-42: all or nothing.
    pub fn set_programmer_settings(
        &mut self,
        change: ProgrammerSettingsChange,
    ) -> Result<(), CoreError> {
        if let Some(level) = change.lowlight_level {
            if !(0.0..=1.0).contains(&level) {
                return Err(CoreError::InvalidLevel(level));
            }
        }
        let s = &mut self.settings;
        s.clear_precedence = change.clear_precedence.unwrap_or(s.clear_precedence);
        s.clear_ltp = change.clear_ltp.unwrap_or(s.clear_ltp);
        s.lowlight_level = change.lowlight_level.unwrap_or(s.lowlight_level);
        s.channel_levels = change.channel_levels.unwrap_or(s.channel_levels);
        Ok(())
    }

    /// PRG-23, 38: put the targets' attributes in `mask` at their locate values. They leave the
    /// programmer (PRG-24); the located values are not contents.
    pub fn locate(&mut self, mask: &[AttributeGroup]) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut put = Vec::new();
        for item in targets {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            // PRG-47: an item is located through its own attributes.
            for l in
                (mode.item_attributes(item.cell).into_iter()).filter(|l| mask.contains(&l.group))
            {
                put.push((item, l.name.to_string(), locate_value(mode, &l)));
            }
        }
        for (item, name, value) in put {
            self.programmer.remove_value(item, &name);
            self.programmer.set_located(item, &name, value);
        }
        self.programmer.mark_changed();
        Ok(())
    }

    /// PRG-23: the located set, item → attribute → value.
    pub fn located(&self) -> Values {
        (self.programmer.located().iter())
            .map(|(&id, attrs)| {
                let attrs = attrs.iter().map(|(n, v)| (n.clone(), Stored::Value(*v)));
                (id, attrs.collect())
            })
            .collect()
    }

    /// PRG-105: the programmer the output reads: the frozen one in Blind.
    fn stage(&self) -> &Programmer {
        self.blind.as_ref().unwrap_or(&self.programmer)
    }

    pub fn blind(&self) -> bool {
        self.blind.is_some()
    }

    /// PRG-105: freeze what the programmer gives the stage; the programmer goes on as the
    /// operator's. Again while Blind is a no-op.
    pub fn enter_blind(&mut self) {
        if self.blind.is_none() {
            self.blind = Some(self.programmer.clone());
        }
    }

    /// PRG-107: back to Live. What the programmer holds differently fades in from the stage's
    /// output over `fade`, what it no longer holds fades out like a timed Clear; with `clear` the
    /// programmer is emptied first (it was never on stage). Not an undo step. A no-op in Live.
    pub fn leave_blind(&mut self, fade: f32, clear: bool) -> Result<(), CoreError> {
        check_time(fade)?;
        let Some(frozen) = self.blind.take() else {
            return Ok(());
        };
        if clear {
            self.programmer.clear_values();
            self.programmer.effects.clear();
            self.programmer.current = None;
        }
        // ponytail: located values and effect entries snap; only values fade.
        if fade > 0.0 {
            let mut fades = Vec::new();
            for (&item, attrs) in self.programmer.values() {
                let Some(mode) = self.mode_of(item.fixture) else {
                    continue;
                };
                for (name, stored) in attrs {
                    if frozen.stored_item(item, name) == Some(*stored) {
                        continue;
                    }
                    let Some(l) = mode.item_logical(item.cell, name) else {
                        continue;
                    };
                    let from = self.output_with(&frozen, item, &l);
                    fades.push((item, name.clone(), from));
                }
            }
            for (item, name, from) in fades {
                let fade = Fade {
                    from,
                    delay: 0.0,
                    duration: fade,
                    start: None,
                };
                self.programmer.set_fade(item, &name, fade);
            }
        }
        let mut gone = Vec::new();
        for item in frozen.touched_items() {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            let names: BTreeSet<&String> =
                (frozen.values_of(item).into_iter().flat_map(|a| a.keys()))
                    .chain(frozen.located_of(item).into_iter().flat_map(|a| a.keys()))
                    .collect();
            for name in names {
                if self.programmer.stored_item(item, name).is_some()
                    || self.programmer.located_value(item, name).is_some()
                {
                    continue;
                }
                let Some(l) = mode.item_logical(item.cell, name) else {
                    continue;
                };
                let value = match frozen.stored_item(item, name) {
                    Some(stored) => self.resolve_stored(item, name, stored),
                    None => match frozen.located_value(item, name) {
                        Some(v) => v,
                        None => continue,
                    },
                };
                gone.push(Gone {
                    item,
                    name: name.clone(),
                    kind: l.kind,
                    default: l.default,
                    value,
                });
            }
        }
        self.give_up(gone, fade);
        Ok(())
    }

    /// PRG-108: run `f`; in Blind without `confirm`, when it changes a cue live on a playback or
    /// a palette something on stage references, undo it and say what would show.
    pub fn guarded<T>(
        &mut self,
        confirm: bool,
        f: impl FnOnce(&mut Engine) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        if confirm || self.blind.is_none() {
            return f(self);
        }
        let before = self.edit_state();
        let (cues, palettes) = self.on_stage();
        let result = f(self)?;
        let (mut cues, mut palettes) = (cues.into_iter(), palettes.into_iter());
        let hit = cues
            .find_map(|(playback, number, cue)| {
                let now = (self.playbacks.get(&playback))
                    .and_then(|p| p.cues.iter().find(|c| c.number == number));
                (now != Some(&cue)).then(|| {
                    format!("Cue {number} is live on playback {playback}: the change shows now")
                })
            })
            .or_else(|| {
                palettes.find_map(|(id, old)| {
                    (self.palettes.get(&id) != Some(&old)).then(|| {
                        let legend = old.legend.trim();
                        let sep = if legend.is_empty() { "" } else { " " };
                        format!(
                            "Palette {}{sep}{legend} is on stage: the change shows now",
                            old.number
                        )
                    })
                })
            });
        match hit {
            Some(sentence) => {
                self.restore_edit_state(before);
                Err(CoreError::OnStage(sentence))
            }
            None => Ok(result),
        }
    }

    /// PRG-108: the cues live on a playback and the palettes they or the frozen programmer use.
    fn on_stage(&self) -> OnStage {
        let mut cues = Vec::new();
        for (id, playback) in &self.playbacks {
            let Some(state) = self.states.get(id).filter(|s| s.activated.is_some()) else {
                continue;
            };
            let live = state.run.current.filter(|_| is_list(playback));
            let cue = match live {
                Some(n) => playback.cues.iter().find(|c| c.number == n),
                None => playback.cues.first(),
            };
            if let Some(cue) = cue {
                cues.push((*id, cue.number, cue.clone()));
            }
        }
        let mut used = BTreeSet::new();
        let stored = (cues.iter().flat_map(|(_, _, c)| c.values.values()))
            .chain(self.blind.iter().flat_map(|b| b.values().values()))
            .flat_map(|a| a.values());
        for s in stored {
            if let Stored::Reference(r) = s {
                used.insert(r.palette);
            }
        }
        let palettes = (used.into_iter())
            .filter_map(|id| Some((id, self.palettes.get(&id)?.clone())))
            .collect();
        (cues, palettes)
    }

    /// PRG-26, 39: Highlight; refused with nothing selected.
    pub fn set_highlight(&mut self, on: bool) -> Result<(), CoreError> {
        if self.blind.is_some() {
            return Err(CoreError::BlindHighlight); // PRG-106
        }
        if on && self.programmer.items().is_empty() {
            return Err(CoreError::EmptySelection);
        }
        self.highlight = on;
        Ok(())
    }

    pub fn highlight(&self) -> bool {
        self.highlight
    }

    /// PRG-56: the Fan key; off → on with the last curve, on → off.
    pub fn fan_key(&mut self) {
        self.fan = match self.fan {
            Some(_) => None,
            None => Some(self.fan_curve),
        };
    }

    /// PRG-56: `Some` turns Fan on with that curve (it becomes the last curve), `None` turns it off.
    pub fn set_fan(&mut self, curve: Option<FanCurve>) {
        self.fan = curve;
        self.fan_curve = curve.unwrap_or(self.fan_curve);
    }

    pub fn fan(&self) -> Option<FanCurve> {
        self.fan
    }

    pub fn fan_curve(&self) -> FanCurve {
        self.fan_curve
    }

    /// PRG-57: the targets that have the wheel's attribute, in target order; a colour-model wheel
    /// means Colour. A cell has Colour or an attribute of its own, and always Dimmer (PRG-47).
    pub fn fan_list(&self, wheel: &str) -> Vec<Item> {
        let name = if self.colour_model.wheels().contains(&wheel) {
            COLOUR
        } else {
            wheel
        };
        (self.programmer.target_items().into_iter())
            .filter(|item| {
                let Some(mode) = self.mode_of(item.fixture) else {
                    return false;
                };
                let Some(n) = item.cell else {
                    return mode.logical(name).is_some();
                };
                let cell = usize::from(n)
                    .checked_sub(1)
                    .and_then(|i| mode.cells.get(i));
                name == DIMMER
                    || cell.is_some_and(|c| {
                        (name == COLOUR && c.colour.is_some())
                            || c.attributes.iter().any(|a| a.name == name)
                    })
            })
            .collect()
    }

    /// PRG-27: Off removes the touched and located values of the targets in `mask`.
    pub fn off(&mut self, mask: &[AttributeGroup]) -> Result<(), CoreError> {
        self.off_where(|l| mask.contains(&l.group))
    }

    /// PRG-40: Off for one attribute; a colour-model wheel name means Colour.
    pub fn off_attribute(&mut self, attribute: &str) -> Result<(), CoreError> {
        const WHEELS: [&str; 8] = [
            "Hue",
            "Saturation",
            "Red",
            "Green",
            "Blue",
            "Cyan",
            "Magenta",
            "Yellow",
        ];
        let name = if WHEELS.contains(&attribute) {
            COLOUR
        } else {
            attribute
        };
        self.off_where(|l| l.name == name)
    }

    fn off_where(&mut self, keep: impl Fn(&LogicalAttribute) -> bool) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let gone = self.take_out(&targets, &keep);
        // FX-19: Off on an attribute takes its effect off too; a path is one effect on Pan and
        // Tilt, so Off on either takes the member out.
        let mut hits: Vec<(EntryId, Item)> = Vec::new();
        for e in &self.programmer.effects {
            for m in e.members.iter().filter(|m| targets.contains(m)) {
                let mode = self.mode_of(m.fixture);
                let off = e.attributes.iter().any(|a| {
                    (mode.and_then(|mode| mode.item_logical(m.cell, a))).is_some_and(|l| keep(&l))
                });
                if off {
                    hits.push((e.id, *m));
                }
            }
        }
        if gone.is_empty() && hits.is_empty() {
            return Err(CoreError::NothingToOff);
        }
        self.give_up(gone, 0.0);
        self.effects_leave(|e, m| hits.contains(&(e.id, *m)));
        Ok(())
    }

    /// PRG-28, 41: Dimmer 0 as a touched value on every patched fixture that is not selected and
    /// has an intensity attribute.
    pub fn rem_dim(&mut self) -> Result<(), CoreError> {
        if self.programmer.items().is_empty() {
            return Err(CoreError::EmptySelection);
        }
        // PRG-54: a fixture with any selected item, a cell included, keeps its intensity.
        let selection: Vec<FixtureId> = self.programmer.items().iter().map(|i| i.fixture).collect();
        let mut put = Vec::new();
        let hanging = self.fixtures.values().filter(|f| !f.parked).map(|f| &f.id);
        for &id in hanging.filter(|id| !selection.contains(id)) {
            let Some(mode) = self.mode_of(id) else {
                continue;
            };
            let intensity = mode
                .logical_attributes()
                .filter(|l| l.group == AttributeGroup::I && l.kind == AttributeKind::Htp);
            put.extend(intensity.map(|l| (id, l.name.to_string())));
        }
        for (id, name) in put {
            self.set_programmer_value(id, &name, 0.0)?;
        }
        self.programmer.mark_changed();
        Ok(())
    }

    /// PRG-110: Flip. Each target head takes the other pan/tilt pair for the same beam: tilt
    /// mirrored, pan one half turn up or down. Heads without a range or room are named in one
    /// warning and left alone.
    pub fn flip(&mut self) -> Result<(), CoreError> {
        const EPS: f32 = 1e-4;
        let targets = self.programmer.targets();
        if self.programmer.target_items().is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let (mut left, mut flipped) = (0usize, false);
        for id in targets {
            let degrees = self.mode_of(id).and_then(|m| {
                let both = m.attribute("Pan").is_some() && m.attribute("Tilt").is_some();
                m.pan_degrees
                    .filter(|&p| both && p > 0.0)
                    .zip(m.tilt_degrees)
            });
            let Some((pan_degrees, _)) = degrees else {
                left += 1;
                continue;
            };
            let (Some(pan), Some(tilt)) =
                (self.position_of(id, "Pan"), self.position_of(id, "Tilt"))
            else {
                left += 1;
                continue;
            };
            let step = 180.0 / pan_degrees;
            let (first, second) = if pan < 0.5 {
                (step, -step)
            } else {
                (-step, step)
            };
            let fits = [first, second]
                .into_iter()
                .map(|d| pan + d)
                .find(|p| (-EPS..=1.0 + EPS).contains(p));
            let Some(new_pan) = fits else {
                left += 1;
                continue;
            };
            self.set_programmer_value(id, "Pan", new_pan.clamp(0.0, 1.0))?;
            self.set_programmer_value(id, "Tilt", 1.0 - tilt)?;
            flipped = true;
        }
        if left > 0 {
            let s = if left == 1 { "" } else { "s" };
            self.warnings.push(Warning {
                at: self.last_tick.unwrap_or(0.0),
                message: format!("No pan and tilt range: {left} fixture{s}"),
            });
        }
        if flipped {
            self.programmer.mark_changed();
        }
        Ok(())
    }

    /// PRG-111..115: Align. Copies the masked values of the source item(s) onto the target items.
    /// Everything is checked and read before anything is written.
    pub fn align(&mut self, align: &Align) -> Result<(), CoreError> {
        let refuse = |m: String| Err(CoreError::AlignRefused(m));
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let (sources, who) = match align.source {
            AlignSource::Fixture(n) => match self.fixture_by_number(n) {
                Some(f) => (vec![Item::fixture(f.id)], n.to_string()),
                None => return refuse(format!("Align: fixture {n} is not patched")),
            },
            AlignSource::Group(id) => {
                let items = self.group_members(id).unwrap_or_default();
                if items.is_empty() {
                    return refuse(format!("Align: group {id} is empty"));
                }
                (items, format!("group {id}"))
            }
        };
        // Read every source item first.
        let mut held: Vec<Vec<(String, Stored)>> = Vec::new();
        for &item in &sources {
            let mut attrs = Vec::new();
            let mode = self.mode_of(item.fixture);
            let names: Vec<String> = match (mode, item.cell) {
                (Some(m), None) => m.logical_attributes().map(|l| (l.name, l.group)).collect(),
                (Some(m), Some(c)) => m.cell_attributes(c).map(|l| (l.name, l.group)).collect(),
                _ => Vec::new(),
            }
            .into_iter()
            .filter(|(_, g)| align.groups.contains(g))
            .map(|(n, _)| n.to_string())
            .collect();
            let explained = (align.attributes == AlignAttributes::All)
                .then(|| self.explain(item.fixture))
                .flatten();
            for name in names {
                let stored = self
                    .programmer
                    .stored_item(item, &name)
                    .or_else(|| {
                        let e = explained
                            .as_ref()?
                            .iter()
                            .find(|e| e.cell == item.cell && e.name == name)?;
                        Some(Stored::Value(e.value))
                    })
                    .map(|s| match (s, align.palettes) {
                        (Stored::Reference(_), AlignPalettes::Values) => {
                            Stored::Value(self.resolve_stored(item, &name, s))
                        }
                        _ => s,
                    });
                if let Some(s) = stored {
                    attrs.push((name, s));
                }
            }
            held.push(attrs);
        }
        if held.iter().all(Vec::is_empty) {
            let mask: String = [
                AttributeGroup::I,
                AttributeGroup::P,
                AttributeGroup::C,
                AttributeGroup::G,
                AttributeGroup::B,
                AttributeGroup::E,
                AttributeGroup::S,
            ]
            .into_iter()
            .filter(|g| align.groups.contains(g))
            .map(|g| format!("{g:?}"))
            .collect();
            return refuse(format!("Align: {who} holds nothing in {mask}"));
        }
        let (n, m) = (targets.len(), sources.len());
        let (mut written, mut empty) = (false, 0usize);
        for (i, &target) in targets.iter().enumerate() {
            let k = match align.count {
                AlignCount::Repeat => i % m,
                AlignCount::Spread => i * m / n,
            };
            if sources.get(k) == Some(&target) {
                continue;
            }
            let mut took = false;
            for (name, stored) in held.get(k).map(Vec::as_slice).unwrap_or_default() {
                let fits = self
                    .mode_of(target.fixture)
                    .and_then(|m| m.item_logical(target.cell, name))
                    .is_some_and(|l| l.default.same_kind(&stored.value()));
                if fits {
                    self.activation_seq = self.activation_seq.saturating_add(1);
                    self.programmer
                        .set_value(target, name, *stored, self.activation_seq);
                    took = true;
                }
            }
            written |= took;
            if !took {
                empty += 1;
            }
        }
        if empty > 0 {
            let s = if empty == 1 { "" } else { "s" };
            self.warnings.push(Warning {
                at: self.last_tick.unwrap_or(0.0),
                message: format!("Align: nothing to copy onto {empty} fixture{s}"),
            });
        }
        if written {
            self.programmer.mark_changed();
        }
        Ok(())
    }

    /// PRG-110: the level a fixture's attribute has now, the programmer's own or else what
    /// the last tick gave it before behaviour.
    fn position_of(&self, id: FixtureId, attribute: &str) -> Option<f32> {
        let level = |v: Value| match v {
            Value::Level(l) => Some(l),
            _ => None,
        };
        if let Some(Stored::Value(v)) = self.programmer.stored(id, attribute) {
            return level(v);
        }
        let explained = self.explain(id)?;
        let e = explained
            .into_iter()
            .find(|e| e.cell.is_none() && e.name == attribute)?;
        level(e.value)
    }

    /// PRG-04: step to the next fixture (or pattern stage).
    pub fn next_fixture(&mut self) {
        self.programmer.step(true);
        self.follow_active_group();
    }

    pub fn prev_fixture(&mut self) {
        self.programmer.step(false);
        self.follow_active_group();
    }

    /// PRG-106: Fix ±1; in Blind with Highlight on it would change the stage.
    pub fn step_fixture(&mut self, forward: bool) -> Result<(), CoreError> {
        if self.blind.is_some() && self.highlight {
            return Err(CoreError::BlindHighlight);
        }
        if forward {
            self.next_fixture();
        } else {
            self.prev_fixture();
        }
        Ok(())
    }

    /// PRG-05: a pattern of `n` stages is the grid `{groups: n}`.
    pub fn select_pattern(&mut self, n: usize) -> Result<(), CoreError> {
        match u8::try_from(n) {
            Ok(groups) if (2..=32).contains(&groups) => self.set_grid(Grid {
                groups,
                ..Grid::default()
            }),
            _ => Err(CoreError::InvalidPattern(n)),
        }
    }

    /// PRG-73/74: set the whole grid and select stage 0; out of range changes nothing.
    pub fn set_grid(&mut self, grid: Grid) -> Result<(), CoreError> {
        grid.validate()?;
        self.programmer.set_grid(grid);
        self.follow_active_group();
        Ok(())
    }

    /// PRG-75: a grid shortcut; each replaces the whole grid.
    pub fn grid_shortcut(&mut self, shortcut: GridShortcut) -> Result<(), CoreError> {
        let len = self.programmer.items().len();
        if len == 0 {
            return Err(CoreError::SelectFirst);
        }
        let off = Grid::default();
        let bad = |what: String| CoreError::InvalidGrid(format!("grid: {what}"));
        let grid = match shortcut {
            GridShortcut::OddEven => Grid { groups: 2, ..off },
            GridShortcut::OneIn(groups) => Grid { groups, ..off },
            GridShortcut::NInM(n, m) if n < m => Grid {
                groups: m,
                blocks: n,
                ..off
            },
            GridShortcut::NInM(n, m) => return Err(bad(format!("{n} in {m} needs n below m"))),
            GridShortcut::Blocks(blocks) => Grid { blocks, ..off },
            GridShortcut::Divide(d) if (2..=32).contains(&d) => Grid {
                // Too long a selection lands out of range and is refused by `validate`.
                blocks: u8::try_from(len.div_ceil(usize::from(d))).unwrap_or(u8::MAX),
                ..off
            },
            GridShortcut::Divide(d) => {
                return Err(bad(format!("divide {d} out of range (2 to 32)")))
            }
            GridShortcut::OutsideIn => Grid { wings: 2, ..off },
            GridShortcut::InsideOut => Grid {
                wings: 2,
                flip: true,
                ..off
            },
            GridShortcut::Off => off,
        };
        self.set_grid(grid)
    }

    /// PRG-71/72: reorder the selection; the grid and the stage number stay.
    pub fn order(&mut self, tool: Order) -> Result<(), CoreError> {
        let mut items = self.programmer.items().to_vec();
        if items.len() < 2 {
            return Err(CoreError::OrderTooShort);
        }
        match tool {
            Order::Reverse => items.reverse(),
            Order::Sort => items.sort_by_key(|i| {
                let number = self.fixtures.get(&i.fixture).map_or(0, |f| f.number);
                (number, i.cell)
            }),
            Order::Revert => items = self.programmer.select_order().to_vec(),
            Order::Shuffle => items = self.shuffled(items),
        }
        self.programmer.set_order(items);
        self.follow_active_group();
        Ok(())
    }

    /// PRG-72: Fisher–Yates seeded by the shuffle counter; a seed that gives back `current` is
    /// skipped, and after 64 of them two items swap by a rotation.
    fn shuffled(&mut self, current: Vec<Item>) -> Vec<Item> {
        for _ in 0..64 {
            let mut state = self.shuffle_seq;
            self.shuffle_seq = self.shuffle_seq.wrapping_add(1);
            let mut candidate = current.clone();
            for i in (1..candidate.len()).rev() {
                let j = (splitmix64(&mut state) % (i as u64 + 1)) as usize;
                candidate.swap(i, j);
            }
            if candidate != current {
                return candidate;
            }
        }
        let mut rotated = current;
        rotated.rotate_left(1);
        rotated
    }

    /// PRG-06.
    /// PRG-99: refused (nothing changes) with nothing stepped and an empty programmer.
    pub fn select_all(&mut self) -> Result<(), CoreError> {
        self.programmer.select_all()?;
        self.follow_active_group();
        Ok(())
    }

    /// PRG-07: store the selection as a group, replacing any existing one.
    pub fn record_group(&mut self, id: GroupId) -> Result<(), CoreError> {
        let items = self.programmer.items().to_vec();
        if items.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut items = items;
        // PAT-33: the group's parked fixtures stay, after the selection, in their old order.
        for old in self.groups.get(&id).into_iter().flatten() {
            let parked = self.fixtures.get(&old.fixture).is_some_and(|f| f.parked);
            if parked && !items.contains(old) {
                items.push(*old);
            }
        }
        self.groups.insert(id, items);
        match self.programmer.grid() {
            Some(grid) => self.group_grids.insert(id, grid),
            None => self.group_grids.remove(&id),
        };
        Ok(())
    }

    /// PRG-97: Record over a group. A used group needs a mode; `Replace` is `record_group`,
    /// `Merge` appends the selected items it does not hold yet and keeps grid and legend.
    pub fn record_group_as(
        &mut self,
        id: GroupId,
        mode: Option<GroupRecordMode>,
    ) -> Result<(), CoreError> {
        if self.programmer.items().is_empty() {
            return Err(CoreError::EmptySelection);
        }
        match (self.groups.get_mut(&id), mode) {
            (None, _) | (Some(_), Some(GroupRecordMode::Replace)) => self.record_group(id),
            (Some(_), None) => Err(CoreError::GroupUsedRecord(id)),
            (Some(items), Some(GroupRecordMode::Merge)) => {
                for item in self.programmer.items() {
                    if !items.contains(item) {
                        items.push(*item);
                    }
                }
                Ok(())
            }
        }
    }

    /// PRG-79: the grid a group was recorded with, `None` when it was recorded with the grid off.
    pub fn group_grid(&self, id: GroupId) -> Option<Grid> {
        self.group_grids.get(&id).copied()
    }

    /// PRG-90: a group's legend, `None` when it has none.
    pub fn group_legend(&self, id: GroupId) -> Option<&str> {
        self.group_legends.get(&id).map(String::as_str)
    }

    /// PRG-85, 86: delete a group; refused while a group master uses it.
    pub fn delete_group(&mut self, id: GroupId) -> Result<(), CoreError> {
        if !self.groups.contains_key(&id) {
            return Err(CoreError::GroupEmpty(id));
        }
        for pb in self.playbacks.values() {
            if matches!(&pb.master, Some(Master::Group(m)) if m.group == id) {
                return Err(CoreError::GroupMastered {
                    group: id,
                    page: pb.page,
                    slot: pb.slot,
                });
            }
        }
        self.groups.remove(&id);
        self.group_grids.remove(&id);
        self.group_legends.remove(&id);
        Ok(())
    }

    /// PRG-89: the refusals of Copy and Move.
    fn check_group_target(&self, id: GroupId, to: GroupId) -> Result<(), CoreError> {
        if !self.groups.contains_key(&id) {
            return Err(CoreError::GroupEmpty(id));
        }
        if to == id {
            return Err(CoreError::GroupOntoItself(id));
        }
        if self.groups.contains_key(&to) {
            return Err(CoreError::GroupUsed(to));
        }
        Ok(())
    }

    /// PRG-87: copy a group (items, grid, legend) to an empty cell; group masters stay.
    pub fn copy_group(&mut self, id: GroupId, to: GroupId) -> Result<(), CoreError> {
        self.check_group_target(id, to)?;
        if let Some(items) = self.groups.get(&id).cloned() {
            self.groups.insert(to, items);
        }
        if let Some(grid) = self.group_grids.get(&id).copied() {
            self.group_grids.insert(to, grid);
        }
        if let Some(legend) = self.group_legends.get(&id).cloned() {
            self.group_legends.insert(to, legend);
        }
        Ok(())
    }

    /// PRG-88: move a group (items, grid, legend) to an empty cell; group masters follow it.
    pub fn move_group(&mut self, id: GroupId, to: GroupId) -> Result<(), CoreError> {
        self.check_group_target(id, to)?;
        if let Some(items) = self.groups.remove(&id) {
            self.groups.insert(to, items);
        }
        if let Some(grid) = self.group_grids.remove(&id) {
            self.group_grids.insert(to, grid);
        }
        if let Some(legend) = self.group_legends.remove(&id) {
            self.group_legends.insert(to, legend);
        }
        for pb in self.playbacks.values_mut() {
            if let Some(Master::Group(m)) = &mut pb.master {
                if m.group == id {
                    m.group = to;
                }
            }
        }
        Ok(())
    }

    /// PRG-98: the sources in group order with the number each lands on. Refuses an empty or
    /// empty-group list and a number past `u32`.
    fn group_block(
        &self,
        groups: &[GroupId],
        to: GroupId,
        layout: Layout,
    ) -> Result<Vec<(GroupId, GroupId)>, CoreError> {
        let src: BTreeSet<_> = groups.iter().copied().collect();
        if let Some(&g) = src.iter().find(|g| !self.groups.contains_key(g)) {
            return Err(CoreError::GroupEmpty(g));
        }
        let lowest = *src
            .first()
            .ok_or_else(|| CoreError::InvalidCommand("expected at least one group".to_string()))?;
        let mut block = Vec::new();
        for (i, &g) in src.iter().enumerate() {
            let offset = match layout {
                Layout::Retain => g - lowest,
                Layout::Bunch => u32::try_from(i).unwrap_or(u32::MAX),
            };
            let target = to
                .checked_add(offset)
                .ok_or_else(|| CoreError::InvalidCommand("group number out of range".into()))?;
            block.push((g, target));
        }
        if block.iter().all(|b| b.0 == b.1) {
            return Err(CoreError::GroupOntoItself(lowest));
        }
        Ok(block)
    }

    /// PRG-98: copy several groups (items, grid, legend) onto empty numbers. All or nothing.
    pub fn copy_groups(
        &mut self,
        groups: &[GroupId],
        to: GroupId,
        layout: Layout,
    ) -> Result<(), CoreError> {
        let block = self.group_block(groups, to, layout)?;
        if let Some(&(_, t)) = block.iter().find(|b| self.groups.contains_key(&b.1)) {
            return Err(CoreError::GroupUsed(t));
        }
        for (g, t) in block {
            self.copy_group(g, t)?;
        }
        Ok(())
    }

    /// PRG-98: move several groups; group masters follow every moved group. With `swap` a
    /// group in the way takes a number the block leaves free. All or nothing.
    pub fn move_groups(
        &mut self,
        groups: &[GroupId],
        to: GroupId,
        layout: Layout,
        swap: bool,
    ) -> Result<(), CoreError> {
        let block = self.group_block(groups, to, layout)?;
        let moving: BTreeSet<_> = block.iter().map(|b| b.0).collect();
        let targets: BTreeSet<_> = block.iter().map(|b| b.1).collect();
        let in_way: Vec<_> = (targets.iter())
            .filter(|t| self.groups.contains_key(t) && !moving.contains(t))
            .copied()
            .collect();
        if !in_way.is_empty() && !swap {
            return Err(CoreError::GroupUsed(in_way.first().copied().unwrap_or(to)));
        }
        let freed = moving.iter().filter(|g| !targets.contains(g)).copied();
        let map: BTreeMap<GroupId, GroupId> = block
            .into_iter()
            .chain(in_way.into_iter().zip(freed))
            .collect();
        let items: Vec<_> = (map.iter())
            .map(|(&g, &t)| {
                (
                    t,
                    self.groups.remove(&g),
                    self.group_grids.remove(&g),
                    self.group_legends.remove(&g),
                )
            })
            .collect();
        for (t, items, grid, legend) in items {
            if let Some(items) = items {
                self.groups.insert(t, items);
            }
            if let Some(grid) = grid {
                self.group_grids.insert(t, grid);
            }
            if let Some(legend) = legend {
                self.group_legends.insert(t, legend);
            }
        }
        for pb in self.playbacks.values_mut() {
            if let Some(Master::Group(m)) = &mut pb.master {
                if let Some(&t) = map.get(&m.group) {
                    m.group = t;
                }
            }
        }
        Ok(())
    }

    /// PRG-98: delete several groups; refused as a whole when one is empty or mastered.
    pub fn delete_groups(&mut self, groups: &[GroupId]) -> Result<(), CoreError> {
        let groups: BTreeSet<_> = groups.iter().copied().collect();
        if groups.is_empty() {
            return Err(CoreError::InvalidCommand(
                "expected at least one group".to_string(),
            ));
        }
        for &g in &groups {
            if !self.groups.contains_key(&g) {
                return Err(CoreError::GroupEmpty(g));
            }
            if let Some(pb) = (self.playbacks.values())
                .find(|pb| matches!(&pb.master, Some(Master::Group(m)) if m.group == g))
            {
                return Err(CoreError::GroupMastered {
                    group: g,
                    page: pb.page,
                    slot: pb.slot,
                });
            }
        }
        for g in groups {
            self.delete_group(g)?;
        }
        Ok(())
    }

    /// PAT-43: after an Add, put the new fixtures in the type's `All <model>` group (made when
    /// the Add has two or more) and, for two or more, in a new `<count> <model>` group. It cannot
    /// fail: the Add already happened and must stay one undo step.
    pub fn auto_group(&mut self, key: &str, ids: &[FixtureId]) {
        let Some(model) = self.profiles.get(key).map(|p| p.model.clone()) else {
            return;
        };
        if ids.is_empty() {
            return;
        }
        // ponytail: two models whose cut legends match share an `All` group.
        let cut = |s: String| s.chars().take(palette::MAX_LEGEND).collect::<String>();
        let all_legend = cut(format!("All {model}"));
        let count_legend = cut(format!("{} {model}", ids.len()));
        let found = self
            .group_legends
            .iter()
            .find(|(g, l)| **l == all_legend && self.groups.contains_key(g))
            .map(|(g, _)| *g);
        let mut free = 0;
        let mut next_free = |groups: &BTreeMap<GroupId, Vec<Item>>| {
            free += 1;
            while groups.contains_key(&free) {
                free += 1;
            }
            free
        };
        if let Some(all) = found {
            if let Some(members) = self.groups.get_mut(&all) {
                for &id in ids {
                    let item = Item::fixture(id);
                    if !members.contains(&item) {
                        members.push(item);
                    }
                }
            }
        } else if ids.len() >= 2 {
            let all = next_free(&self.groups);
            let mut of_type: Vec<&Fixture> = self
                .fixtures
                .values()
                .filter(|f| f.profile == key)
                .collect();
            of_type.sort_by_key(|f| f.number);
            let members = of_type.iter().map(|f| Item::fixture(f.id)).collect();
            self.groups.insert(all, members);
            self.group_legends.insert(all, all_legend);
        }
        if ids.len() >= 2 {
            let g = next_free(&self.groups);
            self.groups
                .insert(g, ids.iter().map(|&id| Item::fixture(id)).collect());
            self.group_legends.insert(g, count_legend);
        }
    }

    /// PRG-90: set a group's legend; an empty one clears it.
    pub fn set_group_legend(&mut self, id: GroupId, legend: &str) -> Result<(), CoreError> {
        check_legend(legend)?;
        if !self.groups.contains_key(&id) {
            return Err(CoreError::GroupEmpty(id));
        }
        if legend.is_empty() {
            self.group_legends.remove(&id);
        } else {
            self.group_legends.insert(id, legend.to_string());
        }
        Ok(())
    }

    /// Set a manual value; it joins the merge at `Priority::Programmer` (PRG-12/13).
    pub fn set_programmer_value(
        &mut self,
        fixture: FixtureId,
        attribute: &str,
        value: impl Into<Value>,
    ) -> Result<(), CoreError> {
        self.set_item_value(Item::fixture(fixture), attribute, value)
    }

    /// PRG-47: like [`Engine::set_programmer_value`] for a whole fixture or one of its cells; a
    /// cell takes only its own attributes.
    pub fn set_item_value(
        &mut self,
        item: Item,
        attribute: &str,
        value: impl Into<Value>,
    ) -> Result<(), CoreError> {
        let value = value.into();
        let fixture = item.fixture;
        let fx = self
            .fixtures
            .get(&fixture)
            .ok_or(CoreError::UnknownFixture(fixture))?;
        let mode = self
            .mode_of(fixture)
            .ok_or_else(|| CoreError::UnknownProfile(fx.profile.clone()))?;
        let Some(logical) = mode.item_logical(item.cell, attribute) else {
            return Err(CoreError::UnknownAttribute {
                fixture,
                attribute: attribute.to_string(),
            });
        };
        if !logical.default.same_kind(&value) {
            return Err(CoreError::WrongValueKind {
                fixture,
                attribute: attribute.to_string(),
            });
        }
        if let Some(bad) = value.out_of_range() {
            return Err(CoreError::InvalidLevel(bad));
        }
        self.activation_seq = self.activation_seq.saturating_add(1);
        self.programmer
            .set_value(item, attribute, Stored::Value(value), self.activation_seq);
        Ok(())
    }

    // ---- programmer effects (FX-09..11, 14..20, 31; ENG-14..19) -----------

    pub fn effects(&self) -> &[effect::Entry] {
        &self.programmer.effects
    }

    pub fn current_effect(&self) -> Option<EntryId> {
        self.programmer.current
    }

    fn current_entry(&self) -> Option<&effect::Entry> {
        let id = self.programmer.current?;
        self.programmer.effects.iter().find(|e| e.id == id)
    }

    /// FX-17.
    pub fn effect_wheels(&self) -> bool {
        self.effect_wheels
    }

    pub fn set_effect_wheels(&mut self, on: bool) {
        self.effect_wheels = on;
    }

    /// An entry's clock θ_total in cycles (FX-09); live state, 0 until its first tick.
    pub fn effect_theta(&self, id: EntryId) -> Option<f64> {
        self.programmer.effects.iter().find(|e| e.id == id)?;
        Some(self.effect_live.get(&id).map_or(0.0, |l| l.clock.theta()))
    }

    /// FX-77: the clock member `member` (an index into the entry's members) runs on: its
    /// position's own, else the entry's.
    pub fn effect_member_theta(&self, id: EntryId, member: usize) -> Option<f64> {
        let e = self.programmer.effects.iter().find(|e| e.id == id)?;
        (member < e.members.len()).then_some(())?;
        let live = self.effect_live.get(&id);
        Some(live.map_or(0.0, |l| clock_of(e, &l.members, &l.clock, member)))
    }

    /// FX-79: the clock (and position clocks) of the entry an `Add` entry `new` is stacked on,
    /// when that entry's cycle lasts as many beats as the new one's. The entry under it is the top
    /// programmer entry below with the first member and attribute, else the playback run (of the
    /// latest activated playback) holding them.
    fn clocks_below(&self, new: &effect::Entry) -> Option<(Clock, Vec<Clock>)> {
        let item = *new.members.first()?;
        let attribute = new.attributes.first()?;
        let acts =
            |e: &effect::Entry| e.attributes.contains(attribute) && e.members.contains(&item);
        let now = self.last_tick.unwrap_or(0.0);
        let beats = new.cycle_beats(&pointed(&self.palettes, new));
        let (under, clock, clocks, same) = match self.programmer.effects.iter().rfind(|e| acts(e)) {
            Some(e) => {
                let live = self.effect_live.get(&e.id)?;
                let p = pointed(&self.palettes, e);
                (e, live.clock, &live.members, e.cycle_beats(&p) == beats)
            }
            None => {
                let f = self.cue_fx.values().filter(|f| {
                    f.runs
                        .iter()
                        .any(|r| !r.leaving && r.index(item, attribute).is_some())
                });
                let f = f.max_by_key(|f| f.activated)?;
                let r =
                    (f.runs.iter()).rfind(|r| !r.leaving && r.index(item, attribute).is_some())?;
                let p = r.params(&self.palettes, now);
                (
                    &r.entry,
                    r.clock,
                    &r.members,
                    r.entry.cycle_beats(&p) == beats,
                )
            }
        };
        if !same {
            return None;
        }
        let members = if clocks.is_empty() {
            Vec::new()
        } else {
            let on = |k: u32| {
                let m = new.positions.iter().position(|&p| p == k)?;
                let u = under
                    .members
                    .iter()
                    .position(|x| Some(x) == new.members.get(m))?;
                clocks.get(*under.positions.get(u)? as usize).copied()
            };
            (0..new.count).map(|k| on(k).unwrap_or(clock)).collect()
        };
        Some((clock, members))
    }

    fn no_current_effect() -> CoreError {
        CoreError::InvalidCommand("no current effect".into())
    }

    /// FX-14, 22, 31: make an entry from the targets that have the shape's attribute(s), in
    /// target order; a palette makes one per stored entry and returns the last. Refusals change
    /// nothing.
    pub fn effect_apply(&mut self, apply: &EffectApply) -> Result<EntryId, CoreError> {
        self.effect_apply_stacked(apply, effect::Stack::Replace)
    }

    /// FX-64: as [`Engine::effect_apply`]; an `Add` entry leaves the targets in the entries
    /// they are in and lays its result on them (FX-62).
    pub fn effect_apply_stacked(
        &mut self,
        apply: &EffectApply,
        stack: effect::Stack,
    ) -> Result<EntryId, CoreError> {
        if let EffectApply::Palette(number) = apply {
            let palette = (self.palette(*number)).ok_or(CoreError::UnknownPalette(*number))?;
            let (pid, stored) = (palette.id, palette.effects.clone());
            let mut made = Err(CoreError::InvalidCommand(format!(
                "palette {number} holds no effect"
            )));
            for e in stored {
                // FIX-22 (FX-69): a step entry runs only with 2 to 32 steps.
                let mut running = e.clone();
                running.recording = false;
                if let Err(why) = running.check_steps() {
                    made = made.or(Err(why));
                    continue;
                }
                let spec = EntrySpec {
                    look: e.look,
                    shape: e.shape,
                    attributes: e.attributes,
                    params: Some(e.params),
                    one_per_position: false,
                    colours: e.colours,
                    palette: Some(pid),
                    stack: (stack == effect::Stack::Add)
                        .then_some(stack)
                        .or(Some(e.stack)),
                    blend: e.blend,
                    steps: e.steps,
                    recording: false,
                    map: e.map,
                };
                made = match (self.effect_make(spec), made) {
                    (Ok(id), _) => Ok(id),
                    (Err(_), Ok(id)) => Ok(id),
                    (Err(e), Err(_)) => Err(e),
                };
            }
            return made;
        }
        let mut repeat = 1;
        let (look, shape, attribute, params, one_per_position) = match apply {
            EffectApply::Look(name) => {
                let l = (effect::LOOKS.iter().find(|l| l.name == name))
                    .ok_or_else(|| CoreError::InvalidOption(format!("look '{name}'")))?;
                // FX-88: a pixel look needs two or more placed targets.
                if matches!(l.shape, effect::Shape::Map(_))
                    && self.placed_takers(&self.programmer.target_items()).1 < 2
                {
                    return Err(CoreError::InvalidOption(format!(
                        "look '{name}' (needs two or more placed targets)"
                    )));
                }
                repeat = l.repeat;
                (
                    Some(l.name.to_string()),
                    l.shape,
                    l.attribute,
                    Some(l.params),
                    l.width_one_per_position,
                )
            }
            EffectApply::Shape {
                shape: effect::Shape::Steps,
                ..
            } => {
                return Err(CoreError::InvalidOption(
                    "shape Steps (a step effect is recorded with effect.steps)".into(),
                ))
            }
            EffectApply::Shape { shape, attribute } => {
                (None, *shape, attribute.as_deref(), None, false)
            }
            EffectApply::Palette(_) => return Err(Self::no_current_effect()),
        };
        // FX-85: a map drives Colour when every target has it, else Dimmer.
        let (map, attributes) = if matches!(shape, effect::Shape::Map(_)) {
            let (output, _) = self.map_start(&self.programmer.target_items());
            let map = effect::Map {
                output,
                repeat,
                ..effect::Map::default()
            };
            (Some(map), Self::output_attributes(output))
        } else {
            (None, Self::shape_attributes(shape, attribute))
        };
        self.effect_make(EntrySpec {
            look,
            shape,
            attributes,
            params,
            one_per_position,
            colours: Vec::new(),
            palette: None,
            stack: Some(stack),
            blend: Default::default(),
            steps: Vec::new(),
            recording: false,
            map,
        })
    }

    /// FX-85: the attributes a map drives.
    fn output_attributes(output: effect::MapOutput) -> Vec<String> {
        match output {
            effect::MapOutput::Colour => vec![COLOUR.into()],
            effect::MapOutput::Dimmer => vec![DIMMER.into()],
            effect::MapOutput::Both => vec![COLOUR.into(), DIMMER.into()],
        }
    }

    /// FX-82: whole fixtures that have cells take part as their cells, in cell order.
    fn expand_cells(&self, targets: &[Item]) -> Vec<Item> {
        let mut items = Vec::with_capacity(targets.len());
        for i in targets {
            match (i.cell, self.cell_count(i.fixture)) {
                (None, n) if n > 0 => items.extend(
                    (1..=n).filter_map(|c| Some(Item::cell(i.fixture, u16::try_from(c).ok()?))),
                ),
                _ => items.push(*i),
            }
        }
        items
    }

    /// FX-85: the output a map starts with on `targets` (Colour when every one has it, else
    /// Dimmer) and the items that take part in it, cells for whole fixtures.
    fn map_start(&self, targets: &[Item]) -> (effect::MapOutput, Vec<Item>) {
        let items = self.expand_cells(targets);
        let has = |i: &Item, name: &str| {
            (self.mode_of(i.fixture)).is_some_and(|m| m.item_logical(i.cell, name).is_some())
        };
        let colour = !items.is_empty() && items.iter().all(|i| has(i, COLOUR));
        let (output, name) = if colour {
            (effect::MapOutput::Colour, COLOUR)
        } else {
            (effect::MapOutput::Dimmer, DIMMER)
        };
        (output, items.into_iter().filter(|i| has(i, name)).collect())
    }

    /// FX-88: [`Engine::map_start`]'s items and how many of them have a place.
    fn placed_takers(&self, targets: &[Item]) -> (Vec<Item>, usize) {
        let (_, items) = self.map_start(targets);
        let placed = (items.iter())
            .filter(|i| {
                self.fixtures
                    .get(&i.fixture)
                    .is_some_and(|f| f.place.is_some())
            })
            .count();
        (items, placed)
    }

    /// FX-14: the attributes a shape drives (a wave: `attribute`, else Dimmer).
    fn shape_attributes(shape: effect::Shape, attribute: Option<&str>) -> Vec<String> {
        use effect::Shape;
        match shape {
            Shape::Path(_) => vec!["Pan".into(), "Tilt".into()],
            Shape::Colour(_) => vec![COLOUR.into()],
            Shape::Wave(_) => vec![attribute.unwrap_or(DIMMER).into()],
            Shape::Steps | Shape::Map(_) => Vec::new(),
        }
    }

    /// FX-37: 1-based ids of the looks at least one target has the attribute(s) for (the FX-14
    /// test of `effect_make`), in catalogue order.
    fn runnable_looks(&self, targets: &[Item]) -> Vec<usize> {
        (effect::LOOKS.iter().enumerate())
            .filter(|(_, l)| {
                // FX-88: a pixel look wants two or more placed targets.
                if matches!(l.shape, effect::Shape::Map(_)) {
                    return self.placed_takers(targets).1 >= 2;
                }
                let attrs = Self::shape_attributes(l.shape, l.attribute);
                targets.iter().any(|i| {
                    self.mode_of(i.fixture)
                        .is_some_and(|m| attrs.iter().any(|a| m.item_logical(i.cell, a).is_some()))
                })
            })
            .map(|(n, _)| n + 1)
            .collect()
    }

    /// FX-42: a Hue shift whose first member's base colour is white (saturation ~0) shows nothing.
    fn white_base(&self, e: &effect::Entry) -> bool {
        use effect::{ColourShape, Shape};
        if e.shape != Shape::Colour(ColourShape::HueShift) {
            return false;
        }
        let Some(item) = e.members.first().copied() else {
            return false;
        };
        let Some(l) = (self.mode_of(item.fixture)).and_then(|m| m.item_logical(item.cell, COLOUR))
        else {
            return false;
        };
        match self.start_value(item, &l) {
            Value::Colour(c) => c.to_hsv().1 < 0.01,
            Value::Level(_) => false,
        }
    }

    /// FX-42: a non-intensity effect whose first member's intensity in its base is 0 shows nothing.
    fn dark(&self, e: &effect::Entry) -> bool {
        // FX-110: a dip has nothing to dim where no light is.
        let dip = self.light(e) == Some(effect::Light::Dips);
        if e.group == AttributeGroup::I && !dip {
            return false;
        }
        let Some(item) = e.members.first().copied() else {
            return false;
        };
        let Some(l) = (self.mode_of(item.fixture)).and_then(|m| m.item_logical(item.cell, DIMMER))
        else {
            return false;
        };
        matches!(self.start_value(item, &l), Value::Level(v) if v < 0.001)
            && !(dip && self.lit_by_effect(item))
    }

    /// FX-110: a playback's effect that is no dip drives the item's Dimmer: light to dip,
    /// whatever its phase.
    fn lit_by_effect(&self, item: Item) -> bool {
        self.cue_fx.iter().any(|(id, fx)| {
            (self.states.get(id)).is_some_and(|s| s.is_active() && s.out_master() > 0.0)
                && fx.runs.iter().any(|r| {
                    !is_dip(&self.palettes, &r.entry, r.htp_only) && r.index(item, DIMMER).is_some()
                })
        })
    }

    /// FX-111: the side of the switch a programmer entry is on; `None` when it cannot dip.
    fn light(&self, e: &effect::Entry) -> Option<effect::Light> {
        use effect::{Blend, Light, Mode};
        self.htp_only(e)
            .then(|| match (pointed(&self.palettes, e).mode, e.blend) {
                (Mode::Absolute, Blend::Multiply) => Light::Dips,
                (Mode::Absolute, Blend::Over) => Light::Adds,
                _ => Light::Other,
            })
    }

    /// FX-110: the playback is on and dips, or a dip it released is still on its way out.
    pub fn dips(&self, id: PlaybackId) -> bool {
        let Some(fx) = self.cue_fx.get(&id) else {
            return false;
        };
        let on = (self.states.get(&id)).is_some_and(|s| s.is_active() && s.out_master() > 0.0)
            && (fx.runs.iter()).any(|r| is_dip(&self.palettes, &r.entry, r.htp_only));
        let now = self.last_tick.unwrap_or_default();
        on || fx.falling.iter().any(|f| !f.finished(now))
    }

    /// FX-110: a stored cue of the playback holds a dip.
    pub fn holds_dip(&self, id: PlaybackId) -> bool {
        self.playbacks.get(&id).is_some_and(|p| {
            (p.cues.iter().flat_map(|c| &c.effects))
                .any(|e| is_dip(&self.palettes, e, self.htp_only(e)))
        })
    }

    /// FX-14: the entry of `spec` on the targets that have its attributes.
    fn effect_make(&mut self, spec: EntrySpec) -> Result<EntryId, CoreError> {
        use effect::{ColourShape, Shape};
        let EntrySpec {
            look,
            shape,
            attributes,
            params,
            one_per_position,
            mut colours,
            palette,
            stack,
            blend,
            steps,
            recording,
            map,
        } = spec;
        let label = attributes.join("/");
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let is_map = matches!(shape, Shape::Map(_));
        let targets = if is_map {
            self.expand_cells(&targets) // FX-82
        } else {
            targets
        };
        let logical = |item: &Item| {
            let mode = self.mode_of(item.fixture)?;
            attributes
                .iter()
                .find_map(|a| mode.item_logical(item.cell, a))
        };
        let members: Vec<Item> = targets
            .iter()
            .filter(|i| logical(i).is_some())
            .copied()
            .collect();
        let Some((first_item, first)) = members.first().and_then(|i| Some((*i, logical(i)?)))
        else {
            return Err(CoreError::AttributeNotInTargets(label));
        };
        let mut params = params.unwrap_or(effect::Params {
            mode: effect::default_mode(shape, first.kind == AttributeKind::Htp),
            ..effect::Params::DEFAULT
        });
        // FX-14: a ColourMix runs the first member's colour and its complement.
        // FX-88: so does a map, unless its look gives the colours.
        if (shape == Shape::Colour(ColourShape::ColourMix) || is_map) && colours.is_empty() {
            let base = match self.start_value(first_item, &first) {
                Value::Colour(c) => c,
                Value::Level(_) => TargetColour::WHITE,
            };
            let from_look = (look.as_deref())
                .and_then(|n| effect::LOOKS.iter().find(|l| l.name == n))
                .and_then(|l| l.colours);
            colours =
                from_look.map_or_else(|| vec![base, effect::hue_shift(base, 0.5)], |f| f(base));
        }
        let group = first.group;
        let id = self.effect_next_id;
        let mut entry = effect::Entry {
            id,
            look,
            shape,
            attributes,
            params,
            members,
            positions: Vec::new(),
            count: 0,
            seed: u64::from(id),
            colours,
            palette,
            stack: stack.unwrap_or_default(),
            blend,
            steps,
            recording,
            bounds: Vec::new(),
            step_beats: 0.0,
            group,
            map: is_map.then(|| map.unwrap_or_default()),
            canvas: Default::default(),
        };
        // PRG-77: a look or shape (no effect palette) over a grid spreads by the grid's positions.
        if entry.palette.is_none() && self.programmer.stage().is_none() {
            if let Some(g) = self.programmer.grid() {
                let p = &mut entry.params;
                (p.wings, p.groups, p.blocks, p.flip) = (g.wings, g.groups, g.blocks, g.flip);
                params = *p;
            }
        }
        entry.refresh();
        if one_per_position && entry.count > 0 {
            params.width = 1.0 / entry.count as f32; // FX-30
            entry.params = params;
        }
        self.effect_next_id = id.saturating_add(1);
        // One programmer effect per fixture and attribute: the members leave their other entries.
        // FX-64: an `Add` entry leaves the others alone.
        if entry.stack == effect::Stack::Replace {
            let (members, names) = (entry.members.clone(), entry.attributes.clone());
            self.effects_leave(|e, m| {
                e.attributes.iter().any(|a| names.contains(a)) && members.contains(m)
            });
        }
        // FX-79: an `Add` layer starts in step with the entry under it.
        let below = (entry.stack == effect::Stack::Add)
            .then(|| self.clocks_below(&entry))
            .flatten();
        self.programmer.effects.push(entry);
        if let Some((clock, members)) = below {
            let live = EffectLive {
                clock,
                members,
                last: self.last_tick,
                ..EffectLive::default()
            };
            self.effect_live.insert(id, live);
        }
        self.programmer.current = Some(id);
        self.programmer.mark_changed(); // PRG-03
        Ok(id)
    }

    /// Take the members `hit` accepts out of their entries; an entry left empty goes. `true`
    /// when a member went.
    fn effects_leave(&mut self, hit: impl Fn(&effect::Entry, &Item) -> bool) -> bool {
        let mut any = false;
        for e in &mut self.programmer.effects {
            let mut members = std::mem::take(&mut e.members);
            let before = members.len();
            members.retain(|m| !hit(e, m));
            any |= members.len() != before;
            e.members = members;
            e.refresh();
        }
        let p = &mut self.programmer;
        p.effects.retain(|e| !e.members.is_empty());
        if p.current
            .is_some_and(|c| p.effects.iter().all(|e| e.id != c))
        {
            p.current = None;
        }
        any
    }

    /// FX-16: change a parameter of the current entry from the next tick. Out of range is
    /// refused and changes nothing; positions follow.
    pub fn effect_set(&mut self, set: EffectSet) -> Result<(), CoreError> {
        let id = self
            .programmer
            .current
            .ok_or_else(Self::no_current_effect)?;
        // FX-14: a swap into ColourMix on an empty list fills it like effect_make does.
        let mix_fill = match set {
            EffectSet::Shape(effect::Shape::Colour(effect::ColourShape::ColourMix)) => (|| {
                let e = self.programmer.effects.iter().find(|e| e.id == id)?;
                if !e.colours.is_empty() {
                    return None;
                }
                let item = *e.members.first()?;
                let mode = self.mode_of(item.fixture)?;
                let l = e
                    .attributes
                    .iter()
                    .find_map(|a| mode.item_logical(item.cell, a))?;
                Some(match self.start_value(item, &l) {
                    Value::Colour(c) => c,
                    Value::Level(_) => TargetColour::WHITE,
                })
            })(
            ),
            _ => None,
        };
        if let EffectSet::Light(light) = set {
            let can = self.programmer.effects.iter().find(|e| e.id == id);
            if light == effect::Light::Other || !can.is_some_and(|e| self.htp_only(e)) {
                return Err(CoreError::InvalidOption(
                    "light (Only a dimmer effect dips)".into(),
                ));
            }
        }
        let round_bpm = match set {
            EffectSet::RoundS(seconds) => self.round_bpm(seconds)?,
            _ => 0.0,
        };
        let entry = (self.programmer.effects.iter_mut().find(|e| e.id == id))
            .ok_or_else(Self::no_current_effect)?;
        // FX-16: a pointer copies the palette's parameters first, then lets go of it.
        let mut p = pointed(&self.palettes, entry);
        match set {
            EffectSet::Stack(stack) => {
                entry.stack = stack; // FX-64: nothing else changes
                return Ok(());
            }
            EffectSet::Blend(blend) => {
                if blend != effect::Blend::Over {
                    if matches!(entry.shape, effect::Shape::Path(_)) {
                        return Err(CoreError::InvalidOption(
                            "blend (Blend works on single values and colours)".into(),
                        ));
                    }
                    if p.mode == effect::Mode::Relative {
                        return Err(CoreError::InvalidOption(
                            "blend (A relative effect already adds)".into(),
                        ));
                    }
                }
                entry.blend = blend; // FX-91: nothing else changes
                return Ok(());
            }
            // FX-83, 85: the map's own keys.
            EffectSet::Angle(v) => return Self::map_edit(entry, "angle", |m| m.angle = v),
            EffectSet::Zoom(v) => return Self::map_edit(entry, "zoom", |m| m.zoom = v),
            EffectSet::Centre(v) => return Self::map_edit(entry, "centre", |m| m.centre = v),
            EffectSet::Repeat(v) => return Self::map_edit(entry, "repeat", |m| m.repeat = v),
            EffectSet::Text(text) => {
                effect::check_text(&text, false)?;
                return Self::map_edit(entry, "text", |m| m.text = text);
            }
            EffectSet::Image(image) => {
                if !(self.media.iter()).any(|m| m.id == image && m.kind == MediaKind::Still) {
                    return Err(CoreError::InvalidOption(format!(
                        "image {image} (not an image of the show)"
                    )));
                }
                return Self::map_edit(entry, "image", |m| m.image = Some(image));
            }
            EffectSet::Output(o) => {
                Self::map_edit(entry, "output", |m| m.output = o)?;
                entry.attributes = Self::output_attributes(o);
                entry.group = if o == effect::MapOutput::Dimmer {
                    AttributeGroup::I
                } else {
                    AttributeGroup::C
                };
                return Ok(());
            }
            EffectSet::Size(v) => p.size = v,
            EffectSet::Top(v) => p.top = v,
            EffectSet::Bpm(v) => p.bpm = v,
            EffectSet::RoundS(_) => p.bpm = round_bpm,
            EffectSet::Beats(Beats::Steps) if entry.shape != effect::Shape::Steps => {
                return Err(CoreError::InvalidOption(
                    "beats Steps (only a step effect has steps)".into(),
                ))
            }
            EffectSet::Beats(v) => p.beats = v,
            EffectSet::SizeTo(v) => p.size_to = v,
            EffectSet::SpeedTo(v) => p.speed_to = v,
            EffectSet::Spread(v) => p.spread = v,
            EffectSet::Phase(v) => p.phase = v,
            EffectSet::Width(v) => p.width = v,
            EffectSet::Crossfade(v) => p.crossfade = v,
            EffectSet::SpeedSource(v) => p.speed_source = v,
            EffectSet::SizeSource(v) => p.size_source = v,
            EffectSet::Direction(v) => p.direction = v,
            EffectSet::Mode(v) => p.mode = v,
            EffectSet::Wings(v) => p.wings = v,
            EffectSet::Groups(v) => p.groups = v,
            EffectSet::Blocks(v) => p.blocks = v,
            EffectSet::Flip(v) => p.flip = v,
            // FX-58: two decimals; NaN stays NaN and validate refuses it.
            EffectSet::Light(light) => {
                p.mode = effect::Mode::Absolute;
                entry.blend = if light == effect::Light::Dips {
                    effect::Blend::Multiply
                } else {
                    effect::Blend::Over
                };
            }
            EffectSet::Cycles(v) => p.cycles = (v * 100.0).round() / 100.0,
            EffectSet::Order(tool) => {
                // FX-45: reorder the members; the parameters, palette and clock stay.
                let mut members = entry.members.clone();
                if tool == Order::Revert {
                    return Err(CoreError::InvalidOption(
                        "order Revert (expected Reverse, Shuffle or Sort)".into(),
                    ));
                }
                if members.len() < 2 {
                    return Err(CoreError::OrderTooShort);
                }
                match tool {
                    Order::Sort => members.sort_by_key(|i| {
                        let number = self.fixtures.get(&i.fixture).map_or(0, |f| f.number);
                        (number, i.cell)
                    }),
                    Order::Shuffle => members = self.shuffled(members),
                    Order::Reverse | Order::Revert => members.reverse(),
                }
                if let Some(entry) = self.programmer.effects.iter_mut().find(|e| e.id == id) {
                    entry.members = members;
                    entry.refresh();
                }
                return Ok(());
            }
            EffectSet::Shape(new) => {
                // FX-53: another form of the same kind, nothing else changes.
                let kind = |s: &effect::Shape| match s {
                    effect::Shape::Wave(_) => "wave",
                    effect::Shape::Path(_) => "path",
                    effect::Shape::Colour(_) => "colour",
                    effect::Shape::Steps => "steps",
                    effect::Shape::Map(_) => "map",
                };
                if kind(&new) != kind(&entry.shape) {
                    return Err(CoreError::InvalidOption(format!(
                        "shape (expected a {}, got a {})",
                        kind(&entry.shape),
                        kind(&new)
                    )));
                }
                entry.colours = match (new, mix_fill) {
                    (effect::Shape::Colour(effect::ColourShape::ColourMix), Some(base)) => {
                        vec![base, effect::hue_shift(base, 0.5)]
                    }
                    (effect::Shape::Colour(effect::ColourShape::ColourMix), None) => {
                        std::mem::take(&mut entry.colours)
                    }
                    (effect::Shape::Map(_), _) => std::mem::take(&mut entry.colours),
                    _ => Vec::new(),
                };
                entry.shape = new;
                entry.look = None;
            }
            EffectSet::Colours(list) => {
                let mix = matches!(
                    entry.shape,
                    effect::Shape::Colour(effect::ColourShape::ColourMix) | effect::Shape::Map(_)
                );
                let ok = |c: &TargetColour| [c.r, c.g, c.b].iter().all(|v| (0.0..=1.0).contains(v));
                if !mix || !(2..=8).contains(&list.len()) || !list.iter().all(ok) {
                    return Err(CoreError::InvalidOption(format!(
                        "colours (expected 2 to 8 colours on a colour mix or a map, got {})",
                        list.len()
                    )));
                }
                p.validate()?;
                entry.colours = list;
                entry.params = p;
                entry.palette = None;
                entry.refresh();
                return Ok(());
            }
        }
        p.validate()?;
        entry.params = p;
        entry.palette = None;
        entry.refresh();
        // FX-78: Beats from spread with nothing to spread runs as one beat.
        if matches!(set, EffectSet::Beats(Beats::Spread) | EffectSet::Spread(_))
            && p.beats == Beats::Spread
            && p.spread == 0.0
        {
            let at = self.last_tick.unwrap_or(0.0);
            let message = "Spread is 0: Beats from spread runs as 1".to_string();
            self.warnings.push(Warning { at, message });
        }
        Ok(())
    }

    /// FX-83: change a key of the entry's map, refused out of range or on an entry that has none.
    fn map_edit(
        entry: &mut effect::Entry,
        name: &str,
        edit: impl FnOnce(&mut effect::Map),
    ) -> Result<(), CoreError> {
        let Some(mut map) = entry.map.clone() else {
            return Err(CoreError::InvalidOption(format!(
                "{name} (only a map has it)"
            )));
        };
        edit(&mut map);
        map.validate()?;
        entry.map = Some(map);
        entry.canvas.epoch = 0; // FX-84: the image is looked up again
        Ok(())
    }

    /// FX-72: take the programmer's values of `group` (any group: `None`) as one step. Also the
    /// attributes in first-seen order and the one warning for differing raw values.
    fn take_step(
        &self,
        group: Option<AttributeGroup>,
    ) -> Result<(effect::Step, Vec<String>, Option<String>), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut values: BTreeMap<String, (Item, Stored)> = BTreeMap::new();
        let (mut order, mut warning) = (Vec::new(), None);
        for item in targets {
            let Some(held) = self.programmer.values().get(&item) else {
                continue;
            };
            for (name, stored) in held {
                if group.is_some_and(|g| self.attribute_group(name) != g) {
                    continue;
                }
                match values.get(name) {
                    None => {
                        values.insert(name.clone(), (item, *stored));
                        order.push(name.clone());
                    }
                    Some((first, Stored::Value(a))) if warning.is_none() => {
                        if matches!(stored, Stored::Value(b) if b != a) {
                            let who = self
                                .fixtures
                                .get(&first.fixture)
                                .map_or(first.fixture, |f| f.number);
                            warning = Some(format!(
                                "Steps hold one value per attribute: {who}'s {name} is used; use a palette for one per fixture"
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
        }
        if values.is_empty() {
            return Err(CoreError::InvalidCommand(
                "nothing in the programmer to take a step from".into(),
            ));
        }
        let step = effect::Step {
            time: 1,
            fade: 1.0,
            ease: effect::Ease::default(),
            values: values.into_iter().map(|(k, (_, v))| (k, v)).collect(),
        };
        Ok((step, order, warning))
    }

    /// FX-72: record or edit the steps of the current step effect. Refusals change nothing.
    /// Returns the entry acted on.
    pub fn effect_steps(
        &mut self,
        op: &StepsOp,
        group: Option<AttributeGroup>,
    ) -> Result<EntryId, CoreError> {
        let refuse = |m: &str| Err(CoreError::InvalidCommand(m.into()));
        let cur = self
            .current_entry()
            .filter(|e| e.shape == effect::Shape::Steps);
        let (id, recording, len) = cur.map_or((None, false, 0), |e| {
            (Some(e.id), e.recording, e.steps.len())
        });
        let two = "A step effect needs two steps";
        let full = "A step effect has at most 32 steps";
        match *op {
            StepsOp::Add if recording && len >= effect::MAX_STEPS => return refuse(full),
            StepsOp::Add => {}
            _ if id.is_none() => return refuse("no step effect is current"),
            StepsOp::Finish if !recording => return refuse("the step effect is not recording"),
            StepsOp::Finish if len < 2 => return refuse(two),
            StepsOp::Finish => {}
            StepsOp::Insert { index } if index > len => return refuse("no such step"),
            StepsOp::Insert { .. } if len >= effect::MAX_STEPS => return refuse(full),
            StepsOp::Insert { .. } => {}
            StepsOp::Remove { index } if index < len && !recording && len <= 2 => {
                return refuse(two)
            }
            StepsOp::Update { index } | StepsOp::Remove { index } if index >= len => {
                return refuse("no such step")
            }
            StepsOp::Move { index, to } if index >= len || to >= len => {
                return refuse("no such step")
            }
            StepsOp::Set {
                index, time, fade, ..
            } => {
                if index >= len {
                    return refuse("no such step");
                }
                if time.is_some_and(|t| !(1..=16).contains(&t)) {
                    return refuse("step time (expected 1 to 16)");
                }
                if fade.is_some_and(|f| !(0.0..=1.0).contains(&f)) {
                    return refuse("step fade (expected 0 to 1)");
                }
            }
            _ => {}
        }
        let taken = match op {
            StepsOp::Add | StepsOp::Update { .. } | StepsOp::Insert { .. } => {
                Some(self.take_step(group)?)
            }
            _ => None,
        };
        let id = match (op, id.filter(|_| recording), taken.as_ref()) {
            (StepsOp::Add, None, Some((step, attributes, _))) => self.effect_make(EntrySpec {
                map: None,
                look: None,
                shape: effect::Shape::Steps,
                attributes: attributes.clone(),
                params: Some(effect::Params {
                    size: 1.0,
                    mode: effect::Mode::Absolute,
                    ..effect::Params::DEFAULT
                }),
                one_per_position: false,
                colours: Vec::new(),
                palette: None,
                stack: None,
                blend: Default::default(),
                steps: vec![step.clone()],
                recording: true,
            })?,
            _ => {
                let id = id.ok_or_else(Self::no_current_effect)?;
                let entry = (self.programmer.effects.iter_mut().find(|e| e.id == id))
                    .ok_or_else(Self::no_current_effect)?;
                match (op, taken.as_ref()) {
                    (StepsOp::Add, Some((step, attributes, _))) => {
                        for a in attributes {
                            if !entry.attributes.contains(a) {
                                entry.attributes.push(a.clone());
                            }
                        }
                        entry.steps.push(step.clone());
                    }
                    (StepsOp::Insert { index }, Some((step, attributes, _))) => {
                        for a in attributes {
                            if !entry.attributes.contains(a) {
                                entry.attributes.push(a.clone());
                            }
                        }
                        entry.steps.insert(*index, step.clone());
                    }
                    (StepsOp::Update { index }, Some((step, attributes, _))) => {
                        for a in attributes {
                            if !entry.attributes.contains(a) {
                                entry.attributes.push(a.clone());
                            }
                        }
                        if let Some(s) = entry.steps.get_mut(*index) {
                            s.values = step.values.clone();
                        }
                    }
                    (StepsOp::Finish, _) => entry.recording = false,
                    (StepsOp::Remove { index }, _) => {
                        entry.steps.remove(*index);
                    }
                    (StepsOp::Move { index, to }, _) => {
                        let s = entry.steps.remove(*index);
                        entry.steps.insert(*to, s);
                    }
                    (
                        StepsOp::Set {
                            index,
                            time,
                            fade,
                            ease,
                        },
                        _,
                    ) => {
                        if let Some(s) = entry.steps.get_mut(*index) {
                            s.time = time.unwrap_or(s.time);
                            s.fade = fade.unwrap_or(s.fade);
                            s.ease = ease.unwrap_or(s.ease);
                        }
                    }
                    _ => {}
                }
                entry.refresh();
                // FX-09: the clock starts at Finish.
                if matches!(op, StepsOp::Finish) {
                    if let Some(l) = self.effect_live.get_mut(&id) {
                        l.clock.restart();
                        l.members.iter_mut().for_each(Clock::restart);
                    }
                }
                self.programmer.mark_changed(); // PRG-03
                id
            }
        };
        if let Some((_, _, Some(message))) = taken {
            let at = self.last_tick.unwrap_or(0.0);
            self.warnings.push(Warning { at, message });
        }
        Ok(id)
    }

    /// FX-18: make another entry current.
    pub fn effect_select(&mut self, id: EntryId) -> Result<(), CoreError> {
        if self.programmer.effects.iter().all(|e| e.id != id) {
            return Err(CoreError::InvalidCommand(format!("no effect {id}")));
        }
        self.programmer.current = Some(id);
        Ok(())
    }

    /// FX-64: take one entry out of the programmer.
    pub fn effect_remove(&mut self, id: EntryId) -> Result<(), CoreError> {
        let p = &mut self.programmer;
        let n = (p.effects.iter().position(|e| e.id == id))
            .ok_or_else(|| CoreError::InvalidCommand(format!("no effect {id}")))?;
        p.effects.remove(n);
        if p.current == Some(id) {
            p.current = None;
        }
        p.mark_changed(); // PRG-03
        Ok(())
    }

    /// FX-18, 64: selecting exactly the members of entries makes the top one current.
    fn select_entry_of_selection(&mut self) {
        let items = self.programmer.items();
        if let Some(e) = self.programmer.effects.iter().rfind(|e| e.members == items) {
            self.programmer.current = Some(e.id);
        }
    }

    /// FX-19: take the targets out of every entry, or only those in `group`.
    pub fn effect_stop(&mut self, group: Option<AttributeGroup>) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let hit =
            |e: &effect::Entry, m: &Item| group.is_none_or(|g| e.group == g) && targets.contains(m);
        if !self.effects_leave(hit) {
            return Err(CoreError::InvalidCommand(
                "no effect on the selection".into(),
            ));
        }
        Ok(())
    }

    /// FX-11: every programmer clock to 0.
    pub fn effect_restart(&mut self) {
        for live in self.effect_live.values_mut() {
            live.clock.restart();
            live.members.iter_mut().for_each(Clock::restart);
        }
    }

    /// FX-10: tap the current entry's tempo. `Free` times the taps (CUE-33) and sets the entry's
    /// `bpm`, beat-syncing from the second tap; `Bpm n` taps that master.
    pub fn effect_tap(&mut self, at: Timestamp) -> Result<(), CoreError> {
        if !at.is_finite() {
            return Err(CoreError::InvalidCommand(format!("tap time {at}")));
        }
        let (id, params, beats) = (self.current_entry())
            .map(|e| {
                let p = pointed(&self.palettes, e);
                (e.id, p, e.cycle_beats(&p))
            })
            .ok_or_else(Self::no_current_effect)?;
        if let effect::SpeedSource::Bpm(n) = params.speed_source {
            if let Some((master, _)) = self.find_master(MasterKind::Bpm, n) {
                return self.tap(master, at);
            }
        }
        let live = self.effect_live.entry(id).or_default();
        let Some(bpm) = tap_bpm(&mut live.taps, at) else {
            return Ok(());
        };
        live.clock.beat_sync(beats);
        live.members.iter_mut().for_each(|c| c.beat_sync(beats));
        if let Some(e) = self.programmer.effects.iter_mut().find(|e| e.id == id) {
            e.params = pointed(&self.palettes, e);
            e.params.bpm = bpm;
            e.palette = None;
        }
        Ok(())
    }

    /// FX-17: a wheel of the effect layout acts on the current entry; `None` when the wheels are
    /// off, no entry is current or `name` is not one of them.
    fn turn_effect_wheel(&mut self, name: &str, steps: i32) -> Option<Result<(), CoreError>> {
        if !self.effect_wheels {
            return None;
        }
        let e = self.current_entry()?;
        let p = pointed(&self.palettes, e);
        let map = e.map.as_ref().map(|m| (m.angle, m.zoom, m.repeat));
        let n = steps as f32;
        // FX-93: a wheel the entry does not show is refused.
        if !self.wheel_layout().iter().any(|w| w == name) {
            return Some(Err(CoreError::AttributeNotInTargets(name.to_string())));
        }
        // FX-101: the Speed wheel rests while a BPM master is followed.
        if name == "Speed" && self.followed_bpm(p.speed_source).is_some() {
            return Some(Ok(()));
        }
        let set = match name {
            "Angle" => EffectSet::Angle((map.map_or(0.0, |m| m.0) + n * 15.0).rem_euclid(360.0)),
            "Zoom" => EffectSet::Zoom((map.map_or(1.0, |m| m.1) + n * 0.1).clamp(0.1, 10.0)),
            "Repeat" => {
                EffectSet::Repeat((i32::from(map.map_or(1, |m| m.2)) + steps).clamp(1, 16) as u8)
            }
            "Crossfade" if map.is_some() => {
                EffectSet::Crossfade((p.crossfade + n * 0.05).clamp(0.0, 1.0))
            }
            "Size" => EffectSet::Size((p.size + n * 0.01).clamp(0.0, 1.0)),
            "Top" => EffectSet::Top((p.top + n * 0.01).clamp(0.0, 1.0)),
            "Width" => EffectSet::Width((p.width + n * 0.01).clamp(0.01, 1.0)),
            "Crossfade" => EffectSet::Crossfade((p.crossfade + n * 0.01).clamp(0.0, 1.0)),
            "Speed" => EffectSet::Bpm(speed_step(p.bpm, steps)),
            "Spread" => EffectSet::Spread((p.spread + n * 15.0).clamp(0.0, 1440.0)),
            "Phase" => EffectSet::Phase((p.phase + n * 15.0).clamp(0.0, 360.0)),
            "Wings" => EffectSet::Wings((i32::from(p.wings) + steps).clamp(1, 8) as u8),
            "Beats" => {
                // A named beats steps from 1 (FX-78).
                let at = effect::BEATS
                    .iter()
                    .position(|b| Beats::Count(*b) == p.beats)
                    .unwrap_or(2);
                let to = (at as i64 + i64::from(steps)).clamp(0, effect::BEATS.len() as i64 - 1);
                effect::BEATS
                    .get(to as usize)
                    .map_or(EffectSet::Beats(p.beats), |b| {
                        EffectSet::Beats(Beats::Count(*b))
                    })
            }
            "Size →" => EffectSet::SizeTo((p.size_to + n * 0.01).clamp(0.0, 2.0)),
            "Speed →" => EffectSet::SpeedTo((p.speed_to + n * 0.01).clamp(0.25, 4.0)),
            _ => return None,
        };
        Some(self.effect_set(set))
    }

    /// FX-09, 19: before the merge, advance every entry's clock by Δt · rate (an entry's first
    /// tick does not advance it), start the fades of a timed Clear and drop the finished ones.
    /// Allocates only when an entry gets its first clock.
    fn tick_effects(&mut self, now: Timestamp) {
        // PRG-105: the frozen programmer's entries keep their clocks too.
        let n = self.programmer.effects.len();
        let frozen = |i: usize| {
            self.blind
                .as_ref()
                .and_then(|b| b.effects.get(i.checked_sub(n)?))
        };
        let total = n + self.blind.as_ref().map_or(0, |b| b.effects.len());
        for i in 0..total {
            let Some(e) = self.programmer.effects.get(i).or_else(|| frozen(i)) else {
                continue;
            };
            let (id, params) = (e.id, pointed(&self.palettes, e));
            let source = speed_source(params.speed_source);
            let rate = effect::rate(self.speed(params.bpm, source), e.cycle_beats(&params));
            let count = e.count;
            let live = self.effect_live.entry(id).or_default();
            size_member_clocks(&mut live.members, &live.clock, params.speed_to, count);
            if let Some(last) = live.last {
                live.clock.advance(now - last, rate);
                advance_member_clocks(&mut live.members, now - last, rate, params.speed_to);
            }
            live.last = Some(now);
            if let Some(fade) = &mut live.fade {
                fade.start.get_or_insert(now);
            }
        }
        let live = &self.effect_live;
        let done = |e: &effect::Entry| {
            (live.get(&e.id).and_then(|l| l.fade.as_ref())).is_some_and(|f| f.progress(now) >= 1.0)
        };
        let p = &mut self.programmer;
        p.effects.retain(|e| !done(e));
        if p.current
            .is_some_and(|c| p.effects.iter().all(|e| e.id != c))
        {
            p.current = None;
        }
        let effects = &p.effects;
        let frozen = self.blind.iter().flat_map(|b| &b.effects);
        let ids: BTreeSet<EntryId> = effects.iter().chain(frozen).map(|e| e.id).collect();
        self.effect_live.retain(|id, _| ids.contains(id));
    }

    /// FX-82, 89: the places the maps' canvas points are made from, as one number (never 0): a
    /// change of any placed fixture's place, pitch or cell count shows in it.
    fn place_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |x: u64| h = (h ^ x).wrapping_mul(0x0100_0000_01b3);
        for (id, f) in &self.fixtures {
            let Some(p) = f.place else {
                continue;
            };
            eat(u64::from(*id));
            for v in [p.x, p.y, p.z, p.rot, p.cell_pitch] {
                eat(u64::from(v.to_bits()));
            }
            eat(self.cell_count(*id) as u64);
        }
        // FX-86: an image's id never names other pixels.
        for i in &self.images {
            eat(u64::from(i.id));
        }
        eat(self.still_epoch);
        h | 1
    }

    /// FX-82, 84: the canvas of `members` as the places are now, and the image an `Image` map
    /// shows as the show has it (`None`, with one warning for the entry, while it is gone).
    fn remake_canvas(&self, e: &mut effect::Entry, epoch: u64, notes: &mut Vec<String>) {
        let image = e.map.as_ref().and_then(|m| m.image);
        let mut canvas = self.canvas_of(&e.members, epoch);
        canvas.image = image.and_then(|id| self.images.iter().find(|i| i.id == id).cloned());
        canvas.warned = e.canvas.warned && canvas.image.is_none();
        let wants = matches!(e.shape, effect::Shape::Map(effect::MapSource::Image));
        if wants && canvas.image.is_none() && !canvas.warned {
            canvas.warned = true;
            notes.push(match image {
                Some(id) => format!("Effect {}: image {id} is gone, it shows black", e.id),
                None => format!("Effect {}: no image is chosen, it shows black", e.id),
            });
        }
        e.canvas = canvas;
    }

    /// FX-82: the canvas of `members` as the places are now.
    fn canvas_of(&self, members: &[Item], epoch: u64) -> effect::Canvas {
        let places: Vec<Option<(f32, f32)>> = (members.iter())
            .map(|m| {
                let p = self.fixtures.get(&m.fixture)?.place?;
                Some(match m.cell {
                    None => (p.x, p.y),
                    Some(c) => {
                        p.cell_xy(usize::from(c).saturating_sub(1), self.cell_count(m.fixture))
                    }
                })
            })
            .collect();
        effect::Canvas {
            points: effect::canvas_points(&places),
            epoch,
            ..Default::default()
        }
    }

    /// FX-82, 89: a map entry whose members or places changed gets its canvas points again, before
    /// the merge. Does nothing (and allocates nothing) while no map is stale.
    fn refresh_maps(&mut self) {
        let blind = self.blind.iter().flat_map(|b| b.effects.iter());
        let runs = self.cue_fx.values().flat_map(CueFx::all).map(|r| &r.entry);
        let any_map =
            (self.programmer.effects.iter().chain(blind).chain(runs)).any(|e| e.map.is_some());
        if !any_map {
            return;
        }
        let epoch = self.place_fingerprint();
        let stale = |e: &effect::Entry| {
            e.map.is_some() && (e.canvas.epoch != epoch || e.canvas.points.len() != e.members.len())
        };
        let blind = self.blind.iter().flat_map(|b| b.effects.iter());
        let runs = self.cue_fx.values().flat_map(CueFx::all).map(|r| &r.entry);
        let any = self
            .programmer
            .effects
            .iter()
            .chain(blind)
            .chain(runs)
            .any(stale);
        if !any {
            return;
        }
        let mut notes = Vec::new();
        let mut programmer = std::mem::take(&mut self.programmer.effects);
        for e in programmer.iter_mut().filter(|e| stale(e)) {
            self.remake_canvas(e, epoch, &mut notes);
        }
        self.programmer.effects = programmer;
        if let Some(mut frozen) = self.blind.as_mut().map(|b| std::mem::take(&mut b.effects)) {
            for e in frozen.iter_mut().filter(|e| stale(e)) {
                self.remake_canvas(e, epoch, &mut notes);
            }
            if let Some(b) = &mut self.blind {
                b.effects = frozen;
            }
        }
        let mut fx = std::mem::take(&mut self.cue_fx);
        for r in fx.values_mut().flat_map(CueFx::all_mut) {
            if stale(&r.entry) {
                self.remake_canvas(&mut r.entry, epoch, &mut notes);
            }
        }
        self.cue_fx = fx;
        let at = self.last_tick.unwrap_or(0.0);
        self.warnings
            .extend(notes.into_iter().map(|message| Warning { at, message }));
    }

    /// PAT-26: the runs of every playback follow the cue state as it is now (a fixture came or
    /// went); not per tick.
    fn follow_cue_effects(&mut self) {
        let mut fx = std::mem::take(&mut self.cue_fx);
        for (id, f) in &mut fx {
            for r in f.all_mut() {
                r.htp_only = self.htp_only(&r.entry); // FX-105
            }
            let Some(playback) = self.playbacks.get(id) else {
                continue;
            };
            let Some(i) = cue_index(playback, self.states.get(id)) else {
                continue;
            };
            if f.cue.is_some() && playback.cues.get(i).map(|c| c.number) == f.cue {
                f.follow(&playback.effect_state(i));
                for r in &mut f.runs {
                    r.htp_only = self.htp_only(&r.entry);
                }
                f.show_tops(&|i, n| self.htp(i, n), &|_, _| 0.0, |_, _| None);
            }
        }
        self.cue_fx = fx;
    }

    /// FX-24, 26: the runs of the current cue of one playback, when the cue changed, at `now`.
    fn start_cue_runs(
        &self,
        fx: &mut BTreeMap<PlaybackId, CueFx>,
        id: PlaybackId,
        playback: &Playback,
        now: Timestamp,
    ) {
        let Some(activated) = (self.states.get(&id)).and_then(|s| s.activated) else {
            return;
        };
        let at = cue_index(playback, self.states.get(&id));
        let Some(cue) = at.and_then(|i| playback.cues.get(i)) else {
            return;
        };
        let known = fx
            .get(&id)
            .is_some_and(|f| f.activated == activated && f.cue == Some(cue.number));
        if known {
            return;
        }
        let current = fx.entry(id).or_default();
        if current.activated != activated {
            *current = CueFx {
                falling: std::mem::take(&mut current.falling),
                ..CueFx::default()
            };
        }
        let incoming = playback.effect_state(at.unwrap_or(0));
        // The first cue of a non-list is the cue; its delay holds the start (FX-24).
        // CUE-81: a chase step's shapes fade over the crossfade of its step time (CUE-29).
        let chase_fade = (playback.kind == PlaybackKind::Chase).then(|| {
            let bpm = self.chase_bpm(&playback.chase);
            let step = if bpm > 0.0 { 60.0 / bpm } else { 0.0 };
            step * playback.chase.crossfade / 100.0
        });
        let htp_only = |e: &effect::Entry| self.htp_only(e);
        // ENG-29: a level the list has there carries its own cover.
        let state = self.states.get(&id);
        let covered =
            |item: Item, name: &str| match state.and_then(|s| s.run.cover(item, name, now)) {
                Some(_) => 0.0,
                None => crate::playback::covered(&self.covers, playback.priority, item, name),
            };
        let htp = |item: Item, name: &str| self.htp(item, name);
        let how: StartsWith = (is_list(playback), &htp_only, &htp, &covered);
        current.start(incoming, cue, &self.palettes, now, chase_fade, how);
        current.activated = activated;
        current.started = self.activation_seq;
    }

    /// FX-24, 26: before the merge, build the runs of every active playback's current cue when
    /// the cue changed, move the clocks of all of them by Δt · rate and drop what has faded out.
    /// Allocates only when a cue starts. ponytail: an edit to the running cue's entries shows at
    /// its next start; a patch change (PAT-26) and a Remove (CUE-59, 60) are followed; a Back starts with the cue's delay.
    fn tick_cue_effects(&mut self, now: Timestamp) {
        let mut fx = std::mem::take(&mut self.cue_fx);
        fx.retain(|id, f| {
            let active = self.states.get(id).is_some_and(PlaybackState::is_active);
            if !active {
                f.runs.clear();
                f.shown.clear();
            }
            active || !f.falling.is_empty()
        });
        for (id, playback) in &self.playbacks {
            self.start_cue_runs(&mut fx, *id, playback, now);
        }
        for (id, f) in fx.iter_mut() {
            let owner = self.playbacks.get(id);
            let state = self.states.get(id);
            let level = state.map_or(0.0, PlaybackState::effective_level);
            for r in &mut f.runs {
                self.advance_run(r, owner, level, now);
            }
            // FX-108: a falling dip runs on, at the fader it had until fired again.
            let again = state.is_some_and(PlaybackState::is_active);
            for fall in &mut f.falling {
                let level = if again { level } else { fall.level };
                self.advance_run(&mut fall.run, owner, level, now);
            }
            let over = |r: &Run| r.ramp.is_some_and(|(s, f)| (now - s) as f32 >= f);
            // A live palette edit made a shape of an effect, or an effect of a shape: at once.
            let mut turned = false;
            for r in &mut f.runs {
                let level = is_level(&self.palettes, r);
                turned |= level != std::mem::replace(&mut r.level, level);
            }
            if turned {
                f.show_tops(&|i, n| self.htp(i, n), &|_, _| 0.0, |_, _| None);
            }
            f.runs.retain(|r| !(r.leaving && over(r) && !r.level));
            f.prune(now);
        }
        self.cue_fx = fx;
    }

    /// FX-24, 26: one run's clock by Δt · rate, its cue fades along.
    fn advance_run(&self, r: &mut Run, owner: Option<&Playback>, level: f32, now: Timestamp) {
        let p = r.params(&self.palettes, now);
        // FX-56: the playback's source takes the place of the entry's.
        let source = match owner.map(|o| o.shape_speed_source) {
            Some(ShapeSpeedSource::Free) => None,
            Some(ShapeSpeedSource::Bpm(n)) => Some((MasterKind::Bpm, n)),
            Some(ShapeSpeedSource::Rate(n)) => Some((MasterKind::Rate, n)),
            _ => speed_source(p.speed_source),
        };
        let mut rate = effect::rate(self.speed(p.bpm, source), r.entry.cycle_beats(&p));
        // FX-57: the fader sets the speed; the clock only advances, never jumps (FX-09).
        rate *= match owner.map(|o| o.shape_speed) {
            Some(ShapeSpeed::Fader) => f64::from(level),
            Some(ShapeSpeed::Fader200) => 2.0 * f64::from(level),
            _ => 1.0,
        };
        let from = r.last.max(r.start);
        size_member_clocks(&mut r.members, &r.clock, p.speed_to, r.entry.count);
        if now > from {
            r.clock.advance(now - from, rate);
            advance_member_clocks(&mut r.members, now - from, rate, p.speed_to);
        }
        r.last = now;
        let over = |(start, fade): (Timestamp, f32)| (now - start) as f32 >= fade;
        if let (Some((_, s, f)), Some(mb)) = (r.blend, &r.map_blend) {
            mb.apply(&mut r.entry, fade_progress((now - s) as f32, f));
        }
        if r.blend.is_some_and(|(_, s, f)| over((s, f))) {
            r.blend = None;
            r.map_blend = None;
        }
        if !r.leaving && r.ramp.is_some_and(over) {
            r.ramp = None;
        }
    }

    /// FX-105: `Entry::htp_only` in this patch.
    fn htp_only(&self, e: &effect::Entry) -> bool {
        e.htp_only(&|id| resolve_mode(&self.profiles, self.fixtures.get(&id)?))
    }

    /// FX-63: the attribute of this item is `Htp` in this patch.
    fn htp(&self, item: Item, name: &str) -> bool {
        let fixture = self.fixtures.get(&item.fixture);
        let mode = fixture.and_then(|f| resolve_mode(&self.profiles, f));
        mode.and_then(|m| m.item_logical(item.cell, name))
            .is_some_and(|a| a.kind == AttributeKind::Htp)
    }

    /// FX-107: the current cue of a playback holds or tracks a dip, and no intensity or other
    /// dimmer effect. Allocation-free once the runs of the cue are there.
    fn only_dips(&self, id: PlaybackId) -> bool {
        let (Some(playback), state) = (self.playbacks.get(&id), self.states.get(&id)) else {
            return false;
        };
        let Some(activated) = state.and_then(|s| s.activated) else {
            return false;
        };
        let at = cue_index(playback, state);
        let cue = at.and_then(|i| playback.cues.get(i)).map(|c| c.number);
        match (self.cue_fx.get(&id)).filter(|f| f.activated == activated && f.cue == cue) {
            Some(fx) => {
                let runs = fx.runs.iter().filter(|r| !r.leaving);
                self.cue_only_dips(playback, at, runs.map(|r| (&r.entry, r.htp_only)))
            }
            // FX-107: in the tick of a fire or a cue change the runs are not built yet (`start_cue_runs`).
            None => self.stored_only_dips(playback, at),
        }
    }

    /// FX-107: the same of the stored entries of the cue at `at`. Allocates only when it has effects.
    fn stored_only_dips(&self, playback: &Playback, at: Option<usize>) -> bool {
        let entries = at.map(|i| playback.effect_state(i)).unwrap_or_default();
        self.cue_only_dips(playback, at, entries.iter().map(|e| (e, self.htp_only(e))))
    }

    /// FX-112: what a fire of the playback would show only dips. A list that fires starts on its
    /// next cue (CUE-16, 28), so this is judged before the fader is raised.
    fn fires_only_dips(&self, id: PlaybackId) -> bool {
        let Some(playback) = self.playbacks.get(&id) else {
            return false;
        };
        let state = self.states.get(&id);
        let goes = is_list(playback)
            && !state.is_some_and(PlaybackState::is_active)
            && (playback.kind == PlaybackKind::Chase || playback.list.fire_first_cue);
        let at = match state.filter(|_| goes) {
            Some(s) => (s.run.next_cue(playback))
                .and_then(|n| playback.cues.iter().position(|c| c.number == n)),
            None => cue_index(playback, state),
        };
        self.stored_only_dips(playback, at)
    }

    /// FX-107: the entries and the values of the cue at `at` hold a dip and no other intensity.
    fn cue_only_dips<'a>(
        &self,
        playback: &Playback,
        at: Option<usize>,
        entries: impl Iterator<Item = (&'a effect::Entry, bool)>,
    ) -> bool {
        let htp = |item: Item, name: &str| {
            let mode =
                (self.fixtures.get(&item.fixture)).and_then(|f| resolve_mode(&self.profiles, f));
            mode.and_then(|m| m.item_logical(item.cell, name))
                .is_some_and(|l| l.kind == AttributeKind::Htp)
        };
        let (mut dip, mut other) = (false, false);
        for (entry, htp_only) in entries {
            if is_dip(&self.palettes, entry, htp_only) {
                dip = true;
            } else {
                other |=
                    (entry.members.iter()).any(|m| entry.attributes.iter().any(|a| htp(*m, a)));
            }
        }
        dip && !other
            && at.is_some_and(|at| {
                !(playback.state_values(at).flat_map(|v| v.iter()))
                    .any(|(item, a)| a.keys().any(|name| htp(*item, name)))
            })
    }

    /// FX-107: a Swop on a playback that only dips is a Flash; the latest other Swop wins.
    fn settle_swop(&mut self) {
        // Otherwise the raw owner stands.
        if !self.swop_owner.is_some_and(|o| self.only_dips(o)) {
            return;
        }
        self.swop_owner = (self.states.iter())
            .filter(|(id, s)| {
                let master = || {
                    (self.playbacks.get(id)).is_some_and(|p| p.kind == PlaybackKind::GroupMaster)
                };
                s.swop && (s.is_active() || master()) && !self.only_dips(**id)
            })
            .max_by_key(|(_, s)| s.swop_seq)
            .map(|(id, _)| *id);
    }

    /// PRG-18: the attribute group the wheels show; always accepted.
    pub fn active_group(&self) -> AttributeGroup {
        self.active_group
    }

    pub fn set_active_group(&mut self, group: AttributeGroup) {
        self.active_group = group;
        self.effect_wheels = false; // FX-17: an attribute-group pick takes the wheels back
    }

    /// PRG-18: after a selection change, leave a group no target has for the
    /// first one (I P C G B E S) some target has. Stored, not computed lazily.
    fn follow_active_group(&mut self) {
        if self.programmer.items().is_empty() && self.blind.is_none() {
            self.highlight = false; // PRG-26: deselecting stops Highlight (not in Blind, PRG-106)
        }
        let targets = self.programmer.target_items();
        let has = |g: AttributeGroup| {
            targets.iter().any(|i| {
                self.mode_of(i.fixture)
                    .is_some_and(|m| m.item_attributes(i.cell).iter().any(|l| l.group == g))
            })
        };
        if targets.is_empty() || has(self.active_group) {
            return;
        }
        use AttributeGroup::*;
        if let Some(g) = [I, P, C, G, B, E, S].into_iter().find(|g| has(*g)) {
            self.active_group = g;
        }
    }

    /// The mode a fixture is patched in; `None` when the fixture or its profile is gone.
    fn mode_of(&self, id: FixtureId) -> Option<&Mode> {
        self.fixtures
            .get(&id)
            .and_then(|f| resolve_mode(&self.profiles, f))
    }

    /// PRG-17: names of the active group's attributes that at least one
    /// target has, in target order then profile order. Colour is shown as the
    /// colour model's wheels, ahead of the group's other attributes.
    pub fn wheel_layout(&self) -> Vec<String> {
        // FX-17: while the effect wheels are on and an entry is current, they are the layout.
        if let Some(e) = self.current_entry().filter(|_| self.effect_wheels) {
            // FX-93: the layout follows the entry.
            let p = pointed(&self.palettes, e);
            let mut names = vec!["Size", "Speed"];
            // FX-111: a dip has no Top.
            let dips = self.light(e) == Some(effect::Light::Dips);
            if let Some(m) = &e.map {
                names.extend(["Angle", "Zoom", "Repeat", "Crossfade"]);
                if m.output != effect::MapOutput::Colour && !dips {
                    names.push("Top");
                }
                names.push("Beats");
            } else {
                names.extend(["Spread", "Phase"]);
                match e.shape {
                    effect::Shape::Wave(
                        effect::Wave::Square | effect::Wave::Pulse | effect::Wave::Burst,
                    ) => names.push("Width"),
                    effect::Shape::Colour(effect::ColourShape::ColourMix) => {
                        names.push("Crossfade")
                    }
                    _ => {}
                }
                if p.mode == effect::Mode::Absolute && !dips {
                    names.push("Top");
                }
                names.extend(["Beats", "Wings", "Size →", "Speed →"]);
            }
            return names.into_iter().map(String::from).collect();
        }
        let mut names: Vec<String> = Vec::new();
        let mut colour = false;
        for item in self.programmer.target_items() {
            let attributes =
                (self.mode_of(item.fixture).into_iter()).flat_map(|m| m.item_attributes(item.cell));
            for l in attributes {
                if l.group != self.active_group {
                    continue;
                }
                if l.is_colour() {
                    colour = true;
                } else if !names.iter().any(|n| n == l.name) {
                    names.push(l.name.to_string());
                }
            }
        }
        // PRG-17: on I the Dimmer is the first wheel, whatever channel the profile gives it.
        if self.active_group == AttributeGroup::I {
            if let Some(i) = names.iter().position(|n| n == DIMMER) {
                let d = names.remove(i);
                names.insert(0, d);
            }
        }
        if colour {
            let wheels = self.colour_model.wheels().iter().map(|w| w.to_string());
            names.splice(0..0, wheels);
        }
        names
    }

    /// PRG-19..21, 36: move `attribute` of every target that has it by
    /// `steps` wheel steps. A wheel of the current colour model moves Colour
    /// (PRG-32). Refused turns change nothing.
    pub fn turn_wheel(
        &mut self,
        attribute: &str,
        steps: i32,
        resolution: Resolution,
    ) -> Result<(), CoreError> {
        if let Some(turned) = self.turn_effect_wheel(attribute, steps) {
            return turned;
        }
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let step = match resolution {
            Resolution::Normal => self.settings.wheel_step_normal,
            Resolution::Fine => self.settings.wheel_step_fine,
            Resolution::Coarse => self.settings.wheel_step_coarse,
        };
        let delta = steps as f32 * step;
        let colour_wheel = self.colour_model.wheels().contains(&attribute);
        let name = if colour_wheel { COLOUR } else { attribute };
        // PRG-59: with Fan on and two or more items, each moves by its own share of `delta`.
        let list = self.fan_list(attribute);
        // PRG-76: the share follows the item's position k in the list, over N positions.
        let (ks, n) = self.programmer.list_positions(list.len());
        let shares: Vec<(Item, f32)> = match self.fan {
            Some(curve) if n >= 2 => {
                let factors = fan_factors(curve, n as usize);
                (list.iter().zip(&ks))
                    .map(|(item, &k)| {
                        let share = factors.get(k as usize).copied().unwrap_or(0.0);
                        (*item, delta * share)
                    })
                    .collect()
            }
            _ => targets.into_iter().map(|item| (item, delta)).collect(),
        };
        let mut new = Vec::new();
        for (item, delta) in shares {
            let Some(l) =
                (self.mode_of(item.fixture)).and_then(|m| m.item_logical(item.cell, name))
            else {
                continue;
            };
            let moved = match (colour_wheel, self.start_value(item, &l)) {
                (true, Value::Colour(c)) => self
                    .colour_model
                    .turn(attribute, c, delta)
                    .map(Value::Colour),
                (false, Value::Level(v)) => Some(Value::Level((v + delta).clamp(0.0, 1.0))),
                _ => None,
            };
            if let Some(value) = moved {
                new.push((item, value));
            }
        }
        if new.is_empty() {
            return Err(CoreError::AttributeNotInTargets(attribute.to_string()));
        }
        for (item, value) in new {
            self.set_item_value(item, name, value)?;
        }
        Ok(())
    }

    /// IPC-39: put an absolute level on `attribute` of every target that has it. Refused
    /// requests change nothing; Colour is set through [`Engine::set_colour`].
    pub fn set_programmer_level(&mut self, attribute: &str, value: f32) -> Result<(), CoreError> {
        if !(0.0..=1.0).contains(&value) {
            return Err(CoreError::InvalidLevel(value));
        }
        if attribute == COLOUR {
            return Err(CoreError::InvalidOption(
                "level: Colour takes a hue and a saturation".into(),
            ));
        }
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let with: Vec<Item> = (targets.into_iter())
            .filter(|i| {
                self.mode_of(i.fixture)
                    .is_some_and(|m| m.item_logical(i.cell, attribute).is_some())
            })
            .collect();
        if with.is_empty() {
            return Err(CoreError::AttributeNotInTargets(attribute.to_string()));
        }
        for item in with {
            self.set_item_value(item, attribute, Value::Level(value))?;
        }
        Ok(())
    }

    /// PRG-104: put a typed value on `attribute` of every target that has it: a colour wheel in
    /// its own unit, a slotted attribute as a slot number, anything else in percent. Everything
    /// is checked first; a refusal changes nothing.
    pub fn type_value(&mut self, attribute: &str, typed: f32) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let colour_wheel = self.colour_model.wheels().contains(&attribute);
        let name = if colour_wheel { COLOUR } else { attribute };
        let (lo, hi, unit) = match attribute {
            "Hue" if colour_wheel => (0.0, 360.0, "0–360°"),
            "Kelvin" if colour_wheel => (1800.0, 10000.0, "1800–10000 K"),
            _ => (0.0, 100.0, "0–100 %"),
        };
        // Per target: its slot count (0 = none) when it has the attribute.
        let mut with: Vec<(Item, usize)> = Vec::new();
        for item in targets {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            if mode.item_logical(item.cell, name).is_none() {
                continue;
            }
            let def = match item.cell {
                None => mode.attribute(name),
                Some(c) => mode.cell(c).and_then(|c| c.attribute(name)),
            };
            with.push((item, def.map_or(0, |d| d.slots.len())));
        }
        if with.is_empty() {
            return Err(CoreError::AttributeNotInTargets(attribute.to_string()));
        }
        let fewest = with.iter().map(|w| w.1).filter(|n| *n > 0).min();
        let slotted = !colour_wheel && fewest.is_some();
        if slotted {
            let ok =
                typed.fract() == 0.0 && typed >= 1.0 && fewest.is_some_and(|n| typed <= n as f32);
            if !ok {
                return Err(CoreError::ValueRefused(format!(
                    "{attribute} has {} slots",
                    fewest.unwrap_or(0)
                )));
            }
        } else if !(lo..=hi).contains(&typed) {
            return Err(CoreError::ValueRefused(format!("{attribute} takes {unit}")));
        }
        let mut new = Vec::new();
        for (item, _) in with {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            let Some(l) = mode.item_logical(item.cell, name) else {
                continue;
            };
            let value = if colour_wheel {
                match self.start_value(item, &l) {
                    Value::Colour(c) => self
                        .colour_model
                        .set(attribute, c, typed)
                        .map(Value::Colour),
                    _ => None,
                }
            } else {
                let def = match item.cell {
                    None => mode.attribute(name),
                    Some(c) => mode.cell(c).and_then(|c| c.attribute(name)),
                };
                match def.map(|d| d.slots.as_slice()) {
                    Some([_, ..]) if slotted => def
                        .and_then(|d| d.slots.get(typed as usize - 1))
                        .map(|s| Value::Level((f32::from(s.from) + f32::from(s.to)) / 2.0 / 255.0)),
                    _ => Some(Value::Level(typed / 100.0)),
                }
            };
            if let Some(v) = value {
                new.push((item, v));
            }
        }
        for (item, v) in new {
            self.set_item_value(item, name, v)?;
        }
        Ok(())
    }

    /// IPC-23: set Colour of every target that has it to `hue`/`saturation` (0.0-1.0), keeping
    /// each one's brightest component like the HSI wheels (PRG-31, PRG-32).
    pub fn set_colour(&mut self, hue: f32, saturation: f32) -> Result<(), CoreError> {
        if let Some(bad) = [hue, saturation]
            .into_iter()
            .find(|x| !(0.0..=1.0).contains(x))
        {
            return Err(CoreError::InvalidLevel(bad));
        }
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut new = Vec::new();
        for item in targets {
            let mode = self.mode_of(item.fixture);
            if let Some(l) = mode.and_then(|m| m.item_logical(item.cell, COLOUR)) {
                if let Value::Colour(c) = self.start_value(item, &l) {
                    let (_, _, v) = c.to_hsv();
                    new.push((item, TargetColour::from_hsv(hue, saturation, v)));
                }
            }
        }
        if new.is_empty() {
            return Err(CoreError::AttributeNotInTargets(COLOUR.to_string()));
        }
        for (item, c) in new {
            self.set_item_value(item, COLOUR, c)?;
        }
        Ok(())
    }

    /// PRG-65/66: move the target colour along the locus by a CTO/CTB step (mired), keeping its
    /// brightest component; black starts from 6500 K at full. Result clamps to 1800..=10000 K.
    pub fn ct_step(&mut self, step: CtStep) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut new = Vec::new();
        for item in targets {
            let mode = self.mode_of(item.fixture);
            if let Some(l) = mode.and_then(|m| m.item_logical(item.cell, COLOUR)) {
                if let Value::Colour(c) = self.start_value(item, &l) {
                    let k = colour::kelvin(c).unwrap_or(6500.0);
                    let k = (1e6 / (1e6 / k + step.mired())).clamp(1800.0, 10000.0);
                    let max = c.r.max(c.g).max(c.b);
                    let scale = if max > 0.0 { max } else { 1.0 };
                    new.push((item, colour::planck(k).scaled(scale)));
                }
            }
        }
        if new.is_empty() {
            return Err(CoreError::AttributeNotInTargets(COLOUR.to_string()));
        }
        for (item, c) in new {
            self.set_item_value(item, COLOUR, c)?;
        }
        Ok(())
    }

    /// PRG-67: replace the gel table (tests and the daemon; the default is LEE).
    pub fn set_gels(&mut self, gels: GelTable) {
        self.gels = gels;
    }

    /// PRG-68: set the target colour to gel `number`, keeping its brightest component (black
    /// comes up at full). Fixtures without Colour are skipped.
    pub fn gel(&mut self, number: u32) -> Result<(), CoreError> {
        let targets = self.programmer.target_items();
        self.apply_gel(self.gel_plan(number, &targets)?)
    }

    /// PRG-68: what `gel` would set on `targets`; refuses without changing anything.
    fn gel_plan(
        &self,
        number: u32,
        targets: &[Item],
    ) -> Result<Vec<(Item, TargetColour)>, CoreError> {
        let gel = self
            .gels
            .colour(number)
            .ok_or(CoreError::UnknownGel(number))?;
        if targets.is_empty() {
            return Err(CoreError::EmptySelection);
        }
        let mut new = Vec::new();
        for &item in targets {
            let mode = self.mode_of(item.fixture);
            if let Some(l) = mode.and_then(|m| m.item_logical(item.cell, COLOUR)) {
                if let Value::Colour(c) = self.start_value(item, &l) {
                    let max = c.r.max(c.g).max(c.b);
                    new.push((item, gel.scaled(if max > 0.0 { max } else { 1.0 })));
                }
            }
        }
        if new.is_empty() {
            return Err(CoreError::AttributeNotInTargets(COLOUR.to_string()));
        }
        Ok(new)
    }

    fn apply_gel(&mut self, plan: Vec<(Item, TargetColour)>) -> Result<(), CoreError> {
        for (item, c) in plan {
            self.set_item_value(item, COLOUR, c)?;
        }
        Ok(())
    }

    /// PRG-20: programmer value, else what is on the output, else the held value. PRG-47: a
    /// cell reads its own merged output and held value; the virtual cell Dimmer starts full.
    fn start_value(&self, item: Item, l: &LogicalAttribute) -> Value {
        let own = match self.programmer.stored_item(item, l.name) {
            Some(Stored::Value(v)) => Some(v),
            _ => None,
        };
        own.unwrap_or_else(|| self.output_with(&self.programmer, item, l))
    }

    /// What the merge gives the attribute with `programmer` as the programmer, else the held
    /// value, else the default.
    fn output_with(&self, programmer: &Programmer, item: Item, l: &LogicalAttribute) -> Value {
        let id = item.fixture;
        let merged = || {
            let (fixture, mode) = (self.fixtures.get(&id)?, self.mode_of(id)?);
            merge_attribute(
                &MergeSources {
                    playbacks: &self.playbacks,
                    states: &self.states,
                    programmer,
                    palettes: &self.palettes,
                    swop_owner: self.swop_owner,
                    only: None,
                    above: [0.0; 5],
                    no_falls: false,
                },
                fixture,
                mode,
                l,
                self.last_tick.unwrap_or_default(),
                (item.cell, &|_| false, Parts::All),
                None,
            )
            .map(|c| c.value)
        };
        merged()
            .or_else(|| held_value(&self.held, item, l.name))
            .unwrap_or(match l.kind {
                AttributeKind::Htp if item.cell.is_some() => l.default,
                AttributeKind::Htp => Value::Level(0.0),
                AttributeKind::Ltp => l.default,
            })
    }

    /// FX-104: the seconds of one cycle of `e` at its effective speed; `None` when stopped.
    fn round_s(&self, e: &effect::Entry) -> Option<f64> {
        let p = pointed(&self.palettes, e);
        let bpm = self.speed(p.bpm, speed_source(p.speed_source));
        let rate = effect::rate(bpm, e.cycle_beats(&p));
        // `bpm` is an f32: without the rounding a typed 7 reads 7.0000002.
        (rate > 0.0).then(|| six_digits(1.0 / rate))
    }

    /// PRG-35 / IPC-11: the programmer state for rendering.
    pub fn programmer_view(&self) -> ProgrammerView {
        use AttributeGroup::*;
        // PRG-47, PRG-55: wheels, groups, the picker and `targets` read the target items.
        let items = self.programmer.target_items();
        let targets = items.clone();
        let attribute_groups = [I, P, C, G, B, E, S, Fx]
            .into_iter()
            .map(|group| AttributeGroupState {
                group,
                available: items.iter().any(|i| {
                    self.mode_of(i.fixture)
                        .is_some_and(|m| m.item_attributes(i.cell).iter().any(|l| l.group == group))
                }),
                has_values: items.iter().any(|&i| {
                    let values = self.programmer.values_of(i);
                    values.zip(self.mode_of(i.fixture)).is_some_and(|(v, m)| {
                        v.keys()
                            .any(|n| m.item_logical(i.cell, n).is_some_and(|l| l.group == group))
                    })
                }),
            })
            .collect();
        // Per wheel: the first target that has the attribute speaks for all.
        let current = self.current_entry().filter(|_| self.effect_wheels);
        let wheels = self
            .wheel_layout()
            .into_iter()
            .filter_map(|attribute| {
                // FX-33: an effect wheel shows its parameter as a fraction of the FX-06 range.
                if let Some(e) = current {
                    let p = pointed(&self.palettes, e);
                    let beats = effect::BEATS
                        .iter()
                        .position(|b| Beats::Count(*b) == p.beats);
                    // FX-101: a resting Speed wheel shows the master's tempo.
                    let followed = (attribute == "Speed")
                        .then(|| self.followed_bpm(p.speed_source))
                        .flatten();
                    let value = match attribute.as_str() {
                        "Size" => p.size,
                        "Top" => p.top,
                        "Width" => p.width,
                        "Crossfade" => p.crossfade,
                        "Angle" => e.map.as_ref().map_or(0.0, |m| m.angle / 360.0),
                        "Zoom" => e.map.as_ref().map_or(0.0, |m| (m.zoom - 0.1) / 9.9),
                        "Repeat" => e
                            .map
                            .as_ref()
                            .map_or(0.0, |m| f32::from(m.repeat.saturating_sub(1)) / 15.0),
                        "Speed" => (followed.map_or(p.bpm, |f| f.1) / 600.0).clamp(0.0, 1.0),
                        "Spread" => p.spread / 1440.0,
                        "Phase" => p.phase / 360.0,
                        "Beats" => beats.unwrap_or(2) as f32 / 6.0,
                        "Wings" => f32::from(p.wings.saturating_sub(1)) / 7.0,
                        "Size →" => p.size_to / 2.0,
                        "Speed →" => (p.speed_to - 0.25) / 3.75,
                        _ => 0.0,
                    };
                    return Some(WheelState {
                        attribute,
                        value,
                        touched: true,
                        sixteen_bit: false,
                        palette: None,
                        auto: false,
                        follows: followed.map(|f| f.0),
                    });
                }
                let colour_wheel = self.colour_model.wheels().contains(&attribute.as_str());
                let name = if colour_wheel {
                    COLOUR
                } else {
                    attribute.as_str()
                };
                let (item, l) = items.iter().find_map(|&i| {
                    Some((i, self.mode_of(i.fixture)?.item_logical(i.cell, name)?))
                })?;
                let start = self.start_value(item, &l);
                let value = match start {
                    Value::Colour(c) => self.colour_model.wheel_value(&attribute, c)?,
                    Value::Level(v) => v,
                };
                let stored = self.programmer.stored_item(item, name);
                // IPC-46: the frame writer mixes this emitter on some target (ENG-21).
                let auto = l.emitter
                    && items.iter().any(|i| {
                        let Some(mode) = self.mode_of(i.fixture).filter(|m| m.automix) else {
                            return false;
                        };
                        let defs = match i.cell {
                            None => Some(&mode.attributes),
                            Some(c) => mode.cell(c).map(|c| &c.attributes),
                        };
                        defs.is_some_and(|d| {
                            d.iter().any(|a| {
                                a.emitter
                                    && a.name == name
                                    && a.cie.and_then(colour::rgb_equivalent).is_some()
                            })
                        })
                    });
                Some(WheelState {
                    auto,
                    value,
                    touched: stored.is_some(),
                    palette: match stored {
                        Some(Stored::Reference(r)) => Some(r.palette),
                        _ => None,
                    },
                    sixteen_bit: l.sixteen_bit,
                    attribute,
                    follows: None,
                })
            })
            .collect();
        // IPC-22: the first target that has Colour speaks for the picker.
        let colour = items.iter().find_map(|&i| {
            let l = self.mode_of(i.fixture)?.item_logical(i.cell, COLOUR)?;
            let Value::Colour(c) = self.start_value(i, &l) else {
                return None;
            };
            let (hue, saturation, _) = c.to_hsv();
            Some(ColourView {
                hue,
                saturation,
                r: c.r,
                g: c.g,
                b: c.b,
                kelvin: colour::kelvin(c).map(|k| (k / 10.0).round() * 10.0),
                gel: self.gels.reading(c).map(|g| GelRef {
                    range: "Lee",
                    number: g.number,
                    name: g.name.clone(),
                }),
            })
        });
        let palettes = self.palette_use(&items);
        ProgrammerView {
            selection: self.programmer.items().to_vec(),
            targets,
            active_group: self.active_group,
            attribute_groups,
            wheels,
            in_programmer: self.programmer.values().keys().copied().collect(),
            colour_model: self.colour_model,
            contents: (self.programmer.values().iter())
                .map(|(&item, values)| FixtureValues {
                    fixture: item,
                    values: values
                        .iter()
                        .map(|(name, stored)| {
                            (name.clone(), self.resolve_stored(item, name, *stored))
                        })
                        .collect(),
                    palettes: values
                        .iter()
                        .filter_map(|(name, stored)| match stored {
                            Stored::Reference(r) => Some((name.clone(), r.palette)),
                            Stored::Value(_) => None,
                        })
                        .collect(),
                    fading: values
                        .keys()
                        .filter_map(|name| {
                            let fade = self.programmer.fade(item, name)?;
                            Some((
                                name.clone(),
                                fade.progress(self.last_tick.unwrap_or_default()),
                            ))
                        })
                        .collect(),
                })
                .collect(),
            colour,
            palettes,
            located: (self.programmer.located().iter())
                .map(|(&i, attrs)| (i, attrs.keys().cloned().collect()))
                .collect(),
            highlight: self.highlight,
            fan: self.fan,
            fan_curve: self.fan_curve,
            grid: self.programmer.grid(),
            stage: self.programmer.stage(),
            positions: self.programmer.positions().to_vec(),
            position_count: self.programmer.position_count(),
            effects: (self.programmer.effects.iter())
                .map(|e| EffectView {
                    id: e.id,
                    look: e.look.clone(),
                    shape: e.shape,
                    attributes: e.attributes.clone(),
                    members: e.members.clone(),
                    positions: (e.positions.iter())
                        .map(|&k| {
                            if e.count == 0 {
                                0.0
                            } else {
                                k as f32 / e.count as f32
                            }
                        })
                        .collect(),
                    params: pointed(&self.palettes, e),
                    round_s: self.round_s(e),
                    palette: e.palette,
                    stack: e.stack,
                    blend: e.blend,
                    light: self.light(e),
                    steps: e.steps.clone(),
                    recording: e.recording,
                    map: match (e.shape, &e.map) {
                        (effect::Shape::Map(source), Some(m)) => Some(crate::programmer::MapView {
                            source,
                            output: m.output,
                            angle: m.angle,
                            zoom: m.zoom,
                            centre: m.centre,
                            repeat: m.repeat,
                            colours: e.colours.clone(),
                            crossfade: pointed(&self.palettes, e).crossfade,
                            text: m.text.clone(),
                            image: m.image,
                            points: (0..e.members.len())
                                .map(|i| match e.canvas.points.get(i) {
                                    Some(&Some((u, v))) => Some([u, v]),
                                    _ => None,
                                })
                                .collect(),
                        }),
                        _ => None,
                    },
                    unplaced: e.unplaced(),
                    current: self.programmer.current == Some(e.id),
                    colours: e.colours.clone(),
                    white_base: self.white_base(e),
                    dark: self.dark(e),
                    finished: {
                        let live = self.effect_live.get(&e.id);
                        e.finished(
                            &pointed(&self.palettes, e),
                            live.map_or(0.0, |l| l.clock.theta()),
                            live.map_or(&[][..], |l| &l.members),
                        )
                    },
                })
                .collect(),
            effect_wheels: self.effect_wheels,
            runnable_looks: self.runnable_looks(&items),
        }
    }

    /// PAL-26: palettes referenced in the programmer, and those that resolve something for the
    /// targets (all of them when nothing is selected).
    fn palette_use(&self, targets: &[Item]) -> PaletteUse {
        let mut in_use: Vec<PaletteId> = (self.programmer.values().values())
            .flat_map(|attrs| attrs.values())
            .filter_map(|s| match s {
                Stored::Reference(r) => Some(r.palette),
                Stored::Value(_) => None,
            })
            .collect();
        in_use.sort_unstable();
        in_use.dedup();
        let relevant = (self.palettes.values())
            .filter(|p| {
                // FX-22: an effect palette counts; FX-31 refuses it on apply when nobody fits.
                targets.is_empty()
                    || !p.effects.is_empty()
                    || self.palette_plan(p.number, targets).is_ok()
            })
            .map(|p| p.id)
            .collect();
        PaletteUse { in_use, relevant }
    }

    /// PRG-30: how Colour is shown on the wheels; the colour itself does not change.
    pub fn colour_model(&self) -> ColourModel {
        self.colour_model
    }

    pub fn set_colour_model(&mut self, model: ColourModel) {
        self.colour_model = model;
    }

    /// PRG-15: the programmer's manual values whose attribute is in `mask`.
    pub fn contents(&self, mask: &[AttributeGroup]) -> Values {
        let mut out = Values::new();
        for (item, attrs) in self.programmer.values() {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            for (name, value) in attrs {
                let in_mask = mode.item_logical(item.cell, name);
                if in_mask.is_some_and(|l| mask.contains(&l.group)) {
                    out.entry(*item).or_default().insert(name.clone(), *value);
                }
            }
        }
        out
    }

    /// PRG-08/09/11: run one command line. Parse and resolve first, then apply,
    /// so a refused line changes nothing.
    pub fn execute_command(&mut self, tokens: &[&str]) -> Result<(), CoreError> {
        let cmd = command::parse(tokens)?;
        let group = single_group(&cmd);
        self.run_command(cmd, group)?;
        if let Some(id) = group {
            self.group_notice(id); // PRG-96: only when the whole line went through
        }
        Ok(())
    }

    fn run_command(
        &mut self,
        cmd: command::Command,
        group: Option<GroupId>,
    ) -> Result<(), CoreError> {
        let typed = if cmd.selection.is_empty() {
            None
        } else {
            // PRG-48: `.`-first forms read the selection as it is before this line applies.
            let mut selected: Vec<FixtureId> = Vec::new();
            for i in self.programmer.items() {
                if !selected.contains(&i.fixture) {
                    selected.push(i.fixture);
                }
            }
            let mut list: Vec<Item> = Vec::new();
            for (not, item) in &cmd.selection {
                let ids = self.expand_items(item, &selected);
                if *not {
                    list.retain(|f| !ids.contains(f));
                } else {
                    for id in ids {
                        if !list.contains(&id) {
                            list.push(id);
                        }
                    }
                }
            }
            if list.is_empty() {
                // PAT-30: a line naming one parked fixture is refused with its number.
                if let [(false, one)] = &cmd.selection[..] {
                    let parked = (one.kind == Kind::Fixture && one.from == one.to)
                        .then(|| self.numbers.get(&one.from))
                        .flatten()
                        .and_then(|id| self.fixtures.get(id))
                        .filter(|f| f.parked);
                    if let Some(f) = parked {
                        return Err(CoreError::Parked(f.number));
                    }
                }
                // PAT-30: a group of only parked fixtures selects nothing and warns.
                if let Some(g) = group.filter(|g| self.groups.get(g).is_some_and(|m| !m.is_empty()))
                {
                    return self.select_group(g);
                }
                // PRG-96: a line naming one group says so when that group has no fixtures.
                return Err(group.map_or(CoreError::EmptySelection, CoreError::GroupEmpty));
            }
            Some(list)
        };
        // PRG-79: `Group n` alone brings the group's grid back.
        let typed_grid = group.and_then(|g| self.group_grids.get(&g).copied());
        if let Some(number) = cmd.palette {
            // PAL-10: plan against the typed selection first, so a refusal changes nothing.
            let (time, overlap) = self.palette_timing(Timing::default())?;
            let targets = typed
                .clone()
                .unwrap_or_else(|| self.programmer.target_items());
            // FX-22: an effect-only palette resolves no value and is no misfit.
            let effects = self.palette(number).is_some_and(|p| !p.effects.is_empty());
            let plan = match self.palette_plan(number, &targets) {
                Err(CoreError::PaletteDoesNotFit(..)) if effects => None,
                plan => Some(plan?),
            };
            if let Some(list) = typed {
                self.replace_typed(list, typed_grid);
            }
            let values = plan.is_some();
            if let Some((id, plan)) = plan {
                self.put_palette_timed(id, plan, time, overlap);
            }
            if effects {
                let made = self.effect_apply(&EffectApply::Palette(number));
                if !values {
                    made?;
                }
            }
            return Ok(());
        }
        if let Some(number) = cmd.gel {
            // PRG-68: plan against the typed selection first, so a refusal changes nothing.
            let targets = typed
                .clone()
                .unwrap_or_else(|| self.programmer.target_items());
            let plan = self.gel_plan(number, &targets)?;
            if let Some(list) = typed {
                self.replace_typed(list, typed_grid);
            }
            return self.apply_gel(plan);
        }
        if cmd.locate {
            // PRG-10: select, then Locate every group. `typed` is never empty here.
            if let Some(list) = typed {
                self.replace_typed(list, typed_grid);
            }
            return self.locate(&ALL_GROUPS);
        }
        let mut touched = Vec::new();
        let ten = if cmd.one_digit && self.settings.channel_levels == ChannelLevels::SingleDigit {
            10.0
        } else {
            1.0
        };
        let level = cmd.level.map(|v| v * ten / 100.0);
        if level.is_some() {
            let targets = typed
                .clone()
                .unwrap_or_else(|| self.programmer.target_items());
            if typed.is_none() && targets.is_empty() {
                return Err(CoreError::EmptySelection);
            }
            // PRG-47: `901 . 2 @ 50` sets cell 2's Dimmer, not the master.
            for item in targets {
                let mode = self.mode_of(item.fixture);
                for l in mode.into_iter().flat_map(|m| m.item_attributes(item.cell)) {
                    if l.group == AttributeGroup::I && l.kind == AttributeKind::Htp {
                        let start = match (cmd.relative, self.start_value(item, &l)) {
                            (true, Value::Level(v)) => v,
                            _ => 0.0,
                        };
                        touched.push((item, l.name.to_string(), start));
                    }
                }
            }
        }
        if let Some(list) = typed {
            self.replace_typed(list, typed_grid);
        }
        if let Some(level) = level {
            for (item, name, start) in touched {
                let new = if cmd.relative { start + level } else { level };
                self.set_item_value(item, &name, new.clamp(0.0, 1.0))?;
            }
        }
        Ok(())
    }

    /// Patched fixtures (user numbers, PAT-12) or members of existing groups (ids) named by one
    /// item, in typed order. Ranges walk only the entries that exist, so `1 Thro 4000000000`
    /// stays cheap.
    fn expand_items(&self, item: &command::Item, selected: &[FixtureId]) -> Vec<Item> {
        let (lo, hi) = (item.from.min(item.to), item.from.max(item.to));
        let desc = item.from > item.to;
        let ordered = |mut keys: Vec<u32>| {
            if desc {
                keys.reverse();
            }
            keys
        };
        let fixtures: Vec<FixtureId> = match item.kind {
            Kind::Selected => selected.to_vec(),
            Kind::Fixture => ordered(
                (self.numbers.range(lo..=hi))
                    .map(|(_, id)| *id)
                    .filter(|id| self.fixtures.get(id).is_some_and(|f| !f.parked)) // PAT-30
                    .collect(),
            ),
            Kind::Zone => ordered(
                (self.zones.iter())
                    .filter(|z| (lo..=hi).contains(&z.id))
                    .map(|z| z.fixture)
                    .collect(),
            ),
            Kind::Group => {
                let ids = ordered(self.groups.range(lo..=hi).map(|(id, _)| *id).collect());
                return ids
                    .iter()
                    .filter_map(|&g| self.group_members(g))
                    .flatten()
                    .collect();
            }
        };
        let Some(cells) = item.cells else {
            return fixtures.into_iter().map(Item::fixture).collect();
        };
        let mut out = Vec::new();
        for id in fixtures {
            let n = u32::try_from(self.cell_count(id)).unwrap_or(0);
            let (from, to) = match cells {
                Cells::All => (1, n),
                Cells::Range { from, to } => (from, to),
            };
            let mut range: Vec<u32> = (from.min(to).max(1)..=from.max(to).min(n)).collect();
            if from > to {
                range.reverse();
            }
            out.extend(
                range
                    .into_iter()
                    .filter_map(|c| u16::try_from(c).ok())
                    .map(|c| Item::cell(id, c)),
            );
        }
        out
    }

    // ---- palettes (PAL-01..12, 17..21) --------------------------------------

    /// PAL-23, scenario files and tests: place a palette as it is. Refused (nothing changes) for
    /// an id or number in use, a number outside 1–9999 or a cell in use.
    pub fn add_palette(&mut self, mut palette: Palette) -> Result<(), CoreError> {
        if palette.id == 0 || self.palettes.contains_key(&palette.id) {
            return Err(CoreError::DuplicatePalette(palette.id));
        }
        check_palette_number(palette.number)?;
        if self.palette(palette.number).is_some() {
            return Err(CoreError::PaletteNumberInUse(palette.number));
        }
        self.check_free_cell(palette.cell())?;
        self.palette_next_id = self.palette_next_id.max(palette.id.saturating_add(1));
        self.settle_entries(&mut palette.effects);
        self.palettes.insert(palette.id, palette);
        Ok(())
    }

    /// FX-29: what a saved entry leaves out: its group and positions, and the entry ids stay
    /// below the counter.
    fn settle_entries(&mut self, entries: &mut [effect::Entry]) {
        for e in entries {
            if let Some(group) = e.attributes.first().map(|a| self.attribute_group(a)) {
                e.group = group;
            }
            e.refresh();
            self.effect_next_id = self.effect_next_id.max(e.id.saturating_add(1));
        }
    }

    /// FX-21: the programmer entries of the mask, cut to the fixtures that are patched, a pointer
    /// holding the parameters it reads now.
    fn recorded_effects(&self, mask: &[AttributeGroup]) -> Vec<effect::Entry> {
        let hit = self
            .programmer
            .effects
            .iter()
            // FIX-22 (FX-72, 73): an entry still recording stays out of cues and palettes.
            .filter(|e| mask.contains(&e.group) && !e.recording);
        hit.filter_map(|e| {
            let mut e = e.clone();
            e.params = pointed(&self.palettes, &e);
            e.drop_members(|m| self.mode_of(m.fixture).is_none());
            e.refresh();
            (!e.members.is_empty()).then_some(e)
        })
        .collect()
    }

    /// PAL-01: record the programmer's contents in the mask onto a cell. An empty cell gets a
    /// new palette; a used one needs `mode` (PAL-06). Refused records change nothing.
    pub fn record_palette(&mut self, record: &Record) -> Result<PaletteId, CoreError> {
        self.record_palette_with(record, false)
    }

    /// `only_held` (PBK-49): a used palette takes only what it resolves for that fixture, and no
    /// effects.
    fn record_palette_with(
        &mut self,
        record: &Record,
        only_held: bool,
    ) -> Result<PaletteId, CoreError> {
        let cell = record.cell;
        let existing = self
            .palettes
            .values()
            .find(|p| p.cell() == cell)
            .map(|p| (p.id, p.number, p.kind()));
        let number = match existing {
            Some((_, number, _)) => {
                if record.mode.is_none() {
                    return Err(CoreError::PaletteUsed(number));
                }
                number
            }
            None => {
                self.check_free_cell(cell)?;
                match record.number {
                    Some(n) => {
                        check_palette_number(n)?;
                        if self.palette(n).is_some() {
                            return Err(CoreError::PaletteNumberInUse(n));
                        }
                        n
                    }
                    None => self.next_free_palette_number()?,
                }
            }
        };
        let mask = record
            .mask
            .clone()
            .unwrap_or_else(|| cell.window.mask().to_vec());
        let mut values = self.record_values(&mask);
        // FX-22: the entries of the mask, without members, a pointer as its parameters.
        let effects: Vec<effect::Entry> = (self.recorded_effects(&mask))
            .into_iter()
            .filter(|_| !only_held)
            .map(|mut e| {
                e.palette = None;
                e.members.clear();
                e.refresh();
                e
            })
            .collect();
        if record.record_by.unwrap_or(self.settings.record_by) == RecordBy::Mixed {
            self.mix_groups(&mut values);
        }
        let mode = existing.and(record.mode);
        if let (Some((id, ..)), Some(RecordMode::QuickMerge)) = (existing, mode) {
            if let Some(palette) = self.palettes.get(&id) {
                for (item, attrs) in values.iter_mut() {
                    attrs.retain(|name, _| {
                        if only_held {
                            self.palette_resolves(palette, *item, name)
                        } else {
                            palette.holds(name)
                        }
                    });
                }
                values.retain(|_, attrs| !attrs.is_empty());
            }
        }
        if values.is_empty() && effects.is_empty() {
            let letters: Vec<&str> = mask.iter().map(|g| palette::letter(*g)).collect();
            return Err(CoreError::NothingToRecord(format!(
                "{:?} (mask {})",
                cell.window,
                letters.join("")
            )));
        }
        let mut limit = Limit::from_record_as(record.record_as);
        if let (Some((_, _, kind)), Some(RecordMode::Merge | RecordMode::QuickMerge)) =
            (existing, mode)
        {
            limit = limit.capped_by(kind);
        }
        let detected = {
            let entries: BTreeMap<Item, Entry> = values
                .into_iter()
                .filter_map(|(item, values)| {
                    let fixture = self.fixtures.get(&item.fixture)?;
                    let mode = self.mode_of(item.fixture)?;
                    let profile = fixture.profile.as_str();
                    Some((
                        item,
                        Entry {
                            profile,
                            mode,
                            values,
                        },
                    ))
                })
                .collect();
            palette::detect(&entries, limit)?
        };
        match existing {
            Some((id, ..)) => {
                if let Some(palette) = self.palettes.get_mut(&id) {
                    match mode {
                        Some(RecordMode::Replace) | None => {
                            palette.global = detected.global;
                            palette.shared = detected.shared;
                            palette.shared_cells = detected.shared_cells;
                            // PAT-33: a parked fixture's value stays.
                            let kept: Vec<_> = (palette.fixtures.iter())
                                .filter(|(i, _)| {
                                    (self.fixtures.get(&i.fixture)).is_some_and(|f| f.parked)
                                })
                                .map(|(i, v)| (*i, v.clone()))
                                .collect();
                            palette.fixtures = detected.fixtures;
                            for (item, attrs) in kept {
                                palette.fixtures.entry(item).or_insert(attrs);
                            }
                            palette.effects = effects;
                        }
                        Some(_) => {
                            palette.merge(detected);
                            let named = |o: &effect::Entry| {
                                effects
                                    .iter()
                                    .any(|e| e.attributes.iter().any(|a| o.attributes.contains(a)))
                            };
                            palette.effects.retain(|o| !named(o));
                            palette.effects.extend(effects);
                        }
                    }
                }
                Ok(id)
            }
            None => {
                let id = self.palette_next_id;
                self.palette_next_id = id.saturating_add(1);
                let Detected {
                    global,
                    shared,
                    shared_cells,
                    fixtures,
                } = detected;
                let mut palette = Palette {
                    effects,
                    id,
                    number,
                    window: cell.window,
                    handle: cell.handle,
                    legend: String::new(),
                    icon: None,
                    global,
                    shared,
                    shared_cells,
                    fixtures,
                };
                palette.legend = self.gel_legend(&palette);
                self.palettes.insert(id, palette);
                Ok(id)
            }
        }
    }

    /// PAL-33: `L<number> <name>` (32 characters at most) when every colour in `palette` reads
    /// as the same gel, else empty.
    fn gel_legend(&self, palette: &Palette) -> String {
        let global = palette.global.values().filter_map(|v| match v {
            GlobalValue::Value(v) => Some(v),
            GlobalValue::Degrees { .. } => None,
        });
        let shared = palette.shared.values().flat_map(|a| a.values());
        let cells = palette
            .shared_cells
            .values()
            .flat_map(|c| c.values().flat_map(|a| a.values()));
        let fixtures = palette.fixtures.values().flat_map(|a| a.values());
        let mut gel = None;
        for value in global.chain(shared).chain(cells).chain(fixtures) {
            let Value::Colour(c) = value else { continue };
            match (self.gels.reading(*c), gel) {
                (None, _) => return String::new(),
                (Some(g), None) => gel = Some(g),
                (Some(g), Some(first)) if g.number != first.number => return String::new(),
                _ => {}
            }
        }
        gel.map(|g| {
            format!("L{} {}", g.number, g.name)
                .chars()
                .take(32)
                .collect()
        })
        .unwrap_or_default()
    }

    /// PAL-01, 03: the programmer's values in the mask as plain values; a reference is
    /// recorded as the value it resolves to now.
    fn record_values(&self, mask: &[AttributeGroup]) -> BTreeMap<Item, BTreeMap<String, Value>> {
        self.contents(mask)
            .into_iter()
            .map(|(item, attrs)| {
                let values = attrs
                    .into_iter()
                    .map(|(name, stored)| {
                        let value = self.resolve_stored(item, &name, stored);
                        (name, value)
                    })
                    .collect();
                (item, values)
            })
            .collect()
    }

    /// PAL-02 Mixed: a fixture with a touched attribute in group P (or C) also stores the rest
    /// of that group, untouched ones at their current output value (PRG-20). An item takes the
    /// rest of the group from its own attributes (a cell: its cell's, PRG-47).
    fn mix_groups(&self, values: &mut BTreeMap<Item, BTreeMap<String, Value>>) {
        for (&item, attrs) in values.iter_mut() {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            let own = mode.item_attributes(item.cell);
            let whole: Vec<&LogicalAttribute> = [AttributeGroup::P, AttributeGroup::C]
                .into_iter()
                .filter(|g| {
                    attrs
                        .keys()
                        .any(|n| own.iter().any(|l| l.name == n.as_str() && l.group == *g))
                })
                .flat_map(|g| own.iter().filter(move |l| l.group == g))
                .collect();
            for l in whole {
                if !attrs.contains_key(l.name) {
                    attrs.insert(l.name.to_string(), self.start_value(item, l));
                }
            }
        }
    }

    /// PAL-17: the lowest unused number.
    fn next_free_palette_number(&self) -> Result<u32, CoreError> {
        (1..=palette::MAX_NUMBER)
            .find(|n| self.palette(*n).is_none())
            .ok_or(CoreError::NoFreePaletteNumbers)
    }

    /// PAL-17: handles start at 1 and hold one palette.
    fn check_free_cell(&self, cell: Cell) -> Result<(), CoreError> {
        let window = format!("{:?}", cell.window);
        let handle = cell.handle;
        if handle == 0 {
            Err(CoreError::InvalidPaletteCell { window, handle })
        } else if self.palettes.values().any(|p| p.cell() == cell) {
            Err(CoreError::PaletteCellInUse { window, handle })
        } else {
            Ok(())
        }
    }

    /// PAL-08/09: the values palette `number` resolves for the targets, or for every patched
    /// fixture in user-number order when there are none (quick palette). Nothing is changed.
    fn palette_plan(
        &self,
        number: u32,
        targets: &[Item],
    ) -> Result<(PaletteId, PalettePlan), CoreError> {
        let palette = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?;
        let all: Vec<Item>;
        let list = if targets.is_empty() {
            // PRG-52: the cells the palette holds values for itself come with the fixtures.
            let cells = palette.fixtures.keys().filter(|i| i.cell.is_some());
            all = (self.numbers.values().map(|&id| Item::fixture(id)))
                .chain(cells.copied())
                .collect();
            &all
        } else {
            targets
        };
        let mut plan = Vec::new();
        for &item in list {
            let (Some(fixture), Some(mode)) =
                (self.fixtures.get(&item.fixture), self.mode_of(item.fixture))
            else {
                continue;
            };
            // PRG-47, 52: an item takes the palette through its own attributes, a cell with its
            // own values first.
            for l in mode.item_attributes(item.cell) {
                if let Some(v) = palette
                    .resolve(item, fixture, mode, l.name)
                    .filter(|v| v.same_kind(&l.default))
                {
                    plan.push((item, l.name.to_string(), v));
                }
            }
        }
        if plan.is_empty() {
            return Err(CoreError::PaletteDoesNotFit(
                format!("{} {}", palette.number, palette.legend)
                    .trim()
                    .to_string(),
                palette.kind() == crate::palette::PaletteKind::Normal,
            ));
        }
        Ok((palette.id, plan))
    }

    /// PAL-08/12: put a plan into the programmer as references (with the value as fallback)
    /// or as manual values. Counts as a programmer change (PRG-03).
    fn put_palette(&mut self, palette: PaletteId, plan: PalettePlan, as_reference: bool) {
        self.activation_seq = self.activation_seq.saturating_add(1);
        for (item, name, value) in plan {
            let stored = if as_reference {
                Stored::Reference(Reference { palette, value })
            } else {
                Stored::Value(value)
            };
            self.programmer
                .set_value(item, &name, stored, self.activation_seq);
        }
    }

    /// PAL-08/09: apply palette `number` to the targets (selection or sub-selection), or as a
    /// quick palette when nothing is selected. Refused when it resolves nothing for any target.
    /// PAL-13..15: with a time > 0 each attribute fades from its current output (the fixtures
    /// staggered by the overlap); the programmer holds the reference from the start.
    pub fn apply_palette(&mut self, number: u32, timing: Timing) -> Result<(), CoreError> {
        let (time, overlap) = self.palette_timing(timing)?;
        let effects = self.palette(number).is_some_and(|p| !p.effects.is_empty());
        let apply = EffectApply::Palette(number);
        match self.palette_plan(number, &self.programmer.target_items()) {
            // FX-22: an effect-only palette resolves no value and is no misfit.
            Err(CoreError::PaletteDoesNotFit(..)) if effects => self.effect_apply(&apply).map(drop),
            Err(e) => Err(e),
            Ok((id, plan)) => {
                self.put_palette_timed(id, plan, time, overlap);
                if effects {
                    let _ = self.effect_apply(&apply); // no target with its attributes: values only
                }
                Ok(())
            }
        }
    }

    /// PAL-15: the time and overlap of an apply: typed, else the master; refused out of range.
    fn palette_timing(&self, timing: Timing) -> Result<(f32, f32), CoreError> {
        let time = timing.time.unwrap_or(self.settings.palette_time);
        let overlap = timing.overlap.unwrap_or(self.settings.palette_overlap);
        check_palette_timing(time, overlap)?;
        Ok((time, overlap))
    }

    /// PAL-13/14: put the plan in the programmer as references, with a fade per attribute when
    /// `time` > 0. The fade's `from` is the output before the references go in.
    fn put_palette_timed(&mut self, id: PaletteId, plan: PalettePlan, time: f32, overlap: f32) {
        let mut fades = Vec::new();
        if time > 0.0 {
            let step = time * (1.0 - overlap / 100.0);
            let mut distinct: Vec<Item> = Vec::new();
            for (item, _, _) in &plan {
                if distinct.last() != Some(item) {
                    distinct.push(*item);
                }
            }
            // PRG-78: a selection's positions order the fade; a quick palette keeps k = i.
            let ks = if self.programmer.items().is_empty() {
                (0..distinct.len() as u32).collect()
            } else {
                self.programmer.list_positions(distinct.len()).0
            };
            let mut index = 0;
            let mut previous = None;
            for (item, name, _) in &plan {
                if previous.is_some_and(|p| p != *item) {
                    index += 1;
                }
                previous = Some(*item);
                let k = ks.get(index).copied().unwrap_or(0) as f32;
                let mode = self.mode_of(item.fixture);
                let Some(l) = mode.and_then(|m| m.item_logical(item.cell, name)) else {
                    continue;
                };
                fades.push((
                    *item,
                    name.clone(),
                    Fade {
                        from: self.start_value(*item, &l),
                        delay: k * step,
                        duration: time,
                        start: None,
                    },
                ));
            }
        }
        self.put_palette(id, plan, true);
        for (item, name, fade) in fades {
            self.programmer.set_fade(item, &name, fade);
        }
    }

    /// PAL-15: set the master fade time (s) and/or overlap (%); `None` keeps the current value.
    /// Out of range refuses both.
    pub fn set_palette_master(
        &mut self,
        time: Option<f32>,
        overlap: Option<f32>,
    ) -> Result<(), CoreError> {
        let time = time.unwrap_or(self.settings.palette_time);
        let overlap = overlap.unwrap_or(self.settings.palette_overlap);
        check_palette_timing(time, overlap)?;
        self.settings.palette_time = time;
        self.settings.palette_overlap = overlap;
        Ok(())
    }

    /// PAL-12: like [`Engine::apply_palette`], but the programmer gets manual values.
    pub fn include_palette(&mut self, number: u32) -> Result<(), CoreError> {
        let (id, plan) = self.palette_plan(number, &self.programmer.target_items())?;
        self.put_palette(id, plan, false);
        Ok(())
    }

    /// PAL-36: the palette being edited.
    pub fn editing(&self) -> Option<PaletteId> {
        self.editing.as_ref().map(|e| e.palette)
    }

    /// PAL-36: "Editing palette 3 Rood" (no trailing space without a legend).
    fn edit_name(&self, id: PaletteId, number: Option<u32>) -> String {
        match self.palettes.get(&id) {
            Some(p) => format!("{} {}", p.number, p.legend.trim())
                .trim()
                .to_string(),
            None => number.map_or_else(|| id.to_string(), |n| n.to_string()),
        }
    }

    /// PAL-36: while a palette is edited, Undo, Redo, a second Edit and every record, update,
    /// copy, move and delete say so.
    pub fn edit_refusal(&self) -> Result<(), CoreError> {
        match &self.editing {
            None => Ok(()),
            Some(e) => Err(CoreError::EditRefused(format!(
                "Editing palette {}: Save or Cancel first",
                self.edit_name(e.palette, None)
            ))),
        }
    }

    /// PAL-36: set the programmer aside, select the palette's fixtures and include the palette.
    /// Not an undo step, and Blind stays as it is.
    pub fn edit_palette(&mut self, number: u32) -> Result<(), CoreError> {
        self.edit_refusal()?;
        let palette = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?;
        let id = palette.id;
        let usable = |i: &Item| self.fixtures.get(&i.fixture).is_some_and(|f| !f.parked);
        // The palette's level as PAL-07 reads it: a global value wins over a shared one.
        let items: Vec<Item> = if palette.kind() == crate::palette::PaletteKind::Normal {
            palette.fixtures.keys().copied().filter(usable).collect()
        } else if palette.kind() == crate::palette::PaletteKind::Shared {
            let mut first: BTreeMap<&str, (u32, FixtureId)> = BTreeMap::new();
            for f in self.fixtures.values().filter(|f| !f.parked) {
                let key = (f.number, f.id);
                let slot = first.entry(f.profile.as_str()).or_insert(key);
                *slot = (*slot).min(key);
            }
            let keys = palette.shared.keys().chain(palette.shared_cells.keys());
            let mut items: Vec<Item> = keys
                .filter_map(|k| first.get(k.as_str()))
                .map(|&(_, id)| Item::fixture(id))
                .collect();
            items.sort();
            items.dedup();
            items
        } else {
            let selected = self.programmer.target_items();
            if selected.is_empty() {
                let name = self.edit_name(id, Some(number));
                return Err(CoreError::EditRefused(format!(
                    "Select fixtures to edit Global palette {name}"
                )));
            }
            selected
        };
        let set_aside = self.programmer.edit_part();
        self.programmer.clear_values();
        self.programmer.effects.clear();
        self.programmer.current = None;
        self.fan = None; // PRG-56
        self.programmer.start_selection(items);
        self.follow_active_group();
        self.select_entry_of_selection();
        if let Err(e) = self.include_palette(number) {
            self.swap_programmer_part(set_aside);
            return Err(e);
        }
        self.editing = Some(Editing {
            palette: id,
            set_aside,
        });
        Ok(())
    }

    /// PAL-37: store the programmer into the edited palette as Merge with its window's mask;
    /// the edit goes on.
    pub fn store_palette_edit(&mut self) -> Result<(), CoreError> {
        let id = self
            .editing()
            .ok_or_else(|| CoreError::EditRefused("No palette is being edited".to_string()))?;
        let cell = (self.palettes.get(&id))
            .ok_or_else(|| CoreError::EditRefused("The palette is gone".to_string()))?
            .cell();
        let mut record = Record::at(cell);
        record.mode = Some(RecordMode::Merge);
        self.record_palette(&record).map(drop)
    }

    /// PAL-37: give the programmer set aside back (Cancel, and after a Save); what the edit
    /// held is let go of as an undone step lets go. Not an undo step. A no-op when not editing.
    pub fn end_palette_edit(&mut self) {
        if let Some(e) = self.editing.take() {
            self.swap_programmer_part(e.set_aside);
            self.follow_active_group();
        }
    }

    /// PBK-48: put a cue's own (hard) values and effect entries in the programmer, with their
    /// fixtures selected. Tracked and off (dormant) values stay out. Refused, changing nothing,
    /// when nothing is left in the mask.
    pub fn include_playback(
        &mut self,
        id: PlaybackId,
        cue: Option<CueNumber>,
        mask: Option<&[AttributeGroup]>,
    ) -> Result<(), CoreError> {
        let mask = mask.unwrap_or(&ALL_GROUPS);
        let playback = (self.playbacks.get(&id)).ok_or(CoreError::UnknownPlayback(id))?;
        let at = match cue {
            Some(n) => playback.cues.iter().position(|c| c.number == n),
            None if is_list(playback) => {
                let current = self.states.get(&id).and_then(|s| s.run.current);
                let Some(n) = current else {
                    let name = if playback.legend.is_empty() {
                        let (page, slot) = (playback.page, playback.slot);
                        format!("{page}.{slot}")
                    } else {
                        playback.legend.clone()
                    };
                    return Err(CoreError::NameACue(name));
                };
                playback.cues.iter().position(|c| c.number == n)
            }
            None => (!playback.cues.is_empty()).then_some(0),
        };
        let held = at.and_then(|i| playback.cues.get(i));
        let Some(held) = held else {
            return Err(match cue {
                Some(n) => CoreError::UnknownCue(n),
                None => CoreError::ListRefused("The playback holds no cue to include".into()),
            });
        };
        let mut values = Values::new();
        for (item, attrs) in &held.values {
            let Some(mode) = self.mode_of(item.fixture) else {
                continue;
            };
            for (name, stored) in attrs {
                let in_mask = mode.item_logical(item.cell, name);
                if in_mask.is_some_and(|l| mask.contains(&l.group)) {
                    values
                        .entry(*item)
                        .or_default()
                        .insert(name.clone(), *stored);
                }
            }
        }
        let mut effects: Vec<effect::Entry> = Vec::new();
        if mask.contains(&AttributeGroup::Fx) {
            for entry in &held.effects {
                let mut e = entry.clone();
                e.drop_members(|m| self.mode_of(m.fixture).is_none());
                e.refresh();
                if !e.members.is_empty() {
                    effects.push(e);
                }
            }
        }
        if values.is_empty() && effects.is_empty() {
            return Err(CoreError::ListRefused(format!(
                "Q{} holds nothing to include",
                held.number
            )));
        }
        let mut items: Vec<Item> = values.keys().copied().collect();
        items.extend(effects.iter().flat_map(|e| e.members.iter().copied()));
        // The cue's order; what it does not rank goes after, by fixture number.
        items.sort_by_key(|i| {
            let rank = held.order.get(i).copied().unwrap_or(u32::MAX);
            let number = self.fixtures.get(&i.fixture).map(|f| f.number);
            (rank, number, *i)
        });
        items.dedup();
        self.programmer.replace_selection(items);
        self.activation_seq = self.activation_seq.saturating_add(1);
        for (item, attrs) in values {
            for (name, stored) in attrs {
                self.programmer
                    .set_value(item, &name, stored, self.activation_seq);
            }
        }
        for mut e in effects {
            let id = self.effect_next_id;
            self.effect_next_id = id.saturating_add(1);
            e.id = id;
            let (members, names) = (e.members.clone(), e.attributes.clone());
            if e.stack == effect::Stack::Replace {
                self.effects_leave(|o, m| {
                    o.attributes.iter().any(|a| names.contains(a)) && members.contains(m)
                });
            }
            self.programmer.effects.push(e);
            self.programmer.current = Some(id);
            self.programmer.mark_changed(); // PRG-03
        }
        Ok(())
    }

    /// PAL-17: a new palette (new id, next free number) on an empty cell with the same values,
    /// legend and icon.
    pub fn copy_palette(&mut self, number: u32, to: Cell) -> Result<PaletteId, CoreError> {
        let source = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .clone();
        self.check_free_cell(to)?;
        let new_number = self.next_free_palette_number()?;
        let id = self.palette_next_id;
        self.palette_next_id = id.saturating_add(1);
        self.palettes.insert(
            id,
            Palette {
                id,
                number: new_number,
                window: to.window,
                handle: to.handle,
                ..source
            },
        );
        Ok(id)
    }

    /// PAL-34: the sources in cell order with the cell each lands on. Refuses an empty or
    /// unknown list, `Retain` over several windows and handle 0.
    fn palette_block(
        &self,
        numbers: &[u32],
        to: Cell,
        layout: Layout,
    ) -> Result<Vec<(PaletteId, Cell)>, CoreError> {
        let mut src = Vec::new();
        for &n in numbers {
            let p = self.palette(n).ok_or(CoreError::UnknownPalette(n))?;
            src.push((p.cell(), p.id));
        }
        src.sort_unstable();
        src.dedup_by_key(|s| s.1);
        let first = src.first().ok_or_else(|| {
            CoreError::InvalidCommand("expected at least one palette".to_string())
        })?;
        let windows = src
            .iter()
            .map(|s| s.0.window)
            .collect::<BTreeSet<_>>()
            .len();
        if layout == Layout::Retain && windows > 1 {
            return Err(CoreError::SourcesInWindows(windows));
        }
        let mut block = Vec::new();
        for (i, &(cell, id)) in src.iter().enumerate() {
            let offset = match layout {
                Layout::Retain => cell.handle.saturating_sub(first.0.handle),
                Layout::Bunch => u16::try_from(i).unwrap_or(u16::MAX),
            };
            let target = Cell::new(to.window, to.handle.saturating_add(offset));
            if target.handle == 0 || target.handle == u16::MAX {
                self.check_free_cell(Cell::new(target.window, 0))?; // InvalidPaletteCell
            }
            block.push((id, target));
        }
        Ok(block)
    }

    /// PAL-34: copy several palettes onto empty cells (new ids and numbers, in cell order).
    /// All or nothing.
    pub fn copy_palettes(
        &mut self,
        numbers: &[u32],
        to: Cell,
        layout: Layout,
    ) -> Result<Vec<PaletteId>, CoreError> {
        let block = self.palette_block(numbers, to, layout)?;
        for &(_, cell) in &block {
            self.check_free_cell(cell)?;
        }
        let next = self.palette_next_id;
        let mut new = Vec::new();
        for (id, cell) in block {
            let number = self.palettes.get(&id).map(|p| p.number);
            match number.map_or(Err(CoreError::UnknownPalette(0)), |n| {
                self.copy_palette(n, cell)
            }) {
                Ok(n) => new.push(n),
                Err(e) => {
                    for n in new {
                        self.palettes.remove(&n);
                    }
                    self.palette_next_id = next;
                    return Err(e);
                }
            }
        }
        Ok(new)
    }

    /// PAL-34: move several palettes (numbers and references kept). With `swap` a palette in
    /// the way takes a cell the block leaves free. All or nothing.
    pub fn move_palettes(
        &mut self,
        numbers: &[u32],
        to: Cell,
        layout: Layout,
        swap: bool,
    ) -> Result<(), CoreError> {
        let block = self.palette_block(numbers, to, layout)?;
        let moving: BTreeSet<_> = block.iter().map(|b| b.0).collect();
        let mut in_way = Vec::new();
        for &(_, cell) in &block {
            let Some(o) = self
                .palettes
                .values()
                .find(|p| p.cell() == cell && !moving.contains(&p.id))
            else {
                continue;
            };
            if !swap {
                return Err(CoreError::PaletteCellInUse {
                    window: format!("{:?}", cell.window),
                    handle: cell.handle,
                });
            }
            in_way.push((cell, o.id));
        }
        in_way.sort_unstable();
        let mut freed: Vec<Cell> = (self.palettes.values())
            .filter(|p| moving.contains(&p.id) && !block.iter().any(|b| b.1 == p.cell()))
            .map(Palette::cell)
            .collect();
        freed.sort_unstable();
        let swaps = in_way.into_iter().map(|(_, o)| o).zip(freed);
        for (id, cell) in block.into_iter().chain(swaps) {
            if let Some(p) = self.palettes.get_mut(&id) {
                p.window = cell.window;
                p.handle = cell.handle;
            }
        }
        Ok(())
    }

    /// PAL-34: delete several palettes; refused as a whole when one is unknown.
    pub fn delete_palettes(&mut self, numbers: &[u32]) -> Result<(), CoreError> {
        let numbers: BTreeSet<_> = numbers.iter().copied().collect();
        if numbers.is_empty() {
            return Err(CoreError::InvalidCommand(
                "expected at least one palette".to_string(),
            ));
        }
        if let Some(&n) = numbers.iter().find(|&&n| self.palette(n).is_none()) {
            return Err(CoreError::UnknownPalette(n));
        }
        for n in numbers {
            self.delete_palette(n)?;
        }
        Ok(())
    }

    /// FX-86, MED-02: the 256 copies of the stills that are not missing, in id order.
    pub fn images(&self) -> &[Image] {
        &self.images
    }

    /// FX-86: add an image as a still with no file yet (`media_still_written`), its copies made
    /// from the pixels; refused when the pixels do not fit the size.
    pub fn image_import(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        rgb: &[u8],
    ) -> Result<ImageId, CoreError> {
        let (fw, fh, px) =
            image::fit(width, height, rgb, u32::from(image::MAX_SIDE)).ok_or_else(|| {
                CoreError::InvalidOption("image (a side of 0, or pixels that do not fit)".into())
            })?;
        let id = self.media_next();
        let media = Media {
            id,
            kind: MediaKind::Still,
            name: name.to_string(),
            width: u32::from(fw),
            height: u32::from(fh),
            ..Media::default()
        };
        let pixels: std::sync::Arc<[u8]> = px.into();
        let copy = |name: &str| Image {
            id,
            name: name.to_string(),
            width: fw,
            height: fh,
            pixels: pixels.clone(),
        };
        let copies = StillCopies {
            sha256: String::new(),
            zone: copy(&media.name),
            fx: copy(&media.name),
        };
        self.still_copies.insert(id, copies);
        self.still_epoch += 1;
        self.media.push(media);
        self.media_changed();
        Ok(id)
    }

    /// FX-86: give an image another name; an empty one is refused.
    pub fn image_rename(&mut self, id: ImageId, name: &str) -> Result<(), CoreError> {
        self.media_rename(id, name)
    }

    /// FX-86: take an image out of the show; refused while an entry, cue, palette or zone uses
    /// it, the message naming the first.
    pub fn image_remove(&mut self, id: ImageId) -> Result<(), CoreError> {
        self.media_remove(id)
    }

    /// PAL-17: change only the cell, so every reference follows.
    pub fn move_palette(&mut self, number: u32, to: Cell) -> Result<(), CoreError> {
        let id = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .id;
        self.check_free_cell(to)?;
        if let Some(p) = self.palettes.get_mut(&id) {
            p.window = to.window;
            p.handle = to.handle;
        }
        Ok(())
    }

    /// PAL-17: give a palette a free number; references use the id.
    pub fn renumber_palette(&mut self, number: u32, to: u32) -> Result<(), CoreError> {
        let id = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .id;
        check_palette_number(to)?;
        if self.palette(to).is_some() {
            return Err(CoreError::PaletteNumberInUse(to));
        }
        if let Some(p) = self.palettes.get_mut(&id) {
            p.number = to;
        }
        Ok(())
    }

    /// PAL-18: delete; references in the programmer and in every playback become their
    /// fallback values. Number and cell are free again, the id is never reused.
    pub fn delete_palette(&mut self, number: u32) -> Result<(), CoreError> {
        let id = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .id;
        let gone = self.palettes.remove(&id);
        self.programmer.dereference(id);
        if let Some(b) = &mut self.blind {
            b.dereference(id); // PRG-105: the stage never references a missing palette
        }
        // FX-23: an entry that pointed at it keeps the parameters it had.
        let release = |e: &mut effect::Entry| {
            if e.palette != Some(id) {
                return false;
            }
            let same = |x: &&effect::Entry| x.shape == e.shape && x.attributes == e.attributes;
            if let Some(x) = gone.iter().flat_map(|p| &p.effects).find(same) {
                e.params = x.params;
            }
            e.palette = None;
            true
        };
        for e in &mut self.programmer.effects {
            if release(e) {
                e.refresh();
            }
        }
        for e in (self.playbacks.values_mut())
            .flat_map(|pb| pb.cues.iter_mut())
            .flat_map(|cue| cue.effects.iter_mut())
        {
            if release(e) {
                e.refresh();
            }
        }
        for r in self.cue_fx.values_mut().flat_map(CueFx::all_mut) {
            release(&mut r.entry);
        }
        for stored in self
            .playbacks
            .values_mut()
            .flat_map(|pb| pb.cues.iter_mut())
            .flat_map(|cue| cue.values.values_mut().chain(cue.dormant.values_mut()))
            .flat_map(|attrs| attrs.values_mut())
        {
            *stored = stored.without_palette(id);
        }
        Ok(())
    }

    /// IPC-54: the cues (and their playbacks) that `delete_palette` would change.
    pub fn palette_usage(&self, number: u32) -> Result<PaletteUsage, CoreError> {
        let id = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .id;
        let mut usage = PaletteUsage::default();
        for pb in self.playbacks() {
            let hits = pb
                .cues
                .iter()
                .filter(|cue| {
                    let value = (cue.stored_items().flat_map(|(_, a)| a.values()))
                        .any(|s| matches!(s, Stored::Reference(r) if r.palette == id));
                    value || cue.effects.iter().any(|e| e.palette == Some(id))
                })
                .count();
            usage.cues = usage.cues.saturating_add(hits as u32);
            usage.playbacks = usage.playbacks.saturating_add(u32::from(hits > 0));
        }
        Ok(usage)
    }

    /// IPC-54: what `patch_remove` of `ids` would touch, counted without changing anything.
    pub fn fixture_usage(&self, ids: &[FixtureId]) -> FixtureUsage {
        let gone = |i: &Item| ids.contains(&i.fixture);
        let mut u = FixtureUsage::default();
        for members in self.groups.values() {
            let hit = members.iter().any(gone);
            u.groups += u32::from(hit);
            u.empty_groups += u32::from(hit && members.iter().all(gone));
        }
        for p in self.palettes.values() {
            let hit =
                p.fixtures.keys().any(gone) || p.effects.iter().any(|e| e.members.iter().any(gone));
            u.palettes += u32::from(hit);
        }
        for pb in self.playbacks() {
            let mut cues = 0;
            for cue in &pb.cues {
                // `Entry::retire` keeps an entry that never had members.
                let kept = |e: &effect::Entry| e.members.is_empty() || !e.members.iter().all(gone);
                let hit = cue.stored_items().any(|(i, _)| gone(i))
                    || cue.effects.iter().any(|e| e.members.iter().any(gone));
                let after =
                    !cue.stored_items().all(|(i, _)| gone(i)) || cue.effects.iter().any(kept);
                cues += u32::from(hit);
                u.empty_cues += u32::from(hit && !after);
            }
            u.cues += cues;
            u.playbacks += u32::from(cues > 0);
        }
        u
    }

    /// PAL-20, 22: the legend (at most 32 characters) and the icon id (`None` = automatic).
    pub fn set_palette_legend(
        &mut self,
        number: u32,
        legend: &str,
        icon: Option<&str>,
    ) -> Result<(), CoreError> {
        let id = self
            .palette(number)
            .ok_or(CoreError::UnknownPalette(number))?
            .id;
        check_legend(legend)?;
        if let Some(icon) = icon.filter(|i| !palette::valid_icon(i)) {
            return Err(CoreError::InvalidIcon(icon.to_string()));
        }
        if let Some(p) = self.palettes.get_mut(&id) {
            p.legend = legend.to_string();
            p.icon = icon.map(str::to_string);
        }
        Ok(())
    }

    /// A stored value, or what its palette resolves for this fixture now (PAL-11).
    pub fn resolve_stored(&self, item: impl Into<Item>, attribute: &str, stored: Stored) -> Value {
        let item = item.into();
        match (self.fixtures.get(&item.fixture), self.mode_of(item.fixture)) {
            (Some(f), Some(mode)) => {
                resolve_stored(&self.palettes, item, f, mode, attribute, stored)
            }
            _ => stored.value(),
        }
    }

    /// The palette with this user number.
    pub fn palette(&self, number: u32) -> Option<&Palette> {
        self.palettes.values().find(|p| p.number == number)
    }

    /// Palettes, sorted by id.
    pub fn palettes(&self) -> impl Iterator<Item = &Palette> {
        self.palettes.values()
    }

    /// PAL-07: what palette `number` resolves for a fixture and attribute.
    pub fn palette_value(&self, number: u32, fixture: FixtureId, attribute: &str) -> Option<Value> {
        self.palette(number)?.resolve(
            Item::fixture(fixture),
            self.fixtures.get(&fixture)?,
            self.mode_of(fixture)?,
            attribute,
        )
    }

    /// PAL-21: the icon drawn when no icon was picked.
    pub fn palette_auto_icon(&self, number: u32) -> Option<palette::AutoIcon> {
        self.palette(number)?
            .auto_icon(|name| self.attribute_group(name))
    }

    /// PAL-25: the attribute groups palette `number` holds values in, in I P C G B E S FX order.
    pub fn palette_groups(&self, number: u32) -> Vec<AttributeGroup> {
        let groups: BTreeSet<AttributeGroup> = (self.palette(number).into_iter())
            .flat_map(|p| p.attribute_names())
            .map(|name| self.attribute_group(name))
            .collect();
        groups.into_iter().collect()
    }

    /// PBK-35, CUE-40: the attribute groups all the playback's cues hold values or effects in,
    /// in I P C G B E S FX order.
    pub fn playback_groups(&self, id: PlaybackId) -> Vec<AttributeGroup> {
        let cues = self.playback(id).map(|p| p.cues.as_slice()).unwrap_or(&[]);
        self.groups_of(cues.iter())
    }

    /// CUE-40: the attribute groups one cue holds values or effects in (empty for an unknown cue).
    pub fn cue_groups(&self, id: PlaybackId, cue: CueNumber) -> Vec<AttributeGroup> {
        let cues = self.playback(id).map(|p| p.cues.as_slice()).unwrap_or(&[]);
        self.groups_of(cues.iter().filter(|c| c.number == cue))
    }

    fn groups_of<'a>(&self, cues: impl Iterator<Item = &'a Cue>) -> Vec<AttributeGroup> {
        // FXB-09: the attributes of a cue's effects count as its values do.
        let groups: BTreeSet<AttributeGroup> = cues
            .flat_map(|c| {
                let values = c.values.values().flat_map(|attrs| attrs.keys());
                let effects = c.effects.iter().flat_map(|e| e.attributes.iter());
                values.chain(effects)
            })
            .map(|name| self.attribute_group(name))
            .collect();
        groups.into_iter().collect()
    }

    /// The group of an attribute name, from the profiles (FX when no profile has it). `Colour`
    /// is the built-in target colour (group C) whether or not a patched mode mixes it.
    fn attribute_group(&self, name: &str) -> AttributeGroup {
        if name == COLOUR {
            return AttributeGroup::C;
        }
        (self.profiles.values())
            .flat_map(|p| &p.modes)
            .find_map(|m| m.logical(name).map(|l| l.group))
            .unwrap_or(AttributeGroup::Fx)
    }

    /// PAL-27: the default Record By of palettes.
    pub fn set_record_by(&mut self, record_by: RecordBy) {
        self.settings.record_by = record_by;
    }

    // ---- tick ------------------------------------------------------------

    /// FX-108: the light the falls of a master may still give a cell goes down with the light they give it, together, and
    /// never up; a fall counts with those of its own priority and above, for a look in between hides the ones below.
    /// Worked out from the falls alone, so a Swop, a look on top or a master in between does not wear it down.
    fn limit_cells(&mut self, now: Timestamp) {
        let mut lights = std::mem::take(&mut self.cell_lights);
        lights.clear();
        for (&id, state) in &self.states {
            let priority = (self.playbacks.get(&id)).map_or(Priority::Normal, |p| p.priority);
            for (n, fall) in state.falls.iter().enumerate() {
                for (&cell, limit) in &fall.cells {
                    let master = fall.entries.get(&Item::fixture(cell.fixture));
                    let Some((from, _)) = master.and_then(|a| a.get(DIMMER)) else {
                        continue;
                    };
                    let level = from.level() * (1.0 - fall.progress(now));
                    let steady = limit.steady.then_some(limit.from);
                    lights.push((
                        (cell, Reverse(priority)),
                        (id, n),
                        (level, steady),
                        limit.most,
                    ));
                }
            }
        }
        lights.sort_unstable_by_key(|l| l.0);
        let mut above = None;
        let (mut risen, mut most, mut together) = (1.0_f32, 0.0_f32, 0.0_f32);
        for same in lights.chunk_by(|a, b| a.0 == b.0) {
            let Some(&((cell, _), ..)) = same.first() else {
                continue;
            };
            if above.replace(cell) != Some(cell) {
                (most, together) = (0.0, 0.0);
                // Once per cell, not per fall.
                risen = released_cell(&self.playbacks, &self.states, cell, (now, true))
                    .map_or(1.0, |r| r.1);
            }
            most = same.iter().fold(most, |m, l| m.max(l.3));
            for &(_, (id, n), (level, steady), _) in same {
                let factor = steady.unwrap_or(risen);
                let light = (level * factor).min(most);
                together = together.max(light);
                let fall = self.states.get_mut(&id).and_then(|s| s.falls.get_mut(n));
                if let Some(limit) = fall.and_then(|f| f.cells.get_mut(&cell)) {
                    limit.light = light;
                    limit.from = limit.from.min(factor);
                }
            }
            for &(_, (id, n), ..) in same {
                let fall = self.states.get_mut(&id).and_then(|s| s.falls.get_mut(n));
                if let Some(limit) = fall.and_then(|f| f.cells.get_mut(&cell)) {
                    limit.most = together;
                }
            }
        }
        self.cell_lights = lights;
    }

    /// Recompute every universe frame for the current state at `now`.
    ///
    /// Never fails: anything that cannot be resolved is skipped and reported
    /// through [`Engine::drain_warnings`], and the previous value of that
    /// slot survives (ENG-12).
    pub fn tick(&mut self, now: Timestamp) {
        self.gone = None; // FX-108: until the end of this tick
        self.last_tick = Some(now);
        // PAT-50: a macro ends on the tick its hold runs out, or with its fixture.
        let fixtures = &self.fixtures;
        self.macros
            .retain(|id, m| now < m.until && fixtures.contains_key(id));
        self.programmer.start_fades(now);
        if let Some(b) = &mut self.blind {
            b.start_fades(now);
        }
        // ENG-30: the hand was let go since the last tick. Before the faders move on, as a Release does it.
        if std::mem::take(&mut self.let_go_pending) {
            let looks: Vec<PlaybackId> = (self.states.iter())
                .filter(|(id, s)| s.is_active() && !self.playbacks.get(id).is_some_and(is_list))
                .map(|(id, _)| *id)
                .collect();
            self.looks_to(&looks, now);
            self.judge_falls(now);
        }
        self.sync_unfold();
        self.timeline_tick(now); // TML-05
        self.update_playbacks(now);
        self.limit_cells(now);
        self.tick_effects(now);
        self.tick_cue_effects(now);
        self.refresh_maps();
        // ENG-29: what fired or came in has read the last tick's covers; this tick writes its own.
        for covers in self.covers.values_mut().flat_map(|a| a.values_mut()) {
            *covers = [0.0; 5];
        }
        // ZON-08: the zones' fixtures merge like any (with no zone acting on them), then ZON-02,
        // 07: the zones' members when the places moved, their clocks and composites.
        self.mid_lit.clear();
        let mut zone_vals = std::mem::take(&mut self.zone_vals);
        zone_vals.clear();
        self.zone_values(now, &mut zone_vals);
        self.tick_zones(now, &zone_vals);
        self.zone_vals = zone_vals;
        merge_parts!(self, stage, sources, masters, highlight, effects);
        let cells = self.cells_in_play(&highlight);
        let pass = Pass {
            sources: &sources,
            masters: &masters,
            highlight: &highlight,
            effects: &effects,
            zones: &self.zone_live,
            grand_master: self.grand_master,
            dbo: self.dbo,
            now,
        };
        // GRM-10: (Take Over master, fixture, level) of the passes this tick.
        let mut pickups: Vec<(PlaybackId, FixtureId, f32)> = Vec::new();
        for (fixture_id, fixture) in &self.fixtures {
            if fixture.parked || fixture.is_zone() {
                continue; // PAT-29: off the output map; ZON-08: a zone's fixture has no output
            }
            let Some(mode) = resolve_mode(&self.profiles, fixture) else {
                self.warnings.push(Warning {
                    at: now,
                    message: format!(
                        "fixture {fixture_id}: profile '{}' or its mode missing, holding last values",
                        fixture.profile
                    ),
                });
                continue;
            };
            let Some(frame) = self.frames.get_mut(&fixture.universe) else {
                continue;
            };
            let held = self.held.entry(Item::fixture(*fixture_id)).or_default();
            let round = effect::round_factor(mode.pan_degrees, mode.tilt_degrees);
            // The virtual Dimmer comes first, so `scale` is known for what follows.
            let virtual_dimmer = mode.has_virtual_dimmer();
            let mut scale = 1.0;
            let mut dim_level = 0.0;
            let mut mix = Mix::default();
            let mut master = 0.0;
            for l in mode.logical_attributes() {
                let out = pass.fixture_value(fixture, mode, &l, round, held, None);
                if let Some(covers) = out.covers {
                    let item = Item::fixture(*fixture_id);
                    keep_covers(&mut self.covers, item, l.name, covers);
                }
                if l.name == DIMMER {
                    master = out.after_masters.unwrap_or(0.0);
                }
                if let Some(v) = out.held {
                    // ENG-18: `held` keeps the base, not base + offset.
                    match held.get_mut(l.name) {
                        Some(slot) => *slot = v,
                        None => {
                            held.insert(l.name.to_string(), v);
                        }
                    }
                }
                if l.group == AttributeGroup::I
                    && (out.after_masters.is_some_and(|v| v > 0.0) || out.dipped_lit)
                    && self.mid_lit.last() != Some(fixture_id)
                {
                    self.mid_lit.push(*fixture_id);
                }
                if let Some(level) = out.after_masters.filter(|_| l.name == DIMMER) {
                    masters.pickups(*fixture_id, level, &mut pickups);
                }
                // PAT-45: behaviour acts on the merged value; the mix gets it unshaped.
                // PAT-48: a frozen value stands in for the merge's from here on.
                let merged = fixture.frozen_value(l.name, None).unwrap_or(out.value);
                let value = shaped(&fixture.behaviour, l.name, merged);
                if virtual_dimmer && l.name == DIMMER {
                    scale = value.level();
                }
                if l.name == DIMMER {
                    dim_level = value.level();
                }
                if mode.automix {
                    mix.record(&l, merged);
                }
                let target = LogicalAttribute {
                    name: outlet(fixture, l.name),
                    ..l
                };
                write_value(frame, fixture.address, mode, &target, value, scale);
            }
            // ENG-21: the mix overwrites RGB and the mixable emitters, whatever the write order.
            if mode.automix {
                write_mixed(
                    frame,
                    fixture.address,
                    mode.colour.as_ref(),
                    &mode.attributes,
                    &mix,
                    &fixture.behaviour,
                    scale,
                );
                for cell in &mode.cells {
                    write_mixed(
                        frame,
                        fixture.address,
                        cell.colour.as_ref(),
                        &cell.attributes,
                        &mix,
                        &fixture.behaviour,
                        scale,
                    );
                }
            }
            // ENG-27: the byte of a split channel, made of its Dimmer as it leaves and its partner's
            // byte; a cell that is not in play follows the fixture's Dimmer.
            settle_split(frame, fixture.address, &mode.attributes, dim_level);
            for cell in &mode.cells {
                settle_split(frame, fixture.address, &cell.attributes, dim_level);
            }
            // FX-82: an effect on a cell item acts in `cell_value` while the cell is in play; the
            // cells of a map are always in play (`cells_in_play`).
            // PRG-51: a cell with a value, a located value or a clear fade of its own, or that
            // Highlight or an active playback speaks for, merges on its own and overwrites its
            // slots; the other cells keep the fixture's output. PRG-53: a cell the mode lacks
            // outputs nothing. ponytail: a merge per attribute of each such cell and tick;
            // fine for tens of cells, batch per fixture if a 1000-cell wall ever shows it.
            let own_cells =
                cells.range(Item::cell(*fixture_id, 0)..=Item::cell(*fixture_id, u16::MAX));
            let virtual_cells =
                (own_cells.clone()).any(|i| i.cell.is_some_and(|c| mode.virtual_cell_dimmer(c)));
            let hold = virtual_cells
                .then(|| pass.hold(fixture, mode, round, master))
                .flatten();
            for &item in own_cells {
                let Some((c, cell)) = item.cell.and_then(|c| Some((c, mode.cell(c)?))) else {
                    continue;
                };
                let mut cell_scale = 1.0;
                let mut cell_level = 0.0;
                let mut cell_mix = Mix::default();
                for l in mode.cell_attributes(c) {
                    let virtual_dimmer = l.name == DIMMER && mode.virtual_cell_dimmer(c);
                    let out =
                        pass.cell_value(fixture, mode, &l, c, &self.held, hold.as_ref(), None);
                    if let Some(covers) = out.covers {
                        keep_covers(&mut self.covers, item, l.name, covers);
                    }
                    if let Some(v) = out.held {
                        (self.held.entry(item).or_default()).insert(l.name.to_string(), v);
                    }
                    let merged = fixture.frozen_value(l.name, Some(c)).unwrap_or(out.value);
                    let value = shaped(&fixture.behaviour, l.name, merged);
                    if virtual_dimmer {
                        cell_scale = value.level();
                    }
                    if l.name == DIMMER {
                        cell_level = value.level();
                    }
                    if mode.automix {
                        cell_mix.record(&l, merged);
                    }
                    let target = LogicalAttribute {
                        name: outlet(fixture, l.name),
                        ..l
                    };
                    write_cell(
                        frame,
                        fixture.address,
                        cell,
                        &target,
                        value,
                        scale * cell_scale,
                    );
                }
                if mode.automix {
                    let scale = scale * cell_scale;
                    write_mixed(
                        frame,
                        fixture.address,
                        cell.colour.as_ref(),
                        &cell.attributes,
                        &cell_mix,
                        &fixture.behaviour,
                        scale,
                    );
                }
                settle_split(frame, fixture.address, &cell.attributes, cell_level);
            }
            // PAT-50: a running lamp macro writes its raw slot value last, past behaviour,
            // freeze and the masters; an attribute the mode no longer has is skipped.
            if let Some((m, attr)) =
                (self.macros.get(fixture_id)).and_then(|m| Some((m, mode.attribute(&m.attribute)?)))
            {
                let fine = attr.fine_channel.map(|_| 0);
                frame.set_bytes(
                    fixture.address,
                    attr.channel,
                    attr.fine_channel,
                    m.dmx,
                    fine,
                );
            }
        }
        self.follow_take_over(&pickups);
        self.move_in_dark(now);
        self.programmer.drop_finished_fades(now);
        if let Some(b) = &mut self.blind {
            b.drop_finished_fades(now);
        }
        for state in self.states.values_mut() {
            if state.release.as_ref().is_some_and(|r| r.finished(now)) {
                state.release = None; // PBK-20: this tick was its last
            }
            state.falls.retain(|f| !f.finished(now)); // PBK-47
        }
        for f in self.cue_fx.values_mut() {
            f.falling.retain(|f| !f.finished(now)); // FX-108
        }
        self.drop_idle_sources();
        self.gone = Some(BTreeMap::new());
        self.tick_seq = self.activation_seq;
    }

    /// ENG-30: [`Self::judge_falls`] for a letting go between ticks: what stays is read at its moment too.
    fn judge_at(&mut self, now: Timestamp) {
        let falls = |s: &PlaybackState| s.falls.iter().any(|f| !f.entries.is_empty());
        if !self.states.values().any(falls) && self.stage().clearings().next().is_none() {
            return;
        }
        self.judge_falls(now);
    }

    /// PBK-27: a Swop whose playback has just been let go silences nothing from that moment, not only from
    /// the next tick: what is judged now must not count it.
    fn drop_gone_swop(&mut self) {
        let held = |id: &PlaybackId| (self.states.get(id)).is_some_and(PlaybackState::is_active);
        if self.swop_owner.is_none_or(|owner| held(&owner)) {
            return;
        }
        self.swop_owner = (self.states.iter())
            .filter(|(_, s)| s.swop && s.is_active())
            .max_by_key(|(_, s)| s.swop_seq)
            .map(|(id, _)| *id);
        self.settle_swop();
    }

    /// ENG-30: at a letting go every falling level, new or running, notes how far the higher priorities cover it
    /// at that moment: a playback's as if no Swop were held, the hand's with it. A fade of a timed Clear also
    /// takes the dips that reach the hand with it (FX-108).
    fn judge_falls(&mut self, now: Timestamp) {
        // For the judging only: a fall worked out again this moment still starts from what the Swop showed.
        let held = self.swop_owner;
        self.drop_gone_swop();
        // What was found per item and attribute: covers without and with the Swop, and the dips of a new fade.
        let mut found: Vec<Judged> = Vec::new();
        {
            merge_parts!(self, stage, sources, masters, highlight, effects);
            let cells = self.cells_in_play(&highlight);
            let pass = Pass {
                sources: &sources,
                masters: &masters,
                highlight: &highlight,
                effects: &effects,
                zones: &self.zone_live,
                grand_master: self.grand_master,
                dbo: self.dbo,
                now,
            };
            let mut falling: BTreeSet<(Item, &str)> = (self.states.values())
                .flat_map(|s| s.falls.iter())
                .flat_map(|f| f.entries.iter())
                .flat_map(|(item, a)| a.keys().map(move |n| (*item, n.as_str())))
                .chain(stage.clearings())
                .collect();
            // A cell without an entry of its own falls with its fixture's, under its own covers.
            let follow: Vec<(Item, &str)> = (falling.iter())
                .filter(|(item, _)| item.cell.is_none())
                .flat_map(|&(item, name)| {
                    let of = cells
                        .range(Item::cell(item.fixture, 0)..=Item::cell(item.fixture, u16::MAX));
                    of.map(move |&cell| (cell, name))
                })
                .collect();
            falling.extend(follow);
            for (item, name) in falling {
                let Some(fixture) = self.fixtures.get(&item.fixture) else {
                    continue;
                };
                let Some(mode) = resolve_mode(&self.profiles, fixture) else {
                    continue;
                };
                let Some(l) =
                    (mode.item_logical(item.cell, name)).filter(|l| l.kind == AttributeKind::Htp)
                else {
                    continue;
                };
                let round = effect::round_factor(mode.pan_degrees, mode.tilt_degrees);
                let out = match item.cell {
                    None => {
                        let held = &BTreeMap::new();
                        pass.fixture_value(fixture, mode, &l, round, held, None)
                    }
                    Some(c) => pass.cell_value(fixture, mode, &l, c, &self.held, None, None),
                };
                if out.covers.is_none() {
                    continue;
                }
                let new = (stage.clearing(item, name)).is_some_and(|f| f.start == Some(now));
                let dip = new.then(|| {
                    let at = (round, now, Some(Priority::Programmer));
                    let also = also_dipped(mode, item, name);
                    dip_factor(&effects, (item, also), (name, l.group), at, &|s| {
                        resolve_stored(&self.palettes, item, fixture, mode, name, s)
                    })
                });
                let dip = dip.flatten().map_or(1.0, |d| d.1);
                let name = name.to_string();
                found.push(Judged {
                    item,
                    name,
                    open: out.fell,
                    lit: out.fell_lit,
                    dip,
                });
            }
        }
        for Judged {
            item,
            name,
            open,
            lit,
            dip,
        } in found
        {
            for (id, state) in &mut self.states {
                let priority = (self.playbacks.get(id)).map_or(Priority::Normal, |p| p.priority);
                let whole = Item::fixture(item.fixture);
                for fall in &mut state.falls {
                    let has = |i: &Item| fall.entries.get(i).is_some_and(|a| a.contains_key(&name));
                    if has(&item) || has(&whole) {
                        let under = (fall.under.entry(item).or_default())
                            .entry(name.clone())
                            .or_insert(0.0);
                        *under = under.max(over(open, priority));
                    }
                }
            }
            let stage = self.blind.as_mut().unwrap_or(&mut self.programmer);
            if dip < 1.0 {
                stage.dip_clearing(item, &name, dip);
            }
            let whole = Item::fixture(item.fixture);
            if stage.clearing(item, &name).is_some() || stage.clearing(whole, &name).is_some() {
                stage.cover_clearing(item, &name, over(lit, Priority::Programmer));
            }
        }
        self.swop_owner = held;
    }

    /// CUE-75..77: after the merge, the active cue lists move their dark fixtures.
    fn move_in_dark(&mut self, now: Timestamp) {
        for (id, state) in &mut self.states {
            let (true, Some(playback)) = (state.is_active(), self.playbacks.get(id)) else {
                continue;
            };
            if playback.kind != PlaybackKind::Cues {
                continue;
            }
            let shapes = own_shapes(self.cue_fx.get(id), state.activated, now);
            let mut cx = Ctx {
                playback,
                from: &mut state.from,
                env: Env {
                    fixtures: &self.fixtures,
                    profiles: &self.profiles,
                    palettes: &self.palettes,
                    held: &self.held,
                    covers: &self.covers,
                    shapes: &shapes,
                },
                seq: &mut self.activation_seq,
                now,
                bpm: 0.0,
            };
            state.run.move_in_dark(&mut cx, &self.mid_lit);
        }
    }

    /// PRG-51, 52: the cell items some source speaks for: the programmer (a value, a located
    /// value or a clear fade), Highlight, an active playback's cue or list fades, a release in
    /// progress. The tick merges those cells on their own.
    fn cells_in_play(&self, highlight: &Highlight) -> BTreeSet<Item> {
        let mut items = self.cells_without_playbacks(highlight);
        items.extend(self.map_cells());
        for (id, playback) in &self.playbacks {
            if let Some(state) = self.states.get(id) {
                items.extend(spoken_for(playback, state).filter(|i| i.cell.is_some()));
            }
        }
        items
    }

    /// FX-82: the cells the maps of the running cue effects drive; FX-106: and the dips.
    fn map_cells(&self) -> impl Iterator<Item = Item> + '_ {
        let runs = self.cue_fx.values().flat_map(CueFx::all);
        runs.filter(|r| r.entry.map.is_some() || is_dip(&self.palettes, &r.entry, r.htp_only))
            .flat_map(|r| r.entry.members.iter().copied())
            .filter(|i| i.cell.is_some())
    }

    /// The part of `cells_in_play` that neither the playbacks' values nor their cue effects
    /// decide.
    fn cells_without_playbacks(&self, highlight: &Highlight) -> BTreeSet<Item> {
        let mut items: BTreeSet<Item> = self.stage().cell_items().collect();
        // PAT-48: a cell that froze a value of its own speaks for itself.
        for f in self.fixtures.values() {
            items.extend(f.frozen_cells.keys().map(|&c| Item::cell(f.id, c)));
        }
        // ZON-10: so do the cells of a zone that is up.
        items.extend(self.zone_live.cells());
        // FX-82: the cells a map drives speak for themselves (those of cues: `map_cells`).
        for e in self.stage().effects.iter().filter(|e| e.map.is_some()) {
            items.extend(e.members.iter().filter(|i| i.cell.is_some()));
        }
        if highlight.on {
            items.extend(
                highlight
                    .targets
                    .iter()
                    .chain(&highlight.others)
                    .filter(|i| i.cell.is_some()),
            );
        }
        items
    }

    /// GRM-10: after the frame of a tick, put the fixtures a Take Over master has just passed in
    /// the programmer at its level, and keep every fixture it has taken at that level; a taken
    /// fixture that left the programmer or the group is let go.
    fn follow_take_over(&mut self, pickups: &[(PlaybackId, FixtureId, f32)]) {
        let put = |programmer: &mut Programmer, seq: &mut u64, fixture: FixtureId, g: f32| {
            *seq = seq.saturating_add(1);
            let level = Stored::Value(Value::Level(g));
            programmer.set_value(fixture, DIMMER, level, *seq);
        };
        for &(id, fixture, g) in pickups {
            if let Some(state) = self.states.get_mut(&id) {
                state.taken.insert(fixture);
                put(&mut self.programmer, &mut self.activation_seq, fixture, g);
            }
        }
        for (id, state) in &mut self.states {
            let Some(Master::Group(m)) = (self.playbacks.get(id)).and_then(|p| p.master.as_ref())
            else {
                continue;
            };
            if m.mode != GroupMode::TakeOver {
                state.taken.clear();
                state.takeover_prev = None;
                continue;
            }
            let g = if m.enabled {
                state.effective_level()
            } else {
                m.level
            };
            state.takeover_prev = Some(g);
            let members = self.groups.get(&m.group);
            let level = Some(Stored::Value(Value::Level(g)));
            state.taken.retain(|&f| {
                let current = self.programmer.stored(f, DIMMER);
                let keep =
                    current.is_some() && members.is_some_and(|g| g.contains(&Item::fixture(f)));
                if keep && current != level {
                    put(&mut self.programmer, &mut self.activation_seq, f, g);
                }
                keep
            });
        }
    }

    // ---- queries ---------------------------------------------------------

    /// ENG-25: why each attribute of the fixture (and each cell in play) is what it is, as of
    /// the last tick: the value the tick writes, the merge winner and the HTP sources that
    /// lost, and what changed the value after. `None` for an unknown fixture. It runs the same
    /// code as the tick ([`Pass`]) and changes nothing.
    pub fn explain(&self, id: FixtureId) -> Option<Vec<Explanation>> {
        let fixture = self.fixtures.get(&id)?;
        let mode = resolve_mode(&self.profiles, fixture)?;
        let stage = self.stage();
        let sources = MergeSources {
            playbacks: &self.playbacks,
            states: &self.states,
            programmer: stage,
            palettes: &self.palettes,
            swop_owner: self.swop_owner,
            only: None,
            above: [0.0; 5],
            no_falls: false,
        };
        let masters = GroupMasters {
            sources: &sources,
            groups: &self.groups,
            any: (self.playbacks.values()).any(|p| p.kind == PlaybackKind::GroupMaster),
        };
        let highlight = Highlight::new(self.highlight, stage, self.settings.lowlight_level);
        let effects = EffectSources {
            programmer: &stage.effects,
            live: &self.effect_live,
            programmer_activated: stage.activated(),
            palettes: &self.palettes,
            playbacks: &self.playbacks,
            states: &self.states,
            cue_fx: &self.cue_fx,
            swop_owner: self.swop_owner,
            swop_shapes: self.settings.swop_shapes,
            size_factors: self.size_factors(),
            only: None,
            on_stage: None,
        };
        let pass = Pass {
            sources: &sources,
            masters: &masters,
            highlight: &highlight,
            effects: &effects,
            zones: &self.zone_live,
            grand_master: self.grand_master,
            dbo: self.dbo,
            now: self.last_tick.unwrap_or(0.0),
        };
        let round = effect::round_factor(mode.pan_degrees, mode.tilt_degrees);
        let none = BTreeMap::new();
        let held = self.held.get(&Item::fixture(id)).unwrap_or(&none);
        let mut out = Vec::new();
        let mut master = 0.0;
        for l in mode.logical_attributes() {
            let mut trace = Trace::default();
            let value = pass.fixture_value(fixture, mode, &l, round, held, Some(&mut trace));
            if l.name == DIMMER {
                master = value.after_masters.unwrap_or(0.0);
            }
            let x = self.explanation(&l, Item::fixture(id), value.value, trace);
            let x = frozen_explanation(fixture, x);
            out.push(self.macro_explanation(id, x));
        }
        let cells = self.cells_in_play(&highlight);
        let own = cells.range(Item::cell(id, 0)..=Item::cell(id, u16::MAX));
        let hold = pass.hold(fixture, mode, round, master);
        for &item in own {
            let Some(c) = item.cell.filter(|&c| mode.cell(c).is_some()) else {
                continue;
            };
            for l in mode.cell_attributes(c) {
                let mut trace = Trace::default();
                let trace_into = Some(&mut trace);
                let value =
                    pass.cell_value(fixture, mode, &l, c, &self.held, hold.as_ref(), trace_into);
                let x = self.explanation(&l, item, value.value, trace);
                out.push(frozen_explanation(fixture, x));
            }
        }
        Some(out)
    }

    fn explanation(
        &self,
        l: &LogicalAttribute,
        item: Item,
        value: Value,
        trace: Trace,
    ) -> Explanation {
        let source = |via: Via| match via.playback {
            None => Source::Programmer,
            Some((id, list)) => Source::Playback {
                id,
                cue: self
                    .list_live(id)
                    .filter(|_| list)
                    .and_then(|live| live.current),
            },
        };
        let base = match trace.winner {
            Some(c) => {
                let held = self.tracked(c.via, item, l.name);
                Base {
                    source: source(c.via),
                    value: c.value,
                    tracked: held.is_some_and(|h| h.1),
                    from: held.map(|h| h.0),
                    palette: c.via.palette,
                }
            }
            None => Base {
                source: match l.kind {
                    AttributeKind::Htp => Source::Default,
                    AttributeKind::Ltp => Source::Held,
                },
                value: trace.unproposed.unwrap_or(l.default),
                tracked: false,
                from: None,
                palette: None,
            },
        };
        Explanation {
            name: l.name.to_string(),
            cell: item.cell,
            value,
            base,
            others: (trace.others.iter())
                .map(|c| Proposal {
                    source: source(c.via),
                    value: c.value,
                })
                .collect(),
            modifiers: trace.modifiers,
        }
    }

    /// ENG-25, CUE-50: a list's value that is not hard in its current cue.
    fn tracked(&self, via: Via, item: Item, name: &str) -> Option<(CueNumber, bool)> {
        let Some((id, true)) = via.playback else {
            return None;
        };
        let current = self.list_live(id).and_then(|live| live.current);
        let (playback, current) = self.playbacks.get(&id).zip(current)?;
        let at = playback.cues.iter().position(|c| c.number == current)?;
        let state = playback.cue_state(at);
        let &(_, hard) = [item, Item::fixture(item.fixture)]
            .iter()
            .find_map(|i| state.get(i)?.get(name))?;
        playback.cues.get(hard).map(|c| (c.number, hard != at))
    }

    pub fn frame(&self, universe: UniverseId) -> Option<&Frame> {
        self.frames.get(&universe)
    }

    pub fn universes(&self) -> impl Iterator<Item = (&UniverseId, &Frame)> {
        self.frames.iter()
    }

    pub fn playback(&self, id: PlaybackId) -> Option<&Playback> {
        self.playbacks.get(&id).filter(|_| !hidden(id))
    }

    /// Every playback, sorted by id (the sources of unfolded cues are not playbacks, CUE-72).
    pub fn playbacks(&self) -> impl Iterator<Item = &Playback> {
        self.playbacks.values().filter(|p| !hidden(p.id))
    }

    pub fn playback_state(&self, id: PlaybackId) -> Option<&PlaybackState> {
        self.states.get(&id).filter(|_| !hidden(id))
    }

    /// Every playback's state, sorted by id.
    pub fn playback_states(&self) -> impl Iterator<Item = (&PlaybackId, &PlaybackState)> {
        self.states.iter().filter(|(id, _)| !hidden(**id))
    }

    pub fn programmer(&self) -> &Programmer {
        &self.programmer
    }

    /// Patched fixtures, sorted by id (the fixtures zones own, ZON-08, are not in the patch).
    /// PAT-52: fill missing fixture uuids from `make` (core makes none); a fixture holding a uuid a
    /// lower id already holds gets a new one and is returned.
    pub fn give_uuids(&mut self, make: &mut dyn FnMut() -> String) -> Vec<FixtureId> {
        let mut seen = std::collections::BTreeSet::new();
        let mut changed = Vec::new();
        for f in self.fixtures.values_mut().filter(|f| !f.is_zone()) {
            match &f.uuid {
                Some(u) if seen.insert(u.clone()) => continue,
                Some(_) => changed.push(f.id),
                None => {}
            }
            let u = make();
            seen.insert(u.clone());
            f.uuid = Some(u);
        }
        changed
    }

    pub fn fixtures(&self) -> impl Iterator<Item = &Fixture> {
        self.fixtures.values().filter(|f| !f.is_zone())
    }

    pub fn fixture(&self, id: FixtureId) -> Option<&Fixture> {
        self.fixtures.get(&id)
    }

    /// PAT-09: the fixture's mode (its profile's first when none was named).
    pub fn fixture_mode(&self, id: FixtureId) -> Option<&Mode> {
        resolve_mode(&self.profiles, self.fixtures.get(&id)?)
    }

    pub fn fixture_by_number(&self, number: u32) -> Option<&Fixture> {
        self.numbers
            .get(&number)
            .and_then(|id| self.fixtures.get(id))
    }

    /// Recorded groups, sorted by id, with their items in group order (IPC-42).
    pub fn groups(&self) -> BTreeMap<GroupId, Vec<Item>> {
        self.groups.clone()
    }

    pub fn group(&self, id: GroupId) -> Option<Vec<FixtureId>> {
        self.groups.get(&id).map(|items| whole_fixtures(items))
    }

    pub fn grand_master(&self) -> f32 {
        self.grand_master
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// PRG-96: take the group notices (for the IPC layer; not warnings, not in the edit state).
    pub fn drain_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notices)
    }

    /// Take accumulated warnings (for the IPC layer to forward to the UI).
    pub fn drain_warnings(&mut self) -> Vec<Warning> {
        std::mem::take(&mut self.warnings)
    }
}

/// The items a playback speaks for: its cue or list fades while active, its release and falls.
fn spoken_for<'a>(
    playback: &'a Playback,
    state: &'a PlaybackState,
) -> impl Iterator<Item = Item> + 'a {
    let active = state.activated.is_some();
    let fades = (active && is_list(playback)).then(|| state.run.items());
    let look = (active && !is_list(playback))
        .then(|| playback.values())
        .flatten();
    let going = state.release.iter().chain(&state.falls);
    (fades.into_iter().flatten())
        .chain(look.into_iter().flat_map(|v| v.keys().copied()))
        .chain(going.flat_map(|r| r.entries.keys().chain(r.cells.keys()).copied()))
}

/// Whether `item` is among `spoken_for` of the playback, without walking them.
fn speaks_for(playback: &Playback, state: &PlaybackState, item: Item) -> bool {
    let active = state.activated.is_some()
        && if is_list(playback) {
            state.run.has_item(item)
        } else {
            playback.values().is_some_and(|v| v.contains_key(&item))
        };
    active
        || (state.release.iter().chain(&state.falls))
            .any(|r| r.entries.contains_key(&item) || r.cells.contains_key(&item))
}

/// The whole-fixture items of a list, as fixture ids.
fn whole_fixtures(items: &[Item]) -> Vec<FixtureId> {
    (items.iter())
        .filter(|i| i.cell.is_none())
        .map(|i| i.fixture)
        .collect()
}

/// TML-01: what Record, Unfold, Flash, Swop and Latch say of a timeline.
fn refuse_timeline<T>(playback: &Playback) -> Result<T, CoreError> {
    Err(CoreError::TimelineRefused(format!(
        "{}.{} holds a timeline",
        playback.page, playback.slot
    )))
}

/// What `update_state` reads from the engine, besides the state it moves.
struct Update<'a> {
    playbacks: &'a BTreeMap<PlaybackId, Playback>,
    fixtures: &'a BTreeMap<FixtureId, Fixture>,
    profiles: &'a BTreeMap<String, Profile>,
    palettes: &'a BTreeMap<PaletteId, Palette>,
    held: &'a BTreeMap<Item, BTreeMap<String, Value>>,
    covers: &'a Covers,
    cue_fx: &'a BTreeMap<PlaybackId, CueFx>,
    seq: &'a mut u64,
    tempos: &'a BTreeMap<PlaybackId, f32>,
    /// PBK-17: this update is the tick's: a Mode 2 playback gets the copy of `held`.
    copy: bool,
    /// The one copy of `held` of this tick, made at the first that needs it.
    before: Option<Arc<BTreeMap<Item, BTreeMap<String, Value>>>>,
}

/// What `update_state` leaves for the engine to do once the states are free.
#[derive(Default)]
struct Updated {
    kills: Vec<PlaybackId>,
    releases: Vec<PlaybackId>,
    swop: Option<(u64, PlaybackId)>,
}

/// PBK-15..17, 19, 26, 27, CUE-15, 31: one playback's timers and intensity master at `now`.
fn update_state(
    cx: &mut Update,
    id: PlaybackId,
    state: &mut PlaybackState,
    now: Timestamp,
    done: &mut Updated,
) {
    if let Some(release) = &mut state.release {
        release.start.get_or_insert(now);
    }
    for fall in &mut state.falls {
        fall.start.get_or_insert(now);
    }
    let playback = cx.playbacks.get(&id);
    // PBK-27, GRM-12: a held Swop counts for an active playback and a group master.
    let swops = state.is_active() || playback.is_some_and(|p| p.kind == PlaybackKind::GroupMaster);
    if state.swop && swops && done.swop.is_none_or(|(seq, _)| state.swop_seq > seq) {
        done.swop = Some((state.swop_seq, id));
    }
    let (true, Some(playback)) = (state.is_active(), playback) else {
        return;
    };
    // TML-08: a timeline's fader only sets `over` of what it drives.
    if playback.kind == PlaybackKind::Timeline {
        return;
    }
    if is_list(playback) {
        // CUE-15, 31: the fader is the intensity master, at once; the cues do the fading.
        let shapes = own_shapes(cx.cue_fx.get(&id), state.activated, now);
        let mut lx = Ctx {
            playback,
            from: &mut state.from,
            env: Env {
                fixtures: cx.fixtures,
                profiles: cx.profiles,
                palettes: cx.palettes,
                held: cx.held,
                covers: cx.covers,
                shapes: &shapes,
            },
            seq: cx.seq,
            now,
            bpm: cx.tempos.get(&id).copied().unwrap_or(0.0),
        };
        state.run.tick(&mut lx);
        state.master = state.effective_level();
        if std::mem::take(&mut state.run.done) {
            done.releases.push(id);
        }
        return;
    }
    let times = playback.times();
    let mode2 = playback.fader_mode == FaderMode::Mode2;
    if state.fired_at.is_none() {
        state.fired_at = Some(now);
        // A clip may fire a look that is up already: its copy is of the fire before.
        state.before = None;
        if mode2 {
            state.from = origins(playback, cx.fixtures, cx.profiles, cx.held, false);
        }
    }
    // A look fired between ticks (a timeline) gets the copy here, before the next merge.
    if mode2 && cx.copy && state.before.is_none() {
        let before = cx.before.get_or_insert_with(|| Arc::new(cx.held.clone()));
        state.before = Some(Arc::clone(before));
    }
    add_merged_origins(playback, state, cx.fixtures, cx.profiles, cx.held);
    if state.triggered.is_some() && state.trigger_at.is_none() {
        state.trigger_at = Some(now);
        if !mode2 {
            state.from = origins(playback, cx.fixtures, cx.profiles, cx.held, true);
        }
    }
    let level = state.effective_level();
    let holding = state.flash || state.swop || state.latched;
    state.faded_in |= holding;
    let fired_at = state.fired_at.unwrap_or(now);
    state.came_in = if mode2 || state.faded_in {
        1.0
    } else {
        fade_progress((now - fired_at) as f32 - times.delay, times.fade_in)
    };
    let target = level * state.came_in;
    // Mode 1: m falls no faster than full scale per fade-out, from its value in the tick
    // the fall began; rises follow the target at once, and so does a released Flash.
    // TML-09: under a timeline the fall that is not under way yet counts from the last move, so
    // that a line that falls slowly is followed and where the ticks lie makes no difference.
    let moved = state.moved.filter(|_| state.over.is_some());
    let falling = match state.fall {
        Some((since, from)) if times.fade_out > 0.0 => from - (now - since) as f32 / times.fade_out,
        _ => match moved {
            Some(at) if times.fade_out > 0.0 => {
                state.master - (now - at).max(0.0) as f32 / times.fade_out
            }
            _ => state.master,
        },
    };
    let slow = playback.fader_mode == FaderMode::Mode1
        && times.fade_out > 0.0
        && !(state.was_holding && !holding)
        && target < falling;
    if slow {
        state
            .fall
            .get_or_insert((moved.unwrap_or(now), state.master));
        state.master = target.max(falling);
    } else {
        state.fall = None;
        state.master = target;
    }
    state.was_holding = holding;
    state.moved = Some(now);
    if level <= 0.0 && (playback.kill_point == KillPoint::FaderAtZero || state.master <= 0.0) {
        done.kills.push(id);
    }
}

/// CUE-26: a cue list or a chase.
fn is_list(playback: &Playback) -> bool {
    playback.is_cue_list() || playback.kind == PlaybackKind::Chase
}

/// CUE-33: add a tap to the series and give the BPM it implies; `None` for the first tap of a
/// series (more than 2 s after the last starts a new one). The mean of the last three intervals,
/// 1–600, rounded to 0.1. Shared by playbacks (CUE-33) and programmer entries (FX-10).
fn tap_bpm(series: &mut Vec<Timestamp>, at: Timestamp) -> Option<f32> {
    if series
        .last()
        .is_some_and(|&last| !(0.0..=2.0).contains(&(at - last)))
    {
        series.clear();
    }
    series.push(at);
    series.drain(..series.len().saturating_sub(4));
    let (first, last) = (*series.first()?, *series.last()?);
    let intervals = series.len().saturating_sub(1);
    if intervals == 0 {
        return None;
    }
    let mean = (last - first) / intervals as f64;
    let bpm = ((60.0 / mean) as f32).clamp(1.0, 600.0);
    Some((bpm * 10.0).round() / 10.0)
}

/// CUE-33, 34: a chase or a BPM master has a tempo to tap or type.
fn has_tempo(playback: &Playback) -> bool {
    playback.kind == PlaybackKind::Chase || matches!(playback.master, Some(Master::Bpm(_)))
}

/// CUE-25: the kind of handle the buttons are assigned for.
fn button_kind(playback: &Playback) -> ButtonKind {
    match playback.kind {
        PlaybackKind::Chase => ButtonKind::Chase,
        PlaybackKind::BpmMaster => ButtonKind::BpmMaster,
        PlaybackKind::RateMaster => ButtonKind::RateMaster,
        PlaybackKind::GroupMaster => ButtonKind::GroupMaster,
        PlaybackKind::SizeMaster => ButtonKind::SizeMaster,
        PlaybackKind::Cues if playback.is_cue_list() => ButtonKind::CueList,
        PlaybackKind::Cues => ButtonKind::Memory,
        PlaybackKind::Timeline => ButtonKind::Timeline,
    }
}

/// PAL-15: times 0-600 s, overlaps 0-100 %; NaN is refused too.
fn check_palette_timing(time: f32, overlap: f32) -> Result<(), CoreError> {
    if !(0.0..=600.0).contains(&time) {
        return Err(CoreError::InvalidPaletteTime(time));
    }
    if !(0.0..=100.0).contains(&overlap) {
        return Err(CoreError::InvalidPaletteOverlap(overlap));
    }
    Ok(())
}

/// PBK-12, PBK-24: times run from 0 to 600 s; NaN is refused too.
fn check_time(time: f32) -> Result<(), CoreError> {
    if (0.0..=600.0).contains(&time) {
        Ok(())
    } else {
        Err(CoreError::InvalidTime(time))
    }
}

/// PBK-12, PBK-24: overlaps run from 0 to 100 %.
fn check_overlap(overlap: f32) -> Result<(), CoreError> {
    if (0.0..=100.0).contains(&overlap) {
        Ok(())
    } else {
        Err(CoreError::InvalidOverlap(overlap))
    }
}

/// CUE-08: a number a cue can move or be copied to: valid and not used in the playback.
fn check_new_cue_number(playback: &Playback, number: CueNumber) -> Result<(), CoreError> {
    if !number.is_valid() {
        Err(CoreError::InvalidCueNumber)
    } else if playback.cues.iter().any(|c| c.number == number) {
        Err(CoreError::CueNumberInUse(number))
    } else {
        Ok(())
    }
}

/// CUE-09: a link offset runs from 0 to 600 s.
fn check_link(link: &Link) -> Result<(), CoreError> {
    match *link {
        Link::Wait => Ok(()),
        Link::After { offset } | Link::With { offset } => check_time(offset),
    }
}

/// CUE-09: group delays and fades run from 0 to 600 s.
fn check_group_times(times: &BTreeMap<AttributeGroup, GroupTime>) -> Result<(), CoreError> {
    times
        .values()
        .try_for_each(|t| check_time(t.delay).and_then(|()| check_time(t.fade)))
}

/// PAL-20, PBK-31: a legend is at most 32 characters.
fn check_legend(legend: &str) -> Result<(), CoreError> {
    if legend.chars().count() > palette::MAX_LEGEND {
        return Err(CoreError::InvalidLegend);
    }
    Ok(())
}

/// PAL-17: user numbers run from 1 to 9999.
fn check_palette_number(number: u32) -> Result<(), CoreError> {
    if (1..=palette::MAX_NUMBER).contains(&number) {
        Ok(())
    } else {
        Err(CoreError::InvalidPaletteNumber(number))
    }
}

/// PAT-38: what an attribute value becomes under an exchange.
enum Carry {
    To(Value),
    /// The new mode lacks the attribute, or has it with another kind of value.
    Missing,
    /// The value is in a named slot the new wheel has no slot of that name for.
    NoSlot,
}

fn carry_value(name: &str, value: Value, old: &Mode, new: &Mode) -> Carry {
    if !new
        .logical(name)
        .is_some_and(|l| l.default.same_kind(&value))
    {
        return Carry::Missing;
    }
    let Value::Level(level) = value else {
        return Carry::To(value);
    };
    let (Some(o), Some(n)) = (old.attribute(name), new.attribute(name)) else {
        return Carry::To(value);
    };
    let raw = (level * 255.0).round().clamp(0.0, 255.0) as u8;
    let slot = o.slots.iter().find(|s| (s.from..=s.to).contains(&raw));
    match slot {
        Some(slot) if !n.slots.is_empty() => {
            match n
                .slots
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(&slot.name))
            {
                Some(s) => Carry::To(Value::Level(
                    (f32::from(s.from) + f32::from(s.to)) / 2.0 / 255.0,
                )),
                None => Carry::NoSlot,
            }
        }
        _ => Carry::To(value),
    }
}

/// PAT-38: the carried value, `None` when it is dropped.
fn carry(name: &str, value: Value, old: &Mode, new: &Mode) -> Option<Value> {
    match carry_value(name, value, old, new) {
        Carry::To(v) => Some(v),
        _ => None,
    }
}

/// PAT-38: a stored entry under an exchange; a reference stays one, and falls back to the new
/// attribute's default when its fallback has no slot. `None` when the attribute is missing.
fn carry_stored(name: &str, stored: &Stored, old: &Mode, new: &Mode) -> Option<Stored> {
    match (stored, carry_value(name, stored.value(), old, new)) {
        (Stored::Value(_), Carry::To(v)) => Some(Stored::Value(v)),
        (Stored::Reference(r), Carry::To(v)) => {
            Some(Stored::Reference(Reference { value: v, ..*r }))
        }
        (Stored::Reference(r), Carry::NoSlot) => new.logical(name).map(|l| {
            Stored::Reference(Reference {
                value: l.default,
                ..*r
            })
        }),
        _ => None,
    }
}

/// The named mode of a profile, or its first when `mode` is `None`.
fn lookup_mode<'a>(
    profiles: &'a BTreeMap<String, Profile>,
    profile: &str,
    mode: Option<&str>,
) -> Result<&'a Mode, CoreError> {
    profiles
        .get(profile)
        .ok_or_else(|| CoreError::UnknownProfile(profile.to_string()))?
        .mode(mode)
        .ok_or_else(|| CoreError::UnknownMode {
            profile: profile.to_string(),
            mode: mode.unwrap_or_default().to_string(),
        })
}

/// The fixture's mode: the named one, or the profile's first.
pub(crate) fn resolve_mode<'a>(
    profiles: &'a BTreeMap<String, Profile>,
    fixture: &Fixture,
) -> Option<&'a Mode> {
    profiles
        .get(&fixture.profile)
        .and_then(|p| p.mode(fixture.mode.as_deref()))
}

/// PRG-38: the value Locate puts an attribute at.
fn locate_value(mode: &Mode, l: &LogicalAttribute) -> Value {
    let def = mode
        .attribute(l.name)
        .or_else(|| mode.cells.iter().find_map(|c| c.attribute(l.name)));
    if let Some(v) = def.and_then(|a| a.locate) {
        Value::Level(v)
    } else if l.is_colour() {
        Value::Colour(TargetColour::WHITE)
    } else if l.emitter {
        Value::Level(0.0) // white comes from the target colour (ADR-005)
    } else if l.group == AttributeGroup::I && l.kind == AttributeKind::Htp {
        Value::Level(1.0)
    } else if l.name == "Pan" || l.name == "Tilt" {
        Value::Level(0.5)
    } else {
        // PRG-38: a shutter that rests closed goes to its first open range (never a fog channel).
        def.filter(|_| l.group == AttributeGroup::I && l.kind == AttributeKind::Ltp)
            .and_then(open_from_dark)
            .map_or(l.default, |b| Value::Level(f32::from(b) / 255.0))
    }
}

/// First byte of the lowest open range, when the default lies in a dark one.
fn open_from_dark(a: &AttributeDef) -> Option<u8> {
    use crate::intensity::{fog, part, words, Part};
    let byte = (a.default.clamp(0.0, 1.0) * 255.0).round() as u8;
    let is = |s: &crate::profile::Slot, p| part(&a.slots, s) == p;
    let dark = (a.slots.iter()).any(|s| (s.from..=s.to).contains(&byte) && is(s, Part::Dark));
    if !dark || fog(&a.slots) {
        return None;
    }
    // Only a name that says open, and no movement: not "Laser on", "Machine shutdown, all off" or
    // "Ramp open/snap shut", which `part` calls open too.
    let opens = |s: &&crate::profile::Slot| {
        let n = s.name.to_lowercase();
        let has = |any: &[&str]| words(&n).any(|w| any.contains(&w));
        is(s, Part::Open) && has(&["open", "opened"]) && !has(&["ramp", "snap"])
    };
    a.slots.iter().filter(opens).map(|s| s.from).min()
}

/// PRG-26, 39, 54: who Highlight lifts and who it lowlights, per item, as the tick sees it.
struct Highlight {
    on: bool,
    targets: Vec<Item>,
    /// The rest of the selection while a sub-selection is active.
    others: Vec<Item>,
    lowlight: f32,
}

impl Highlight {
    fn new(on: bool, programmer: &Programmer, lowlight: f32) -> Self {
        let targets = programmer.target_items();
        let others = (programmer.items().iter())
            .filter(|i| !targets.contains(i))
            .copied()
            .collect();
        Highlight {
            on,
            targets,
            others,
            lowlight,
        }
    }

    /// The value Highlight puts the attribute of the item at, `None` when it leaves it alone.
    fn value(&self, item: Item, mode: &Mode, l: &LogicalAttribute) -> Option<Value> {
        if !self.on {
            return None;
        }
        if self.others.contains(&item) {
            return (l.group == AttributeGroup::I && l.kind == AttributeKind::Htp)
                .then_some(Value::Level(self.lowlight));
        }
        if !self.targets.contains(&item) {
            return None;
        }
        let def = match item.cell {
            Some(c) => mode.cell(c).and_then(|c| c.attribute(l.name)),
            None => mode
                .attribute(l.name)
                .or_else(|| mode.cells.iter().find_map(|c| c.attribute(l.name))),
        };
        let own = def.and_then(|a| a.highlight).map(Value::Level);
        if l.group == AttributeGroup::I && l.kind == AttributeKind::Htp {
            own.or(Some(Value::Level(1.0)))
        } else if l.is_colour() {
            Some(Value::Colour(TargetColour::WHITE))
        } else if l.emitter {
            // PRG-39: where no colour is mixed the emitters are the white (LIB-08).
            own.filter(|_| !mode.has_colour())
                .or(Some(Value::Level(0.0)))
        } else {
            own
        }
    }
}

/// PAT-48: a frozen attribute explains as the frozen value; no other modifier reaches it.
fn frozen_explanation(fixture: &Fixture, mut x: Explanation) -> Explanation {
    if let Some(v) = fixture.frozen_value(&x.name, x.cell) {
        x.value = v;
        x.modifiers = vec![Modifier::Frozen(v)];
    }
    x
}

/// PAT-45: a level with a behaviour entry goes through it; anything else is unchanged.
fn shaped(behaviour: &BTreeMap<String, Behaviour>, name: &str, value: Value) -> Value {
    match (value, behaviour.get(name)) {
        (Value::Level(v), Some(b)) => Value::Level(b.apply(v)),
        _ => value,
    }
}

/// PAT-46: the attribute whose channels `name` is written to.
fn outlet<'a>(fixture: &Fixture, name: &'a str) -> &'a str {
    match name {
        palette::PAN if fixture.swap_pan_tilt => palette::TILT,
        palette::TILT if fixture.swap_pan_tilt => palette::PAN,
        _ => name,
    }
}

/// Write one logical attribute's value into the fixture's slots. A level goes to the mode's
/// attribute of that name and to the same-named attribute of every cell; Colour goes to the
/// mode's and every cell's mixing channels (LIB-07, ADR-005). `scale` is the virtual dimmer
/// (LIB-04): it multiplies colour and emitters, before CMY inverts.
fn write_value(
    frame: &mut Frame,
    address: u16,
    mode: &Mode,
    l: &LogicalAttribute,
    value: Value,
    scale: f32,
) {
    match value {
        Value::Level(v) => {
            let v = if l.emitter { v * scale } else { v };
            let own = mode.attribute(l.name);
            let cells = mode.cells.iter().filter_map(|c| c.attribute(l.name));
            for attr in own.into_iter().chain(cells) {
                frame.set_attribute(address, attr, v);
            }
        }
        Value::Colour(c) => {
            let c = c.scaled(scale);
            let cells = mode.cells.iter().filter_map(|cell| cell.colour.as_ref());
            for mixing in mode.colour.iter().chain(cells) {
                frame.set_mixing(address, mixing, c);
            }
        }
    }
}

/// ENG-27: the byte of each split Dimmer of `atts`, from its level as it leaves (masters, DBO and
/// the fixture's behaviour in) and the partner's own byte, which the merge left in the frame.
/// A lone Dimmer that runs down has no partner. Nothing allocates.
fn settle_split(frame: &mut Frame, address: u16, atts: &[AttributeDef], level: f32) {
    for d in atts {
        let Some(range) = d.range else { continue };
        let partner = atts.iter().find(|p| d.pairs_with(p));
        let at = address.saturating_add(d.channel).saturating_sub(1);
        let own = frame.channel(at).filter(|b| {
            partner
                .is_some_and(|p| (p.slots.iter()).any(|s| s.passes && s.from <= *b && *b <= s.to))
        });
        let (coarse, fine) =
            crate::intensity::split_bytes(range, level, own, d.fine_channel.is_some());
        frame.set_bytes(address, d.channel, d.fine_channel, coarse, fine);
    }
}

/// Most emitters whose own level is kept for the mix; further ones are written directly.
const MIX_EMITTERS: usize = 16;

/// The merged Colour and emitter levels of one fixture or cell, kept for [`write_mixed`].
#[derive(Default)]
struct Mix<'a> {
    colour: Option<TargetColour>,
    n: usize,
    levels: [(&'a str, f32); MIX_EMITTERS],
}

impl<'a> Mix<'a> {
    fn record(&mut self, l: &LogicalAttribute<'a>, value: Value) {
        match value {
            Value::Colour(c) => self.colour = Some(c),
            Value::Level(v) if l.emitter => {
                if let Some(slot) = self.levels.get_mut(self.n) {
                    *slot = (l.name, v);
                    self.n += 1;
                }
            }
            Value::Level(_) => {}
        }
    }

    fn level(&self, name: &str) -> f32 {
        self.levels
            .iter()
            .take(self.n)
            .find(|(n, _)| *n == name)
            .map_or(0.0, |&(_, v)| v)
    }
}

/// ENG-21..23: take the emitters out of the target colour in attribute order and write the
/// remainder to RGB; each mixable emitter gets its auto level plus its own value (clamped), and
/// the virtual dimmer `scale` applies after the mix. Unmixable emitters are left as written.
fn write_mixed(
    frame: &mut Frame,
    address: u16,
    mixing: Option<&ColourMixing>,
    attributes: &[AttributeDef],
    mix: &Mix,
    behaviour: &BTreeMap<String, Behaviour>,
    scale: f32,
) {
    let (Some(mixing), Some(target)) = (mixing, mix.colour) else {
        return;
    };
    if mixing.system != ColourSystem::Rgb {
        return;
    }
    let mut rem = [target.r, target.g, target.b].map(|c| c.clamp(0.0, 1.0));
    for a in attributes.iter().filter(|a| a.emitter) {
        let Some(eq) = a.cie.and_then(crate::colour::rgb_equivalent) else {
            continue;
        };
        let k = rem
            .iter()
            .zip(eq)
            .filter(|(_, e)| *e > 0.0)
            .map(|(r, e)| r / e)
            .fold(f32::INFINITY, f32::min);
        let level = (k / a.output).clamp(0.0, 1.0);
        for (r, e) in rem.iter_mut().zip(eq) {
            *r = (*r - level * a.output * e).max(0.0);
        }
        // PAT-45: a limit holds on the mix's total.
        let total = Value::Level((level + mix.level(&a.name)).min(1.0));
        let total = shaped(behaviour, &a.name, total).level();
        frame.set_attribute(address, a, total * scale);
    }
    let [r, g, b] = rem;
    frame.set_mixing(address, mixing, TargetColour { r, g, b }.scaled(scale));
}

/// PRG-51: write one attribute of one cell into that cell's own slots. `scale` is the mode's
/// virtual dimmer times the cell's (PRG-47), applied as in [`write_value`].
fn write_cell(
    frame: &mut Frame,
    address: u16,
    cell: &crate::profile::Cell,
    l: &LogicalAttribute,
    value: Value,
    scale: f32,
) {
    match value {
        Value::Level(v) => {
            let v = if l.emitter { v * scale } else { v };
            if let Some(attr) = cell.attribute(l.name) {
                frame.set_attribute(address, attr, v);
            }
        }
        Value::Colour(c) => {
            if let Some(mixing) = &cell.colour {
                frame.set_mixing(address, mixing, c.scaled(scale));
            }
        }
    }
}

/// A playback with its state, looked up once.
type Holder<'a> = (PlaybackId, &'a Playback, &'a PlaybackState);

/// The LTP order of a playback's latest change: no value it proposes has a later one.
fn ltp_latest(playback: &Playback, state: &PlaybackState) -> Option<u64> {
    match (is_list(playback), playback.fader_mode) {
        (true, _) => Some(state.run.latest),
        (_, FaderMode::Mode2) => state.activated,
        _ => state.triggered,
    }
}

/// LIB-25: how far a playback has taken an LTP attribute from what was there (0 under the trigger
/// point and in a delay, 1 when the value is all its own), its LTP order and where it comes from.
fn taken(
    playback: &Playback,
    state: &PlaybackState,
    item: Item,
    name: &str,
    group: AttributeGroup,
    now: Timestamp,
) -> Option<(f32, u64, Option<Value>)> {
    let activated = state.activated?;
    if is_list(playback) {
        let (k, order, from) = state.run.taken(item, name, now)?;
        return Some((k, order, Some(from)));
    }
    playback.values()?.get(&item)?.get(name)?;
    let from = state.from.get(&item).and_then(|a| a.get(name));
    let value = from.map(|o| o.value);
    if playback.fader_mode == FaderMode::Mode2 {
        return Some((state.out_level(), activated, value));
    }
    let k = state.trigger_at.map_or(0.0, |at| {
        let (delay, fade) = playback.ltp_times(group);
        fade_progress(
            (now - at) as f32 - delay - from.map_or(0.0, |o| o.lag),
            fade,
        )
    });
    Some((k, state.triggered.unwrap_or(activated), value))
}

/// What a merge reads: every source of attribute values.
#[derive(Clone, Copy)]
struct MergeSources<'a> {
    playbacks: &'a BTreeMap<PlaybackId, Playback>,
    states: &'a BTreeMap<PlaybackId, PlaybackState>,
    programmer: &'a Programmer,
    palettes: &'a BTreeMap<PaletteId, Palette>,
    /// PBK-27: the Swop that is held, if any; every other playback's HTP is silent.
    swop_owner: Option<PlaybackId>,
    /// TML-34: when set, only these playbacks are looked at, from the ones a jump found to hold
    /// the fixture: those that can propose, the latest LTP change first, then those with a
    /// release, in id order.
    only: Option<(&'a [Holder<'a>], &'a [Holder<'a>])>,
    /// ENG-30: covers the merge does not see itself (those of the shapes), per priority.
    above: [f32; 5],
    /// FX-108: leave the release falls out, and what a timed Clear fades out: a master's level without them.
    no_falls: bool,
}

/// GRM-06..10: the group masters, read while a tick merges.
struct GroupMasters<'a> {
    sources: &'a MergeSources<'a>,
    groups: &'a BTreeMap<GroupId, Vec<Item>>,
    /// False when no playback is a group master: nothing to look for.
    any: bool,
}

impl GroupMasters<'_> {
    /// The masters of `mode` holding `fixture` with their level *g*: the fader (or 1.0 while
    /// Flash or Swop is held or latched), the saved level while disabled (GRM-11). GRM-19: an
    /// iterator over the playbacks, no list per fixture. ponytail: O(playbacks × group size)
    /// per fixture and attribute; index the masters per tick if a big rig ever shows it.
    fn holding(
        &self,
        fixture: FixtureId,
        mode: GroupMode,
    ) -> impl Iterator<Item = (PlaybackId, f32)> + '_ {
        let (playbacks, states) = (self.sources.playbacks, self.sources.states);
        playbacks.iter().filter_map(move |(id, p)| {
            let Some(Master::Group(m)) = &p.master else {
                return None;
            };
            let holds = self
                .groups
                .get(&m.group)
                .is_some_and(|f| f.contains(&Item::fixture(fixture)));
            if m.mode != mode || !holds {
                return None;
            }
            let fader = states
                .get(id)
                .map_or(m.level, PlaybackState::effective_level);
            Some((*id, if m.enabled { fader } else { m.level }))
        })
    }

    /// GRM-04: the scale of a group master.
    fn percent(&self, id: PlaybackId) -> f32 {
        match (self.sources.playbacks.get(&id)).and_then(|p| p.master.as_ref()) {
            Some(Master::Group(m)) => f32::from(m.scale),
            _ => 100.0,
        }
    }

    /// All Scale masters of a fixture together, not limited.
    fn scale(&self, fixture: FixtureId) -> f32 {
        (self.holding(fixture, GroupMode::Scale))
            .map(|(id, g)| g * self.percent(id) / 100.0)
            .product()
    }

    /// GRM-06: Scale (× *g* × scale), then HTP (the highest), then Limit (the lowest). Only
    /// Scale reaches a colour. The Grand Master comes after.
    fn apply(&self, fixture: FixtureId, value: Value) -> Value {
        if !self.any {
            return value;
        }
        let owner = self.sources.swop_owner;
        let scale = |v: Value, (id, g): (PlaybackId, f32)| {
            let percent = self.percent(id);
            match v {
                Value::Level(l) => Value::Level((l * g * percent / 100.0).min(1.0)),
                colour => colour.scaled((g * percent / 100.0).min(1.0)),
            }
        };
        let value = self.holding(fixture, GroupMode::Scale).fold(value, scale);
        let Value::Level(level) = value else {
            return value;
        };
        // GRM-08: during another playback's Swop an HTP master adds nothing.
        let htp = self.holding(fixture, GroupMode::Htp);
        let level = htp
            .filter(|&(id, _)| owner.is_none_or(|o| o == id))
            .fold(level, |l, (_, g)| l.max(g));
        let limit = self.holding(fixture, GroupMode::Limit);
        Value::Level(limit.fold(level, |l, (_, g)| l.min(g)))
    }

    /// ENG-25: the masters holding `fixture` in the order `apply` uses them, also at full.
    /// ponytail: an HTP master silenced by another playback's Swop (GRM-08) is still listed.
    fn describe(&self, fixture: FixtureId, out: &mut Vec<Modifier>) {
        if !self.any {
            return;
        }
        for mode in [GroupMode::Scale, GroupMode::Htp, GroupMode::Limit] {
            for (playback, level) in self.holding(fixture, mode) {
                let master =
                    (self.sources.playbacks.get(&playback)).and_then(|p| p.master.as_ref());
                let enabled = match master {
                    Some(Master::Group(m)) => m.enabled,
                    _ => true,
                };
                out.push(Modifier::Master {
                    playback,
                    mode,
                    level,
                    enabled,
                });
            }
        }
    }

    /// GRM-10: the Take Over masters whose level just passed `output` (the fixture's Dimmer
    /// after the masters, before the Grand Master). Only a pass allocates.
    fn pickups(
        &self,
        fixture: FixtureId,
        output: f32,
        out: &mut Vec<(PlaybackId, FixtureId, f32)>,
    ) {
        if !self.any {
            return;
        }
        for (id, g) in self.holding(fixture, GroupMode::TakeOver) {
            let Some(state) = self.sources.states.get(&id) else {
                continue;
            };
            let passed = state
                .takeover_prev
                .is_some_and(|a| a != g && output >= a.min(g) && output <= a.max(g));
            if passed && !state.taken.contains(&fixture) {
                out.push((id, fixture, g));
            }
        }
    }
}

/// What the tick and the zones' values both merge from, for the stage the output reads (PRG-105).
macro_rules! merge_parts {
    ($self:ident, $stage:ident, $sources:ident, $masters:ident, $highlight:ident, $effects:ident) => {
        let $stage = $self.blind.as_ref().unwrap_or(&$self.programmer);
        let $sources = MergeSources {
            playbacks: &$self.playbacks,
            states: &$self.states,
            programmer: $stage,
            palettes: &$self.palettes,
            swop_owner: $self.swop_owner,
            only: None,
            above: [0.0; 5],
            no_falls: false,
        };
        let $masters = GroupMasters {
            sources: &$sources,
            groups: &$self.groups,
            any: $self
                .playbacks
                .values()
                .any(|p| p.kind == PlaybackKind::GroupMaster),
        };
        let $highlight = Highlight::new($self.highlight, $stage, $self.settings.lowlight_level);
        let $effects = EffectSources {
            programmer: &$stage.effects,
            live: &$self.effect_live,
            programmer_activated: $stage.activated(),
            palettes: &$self.palettes,
            playbacks: &$self.playbacks,
            states: &$self.states,
            cue_fx: &$self.cue_fx,
            swop_owner: $self.swop_owner,
            swop_shapes: $self.settings.swop_shapes,
            size_factors: $self.size_factors(),
            only: None,
            on_stage: None,
        };
    };
}
use merge_parts;

/// FX-108: the stage as the playbacks alone give it at a release, without programmer, zones or masters, and
/// what those that go make of a level.
struct LetGo<'a> {
    engine: &'a Engine,
    sources: MergeSources<'a>,
    /// `only`: the playbacks that go.
    effects: EffectSources<'a>,
    cells: std::cell::OnceCell<BTreeSet<Item>>,
    /// Nothing can make a lamp without cells show other than a playback's own level.
    plain: bool,
    now: Timestamp,
}

/// The levels of one fall, by item and attribute, each from its level to 0.
type FallEntries = BTreeMap<Item, BTreeMap<String, (Value, Value)>>;

impl<'a> LetGo<'a> {
    fn lamp(&self, id: FixtureId) -> Option<(&'a Fixture, &'a Mode)> {
        let fixture = self.engine.fixtures.get(&id)?;
        Some((fixture, resolve_mode(&self.engine.profiles, fixture)?))
    }

    fn cells(&self, id: FixtureId) -> impl Iterator<Item = (Item, u16)> + '_ {
        let cells = self.cells.get_or_init(|| {
            let e = self.engine;
            e.cells_in_play(&Highlight::new(
                e.highlight,
                e.stage(),
                e.settings.lowlight_level,
            ))
        });
        (cells.range(Item::cell(id, 0)..=Item::cell(id, u16::MAX)))
            .filter_map(|&item| Some((item, item.cell?)))
    }

    /// The level the playbacks show on the attribute, those that go with their effects only.
    fn stage(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        l: &LogicalAttribute,
        cell: Option<u16>,
    ) -> f32 {
        let item = cell.map_or(Item::fixture(fixture.id), |c| Item::cell(fixture.id, c));
        let merge = |parts, exclude: &Excluded, above| {
            let at = (cell, exclude, parts);
            let sources = MergeSources {
                above,
                ..self.sources
            };
            merge_attribute(&sources, fixture, mode, l, self.now, at, None)
        };
        let merged = merge(Parts::All, &|_| false, [0.0; 5]);
        let base = merged.map_or(Value::Level(0.0), |c| c.value);
        let v = with_effect(
            &self.effects,
            item,
            (l.name, l.group, true, l.default != Value::Level(0.0)),
            (base, merged),
            1.0,
            self.now,
            (also_dipped(mode, item, l.name), None, &Default::default()),
            (&merge, &|s| {
                resolve_stored(self.effects.palettes, item, fixture, mode, l.name, s)
            }),
        );
        v.unwrap_or(base).level()
    }

    /// `value` with the effects of the playbacks that go.
    fn stack(&self, item: Item, l: &LogicalAttribute, value: f32, mode: &Mode) -> f32 {
        let Some(fixture) = self.engine.fixtures.get(&item.fixture) else {
            return value;
        };
        stacked(&self.effects, (fixture, mode, l), item, value, self.now)
    }

    /// The level playback `id` falls from on the attribute, from its own `level`: its shape in the level's place
    /// (FX-63), the dips of its priority or higher and the effects of what goes. What lies over it is not in it:
    /// the covers say that at every tick (ENG-30).
    fn shown(
        &self,
        id: PlaybackId,
        (fixture, mode, l): (&Fixture, &Mode, &LogicalAttribute),
        cell: Option<u16>,
        level: f32,
    ) -> f32 {
        if self.plain && mode.cells.is_empty() {
            return level;
        }
        let effects = &self.effects;
        let item = cell.map_or(Item::fixture(fixture.id), |c| Item::cell(fixture.id, c));
        let resolve = |s| resolve_stored(effects.palettes, item, fixture, mode, l.name, s);
        let Some(priority) = effects.playbacks.get(&id).map(|p| p.priority) else {
            return level;
        };
        let value = Value::Level(level);
        let shape = effects.cue_fx.get(&id).and_then(|fx| {
            let layer = layer_of(effects, id, fx, (item, l.group, true), None)?;
            let at = (value, 1.0, self.now, false);
            playback_layer(
                effects,
                &layer,
                (item, l.name, true),
                at,
                (true, value),
                &resolve,
            )
        });
        // FX-106: a cell with its own Dimmer under no master takes its fixture's dips too.
        let also = also_dipped(mode, item, l.name);
        let at = (1.0, self.now, Some(priority));
        // ENG-30: what a Swop silences falls as if no Swop were held, the dips that reach it too; the Swop's own
        // playback from what it shows.
        let open = EffectSources {
            swop_owner: effects.swop_owner.filter(|&owner| owner == id),
            ..*effects
        };
        let d = dip_factor(&open, (item, also), (l.name, l.group), at, &resolve);
        let own = shape.unwrap_or(value).level() * d.map_or(1.0, |d| d.1);
        self.stack(item, l, own, mode).clamp(0.0, 1.0)
    }

    /// ENG-30: the cover playback `id` has on the attribute, from its level: a memory's fader and fade in, a
    /// list's fader and the fade that brought the value in, and where its shape covers more, that.
    fn cover_of(&self, id: PlaybackId, item: Item, name: &str) -> f32 {
        let e = self.engine;
        let (Some(state), Some(playback)) = (e.states.get(&id), e.playbacks.get(&id)) else {
            return 0.0;
        };
        let m = state.out_master();
        let own = if state.over.is_some() {
            f32::from(u8::from(m > 0.0))
        } else if is_list(playback) {
            let items = [item, Item::fixture(item.fixture)];
            let run = (items.iter()).find_map(|&i| state.run.cover(i, name, self.now));
            m * run.unwrap_or(0.0)
        } else {
            memory_cover(
                state,
                of_item(&state.start_covers, item, name).unwrap_or(0.0),
            )
        };
        own.max(self.shape_cover_of(id, item, name))
    }

    /// The cover of the intensity shape of playback `id` on the attribute, 0 without one.
    fn shape_cover_of(&self, id: PlaybackId, item: Item, name: &str) -> f32 {
        let effects = &self.effects;
        let open = EffectSources {
            swop_owner: None,
            ..*effects
        };
        let Some(group) = (self.lamp(item.fixture))
            .and_then(|(_, mode)| Some(mode.item_logical(item.cell, name)?.group))
        else {
            return 0.0;
        };
        (effects.cue_fx.get(&id))
            .and_then(|fx| layer_of(&open, id, fx, (item, group, true), None))
            .filter(|l| {
                runs_acting(l.fx, item, name)
                    .any(|(_, run, _)| role(effects, run, true) == Role::Shape)
            })
            .map_or(0.0, |l| shape_cover(effects, &l, (item, name), self.now))
    }

    /// ENG-30 (FIX-285): the level and cover of the shape of playback `id` on an attribute it stores no value
    /// for, `None` where no shape acts.
    fn loose_shape(
        &self,
        id: PlaybackId,
        (fixture, mode, l): (&Fixture, &Mode, &LogicalAttribute),
        item: Item,
    ) -> Option<(f32, f32)> {
        // A cell no source speaks for follows its fixture: a shape on it is not seen.
        if (item.cell).is_some_and(|c| !self.cells(item.fixture).any(|x| x.1 == c)) {
            return None;
        }
        // A Swop holds nothing back from what falls: the fall runs on unseen.
        let effects = EffectSources {
            swop_owner: None,
            ..self.effects
        };
        let resolve = |s| resolve_stored(effects.palettes, item, fixture, mode, l.name, s);
        let layer = (effects.cue_fx.get(&id))
            .and_then(|fx| layer_of(&effects, id, fx, (item, l.group, true), None))?;
        let base = Value::Level(0.0);
        let at = (base, 1.0, self.now, false);
        let on = (item, l.name, true);
        let v = playback_layer(&effects, &layer, on, at, (true, base), &resolve)?;
        let also = also_dipped(mode, item, l.name);
        let at = (1.0, self.now, Some(layer.priority));
        let d = dip_factor(&self.effects, (item, also), (l.name, l.group), at, &resolve);
        let v = self.stack(item, l, v.level() * d.map_or(1.0, |d| d.1), mode);
        Some((v.clamp(0.0, 1.0), self.cover_of(id, item, l.name)))
    }

    /// The fall of playback `id`.
    fn fall_of(&self, id: PlaybackId, duration: f32) -> Option<Release> {
        let e = self.engine;
        let (state, playback) = (e.states.get(&id)?, e.playbacks.get(&id)?);
        let stored: Vec<(Item, &str, Stored)> = if is_list(playback) {
            let at = |item: Item, name: &str| {
                let (fixture, mode) = self.lamp(item.fixture)?;
                let resolve = |s| resolve_stored(&e.palettes, item, fixture, mode, name, s);
                let (v, _) = state.run.fade_value(item, name, self.now, resolve)?;
                Some(Stored::Value(v))
            };
            (state.run.attributes())
                .filter_map(|(item, name)| Some((item, name, at(item, name)?)))
                .collect()
        } else {
            (playback.values().into_iter())
                .flat_map(|v| v.iter())
                .flat_map(|(item, a)| a.iter().map(|(n, s)| (*item, n.as_str(), *s)))
                .collect()
        };
        let mut entries = FallEntries::new();
        let mut put = |item: Item, name: &str, (level, cover): (f32, f32)| {
            let entry = (Value::Level(level), Value::Level(cover));
            (entries.entry(item).or_default()).insert(name.to_string(), entry);
        };
        // A cell that starts from 0 needs its entry too where its fixture has one, or it follows that.
        let mut dark: Vec<(Item, &str)> = Vec::new();
        // Fixtures that fall with a shape that has no stored level there.
        let mut whole: Vec<(Item, &str)> = Vec::new();
        for &(item, name, value) in &stored {
            let Some((fixture, mode)) = self.lamp(item.fixture) else {
                continue;
            };
            let Some(l) = mode
                .item_logical(item.cell, name)
                .filter(|l| l.kind == AttributeKind::Htp)
            else {
                continue;
            };
            let value = resolve_stored(&e.palettes, item, fixture, mode, l.name, value);
            if !value.same_kind(&l.default) {
                continue;
            }
            let level = value.level() * state.out_master();
            // PRG-47: the virtual cell Dimmer is no light of its own: it rises to full.
            if name == DIMMER && item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c)) {
                if level > 0.0 {
                    put(item, name, (level, 1.0));
                }
                continue;
            }
            let shown = self.shown(id, (fixture, mode, &l), item.cell, level);
            // FIX-289: a default that is not 0 keeps today's fall, which has no cover of its own.
            let cover = if l.default == Value::Level(0.0) {
                self.cover_of(id, item, name)
            } else {
                0.0
            };
            if shown > 0.0 || cover > 0.0 {
                put(item, name, (shown, cover));
            } else if item.cell.is_some() {
                dark.push((item, name));
            }
            if item.cell.is_some() || mode.cells.is_empty() {
                continue;
            }
            // FX-108: a cell with this attribute for real, without a value of its own, may stand lower.
            for (cell, c) in self.cells(item.fixture) {
                let real = mode.cell(c).and_then(|x| x.attribute(name)).is_some();
                let own = stored.iter().any(|s| s.0 == cell && s.1 == name);
                let Some(l) = (mode.cell_attributes(c))
                    .find(|l| l.name == name && l.kind == AttributeKind::Htp)
                    .filter(|_| real && !own)
                else {
                    continue;
                };
                let of_cell = self.shown(id, (fixture, mode, &l), Some(c), level);
                // ENG-29: a shape on the cell covers there as far as it is in.
                let its = if l.default == Value::Level(0.0) {
                    self.cover_of(id, cell, name)
                } else {
                    0.0
                };
                if of_cell != shown || its != cover {
                    put(cell, name, (of_cell, its));
                }
            }
        }
        // A shape the playback stores no value for has a fall of its own.
        for run in e.cue_fx.get(&id).iter().flat_map(|fx| fx.runs.iter()) {
            if is_dip(&e.palettes, &run.entry, run.htp_only) {
                continue;
            }
            for &item in &run.entry.members {
                for name in &run.entry.attributes {
                    let Some((fixture, mode)) = self.lamp(item.fixture) else {
                        continue;
                    };
                    let Some(l) = (mode.item_logical(item.cell, name))
                        .filter(|l| l.kind == AttributeKind::Htp && l.default == Value::Level(0.0))
                    else {
                        continue;
                    };
                    let has = |i: Item| stored.iter().any(|s| s.0 == i && s.1 == name.as_str());
                    let virtual_dimmer =
                        name == DIMMER && item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c));
                    if virtual_dimmer || has(item) || has(Item::fixture(item.fixture)) {
                        continue;
                    }
                    match self.loose_shape(id, (fixture, mode, &l), item) {
                        Some((level, cover)) if level > 0.0 || cover > 0.0 => {
                            put(item, l.name, (level, cover));
                            if item.cell.is_none() {
                                whole.push((item, name.as_str()));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        // A cell that speaks for itself is not reached by a shape on its fixture: it falls from 0,
        // unless the shape is on the cell too.
        for (item, name) in whole {
            let Some((_, mode)) = self.lamp(item.fixture) else {
                continue;
            };
            let real = |c| mode.cell(c).and_then(|x| x.attribute(name)).is_some();
            for (cell, _) in self.cells(item.fixture).filter(|x| real(x.1)) {
                let mine = entries.get(&cell).is_some_and(|a| a.contains_key(name));
                if !mine && !stored.iter().any(|s| s.0 == cell && s.1 == name) {
                    let entry = (Value::Level(0.0), Value::Level(0.0));
                    (entries.entry(cell).or_default()).insert(name.to_string(), entry);
                }
            }
        }
        for (item, name) in dark {
            if let Some(attributes) = entries.get_mut(&Item::fixture(item.fixture)) {
                if attributes.contains_key(name) {
                    let to = Value::Level(0.0);
                    (entries.entry(item).or_default()).insert(name.to_string(), (to, to));
                }
            }
        }
        let mut cells = BTreeMap::new();
        for (&item, attributes) in &entries {
            let Some((from, _)) = (attributes.get(DIMMER)).filter(|_| item.cell.is_none()) else {
                continue;
            };
            let Some((fixture, mode)) = self.lamp(item.fixture) else {
                continue;
            };
            if mode.cells.is_empty() {
                continue;
            }
            // The master's light as it is on stage: a fall level may stand above it, under a cover.
            let Some(dimmer) = mode.logical(DIMMER) else {
                continue;
            };
            let level = from.level().min(self.stage(fixture, mode, &dimmer, None));
            if level <= 0.0 {
                continue;
            }
            for (cell, c) in self.cells(item.fixture) {
                if let Some(limit) = self.cell_limit(fixture, mode, c, level, None) {
                    cells.insert(cell, limit);
                }
            }
        }
        Some(Release {
            start: None,
            duration,
            entries,
            under: BTreeMap::new(),
            cells,
        })
    }

    /// FX-108: whether something that stays gives a virtual cell Dimmer a value or a shape: the hand, a zone, or a
    /// playback that does not go, with a level or an effect that is no dip.
    fn stays_on(&self, fixture: &Fixture, mode: &Mode, l: &LogicalAttribute, c: u16) -> bool {
        let item = Item::cell(fixture.id, c);
        let stage = self.engine.stage();
        if stage.stored_item(item, DIMMER).is_some()
            || stage.located_value(item, DIMMER).is_some()
            || stage.clearing(item, DIMMER).is_some()
            || (stage.effects.iter())
                .any(|e| e.members.contains(&item) && e.attributes.iter().any(|a| a == DIMMER))
            || self.engine.zone_live.cells().any(|i| i == item)
        {
            return true;
        }
        let going = self.effects.only.unwrap_or_default();
        let sources = MergeSources {
            swop_owner: None,
            ..self.sources
        };
        let goes = |p| going.contains(&p);
        let at = (Some(c), &goes as &Excluded, Parts::Levels);
        if merge_attribute(&sources, fixture, mode, l, self.now, at, None).is_some() {
            return true;
        }
        self.engine.cue_fx.iter().any(|(id, fx)| {
            !going.contains(id)
                && (self.engine.states.get(id)).is_some_and(|s| s.activated.is_some())
                && fx.runs.iter().any(|r| {
                    r.index(item, DIMMER).is_some()
                        && !is_dip(&self.engine.palettes, &r.entry, r.htp_only)
                })
        })
    }

    /// The level that what goes gives a virtual cell Dimmer.
    fn level_that_goes(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        l: &LogicalAttribute,
        c: u16,
    ) -> Option<f32> {
        let going = self.effects.only.unwrap_or_default();
        let stays = |p| !going.contains(&p);
        let at = (Some(c), &stays as &Excluded, Parts::Levels);
        merge_attribute(&self.sources, fixture, mode, l, self.now, at, None)
            .map(|c| c.value.level())
    }

    /// Whether something that goes acts on a virtual cell Dimmer: a level, an effect or a dip.
    fn goes_on(&self, fixture: &Fixture, mode: &Mode, l: &LogicalAttribute, c: u16) -> bool {
        let item = Item::cell(fixture.id, c);
        let going = self.effects.only.unwrap_or_default();
        self.level_that_goes(fixture, mode, l, c).is_some()
            || going.iter().any(|id| {
                (self.engine.cue_fx.get(id))
                    .is_some_and(|fx| fx.all().any(|r| r.index(item, DIMMER).is_some()))
            })
    }

    /// FX-108: the limit of a cell under a master that falls from `level`, `None` when nothing but the
    /// master goes there or something that stays speaks for it (see [`Release::cells`]). `old`: the limit a running fall
    /// has there, which starts anew from the light on stage, unless who stands there would not be seen.
    fn cell_limit(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        c: u16,
        level: f32,
        old: Option<CellLimit>,
    ) -> Option<CellLimit> {
        if !mode.virtual_cell_dimmer(c) {
            return None;
        }
        let l = mode.cell_attributes(c).find(|l| l.name == DIMMER)?;
        let stays = self.stays_on(fixture, mode, &l, c);
        // Beside something that stays a running limit takes over only the level that goes.
        let share = match (stays, old) {
            (false, _) => None,
            (true, None) => return None,
            (true, Some(_)) => match self.level_that_goes(fixture, mode, &l, c) {
                Some(v) => Some(v),
                None => return old,
            },
        };
        let item = Item::cell(fixture.id, c);
        let merge = |parts, exclude: &Excluded, above| {
            let at = (Some(c), exclude, parts);
            let sources = MergeSources {
                above,
                ..self.sources
            };
            merge_attribute(&sources, fixture, mode, &l, self.now, at, None)
        };
        let merged = merge(Parts::All, &|_| false, [0.0; 5]);
        let base = merged.map_or(l.default, |c| c.value);
        // The factor as it is on stage, with the limits that running falls already put on the cell.
        let (sources, groups) = (&self.sources, &BTreeMap::new());
        let masters = GroupMasters {
            sources,
            groups,
            any: false,
        };
        let highlight = Highlight {
            on: false,
            targets: Vec::new(),
            others: Vec::new(),
            lowlight: 0.0,
        };
        let zones = ZoneLive::default();
        let pass = Pass {
            sources: &self.sources,
            masters: &masters,
            highlight: &highlight,
            effects: &self.effects,
            zones: &zones,
            grand_master: 1.0,
            dbo: false,
            now: self.now,
        };
        let round = effect::round_factor(mode.pan_degrees, mode.tilt_degrees);
        // `hold` only passes the master on, so it is worked out after, where a fall limits a cell.
        let hold = pass.hold(fixture, mode, round, 0.0).and_then(|h| {
            let dimmer = mode.logical(DIMMER)?;
            let master = self.stage(fixture, mode, &dimmer, None);
            Some(Hold { master, ..h })
        });
        let on_cell = std::cell::Cell::new(false);
        let as_is = |u: UnderDips| {
            if old.is_some() {
                on_cell.set((u.standing)().is_some());
            }
            // What this fall gave the cell itself (held, or by its value), but no more than the light on stage.
            hold.as_ref().map_or(u.value, |h| {
                let light = pass.under_fall(h, item, &u) * h.master;
                let own = old
                    .map_or(0.0, |o| o.light)
                    .max(level * share.unwrap_or(u.value));
                (own.min(light) / level.max(f32::MIN_POSITIVE)).min(1.0)
            })
        };
        let v = with_effect(
            &self.effects,
            item,
            (l.name, l.group, true, true),
            (base, merged),
            1.0,
            self.now,
            (None, Some(&as_is), &Default::default()),
            (&merge, &|s| {
                resolve_stored(self.effects.palettes, item, fixture, mode, l.name, s)
            }),
        );
        let s = v.unwrap_or(base).level();
        if let Some(old) = old {
            // Nothing stands: a dip or an effect that goes gives a held cell no light.
            if !on_cell.get() {
                return Some(old);
            }
        } else if s >= 1.0 - 1e-5 && merged.is_none() && !self.goes_on(fixture, mode, &l, c) {
            // Nothing made it anything but full: it stays there while the master falls.
            return None;
        }
        Some(CellLimit {
            light: level * s,
            most: level * s,
            from: s,
            // A limit that starts anew stays at `s`: with the released levels rising it would leave the light on stage.
            steady: old.is_some() || (s - base.level()).abs() > 1e-5,
        })
    }

    /// FX-108: the falls already running start anew where that is lower than where they are, and end when they
    /// would have: (playback, place in its falls, the fall as it is now).
    // ponytail: a merge per level of every running fall and cell at each release; keep the falls' inputs if a
    // timeline jump over many cells ever shows it.
    fn lowered(&self) -> Vec<(PlaybackId, usize, Release)> {
        let mut out = Vec::new();
        for (&id, state) in &self.engine.states {
            for (n, fall) in state.falls.iter().enumerate() {
                if let Some(new) = self.lower(fall) {
                    out.push((id, n, new));
                }
            }
        }
        out
    }

    fn lower(&self, fall: &Release) -> Option<Release> {
        let progress = fall.progress(self.now);
        if progress >= 1.0 {
            return None;
        }
        let left = 1.0 - progress;
        // Below this the difference is rounding.
        let lower = |new: f32, old: f32| new < old - 1e-5;
        let mut out: Option<Release> = None;
        let mut put = |item: Item, name: &str, level: f32| {
            // The cover stays what it was; a cell that gets an entry here had its fixture's.
            let was = [item, Item::fixture(item.fixture)]
                .iter()
                .find_map(|i| fall.entries.get(i)?.get(name));
            let cover = was.map_or(Value::Level(0.0), |e| e.1);
            let entry = (Value::Level(level / left), cover);
            let new = out.get_or_insert_with(|| fall.clone());
            (new.entries.entry(item).or_default()).insert(name.to_string(), entry);
        };
        let mut cells = Vec::new();
        for (&item, attributes) in &fall.entries {
            let Some((fixture, mode)) = self.lamp(item.fixture) else {
                continue;
            };
            if self.plain && mode.cells.is_empty() {
                continue;
            }
            let mut dimmer = None;
            for (name, (from, _)) in attributes {
                let Some(l) = mode
                    .item_logical(item.cell, name)
                    .filter(|l| l.kind == AttributeKind::Htp)
                else {
                    continue;
                };
                if name == DIMMER && item.cell.is_some_and(|c| mode.virtual_cell_dimmer(c)) {
                    continue;
                }
                let v = from.level() * left;
                let now_shown =
                    |item: Item, l: &LogicalAttribute| self.stack(item, l, v, mode).min(v);
                let mut new = now_shown(item, &l);
                if lower(new, v) {
                    put(item, name, new);
                } else {
                    new = v;
                }
                if name == DIMMER {
                    dimmer = Some(new);
                }
                if item.cell.is_some() || mode.cells.is_empty() {
                    continue;
                }
                for (cell, c) in self.cells(item.fixture) {
                    let real = mode.cell(c).and_then(|x| x.attribute(name)).is_some();
                    let own = (fall.entries.get(&cell)).is_some_and(|a| a.contains_key(name));
                    let Some(l) = (mode.cell_attributes(c))
                        .find(|l| l.name == name && l.kind == AttributeKind::Htp)
                        .filter(|_| real && !own)
                    else {
                        continue;
                    };
                    let of_cell = now_shown(cell, &l);
                    if (of_cell - new).abs() > 1e-5 {
                        put(cell, name, of_cell);
                    }
                }
            }
            if item.cell.is_some() || !attributes.contains_key(DIMMER) || mode.cells.is_empty() {
                continue;
            }
            // A release that acts on a cell judges the running falls too, also a limit there is.
            let Some(level) = dimmer else {
                continue;
            };
            for (cell, c) in self.cells(item.fixture) {
                let acts = (mode.cell_attributes(c))
                    .find(|l| l.name == DIMMER)
                    .filter(|_| mode.virtual_cell_dimmer(c))
                    .is_some_and(|l| self.goes_on(fixture, mode, &l, c));
                if !acts {
                    continue;
                }
                let old = fall.cells.get(&cell).copied();
                // A limit that would give the same light stays as it is: judging it again changes nothing.
                let same = |new: &CellLimit| {
                    old.is_some_and(|o| {
                        (o.light - new.light).abs() < 1e-5 && (o.from - new.from).abs() < 1e-5
                    })
                };
                if let Some(limit) =
                    (self.cell_limit(fixture, mode, c, level, old)).filter(|l| !same(l))
                {
                    cells.push((cell, limit));
                }
            }
        }
        if !cells.is_empty() {
            (out.get_or_insert_with(|| fall.clone()).cells).extend(cells);
        }
        out
    }
}

/// `value` with the effect stack of `effects` on a Htp attribute.
fn stacked(
    effects: &EffectSources,
    (fixture, mode, l): (&Fixture, &Mode, &LogicalAttribute),
    item: Item,
    value: f32,
    now: Timestamp,
) -> f32 {
    let of = StackOf {
        item,
        attribute: l.name,
        group: l.group,
        htp: true,
        merged: None,
    };
    let bottom = stack_bottom(effects, of);
    let at = (Value::Level(value), 1.0, now);
    let resolve = |s| resolve_stored(effects.palettes, item, fixture, mode, l.name, s);
    stack_up(effects, of, &bottom, at, &resolve).map_or(value, |v| v.level())
}

/// ENG-30: what [`Engine::judge_falls`] found for one attribute of an item: the covers of its falls as if no
/// Swop were held and as they are, and what the dips make of a new fade of the hand.
struct Judged {
    item: Item,
    name: String,
    open: [f32; 5],
    lit: [f32; 5],
    dip: f32,
}

/// FX-108: for `limit_cells`: the cell and the priority of a fall of its master, which fall, its level now with the
/// factor of the cell where that stays, and the most light it may give.
type CellLight = (
    (Item, Reverse<Priority>),
    (PlaybackId, usize),
    (f32, Option<f32>),
    f32,
);

/// FX-108: a master Dimmer that falls, as [`Pass::hold`] finds it.
struct Hold {
    master: f32,
    /// The master without the falls; where they outrank it, only what an HTP group master or a timed Clear gives.
    standing: f32,
    without_rank: Option<Priority>,
    /// What the running effects and the Scale masters make of the falls, and the most the masters let through.
    scale: f32,
    ceiling: f32,
}

/// FX-108: the released level of a cell's virtual Dimmer, on its way to full: of the falls the highest priority, then
/// the highest level. `over`: also those that end this tick, which the merge counts where nothing stands on the cell.
fn released_cell(
    playbacks: &BTreeMap<PlaybackId, Playback>,
    states: &BTreeMap<PlaybackId, PlaybackState>,
    cell: Item,
    (now, over): (Timestamp, bool),
) -> Option<(Priority, f32)> {
    (states.iter())
        .flat_map(|(id, state)| {
            let priority = (playbacks.get(id)).map_or(Priority::Normal, |p| p.priority);
            state.falls.iter().filter_map(move |fall| {
                let (from, _) = fall.entries.get(&cell)?.get(DIMMER)?;
                let level = from.lerp(Value::Level(1.0), fall.progress(now)).level();
                (over || !fall.finished(now)).then_some((priority, level))
            })
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
}

/// ENG-25: what the value of one attribute needs, for the tick and for `explain` alike, so the
/// two cannot drift apart.
#[derive(Clone, Copy)]
struct Pass<'a> {
    sources: &'a MergeSources<'a>,
    masters: &'a GroupMasters<'a>,
    highlight: &'a Highlight,
    effects: &'a EffectSources<'a>,
    /// ZON-10: the zones' composites of this tick.
    zones: &'a ZoneLive,
    grand_master: f32,
    dbo: bool,
    now: Timestamp,
}

/// What a dip did to one attribute, out of [`with_effect`].
#[derive(Clone, Copy, Default)]
struct Dipped {
    /// FX-109: the level under the dips (Move In Dark).
    level: f32,
    /// FX-110: the playback of the lowest factor that took light away, with that factor.
    by: Option<(PlaybackId, f32)>,
    /// FX-108: the priority of what gave the value under the stack; `None`: nobody proposes it.
    rank: Option<Priority>,
    /// ENG-29: the covers of the shapes, per priority.
    covers: [f32; 5],
    /// The same without the shapes a Swop holds still.
    lit: [f32; 5],
}

/// What the tick takes from one attribute.
struct Out {
    value: Value,
    /// LTP: the merged value `held` keeps (ENG-18).
    held: Option<Value>,
    /// HTP: the level after the group masters, before the Grand Master (GRM-10).
    after_masters: Option<f32>,
    /// FX-109: a dip acted on a level that the masters leave above 0 (Move In Dark).
    dipped_lit: bool,
    /// FX-108: `Dipped::rank`.
    rank: Option<Priority>,
    /// ENG-29: the covers to keep, of an attribute whose cover is not always 1.
    covers: Option<[f32; 5]>,
    /// ENG-30: the covers of the falls alone, as if no Swop were held.
    fell: [f32; 5],
    /// The same as it is, a Swop's silencing counted: for a fall of the programmer.
    fell_lit: [f32; 5],
}

impl Pass<'_> {
    /// ENG-29, 30: per priority the widest cover of one attribute and that of its falls alone, as if no Swop
    /// were held.
    fn covers(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        l: &LogicalAttribute,
        cell: Option<u16>,
        merged: Option<Candidate>,
        shapes: [f32; 5],
    ) -> ([f32; 5], [f32; 5]) {
        // A fall under a shape covers by what that shape covers too.
        let shaped = shapes.iter().any(|c| *c > 0.0)
            && merged.is_some_and(|c| c.light.fell.iter().any(|f| *f > 0.0));
        let seen = if self.sources.swop_owner.is_none() && !shaped {
            merged
        } else {
            let open = MergeSources {
                swop_owner: None,
                above: shapes,
                ..*self.sources
            };
            let at = (cell, &(|_| false) as &Excluded, Parts::All);
            merge_attribute(&open, fixture, mode, l, self.now, at, None)
        };
        let light = seen.map_or_else(Light::default, |c| c.light);
        (widest(light.covers(), shapes), light.fell)
    }

    /// One logical attribute of a fixture: merge, Highlight, effect, masters, Grand Master. With a
    /// `trace` it also says how (ENG-25); the tick passes `None` and allocates nothing for it.
    fn fixture_value(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        l: &LogicalAttribute,
        round: f32,
        held: &BTreeMap<String, Value>,
        mut trace: Option<&mut Trace>,
    ) -> Out {
        let item = Item::fixture(fixture.id);
        let others = trace.as_deref_mut().map(|t| &mut t.others);
        let merged = merge_attribute(
            self.sources,
            fixture,
            mode,
            l,
            self.now,
            (None, &|_| false, Parts::All),
            others,
        );
        // PRG-26 (ENG-14): Highlight replaces the merged value, never the held one.
        let lit = self.highlight.value(item, mode, l);
        // ENG-14: the programmer effect sits on the base value, before the masters.
        let effected = std::cell::Cell::new(false);
        let dipped = std::cell::Cell::new(Dipped::default());
        let fx = |base: Value| {
            let htp = l.kind == AttributeKind::Htp;
            let v = with_effect(
                self.effects,
                item,
                (l.name, l.group, htp, l.default != Value::Level(0.0)),
                (base, merged),
                round,
                self.now,
                (None, None, &dipped),
                (
                    &|parts, exclude, above| {
                        let sources = MergeSources {
                            above,
                            ..*self.sources
                        };
                        let at = (None, exclude, parts);
                        merge_attribute(&sources, fixture, mode, l, self.now, at, None)
                    },
                    // FX-69, PAL-11: a step's palette reference, for this member and attribute.
                    &|s| resolve_stored(self.effects.palettes, item, fixture, mode, l.name, s),
                ),
            );
            effected.set(v.is_some());
            // ZON-10: a zone sits on the value after the effect, before the masters.
            self.zones
                .apply(item, l.name, v.unwrap_or(base), self.sources.programmer)
        };
        let winner = merged.map(|c| c.value);
        // ENG-07: an HTP attribute nobody proposes is 0; LTP holds its last value (LIB-03).
        let held_or_default = held.get(l.name).copied().unwrap_or(l.default);
        let mut out = match (winner, l.kind) {
            (Some(v), AttributeKind::Ltp) => Out {
                value: lit.unwrap_or_else(|| fx(v)),
                held: Some(v),
                after_masters: None,
                dipped_lit: false,
                rank: None,
                covers: None,
                fell: [0.0; 5],
                fell_lit: [0.0; 5],
            },
            (winner, AttributeKind::Htp) => {
                // ENG-07: nobody proposing is 0. GRM-06: the group masters, then the GM.
                let base = lit.unwrap_or_else(|| fx(winner.unwrap_or(Value::Level(0.0))));
                let v = self.masters.apply(fixture.id, base);
                Out {
                    value: v.scaled(self.grand_master()),
                    held: None,
                    after_masters: Some(v.level()),
                    dipped_lit: (self.masters)
                        .apply(fixture.id, Value::Level(dipped.get().level))
                        .level()
                        > 0.0,
                    rank: dipped.get().rank,
                    covers: None,
                    fell: [0.0; 5],
                    fell_lit: [0.0; 5],
                }
            }
            (None, AttributeKind::Ltp) => Out {
                value: lit.unwrap_or_else(|| fx(held_or_default)),
                held: None,
                after_masters: None,
                dipped_lit: false,
                rank: None,
                covers: None,
                fell: [0.0; 5],
                fell_lit: [0.0; 5],
            },
        };
        if l.kind == AttributeKind::Htp && l.default == Value::Level(0.0) {
            let (covers, fell) = self.covers(fixture, mode, l, None, merged, dipped.get().covers);
            (out.covers, out.fell) = (Some(covers), fell);
            out.fell_lit = merged.map_or([0.0; 5], |c| c.light.fell);
        }
        if let Some(t) = trace {
            t.winner = merged;
            t.unproposed = Some(match l.kind {
                AttributeKind::Htp => Value::Level(0.0),
                AttributeKind::Ltp => held_or_default,
            });
            let htp = l.kind == AttributeKind::Htp;
            let effect = (dipped.get().by, effected.get());
            self.modifiers(t, fixture.id, mode, l, lit.is_some(), effect, htp);
        }
        out
    }

    /// PRG-51: one attribute of a cell, merged on its own. FX-82: a map's effect sits on it as
    /// on a fixture's; the virtual cell Dimmer takes it too, but no masters.
    #[allow(clippy::too_many_arguments)]
    fn cell_value(
        &self,
        fixture: &Fixture,
        mode: &Mode,
        l: &LogicalAttribute,
        c: u16,
        held: &BTreeMap<Item, BTreeMap<String, Value>>,
        hold: Option<&Hold>,
        mut trace: Option<&mut Trace>,
    ) -> Out {
        let item = Item::cell(fixture.id, c);
        let virtual_dimmer = l.name == DIMMER && mode.virtual_cell_dimmer(c);
        let others = trace.as_deref_mut().map(|t| &mut t.others);
        let merged = merge_attribute(
            self.sources,
            fixture,
            mode,
            l,
            self.now,
            (Some(c), &|_| false, Parts::All),
            others,
        );
        // A fixture's highlight counts for every cell but its own virtual Dimmer.
        let lit = self.highlight.value(item, mode, l).or_else(|| {
            let fixture_l = mode.logical(l.name).filter(|_| !virtual_dimmer)?;
            self.highlight
                .value(Item::fixture(fixture.id), mode, &fixture_l)
        });
        let winner = merged.map(|c| c.value);
        let held_or_default = held_value(held, item, l.name).unwrap_or(l.default);
        let effected = std::cell::Cell::new(false);
        let dipped = std::cell::Cell::new(Dipped::default());
        // FX-108: see `under_fall`.
        let held_down = |u: UnderDips| hold.map_or(u.value, |h| self.under_fall(h, item, &u));
        let virtual_cell: VirtualCell =
            virtual_dimmer.then_some(&held_down as &dyn Fn(UnderDips) -> f32);
        let fx = |base: Value| {
            let htp = l.kind == AttributeKind::Htp;
            let v = with_effect(
                self.effects,
                item,
                (
                    l.name,
                    l.group,
                    htp,
                    virtual_dimmer || l.default != Value::Level(0.0),
                ),
                (base, merged),
                1.0,
                self.now,
                (also_dipped(mode, item, l.name), virtual_cell, &dipped),
                (
                    &|parts, exclude, above| {
                        let sources = MergeSources {
                            above,
                            ..*self.sources
                        };
                        let at = (Some(c), exclude, parts);
                        merge_attribute(&sources, fixture, mode, l, self.now, at, None)
                    },
                    &|s| resolve_stored(self.effects.palettes, item, fixture, mode, l.name, s),
                ),
            );
            effected.set(v.is_some());
            // ZON-10: a zone sits on the value after the effect, before the masters.
            self.zones
                .apply(item, l.name, v.unwrap_or(base), self.sources.programmer)
        };
        let (value, held, unproposed, masters) = match (winner, l.kind) {
            (Some(v), AttributeKind::Ltp) => (
                lit.unwrap_or_else(|| fx(v)),
                Some(v),
                held_or_default,
                false,
            ),
            // The virtual cell Dimmer is no master: no group masters, no Grand Master (they
            // scale the master Dimmer), and full while nobody proposes.
            (winner, AttributeKind::Htp) if virtual_dimmer => {
                let value = lit.unwrap_or_else(|| fx(winner.unwrap_or(l.default)));
                (value, None, l.default, false)
            }
            (winner, AttributeKind::Htp) => {
                let base = lit.unwrap_or_else(|| fx(winner.unwrap_or(Value::Level(0.0))));
                let value = self.masters.apply(fixture.id, base);
                (
                    value.scaled(self.grand_master()),
                    None,
                    Value::Level(0.0),
                    true,
                )
            }
            (None, AttributeKind::Ltp) => (
                lit.unwrap_or_else(|| fx(held_or_default)),
                None,
                held_or_default,
                false,
            ),
        };
        if let Some(t) = trace {
            t.winner = merged;
            t.unproposed = Some(unproposed);
            self.modifiers(
                t,
                fixture.id,
                mode,
                l,
                lit.is_some(),
                (dipped.get().by, effected.get()),
                masters,
            );
        }
        let covered =
            l.kind == AttributeKind::Htp && !virtual_dimmer && l.default == Value::Level(0.0);
        let kept =
            covered.then(|| self.covers(fixture, mode, l, Some(c), merged, dipped.get().covers));
        Out {
            value,
            held,
            after_masters: None,
            dipped_lit: false,
            rank: None,
            covers: kept.map(|k| k.0),
            fell: kept.map_or([0.0; 5], |k| k.1),
            fell_lit: merged.map_or([0.0; 5], |c| c.light.fell),
        }
    }

    /// FX-108: the unfinished falls of the fixture's master Dimmer: the level now, the fall, its priority.
    fn master_falls(
        &self,
        fixture: FixtureId,
    ) -> impl Iterator<Item = (f32, &Release, Priority)> + '_ {
        let (src, now) = (self.sources, self.now);
        src.states
            .iter()
            .filter(move |(id, _)| src.swop_owner.is_none_or(|owner| owner == **id))
            .flat_map(move |(id, state)| {
                let priority = (src.playbacks.get(id)).map_or(Priority::Normal, |p| p.priority);
                state.falls.iter().filter_map(move |fall| {
                    let (from, _) = fall.entries.get(&Item::fixture(fixture))?.get(DIMMER)?;
                    let level = from.level() * (1.0 - fall.progress(now));
                    (!fall.finished(now)).then_some((level, fall, priority))
                })
            })
    }

    /// FX-108: what the virtual cell Dimmers of a fixture need while its master falls; `None` while it does
    /// not, or no fall limits a cell. `master` is the master Dimmer's level as this tick has it, before the Grand
    /// Master.
    fn hold(&self, fixture: &Fixture, mode: &Mode, round: f32, master: f32) -> Option<Hold> {
        if fixture.frozen_value(DIMMER, None).is_some()
            || !(self.master_falls(fixture.id)).any(|f| !f.1.cells.is_empty())
        {
            return None;
        }
        let without = MergeSources {
            above: [0.0; 5],
            no_falls: true,
            ..*self.sources
        };
        let pass = Pass {
            sources: &without,
            ..*self
        };
        let l = mode.logical(DIMMER)?;
        let out = pass.fixture_value(fixture, mode, &l, round, &BTreeMap::new(), None);
        // ENG-03: a fall below what stands does not count.
        let (top, rank) = (self.master_falls(fixture.id))
            .filter(|f| out.rank.is_none_or(|p| f.2 >= p))
            .map(|(level, _, priority)| (level, priority))
            .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))?;
        let standing = match out.rank {
            // GRM-06: an HTP master stands whatever the priorities below it.
            Some(p) if p < rank => (self.masters).apply(fixture.id, Value::Level(0.0)).level(),
            _ => out.after_masters.unwrap_or(0.0),
        };
        // GRM-06: the falls through the effects and the group masters, like what stands.
        let item = Item::fixture(fixture.id);
        let through = |v| stacked(self.effects, (fixture, mode, &l), item, v, self.now);
        // ENG-10: a value that a timed Clear fades out has no rank here: it counts by its level alone.
        let clearing = (self.sources.programmer.clearing(item, DIMMER))
            .filter(|_| out.rank.max(Some(rank)) <= Some(Priority::Programmer))
            .map_or(0.0, |fade| {
                let v = through(fade.at(Value::Level(0.0), self.now).level());
                (self.masters.apply(fixture.id, Value::Level(v)).level()).min(master)
            });
        let v = through(top);
        let scale = if top > 0.0 { v / top } else { 0.0 };
        Some(Hold {
            master,
            standing: standing.max(clearing),
            without_rank: out.rank,
            scale: scale * self.masters.scale(fixture.id),
            ceiling: self.masters.apply(fixture.id, Value::Level(1.0)).level(),
        })
    }

    /// FX-108: a virtual cell Dimmer that a fall of its master limits, from its value as it is now: the light of
    /// the cell is the higher of what stands (the master without the falls, times that value) and what falls.
    /// A value that a timed Clear fades out counts beside the limit (ENG-10).
    fn under_fall(&self, hold: &Hold, item: Item, under: &UnderDips) -> f32 {
        let limited = (self.master_falls(item.fixture)).any(|f| f.1.cells.contains_key(&item));
        if !limited || hold.master <= 0.0 {
            return under.value;
        }
        let src = self.sources;
        let on_cell = (under.standing)();
        // ENG-10: the clearing value, by its level alone; not under a higher priority.
        let clear = (src.programmer.clearing(item, DIMMER))
            .filter(|_| on_cell.is_none_or(|c| c.0 <= Priority::Programmer))
            .map(|fade| (fade.at(Value::Level(0.0), self.now).level()).min(under.value));
        let released =
            released_cell(src.playbacks, src.states, item, (self.now, false)).map(|r| r.0);
        let falling = (self.master_falls(item.fixture))
            .filter(|f| hold.without_rank.is_none_or(|p| f.2 >= p))
            .map(|(level, fall, _)| {
                // A light as the masters pass it: under a Limit the cell's factor counts, not the fall above it.
                let out = |light: f32, factor: f32| {
                    let now = light / level.max(f32::MIN_POSITIVE);
                    ((light * hold.scale).min(hold.ceiling * factor)).min(hold.master * now)
                };
                let live = |v: f32| out(level * v, v);
                let Some(limit) = fall.cells.get(&item) else {
                    return live(under.value);
                };
                let held = out(limit.light, limit.from);
                let light = match on_cell {
                    None => held,
                    // ENG-01, 03: who stands on the cell against the level of the cell that falls.
                    Some((p, v)) => match released.cmp(&Some(p)) {
                        Ordering::Greater => held,
                        Ordering::Equal => held.max(live(v)),
                        Ordering::Less => live(v),
                    },
                };
                clear.map_or(light, |c| light.max(live(c)))
            })
            .fold(0.0, f32::max);
        ((hold.standing * under.value).max(falling) / hold.master).clamp(0.0, 1.0)
    }

    /// PBK-30: DBO is a Grand Master of 0 for the HTP output, whoever proposes it.
    fn grand_master(&self) -> f32 {
        if self.dbo {
            0.0
        } else {
            self.grand_master
        }
    }

    /// ENG-25: what changed the merged value, in the order it is applied.
    #[allow(clippy::too_many_arguments)]
    fn modifiers(
        &self,
        t: &mut Trace,
        fixture: FixtureId,
        mode: &Mode,
        l: &LogicalAttribute,
        highlighted: bool,
        (dip, effected): (Option<(PlaybackId, f32)>, bool),
        masters: bool,
    ) {
        if t.winner.is_some_and(|c| c.via.located) {
            t.modifiers.push(Modifier::Locate);
        }
        if highlighted {
            t.modifiers.push(Modifier::Highlight);
        }
        if let Some((playback, factor)) = dip {
            t.modifiers.push(Modifier::Dip { playback, factor });
        }
        if effected {
            t.modifiers.push(Modifier::Effect);
        }
        if masters {
            self.masters.describe(fixture, &mut t.modifiers);
            if self.dbo {
                t.modifiers.push(Modifier::Dbo);
            } else if self.grand_master < 1.0 {
                t.modifiers.push(Modifier::GrandMaster(self.grand_master));
            }
        }
        if mode.automix && (l.emitter || l.is_colour()) {
            t.modifiers.push(Modifier::AutoMix);
        }
    }
}

/// What the effect layer reads while a tick merges (ENG-14, 15).
#[derive(Clone, Copy)]
struct EffectSources<'a> {
    programmer: &'a [effect::Entry],
    live: &'a BTreeMap<EntryId, EffectLive>,
    programmer_activated: u64,
    palettes: &'a BTreeMap<PaletteId, Palette>,
    playbacks: &'a BTreeMap<PlaybackId, Playback>,
    states: &'a BTreeMap<PlaybackId, PlaybackState>,
    cue_fx: &'a BTreeMap<PlaybackId, CueFx>,
    /// FX-47: the playback whose Swop is held, and what that stops.
    swop_owner: Option<PlaybackId>,
    swop_shapes: SwopShapes,
    /// FX-54, 55: the factor of each size master, 1 where there is none.
    size_factors: [f32; 4],
    /// FX-108: when set, the stack applies the layers of these playbacks only (never the programmer); which
    /// layer ends it is still judged over all of them.
    only: Option<&'a [PlaybackId]>,
    /// FX-108: at a release between two ticks: a mask activated after this was not on stage yet.
    on_stage: Option<u64>,
}

impl EffectSources<'_> {
    /// FX-55: the factor of a size source; `Own` and a missing master count as 1.
    fn size_factor(&self, source: effect::SizeSource) -> f32 {
        match source {
            effect::SizeSource::Own => 1.0,
            effect::SizeSource::Size(n) => usize::from(n)
                .checked_sub(1)
                .and_then(|i| self.size_factors.get(i))
                .copied()
                .unwrap_or(1.0),
        }
    }

    /// FX-48: does the current cue of playback `id` hold a value or an effect entry for `fixture`?
    fn holds(&self, id: PlaybackId, fixture: FixtureId) -> bool {
        let (Some(p), Some(s)) = (self.playbacks.get(&id), self.states.get(&id)) else {
            return false;
        };
        let values = if is_list(p) {
            s.run.holds(fixture)
        } else {
            p.values()
                .is_some_and(|v| v.keys().any(|i| i.fixture == fixture))
        };
        values
            || self.cue_fx.get(&id).is_some_and(|fx| {
                fx.runs
                    .iter()
                    .any(|r| r.entry.members.iter().any(|m| m.fixture == fixture))
            })
    }
}

/// One playback in the stack of an attribute (FX-62), with the size its master gives it (FX-46).
#[derive(Clone, Copy)]
struct PlaybackLayer<'a> {
    id: PlaybackId,
    priority: Priority,
    activated: u64,
    fx: &'a CueFx,
    m: f32,
    size: ShapeSizeSource,
}

/// A source of effects in the stack of one attribute (FX-62).
#[derive(Clone, Copy)]
enum Layer<'a> {
    Programmer,
    Playback(PlaybackLayer<'a>),
}

/// The order of the layers, the top is the largest: priority, activation, then the programmer
/// over a playback, then the lower playback id (ENG-15, ADR-012).
type LayerKey = (Priority, u64, bool, std::cmp::Reverse<PlaybackId>);

/// FX-62: the programmer's entries acting on (item, attribute), with the member's index.
fn programmer_acting<'a>(
    src: &'a EffectSources,
    item: Item,
    attribute: &'a str,
) -> impl Iterator<Item = (usize, &'a effect::Entry, usize)> {
    src.programmer.iter().enumerate().filter_map(move |(n, e)| {
        e.attributes.iter().any(|a| a == attribute).then_some(())?;
        Some((n, e, e.members.iter().position(|m| *m == item)?))
    })
}

/// FX-62: the runs of a cue acting on (item, attribute), with the member's index.
fn runs_acting<'a>(
    fx: &'a CueFx,
    item: Item,
    attribute: &'a str,
) -> impl Iterator<Item = (usize, &'a Run, usize)> {
    (fx.runs.iter().enumerate()).filter_map(move |(n, r)| Some((n, r, r.index(item, attribute)?)))
}

/// The position of the last `Replace` among `acting` (position, stack).
fn last_replace(acting: impl Iterator<Item = (usize, effect::Stack)>) -> Option<usize> {
    acting.fold(None, |last, (n, s)| {
        if s == effect::Stack::Replace {
            Some(n)
        } else {
            last
        }
    })
}

/// The `Add` entries of `acting` above the position `from` (all when there is none).
fn adds_above(acting: impl Iterator<Item = (usize, effect::Stack)>, from: Option<usize>) -> usize {
    acting
        .filter(|(n, s)| *s == effect::Stack::Add && from.is_none_or(|f| *n > f))
        .count()
}

/// FX-63: the playbacks a merge leaves out.
type Excluded<'a> = dyn Fn(PlaybackId) -> bool + 'a;

/// What the stack of one attribute is about: the item, the attribute, whether it is `Htp`.
type Acting<'a> = (Item, &'a str, bool);

/// What a run is on an attribute. FX-63: an absolute run on an `Htp` attribute is a shape of
/// intensity, not a layer of the stack. FX-105: with `Multiply` it is a dip, neither of the two.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Layer,
    Shape,
    Dip,
}

fn ramp_progress(ramp: Option<(Timestamp, f32)>, now: Timestamp) -> f32 {
    ramp.map_or(1.0, |(start, fade)| {
        fade_progress((now - start) as f32, fade)
    })
}

/// An absolute effect that is no dip: a level of its own on its `Htp` attributes.
fn is_level(palettes: &BTreeMap<PaletteId, Palette>, r: &Run) -> bool {
    pointed(palettes, &r.entry).mode == effect::Mode::Absolute
        && !is_dip(palettes, &r.entry, r.htp_only)
}

/// ENG-29: how far a list covers an attribute with the shapes among `runs`; `None`: no shape is there. `stored`: the
/// cover of the level it stores there. `fader`, `m`: what that level and a shape are scaled by.
fn shapes_cover(
    fx: &CueFx,
    (item, attribute): (Item, &str),
    stored: f32,
    (fader, m): (f32, f32),
    now: Timestamp,
) -> Option<f32> {
    let under = |from: f32| fader * stored.max(from);
    let lerp = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let of = (item, attribute);
    // Only an entry that drives nothing but intensity covers.
    let covers = |r: &Run| r.htp_only;
    let ends = (under, fader * stored);
    fx.shown_mix(of, now, ends, (covers, |_, _| m), lerp)
}

/// ENG-29: [`shapes_cover`] of a list's own effects, those of the cell or else of its fixture.
fn own_shapes<'a>(
    fx: Option<&'a CueFx>,
    activated: Option<u64>,
    now: Timestamp,
) -> impl Fn(Item, &str) -> f32 + 'a {
    let fx = fx.filter(|f| activated == Some(f.activated));
    move |item, name| {
        let of = |i| shapes_cover(fx?, (i, name), 0.0, (1.0, 1.0), now);
        (of(item).or_else(|| of(Item::fixture(item.fixture)))).unwrap_or(0.0)
    }
}

fn role(src: &EffectSources, r: &Run, htp: bool) -> Role {
    if !htp || pointed(src.palettes, &r.entry).mode != effect::Mode::Absolute {
        Role::Layer
    } else if is_dip(src.palettes, &r.entry, r.htp_only) {
        Role::Dip
    } else {
        Role::Shape
    }
}

/// FX-105: `Absolute` (its live parameters), its own blend `Multiply`, `Htp` attributes only.
fn is_dip(palettes: &BTreeMap<PaletteId, Palette>, entry: &effect::Entry, htp_only: bool) -> bool {
    htp_only
        && entry.blend == effect::Blend::Multiply
        && pointed(palettes, entry).mode == effect::Mode::Absolute
}

/// FX-106: the fixture item whose dips a cell takes on top of its own: a cell with its own Dimmer
/// channel under no master Dimmer (a master would dip it twice).
fn also_dipped(mode: &Mode, item: Item, attribute: &str) -> Option<Item> {
    let c = item.cell?;
    (attribute == DIMMER
        && !mode.virtual_cell_dimmer(c)
        && mode.attribute(DIMMER).is_none()
        && !mode.has_virtual_dimmer())
    .then_some(Item::fixture(item.fixture))
}

/// FX-105..109: the lowest factor *d* of the dips on the items' `attribute` whose priority is at
/// least `from`, with the playback that has it; `None` when no dip is open there.
fn dip_factor(
    src: &EffectSources,
    (item, also): (Item, Option<Item>),
    (attribute, group): (&str, AttributeGroup),
    (round, now, from): (f32, Timestamp, Option<Priority>),
    resolve: Resolver,
) -> Option<(PlaybackId, f32)> {
    let mut lowest: Option<(PlaybackId, f32)> = None;
    for (id, fx) in src.cue_fx {
        // Before the scan for a mask: most shows hold no dip.
        if !fx.all().any(|r| is_dip(src.palettes, &r.entry, r.htp_only)) {
            continue;
        }
        let (Some(playback), Some(state)) = (src.playbacks.get(id), src.states.get(id)) else {
            continue;
        };
        if from.is_some_and(|p| playback.priority < p) {
            continue;
        }
        let stopped = |activated| stopped(src, *id, activated, (item.fixture, group, true));
        let mut take = |r: &Run, depth: f32| {
            if depth <= 0.0 || role(src, r, true) != Role::Dip {
                return;
            }
            for member in [Some(item), also].into_iter().flatten() {
                let Some(i) = r.index(member, attribute) else {
                    continue;
                };
                let mut p = r.params(src.palettes, now);
                p.size *= src.size_factor(match playback.shape_size_source {
                    ShapeSizeSource::Size(n) => effect::SizeSource::Size(n),
                    ShapeSizeSource::Entry => p.size_source,
                });
                // 1 − s(1 − w); 1 while the member is not acted on.
                let f = r.entry.at_raw_as(
                    effect::Blend::Multiply,
                    &p,
                    i,
                    clock_of(&r.entry, &r.members, &r.clock, i),
                    attribute,
                    (Value::Level(1.0), round),
                    resolve,
                );
                let d = (1.0 - depth * (1.0 - f.level())).clamp(0.0, 1.0);
                if lowest.is_none_or(|(_, l)| d < l) {
                    lowest = Some((*id, d));
                }
            }
        };
        if state.activated.is_some_and(|a| !stopped(a)) {
            for r in &fx.runs {
                take(r, state.out_master() * r.weight(now));
            }
        }
        for fall in fx.falling.iter().filter(|f| !stopped(f.activated)) {
            take(&fall.run, fall.depth(now));
        }
    }
    lowest
}

/// FX-47, 48: a held Swop or a later playback's Mask Shapes holds this playback's effects on
/// the attribute group of the fixture still.
fn stopped(
    src: &EffectSources,
    id: PlaybackId,
    activated: u64,
    (fixture, group, htp): (FixtureId, AttributeGroup, bool),
) -> bool {
    // FX-47: a held Swop stops the others' shapes (all, or those on Htp attributes).
    if src.swop_owner.is_some_and(|o| o != id) && (src.swop_shapes == SwopShapes::All || htp) {
        return true;
    }
    let Some(priority) = src.playbacks.get(&id).map(|p| p.priority) else {
        return true;
    };
    // FX-48: a later playback of the same or higher priority holds this group still.
    // ponytail: O(playbacks) per candidate; index the maskers per tick if needed.
    src.playbacks.iter().any(|(pid, p)| {
        *pid != id
            && p.mask_shapes.contains(&group)
            && p.priority >= priority
            && (src.states.get(pid))
                .and_then(|s| s.activated)
                // ponytail: a masker released and fired again within the same tick was on stage
                // but is not counted.
                .is_some_and(|a| a > activated && src.on_stage.is_none_or(|last| a <= last))
            && src.holds(*pid, fixture)
    })
}

/// A playback as a layer of the stack, `None` when it takes no part here.
fn layer_of<'a>(
    src: &EffectSources<'a>,
    id: PlaybackId,
    fx: &'a CueFx,
    (item, group, htp): (Item, AttributeGroup, bool),
    merged: Option<Candidate>,
) -> Option<PlaybackLayer<'a>> {
    let (playback, state) = (src.playbacks.get(&id)?, src.states.get(&id)?);
    let activated = state.activated?;
    if stopped(src, id, activated, (item.fixture, group, htp)) {
        return None;
    }
    // FX-66: a later source of the same or a higher rank holds this playback's shapes still.
    if !htp
        && playback.shape_behaviour == crate::playback::ShapeBehaviour::Ltp
        && merged.is_some_and(|c| {
            c.priority >= playback.priority
                && c.activated > fx.started
                && c.via.playback.map(|(p, _)| p) != Some(id)
        })
    {
        return None;
    }
    // FX-46: the size the master gives this playback's shapes.
    let m = match playback.shape_size {
        ShapeSize::Fader => state.out_master(),
        ShapeSize::HtpFader if htp => state.out_master(),
        _ => 1.0,
    };
    Some(PlaybackLayer {
        id,
        priority: playback.priority,
        activated,
        fx,
        m,
        size: playback.shape_size_source,
    })
}

impl Layer<'_> {
    fn key(&self, src: &EffectSources) -> LayerKey {
        match self {
            Layer::Programmer => (
                Priority::Programmer,
                src.programmer_activated,
                true,
                std::cmp::Reverse(0),
            ),
            Layer::Playback(l) => (l.priority, l.activated, false, std::cmp::Reverse(l.id)),
        }
    }

    /// Does a `Replace` entry end the stack here (a leaving one does not: it fades out over the
    /// layers below), and how many `Add` entries act above it.
    fn shape(&self, src: &EffectSources, (item, attribute, htp): Acting) -> (bool, usize) {
        match self {
            Layer::Programmer => {
                let acting =
                    || programmer_acting(src, item, attribute).map(|(n, e, _)| (n, e.stack));
                let from = last_replace(acting());
                (from.is_some(), adds_above(acting(), from))
            }
            Layer::Playback(l) => {
                let (mut ends, mut adds) = (false, 0);
                for leaving in [true, false] {
                    let acting = || {
                        runs_acting(l.fx, item, attribute)
                            .filter(move |(_, r, _)| {
                                r.leaving == leaving && role(src, r, htp) == Role::Layer
                            })
                            .map(|(n, r, _)| (n, r.entry.stack))
                    };
                    let from = last_replace(acting());
                    // A leaving `Replace` fades out over the layers below: it ends nothing.
                    ends |= !leaving && from.is_some();
                    adds += adds_above(acting(), from);
                }
                (ends, adds)
            }
        }
    }
}

/// FX-63: the merge without a set of playbacks.
/// The covers are those of the shapes it leaves out ([`MergeSources::above`]).
type Rest<'a> = &'a dyn Fn(Parts, &Excluded, [f32; 5]) -> Option<Candidate>;

/// FX-106: which sources a merge takes. A dip splits it: it dims the levels, not a release fall,
/// and a timed Clear's value only as a playback of Programmer priority or higher would.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Parts {
    All,
    /// The playbacks' levels and the programmer.
    Levels,
    /// PBK-47: the release falls.
    Falls,
    /// ENG-10: the value a timed Clear fades out.
    Clearing,
}
/// FX-69: resolves a stored value for one member and attribute (PAL-11).
type Resolver<'a> = &'a dyn Fn(Stored) -> Value;

/// FX-62: an entry's value on `base`, clamped as it is only without `Add` entries (`raw`: not).
fn entry_value(
    (raw, blend): (bool, effect::Blend),
    e: &effect::Entry,
    (p, i, theta): (&effect::Params, usize, f64),
    (attribute, base, round): (&str, Value, f32),
    resolve: Resolver,
) -> Value {
    if raw {
        e.at_raw_as(blend, p, i, theta, attribute, (base, round), resolve)
    } else {
        e.at_as(blend, p, i, theta, attribute, (base, round), resolve)
    }
}

/// FX-62: the programmer's entries on `x`, from its topmost `Replace` entry up; `None` when none
/// has live state. The fade of a timed Clear (FX-19) is the weight of an entry's step.
fn programmer_layer(
    src: &EffectSources,
    (item, attribute): (Item, &str),
    (x, round, now, raw): (Value, f32, Timestamp, bool),
    resolve: &dyn Fn(Stored) -> Value,
) -> Option<Value> {
    let from = last_replace(programmer_acting(src, item, attribute).map(|(n, e, _)| (n, e.stack)))
        .unwrap_or(0);
    let (mut y, mut acted) = (x, false);
    for (n, entry, i) in programmer_acting(src, item, attribute) {
        let Some(live) = src.live.get(&entry.id).filter(|_| n >= from) else {
            continue;
        };
        let mut p = pointed(src.palettes, entry);
        p.size *= src.size_factor(p.size_source);
        let v = entry_value(
            (raw, entry.blend),
            entry,
            (&p, i, clock_of(entry, &live.members, &live.clock, i)),
            (attribute, y, round),
            resolve,
        );
        y = y.lerp(v, live.fade.as_ref().map_or(1.0, |f| 1.0 - f.progress(now)));
        acted = true;
    }
    acted.then_some(y)
}

/// FX-25, 26, 62: a playback's effects on one attribute on `x`: its topmost `Replace` run (of the
/// cue before and of this one: the first fades out as the second fades in), then the `Add` runs
/// above it, all multiplied by *m*. On an `Htp` attribute an absolute run is a shape of
/// intensity (FX-63, see [`is_shape`]): the walk ignores it, and with `shapes` only those runs
/// count (the topmost, whatever its stack), scaled by *m* like an intensity, without the `Add`
/// runs; `None` when there is none. `base` is the stack's base: a leaving run alone fades out
/// from `x` to its value on `base`, so the layers below do not make it jump.
fn playback_layer(
    src: &EffectSources,
    l: &PlaybackLayer,
    (item, attribute, htp): Acting,
    (x, round, now, raw): (Value, f32, Timestamp, bool),
    (shapes, base): (bool, Value),
    resolve: &dyn Fn(Stored) -> Value,
) -> Option<Value> {
    let run_value = |r: &Run, i: usize, x: Value| {
        let mut p = r.params(src.palettes, now);
        // FX-55, 56: the playback's size source takes the place of the entry's; before FX-25's m.
        p.size *= src.size_factor(match l.size {
            ShapeSizeSource::Size(n) => effect::SizeSource::Size(n),
            ShapeSizeSource::Entry => p.size_source,
        });
        let intensity = shapes && p.mode == effect::Mode::Absolute;
        if !intensity {
            p.size *= l.m;
        }
        // FX-63: a shape takes the place of the level, whatever its blend.
        let blend = if shapes {
            effect::Blend::Over
        } else {
            r.entry.blend
        };
        let v = entry_value(
            (raw, blend),
            &r.entry,
            (&p, i, clock_of(&r.entry, &r.members, &r.clock, i)),
            (attribute, x, round),
            resolve,
        );
        if intensity {
            v.scaled(l.m)
        } else {
            v
        }
    };
    // A shape takes the place of the level whatever its stack.
    if shapes {
        let value = |r, i| run_value(r, i, x);
        let of = (item, attribute);
        let by = (|_: &Run| true, value);
        return (l.fx).shown_mix(of, now, (|_| x, x), by, Value::lerp);
    }
    let acting = |leaving: bool| {
        runs_acting(l.fx, item, attribute)
            .filter(move |(_, r, _)| r.leaving == leaving && role(src, r, htp) == Role::Layer)
            // One that is out here may still show as a shape on another attribute.
            .filter(move |(_, r, _)| !leaving || r.weight(now) > 0.0)
    };
    let bottom_of =
        |leaving: bool| last_replace(acting(leaving).map(|(n, r, _)| (n, r.entry.stack)));
    let (leaving_bottom, coming_bottom) = (bottom_of(true), bottom_of(false));
    let bottom = |n: Option<usize>, on: Value| {
        let r = l.fx.runs.get(n?)?;
        Some((run_value(r, r.index(item, attribute)?, on), r.weight(now)))
    };
    // A leaving bottom alone fades out from `x` to its value on the stack's `base`.
    let mut y = match (bottom(leaving_bottom, base), bottom(coming_bottom, x)) {
        (None, None) => x,
        (Some((a, w)), None) | (None, Some((a, w))) => x.lerp(a, w),
        (Some((a, _)), Some((b, w))) => a.lerp(b, w),
    };
    // The `Add` runs above each group's bottom, the cue before first.
    for (leaving, from) in [(true, leaving_bottom), (false, coming_bottom)] {
        for (n, r, i) in acting(leaving) {
            if r.entry.stack == effect::Stack::Add && from.is_none_or(|f| n > f) {
                y = y.lerp(run_value(r, i, y), r.weight(now));
            }
        }
    }
    Some(y)
}

/// Keep `layer` in `found` when its key lies strictly between `lo` and `hi` and beats the one held
/// (the largest when `top`, else the smallest).
fn offer_layer<'a>(
    found: &mut Option<(LayerKey, Layer<'a>)>,
    (layer, key): (Layer<'a>, LayerKey),
    (lo, hi, top): (Option<LayerKey>, Option<LayerKey>, bool),
) {
    let inside = lo.is_none_or(|l| key > l) && hi.is_none_or(|h| key < h);
    let better = (found.as_ref()).is_none_or(|(f, _)| if top { key > *f } else { key < *f });
    if inside && better {
        *found = Some((key, layer));
    }
}

/// What the stack of one attribute of an item is found by.
#[derive(Clone, Copy)]
struct StackOf<'a> {
    item: Item,
    attribute: &'a str,
    group: AttributeGroup,
    htp: bool,
    merged: Option<Candidate>,
}

/// The bottom of a stack and whether it is clamped once, at the end (it holds an `Add` entry).
struct Bottom<'a> {
    layer: Option<(LayerKey, Layer<'a>)>,
    raw: bool,
}

/// The layer with the largest key (`top`, else the smallest) strictly between `lo` and `hi`.
fn next_layer<'a>(
    src: &EffectSources<'a>,
    of: StackOf,
    (lo, hi, top): (Option<LayerKey>, Option<LayerKey>, bool),
) -> Option<(LayerKey, Layer<'a>)> {
    let StackOf {
        item,
        attribute,
        group,
        htp,
        merged,
    } = of;
    let mut found: Option<(LayerKey, Layer)> = None;
    let mut consider = |layer: Layer<'a>| {
        offer_layer(&mut found, (layer, layer.key(src)), (lo, hi, top));
    };
    if programmer_acting(src, item, attribute).next().is_some() {
        consider(Layer::Programmer);
    }
    for (id, fx) in src.cue_fx {
        // FX-63: a playback with shapes only drives nothing in the stack.
        let drives = (fx.runs.iter())
            .any(|r| r.index(item, attribute).is_some() && role(src, r, htp) == Role::Layer);
        let layer = layer_of(src, *id, fx, (item, group, htp), merged);
        if let Some(l) = layer.filter(|_| drives) {
            consider(Layer::Playback(l));
        }
    }
    found
}

/// FX-62, down: from the top to the first layer a `Replace` entry ends; counts the `Add` entries taken.
fn stack_bottom<'a>(src: &EffectSources<'a>, of: StackOf) -> Bottom<'a> {
    let (mut layer, mut hi, mut adds) = (None, None, 0);
    while let Some((key, found)) = next_layer(src, of, (None, hi, true)) {
        let (ends, n) = found.shape(src, (of.item, of.attribute, of.htp));
        adds += n;
        if ends {
            layer = Some((key, found));
            break;
        }
        hi = Some(key);
    }
    Bottom {
        layer,
        raw: adds > 0,
    }
}

/// FX-62, up: from the bottom to the top, one value on the other, starting at `base`; `None` when none acts.
fn stack_up(
    src: &EffectSources,
    of: StackOf,
    bottom: &Bottom,
    (base, round, now): (Value, f32, Timestamp),
    resolve: Resolver,
) -> Option<Value> {
    let (item, attribute, htp) = (of.item, of.attribute, of.htp);
    let (mut value, mut acted, mut lo) = (base, false, None);
    let mut apply = |layer: Layer| {
        let at = (value, round, now, bottom.raw);
        let v = match layer {
            Layer::Programmer if src.only.is_none() => {
                programmer_layer(src, (item, attribute), at, resolve)
            }
            Layer::Playback(l) if src.only.is_none_or(|o| o.contains(&l.id)) => {
                playback_layer(src, &l, (item, attribute, htp), at, (false, base), resolve)
            }
            _ => None,
        };
        if let Some(v) = v {
            (value, acted) = (v, true);
        }
    };
    if let Some((key, layer)) = bottom.layer {
        apply(layer);
        lo = Some(key);
    }
    while let Some((key, layer)) = next_layer(src, of, (lo, None, false)) {
        apply(layer);
        lo = Some(key);
    }
    // FX-62: one clamp for the whole stack (without `Add` entries each entry clamped itself).
    acted.then(|| {
        if bottom.raw {
            effect::clamp01(value)
        } else {
            value
        }
    })
}

/// FX-108: what a virtual cell Dimmer makes its value under the stack from.
struct UnderDips<'a> {
    /// The value after the dips.
    value: f32,
    /// The priority and level, after the dips that reach that priority, of who stands on it (no release falls).
    standing: &'a dyn Fn() -> Option<(Priority, f32)>,
}

/// A virtual cell Dimmer: makes its value under the stack (FX-108).
type VirtualCell<'a> = Option<&'a dyn Fn(UnderDips) -> f32>;

/// ENG-14..16, FX-62: `base` with the effects on `item`'s `attribute`, `None` when none acts.
///
/// The sources are ordered (ENG-15, ADR-012): the highest priority, then the latest activation;
/// the programmer sits at `Priority::Programmer` and wins a tie. From the top down, the stack
/// reaches the first source that holds a `Replace` entry on the attribute; that source's topmost
/// `Replace` entry (not a leaving playback's: it fades out over the layers below) gives the value
/// from `base`, and the `Add` entries above it, in each source up
/// to the top, work on that value in turn. With no `Replace` entry at all the value starts at
/// `base`. Each effect works on the value below it. It is clamped once, at the end, when the stack
/// holds an `Add` entry; without one every effect is clamped as it was before layers (FX-67).
/// The programmer's fades out while a timed Clear runs (FX-19). A playback's follows its master
/// *m* (FX-25, see [`playback_layer`]).
///
/// FX-63: on an `Htp` attribute the absolute runs of the playbacks are not in the stack. Each such
/// playback's shape takes the place of its own level and merges with the others as an intensity
/// does (`rest` is the merge without a set of playbacks); the stack then works on that. FX-66:
/// on an `Ltp` attribute a playback with Shape behaviour Ltp stands aside while `base`'s source
/// (`merged`) ranks as high and came after its cue started.
/// ponytail: O(playbacks² × runs × members) per attribute and tick (each step of a pass looks the
/// next layer up again), no allocation; sort the layers once per tick if dozens of playbacks ever
/// show it (FX-13).
#[allow(clippy::too_many_arguments)]
fn with_effect<'a>(
    src: &'a EffectSources<'a>,
    item: Item,
    // `full` (ENG-28): the cover is 1 for whoever proposes (the default is not 0, the virtual cell Dimmer).
    (attribute, group, htp, full): (&str, AttributeGroup, bool, bool),
    (base, merged): (Value, Option<Candidate>),
    round: f32,
    now: Timestamp,
    // FX-106: see `also_dipped`; a virtual cell Dimmer; out, what the dips did.
    (also, virtual_cell, out_dip): (Option<Item>, VirtualCell, &std::cell::Cell<Dipped>),
    (rest, resolve): (Rest, Resolver),
) -> Option<Value> {
    let of = StackOf {
        item,
        attribute,
        group,
        htp,
        merged,
    };
    let bottom = stack_bottom(src, of);
    let raw = bottom.raw;
    // FX-63: the shape of a playback: its priority, level and cover, and whether a Swop holds it still (its
    // cover counts all the same, ENG-29).
    let open = EffectSources {
        swop_owner: None,
        ..*src
    };
    let shape_of = |id: PlaybackId| {
        let fx = open.cue_fx.get(&id)?;
        let l = layer_of(&open, id, fx, (item, group, htp), merged).filter(|_| htp)?;
        // It fades in from what its own priority has there.
        let from = match merged {
            _ if full => base,
            merged => Value::Level(merged.map_or(0.0, |c| c.light.level(l.priority))),
        };
        let at = (from, round, now, raw);
        let on = (item, attribute, htp);
        let v = playback_layer(&open, &l, on, at, (true, from), resolve)?;
        let cover = if full {
            1.0
        } else {
            shape_cover(src, &l, (item, attribute), now)
        };
        let silent = src.swop_owner.is_some_and(|o| o != id);
        Some((l.priority, v.level(), cover, silent))
    };
    // Only when a shape acts: the merge without the shape playbacks is a second merge.
    let (mut shaped, mut covers, mut lit) = (false, [0.0; 5], [0.0; 5]);
    if htp {
        for (p, _, cover, silent) in src.cue_fx.keys().filter_map(|id| shape_of(*id)) {
            let mut one = Light::default();
            one.put(p, 0.0, cover);
            covers = widest(covers, one.covers());
            if !silent {
                lit = widest(lit, one.covers());
                shaped = true;
            }
        }
    }
    let others = |parts| rest(parts, &|id| shape_of(id).is_some_and(|s| !s.3), lit);
    // The levels of `parts` with the shapes, and the highest priority among them.
    let with_shapes = |parts| {
        let mut out = others(parts).map(|c| (c.priority, c.light));
        for id in src.cue_fx.keys() {
            let Some((p, level, cover, _)) =
                shape_of(*id).filter(|s| !s.3 && (s.1 > 0.0 || s.2 > 0.0))
            else {
                continue;
            };
            let (top, light) = out.get_or_insert((p, Light::default()));
            *top = (*top).max(p);
            light.put(p, level, cover);
        }
        out
    };
    // FX-105, 106: dips act on the merged level, before the stack.
    let dip = |from| {
        htp.then(|| {
            let at = (round, now, from);
            dip_factor(src, (item, also), (attribute, group), at, resolve)
        })
        .flatten()
    };
    let dipping = dip(None).is_some();
    let mut intensity: Option<(Priority, Value)> = None;
    let mut dipped = false;
    let simple = virtual_cell.is_some();
    let folded = |light: Option<(Priority, Light)>| light.map(|(p, l)| (p, Value::Level(l.fold())));
    if dipping && !simple {
        let level = with_shapes(Parts::Levels);
        let fall = others(Parts::Falls);
        let mut under =
            (level.map_or(0.0, |l| l.1.fold())).max(fall.map_or(0.0, |f| f.light.fold()));
        // Each priority takes the dips that reach it. FX-110: `by` is named only when it took light away.
        let mut out = level;
        let mut by = out
            .as_mut()
            .and_then(|(_, light)| light.dip(|p| dip(Some(p))));
        // A release fall merges undipped (FX-108), a timed Clear of a level included.
        if let Some(f) = fall {
            let (top, light) = out.get_or_insert((f.priority, Light::default()));
            *top = (*top).max(f.priority);
            light.join(&f.light);
        }
        // ENG-10, FIX-289: the higher of the clearing value and the dipped rest, not where VeryHigh
        // covers it whole.
        let hidden = |o: (Priority, Light)| o.1.cover(Priority::VeryHigh) >= 1.0;
        if full && !out.is_some_and(hidden) {
            if let Some(clear) = others(Parts::Clearing) {
                let v = clear.light.clearing;
                under = v.max(under);
                let c = dip(Some(Priority::Programmer));
                if v > 0.0 {
                    let deeper = |c: &(_, f32)| c.1 < by.map_or(1.0, |b| b.1);
                    by = c.filter(deeper).or(by);
                }
                let v = v * c.map_or(1.0, |c| c.1);
                let (top, light) = out.get_or_insert((clear.priority, Light::default()));
                if v > light.fold() {
                    *top = (*top).max(clear.priority);
                }
                light.clearing = v;
            }
        }
        out_dip.set(Dipped {
            level: under,
            by,
            ..Dipped::default()
        });
        (intensity, dipped) = (folded(out), true);
    }
    if !dipped && shaped {
        intensity = folded(with_shapes(Parts::All));
    }
    // ponytail: a virtual cell Dimmer is dipped whole, falls and a timed Clear included.
    if dipping && simple {
        let from = intensity.map(|i| i.0).or(merged.map(|c| c.priority));
        if let Some((id, d)) = dip(from) {
            let v = intensity.map_or(base, |i| i.1);
            let level = v.level();
            let by = (d < 1.0 && level > 0.0).then_some((id, d));
            out_dip.set(Dipped {
                level: 0.0,
                by,
                ..Dipped::default()
            });
            intensity = Some((from.unwrap_or(Priority::Normal), v.scaled(d)));
            dipped = true;
        }
    }
    if let Some(make) = virtual_cell {
        let cd = intensity.map_or(base, |i| i.1).level();
        let v = make(UnderDips {
            value: cd,
            standing: &|| {
                with_shapes(Parts::Levels)
                    .map(|(p, l)| (p, l.fold() * dip(Some(p)).map_or(1.0, |d| d.1)))
            },
        });
        if v != cd {
            let priority = intensity
                .map(|i| i.0)
                .or(merged.map(|c| c.priority))
                .unwrap_or(Priority::Normal);
            intensity = Some((priority, Value::Level(v)));
            dipped = true;
        }
    }
    let mut found = out_dip.get();
    found.rank = intensity.map(|i| i.0).or(merged.map(|c| c.priority));
    found.covers = covers;
    found.lit = lit;
    out_dip.set(found);
    let base = intensity.map_or(base, |(_, v)| v);
    match stack_up(src, of, &bottom, (base, round, now), resolve) {
        Some(value) => Some(value),
        // Only a shape or a dip acted.
        None => (shaped || dipped).then(|| if raw { effect::clamp01(base) } else { base }),
    }
}

/// PRG-51: the held value of an item's attribute; a cell without an entry of its own for it
/// follows its fixture.
pub(crate) fn held_value(
    held: &BTreeMap<Item, BTreeMap<String, Value>>,
    item: Item,
    name: &str,
) -> Option<Value> {
    let own = held.get(&item).and_then(|a| a.get(name));
    let fixture = item
        .cell
        .and_then(|_| held.get(&Item::fixture(item.fixture))?.get(name));
    own.or(fixture).copied()
}

/// PBK-13, 17: what was merged into the cue of a running Mode 2 look gets the origin it would
/// have had at the fire. Runs every tick: with nothing missing it allocates nothing.
fn add_merged_origins(
    playback: &Playback,
    state: &mut PlaybackState,
    fixtures: &BTreeMap<FixtureId, Fixture>,
    profiles: &BTreeMap<String, Profile>,
    held: &BTreeMap<Item, BTreeMap<String, Value>>,
) {
    if playback.fader_mode != FaderMode::Mode2 || is_list(playback) || state.fired_at.is_none() {
        return;
    }
    let Some(values) = playback.values() else {
        return;
    };
    let missing = values.iter().any(|(item, attributes)| {
        let known = state.from.get(item);
        let mut mode = None;
        attributes.keys().any(|name| {
            !known.is_some_and(|k| k.contains_key(name))
                && mode
                    .get_or_insert_with(|| resolve_mode(profiles, fixtures.get(&item.fixture)?))
                    .and_then(|m| m.item_logical(item.cell, name))
                    .is_some_and(|l| l.kind == AttributeKind::Ltp)
        })
    });
    if !missing {
        return;
    }
    // Without a copy (no tick since the fire, or the mode became 2 while it ran): what is held now.
    let before = state.before.as_deref().unwrap_or(held);
    for (item, attributes) in origins(playback, fixtures, profiles, before, false) {
        let known = state.from.entry(item).or_default();
        for (name, origin) in attributes {
            known.entry(name).or_insert(origin);
        }
    }
}

/// Where the LTP attributes of a playback's cue fade from (PBK-15, 17): the output of the tick
/// before the playback asserted them; `staggered`: the fixtures start one after the other in
/// user number order by the cue's overlap (PAL-14), each attribute by its fade (CUE-14).
fn origins(
    playback: &Playback,
    fixtures: &BTreeMap<FixtureId, Fixture>,
    profiles: &BTreeMap<String, Profile>,
    held: &BTreeMap<Item, BTreeMap<String, Value>>,
    staggered: bool,
) -> Origins {
    let mut out = Origins::new();
    let Some(values) = playback.values() else {
        return out;
    };
    // The stagger runs over the fixtures, a fixture's cells start with it, or by the cue's order.
    let ranks = stagger_ranks(
        playback.cues.first().map_or(&BTreeMap::new(), |c| &c.order),
        values
            .keys()
            .filter_map(|item| Some((fixtures.get(&item.fixture)?.number, *item))),
    );
    let overlap = playback.times().overlap;
    for (&id, &rank) in &ranks {
        let (Some(fixture), Some(attributes)) = (fixtures.get(&id.fixture), values.get(&id)) else {
            continue;
        };
        let Some(mode) = resolve_mode(profiles, fixture) else {
            continue;
        };
        // The held maps of the item, and of its fixture for a cell, once per item.
        let own = held.get(&id);
        let fixture_held = id.cell.and_then(|_| held.get(&Item::fixture(id.fixture)));
        for name in attributes.keys() {
            let Some(l) = mode
                .item_logical(id.cell, name)
                .filter(|l| l.kind == AttributeKind::Ltp)
            else {
                continue;
            };
            let value = (own.and_then(|a| a.get(l.name)))
                .or_else(|| fixture_held.and_then(|a| a.get(l.name)))
                .copied()
                .unwrap_or(l.default);
            let (_, fade) = playback.ltp_times(l.group);
            let stagger = if staggered {
                fade * (1.0 - overlap / 100.0)
            } else {
                0.0
            };
            out.entry(id).or_default().insert(
                name.clone(),
                Origin {
                    value,
                    lag: rank as f32 * stagger,
                },
            );
        }
    }
    out
}

/// Merge one attribute of one fixture across all active playbacks and the programmer.
/// A palette reference is resolved here, every tick (PAL-11).
///
/// PRG-51: with `cell` the merge is that cell's. The sources see the fixture's value as the cell's
/// value; the programmer's entry for the cell beats its entry for the fixture. The virtual cell
/// Dimmer (PRG-47) is proposed by cell values only, never by a playback or a fixture value.
///
/// Returns `None` when no active source proposes a value. `tick` then writes 0
/// for an HTP attribute and the held value for an LTP one (ENG-07, LIB-03).
fn merge_attribute(
    src: &MergeSources,
    fixture: &Fixture,
    mode: &Mode,
    attr: &LogicalAttribute,
    now: Timestamp,
    // ENG-16, FX-63: `exclude` leaves the levels of playbacks out; their release falls run on (PBK-47).
    (cell, exclude, parts): (Option<u16>, &Excluded, Parts),
    // ENG-25: the losing HTP proposals go here when `explain` asks; the tick passes `None`.
    mut others: Option<&mut Vec<Candidate>>,
) -> Option<Candidate> {
    let mut best: Option<Candidate> = None;
    // ENG-28: an `Htp` attribute is what this folds to; `best` then only says who to name.
    let mut light = Light::default();
    let own_only = cell.is_some_and(|c| attr.name == DIMMER && mode.virtual_cell_dimmer(c));
    // The items that speak for this attribute in every source, the most specific first.
    let first = cell.map_or(Item::fixture(fixture.id), |c| Item::cell(fixture.id, c));
    let both = [first, Item::fixture(fixture.id)];
    let items = if own_only || cell.is_none() {
        std::slice::from_ref(&first)
    } else {
        both.as_slice()
    };
    // A reference gives what its palette resolves for the item, else its fallback (PAL-07,
    // PAL-11, PRG-52); a value of the wrong kind (a level for Colour, say) is ignored, not output.
    // ENG-25: the palette of the last reference resolved. ponytail: a fade between two
    // references reports the palette it resolved last (the target); fine for a label.
    let palette: std::cell::Cell<Option<PaletteId>> = std::cell::Cell::new(None);
    let resolve_for = |item: Item, stored: Stored| {
        palette.set(match stored {
            Stored::Reference(r) => Some(r.palette),
            Stored::Value(_) => None,
        });
        resolve_stored(src.palettes, item, fixture, mode, attr.name, stored)
    };

    let levels = matches!(parts, Parts::All | Parts::Levels);
    // ENG-28: here the cover is 1 for whoever proposes.
    let full = own_only || attr.default != Value::Level(0.0);
    // ENG-30: the covers over each priority, of whatever `parts` asks for.
    let mut above = src.above;
    let mut widen = |priority: Priority, cover: f32| {
        if let Some(a) = above.get_mut(priority as usize) {
            *a = a.max(cover);
        }
    };
    // ENG-03: the highest priority of a playback that stands here with an HTP level; a fall below it stays below.
    let track = attr.kind == AttributeKind::Htp
        && matches!(parts, Parts::All | Parts::Falls)
        && !src.no_falls;
    let mut floor: Option<Priority> = None;
    let all = (src.only.is_none())
        .then(|| (src.playbacks.iter()).filter_map(|(id, p)| Some((*id, p, src.states.get(id)?))));
    let some = src.only.map(|o| o.0).into_iter().flatten().copied();
    for (id, playback, state) in all
        .into_iter()
        .flatten()
        .chain(some)
        .filter(|_| levels || track)
    {
        if exclude(id) {
            // Its shape acts, so it stands.
            if track {
                floor = floor.max(Some(playback.priority));
            }
            continue;
        }
        let Some(activated) = state.activated else {
            continue;
        };
        // An LTP candidate that cannot beat the best needs no value (nobody asks who lost): the
        // order it must exceed, when the priority is the same.
        let mut beat = None;
        if let (AttributeKind::Ltp, Some(b), true) = (attr.kind, best, others.is_none()) {
            if playback.priority < b.priority {
                continue;
            }
            beat = (playback.priority == b.priority).then_some(b.activated);
            let order = ltp_latest(playback, state);
            if order.zip(beat).is_some_and(|(o, b)| o <= b) {
                continue;
            }
        }
        // A cue list or chase proposes what its fades give now (CUE-13); anything else its first cue.
        palette.set(None);
        let raw = if is_list(playback) {
            let fade = items.iter().copied().find_map(|item| {
                (state.run).fade_value_over(item, attr.name, now, beat, |s| resolve_for(item, s))
            });
            match fade {
                Some((Some(v), order)) => Some((v, order)),
                _ => None,
            }
        } else {
            items.iter().copied().find_map(|item| {
                let stored = playback.values()?.get(&item)?.get(attr.name)?;
                Some((resolve_for(item, *stored), 0))
            })
        };
        let Some((raw, list_order)) = raw.filter(|(v, _)| v.same_kind(&attr.default)) else {
            continue;
        };

        let mut cover = 0.0;
        let (value, order) = match attr.kind {
            // PBK-15..17: HTP scales with the intensity master. A playback with neither level nor cover
            // proposes nothing; a Swop silences every other playback (PBK-27).
            AttributeKind::Htp => {
                let m = state.out_master();
                // ENG-29. ponytail: a timeline drives at cover 1 until it follows ENG-33 (LGT-03).
                cover = if full || state.over.is_some() {
                    f32::from(u8::from(m > 0.0))
                } else if is_list(playback) {
                    m * (items.iter())
                        .find_map(|&item| state.run.cover(item, attr.name, now))
                        .unwrap_or(0.0)
                } else {
                    let start = of_item(&state.start_covers, first, attr.name);
                    memory_cover(state, start.unwrap_or(0.0))
                };
                let silenced = src.swop_owner.is_some_and(|owner| owner != id);
                if (m <= 0.0 && cover <= 0.0) || silenced {
                    continue;
                }
                (raw.scaled(m), activated)
            }
            // CUE-15, 31: a list's LTP values are not scaled and not gated by the trigger level.
            AttributeKind::Ltp if is_list(playback) => (raw, list_order),
            AttributeKind::Ltp => {
                let from = items
                    .iter()
                    .copied()
                    .find_map(|item| state.from.get(&item)?.get(attr.name));
                match playback.fader_mode {
                    // PBK-17: crossfades with the fader from where it was, from the fire.
                    FaderMode::Mode2 => (
                        from.map_or(raw, |o| o.value.lerp(raw, state.out_level())),
                        activated,
                    ),
                    // PBK-15: asserted from the trigger point, fading in over the cue's times.
                    FaderMode::Mode0 | FaderMode::Mode1 => {
                        let Some(triggered) = state.triggered else {
                            continue;
                        };
                        let value = match (state.trigger_at, from) {
                            (Some(at), Some(o)) => {
                                let (delay, fade) = playback.ltp_times(attr.group); // CUE-14
                                let elapsed = (now - at) as f32 - delay - o.lag;
                                o.value.lerp(raw, fade_progress(elapsed, fade))
                            }
                            _ => raw,
                        };
                        (value, triggered)
                    }
                }
            }
        };

        if track && state.out_master() > 0.0 {
            floor = floor.max(Some(playback.priority));
        }
        widen(playback.priority, cover);
        if !levels {
            continue;
        }
        let candidate = Candidate {
            priority: playback.priority,
            activated: order,
            value,
            via: Via {
                playback: Some((id, is_list(playback))),
                palette: palette.get(),
                located: false,
            },
            light: Light::default(),
        };
        if attr.kind == AttributeKind::Htp {
            light.put(candidate.priority, value.level(), cover);
        }
        offer(&mut best, attr.kind, candidate, &mut others);
    }

    // ENG-04: manual values are absolute and sit at Priority::Programmer.
    palette.set(None);
    let proposal = items
        .iter()
        .copied()
        .filter(|_| levels || track)
        .find_map(|item| {
            (src.programmer.stored_item(item, attr.name))
                .map(|s| resolve_for(item, s))
                .filter(|v| v.same_kind(&attr.default))
                .map(|to| match src.programmer.fade(item, attr.name) {
                    Some(fade) => (fade.at(to, now), false), // PAL-13
                    None => (to, false),
                })
                // PRG-25: a located value sits under the programmer value, at the same priority.
                .or_else(|| {
                    let located = src.programmer.located_value(item, attr.name)?;
                    Some((located, true)).filter(|(v, _)| v.same_kind(&attr.default))
                })
        });
    // ENG-04: a fall stays under the hand, also where only the falls are asked for.
    if track && proposal.is_some() {
        floor = floor.max(Some(Priority::Programmer));
        widen(Priority::Programmer, 1.0);
    }

    if let Some((value, located)) = proposal.filter(|_| levels) {
        let candidate = Candidate {
            priority: Priority::Programmer,
            activated: src.programmer.activated(),
            value,
            via: Via {
                playback: None,
                palette: palette.get().filter(|_| !located),
                located,
            },
            light: Light::default(),
        };
        if attr.kind == AttributeKind::Htp {
            light.put(Priority::Programmer, value.level(), 1.0);
        }
        offer(&mut best, attr.kind, candidate, &mut others);
    }

    // ENG-10, PBK-47: letting go of light (ENG-30): a timed Clear's values and the Released playbacks' HTP
    // falls, level and cover to 0, each at its own priority; a Swop silences the playbacks' (PBK-27).
    let clearing = (items.iter())
        .filter(|_| !src.no_falls)
        .find_map(|&item| Some((item, src.programmer.clearing(item, attr.name)?)));
    let alone = |value| Candidate {
        priority: Priority::Programmer,
        activated: src.programmer.activated(),
        via: Via::default(),
        value,
        light: Light::default(),
    };
    if attr.kind == AttributeKind::Htp && !src.no_falls {
        let falls_wanted = matches!(parts, Parts::All | Parts::Falls);
        let priority =
            |id| (src.playbacks.get(id)).map_or(Priority::Normal, |p: &Playback| p.priority);
        let falls = || {
            (src.states.iter())
                // ENG-30: under a Swop every fall runs on unseen, the owner's own earlier ones too (FIX-289: not
                // the virtual cell Dimmer and a default that is not 0).
                .filter(|(id, _)| src.swop_owner.is_none_or(|owner| full && owner == **id))
                .flat_map(|(id, state)| state.falls.iter().map(move |f| (id, f)))
                .filter_map(|(id, fall)| {
                    let entry =
                        (items.iter()).find_map(|item| fall.entries.get(item)?.get(attr.name));
                    Some((id, fall, *entry?))
                })
        };
        // A fall that has not started covers as it did when it was let go, one of 0 s too: what is let go with
        // it was covered by it at that moment, whatever their times.
        let covering = |fall: &Release, cover: Value| {
            let gone = fall.start.map_or(0.0, |_| fall.progress(now));
            cover.level() * (1.0 - gone)
        };
        let noted = |under: &BTreeMap<Item, BTreeMap<String, f32>>| {
            state_under(under, first, attr.name).unwrap_or(0.0)
        };
        let hand_under = clearing.map_or(0.0, |_| src.programmer.clearing_under(first, attr.name));
        // Their covers first, from the highest priority down: a fall covers in the measure in which it still
        // counts (ENG-30), and a level that was covered before counts by what lies over it now.
        if !full {
            for p in PRIORITIES.into_iter().rev() {
                let mut widest = 0.0_f32;
                for (_, fall, (_, cover)) in falls().filter(|f| priority(f.0) == p) {
                    let share = still_counts(noted(&fall.under), above, p);
                    widest = widest.max(covering(fall, cover) * share);
                }
                if let Some((_, fade)) = clearing.filter(|_| p == Priority::Programmer) {
                    let share = still_counts(hand_under, above, p);
                    widest = widest.max((1.0 - fade.progress(now)) * share);
                }
                if let (Some(a), Some(f)) =
                    (above.get_mut(p as usize), light.fell.get_mut(p as usize))
                {
                    *a = a.max(widest);
                    *f = widest;
                }
            }
        }
        // FIX-289: with the virtual cell Dimmer and a default that is not 0, the cover is 1 while a fall runs,
        // falls among themselves merge by level and not by priority (not the virtual cell Dimmer, which rises),
        // and one that is over has no say beside one that runs or a look that stands.
        let top = (full && !own_only)
            .then(|| {
                let running = falls().filter(|f| !f.1.finished(now));
                running.map(|f| priority(f.0)).max()
            })
            .flatten();
        let last = full && top.is_none() && floor.is_none();
        for (id, fall, (from, cover)) in
            falls().filter(|f| falls_wanted && (last || !f.1.finished(now)))
        {
            let own = priority(id);
            let to = if own_only {
                attr.default
            } else {
                Value::Level(0.0)
            };
            let value = from.lerp(to, fall.progress(now));
            let candidate = Candidate {
                priority: top
                    .filter(|_| floor.is_none_or(|f| own >= f))
                    .unwrap_or(own),
                activated: 0,
                value,
                via: Via {
                    playback: src.playbacks.get(id).map(|p| (*id, is_list(p))),
                    ..Via::default()
                },
                light: Light::default(),
            };
            if full {
                let cover = f32::from(u8::from(!fall.finished(now)));
                light.put(candidate.priority, value.level(), cover);
            } else {
                let under = noted(&fall.under);
                let counts = let_go_level(value.level(), under, above, own);
                let share = still_counts(under, above, own);
                light.put(own, counts, covering(fall, cover) * share);
            }
            offer(&mut best, attr.kind, candidate, &mut others);
        }
        if let Some((_, fade)) = clearing.filter(|_| !full && falls_wanted) {
            if fade.progress(now) < 1.0 {
                let value = fade.at(Value::Level(0.0), now);
                let counts = let_go_level(value.level(), hand_under, above, Priority::Programmer);
                let share = still_counts(hand_under, above, Priority::Programmer);
                let cover = (1.0 - fade.progress(now)) * share;
                light.put(Priority::Programmer, counts, cover);
                offer(&mut best, attr.kind, alone(value), &mut others);
            }
        }
    }

    // ENG-10: an LTP value a timed Clear removed fades from the output then to what the other sources give,
    // else the default; a source of higher priority owns it outright. An HTP one is a fall (above), but with
    // the virtual cell Dimmer and a default that is not 0 the highest of it and the light up to the
    // Programmer's priority (FIX-289).
    if let Some((_, fade)) = clearing.filter(|_| matches!(parts, Parts::All | Parts::Clearing)) {
        match attr.kind {
            AttributeKind::Htp if full => {
                // PRG-47: the virtual cell Dimmer alone lets go towards full, its unproposed level.
                let to = match best {
                    None if own_only => attr.default,
                    _ => Value::Level(0.0),
                };
                light.clearing = fade.at(to, now).level();
                best.get_or_insert(alone(to));
            }
            AttributeKind::Htp => {}
            AttributeKind::Ltp => {
                best = match best {
                    Some(c) if c.priority > Priority::Programmer => Some(c),
                    Some(c) => Some(Candidate {
                        value: fade.at(c.value, now),
                        ..c
                    }),
                    None => Some(alone(fade.at(attr.default, now))),
                };
            }
        }
    }

    // PBK-20: a killed playback's LTP attribute fades from where it was to what is underneath:
    // the other sources, else the value from before the playback. A source of higher priority
    // owns the attribute outright. ponytail: several releases of one attribute chain in
    // playback id order; a timeline per attribute if that ever looks wrong on a console.
    if attr.kind == AttributeKind::Ltp {
        let all = (src.only.is_none())
            .then(|| (src.states.iter()).map(|(id, st)| (*id, src.playbacks.get(id), st)));
        let some = (src.only.into_iter().flat_map(|o| o.1)).map(|(id, p, st)| (*id, Some(*p), *st));
        for (id, playback, state) in all.into_iter().flatten().chain(some) {
            let Some(release) = &state.release else {
                continue;
            };
            let Some((from, pre)) = items
                .iter()
                .copied()
                .find_map(|item| release.entries.get(&item)?.get(attr.name))
                .copied()
            else {
                continue;
            };
            let priority = playback.map_or(Priority::Normal, |p| p.priority);
            if best.as_ref().is_some_and(|c| c.priority > priority) {
                continue;
            }
            let to = best.as_ref().map_or(pre, |c| c.value);
            let value = from.lerp(to, release.progress(now));
            best = Some(match best {
                Some(c) => Candidate { value, ..c },
                None => Candidate {
                    priority,
                    activated: 0,
                    value,
                    via: Via {
                        playback: playback.map(|p| (id, is_list(p))),
                        ..Via::default()
                    },
                    light: Light::default(),
                },
            });
        }
    }

    if let (AttributeKind::Htp, Some(best)) = (attr.kind, &mut best) {
        best.value = Value::Level(light.fold());
        best.light = light;
    }
    best
}

/// ENG-30: what `under` holds for an item's attribute.
fn state_under(
    under: &BTreeMap<Item, BTreeMap<String, f32>>,
    item: Item,
    name: &str,
) -> Option<f32> {
    under.get(&item)?.get(name).copied()
}

/// ENG-25: `candidate` against the best so far; an HTP loser is handed to `others`.
fn offer(
    best: &mut Option<Candidate>,
    kind: AttributeKind,
    candidate: Candidate,
    others: &mut Option<&mut Vec<Candidate>>,
) {
    let (won, lost) = match *best {
        None => (candidate, None),
        Some(current) => {
            let (won, lost) = pick(kind, current, candidate);
            (won, Some(lost))
        }
    };
    if let (AttributeKind::Htp, Some(lost), Some(others)) = (kind, lost, others) {
        others.push(lost);
    }
    *best = Some(won);
}

/// A stored value, or what its palette resolves for this fixture and attribute (PAL-07),
/// falling back to the reference's own value (PAL-11).
pub(crate) fn resolve_stored(
    palettes: &BTreeMap<PaletteId, Palette>,
    item: Item,
    fixture: &Fixture,
    mode: &Mode,
    attribute: &str,
    stored: Stored,
) -> Value {
    match stored {
        Stored::Value(v) => v,
        Stored::Reference(r) => palettes
            .get(&r.palette)
            .and_then(|p| p.resolve(item, fixture, mode, attribute))
            .unwrap_or(r.value),
    }
}

/// ENG-01..03: higher priority always wins; at equal priority HTP takes the
/// highest value and LTP the latest activation.
/// Returns the winner and the loser.
fn pick(kind: AttributeKind, current: Candidate, candidate: Candidate) -> (Candidate, Candidate) {
    let candidate_wins = if candidate.priority != current.priority {
        candidate.priority > current.priority
    } else {
        match kind {
            AttributeKind::Htp => candidate.value.level() > current.value.level(),
            AttributeKind::Ltp => candidate.activated > current.activated,
        }
    };
    if candidate_wins {
        (candidate, current)
    } else {
        (current, candidate)
    }
}

/// FX-104: 6 significant digits.
fn six_digits(v: f64) -> f64 {
    format!("{v:.5e}").parse().unwrap_or(v)
}

/// FX-17: the BPM `steps` of the Speed wheel away, about 3 % and at least 0.1 BPM a step. One
/// step is one unit on a scale that is linear below the knee and logarithmic above it, so a turn
/// of n is n turns of 1 and turning back is exact.
fn speed_step(bpm: f32, steps: i32) -> f32 {
    const R: f64 = 1.03;
    const MIN: f64 = 0.1;
    const KNEE: f64 = MIN * R / (R - 1.0);
    if steps == 0 {
        return bpm;
    }
    let bpm = f64::from(bpm);
    let u = if bpm <= KNEE {
        bpm / MIN
    } else {
        KNEE / MIN + (bpm / KNEE).ln() / R.ln()
    } + f64::from(steps);
    let to = if u <= KNEE / MIN {
        u * MIN
    } else {
        KNEE * R.powf(u - KNEE / MIN)
    };
    // To 0.001 BPM, so the wheel reaches exactly 0 (stopped).
    ((to * 1000.0).round() / 1000.0).clamp(0.0, 600.0) as f32
}

/// PRG-72: SplitMix64, the fixed generator behind Shuffle.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// PRG-79, 96: the group a line names when it names exactly one, whole.
fn single_group(cmd: &command::Command) -> Option<GroupId> {
    match cmd.selection.as_slice() {
        [(false, i)] if i.kind == command::Kind::Group && i.from == i.to && i.cells.is_none() => {
            Some(i.from)
        }
        _ => None,
    }
}

/// PAT-40: every row of a fixture that was copied gets the same row for the copy.
fn copy_rows<V: Clone>(map: &mut BTreeMap<Item, V>, pairs: &BTreeMap<FixtureId, FixtureId>) {
    let extra: Vec<_> = (map.iter())
        .filter_map(|(k, v)| {
            let fixture = *pairs.get(&k.fixture)?;
            Some((Item { fixture, ..*k }, v.clone()))
        })
        .collect();
    map.extend(extra);
}

/// PAT-40: each member that was copied is followed by its copy.
fn copy_members(list: &mut Vec<Item>, pairs: &BTreeMap<FixtureId, FixtureId>) {
    *list = (list.iter())
        .flat_map(|i| {
            let copy = pairs.get(&i.fixture).map(|&fixture| Item { fixture, ..*i });
            std::iter::once(*i).chain(copy)
        })
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attribute::{AttributeGroup, AttributeKind};

    fn dimmer_profile() -> Profile {
        Profile::from_attributes(vec![AttributeDef::new(
            "Dimmer",
            AttributeGroup::I,
            AttributeKind::Htp,
            1,
        )])
    }

    /// FX-26, ENG-29: shapes that follow each other without end leave no pile of runs behind (review of #672).
    #[test]
    #[allow(clippy::unwrap_used)]
    fn fx_26_shapes_that_follow_each_other_without_end_stay_few() {
        use crate::playback::{Link, LoopAction};
        let shape = |wave: &str| {
            serde_json::json!({ "shape": { "Wave": wave }, "attributes": ["Dimmer"], "members": ["201", "202"],
                "blend": "Over", "params": { "size": 0.5, "bpm": 0.0, "mode": "Absolute" } })
        };
        let cue = |wave: &str| serde_json::json!({ "values": {}, "effects": [shape(wave)], "fade_in": 2.0 });
        for kind in ["Chase", "Cues"] {
            for (bpm, offset) in [(120.0, 1.0), (127.0, 0.3), (600.0, 0.1)] {
                let scenario = serde_json::from_value(serde_json::json!({
                    "spec": "FX-26",
                    "profiles": { "par": { "manufacturer": "T", "model": "T", "source": "channel-list", "modes": [ {
                        "name": "m", "footprint": 1, "cells": [],
                        "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] } },
                    "patch": [ { "id": 201, "profile": "par", "universe": 1, "address": 1 },
                        { "id": 202, "profile": "par", "universe": 1, "address": 2 } ],
                    "playbacks": [ { "id": 1, "kind": kind, "cues": [cue("Sine"), cue("Triangle")] } ],
                    "expect": [],
                }))
                .unwrap();
                let mut e = crate::scenario::build_engine(&scenario).unwrap();
                let mut p = e.playback(1).unwrap().clone();
                (p.chase.bpm, p.chase.crossfade) = (bpm, 100.0);
                p.list.looping = LoopAction::Loop;
                (p.cues.iter_mut()).for_each(|c| c.link = Link::With { offset });
                e.add_playback(p);
                e.set_fader(1, 1.0, 0.0).unwrap();
                let (mut most, mut steps) = (0, 0);
                for k in 0..1600 {
                    e.tick(f64::from(k) * 0.025);
                    let fx = e.cue_fx.get(&1).unwrap();
                    (most, steps) = (most.max(fx.runs.len()), fx.next_key);
                }
                assert!(steps > 30, "{kind}, {bpm}: {steps} steps");
                // One per step within a fade of 2 s, and the ones at its ends.
                let fade = if kind == "Chase" {
                    1
                } else {
                    (2.0 / offset) as usize + 1
                };
                assert!(most <= fade + 2, "{kind}, {bpm}, {offset}: {most} runs");
            }
        }
    }

    /// LIB-44: the show's own copy of a profile carries no kept GDTF file, however it arrives.
    #[test]
    fn lib_44_the_shows_copy_carries_no_gdtf_file() {
        let mut e = Engine::new(Settings::default());
        let mut kept = dimmer_profile();
        kept.gdtf_file = Some("Generic - Dimmer.gdtf".into());
        assert_eq!(e.add_profile("dimmer", kept.clone()), Ok(()));
        assert_eq!(e.profile("dimmer").map(|p| p.gdtf_file.clone()), Some(None));
        assert!(e.save_profile("dimmer", kept).is_ok());
        assert_eq!(e.profile("dimmer").map(|p| p.gdtf_file.clone()), Some(None));
    }

    fn engine_with_dimmer() -> Engine {
        let mut e = Engine::new(Settings::default());
        assert_eq!(e.add_profile("dimmer", dimmer_profile()), Ok(()));
        let patched = e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 1,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "dimmer".into(),
            mode: None,
            universe: 1,
            address: 1,
        });
        assert_eq!(patched, Ok(()));
        e
    }

    #[test]
    fn patch_rejects_unknown_profile_without_panicking() {
        let mut e = Engine::new(Settings::default());
        let r = e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 1,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "nope".into(),
            mode: None,
            universe: 1,
            address: 1,
        });
        assert_eq!(r, Err(CoreError::UnknownProfile("nope".into())));
    }

    #[test]
    fn patch_rejects_address_past_universe_end() {
        let mut e = Engine::new(Settings::default());
        assert_eq!(e.add_profile("dimmer", dimmer_profile()), Ok(()));
        let r = e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 1,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "dimmer".into(),
            mode: None,
            universe: 1,
            address: 513,
        });
        assert!(matches!(r, Err(CoreError::AddressOutOfRange { .. })));
    }

    #[test]
    fn eng_12_bad_level_is_rejected_and_frame_survives() {
        let mut e = engine_with_dimmer();
        e.add_playback(Playback::new(
            1,
            1,
            1,
            BTreeMap::from([(
                Item::fixture(1),
                BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
            )]),
        ));
        assert_eq!(e.set_fader(1, 1.0, 0.0), Ok(()));
        e.tick(0.025);
        assert_eq!(e.frame(1).and_then(|f| f.channel(1)), Some(255));
        assert_eq!(e.set_fader(1, 7.0, 0.05), Err(CoreError::InvalidLevel(7.0)));
        e.tick(0.05);
        assert_eq!(e.frame(1).and_then(|f| f.channel(1)), Some(255));
    }

    #[test]
    fn frame_channel_out_of_range_is_none_not_panic() {
        let f = Frame::default();
        assert_eq!(f.channel(0), None);
        assert_eq!(f.channel(513), None);
        assert_eq!(f.channel(512), Some(0));
    }
}
