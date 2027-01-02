//! IPC v0: WebSocket server, JSON messages and per-tick deltas (IPC-01..07), plus the
//! programmer snapshot, deltas and commands (IPC-10..13, VS2-07), and the fixture library
//! requests (LIB-14, VS2-11), the patch commands and `fixtures` delta (PAT-09, VS2-12), and
//! the output node states in the snapshot and the `outputs` delta (IPC-20), and the programmer
//! contents, picker colour and `programmer.colour` command (IPC-21..23), and the show state and
//! `show.*` commands (SHW-15), and the output nodes: their fields and states in the same
//! snapshot and delta, the `output.*` commands (OUT-33, OUT-34) and `output.ports` (OUT-35).
//!
//! One thread per client. The tick only talks to clients through channels and
//! never blocks: commands arrive on an unbounded channel, outgoing messages
//! leave through a bounded queue per client (IPC-07). Library requests never reach the tick:
//! the client thread answers them itself, straight to the asking client. So does `show.list`,
//! and `output.ports` (the serial ports are listed there, never on the tick),
//! and `show.open` is read from disk there too, so the tick never waits on a show file.

use crate::assistant::{assistant_refusal, CANNOT};
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender, TryRecvError};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use cmdmx_core::attribute::AttributeGroup;
use cmdmx_core::colour::ColourModel;
use cmdmx_core::colour::TargetColour;
use cmdmx_core::effect::{self, EffectApply};
use cmdmx_core::engine::{Engine, Modifier, PlaybackSettingsChange, Source};
use cmdmx_core::library::channel_list::ChannelList;
use cmdmx_core::output::{Node, NodeId, NodeKind};
use cmdmx_core::palette::{
    AutoIcon, Cell, PaletteId, PaletteKind, Record, RecordBy, RecordMode, Timing,
};
use cmdmx_core::patch::{
    Arrangement, Axis, Behaviour, BehaviourEdit, Edge, Fixture, FixtureId, Handle, PatchAdd, Place,
    PlaceEdit,
};
use cmdmx_core::playback::{
    AddCue, BlockTo, BpmFader, Button, ChaseOptions, CueChange, CueNumber, Direction, FaderMode,
    GroupMaster, GroupMode, GroupTime, HandleButton, HandleButtons, KillPoint, Kind, Layout, Link,
    ListAction, ListFader, ListOptions, LoopAction, Master, MasterKind, Mid, MoveInDark, Paging,
    Playback, PlaybackChange, PlaybackId, PlaybackRecord, Priority, ShapeSize, SizeMaster,
    SpeedSource, SwopShapes, Track, UnfoldSlot, UpdateMode, UpdateTarget, Values, PAGES,
};
use cmdmx_core::profile::{FixtureKind, Macro, Mode, Profile};
use cmdmx_core::programmer::{
    serialize_wire_item, serialize_wire_items, ChannelLevels, ClearLtp, ClearPrecedence, FanCurve,
    GroupId, GroupRecordMode, Item, ProgrammerSettingsChange, ProgrammerView, Resolution,
};
use cmdmx_core::timeline::{AtEnd, Grid, Marker, Put, Timeline, TimelineChange};
use cmdmx_core::undo::Author;
use cmdmx_core::value::{Stored, Value};
use cmdmx_core::zone::{Content, LayerSet, Rect, ZoneId, ZoneSet};
use cmdmx_core::CoreError;
use cmdmx_core::UniverseId;
use serde::{Deserialize, Serialize};
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::http::StatusCode;
use tungstenite::{Error as WsError, Message};

use crate::library::Library;
#[cfg(test)]
use crate::output::OutputState;
use crate::output::{shown, OutputStatus};
use crate::shows::{valid_name, Opened, ShowRequest, ShowState, Shows};

/// Entries a client may have queued before it is disconnected (IPC-07); an entry is what one tick
/// says at once, so a tick that changes much does not drop a client that reads.
const QUEUE: usize = 64;

/// The protocol version this engine speaks; a command naming another is refused (IPC-41).
pub const PROTOCOL: u64 = 1;

/// IPC-54: what a delete would touch, asked for a palette or for a set of fixtures.
#[derive(Debug, Clone, PartialEq)]
pub enum Usage {
    Palette(u32),
    /// IPC-66: a group or a playback, answered with the controls that name it.
    Group(u32),
    Playback(PlaybackId),
    /// TML-03: the events of a timeline on these cues of a list.
    PlaybackCues(PlaybackId, Vec<CueNumber>),
    Fixtures(Vec<FixtureId>),
    /// IPC-60: one fixture, with the cues, palettes and groups listed instead of counted.
    Detail(FixtureId),
}

/// TML-35: `timeline.play`, `.pause` and `.stop`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transport {
    Play,
    Pause,
    Stop,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// RMT-02: hashed by the client thread (`remote::hash_login`) and sent as `Event::Remote`;
    /// the tick never sees the password.
    RemoteSetLogin {
        username: String,
        password: String,
        /// `None`: the running listener's port (RMT-17).
        port: Option<u16>,
    },
    /// RMT-01: stop the patch page, keep the login.
    RemoteOff,
    /// RMT-17: as `RemoteSetLogin`, for the Easy page (no username).
    RemoteSetEasy {
        password: String,
        port: Option<u16>,
    },
    /// RMT-17: stop the Easy page and close its clients.
    RemoteEasyOff,
    /// LNK-01: as `RemoteSetLogin`, for the network listener.
    LinkSet {
        password: String,
        port: u16,
    },
    LinkOff,
    /// RMT-08: from a phone only (`remote::parse_phone_command`); `None` switches Highlight off.
    RemoteHighlight {
        id: Option<FixtureId>,
    },
    /// IPC-50: lock or unlock the console; handled on the tick, never by the engine.
    LockSet {
        on: bool,
        /// `None`: the saved code (IPC-65).
        code: Option<String>,
    },
    /// AST-04: a client says who it is; `"assistant"` marks it. Handled on the client thread.
    Hello {
        client: Option<String>,
    },
    /// AST-05: the operator allows or stops the assistant; handled on the tick, never by the engine.
    AssistantAllow {
        on: bool,
    },
    /// IPC-67: Blind on or off; leaving fades the programmer onto the stage over `fade` seconds.
    Blind {
        on: bool,
        fade: f32,
        clear: bool,
    },
    /// IPC-67: `"confirm": true` on a stored change, so PRG-108 lets it through in Blind.
    Confirmed(Box<Command>),
    /// IPC-65: keep (`Some`) or forget (`None`) this console's lock code; refused while locked.
    LockSaveCode {
        code: Option<String>,
    },
    /// CTL-40: handled by the control layer on the tick, never by the engine.
    Control(ControlRequest),
    /// OUT-34: a new output node; the fields not given are the line's defaults (OUT-25).
    OutputAdd {
        line: UniverseId,
        enabled: bool,
        name: String,
        kind: NodeKind,
    },
    /// OUT-34: only the fields to change (`id`, `v` and `cmd` are not among them).
    OutputEdit {
        id: NodeId,
        change: serde_json::Map<String, serde_json::Value>,
    },
    OutputRemove {
        ids: Vec<NodeId>,
    },
    /// OUT-35: answered in the client thread.
    OutputPorts,
    FaderSet {
        playback: PlaybackId,
        level: f32,
        /// IPC-70: the fader of this cue of the unfolded list.
        cue: Option<CueNumber>,
    },
    /// IPC-70: unfold a cue list or chase onto the faders, `None` leaves.
    UnfoldSet {
        id: Option<PlaybackId>,
    },
    GrandMasterSet {
        level: f32,
    },
    /// PBK-03: show another page of playbacks.
    PageSet {
        page: u16,
    },
    /// IPC-13: the programmer commands map 1:1 onto engine methods.
    Select {
        fixture: FixtureId,
        /// IPC-42: a cell of the fixture (1-based); `None` = the whole fixture.
        cell: Option<u16>,
    },
    SelectGroup {
        group: GroupId,
    },
    Step {
        forward: bool,
    },
    Pattern {
        stages: usize,
    },
    /// IPC-48: the order tools, the grid (`Grid::default()` = off) and its shortcuts.
    Order(cmdmx_core::programmer::Order),
    Grid(cmdmx_core::programmer::Grid),
    GridShortcut(cmdmx_core::programmer::GridShortcut),
    /// IPC-48, PRG-81: put a cue's items in a new order.
    CueOrder {
        list: PlaybackId,
        cue: CueNumber,
        order: BTreeMap<Item, i64>,
    },
    All,
    /// PLN-34: empty the selection, keeping the programmer's values.
    Deselect,
    Clear,
    /// IPC-32: a masked and/or timed Clear.
    ClearWith {
        groups: Option<Vec<AttributeGroup>>,
        time: Option<f32>,
    },
    Locate {
        groups: Option<Vec<AttributeGroup>>,
    },
    Highlight {
        on: bool,
    },
    /// IPC-43: absent toggles, `Some(None)` turns Fan off, `Some(Some(c))` turns it on with `c`.
    Fan {
        curve: Option<Option<FanCurve>>,
    },
    /// FX-34: the effect commands, one per `Engine::effect_*`.
    /// FX-64: with the stack the entry joins (`Add` leaves the entries it lies on alone).
    EffectApply(cmdmx_core::effect::EffectApply, effect::Stack),
    EffectSet(cmdmx_core::effect::EffectSet),
    /// FX-86, FX-90: read a PNG or JPEG into the show.
    ImageImport {
        path: String,
    },
    ImageRename {
        id: cmdmx_core::image::ImageId,
        name: String,
    },
    ImageRemove {
        id: cmdmx_core::image::ImageId,
    },
    /// ZON-12: the media library; import and relink copy a file on a worker thread.
    /// MED-01: the files of one drop; a worker thread imports them, one undo step.
    MediaImport {
        paths: Vec<String>,
        /// TML-15: a timeline the files were dropped on; the first sound becomes its song.
        timeline: Option<cmdmx_core::playback::PlaybackId>,
    },
    /// MED-03: a library entry for an NDI source.
    MediaSourceAdd {
        ndi_name: String,
        name: Option<String>,
    },
    MediaTag {
        media: cmdmx_core::zone::MediaId,
        tags: Vec<String>,
    },
    MediaRemoveUnused,
    /// MED-05: a worker thread imports the new file.
    MediaReplace {
        media: cmdmx_core::zone::MediaId,
        path: String,
    },
    MediaRename {
        media: cmdmx_core::zone::MediaId,
        name: String,
    },
    MediaRemove {
        media: cmdmx_core::zone::MediaId,
    },
    MediaRelink {
        media: cmdmx_core::zone::MediaId,
        path: String,
    },
    /// MED-01: what the worker made of `MediaImport`; not from the wire.
    MediaAddedMany(
        Vec<cmdmx_core::zone::Media>,
        Option<cmdmx_core::playback::PlaybackId>,
    ),
    /// MED-05: what the worker made of `MediaReplace`; not from the wire.
    MediaReplaced {
        media: cmdmx_core::zone::MediaId,
        new: cmdmx_core::zone::Media,
    },
    /// ZON-12: what the worker made of `MediaRelink`; not from the wire.
    MediaRelinked {
        media: cmdmx_core::zone::MediaId,
        file: String,
    },
    /// IPC-72, ZON-01..07: the zone commands, one per `Engine::zone_*`; layers are 0-based,
    /// bottom first.
    /// ZON-19: no `rect` is the box around the placed fixtures; `template` fills the zone.
    ZoneCreate {
        name: String,
        rect: Option<Rect>,
        template: Option<cmdmx_core::zone::Template>,
        /// ZON-26: the plane of the view the zone is drawn in; absent is `Top`.
        plane: cmdmx_core::zone::Plane,
    },
    ZoneFromSelection {
        name: String,
        template: Option<cmdmx_core::zone::Template>,
        plane: cmdmx_core::zone::Plane,
    },
    /// ZON-14: handed to the main loop as `Event::NdiSources`, never applied.
    NdiSources,
    /// TML-18: the output (`Some(None)` is the default one) and the offset in ms of the song.
    TimecodeSet {
        output: Option<Option<crate::sound::Output>>,
        offset: Option<i32>,
    },
    /// TML-18: handed to the main loop as `Event::TimecodeDevices`, never applied.
    TimecodeDevices,
    /// TML-19: handed to the main loop as `Event::Waveform`, never applied.
    TimelineWaveform {
        media: cmdmx_core::zone::MediaId,
    },
    /// ZON-15: handed to the tick as `Event::Preview`, never applied.
    ZonePreview {
        zone: ZoneId,
        on: bool,
    },
    ZoneSet {
        zone: ZoneId,
        sets: Vec<ZoneSet>,
    },
    ZoneRename {
        zone: ZoneId,
        name: String,
    },
    ZoneOrder {
        zone: ZoneId,
        before: Option<ZoneId>,
    },
    ZoneDelete {
        zone: ZoneId,
    },
    ZoneExclude {
        zone: ZoneId,
        items: Vec<Item>,
    },
    ZoneInclude {
        zone: ZoneId,
        items: Vec<Item>,
    },
    ZoneLayerAdd {
        zone: ZoneId,
        content: Content,
        at: Option<usize>,
    },
    /// ZON-09: add an entry to a layer's content list (its index is the list's last).
    ZoneContentAdd {
        zone: ZoneId,
        layer: usize,
        content: Content,
    },
    ZoneLayerRemove {
        zone: ZoneId,
        layer: usize,
    },
    ZoneLayerMove {
        zone: ZoneId,
        layer: usize,
        to: usize,
    },
    ZoneLayerSet {
        zone: ZoneId,
        layer: usize,
        set: LayerSet,
    },
    EffectSelect {
        entry: cmdmx_core::effect::EntryId,
    },
    /// FX-64: take one entry out of the programmer.
    EffectRemove {
        entry: cmdmx_core::effect::EntryId,
    },
    EffectStop {
        group: Option<AttributeGroup>,
    },
    /// FX-72: record or edit a step effect.
    EffectSteps {
        op: cmdmx_core::effect::StepsOp,
        group: Option<AttributeGroup>,
    },
    EffectRestart,
    /// `at` is the receive time, set by `stamp`.
    EffectTap {
        at: f64,
    },
    EffectWheels {
        on: bool,
    },
    /// `groups` and `attribute` are never both set; neither means the active group.
    Off {
        groups: Option<Vec<AttributeGroup>>,
        attribute: Option<String>,
    },
    RemDim,
    Flip,
    Align(cmdmx_core::programmer::Align),
    SettingsProgrammer(ProgrammerSettingsChange),
    AttributeGroup {
        group: AttributeGroup,
    },
    Wheel {
        attribute: String,
        steps: i32,
        resolution: Resolution,
    },
    /// IPC-39: an absolute level on every target that has the attribute.
    ProgrammerSet {
        attribute: String,
        value: f32,
    },
    /// IPC-63: a typed value in the wheel's own unit, or a slot number.
    ProgrammerType {
        attribute: String,
        value: f32,
    },
    /// IPC-23
    Colour {
        hue: f32,
        saturation: f32,
    },
    /// IPC-46: a CTO/CTB step; the name is checked in `apply` so an unknown one is a warning.
    CtStep {
        step: String,
    },
    /// IPC-47: a LEE gel by number; the engine refuses an unknown one (PRG-68).
    Gel {
        number: u32,
    },
    /// IPC-47: answered in the client thread.
    LibraryGels,
    /// IPC-76: the kept `.gdtf` of a library profile, when it stands for the show's copy.
    LibraryGdtf {
        profile: String,
    },
    /// LIB-39: answered in the client thread.
    ProfileEmitter {
        name: String,
        cie: Option<[f32; 2]>,
    },
    /// IPC-18
    ColourModel {
        model: ColourModel,
    },
    Line {
        tokens: Vec<String>,
    },
    RecordGroup {
        group: GroupId,
        mode: Option<GroupRecordMode>,
    },
    /// IPC-61: one or several groups.
    DeleteGroup {
        groups: Vec<GroupId>,
    },
    CopyGroup {
        groups: Vec<GroupId>,
        to: GroupId,
        layout: Layout,
    },
    MoveGroup {
        groups: Vec<GroupId>,
        to: GroupId,
        layout: Layout,
        swap: bool,
    },
    GroupLegend {
        group: GroupId,
        legend: String,
    },
    /// LIB-14: answered by the client thread, never applied by the tick.
    Library(LibraryRequest),
    /// SHW-15: `New` and `SaveAs` reach the tick once their name is checked; `List` and `Open`
    /// are answered by the client thread.
    Show(ShowRequest),
    /// PAT-09: `profile` is the library's copy, attached by the client thread (`attach_profile`).
    PatchAdd {
        add: PatchAdd,
        profile: Option<Profile>,
        /// PAT-32: park the fixtures the new ones overlap instead of refusing.
        park_conflicting: bool,
        /// PAT-43: also make the type's `All` group and a count group.
        auto_groups: bool,
    },
    PatchMove {
        ids: Vec<FixtureId>,
        universe: UniverseId,
        address: u16,
        /// PAT-32.
        park_conflicting: bool,
    },
    /// PAT-29.
    PatchPark {
        ids: Vec<FixtureId>,
    },
    /// PAT-31.
    PatchUnpark {
        ids: Vec<FixtureId>,
    },
    PatchRemove {
        ids: Vec<FixtureId>,
    },
    PatchRenumber {
        ids: Vec<FixtureId>,
        number: u32,
    },
    PatchName {
        ids: Vec<FixtureId>,
        name: String,
    },
    PatchChangeMode {
        ids: Vec<FixtureId>,
        mode: String,
    },
    /// PAT-37, IPC-62: `library` is the library's copy of `profile`, attached by the client
    /// thread (`attach_profile`).
    PatchExchange {
        ids: Vec<FixtureId>,
        profile: String,
        mode: String,
        place: Option<(UniverseId, u16)>,
        library: Option<Profile>,
    },
    /// PAT-40, IPC-62: copy the range as parked fixtures, numbered from `number` or the next free.
    PatchCopy {
        ids: Vec<FixtureId>,
        number: Option<u32>,
    },
    /// PAT-41, IPC-62: the two equal-sized ranges trade addresses.
    PatchSwapAddresses {
        ids: Vec<FixtureId>,
        with: Vec<FixtureId>,
    },
    /// PAT-44, IPC-62: set the fields given of one attribute's behaviour on the range.
    PatchBehaviour {
        ids: Vec<FixtureId>,
        attribute: String,
        edit: BehaviourEdit,
    },
    /// PAT-48, IPC-69: hold (or release) what the output writes now; `None` is every attribute.
    PatchFreeze {
        ids: Vec<FixtureId>,
        attributes: Option<Vec<String>>,
        frozen: bool,
    },
    /// PAT-50, IPC-69: run a lamp macro on the range (live, no undo step).
    PatchMacro {
        ids: Vec<FixtureId>,
        r#macro: Macro,
    },
    /// PAT-44, IPC-62: every behaviour field of the range back to default.
    PatchBehaviourReset {
        ids: Vec<FixtureId>,
    },
    /// PLN-03, IPC-71.
    PatchPlace {
        ids: Vec<FixtureId>,
        edit: PlaceEdit,
    },
    PatchPlaceEach {
        places: Vec<(FixtureId, PlaceEdit)>,
    },
    PatchUnplace {
        ids: Vec<FixtureId>,
    },
    /// PLN-04: `ids` in the order given.
    PatchArrange {
        ids: Vec<FixtureId>,
        arrangement: Arrangement,
    },
    /// PLN-05
    PatchAlign {
        ids: Vec<FixtureId>,
        edge: Edge,
    },
    PatchDistribute {
        ids: Vec<FixtureId>,
        axis: Axis,
    },
    /// PLN-02
    SettingsPlan {
        plan_grid: f32,
    },
    /// PAT-46, IPC-62: send Pan to Tilt's channels and the other way round.
    PatchSwapPanTilt {
        ids: Vec<FixtureId>,
        swapped: bool,
    },
    /// PAT-55, IPC-62: keep the Grand Master, DBO and Rem Dim off these fixtures.
    PatchIgnoreMasters {
        ids: Vec<FixtureId>,
        on: bool,
    },
    /// PAT-42, IPC-62: `library` is the library's copy of `profile`, attached by the client
    /// thread (`attach_profile`).
    PatchUpdateProfile {
        profile: String,
        library: Option<Profile>,
    },
    PatchHandle {
        id: FixtureId,
        handle: Handle,
    },
    /// PAL-27: the palette commands name palettes by number and cells by window and handle.
    PaletteRecord(Record),
    /// IPC-67 (BLD-04): edit palette `number`; Save and Cancel end it.
    PaletteEdit {
        number: u32,
    },
    PaletteEditSave,
    PaletteEditCancel,
    PaletteApply {
        number: u32,
        timing: Timing,
    },
    PaletteInclude {
        number: u32,
    },
    /// IPC-61: one or several palettes.
    PaletteCopy {
        numbers: Vec<u32>,
        to: Cell,
        layout: Layout,
    },
    PaletteMove {
        numbers: Vec<u32>,
        to: Cell,
        layout: Layout,
        swap: bool,
    },
    PaletteRenumber {
        number: u32,
        to: u32,
    },
    PaletteDelete {
        numbers: Vec<u32>,
    },
    PaletteLegend {
        number: u32,
        legend: String,
        icon: Option<String>,
    },
    SettingsPalette {
        time: Option<f32>,
        overlap: Option<f32>,
        record_by: Option<RecordBy>,
    },
    /// PBK-36: the playback commands name playbacks by id and handles by page and slot.
    PlaybackRecord(PlaybackRecord),
    PlaybackFlash {
        id: PlaybackId,
        on: bool,
    },
    PlaybackSwop {
        id: PlaybackId,
        on: bool,
    },
    PlaybackLatch {
        id: PlaybackId,
    },
    PlaybackRelease {
        id: PlaybackId,
    },
    /// PBK-52: `playback.release` with a `scope`.
    PlaybackReleaseScope {
        scope: cmdmx_core::playback::ReleaseScope,
    },
    /// `playback.options` and `playback.times` both land here.
    PlaybackChange {
        id: PlaybackId,
        change: PlaybackChange,
    },
    PlaybackLegend {
        id: PlaybackId,
        legend: String,
        icon: Option<String>,
        halo: Option<TargetColour>,
    },
    /// IPC-61: one or several playbacks.
    PlaybackCopy {
        ids: Vec<PlaybackId>,
        page: u16,
        slot: u16,
        layout: Layout,
    },
    PlaybackMove {
        ids: Vec<PlaybackId>,
        page: u16,
        slot: u16,
        layout: Layout,
        swap: bool,
    },
    PlaybackDelete {
        ids: Vec<PlaybackId>,
    },
    PageLegend {
        page: u16,
        legend: String,
    },
    /// EZY-02: replaces the Easy view's sections.
    EasySet {
        sections: Vec<cmdmx_core::easy::Section>,
    },
    /// TML-35: an empty timeline; both of `handle` or none.
    TimelineCreate {
        handle: Option<(u16, u16)>,
        name: Option<String>,
    },
    TimelineSet {
        id: PlaybackId,
        change: TimelineChange,
    },
    TimelineTrack {
        id: PlaybackId,
        playback: PlaybackId,
        on: bool,
    },
    TimelinePut {
        id: PlaybackId,
        puts: Vec<Put>,
    },
    TimelineRemove {
        id: PlaybackId,
        items: Vec<u32>,
    },
    /// `by` in seconds.
    TimelineMove {
        id: PlaybackId,
        items: Vec<u32>,
        by: f64,
    },
    TimelineMarkers {
        id: PlaybackId,
        markers: Vec<Marker>,
    },
    TimelineTransport {
        id: PlaybackId,
        action: Transport,
    },
    /// `to` in seconds.
    TimelineSeek {
        id: PlaybackId,
        to: f64,
    },
    TimelineMute {
        id: PlaybackId,
        playback: PlaybackId,
        on: bool,
    },
    /// EZY-04: sets or clears the Easy code.
    EasyCode {
        code: Option<String>,
    },
    /// EZY-06, 07: a tap on a tile.
    EasyTap {
        section: usize,
        tile: usize,
        button: Option<cmdmx_core::easy::EasyButton>,
    },
    /// EZY-08: a level on a tile.
    EasyLevel {
        section: usize,
        tile: usize,
        level: f32,
    },
    /// EZY-04: asks to leave Easy mode; handled on the tick, answered to this client only.
    EasyLeave {
        code: Option<String>,
    },
    DboSet {
        on: bool,
    },
    SettingsPlayback(PlaybackSettingsChange),
    /// CUE-41: `id` `None` is the connected list (CUE-27).
    CuelistAction {
        id: Option<PlaybackId>,
        action: ListAction,
        /// CUE-68: the receive time, set by `stamp`; `None` before it.
        at: Option<f64>,
    },
    CuelistConnect {
        id: PlaybackId,
    },
    /// IPC-25: `at` is the receive time, set by `stamp`.
    PlaybackButton {
        id: PlaybackId,
        button: HandleButton,
        on: bool,
        at: f64,
        /// IPC-70: the button of this cue of the unfolded list.
        cue: Option<CueNumber>,
    },
    PlaybackTap {
        id: PlaybackId,
        at: f64,
    },
    PlaybackBpm {
        id: PlaybackId,
        bpm: f32,
    },
    /// CUE-65: `None` is the connected list.
    ChaseSpeed {
        id: Option<PlaybackId>,
        steps: i32,
    },
    ChaseXfade {
        id: Option<PlaybackId>,
        steps: i32,
    },
    /// CUE-66: `None` is the connected list.
    ChaseDirection {
        id: Option<PlaybackId>,
        direction: cmdmx_core::playback::Direction,
    },
    /// `playback.options` with a `list`, `chase` or `master` object: merged with the stored
    /// value by the tick (IPC-27).
    PlaybackOptions {
        id: PlaybackId,
        change: PlaybackChange,
        list: Option<ListPatch>,
        chase: Option<ChasePatch>,
        master: Option<MasterPatch>,
    },
    /// `cue.times`, `cue.legend` and `cue.track` all land here.
    CueEdit {
        id: PlaybackId,
        cue: CueNumber,
        change: CueChange,
    },
    /// `cue.times` with `cues`: one change to several cues, one undo step (IPC-56).
    CueTimes {
        id: PlaybackId,
        cues: Vec<CueNumber>,
        change: CueChange,
    },
    /// IPC-61: one or several cues.
    CueDelete {
        id: PlaybackId,
        cues: Vec<CueNumber>,
    },
    CueRenumber {
        id: PlaybackId,
        cue: CueNumber,
        to: CueNumber,
    },
    CueRenumberAll {
        id: PlaybackId,
    },
    CueCopy {
        id: PlaybackId,
        cue: CueNumber,
        to: CueNumber,
    },
    /// CUE-69: `cue.move` / `cue.copy` with `cues`: a block to a number or "end", of this list
    /// or of `target`.
    CueBlock {
        id: PlaybackId,
        cues: Vec<CueNumber>,
        to: BlockTo,
        target: Option<PlaybackId>,
        copy: bool,
    },
    /// CTL-40: handed to the tick as `Event::ControlMapping`, never applied.
    ControlMapping {
        name: String,
    },
    /// IPC-24: handed to the tick as `Event::CueView`, never applied.
    CueView {
        id: PlaybackId,
        cue: CueNumber,
    },
    /// IPC-54: handed to the tick as `Event::Usage`, never applied.
    Usage(Usage),
    /// IPC-69 (OUT-44): handed to the tick as `Event::RdmDiscover`, never applied.
    RdmDiscover {
        node: Option<NodeId>,
    },
    /// IPC-69 (OUT-45): live; the worker does the SET, `run` never sees it.
    Rdm {
        uid: cmdmx_protocols::rdm::Uid,
        set: crate::rdm::Set,
    },
    /// IPC-69 (PAT-51): `adds` is planned by the client thread (`rdm::plan_patch`); empty on parse.
    PatchRdm {
        uids: Vec<cmdmx_protocols::rdm::Uid>,
        profile: Option<String>,
        mode: Option<String>,
        adds: Vec<crate::rdm::RdmAdd>,
    },
    /// PAT-53: read by the client thread and handed to the tick as `Event::ImportMvr`, never applied.
    PatchImportMvr {
        path: String,
        offset: [f32; 3],
        skip: std::collections::BTreeSet<String>,
        dry_run: bool,
    },
    /// IPC-60: handed to the tick as `Event::Why`, never applied.
    Why(FixtureId),
    /// IPC-59: handed to the tick as `Event::Watch`, never applied.
    OutputWatch(Option<crate::live::View>),
    /// IPC-64: handed to the tick as `Event::Surface`, never applied.
    SurfaceFollow {
        on: bool,
    },
    SurfaceArmed {
        function: Option<String>,
    },
    /// IPC-57: handed to the tick as `Event::UpdateTargets`, never applied.
    UpdateTargets,
    /// PBK-49, IPC-57: store into the ticked cues and palettes; both lists may be empty on the
    /// wire, the engine refuses no targets.
    Update {
        playbacks: Vec<UpdateTarget>,
        palettes: Vec<u32>,
        update_mode: Option<UpdateMode>,
    },
    /// IPC-37: handed to the tick as `Event::PatchProfile`, never applied.
    PatchProfile {
        profile: String,
    },
    /// IPC-38: the show's copy of a profile; the tick also writes the library file.
    ProfileSave(Profile),
    /// SHW-25: handed to the tick as `Event::ShowReport`, never applied.
    ShowReport,
    /// SHW-49: handed to the tick as `Event::ShowExportMvr`, never applied.
    ShowExportMvr {
        path: String,
    },
    CueRemove {
        id: PlaybackId,
        cue: CueNumber,
        item: Item,
        attribute: Option<String>,
    },
    /// PBK-48, IPC-57: put a cue's own values and effects in the programmer.
    PlaybackInclude {
        id: PlaybackId,
        cue: Option<CueNumber>,
        mask: Option<Vec<AttributeGroup>>,
    },
    /// CUE-61, IPC-57: move a hard value (or all of an item's) off or back on.
    CueOff {
        id: PlaybackId,
        cue: CueNumber,
        item: Item,
        attribute: Option<String>,
        off: bool,
    },
    /// CUE-59: take a hard effect entry out of a cue.
    CueRemoveEffect {
        id: PlaybackId,
        cue: CueNumber,
        entry: effect::EntryId,
    },
    /// IPC-26: `number` `None` is the lowest free one.
    MasterRecord {
        page: u16,
        slot: u16,
        kind: MasterKind,
        number: Option<u8>,
    },
    /// GRM-15: a group master for a group, on an empty handle.
    GroupMasterRecord {
        page: u16,
        slot: u16,
        group: GroupId,
    },
    /// GRM-21 (IPC-57): change the group of a group master.
    MasterGroup {
        id: PlaybackId,
        group: GroupId,
    },
    /// IPC-30: handled by the tick's `run`, never by `apply`.
    Undo,
    Redo,
}

/// IPC-31: the next undo and redo step, `None` when there is none.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct UndoInfo {
    pub undo: Option<String>,
    pub redo: Option<String>,
    /// The number of the step Undo would take back.
    pub step: Option<u64>,
    /// The highest number given so far.
    pub last: u64,
    /// New at every start of the daemon; shared, so the tick does not copy it.
    #[serde(serialize_with = "serialize_str")]
    pub run: Arc<str>,
    /// Who made `step`.
    pub by: Option<Author>,
}

fn serialize_str<S: serde::Serializer>(s: &Arc<str>, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(s)
}

/// IPC-27: the fields of `playback.options` `list`, each optional.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ListPatch {
    tracking: Option<bool>,
    fader: Option<ListFader>,
    fire_first_cue: Option<bool>,
    #[serde(rename = "loop")]
    looping: Option<LoopAction>,
    move_in_dark: Option<MoveInDark>,
    mid_delay: Option<f32>,
    mid_fade: Option<f32>,
}

impl ListPatch {
    pub fn over(&self, mut o: ListOptions) -> ListOptions {
        o.tracking = self.tracking.unwrap_or(o.tracking);
        o.fader = self.fader.unwrap_or(o.fader);
        o.fire_first_cue = self.fire_first_cue.unwrap_or(o.fire_first_cue);
        o.looping = self.looping.unwrap_or(o.looping);
        o.move_in_dark = self.move_in_dark.unwrap_or(o.move_in_dark);
        o.mid_delay = self.mid_delay.unwrap_or(o.mid_delay);
        o.mid_fade = self.mid_fade.unwrap_or(o.mid_fade);
        o
    }
}

/// IPC-27: the fields of `playback.options` `chase`, each optional.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ChasePatch {
    bpm: Option<f32>,
    crossfade: Option<f32>,
    direction: Option<Direction>,
    #[serde(rename = "loop")]
    looping: Option<LoopAction>,
    speed_source: Option<SpeedSource>,
}

impl ChasePatch {
    pub fn over(&self, mut o: ChaseOptions) -> ChaseOptions {
        o.bpm = self.bpm.unwrap_or(o.bpm);
        o.crossfade = self.crossfade.unwrap_or(o.crossfade);
        o.direction = self.direction.unwrap_or(o.direction);
        o.looping = self.looping.unwrap_or(o.looping);
        o.speed_source = self.speed_source.unwrap_or(o.speed_source);
        o
    }
}

/// IPC-27: the fields of `playback.options` `master`, each optional; the ones that do not
/// belong to the stored master's kind are refused.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MasterPatch {
    number: Option<u8>,
    bpm: Option<f32>,
    multiplier: Option<f32>,
    fader: Option<BpmFader>,
    fader_max: Option<f32>,
    rate_scale: Option<u16>,
    /// FX-60: a size master's scale, 100 or 200.
    size_scale: Option<u16>,
    /// GRM-15: `Unknown` is refused when the command is parsed.
    mode: Option<GroupMode>,
    scale: Option<u16>,
    enabled: Option<bool>,
}

impl MasterPatch {
    pub fn over(&self, master: Master) -> Result<Master, CoreError> {
        let wrong = |what: &str| CoreError::InvalidOption(format!("{what} (not on a {master})"));
        let group_only = self.mode.is_some()
            || self.scale.is_some()
            || self.enabled.is_some()
            || self.size_scale.is_some();
        match master.clone() {
            Master::Bpm(mut m) => {
                if self.rate_scale.is_some() || group_only {
                    return Err(wrong("rate_scale, mode, scale or enabled"));
                }
                m.number = self.number.unwrap_or(m.number);
                m.bpm = self.bpm.unwrap_or(m.bpm);
                m.multiplier = self.multiplier.unwrap_or(m.multiplier);
                m.fader = self.fader.unwrap_or(m.fader);
                m.fader_max = self.fader_max.unwrap_or(m.fader_max);
                Ok(Master::Bpm(m))
            }
            Master::Rate(mut m) => {
                let bpm_only = [self.bpm, self.multiplier, self.fader_max];
                if self.fader.is_some() || bpm_only.iter().any(Option::is_some) || group_only {
                    return Err(wrong("a BPM, mode, scale or enabled field"));
                }
                m.number = self.number.unwrap_or(m.number);
                m.rate_scale = self.rate_scale.unwrap_or(m.rate_scale);
                Ok(Master::Rate(m))
            }
            Master::Group(mut m) => {
                let other = [self.bpm, self.multiplier, self.fader_max];
                if self.number.is_some()
                    || self.fader.is_some()
                    || self.rate_scale.is_some()
                    || self.size_scale.is_some()
                    || other.iter().any(Option::is_some)
                {
                    return Err(wrong("a speed master field"));
                }
                m.mode = self.mode.unwrap_or(m.mode);
                m.scale = self.scale.unwrap_or(m.scale);
                m.enabled = self.enabled.unwrap_or(m.enabled);
                Ok(Master::Group(m))
            }
            Master::Size(mut m) => {
                let other = [self.bpm, self.multiplier, self.fader_max];
                if self.rate_scale.is_some()
                    || self.fader.is_some()
                    || other.iter().any(Option::is_some)
                    || self.mode.is_some()
                    || self.scale.is_some()
                    || self.enabled.is_some()
                {
                    return Err(wrong("anything but size_scale and number"));
                }
                m.number = self.number.unwrap_or(m.number);
                m.size_scale = self.size_scale.unwrap_or(m.size_scale);
                Ok(Master::Size(m))
            }
        }
    }
}

/// CTL-40: the `control.*` commands. `control.mapping` is answered through `Event::ControlMapping`.
#[derive(Debug, Clone, PartialEq)]
pub enum ControlRequest {
    Enable {
        device: String,
        on: bool,
    },
    Assign {
        device: String,
        mapping: String,
    },
    Learn {
        action: cmdmx_control::action::Action,
        mapping: Option<String>,
    },
    LearnCancel,
    /// CTL-53: a Stream Deck's brightness, 0..=100 (refused above).
    /// CTL-67: and/or the deck page it shows (1..=its pages).
    Deck {
        device: String,
        brightness: Option<u8>,
        page: Option<u16>,
    },
    /// CTL-31: the order of the Mackie units.
    Order {
        devices: Vec<String>,
    },
    /// `change` holds `input` and the fields to change; they go over the stored binding.
    Binding {
        mapping: String,
        change: serde_json::Map<String, serde_json::Value>,
    },
    /// CTL-67: `deck_page` picks among the pages of a deck key (default 1).
    Unbind {
        mapping: String,
        input: cmdmx_control::mapping::Input,
        deck_page: u16,
    },
    MappingNew {
        name: String,
        device: String,
    },
    MappingRename {
        name: String,
        to: String,
    },
    MappingDuplicate {
        name: String,
        to: String,
    },
    MappingDevice {
        name: String,
        device: String,
    },
    MappingDelete {
        name: String,
    },
    /// CTL-71: remove every deck binding of one page.
    DeckClear {
        mapping: String,
        deck_page: u16,
    },
    MappingImport {
        json: String,
        replace: bool,
    },
    /// The settings to change (CTL-35); checked as a whole when applied, a refusal changes nothing.
    Osc(serde_json::Map<String, serde_json::Value>),
}

/// LIB-14: the fixture library requests.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryRequest {
    Search {
        query: String,
    },
    /// LIB-20
    Manufacturers {
        query: Option<String>,
    },
    /// LIB-21: at least one of the two is given.
    Models {
        manufacturer: Option<String>,
        query: Option<String>,
    },
    ImportReport {
        manufacturer: String,
        model: String,
    },
    Profile {
        manufacturer: String,
        model: String,
    },
    SaveProfile(Profile),
    SaveChannelList(ChannelList),
    /// LIB-41: remove a user profile.
    DeleteProfile {
        manufacturer: String,
        model: String,
    },
    /// LIB-42: save a copy of any entry as a user profile under a new model name.
    DuplicateProfile {
        manufacturer: String,
        model: String,
        new_model: String,
    },
    /// LIB-34, IPC-45
    ImportGdtf {
        path: String,
    },
    /// LNK-11: the file's name and bytes, sent from Mac 2.
    ImportGdtfData {
        name: String,
        data: Vec<u8>,
    },
}

pub enum SurfaceReq {
    /// `Some` is the client's own queue; `None` stops following.
    Follow(Option<SyncSender<String>>),
    Armed(Option<String>),
}

/// IPC-64: tells the tick this client is gone, however its thread ends.
struct StopFollowing<'a>(&'a Sender<Event>, u64);

impl Drop for StopFollowing<'_> {
    fn drop(&mut self) {
        drop(self.0.send(Event::Surface {
            client: self.1,
            req: SurfaceReq::Follow(None),
        }));
    }
}

/// LNK-04: tells the tick this network client is gone, however its thread ends.
struct LinkGone<'a>(&'a Sender<Event>, u64);

impl Drop for LinkGone<'_> {
    fn drop(&mut self) {
        drop(
            self.0
                .send(Event::LinkClient(crate::link::ClientEvent::Left {
                    id: self.1,
                })),
        );
    }
}

impl Peer {
    fn mac1(&self) -> &str {
        match self {
            Peer::Network { mac1, .. } => mac1,
            Peer::Loopback => "",
        }
    }
}

/// AST-04: tells the tick this assistant client is gone, however its thread ends.
struct AssistantGone<'a>(&'a Sender<Event>);

impl Drop for AssistantGone<'_> {
    fn drop(&mut self) {
        drop(self.0.send(Event::Assistant(false)));
    }
}

pub enum Event {
    /// IPC-31: an event from a client that is not the app on this Mac, with who it is.
    From(Author, Box<Event>),
    Connected(SyncSender<Vec<String>>),
    Command(Command),
    /// AST-04: an assistant client connected (`true`) or went.
    Assistant(bool),
    /// AST-05, AST-07: a command from an assistant client; `line` is its log line.
    AssistantCommand {
        cmd: Command,
        line: String,
    },
    /// SHW-15: a show read by the client thread, to be switched to.
    ShowOpened(Box<Opened>),
    /// SHW-15: a refused show request, for every client (IPC-06).
    Warning(String),
    /// SHW-27: another show, read by the client thread; the contents go to `reply` only.
    MergeRead {
        name: String,
        show: Box<cmdmx_core::show::Show>,
        reply: SyncSender<String>,
    },
    /// SHW-31: merge (or plan) from another show read by the client thread; the plan goes to
    /// `reply`, and a real merge also tells every client.
    Merge {
        name: String,
        show: Box<cmdmx_core::show::Show>,
        request: cmdmx_core::merge::Request,
        dry_run: bool,
        reply: SyncSender<String>,
    },
    /// PAT-53: an MVR read by the client thread. A dry run answers `reply` with the plan; an import
    /// patches it as one undo step, then the profiles and the stage copy are written off the tick.
    ImportMvr {
        name: String,
        bytes: Vec<u8>,
        mvr: Box<cmdmx_core::mvr::Mvr>,
        sources: std::collections::BTreeMap<String, Result<cmdmx_core::mvr::Source, String>>,
        request: cmdmx_core::mvr::Request,
        dry_run: bool,
        reply: SyncSender<String>,
    },
    /// IPC-24: the answer goes to `reply`, the asking client's own queue, and nowhere else.
    CueView {
        id: PlaybackId,
        cue: CueNumber,
        reply: SyncSender<String>,
    },
    /// IPC-54: the answer goes to `reply`, the asking client's own queue.
    Usage {
        query: Usage,
        reply: SyncSender<String>,
    },
    /// IPC-69 (OUT-44): the answer goes to the asking client only, once the worker has asked.
    RdmDiscover {
        node: Option<NodeId>,
        reply: SyncSender<String>,
    },
    /// EZY-04: the answer goes to the asking client only.
    EasyLeave {
        code: Option<String>,
        reply: SyncSender<String>,
    },
    /// IPC-60: the answer goes to the asking client only.
    Why {
        fixture: FixtureId,
        reply: SyncSender<String>,
    },
    /// IPC-59: what this client watches from now on; `None` ends it.
    Watch {
        client: u64,
        view: Option<crate::live::View>,
        reply: SyncSender<String>,
    },
    /// ZON-14: a client wants the NDI sources for 10 s more.
    NdiSources,
    /// TML-18: a client wants the sound outputs for 10 s more.
    TimecodeDevices,
    /// TML-19: the waveform of a song, made by a worker and answered to `reply`.
    Waveform {
        media: cmdmx_core::zone::MediaId,
        reply: SyncSender<String>,
    },
    /// ZON-15: this client's preview of a zone, on or off.
    Preview {
        client: u64,
        zone: ZoneId,
        on: bool,
        reply: SyncSender<String>,
    },
    /// IPC-64: what this client asks of the surface; sent on its own, and when it disconnects.
    Surface {
        client: u64,
        req: SurfaceReq,
    },
    /// IPC-57: the answer goes to the asking client only.
    UpdateTargets {
        reply: SyncSender<String>,
    },
    /// IPC-37: the answer goes to the asking client only.
    PatchProfile {
        key: String,
        reply: SyncSender<String>,
    },
    /// IPC-76: the tick answers with the show's copy of the profile (if any) and does no I/O.
    ProfileCopy {
        key: String,
        reply: SyncSender<Option<Profile>>,
    },
    /// SHW-25: the tick renders the report; the writer answers the path to `reply`.
    ShowReport {
        reply: SyncSender<String>,
    },
    /// SHW-49: the tick builds the show; a worker writes the MVR and answers `reply`.
    ShowExportMvr {
        path: String,
        reply: SyncSender<String>,
    },
    /// IPC-38: the tick saves the profile into the show; the outcome of the library write
    /// goes to `reply`.
    ProfileSave {
        profile: Profile,
        reply: SyncSender<String>,
    },
    /// CTL-40: the answer to `control.mapping`, to the asking client only.
    ControlMapping {
        name: String,
        reply: SyncSender<String>,
    },
    /// RMT-01, 02: the remote's login (already hashed) or off; allowed while locked.
    Remote(crate::remote::Request),
    /// LNK-01, 05: the network listener's password (already hashed) or off; allowed while locked.
    Link(crate::link::Request),
    /// LNK-04: a network client logged in or its thread ended.
    LinkClient(crate::link::ClientEvent),
}

/// An unsigned integer field that fits `T`.
fn uint<T: TryFrom<u64>>(v: &serde_json::Value, key: &str) -> Result<T, String> {
    v.get(key)
        .and_then(|n| n.as_u64())
        .and_then(|n| T::try_from(n).ok())
        .ok_or_else(|| format!("missing or invalid \"{key}\""))
}

/// IPC-48: `programmer.grid` with a `shortcut` or the grid's own fields (absent = default).
fn grid_command(v: &serde_json::Value) -> Result<Command, String> {
    use cmdmx_core::programmer::{Grid, GridShortcut as S};
    let Some(shortcut) = opt_string(v, "shortcut")? else {
        let d = Grid::default();
        return Ok(Command::Grid(Grid {
            wings: opt_uint(v, "wings")?.unwrap_or(d.wings),
            groups: opt_uint(v, "groups")?.unwrap_or(d.groups),
            blocks: opt_uint(v, "blocks")?.unwrap_or(d.blocks),
            flip: if v.get("flip").is_some() {
                boolean(v, "flip")?
            } else {
                d.flip
            },
        }));
    };
    Ok(Command::GridShortcut(match shortcut.as_str() {
        "OddEven" => S::OddEven,
        "OneIn" => S::OneIn(uint(v, "n")?),
        "NIn" => S::NInM(uint(v, "n")?, uint(v, "m")?),
        "Blocks" => S::Blocks(uint(v, "n")?),
        "Divide" => S::Divide(uint(v, "n")?),
        "OutsideIn" => S::OutsideIn,
        "InsideOut" => S::InsideOut,
        "Off" => S::Off,
        other => return Err(format!("unknown grid shortcut {other:?}")),
    }))
}

/// IPC-42: an item on the wire, an integer (whole fixture) or a `"901.2"` string (one cell).
fn wire_item(v: &serde_json::Value, key: &str) -> Result<Item, String> {
    match v.get(key) {
        Some(serde_json::Value::String(s)) => s.parse(),
        _ => uint(v, key).map(Item::fixture),
    }
}

/// IPC-42, 72: an array of wire items (`251`, `"901.2"`).
fn wire_items(v: &serde_json::Value, key: &str) -> Result<Vec<Item>, String> {
    let bad = || format!("invalid \"{key}\" (expected an array of items: 251 or \"901.2\")");
    (v.get(key).and_then(|a| a.as_array()))
        .ok_or_else(bad)?
        .iter()
        .map(|i| match i {
            serde_json::Value::String(s) => s.parse::<Item>().map_err(|_| bad()),
            n => n
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .map(Item::fixture)
                .ok_or_else(bad),
        })
        .collect()
}

/// IPC-72: `param` and `value` as the externally tagged `{param: value}` of `T`.
fn param_value<T: serde::de::DeserializeOwned>(
    v: &serde_json::Value,
    what: &str,
) -> Result<T, String> {
    let param = string(v, "param")?;
    let value = (v.get("value")).ok_or_else(|| "missing \"value\"".to_string())?;
    serde_json::from_value(serde_json::json!({ param.as_str(): value }))
        .map_err(|e| format!("invalid {what} \"{param}\": {e}"))
}

/// IPC-40: exactly one of `id` (one fixture) or `ids` (an array of fixture ids).
fn ids_or_id(v: &serde_json::Value) -> Result<Vec<FixtureId>, String> {
    match (v.get("id"), v.get("ids")) {
        (Some(_), None) => Ok(vec![uint(v, "id")?]),
        (None, Some(t)) => t
            .as_array()
            .and_then(|a| a.iter().map(|n| n.as_u64()?.try_into().ok()).collect())
            .ok_or_else(|| "invalid \"ids\" (expected an array of fixture ids)".to_string()),
        _ => Err("expected exactly one of \"id\" or \"ids\"".to_string()),
    }
}

/// IPC-61: exactly one of `one` (a value) or `many` (a non-empty array), parsed by `el`.
fn one_or_list<T>(
    v: &serde_json::Value,
    one: &str,
    many: &str,
    el: impl Fn(&serde_json::Value) -> Option<T>,
) -> Result<Vec<T>, String> {
    match (v.get(one), v.get(many)) {
        (Some(x), None) => el(x)
            .map(|t| vec![t])
            .ok_or_else(|| format!("invalid \"{one}\"")),
        (None, Some(t)) => t
            .as_array()
            .and_then(|a| a.iter().map(el).collect())
            .filter(|l: &Vec<T>| !l.is_empty())
            .ok_or_else(|| format!("invalid \"{many}\" (expected a non-empty array)")),
        _ => Err(format!("expected exactly one of \"{one}\" or \"{many}\"")),
    }
}

/// IPC-61: `one_or_list` of unsigned integers.
fn uint_list<T: TryFrom<u64>>(
    v: &serde_json::Value,
    one: &str,
    many: &str,
) -> Result<Vec<T>, String> {
    one_or_list(v, one, many, |n| n.as_u64()?.try_into().ok())
}

/// A number field in 0.0..=1.0.
fn unit(v: &serde_json::Value, key: &str) -> Result<f32, String> {
    v.get(key)
        .and_then(|n| n.as_f64())
        .map(|n| n as f32)
        .filter(|n| (0.0..=1.0).contains(n))
        .ok_or_else(|| format!("missing or invalid \"{key}\" (expected 0.0 to 1.0)"))
}

/// TML-18: `timecode.set {output?: {uid, name}|null, offset?: whole ms}`; at least one of the two,
/// nothing else. The range of the offset is the sound's to refuse.
fn parse_timecode_set(v: &serde_json::Value) -> Result<Command, String> {
    for key in v.as_object().into_iter().flat_map(|o| o.keys()) {
        if !matches!(key.as_str(), "v" | "cmd" | "confirm" | "output" | "offset") {
            return Err(format!("unknown field \"{key}\""));
        }
    }
    let output = match v.get("output") {
        None => None,
        Some(serde_json::Value::Null) => Some(None),
        Some(o) => {
            let uid = string(o, "uid").map_err(|e| format!("output: {e}"))?;
            let name = opt_string(o, "name")
                .map_err(|e| format!("output: {e}"))?
                .unwrap_or_default();
            if !(1..=256).contains(&uid.chars().count()) || name.chars().count() > 256 {
                return Err(
                    "output: a uid of 1 to 256 characters and a name of at most 256".into(),
                );
            }
            Some(Some(crate::sound::Output { uid, name }))
        }
    };
    let offset = match v.get("offset") {
        None => None,
        Some(n) => Some(
            (n.as_i64().and_then(|n| i32::try_from(n).ok()))
                .ok_or("\"offset\" is a whole number of milliseconds")?,
        ),
    };
    if output.is_none() && offset.is_none() {
        return Err("send an \"output\", an \"offset\" or both".into());
    }
    Ok(Command::TimecodeSet { output, offset })
}

/// A string field.
fn string(v: &serde_json::Value, key: &str) -> Result<String, String> {
    v.get(key)
        .and_then(|s| s.as_str())
        .map(String::from)
        .ok_or_else(|| format!("missing or invalid \"{key}\""))
}

/// LNK-11: a GDTF import names a `path` on this Mac, or sends `name` and base64 `data`; never both.
fn parse_import_gdtf(v: &serde_json::Value) -> Result<Command, String> {
    const MAX: usize = 30 * 1024 * 1024;
    if v.get("data").is_none() {
        return Ok(Command::Library(LibraryRequest::ImportGdtf {
            path: string(v, "path")?,
        }));
    }
    if v.get("path").is_some() {
        return Err("send either \"path\" or \"data\", not both".into());
    }
    let name = string(v, "name")?;
    if name.is_empty() {
        return Err("missing or invalid \"name\"".into());
    }
    let text = string(v, "data")?;
    // Base64 is 4 characters for 3 bytes: check before decoding.
    if text.len() / 4 * 3 > MAX + 2 {
        return Err("the file is over 30 MB".into());
    }
    let data = data_encoding::BASE64
        .decode(text.as_bytes())
        .map_err(|_| "\"data\" is not base64".to_string())?;
    if data.len() > MAX {
        return Err("the file is over 30 MB".into());
    }
    Ok(Command::Library(LibraryRequest::ImportGdtfData {
        name,
        data,
    }))
}

/// A JSON array of strings; `key` names it in the error. `media.import` needs at least one.
fn string_list(v: &serde_json::Value, key: &str) -> Result<Vec<String>, String> {
    let list: Option<Vec<String>> = v
        .as_array()
        .and_then(|a| a.iter().map(|s| s.as_str().map(String::from)).collect());
    match list {
        Some(l) if key != "paths" || !l.is_empty() => Ok(l),
        _ => Err(format!("invalid \"{key}\" (expected an array of strings)")),
    }
}

/// PAT-53: `path`, an optional `offset {x, y, z}` in metres and an optional `skip` list of uuids.
fn parse_import_mvr(v: &serde_json::Value, dry_run: bool) -> Result<Command, String> {
    let offset = match v.get("offset") {
        None => [0.0; 3],
        Some(o) if o.is_object() => {
            let axis = |k| opt_f32(o, k).map(Option::unwrap_or_default);
            [axis("x")?, axis("y")?, axis("z")?]
        }
        Some(_) => return Err("invalid \"offset\" (expected {x, y, z} in metres)".into()),
    };
    let skip = match v.get("skip") {
        None => Vec::new(),
        Some(list) => string_list(list, "skip")?,
    };
    Ok(Command::PatchImportMvr {
        path: string(v, "path")?,
        offset,
        skip: skip.iter().map(|u| u.to_lowercase()).collect(),
        dry_run,
    })
}

/// An optional string field: absent is `None`, present but not a string is an error.
fn opt_string(v: &serde_json::Value, key: &str) -> Result<Option<String>, String> {
    v.get(key).map(|_| string(v, key)).transpose()
}

/// A UID field, `"MMMM:DDDDDDDD"`.
fn rdm_uid(v: &serde_json::Value, key: &str) -> Result<cmdmx_protocols::rdm::Uid, String> {
    string(v, key)?
        .parse()
        .map_err(|_| format!("invalid \"{key}\" (expected a UID like 4150:0000002A)"))
}

/// An optional unsigned integer field: absent is `None`, present but invalid is an error.
fn opt_uint<T: TryFrom<u64>>(v: &serde_json::Value, key: &str) -> Result<Option<T>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(_) => uint(v, key).map(Some),
    }
}

/// ZON-19: `template` (and for `Video` its `media`); absent is an empty zone.
fn zone_template(v: &serde_json::Value) -> Result<Option<cmdmx_core::zone::Template>, String> {
    use cmdmx_core::zone::Template;
    let Some(t) = v.get("template") else {
        return Ok(None);
    };
    Ok(Some(match t.as_str() {
        Some("Ambilight") => Template::Ambilight {
            source: match v.get("ndi") {
                None | Some(serde_json::Value::Null) => None,
                Some(_) => Some(string(v, "ndi")?),
            },
        },
        Some("ColourWave") => Template::ColourWave,
        Some("Ripple") => Template::Ripple,
        Some("Text") => Template::Text,
        Some("Video") => Template::Video {
            media: opt_uint(v, "media")?,
        },
        _ => return Err("\"template\" is Ambilight, ColourWave, Ripple, Text or Video".into()),
    }))
}

/// An optional flag: absent is `false`, present but not a bool is an error.
fn opt_bool(v: &serde_json::Value, key: &str) -> Result<bool, String> {
    match v.get(key) {
        None => Ok(false),
        Some(b) => b
            .as_bool()
            .ok_or_else(|| format!("invalid \"{key}\" (expected true or false)")),
    }
}

/// An optional number field: absent is `None`, present but not a number is an error.
fn opt_f32(v: &serde_json::Value, key: &str) -> Result<Option<f32>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(n) => n
            .as_f64()
            .map(|n| Some(n as f32))
            .ok_or_else(|| format!("invalid \"{key}\" (expected a number)")),
    }
}

/// ZON-26: the optional `plane` of a zone to make; absent is `Top`.
fn zone_plane(v: &serde_json::Value) -> Result<cmdmx_core::zone::Plane, String> {
    match v.get("plane") {
        None => Ok(cmdmx_core::zone::Plane::Top),
        Some(_) => field(
            v,
            "plane",
            "a plane (Top, Front, Side, Volume or a Tilted object)",
        ),
    }
}

/// A field that deserialises as `T` (a cell, an enum).
fn field<T: serde::de::DeserializeOwned>(
    v: &serde_json::Value,
    key: &str,
    expected: &str,
) -> Result<T, String> {
    v.get(key)
        .and_then(|f| serde_json::from_value(f.clone()).ok())
        .ok_or_else(|| format!("missing or invalid \"{key}\" (expected {expected})"))
}

/// FX-34: exactly one of `look`, `shape` (with an optional `attribute`) or `palette`.
fn effect_apply(v: &serde_json::Value) -> Result<EffectApply, String> {
    match (v.get("look"), v.get("shape"), v.get("palette")) {
        (Some(_), None, None) => string(v, "look").map(EffectApply::Look),
        (None, Some(_), None) => Ok(EffectApply::Shape {
            shape: field(v, "shape", "a shape such as {\"Wave\": \"Sine\"}")?,
            attribute: opt_string(v, "attribute")?,
        }),
        (None, None, Some(_)) => uint(v, "palette").map(EffectApply::Palette),
        _ => Err("effect.apply needs exactly one of \"look\", \"shape\" or \"palette\"".into()),
    }
}

/// PLN-03: the optional `x`, `y`, `z` and `rot` of a place.
fn place_edit(v: &serde_json::Value) -> Result<PlaceEdit, String> {
    Ok(PlaceEdit {
        x: opt_f32(v, "x")?,
        y: opt_f32(v, "y")?,
        z: opt_f32(v, "z")?,
        rot: opt_f32(v, "rot")?,
        tilt: opt_f32(v, "tilt")?,
        roll: opt_f32(v, "roll")?,
        cell_pitch: opt_f32(v, "cell_pitch")?,
    })
}

/// A number field (any f32).
fn number(v: &serde_json::Value, key: &str) -> Result<f32, String> {
    opt_f32(v, key)?.ok_or_else(|| format!("missing \"{key}\""))
}

/// CUE-02: a cue number, a JSON number of 0.001–9999.999 with at most three decimals.
fn cue_number(v: &serde_json::Value, key: &str) -> Result<CueNumber, String> {
    (v.get(key).and_then(|n| n.as_f64()).and_then(CueNumber::new)).ok_or_else(|| {
        format!("missing or invalid \"{key}\" (expected a cue number, 0.001 to 9999.999)")
    })
}

/// IPC-57: the `playbacks` of `update`, each `{id, cue}`; absent is empty.
fn update_playbacks(v: &serde_json::Value) -> Result<Vec<UpdateTarget>, String> {
    let Some(list) = v.get("playbacks") else {
        return Ok(Vec::new());
    };
    let list = list
        .as_array()
        .ok_or("invalid \"playbacks\" (expected an array of {id, cue})")?;
    list.iter()
        .map(|t| {
            Ok(UpdateTarget {
                id: uint(t, "id")?,
                cue: cue_number(t, "cue")?,
            })
        })
        .collect()
}

/// TML-35: the items of `timeline.put`. Times are whole ms on the wire, seconds in the core.
fn timeline_puts(v: &serde_json::Value) -> Result<Vec<Put>, String> {
    let secs = |ms: u32| f64::from(ms) / 1000.0;
    (v.get("items").and_then(|i| i.as_array()))
        .ok_or("invalid \"items\" (expected an array of clips and events)")?
        .iter()
        .map(|item| {
            let (playback, id) = (uint(item, "playback")?, opt_uint(item, "id")?);
            if item.get("points").is_some() {
                let points = (item.get("points").and_then(|p| p.as_array()))
                    .and_then(|a| {
                        a.iter()
                            .map(|p| match p.as_array()?.as_slice() {
                                [t, l] => {
                                    Some((secs(t.as_u64()?.try_into().ok()?), l.as_f64()? as f32))
                                }
                                _ => None,
                            })
                            .collect::<Option<Vec<_>>>()
                    })
                    .ok_or("invalid \"points\" (expected [ms, level] pairs)")?;
                return Ok(Put {
                    playback,
                    id,
                    start: secs(uint(item, "start")?),
                    points: Some(points),
                    cue: None,
                });
            }
            Ok(Put {
                playback,
                id,
                start: secs(uint(item, "time")?),
                points: None,
                cue: Some(match item.get("cue") {
                    None | Some(serde_json::Value::Null) => None,
                    Some(_) => Some(cue_number(item, "cue")?),
                }),
            })
        })
        .collect()
}

/// The cue numbers of a non-empty `cues` array.
fn cue_list(list: &serde_json::Value) -> Result<Vec<CueNumber>, String> {
    (list.as_array())
        .filter(|a| !a.is_empty())
        .ok_or("\"cues\" must be a non-empty array of cue numbers")?
        .iter()
        .map(|n| {
            (n.as_f64().and_then(CueNumber::new))
                .ok_or("invalid cue number in \"cues\" (0.001 to 9999.999)".into())
        })
        .collect()
}

/// The time fields of `cue.times`, for one cue or several (IPC-56).
fn times_change(v: &serde_json::Value) -> Result<CueChange, String> {
    Ok(CueChange {
        delay: opt_f32(v, "delay")?,
        fade_in: opt_f32(v, "fade_in")?,
        fade_out: nullable(v, "fade_out", "a number or null")?,
        delay_out: nullable(v, "delay_out", "a number or null")?,
        overlap: opt_f32(v, "overlap")?,
        link: opt_field::<Link>(v, "link", "{type: Wait, After or With, offset}")?,
        group_times: opt_field(v, "group_times", "{group: {delay, fade}}")?,
        mid: opt_field::<Mid>(v, "mid", "List or Never")?,
        ..CueChange::default()
    })
}

fn opt_cue_number(v: &serde_json::Value, key: &str) -> Result<Option<CueNumber>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(_) => cue_number(v, key).map(Some),
    }
}

/// A boolean field.
fn boolean(v: &serde_json::Value, key: &str) -> Result<bool, String> {
    v.get(key)
        .and_then(|b| b.as_bool())
        .ok_or_else(|| format!("missing or invalid \"{key}\" (expected true or false)"))
}

/// An optional field that deserialises as `T`: absent is `None`, present but invalid is an error.
fn opt_field<T: serde::de::DeserializeOwned>(
    v: &serde_json::Value,
    key: &str,
    expected: &str,
) -> Result<Option<T>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(_) => field(v, key, expected).map(Some),
    }
}

/// A nullable optional field (PBK-36): absent is `None`, `null` is `Some(None)`.
fn nullable<T: serde::de::DeserializeOwned>(
    v: &serde_json::Value,
    key: &str,
    expected: &str,
) -> Result<Option<Option<T>>, String> {
    match v.get(key) {
        None => Ok(None),
        Some(serde_json::Value::Null) => Ok(Some(None)),
        Some(_) => field(v, key, expected).map(|x| Some(Some(x))),
    }
}

/// PBK-36: the handle `{"page":2,"slot":4}` under `to`.
fn target_handle(v: &serde_json::Value) -> Result<(u16, u16), String> {
    let to = v
        .get("to")
        .ok_or("missing \"to\" (expected {page, slot})")?;
    Ok((uint(to, "page")?, uint(to, "slot")?))
}

/// PBK-36: the fields of `playback.options` and `playback.times`, all optional.
fn playback_change(v: &serde_json::Value) -> Result<PlaybackChange, String> {
    Ok(PlaybackChange {
        priority: opt_field::<Priority>(
            v,
            "priority",
            "Low, Normal, High, Programmer or VeryHigh",
        )?,
        fader_mode: match v.get("fader_mode") {
            None => None,
            Some(m) => Some(match m.as_u64() {
                Some(0) => FaderMode::Mode0,
                Some(1) => FaderMode::Mode1,
                Some(2) => FaderMode::Mode2,
                _ => return Err("invalid \"fader_mode\" (expected 0, 1 or 2)".into()),
            }),
        },
        kill_point: opt_field::<KillPoint>(v, "kill_point", "FadeOutComplete or FaderAtZero")?,
        shape_size: opt_field::<ShapeSize>(v, "shape_size", "Fader, Fixed or HtpFader")?,
        shape_speed_source: opt_field(
            v,
            "shape_speed_source",
            "Entry, Free, {\"Bpm\":n} or {\"Rate\":n}",
        )?,
        shape_size_source: opt_field(v, "shape_size_source", "Entry or {\"Size\":n}")?,
        shape_speed: opt_field(v, "shape_speed", "Fixed, Fader or Fader200")?,
        mask_shapes: opt_field::<Vec<AttributeGroup>>(
            v,
            "mask_shapes",
            "an array of attribute groups",
        )?,
        shape_behaviour: opt_field::<cmdmx_core::playback::ShapeBehaviour>(
            v,
            "shape_behaviour",
            "Overlay or Ltp",
        )?,
        release_mask: nullable(v, "release_mask", "an array of attribute groups or null")?,
        release_time: nullable(v, "release_time", "a number or null")?,
        paging: opt_field::<Paging>(v, "paging", "Unlocked, Locked or TransparentLock")?,
        group: nullable(v, "group", "1 to 99 or null")?,
        kind: opt_field::<Kind>(v, "kind", "Cues or Chase")?,
        delay: opt_f32(v, "delay")?,
        fade_in: opt_f32(v, "fade_in")?,
        fade_out: nullable(v, "fade_out", "a number or null")?,
        delay_out: nullable(v, "delay_out", "a number or null")?,
        overlap: opt_f32(v, "overlap")?,
        ..PlaybackChange::default()
    })
}

/// OUT-34: start from the line's defaults for the kind, then take the fields that are given.
/// An output number field (OUT-28): the range text of `output::check_number` when out of range.
fn out_int<T: TryFrom<i64>>(v: &serde_json::Value, key: &str) -> Result<Option<T>, String> {
    let Some(n) = v.get(key) else { return Ok(None) };
    let n = n
        .as_i64()
        .ok_or_else(|| format!("missing or invalid \"{key}\""))?;
    cmdmx_core::output::check_number(key, n).map_err(|e| e.to_string())?;
    T::try_from(n)
        .map(Some)
        .map_err(|_| format!("missing or invalid \"{key}\""))
}

fn parse_output_add(v: &serde_json::Value) -> Result<Command, String> {
    let line: UniverseId = out_int(v, "line")?.ok_or("missing or invalid \"line\"")?;
    let mut kind = match v.get("kind").and_then(|k| k.as_str()) {
        Some("artnet") => NodeKind::default_artnet(line),
        Some("sacn") => NodeKind::default_sacn(line),
        Some("serial") => NodeKind::Serial {
            port: "auto".into(),
        },
        _ => return Err("missing or invalid \"kind\" (artnet, sacn or serial)".into()),
    };
    match &mut kind {
        NodeKind::Artnet {
            port_address,
            target,
        } => {
            *port_address = out_int(v, "port_address")?.unwrap_or(*port_address);
            if v.get("target").is_some() {
                *target = string(v, "target")?;
            }
        }
        NodeKind::Sacn {
            universe,
            priority,
            unicast,
        } => {
            *universe = out_int(v, "universe")?.unwrap_or(*universe);
            *priority = out_int(v, "priority")?.unwrap_or(*priority);
            match v.get("unicast") {
                None => {}
                Some(serde_json::Value::Null) => *unicast = None,
                Some(_) => *unicast = Some(string(v, "unicast")?),
            }
        }
        NodeKind::Serial { port } => {
            if v.get("port").is_some() {
                *port = string(v, "port")?;
            }
        }
    }
    let enabled = match v.get("enabled") {
        None => true,
        Some(b) => b.as_bool().ok_or("missing or invalid \"enabled\"")?,
    };
    Ok(Command::OutputAdd {
        line,
        enabled,
        name: opt_string(v, "name")?.unwrap_or_default(),
        kind,
    })
}

/// IPC-76: the reply to `library.gdtf`; `path` is null unless the kept file stands for the
/// show's copy. A library still loading or poisoned answers null too.
pub fn library_gdtf(
    lib: &RwLock<Option<Library>>,
    key: &str,
    show_copy: Option<&Profile>,
) -> String {
    let path = show_copy.and_then(|copy| {
        let guard = lib.read().ok()?;
        guard.as_ref()?.kept_gdtf(key, copy)
    });
    serde_json::json!({"v": PROTOCOL, "type": "library.gdtf", "profile": key,
           "path": path.map(|p| p.to_string_lossy().into_owned())})
    .to_string()
}

/// IPC-47: the reply to `library.gels`: the LEE rows in table order with their colours.
pub fn library_gels(table: &cmdmx_core::gel::GelTable) -> String {
    let gels: Vec<_> = table
        .gels()
        .iter()
        .filter_map(|g| {
            let c = table.colour(g.number)?;
            Some(serde_json::json!({
                "number": g.number, "name": g.name, "r": c.r, "g": c.g, "b": c.b,
            }))
        })
        .collect();
    serde_json::json!({"v": PROTOCOL, "type": "library.gels", "range": "Lee", "gels": gels})
        .to_string()
}

/// LIB-39: the reply to `profile.emitter`: the LIB-37 default for the name and whether the
/// given CIE point would be auto-mixed (ENG-21).
pub fn profile_emitter(name: &str, cie: Option<[f32; 2]>) -> String {
    let status = match cie {
        None => "no_colour",
        Some(c) if cmdmx_core::colour::rgb_equivalent(c).is_some() => "auto",
        Some(_) => "outside_gamut",
    };
    serde_json::json!({
        "v": PROTOCOL,
        "type": "profile.emitter",
        "name": name,
        "cie": cie,
        "default_cie": cmdmx_core::colour::default_cie(name),
        "status": status,
    })
    .to_string()
}

/// OUT-35: the reply to `output.ports`: the `/dev/cu.*` serial ports by path, with what the
/// USB descriptor says and whether OUT-09 would take it as an ENTTEC Pro.
pub fn ports_reply(ports: &[serialport::SerialPortInfo]) -> String {
    use serialport::SerialPortType::UsbPort;
    let mut cu: Vec<_> = ports
        .iter()
        .filter(|p| p.port_name.starts_with("/dev/cu."))
        .collect();
    cu.sort_by(|a, b| a.port_name.cmp(&b.port_name));
    let ports: Vec<_> = cu
        .into_iter()
        .map(|p| match &p.port_type {
            UsbPort(usb) => serde_json::json!({
                "path": p.port_name,
                "product": usb.product,
                "vid": format!("{:04x}", usb.vid),
                "pid": format!("{:04x}", usb.pid),
                "enttec": usb
                    .product
                    .as_deref()
                    .is_some_and(cmdmx_protocols::enttec::is_pro_product_string),
            }),
            _ => serde_json::json!({
                "path": p.port_name,
                "product": null,
                "vid": null,
                "pid": null,
                "enttec": false,
            }),
        })
        .collect();
    serde_json::json!({"v": PROTOCOL, "type": "ports", "ports": ports}).to_string()
}

/// CTL-40: `control.*` to a command; an unknown action or input is refused here.
fn parse_control(cmd: &str, v: &serde_json::Value) -> Result<Command, String> {
    use cmdmx_control::{action::Action, mapping::Input};
    let input = |v: &serde_json::Value| field::<Input>(v, "input", "a MIDI input or OSC address");
    let action = |text: &str| text.parse::<Action>().map_err(|e| e.to_string());
    Ok(Command::Control(match cmd {
        "enable" => ControlRequest::Enable {
            device: string(v, "device")?,
            on: boolean(v, "on")?,
        },
        "assign" => ControlRequest::Assign {
            device: string(v, "device")?,
            mapping: string(v, "mapping")?,
        },
        "learn" => ControlRequest::Learn {
            action: action(&string(v, "action")?)?,
            mapping: opt_field(v, "mapping", "a mapping name")?,
        },
        "learn_cancel" => ControlRequest::LearnCancel,
        "deck" => {
            let brightness = match v.get("brightness") {
                None => None,
                Some(_) => Some(field(v, "brightness", "a number 0..=100")?),
            };
            let page = match v.get("page") {
                None => None,
                Some(_) => Some(field(v, "page", "a deck page number")?),
            };
            if brightness.is_none() && page.is_none() {
                return Err("control.deck needs \"brightness\" or \"page\"".into());
            }
            ControlRequest::Deck {
                device: string(v, "device")?,
                brightness,
                page,
            }
        }
        "order" => ControlRequest::Order {
            devices: field(v, "devices", "a list of device names")?,
        },
        "binding" => {
            input(v)?;
            if let Some(a) = v.get("action") {
                action(a.as_str().ok_or("invalid \"action\" (expected text)")?)?;
            }
            let mut change = v.as_object().cloned().unwrap_or_default();
            for key in ["v", "cmd", "mapping"] {
                change.remove(key);
            }
            ControlRequest::Binding {
                mapping: string(v, "mapping")?,
                change,
            }
        }
        "unbind" => ControlRequest::Unbind {
            mapping: string(v, "mapping")?,
            input: input(v)?,
            deck_page: match v.get("deck_page") {
                None => 1,
                Some(_) => field(v, "deck_page", "a deck page number")?,
            },
        },
        "mapping_new" => ControlRequest::MappingNew {
            name: string(v, "name")?,
            device: string(v, "device")?,
        },
        "mapping_rename" => ControlRequest::MappingRename {
            name: string(v, "name")?,
            to: string(v, "to")?,
        },
        "mapping_duplicate" => ControlRequest::MappingDuplicate {
            name: string(v, "name")?,
            to: string(v, "to")?,
        },
        "mapping_device" => ControlRequest::MappingDevice {
            name: string(v, "name")?,
            device: string(v, "device")?,
        },
        "deck_clear" => ControlRequest::DeckClear {
            mapping: string(v, "mapping")?,
            deck_page: field(v, "deck_page", "a deck page number")?,
        },
        "mapping_delete" => ControlRequest::MappingDelete {
            name: string(v, "name")?,
        },
        "mapping_import" => ControlRequest::MappingImport {
            json: string(v, "json")?,
            replace: opt_field(v, "replace", "true or false")?.unwrap_or(false),
        },
        "osc" => {
            let mut change = v.as_object().cloned().unwrap_or_default();
            for key in ["v", "cmd"] {
                change.remove(key);
            }
            ControlRequest::Osc(change)
        }
        other => return Err(format!("unknown cmd 'control.{other}'")),
    }))
}

/// IPC-25: set the time the client thread received a tap or button press; other commands pass.
pub fn stamp(cmd: Command, at: f64) -> Command {
    match cmd {
        Command::PlaybackTap { id, .. } => Command::PlaybackTap { id, at },
        Command::EffectTap { .. } => Command::EffectTap { at },
        Command::PlaybackButton {
            id,
            button,
            on,
            cue,
            ..
        } => Command::PlaybackButton {
            id,
            button,
            on,
            at,
            cue,
        },
        Command::CuelistAction { id, action, .. } => Command::CuelistAction {
            id,
            action,
            at: Some(at),
        },
        other => other,
    }
}

/// IPC-04/06/13: one JSON text frame to a command, or a human-readable error.
pub fn parse_command(text: &str) -> Result<Command, String> {
    let cmd = parse_unconfirmed(text)?;
    let confirm = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("confirm").and_then(|c| c.as_bool()))
        .unwrap_or(false);
    Ok(if confirm {
        Command::Confirmed(Box::new(cmd))
    } else {
        cmd
    })
}

fn parse_unconfirmed(text: &str) -> Result<Command, String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("bad JSON: {e}"))?;
    match v.get("v").and_then(|n| n.as_u64()) {
        Some(PROTOCOL) => {}
        Some(other) => {
            return Err(format!(
                "protocol v{other} not supported, this engine speaks v{PROTOCOL}"
            ))
        }
        None => {
            return Err(format!(
                "missing or invalid \"v\" (this engine speaks v{PROTOCOL})"
            ))
        }
    }
    let level = || {
        v.get("level")
            .and_then(|n| n.as_f64())
            .map(|n| (n as f32).clamp(0.0, 1.0))
            .ok_or_else(|| "missing or invalid \"level\"".to_string())
    };
    match v.get("cmd").and_then(|c| c.as_str()) {
        Some("fader.set") => {
            let playback = v
                .get("playback")
                .and_then(|n| n.as_u64())
                .and_then(|n| PlaybackId::try_from(n).ok())
                .ok_or("missing or invalid \"playback\"")?;
            Ok(Command::FaderSet {
                playback,
                level: level()?,
                cue: opt_cue_number(&v, "cue")?,
            })
        }
        Some("unfold.set") => Ok(Command::UnfoldSet {
            id: match v.get("id") {
                Some(serde_json::Value::Null) => None,
                _ => Some(uint(&v, "id")?),
            },
        }),
        Some("grand_master.set") => Ok(Command::GrandMasterSet { level: level()? }),
        Some("page.set") => Ok(Command::PageSet {
            page: uint(&v, "page")?,
        }),
        Some("programmer.select") => Ok(Command::Select {
            fixture: uint(&v, "fixture")?,
            cell: match opt_uint::<u16>(&v, "cell")? {
                Some(0) => return Err("missing or invalid \"cell\"".to_string()),
                cell => cell,
            },
        }),
        Some("programmer.select_group") => Ok(Command::SelectGroup {
            group: uint(&v, "group")?,
        }),
        Some("programmer.step") => Ok(Command::Step {
            forward: match v.get("direction").and_then(|n| n.as_i64()) {
                Some(1) => true,
                Some(-1) => false,
                _ => return Err("missing or invalid \"direction\" (expected 1 or -1)".into()),
            },
        }),
        Some("programmer.pattern") => Ok(Command::Pattern {
            stages: uint(&v, "stages")?,
        }),
        Some("programmer.order") => Ok(Command::Order(field(
            &v,
            "op",
            "Reverse, Shuffle, Sort or Revert",
        )?)),
        Some("programmer.grid") => grid_command(&v),
        Some("cue.order") => Ok(Command::CueOrder {
            list: uint(&v, "list")?,
            cue: cue_number(&v, "cue")?,
            order: field(&v, "order", "an object of item to position")?,
        }),
        Some("undo") => Ok(Command::Undo),
        Some("redo") => Ok(Command::Redo),
        Some("programmer.all") => Ok(Command::All),
        Some("programmer.deselect") => Ok(Command::Deselect),
        Some("programmer.clear") => {
            let groups = opt_field(&v, "groups", "an array of attribute groups")?;
            let time = opt_f32(&v, "time")?;
            Ok(match (&groups, time) {
                (None, None) => Command::Clear,
                _ => Command::ClearWith { groups, time },
            })
        }
        Some("programmer.locate") => Ok(Command::Locate {
            groups: opt_field(&v, "groups", "an array of attribute groups")?,
        }),
        Some("programmer.highlight") => Ok(Command::Highlight {
            on: boolean(&v, "on")?,
        }),
        // IPC-67
        Some("programmer.blind") => Ok(Command::Blind {
            on: boolean(&v, "on")?,
            fade: opt_f32(&v, "fade")?.unwrap_or(0.0),
            clear: opt_bool(&v, "clear")?,
        }),
        Some("effect.apply") => Ok(Command::EffectApply(
            effect_apply(&v)?,
            opt_field(&v, "stack", "\"Replace\" or \"Add\"")?.unwrap_or_default(),
        )),
        Some("effect.set") => {
            let param = string(&v, "param")?;
            let value = (v.get("value")).ok_or_else(|| "missing \"value\"".to_string())?;
            // FX-90: `source` is the map's kind, a shape of its own.
            let set = if param == "source" {
                serde_json::from_value(value.clone())
                    .map(|s| cmdmx_core::effect::EffectSet::Shape(effect::Shape::Map(s)))
            } else {
                serde_json::from_value(serde_json::json!({ param.as_str(): value }))
            };
            set.map(Command::EffectSet)
                .map_err(|e| format!("invalid effect.set \"{param}\": {e}"))
        }
        Some("zone.create") => Ok(Command::ZoneCreate {
            name: string(&v, "name")?,
            rect: match v.get("rect") {
                None => None,
                Some(_) => Some(field(
                    &v,
                    "rect",
                    "an object of x, y, w, h and rot (z optional)",
                )?),
            },
            template: zone_template(&v)?,
            plane: zone_plane(&v)?,
        }),
        Some("zone.from_selection") => Ok(Command::ZoneFromSelection {
            name: string(&v, "name")?,
            template: zone_template(&v)?,
            plane: zone_plane(&v)?,
        }),
        Some("ndi.sources") => Ok(Command::NdiSources),
        Some("timecode.set") => parse_timecode_set(&v),
        Some("timecode.devices") => Ok(Command::TimecodeDevices),
        Some("timeline.waveform") => Ok(Command::TimelineWaveform {
            media: uint(&v, "media")?,
        }),
        Some("zone.preview") => match v.get("on") {
            Some(serde_json::Value::Bool(on)) => Ok(Command::ZonePreview {
                zone: uint(&v, "zone")?,
                on: *on,
            }),
            _ => Err("\"on\" is true or false".into()),
        },
        Some("zone.set") => {
            let keys = [
                "rect",
                "plane",
                "depth",
                "box",
                "slice",
                "bpm",
                "output",
                "top",
                "gamma",
                "intensity",
            ];
            let sets = (keys.iter())
                .filter_map(|k| v.get(*k).map(|value| (k, value)))
                .map(|(k, value)| {
                    serde_json::from_value(serde_json::json!({ *k: value }))
                        .map_err(|e| format!("invalid \"{k}\": {e}"))
                })
                .collect::<Result<Vec<ZoneSet>, String>>()?;
            if sets.is_empty() {
                return Err(format!("expected at least one of {}", keys.join(", ")));
            }
            Ok(Command::ZoneSet {
                zone: uint(&v, "zone")?,
                sets,
            })
        }
        Some("zone.rename") => Ok(Command::ZoneRename {
            zone: uint(&v, "zone")?,
            name: string(&v, "name")?,
        }),
        Some("zone.order") => Ok(Command::ZoneOrder {
            zone: uint(&v, "zone")?,
            before: match v.get("before") {
                None | Some(serde_json::Value::Null) => None,
                Some(_) => Some(uint(&v, "before")?),
            },
        }),
        Some("zone.delete") => Ok(Command::ZoneDelete {
            zone: uint(&v, "zone")?,
        }),
        Some("zone.exclude") => Ok(Command::ZoneExclude {
            zone: uint(&v, "zone")?,
            items: wire_items(&v, "fixtures")?,
        }),
        Some("zone.include") => Ok(Command::ZoneInclude {
            zone: uint(&v, "zone")?,
            items: wire_items(&v, "fixtures")?,
        }),
        Some("zone.layer_add") => Ok(Command::ZoneLayerAdd {
            zone: uint(&v, "zone")?,
            content: field(
                &v,
                "content",
                "an object with a kind (Solid, Generator, Video, Ndi)",
            )?,
            at: opt_uint(&v, "at")?,
        }),
        Some("zone.content_add") => Ok(Command::ZoneContentAdd {
            zone: uint(&v, "zone")?,
            layer: uint(&v, "layer")?,
            content: field(
                &v,
                "content",
                "an object with a kind (Solid, Generator, Video, Ndi)",
            )?,
        }),
        Some("zone.layer_remove") => Ok(Command::ZoneLayerRemove {
            zone: uint(&v, "zone")?,
            layer: uint(&v, "layer")?,
        }),
        Some("zone.layer_move") => Ok(Command::ZoneLayerMove {
            zone: uint(&v, "zone")?,
            layer: uint(&v, "layer")?,
            to: uint(&v, "to")?,
        }),
        Some("zone.layer_set") => Ok(Command::ZoneLayerSet {
            zone: uint(&v, "zone")?,
            layer: uint(&v, "layer")?,
            set: param_value(&v, "zone.layer_set")?,
        }),
        Some("image.import") => Ok(Command::ImageImport {
            path: string(&v, "path")?,
        }),
        Some("image.rename") => Ok(Command::ImageRename {
            id: uint(&v, "id")?,
            name: string(&v, "name")?,
        }),
        Some("image.remove") => Ok(Command::ImageRemove {
            id: uint(&v, "id")?,
        }),
        Some("media.import") => Ok(Command::MediaImport {
            paths: match v.get("paths") {
                None => vec![string(&v, "path")?],
                Some(p) => string_list(p, "paths")?,
            },
            timeline: opt_uint(&v, "timeline")?,
        }),
        Some("media.source_add") => Ok(Command::MediaSourceAdd {
            ndi_name: string(&v, "ndi_name")?,
            name: opt_string(&v, "name")?,
        }),
        Some("media.tag") => Ok(Command::MediaTag {
            media: uint(&v, "media")?,
            tags: v.get("tags").map_or_else(
                || Err("missing \"tags\"".into()),
                |t| string_list(t, "tags"),
            )?,
        }),
        Some("media.remove_unused") => Ok(Command::MediaRemoveUnused),
        Some("media.replace") => Ok(Command::MediaReplace {
            media: uint(&v, "media")?,
            path: string(&v, "path")?,
        }),
        Some("media.rename") => Ok(Command::MediaRename {
            media: uint(&v, "media")?,
            name: string(&v, "name")?,
        }),
        Some("media.remove") => Ok(Command::MediaRemove {
            media: uint(&v, "media")?,
        }),
        Some("media.relink") => Ok(Command::MediaRelink {
            media: uint(&v, "media")?,
            path: string(&v, "path")?,
        }),
        Some("effect.select") => Ok(Command::EffectSelect {
            entry: uint(&v, "entry")?,
        }),
        Some("effect.remove") => Ok(Command::EffectRemove {
            entry: uint(&v, "entry")?,
        }),
        Some("effect.stop") => Ok(Command::EffectStop {
            group: opt_field(&v, "group", "an attribute group (I, P, C, G, B, E, S)")?,
        }),
        Some("effect.steps") => Ok(Command::EffectSteps {
            op: serde_json::from_value(v.clone())
                .map_err(|e| format!("invalid effect.steps: {e}"))?,
            group: opt_field(&v, "group", "an attribute group (I, P, C, G, B, E, S)")?,
        }),
        Some("effect.restart") => Ok(Command::EffectRestart),
        Some("effect.tap") => Ok(Command::EffectTap { at: 0.0 }),
        Some("effect.wheels") => Ok(Command::EffectWheels {
            on: boolean(&v, "on")?,
        }),
        Some("programmer.fan") => Ok(Command::Fan {
            curve: nullable(
                &v,
                "curve",
                "a fan curve (Line, Mirror, Wings, Arrow) or null",
            )?,
        }),
        Some("programmer.off") => {
            let groups = opt_field(&v, "groups", "an array of attribute groups")?;
            let attribute = opt_field(&v, "attribute", "an attribute name")?;
            if groups.is_some() && attribute.is_some() {
                return Err("give \"groups\" or \"attribute\", not both".into());
            }
            Ok(Command::Off { groups, attribute })
        }
        Some("programmer.rem_dim") => Ok(Command::RemDim),
        Some("programmer.flip") => Ok(Command::Flip),
        Some("programmer.align") => serde_json::from_value(v.clone())
            .map(Command::Align)
            .map_err(|e| format!("bad align: {e}")),
        Some("settings.programmer") => Ok(Command::SettingsProgrammer(ProgrammerSettingsChange {
            clear_precedence: opt_field(
                &v,
                "clear_precedence",
                "SelectionThenProgrammer, SelectionWithProgrammer or ProgrammerThenSelection",
            )?,
            clear_ltp: opt_field(&v, "clear_ltp", "Release or Freeze")?,
            lowlight_level: opt_f32(&v, "lowlight_level")?,
            channel_levels: opt_field(&v, "channel_levels", "TwoDigit or SingleDigit")?,
        })),
        Some("programmer.attribute_group") => Ok(Command::AttributeGroup {
            group: v
                .get("group")
                .and_then(|g| serde_json::from_value(g.clone()).ok())
                .ok_or("missing or invalid \"group\" (expected I P C G B E S FX)")?,
        }),
        Some("programmer.colour_model") => Ok(Command::ColourModel {
            model: v
                .get("model")
                .and_then(|m| serde_json::from_value(m.clone()).ok())
                .ok_or("missing or invalid \"model\" (expected Hsi, Rgb, Cmy or Kelvin)")?,
        }),
        Some("programmer.ct_step") => Ok(Command::CtStep {
            step: string(&v, "step")?,
        }),
        Some("programmer.gel") => {
            if v.get("range").and_then(|r| r.as_str()) != Some("Lee") {
                return Err("missing or invalid \"range\" (expected \"Lee\")".into());
            }
            let number = v
                .get("number")
                .and_then(|n| n.as_u64())
                .and_then(|n| u32::try_from(n).ok())
                .ok_or("missing or invalid \"number\" (expected a non-negative integer)")?;
            Ok(Command::Gel { number })
        }
        Some("library.gels") => match v.get("range").and_then(|r| r.as_str()) {
            Some("Lee") => Ok(Command::LibraryGels),
            _ => Err("missing or invalid \"range\" (expected \"Lee\")".into()),
        },
        Some("profile.emitter") => Ok(Command::ProfileEmitter {
            name: string(&v, "name")?,
            cie: match v.get("cie") {
                None | Some(serde_json::Value::Null) => None,
                Some(c) => match c.as_array().map(Vec::as_slice) {
                    Some([x, y]) => match (x.as_f64(), y.as_f64()) {
                        (Some(x), Some(y)) => Some([x as f32, y as f32]),
                        _ => return Err("invalid \"cie\" (expected two numbers)".into()),
                    },
                    _ => return Err("invalid \"cie\" (expected [x, y])".into()),
                },
            },
        }),
        Some("programmer.set") => Ok(Command::ProgrammerSet {
            attribute: string(&v, "attribute")?,
            value: v
                .get("value")
                .and_then(|n| n.as_f64())
                .map(|n| n as f32)
                .ok_or("missing or invalid \"value\"")?,
        }),
        Some("programmer.type") => Ok(Command::ProgrammerType {
            attribute: string(&v, "attribute")?,
            value: v
                .get("value")
                .and_then(|n| n.as_f64())
                .map(|n| n as f32)
                .ok_or("missing or invalid \"value\"")?,
        }),
        Some("programmer.colour") => Ok(Command::Colour {
            hue: unit(&v, "hue")?,
            saturation: unit(&v, "saturation")?,
        }),
        Some("programmer.wheel") => Ok(Command::Wheel {
            attribute: v
                .get("attribute")
                .and_then(|a| a.as_str())
                .ok_or("missing or invalid \"attribute\"")?
                .to_string(),
            steps: v
                .get("steps")
                .and_then(|n| n.as_i64())
                .and_then(|n| i32::try_from(n).ok())
                .ok_or("missing or invalid \"steps\"")?,
            resolution: match v.get("resolution") {
                None => Resolution::Normal,
                Some(r) => serde_json::from_value(r.clone())
                    .map_err(|_| "invalid \"resolution\" (expected Normal, Fine or Coarse)")?,
            },
        }),
        Some("programmer.command") => Ok(Command::Line {
            tokens: v
                .get("tokens")
                .and_then(|t| t.as_array())
                .and_then(|a| a.iter().map(|t| t.as_str().map(String::from)).collect())
                .ok_or("missing or invalid \"tokens\" (expected an array of strings)")?,
        }),
        Some("group.record") => Ok(Command::RecordGroup {
            group: uint(&v, "group")?,
            mode: opt_field(&v, "mode", "Replace or Merge")?,
        }),
        Some("group.delete") => Ok(Command::DeleteGroup {
            groups: uint_list(&v, "group", "groups")?,
        }),
        Some("group.copy") => Ok(Command::CopyGroup {
            groups: uint_list(&v, "group", "groups")?,
            to: uint(&v, "to")?,
            layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
        }),
        Some("group.move") => Ok(Command::MoveGroup {
            groups: uint_list(&v, "group", "groups")?,
            to: uint(&v, "to")?,
            layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
            swap: opt_bool(&v, "swap")?,
        }),
        Some("group.legend") => Ok(Command::GroupLegend {
            group: uint(&v, "group")?,
            legend: string(&v, "legend")?,
        }),
        Some("library.search") => Ok(Command::Library(LibraryRequest::Search {
            query: string(&v, "query")?,
        })),
        Some("library.manufacturers") => Ok(Command::Library(LibraryRequest::Manufacturers {
            query: opt_string(&v, "query")?,
        })),
        Some("library.models") => {
            let manufacturer = opt_string(&v, "manufacturer")?;
            let query = opt_string(&v, "query")?;
            if manufacturer.is_none() && query.is_none() {
                return Err("library.models needs a manufacturer or a query".into());
            }
            Ok(Command::Library(LibraryRequest::Models {
                manufacturer,
                query,
            }))
        }
        Some("library.import_report") => Ok(Command::Library(LibraryRequest::ImportReport {
            manufacturer: string(&v, "manufacturer")?,
            model: string(&v, "model")?,
        })),
        Some("library.gdtf") => Ok(Command::LibraryGdtf {
            profile: string(&v, "profile")?,
        }),
        Some("library.profile") => Ok(Command::Library(LibraryRequest::Profile {
            manufacturer: string(&v, "manufacturer")?,
            model: string(&v, "model")?,
        })),
        Some("library.save_profile") => Ok(Command::Library(LibraryRequest::SaveProfile(
            serde_json::from_value(v.get("profile").cloned().unwrap_or_default())
                .map_err(|e| format!("missing or invalid \"profile\": {e}"))?,
        ))),
        Some("show.report") => Ok(Command::ShowReport),
        Some("show.export_mvr") => Ok(Command::ShowExportMvr {
            path: string(&v, "path")?,
        }),
        Some("patch.profile") => Ok(Command::PatchProfile {
            profile: string(&v, "profile")?,
        }),
        Some("profile.save") => {
            let profile: Profile =
                serde_json::from_value(v.get("profile").cloned().unwrap_or_default())
                    .map_err(|e| format!("missing or invalid \"profile\": {e}"))?;
            if profile.manufacturer.trim().is_empty() || profile.model.trim().is_empty() {
                return Err("a profile needs a manufacturer and a model".into());
            }
            Ok(Command::ProfileSave(profile))
        }
        Some("library.save_channel_list") => Ok(Command::Library(LibraryRequest::SaveChannelList(
            serde_json::from_value(v.clone()).map_err(|e| format!("invalid channel list: {e}"))?,
        ))),
        Some("library.import_gdtf") => parse_import_gdtf(&v),
        Some("output.add") => parse_output_add(&v),
        Some("output.edit") => {
            let mut change = v.as_object().cloned().unwrap_or_default();
            for key in ["v", "cmd", "id"] {
                change.remove(key);
            }
            Ok(Command::OutputEdit {
                id: uint(&v, "id")?,
                change,
            })
        }
        Some("output.remove") => Ok(Command::OutputRemove {
            ids: v
                .get("ids")
                .and_then(|t| t.as_array())
                .and_then(|a| a.iter().map(|n| n.as_u64()?.try_into().ok()).collect())
                .ok_or("missing or invalid \"ids\" (expected an array of output ids)")?,
        }),
        Some("output.ports") => Ok(Command::OutputPorts),
        Some("show.list") => Ok(Command::Show(ShowRequest::List)),
        Some("show.new") => Ok(Command::Show(ShowRequest::New {
            name: string(&v, "name")?,
            keep: match opt_string(&v, "keep")?.as_deref() {
                None => cmdmx_core::engine::Keep::Nothing,
                Some("patch") => cmdmx_core::engine::Keep::Patch,
                Some("looks") => cmdmx_core::engine::Keep::Looks,
                Some(_) => return Err("invalid \"keep\" (expected \"patch\" or \"looks\")".into()),
            },
        })),
        Some("show.open") => Ok(Command::Show(ShowRequest::Open {
            name: string(&v, "name")?,
            keep_output: match v.get("output").and_then(|o| o.as_str()) {
                None if v.get("output").is_none() => false,
                Some("keep") => true,
                _ => return Err("invalid \"output\" (expected \"keep\")".into()),
            },
        })),
        Some("show.merge.read") => Ok(Command::Show(ShowRequest::MergeRead {
            name: string(&v, "name")?,
        })),
        Some("show.merge") => Ok(Command::Show(ShowRequest::Merge {
            name: string(&v, "name")?,
            request: serde_json::from_value(v.clone())
                .map_err(|e| format!("invalid merge: {e}"))?,
            dry_run: opt_bool(&v, "dry_run")?,
        })),
        Some("patch.import_mvr.read") => parse_import_mvr(&v, true),
        Some("patch.import_mvr") => parse_import_mvr(&v, false),
        Some("show.save_copy") => Ok(Command::Show(ShowRequest::SaveCopy {
            name: string(&v, "name")?,
        })),
        Some("show.rename") => Ok(Command::Show(ShowRequest::Rename {
            name: string(&v, "name")?,
            to: string(&v, "to")?,
        })),
        Some("show.delete") => Ok(Command::Show(ShowRequest::Delete {
            name: string(&v, "name")?,
        })),
        Some("show.collect") => Ok(Command::Show(ShowRequest::Collect {
            path: string(&v, "path")?,
        })),
        Some("show.save_as") => Ok(Command::Show(ShowRequest::SaveAs {
            name: string(&v, "name")?,
        })),
        Some("patch.add") => Ok(Command::PatchAdd {
            add: PatchAdd {
                profile: string(&v, "profile")?,
                mode: Some(string(&v, "mode")?),
                count: uint(&v, "count")?,
                universe: uint(&v, "universe")?,
                address: opt_uint(&v, "address")?,
                number: opt_uint(&v, "number")?,
            },
            profile: None,
            park_conflicting: opt_bool(&v, "park_conflicting")?,
            auto_groups: opt_bool(&v, "auto_groups")?,
        }),
        Some("patch.move") => Ok(Command::PatchMove {
            ids: ids_or_id(&v)?,
            universe: uint(&v, "universe")?,
            address: uint(&v, "address")?,
            park_conflicting: opt_bool(&v, "park_conflicting")?,
        }),
        Some("patch.park") => Ok(Command::PatchPark {
            ids: ids_or_id(&v)?,
        }),
        Some("patch.unpark") => Ok(Command::PatchUnpark {
            ids: ids_or_id(&v)?,
        }),
        Some("patch.remove") => Ok(Command::PatchRemove {
            ids: v
                .get("ids")
                .and_then(|t| t.as_array())
                .and_then(|a| a.iter().map(|n| n.as_u64()?.try_into().ok()).collect())
                .ok_or("missing or invalid \"ids\" (expected an array of fixture ids)")?,
        }),
        Some("patch.renumber") => Ok(Command::PatchRenumber {
            ids: ids_or_id(&v)?,
            number: uint(&v, "number")?,
        }),
        Some("patch.name") => Ok(Command::PatchName {
            ids: ids_or_id(&v)?,
            name: string(&v, "name")?,
        }),
        Some("patch.change_mode") => Ok(Command::PatchChangeMode {
            ids: ids_or_id(&v)?,
            mode: string(&v, "mode")?,
        }),
        Some("patch.exchange") => Ok(Command::PatchExchange {
            ids: ids_or_id(&v)?,
            profile: string(&v, "profile")?,
            mode: string(&v, "mode")?,
            place: match (opt_uint(&v, "universe")?, opt_uint(&v, "address")?) {
                (Some(universe), Some(address)) => Some((universe, address)),
                (None, None) => None,
                _ => return Err("expected both or neither of \"universe\" and \"address\"".into()),
            },
            library: None,
        }),
        Some("patch.update_profile") => Ok(Command::PatchUpdateProfile {
            profile: string(&v, "profile")?,
            library: None,
        }),
        Some("library.delete_profile") => Ok(Command::Library(LibraryRequest::DeleteProfile {
            manufacturer: string(&v, "manufacturer")?,
            model: string(&v, "model")?,
        })),
        Some("library.duplicate_profile") => {
            Ok(Command::Library(LibraryRequest::DuplicateProfile {
                manufacturer: string(&v, "manufacturer")?,
                model: string(&v, "model")?,
                new_model: string(&v, "new_model")?,
            }))
        }
        Some("patch.copy") => Ok(Command::PatchCopy {
            ids: ids_or_id(&v)?,
            number: opt_uint(&v, "number")?,
        }),
        Some("patch.swap_addresses") => Ok(Command::PatchSwapAddresses {
            ids: ids_or_id(&v)?,
            with: (v.get("with").and_then(|t| t.as_array()))
                .and_then(|a| a.iter().map(|n| n.as_u64()?.try_into().ok()).collect())
                .ok_or_else(|| "invalid \"with\" (expected an array of fixture ids)".to_string())?,
        }),
        Some("patch.behaviour") => Ok(Command::PatchBehaviour {
            ids: ids_or_id(&v)?,
            attribute: string(&v, "attribute")?,
            edit: BehaviourEdit {
                invert: opt_field(&v, "invert", "true or false")?,
                low: opt_f32(&v, "low")?,
                high: opt_f32(&v, "high")?,
                offset: opt_f32(&v, "offset")?,
                curve: opt_field(&v, "curve", "a curve name")?,
            },
        }),
        Some("patch.freeze") => Ok(Command::PatchFreeze {
            ids: ids_or_id(&v)?,
            attributes: opt_field(&v, "attributes", "an array of attribute names")?,
            frozen: boolean(&v, "frozen")?,
        }),
        Some("patch.macro") => Ok(Command::PatchMacro {
            ids: ids_or_id(&v)?,
            r#macro: opt_field(&v, "macro", "lamp_on, lamp_off or reset")?
                .ok_or_else(|| "patch.macro needs a macro".to_string())?,
        }),
        Some("patch.behaviour_reset") => Ok(Command::PatchBehaviourReset {
            ids: ids_or_id(&v)?,
        }),
        Some("patch.place") => Ok(Command::PatchPlace {
            ids: ids_or_id(&v)?,
            edit: place_edit(&v)?,
        }),
        Some("patch.place_each") => Ok(Command::PatchPlaceEach {
            places: (v.get("places").and_then(|p| p.as_array()))
                .ok_or("missing or invalid \"places\" (expected an array)")?
                .iter()
                .map(|p| {
                    let edit = PlaceEdit {
                        x: Some(number(p, "x")?),
                        y: Some(number(p, "y")?),
                        ..place_edit(p)?
                    };
                    Ok((uint(p, "id")?, edit))
                })
                .collect::<Result<_, String>>()?,
        }),
        Some("patch.unplace") => Ok(Command::PatchUnplace {
            ids: ids_or_id(&v)?,
        }),
        Some("patch.arrange") => Ok(Command::PatchArrange {
            ids: ids_or_id(&v)?,
            arrangement: match string(&v, "shape")?.as_str() {
                "line" => Arrangement::Line {
                    spacing: opt_f32(&v, "spacing")?,
                },
                "grid" => Arrangement::Grid {
                    columns: uint(&v, "columns")?,
                    spacing_x: number(&v, "spacing_x")?,
                    spacing_y: number(&v, "spacing_y")?,
                },
                "circle" => Arrangement::Circle {
                    radius: number(&v, "radius")?,
                },
                "height" => Arrangement::Height {
                    first: number(&v, "first")?,
                    last: opt_f32(&v, "last")?,
                },
                other => return Err(format!("unknown shape \"{other}\"")),
            },
        }),
        Some("patch.align") => Ok(Command::PatchAlign {
            ids: ids_or_id(&v)?,
            edge: match string(&v, "edge")?.as_str() {
                "left" => Edge::Left,
                "right" => Edge::Right,
                "front" => Edge::Front,
                "back" => Edge::Back,
                "middle_x" => Edge::MiddleX,
                "middle_y" => Edge::MiddleY,
                other => return Err(format!("unknown edge \"{other}\"")),
            },
        }),
        Some("patch.distribute") => Ok(Command::PatchDistribute {
            ids: ids_or_id(&v)?,
            axis: match string(&v, "axis")?.as_str() {
                "x" => Axis::X,
                "y" => Axis::Y,
                other => return Err(format!("unknown axis \"{other}\"")),
            },
        }),
        Some("settings.plan") => Ok(Command::SettingsPlan {
            plan_grid: number(&v, "plan_grid")?,
        }),
        Some("patch.swap_pan_tilt") => Ok(Command::PatchSwapPanTilt {
            ids: ids_or_id(&v)?,
            swapped: boolean(&v, "swapped")?,
        }),
        Some("patch.ignore_masters") => Ok(Command::PatchIgnoreMasters {
            ids: ids_or_id(&v)?,
            on: boolean(&v, "on")?,
        }),
        Some("patch.handle") => Ok(Command::PatchHandle {
            id: uint(&v, "id")?,
            handle: Handle {
                page: uint(&v, "page")?,
                slot: uint(&v, "slot")?,
            },
        }),
        Some("palette.record") => Ok(Command::PaletteRecord(
            serde_json::from_value(v.clone())
                .map_err(|e| format!("invalid palette.record: {e}"))?,
        )),
        Some("palette.apply") => Ok(Command::PaletteApply {
            number: uint(&v, "number")?,
            timing: Timing {
                time: opt_f32(&v, "time")?,
                overlap: opt_f32(&v, "overlap")?,
            },
        }),
        Some("palette.include") => Ok(Command::PaletteInclude {
            number: uint(&v, "number")?,
        }),
        Some("palette.copy") => Ok(Command::PaletteCopy {
            numbers: uint_list(&v, "number", "numbers")?,
            to: field(&v, "to", "{window, handle}")?,
            layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
        }),
        Some("palette.move") => Ok(Command::PaletteMove {
            numbers: uint_list(&v, "number", "numbers")?,
            to: field(&v, "to", "{window, handle}")?,
            layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
            swap: opt_bool(&v, "swap")?,
        }),
        Some("palette.renumber") => Ok(Command::PaletteRenumber {
            number: uint(&v, "number")?,
            to: uint(&v, "to")?,
        }),
        Some("palette.edit") => Ok(Command::PaletteEdit {
            number: uint(&v, "number")?,
        }),
        Some("palette.edit_save") => Ok(Command::PaletteEditSave),
        Some("palette.edit_cancel") => Ok(Command::PaletteEditCancel),
        Some("palette.delete") => Ok(Command::PaletteDelete {
            numbers: uint_list(&v, "number", "numbers")?,
        }),
        Some("palette.legend") => Ok(Command::PaletteLegend {
            number: uint(&v, "number")?,
            legend: string(&v, "legend")?,
            icon: match v.get("icon") {
                None | Some(serde_json::Value::Null) => None,
                Some(i) => Some(
                    i.as_str()
                        .map(String::from)
                        .ok_or("invalid \"icon\" (expected a string or null)")?,
                ),
            },
        }),
        Some("settings.palette") => Ok(Command::SettingsPalette {
            time: opt_f32(&v, "time")?,
            overlap: opt_f32(&v, "overlap")?,
            record_by: match v.get("record_by") {
                None => None,
                Some(_) => Some(field(&v, "record_by", "Channel or Mixed")?),
            },
        }),
        Some("playback.record") => {
            let (mode, add) = match v.get("mode").map(|m| m.as_str()) {
                None => (None, None),
                Some(Some("Replace")) => (Some(RecordMode::Replace), None),
                Some(Some("Merge")) => (Some(RecordMode::Merge), None),
                Some(Some("Update")) => (Some(RecordMode::QuickMerge), None),
                Some(Some("Append")) => (None, Some(AddCue::Append)),
                Some(Some("Insert")) => (None, Some(AddCue::Insert)),
                Some(_) => {
                    return Err(
                        "invalid \"mode\" (expected Replace, Merge, Update, Append or \
                                Insert)"
                            .into(),
                    )
                }
            };
            let cue = opt_cue_number(&v, "cue")?;
            if add.is_some() && cue.is_some() {
                return Err("\"cue\" cannot go with the mode Append or Insert".into());
            }
            let before = opt_cue_number(&v, "before")?;
            if before.is_some() && add != Some(AddCue::Insert) {
                return Err("\"before\" goes with the mode Insert only".into());
            }
            let kind: Option<Kind> = opt_field(&v, "kind", "Chase or Cues")?;
            if kind.is_some_and(Kind::is_master) {
                return Err("invalid \"kind\" (expected Chase or Cues)".into());
            }
            Ok(Command::PlaybackRecord(PlaybackRecord {
                kind,
                page: uint(&v, "page")?,
                slot: uint(&v, "slot")?,
                mask: opt_field(&v, "mask", "an array of attribute groups")?,
                record_by: opt_field(&v, "record_by", "Channel or Mixed")?,
                mode,
                cue,
                add,
                update_mode: opt_field(&v, "update_mode", "Forwards, CueOnly, Backwards or Both")?,
                before,
            }))
        }
        Some("playback.flash") => Ok(Command::PlaybackFlash {
            id: uint(&v, "id")?,
            on: boolean(&v, "on")?,
        }),
        Some("playback.swop") => Ok(Command::PlaybackSwop {
            id: uint(&v, "id")?,
            on: boolean(&v, "on")?,
        }),
        Some("playback.latch") => Ok(Command::PlaybackLatch {
            id: uint(&v, "id")?,
        }),
        Some("playback.release") if v.get("scope").is_some() => {
            use cmdmx_core::playback::ReleaseScope::{All, OtherPages, Page};
            if v.get("id").is_some() {
                return Err("\"scope\" and \"id\" exclude each other".into());
            }
            let scope = match string(&v, "scope")?.as_str() {
                "all" => All,
                "page" => Page {
                    page: uint(&v, "page")?,
                },
                "other_pages" => OtherPages {
                    page: uint(&v, "page")?,
                },
                other => return Err(format!("unknown release scope \"{other}\"")),
            };
            Ok(Command::PlaybackReleaseScope { scope })
        }
        Some("playback.release") => Ok(match opt_uint(&v, "id")? {
            Some(id) => Command::PlaybackRelease { id },
            None => Command::CuelistAction {
                id: None,
                action: ListAction::Release,
                at: None,
            },
        }),
        Some("playback.options" | "playback.times") => {
            let id = uint(&v, "id")?;
            let change = playback_change(&v)?;
            let list = opt_field(&v, "list", "an object of cue list options")?;
            let chase = opt_field(&v, "chase", "an object of chase options")?;
            let master: Option<MasterPatch> =
                opt_field(&v, "master", "an object of master options")?;
            if master
                .as_ref()
                .is_some_and(|m| m.mode == Some(GroupMode::Unknown))
            {
                return Err("\"mode\" must be Scale, Htp, Limit or TakeOver".into());
            }
            Ok(if (list.is_none() && chase.is_none()) && master.is_none() {
                Command::PlaybackChange { id, change }
            } else {
                Command::PlaybackOptions {
                    id,
                    change,
                    list,
                    chase,
                    master,
                }
            })
        }
        Some("playback.legend") => Ok(Command::PlaybackLegend {
            id: uint(&v, "id")?,
            legend: string(&v, "legend")?,
            icon: nullable::<String>(&v, "icon", "a string or null")?.flatten(),
            halo: nullable(&v, "halo", "{r, g, b} or null")?.flatten(),
        }),
        Some("playback.copy") => {
            let (page, slot) = target_handle(&v)?;
            Ok(Command::PlaybackCopy {
                ids: uint_list(&v, "id", "ids")?,
                page,
                slot,
                layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
            })
        }
        Some("playback.move") => {
            let (page, slot) = target_handle(&v)?;
            Ok(Command::PlaybackMove {
                ids: uint_list(&v, "id", "ids")?,
                page,
                slot,
                layout: opt_field(&v, "layout", "\"retain\" or \"bunch\"")?.unwrap_or_default(),
                swap: opt_bool(&v, "swap")?,
            })
        }
        Some("playback.delete") => Ok(Command::PlaybackDelete {
            ids: uint_list(&v, "id", "ids")?,
        }),
        Some("page.legend") => Ok(Command::PageLegend {
            page: uint(&v, "page")?,
            legend: string(&v, "legend")?,
        }),
        Some("easy.set") => Ok(Command::EasySet {
            sections: serde_json::from_value(v.get("sections").cloned().unwrap_or_default())
                .map_err(|e| format!("easy.set: {e}"))?,
        }),
        Some("timeline.create") => Ok(Command::TimelineCreate {
            handle: match (opt_uint(&v, "page")?, opt_uint(&v, "slot")?) {
                (Some(page), Some(slot)) => Some((page, slot)),
                (None, None) => None,
                _ => return Err("give \"page\" and \"slot\" together".into()),
            },
            name: opt_string(&v, "name")?,
        }),
        Some("timeline.set") => Ok(Command::TimelineSet {
            id: uint(&v, "id")?,
            change: TimelineChange {
                length: opt_uint::<u32>(&v, "length")?.map(|ms| f64::from(ms) / 1000.0),
                song: nullable(&v, "song", "a media id or null")?,
                grid: nullable::<Grid>(&v, "grid", "{bpm, first_beat} or null")?,
                at_end: opt_field::<AtEnd>(&v, "at_end", "Hold, Release or Loop")?,
            },
        }),
        Some("timeline.track") => Ok(Command::TimelineTrack {
            id: uint(&v, "id")?,
            playback: uint(&v, "playback")?,
            on: boolean(&v, "on")?,
        }),
        Some("timeline.put") => Ok(Command::TimelinePut {
            id: uint(&v, "id")?,
            puts: timeline_puts(&v)?,
        }),
        Some("timeline.remove") => Ok(Command::TimelineRemove {
            id: uint(&v, "id")?,
            items: uint_list(&v, "item", "items")?,
        }),
        Some("timeline.move") => Ok(Command::TimelineMove {
            id: uint(&v, "id")?,
            items: uint_list(&v, "item", "items")?,
            by: (v.get("by").and_then(|n| n.as_i64()))
                .map(|ms| ms as f64 / 1000.0)
                .ok_or("missing or invalid \"by\" (expected whole milliseconds)")?,
        }),
        Some("timeline.markers") => Ok(Command::TimelineMarkers {
            id: uint(&v, "id")?,
            markers: field(&v, "markers", "an array of {time, name}")?,
        }),
        Some(cmd @ ("timeline.play" | "timeline.pause" | "timeline.stop")) => {
            Ok(Command::TimelineTransport {
                id: uint(&v, "id")?,
                action: match cmd {
                    "timeline.play" => Transport::Play,
                    "timeline.pause" => Transport::Pause,
                    _ => Transport::Stop,
                },
            })
        }
        Some("timeline.seek") => Ok(Command::TimelineSeek {
            id: uint(&v, "id")?,
            to: f64::from(uint::<u32>(&v, "to")?) / 1000.0,
        }),
        Some("timeline.mute") => Ok(Command::TimelineMute {
            id: uint(&v, "id")?,
            playback: uint(&v, "playback")?,
            on: boolean(&v, "on")?,
        }),
        Some("easy.code") => Ok(Command::EasyCode {
            code: match v.get("code") {
                Some(serde_json::Value::Null) => None,
                Some(_) => Some(string(&v, "code")?),
                None => return Err("missing code".into()),
            },
        }),
        Some("easy.tap") => Ok(Command::EasyTap {
            section: uint(&v, "section")?,
            tile: uint(&v, "tile")?,
            button: match opt_string(&v, "button")?.as_deref() {
                None => None,
                Some("go") => Some(cmdmx_core::easy::EasyButton::Go),
                Some("back") => Some(cmdmx_core::easy::EasyButton::Back),
                Some(_) => return Err("button is \"go\" or \"back\"".into()),
            },
        }),
        Some("easy.level") => Ok(Command::EasyLevel {
            section: uint(&v, "section")?,
            tile: uint(&v, "tile")?,
            level: number(&v, "level")?,
        }),
        Some("easy.leave") => Ok(Command::EasyLeave {
            code: opt_string(&v, "code")?,
        }),
        Some("dbo.set") => Ok(Command::DboSet {
            on: boolean(&v, "on")?,
        }),
        Some("settings.playback") => Ok(Command::SettingsPlayback(PlaybackSettingsChange {
            record_by: opt_field(&v, "record_by", "Channel or Mixed")?,
            delay: opt_f32(&v, "delay")?,
            fade_in: opt_f32(&v, "fade_in")?,
            fade_out: nullable(&v, "fade_out", "a number or null")?,
            delay_out: nullable(&v, "delay_out", "a number or null")?,
            overlap: opt_f32(&v, "overlap")?,
            release_mask: opt_field(&v, "release_mask", "an array of attribute groups")?,
            release_time: opt_f32(&v, "release_time")?,
            go_guard: opt_f32(&v, "go_guard")?,
            auto_connect: opt_field(&v, "auto_connect", "true or false")?,
            auto_legend: opt_field(&v, "auto_legend", "true or false")?,
            swop_shapes: opt_field(&v, "swop_shapes", "All or Intensity")?,
            cue_list_fader: opt_field(&v, "cue_list_fader", "KillWithOff or KillAtZero")?,
            update_mode: opt_field(&v, "update_mode", "Forwards, CueOnly, Backwards or Both")?,
            handle_buttons: opt_field(
                &v,
                "handle_buttons",
                "BestPractice, Titan or {\"Custom\": {kind: [upper, lower]}}",
            )?,
        })),
        Some("cuelist.go") => Ok(Command::CuelistAction {
            id: opt_uint(&v, "id")?,
            action: ListAction::Go,
            at: None,
        }),
        Some("cuelist.back") => Ok(Command::CuelistAction {
            id: opt_uint(&v, "id")?,
            action: ListAction::Back,
            at: None,
        }),
        Some("cuelist.stop") => Ok(Command::CuelistAction {
            id: opt_uint(&v, "id")?,
            action: ListAction::Stop,
            at: None,
        }),
        Some("cuelist.goto") => Ok(Command::CuelistAction {
            id: opt_uint(&v, "id")?,
            action: ListAction::Goto(cue_number(&v, "cue")?),
            at: None,
        }),
        Some("cuelist.next") => Ok(Command::CuelistAction {
            id: opt_uint(&v, "id")?,
            action: ListAction::Next(cue_number(&v, "cue")?),
            at: None,
        }),
        Some("cuelist.connect") => Ok(Command::CuelistConnect {
            id: uint(&v, "id")?,
        }),
        Some("playback.button") => Ok(Command::PlaybackButton {
            id: uint(&v, "id")?,
            button: field(&v, "button", "upper or lower")?,
            on: boolean(&v, "on")?,
            at: 0.0,
            cue: opt_cue_number(&v, "cue")?,
        }),
        Some("playback.tap") => Ok(Command::PlaybackTap {
            id: uint(&v, "id")?,
            at: 0.0,
        }),
        Some("playback.bpm") => Ok(Command::PlaybackBpm {
            id: uint(&v, "id")?,
            bpm: number(&v, "bpm")?,
        }),
        Some("cue.times") => {
            let change = times_change(&v)?;
            let id = uint(&v, "id")?;
            match v.get("cues") {
                None => Ok(Command::CueEdit {
                    id,
                    cue: cue_number(&v, "cue")?,
                    change,
                }),
                Some(_) if v.get("cue").is_some() => {
                    Err("give \"cue\" or \"cues\", not both".into())
                }
                Some(list) => Ok(Command::CueTimes {
                    id,
                    cues: cue_list(list)?,
                    change,
                }),
            }
        }
        Some("cue.legend") => Ok(Command::CueEdit {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            change: CueChange {
                legend: Some(string(&v, "legend")?),
                ..CueChange::default()
            },
        }),
        Some("cue.track") => Ok(Command::CueEdit {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            change: CueChange {
                track: Some(field::<Track>(
                    &v,
                    "track",
                    "Track, Block, CueOnly or Solo",
                )?),
                ..CueChange::default()
            },
        }),
        Some("cue.delete") => Ok(Command::CueDelete {
            id: uint(&v, "id")?,
            cues: one_or_list(&v, "cue", "cues", |n| CueNumber::new(n.as_f64()?))?,
        }),
        Some("cue.renumber") => Ok(Command::CueRenumber {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            to: cue_number(&v, "to")?,
        }),
        Some("cue.renumber_all") => Ok(Command::CueRenumberAll {
            id: uint(&v, "id")?,
        }),
        Some("cue.copy") if v.get("cues").is_none() => Ok(Command::CueCopy {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            to: cue_number(&v, "to")?,
        }),
        Some(c @ ("cue.copy" | "cue.move")) => {
            // CUE-69: "to" is a cue number or "end".
            let to = match v.get("to") {
                Some(serde_json::Value::String(s)) if s == "end" => BlockTo::End,
                _ => BlockTo::Number(cue_number(&v, "to")?),
            };
            Ok(Command::CueBlock {
                id: uint(&v, "id")?,
                cues: one_or_list(&v, "cue", "cues", |n| CueNumber::new(n.as_f64()?))?,
                to,
                target: opt_uint(&v, "target")?,
                copy: c == "cue.copy",
            })
        }
        Some("cue.view") => Ok(Command::CueView {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
        }),
        Some("why") => Ok(Command::Why(uint(&v, "fixture")?)),
        Some("output.watch") => Ok(Command::OutputWatch(match v.get("view") {
            Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(s)) if s == "grid" => Some(crate::live::View::Grid),
            Some(serde_json::Value::String(s)) if s == "dmx" => {
                // IPC-75: `"lines":"all"` watches every line.
                if let Some(l) = v.get("lines") {
                    return match l {
                        serde_json::Value::String(s) if s == "all" => {
                            Ok(Command::OutputWatch(Some(crate::live::View::DmxAll)))
                        }
                        _ => Err("\"lines\" is \"all\"".into()),
                    };
                }
                let line: u16 = uint(&v, "line")?;
                if line == 0 {
                    return Err("\"line\" starts at 1".into());
                }
                Some(crate::live::View::Dmx(line))
            }
            _ => return Err("\"view\" is \"grid\", \"dmx\" or null".into()),
        })),
        Some("surface.follow") => match v.get("on") {
            Some(serde_json::Value::Bool(on)) => Ok(Command::SurfaceFollow { on: *on }),
            _ => Err("\"on\" is true or false".into()),
        },
        Some("surface.armed") => match v.get("function") {
            Some(serde_json::Value::Null) => Ok(Command::SurfaceArmed { function: None }),
            Some(serde_json::Value::String(s)) => Ok(Command::SurfaceArmed {
                function: Some(s.clone()),
            }),
            _ => Err("\"function\" is a string or null".into()),
        },
        Some("rdm.discover") => Ok(Command::RdmDiscover {
            node: opt_uint(&v, "node")?,
        }),
        Some("rdm.identify") => Ok(Command::Rdm {
            uid: rdm_uid(&v, "uid")?,
            set: crate::rdm::Set::Identify(boolean(&v, "on")?),
        }),
        Some("rdm.address") => {
            let address: u16 = uint(&v, "address")?;
            if !(1..=512).contains(&address) {
                return Err("\"address\" is 1 to 512".into());
            }
            Ok(Command::Rdm {
                uid: rdm_uid(&v, "uid")?,
                set: crate::rdm::Set::Address(address),
            })
        }
        Some("rdm.personality") => {
            let personality: u8 = uint(&v, "personality")?;
            if personality == 0 {
                return Err("\"personality\" is 1 to 255".into());
            }
            Ok(Command::Rdm {
                uid: rdm_uid(&v, "uid")?,
                set: crate::rdm::Set::Personality(personality),
            })
        }
        Some("patch.rdm") => {
            let uids = v
                .get("uids")
                .and_then(|a| a.as_array())
                .and_then(|a| {
                    a.iter()
                        .map(|u| u.as_str()?.parse().ok())
                        .collect::<Option<Vec<_>>>()
                })
                .filter(|u| !u.is_empty())
                .ok_or("invalid \"uids\" (expected a non-empty array of UIDs)")?;
            Ok(Command::PatchRdm {
                uids,
                profile: opt_string(&v, "profile")?,
                mode: opt_string(&v, "mode")?,
                adds: Vec::new(),
            })
        }
        Some("usage") => match (v.get("palette"), v.get("fixtures")) {
            (None, None) if v.get("group").is_some() != v.get("playback").is_some() => {
                Ok(Command::Usage(match (v.get("group"), v.get("cues")) {
                    (Some(_), None) => Usage::Group(uint(&v, "group")?),
                    (None, None) => Usage::Playback(uint(&v, "playback")?),
                    (None, Some(cues)) => {
                        Usage::PlaybackCues(uint(&v, "playback")?, cue_list(cues)?)
                    }
                    (Some(_), Some(_)) => return Err("\"cues\" goes with \"playback\"".into()),
                }))
            }
            (Some(_), None)
                if v.get("detail").is_none()
                    && v.get("group").is_none()
                    && v.get("playback").is_none() =>
            {
                Ok(Command::Usage(Usage::Palette(uint(&v, "palette")?)))
            }
            (None, Some(f)) if v.get("group").is_none() && v.get("playback").is_none() => {
                let ids: Vec<FixtureId> = f
                    .as_array()
                    .and_then(|a| a.iter().map(|n| n.as_u64()?.try_into().ok()).collect())
                    .ok_or("invalid \"fixtures\" (expected an array of fixture ids)")?;
                // IPC-60: `"detail":true` asks for the lists, for exactly one fixture.
                match (v.get("detail").map(|d| d.as_bool()), ids.as_slice()) {
                    (None | Some(Some(false)), _) => Ok(Command::Usage(Usage::Fixtures(ids))),
                    (Some(Some(true)), [one]) => Ok(Command::Usage(Usage::Detail(*one))),
                    (Some(Some(true)), _) => Err("\"detail\" takes exactly one fixture".into()),
                    (Some(None), _) => Err("invalid \"detail\" (expected true or false)".into()),
                }
            }
            _ => Err(
                "expected exactly one of \"palette\", \"fixtures\", \"group\" and \"playback\""
                    .into(),
            ),
        },
        Some("update.targets") => Ok(Command::UpdateTargets),
        Some("update") => Ok(Command::Update {
            playbacks: update_playbacks(&v)?,
            palettes: opt_field::<Vec<u32>>(&v, "palettes", "an array of palette numbers")?
                .unwrap_or_default(),
            update_mode: opt_field(&v, "update_mode", "Forwards, CueOnly, Backwards or Both")?,
        }),
        Some("cue.remove") => Ok(Command::CueRemove {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            item: wire_item(&v, "fixture")?,
            attribute: opt_field(&v, "attribute", "a string")?,
        }),
        Some("playback.include") => Ok(Command::PlaybackInclude {
            id: uint(&v, "id")?,
            cue: opt_cue_number(&v, "cue")?,
            mask: opt_field(&v, "mask", "an array of attribute groups")?,
        }),
        Some("cue.off") => Ok(Command::CueOff {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            item: wire_item(&v, "fixture")?,
            attribute: opt_field(&v, "attribute", "a string")?,
            off: (v.get("off").and_then(|b| b.as_bool())).ok_or("missing or invalid \"off\"")?,
        }),
        Some("cue.remove_effect") => Ok(Command::CueRemoveEffect {
            id: uint(&v, "id")?,
            cue: cue_number(&v, "cue")?,
            entry: uint(&v, "entry")?,
        }),
        Some("master.record") => {
            let (page, slot) = (uint(&v, "page")?, uint(&v, "slot")?);
            let kind = match v.get("kind").and_then(|k| k.as_str()) {
                Some("Bpm") => MasterKind::Bpm,
                Some("Rate") => MasterKind::Rate,
                Some("Size") => MasterKind::Size,
                Some("Group") => {
                    // GRM-15: a group, never a number.
                    if v.get("number").is_some() {
                        return Err("a Group master takes \"group\", not \"number\"".into());
                    }
                    return Ok(Command::GroupMasterRecord {
                        page,
                        slot,
                        group: uint(&v, "group")?,
                    });
                }
                _ => {
                    return Err(
                        "missing or invalid \"kind\" (expected Bpm, Rate, Size or Group)".into(),
                    )
                }
            };
            Ok(Command::MasterRecord {
                page,
                slot,
                kind,
                number: opt_uint(&v, "number")?,
            })
        }
        // IPC-57
        Some("master.group") => Ok(Command::MasterGroup {
            id: uint(&v, "id")?,
            group: uint(&v, "group")?,
        }),
        // RMT-01, 02
        Some("remote.set_login") => {
            let (username, password) = (string(&v, "username")?, string(&v, "password")?);
            let port = opt_uint::<u16>(&v, "port")?;
            let len_ok = |s: &str| (1..=64).contains(&s.chars().count());
            if !len_ok(&username) || !len_ok(&password) {
                return Err("username and password must be 1-64 characters".into());
            }
            if port.is_some_and(|p| p < 1024) {
                return Err("port must be 1024-65535".into());
            }
            Ok(Command::RemoteSetLogin {
                username,
                password,
                port,
            })
        }
        Some("remote.off") => Ok(Command::RemoteOff),
        // RMT-17
        Some("remote.set_easy") => {
            let password = string(&v, "password")?;
            if !(8..=64).contains(&password.chars().count()) {
                return Err("password must be 8-64 characters".into());
            }
            let port = opt_uint::<u16>(&v, "port")?;
            if port.is_some_and(|p| p < 1024) {
                return Err("port must be 1024-65535".into());
            }
            Ok(Command::RemoteSetEasy { password, port })
        }
        Some("remote.easy_off") => Ok(Command::RemoteEasyOff),
        // LNK-01
        Some("link.set") => {
            let password = string(&v, "password")?;
            if !(8..=64).contains(&password.chars().count()) {
                return Err("password must be 8-64 characters".into());
            }
            let port = opt_uint::<u16>(&v, "port")?.unwrap_or(crate::link::DEFAULT_PORT);
            if port < 1024 {
                return Err("port must be 1024-65535".into());
            }
            Ok(Command::LinkSet { password, port })
        }
        Some("link.off") => Ok(Command::LinkOff),
        // IPC-50
        Some("lock.set") => Ok(Command::LockSet {
            on: boolean(&v, "on")?,
            code: opt_string(&v, "code")?,
        }),
        // AST-04, AST-05
        Some("hello") => Ok(Command::Hello {
            client: opt_string(&v, "client")?,
        }),
        Some("assistant.allow") => Ok(Command::AssistantAllow {
            on: boolean(&v, "on")?,
        }),
        // IPC-65: a string or null.
        Some("lock.save_code") => Ok(Command::LockSaveCode {
            code: match v.get("code") {
                None | Some(serde_json::Value::Null) => None,
                Some(_) => Some(string(&v, "code")?),
            },
        }),
        Some("control.mapping") => Ok(Command::ControlMapping {
            name: string(&v, "name")?,
        }),
        Some(other) => match other.strip_prefix("control.") {
            Some(cmd) => parse_control(cmd, &v),
            None => Err(format!("unknown cmd '{other}'")),
        },
        None => Err("missing \"cmd\"".into()),
    }
}

/// PBK-35: what a playback has stored (the part that changes only by an edit).
#[derive(Serialize, Clone, PartialEq)]
struct StoredInfo {
    id: PlaybackId,
    page: u16,
    slot: u16,
    legend: String,
    icon: Option<String>,
    auto_icon: Option<AutoIcon>,
    /// The effective halo (PBK-33).
    halo: Option<TargetColour>,
    options: OptionsInfo,
    times: TimesInfo,
    /// Attribute groups all cues hold, I P C G B E S FX order.
    groups: Vec<AttributeGroup>,
    /// CUE-40, IPC-28.
    kind: Kind,
    /// Without values.
    cues: Vec<CueInfo>,
    list: ListOptions,
    chase: ChaseOptions,
    master: Option<Master>,
    /// CUE-25: what the two buttons of the handle do now.
    buttons: [Button; 2],
    /// FX-110: a stored cue holds a dip.
    holds_dip: bool,
}

/// CUE-40: a cue without its values.
#[derive(Serialize, Clone, PartialEq)]
struct CueInfo {
    number: CueNumber,
    legend: String,
    delay: f32,
    fade_in: f32,
    /// CUE-56, IPC-55: the value in force, and whether it is As In.
    fade_out: f32,
    delay_out: f32,
    fade_out_as_in: bool,
    delay_out_as_in: bool,
    overlap: f32,
    link: Link,
    track: Track,
    group_times: BTreeMap<AttributeGroup, GroupTime>,
    /// CUE-79: whether this cue's moves happen in the dark.
    mid: Mid,
    /// The attribute groups this cue holds.
    groups: Vec<AttributeGroup>,
}

#[derive(Serialize, Clone, PartialEq)]
struct OptionsInfo {
    priority: Priority,
    fader_mode: FaderMode,
    kill_point: KillPoint,
    shape_size: ShapeSize,
    shape_speed_source: cmdmx_core::playback::ShapeSpeedSource,
    shape_size_source: cmdmx_core::playback::ShapeSizeSource,
    shape_speed: cmdmx_core::playback::ShapeSpeed,
    mask_shapes: Vec<AttributeGroup>,
    shape_behaviour: cmdmx_core::playback::ShapeBehaviour,
    release_mask: Option<Vec<AttributeGroup>>,
    release_time: Option<f32>,
    paging: Paging,
    group: Option<u8>,
}

/// The first cue's times.
#[derive(Serialize, Clone, PartialEq)]
struct TimesInfo {
    delay: f32,
    fade_in: f32,
    fade_out: f32,
    delay_out: f32,
    fade_out_as_in: bool,
    delay_out_as_in: bool,
    overlap: f32,
}

/// PBK-35: the live part, sent as a small `playback` delta when it changes.
#[derive(Serialize, Clone, Copy, PartialEq)]
struct LiveInfo {
    level: f32,
    /// `off`, `active` or `releasing`.
    state: &'static str,
    /// PBK-35, EZY-09: active and its intensity is still fading in or out.
    fading: bool,
    /// FX-110: it dips now, a released dip included.
    dips: bool,
    /// Held or latched.
    flash: bool,
    latched: bool,
    /// Orders the active playbacks by when they fired; `None` while off.
    fired: Option<u64>,
    /// CUE-40: a cue list's or chase's current and next cue; `None` for anything else.
    cue: Option<CueLive>,
    /// CUE-40, IPC-28: the effective BPM of a chase or BPM master.
    bpm: Option<f32>,
    /// CUE-44, IPC-28: the effective multiplier of a BPM master.
    multiplier: Option<f32>,
    /// GRM-22: a group master that can take its group down; `None` for any other playback.
    #[serde(skip_serializing_if = "Option::is_none")]
    holding: Option<bool>,
    /// FX-54, FX-60: a size master's factor now (Flash included); `None` for any other playback.
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<f32>,
}

/// CUE-40: `ListLive` on the wire.
#[derive(Serialize, Clone, Copy, PartialEq)]
struct CueLive {
    current: Option<CueNumber>,
    next: Option<CueNumber>,
    progress: f32,
    paused: bool,
    /// CUE-79: fixtures moving in the dark now.
    mid_moving: u32,
}

#[derive(Serialize)]
struct PlaybackEntry<'a> {
    #[serde(flatten)]
    stored: &'a StoredInfo,
    #[serde(flatten)]
    live: LiveInfo,
    /// TML-35: read from the engine, not kept in `StoredInfo`: it may hold 5000 clips.
    #[serde(skip_serializing_if = "Option::is_none")]
    timeline: Option<TimelineWire<'a>>,
}

/// TML-35: a timeline as clients see it, in whole ms; not the id counter.
#[derive(Serialize)]
struct TimelineWire<'a> {
    length: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    song: Option<cmdmx_core::zone::MediaId>,
    tracks: &'a [cmdmx_core::timeline::Track],
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    markers: &'a [Marker],
    #[serde(skip_serializing_if = "Option::is_none")]
    grid: Option<Grid>,
    at_end: AtEnd,
}

impl<'a> From<&'a Timeline> for TimelineWire<'a> {
    fn from(t: &'a Timeline) -> Self {
        TimelineWire {
            length: t.length,
            song: t.song,
            tracks: &t.tracks,
            markers: &t.markers,
            grid: t.grid,
            at_end: t.at_end,
        }
    }
}

/// PBK-35: the pages' legends.
#[derive(Serialize, Clone, PartialEq)]
struct PageLegendInfo {
    number: u16,
    legend: String,
}

/// PBK-35: the cue and release settings of PBK-12 and PBK-20.
#[derive(Serialize, Clone, PartialEq)]
struct PlaybackSettingsInfo {
    record_by: RecordBy,
    delay: f32,
    fade_in: f32,
    fade_out: f32,
    delay_out: f32,
    fade_out_as_in: bool,
    delay_out_as_in: bool,
    overlap: f32,
    release_mask: Vec<AttributeGroup>,
    release_time: f32,
    auto_connect: bool,
    cue_list_fader: ListFader,
    update_mode: UpdateMode,
    handle_buttons: HandleButtons,
    go_guard: f32,
    auto_legend: bool,
    swop_shapes: SwopShapes,
}

fn playback_settings(engine: &Engine) -> PlaybackSettingsInfo {
    let s = engine.settings();
    PlaybackSettingsInfo {
        record_by: s.cue_record_by,
        delay: s.cue_delay,
        fade_in: s.cue_fade_in,
        fade_out: s.cue_fade_out.unwrap_or(s.cue_fade_in),
        delay_out: s.cue_delay_out.unwrap_or(s.cue_delay),
        fade_out_as_in: s.cue_fade_out.is_none(),
        delay_out_as_in: s.cue_delay_out.is_none(),
        overlap: s.cue_overlap,
        release_mask: s.release_mask.clone(),
        release_time: s.release_time,
        auto_connect: s.auto_connect,
        cue_list_fader: s.cue_list_fader,
        update_mode: s.update_mode,
        handle_buttons: s.handle_buttons.clone(),
        go_guard: s.go_guard,
        auto_legend: s.auto_legend,
        swop_shapes: s.swop_shapes,
    }
}

fn page_legends(engine: &Engine) -> Vec<PageLegendInfo> {
    (1..=PAGES)
        .map(|number| PageLegendInfo {
            number,
            legend: engine.page_legend(number).unwrap_or_default().to_string(),
        })
        .collect()
}

/// PBK-35, sorted by id.
fn stored_infos(engine: &Engine) -> Vec<StoredInfo> {
    engine
        .playbacks()
        .map(|p| {
            let times = p.cues.first().map_or(
                TimesInfo {
                    delay: 0.0,
                    fade_in: 0.0,
                    fade_out: 0.0,
                    delay_out: 0.0,
                    fade_out_as_in: true,
                    delay_out_as_in: true,
                    overlap: 100.0,
                },
                |c| TimesInfo {
                    delay: c.delay,
                    fade_in: c.fade_in,
                    fade_out: c.fade_out_in_force(),
                    delay_out: c.delay_out_in_force(),
                    fade_out_as_in: c.fade_out.is_none(),
                    delay_out_as_in: c.delay_out.is_none(),
                    overlap: c.overlap,
                },
            );
            StoredInfo {
                id: p.id,
                page: p.page,
                slot: p.slot,
                legend: p.legend.clone(),
                icon: p.icon.clone(),
                auto_icon: engine.playback_auto_icon(p.id),
                halo: engine.playback_halo(p.id),
                options: OptionsInfo {
                    priority: p.priority,
                    fader_mode: p.fader_mode,
                    kill_point: p.kill_point,
                    shape_size: p.shape_size,
                    shape_speed_source: p.shape_speed_source,
                    shape_size_source: p.shape_size_source,
                    shape_speed: p.shape_speed,
                    mask_shapes: p.mask_shapes.clone(),
                    shape_behaviour: p.shape_behaviour,
                    release_mask: p.release_mask.clone(),
                    release_time: p.release_time,
                    paging: p.paging,
                    group: p.group,
                },
                times,
                groups: engine.playback_groups(p.id),
                kind: p.kind,
                cues: (p.cues.iter())
                    .map(|c| CueInfo {
                        number: c.number,
                        legend: c.legend.clone(),
                        delay: c.delay,
                        fade_in: c.fade_in,
                        fade_out: c.fade_out_in_force(),
                        delay_out: c.delay_out_in_force(),
                        fade_out_as_in: c.fade_out.is_none(),
                        delay_out_as_in: c.delay_out.is_none(),
                        overlap: c.overlap,
                        link: c.link,
                        track: c.track,
                        group_times: c.group_times.clone(),
                        mid: c.mid,
                        groups: engine.cue_groups(p.id, c.number),
                    })
                    .collect(),
                list: p.list.clone(),
                chase: p.chase.clone(),
                master: p.master.clone(),
                buttons: engine
                    .handle_buttons(p.id)
                    .unwrap_or([Button::None, Button::None]),
                holds_dip: engine.holds_dip(p.id),
            }
        })
        .collect()
}

/// IPC-29: whether anything stored changed, not counting the `level` of an enabled group master
/// (it follows the fader, which has its own small delta).
fn stored_changed(old: &[StoredInfo], new: &[StoredInfo]) -> bool {
    let same = |a: &StoredInfo, b: &StoredInfo| {
        a == b
            || match (&a.master, &b.master) {
                (Some(Master::Group(x)), Some(Master::Group(y))) if x.enabled && y.enabled => {
                    let level = GroupMaster {
                        level: y.level,
                        ..x.clone()
                    };
                    let a = StoredInfo {
                        master: Some(Master::Group(level)),
                        ..a.clone()
                    };
                    a == *b
                }
                // FX-60: a size master's level follows its fader.
                (Some(Master::Size(x)), Some(Master::Size(y))) => {
                    let level = SizeMaster {
                        level: y.level,
                        ..x.clone()
                    };
                    let a = StoredInfo {
                        master: Some(Master::Size(level)),
                        ..a.clone()
                    };
                    a == *b
                }
                _ => false,
            }
    };
    old.len() != new.len() || !old.iter().zip(new).all(|(a, b)| same(a, b))
}

fn live_info(engine: &Engine, id: PlaybackId) -> LiveInfo {
    let cue = engine.list_live(id).map(|l| CueLive {
        current: l.current,
        next: l.next,
        progress: l.progress,
        paused: l.paused,
        mid_moving: l.mid_moving,
    });
    let bpm = engine.effective_bpm(id);
    let multiplier = engine.effective_multiplier(id);
    let size = engine.effective_size(id);
    let holding = engine
        .playback(id)
        .is_some_and(|p| p.kind == cmdmx_core::playback::Kind::GroupMaster)
        .then(|| engine.holding(id));
    let dips = engine.dips(id);
    let Some(s) = engine.playback_state(id) else {
        return LiveInfo {
            level: 0.0,
            state: "off",
            fading: false,
            dips,
            flash: false,
            latched: false,
            fired: None,
            cue,
            bpm,
            multiplier,
            holding,
            size,
        };
    };
    LiveInfo {
        level: s.level,
        state: if s.is_active() {
            "active"
        } else if s.is_releasing() {
            "releasing"
        } else {
            "off"
        },
        fading: s.is_fading(),
        dips,
        flash: s.flash || s.latched,
        latched: s.latched,
        fired: s.activated,
        cue,
        bpm,
        multiplier,
        holding,
        size,
    }
}

/// PBK-03: the current page and what its slots hold. IPC-70: while a list is unfolded, the cue
/// page and its cue slots.
#[derive(Serialize, Clone, PartialEq)]
struct PageInfo {
    number: u16,
    count: u16,
    unfold: Option<UnfoldInfo>,
    slots: Vec<SlotInfo>,
}

#[derive(Serialize, Clone, PartialEq)]
struct UnfoldInfo {
    playback: PlaybackId,
    page: u16,
    cue_page: u16,
    cue_pages: u16,
}

#[derive(Serialize, Clone, PartialEq)]
#[serde(untagged)]
enum SlotInfo {
    Plain {
        /// 1-based.
        slot: u16,
        playback: Option<PlaybackId>,
    },
    /// IPC-70: a cue of the unfolded list and how far its fader is up.
    Cue {
        slot: u16,
        playback: PlaybackId,
        cue: f64,
        level: f32,
        active: bool,
    },
    /// IPC-70: the append slot (`cue` is null).
    Append {
        slot: u16,
        playback: PlaybackId,
        cue: (),
    },
}

fn page_info(engine: &Engine) -> PageInfo {
    let Some(unfold) = engine.unfold() else {
        return PageInfo {
            number: engine.page(),
            count: PAGES,
            unfold: None,
            slots: (1..)
                .zip(engine.page_slots())
                .map(|(slot, playback)| SlotInfo::Plain { slot, playback })
                .collect(),
        };
    };
    let list = unfold.playback;
    let slots = (1..).zip(engine.unfold_slots()).map(|(slot, s)| match s {
        UnfoldSlot::Cue(cue) => {
            let state = engine.cue_state(list, cue);
            SlotInfo::Cue {
                slot,
                playback: list,
                cue: cue.as_f64(),
                level: state.map_or(0.0, |s| s.level),
                active: state.is_some_and(|s| s.is_active()),
            }
        }
        UnfoldSlot::Append => SlotInfo::Append {
            slot,
            playback: list,
            cue: (),
        },
        UnfoldSlot::Empty => SlotInfo::Plain {
            slot,
            playback: None,
        },
    });
    PageInfo {
        number: unfold.cue_page,
        count: unfold.cue_pages,
        unfold: Some(UnfoldInfo {
            playback: list,
            page: engine.page(),
            cue_page: unfold.cue_page,
            cue_pages: unfold.cue_pages,
        }),
        slots: slots.collect(),
    }
}

#[derive(Serialize)]
struct FixtureInfo<'a> {
    id: FixtureId,
    number: u32,
    name: &'a str,
    profile: &'a str,
    mode: &'a str,
    universe: UniverseId,
    address: u16,
    footprint: u16,
    /// IPC-42: the mode's cell count, 0 without cells.
    cells: usize,
    virtual_dimmer: bool,
    handle: Option<Handle>,
    /// PAT-34: off the output map; `universe` and `address` are the remembered place.
    parked: bool,
    /// PLN-19: how the rig plan draws it, from its mode.
    kind: FixtureKind,
    /// PAT-47: attribute name to its behaviour; absent when none is set.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    behaviour: &'a BTreeMap<String, Behaviour>,
    /// PAT-46: absent when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    swap_pan_tilt: bool,
    /// PAT-55: absent when false.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    ignore_masters: bool,
    /// PLN-06: absent while unplaced.
    #[serde(skip_serializing_if = "Option::is_none")]
    place: Option<Place>,
    /// PAT-52: absent until the daemon has given one.
    #[serde(skip_serializing_if = "Option::is_none")]
    uuid: Option<&'a str>,
    /// IPC-21: attribute name to group, for placing programmer values.
    attributes: BTreeMap<&'a str, AttributeGroup>,
    /// IPC-42: attribute name to group over all the mode's cells; absent without cells.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    cell_attributes: BTreeMap<&'a str, AttributeGroup>,
    /// PAT-09: every mode name of the fixture's profile, in profile order.
    modes: Vec<&'a str>,
    /// IPC-69, UI-96: the lamp macros the mode has; absent when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    macros: Vec<Macro>,
}

#[derive(Serialize, Clone, PartialEq)]
struct GroupInfo {
    id: GroupId,
    #[serde(serialize_with = "serialize_wire_items")]
    fixtures: Vec<Item>,
    #[serde(skip_serializing_if = "Option::is_none")]
    legend: Option<String>,
}

/// PAL-25: one palette as clients draw it.
#[derive(Serialize, Clone, PartialEq)]
struct PaletteInfo {
    id: PaletteId,
    number: u32,
    window: cmdmx_core::palette::Window,
    handle: u16,
    legend: String,
    icon: Option<String>,
    auto_icon: Option<AutoIcon>,
    kind: PaletteKind,
    groups: Vec<AttributeGroup>,
    /// FX-39: the effect entries the palette holds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    effects: Vec<PaletteEffectInfo>,
}

#[derive(Serialize, Clone, PartialEq)]
struct PaletteEffectInfo {
    look: Option<String>,
    shape: cmdmx_core::effect::Shape,
}

/// PAL-25: the master time (s) and overlap (%) and the default Record By, as clients show them.
#[derive(Serialize, Clone, PartialEq)]
struct PaletteSettings {
    time: f32,
    overlap: f32,
    record_by: RecordBy,
}

fn palette_settings(engine: &Engine) -> PaletteSettings {
    let s = engine.settings();
    PaletteSettings {
        time: s.palette_time,
        overlap: s.palette_overlap,
        record_by: s.record_by,
    }
}

/// IPC-33: the programmer settings (PRG-42), as clients show them.
#[derive(Serialize, Clone, PartialEq)]
struct ProgrammerSettings {
    clear_precedence: ClearPrecedence,
    clear_ltp: ClearLtp,
    lowlight_level: f32,
    channel_levels: ChannelLevels,
}

fn programmer_settings(engine: &Engine) -> ProgrammerSettings {
    let s = engine.settings();
    ProgrammerSettings {
        clear_precedence: s.clear_precedence,
        clear_ltp: s.clear_ltp,
        lowlight_level: s.lowlight_level,
        channel_levels: s.channel_levels,
    }
}

/// FX-90: one image of the show, with a 64 x 64 thumbnail and never the pixels.
#[derive(Serialize, Clone, PartialEq)]
struct ImageInfo {
    id: cmdmx_core::image::ImageId,
    name: String,
    width: u16,
    height: u16,
    thumbnail: String,
}

fn image_infos(engine: &Engine) -> Vec<ImageInfo> {
    (engine.images().iter())
        .map(|i| ImageInfo {
            id: i.id,
            name: i.name.clone(),
            width: i.width,
            height: i.height,
            thumbnail: crate::images::thumbnail(i),
        })
        .collect()
}

fn zone_member_lists(engine: &Engine) -> Vec<Vec<cmdmx_core::zone::Member>> {
    (engine.zones().iter())
        .map(|z| engine.zone_members(z.id).unwrap_or_default().to_vec())
        .collect()
}

/// What an image list shows apart from the thumbnails, cheap enough to compare every tick.
fn image_keys(engine: &Engine) -> Vec<(cmdmx_core::image::ImageId, String, u16, u16)> {
    (engine.images().iter())
        .map(|i| (i.id, i.name.clone(), i.width, i.height))
        .collect()
}

/// IPC-72, ZON-15: one zone of the show with its members and layers as the show saves them.
#[derive(Serialize)]
struct ZoneInfo<'a> {
    id: ZoneId,
    name: &'a str,
    handle: Handle,
    rect: Rect,
    plane: cmdmx_core::zone::Plane,
    depth: cmdmx_core::zone::Depth,
    /// 0-based position in the zone order.
    order: usize,
    /// ZON-23: the box of a volume, else null.
    #[serde(rename = "box")]
    volume: Option<cmdmx_core::zone::Box3>,
    /// ZON-26: the corners of a tilted canvas, else null.
    corners: Option<[[f32; 3]; 4]>,
    slice: cmdmx_core::zone::Slice,
    /// `[fixture, cell | null, u, v]`, and `w` after them in a volume.
    members: Vec<MemberRow>,
    #[serde(serialize_with = "serialize_wire_items")]
    exclude: &'a [Item],
    bpm: f32,
    output: Option<effect::MapOutput>,
    top: f32,
    gamma: f32,
    /// ZON-08: the fixture that carries the zone's intensity and layer values.
    fixture: FixtureId,
    layers: &'a [cmdmx_core::zone::Layer],
    /// ZNB-04, 05: what a layer lacks (a video file, an NDI source), one line each.
    status: Vec<String>,
}

/// A member as the snapshot lists it: four numbers on a plane, five in a volume (ZON-23).
#[derive(Serialize)]
#[serde(untagged)]
enum MemberRow {
    Flat((FixtureId, Option<u16>, f32, f32)),
    Volume((FixtureId, Option<u16>, f32, f32, f32)),
}

fn zone_infos(engine: &Engine) -> Vec<ZoneInfo<'_>> {
    (engine.zones().iter().enumerate())
        .map(|(order, z)| ZoneInfo {
            id: z.id,
            name: &z.name,
            handle: z.handle,
            rect: z.rect,
            plane: z.plane,
            depth: z.depth,
            volume: z.volume,
            corners: z.corners(),
            slice: z.slice,
            order,
            members: (engine.zone_members(z.id).unwrap_or_default().iter())
                .map(|m| match m.w {
                    Some(w) => MemberRow::Volume((m.item.fixture, m.item.cell, m.u, m.v, w)),
                    None => MemberRow::Flat((m.item.fixture, m.item.cell, m.u, m.v)),
                })
                .collect(),
            exclude: &z.exclude,
            bpm: z.bpm,
            output: z.output,
            top: z.top,
            gamma: z.gamma,
            fixture: z.fixture,
            layers: &z.layers,
            status: engine.zone_status(z.id),
        })
        .collect()
}

/// Whether the zones and their members are what `zones` and `members` hold; allocates nothing.
fn zones_same(
    engine: &Engine,
    zones: &[cmdmx_core::zone::Zone],
    members: &[Vec<cmdmx_core::zone::Member>],
    status: &[Vec<String>],
) -> bool {
    engine.zones() == zones
        && (zones.iter().zip(members)).all(|(z, m)| engine.zone_members(z.id) == Some(m.as_slice()))
        && (zones.iter().zip(status)).all(|(z, s)| engine.zone_status(z.id) == *s)
}

/// MED-01: a library entry as the delta compares it: the entry, its users, missing, live.
type MediaKey = (
    cmdmx_core::zone::Media,
    Vec<cmdmx_core::zone::MediaUser>,
    bool,
    bool,
);

fn media_keys(engine: &Engine) -> Vec<MediaKey> {
    (engine.media().iter())
        .map(|m| {
            (
                m.clone(),
                engine.media_users(m.id),
                engine.media_missing(m.id),
                engine.media_live(m.id),
            )
        })
        .collect()
}

/// MED-01: whether the library is as `keys` has it, without cloning an entry. MED-04: the users
/// are worked out again only after an edit (`Engine::edits`), never every tick.
fn media_same(engine: &Engine, keys: &[MediaKey], edited: bool) -> bool {
    engine.media().len() == keys.len()
        && (engine.media().iter().zip(keys)).all(|(m, k)| {
            *m == k.0
                && engine.media_missing(m.id) == k.2
                && engine.media_live(m.id) == k.3
                && (!edited || engine.media_users(m.id) == k.1)
        })
}

fn ndi_key(engine: &Engine) -> (bool, Vec<String>) {
    let (available, sources) = engine.ndi();
    (available, sources.to_vec())
}

/// ZON-14: the snapshot's `ndi` and its delta's.
fn ndi_json(engine: &Engine) -> serde_json::Value {
    let (available, sources) = engine.ndi();
    serde_json::json!({"available": available, "sources": sources})
}

fn zone_status_lists(engine: &Engine) -> Vec<Vec<String>> {
    (engine.zones().iter())
        .map(|z| engine.zone_status(z.id))
        .collect()
}

/// MED-01: a library entry as the show saves it, with where it is used, whether its file is
/// gone and, for a source, whether it is on the air.
#[derive(Serialize)]
struct MediaInfo<'a> {
    #[serde(flatten)]
    media: &'a cmdmx_core::zone::Media,
    users: Vec<cmdmx_core::zone::MediaUser>,
    missing: bool,
    live: bool,
}

fn media_infos(engine: &Engine) -> Vec<MediaInfo<'_>> {
    (engine.media().iter())
        .map(|m| MediaInfo {
            media: m,
            users: engine.media_users(m.id),
            missing: engine.media_missing(m.id),
            live: engine.media_live(m.id),
        })
        .collect()
}

#[derive(Serialize)]
struct MediaDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    media: &'a [MediaInfo<'a>],
}

#[derive(Serialize)]
struct NdiDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    ndi: serde_json::Value,
}

#[derive(Serialize)]
struct ZonesDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    zones: &'a [ZoneInfo<'a>],
}

#[derive(Serialize)]
struct ImagesDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    images: &'a [ImageInfo],
}

/// PLN-06: the rig plan's settings.
#[derive(Serialize, Clone, PartialEq)]
struct PlanSettings {
    plan_grid: f32,
}

fn plan_settings(engine: &Engine) -> PlanSettings {
    PlanSettings {
        plan_grid: engine.settings().plan_grid,
    }
}

#[derive(Serialize)]
struct PlanSettingsDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    settings: PlanSettings,
}

#[derive(Serialize)]
struct ProgrammerSettingsDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    settings: ProgrammerSettings,
}

#[derive(Serialize)]
struct PaletteSettingsDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    settings: PaletteSettings,
}

#[derive(Serialize)]
struct PalettesDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    palettes: &'a [PaletteInfo],
}

/// PAL-25: sorted by number.
fn palette_infos(engine: &Engine) -> Vec<PaletteInfo> {
    let mut list: Vec<PaletteInfo> = engine
        .palettes()
        .map(|p| PaletteInfo {
            id: p.id,
            number: p.number,
            window: p.window,
            handle: p.handle,
            legend: p.legend.clone(),
            icon: p.icon.clone(),
            auto_icon: engine.palette_auto_icon(p.number),
            kind: p.kind(),
            groups: engine.palette_groups(p.number),
            effects: (p.effects.iter())
                .map(|e| PaletteEffectInfo {
                    look: e.look.clone(),
                    shape: e.shape,
                })
                .collect(),
        })
        .collect();
    list.sort_by_key(|p| p.number);
    list
}

#[derive(Serialize)]
struct Snapshot<'a> {
    /// REL-26: the daemon's pid, so the app tells its own engine from another one.
    pid: u32,
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    faders_per_page: u16,
    grand_master: f32,
    page: PageInfo,
    playbacks: Vec<PlaybackEntry<'a>>,
    /// CUE-26, CUE-40: the connected list.
    connected: Option<PlaybackId>,
    pages: Vec<PageLegendInfo>,
    easy: EasyInfo<'a>,
    dbo: bool,
    playback_settings: PlaybackSettingsInfo,
    fixtures: Vec<FixtureInfo<'a>>,
    groups: Vec<GroupInfo>,
    palettes: Vec<PaletteInfo>,
    palette_settings: PaletteSettings,
    programmer_settings: ProgrammerSettings,
    plan_settings: PlanSettings,
    /// FX-90
    images: Vec<ImageInfo>,
    /// IPC-72, ZON-15: the zones, their members and layers; deltas follow as `zones`.
    zones: Vec<ZoneInfo<'a>>,
    /// IPC-72: the video files of the show (none can be imported yet).
    media: Vec<MediaInfo<'a>>,
    /// IPC-72, ZON-14: what the NDI finder last found; deltas follow as `ndi`.
    ndi: serde_json::Value,
    programmer: &'a ProgrammerView,
    /// FX-32: the look gallery and the shapes; constant, so never in a delta.
    effect_catalogue: EffectCatalogue,
    outputs: Vec<OutputJson>,
    /// IPC-58: what each fixture and cell outputs; deltas follow as `output`.
    output: Vec<crate::live::Entry>,
    /// TML-35: deltas follow as `timeline_position`.
    timeline_positions: Vec<crate::live::Position>,
    show: &'a ShowState,
    undo: &'a UndoInfo,
    /// CTL-39
    control: &'a serde_json::Value,
    /// IPC-51: the message history, oldest first.
    messages: &'a [HistoryMessage],
    /// IPC-50
    locked: bool,
    /// AST-04, AST-05
    assistant: serde_json::Value,
    /// IPC-67
    blind: bool,
    /// IPC-67 (BLD-04): the palette being edited, or null.
    editing: Option<EditingInfo>,
    /// IPC-65: whether a code is saved; never the code.
    lock_code_saved: bool,
    /// RMT-02: `Remote::info`; never the salt, the hash or the password.
    remote: &'a serde_json::Value,
    /// LNK-04: `Link::info`; never the password.
    link: &'a serde_json::Value,
    /// TML-18: the song's output and offset; deltas follow as `timecode`.
    timecode: &'a serde_json::Value,
}

/// OUT-33: one output node with its fields, state and detail.
#[derive(Serialize)]
struct OutputJson {
    #[serde(flatten)]
    node: Node,
    state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
}

impl From<&OutputStatus> for OutputJson {
    fn from(o: &OutputStatus) -> Self {
        let (state, detail) = shown(o.state, &o.detail);
        OutputJson {
            node: o.node.clone(),
            state,
            detail,
        }
    }
}

fn output_jsons(outputs: &[OutputStatus]) -> Vec<OutputJson> {
    outputs.iter().map(OutputJson::from).collect()
}

#[derive(Serialize)]
struct ShowDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    state: &'a ShowState,
}

#[derive(Serialize)]
struct OutputsDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    outputs: Vec<OutputJson>,
}

#[derive(Serialize)]
struct ProgrammerDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    view: &'a ProgrammerView,
}

#[derive(Serialize)]
struct GroupsDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    groups: &'a [GroupInfo],
}

#[derive(Serialize)]
struct FixturesDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    fixtures: Vec<FixtureInfo<'a>>,
}

#[derive(Serialize)]
struct PlaybackDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    id: PlaybackId,
    #[serde(flatten)]
    live: LiveInfo,
}

#[derive(Serialize)]
struct ConnectedDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    id: Option<PlaybackId>,
}

#[derive(Serialize)]
struct PlaybacksDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    playbacks: Vec<PlaybackEntry<'a>>,
}

/// EZY-02: the Easy view as clients see it; never the code.
#[derive(Serialize)]
struct EasyInfo<'a> {
    sections: &'a [cmdmx_core::easy::Section],
    has_code: bool,
}

fn easy_info(engine: &Engine) -> EasyInfo<'_> {
    let view = engine.easy();
    EasyInfo {
        sections: &view.sections,
        has_code: view.code.is_some(),
    }
}

#[derive(Serialize)]
struct EasyDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    easy: EasyInfo<'a>,
}

/// EZY-04: whether this code lets a client out of Easy mode.
pub fn easy_leave_ok(engine: &Engine, code: Option<&str>) -> bool {
    match &engine.easy().code {
        None => true,
        Some(c) => code == Some(c.as_str()) || code == Some(MASTER_CODE),
    }
}

#[derive(Serialize)]
struct PagesDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    pages: &'a [PageLegendInfo],
}

#[derive(Serialize)]
struct DboDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    on: bool,
}

#[derive(Serialize)]
struct PlaybackSettingsDelta<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    settings: &'a PlaybackSettingsInfo,
}

#[derive(Serialize)]
struct GrandMasterDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    level: f32,
}

#[derive(Serialize)]
struct PageDelta {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(flatten)]
    page: PageInfo,
}

#[derive(Serialize)]
struct Text<'a> {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    message: &'a str,
    /// IPC-51: when; only on `warning` and `notice`.
    #[serde(skip_serializing_if = "Option::is_none")]
    at: Option<&'a str>,
}

/// Serialisation of these plain structs cannot fail; if it ever did, an empty
/// string is skipped by the clients rather than panicking.
fn to_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The whole playback list, stored part and live part together.
fn entries<'a>(stored: &'a [StoredInfo], engine: &'a Engine) -> Vec<PlaybackEntry<'a>> {
    stored
        .iter()
        .map(|s| PlaybackEntry {
            live: live_info(engine, s.id),
            stored: s,
            timeline: (engine.playback(s.id))
                .and_then(|p| p.timeline.as_ref())
                .map(TimelineWire::from),
        })
        .collect()
}

fn group_infos(engine: &Engine) -> Vec<GroupInfo> {
    engine
        .groups()
        .into_iter()
        .map(|(id, fixtures)| GroupInfo {
            id,
            fixtures,
            legend: engine.group_legend(id).map(String::from),
        })
        .collect()
}

/// PAT-09: the patch as clients see it, with each fixture's mode described.
fn fixture_infos(engine: &Engine) -> Vec<FixtureInfo<'_>> {
    engine
        .fixtures()
        .map(|f| {
            let mode = engine.fixture_mode(f.id);
            FixtureInfo {
                id: f.id,
                number: f.number,
                name: &f.name,
                profile: &f.profile,
                mode: mode.map_or("", |m| m.name.as_str()),
                universe: f.universe,
                address: f.address,
                footprint: mode.map_or(0, |m| m.footprint),
                cells: mode.map_or(0, |m| m.cells.len()),
                virtual_dimmer: mode.is_some_and(|m| m.has_virtual_dimmer()),
                handle: f.handle,
                parked: f.parked,
                kind: mode.map_or(FixtureKind::Other, Mode::kind),
                behaviour: &f.behaviour,
                swap_pan_tilt: f.swap_pan_tilt,
                ignore_masters: f.ignore_masters,
                place: f.place,
                uuid: f.uuid.as_deref(),
                attributes: (mode.iter())
                    .flat_map(|m| m.logical_attributes())
                    .map(|l| (l.name, l.group))
                    .collect(),
                cell_attributes: (mode.iter())
                    .flat_map(|m| (1..=m.cells.len()).flat_map(|n| m.cell_attributes(n as u16)))
                    .map(|l| (l.name, l.group))
                    .collect(),
                modes: (engine.profile(&f.profile).into_iter())
                    .flat_map(|p| p.modes.iter().map(|m| m.name.as_str()))
                    .collect(),
                macros: [Macro::LampOn, Macro::LampOff, Macro::Reset]
                    .into_iter()
                    .filter(|k| {
                        (mode.iter())
                            .flat_map(|m| &m.attributes)
                            .any(|a| a.slots.iter().any(|s| s.r#macro == Some(*k)))
                    })
                    .collect(),
            }
        })
        .collect()
}

/// IPC-50: the refusal while locked.
pub const LOCKED: &str = "Console is locked";

/// AST-05: an assistant's change while the operator has not allowed it.
pub const NOT_ALLOWED: &str = "The assistant may not change the show: allow it in CMDMX";

fn assistant_refusal_of(text: &str) -> Option<&'static str> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    assistant_refusal(v.get("cmd")?.as_str()?)
}

/// AST-07: `assistant: group.record {"group":12}`, the command and its arguments without `v`.
fn assistant_line(text: &str) -> String {
    let mut v: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
    let cmd = v
        .get("cmd")
        .and_then(|c| c.as_str())
        .unwrap_or("?")
        .to_owned();
    if let Some(o) = v.as_object_mut() {
        o.remove("v");
        o.remove("cmd");
    }
    format!("assistant: {cmd} {v}")
}

/// AST-04, AST-05: the `assistant` delta to every client.
pub fn assistant_delta(allowed: bool, connected: u32) -> String {
    to_json(&serde_json::json!({
        "v": PROTOCOL, "type": "assistant", "allowed": allowed, "connected": connected
    }))
}

/// IPC-50: the master code, printed in the manual so a forgotten code never ends a show.
pub(crate) const MASTER_CODE: &str = "68340";

/// IPC-50: the lock. `code` is `Some` while locked; `flag` mirrors it for the client threads.
/// IPC-65: `saved` is this console's own code, kept in `state_file` and never in a show.
#[derive(Default)]
pub struct Lock {
    code: Option<String>,
    flag: Arc<AtomicBool>,
    saved: Option<String>,
    state_file: Option<std::path::PathBuf>,
}

impl Lock {
    /// Reads the saved code from `state_file` (key `lock_code`).
    pub fn load(state_file: &std::path::Path) -> Lock {
        let saved = std::fs::read_to_string(state_file)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("lock_code")?.as_str().map(String::from));
        Lock {
            saved,
            state_file: Some(state_file.to_path_buf()),
            ..Lock::default()
        }
    }

    /// Whether the lock changed. A second lock is refused, an unlock while unlocked is a no-op.
    /// `code` `None` locks with the saved code (IPC-65); an unlock without a code is wrong.
    pub fn set(&mut self, on: bool, code: Option<&str>) -> Result<bool, &'static str> {
        match (&self.code, on) {
            (Some(_), true) => Err(LOCKED),
            (None, true) => {
                let Some(code) = code.or(self.saved.as_deref()) else {
                    return Err("Save a lock code first: Lock, then Save as this console's code");
                };
                self.code = Some(code.to_string());
                self.flag.store(true, Ordering::Relaxed);
                Ok(true)
            }
            (None, false) => Ok(false),
            (Some(c), false) if code == Some(c.as_str()) || code == Some(MASTER_CODE) => {
                self.code = None;
                self.flag.store(false, Ordering::Relaxed);
                Ok(true)
            }
            (Some(_), false) => Err("Wrong code"),
        }
    }

    /// IPC-65: keep or forget the code. A write error is a warning; the code then lasts this run.
    pub fn save(&mut self, code: Option<String>) -> Result<(), String> {
        self.saved = code;
        let Some(path) = &self.state_file else {
            return Ok(());
        };
        let value = self
            .saved
            .clone()
            .map_or(serde_json::Value::Null, Into::into);
        crate::shows::update_state(path, "lock_code", value)
            .map_err(|e| format!("cannot save the lock code: {e}"))
    }

    pub fn code_saved(&self) -> bool {
        self.saved.is_some()
    }

    pub fn is_on(&self) -> bool {
        self.code.is_some()
    }

    /// What the client threads read.
    pub fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.flag)
    }
}

/// IPC-50: the `locked` delta to every client.
pub fn locked_delta(on: bool) -> String {
    to_json(&serde_json::json!({"v": PROTOCOL, "type": "locked", "locked": on}))
}

/// IPC-67 (BLD-04): the palette being edited.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EditingInfo {
    pub number: u32,
    pub legend: String,
}

pub fn editing_info(engine: &Engine) -> Option<EditingInfo> {
    let id = engine.editing()?;
    let p = engine.palettes().find(|p| p.id == id)?;
    Some(EditingInfo {
        number: p.number,
        legend: p.legend.clone(),
    })
}

/// IPC-67 (BLD-04): the `editing` delta to every client.
pub fn editing_delta(editing: &Option<EditingInfo>) -> String {
    to_json(&serde_json::json!({"v": PROTOCOL, "type": "editing", "editing": editing}))
}

/// IPC-67: the `blind` delta to every client.
pub fn blind_delta(on: bool) -> String {
    to_json(&serde_json::json!({"v": PROTOCOL, "type": "blind", "blind": on}))
}

/// IPC-67: a refused stored change in Blind, to every client.
pub fn on_stage(sentence: &str) -> String {
    to_json(&serde_json::json!({"v": PROTOCOL, "type": "on_stage", "message": sentence}))
}

/// IPC-65: the `lock_code_saved` delta to every client.
pub fn lock_code_saved_delta(saved: bool) -> String {
    to_json(
        &serde_json::json!({"v": PROTOCOL, "type": "lock_code_saved", "lock_code_saved": saved}),
    )
}

/// Tests that do not care about the assistant.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn snapshot(
    engine: &Engine,
    outputs: &[OutputStatus],
    show: &ShowState,
    undo: &UndoInfo,
    control: &serde_json::Value,
    messages: &[HistoryMessage],
    locked: bool,
    remote: &serde_json::Value,
    lock_code_saved: bool,
) -> String {
    snapshot_with_assistant(
        engine,
        outputs,
        show,
        undo,
        control,
        messages,
        locked,
        remote,
        &serde_json::Value::Null,
        &serde_json::Value::Null,
        lock_code_saved,
        (false, 0),
    )
}

/// IPC-03/10/20: full state for a freshly connected client. `assistant` is `(allowed, connected)`
/// (AST-04, AST-05).
#[allow(clippy::too_many_arguments)]
pub fn snapshot_with_assistant(
    engine: &Engine,
    outputs: &[OutputStatus],
    show: &ShowState,
    undo: &UndoInfo,
    control: &serde_json::Value,
    messages: &[HistoryMessage],
    locked: bool,
    remote: &serde_json::Value,
    link: &serde_json::Value,
    timecode: &serde_json::Value,
    lock_code_saved: bool,
    assistant: (bool, u32),
) -> String {
    let stored = stored_infos(engine);
    to_json(&Snapshot {
        pid: std::process::id(),
        v: PROTOCOL,
        kind: "snapshot",
        faders_per_page: engine.settings().faders_per_page,
        grand_master: engine.grand_master(),
        page: page_info(engine),
        playbacks: entries(&stored, engine),
        connected: engine.connected(),
        pages: page_legends(engine),
        easy: easy_info(engine),
        dbo: engine.dbo(),
        playback_settings: playback_settings(engine),
        fixtures: fixture_infos(engine),
        groups: group_infos(engine),
        palettes: palette_infos(engine),
        palette_settings: palette_settings(engine),
        programmer_settings: programmer_settings(engine),
        plan_settings: plan_settings(engine),
        images: image_infos(engine),
        zones: zone_infos(engine),
        media: media_infos(engine),
        ndi: ndi_json(engine),
        programmer: &engine.programmer_view(),
        effect_catalogue: effect_catalogue(),
        outputs: output_jsons(outputs),
        output: crate::live::entries(engine),
        timeline_positions: crate::live::positions(engine),
        show,
        undo,
        control,
        messages,
        locked,
        assistant: serde_json::json!({"allowed": assistant.0, "connected": assistant.1}),
        blind: engine.blind(),
        editing: editing_info(engine),
        lock_code_saved,
        remote,
        link,
        timecode,
    })
}

/// FX-32: one look of the gallery.
#[derive(Serialize)]
struct LookInfo {
    id: usize,
    name: &'static str,
    group: LookGroup,
    shape: effect::Shape,
    attribute: Option<&'static str>,
}

/// FX-88: a look's group: its attribute group, or `Pixel` for a map.
#[derive(Serialize)]
#[serde(untagged)]
enum LookGroup {
    Attribute(AttributeGroup),
    Pixel(&'static str),
}

#[derive(Serialize)]
struct EffectShapes {
    wave: [effect::Wave; 11],
    path: [effect::Path; 10],
    colour: [effect::ColourShape; 5],
    steps: [effect::Shape; 1],
    map: [effect::Shape; 6],
    /// ZON-23: the 3D contents of a zone.
    volume: [cmdmx_core::zone::Source3; 3],
}

#[derive(Serialize)]
struct EffectCatalogue {
    looks: Vec<LookInfo>,
    shapes: EffectShapes,
}

fn effect_catalogue() -> EffectCatalogue {
    use effect::{ColourShape as C, MapSource as M, Path as P, Wave as W};
    EffectCatalogue {
        looks: (effect::LOOKS.iter().enumerate())
            .map(|(i, l)| LookInfo {
                id: i + 1,
                name: l.name,
                group: match l.shape {
                    effect::Shape::Map(_) => LookGroup::Pixel("Pixel"),
                    _ => LookGroup::Attribute(l.group),
                },
                shape: l.shape,
                attribute: l.attribute,
            })
            .collect(),
        shapes: EffectShapes {
            wave: [
                W::Sine,
                W::Triangle,
                W::RampUp,
                W::RampDown,
                W::Square,
                W::Random,
                W::Pulse,
                W::HalfSine,
                W::Flicker,
                W::Lightning,
                W::Burst,
            ],
            path: [
                P::Circle,
                P::Eight,
                P::Square,
                P::Triangle,
                P::LinePan,
                P::LineTilt,
                P::Ballyhoo,
                P::Spiral,
                P::Star,
                P::RandomPosition,
            ],
            colour: [C::Rainbow, C::HueShift, C::ColourMix, C::Fire, C::Water],
            steps: [effect::Shape::Steps],
            map: [
                effect::Shape::Map(M::Linear),
                effect::Shape::Map(M::Radial),
                effect::Shape::Map(M::Sweep),
                effect::Shape::Map(M::Noise),
                effect::Shape::Map(M::Text),
                effect::Shape::Map(M::Image),
            ],
            volume: [
                cmdmx_core::zone::Source3::Plane3,
                cmdmx_core::zone::Source3::Sphere,
                cmdmx_core::zone::Source3::Noise3,
            ],
        },
    }
}

/// IPC-24: one value of a cue's state.
#[derive(Serialize)]
struct CueViewValue {
    value: Value,
    from: CueNumber,
    /// Only for a palette reference.
    #[serde(skip_serializing_if = "Option::is_none")]
    palette: Option<PaletteId>,
}

#[derive(Serialize)]
struct CueViewFixture {
    #[serde(serialize_with = "serialize_wire_item")]
    fixture: Item,
    values: BTreeMap<String, CueViewValue>,
    /// CUE-61: the cue's own values that are off.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dormant: BTreeMap<String, CueViewDormant>,
}

/// CUE-61: one value that is off.
#[derive(Serialize)]
struct CueViewDormant {
    value: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    palette: Option<PaletteId>,
}

/// CUE-59: one effect entry of the cue's state and the cue it is hard in.
#[derive(Serialize)]
struct CueViewEffect {
    entry: effect::EntryId,
    #[serde(skip_serializing_if = "Option::is_none")]
    look: Option<String>,
    shape: effect::Shape,
    attributes: Vec<String>,
    #[serde(serialize_with = "serialize_wire_items")]
    members: Vec<Item>,
    from: CueNumber,
}

#[derive(Serialize)]
struct CueViewMessage {
    v: u64,
    #[serde(rename = "type")]
    kind: &'static str,
    playback: PlaybackId,
    cue: CueNumber,
    fixtures: Vec<CueViewFixture>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    effects: Vec<CueViewEffect>,
    /// PRG-80: each item's position in the recorded order; absent when the cue has none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    order: BTreeMap<Item, u32>,
}

/// CUE-54, IPC-24: the answer to `cue.view`, sorted by fixture; a palette reference shows what
/// its palette resolves (as `contents`, IPC-21) with its id.
pub fn cue_view(engine: &Engine, id: PlaybackId, cue: CueNumber) -> Result<String, CoreError> {
    let mut rows = BTreeMap::new();
    for (item, attributes) in engine.cue_view(id, cue)? {
        let values = (attributes.into_iter())
            .map(|(name, v)| {
                let palette = match v.value {
                    Stored::Reference(r) => Some(r.palette),
                    Stored::Value(_) => None,
                };
                let value = engine.resolve_stored(item, &name, v.value);
                let shown = CueViewValue {
                    value,
                    from: v.from,
                    palette,
                };
                (name, shown)
            })
            .collect();
        let row = CueViewFixture {
            fixture: item,
            values,
            dormant: BTreeMap::new(),
        };
        rows.insert(item, row);
    }
    // CUE-61: what the cue holds off; an item with nothing else still gets its row.
    let held = engine
        .playback(id)
        .and_then(|p| p.cues.iter().find(|c| c.number == cue));
    for (item, attributes) in held.iter().flat_map(|c| &c.dormant) {
        let row = rows.entry(*item).or_insert_with(|| CueViewFixture {
            fixture: *item,
            values: BTreeMap::new(),
            dormant: BTreeMap::new(),
        });
        for (name, stored) in attributes {
            let palette = match stored {
                Stored::Reference(r) => Some(r.palette),
                Stored::Value(_) => None,
            };
            let value = engine.resolve_stored(*item, name, *stored);
            row.dormant
                .insert(name.clone(), CueViewDormant { value, palette });
        }
    }
    let fixtures: Vec<_> = rows.into_values().collect();
    let effects = (engine.cue_effects(id, cue)?.into_iter())
        .map(|v| CueViewEffect {
            entry: v.entry.id,
            look: v.entry.look,
            shape: v.entry.shape,
            attributes: v.entry.attributes,
            members: v.entry.members,
            from: v.from,
        })
        .collect();
    Ok(to_json(&CueViewMessage {
        v: PROTOCOL,
        kind: "cue.view",
        playback: id,
        cue,
        fixtures,
        effects,
        order: (engine
            .playback(id)
            .and_then(|p| p.cues.iter().find(|c| c.number == cue)))
        .map(|c| c.order.clone())
        .unwrap_or_default(),
    }))
}

/// IPC-54: the answer to `usage`, counted by the core.
pub fn usage(
    engine: &Engine,
    query: &Usage,
    controls: Vec<serde_json::Value>,
) -> Result<String, CoreError> {
    Ok(to_json(&match query {
        Usage::Palette(n) => {
            let u = engine.palette_usage(*n)?;
            serde_json::json!({"v": PROTOCOL, "type": "usage", "palette": n,
                "cues": u.cues, "playbacks": u.playbacks, "controls": controls})
        }
        Usage::Group(n) => {
            engine.group(*n).ok_or(CoreError::UnknownGroup(*n))?;
            serde_json::json!({"v": PROTOCOL, "type": "usage", "group": n, "controls": controls})
        }
        Usage::Playback(id) => {
            (engine.playbacks().any(|p| p.id == *id))
                .then_some(())
                .ok_or(CoreError::UnknownPlayback(*id))?;
            let (places, timelines) = engine.timeline_places(&[*id]);
            serde_json::json!({"v": PROTOCOL, "type": "usage", "playback": id, "controls": controls,
                "places": places, "timelines": timelines})
        }
        Usage::PlaybackCues(id, cues) => {
            engine
                .playback(*id)
                .ok_or(CoreError::UnknownPlayback(*id))?;
            let (places, timelines) = engine.timeline_cue_places(*id, cues);
            serde_json::json!({"v": PROTOCOL, "type": "usage", "playback": id, "cues": cues,
                "places": places, "timelines": timelines})
        }
        Usage::Fixtures(ids) => {
            let u = engine.fixture_usage(ids);
            serde_json::json!({"v": PROTOCOL, "type": "usage", "fixtures": ids,
                "groups": u.groups, "cues": u.cues, "playbacks": u.playbacks,
                "palettes": u.palettes, "empty_groups": u.empty_groups,
                "empty_cues": u.empty_cues})
        }
        Usage::Detail(id) => usage_detail(engine, *id)?,
    }))
}

/// IPC-60: the counts of `usage` for one fixture, with cues, palettes and groups listed.
fn usage_detail(engine: &Engine, id: FixtureId) -> Result<serde_json::Value, CoreError> {
    if engine.fixture(id).is_none() {
        return Err(CoreError::UnknownFixture(id));
    }
    let u = engine.fixture_usage(&[id]);
    let gone = |i: &cmdmx_core::programmer::Item| i.fixture == id;
    let mut cues = Vec::new();
    for pb in engine.playbacks() {
        for cue in &pb.cues {
            if (cue.values.keys().chain(cue.dormant.keys())).any(gone)
                || cue.effects.iter().any(|e| e.members.iter().any(gone))
            {
                cues.push(
                    serde_json::json!({"playback": pb.id, "cue": f64::from(cue.number),
                    "legend": cue.legend}),
                );
            }
        }
    }
    let palettes: Vec<_> = (engine.palettes())
        .filter(|p| {
            p.fixtures.keys().any(gone) || p.effects.iter().any(|e| e.members.iter().any(gone))
        })
        .map(|p| serde_json::json!({"id": p.number, "legend": p.legend}))
        .collect();
    let groups: Vec<_> = (engine.groups().into_iter())
        .filter(|(_, members)| members.iter().any(gone))
        .map(|(g, _)| serde_json::json!({"id": g, "legend": engine.group_legend(g).unwrap_or("")}))
        .collect();
    Ok(
        serde_json::json!({"v": PROTOCOL, "type": "usage", "fixtures": [id],
        "groups": groups, "cues": cues, "playbacks": u.playbacks, "palettes": palettes,
        "empty_groups": u.empty_groups, "empty_cues": u.empty_cues}),
    )
}

/// PBK-37, GRM-16: the name a strip shows: legend, else a group master's group, else "page.slot".
pub(crate) fn strip_name(p: &Playback, engine: &Engine) -> String {
    if !p.legend.is_empty() {
        return p.legend.clone();
    }
    match &p.master {
        Some(Master::Group(g)) => (engine.group_legend(g.group))
            .filter(|l| !l.is_empty())
            .map_or_else(|| format!("Group {}", g.group), String::from),
        _ => format!("{}.{}", p.page, p.slot),
    }
}

/// IPC-60: how a playback is named to the operator: its legend, else its handle "page.slot".
pub(crate) fn playback_label(engine: &Engine, id: PlaybackId) -> Option<String> {
    let p = engine.playback(id)?;
    Some(if p.legend.is_empty() {
        format!("{}.{}", p.page, p.slot)
    } else {
        p.legend.clone()
    })
}

#[derive(Serialize)]
struct WhySource {
    source: Option<String>,
    playback: Option<PlaybackId>,
    cue: Option<f64>,
}

fn why_source(engine: &Engine, s: &Source) -> WhySource {
    let (source, playback, cue) = match s {
        Source::Programmer => (Some("Programmer".to_string()), None, None),
        Source::Held => (Some("Held".to_string()), None, None),
        Source::Default => (None, None, None),
        Source::Playback { id, cue } => (playback_label(engine, *id), Some(*id), *cue),
    };
    WhySource {
        source,
        playback,
        cue: cue.map(f64::from),
    }
}

#[derive(Serialize)]
struct WhyBase {
    #[serde(flatten)]
    origin: WhySource,
    from: Option<f64>,
    value: Value,
    tracked: bool,
    palette: Option<u32>,
}

#[derive(Serialize)]
struct WhyOther {
    source: Option<String>,
    value: Value,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum WhyModifier {
    /// FX-110.
    Dip {
        playback: PlaybackId,
        legend: Option<String>,
        factor: f32,
    },
    Master {
        playback: PlaybackId,
        legend: Option<String>,
        mode: GroupMode,
        level: f32,
        enabled: bool,
    },
    GrandMaster {
        level: f32,
    },
    Dbo,
    Effect,
    Locate,
    Highlight,
    AutoMix,
    Frozen {
        value: Value,
    },
    Macro {
        r#macro: Macro,
        until: f64,
    },
}

#[derive(Serialize)]
struct WhyAttribute {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    cell: Option<u16>,
    value: Value,
    base: WhyBase,
    others: Vec<WhyOther>,
    modifiers: Vec<WhyModifier>,
}

/// IPC-60: the answer to `why`, built from the core's `explain` (ENG-25).
pub fn why(engine: &Engine, fixture: FixtureId) -> Result<String, CoreError> {
    let list = engine
        .explain(fixture)
        .ok_or(CoreError::UnknownFixture(fixture))?;
    let attributes: Vec<_> = list
        .into_iter()
        .map(|x| WhyAttribute {
            name: x.name,
            cell: x.cell,
            value: x.value,
            base: WhyBase {
                origin: why_source(engine, &x.base.source),
                from: x.base.from.map(f64::from),
                value: x.base.value,
                tracked: x.base.tracked,
                palette: (x.base.palette)
                    .and_then(|id| engine.palettes().find(|p| p.id == id))
                    .map(|p| p.number),
            },
            others: (x.others.iter())
                .map(|o| WhyOther {
                    source: why_source(engine, &o.source).source,
                    value: o.value,
                })
                .collect(),
            modifiers: (x.modifiers.iter())
                .map(|m| match *m {
                    Modifier::Master {
                        playback,
                        mode,
                        level,
                        enabled,
                    } => WhyModifier::Master {
                        playback,
                        legend: playback_label(engine, playback),
                        mode,
                        level,
                        enabled,
                    },
                    Modifier::Dip { playback, factor } => WhyModifier::Dip {
                        playback,
                        legend: playback_label(engine, playback),
                        factor,
                    },
                    Modifier::GrandMaster(level) => WhyModifier::GrandMaster { level },
                    Modifier::Dbo => WhyModifier::Dbo,
                    Modifier::Effect => WhyModifier::Effect,
                    Modifier::Locate => WhyModifier::Locate,
                    Modifier::Highlight => WhyModifier::Highlight,
                    Modifier::AutoMix => WhyModifier::AutoMix,
                    Modifier::Frozen(value) => WhyModifier::Frozen { value },
                    Modifier::Macro { kind, until } => WhyModifier::Macro {
                        r#macro: kind,
                        until,
                    },
                })
                .collect(),
        })
        .collect();
    // A struct, not `json!`: that would widen the f32 levels (0.4 would print as 0.4000000059).
    #[derive(Serialize)]
    struct Why {
        v: u64,
        r#type: &'static str,
        fixture: FixtureId,
        attributes: Vec<WhyAttribute>,
    }
    Ok(to_json(&Why {
        v: PROTOCOL,
        r#type: "why",
        fixture,
        attributes,
    }))
}

/// IPC-57: the answer to `update.targets`.
pub fn update_targets(engine: &Engine) -> String {
    let t = engine.update_targets();
    let playbacks: Vec<_> = (t.playbacks.iter())
        .map(|p| serde_json::json!({"id": p.id, "cue": p.cue}))
        .collect();
    to_json(&serde_json::json!({"v": PROTOCOL, "type": "update.targets",
        "playbacks": playbacks, "palettes": t.palettes}))
}

pub fn error(msg: &str) -> String {
    to_json(&Text {
        v: PROTOCOL,
        kind: "error",
        message: msg,
        at: None,
    })
}

pub fn warning(msg: &str, at: &str) -> String {
    to_json(&Text {
        v: PROTOCOL,
        kind: "warning",
        message: msg,
        at: Some(at),
    })
}

/// PRG-96, IPC-49: an informational line for the message strip; never an OSC message.
pub fn notice(msg: &str, at: &str) -> String {
    to_json(&Text {
        v: PROTOCOL,
        kind: "notice",
        message: msg,
        at: Some(at),
    })
}

/// What clients have last been told, to emit deltas only for changes (IPC-05, IPC-12).
pub struct Published {
    stored: Vec<StoredInfo>,
    /// CUE-54 (VS2-39): every cue's values; `StoredInfo` carries none, so a change shows here.
    values: Vec<Values>,
    /// CUE-59: the same for every cue's effect entries.
    effects: Vec<Vec<effect::Entry>>,
    /// TML-35: compared in place, only when `Engine::edits` moved; cloned only on a change.
    timelines: Vec<(PlaybackId, Timeline)>,
    timelines_edits: u64,
    live: BTreeMap<PlaybackId, LiveInfo>,
    connected: Option<PlaybackId>,
    grand_master: f32,
    page: PageInfo,
    pages: Vec<PageLegendInfo>,
    easy: cmdmx_core::easy::EasyView,
    dbo: bool,
    playback_settings: PlaybackSettingsInfo,
    programmer: ProgrammerView,
    groups: Vec<GroupInfo>,
    palettes: Vec<PaletteInfo>,
    palette_settings: PaletteSettings,
    programmer_settings: ProgrammerSettings,
    plan_settings: PlanSettings,
    /// FX-90: compared every tick; the thumbnails are only made when this changed.
    images: Vec<(cmdmx_core::image::ImageId, String, u16, u16)>,
    /// IPC-72: compared in place every tick; the JSON is only made when this changed.
    zones: Vec<cmdmx_core::zone::Zone>,
    zone_members: Vec<Vec<cmdmx_core::zone::Member>>,
    zone_status: Vec<Vec<String>>,
    /// ZON-12: the library and which files are gone.
    media: Vec<MediaKey>,
    /// MED-04: `Engine::edits` when the users were last compared.
    media_edits: u64,
    /// ZON-14: what the finder last found.
    ndi: (bool, Vec<String>),
    fixtures: Vec<Fixture>,
    /// PLN-19: the kinds sent with `fixtures`; a profile update can change one without a `Fixture`.
    kinds: Vec<FixtureKind>,
    outputs: Vec<OutputStatus>,
    show: ShowState,
    undo: UndoInfo,
}

fn fixture_kinds(engine: &Engine) -> impl Iterator<Item = FixtureKind> + '_ {
    engine.fixtures().map(|f| {
        engine
            .fixture_mode(f.id)
            .map_or(FixtureKind::Other, Mode::kind)
    })
}

fn cue_effects(engine: &Engine) -> impl Iterator<Item = &Vec<effect::Entry>> {
    engine
        .playbacks()
        .flat_map(|p| p.cues.iter().map(|c| &c.effects))
}

fn timelines(engine: &Engine) -> impl Iterator<Item = (PlaybackId, &Timeline)> {
    engine
        .playbacks()
        .filter_map(|p| Some((p.id, p.timeline.as_ref()?)))
}

fn cue_values(engine: &Engine) -> impl Iterator<Item = &Values> {
    engine
        .playbacks()
        .flat_map(|p| p.cues.iter().flat_map(|c| [&c.values, &c.dormant]))
}

impl Published {
    pub fn new(engine: &Engine, outputs: &[OutputStatus], show: &ShowState) -> Self {
        Self {
            stored: stored_infos(engine),
            values: cue_values(engine).cloned().collect(),
            effects: cue_effects(engine).cloned().collect(),
            timelines: timelines(engine).map(|(i, t)| (i, t.clone())).collect(),
            timelines_edits: engine.edits(),
            live: engine
                .playbacks()
                .map(|p| (p.id, live_info(engine, p.id)))
                .collect(),
            connected: engine.connected(),
            grand_master: engine.grand_master(),
            page: page_info(engine),
            pages: page_legends(engine),
            easy: engine.easy().clone(),
            dbo: engine.dbo(),
            playback_settings: playback_settings(engine),
            programmer: engine.programmer_view(),
            groups: group_infos(engine),
            palettes: palette_infos(engine),
            palette_settings: palette_settings(engine),
            programmer_settings: programmer_settings(engine),
            plan_settings: plan_settings(engine),
            images: image_keys(engine),
            zones: engine.zones().to_vec(),
            zone_members: zone_member_lists(engine),
            zone_status: zone_status_lists(engine),
            media: media_keys(engine),
            media_edits: engine.edits(),
            ndi: ndi_key(engine),
            fixtures: engine.fixtures().cloned().collect(),
            kinds: fixture_kinds(engine).collect(),
            outputs: outputs.to_vec(),
            show: show.clone(),
            undo: UndoInfo::default(),
        }
    }

    /// IPC-31: a delta only when something differs from what was published last.
    pub fn undo_delta(&mut self, info: &UndoInfo) -> Option<String> {
        if self.undo == *info {
            return None;
        }
        self.undo = info.clone();
        Some(to_json(&serde_json::json!({
            "v": PROTOCOL,
            "type": "undo",
            "undo": info.undo,
            "redo": info.redo,
            "step": info.step,
            "last": info.last,
            "run": &*info.run,
            "by": info.by,
        })))
    }

    pub fn diff(
        &mut self,
        engine: &Engine,
        outputs: &[OutputStatus],
        show: &ShowState,
    ) -> Vec<String> {
        let mut out = Vec::new();
        // PBK-35: one whole-list delta after any stored change (it carries the live values
        // too), else a small delta per playback whose live part changed.
        let stored = stored_infos(engine);
        // CUE-54 (VS2-39): compared without allocating; cloned only when it changed.
        let values_changed = !self.values.iter().eq(cue_values(engine));
        if values_changed {
            self.values = cue_values(engine).cloned().collect();
        }
        let effects_changed = !self.effects.iter().eq(cue_effects(engine));
        if effects_changed {
            self.effects = cue_effects(engine).cloned().collect();
        }
        let timelines_changed = engine.edits() != self.timelines_edits
            && !self
                .timelines
                .iter()
                .map(|(i, t)| (*i, t))
                .eq(timelines(engine));
        self.timelines_edits = engine.edits();
        if timelines_changed {
            self.timelines = timelines(engine).map(|(i, t)| (i, t.clone())).collect();
        }
        if values_changed
            || effects_changed
            || timelines_changed
            || stored_changed(&self.stored, &stored)
        {
            out.push(to_json(&PlaybacksDelta {
                v: PROTOCOL,
                kind: "playbacks",
                playbacks: entries(&stored, engine),
            }));
            self.live = stored
                .iter()
                .map(|s| (s.id, live_info(engine, s.id)))
                .collect();
            self.stored = stored;
        } else {
            for s in &stored {
                let now = live_info(engine, s.id);
                if self.live.insert(s.id, now) != Some(now) {
                    out.push(to_json(&PlaybackDelta {
                        v: PROTOCOL,
                        kind: "playback",
                        id: s.id,
                        live: now,
                    }));
                }
            }
            self.stored = stored;
        }
        // CUE-26, 40: the connected list, once, when it changes.
        let connected = engine.connected();
        if connected != self.connected {
            self.connected = connected;
            out.push(to_json(&ConnectedDelta {
                v: PROTOCOL,
                kind: "connected",
                id: connected,
            }));
        }
        let gm = engine.grand_master();
        if gm != self.grand_master {
            self.grand_master = gm;
            out.push(to_json(&GrandMasterDelta {
                v: PROTOCOL,
                kind: "grand_master",
                level: gm,
            }));
        }
        // PBK-03: the whole page, once, when the number or a slot's playback changed.
        let page = page_info(engine);
        if page != self.page {
            self.page = page.clone();
            out.push(to_json(&PageDelta {
                v: PROTOCOL,
                kind: "page",
                page,
            }));
        }
        let pages = page_legends(engine);
        if pages != self.pages {
            out.push(to_json(&PagesDelta {
                v: PROTOCOL,
                kind: "pages",
                pages: &pages,
            }));
            self.pages = pages;
        }
        if *engine.easy() != self.easy {
            self.easy = engine.easy().clone();
            out.push(to_json(&EasyDelta {
                v: PROTOCOL,
                kind: "easy",
                easy: easy_info(engine),
            }));
        }
        if engine.dbo() != self.dbo {
            self.dbo = engine.dbo();
            out.push(to_json(&DboDelta {
                v: PROTOCOL,
                kind: "dbo",
                on: self.dbo,
            }));
        }
        let settings = playback_settings(engine);
        if settings != self.playback_settings {
            out.push(to_json(&PlaybackSettingsDelta {
                v: PROTOCOL,
                kind: "playback_settings",
                settings: &settings,
            }));
            self.playback_settings = settings;
        }
        // IPC-12: at most one programmer and one groups delta per tick.
        let view = engine.programmer_view();
        if view != self.programmer {
            out.push(to_json(&ProgrammerDelta {
                v: PROTOCOL,
                kind: "programmer",
                view: &view,
            }));
            self.programmer = view;
        }
        let groups = group_infos(engine);
        if groups != self.groups {
            self.groups = groups;
            out.push(to_json(&GroupsDelta {
                v: PROTOCOL,
                kind: "groups",
                groups: &self.groups,
            }));
        }
        // PAL-25: the whole list, once, after any change of it.
        let palettes = palette_infos(engine);
        if palettes != self.palettes {
            out.push(to_json(&PalettesDelta {
                v: PROTOCOL,
                kind: "palettes",
                palettes: &palettes,
            }));
            self.palettes = palettes;
        }
        // PAL-25: the settings, once, after any change of them.
        let settings = palette_settings(engine);
        if settings != self.palette_settings {
            out.push(to_json(&PaletteSettingsDelta {
                v: PROTOCOL,
                kind: "palette_settings",
                settings: settings.clone(),
            }));
            self.palette_settings = settings;
        }
        // IPC-33: the programmer settings, once, after any change of them.
        let settings = programmer_settings(engine);
        if settings != self.programmer_settings {
            out.push(to_json(&ProgrammerSettingsDelta {
                v: PROTOCOL,
                kind: "programmer_settings",
                settings: settings.clone(),
            }));
            self.programmer_settings = settings;
        }
        // PLN-06: the plan's settings, once, after any change of them.
        let settings = plan_settings(engine);
        if settings != self.plan_settings {
            out.push(to_json(&PlanSettingsDelta {
                v: PROTOCOL,
                kind: "plan_settings",
                settings: settings.clone(),
            }));
            self.plan_settings = settings;
        }
        // FX-90: the whole list, once, after any change of the images.
        let keys = image_keys(engine);
        if keys != self.images {
            self.images = keys;
            out.push(to_json(&ImagesDelta {
                v: PROTOCOL,
                kind: "images",
                images: &image_infos(engine),
            }));
        }
        // ZON-12: the whole list, once, after any change of the library or a file going missing.
        let edited = engine.edits() != self.media_edits;
        self.media_edits = engine.edits();
        if !media_same(engine, &self.media, edited) {
            self.media = media_keys(engine);
            out.push(to_json(&MediaDelta {
                v: PROTOCOL,
                kind: "media",
                media: &media_infos(engine),
            }));
        }
        // ZON-14: the whole state, once, after the finder found something else.
        if engine.ndi() != (self.ndi.0, self.ndi.1.as_slice()) {
            self.ndi = ndi_key(engine);
            out.push(to_json(&NdiDelta {
                v: PROTOCOL,
                kind: "ndi",
                ndi: ndi_json(engine),
            }));
        }
        // IPC-72: the whole list, once, after any change of the zones or their members.
        if !zones_same(engine, &self.zones, &self.zone_members, &self.zone_status) {
            self.zones = engine.zones().to_vec();
            self.zone_members = zone_member_lists(engine);
            self.zone_status = zone_status_lists(engine);
            out.push(to_json(&ZonesDelta {
                v: PROTOCOL,
                kind: "zones",
                zones: &zone_infos(engine),
            }));
        }
        // PAT-09: the whole list, once, after any patch change.
        if !engine.fixtures().eq(self.fixtures.iter())
            || !fixture_kinds(engine).eq(self.kinds.iter().copied())
        {
            self.fixtures = engine.fixtures().cloned().collect();
            self.kinds = fixture_kinds(engine).collect();
            out.push(to_json(&FixturesDelta {
                v: PROTOCOL,
                kind: "fixtures",
                fixtures: fixture_infos(engine),
            }));
        }
        // IPC-20: the whole list, once, after any node changed state.
        if outputs != self.outputs.as_slice() {
            self.outputs = outputs.to_vec();
            out.push(to_json(&OutputsDelta {
                v: PROTOCOL,
                kind: "outputs",
                outputs: output_jsons(outputs),
            }));
        }
        // SHW-15: the whole state, once, after any change of it.
        if show != &self.show {
            self.show = show.clone();
            out.push(to_json(&ShowDelta {
                v: PROTOCOL,
                kind: "show",
                state: show,
            }));
        }
        out
    }
}

/// Outgoing queues of all connected clients, owned by the tick thread.
#[derive(Default)]
pub struct Clients {
    queues: Vec<SyncSender<Vec<String>>>,
    /// The last warning sent, for OSC `/cmdmx/message` (CTL-37).
    pub last_warning: String,
    /// IPC-51: the last `MESSAGES_KEPT` warnings and notices, oldest first.
    messages: Vec<HistoryMessage>,
}

/// IPC-51
const MESSAGES_KEPT: usize = 200;

/// IPC-51: one line of the message history.
#[derive(Serialize)]
pub struct HistoryMessage {
    at: String,
    level: &'static str,
    pub message: String,
}

impl Clients {
    /// Queue the snapshot first; a client that cannot even take that is not kept.
    pub fn add(&mut self, tx: SyncSender<Vec<String>>, snapshot: &str) {
        if tx.try_send(vec![snapshot.to_string()]).is_ok() {
            self.queues.push(tx);
        }
    }

    /// Never blocks: a client whose queue is full or closed is dropped (IPC-07).
    pub fn broadcast(&mut self, msg: &str) {
        self.broadcast_all(vec![msg.to_string()]);
    }

    /// As `broadcast`, for what one tick says at once: the messages take one place in a queue.
    pub fn broadcast_all(&mut self, msgs: Vec<String>) {
        if !msgs.is_empty() {
            self.queues.retain(|tx| tx.try_send(msgs.clone()).is_ok());
        }
    }

    /// IPC-51: keep the message and tell every client.
    fn say(&mut self, level: &'static str, msg: &str) {
        let at = crate::shows::iso_utc(std::time::SystemTime::now());
        let json = match level {
            "warning" => warning(msg, &at),
            _ => notice(msg, &at),
        };
        if self.messages.len() >= MESSAGES_KEPT {
            self.messages.remove(0);
        }
        self.messages.push(HistoryMessage {
            at,
            level,
            message: msg.to_string(),
        });
        self.broadcast(&json);
    }

    pub fn warning(&mut self, msg: &str) {
        self.say("warning", msg);
    }

    pub fn notice(&mut self, msg: &str) {
        self.say("notice", msg);
    }

    pub fn messages(&self) -> &[HistoryMessage] {
        &self.messages
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.queues.len()
    }
}

/// The library as the daemon shares it: `None` until the background load has finished.
pub type SharedLibrary = Arc<RwLock<Option<Library>>>;

const LIBRARY_LOADING: &str = "library is loading; try again in a moment";
const LIBRARY_POISONED: &str = "library is unavailable after an internal error";

fn saved(manufacturer: &str, model: &str) -> serde_json::Value {
    serde_json::json!({"v": PROTOCOL, "type": "library.saved", "manufacturer": manufacturer, "model": model})
}

fn library_reply(
    lib: &RwLock<Option<Library>>,
    req: LibraryRequest,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    match req {
        LibraryRequest::SaveProfile(profile) => {
            let mut guard = lib.write().map_err(|_| LIBRARY_POISONED)?;
            guard
                .as_mut()
                .ok_or(LIBRARY_LOADING)?
                .save_profile(&profile)?;
            Ok(saved(&profile.manufacturer, &profile.model))
        }
        LibraryRequest::DeleteProfile {
            manufacturer,
            model,
        } => {
            let mut guard = lib.write().map_err(|_| LIBRARY_POISONED)?;
            guard
                .as_mut()
                .ok_or(LIBRARY_LOADING)?
                .delete_profile(&manufacturer, &model)?;
            Ok(
                json!({"v": PROTOCOL, "type": "library.deleted", "manufacturer": manufacturer, "model": model}),
            )
        }
        LibraryRequest::DuplicateProfile {
            manufacturer,
            model,
            new_model,
        } => {
            let mut guard = lib.write().map_err(|_| LIBRARY_POISONED)?;
            guard.as_mut().ok_or(LIBRARY_LOADING)?.duplicate_profile(
                &manufacturer,
                &model,
                &new_model,
            )?;
            Ok(saved(&manufacturer, new_model.trim()))
        }
        LibraryRequest::SaveChannelList(list) => {
            let mut guard = lib.write().map_err(|_| LIBRARY_POISONED)?;
            guard
                .as_mut()
                .ok_or(LIBRARY_LOADING)?
                .save_channel_list(&list)?;
            Ok(saved(&list.manufacturer, &list.model))
        }
        req @ (LibraryRequest::ImportGdtf { .. } | LibraryRequest::ImportGdtfData { .. }) => {
            // Read and convert before taking the lock: a big file must not block other clients.
            let (import, bytes) = match req {
                LibraryRequest::ImportGdtfData { name, data } => {
                    crate::library::convert_gdtf(&name, data)?
                }
                LibraryRequest::ImportGdtf { path } => crate::library::read_gdtf(&path)?,
                _ => return Err("not a GDTF import".into()),
            };
            let p = &import.profile;
            let mut guard = lib.write().map_err(|_| LIBRARY_POISONED)?;
            let library = guard.as_mut().ok_or(LIBRARY_LOADING)?;
            let replaced = library.has_user_profile(&p.manufacturer, &p.model);
            library.save_gdtf(p, &bytes)?;
            let modes: Vec<_> = (p.modes.iter())
                .map(|m| json!({"name": m.name, "channels": m.footprint}))
                .collect();
            Ok(
                json!({"v": PROTOCOL, "type": "library.imported", "manufacturer": p.manufacturer,
                      "model": p.model, "modes": modes, "replaced": replaced, "report": import.report}),
            )
        }
        LibraryRequest::Search { query } => {
            let guard = lib.read().map_err(|_| LIBRARY_POISONED)?;
            let found = guard.as_ref().ok_or(LIBRARY_LOADING)?.search(&query);
            // The search reply keeps mode names only; the footprints come with `library.models`.
            let items: Vec<_> = found
                .iter()
                .map(|e| {
                    json!({"manufacturer": e.manufacturer, "model": e.model,
                           "modes": e.modes.iter().map(|m| &m.name).collect::<Vec<_>>(),
                           "source": e.source})
                })
                .collect();
            Ok(json!({"v": PROTOCOL, "type": "library.results", "items": items}))
        }
        LibraryRequest::Manufacturers { query } => {
            let guard = lib.read().map_err(|_| LIBRARY_POISONED)?;
            let items = guard
                .as_ref()
                .ok_or(LIBRARY_LOADING)?
                .manufacturers(query.as_deref().unwrap_or(""));
            Ok(
                json!({"v": PROTOCOL, "type": "library.manufacturers", "query": query, "items": items}),
            )
        }
        LibraryRequest::Models {
            manufacturer,
            query,
        } => {
            let guard = lib.read().map_err(|_| LIBRARY_POISONED)?;
            let (items, truncated) = guard
                .as_ref()
                .ok_or(LIBRARY_LOADING)?
                .models(manufacturer.as_deref(), query.as_deref().unwrap_or(""));
            Ok(
                json!({"v": PROTOCOL, "type": "library.models", "manufacturer": manufacturer,
                      "query": query, "items": items, "truncated": truncated}),
            )
        }
        LibraryRequest::ImportReport {
            manufacturer,
            model,
        } => {
            let guard = lib.read().map_err(|_| LIBRARY_POISONED)?;
            let report = guard
                .as_ref()
                .ok_or(LIBRARY_LOADING)?
                .import_report(&manufacturer, &model)?;
            Ok(
                json!({"v": PROTOCOL, "type": "library.import_report", "manufacturer": manufacturer,
                      "model": model, "report": report}),
            )
        }
        LibraryRequest::Profile {
            manufacturer,
            model,
        } => {
            let guard = lib.read().map_err(|_| LIBRARY_POISONED)?;
            let profile = guard
                .as_ref()
                .ok_or(LIBRARY_LOADING)?
                .profile(&manufacturer, &model)?;
            Ok(json!({"v": PROTOCOL, "type": "library.profile", "profile": profile}))
        }
    }
}

/// LIB-14: the reply to one library request, an `error` message when it fails or the library
/// is still loading. Never panics, also on a poisoned lock.
pub fn answer_library(lib: &RwLock<Option<Library>>, req: LibraryRequest) -> String {
    match library_reply(lib, req) {
        Ok(reply) => reply.to_string(),
        Err(e) => error(&e),
    }
}

/// IPC-37: the show's copy of a profile, for the profile editor.
pub fn patch_profile(engine: &Engine, key: &str) -> Result<String, CoreError> {
    let profile = engine
        .profile(key)
        .ok_or_else(|| CoreError::UnknownProfile(key.to_string()))?;
    Ok(serde_json::json!({"v": PROTOCOL, "type": "patch.profile", "profile_key": key, "profile": profile})
        .to_string())
}

/// IPC-38: write a saved profile into the user library, and say so (`fixtures` is how many
/// patched fixtures use it). The show already holds the profile, so a failure here is a
/// warning for every client, not an error (LIB-25): `Err` carries its text.
pub fn write_user_profile(
    lib: &RwLock<Option<Library>>,
    profile: &Profile,
    fixtures: usize,
) -> Result<String, String> {
    let written = lib
        .write()
        .map_err(|_| LIBRARY_POISONED.to_string())
        .and_then(|mut guard| {
            guard
                .as_mut()
                .ok_or_else(|| LIBRARY_LOADING.to_string())?
                .save_profile(profile)
        });
    match written {
        Ok(()) => Ok(serde_json::json!({"v": PROTOCOL, "type": "library.saved", "manufacturer": profile.manufacturer,
            "model": profile.model, "fixtures": fixtures})
        .to_string()),
        Err(e) => Err(format!("Saved in the show, not in the library: {e}")),
    }
}

/// SHW-15: the reply to `show.list`, to the asking client only.
pub fn answer_show_list(shows: &Shows) -> String {
    // SHW-22: the folder, so the app can reveal a file in Finder.
    let dir = std::path::absolute(shows.dir()).unwrap_or_else(|_| shows.dir().to_path_buf());
    // MED-09: the media folder, so the Media window can play and reveal files.
    let media_dir = shows
        .media_dir()
        .map(|m| std::path::absolute(m).unwrap_or_else(|_| m.to_path_buf()));
    serde_json::json!({"v": PROTOCOL, "type": "show.list", "shows": shows.list(), "dir": dir, "media_dir": media_dir})
        .to_string()
}

/// SHW-27, SHW-31: a merge answer, the core's struct with `v`, `type` and a few more fields.
pub fn merge_message<T: Serialize, const N: usize>(
    kind: &str,
    body: &T,
    extra: [(&str, serde_json::Value); N],
) -> String {
    let mut fields = match serde_json::to_value(body) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    };
    fields.insert("v".into(), PROTOCOL.into());
    fields.insert("type".into(), kind.into());
    fields.extend(extra.into_iter().map(|(k, v)| (k.to_string(), v)));
    serde_json::Value::Object(fields).to_string()
}

/// PAT-53: read the MVR on the client thread (at most 500 MB), parse it and the GDTF files it names
/// in memory; user profiles of the same make and model win. Every error names the file.
fn read_mvr(
    library: &RwLock<Option<Library>>,
    path: &str,
    request: cmdmx_core::mvr::Request,
    dry_run: bool,
    reply: &SyncSender<String>,
) -> Result<Event, String> {
    const MAX: u64 = 500 * 1024 * 1024;
    let name = std::path::Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let size = std::fs::metadata(path)
        .map_err(|e| format!("{name}: {e}"))?
        .len();
    if size > MAX {
        return Err(format!("{name}: the file is over 500 MB"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    let guard = library.read().map_err(|_| LIBRARY_POISONED.to_string())?;
    let lib = guard.as_ref().ok_or(LIBRARY_LOADING)?;
    let user = |make: &str, model: &str| {
        let mine = lib.has_user_profile(make, model);
        mine.then(|| lib.profile(make, model).ok()).flatten()
    };
    let (mvr, sources) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mvr = cmdmx_core::mvr::read(&bytes).map_err(|e| format!("{name}: {e}"))?;
        let sources = cmdmx_core::mvr::sources(&mvr, &request, user);
        Ok::<_, String>((mvr, sources))
    }))
    .map_err(|_| format!("{name}: the MVR importer failed on this file"))??;
    Ok(Event::ImportMvr {
        name,
        bytes,
        mvr: Box::new(mvr),
        sources,
        request,
        dry_run,
        reply: reply.clone(),
    })
}

/// SHW-15: what a show request becomes. Names are checked here (SHW-09) and an Open is read
/// here, so the tick only switches. A refusal is a warning for every client (IPC-06).
fn client_show_event(shows: &Shows, req: ShowRequest, reply: &SyncSender<String>) -> Event {
    match req {
        // SHW-27, SHW-31: the file is read here; the tick gets the show in memory.
        ShowRequest::MergeRead { name } => match shows.read_other(&name) {
            Ok((name, show)) => Event::MergeRead {
                name,
                show: Box::new(show),
                reply: reply.clone(),
            },
            Err(e) => Event::Warning(e),
        },
        ShowRequest::Merge {
            name,
            request,
            dry_run,
        } => match shows.read_other(&name) {
            Ok((name, show)) => Event::Merge {
                name,
                show: Box::new(show),
                request,
                dry_run,
                reply: reply.clone(),
            },
            Err(e) => Event::Warning(e),
        },
        req => show_event(shows, req),
    }
}

/// The show requests that touch the shows folder or the open file.
fn show_event(shows: &Shows, req: ShowRequest) -> Event {
    match &req {
        ShowRequest::Open { name, keep_output } => {
            // SHW-23: the open show is only loaded again when its file changed outside.
            let outside = shows.outside(name);
            if outside == Some(false) {
                return Event::Warning(format!(
                    "{name} is already open: its file has not changed outside CMDMX"
                ));
            }
            match valid_name(name).and_then(|()| shows.open(name)) {
                Ok(opened) => Event::ShowOpened(Box::new(Opened {
                    keep_output: *keep_output,
                    before: outside.map(|_| {
                        shows.aside_name(&opened.name, "before open", std::time::SystemTime::now())
                    }),
                    ..opened
                })),
                Err(e) => Event::Warning(e),
            }
        }
        ShowRequest::New { name, .. }
        | ShowRequest::SaveAs { name }
        | ShowRequest::SaveCopy { name } => {
            match valid_name(name).and_then(|()| match shows.exists(name) {
                true => Err(format!("a show named {name} already exists")),
                false => Ok(()),
            }) {
                Ok(()) => Event::Command(Command::Show(req)),
                Err(e) => Event::Warning(e),
            }
        }
        ShowRequest::Rename { name, to } => {
            match valid_name(name)
                .and_then(|()| valid_name(to))
                .and_then(|()| match shows.exists(to) {
                    true => Err(format!("a show named {to} already exists")),
                    false => Ok(()),
                }) {
                Ok(()) => Event::Command(Command::Show(req)),
                Err(e) => Event::Warning(e),
            }
        }
        ShowRequest::Delete { name } => match valid_name(name) {
            Ok(()) => Event::Command(Command::Show(req)),
            Err(e) => Event::Warning(e),
        },
        ShowRequest::List
        | ShowRequest::MergeRead { .. }
        | ShowRequest::Merge { .. }
        | ShowRequest::Collect { .. } => Event::Command(Command::Show(req)),
    }
}

/// A server for tests that never use the library: it stays "loading". Its shows folder is a
/// temp folder nobody writes to.
#[cfg(test)]
pub fn spawn_server(port: u16) -> std::io::Result<(Receiver<Event>, SocketAddr)> {
    let (rx, addr, _) = spawn_server_ctx(port)?;
    Ok((rx, addr))
}

#[cfg(test)]
fn spawn_server_ctx(port: u16) -> std::io::Result<(Receiver<Event>, SocketAddr, Context)> {
    let dir = std::env::temp_dir().join(format!("cmdmx-ipc-shows-{}", std::process::id()));
    let shows = Shows::new(dir.join("Shows"), dir.join("state.json"));
    spawn_server_with(
        port,
        Arc::new(RwLock::new(None)),
        Arc::new(shows),
        Instant::now(),
        Arc::default(),
        Arc::default(),
        Arc::default(),
    )
}

/// IPC-01: listen on loopback (port 0 = ephemeral); events flow to the tick, library
/// requests are answered by the client threads from `library` (LIB-14) and the show requests
/// from `shows` (SHW-15). `started` is the tick's clock: taps and buttons are stamped with the
/// seconds since it when a client thread receives them (IPC-25).
pub fn spawn_server_with(
    port: u16,
    library: SharedLibrary,
    shows: Arc<Shows>,
    started: Instant,
    locked: Arc<AtomicBool>,
    allowed: Arc<AtomicBool>,
    devices: crate::rdm::SharedDevices,
) -> std::io::Result<(Receiver<Event>, SocketAddr, Context)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let addr = listener.local_addr()?;
    let (events, rx) = channel();
    let ctx = Context {
        events,
        library,
        shows,
        started,
        locked,
        allowed,
        devices,
    };
    let shared = ctx.clone();
    std::thread::Builder::new()
        .name("ipc-listener".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let ctx = shared.clone();
                // A failed spawn only loses this one client.
                let _ = std::thread::Builder::new()
                    .name("ipc-client".into())
                    .spawn(move || {
                        // IPC-07: a panic closes only this client.
                        if catch_unwind(AssertUnwindSafe(|| {
                            if let Ok(ws) = tungstenite::accept_hdr_with_config(
                                stream,
                                refuse_origin,
                                Some(ws_config()),
                            ) {
                                ctx.serve(ws, &Peer::Loopback);
                            }
                        }))
                        .is_err()
                        {
                            eprintln!("ipc: client thread panicked; connection closed");
                        }
                    });
            }
        })?;
    Ok((rx, addr, ctx))
}

/// What a client thread needs from the daemon; the network listener (LNK-07) serves its logged-in
/// sockets with the same one.
#[derive(Clone)]
pub struct Context {
    events: Sender<Event>,
    library: SharedLibrary,
    shows: Arc<Shows>,
    started: Instant,
    locked: Arc<AtomicBool>,
    allowed: Arc<AtomicBool>,
    devices: crate::rdm::SharedDevices,
}

/// Who is on the other end of a served socket.
pub enum Peer {
    Loopback,
    /// LNK-05, 07, 12: a logged-in network client; `stop` is set when the listener is switched off.
    Network {
        /// Mac 1's computer name, for the refusals.
        mac1: String,
        name: String,
        address: String,
        stop: Arc<AtomicBool>,
    },
}

/// LNK-05, 12: the answer for a command a network client may not send, decided from the raw
/// message so a form that would not parse is still refused with the same words. The whole
/// `remote.` family is refused by prefix (RMT-17).
fn network_refusal(text: &str, mac1: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    match v.get("cmd")?.as_str()? {
        cmd if cmd.starts_with("remote.") || matches!(cmd, "link.set" | "link.off") => {
            Some(format!("Set this on {mac1}"))
        }
        "media.import"
        | "media.replace"
        | "show.collect"
        | "image.import"
        | "media.relink"
        | "patch.import_mvr"
        | "patch.import_mvr.read"
        | "show.export_mvr" => Some(format!("Do this on {mac1}")),
        "library.import_gdtf" if v.get("path").is_some() => Some(format!("Do this on {mac1}")),
        _ => None,
    }
}

/// LNK-11: a 30 MB file as base64 must fit in one frame; tungstenite's default is 16 MiB.
const MAX_MESSAGE: usize = 48 * 1024 * 1024;

/// The WebSocket limits for loopback and network alike.
pub(crate) fn ws_config() -> tungstenite::protocol::WebSocketConfig {
    tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
}

/// IPC-02: browsers always send an Origin header; refuse those.
#[allow(clippy::result_large_err)] // the error type is dictated by tungstenite's callback trait
pub(crate) fn refuse_origin(req: &Request, resp: Response) -> Result<Response, ErrorResponse> {
    if req.headers().contains_key("origin") {
        let mut refusal = ErrorResponse::new(Some("browser origins are not allowed".into()));
        *refusal.status_mut() = StatusCode::FORBIDDEN;
        return Err(refusal);
    }
    Ok(resp)
}

/// PAT-09: a `patch.add` of a library type (`"<manufacturer>/<model>"`) takes the library's
/// profile along; any other command, or a key the library does not have, goes on unchanged.
pub fn attach_profile(lib: &RwLock<Option<Library>>, cmd: Command) -> Command {
    let find = |key: &str| {
        let ((manufacturer, model), guard) = key.split_once('/').zip(lib.read().ok())?;
        guard.as_ref()?.profile(manufacturer, model).ok()
    };
    match cmd {
        Command::PatchAdd {
            add,
            profile: None,
            park_conflicting,
            auto_groups,
        } => Command::PatchAdd {
            profile: find(&add.profile),
            add,
            park_conflicting,
            auto_groups,
        },
        // PAT-37: an exchange fetches its profile the same way.
        Command::PatchExchange {
            ids,
            profile,
            mode,
            place,
            library: None,
        } => Command::PatchExchange {
            library: find(&profile),
            ids,
            profile,
            mode,
            place,
        },
        // PAT-42: the update fetches the library's copy the same way.
        Command::PatchUpdateProfile {
            profile,
            library: None,
        } => Command::PatchUpdateProfile {
            library: find(&profile),
            profile,
        },
        other => other,
    }
}

/// IPC-31: one client's way to the tick; every event it sends says who the client is.
struct Tagged<'a> {
    events: &'a Sender<Event>,
    by: std::cell::Cell<Author>,
}

impl Tagged<'_> {
    /// `Err` when the tick is gone.
    fn send(&self, event: Event) -> Result<(), ()> {
        let sent = self.events.send(match self.by.get() {
            // The tick takes an untagged event for this Mac's app.
            Author::App => event,
            by => Event::From(by, Box::new(event)),
        });
        sent.map_err(drop)
    }
}

/// IPC-59: a number per connection, for the view it watches.
static CLIENTS: AtomicU64 = AtomicU64::new(1);

impl Context {
    /// IPC-01..: the loop of one app client after its handshake.
    pub(crate) fn serve(&self, mut ws: tungstenite::WebSocket<TcpStream>, peer: &Peer) {
        let events = &Tagged {
            events: &self.events,
            by: std::cell::Cell::new(match peer {
                Peer::Loopback => Author::App,
                Peer::Network { .. } => Author::Mac,
            }),
        };
        let library = &*self.library;
        let shows = &*self.shows;
        let started = self.started;
        let locked = &*self.locked;
        let allowed = &*self.allowed;
        let devices = &self.devices;
        let (tx, out) = sync_channel::<Vec<String>>(QUEUE);
        if events.send(Event::Connected(tx)).is_err() {
            return;
        }
        // IPC-24: the tick answers `cue.view` into this queue. It is not `tx`, because a sender kept
        // here would stop `out` from reporting that the tick dropped this client (IPC-07).
        let (reply, replies) = sync_channel::<String>(QUEUE);
        let client = CLIENTS.fetch_add(1, Ordering::Relaxed);
        let _stop = StopFollowing(&self.events, client);
        // LNK-04: the tick learns of a network client here and, by the guard, when its thread ends.
        let _left = match peer {
            Peer::Network { name, address, .. } => {
                let joined = crate::link::ClientEvent::Joined {
                    id: client,
                    name: name.clone(),
                    address: address.clone(),
                };
                if events.send(Event::LinkClient(joined)).is_err() {
                    return;
                }
                Some(LinkGone(&self.events, client))
            }
            Peer::Loopback => None,
        };
        // AST-04: set by `hello {client: "assistant"}`; the guard tells the tick when the thread ends.
        let mut assistant: Option<AssistantGone> = None;
        // After the handshake: short timeouts so one thread can both read and write.
        let tcp = ws.get_mut();
        if tcp
            .set_read_timeout(Some(Duration::from_millis(20)))
            .is_err()
            || tcp.set_write_timeout(Some(Duration::from_secs(2))).is_err()
        {
            return;
        }
        loop {
            if let Peer::Network { stop, .. } = peer {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
            }
            match ws.read() {
                // LNK-05, 12
                Ok(Message::Text(text))
                    if matches!(peer, Peer::Network { .. })
                        && network_refusal(text.as_str(), peer.mac1()).is_some() =>
                {
                    let e = network_refusal(text.as_str(), peer.mac1()).unwrap_or_default();
                    if ws.send(Message::text(error(&e))).is_err() {
                        return;
                    }
                }
                // AST-06: by family, before the command is read.
                Ok(Message::Text(text))
                    if assistant.is_some() && assistant_refusal_of(text.as_str()).is_some() =>
                {
                    let w = assistant_refusal_of(text.as_str()).unwrap_or(CANNOT);
                    if events.send(Event::Warning(w.into())).is_err() {
                        return;
                    }
                }
                Ok(Message::Text(text)) => match parse_command(text.as_str()) {
                    // AST-04
                    Ok(Command::Hello { client }) => {
                        if assistant.is_none() && client.as_deref() == Some("assistant") {
                            events.by.set(Author::Assistant);
                            if events.send(Event::Assistant(true)).is_err() {
                                return;
                            }
                            assistant = Some(AssistantGone(&self.events));
                        }
                    }
                    // IPC-50: the requests that write a file are refused before they run.
                    Ok(
                        Command::Library(
                            LibraryRequest::SaveProfile(_)
                            | LibraryRequest::SaveChannelList(_)
                            | LibraryRequest::DeleteProfile { .. }
                            | LibraryRequest::DuplicateProfile { .. }
                            | LibraryRequest::ImportGdtf { .. }
                            | LibraryRequest::ImportGdtfData { .. },
                        )
                        | Command::Show(
                            ShowRequest::New { .. }
                            | ShowRequest::Open { .. }
                            | ShowRequest::SaveAs { .. }
                            | ShowRequest::SaveCopy { .. }
                            | ShowRequest::Rename { .. }
                            | ShowRequest::Delete { .. }
                            | ShowRequest::Merge { .. },
                        )
                        | Command::PatchImportMvr { dry_run: false, .. },
                    ) if locked.load(Ordering::Relaxed)
                        || (assistant.is_some() && !allowed.load(Ordering::Relaxed)) =>
                    {
                        // The lock refuses first (AST-05).
                        let w = if locked.load(Ordering::Relaxed) {
                            LOCKED
                        } else {
                            NOT_ALLOWED
                        };
                        if events.send(Event::Warning(w.into())).is_err() {
                            return;
                        }
                    }
                    // AST-05: the tick refuses it while locked; here only "not allowed".
                    Ok(Command::ProfileSave(_))
                        if assistant.is_some()
                            && !locked.load(Ordering::Relaxed)
                            && !allowed.load(Ordering::Relaxed) =>
                    {
                        if events.send(Event::Warning(NOT_ALLOWED.into())).is_err() {
                            return;
                        }
                    }
                    Ok(Command::Library(req)) => {
                        if ws
                            .send(Message::text(answer_library(library, req)))
                            .is_err()
                        {
                            return;
                        }
                    }
                    Ok(Command::LibraryGdtf { profile: key }) => {
                        let (tx, rx) = std::sync::mpsc::sync_channel(1);
                        let copy = if events
                            .send(Event::ProfileCopy {
                                key: key.clone(),
                                reply: tx,
                            })
                            .is_ok()
                        {
                            rx.recv_timeout(Duration::from_secs(2)).ok().flatten()
                        } else {
                            None
                        };
                        let reply = library_gdtf(library, &key, copy.as_ref());
                        if ws.send(Message::text(reply)).is_err() {
                            return;
                        }
                    }
                    Ok(Command::LibraryGels) => {
                        let reply = library_gels(&cmdmx_core::gel::GelTable::lee());
                        if ws.send(Message::text(reply)).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ProfileEmitter { name, cie }) => {
                        if ws.send(Message::text(profile_emitter(&name, cie))).is_err() {
                            return;
                        }
                    }
                    Ok(Command::OutputPorts) => {
                        // An unreadable port list is an empty one; the tick is not involved.
                        let ports = serialport::available_ports().unwrap_or_default();
                        if ws.send(Message::text(ports_reply(&ports))).is_err() {
                            return;
                        }
                    }
                    Ok(Command::Show(ShowRequest::List)) => {
                        if ws.send(Message::text(answer_show_list(shows))).is_err() {
                            return;
                        }
                        // SHW-23: the open file changed outside; tell once per change.
                        if let Some(msg) = shows.outside_notice() {
                            if events.send(Event::Warning(msg)).is_err() {
                                return;
                            }
                        }
                    }
                    Ok(Command::PatchImportMvr {
                        path,
                        offset,
                        skip,
                        dry_run,
                    }) => {
                        let request = cmdmx_core::mvr::Request { offset, skip };
                        let event = match read_mvr(library, &path, request, dry_run, &reply) {
                            Ok(event) => event,
                            Err(e) => Event::Warning(e),
                        };
                        if events.send(event).is_err() {
                            return;
                        }
                    }
                    Ok(Command::Show(req)) => {
                        if events.send(client_show_event(shows, req, &reply)).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ControlMapping { name }) => {
                        let reply = reply.clone();
                        if events.send(Event::ControlMapping { name, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::PatchProfile { profile: key }) => {
                        let reply = reply.clone();
                        if events.send(Event::PatchProfile { key, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ShowExportMvr { path }) => {
                        let reply = reply.clone();
                        if events.send(Event::ShowExportMvr { path, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ShowReport) => {
                        let reply = reply.clone();
                        if events.send(Event::ShowReport { reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ProfileSave(profile)) => {
                        let reply = reply.clone();
                        if events.send(Event::ProfileSave { profile, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::Usage(query)) => {
                        let reply = reply.clone();
                        if events.send(Event::Usage { query, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::RdmDiscover { node }) => {
                        let reply = reply.clone();
                        if events.send(Event::RdmDiscover { node, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::PatchRdm {
                        uids,
                        profile,
                        mode,
                        ..
                    }) => {
                        // PAT-51: planned here, off the tick; a refusal goes to this client only.
                        let planned = devices
                            .read()
                            .map_err(|_| {
                                "RDM devices are unavailable after an internal error".to_string()
                            })
                            .and_then(|devs| {
                                let lib =
                                    library.read().map_err(|_| LIBRARY_POISONED.to_string())?;
                                let lib = lib.as_ref().ok_or(LIBRARY_LOADING.to_string())?;
                                crate::rdm::plan_patch(
                                    &uids,
                                    profile.as_deref(),
                                    mode.as_deref(),
                                    &devs,
                                    lib,
                                )
                            });
                        match planned {
                            Ok(adds) => {
                                let cmd = Command::PatchRdm {
                                    uids,
                                    profile,
                                    mode,
                                    adds,
                                };
                                let event = if assistant.is_some() {
                                    let line = assistant_line(text.as_str());
                                    Event::AssistantCommand { cmd, line }
                                } else {
                                    Event::Command(cmd)
                                };
                                if events.send(event).is_err() {
                                    return;
                                }
                            }
                            Err(e) => {
                                if ws.send(Message::text(error(&e))).is_err() {
                                    return;
                                }
                            }
                        }
                    }
                    Ok(Command::EasyLeave { code }) => {
                        let reply = reply.clone();
                        if events.send(Event::EasyLeave { code, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::Why(fixture)) => {
                        let reply = reply.clone();
                        if events.send(Event::Why { fixture, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::OutputWatch(view)) => {
                        let reply = reply.clone();
                        if events
                            .send(Event::Watch {
                                client,
                                view,
                                reply,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                    Ok(Command::NdiSources) => {
                        if events.send(Event::NdiSources).is_err() {
                            return;
                        }
                    }
                    Ok(Command::TimelineWaveform { media }) => {
                        let reply = reply.clone();
                        if events.send(Event::Waveform { media, reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::TimecodeDevices) => {
                        if events.send(Event::TimecodeDevices).is_err() {
                            return;
                        }
                    }
                    Ok(Command::ZonePreview { zone, on }) => {
                        let reply = reply.clone();
                        if events
                            .send(Event::Preview {
                                client,
                                zone,
                                on,
                                reply,
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                    Ok(Command::SurfaceFollow { on }) => {
                        let req = SurfaceReq::Follow(on.then(|| reply.clone()));
                        if events.send(Event::Surface { client, req }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::SurfaceArmed { function }) => {
                        let req = SurfaceReq::Armed(function);
                        if events.send(Event::Surface { client, req }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::UpdateTargets) => {
                        let reply = reply.clone();
                        if events.send(Event::UpdateTargets { reply }).is_err() {
                            return;
                        }
                    }
                    Ok(Command::CueView { id, cue }) => {
                        let reply = reply.clone();
                        if events.send(Event::CueView { id, cue, reply }).is_err() {
                            return;
                        }
                    }
                    // RMT-02: hashed here; only the hash goes to the tick.
                    Ok(Command::RemoteSetLogin {
                        username,
                        password,
                        port,
                    }) => {
                        let page = crate::remote::Page::Patch;
                        let event = match crate::remote::hash_login(page, &username, &password) {
                            Ok(login) => {
                                Event::Remote(crate::remote::Request::Set { page, login, port })
                            }
                            Err(w) => Event::Warning(w),
                        };
                        if events.send(event).is_err() {
                            return;
                        }
                    }
                    Ok(Command::RemoteOff) => {
                        let off = crate::remote::Request::Off(crate::remote::Page::Patch);
                        if events.send(Event::Remote(off)).is_err() {
                            return;
                        }
                    }
                    // RMT-17: the Easy page's password, hashed here as well.
                    Ok(Command::RemoteSetEasy { password, port }) => {
                        let page = crate::remote::Page::Easy;
                        let event = match crate::remote::hash_login(page, "", &password) {
                            Ok(login) => {
                                Event::Remote(crate::remote::Request::Set { page, login, port })
                            }
                            Err(w) => Event::Warning(w),
                        };
                        if events.send(event).is_err() {
                            return;
                        }
                    }
                    Ok(Command::RemoteEasyOff) => {
                        let off = crate::remote::Request::Off(crate::remote::Page::Easy);
                        if events.send(Event::Remote(off)).is_err() {
                            return;
                        }
                    }
                    // LNK-01: hashed here, as the phone's.
                    Ok(Command::LinkSet { password, port }) => {
                        let event = match crate::link::hash_login(&password) {
                            Ok(login) => Event::Link(crate::link::Request::Set(login, port)),
                            Err(w) => Event::Warning(w),
                        };
                        if events.send(event).is_err() {
                            return;
                        }
                    }
                    Ok(Command::LinkOff) => {
                        if events.send(Event::Link(crate::link::Request::Off)).is_err() {
                            return;
                        }
                    }
                    Ok(cmd) => {
                        let cmd = stamp(cmd, started.elapsed().as_secs_f64());
                        let cmd = attach_profile(library, cmd);
                        let event = if assistant.is_some() {
                            let line = assistant_line(text.as_str());
                            Event::AssistantCommand { cmd, line }
                        } else {
                            Event::Command(cmd)
                        };
                        if events.send(event).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        if ws.send(Message::text(error(&e))).is_err() {
                            return;
                        }
                    }
                },
                Ok(Message::Close(_)) => return,
                Ok(_) => {}
                Err(WsError::Io(e))
                    if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(_) => return,
            }
            loop {
                match out.try_recv() {
                    Ok(msgs) => {
                        for msg in msgs {
                            if ws.send(Message::text(msg)).is_err() {
                                return;
                            }
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    // The tick dropped this client (queue full, IPC-07) or is gone.
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            while let Ok(msg) = replies.try_recv() {
                if ws.send(Message::text(msg)).is_err() {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]
mod tests {
    use super::*;

    #[test]
    fn prg_111_programmer_align_parses_with_defaults_and_options() {
        use cmdmx_core::attribute::AttributeGroup::{C, P};
        use cmdmx_core::programmer::{
            Align, AlignAttributes, AlignCount, AlignPalettes, AlignSource,
        };
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"programmer.align","source":{"fixture":101}}"#).unwrap(),
            Command::Align(Align::new(AlignSource::Fixture(101)))
        );
        assert_eq!(
            parse_command(
                r#"{"v":1,"cmd":"programmer.align","source":{"group":3},"groups":["P","C"],
                   "attributes":"All","count":"Spread","palettes":"Values"}"#
            )
            .unwrap(),
            Command::Align(Align {
                groups: vec![P, C],
                attributes: AlignAttributes::All,
                count: AlignCount::Spread,
                palettes: AlignPalettes::Values,
                ..Align::new(AlignSource::Group(3))
            })
        );
        for bad in [
            r#"{"v":1,"cmd":"programmer.align"}"#,
            r#"{"v":1,"cmd":"programmer.align","source":101}"#,
            r#"{"v":1,"cmd":"programmer.align","source":{"fixture":101},"groups":["X"]}"#,
            r#"{"v":1,"cmd":"programmer.align","source":{"fixture":101},"count":"Both"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_69_programmer_flip_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"programmer.flip"}"#).unwrap(),
            Command::Flip
        );
    }

    #[test]
    fn ipc_67_programmer_blind_parses_with_defaults() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.blind","on":true}"#),
            Command::Blind {
                on: true,
                fade: 0.0,
                clear: false
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.blind","on":false,"fade":2.5,"clear":true}"#),
            Command::Blind {
                on: false,
                fade: 2.5,
                clear: true
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"programmer.blind"}"#,
            r#"{"v":1,"cmd":"programmer.blind","on":"yes"}"#,
            r#"{"v":1,"cmd":"programmer.blind","on":true,"fade":"x"}"#,
            r#"{"v":1,"cmd":"programmer.blind","on":true,"clear":1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_67_palette_edit_save_and_cancel_parse() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.edit","number":3}"#),
            Command::PaletteEdit { number: 3 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.edit_save"}"#),
            Command::PaletteEditSave
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.edit_save","confirm":true}"#),
            Command::Confirmed(Box::new(Command::PaletteEditSave))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.edit_cancel"}"#),
            Command::PaletteEditCancel
        );
        for bad in [
            r#"{"v":1,"cmd":"palette.edit"}"#,
            r#"{"v":1,"cmd":"palette.edit","number":"3"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_67_confirm_wraps_a_command_only_when_true() {
        let plain = r#"{"v":1,"cmd":"playback.record","page":1,"slot":2"#;
        let one = parse_command(&format!("{plain}}}")).unwrap();
        assert!(!matches!(one, Command::Confirmed(_)));
        let off = parse_command(&format!(r#"{plain},"confirm":false}}"#)).unwrap();
        assert_eq!(off, one);
        let yes = parse_command(&format!(r#"{plain},"confirm":true}}"#)).unwrap();
        assert_eq!(yes, Command::Confirmed(Box::new(one)));
    }
    use cmdmx_core::attribute::{AttributeDef, AttributeGroup, AttributeKind};
    use cmdmx_core::colour::ColourModel;
    use cmdmx_core::effect::{Shape, Wave};
    use cmdmx_core::engine::{Engine, Settings};
    use cmdmx_core::patch::Fixture;
    use cmdmx_core::playback::Playback;
    use cmdmx_core::profile::Profile;
    use cmdmx_core::programmer::Resolution;
    use serde_json::{json, Value};
    use std::collections::BTreeMap;
    use std::net::TcpStream;
    use std::sync::mpsc::sync_channel;
    use std::time::Duration;
    use tungstenite::client::IntoClientRequest;
    use tungstenite::Message;

    fn engine() -> Engine {
        let mut e = Engine::new(Settings::default());
        e.add_profile(
            "dimmer",
            Profile::from_attributes(vec![AttributeDef::new(
                "Dimmer",
                AttributeGroup::I,
                AttributeKind::Htp,
                1,
            )]),
        )
        .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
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
        })
        .unwrap();
        e.add_playback(Playback::new(
            1,
            1,
            1,
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(1),
                BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
            )]),
        ));
        e
    }

    fn parse(s: &str) -> Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn ipc_03_snapshot_has_settings_grand_master_and_playbacks() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "snapshot");
        assert_eq!(v["faders_per_page"], 8);
        assert_eq!(v["grand_master"], 1.0);
        assert_eq!(v["playbacks"], json!([playback_entry()]));
    }

    /// REL-26 (DEF-07): the snapshot names the daemon's pid, so the app says "back" only for its own engine.
    #[test]
    fn rel_26_snapshot_carries_the_daemon_pid() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["pid"], std::process::id());
    }

    /// OUT-33: one node per state, sorted by line then id as the reconciler keeps them.
    fn outputs() -> Vec<OutputStatus> {
        use cmdmx_core::output::{Node, NodeKind};
        let node = |id, line, kind| Node {
            id,
            line,
            enabled: true,
            name: String::new(),
            kind,
        };
        let status = |node, state, detail: Option<&str>| OutputStatus {
            node,
            state,
            detail: detail.map(String::from),
        };
        let mut off = node(5, 2, NodeKind::default_artnet(2));
        off.enabled = false;
        vec![
            status(
                node(1, 1, NodeKind::default_artnet(1)),
                OutputState::Ok,
                None,
            ),
            status(
                node(2, 1, NodeKind::default_sacn(1)),
                OutputState::Degraded,
                Some("no route to host"),
            ),
            status(
                node(
                    3,
                    1,
                    NodeKind::Serial {
                        port: "auto".into(),
                    },
                ),
                OutputState::NoInterface,
                None,
            ),
            status(
                node(
                    4,
                    1,
                    NodeKind::Serial {
                        port: "/dev/cu.usbserial-A".into(),
                    },
                ),
                OutputState::PortNotFound,
                None,
            ),
            status(off, OutputState::Disabled, None),
            status(
                node(6, 2, NodeKind::default_sacn(2)),
                OutputState::Disabled,
                Some("--no-sacn"),
            ),
            status(
                node(7, 3, NodeKind::default_sacn(3)),
                OutputState::Stopped,
                None,
            ),
        ]
    }

    #[test]
    fn out_33_snapshot_lists_every_node_with_its_fields_and_state() {
        let v = parse(&snapshot(
            &engine(),
            &outputs(),
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["outputs"],
            json!([
                {"id":1,"line":1,"enabled":true,"kind":"artnet","port_address":0,
                 "target":"255.255.255.255","state":"Ok"},
                {"id":2,"line":1,"enabled":true,"kind":"sacn","universe":1,"priority":100,
                 "unicast":null,"state":"Degraded","detail":"no route to host"},
                {"id":3,"line":1,"enabled":true,"kind":"serial","port":"auto",
                 "state":"Degraded","detail":"no interface"},
                {"id":4,"line":1,"enabled":true,"kind":"serial","port":"/dev/cu.usbserial-A",
                 "state":"Degraded","detail":"port not found"},
                {"id":5,"line":2,"enabled":false,"kind":"artnet","port_address":1,
                 "target":"255.255.255.255","state":"Disabled"},
                {"id":6,"line":2,"enabled":true,"kind":"sacn","universe":2,"priority":100,
                 "unicast":null,"state":"Disabled","detail":"--no-sacn"},
                {"id":7,"line":3,"enabled":true,"kind":"sacn","universe":3,"priority":100,
                 "unicast":null,"state":"Stopped"}
            ])
        );
        assert_eq!(
            parse(&snapshot(
                &engine(),
                &[],
                &show_state(),
                &UndoInfo::default(),
                &serde_json::Value::Null,
                &[],
                false,
                &serde_json::Value::Null,
                false,
            ))["outputs"],
            json!([])
        );
    }

    #[test]
    fn out_33_outputs_delta_when_a_state_or_a_node_changes() {
        let e = engine();
        let mut outs = outputs();
        let mut published = Published::new(&e, &outs, &show_state());
        assert!(published.diff(&e, &outs, &show_state()).is_empty());
        outs[0].state = OutputState::Stopped;
        let d = published.diff(&e, &outs, &show_state());
        assert_eq!(d.len(), 1);
        let v = parse(&d[0]);
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "outputs");
        assert_eq!(v["outputs"][0]["state"], "Stopped");
        assert_eq!(v["outputs"].as_array().unwrap().len(), 7);
        assert!(
            published.diff(&e, &outs, &show_state()).is_empty(),
            "no change, no delta"
        );
        // An edited node (here its line) is a change too; so is a removed one.
        outs[1].node.line = 4;
        assert_eq!(published.diff(&e, &outs, &show_state()).len(), 1);
        outs.pop();
        let d = published.diff(&e, &outs, &show_state());
        assert_eq!(parse(&d[0])["outputs"].as_array().unwrap().len(), 6);
    }

    #[test]
    fn out_34_output_commands_parse_with_the_lines_defaults() {
        use cmdmx_core::output::NodeKind;
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"output.add","line":2,"kind":"artnet"}"#),
            Command::OutputAdd {
                line: 2,
                enabled: true,
                name: String::new(),
                kind: NodeKind::default_artnet(2),
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"output.add","line":3,"kind":"sacn","priority":150,"unicast":"10.0.0.5","enabled":false}"#
            ),
            Command::OutputAdd {
                line: 3,
                enabled: false,
                name: String::new(),
                kind: NodeKind::Sacn {
                    universe: 3,
                    priority: 150,
                    unicast: Some("10.0.0.5".into()),
                },
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"output.add","line":1,"kind":"artnet","port_address":17,"target":"2.255.255.255"}"#
            ),
            Command::OutputAdd {
                line: 1,
                enabled: true,
                name: String::new(),
                kind: NodeKind::Artnet {
                    port_address: 17,
                    target: "2.255.255.255".into(),
                },
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"output.add","line":2,"kind":"serial"}"#),
            Command::OutputAdd {
                line: 2,
                enabled: true,
                name: String::new(),
                kind: NodeKind::Serial {
                    port: "auto".into()
                },
            }
        );
        let Command::OutputEdit { id, change } =
            ok(r#"{"v":1,"cmd":"output.edit","id":3,"target":"10.0.0.9","enabled":false}"#)
        else {
            panic!("not an edit");
        };
        assert_eq!(id, 3);
        assert_eq!(
            serde_json::Value::Object(change),
            json!({"target":"10.0.0.9","enabled":false}),
            "only the fields to change; cmd, v and id are not among them"
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"output.remove","ids":[3,4]}"#),
            Command::OutputRemove { ids: vec![3, 4] }
        );
        assert_eq!(ok(r#"{"v":1,"cmd":"output.ports"}"#), Command::OutputPorts);
        for bad in [
            r#"{"v":1,"cmd":"output.add","kind":"artnet"}"#,
            r#"{"v":1,"cmd":"output.add","line":1}"#,
            r#"{"v":1,"cmd":"output.add","line":1,"kind":"dmxking"}"#,
            r#"{"v":1,"cmd":"output.add","line":1,"kind":"sacn","priority":"high"}"#,
            r#"{"v":1,"cmd":"output.add","line":1,"kind":"artnet","port_address":-1}"#,
            r#"{"v":1,"cmd":"output.edit","target":"10.0.0.9"}"#,
            r#"{"v":1,"cmd":"output.remove","ids":3}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn out_42_output_add_takes_a_name() {
        use cmdmx_core::output::NodeKind;
        assert_eq!(
            parse_command(
                r#"{"v":1,"cmd":"output.add","line":1,"kind":"serial","port":"/dev/cu.usbserial-A","name":"Kerk Eurolite"}"#
            )
            .unwrap(),
            Command::OutputAdd {
                line: 1,
                enabled: true,
                name: "Kerk Eurolite".into(),
                kind: NodeKind::Serial {
                    port: "/dev/cu.usbserial-A".into()
                },
            }
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"output.add","line":1,"kind":"serial","name":5}"#)
                .is_err()
        );
    }

    #[test]
    fn out_42_snapshot_carries_a_name_only_when_set() {
        use cmdmx_core::output::{Node, NodeKind};
        let status = |id, name: &str| OutputStatus {
            node: Node {
                id,
                line: 1,
                enabled: true,
                name: name.into(),
                kind: NodeKind::Serial {
                    port: "auto".into(),
                },
            },
            state: OutputState::Ok,
            detail: None,
        };
        let v = parse(&snapshot(
            &engine(),
            &[status(3, "Kerk Eurolite"), status(4, "")],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["outputs"][0]["name"], "Kerk Eurolite");
        assert!(v["outputs"][1].get("name").is_none(), "{}", v["outputs"]);
    }

    #[test]
    fn out_28_output_add_numbers_too_wide_get_the_range_text() {
        for (fields, text) in [
            (
                r#""kind":"sacn","priority":300"#,
                "sACN priority 300 is out of range (0 to 200)",
            ),
            (
                r#""kind":"sacn","universe":70000"#,
                "sACN universe 70000 is out of range (1 to 63999)",
            ),
            (
                r#""kind":"artnet","port_address":70000"#,
                "Art-Net port-address 70000 is out of range (0 to 32767)",
            ),
            (
                r#""kind":"artnet","port_address":-1"#,
                "Art-Net port-address -1 is out of range (0 to 32767)",
            ),
        ] {
            let add = format!(r#"{{"v":1,"cmd":"output.add","line":2,{fields}}}"#);
            assert_eq!(parse_command(&add), Err(text.to_string()), "{add}");
        }
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"output.add","line":70000,"kind":"serial"}"#),
            Err("universe 70000 is out of range (1 to 65535)".to_string())
        );
    }

    #[test]
    fn out_35_ports_answer_lists_cu_ports_sorted_by_path() {
        use serialport::{SerialPortInfo, SerialPortType, UsbPortInfo};
        let usb = |path: &str, vid, pid, product: &str| SerialPortInfo {
            port_name: path.into(),
            port_type: SerialPortType::UsbPort(UsbPortInfo {
                vid,
                pid,
                serial_number: None,
                manufacturer: None,
                product: Some(product.into()),
            }),
        };
        let ports = [
            usb("/dev/cu.usbserial-Z9", 0x0403, 0x6001, "DMX USB PRO"),
            usb(
                "/dev/tty.usbserial-A10KXYZ",
                0x0403,
                0x6001,
                "FT232R USB UART",
            ),
            usb(
                "/dev/cu.usbserial-A10KXYZ",
                0x0403,
                0x6001,
                "FT232R USB UART",
            ),
            SerialPortInfo {
                port_name: "/dev/cu.Bluetooth-Incoming-Port".into(),
                port_type: SerialPortType::Unknown,
            },
        ];
        assert_eq!(
            parse(&ports_reply(&ports)),
            json!({"v":1,"type":"ports","ports":[
                {"path":"/dev/cu.Bluetooth-Incoming-Port","product":null,"vid":null,"pid":null,
                 "enttec":false},
                {"path":"/dev/cu.usbserial-A10KXYZ","product":"FT232R USB UART","vid":"0403",
                 "pid":"6001","enttec":false},
                {"path":"/dev/cu.usbserial-Z9","product":"DMX USB PRO","vid":"0403",
                 "pid":"6001","enttec":true}
            ]})
        );
    }

    fn no_values(available_i: bool) -> Value {
        let groups = ["I", "P", "C", "G", "B", "E", "S", "FX"];
        Value::Array(
            groups
                .iter()
                .map(|g| json!({"group": g, "available": available_i && *g == "I", "has_values": false}))
                .collect(),
        )
    }

    #[test]
    fn ipc_10_snapshot_has_fixtures_groups_and_programmer() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        e.record_group(1).unwrap();
        e.clear();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["fixtures"], json!([dimmer_entry()]));
        assert_eq!(v["groups"], json!([{"id":1,"fixtures":[1]}]));
        assert_eq!(
            v["programmer"],
            json!({"selection":[],"targets":[],"active_group":"I",
                   "attribute_groups": no_values(false),"wheels":[],"in_programmer":[],"colour_model":"Hsi",
                   "contents":[],"colour":null,"palettes":{"in_use":[],"relevant":[]},
                   "located":{},"highlight":false,"fan":null,"fan_curve":"Line",
                   "grid":null,"stage":null,"positions":[],"position_count":0,
                   "effects":[],"effect_wheels":false,"runnable_looks":[]})
        );
    }

    /// PAT-09: the test engine's one dimmer as a snapshot entry.
    fn dimmer_entry() -> Value {
        json!({"id":1,"number":1,"name":"","profile":"dimmer","mode":"default","universe":1,
               "address":1,"footprint":1,"cells":0,"virtual_dimmer":false,"handle":{"page":1,"slot":1},
               "attributes":{"Dimmer":"I"},"modes":["default"],"parked":false,"kind":"dimmer"})
    }

    /// Showtec LED Par 56 "6 Channel" with a virtual dimmer (PAT-01's example).
    const SHOWTEC: &str = r#"{"manufacturer":"Showtec","model":"LED Par 56","source":"channel-list","modes":[{"name":"6 Channel","footprint":6,"virtual_dimmer":true,"colour":{"system":"RGB","components":[{"channel":1},{"channel":2},{"channel":3}]},"attributes":[{"name":"Mode","group":"S","kind":"Ltp","channel":4},{"name":"Speed","group":"S","kind":"Ltp","channel":5},{"name":"Strobe","group":"I","kind":"Ltp","channel":6}]}]}"#;

    #[test]
    fn pat_09_snapshot_fixture_entries() {
        let mut e = engine();
        e.add_profile("Showtec/LED Par 56", Profile::from_json(SHOWTEC).unwrap())
            .unwrap();
        e.patch_add(&cmdmx_core::patch::PatchAdd {
            profile: "Showtec/LED Par 56".into(),
            mode: None,
            count: 1,
            universe: 1,
            address: Some(37),
            number: Some(221),
        })
        .unwrap();
        e.patch_name(2, "Front left").unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["fixtures"],
            json!([dimmer_entry(),
                   {"id":2,"number":221,"name":"Front left","profile":"Showtec/LED Par 56",
                    "mode":"6 Channel","universe":1,"address":37,"footprint":6,"cells":0,
                    "virtual_dimmer":true,"handle":{"page":1,"slot":2},
                    "attributes":{"Dimmer":"I","Colour":"C","Mode":"S","Speed":"S","Strobe":"I"},
                    "modes":["6 Channel"],"parked":false,"kind":"wash"}])
        );
    }

    /// PAT-09 (amended, VS2-16): every mode of the show's profile, in profile order, whatever
    /// mode the fixture is in.
    #[test]
    fn pat_09_entries_carry_the_profile_modes() {
        let two_modes = r#"{"manufacturer":"Acme","model":"Wash","source":"channel-list","modes":[
            {"name":"16 Channel","footprint":16,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]},
            {"name":"24 Channel","footprint":24,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1}]}]}"#;
        let mut e = engine();
        e.add_profile("Acme/Wash", Profile::from_json(two_modes).unwrap())
            .unwrap();
        e.patch_add(&cmdmx_core::patch::PatchAdd {
            profile: "Acme/Wash".into(),
            mode: Some("24 Channel".into()),
            count: 1,
            universe: 1,
            address: Some(101),
            number: Some(901),
        })
        .unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let wash = &v["fixtures"][1];
        assert_eq!(wash["mode"], "24 Channel");
        assert_eq!(wash["modes"], json!(["16 Channel", "24 Channel"]));
    }

    #[test]
    fn pat_09_fixtures_delta_after_a_patch_change_only() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
        e.patch_renumber(1, 42).unwrap();
        e.tick(0.025);
        let d: Vec<Value> = published
            .diff(&e, &[], &show_state())
            .iter()
            .map(|m| parse(m))
            .filter(|m| m["type"] == "fixtures")
            .collect();
        assert_eq!(d.len(), 1);
        assert_eq!(d[0]["v"], 1);
        assert_eq!(d[0]["fixtures"][0]["number"], 42);
        e.tick(0.05);
        assert!(
            published.diff(&e, &[], &show_state()).is_empty(),
            "no change, no delta"
        );
        e.patch_move(1, 2, 100).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        assert_eq!(parse(&d[0])["fixtures"][0]["universe"], 2);
        assert_eq!(parse(&d[0])["fixtures"][0]["address"], 100);
    }

    /// PAT-29, 31, 32 (PRK-01): park, unpark and `park_conflicting` (absent = false).
    #[test]
    fn pat_29_32_park_commands_parse() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.park","ids":[3,4]}"#),
            Command::PatchPark { ids: vec![3, 4] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.unpark","id":3}"#),
            Command::PatchUnpark { ids: vec![3] }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"patch.park"}"#).is_err());
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.move","ids":[3,4],"universe":2,"address":101,"park_conflicting":true}"#
            ),
            Command::PatchMove {
                ids: vec![3, 4],
                universe: 2,
                address: 101,
                park_conflicting: true,
            }
        );
        assert!(matches!(
            ok(r#"{"v":1,"cmd":"patch.move","id":3,"universe":2,"address":101}"#),
            Command::PatchMove {
                park_conflicting: false,
                ..
            }
        ));
        assert!(matches!(
            ok(
                r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":2,"universe":1,"park_conflicting":true}"#
            ),
            Command::PatchAdd {
                park_conflicting: true,
                ..
            }
        ));
        assert!(parse_command(
            r#"{"v":1,"cmd":"patch.move","id":3,"universe":2,"address":101,"park_conflicting":1}"#
        )
        .is_err());
    }

    /// PAT-34 (PRK-01): a snapshot entry says `parked`; the place stays the remembered one.
    #[test]
    fn pat_34_snapshot_entries_say_parked() {
        let mut e = engine();
        e.patch_park(&[1]).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let mut entry = dimmer_entry();
        entry["parked"] = json!(true);
        assert_eq!(v["fixtures"], json!([entry]));
    }

    #[test]
    fn pat_55_snapshot_entries_carry_ignore_masters_only_when_on() {
        let mut e = engine();
        e.patch_ignore_masters(&[1], true).unwrap();
        let mut entry = dimmer_entry();
        entry["ignore_masters"] = json!(true);
        assert_eq!(snapshot_of(&e)["fixtures"], json!([entry]));
        e.patch_ignore_masters(&[1], false).unwrap();
        assert_eq!(snapshot_of(&e)["fixtures"], json!([dimmer_entry()]));
    }

    #[test]
    fn pat_47_snapshot_entries_carry_behaviour_only_when_set() {
        use cmdmx_core::patch::BehaviourEdit;
        let mut e = engine();
        let edit = BehaviourEdit {
            invert: Some(true),
            high: Some(0.5),
            ..Default::default()
        };
        e.patch_behaviour(&[1], "Dimmer", &edit).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let mut entry = dimmer_entry();
        entry["behaviour"] = json!({"Dimmer":{"invert":true,"high":0.5}});
        assert_eq!(v["fixtures"], json!([entry]));
    }

    #[test]
    fn pat_09_patch_commands_parse() {
        use cmdmx_core::patch::{Handle, PatchAdd};
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.add","profile":"Showtec/LED Par 56","mode":"6 Channel","count":6,"universe":1,"address":37,"number":221}"#
            ),
            Command::PatchAdd {
                park_conflicting: false,
                auto_groups: false,
                add: PatchAdd {
                    profile: "Showtec/LED Par 56".into(),
                    mode: Some("6 Channel".into()),
                    count: 6,
                    universe: 1,
                    address: Some(37),
                    number: Some(221),
                },
                profile: None,
            }
        );
        // PAT-03: address and number are optional.
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":2,"universe":1}"#
            ),
            Command::PatchAdd {
                park_conflicting: false,
                auto_groups: false,
                add: PatchAdd {
                    profile: "rgbw".into(),
                    mode: Some("default".into()),
                    count: 2,
                    universe: 1,
                    address: None,
                    number: None,
                },
                profile: None,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.move","id":3,"universe":2,"address":101}"#),
            Command::PatchMove {
                park_conflicting: false,
                ids: vec![3],
                universe: 2,
                address: 101
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.remove","ids":[3,4]}"#),
            Command::PatchRemove { ids: vec![3, 4] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.renumber","id":3,"number":1201}"#),
            Command::PatchRenumber {
                ids: vec![3],
                number: 1201
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.name","id":3,"name":"Front left"}"#),
            Command::PatchName {
                ids: vec![3],
                name: "Front left".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.change_mode","id":3,"mode":"Big"}"#),
            Command::PatchChangeMode {
                ids: vec![3],
                mode: "Big".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.handle","id":3,"page":2,"slot":5}"#),
            Command::PatchHandle {
                id: 3,
                handle: Handle { page: 2, slot: 5 }
            }
        );
    }

    #[test]
    fn ipc_40_range_forms_take_ids() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.move","ids":[3,4,5],"universe":2,"address":101}"#),
            Command::PatchMove {
                park_conflicting: false,
                ids: vec![3, 4, 5],
                universe: 2,
                address: 101
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.renumber","ids":[3,4,5],"number":1301}"#),
            Command::PatchRenumber {
                ids: vec![3, 4, 5],
                number: 1301
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.name","ids":[3,4,5],"name":"Par 1"}"#),
            Command::PatchName {
                ids: vec![3, 4, 5],
                name: "Par 1".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.change_mode","ids":[3,4,5],"mode":"7 Channel"}"#),
            Command::PatchChangeMode {
                ids: vec![3, 4, 5],
                mode: "7 Channel".into()
            }
        );
        // An empty range parses; the engine refuses it with a warning (PAT-19).
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.name","ids":[],"name":"Par 1"}"#),
            Command::PatchName {
                ids: vec![],
                name: "Par 1".into()
            }
        );
    }

    #[test]
    fn ipc_40_both_or_neither_id_and_ids_is_an_error() {
        for bad in [
            r#"{"v":1,"cmd":"patch.move","id":3,"ids":[3,4],"universe":2,"address":101}"#,
            r#"{"v":1,"cmd":"patch.move","universe":2,"address":101}"#,
            r#"{"v":1,"cmd":"patch.renumber","id":3,"ids":[3],"number":1301}"#,
            r#"{"v":1,"cmd":"patch.renumber","number":1301}"#,
            r#"{"v":1,"cmd":"patch.name","id":3,"ids":[3],"name":"Par 1"}"#,
            r#"{"v":1,"cmd":"patch.name","name":"Par 1"}"#,
            r#"{"v":1,"cmd":"patch.change_mode","id":3,"ids":[3],"mode":"Big"}"#,
            r#"{"v":1,"cmd":"patch.change_mode","mode":"Big"}"#,
            r#"{"v":1,"cmd":"patch.move","ids":3,"universe":2,"address":101}"#,
            r#"{"v":1,"cmd":"patch.name","ids":["3"],"name":"Par 1"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pat_09_bad_patch_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"patch.add","mode":"6 Channel","count":6,"universe":1}"#,
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","count":6,"universe":1}"#,
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","universe":1}"#,
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":6}"#,
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":6,"universe":1,"address":"37"}"#,
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":6,"universe":1,"address":70000}"#,
            r#"{"v":1,"cmd":"patch.move","id":3,"universe":2}"#,
            r#"{"v":1,"cmd":"patch.remove","ids":3}"#,
            r#"{"v":1,"cmd":"patch.remove","ids":["3"]}"#,
            r#"{"v":1,"cmd":"patch.renumber","id":3}"#,
            r#"{"v":1,"cmd":"patch.name","id":3,"name":7}"#,
            r#"{"v":1,"cmd":"patch.change_mode","id":3}"#,
            r#"{"v":1,"cmd":"patch.handle","id":3,"page":2}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_62_patch_exchange_parses_with_and_without_a_place() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.exchange","ids":[3,4],"profile":"Acme/Wash 19","mode":"16 Channel"}"#
            ),
            Command::PatchExchange {
                ids: vec![3, 4],
                profile: "Acme/Wash 19".into(),
                mode: "16 Channel".into(),
                place: None,
                library: None,
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.exchange","id":3,"profile":"spot","mode":"Long","universe":2,"address":101}"#
            ),
            Command::PatchExchange {
                ids: vec![3],
                profile: "spot".into(),
                mode: "Long".into(),
                place: Some((2, 101)),
                library: None,
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"patch.exchange","profile":"spot","mode":"Long"}"#,
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"mode":"Long"}"#,
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"spot"}"#,
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"spot","mode":"Long","address":101}"#,
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"spot","mode":"Long","universe":2}"#,
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"spot","mode":"Long","universe":2,"address":70000}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_62_patch_exchange_takes_its_profile_from_the_library() {
        let lib = library("exchange");
        let cmd = parse_command(
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"Showtec/LED Par 56","mode":"6 Channel"}"#,
        )
        .unwrap();
        match attach_profile(&lib, cmd) {
            Command::PatchExchange {
                library: Some(p), ..
            } => assert_eq!(p.model, "LED Par 56"),
            other => panic!("expected a patch.exchange with a profile, got {other:?}"),
        }
        let cmd = parse_command(
            r#"{"v":1,"cmd":"patch.exchange","ids":[3],"profile":"rgbw","mode":"default"}"#,
        )
        .unwrap();
        assert_eq!(attach_profile(&lib, cmd.clone()), cmd);
    }

    #[test]
    fn ipc_62_patch_copy_parses_with_and_without_a_number() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.copy","ids":[3,4]}"#),
            Command::PatchCopy {
                ids: vec![3, 4],
                number: None,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.copy","id":3,"number":500}"#),
            Command::PatchCopy {
                ids: vec![3],
                number: Some(500),
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"patch.copy"}"#).is_err());
    }

    #[test]
    fn ipc_62_patch_swap_addresses_takes_two_id_lists() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"patch.swap_addresses","ids":[3,4],"with":[7,8]}"#)
                .unwrap(),
            Command::PatchSwapAddresses {
                ids: vec![3, 4],
                with: vec![7, 8],
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"patch.swap_addresses","ids":[3]}"#,
            r#"{"v":1,"cmd":"patch.swap_addresses","with":[3]}"#,
            r#"{"v":1,"cmd":"patch.swap_addresses","ids":[3],"with":"7"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_62_patch_behaviour_parses_only_the_fields_given() {
        use cmdmx_core::patch::BehaviourEdit;
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.behaviour","ids":[3,4],"attribute":"Pan","invert":true}"#),
            Command::PatchBehaviour {
                ids: vec![3, 4],
                attribute: "Pan".into(),
                edit: BehaviourEdit {
                    invert: Some(true),
                    ..Default::default()
                },
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.behaviour","id":3,"attribute":"Dimmer","low":0.1,"high":0.5,"offset":-0.25}"#
            ),
            Command::PatchBehaviour {
                ids: vec![3],
                attribute: "Dimmer".into(),
                edit: BehaviourEdit {
                    invert: None,
                    low: Some(0.1),
                    high: Some(0.5),
                    offset: Some(-0.25),
                    curve: None,
                },
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"patch.behaviour","ids":[3]}"#,
            r#"{"v":1,"cmd":"patch.behaviour","attribute":"Pan"}"#,
            r#"{"v":1,"cmd":"patch.behaviour","ids":[3],"attribute":"Pan","invert":1}"#,
            r#"{"v":1,"cmd":"patch.behaviour","ids":[3],"attribute":"Pan","low":"0"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_62_behaviour_reset_and_swap_pan_tilt_parse() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.behaviour_reset","ids":[3,4]}"#),
            Command::PatchBehaviourReset { ids: vec![3, 4] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.swap_pan_tilt","id":3,"swapped":true}"#),
            Command::PatchSwapPanTilt {
                ids: vec![3],
                swapped: true,
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"patch.swap_pan_tilt","ids":[3]}"#).is_err());
        assert!(parse_command(r#"{"v":1,"cmd":"patch.behaviour_reset"}"#).is_err());
    }

    #[test]
    fn ipc_62_pat_55_ignore_masters_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"patch.ignore_masters","ids":[3,4],"on":true}"#).unwrap(),
            Command::PatchIgnoreMasters {
                ids: vec![3, 4],
                on: true,
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"patch.ignore_masters","ids":[3]}"#).is_err());
    }

    #[test]
    fn ipc_69_patch_freeze_and_a_curve_parse() {
        use cmdmx_core::patch::{BehaviourEdit, Curve};
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.freeze","ids":[3,4],"frozen":true}"#),
            Command::PatchFreeze {
                ids: vec![3, 4],
                attributes: None,
                frozen: true,
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.freeze","id":3,"attributes":["Dimmer","Pan"],"frozen":false}"#
            ),
            Command::PatchFreeze {
                ids: vec![3],
                attributes: Some(vec!["Dimmer".into(), "Pan".into()]),
                frozen: false,
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.behaviour","ids":[3],"attribute":"Dimmer","curve":"s_curve"}"#
            ),
            Command::PatchBehaviour {
                ids: vec![3],
                attribute: "Dimmer".into(),
                edit: BehaviourEdit {
                    curve: Some(Curve::SCurve),
                    ..Default::default()
                },
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"patch.freeze","ids":[3]}"#,
            r#"{"v":1,"cmd":"patch.freeze","ids":[3],"frozen":1}"#,
            r#"{"v":1,"cmd":"patch.freeze","ids":[3],"attributes":"Dimmer","frozen":true}"#,
            r#"{"v":1,"cmd":"patch.behaviour","ids":[3],"attribute":"Dimmer","curve":"cubic"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pat_09_patch_add_takes_its_profile_from_the_library() {
        let lib = library("patch");
        let cmd = parse_command(
            r#"{"v":1,"cmd":"patch.add","profile":"Showtec/LED Par 56","mode":"6 Channel","count":6,"universe":1,"address":37,"number":221}"#,
        )
        .unwrap();
        match attach_profile(&lib, cmd) {
            Command::PatchAdd {
                profile: Some(p), ..
            } => {
                assert_eq!(
                    (p.manufacturer.as_str(), p.model.as_str()),
                    ("Showtec", "LED Par 56")
                );
                assert_eq!(p.modes[0].name, "6 Channel");
            }
            other => panic!("expected a patch.add with a profile, got {other:?}"),
        }
        // A key that is not in the library (a show profile such as the demo's) goes as is.
        let cmd = parse_command(
            r#"{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":1,"universe":1}"#,
        )
        .unwrap();
        assert_eq!(attach_profile(&lib, cmd.clone()), cmd);
        // While the library loads, nothing is attached either.
        let loading = std::sync::RwLock::new(None);
        let cmd = parse_command(
            r#"{"v":1,"cmd":"patch.add","profile":"Showtec/LED Par 56","mode":"6 Channel","count":1,"universe":1}"#,
        )
        .unwrap();
        assert_eq!(attach_profile(&loading, cmd.clone()), cmd);
        // Other commands pass through untouched.
        assert_eq!(attach_profile(&lib, Command::All), Command::All);
    }

    #[test]
    fn fx_32_snapshot_carries_the_effect_catalogue() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let c = &v["effect_catalogue"];
        let looks = c["looks"].as_array().unwrap();
        assert_eq!(looks.len(), cmdmx_core::effect::LOOKS.len());
        assert_eq!(
            looks[0],
            json!({"id":1,"name":"Dimmer chase","group":"I","shape":{"Wave":"Square"},"attribute":"Dimmer"})
        );
        assert_eq!(
            looks[5],
            json!({"id":6,"name":"Circle","group":"P","shape":{"Path":"Circle"},"attribute":null})
        );
        assert_eq!(looks[13]["name"], "Zoom pulse");
        assert_eq!(looks[13]["attribute"], "Zoom");
        assert_eq!(c["shapes"]["colour"][0], "Rainbow");
    }

    #[test]
    fn fx_53_the_snapshot_lists_the_new_forms_and_looks() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let c = &v["effect_catalogue"];
        assert_eq!(
            c["shapes"],
            json!({
                "wave":["Sine","Triangle","RampUp","RampDown","Square","Random",
                        "Pulse","HalfSine","Flicker","Lightning","Burst"],
                "path":["Circle","Eight","Square","Triangle","LinePan","LineTilt",
                        "Ballyhoo","Spiral","Star","RandomPosition"],
                "colour":["Rainbow","HueShift","ColourMix","Fire","Water"],
                "steps":["Steps"],
                "map":[{"Map":"Linear"},{"Map":"Radial"},{"Map":"Sweep"},{"Map":"Noise"},
                       {"Map":"Text"},{"Map":"Image"}],
                "volume":["Plane3","Sphere","Noise3"]
            })
        );
        let looks = c["looks"].as_array().unwrap();
        assert_eq!(looks.len(), 31);
        assert_eq!(looks[13]["name"], "Zoom pulse", "the old ids stay");
        assert_eq!(
            looks[14],
            json!({"id":15,"name":"Candle","group":"I","shape":{"Wave":"Flicker"},"attribute":"Dimmer"})
        );
        assert_eq!(
            looks[25],
            json!({"id":26,"name":"Two-colour bounce","group":"C","shape":{"Colour":"ColourMix"},"attribute":null})
        );
    }

    #[test]
    fn fx_53_effect_set_shape_parses() {
        use cmdmx_core::effect::{ColourShape, EffectSet, Path, Shape, Wave};
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"shape","value":{"Wave":"Flicker"}}"#),
            Command::EffectSet(EffectSet::Shape(Shape::Wave(Wave::Flicker)))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"shape","value":{"Path":"RandomPosition"}}"#),
            Command::EffectSet(EffectSet::Shape(Shape::Path(Path::RandomPosition)))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"shape","value":{"Colour":"Water"}}"#),
            Command::EffectSet(EffectSet::Shape(Shape::Colour(ColourShape::Water)))
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"effect.set","param":"shape","value":{"Wave":"Saw"}}"#)
                .is_err(),
            "Saw is RampUp (owner, 2026-12-07)"
        );
    }

    #[test]
    fn fx_34_effect_commands_parse() {
        use cmdmx_core::effect::{EffectApply, EffectSet, Path, Shape, Stack, Wave};
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","look":"Circle"}"#),
            Command::EffectApply(EffectApply::Look("Circle".into()), Stack::Replace)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","shape":{"Path":"Eight"}}"#),
            Command::EffectApply(
                EffectApply::Shape {
                    shape: Shape::Path(Path::Eight),
                    attribute: None
                },
                Stack::Replace
            )
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"},"attribute":"Zoom"}"#),
            Command::EffectApply(
                EffectApply::Shape {
                    shape: Shape::Wave(Wave::Sine),
                    attribute: Some("Zoom".into())
                },
                Stack::Replace
            )
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","palette":4}"#),
            Command::EffectApply(EffectApply::Palette(4), Stack::Replace)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"spread","value":720}"#),
            Command::EffectSet(EffectSet::Spread(720.0))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.select","entry":3}"#),
            Command::EffectSelect { entry: 3 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.stop"}"#),
            Command::EffectStop { group: None }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.stop","group":"P"}"#),
            Command::EffectStop {
                group: Some(AttributeGroup::P)
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.restart"}"#),
            Command::EffectRestart
        );
        assert_eq!(
            stamp(ok(r#"{"v":1,"cmd":"effect.tap"}"#), 2.5),
            Command::EffectTap { at: 2.5 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.wheels","on":true}"#),
            Command::EffectWheels { on: true }
        );
    }

    // ---- LAY-01: layers over IPC (FX-68) -------------------------------------------------------

    #[test]
    fn fx_68_effect_apply_takes_stack_and_effect_remove_is_new() {
        use cmdmx_core::effect::{EffectApply, EffectSet, Stack};
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","look":"Tilt wave","stack":"Add"}"#),
            Command::EffectApply(EffectApply::Look("Tilt wave".into()), Stack::Add)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.apply","palette":2,"stack":"Replace"}"#),
            Command::EffectApply(EffectApply::Palette(2), Stack::Replace)
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"effect.apply","look":"Circle","stack":"Mix"}"#).is_err()
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"stack","value":"Add"}"#),
            Command::EffectSet(EffectSet::Stack(Stack::Add))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.remove","entry":3}"#),
            Command::EffectRemove { entry: 3 }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"effect.remove"}"#).is_err());
    }

    #[test]
    fn fx_68_the_entries_carry_stack_and_remove_takes_one_out() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        let run = |e: &mut Engine, json: &str| {
            crate::apply(e, parse_command(json).unwrap(), 0.0).unwrap();
        };
        run(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"}}"#,
        );
        run(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Square"},"stack":"Add"}"#,
        );
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"][0]["stack"], json!("Replace"));
        assert_eq!(view["effects"][1]["stack"], json!("Add"));
        let first = view["effects"][0]["id"].as_u64().unwrap();
        run(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"effect.remove","entry":{first}}}"#),
        );
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"].as_array().unwrap().len(), 1);
        assert_eq!(view["effects"][0]["stack"], json!("Add"));
        let gone = parse_command(&format!(
            r#"{{"v":1,"cmd":"effect.remove","entry":{first}}}"#
        ));
        assert!(crate::apply(&mut e, gone.unwrap(), 0.0).is_err());
    }

    // ---- BLN-01: blend over IPC (FX-92) --------------------------------------------------------

    #[test]
    fn fx_92_effect_set_takes_blend_and_the_entries_carry_it() {
        use cmdmx_core::effect::{Blend, EffectSet};
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"effect.set","param":"blend","value":"Multiply"}"#)
                .unwrap(),
            Command::EffectSet(EffectSet::Blend(Blend::Multiply))
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"effect.set","param":"blend","value":"Screen"}"#)
                .is_err()
        );
        let mut e = engine();
        e.select_fixture(1).unwrap();
        let run = |e: &mut Engine, json: &str| crate::apply(e, parse_command(json).unwrap(), 0.0);
        run(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"}}"#,
        )
        .unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"][0]["blend"], json!("Over"));
        run(
            &mut e,
            r#"{"v":1,"cmd":"effect.set","param":"blend","value":"Add"}"#,
        )
        .unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"][0]["blend"], json!("Add"));
    }

    // ---- DIP-02: dips over IPC (FX-110, FX-111) ------------------------------------------------

    /// Playback 2: a standing sine of size 50 % on fixture 1 that dips.
    fn with_dip() -> Engine {
        let mut e = engine();
        let mut dip = Playback::new(2, 1, 2, BTreeMap::new());
        dip.release_time = Some(2.0);
        dip.cues[0].effects = vec![serde_json::from_value(json!({
            "shape": {"Wave": "Sine"}, "attributes": ["Dimmer"], "members": ["1"],
            "blend": "Multiply", "params": {"size": 0.5, "bpm": 0.0, "mode": "Absolute"}}))
        .unwrap()];
        e.add_playback(dip);
        e.set_playback_legend(2, "Puls", None, None).unwrap();
        e
    }

    #[test]
    fn fx_110_a_strip_says_when_it_dips_and_that_it_holds_one() {
        let mut e = with_dip();
        let stored = serde_json::to_value(stored_infos(&e)).unwrap();
        assert_eq!(stored[0]["holds_dip"], json!(false));
        assert_eq!(stored[1]["holds_dip"], json!(true));
        let mut published = Published::new(&e, &[], &show_state());
        let mut dips = |e: &Engine| -> Vec<(u64, bool)> {
            (published.diff(e, &[], &show_state()).iter())
                .map(|m| parse(m))
                .filter(|m| m["type"] == "playback")
                .map(|m| (m["id"].as_u64().unwrap(), m["dips"].as_bool().unwrap()))
                .collect()
        };
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.set_fader(2, 0.5, 0.0).unwrap();
        e.tick(0.0);
        assert_eq!(dips(&e), [(1, false), (2, true)]);
        e.release_playback(2, 0.0).unwrap();
        e.tick(0.025);
        assert_eq!(dips(&e), [(2, true)], "while it fades out");
        e.tick(1.0);
        assert_eq!(dips(&e), [], "nothing to send meanwhile");
        e.tick(3.0);
        assert_eq!(dips(&e), [(2, false)]);
    }

    #[test]
    fn fx_110_why_names_the_dip() {
        let mut e = with_dip();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.set_fader(2, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let v = parse(&why(&e, 1).unwrap());
        let dimmer = &v["attributes"][0];
        assert_eq!(dimmer["value"], json!(0.5));
        let modifiers = dimmer["modifiers"].as_array().unwrap();
        let dip = json!({"kind": "dip", "playback": 2, "legend": "Puls", "factor": 0.5});
        assert!(modifiers.contains(&dip), "{modifiers:?}");
    }

    #[test]
    fn fx_75_the_entries_carry_steps_and_recording() {
        let mut e = engine();
        let entry: cmdmx_core::effect::Entry = serde_json::from_value(json!({
            "shape": "Steps", "attributes": ["Dimmer"],
            "steps": [{"fade": 0.0, "values": {"Dimmer": 0.25}},
                      {"time": 3, "ease": "Smooth", "values": {"Dimmer": 0.75}}],
        }))
        .unwrap();
        e.add_palette(cmdmx_core::palette::Palette {
            id: 40,
            number: 4,
            window: cmdmx_core::palette::Window::Beams,
            handle: 4,
            legend: String::new(),
            icon: None,
            global: Default::default(),
            shared: Default::default(),
            shared_cells: Default::default(),
            fixtures: Default::default(),
            effects: vec![entry],
        })
        .unwrap();
        e.select_fixture(1).unwrap();
        let cmd = parse_command(r#"{"v":1,"cmd":"effect.apply","palette":4}"#).unwrap();
        crate::apply(&mut e, cmd, 0.0).unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        let x = &view["effects"][0];
        assert_eq!(x["shape"], json!("Steps"));
        assert_eq!(x["recording"], json!(false));
        assert_eq!(
            x["steps"],
            json!([{"time": 1, "fade": 0.0, "ease": "Linear", "values": {"Dimmer": 0.25}},
                   {"time": 3, "fade": 1.0, "ease": "Smooth", "values": {"Dimmer": 0.75}}])
        );
    }

    // ---- SPR-01: spreads over IPC (FX-81) ------------------------------------------------------

    #[test]
    fn fx_81_effect_set_takes_size_to_speed_to_and_named_beats() {
        use cmdmx_core::effect::{Beats, EffectSet};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let set = |s| Command::EffectSet(s);
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"size_to","value":0.25}"#),
            set(EffectSet::SizeTo(0.25))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"speed_to","value":2}"#),
            set(EffectSet::SpeedTo(2.0))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"beats","value":4}"#),
            set(EffectSet::Beats(Beats::Count(4.0)))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"beats","value":"Spread"}"#),
            set(EffectSet::Beats(Beats::Spread))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"beats","value":"Steps"}"#),
            set(EffectSet::Beats(Beats::Steps))
        );
        for bad in [
            r#"{"v":1,"cmd":"effect.set","param":"beats","value":"Sideways"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size_to","value":"half"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"speed_to"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fx_81_the_entries_carry_size_to_speed_to_and_beats() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        let run = |e: &mut Engine, json: &str| {
            crate::apply(e, parse_command(json).unwrap(), 0.0).unwrap();
        };
        run(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"}}"#,
        );
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        let p = &view["effects"][0]["params"];
        assert_eq!(p["beats"], json!(1.0));
        assert!(p.get("size_to").is_none(), "100 % is left out: {p}");
        for json in [
            r#"{"v":1,"cmd":"effect.set","param":"size_to","value":0.25}"#,
            r#"{"v":1,"cmd":"effect.set","param":"speed_to","value":2}"#,
            r#"{"v":1,"cmd":"effect.set","param":"spread","value":360}"#,
            r#"{"v":1,"cmd":"effect.set","param":"beats","value":"Spread"}"#,
        ] {
            run(&mut e, json);
        }
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        let p = &view["effects"][0]["params"];
        assert_eq!(p["size_to"], json!(0.25));
        assert_eq!(p["speed_to"], json!(2.0));
        assert_eq!(p["beats"], json!("Spread"));
        let bad = parse_command(r#"{"v":1,"cmd":"effect.set","param":"size_to","value":3}"#);
        assert!(crate::apply(&mut e, bad.unwrap(), 0.0).is_err());
    }

    // ---- PIX-02: pixel effects over IPC (FX-90, PLN-27) ----------------------------------------
    //
    // API under test: `effect.set` params `source` (a MapSource name → `EffectSet::Shape(Map)`),
    // `angle`, `zoom`, `centre` ([u, v]), `repeat`, `output`, `text`, `image`;
    // `Command::ImageImport { path: String }`, `ImageRename { id, name }`, `ImageRemove { id }`
    // (`image.import {path}`, `image.rename {id, name}`, `image.remove {id}`, class edit);
    // `patch.place` takes `cell_pitch`. The programmer's entries carry `map` (a Map entry only:
    // source, output, angle, zoom, centre, repeat, colours, crossfade, text, image) and `unplaced`;
    // the catalogue's `shapes.map` lists the six sources and the pixel looks have group "Pixel";
    // the snapshot and an `images` delta carry `images` [{id, name, width, height, thumbnail}],
    // `thumbnail` the base64 of a PNG of the image fitted into 64 × 64, never the pixels.

    fn image_fixture(name: &str) -> String {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/images")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    fn run_json(e: &mut Engine, json: &str) -> Result<(), CoreError> {
        crate::apply(
            e,
            parse_command(json).unwrap_or_else(|m| panic!("{json}: {m}")),
            0.0,
        )
    }

    /// Standard base64 back to bytes (test only).
    fn unbase64(s: &str) -> Vec<u8> {
        let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut bits = 0u32;
        let mut n = 0;
        let mut out = Vec::new();
        for c in s.bytes().filter(|&c| c != b'=') {
            let v = table.iter().position(|&t| t == c).unwrap() as u32;
            bits = (bits << 6) | v;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((bits >> n) as u8);
            }
        }
        out
    }

    #[test]
    fn fx_90_effect_set_takes_the_map_keys() {
        use cmdmx_core::effect::{EffectSet, MapOutput, MapSource, Shape};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let set = |s| Command::EffectSet(s);
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"angle","value":90}"#),
            set(EffectSet::Angle(90.0))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"zoom","value":2.5}"#),
            set(EffectSet::Zoom(2.5))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"centre","value":[0.25,0.75]}"#),
            set(EffectSet::Centre([0.25, 0.75]))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"repeat","value":3}"#),
            set(EffectSet::Repeat(3))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"output","value":"Both"}"#),
            set(EffectSet::Output(MapOutput::Both))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"text","value":"Hi"}"#),
            set(EffectSet::Text("Hi".into()))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"image","value":4}"#),
            set(EffectSet::Image(4))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"source","value":"Radial"}"#),
            set(EffectSet::Shape(Shape::Map(MapSource::Radial)))
        );
        for bad in [
            r#"{"v":1,"cmd":"effect.set","param":"angle","value":"left"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"centre","value":[0.5]}"#,
            r#"{"v":1,"cmd":"effect.set","param":"repeat","value":300}"#,
            r#"{"v":1,"cmd":"effect.set","param":"output","value":"Pan"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"source","value":"Wobble"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"text","value":7}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fx_90_the_entries_carry_the_map_and_unplaced() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Wave":"Sine"}}"#,
        )
        .unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert!(view["effects"][0].get("map").is_none(), "a wave has no map");
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"effect.apply","shape":{"Map":"Linear"}}"#,
        )
        .unwrap();
        for json in [
            r#"{"v":1,"cmd":"effect.set","param":"angle","value":90}"#,
            r#"{"v":1,"cmd":"effect.set","param":"repeat","value":2}"#,
            r#"{"v":1,"cmd":"effect.set","param":"text","value":"HI"}"#,
        ] {
            run_json(&mut e, json).unwrap();
        }
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        let x = &view["effects"][0];
        assert_eq!(x["shape"], json!({"Map": "Linear"}));
        assert_eq!(x["unplaced"], json!(1), "fixture 1 has no place");
        let m = &x["map"];
        assert_eq!(m["source"], json!("Linear"));
        assert_eq!(m["output"], json!("Dimmer"), "a dimmer has no colour");
        assert_eq!(m["angle"], json!(90.0));
        assert_eq!(m["zoom"], json!(1.0));
        assert_eq!(m["centre"], json!([0.5, 0.5]));
        assert_eq!(m["repeat"], json!(2));
        assert_eq!(m["colours"].as_array().unwrap().len(), 2);
        assert_eq!(m["crossfade"], json!(0.0));
        assert_eq!(m["text"], json!("HI"));
        assert_eq!(m["image"], Value::Null);
        assert!(run_json(
            &mut e,
            r#"{"v":1,"cmd":"effect.set","param":"zoom","value":50}"#
        )
        .is_err());
    }

    #[test]
    fn fx_90_the_catalogue_lists_the_sources_and_the_pixel_looks() {
        let v = snapshot_of(&engine());
        let c = &v["effect_catalogue"];
        assert_eq!(
            c["shapes"]["map"],
            json!([{"Map":"Linear"},{"Map":"Radial"},{"Map":"Sweep"},{"Map":"Noise"},
                   {"Map":"Text"},{"Map":"Image"}])
        );
        let looks = c["looks"].as_array().unwrap();
        let pixel: Vec<&str> = (looks.iter())
            .filter(|l| l["group"] == json!("Pixel"))
            .map(|l| l["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            pixel,
            ["Rainbow wipe", "Ripple", "Radar", "Plasma", "Split"]
        );
        let wipe = looks
            .iter()
            .find(|l| l["name"] == json!("Rainbow wipe"))
            .unwrap();
        assert_eq!(wipe["shape"], json!({"Map": "Linear"}));
        assert_eq!(looks[0]["group"], json!("I"), "the others keep their group");
    }

    #[test]
    fn fx_90_the_snapshot_and_a_delta_carry_the_images_with_a_thumbnail() {
        let mut e = engine();
        assert_eq!(snapshot_of(&e)["images"], json!([]));
        let mut published = Published::new(&e, &[], &show_state());
        let id = e
            .image_import("Wide", 128, 64, &[200u8; 128 * 64 * 3])
            .unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        let images = deltas(&d, "images");
        assert_eq!(images.len(), 1, "{d:?}");
        let v = snapshot_of(&e);
        assert_eq!(images[0]["images"], v["images"]);
        let i = &v["images"][0];
        assert_eq!(
            (
                i["id"].clone(),
                i["name"].clone(),
                i["width"].clone(),
                i["height"].clone()
            ),
            (json!(id), json!("Wide"), json!(128), json!(64))
        );
        assert!(i.get("pixels").is_none(), "never the pixels");
        let png = unbase64(i["thumbnail"].as_str().unwrap());
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let (w, h) = (
            u32::from_be_bytes(png[16..20].try_into().unwrap()),
            u32::from_be_bytes(png[20..24].try_into().unwrap()),
        );
        assert_eq!((w, h), (64, 32), "fitted into 64 × 64");
        e.tick(0.05);
        assert!(deltas(&published.diff(&e, &[], &show_state()), "images").is_empty());
        e.image_rename(id, "Wider").unwrap();
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "images")[0]["images"][0]["name"], json!("Wider"));
    }

    #[test]
    fn fx_90_image_import_reads_png_and_jpeg() {
        let mut e = engine();
        let import = |e: &mut Engine, file: &str| {
            let json = json!({"v": 1, "cmd": "image.import", "path": image_fixture(file)});
            run_json(e, &json.to_string())
        };
        import(&mut e, "red-blue.png").unwrap();
        let i = &e.images()[0];
        assert_eq!((i.name.as_str(), i.width, i.height), ("red-blue", 2, 1));
        assert_eq!(&i.pixels[..], &[255, 0, 0, 0, 0, 255]);
        import(&mut e, "wide-green.png").unwrap();
        let i = &e.images()[1];
        assert_eq!(
            (i.width, i.height),
            (256, 128),
            "scaled down with its aspect"
        );
        assert!(i.pixels.chunks(3).all(|p| p == [0, 255, 0]));
        import(&mut e, "red-blue.jpg").unwrap();
        let i = &e.images()[2];
        assert_eq!((i.width, i.height), (16, 8));
        let (left, right) = (&i.pixels[..3], &i.pixels[15 * 3..16 * 3]);
        assert!(left[0] > 200 && left[2] < 60, "left is red: {left:?}");
        assert!(right[2] > 200 && right[0] < 60, "right is blue: {right:?}");
    }

    #[test]
    fn fx_90_image_import_refuses_a_large_or_unreadable_file_and_changes_nothing() {
        let mut e = engine();
        let dir = std::env::temp_dir().join(format!("cmdmx-fx90-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.png");
        std::fs::write(&big, vec![0u8; 4 * 1024 * 1024 + 1]).unwrap();
        for path in [
            big.to_string_lossy().into_owned(),
            image_fixture("not-an-image.png"),
            image_fixture("missing.png"),
        ] {
            let json = json!({"v": 1, "cmd": "image.import", "path": path});
            assert!(run_json(&mut e, &json.to_string()).is_err(), "{path}");
        }
        assert!(e.images().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fx_86_image_import_refuses_a_file_that_is_not_regular() {
        // FIX-24: a directory or a device is no image; /dev/zero must not be read forever.
        let mut e = engine();
        let dir = std::env::temp_dir().join(format!("cmdmx-fx86-{}.png", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for path in [dir.to_string_lossy().into_owned(), "/dev/zero".to_string()] {
            let json = json!({"v": 1, "cmd": "image.import", "path": path});
            assert!(run_json(&mut e, &json.to_string()).is_err(), "{path}");
        }
        assert!(e.images().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fx_90_image_rename_and_remove() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"image.import","path":"/tmp/a.png"}"#),
            Command::ImageImport {
                path: "/tmp/a.png".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"image.rename","id":3,"name":"Sea"}"#),
            Command::ImageRename {
                id: 3,
                name: "Sea".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"image.remove","id":3}"#),
            Command::ImageRemove { id: 3 }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"image.rename","id":3}"#).is_err());
        let mut e = engine();
        let id = e.image_import("a", 2, 1, &[0; 6]).unwrap();
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"image.rename","id":{id},"name":"b"}}"#),
        )
        .unwrap();
        assert_eq!(e.images()[0].name, "b");
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"image.remove","id":{id}}}"#),
        )
        .unwrap();
        assert!(e.images().is_empty());
    }

    #[test]
    fn pln_33_patch_place_takes_tilt_and_roll_and_the_snapshot_carries_them() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        match ok(r#"{"v":1,"cmd":"patch.place","ids":[1],"tilt":45,"roll":-10}"#) {
            Command::PatchPlace { edit, .. } => {
                assert_eq!((edit.tilt, edit.roll), (Some(45.0), Some(-10.0)));
            }
            other => panic!("{other:?}"),
        }
        match ok(r#"{"v":1,"cmd":"patch.place_each","places":[{"id":1,"x":1,"y":2,"tilt":30}]}"#) {
            Command::PatchPlaceEach { places } => assert_eq!(places[0].1.tilt, Some(30.0)),
            other => panic!("{other:?}"),
        }
        let mut e = engine();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"patch.place","ids":[1],"x":1,"tilt":45}"#,
        )
        .unwrap();
        let v = snapshot_of(&e);
        let f = (v["fixtures"].as_array().unwrap().iter())
            .find(|f| f["id"] == json!(1))
            .unwrap();
        assert_eq!(f["place"]["tilt"], json!(45.0), "{f}");
        assert!(f["place"].get("roll").is_none(), "left out at 0: {f}");
    }

    #[test]
    fn pln_27_patch_place_takes_cell_pitch_and_the_snapshot_carries_it() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        match ok(r#"{"v":1,"cmd":"patch.place","ids":[1],"cell_pitch":0.5}"#) {
            Command::PatchPlace { ids, edit } => {
                assert_eq!(ids, vec![1]);
                assert_eq!(edit.cell_pitch, Some(0.5));
                assert_eq!(edit.x, None);
            }
            other => panic!("{other:?}"),
        }
        let mut e = engine();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"patch.place","ids":[1],"x":1,"cell_pitch":0.5}"#,
        )
        .unwrap();
        let v = snapshot_of(&e);
        let f = (v["fixtures"].as_array().unwrap().iter())
            .find(|f| f["id"] == json!(1))
            .unwrap();
        assert_eq!(f["place"]["cell_pitch"], json!(0.5), "{f}");
        assert!(run_json(
            &mut e,
            r#"{"v":1,"cmd":"patch.place","ids":[1],"cell_pitch":9}"#
        )
        .is_err());
    }

    #[test]
    fn fx_72_effect_steps_takes_every_op() {
        use cmdmx_core::effect::{Ease, StepsOp};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let steps = |op, group| Command::EffectSteps { op, group };
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"add","group":"C"}"#),
            steps(StepsOp::Add, Some(AttributeGroup::C))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"finish"}"#),
            steps(StepsOp::Finish, None)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"update","index":2,"group":"P"}"#),
            steps(StepsOp::Update { index: 2 }, Some(AttributeGroup::P))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"insert","index":0}"#),
            steps(StepsOp::Insert { index: 0 }, None)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"remove","index":1}"#),
            steps(StepsOp::Remove { index: 1 }, None)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"move","index":0,"to":3}"#),
            steps(StepsOp::Move { index: 0, to: 3 }, None)
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.steps","op":"set","index":1,"fade":0.5,"ease":"Smooth"}"#),
            steps(
                StepsOp::Set {
                    index: 1,
                    time: None,
                    fade: Some(0.5),
                    ease: Some(Ease::Smooth)
                },
                None
            )
        );
        for bad in [
            r#"{"v":1,"cmd":"effect.steps"}"#,
            r#"{"v":1,"cmd":"effect.steps","op":"jump"}"#,
            r#"{"v":1,"cmd":"effect.steps","op":"move","index":0}"#,
            r#"{"v":1,"cmd":"effect.steps","op":"add","group":"Q"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
        // It runs on the engine: one step recorded from the programmer.
        let mut e = engine();
        e.set_programmer_value(1, "Dimmer", 0.5).unwrap();
        e.select_fixture(1).unwrap();
        crate::apply(
            &mut e,
            ok(r#"{"v":1,"cmd":"effect.steps","op":"add"}"#),
            0.0,
        )
        .unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"][0]["recording"], json!(true));
        assert_eq!(
            view["effects"][0]["steps"][0]["values"]["Dimmer"],
            json!(0.5)
        );
    }

    #[test]
    fn fx_75_the_catalogue_lists_steps_as_a_kind() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["effect_catalogue"]["shapes"]["steps"], json!(["Steps"]));
    }

    #[test]
    fn ipc_11_programmer_state_object() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["programmer"],
            json!({"selection":[1],"targets":[1],"active_group":"I",
                   "attribute_groups": no_values(true),
                   "wheels":[{"attribute":"Dimmer","value":0.0,"touched":false,"sixteen_bit":false,"palette":null}],
                   "in_programmer":[],"colour_model":"Hsi","contents":[],"colour":null,
                   "palettes":{"in_use":[],"relevant":[]},
                   "located":{},"highlight":false,"fan":null,"fan_curve":"Line",
                   "grid":null,"stage":null,"positions":[0],"position_count":1,
                   "effects":[],"effect_wheels":false,"runnable_looks":[1,2,3,4,5,15,16,17,18,19]})
        );
        e.turn_wheel("Dimmer", 255, Resolution::Normal).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["programmer"]["wheels"],
            json!([{"attribute":"Dimmer","value":1.0,"touched":true,"sixteen_bit":false,"palette":null}])
        );
        assert_eq!(v["programmer"]["in_programmer"], json!([1]));
        // IPC-21: programmer values per fixture.
        assert_eq!(
            v["programmer"]["contents"],
            json!([{"fixture":1,"values":{"Dimmer":1.0},"palettes":{},"fading":{}}])
        );
        assert_eq!(v["programmer"]["attribute_groups"][0]["has_values"], true);
    }

    #[test]
    fn ipc_12_programmer_and_groups_deltas_only_on_change() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        assert!(published.diff(&e, &[], &show_state()).is_empty());

        e.select_fixture(1).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        let p = parse(&d[0]);
        assert_eq!(p["v"], 1);
        assert_eq!(p["type"], "programmer");
        assert_eq!(p["selection"], json!([1]));
        assert_eq!(p["wheels"][0]["attribute"], "Dimmer");

        e.tick(0.05);
        assert!(
            published.diff(&e, &[], &show_state()).is_empty(),
            "no change, no delta"
        );

        e.record_group(4).unwrap();
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        assert_eq!(
            parse(&d[0]),
            json!({"v":1,"type":"groups","groups":[{"id":4,"fixtures":[1]}]})
        );
    }

    #[test]
    fn ipc_13_programmer_commands_parse() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.select","fixture":201}"#),
            Command::Select {
                fixture: 201,
                cell: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.select_group","group":3}"#),
            Command::SelectGroup { group: 3 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.step","direction":-1}"#),
            Command::Step { forward: false }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.step","direction":1}"#),
            Command::Step { forward: true }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.pattern","stages":2}"#),
            Command::Pattern { stages: 2 }
        );
        assert_eq!(ok(r#"{"v":1,"cmd":"programmer.all"}"#), Command::All);
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.deselect"}"#),
            Command::Deselect
        );
        assert_eq!(ok(r#"{"v":1,"cmd":"programmer.clear"}"#), Command::Clear);
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.attribute_group","group":"P"}"#),
            Command::AttributeGroup {
                group: AttributeGroup::P
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.attribute_group","group":"FX"}"#),
            Command::AttributeGroup {
                group: AttributeGroup::Fx
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":-3,"resolution":"Fine"}"#
            ),
            Command::Wheel {
                attribute: "Pan".into(),
                steps: -3,
                resolution: Resolution::Fine
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":2}"#),
            Command::Wheel {
                attribute: "Pan".into(),
                steps: 2,
                resolution: Resolution::Normal
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.command","tokens":["201","Thro","205","Enter"]}"#),
            Command::Line {
                tokens: vec!["201".into(), "Thro".into(), "205".into(), "Enter".into()]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.record","group":3}"#),
            Command::RecordGroup {
                group: 3,
                mode: None
            }
        );
    }

    #[test]
    fn prg_93_group_actions_parse() {
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.delete","group":5}"#),
            Command::DeleteGroup { groups: vec![5] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.copy","group":5,"to":9}"#),
            Command::CopyGroup {
                groups: vec![5],
                to: 9,
                layout: Layout::Retain
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.move","group":6,"to":12}"#),
            Command::MoveGroup {
                groups: vec![6],
                to: 12,
                layout: Layout::Retain,
                swap: false
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.legend","group":5,"legend":"Pars outside in"}"#),
            Command::GroupLegend {
                group: 5,
                legend: "Pars outside in".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.legend","group":5,"legend":""}"#),
            Command::GroupLegend {
                group: 5,
                legend: String::new()
            }
        );
    }

    #[test]
    fn prg_93_missing_or_ill_typed_group_fields_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"group.delete"}"#,
            r#"{"v":1,"cmd":"group.delete","group":"5"}"#,
            r#"{"v":1,"cmd":"group.delete","group":-1}"#,
            r#"{"v":1,"cmd":"group.copy","group":5}"#,
            r#"{"v":1,"cmd":"group.copy","to":9}"#,
            r#"{"v":1,"cmd":"group.copy","group":5,"to":1.5}"#,
            r#"{"v":1,"cmd":"group.move","group":6}"#,
            r#"{"v":1,"cmd":"group.move","group":6,"to":"12"}"#,
            r#"{"v":1,"cmd":"group.legend","group":5}"#,
            r#"{"v":1,"cmd":"group.legend","legend":"x"}"#,
            r#"{"v":1,"cmd":"group.legend","group":5,"legend":3}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn prg_92_legend_in_snapshot_and_delta_absent_when_empty() {
        let mut e = cell_engine();
        e.select_fixture(1).unwrap();
        e.record_group(3).unwrap();
        let mut published = Published::new(&e, &[], &show_state());
        assert_eq!(
            cell_snapshot(&e)["groups"],
            json!([{"id":3,"fixtures":[1]}])
        );

        // A change of the legend alone sends the delta.
        e.set_group_legend(3, "Pars").unwrap();
        let named = json!([{"id":3,"fixtures":[1],"legend":"Pars"}]);
        let d = published.diff(&e, &[], &show_state());
        let delta = d.iter().map(|m| parse(m)).find(|m| m["type"] == "groups");
        assert_eq!(delta.unwrap()["groups"], named);
        assert_eq!(cell_snapshot(&e)["groups"], named);
        assert!(published.diff(&e, &[], &show_state()).is_empty());

        e.set_group_legend(3, "").unwrap();
        let d = published.diff(&e, &[], &show_state());
        let delta = d.iter().map(|m| parse(m)).find(|m| m["type"] == "groups");
        assert_eq!(delta.unwrap()["groups"], json!([{"id":3,"fixtures":[1]}]));
    }

    #[test]
    fn ipc_18_colour_model_command_parses() {
        for (name, model) in [
            ("Hsi", ColourModel::Hsi),
            ("Rgb", ColourModel::Rgb),
            ("Cmy", ColourModel::Cmy),
        ] {
            assert_eq!(
                parse_command(&format!(
                    r#"{{"v":1,"cmd":"programmer.colour_model","model":"{name}"}}"#
                )),
                Ok(Command::ColourModel { model })
            );
        }
        for bad in [
            r#"{"v":1,"cmd":"programmer.colour_model"}"#,
            r#"{"v":1,"cmd":"programmer.colour_model","model":"Lab"}"#,
            r#"{"v":1,"cmd":"programmer.colour_model","model":2}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_23_colour_command_parses_and_checks_its_range() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"programmer.colour","hue":0.66,"saturation":1.0}"#),
            Ok(Command::Colour {
                hue: 0.66,
                saturation: 1.0
            })
        );
        for bad in [
            r#"{"v":1,"cmd":"programmer.colour","hue":0.66}"#,
            r#"{"v":1,"cmd":"programmer.colour","saturation":1.0}"#,
            r#"{"v":1,"cmd":"programmer.colour","hue":1.2,"saturation":1.0}"#,
            r#"{"v":1,"cmd":"programmer.colour","hue":0.5,"saturation":-0.1}"#,
            r#"{"v":1,"cmd":"programmer.colour","hue":"red","saturation":1.0}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_18_colour_model_change_is_a_programmer_delta() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
        e.set_colour_model(ColourModel::Cmy);
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        let p = parse(&d[0]);
        assert_eq!(p["type"], "programmer");
        assert_eq!(p["colour_model"], "Cmy");
    }

    /// A library over the LIB-09 church files with its own empty user folder.
    fn library(test: &str) -> std::sync::RwLock<Option<crate::library::Library>> {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/qlcplus");
        let user = std::env::temp_dir().join(format!("cmdmx-ipc-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        std::sync::RwLock::new(Some(crate::library::Library::load(Some(&dir), &user).0))
    }

    fn ask(lib: &std::sync::RwLock<Option<crate::library::Library>>, text: &str) -> Value {
        match parse_command(text).unwrap() {
            Command::Library(req) => parse(&answer_library(lib, req)),
            other => panic!("expected a library request, got {other:?}"),
        }
    }

    #[test]
    fn lib_40_the_replies_name_the_dimmer_builtin() {
        let lib = library("dimmer");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.search","query":"generic dimmer"}"#,
        );
        assert_eq!(
            v,
            json!({"v":1,"type":"library.results","items":[{"manufacturer":"Generic",
                   "model":"Dimmer","modes":["1 channel","2 channel 16-bit"],"source":"builtin"}]})
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.models","manufacturer":"Generic"}"#,
        );
        assert_eq!(v["items"][0]["source"], "builtin");
        assert_eq!(v["items"][0]["modes"][1]["channels"], 2);
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.profile","manufacturer":"Generic","model":"Dimmer"}"#,
        );
        assert_eq!(v["profile"]["source"], "builtin");
        assert_eq!(v["profile"]["modes"][1]["footprint"], 2);
    }

    #[test]
    fn lib_14_search_answers_the_asking_client() {
        let lib = library("search");
        let v = ask(&lib, r#"{"v":1,"cmd":"library.search","query":"shehds"}"#);
        assert_eq!(
            v,
            json!({"v":1,"type":"library.results","items":[{"manufacturer":"Shehds",
                   "model":"LED Beam+Wash 19x15W RGBW Zoom Lighting",
                   "modes":["16 Channel","24 Channel"],"source":"qlcplus"}]})
        );
        let loading = std::sync::RwLock::new(None);
        let v = ask(&loading, r#"{"v":1,"cmd":"library.search","query":"x"}"#);
        assert_eq!(v["type"], "error");
        assert!(v["message"].as_str().unwrap().contains("loading"), "{v}");
    }

    #[test]
    fn ipc_35_manufacturers_answer_the_asking_client() {
        let lib = library("manufacturers");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.manufacturers","query":"par"}"#,
        );
        assert_eq!(
            v,
            json!({"v":1,"type":"library.manufacturers","query":"par","items":[
                {"name":"Pro-Lights","models":1},{"name":"Showtec","models":1}]})
        );
        let v = ask(&lib, r#"{"v":1,"cmd":"library.manufacturers"}"#);
        assert_eq!(v["type"], "library.manufacturers");
        assert_eq!(v["query"], Value::Null);
        assert_eq!(v["items"].as_array().unwrap().len(), 4);
        let loading = std::sync::RwLock::new(None);
        let v = ask(&loading, r#"{"v":1,"cmd":"library.manufacturers"}"#);
        assert_eq!(v["type"], "error");
        assert!(v["message"].as_str().unwrap().contains("loading"), "{v}");
    }

    #[test]
    fn ipc_36_models_answer_the_asking_client_and_echo_the_request() {
        let lib = library("models");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.models","manufacturer":"Shehds","query":"19x15"}"#,
        );
        assert_eq!(
            v,
            json!({"v":1,"type":"library.models","manufacturer":"Shehds","query":"19x15",
                   "items":[{"manufacturer":"Shehds","model":"LED Beam+Wash 19x15W RGBW Zoom Lighting",
                             "modes":[{"name":"16 Channel","channels":16},{"name":"24 Channel","channels":24}],
                             "source":"qlcplus"}],
                   "truncated":false})
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.models","manufacturer":"Showtec"}"#,
        );
        assert_eq!(v["query"], Value::Null);
        assert_eq!(
            v["items"][0]["modes"],
            json!([{"name":"6 Channel","channels":6}])
        );
        let v = ask(&lib, r#"{"v":1,"cmd":"library.models","query":"par"}"#);
        assert_eq!(v["manufacturer"], Value::Null);
        assert_eq!(v["items"].as_array().unwrap().len(), 2);
        assert_eq!(v["truncated"], false);
        let loading = std::sync::RwLock::new(None);
        let v = ask(&loading, r#"{"v":1,"cmd":"library.models","query":"x"}"#);
        assert!(v["message"].as_str().unwrap().contains("loading"), "{v}");
    }

    #[test]
    fn ipc_36_models_without_manufacturer_or_query_is_an_error() {
        for bad in [
            r#"{"v":1,"cmd":"library.models"}"#,
            r#"{"v":1,"cmd":"library.models","manufacturer":3}"#,
            r#"{"v":1,"cmd":"library.manufacturers","query":3}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lib_14_report_profile_and_saves() {
        let lib = library("saves");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.import_report","manufacturer":"Showtec","model":"LED Par 56"}"#,
        );
        assert_eq!(v["type"], "library.import_report");
        assert_eq!(v["report"]["channels"].as_array().unwrap().len(), 6);
        assert_eq!(v["report"]["channels"][5]["source_name"], "Mode");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.profile","manufacturer":"Showtec","model":"LED Par 56"}"#,
        );
        assert_eq!(v["type"], "library.profile");
        assert_eq!(v["profile"]["modes"][0]["name"], "6 Channel");
        let mut profile = v["profile"].clone();
        profile["model"] = json!("LED Par 56 (church)");
        let v = ask(
            &lib,
            &json!({"v":1,"cmd":"library.save_profile","profile":profile}).to_string(),
        );
        assert_eq!(
            v,
            json!({"v":1,"type":"library.saved","manufacturer":"Showtec","model":"LED Par 56 (church)"})
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.save_channel_list","manufacturer":"U'King","model":"RGBL Par","mode":"4 Channel","channels":["Red","Green","Blue","Lime"]}"#,
        );
        assert_eq!(
            v,
            json!({"v":1,"type":"library.saved","manufacturer":"U'King","model":"RGBL Par"})
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.profile","manufacturer":"Nope","model":"Nope"}"#,
        );
        assert_eq!(v["type"], "error");
    }

    fn gdtf_file(name: &str) -> String {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/gdtf")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn ipc_45_import_gdtf_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"library.import_gdtf","path":"/tmp/a.gdtf"}"#).unwrap(),
            Command::Library(LibraryRequest::ImportGdtf {
                path: "/tmp/a.gdtf".into()
            })
        );
        assert!(parse_command(r#"{"v":1,"cmd":"library.import_gdtf"}"#).is_err());
    }

    #[test]
    fn lnk_11_import_gdtf_takes_a_path_or_data_never_both() {
        let data = data_encoding::BASE64.encode(b"PK-not-really");
        assert_eq!(
            parse_command(
                &json!({"v":1,"cmd":"library.import_gdtf","name":"Robe@Robin Esprite.gdtf","data":data})
                    .to_string()
            )
            .unwrap(),
            Command::Library(LibraryRequest::ImportGdtfData {
                name: "Robe@Robin Esprite.gdtf".into(),
                data: b"PK-not-really".to_vec(),
            })
        );
        for bad in [
            json!({"v":1,"cmd":"library.import_gdtf","name":"a.gdtf","data":data,"path":"/tmp/a.gdtf"}),
            json!({"v":1,"cmd":"library.import_gdtf","data":data}),
            json!({"v":1,"cmd":"library.import_gdtf","name":"","data":data}),
            json!({"v":1,"cmd":"library.import_gdtf","name":"a.gdtf","data":"not base64!"}),
            json!({"v":1,"cmd":"library.import_gdtf","name":"a.gdtf","data":3}),
        ] {
            assert!(parse_command(&bad.to_string()).is_err(), "{bad}");
        }
    }

    #[test]
    fn lnk_11_data_over_30_mb_is_refused() {
        const MB30: usize = 30 * 1024 * 1024;
        let ok = data_encoding::BASE64.encode(&vec![0u8; MB30]);
        let cmd = json!({"v":1,"cmd":"library.import_gdtf","name":"a.gdtf","data":ok}).to_string();
        assert!(parse_command(&cmd).is_ok());
        let big = data_encoding::BASE64.encode(&vec![0u8; MB30 + 1]);
        let cmd = json!({"v":1,"cmd":"library.import_gdtf","name":"a.gdtf","data":big}).to_string();
        let e = parse_command(&cmd).unwrap_err();
        assert!(e.contains("30 MB"), "{e}");
    }

    #[test]
    fn lnk_11_data_imports_as_a_path_does() {
        let lib = library("gdtf-data");
        let data = data_encoding::BASE64
            .encode(&std::fs::read(gdtf_file("Generic@RGBW8@test.gdtf")).unwrap());
        let v = ask(
            &lib,
            &json!({"v":1,"cmd":"library.import_gdtf","name":"Generic@RGBW8@test.gdtf","data":data})
                .to_string(),
        );
        assert_eq!(v["type"], "library.imported", "{v}");
        assert_eq!(v["manufacturer"], "Generic");
        assert_eq!(v["model"], "Generic RGBW 8-bit");
        assert_eq!(v["replaced"], false);
        let p = ask(
            &lib,
            r#"{"v":1,"cmd":"library.profile","manufacturer":"Generic","model":"Generic RGBW 8-bit"}"#,
        );
        assert_eq!(p["profile"]["source"], "gdtf:Generic@RGBW8@test.gdtf");
        // A broken file names itself, as with a path.
        let v = ask(
            &lib,
            &json!({"v":1,"cmd":"library.import_gdtf","name":"not a zip.gdtf",
                    "data":data_encoding::BASE64.encode(b"hello")})
            .to_string(),
        );
        assert_eq!(v["type"], "error", "{v}");
        assert!(
            v["message"].as_str().unwrap().contains("not a zip.gdtf"),
            "{v}"
        );
    }

    #[test]
    fn lnk_05_the_assistant_may_not_send_link_commands() {
        for cmd in ["link.set", "link.off", "link.anything_later"] {
            assert_eq!(assistant_refusal(cmd), Some(CANNOT), "{cmd}");
        }
    }

    #[test]
    fn lib_34_ipc_45_a_gdtf_file_becomes_a_user_profile_and_a_second_import_replaces_it() {
        let lib = library("gdtf");
        let req = json!({"v":1,"cmd":"library.import_gdtf",
                         "path":gdtf_file("Generic@RGBW8@test.gdtf")})
        .to_string();
        let v = ask(&lib, &req);
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "library.imported", "{v}");
        assert_eq!(v["manufacturer"], "Generic");
        assert_eq!(v["model"], "Generic RGBW 8-bit");
        assert_eq!(v["modes"], json!([{"name":"Default","channels":4}]));
        assert_eq!(v["replaced"], false);
        assert!(!v["report"]["channels"].as_array().unwrap().is_empty());
        assert_eq!(v["report"]["channels"][0]["mode"], "Default");
        assert!(v["report"]["warnings"].is_array());
        let found = ask(
            &lib,
            r#"{"v":1,"cmd":"library.models","manufacturer":"Generic"}"#,
        );
        assert_eq!(found["items"][1]["source"], "user");
        let p = ask(
            &lib,
            r#"{"v":1,"cmd":"library.profile","manufacturer":"Generic","model":"Generic RGBW 8-bit"}"#,
        );
        assert_eq!(p["profile"]["source"], "gdtf:Generic@RGBW8@test.gdtf");
        let v = ask(&lib, &req);
        assert_eq!(v["type"], "library.imported", "{v}");
        assert_eq!(v["replaced"], true);
    }

    #[test]
    fn ipc_76_library_gdtf_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"library.gdtf","profile":"Generic/Generic RGBW 8-bit"}"#)
                .unwrap(),
            Command::LibraryGdtf {
                profile: "Generic/Generic RGBW 8-bit".into()
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"library.gdtf"}"#).is_err());
        assert!(parse_command(r#"{"v":1,"cmd":"library.gdtf","profile":3}"#).is_err());
    }

    /// IPC-76: the reply for a key, given the show's copy of that profile (`None`: not in the show).
    #[test]
    fn ipc_76_a_match_no_file_a_profile_not_in_the_show_and_a_mismatch_after_a_reimport() {
        const KEY: &str = "Generic/Generic RGBW 8-bit";
        let lib = library("gdtf-76");
        // No file: nothing imported yet.
        let (import, _) = crate::library::read_gdtf(&gdtf_file("Generic@RGBW8@test.gdtf")).unwrap();
        let copy = import.profile.clone();
        assert_eq!(
            parse(&library_gdtf(&lib, KEY, Some(&copy))),
            json!({"v":1,"type":"library.gdtf","profile":KEY,"path":null})
        );
        // A match: imported, and the show holds the profile as imported.
        let imported = ask(
            &lib,
            &json!({"v":1,"cmd":"library.import_gdtf",
                    "path":gdtf_file("Generic@RGBW8@test.gdtf")})
            .to_string(),
        );
        assert_eq!(imported["type"], "library.imported", "{imported}");
        let v = parse(&library_gdtf(&lib, KEY, Some(&copy)));
        assert_eq!(v["type"], "library.gdtf");
        assert_eq!(v["profile"], KEY);
        let path = std::path::PathBuf::from(v["path"].as_str().unwrap());
        assert!(path.is_absolute(), "{path:?}");
        assert!(
            path.ends_with("Generic - Generic RGBW 8-bit.gdtf"),
            "{path:?}"
        );
        assert_eq!(
            std::fs::read(&path).unwrap(),
            std::fs::read(gdtf_file("Generic@RGBW8@test.gdtf")).unwrap()
        );
        // Not in the show.
        assert_eq!(parse(&library_gdtf(&lib, KEY, None))["path"], Value::Null);
        // A mismatch: the show's copy differs from what the kept file imports to.
        let mut other = copy.clone();
        other.modes[0].name = "Other".into();
        assert_eq!(
            parse(&library_gdtf(&lib, KEY, Some(&other)))["path"],
            Value::Null
        );
        // A library still loading also answers `null`, never an error.
        let loading = std::sync::RwLock::new(None);
        assert_eq!(
            parse(&library_gdtf(&loading, KEY, Some(&copy)))["path"],
            Value::Null
        );
    }

    #[test]
    fn ipc_45_missing_too_big_or_broken_files_are_errors_and_save_nothing() {
        let lib = library("gdtf-bad");
        let dir = std::env::temp_dir().join(format!("cmdmx-gdtf-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let not_zip = dir.join("not a zip.gdtf");
        std::fs::write(&not_zip, b"hello").unwrap();
        // Sparse: one byte over 100 MB costs no disk.
        let big = dir.join("big.gdtf");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(100 * 1024 * 1024 + 1)
            .unwrap();
        let before = ask(&lib, r#"{"v":1,"cmd":"library.search","query":""}"#);
        for (path, says) in [
            (dir.join("missing.gdtf"), "missing.gdtf"),
            (not_zip, "not a zip.gdtf"),
            (big, "100 MB"),
        ] {
            let v = ask(
                &lib,
                &json!({"v":1,"cmd":"library.import_gdtf","path":path}).to_string(),
            );
            assert_eq!(v["type"], "error", "{v}");
            let text = v["message"].as_str().unwrap();
            assert!(text.contains(says), "{text}");
        }
        let after = ask(&lib, r#"{"v":1,"cmd":"library.search","query":""}"#);
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ipc_62_patch_add_takes_auto_groups_and_it_defaults_to_off() {
        let add = |extra: &str| {
            parse_command(&format!(
                r#"{{"v":1,"cmd":"patch.add","profile":"rgbw","mode":"default","count":2,"universe":1{extra}}}"#
            ))
        };
        assert!(matches!(
            add(r#","auto_groups":true"#),
            Ok(Command::PatchAdd {
                auto_groups: true,
                ..
            })
        ));
        assert!(matches!(
            add(""),
            Ok(Command::PatchAdd {
                auto_groups: false,
                ..
            })
        ));
        assert!(add(r#","auto_groups":"yes""#).is_err());
    }

    #[test]
    fn ipc_62_update_profile_fetches_the_library_copy_outside_the_tick() {
        let lib = library("update");
        let cmd =
            parse_command(r#"{"v":1,"cmd":"patch.update_profile","profile":"Showtec/LED Par 56"}"#)
                .unwrap();
        match attach_profile(&lib, cmd) {
            Command::PatchUpdateProfile {
                profile,
                library: Some(p),
            } => assert_eq!(
                (profile.as_str(), p.model.as_str()),
                ("Showtec/LED Par 56", "LED Par 56")
            ),
            other => panic!("expected the library copy attached, got {other:?}"),
        }
        let cmd =
            parse_command(r#"{"v":1,"cmd":"patch.update_profile","profile":"No/Such"}"#).unwrap();
        assert!(matches!(
            attach_profile(&lib, cmd),
            Command::PatchUpdateProfile { library: None, .. }
        ));
        assert!(parse_command(r#"{"v":1,"cmd":"patch.update_profile"}"#).is_err());
    }

    #[test]
    fn lib_41_lib_42_duplicate_then_delete_answer_the_asking_client() {
        let lib = library("dup-del");
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.duplicate_profile","manufacturer":"Showtec","model":"LED Par 56","new_model":"Kerk Par"}"#,
        );
        assert_eq!(
            (&v["type"], &v["manufacturer"], &v["model"]),
            (
                &json!("library.saved"),
                &json!("Showtec"),
                &json!("Kerk Par")
            )
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.delete_profile","manufacturer":"Showtec","model":"Kerk Par"}"#,
        );
        assert_eq!(
            (&v["type"], &v["manufacturer"], &v["model"]),
            (
                &json!("library.deleted"),
                &json!("Showtec"),
                &json!("Kerk Par")
            )
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.delete_profile","manufacturer":"Showtec","model":"LED Par 56"}"#,
        );
        assert_eq!(v["type"], "error");
        assert!(
            v["message"]
                .as_str()
                .unwrap()
                .contains("part of the library"),
            "{v}"
        );
        for bad in [
            r#"{"v":1,"cmd":"library.delete_profile","manufacturer":"Showtec"}"#,
            r#"{"v":1,"cmd":"library.duplicate_profile","manufacturer":"Showtec","model":"LED Par 56"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn lib_14_bad_library_requests_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"library.search"}"#,
            r#"{"v":1,"cmd":"library.import_report","manufacturer":"Showtec"}"#,
            r#"{"v":1,"cmd":"library.profile","model":"LED Par 56"}"#,
            r#"{"v":1,"cmd":"library.save_profile","profile":{"modes":"x"}}"#,
            r#"{"v":1,"cmd":"library.save_channel_list","manufacturer":"A","model":"B","mode":"C","channels":["Plasma"]}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_13_bad_programmer_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"programmer.select"}"#,
            r#"{"v":1,"cmd":"programmer.select","fixture":"201"}"#,
            r#"{"v":1,"cmd":"programmer.step","direction":2}"#,
            r#"{"v":1,"cmd":"programmer.pattern","stages":-1}"#,
            r#"{"v":1,"cmd":"programmer.attribute_group","group":"Q"}"#,
            r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":1.5}"#,
            r#"{"v":1,"cmd":"programmer.wheel","steps":1}"#,
            r#"{"v":1,"cmd":"programmer.wheel","attribute":"Pan","steps":1,"resolution":"Huge"}"#,
            r#"{"v":1,"cmd":"programmer.command","tokens":"201 Enter"}"#,
            r#"{"v":1,"cmd":"programmer.command","tokens":[201]}"#,
            r#"{"v":1,"cmd":"group.record"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_04_commands_parse_and_levels_are_clamped() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"fader.set","playback":2,"level":0.5}"#),
            Ok(Command::FaderSet {
                playback: 2,
                level: 0.5,
                cue: None
            })
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"fader.set","playback":1,"level":1.7}"#),
            Ok(Command::FaderSet {
                playback: 1,
                level: 1.0,
                cue: None
            })
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"grand_master.set","level":-1}"#),
            Ok(Command::GrandMasterSet { level: 0.0 })
        );
    }

    #[test]
    fn ipc_06_bad_input_is_an_error() {
        for bad in [
            "not json",
            r#"{"v":1,"cmd":"self.destruct"}"#,
            r#"{"v":1,"cmd":"fader.set","level":0.5}"#,
            r#"{"v":2,"cmd":"grand_master.set","level":0.5}"#,
            r#"{"cmd":"grand_master.set","level":0.5}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
        let v = parse(&error("boom"));
        assert_eq!(v, json!({"v":1,"type":"error","message":"boom"}));
        assert_eq!(parse(&warning("w", "t"))["type"], "warning");
    }

    #[test]
    fn ipc_49_a_notice_is_its_own_type() {
        assert_eq!(
            parse(&notice("Group 5 Pars outside in", "2026-11-02T10:00:00Z")),
            json!({"v":1,"type":"notice","at":"2026-11-02T10:00:00Z","message":"Group 5 Pars outside in"})
        );
    }

    #[test]
    fn ipc_51_warning_and_notice_carry_at_and_land_in_the_history() {
        let mut clients = Clients::default();
        let (tx, rx) = sync_channel(8);
        clients.add(tx, "snapshot");
        clients.warning("too hot");
        clients.notice("Group 5");
        assert_eq!(rx.try_recv().unwrap(), ["snapshot"]);
        let (w, n) = (
            parse(&rx.try_recv().unwrap()[0]),
            parse(&rx.try_recv().unwrap()[0]),
        );
        assert_eq!(
            (&w["type"], &w["message"]),
            (&json!("warning"), &json!("too hot"))
        );
        assert_eq!(
            (&n["type"], &n["message"]),
            (&json!("notice"), &json!("Group 5"))
        );
        let at = w["at"].as_str().unwrap();
        assert!(
            at.len() == 20 && at.ends_with('Z') && at.contains('T'),
            "{at}"
        );
        let history = serde_json::to_value(clients.messages()).unwrap();
        assert_eq!(
            history,
            json!([
                {"at": w["at"], "level": "warning", "message": "too hot"},
                {"at": n["at"], "level": "notice", "message": "Group 5"},
            ])
        );
    }

    #[test]
    fn ipc_51_the_history_keeps_the_last_200_oldest_first() {
        let mut clients = Clients::default();
        for i in 0..205 {
            clients.warning(&format!("w{i}"));
        }
        let texts: Vec<&str> = clients
            .messages()
            .iter()
            .map(|m| m.message.as_str())
            .collect();
        assert_eq!(texts.len(), 200);
        assert_eq!(texts.first(), Some(&"w5"));
        assert_eq!(texts.last(), Some(&"w204"));
    }

    #[test]
    fn ipc_51_a_new_clients_snapshot_holds_what_an_earlier_client_saw() {
        let mut clients = Clients::default();
        clients.warning("first");
        clients.notice("second");
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            clients.messages(),
            false,
            &serde_json::Value::Null,
            false,
        ));
        let m = v["messages"].as_array().unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(
            (&m[0]["level"], &m[0]["message"]),
            (&json!("warning"), &json!("first"))
        );
        assert_eq!(
            (&m[1]["level"], &m[1]["message"]),
            (&json!("notice"), &json!("second"))
        );
        assert!(m[0]["at"].as_str().unwrap().ends_with('Z'));
    }

    /// IPC-42: fixture 1 is the plain dimmer of [`engine`]; fixture 9 has a master Dimmer and
    /// two RGB cells.
    fn cell_engine() -> Engine {
        let mut e = engine();
        let cells = r#"{ "manufacturer": "T", "model": "Cells", "source": "channel-list", "modes": [ {
          "name": "8ch", "footprint": 8,
          "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ],
          "cells": [
            { "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] } },
            { "colour": { "system": "RGB", "components": [ { "channel": 5 }, { "channel": 6 }, { "channel": 7 } ] } } ] } ] }"#;
        e.add_profile("cells", Profile::from_json(cells).unwrap())
            .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 9,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "cells".into(),
            mode: None,
            universe: 1,
            address: 11,
        })
        .unwrap();
        e
    }

    fn cell_snapshot(e: &Engine) -> Value {
        parse(&snapshot(
            e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ))
    }

    #[test]
    fn ipc_42_cells_raise_the_protocol_to_v1() {
        assert_eq!(PROTOCOL, 1);
        assert_eq!(cell_snapshot(&engine())["v"], 1);
        assert_eq!(parse(&error("boom"))["v"], 1);
        assert_eq!(
            parse_command(r#"{"v":0,"cmd":"grand_master.set","level":0.5}"#),
            Err("protocol v0 not supported, this engine speaks v1".to_string())
        );
    }

    #[test]
    fn ipc_42_each_fixture_carries_its_cell_count() {
        let v = cell_snapshot(&cell_engine());
        assert_eq!(v["fixtures"][0]["id"], 1);
        assert_eq!(v["fixtures"][0]["cells"], 0);
        assert_eq!(v["fixtures"][1]["id"], 9);
        assert_eq!(v["fixtures"][1]["cells"], 2);
    }

    #[test]
    fn ipc_42_cell_attributes_map_the_cells_groups() {
        let v = cell_snapshot(&cell_engine());
        assert!(v["fixtures"][0].get("cell_attributes").is_none());
        assert_eq!(
            v["fixtures"][1]["cell_attributes"],
            json!({"Colour":"C","Dimmer":"I"})
        );
    }

    #[test]
    fn ipc_42_selection_targets_and_in_programmer_are_items() {
        use cmdmx_core::programmer::Item;
        let mut e = cell_engine();
        e.select_fixture(1).unwrap();
        e.select_item(Item::cell(9, 2)).unwrap();
        let p = &cell_snapshot(&e)["programmer"];
        assert_eq!(
            p["selection"],
            json!([1, "9.2"]),
            "a whole fixture stays an integer"
        );
        assert_eq!(p["targets"], json!([1, "9.2"]));
        e.next_fixture();
        e.next_fixture();
        assert_eq!(cell_snapshot(&e)["programmer"]["targets"], json!(["9.2"]));

        e.clear_selection();
        let tokens = ["9", ".", "2", "And", "1", "@", "50", "Enter"];
        e.execute_command(&tokens).unwrap();
        let p = &cell_snapshot(&e)["programmer"];
        assert_eq!(p["in_programmer"], json!([1, "9.2"]));
        let keyed: Vec<&Value> = (p["contents"].as_array().unwrap().iter())
            .map(|c| &c["fixture"])
            .collect();
        assert_eq!(keyed, [&json!(1), &json!("9.2")], "contents keyed by item");
    }

    #[test]
    fn ipc_42_located_keys_name_cells() {
        use cmdmx_core::programmer::Item;
        let mut e = cell_engine();
        e.select_item(Item::cell(9, 1)).unwrap();
        e.locate(&[AttributeGroup::C]).unwrap();
        let p = &cell_snapshot(&e)["programmer"];
        assert!(p["located"]["9.1"].is_array(), "{}", p["located"]);
    }

    #[test]
    fn ipc_42_groups_list_items_in_snapshot_and_delta() {
        use cmdmx_core::programmer::Item;
        let mut e = cell_engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        e.select_fixture(1).unwrap();
        e.select_item(Item::cell(9, 2)).unwrap();
        e.record_group(3).unwrap();
        e.tick(0.025);
        let groups = json!([{"id":3,"fixtures":[1,"9.2"]}]);
        let d = published.diff(&e, &[], &show_state());
        let delta = d.iter().map(|m| parse(m)).find(|m| m["type"] == "groups");
        assert_eq!(delta.unwrap()["groups"], groups);
        assert_eq!(cell_snapshot(&e)["groups"], groups);
    }

    #[test]
    fn ipc_42_select_takes_an_optional_cell() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"programmer.select","fixture":9,"cell":2}"#),
            Ok(Command::Select {
                fixture: 9,
                cell: Some(2)
            })
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"programmer.select","fixture":9}"#),
            Ok(Command::Select {
                fixture: 9,
                cell: None
            })
        );
        for bad in [
            r#"{"v":1,"cmd":"programmer.select","fixture":9,"cell":0}"#,
            r#"{"v":1,"cmd":"programmer.select","fixture":9,"cell":"2"}"#,
            r#"{"v":1,"cmd":"programmer.select","fixture":9,"cell":-1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_42_cue_view_lists_cells() {
        use cmdmx_core::playback::PlaybackRecord;
        let mut e = cell_engine();
        e.execute_command(&["9", ".", "2", "@", "50", "Enter"])
            .unwrap();
        let id = e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
        let v = parse(&cue_view(&e, id, q(1.0)).unwrap());
        assert_eq!(v["fixtures"][0]["fixture"], "9.2", "{v}");
    }

    #[test]
    fn ipc_41_another_version_names_both_versions() {
        let other = PROTOCOL + 1;
        assert_eq!(
            parse_command(&format!(
                r#"{{"v":{other},"cmd":"grand_master.set","level":0.5}}"#
            )),
            Err(format!(
                "protocol v{other} not supported, this engine speaks v{PROTOCOL}"
            ))
        );
        assert!(parse_command(&format!(
            r#"{{"v":{PROTOCOL},"cmd":"grand_master.set","level":0.5}}"#
        ))
        .is_ok());
    }

    #[test]
    fn ipc_05_deltas_only_for_changed_items() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        assert!(published.diff(&e, &[], &show_state()).is_empty());

        e.set_fader(1, 0.5, 0.025).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        let mut v = parse(&d[0]);
        assert!(v["fired"].is_u64(), "{v}");
        v.as_object_mut().unwrap().remove("fired");
        assert_eq!(
            v,
            json!({"v":1,"type":"playback","id":1,"level":0.5,"state":"active","fading":false,"dips":false,
                   "flash":false,"latched":false,"cue":null,"bpm":null,"multiplier":null})
        );
        e.tick(0.05);
        assert!(
            published.diff(&e, &[], &show_state()).is_empty(),
            "no change, no delta"
        );

        e.set_grand_master(0.25).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(
            parse(&d[0]),
            json!({"v":1,"type":"grand_master","level":0.25})
        );
    }

    #[test]
    fn ipc_07_full_or_closed_client_is_dropped() {
        let mut clients = Clients::default();
        let (slow_tx, _slow_rx) = sync_channel(1);
        let (gone_tx, gone_rx) = sync_channel(64);
        let (ok_tx, ok_rx) = sync_channel(64);
        clients.add(slow_tx, "snap"); // fills the slow client's queue
        clients.add(gone_tx, "snap");
        clients.add(ok_tx, "snap");
        drop(gone_rx);
        clients.broadcast("delta");
        assert_eq!(clients.len(), 1);
        assert_eq!(ok_rx.try_recv().unwrap(), ["snap"]);
        assert_eq!(ok_rx.try_recv().unwrap(), ["delta"]);
    }

    /// FIX-135: what one tick has to say is one place in the queue, however much it is, and a
    /// client that stops reading is still dropped.
    #[test]
    fn ipc_07_a_tick_with_many_changes_is_one_place_in_the_queue() {
        let mut clients = Clients::default();
        let (tx, rx) = sync_channel(QUEUE);
        clients.add(tx, "snap");
        let many: Vec<String> = (0..10 * QUEUE).map(|n| n.to_string()).collect();
        clients.broadcast_all(many.clone());
        assert_eq!(clients.len(), 1);
        assert_eq!(rx.try_recv().unwrap(), ["snap"]);
        assert_eq!(rx.try_recv().unwrap(), many, "all of them, in order");
        clients.broadcast_all(Vec::new());
        assert!(rx.try_recv().is_err(), "nothing to say takes no place");
        for _ in 0..QUEUE {
            clients.broadcast_all(many.clone());
        }
        assert_eq!(clients.len(), 1);
        clients.broadcast_all(many);
        assert_eq!(clients.len(), 0, "it stopped reading");
    }

    fn connect(addr: SocketAddr) -> tungstenite::WebSocket<TcpStream> {
        let stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        tungstenite::client("ws://127.0.0.1/", stream).unwrap().0
    }

    fn next_event(rx: &Receiver<Event>) -> Event {
        rx.recv_timeout(Duration::from_secs(2)).unwrap()
    }

    #[test]
    fn ipc_01_server_sends_queued_messages_and_forwards_commands() {
        let (rx, addr) = spawn_server(0).unwrap();
        assert!(addr.ip().is_loopback());
        let mut ws = connect(addr);
        let Event::Connected(tx) = next_event(&rx) else {
            panic!("expected Connected")
        };
        tx.send(vec![snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        )])
        .unwrap();
        let msg = ws.read().unwrap();
        assert_eq!(parse(msg.to_text().unwrap())["type"], "snapshot");

        ws.send(Message::text(
            r#"{"v":1,"cmd":"fader.set","playback":1,"level":0.5}"#,
        ))
        .unwrap();
        match next_event(&rx) {
            Event::Command(c) => assert_eq!(
                c,
                Command::FaderSet {
                    playback: 1,
                    level: 0.5,
                    cue: None
                }
            ),
            _ => panic!("expected Command"),
        }
    }

    #[test]
    fn ipc_06_bad_message_gets_error_and_connection_stays() {
        let (rx, addr) = spawn_server(0).unwrap();
        let mut ws = connect(addr);
        let _tick_side = next_event(&rx); // keep the client's queue alive
        ws.send(Message::text("garbage")).unwrap();
        let msg = ws.read().unwrap();
        assert_eq!(parse(msg.to_text().unwrap())["type"], "error");
        ws.send(Message::text(
            r#"{"v":1,"cmd":"grand_master.set","level":0.5}"#,
        ))
        .unwrap();
        assert!(matches!(next_event(&rx), Event::Command(_)));
    }

    #[test]
    fn ipc_02_handshake_with_origin_is_refused() {
        let (rx, addr) = spawn_server(0).unwrap();
        let stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut req = "ws://127.0.0.1/".into_client_request().unwrap();
        req.headers_mut()
            .insert("Origin", "http://evil.example".parse().unwrap());
        assert!(tungstenite::client(req, stream).is_err());
        assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
    }

    // ---- SHW-15 --------------------------------------------------------------

    fn show_state() -> crate::shows::ShowState {
        crate::shows::ShowState {
            name: "Kerk".into(),
            saved_at: Some("2026-10-18T09:00:05Z".into()),
            autosave_ok: true,
        }
    }

    #[test]
    fn shw_15_snapshot_has_the_show_state() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["show"],
            json!({"name":"Kerk","saved_at":"2026-10-18T09:00:05Z","autosave_ok":true})
        );
        let fresh = crate::shows::ShowState {
            saved_at: None,
            ..show_state()
        };
        assert_eq!(
            parse(&snapshot(
                &engine(),
                &[],
                &fresh,
                &UndoInfo::default(),
                &serde_json::Value::Null,
                &[],
                false,
                &serde_json::Value::Null,
                false,
            ))["show"]["saved_at"],
            Value::Null
        );
    }

    #[test]
    fn shw_15_show_delta_only_when_the_state_changes() {
        let e = engine();
        let mut state = show_state();
        let mut published = Published::new(&e, &[], &state);
        assert!(published.diff(&e, &[], &state).is_empty());
        state.autosave_ok = false;
        let d = published.diff(&e, &[], &state);
        assert_eq!(d.len(), 1);
        assert_eq!(
            parse(&d[0]),
            json!({"v":1,"type":"show","name":"Kerk","saved_at":"2026-10-18T09:00:05Z","autosave_ok":false})
        );
        assert!(
            published.diff(&e, &[], &state).is_empty(),
            "no change, no delta"
        );
        state.saved_at = Some("2026-10-18T09:00:10Z".into());
        assert_eq!(published.diff(&e, &[], &state).len(), 1);
    }

    #[test]
    fn shw_15_show_commands_parse() {
        use crate::shows::ShowRequest;
        let cases = [
            (r#"{"v":1,"cmd":"show.list"}"#, ShowRequest::List),
            (
                r#"{"v":1,"cmd":"show.new","name":"Kerst"}"#,
                ShowRequest::New {
                    name: "Kerst".into(),
                    keep: cmdmx_core::engine::Keep::Nothing,
                },
            ),
            (
                r#"{"v":1,"cmd":"show.open","name":"Kerk"}"#,
                ShowRequest::Open {
                    name: "Kerk".into(),
                    keep_output: false,
                },
            ),
            (
                r#"{"v":1,"cmd":"show.save_as","name":"Kerk 2"}"#,
                ShowRequest::SaveAs {
                    name: "Kerk 2".into(),
                },
            ),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_command(text), Ok(Command::Show(expected)), "{text}");
        }
        for bad in [
            r#"{"v":1,"cmd":"show.new"}"#,
            r#"{"v":1,"cmd":"show.open","name":3}"#,
            r#"{"v":1,"cmd":"show.save_as"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn shw_19_keep_patch_parses() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.new","name":"Kerst","keep":"patch"}"#),
            Ok(Command::Show(ShowRequest::New {
                name: "Kerst".into(),
                keep: cmdmx_core::engine::Keep::Patch,
            }))
        );
        assert!(parse_command(r#"{"v":1,"cmd":"show.new","name":"K","keep":"cues"}"#).is_err());
    }

    #[test]
    fn shw_24_open_keep_output_parses() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.open","name":"Kerk","output":"keep"}"#),
            Ok(Command::Show(ShowRequest::Open {
                name: "Kerk".into(),
                keep_output: true,
            }))
        );
        for bad in [r#""file""#, "true", "null"] {
            let text = format!(r#"{{"v":1,"cmd":"show.open","name":"K","output":{bad}}}"#);
            assert!(parse_command(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn shw_21_save_copy_parses() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.save_copy","name":"Kerk proef"}"#),
            Ok(Command::Show(ShowRequest::SaveCopy {
                name: "Kerk proef".into(),
            }))
        );
        assert!(parse_command(r#"{"v":1,"cmd":"show.save_copy"}"#).is_err());
    }

    #[test]
    fn shw_20_keep_looks_parses() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.new","name":"Kerk 16 nov","keep":"looks"}"#),
            Ok(Command::Show(ShowRequest::New {
                name: "Kerk 16 nov".into(),
                keep: cmdmx_core::engine::Keep::Looks,
            }))
        );
        for bad in [r#""playbacks""#, r#""Looks""#, "true", "1"] {
            let text = format!(r#"{{"v":1,"cmd":"show.new","name":"K","keep":{bad}}}"#);
            assert!(parse_command(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn shw_15_list_answers_the_asking_client() {
        let dir = std::env::temp_dir().join(format!("cmdmx-shw-15-list-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shows = crate::shows::Shows::new(dir.join("Shows"), dir.join("state.json"));
        let json = engine()
            .to_show(cmdmx_core::show::Meta {
                name: "Kerk".into(),
                created: "2026-10-18T09:00:00Z".into(),
                modified: "2026-10-18T09:00:00Z".into(),
                app_version: "0.1.0".into(),
            })
            .to_json();
        crate::shows::write_atomic(&shows.path("Kerk"), &json).unwrap();
        let v = parse(&answer_show_list(&shows));
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "show.list");
        assert_eq!(v["shows"].as_array().unwrap().len(), 1);
        assert_eq!(v["shows"][0]["name"], "Kerk");
        assert!(v["shows"][0]["modified"].as_str().unwrap().ends_with('Z'));
    }

    #[test]
    fn shw_27_merge_commands_parse() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.merge.read","name":"Kerk"}"#),
            Ok(Command::Show(ShowRequest::MergeRead {
                name: "Kerk".into()
            }))
        );
        let Ok(Command::Show(ShowRequest::Merge {
            name,
            request,
            dry_run,
        })) = parse_command(
            r#"{"v":1,"cmd":"show.merge","name":"Kerk","map":{"3":null,"4":7},
                "groups":[2],"palettes":[5],"playbacks":[{"page":1,"slot":2}],"dry_run":true}"#,
        )
        else {
            panic!("did not parse");
        };
        assert_eq!(name, "Kerk");
        assert!(dry_run);
        assert_eq!(request.map.get(&3), Some(&None));
        assert_eq!(request.map.get(&4), Some(&Some(7)));
        assert_eq!(request.groups, vec![2]);
        assert_eq!(request.palettes, vec![5]);
        assert_eq!(request.playbacks.len(), 1);
        // Everything but the name defaults.
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"show.merge","name":"Kerk"}"#),
            Ok(Command::Show(ShowRequest::Merge { dry_run: false, .. }))
        ));
        for bad in [
            r#"{"v":1,"cmd":"show.merge.read"}"#,
            r#"{"v":1,"cmd":"show.merge"}"#,
            r#"{"v":1,"cmd":"show.merge","name":"K","groups":"x"}"#,
            r#"{"v":1,"cmd":"show.merge","name":"K","dry_run":1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn shw_22_rename_and_delete_parse() {
        use crate::shows::ShowRequest;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.rename","name":"Kerk oud","to":"Kerk archief"}"#),
            Ok(Command::Show(ShowRequest::Rename {
                name: "Kerk oud".into(),
                to: "Kerk archief".into(),
            }))
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"show.delete","name":"Kerk oud"}"#),
            Ok(Command::Show(ShowRequest::Delete {
                name: "Kerk oud".into(),
            }))
        );
        for bad in [
            r#"{"v":1,"cmd":"show.rename","name":"Kerk"}"#,
            r#"{"v":1,"cmd":"show.rename","to":"Kerk"}"#,
            r#"{"v":1,"cmd":"show.delete"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn shw_22_show_list_answers_the_folder() {
        let dir = std::env::temp_dir().join(format!("cmdmx-shw-22-dir-{}", std::process::id()));
        let shows = crate::shows::Shows::new(dir.join("Shows"), dir.join("state.json"));
        let v = parse(&answer_show_list(&shows));
        assert_eq!(v["dir"], dir.join("Shows").to_str().unwrap());
        assert!(v["shows"].as_array().unwrap().is_empty());
    }

    #[test]
    fn med_09_show_list_answers_the_media_folder() {
        // MED-09: the Media window reveals a file and plays a video from the media folder.
        let dir = std::env::temp_dir().join(format!("cmdmx-med-09-dir-{}", std::process::id()));
        let shows = crate::shows::Shows::new(dir.join("Shows"), dir.join("state.json"))
            .with_media_dir(dir.join("Media"));
        let v = parse(&answer_show_list(&shows));
        assert_eq!(v["media_dir"], dir.join("Media").to_str().unwrap());
        assert_eq!(v["dir"], dir.join("Shows").to_str().unwrap());
    }

    #[test]
    fn shw_22_a_new_name_is_checked_before_the_tick() {
        let dir = std::env::temp_dir().join(format!("cmdmx-shw-22-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shows = crate::shows::Shows::new(dir.join("Shows"), dir.join("state.json"));
        crate::shows::write_atomic(&shows.path("Zondag"), "{}").unwrap();
        let rename = |to: &str| {
            show_event(
                &shows,
                ShowRequest::Rename {
                    name: "Kerk".into(),
                    to: to.into(),
                },
            )
        };
        for (to, why) in [("a/b", "not a show name"), ("zondag", "already exists")] {
            match rename(to) {
                Event::Warning(w) => assert!(w.contains(why), "{to}: {w}"),
                _ => panic!("{to}: not refused"),
            }
        }
        assert!(matches!(rename("Kerk archief"), Event::Command(_)));
        assert!(matches!(
            show_event(
                &shows,
                ShowRequest::Delete {
                    name: "Kerk".into()
                }
            ),
            Event::Command(_)
        ));
    }

    #[test]
    fn shw_23_open_of_the_open_show_reloads_only_a_file_changed_outside() {
        let dir = std::env::temp_dir().join(format!("cmdmx-shw-23-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let shows = crate::shows::Shows::new(dir.join("Shows"), dir.join("state.json"));
        let json = engine()
            .to_show(cmdmx_core::show::Meta {
                name: "Kerk".into(),
                created: "2026-10-18T09:00:00Z".into(),
                modified: "2026-10-18T09:00:00Z".into(),
                app_version: "0.1.0".into(),
            })
            .to_json();
        crate::shows::write_atomic(&shows.path("Kerk"), &json).unwrap();
        let opened = shows.open("Kerk").unwrap();
        shows.set_open("Kerk", opened.stamp);
        let open = || {
            show_event(
                &shows,
                ShowRequest::Open {
                    name: "Kerk".into(),
                    keep_output: false,
                },
            )
        };
        match open() {
            Event::Warning(w) => assert!(
                w.contains("Kerk is already open: its file has not changed outside CMDMX"),
                "{w}"
            ),
            _ => panic!("not refused"),
        }
        std::fs::write(shows.path("Kerk"), format!("{json}\n")).unwrap();
        match open() {
            Event::ShowOpened(o) => {
                assert_eq!(o.name, "Kerk");
                assert!(
                    o.before
                        .as_deref()
                        .is_some_and(|b| b.starts_with("Kerk before open 20")),
                    "{:?}",
                    o.before
                );
            }
            _ => panic!("not reloaded"),
        }
    }

    // ---- PBK-03 --------------------------------------------------------------

    #[test]
    fn pbk_03_snapshot_has_the_page() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let slots: Vec<Value> = (1..=8)
            .map(|s| json!({"slot": s, "playback": if s == 1 { json!(1) } else { Value::Null }}))
            .collect();
        assert_eq!(
            v["page"],
            json!({"number": 1, "count": 10, "unfold": null, "slots": slots})
        );
    }

    #[test]
    fn pbk_03_page_delta_only_after_a_change() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        assert!(published.diff(&e, &[], &show_state()).is_empty());
        e.set_page(2).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        let v = parse(&d[0]);
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "page");
        assert_eq!(v["number"], 2);
        assert_eq!(v["count"], 10);
        assert_eq!(v["slots"][0], json!({"slot": 1, "playback": null}));
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn pbk_03_page_set_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"page.set","page":2}"#),
            Ok(Command::PageSet { page: 2 })
        );
        for bad in [
            r#"{"v":1,"cmd":"page.set"}"#,
            r#"{"v":1,"cmd":"page.set","page":"2"}"#,
            r#"{"v":1,"cmd":"page.set","page":-1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- IPC-70 Unfold ----------------------------------------------------------------------

    /// The test engine plus list 2 on 1.2: Q1 and Q2.5 on fixture 1.
    fn unfold_engine() -> Engine {
        let mut e = engine();
        let values = BTreeMap::from([(
            cmdmx_core::programmer::Item::fixture(1),
            BTreeMap::from([("Dimmer".to_string(), 1.0.into())]),
        )]);
        let mut list = Playback::new(2, 1, 2, values.clone());
        let mut second = list.cues[0].clone();
        second.number = q(2.5);
        list.cues.push(second);
        e.add_playback(list);
        e
    }

    fn page_of(e: &Engine) -> Value {
        parse(&snapshot(
            e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ))["page"]
            .clone()
    }

    #[test]
    fn ipc_70_unfold_set_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"unfold.set","id":2}"#),
            Ok(Command::UnfoldSet { id: Some(2) })
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"unfold.set","id":null}"#),
            Ok(Command::UnfoldSet { id: None })
        );
        for bad in [
            r#"{"v":1,"cmd":"unfold.set"}"#,
            r#"{"v":1,"cmd":"unfold.set","id":"2"}"#,
            r#"{"v":1,"cmd":"unfold.set","id":-1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_70_fader_set_and_playback_button_take_a_cue() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"fader.set","playback":2,"cue":2.5,"level":0.5}"#),
            Ok(Command::FaderSet {
                playback: 2,
                level: 0.5,
                cue: Some(q(2.5))
            })
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"fader.set","playback":2,"level":0.5}"#),
            Ok(Command::FaderSet {
                playback: 2,
                level: 0.5,
                cue: None
            })
        );
        assert_eq!(
            parse_command(
                r#"{"v":1,"cmd":"playback.button","id":2,"cue":1,"button":"lower","on":true}"#
            ),
            Ok(Command::PlaybackButton {
                id: 2,
                button: HandleButton::Lower,
                on: true,
                at: 0.0,
                cue: Some(q(1.0))
            })
        );
        for bad in [
            r#"{"v":1,"cmd":"fader.set","playback":2,"cue":0,"level":0.5}"#,
            r#"{"v":1,"cmd":"fader.set","playback":2,"cue":"1","level":0.5}"#,
            r#"{"v":1,"cmd":"playback.button","id":2,"cue":1.0001,"button":"upper","on":true}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_70_playback_record_takes_before_with_insert() {
        assert_eq!(
            parse_command(
                r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Insert","before":3}"#
            ),
            Ok(Command::PlaybackRecord(PlaybackRecord {
                add: Some(AddCue::Insert),
                before: Some(q(3.0)),
                ..PlaybackRecord::at(1, 2)
            }))
        );
        for bad in [
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"before":3}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Append","before":3}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Replace","before":3}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Insert","before":0}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_70_the_page_says_unfold_null_while_nothing_is_unfolded() {
        let page = page_of(&unfold_engine());
        assert_eq!(page["unfold"], Value::Null);
        assert_eq!(page["number"], 1);
        assert_eq!(page["count"], 10);
        assert_eq!(page["slots"][1], json!({"slot": 2, "playback": 2}));
    }

    #[test]
    fn ipc_70_while_unfolded_the_page_shows_cue_pages_and_cue_slots() {
        let mut e = unfold_engine();
        e.set_unfold(Some(2), 0.0).unwrap();
        let page = page_of(&e);
        assert_eq!(
            page["unfold"],
            json!({"playback": 2, "page": 1, "cue_page": 1, "cue_pages": 1})
        );
        assert_eq!(
            (page["number"].clone(), page["count"].clone()),
            (json!(1), json!(1))
        );
        let slots = page["slots"].as_array().unwrap();
        assert_eq!(slots.len(), 8);
        assert_eq!(slots[0]["slot"], 1);
        assert_eq!(slots[0]["playback"], 2);
        assert_eq!(slots[0]["cue"].as_f64(), Some(1.0));
        assert_eq!(slots[0]["level"].as_f64(), Some(0.0));
        assert_eq!(slots[0]["active"], false);
        assert_eq!(slots[1]["cue"].as_f64(), Some(2.5));
        assert_eq!(slots[2], json!({"slot": 3, "playback": 2, "cue": null}));
        assert_eq!(slots[3], json!({"slot": 4, "playback": null}));
        assert_eq!(slots[7], json!({"slot": 8, "playback": null}));
    }

    #[test]
    fn ipc_70_unfold_reports_playback_page() {
        let mut e = unfold_engine();
        e.set_page(3).unwrap();
        e.set_unfold(Some(2), 0.0).unwrap();
        let page = page_of(&e);
        assert_eq!(
            page["unfold"]["page"], 3,
            "the playback page shown before Unfold"
        );
        assert_eq!(page["number"], 1, "number is the cue page");
        e.set_page(1).unwrap();
        assert_eq!(
            page_of(&e)["unfold"]["page"],
            3,
            "moving cue pages leaves it"
        );
        e.set_unfold(None, 0.1).unwrap();
        assert_eq!(page_of(&e)["number"], 3, "back on it after Unfold");
    }

    #[test]
    fn ipc_70_the_page_delta_follows_unfold_and_a_cue_level() {
        let mut e = unfold_engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_unfold(Some(2), 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let page = d.iter().map(|s| parse(s)).find(|v| v["type"] == "page");
        assert_eq!(page.unwrap()["unfold"]["playback"], 2);
        e.set_cue_fader(2, q(2.5), 0.5, 0.0).unwrap();
        e.tick(0.0);
        let d = published.diff(&e, &[], &show_state());
        let page = (d.iter().map(|s| parse(s)).find(|v| v["type"] == "page")).unwrap();
        assert_eq!(page["slots"][1]["level"].as_f64(), Some(0.5));
        assert_eq!(page["slots"][1]["active"], true);
        assert!(published
            .diff(&e, &[], &show_state())
            .iter()
            .all(|s| parse(s)["type"] != "page"));
        e.set_unfold(None, 0.1).unwrap();
        e.tick(0.1);
        let d = published.diff(&e, &[], &show_state());
        let page = (d.iter().map(|s| parse(s)).find(|v| v["type"] == "page")).unwrap();
        assert_eq!(page["unfold"], Value::Null);
        assert_eq!(page["count"], 10);
    }

    // ---- palettes (PAL-25..27, VS2-19) -----------------------------------------------------

    /// The test engine plus palette id 7 = number 2 "Full" (global Dimmer) in Beams cell 1 and
    /// id 8 = number 5 "Red" (global Colour, fits no fixture here) in Colours cell 1.
    fn engine_with_palettes() -> Engine {
        use cmdmx_core::colour::TargetColour;
        use cmdmx_core::palette::{GlobalValue, Palette, Window};
        let mut e = engine();
        let palette = |id, number, window, legend: &str, attribute: &str, value| Palette {
            id,
            number,
            window,
            handle: 1,
            legend: legend.into(),
            icon: None,
            global: BTreeMap::from([(attribute.to_string(), GlobalValue::Value(value))]),
            shared: BTreeMap::new(),
            shared_cells: BTreeMap::new(),
            fixtures: BTreeMap::new(),
            effects: Vec::new(),
        };
        e.add_palette(palette(
            8,
            5,
            Window::Colours,
            "Red",
            "Colour",
            cmdmx_core::value::Value::Colour(TargetColour {
                r: 1.0,
                g: 0.0,
                b: 0.0,
            }),
        ))
        .unwrap();
        e.add_palette(palette(
            7,
            2,
            Window::Beams,
            "Full",
            "Dimmer",
            cmdmx_core::value::Value::Level(1.0),
        ))
        .unwrap();
        e
    }

    #[test]
    fn pal_25_snapshot_lists_palettes_by_number() {
        let mut e = engine_with_palettes();
        e.set_palette_legend(2, "Full", Some("beam.zoom")).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["palettes"],
            json!([
                {"id":7,"number":2,"window":"Beams","handle":1,"legend":"Full","icon":"beam.zoom",
                 "auto_icon":{"value":{"attribute":"Dimmer","value":1.0}},"kind":"G","groups":["I"]},
                {"id":8,"number":5,"window":"Colours","handle":1,"legend":"Red","icon":null,
                 "auto_icon":{"colours":[{"r":1.0,"g":0.0,"b":0.0}]},"kind":"G","groups":["C"]}
            ])
        );
    }

    #[test]
    fn pal_25_palettes_delta_after_a_change_only() {
        let mut e = engine_with_palettes();
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(0.0);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
        e.set_palette_legend(5, "Warm", None).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1, "{d:?}");
        let v = parse(&d[0]);
        assert_eq!(v["v"], 1);
        assert_eq!(v["type"], "palettes");
        assert_eq!(v["palettes"].as_array().unwrap().len(), 2);
        assert_eq!(v["palettes"][1]["legend"], "Warm");
        e.tick(0.05);
        assert!(
            published.diff(&e, &[], &show_state()).is_empty(),
            "no change, no delta"
        );
        e.move_palette(
            5,
            cmdmx_core::palette::Cell::new(cmdmx_core::palette::Window::Positions, 3),
        )
        .unwrap();
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1);
        assert_eq!(parse(&d[0])["palettes"][1]["window"], "Positions");
    }

    #[test]
    fn pal_25_palette_settings_in_the_snapshot_and_a_delta_on_change() {
        let mut e = engine_with_palettes();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["palette_settings"],
            json!({"time":0.0,"overlap":100.0,"record_by":"Mixed"})
        );
        let mut published = Published::new(&e, &[], &show_state());
        e.set_palette_master(Some(2.0), Some(50.0)).unwrap();
        e.set_record_by(cmdmx_core::palette::RecordBy::Channel);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(
            parse(&d[0]),
            json!({"v":1,"type":"palette_settings","time":2.0,"overlap":50.0,"record_by":"Channel"})
        );
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn pal_26_programmer_state_carries_palette_use() {
        let mut e = engine_with_palettes();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["programmer"]["palettes"],
            json!({"in_use":[],"relevant":[7,8]}),
            "nothing selected: every palette is relevant (quick palette)"
        );
        e.select_fixture(1).unwrap();
        e.apply_palette(2, cmdmx_core::palette::Timing::default())
            .unwrap();
        let p = &parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ))["programmer"];
        assert_eq!(p["palettes"], json!({"in_use":[7],"relevant":[7]}));
        assert_eq!(
            p["wheels"],
            json!([{"attribute":"Dimmer","value":1.0,"touched":true,"sixteen_bit":false,"palette":7}])
        );
        assert_eq!(
            p["contents"],
            json!([{"fixture":1,"values":{"Dimmer":1.0},"palettes":{"Dimmer":7},"fading":{}}])
        );
    }

    #[test]
    fn pal_27_palette_commands_parse() {
        use cmdmx_core::palette::{Cell, Record, RecordAs, RecordBy, RecordMode, Timing, Window};
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.record","window":"Colours","handle":4}"#),
            Command::PaletteRecord(Record::at(Cell::new(Window::Colours, 4)))
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"palette.record","window":"Beams","handle":2,"number":12,
                  "mask":["I","B"],"record_by":"Channel","record_as":"Shared","mode":"QuickMerge"}"#
            ),
            Command::PaletteRecord(Record {
                number: Some(12),
                mask: Some(vec![AttributeGroup::I, AttributeGroup::B]),
                record_by: Some(RecordBy::Channel),
                record_as: RecordAs::Shared,
                mode: Some(RecordMode::QuickMerge),
                ..Record::at(Cell::new(Window::Beams, 2))
            })
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.apply","number":3}"#),
            Command::PaletteApply {
                number: 3,
                timing: Timing::default()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.apply","number":3,"time":2.0,"overlap":50}"#),
            Command::PaletteApply {
                number: 3,
                timing: Timing {
                    time: Some(2.0),
                    overlap: Some(50.0)
                }
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.include","number":3}"#),
            Command::PaletteInclude { number: 3 }
        );
        let to = Cell::new(Window::Colours, 5);
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.copy","number":3,"to":{"window":"Colours","handle":5}}"#),
            Command::PaletteCopy {
                numbers: vec![3],
                to,
                layout: Layout::Retain
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.move","number":3,"to":{"window":"Colours","handle":5}}"#),
            Command::PaletteMove {
                numbers: vec![3],
                to,
                layout: Layout::Retain,
                swap: false
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.renumber","number":3,"to":30}"#),
            Command::PaletteRenumber { number: 3, to: 30 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.delete","number":3}"#),
            Command::PaletteDelete { numbers: vec![3] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.legend","number":3,"legend":"Warm","icon":"colour.drop"}"#),
            Command::PaletteLegend {
                number: 3,
                legend: "Warm".into(),
                icon: Some("colour.drop".into())
            }
        );
        for automatic in [
            r#"{"v":1,"cmd":"palette.legend","number":3,"legend":"Warm","icon":null}"#,
            r#"{"v":1,"cmd":"palette.legend","number":3,"legend":"Warm"}"#,
        ] {
            assert_eq!(
                ok(automatic),
                Command::PaletteLegend {
                    number: 3,
                    legend: "Warm".into(),
                    icon: None
                }
            );
        }
        assert_eq!(
            ok(r#"{"v":1,"cmd":"settings.palette","time":2.0}"#),
            Command::SettingsPalette {
                time: Some(2.0),
                overlap: None,
                record_by: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"settings.palette","overlap":50,"record_by":"Channel"}"#),
            Command::SettingsPalette {
                time: None,
                overlap: Some(50.0),
                record_by: Some(RecordBy::Channel)
            }
        );
    }

    #[test]
    fn pal_27_bad_palette_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"palette.record","window":"Colours"}"#,
            r#"{"v":1,"cmd":"palette.record","window":"Gobos","handle":1}"#,
            r#"{"v":1,"cmd":"palette.record","window":"Colours","handle":"1"}"#,
            r#"{"v":1,"cmd":"palette.record","window":"Colours","handle":1,"mode":"Overwrite"}"#,
            r#"{"v":1,"cmd":"palette.apply"}"#,
            r#"{"v":1,"cmd":"palette.apply","number":3,"time":"2"}"#,
            r#"{"v":1,"cmd":"palette.copy","number":3}"#,
            r#"{"v":1,"cmd":"palette.move","number":3,"to":{"window":"Colours"}}"#,
            r#"{"v":1,"cmd":"palette.renumber","number":3}"#,
            r#"{"v":1,"cmd":"palette.delete","number":-1}"#,
            r#"{"v":1,"cmd":"palette.legend","number":3}"#,
            r#"{"v":1,"cmd":"settings.palette","record_by":"Group"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- playbacks (PBK-35, 36, VS2-22) -------------------------------------------------------

    /// PBK-35: the test engine's playback 1 (1.1, Dimmer 1.0 on fixture 1), untouched.
    fn playback_entry() -> Value {
        json!({"id":1,"page":1,"slot":1,"legend":"","icon":null,
               "auto_icon":{"value":{"attribute":"Dimmer","value":1.0}},"halo":null,
               "level":0.0,"state":"off","fading":false,"dips":false,"holds_dip":false,"flash":false,"latched":false,"fired":null,
               "groups":["I"],
               "options":{"priority":"Normal","fader_mode":0,"kill_point":"FadeOutComplete","shape_size":"Fader",
                          "shape_speed_source":"Entry","shape_size_source":"Entry","shape_speed":"Fixed","mask_shapes":[],"shape_behaviour":"Overlay",
                          "release_mask":null,"release_time":null,"paging":"Unlocked","group":null},
               "times":{"delay":0.0,"fade_in":0.0,"fade_out":0.0,"delay_out":0.0,
                          "fade_out_as_in":true,"delay_out_as_in":true,"overlap":100.0},
               "kind":"Cues",
               "cues":[{"number":1.0,"legend":"","delay":0.0,"fade_in":0.0,"fade_out":0.0,"delay_out":0.0,"fade_out_as_in":true,"delay_out_as_in":true,
                        "overlap":100.0,"link":{"type":"Wait"},"track":"Track",
                        "group_times":{},"mid":"List","groups":["I"]}],
               "list":{"tracking":true,"fader":"KillWithOff","fire_first_cue":true,
                       "loop":"StopOnFinal"},
               "chase":{"bpm":120.0,"crossfade":0.0,"direction":"Forward","loop":"Loop",
                        "speed_source":"Free"},
               "master":null,
               "buttons":["Swop","Flash"],
               "cue":null,"bpm":null,"multiplier":null})
    }

    #[test]
    fn pbk_35_snapshot_playback_entries() {
        let mut e = engine();
        e.set_playback_legend(
            1,
            "Walk-in",
            Some("service.walk-in"),
            Some(cmdmx_core::colour::TargetColour {
                r: 1.0,
                g: 0.5,
                b: 0.0,
            }),
        )
        .unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let mut want = playback_entry();
        want["legend"] = json!("Walk-in");
        want["icon"] = json!("service.walk-in");
        want["halo"] = json!({"r":1.0,"g":0.5,"b":0.0});
        assert_eq!(v["playbacks"], json!([want]));
    }

    #[test]
    fn pbk_35_snapshot_pages_dbo_and_playback_settings() {
        let mut e = engine();
        e.set_page_legend(2, "Service").unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let pages: Vec<Value> = (1..=10)
            .map(|n| json!({"number": n, "legend": if n == 2 { "Service" } else { "" }}))
            .collect();
        assert_eq!(v["pages"], json!(pages));
        assert_eq!(v["dbo"], json!(false));
        assert_eq!(
            v["playback_settings"],
            json!({"record_by":"Channel","delay":0.0,"fade_in":0.0,"fade_out":0.0,"delay_out":0.0,"fade_out_as_in":true,"delay_out_as_in":true,
                   "overlap":100.0,"release_mask":[],"release_time":2.0,
                   "auto_connect":true,"cue_list_fader":"KillWithOff","update_mode":"Forwards",
                   "handle_buttons":"BestPractice","go_guard":0.5,"auto_legend":true,"swop_shapes":"All"})
        );
    }

    #[test]
    fn pbk_35_live_changes_are_small_playback_deltas() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_flash(1, true, 0.0).unwrap();
        e.tick(0.0);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1, "{d:?}");
        let mut v = parse(&d[0]);
        assert!(
            v["fired"].is_u64(),
            "a fired playback has a fire order: {v}"
        );
        v.as_object_mut().unwrap().remove("fired");
        assert_eq!(
            v,
            json!({"v":1,"type":"playback","id":1,"level":0.0,"state":"active","fading":false,"dips":false,
                   "flash":true,"latched":false,"cue":null,"bpm":null,"multiplier":null})
        );
        e.set_flash(1, false, 0.025).unwrap();
        e.latch_flash(1, 0.025).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        let mut v = parse(&d[0]);
        v.as_object_mut().unwrap().remove("fired");
        assert_eq!(
            v,
            json!({"v":1,"type":"playback","id":1,"level":0.0,"state":"active","fading":false,"dips":false,
                   "flash":true,"latched":true,"cue":null,"bpm":null,"multiplier":null}),
            "flash means held or latched"
        );
    }

    #[test]
    fn pbk_35_fired_orders_the_active_playbacks() {
        let mut e = engine();
        e.add_playback(Playback::new(
            2,
            1,
            2,
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(1),
                BTreeMap::from([("Dimmer".to_string(), 0.5.into())]),
            )]),
        ));
        e.set_fader(2, 1.0, 0.0).unwrap();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let fired = |i: usize| v["playbacks"][i]["fired"].as_u64().unwrap();
        assert!(fired(1) < fired(0), "playback 2 fired first");
        e.set_fader(1, 0.0, 0.025).unwrap();
        e.tick(0.025);
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert!(v["playbacks"][0]["fired"].is_null(), "off again");
    }

    #[test]
    fn ezy_09_a_playback_says_while_its_intensity_fades() {
        // FIX-81: a look tile is amber while its look fades in or out, so the engine says so.
        let mut e = engine();
        let Some(pb) = e.playback(1).cloned() else {
            panic!("playback 1")
        };
        let mut pb = pb;
        pb.fader_mode = FaderMode::Mode1;
        if let Some(cue) = pb.cues.first_mut() {
            cue.fade_in = 2.0;
            cue.fade_out = Some(2.0);
        }
        e.add_playback(pb);
        e.tick(0.0);
        let mut published = Published::new(&e, &[], &show_state());
        let fading = |d: &[String]| d.iter().map(|m| parse(m)).find(|v| v["id"] == 1);
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.tick(0.025);
        let v = fading(&published.diff(&e, &[], &show_state())).unwrap();
        assert_eq!(v["state"], "active");
        assert_eq!(v["fading"], true, "fading in: {v}");
        e.tick(1.0);
        assert!(
            fading(&published.diff(&e, &[], &show_state())).is_none(),
            "no message mid-fade"
        );
        e.tick(2.5);
        let v = fading(&published.diff(&e, &[], &show_state())).unwrap();
        assert_eq!(v["fading"], false, "faded in: {v}");
        e.set_fader(1, 0.0, 3.0).unwrap();
        e.tick(3.0);
        let v = fading(&published.diff(&e, &[], &show_state())).unwrap();
        assert_eq!(v["state"], "active", "mode 1 fades out at fader 0");
        assert_eq!(v["fading"], true, "fading out: {v}");
        e.tick(5.5);
        let v = fading(&published.diff(&e, &[], &show_state())).unwrap();
        assert_eq!(v["state"], "off");
        assert_eq!(v["fading"], false);
    }

    #[test]
    fn pbk_35_releasing_is_a_state() {
        let mut e = engine();
        e.add_profile(
            "mover",
            Profile::from_attributes(vec![AttributeDef::new(
                "Pan",
                AttributeGroup::P,
                AttributeKind::Ltp,
                1,
            )]),
        )
        .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 2,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "mover".into(),
            mode: None,
            universe: 1,
            address: 5,
        })
        .unwrap();
        let mut pb = Playback::new(
            2,
            1,
            2,
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(2),
                BTreeMap::from([("Pan".to_string(), 1.0.into())]),
            )]),
        );
        pb.release_mask = Some(vec![AttributeGroup::P]);
        pb.release_time = Some(4.0);
        e.add_playback(pb);
        e.set_fader(2, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let mut published = Published::new(&e, &[], &show_state());
        e.set_fader(2, 0.0, 0.025).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(d.len(), 1, "{d:?}");
        assert_eq!(parse(&d[0])["state"], "releasing");
    }

    #[test]
    fn pbk_35_stored_changes_send_the_whole_list() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_fader(1, 0.5, 0.0).unwrap();
        e.tick(0.0);
        let d = published.diff(&e, &[], &show_state());
        assert!(
            d.iter().all(|m| parse(m)["type"] == "playback"),
            "a fader move is not a stored change: {d:?}"
        );
        e.set_playback_legend(1, "Front", None, None).unwrap();
        e.copy_playback(1, 2, 3).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(
            d.iter().filter(|m| parse(m)["type"] == "playbacks").count(),
            1,
            "one whole-list delta for both changes: {d:?}"
        );
        let list = d
            .iter()
            .map(|m| parse(m))
            .find(|v| v["type"] == "playbacks")
            .unwrap();
        let entries = list["playbacks"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["legend"], "Front");
        assert_eq!(
            entries[0]["level"], 0.5,
            "entries carry the live values too"
        );
        assert_eq!(entries[1]["page"], 2);
        e.delete_playback(2).unwrap();
        e.tick(0.05);
        let d = published.diff(&e, &[], &show_state());
        let list = d
            .iter()
            .map(|m| parse(m))
            .find(|v| v["type"] == "playbacks")
            .unwrap();
        assert_eq!(
            list["playbacks"].as_array().unwrap().len(),
            1,
            "a delete is in the list"
        );
        e.tick(0.075);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn pbk_35_pages_dbo_and_settings_deltas() {
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_page_legend(3, "Video").unwrap();
        e.set_dbo(true);
        e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange {
            release_time: Some(1.0),
            ..Default::default()
        })
        .unwrap();
        e.tick(0.0);
        let d: Vec<Value> = published
            .diff(&e, &[], &show_state())
            .iter()
            .map(|m| parse(m))
            .collect();
        assert_eq!(d.len(), 3, "{d:?}");
        let of = |t: &str| d.iter().find(|v| v["type"] == t).unwrap().clone();
        assert_eq!(
            of("pages")["pages"][2],
            json!({"number":3,"legend":"Video"})
        );
        assert_eq!(of("dbo"), json!({"v":1,"type":"dbo","on":true}));
        assert_eq!(of("playback_settings")["release_time"], 1.0);
        e.tick(0.025);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn pbk_36_playback_commands_parse() {
        use cmdmx_core::colour::TargetColour;
        use cmdmx_core::engine::PlaybackSettingsChange;
        use cmdmx_core::palette::{RecordBy, RecordMode};
        use cmdmx_core::playback::{
            FaderMode, KillPoint, Paging, PlaybackChange, PlaybackRecord, Priority,
        };
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.record","page":1,"slot":2}"#),
            Command::PlaybackRecord(PlaybackRecord::at(1, 2))
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mask":["I","C"],
                   "record_by":"Mixed","mode":"Update"}"#
            ),
            Command::PlaybackRecord(PlaybackRecord {
                mask: Some(vec![AttributeGroup::I, AttributeGroup::C]),
                record_by: Some(RecordBy::Mixed),
                mode: Some(RecordMode::QuickMerge),
                ..PlaybackRecord::at(1, 2)
            })
        );
        for (mode, want) in [
            ("Replace", RecordMode::Replace),
            ("Merge", RecordMode::Merge),
        ] {
            let text =
                format!(r#"{{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"{mode}"}}"#);
            assert_eq!(
                ok(&text),
                Command::PlaybackRecord(PlaybackRecord {
                    mode: Some(want),
                    ..PlaybackRecord::at(1, 2)
                })
            );
        }
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.flash","id":3,"on":true}"#),
            Command::PlaybackFlash { id: 3, on: true }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.swop","id":3,"on":false}"#),
            Command::PlaybackSwop { id: 3, on: false }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.latch","id":3}"#),
            Command::PlaybackLatch { id: 3 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.release","id":3}"#),
            Command::PlaybackRelease { id: 3 }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.options","id":3,"priority":"High","fader_mode":1,
                   "kill_point":"FaderAtZero","release_mask":["I"],"release_time":0.5,
                   "paging":"Locked","group":4}"#
            ),
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange {
                    priority: Some(Priority::High),
                    fader_mode: Some(FaderMode::Mode1),
                    kill_point: Some(KillPoint::FaderAtZero),
                    release_mask: Some(Some(vec![AttributeGroup::I])),
                    release_time: Some(Some(0.5)),
                    paging: Some(Paging::Locked),
                    group: Some(Some(4)),
                    ..PlaybackChange::default()
                }
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.options","id":3,"release_mask":null,"release_time":null,"group":null}"#
            ),
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange {
                    release_mask: Some(None),
                    release_time: Some(None),
                    group: Some(None),
                    ..PlaybackChange::default()
                }
            },
            "null = back to the global setting / no group"
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.options","id":3}"#),
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange::default()
            },
            "absent = unchanged"
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.times","id":3,"delay":1.0,"fade_in":3.0,"fade_out":4.0,"overlap":50}"#
            ),
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange {
                    delay: Some(1.0),
                    fade_in: Some(3.0),
                    fade_out: Some(Some(4.0)),
                    overlap: Some(50.0),
                    ..PlaybackChange::default()
                }
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.legend","id":3,"legend":"Walk-in","icon":"service.walk-in",
                   "halo":{"r":1.0,"g":0.5,"b":0.0}}"#
            ),
            Command::PlaybackLegend {
                id: 3,
                legend: "Walk-in".into(),
                icon: Some("service.walk-in".into()),
                halo: Some(TargetColour {
                    r: 1.0,
                    g: 0.5,
                    b: 0.0
                }),
            }
        );
        for automatic in [
            r#"{"v":1,"cmd":"playback.legend","id":3,"legend":"x","icon":null,"halo":null}"#,
            r#"{"v":1,"cmd":"playback.legend","id":3,"legend":"x"}"#,
        ] {
            assert_eq!(
                ok(automatic),
                Command::PlaybackLegend {
                    id: 3,
                    legend: "x".into(),
                    icon: None,
                    halo: None
                }
            );
        }
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.copy","id":3,"to":{"page":2,"slot":4}}"#),
            Command::PlaybackCopy {
                ids: vec![3],
                page: 2,
                slot: 4,
                layout: Layout::Retain
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.move","id":3,"to":{"page":2,"slot":4}}"#),
            Command::PlaybackMove {
                ids: vec![3],
                page: 2,
                slot: 4,
                layout: Layout::Retain,
                swap: false
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.delete","id":3}"#),
            Command::PlaybackDelete { ids: vec![3] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"page.legend","page":2,"legend":"Service"}"#),
            Command::PageLegend {
                page: 2,
                legend: "Service".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"dbo.set","on":true}"#),
            Command::DboSet { on: true }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"settings.playback","record_by":"Mixed","fade_in":2.0,
                   "release_mask":["I","P"],"release_time":1.0}"#
            ),
            Command::SettingsPlayback(PlaybackSettingsChange {
                record_by: Some(RecordBy::Mixed),
                fade_in: Some(2.0),
                release_mask: Some(vec![AttributeGroup::I, AttributeGroup::P]),
                release_time: Some(1.0),
                ..PlaybackSettingsChange::default()
            })
        );
    }

    #[test]
    fn pbk_36_bad_playback_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"playback.record","page":1}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"QuickMerge"}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mask":["Q"]}"#,
            r#"{"v":1,"cmd":"playback.flash","id":3}"#,
            r#"{"v":1,"cmd":"playback.swop","id":3,"on":"yes"}"#,
            r#"{"v":1,"cmd":"playback.latch"}"#,
            r#"{"v":1,"cmd":"playback.release","id":-1}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"fader_mode":3}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"paging":"Sticky"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"priority":"Highest"}"#,
            r#"{"v":1,"cmd":"playback.times","id":3,"fade_in":"3"}"#,
            r#"{"v":1,"cmd":"playback.legend","id":3}"#,
            r#"{"v":1,"cmd":"playback.legend","id":3,"legend":"x","halo":"red"}"#,
            r#"{"v":1,"cmd":"playback.copy","id":3,"to":{"page":2}}"#,
            r#"{"v":1,"cmd":"playback.move","id":3}"#,
            r#"{"v":1,"cmd":"playback.delete"}"#,
            r#"{"v":1,"cmd":"page.legend","page":2}"#,
            r#"{"v":1,"cmd":"dbo.set"}"#,
            r#"{"v":1,"cmd":"settings.playback","record_by":"Fixture"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- VS3-05: cue lists over IPC (CUE-40, 41, 54; IPC-24..28) ------------------------------

    use cmdmx_core::playback::{Cue, CueNumber, Kind, MasterKind};

    fn q(n: f64) -> CueNumber {
        CueNumber::new(n).unwrap()
    }

    fn dimmer(fixture: u32, level: f32) -> cmdmx_core::playback::Values {
        BTreeMap::from([(
            cmdmx_core::programmer::Item::fixture(fixture),
            BTreeMap::from([("Dimmer".to_string(), level.into())]),
        )])
    }

    /// `engine()` plus fixture 2 on channel 2 and list 2 on 1.2: Q1 fixture 1 at full, Q2
    /// "Welcome" fixture 2 at 50 % with a 2 s fade in.
    fn list_engine() -> Engine {
        let mut e = engine();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 2,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "dimmer".into(),
            mode: None,
            universe: 1,
            address: 2,
        })
        .unwrap();
        let q1 = Cue::new(dimmer(1, 1.0));
        let q2 = Cue {
            number: q(2.0),
            legend: "Welcome".into(),
            fade_in: 2.0,
            ..Cue::new(dimmer(2, 0.5))
        };
        e.add_playback(Playback {
            cues: vec![q1, q2],
            ..Playback::new(2, 1, 2, BTreeMap::new())
        });
        e
    }

    fn entry(v: &Value, id: u64) -> Value {
        v["playbacks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == json!(id))
            .cloned()
            .unwrap()
    }

    #[test]
    fn ipc_55_null_sets_as_in_and_absent_changes_nothing() {
        let change = |text: &str| match parse_command(text).unwrap() {
            Command::CueEdit { change, .. } => change,
            other => panic!("{other:?}"),
        };
        let c =
            change(r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"fade_out":null,"delay_out":null}"#);
        assert_eq!((c.fade_out, c.delay_out), (Some(None), Some(None)));
        let c =
            change(r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"fade_out":4.0,"delay_out":1.5}"#);
        assert_eq!(
            (c.fade_out, c.delay_out),
            (Some(Some(4.0)), Some(Some(1.5)))
        );
        let c = change(r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"fade_in":4.0}"#);
        assert_eq!((c.fade_out, c.delay_out), (None, None));
        assert!(
            parse_command(r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"delay_out":"as in"}"#)
                .is_err()
        );

        let Command::PlaybackChange { change: p, .. } = parse_command(
            r#"{"v":1,"cmd":"playback.times","id":3,"fade_out":null,"delay_out":2.0}"#,
        )
        .unwrap() else {
            panic!("not a playback change");
        };
        assert_eq!((p.fade_out, p.delay_out), (Some(None), Some(Some(2.0))));

        let Command::SettingsPlayback(s) =
            parse_command(r#"{"v":1,"cmd":"settings.playback","fade_out":3.0,"delay_out":null}"#)
                .unwrap()
        else {
            panic!("not settings");
        };
        assert_eq!((s.fade_out, s.delay_out), (Some(Some(3.0)), Some(None)));
    }

    #[test]
    fn ipc_56_cues_takes_the_place_of_cue() {
        let Command::CueTimes { id, cues, change } = parse_command(
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[2,3,3.5],"fade_out":null,"delay":1}"#,
        )
        .unwrap() else {
            panic!("not cue times");
        };
        assert_eq!(id, 3);
        assert_eq!(cues, vec![q(2.0), q(3.0), q(3.5)]);
        assert_eq!((change.fade_out, change.delay), (Some(None), Some(1.0)));

        // `cue` alone stays what it was.
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"delay":1}"#),
            Ok(Command::CueEdit { .. })
        ));

        for bad in [
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[],"delay":1}"#,
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":2,"delay":1}"#,
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[2,"x"],"delay":1}"#,
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[2,0],"delay":1}"#,
            r#"{"v":1,"cmd":"cue.times","id":3,"cue":2,"cues":[2],"delay":1}"#,
            r#"{"v":1,"cmd":"cue.times","id":3,"cues":[2],"delay_out":"as in"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_55_the_snapshot_gives_the_time_in_force_and_says_which_are_as_in() {
        let mut e = list_engine();
        let change = CueChange {
            delay: Some(1.0),
            fade_in: Some(2.0),
            ..CueChange::default()
        };
        e.change_cue(2, q(1.0), &change).unwrap();
        e.change_cue(
            2,
            q(2.0),
            &CueChange {
                fade_out: Some(Some(0.0)),
                delay_out: Some(Some(0.5)),
                ..CueChange::default()
            },
        )
        .unwrap();
        e.set_playback_settings(&PlaybackSettingsChange {
            delay: Some(3.0),
            fade_in: Some(4.0),
            delay_out: Some(Some(5.0)),
            ..PlaybackSettingsChange::default()
        })
        .unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["v"], 1, "IPC-41: v stays");
        let pb = entry(&v, 2);
        let as_in =
            json!({"delay_out":1.0,"delay_out_as_in":true,"fade_out":2.0,"fade_out_as_in":true});
        let typed =
            json!({"delay_out":0.5,"delay_out_as_in":false,"fade_out":0.0,"fade_out_as_in":false});
        for (got, want) in [
            (&pb["cues"][0], &as_in),
            (&pb["times"], &as_in),
            (&pb["cues"][1], &typed),
        ] {
            for key in ["delay_out", "delay_out_as_in", "fade_out", "fade_out_as_in"] {
                assert_eq!(got[key], want[key], "{key} in {got}");
            }
        }
        let s = &v["playback_settings"];
        assert_eq!(s["fade_out"], json!(4.0), "the setting in force: {s}");
        assert_eq!(s["fade_out_as_in"], json!(true));
        assert_eq!(s["delay_out"], json!(5.0));
        assert_eq!(s["delay_out_as_in"], json!(false));
    }

    #[test]
    fn cue_40_list_entry_has_cues_buttons_and_live_cue() {
        let e = list_engine();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let p = entry(&v, 2);
        assert_eq!(p["kind"], json!("Cues"));
        assert_eq!(p["cues"].as_array().unwrap().len(), 2);
        assert_eq!(p["cues"][1]["number"], json!(2.0));
        assert_eq!(p["cues"][1]["legend"], json!("Welcome"));
        assert_eq!(p["cues"][1]["fade_in"], json!(2.0));
        assert!(
            p["cues"][1].get("values").is_none(),
            "cues come without values"
        );
        assert_eq!(p["buttons"], json!(["Go", "Flash"]));
        assert_eq!(
            p["cue"],
            json!({"current":null,"next":1.0,"progress":0.0,"paused":false,"mid_moving":0})
        );
        assert_eq!(p["bpm"], json!(null));
        assert_eq!(
            v["connected"],
            json!(2),
            "the first list when none is connected"
        );
    }

    #[test]
    fn cue_40_snapshot_without_a_list_has_no_connected_list() {
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(v["connected"], json!(null));
    }

    #[test]
    fn cue_40_a_running_transition_sends_small_deltas_with_its_progress() {
        let mut e = list_engine();
        let mut published = Published::new(&e, &[], &show_state());
        // CUE-68: the two Gos come less than the guard apart; the guard is off.
        e.set_playback_settings(&cmdmx_core::engine::PlaybackSettingsChange {
            go_guard: Some(0.0),
            ..Default::default()
        })
        .unwrap();
        e.cuelist(Some(2), cmdmx_core::playback::ListAction::Go, 0.0)
            .unwrap();
        e.tick(0.0);
        let _ = published.diff(&e, &[], &show_state());
        e.cuelist(Some(2), cmdmx_core::playback::ListAction::Go, 0.025)
            .unwrap();
        e.tick(0.025);
        e.tick(0.5);
        let d = published.diff(&e, &[], &show_state());
        let deltas: Vec<Value> = d.iter().map(|m| parse(m)).collect();
        let mine: Vec<&Value> = deltas
            .iter()
            .filter(|m| m["type"] == json!("playback") && m["id"] == json!(2))
            .collect();
        assert_eq!(mine.len(), 1, "one per tick: {deltas:?}");
        let cue = &mine[0]["cue"];
        assert_eq!(cue["current"], json!(2.0));
        assert_eq!(cue["next"], json!(null));
        let progress = cue["progress"].as_f64().unwrap();
        assert!((0.2..0.3).contains(&progress), "{progress}");
        assert!(
            !deltas.iter().any(|m| m["type"] == json!("playbacks")),
            "live changes never send the whole list"
        );
    }

    #[test]
    fn cue_40_connected_delta_on_change() {
        let mut e = list_engine();
        e.add_playback(Playback {
            kind: Kind::Chase,
            cues: vec![Cue::new(dimmer(1, 1.0)), Cue::new(dimmer(2, 1.0))],
            ..Playback::new(3, 1, 3, BTreeMap::new())
        });
        let mut published = Published::new(&e, &[], &show_state());
        e.connect_list(3).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(
            d.iter()
                .any(|m| parse(m) == json!({"v":1,"type":"connected","id":3})),
            "{d:?}"
        );
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn cue_40_chases_and_bpm_masters_carry_their_tempo() {
        let mut e = list_engine();
        e.add_playback(Playback {
            kind: Kind::Chase,
            cues: vec![Cue::new(dimmer(1, 1.0)), Cue::new(dimmer(2, 1.0))],
            ..Playback::new(3, 1, 3, BTreeMap::new())
        });
        let master = e.record_master(1, 4, MasterKind::Bpm, 1).unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let chase = entry(&v, 3);
        assert_eq!(chase["kind"], json!("Chase"));
        assert_eq!(chase["bpm"], json!(120.0));
        assert_eq!(chase["buttons"], json!(["Tap", "Flash"]));
        assert!(chase["cue"].is_object());
        let m = entry(&v, u64::from(master));
        assert_eq!(m["kind"], json!("BpmMaster"));
        assert_eq!(
            m["master"],
            json!({"number":1,"bpm":120.0,"multiplier":1.0,"fader":"None","fader_max":240.0})
        );
        assert_eq!(m["bpm"], json!(120.0));
        assert_eq!(m["buttons"], json!(["None", "Tap"]));
        assert_eq!(m["cue"], json!(null));
    }

    #[test]
    fn ipc_28_a_bpm_master_sends_its_effective_multiplier() {
        let mut e = list_engine();
        e.add_playback(Playback {
            kind: Kind::Chase,
            cues: vec![Cue::new(dimmer(1, 1.0)), Cue::new(dimmer(2, 1.0))],
            ..Playback::new(3, 1, 3, BTreeMap::new())
        });
        let master = e.record_master(1, 4, MasterKind::Bpm, 1).unwrap();
        let bpm = cmdmx_core::playback::BpmMaster {
            number: 1,
            bpm: 120.0,
            multiplier: 1.0,
            fader: BpmFader::Multiplier,
            fader_max: 240.0,
        };
        let change = PlaybackChange {
            master: Some(Master::Bpm(bpm)),
            ..PlaybackChange::default()
        };
        e.change_playback(master, &change).unwrap();
        e.set_fader(master, 0.7, 0.0).unwrap(); // zone ×2
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let m = entry(&v, u64::from(master));
        assert_eq!(
            m["multiplier"],
            json!(2.0),
            "the fader's zone, not the stored ×1"
        );
        assert_eq!(
            m["master"]["multiplier"],
            json!(1.0),
            "the stored one is unchanged"
        );
        assert_eq!(m["bpm"], json!(240.0));
        assert_eq!(entry(&v, 3)["multiplier"], json!(null), "only BPM masters");
    }

    #[test]
    fn cue_40_a_cue_edit_sends_the_whole_list() {
        let mut e = list_engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.change_cue(
            2,
            q(2.0),
            &cmdmx_core::playback::CueChange {
                legend: Some("Worship".into()),
                ..Default::default()
            },
        )
        .unwrap();
        let d = published.diff(&e, &[], &show_state());
        let whole = d
            .iter()
            .map(|m| parse(m))
            .find(|m| m["type"] == json!("playbacks"))
            .expect("a playbacks delta");
        assert_eq!(entry(&whole, 2)["cues"][1]["legend"], json!("Worship"));
    }

    #[test]
    fn cue_41_commands_parse() {
        for good in [
            r#"{"v":1,"cmd":"cuelist.go"}"#,
            r#"{"v":1,"cmd":"cuelist.go","id":2}"#,
            r#"{"v":1,"cmd":"cuelist.back"}"#,
            r#"{"v":1,"cmd":"cuelist.stop","id":2}"#,
            r#"{"v":1,"cmd":"cuelist.goto","cue":2.5}"#,
            r#"{"v":1,"cmd":"cuelist.next","id":2,"cue":3}"#,
            r#"{"v":1,"cmd":"cuelist.connect","id":2}"#,
            r#"{"v":1,"cmd":"playback.release"}"#,
            r#"{"v":1,"cmd":"playback.button","id":2,"button":"upper","on":true}"#,
            r#"{"v":1,"cmd":"playback.tap","id":3}"#,
            r#"{"v":1,"cmd":"playback.bpm","id":3,"bpm":128}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Append"}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Insert"}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"cue":4}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"cue":2,"mode":"Update",
                "update_mode":"Backwards"}"#,
            r#"{"v":1,"cmd":"playback.options","id":2,"kind":"Chase"}"#,
            r#"{"v":1,"cmd":"playback.options","id":2,"list":{"tracking":false}}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"chase":{"bpm":90,"direction":"Bounce",
                "speed_source":{"Bpm":1}}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"multiplier":2}}"#,
            r#"{"v":1,"cmd":"cue.times","id":2,"cue":2,"fade_in":3,
                "link":{"type":"After","offset":1},"group_times":{"P":{"delay":1,"fade":5}}}"#,
            r#"{"v":1,"cmd":"cue.legend","id":2,"cue":2,"legend":"Welcome"}"#,
            r#"{"v":1,"cmd":"cue.track","id":2,"cue":2,"track":"CueOnly"}"#,
            r#"{"v":1,"cmd":"cue.delete","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.renumber","id":2,"cue":2,"to":2.5}"#,
            r#"{"v":1,"cmd":"cue.renumber_all","id":2}"#,
            r#"{"v":1,"cmd":"cue.copy","id":2,"cue":2,"to":7}"#,
            r#"{"v":1,"cmd":"cue.view","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":201}"#,
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":201,"attribute":"Dimmer"}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Bpm"}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Rate","number":2}"#,
            r#"{"v":1,"cmd":"settings.playback","auto_connect":false,"cue_list_fader":"KillAtZero",
                "update_mode":"Both","handle_buttons":{"Custom":{"CueList":["Go","Back"]}}}"#,
        ] {
            assert!(
                parse_command(good).is_ok(),
                "{good}: {:?}",
                parse_command(good)
            );
        }
    }

    #[test]
    fn ipc_42_cue_remove_takes_an_item() {
        let item = |json: &str| match parse_command(json) {
            Ok(Command::CueRemove { item, .. }) => Ok(item),
            other => Err(format!("{other:?}")),
        };
        assert_eq!(
            item(r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":201}"#),
            Ok(Item::fixture(201))
        );
        assert_eq!(
            item(
                r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":"901.2","attribute":"Red"}"#
            ),
            Ok(Item::cell(901, 2))
        );
        for bad in [
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":"901.0"}"#,
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2,"fixture":"x"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- MID-02: Move In Dark over IPC (CUE-79) -------------------------------------------------

    use cmdmx_core::playback::{CueChange, ListOptions, Mid, MoveInDark, PlaybackChange as Change};

    #[test]
    fn cue_79_playback_options_list_takes_move_in_dark_delay_and_fade() {
        let cmd = parse_command(
            r#"{"v":1,"cmd":"playback.options","id":3,
               "list":{"move_in_dark":"Early","mid_delay":0.5,"mid_fade":3}}"#,
        )
        .unwrap();
        let Command::PlaybackOptions {
            id: 3,
            list: Some(patch),
            ..
        } = cmd
        else {
            panic!("{cmd:?}")
        };
        let o = patch.over(ListOptions::default());
        assert_eq!(o.move_in_dark, MoveInDark::Early);
        assert_eq!((o.mid_delay, o.mid_fade), (0.5, 3.0));
        assert!(o.tracking, "fields left out keep their value (IPC-27)");
        let Command::PlaybackOptions {
            list: Some(patch), ..
        } = parse_command(
            r#"{"v":1,"cmd":"playback.options","id":3,"list":{"move_in_dark":"Late"}}"#,
        )
        .unwrap()
        else {
            panic!()
        };
        let o = patch.over(ListOptions {
            mid_delay: 4.0,
            ..ListOptions::default()
        });
        assert_eq!((o.move_in_dark, o.mid_delay), (MoveInDark::Late, 4.0));
        for bad in [
            r#"{"v":1,"cmd":"playback.options","id":3,"list":{"move_in_dark":"Sometimes"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"list":{"mid_delay":"1"}}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn cue_79_cue_times_takes_mid() {
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"cue.times","id":2,"cue":1,"mid":"Never"}"#),
            Command::CueEdit {
                id: 2,
                cue: q(1.0),
                change: CueChange {
                    mid: Some(Mid::Never),
                    ..CueChange::default()
                }
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"cue.times","id":2,"cues":[1,2],"mid":"List"}"#),
            Command::CueTimes {
                id: 2,
                cues: vec![q(1.0), q(2.0)],
                change: CueChange {
                    mid: Some(Mid::List),
                    ..CueChange::default()
                }
            }
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"cue.times","id":2,"cue":1,"mid":"Always"}"#).is_err()
        );
    }

    #[test]
    fn ipc_78_timeline_commands_parse_in_whole_ms() {
        let ok = |s: &str| parse_command(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"timeline.create","page":9,"slot":1,"name":"A"}"#),
            Command::TimelineCreate {
                handle: Some((9, 1)),
                name: Some("A".into())
            }
        );
        let Command::TimelineSet { change, .. } = ok(
            r#"{"v":1,"cmd":"timeline.set","id":3,"length":225000,"grid":{"bpm":120.0,"first_beat":250},"at_end":"Loop"}"#,
        ) else {
            panic!("not a set");
        };
        assert_eq!(change.length, Some(225.0));
        assert_eq!(change.at_end, Some(AtEnd::Loop));
        assert!(matches!(change.grid, Some(Some(g)) if g.first_beat == 250));
        let Command::TimelineSet { change, .. } =
            ok(r#"{"v":1,"cmd":"timeline.set","id":3,"grid":null}"#)
        else {
            panic!("not a set");
        };
        assert_eq!(change.grid, Some(None));
        let Command::TimelinePut { puts, .. } = ok(r#"{"v":1,"cmd":"timeline.put","id":3,"items":[
                {"playback":1,"start":1500,"points":[[0,0.0],[500,1.0]]},
                {"playback":2,"id":7,"time":2000,"cue":4},{"playback":2,"time":3000,"cue":null}]}"#)
        else {
            panic!("not a put");
        };
        assert_eq!(
            (puts[0].start, puts[0].points.clone()),
            (1.5, Some(vec![(0.0, 0.0), (0.5, 1.0)]))
        );
        assert_eq!((puts[1].id, puts[1].cue), (Some(7), Some(Some(q(4.0)))));
        assert_eq!((puts[2].id, puts[2].cue), (None, Some(None)));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"timeline.move","id":3,"items":[1,2],"by":-500}"#),
            Command::TimelineMove {
                id: 3,
                items: vec![1, 2],
                by: -0.5
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"timeline.seek","id":3,"to":33000}"#),
            Command::TimelineSeek { id: 3, to: 33.0 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"timeline.pause","id":3}"#),
            Command::TimelineTransport {
                id: 3,
                action: Transport::Pause
            }
        );
        for line in [
            r#"{"v":1,"cmd":"timeline.track","id":3,"playback":1,"on":true}"#,
            r#"{"v":1,"cmd":"timeline.remove","id":3,"items":[1]}"#,
            r#"{"v":1,"cmd":"timeline.markers","id":3,"markers":[{"time":1,"name":"x"}]}"#,
            r#"{"v":1,"cmd":"timeline.mute","id":3,"playback":1,"on":false}"#,
            r#"{"v":1,"cmd":"timeline.play","id":3}"#,
            r#"{"v":1,"cmd":"timeline.stop","id":3}"#,
            r#"{"v":1,"cmd":"timeline.create"}"#,
        ] {
            ok(line);
        }
    }

    #[test]
    fn ipc_78_a_broken_timeline_command_is_an_error() {
        for line in [
            r#"{"v":1,"cmd":"timeline.create","page":9}"#,
            r#"{"v":1,"cmd":"timeline.set","id":3,"at_end":"Explode"}"#,
            r#"{"v":1,"cmd":"timeline.set","id":3,"length":1.5}"#,
            r#"{"v":1,"cmd":"timeline.set","id":3,"grid":{"bpm":"x"}}"#,
            r#"{"v":1,"cmd":"timeline.put","id":3,"items":"x"}"#,
            r#"{"v":1,"cmd":"timeline.put","id":3,"items":[{"playback":1}]}"#,
            r#"{"v":1,"cmd":"timeline.put","id":3,"items":[{"playback":1,"points":[[0,1]]}]}"#,
            r#"{"v":1,"cmd":"timeline.put","id":3,"items":[{"playback":1,"time":5,"cue":"x"}]}"#,
            r#"{"v":1,"cmd":"timeline.move","id":3,"items":[1]}"#,
            r#"{"v":1,"cmd":"timeline.remove","id":3,"items":[]}"#,
            r#"{"v":1,"cmd":"timeline.seek","id":3,"to":-1}"#,
            r#"{"v":1,"cmd":"timeline.mute","id":3,"playback":1}"#,
            r#"{"v":1,"cmd":"timeline.nonsense","id":3}"#,
            r#"{"v":1,"cmd":"usage","playback":1,"cues":[]}"#,
            r#"{"v":1,"cmd":"usage","group":1,"cues":[1]}"#,
        ] {
            assert!(parse_command(line).is_err(), "{line}");
        }
    }

    #[test]
    fn tml_03_usage_of_a_list_counts_the_events_on_its_cues() {
        let mut e = mid_engine();
        let id = e.timeline_create(Some((9, 1)), None).unwrap();
        e.timeline_put(
            id,
            &[
                Put {
                    playback: 5,
                    id: None,
                    start: 1.0,
                    points: None,
                    cue: Some(Some(q(2.0))),
                },
                Put {
                    playback: 5,
                    id: None,
                    start: 2.0,
                    points: None,
                    cue: Some(None),
                },
            ],
        )
        .unwrap();
        let Command::Usage(query) =
            parse_command(r#"{"v":1,"cmd":"usage","playback":5,"cues":[2]}"#).unwrap()
        else {
            panic!("not a usage");
        };
        let v = parse(&usage(&e, &query, vec![]).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"usage","playback":5,"cues":[2.0],"places":1,"timelines":1})
        );
        let v = parse(&usage(&e, &Usage::Playback(5), vec![]).unwrap());
        assert_eq!((&v["places"], &v["timelines"]), (&json!(2), &json!(1)));
    }

    #[test]
    fn ipc_78_timecode_commands_parse() {
        let set = |line: &str| parse_command(line);
        assert_eq!(
            set(r#"{"v":1,"cmd":"timecode.set","offset":-120}"#).unwrap(),
            Command::TimecodeSet {
                output: None,
                offset: Some(-120)
            }
        );
        assert_eq!(
            set(r#"{"v":1,"cmd":"timecode.set","output":null}"#).unwrap(),
            Command::TimecodeSet {
                output: Some(None),
                offset: None
            }
        );
        let usb = crate::sound::Output {
            uid: "usb".into(),
            name: "USB Interface".into(),
        };
        assert_eq!(
            set(r#"{"v":1,"cmd":"timecode.set","output":{"uid":"usb","name":"USB Interface"},"offset":0}"#)
                .unwrap(),
            Command::TimecodeSet {
                output: Some(Some(usb)),
                offset: Some(0)
            }
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"timecode.devices"}"#).unwrap(),
            Command::TimecodeDevices
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"timeline.waveform","media":3}"#).unwrap(),
            Command::TimelineWaveform { media: 3 }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"timeline.waveform"}"#).is_err());
        let long = "x".repeat(257);
        for line in [
            r#"{"v":1,"cmd":"timecode.set"}"#.to_string(),
            r#"{"v":1,"cmd":"timecode.set","offset":"x"}"#.into(),
            r#"{"v":1,"cmd":"timecode.set","offset":1.5}"#.into(),
            r#"{"v":1,"cmd":"timecode.set","output":"usb"}"#.into(),
            r#"{"v":1,"cmd":"timecode.set","output":{"uid":""}}"#.into(),
            format!(r#"{{"v":1,"cmd":"timecode.set","output":{{"uid":"{long}"}}}}"#),
            format!(r#"{{"v":1,"cmd":"timecode.set","output":{{"uid":"a","name":"{long}"}}}}"#),
            r#"{"v":1,"cmd":"timecode.set","follow":true}"#.into(),
            r#"{"v":1,"cmd":"timecode.nonsense"}"#.into(),
        ] {
            assert!(parse_command(&line).is_err(), "{line}");
        }
    }

    #[test]
    fn ipc_78_an_assistant_never_touches_the_timecode() {
        assert_eq!(assistant_refusal("timecode.set"), Some(CANNOT));
        assert_eq!(assistant_refusal("timeline.create"), None);
    }

    /// The repository, for the assistant's list as `cmdmx-mcp` builds it.
    fn repo() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
    }

    fn bare(cmd: &str) -> Result<Command, String> {
        parse_command(&json!({"v": 1, "cmd": cmd}).to_string())
    }

    #[test]
    fn ast_03_the_list_knows_exactly_the_commands_the_daemon_parses() {
        let known = crate::assistant_list::known(&repo());
        assert!(known.len() > 200, "{}", known.len());
        // Every word in quotes in this file could be a command, `control.` ones without their family.
        for word in include_str!("ipc.rs").split('"') {
            let name = |s: &str| {
                s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b"._".contains(&b))
            };
            if word.is_empty() || !name(word) {
                continue;
            }
            for cmd in [word.to_string(), format!("control.{word}")] {
                let parsed = !matches!(bare(&cmd), Err(e) if e.starts_with("unknown cmd"));
                assert_eq!(known.contains(&cmd), parsed, "{cmd}");
            }
        }
        for cmd in &known {
            let answer = bare(cmd);
            assert!(
                !matches!(&answer, Err(e) if e.starts_with("unknown cmd")),
                "{cmd}"
            );
        }
    }

    #[test]
    fn ast_03_a_command_listed_without_arguments_takes_none() {
        let list = crate::assistant_list::commands(&repo(), |c| assistant_refusal(c).is_some());
        assert!(list.len() > 180, "{}", list.len());
        for c in &list {
            let name = c["cmd"].as_str().unwrap();
            if c["args"].is_null() {
                let answer = bare(name);
                assert!(answer.is_ok(), "{name} needs arguments: {answer:?}");
            }
        }
    }

    #[test]
    fn cue_79_snapshot_list_and_cues_carry_the_options() {
        let mut e = list_engine();
        let plain = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let p = entry(&plain, 2);
        assert_eq!(p["cues"][0]["mid"], json!("List"), "every cue carries mid");
        e.change_playback(
            2,
            &Change {
                list: Some(ListOptions {
                    move_in_dark: MoveInDark::Early,
                    mid_delay: 0.5,
                    mid_fade: 3.0,
                    ..ListOptions::default()
                }),
                ..Change::default()
            },
        )
        .unwrap();
        e.change_cue(
            2,
            q(2.0),
            &CueChange {
                mid: Some(Mid::Never),
                ..CueChange::default()
            },
        )
        .unwrap();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let p = entry(&v, 2);
        assert_eq!(p["list"]["move_in_dark"], json!("Early"));
        assert_eq!(p["list"]["mid_delay"], json!(0.5));
        assert_eq!(p["list"]["mid_fade"], json!(3.0));
        assert_eq!(p["cues"][0]["mid"], json!("List"));
        assert_eq!(p["cues"][1]["mid"], json!("Never"));
        assert_eq!(p["cue"]["mid_moving"], json!(0));
    }

    /// `list_engine()` plus spot 3 (Dimmer on 3, Pan on 4) and list 5 on 1.5 with Move In Dark
    /// Early, no delay and a 1 s fade: Q1 the spot lit at Pan 0, Q2 dark, Q3 lit at Pan full.
    fn mid_engine() -> Engine {
        let mut e = list_engine();
        e.add_profile(
            "spot",
            Profile::from_attributes(vec![
                AttributeDef::new("Dimmer", AttributeGroup::I, AttributeKind::Htp, 1),
                AttributeDef::new("Pan", AttributeGroup::P, AttributeKind::Ltp, 2),
            ]),
        )
        .unwrap();
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 3,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "spot".into(),
            mode: None,
            universe: 1,
            address: 3,
        })
        .unwrap();
        let spot = |dimmer: f32, pan: f32| {
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(3),
                BTreeMap::from([
                    ("Dimmer".to_string(), dimmer.into()),
                    ("Pan".to_string(), pan.into()),
                ]),
            )])
        };
        let mut dark = BTreeMap::new();
        dark.insert(
            cmdmx_core::programmer::Item::fixture(3),
            BTreeMap::from([("Dimmer".to_string(), 0.0.into())]),
        );
        let q2 = Cue {
            number: q(2.0),
            ..Cue::new(dark)
        };
        let q3 = Cue {
            number: q(3.0),
            ..Cue::new(spot(1.0, 1.0))
        };
        e.add_playback(Playback {
            cues: vec![Cue::new(spot(1.0, 0.0)), q2, q3],
            list: ListOptions {
                move_in_dark: MoveInDark::Early,
                mid_delay: 0.0,
                mid_fade: 1.0,
                ..ListOptions::default()
            },
            ..Playback::new(5, 1, 5, BTreeMap::new())
        });
        e
    }

    #[test]
    fn cue_79_the_live_cue_carries_mid_moving() {
        let mut e = mid_engine();
        e.set_fader(5, 1.0, 0.0).unwrap();
        let mut t = 0.0;
        while t < 0.5 {
            e.tick(t);
            t += 0.025;
        }
        let mut published = Published::new(&e, &[], &show_state());
        e.cuelist(Some(5), cmdmx_core::playback::ListAction::Go, t)
            .unwrap();
        while t < 1.0 {
            e.tick(t);
            t += 0.025;
        }
        assert_eq!(
            e.list_live(5).unwrap().mid_moving,
            1,
            "the spot moves in the dark"
        );
        let d = published.diff(&e, &[], &show_state());
        let live: Vec<Value> = (d.iter().map(|m| parse(m)))
            .filter(|m| m["type"] == json!("playback") && m["id"] == json!(5))
            .collect();
        assert_eq!(
            live.last().unwrap()["cue"]["mid_moving"],
            json!(1),
            "{live:?}"
        );
        while t < 2.0 {
            e.tick(t);
            t += 0.025;
        }
        let d = published.diff(&e, &[], &show_state());
        let live: Vec<Value> = (d.iter().map(|m| parse(m)))
            .filter(|m| m["type"] == json!("playback") && m["id"] == json!(5))
            .collect();
        assert_eq!(
            live.last().unwrap()["cue"]["mid_moving"],
            json!(0),
            "{live:?}"
        );
    }

    #[test]
    fn cue_41_bad_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"cuelist.go","id":"two"}"#,
            r#"{"v":1,"cmd":"cuelist.goto","id":2}"#,
            r#"{"v":1,"cmd":"cuelist.next","cue":"x"}"#,
            r#"{"v":1,"cmd":"cuelist.goto","cue":2.0001}"#,
            r#"{"v":1,"cmd":"cuelist.connect"}"#,
            r#"{"v":1,"cmd":"playback.button","id":2,"button":"middle","on":true}"#,
            r#"{"v":1,"cmd":"playback.button","id":2,"button":"upper"}"#,
            r#"{"v":1,"cmd":"playback.tap"}"#,
            r#"{"v":1,"cmd":"playback.bpm","id":3}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"mode":"Append","cue":3}"#,
            r#"{"v":1,"cmd":"playback.record","page":1,"slot":2,"update_mode":"Sideways"}"#,
            r#"{"v":1,"cmd":"playback.options","id":2,"kind":"Song"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"chase":{"direction":"Sideways"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"list":"Loop"}"#,
            r#"{"v":1,"cmd":"cue.times","id":2,"fade_in":3}"#,
            r#"{"v":1,"cmd":"cue.times","id":2,"cue":2,"link":{"type":"Later"}}"#,
            r#"{"v":1,"cmd":"cue.legend","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.track","id":2,"cue":2,"track":"Hold"}"#,
            r#"{"v":1,"cmd":"cue.delete","id":2}"#,
            r#"{"v":1,"cmd":"cue.renumber","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.renumber_all"}"#,
            r#"{"v":1,"cmd":"cue.copy","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.view","id":2}"#,
            r#"{"v":1,"cmd":"cue.remove","id":2,"cue":2}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Tempo"}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"kind":"Bpm"}"#,
            r#"{"v":1,"cmd":"settings.playback","handle_buttons":"Avolites"}"#,
            r#"{"v":1,"cmd":"settings.playback","update_mode":"Sideways"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_54_usage_parses_either_a_palette_or_fixtures() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"usage","palette":12}"#).unwrap(),
            Command::Usage(Usage::Palette(12))
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"usage","fixtures":[101,102]}"#).unwrap(),
            Command::Usage(Usage::Fixtures(vec![101, 102]))
        );
        for bad in [
            r#"{"v":1,"cmd":"usage"}"#,
            r#"{"v":1,"cmd":"usage","palette":12,"fixtures":[101]}"#,
            r#"{"v":1,"cmd":"usage","palette":"12"}"#,
            r#"{"v":1,"cmd":"usage","palette":-1}"#,
            r#"{"v":1,"cmd":"usage","fixtures":101}"#,
            r#"{"v":1,"cmd":"usage","fixtures":["a"]}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_54_the_messages() {
        let e = engine_with_palettes();
        let v = parse(&usage(&e, &Usage::Palette(5), vec![]).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"usage","palette":5,"cues":0,"playbacks":0,"controls":[]})
        );
        assert!(usage(&e, &Usage::Palette(77), vec![]).is_err());
        let v = parse(&usage(&e, &Usage::Fixtures(vec![999, 998]), vec![]).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"usage","fixtures":[999,998],"groups":0,"cues":0,"playbacks":0,
                "palettes":0,"empty_groups":0,"empty_cues":0})
        );
    }

    #[test]
    fn ipc_54_a_cell_counts_for_its_fixture() {
        use cmdmx_core::playback::PlaybackRecord;
        let mut e = cell_engine();
        e.execute_command(&["9", ".", "2", "@", "50", "Enter"])
            .unwrap();
        e.record_playback(&PlaybackRecord::at(1, 2)).unwrap();
        let v = parse(&usage(&e, &Usage::Fixtures(vec![9]), vec![]).unwrap());
        assert_eq!(
            (&v["cues"], &v["playbacks"], &v["empty_cues"]),
            (&json!(1), &json!(1), &json!(1)),
            "{v}"
        );
    }

    #[test]
    fn ipc_60_why_and_usage_detail_parse() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"why","fixture":201}"#).unwrap(),
            Command::Why(201)
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"usage","fixtures":[9],"detail":true}"#).unwrap(),
            Command::Usage(Usage::Detail(9))
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"usage","fixtures":[9],"detail":false}"#).unwrap(),
            Command::Usage(Usage::Fixtures(vec![9]))
        );
        for bad in [
            r#"{"v":1,"cmd":"why"}"#,
            r#"{"v":1,"cmd":"why","fixture":"201"}"#,
            r#"{"v":1,"cmd":"usage","fixtures":[1,2],"detail":true}"#,
            r#"{"v":1,"cmd":"usage","palette":12,"detail":true}"#,
            r#"{"v":1,"cmd":"usage","fixtures":[1],"detail":"yes"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_58_the_snapshot_carries_the_output() {
        let mut e = engine();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["output"],
            json!([{"id":1,"i":1.0,"rgb":null,"source":"1.1","tracked":false,"effect":false}])
        );
    }

    #[test]
    fn ipc_75_output_watch_all_lines_parses() {
        use crate::live::View;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"output.watch","view":"dmx","lines":"all"}"#).unwrap(),
            Command::OutputWatch(Some(View::DmxAll))
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"output.watch","view":"dmx","lines":"some"}"#).is_err()
        );
    }

    #[test]
    fn ipc_59_output_watch_parses() {
        use crate::live::View;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"output.watch","view":"grid"}"#).unwrap(),
            Command::OutputWatch(Some(View::Grid))
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"output.watch","view":"dmx","line":2}"#).unwrap(),
            Command::OutputWatch(Some(View::Dmx(2)))
        );
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"output.watch","view":null}"#).unwrap(),
            Command::OutputWatch(None)
        );
        for bad in [
            r#"{"v":1,"cmd":"output.watch"}"#,
            r#"{"v":1,"cmd":"output.watch","view":"dmx"}"#,
            r#"{"v":1,"cmd":"output.watch","view":"dmx","line":0}"#,
            r#"{"v":1,"cmd":"output.watch","view":"stage"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_60_the_why_message() {
        let mut e = engine(); // fixture 1, playback 1 on 1.1 at Dimmer 1.0
        e.add_playback(Playback::new(
            2,
            1,
            2,
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(1),
                BTreeMap::from([("Dimmer".to_string(), 0.4.into())]),
            )]),
        ));
        e.set_playback_legend(1, "Dienst", None, None).unwrap();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.set_fader(2, 1.0, 0.0).unwrap();
        e.select_fixture(1).unwrap();
        e.record_group(3).unwrap();
        e.clear_selection();
        let master = e.record_group_master(1, 8, 3).unwrap();
        e.set_playback_legend(master, "Zaal", None, None).unwrap();
        e.set_fader(master, 0.0, 0.0).unwrap();
        e.tick(0.0);
        let v = parse(&why(&e, 1).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"why","fixture":1,"attributes":[{"name":"Dimmer","value":0.0,
                "base":{"source":"Dienst","playback":1,"cue":null,"from":null,"value":1.0,
                    "tracked":false,"palette":null},
                "others":[{"source":"1.2","value":0.4}],
                "modifiers":[{"kind":"master","playback":master,"legend":"Zaal","mode":"Scale",
                    "level":0.0,"enabled":true}]}]})
        );
        assert_eq!(
            why(&e, 999).unwrap_err(),
            cmdmx_core::CoreError::UnknownFixture(999)
        );
    }

    #[test]
    fn ipc_68_why_names_the_cue_that_stored_a_tracked_value() {
        let mut e = engine(); // fixture 1, playback 1 on 1.1 at Dimmer 1.0
        e.set_fader(1, 0.0, 0.0).unwrap();
        let q = |n| CueNumber::new(n).unwrap();
        let level = |l: f32| {
            BTreeMap::from([(
                cmdmx_core::programmer::Item::fixture(1),
                BTreeMap::from([("Dimmer".to_string(), l.into())]),
            )])
        };
        e.add_playback(Playback {
            cues: vec![
                Cue {
                    number: q(1.0),
                    ..Cue::new(level(0.6))
                },
                Cue {
                    number: q(2.0),
                    ..Cue::new(BTreeMap::new())
                },
            ],
            ..Playback::new(2, 1, 2, BTreeMap::new())
        });
        e.set_playback_legend(2, "Lied", None, None).unwrap();
        e.set_fader(2, 1.0, 0.0).unwrap();
        e.cuelist(Some(2), cmdmx_core::playback::ListAction::Goto(q(2.0)), 1.0)
            .unwrap();
        e.tick(1.0);
        let v = parse(&why(&e, 1).unwrap());
        let base = &v["attributes"][0]["base"];
        assert_eq!(base["source"], "Lied", "{v}");
        assert_eq!(base["cue"], 2.0);
        assert_eq!(base["from"], 1.0);
        assert_eq!(base["tracked"], true);
    }

    #[test]
    fn ipc_69_patch_macro_parses() {
        use cmdmx_core::profile::Macro;
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.macro","ids":[3,4],"macro":"lamp_off"}"#),
            Command::PatchMacro {
                ids: vec![3, 4],
                r#macro: Macro::LampOff,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.macro","id":3,"macro":"reset"}"#),
            Command::PatchMacro {
                ids: vec![3],
                r#macro: Macro::Reset,
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"patch.macro","ids":[3]}"#,
            r#"{"v":1,"cmd":"patch.macro","macro":"lamp_on"}"#,
            r#"{"v":1,"cmd":"patch.macro","ids":[3],"macro":"strike"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    /// IPC-69 (OUT-44, OUT-45): the RDM commands; `rdm.discover` becomes an ask on the client thread.
    #[test]
    fn ipc_69_rdm_commands_parse() {
        use crate::rdm::Set;
        use cmdmx_protocols::rdm::Uid;
        let uid = Uid::new(0x4150, 0x2A);
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"rdm.discover"}"#),
            Command::RdmDiscover { node: None }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"rdm.discover","node":2}"#),
            Command::RdmDiscover { node: Some(2) }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"rdm.identify","uid":"4150:0000002A","on":true}"#),
            Command::Rdm {
                uid,
                set: Set::Identify(true)
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"rdm.address","uid":"4150:0000002a","address":512}"#),
            Command::Rdm {
                uid,
                set: Set::Address(512)
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"rdm.personality","uid":"4150:0000002A","personality":3}"#),
            Command::Rdm {
                uid,
                set: Set::Personality(3)
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.rdm","uids":["4150:0000002A"],"profile":"Generic/Dimmer","mode":"1 channel"}"#
            ),
            Command::PatchRdm {
                uids: vec![uid],
                profile: Some("Generic/Dimmer".into()),
                mode: Some("1 channel".into()),
                adds: Vec::new(),
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.rdm","uids":["4150:0000002A"]}"#),
            Command::PatchRdm {
                uids: vec![uid],
                profile: None,
                mode: None,
                adds: Vec::new(),
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"rdm.discover","node":"two"}"#,
            r#"{"v":1,"cmd":"rdm.identify","uid":"4150:0000002A"}"#,
            r#"{"v":1,"cmd":"rdm.identify","uid":"4150-2A","on":true}"#,
            r#"{"v":1,"cmd":"rdm.address","uid":"4150:0000002A","address":0}"#,
            r#"{"v":1,"cmd":"rdm.address","uid":"4150:0000002A","address":513}"#,
            r#"{"v":1,"cmd":"rdm.personality","uid":"4150:0000002A","personality":0}"#,
            r#"{"v":1,"cmd":"rdm.personality","uid":"4150:0000002A","personality":256}"#,
            r#"{"v":1,"cmd":"patch.rdm","uids":[]}"#,
            r#"{"v":1,"cmd":"patch.rdm","uids":["nope"]}"#,
            r#"{"v":1,"cmd":"patch.rdm"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_69_profile_slots_and_why_carry_the_macro() {
        use cmdmx_core::profile::Macro;
        const LAMP: &str = r#"{"manufacturer":"T","model":"Lamp","source":"user","modes":[{"name":"2ch",
          "footprint":2,"attributes":[{"name":"Dimmer","group":"I","kind":"Htp","channel":1},
          {"name":"Control","group":"S","kind":"Ltp","channel":2,"slots":[{"name":"Idle","from":0,"to":9},
          {"name":"Lamp on","from":20,"to":29,"macro":"lamp_on","hold":2.5}]}]}]}"#;
        let mut e = engine();
        e.add_profile("T/Lamp", Profile::from_json(LAMP).unwrap())
            .unwrap();
        let id = e
            .patch_add(&cmdmx_core::patch::PatchAdd {
                profile: "T/Lamp".into(),
                mode: None,
                count: 1,
                universe: 1,
                address: Some(10),
                number: Some(7),
            })
            .unwrap()[0];
        let v = parse(&patch_profile(&e, "T/Lamp").unwrap());
        assert_eq!(
            v["profile"]["modes"][0]["attributes"][1]["slots"][1],
            json!({"name":"Lamp on","from":20,"to":29,"macro":"lamp_on","hold":2.5})
        );
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let fixtures = v["fixtures"].as_array().unwrap();
        let lamp = fixtures.iter().find(|f| f["id"] == id).unwrap();
        assert_eq!(lamp["macros"], json!(["lamp_on"]));
        let dimmer = fixtures.iter().find(|f| f["id"] == 1).unwrap();
        assert!(dimmer.get("macros").is_none(), "left out when none");
        e.patch_macro(&[id], Macro::LampOn, 10.0).unwrap();
        e.tick(10.0);
        let v = parse(&why(&e, id).unwrap());
        let control = (v["attributes"].as_array().unwrap().iter())
            .find(|a| a["name"] == "Control")
            .unwrap();
        assert_eq!(
            control["modifiers"],
            json!([{"kind":"macro","macro":"lamp_on","until":12.5}]),
            "{v}"
        );
    }

    #[test]
    fn ipc_69_snapshot_and_why_carry_curve_and_frozen() {
        use cmdmx_core::patch::{BehaviourEdit, Curve};
        let mut e = engine(); // fixture 1, playback 1 on 1.1 at Dimmer 1.0
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.tick(0.0);
        e.patch_freeze(&[1], None, true).unwrap();
        let square = BehaviourEdit {
            curve: Some(Curve::Square),
            ..Default::default()
        };
        e.patch_behaviour(&[1], "Dimmer", &square).unwrap();
        e.set_fader(1, 0.0, 0.025).unwrap();
        e.tick(0.025);
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["fixtures"][0]["behaviour"],
            json!({"Dimmer":{"curve":"square","frozen":1.0}})
        );
        let v = parse(&why(&e, 1).unwrap());
        assert_eq!(v["attributes"][0]["value"], 1.0, "{v}");
        assert_eq!(
            v["attributes"][0]["modifiers"],
            json!([{"kind":"frozen","value":1.0}])
        );
    }

    #[test]
    fn ipc_60_why_names_programmer_held_default_and_the_grand_master() {
        let mut e = engine();
        e.set_grand_master(0.5).unwrap();
        e.set_fader(1, 1.0, 0.0).unwrap();
        e.tick(0.0);
        let v = parse(&why(&e, 1).unwrap());
        assert_eq!(
            v["attributes"][0]["modifiers"],
            json!([{"kind":"grand_master","level":0.5}])
        );
        e.set_fader(1, 0.0, 0.0).unwrap();
        e.tick(0.025);
        let v = parse(&why(&e, 1).unwrap());
        assert_eq!(
            v["attributes"][0]["base"]["source"],
            json!(null),
            "dark by default"
        );
        e.select_fixture(1).unwrap();
        e.set_programmer_value(1, "Dimmer", 0.6).unwrap();
        e.tick(0.05);
        let v = parse(&why(&e, 1).unwrap());
        assert_eq!(v["attributes"][0]["base"]["source"], "Programmer");
        assert_eq!(v["attributes"][0]["base"]["playback"], json!(null));
    }

    #[test]
    fn ipc_60_usage_detail_lists_cues_palettes_and_groups() {
        let mut e = list_engine(); // list 2 on 1.2: Q1 fixture 1, Q2 "Welcome" fixture 2
        e.select_fixture(2).unwrap();
        e.record_group(3).unwrap();
        e.set_group_legend(3, "Fresnels").unwrap();
        e.clear_selection();
        let v = parse(&usage(&e, &Usage::Detail(2), vec![]).unwrap());
        assert_eq!(v["type"], "usage");
        assert_eq!(v["fixtures"], json!([2]));
        assert_eq!(
            v["cues"],
            json!([{"playback":2,"cue":2.0,"legend":"Welcome"}])
        );
        assert_eq!(v["groups"], json!([{"id":3,"legend":"Fresnels"}]));
        assert_eq!(v["palettes"], json!([]));
        assert_eq!(v["playbacks"], 1);
        assert!(usage(&e, &Usage::Detail(999), vec![]).is_err());
    }

    #[test]
    fn cue_54_cue_view_message() {
        let e = list_engine();
        let v = parse(&cue_view(&e, 2, q(2.0)).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"cue.view","playback":2,"cue":2.0,"fixtures":[
                {"fixture":1,"values":{"Dimmer":{"value":1.0,"from":1.0}}},
                {"fixture":2,"values":{"Dimmer":{"value":0.5,"from":2.0}}}]})
        );
        assert!(cue_view(&e, 2, q(9.0)).is_err());
        assert!(cue_view(&e, 9, q(1.0)).is_err());
    }

    #[test]
    fn cue_59_cue_view_lists_the_effects() {
        let mut e = list_engine();
        e.select_fixture(1).unwrap();
        e.select_fixture(2).unwrap();
        let entry = e
            .effect_apply(&EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: None,
            })
            .unwrap();
        let record = PlaybackRecord {
            cue: Some(q(3.0)),
            ..PlaybackRecord::at(1, 2)
        };
        e.record_playback(&record).unwrap();
        e.clear();
        e.clear();
        let v = parse(&cue_view(&e, 2, q(3.0)).unwrap());
        assert_eq!(
            v["effects"],
            json!([{"entry":entry,"shape":{"Wave":"Sine"},"attributes":["Dimmer"],
                    "members":[1,2],"from":3.0}])
        );
        assert!(
            parse(&cue_view(&e, 2, q(2.0)).unwrap())
                .get("effects")
                .is_none(),
            "absent when the cue has none"
        );
    }

    #[test]
    fn cue_59_remove_effect_parses() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"cue.remove_effect","id":2,"cue":2,"entry":7}"#),
            Ok(Command::CueRemoveEffect {
                id: 2,
                entry: 7,
                ..
            })
        ));
        assert!(parse_command(r#"{"v":1,"cmd":"cue.remove_effect","id":2,"cue":2}"#).is_err());
    }

    #[test]
    fn cue_59_removing_an_effect_alone_sends_the_whole_list() {
        // As VS2-39: the open Cue view asks again on the delta, also after Undo.
        let mut e = list_engine();
        e.select_fixture(1).unwrap();
        let entry = e
            .effect_apply(&EffectApply::Shape {
                shape: Shape::Wave(Wave::Sine),
                attribute: None,
            })
            .unwrap();
        let record = PlaybackRecord {
            cue: Some(q(3.0)),
            ..PlaybackRecord::at(1, 2)
        };
        e.record_playback(&record).unwrap();
        e.clear();
        e.clear();
        e.tick(0.0);
        let mut history = cmdmx_core::undo::History::default();
        let mut published = Published::new(&e, &[], &show_state());
        (history.edit(&mut e, "Remove cue effect", None, |e| {
            e.remove_cue_effect(2, q(3.0), entry)
        }))
        .unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "playbacks").len(), 1, "remove: {d:?}");
        history.undo(&mut e).unwrap();
        e.tick(0.05);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "playbacks").len(), 1, "undo: {d:?}");
    }

    #[test]
    fn cue_61_cue_view_shows_what_is_off() {
        let mut e = list_engine();
        let item = cmdmx_core::programmer::Item::fixture(2);
        e.set_cue_off(2, q(2.0), item, None, true).unwrap();
        let v = parse(&cue_view(&e, 2, q(2.0)).unwrap());
        assert_eq!(
            v["fixtures"],
            json!([{"fixture":1,"values":{"Dimmer":{"value":1.0,"from":1.0}}},
                   {"fixture":2,"values":{},"dormant":{"Dimmer":{"value":0.5}}}]),
            "an item holding only dormant values keeps its row"
        );
    }

    #[test]
    fn ipc_57_playback_include_parses() {
        let plain = parse_command(r#"{"v":1,"cmd":"playback.include","id":2}"#);
        assert!(matches!(
            plain,
            Ok(Command::PlaybackInclude {
                id: 2,
                cue: None,
                mask: None
            })
        ));
        let full =
            parse_command(r#"{"v":1,"cmd":"playback.include","id":2,"cue":3.5,"mask":["I","FX"]}"#);
        let Ok(Command::PlaybackInclude {
            cue: Some(cue),
            mask: Some(mask),
            ..
        }) = full
        else {
            panic!("{full:?}");
        };
        assert_eq!(cue.as_f64(), 3.5);
        assert_eq!(mask, [AttributeGroup::I, AttributeGroup::Fx]);
        for bad in [
            r#"{"v":1,"cmd":"playback.include"}"#,
            r#"{"v":1,"cmd":"playback.include","id":2,"cue":"x"}"#,
            r#"{"v":1,"cmd":"playback.include","id":2,"mask":["Z"]}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_57_update_parses() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"update.targets"}"#),
            Ok(Command::UpdateTargets)
        ));
        let full = parse_command(
            r#"{"v":1,"cmd":"update","playbacks":[{"id":1,"cue":3.5}],"palettes":[12],"update_mode":"CueOnly"}"#,
        );
        let Ok(Command::Update {
            playbacks,
            palettes,
            update_mode,
        }) = full
        else {
            panic!("{full:?}");
        };
        assert_eq!(playbacks[0].id, 1);
        assert_eq!(playbacks[0].cue.as_f64(), 3.5);
        assert_eq!(palettes, [12]);
        assert_eq!(update_mode, Some(UpdateMode::CueOnly));
        let empty = parse_command(r#"{"v":1,"cmd":"update"}"#);
        assert!(
            matches!(empty, Ok(Command::Update { ref playbacks, ref palettes, update_mode: None })
                if playbacks.is_empty() && palettes.is_empty()),
            "the engine refuses no targets: {empty:?}"
        );
        for bad in [
            r#"{"v":1,"cmd":"update","playbacks":[{"id":1}]}"#,
            r#"{"v":1,"cmd":"update","playbacks":[{"cue":1}]}"#,
            r#"{"v":1,"cmd":"update","playbacks":1}"#,
            r#"{"v":1,"cmd":"update","palettes":["x"]}"#,
            r#"{"v":1,"cmd":"update","update_mode":"Sideways"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_57_update_targets_answer() {
        let engine = Engine::new(Settings::default());
        let got: serde_json::Value = serde_json::from_str(&update_targets(&engine)).unwrap();
        assert_eq!(got["type"], "update.targets");
        assert_eq!(got["v"], 1);
        assert_eq!(got["playbacks"], serde_json::json!([]));
        assert_eq!(got["palettes"], serde_json::json!([]));
    }

    #[test]
    fn prg_97_group_record_takes_a_mode() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"group.record","group":5}"#),
            Ok(Command::RecordGroup {
                group: 5,
                mode: None
            })
        ));
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"group.record","group":5,"mode":"Replace"}"#),
            Ok(Command::RecordGroup {
                group: 5,
                mode: Some(GroupRecordMode::Replace)
            })
        ));
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"group.record","group":5,"mode":"Merge"}"#),
            Ok(Command::RecordGroup {
                group: 5,
                mode: Some(GroupRecordMode::Merge)
            })
        ));
        assert!(
            parse_command(r#"{"v":1,"cmd":"group.record","group":5,"mode":"Append"}"#).is_err()
        );
        assert!(parse_command(r#"{"v":1,"cmd":"group.record","group":5,"mode":1}"#).is_err());
    }

    #[test]
    fn cue_62_ipc_57_playback_record_takes_a_kind() {
        for (kind, want) in [("Chase", Kind::Chase), ("Cues", Kind::Cues)] {
            let json =
                format!(r#"{{"v":1,"cmd":"playback.record","page":1,"slot":2,"kind":"{kind}"}}"#);
            let Ok(Command::PlaybackRecord(record)) = parse_command(&json) else {
                panic!("{json}");
            };
            assert_eq!(record.kind, Some(want));
        }
        for bad in ["BpmMaster", "RateMaster", "GroupMaster", "Memory"] {
            let json =
                format!(r#"{{"v":1,"cmd":"playback.record","page":1,"slot":2,"kind":"{bad}"}}"#);
            assert!(parse_command(&json).is_err(), "{json}");
        }
    }

    #[test]
    fn ipc_57_cue_off_parses() {
        let on = parse_command(
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"fixture":"901.2","off":false}"#,
        );
        assert!(matches!(
            on,
            Ok(Command::CueOff {
                id: 2,
                attribute: None,
                off: false,
                ..
            })
        ));
        let off = parse_command(
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"fixture":201,"attribute":"Dimmer","off":true}"#,
        );
        assert!(matches!(off, Ok(Command::CueOff { off: true, .. })));
        for bad in [
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"fixture":201}"#,
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"off":true}"#,
            r#"{"v":1,"cmd":"cue.off","id":2,"cue":2,"fixture":201,"off":1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn cue_54_a_change_of_cue_values_alone_sends_the_whole_list() {
        // VS2-39: Q1 of list 3 holds two dimmers, so removing one leaves the groups as they were.
        let mut e = list_engine();
        let mut values = dimmer(1, 1.0);
        values.extend(dimmer(2, 0.5));
        e.add_playback(Playback {
            cues: vec![Cue::new(values)],
            ..Playback::new(3, 1, 3, BTreeMap::new())
        });
        let mut history = cmdmx_core::undo::History::default();
        let mut published = Published::new(&e, &[], &show_state());
        let item = cmdmx_core::programmer::Item::fixture(2);
        (history.edit(&mut e, "Remove cue value", None, |e| {
            e.remove_cue_value(3, q(1.0), item, Some("Dimmer"))
        }))
        .unwrap();
        e.tick(0.0);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "playbacks").len(), 1, "remove: {d:?}");
        history.undo(&mut e).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "playbacks").len(), 1, "undo: {d:?}");
        e.tick(0.05);
        assert!(published.diff(&e, &[], &show_state()).is_empty());
    }

    #[test]
    fn ipc_25_stamp_sets_the_receive_time_of_taps_and_buttons_only() {
        let tap = parse_command(r#"{"v":1,"cmd":"playback.tap","id":3}"#).unwrap();
        assert_ne!(stamp(tap.clone(), 1.5), tap, "a tap carries its time");
        let button =
            parse_command(r#"{"v":1,"cmd":"playback.button","id":3,"button":"upper","on":true}"#)
                .unwrap();
        assert_ne!(stamp(button.clone(), 1.5), button);
        let connect = parse_command(r#"{"v":1,"cmd":"cuelist.connect","id":2}"#).unwrap();
        assert_eq!(stamp(connect.clone(), 1.5), connect);
    }

    #[test]
    fn fx_68_playback_options_take_shape_behaviour() {
        use cmdmx_core::playback::ShapeBehaviour;
        let c = parse_command(r#"{"v":1,"cmd":"playback.options","id":1,"shape_behaviour":"Ltp"}"#)
            .unwrap();
        assert_eq!(
            c,
            Command::PlaybackChange {
                id: 1,
                change: PlaybackChange {
                    shape_behaviour: Some(ShapeBehaviour::Ltp),
                    ..PlaybackChange::default()
                }
            }
        );
        assert!(parse_command(
            r#"{"v":1,"cmd":"playback.options","id":1,"shape_behaviour":"Global"}"#
        )
        .is_err());
        let mut e = engine();
        crate::apply(&mut e, c, 0.0).unwrap();
        assert_eq!(e.playback(1).unwrap().shape_behaviour, ShapeBehaviour::Ltp);
    }

    #[test]
    fn fx_46_48_shape_size_and_mask_shapes_parse() {
        use cmdmx_core::playback::ShapeSize;
        let c = parse_command(r#"{"v":1,"cmd":"playback.options","id":3,"shape_size":"Fixed","mask_shapes":["P","G"]}"#)
            .unwrap();
        assert_eq!(
            c,
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange {
                    shape_size: Some(ShapeSize::Fixed),
                    mask_shapes: Some(vec![AttributeGroup::P, AttributeGroup::G]),
                    ..PlaybackChange::default()
                }
            }
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"playback.options","id":3,"shape_size":"Big"}"#).is_err()
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"playback.options","id":3,"mask_shapes":"P"}"#).is_err()
        );
    }

    #[test]
    fn fx_47_swop_shapes_parses() {
        use cmdmx_core::playback::SwopShapes;
        let set = parse_command(r#"{"v":1,"cmd":"settings.playback","swop_shapes":"Intensity"}"#)
            .unwrap();
        let Command::SettingsPlayback(change) = set else {
            panic!("{set:?}")
        };
        assert_eq!(change.swop_shapes, Some(SwopShapes::Intensity));
        assert!(
            parse_command(r#"{"v":1,"cmd":"settings.playback","swop_shapes":"Some"}"#).is_err()
        );
    }

    #[test]
    fn cue_68_a_go_carries_its_receive_time_and_go_guard_parses() {
        let go = parse_command(r#"{"v":1,"cmd":"cuelist.go"}"#).unwrap();
        assert_ne!(stamp(go.clone(), 1.5), go, "a Go carries its time");
        let set = parse_command(r#"{"v":1,"cmd":"settings.playback","go_guard":1.5}"#).unwrap();
        assert_eq!(
            set,
            Command::SettingsPlayback(PlaybackSettingsChange {
                go_guard: Some(1.5),
                ..PlaybackSettingsChange::default()
            })
        );
        assert!(parse_command(r#"{"v":1,"cmd":"settings.playback","go_guard":"half"}"#).is_err());
    }

    // ---- VS3-07: group masters over IPC (GRM-15, IPC-29) --------------------------------------

    /// `engine()` with fixture 1 in group 6 and a group master for it on 1.8.
    fn group_master_engine() -> (Engine, PlaybackId) {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        e.record_group(6).unwrap();
        let id = e.record_group_master(1, 8, 6).unwrap();
        (e, id)
    }

    fn deltas(d: &[String], kind: &str) -> Vec<Value> {
        d.iter()
            .map(|m| parse(m))
            .filter(|m| m["type"] == json!(kind))
            .collect()
    }

    #[test]
    fn grm_15_group_master_entry_has_kind_master_and_buttons() {
        let (e, id) = group_master_engine();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        let m = entry(&v, u64::from(id));
        assert_eq!(m["kind"], json!("GroupMaster"));
        assert_eq!(
            m["master"],
            json!({"group":6,"mode":"Scale","scale":100,"enabled":true,"level":1.0})
        );
        assert_eq!(m["buttons"], json!(["None", "Flash"]));
        assert_eq!(m["level"], json!(1.0), "the live level is the fader");
    }

    #[test]
    fn ipc_29_a_group_master_fader_move_sends_only_the_small_delta() {
        let (mut e, id) = group_master_engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_fader(id, 0.5, 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(deltas(&d, "playbacks").is_empty(), "{d:?}");
        let small = deltas(&d, "playback");
        assert_eq!(small.len(), 1, "{d:?}");
        assert_eq!(small[0]["level"], json!(0.5));

        // Disabling is a stored change: the whole list, with the locked level.
        let Some(Master::Group(mut m)) = e.playback(id).unwrap().master.clone() else {
            panic!()
        };
        m.enabled = false;
        e.change_playback(
            id,
            &PlaybackChange {
                master: Some(Master::Group(m)),
                ..Default::default()
            },
        )
        .unwrap();
        let d = published.diff(&e, &[], &show_state());
        let whole = deltas(&d, "playbacks");
        assert_eq!(whole.len(), 1, "{d:?}");
        let master = &entry(&whole[0], u64::from(id))["master"];
        assert_eq!(
            (&master["enabled"], &master["level"]),
            (&json!(false), &json!(0.5))
        );

        // A disabled master's fader moves the live level only.
        e.set_fader(id, 0.2, 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(deltas(&d, "playbacks").is_empty(), "{d:?}");
        assert_eq!(deltas(&d, "playback")[0]["level"], json!(0.2));
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(entry(&v, u64::from(id))["master"]["level"], json!(0.5));
    }

    #[test]
    fn grm_22_holding_rides_on_the_entry_and_the_small_delta() {
        let (mut e, id) = group_master_engine();
        let mut published = Published::new(&e, &[], &show_state());
        let snap = |e: &Engine| {
            parse(&snapshot(
                e,
                &[],
                &show_state(),
                &UndoInfo::default(),
                &serde_json::Value::Null,
                &[],
                false,
                &serde_json::Value::Null,
                false,
            ))
        };
        assert_eq!(entry(&snap(&e), u64::from(id))["holding"], json!(false));
        e.set_fader(id, 0.0, 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(deltas(&d, "playbacks").is_empty(), "{d:?}");
        assert_eq!(deltas(&d, "playback")[0]["holding"], json!(true));
        assert_eq!(entry(&snap(&e), u64::from(id))["holding"], json!(true));
        let others = snap(&e)["playbacks"].as_array().unwrap().clone();
        assert!(
            others
                .iter()
                .filter(|p| p["kind"] != json!("GroupMaster"))
                .all(|p| p.get("holding").is_none()),
            "only a group master carries it"
        );
    }

    #[test]
    fn grm_21_ipc_57_master_group_parses() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"master.group","id":4,"group":6}"#),
            Ok(Command::MasterGroup { id: 4, group: 6 })
        ));
        for bad in [
            r#"{"v":1,"cmd":"master.group","id":4}"#,
            r#"{"v":1,"cmd":"master.group","group":6}"#,
            r#"{"v":1,"cmd":"master.group","id":4,"group":"six"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn grm_15_group_master_commands_parse() {
        for good in [
            r#"{"v":1,"cmd":"master.record","page":1,"slot":8,"kind":"Group","group":6}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"Htp"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"scale":200}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"enabled":false}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"TakeOver","scale":1000,
                "enabled":true}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"Limit"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"Scale"}}"#,
        ] {
            assert!(
                parse_command(good).is_ok(),
                "{good}: {:?}",
                parse_command(good)
            );
        }
        for bad in [
            r#"{"v":1,"cmd":"master.record","page":1,"slot":8,"kind":"Group"}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":8,"kind":"Group","group":"six"}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":8,"kind":"Group","group":6,"number":1}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"Dim"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"mode":"Unknown"}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"level":0.5}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"group":2}}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"enabled":"no"}}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- undo (VS5-02: IPC-30/31) ----------------------------------------------

    #[test]
    fn ipc_30_undo_and_redo_parse() {
        assert_eq!(parse_command(r#"{"v":1,"cmd":"undo"}"#), Ok(Command::Undo));
        assert_eq!(parse_command(r#"{"v":1,"cmd":"redo"}"#), Ok(Command::Redo));
    }

    #[test]
    fn ipc_31_snapshot_has_the_undo_and_redo_labels() {
        let none = UndoInfo::default();
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &none,
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["undo"],
            json!({"undo": null, "redo": null, "step": null, "last": 0, "run": "", "by": null})
        );
        let some = UndoInfo {
            undo: Some("Clear".into()),
            redo: Some("Wheel Pan".into()),
            step: Some(7),
            last: 8,
            run: "a".into(),
            by: Some(cmdmx_core::undo::Author::Remote),
        };
        let v = parse(&snapshot(
            &engine(),
            &[],
            &show_state(),
            &some,
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["undo"],
            json!({"undo": "Clear", "redo": "Wheel Pan", "step": 7, "last": 8, "run": "a", "by": "remote"})
        );
    }

    #[test]
    fn ipc_31_undo_delta_only_when_something_of_it_changes() {
        let e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        assert_eq!(published.undo_delta(&UndoInfo::default()), None);
        let info = UndoInfo {
            undo: Some("Clear".into()),
            redo: None,
            step: Some(1),
            last: 1,
            run: "a".into(),
            by: Some(cmdmx_core::undo::Author::App),
        };
        let d = published.undo_delta(&info).unwrap();
        assert_eq!(
            parse(&d),
            json!({"v":1,"type":"undo","undo":"Clear","redo":null,"step":1,"last":1,"run":"a","by":"app"})
        );
        assert_eq!(published.undo_delta(&info), None, "no change, no delta");
        // The same label twice: another step, and a step somebody else added to.
        let next = UndoInfo {
            step: Some(2),
            last: 2,
            ..info
        };
        assert_eq!(parse(&published.undo_delta(&next).unwrap())["step"], 2);
        let theirs = UndoInfo {
            by: Some(cmdmx_core::undo::Author::Mac),
            ..next
        };
        assert_eq!(parse(&published.undo_delta(&theirs).unwrap())["by"], "mac");
    }

    // ---- VS2-05: IPC-33 ----------------------------------------------------------------

    #[test]
    fn ipc_43_fan_and_fan_curve_are_in_the_programmer_delta() {
        let mut e = engine_with_palettes();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_fan(Some(cmdmx_core::programmer::FanCurve::Wings));
        e.tick(0.025);
        let d: Vec<serde_json::Value> = published
            .diff(&e, &[], &show_state())
            .iter()
            .map(|m| parse(m))
            .collect();
        let prog = d.iter().find(|m| m["type"] == "programmer").unwrap();
        assert_eq!(prog["fan"], json!("Wings"));
        assert_eq!(prog["fan_curve"], json!("Wings"));
    }

    #[test]
    fn ipc_33_programmer_view_has_located_and_highlight_and_settings_are_published() {
        let mut e = engine_with_palettes();
        let v = parse(&snapshot(
            &e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ));
        assert_eq!(
            v["programmer_settings"],
            json!({"clear_precedence":"SelectionThenProgrammer","clear_ltp":"Release","lowlight_level":0.25,"channel_levels":"TwoDigit"})
        );
        assert_eq!(v["programmer"]["located"], json!({}));
        assert_eq!(v["programmer"]["highlight"], json!(false));

        let mut published = Published::new(&e, &[], &show_state());
        let first = e.fixtures().next().unwrap().id;
        e.select_fixture(first).unwrap();
        e.locate(&[cmdmx_core::attribute::AttributeGroup::I])
            .unwrap();
        e.set_highlight(true).unwrap();
        e.set_programmer_settings(cmdmx_core::programmer::ProgrammerSettingsChange {
            clear_ltp: Some(cmdmx_core::programmer::ClearLtp::Freeze),
            ..Default::default()
        })
        .unwrap();
        e.tick(0.025);
        let d: Vec<serde_json::Value> = published
            .diff(&e, &[], &show_state())
            .iter()
            .map(|m| parse(m))
            .collect();
        let prog = d.iter().find(|m| m["type"] == "programmer").unwrap();
        assert_eq!(prog["highlight"], json!(true));
        assert!(prog["located"][first.to_string()].is_array());
        let settings = d
            .iter()
            .find(|m| m["type"] == "programmer_settings")
            .unwrap();
        assert_eq!(settings["clear_ltp"], "Freeze");
    }

    // ---- VS2-24: IPC-37..39 -----------------------------------------------------------------

    const PHANTOM: &str = r#"{"manufacturer":"Showtec","model":"Phantom 25 LED Spot","source":"user",
        "modes":[{"name":"11 Channel","footprint":11,"attributes":[
          {"name":"Pan","group":"P","kind":"Ltp","channel":1,"fine_channel":2},
          {"name":"Gobo","group":"G","kind":"Ltp","channel":9,"slots":[{"name":"Open","from":0,"to":7}]}]}]}"#;

    #[test]
    fn ipc_37_patch_profile_answers_the_shows_copy() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"patch.profile","profile":"Showtec/Phantom 25 LED Spot"}"#),
            Ok(Command::PatchProfile { profile }) if profile == "Showtec/Phantom 25 LED Spot"
        ));
        assert!(parse_command(r#"{"v":1,"cmd":"patch.profile"}"#).is_err());
        let mut e = engine();
        let p = Profile::from_json(PHANTOM).unwrap();
        e.add_profile("Showtec/Phantom 25 LED Spot", p.clone())
            .unwrap();
        let v = parse(&patch_profile(&e, "Showtec/Phantom 25 LED Spot").unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"patch.profile","profile_key":"Showtec/Phantom 25 LED Spot",
                   "profile":serde_json::to_value(&p).unwrap()})
        );
        assert!(patch_profile(&e, "Showtec/Nope").is_err());
    }

    #[test]
    fn ipc_38_profile_save_parses_a_profile_with_a_name() {
        let ok = format!(r#"{{"v":1,"cmd":"profile.save","profile":{PHANTOM}}}"#);
        assert!(matches!(
            parse_command(&ok),
            Ok(Command::ProfileSave(p)) if p.model == "Phantom 25 LED Spot"
        ));
        for bad in [
            r#"{"v":1,"cmd":"profile.save"}"#.to_string(),
            r#"{"v":1,"cmd":"profile.save","profile":{"modes":"x"}}"#.to_string(),
            ok.replace(r#""manufacturer":"Showtec""#, r#""manufacturer":" ""#),
            ok.replace(r#""model":"Phantom 25 LED Spot""#, r#""model":"""#),
        ] {
            assert!(parse_command(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_38_the_user_profile_is_written_indexed_and_answered() {
        let lib = library("profile-save");
        let p = Profile::from_json(PHANTOM).unwrap();
        let v = parse(&write_user_profile(&lib, &p, 4).unwrap());
        assert_eq!(
            v,
            json!({"v":1,"type":"library.saved","manufacturer":"Showtec",
                   "model":"Phantom 25 LED Spot","fixtures":4})
        );
        let v = ask(
            &lib,
            r#"{"v":1,"cmd":"library.models","manufacturer":"Showtec","query":"phantom"}"#,
        );
        assert_eq!(v["items"][0]["source"], "user");
        // The show was updated, the file was not: a warning that says so (LIB-25).
        let loading = std::sync::RwLock::new(None);
        let text = write_user_profile(&loading, &p, 4).unwrap_err();
        assert!(
            text.starts_with("Saved in the show, not in the library: "),
            "{text}"
        );
    }

    #[test]
    fn ipc_39_programmer_set_parses() {
        assert!(matches!(
            parse_command(r#"{"v":1,"cmd":"programmer.set","attribute":"Pan","value":0.5}"#),
            Ok(Command::ProgrammerSet { attribute, value }) if attribute == "Pan" && value == 0.5
        ));
        for bad in [
            r#"{"v":1,"cmd":"programmer.set","value":0.5}"#,
            r#"{"v":1,"cmd":"programmer.set","attribute":"Pan"}"#,
            r#"{"v":1,"cmd":"programmer.set","attribute":"Pan","value":"x"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- SEL-04: IPC-48, PRG-82 --------------------------------------------------------

    #[test]
    fn ipc_48_order_grid_and_cue_order_commands_parse() {
        use cmdmx_core::effect::EffectSet;
        use cmdmx_core::programmer::{Grid, GridShortcut, Item, Order};
        let ok = |s: &str| parse_command(s).unwrap();
        for (op, tool) in [
            ("Reverse", Order::Reverse),
            ("Shuffle", Order::Shuffle),
            ("Sort", Order::Sort),
            ("Revert", Order::Revert),
        ] {
            assert_eq!(
                ok(&format!(
                    r#"{{"v":1,"cmd":"programmer.order","op":"{op}"}}"#
                )),
                Command::Order(tool)
            );
        }
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.grid","wings":2,"groups":0,"blocks":1,"flip":false}"#),
            Command::Grid(Grid {
                wings: 2,
                ..Grid::default()
            })
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.grid"}"#),
            Command::Grid(Grid::default()),
            "{{}} = grid off"
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"programmer.grid","groups":4,"blocks":2}"#),
            Command::Grid(Grid {
                groups: 4,
                blocks: 2,
                ..Grid::default()
            })
        );
        for (json, shortcut) in [
            (r#""shortcut":"OddEven""#, GridShortcut::OddEven),
            (r#""shortcut":"OneIn","n":3"#, GridShortcut::OneIn(3)),
            (r#""shortcut":"NIn","n":2,"m":6"#, GridShortcut::NInM(2, 6)),
            (r#""shortcut":"Blocks","n":2"#, GridShortcut::Blocks(2)),
            (r#""shortcut":"Divide","n":3"#, GridShortcut::Divide(3)),
            (r#""shortcut":"OutsideIn""#, GridShortcut::OutsideIn),
            (r#""shortcut":"InsideOut""#, GridShortcut::InsideOut),
            (r#""shortcut":"Off""#, GridShortcut::Off),
        ] {
            assert_eq!(
                ok(&format!(r#"{{"v":1,"cmd":"programmer.grid",{json}}}"#)),
                Command::GridShortcut(shortcut),
                "{json}"
            );
        }
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"cue.order","list":1,"cue":2,"order":{"205":0,"204":0,"206":1,"3.2":2}}"#
            ),
            Command::CueOrder {
                list: 1,
                cue: q(2.0),
                order: BTreeMap::from([
                    (Item::fixture(205), 0),
                    (Item::fixture(204), 0),
                    (Item::fixture(206), 1),
                    (
                        Item {
                            fixture: 3,
                            cell: Some(2)
                        },
                        2
                    ),
                ]),
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"cue.order","list":1,"cue":2,"order":{"201":-1}}"#),
            Command::CueOrder {
                list: 1,
                cue: q(2.0),
                order: BTreeMap::from([(Item::fixture(201), -1)]),
            },
            "a negative position is the engine's refusal, not a parse error"
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"order","value":"Shuffle"}"#),
            Command::EffectSet(EffectSet::Order(Order::Shuffle))
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"effect.set","param":"flip","value":true}"#),
            Command::EffectSet(EffectSet::Flip(true))
        );
    }

    #[test]
    fn ipc_48_bad_order_grid_and_cue_order_commands_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"programmer.order"}"#,
            r#"{"v":1,"cmd":"programmer.order","op":"Spin"}"#,
            r#"{"v":1,"cmd":"programmer.order","op":1}"#,
            r#"{"v":1,"cmd":"programmer.grid","wings":"two"}"#,
            r#"{"v":1,"cmd":"programmer.grid","flip":1}"#,
            r#"{"v":1,"cmd":"programmer.grid","groups":-1}"#,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"Twirl"}"#,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"OneIn"}"#,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"NIn","n":2}"#,
            r#"{"v":1,"cmd":"programmer.grid","shortcut":"Blocks","n":"x"}"#,
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":2}"#,
            r#"{"v":1,"cmd":"cue.order","cue":2,"order":{}}"#,
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":2,"order":{"abc":0}}"#,
            r#"{"v":1,"cmd":"cue.order","list":1,"cue":2,"order":{"201":"first"}}"#,
            r#"{"v":1,"cmd":"effect.set","param":"order","value":"Spin"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"flip","value":"yes"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_48_programmer_state_carries_grid_stage_and_positions() {
        use cmdmx_core::programmer::{Grid, Item};
        let mut e = crate::demo_engine().unwrap();
        for n in 1..=4 {
            e.select_item(Item::fixture(n)).unwrap();
        }
        let prog = |e: &Engine| {
            parse(&snapshot(
                e,
                &[],
                &show_state(),
                &UndoInfo::default(),
                &serde_json::Value::Null,
                &[],
                false,
                &serde_json::Value::Null,
                false,
            ))["programmer"]
                .clone()
        };
        let p = prog(&e);
        assert_eq!(p["grid"], json!(null), "grid off is null");
        assert_eq!(p["stage"], json!(null));
        assert_eq!(p["positions"], json!([0, 1, 2, 3]));
        assert_eq!(p["position_count"], json!(4));

        let mut published = Published::new(&e, &[], &show_state());
        e.set_grid(Grid {
            wings: 2,
            ..Grid::default()
        })
        .unwrap();
        e.tick(0.025);
        let d: Vec<Value> = (published.diff(&e, &[], &show_state()).iter())
            .map(|m| parse(m))
            .collect();
        let delta = d.iter().find(|m| m["type"] == "programmer").unwrap();
        for p in [delta.clone(), prog(&e)] {
            assert_eq!(
                p["grid"],
                json!({"wings":2,"groups":0,"blocks":1,"flip":false})
            );
            assert_eq!(p["stage"], json!(0), "setting a grid selects stage 0");
            assert_eq!(p["positions"], json!([0, 1, 1, 0]), "outside in");
            assert_eq!(p["position_count"], json!(2));
        }
    }

    #[test]
    fn ipc_48_cue_view_carries_the_cue_order_when_it_has_one() {
        use cmdmx_core::programmer::Item;
        let mut e = list_engine();
        let v = parse(&cue_view(&e, 2, q(2.0)).unwrap());
        assert!(v.get("order").is_none(), "no order, no key: {v}");
        e.set_cue_order(2, q(2.0), &BTreeMap::from([(Item::fixture(2), 0)]))
            .unwrap();
        let v = parse(&cue_view(&e, 2, q(2.0)).unwrap());
        assert_eq!(v["order"], json!({"2":0}));
    }

    // ---- IDEA-35 batch D: list forms (MUL-01: IPC-61) ----------------------------------------

    #[test]
    fn ipc_61_playback_list_forms_parse() {
        use cmdmx_core::playback::Layout;
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.copy","ids":[1,2],"to":{"page":2,"slot":1}}"#),
            Command::PlaybackCopy {
                ids: vec![1, 2],
                page: 2,
                slot: 1,
                layout: Layout::Retain
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.copy","id":3,"to":{"page":2,"slot":4},"layout":"bunch"}"#),
            Command::PlaybackCopy {
                ids: vec![3],
                page: 2,
                slot: 4,
                layout: Layout::Bunch
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"playback.move","ids":[1,2],"to":{"page":2,"slot":1},
                   "layout":"retain","swap":true}"#
            ),
            Command::PlaybackMove {
                ids: vec![1, 2],
                page: 2,
                slot: 1,
                layout: Layout::Retain,
                swap: true
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.move","id":3,"to":{"page":2,"slot":4}}"#),
            Command::PlaybackMove {
                ids: vec![3],
                page: 2,
                slot: 4,
                layout: Layout::Retain,
                swap: false
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.delete","ids":[4,5,6]}"#),
            Command::PlaybackDelete { ids: vec![4, 5, 6] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"playback.delete","id":3}"#),
            Command::PlaybackDelete { ids: vec![3] }
        );
    }

    #[test]
    fn pbk_52_release_scope_forms_parse() {
        use cmdmx_core::playback::ReleaseScope;
        for (json, scope) in [
            (
                r#"{"v":1,"cmd":"playback.release","scope":"all"}"#,
                ReleaseScope::All,
            ),
            (
                r#"{"v":1,"cmd":"playback.release","scope":"page","page":2}"#,
                ReleaseScope::Page { page: 2 },
            ),
            (
                r#"{"v":1,"cmd":"playback.release","scope":"other_pages","page":2}"#,
                ReleaseScope::OtherPages { page: 2 },
            ),
        ] {
            assert_eq!(
                parse_command(json).unwrap(),
                Command::PlaybackReleaseScope { scope }
            );
        }
    }

    #[test]
    fn pbk_52_bad_release_scope_forms_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"playback.release","scope":"page"}"#,
            r#"{"v":1,"cmd":"playback.release","scope":"other_pages"}"#,
            r#"{"v":1,"cmd":"playback.release","scope":"page","page":-1}"#,
            r#"{"v":1,"cmd":"playback.release","scope":"everything"}"#,
            r#"{"v":1,"cmd":"playback.release","scope":3}"#,
            r#"{"v":1,"cmd":"playback.release","scope":"all","id":3}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_61_bad_playback_list_forms_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"playback.copy","id":1,"ids":[1,2],"to":{"page":2,"slot":1}}"#,
            r#"{"v":1,"cmd":"playback.copy","to":{"page":2,"slot":1}}"#,
            r#"{"v":1,"cmd":"playback.copy","ids":[],"to":{"page":2,"slot":1}}"#,
            r#"{"v":1,"cmd":"playback.copy","ids":[1],"to":{"page":2,"slot":1},"layout":"tidy"}"#,
            r#"{"v":1,"cmd":"playback.move","ids":[1],"to":{"page":2,"slot":1},"swap":"yes"}"#,
            r#"{"v":1,"cmd":"playback.move","ids":"1","to":{"page":2,"slot":1}}"#,
            r#"{"v":1,"cmd":"playback.delete","ids":[]}"#,
            r#"{"v":1,"cmd":"playback.delete","id":1,"ids":[1]}"#,
            r#"{"v":1,"cmd":"playback.delete","ids":[-1]}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- IDEA-35 batch D: list forms (MUL-02: IPC-61 for palettes, groups and cues) ----------

    #[test]
    fn ipc_61_palette_group_and_cue_list_forms_parse() {
        use cmdmx_core::palette::{Cell, Window};
        use cmdmx_core::playback::Layout;
        let ok = |s: &str| parse_command(s).unwrap();
        let to = Cell::new(Window::Positions, 7);
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"palette.copy","numbers":[3,4],"to":{"window":"Positions","handle":7},"layout":"bunch"}"#
            ),
            Command::PaletteCopy {
                numbers: vec![3, 4],
                to,
                layout: Layout::Bunch
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"palette.move","number":3,"to":{"window":"Positions","handle":7},"swap":true}"#
            ),
            Command::PaletteMove {
                numbers: vec![3],
                to,
                layout: Layout::Retain,
                swap: true
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.delete","numbers":[3,4,12]}"#),
            Command::PaletteDelete {
                numbers: vec![3, 4, 12]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"palette.delete","number":3}"#),
            Command::PaletteDelete { numbers: vec![3] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.copy","groups":[1,3],"to":10}"#),
            Command::CopyGroup {
                groups: vec![1, 3],
                to: 10,
                layout: Layout::Retain
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.move","group":6,"to":12,"layout":"bunch","swap":true}"#),
            Command::MoveGroup {
                groups: vec![6],
                to: 12,
                layout: Layout::Bunch,
                swap: true
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.delete","groups":[5,6]}"#),
            Command::DeleteGroup { groups: vec![5, 6] }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"group.delete","group":5}"#),
            Command::DeleteGroup { groups: vec![5] }
        );
        let q = |n: f64| CueNumber::new(n).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"cue.delete","id":1,"cues":[2,3,3.5]}"#),
            Command::CueDelete {
                id: 1,
                cues: vec![q(2.0), q(3.0), q(3.5)]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"cue.delete","id":1,"cue":2}"#),
            Command::CueDelete {
                id: 1,
                cues: vec![q(2.0)]
            }
        );
    }

    #[test]
    fn ipc_61_bad_palette_group_and_cue_list_forms_are_errors() {
        for bad in [
            r#"{"v":1,"cmd":"palette.copy","number":3,"numbers":[3],"to":{"window":"Positions","handle":7}}"#,
            r#"{"v":1,"cmd":"palette.copy","to":{"window":"Positions","handle":7}}"#,
            r#"{"v":1,"cmd":"palette.move","numbers":[3],"to":{"window":"Positions","handle":7},"layout":"tidy"}"#,
            r#"{"v":1,"cmd":"palette.delete","numbers":[]}"#,
            r#"{"v":1,"cmd":"group.copy","group":1,"groups":[1],"to":10}"#,
            r#"{"v":1,"cmd":"group.move","groups":[1],"to":10,"swap":1}"#,
            r#"{"v":1,"cmd":"group.delete","groups":[]}"#,
            r#"{"v":1,"cmd":"group.delete"}"#,
            r#"{"v":1,"cmd":"cue.delete","id":1,"cue":2,"cues":[2]}"#,
            r#"{"v":1,"cmd":"cue.delete","id":1,"cues":[]}"#,
            r#"{"v":1,"cmd":"cue.delete","id":1,"cues":[0]}"#,
            r#"{"v":1,"cmd":"cue.delete","id":1}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- IPC-71 The plan on the wire (PLN-06) --------------------------------------------

    fn snapshot_of(e: &Engine) -> Value {
        parse(&snapshot(
            e,
            &[],
            &show_state(),
            &UndoInfo::default(),
            &serde_json::Value::Null,
            &[],
            false,
            &serde_json::Value::Null,
            false,
        ))
    }

    #[test]
    fn ipc_71_plan_commands_parse() {
        use cmdmx_core::patch::{Arrangement, Axis, Edge, PlaceEdit};
        let ok = |s: &str| parse_command(s).unwrap();
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.place","ids":[3,4],"x":1.5,"rot":90}"#),
            Command::PatchPlace {
                ids: vec![3, 4],
                edit: PlaceEdit {
                    x: Some(1.5),
                    rot: Some(90.0),
                    ..Default::default()
                },
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"patch.place_each","places":[{"id":3,"x":1,"y":2},{"id":4,"x":3,"y":4,"z":5,"rot":180}]}"#
            ),
            Command::PatchPlaceEach {
                places: vec![
                    (
                        3,
                        PlaceEdit {
                            x: Some(1.0),
                            y: Some(2.0),
                            ..Default::default()
                        }
                    ),
                    (
                        4,
                        PlaceEdit {
                            x: Some(3.0),
                            y: Some(4.0),
                            z: Some(5.0),
                            rot: Some(180.0),
                            ..Default::default()
                        }
                    ),
                ],
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"patch.unplace","ids":[3]}"#),
            Command::PatchUnplace { ids: vec![3] }
        );
        let arrange = |s: &str| match ok(s) {
            Command::PatchArrange { ids, arrangement } => (ids, arrangement),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            arrange(r#"{"v":1,"cmd":"patch.arrange","ids":[4,3],"shape":"line"}"#),
            (vec![4, 3], Arrangement::Line { spacing: None }),
            "the order given is kept"
        );
        assert_eq!(
            arrange(r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"line","spacing":1}"#).1,
            Arrangement::Line { spacing: Some(1.0) }
        );
        assert_eq!(
            arrange(
                r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"grid","columns":4,"spacing_x":1,"spacing_y":2}"#
            )
            .1,
            Arrangement::Grid {
                columns: 4,
                spacing_x: 1.0,
                spacing_y: 2.0,
            }
        );
        assert_eq!(
            arrange(r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"circle","radius":2}"#).1,
            Arrangement::Circle { radius: 2.0 }
        );
        for (name, edge) in [
            ("left", Edge::Left),
            ("right", Edge::Right),
            ("front", Edge::Front),
            ("back", Edge::Back),
            ("middle_x", Edge::MiddleX),
            ("middle_y", Edge::MiddleY),
        ] {
            assert_eq!(
                ok(&format!(
                    r#"{{"v":1,"cmd":"patch.align","ids":[3,4],"edge":"{name}"}}"#
                )),
                Command::PatchAlign {
                    ids: vec![3, 4],
                    edge,
                }
            );
        }
        for (name, axis) in [("x", Axis::X), ("y", Axis::Y)] {
            assert_eq!(
                ok(&format!(
                    r#"{{"v":1,"cmd":"patch.distribute","ids":[3,4,5],"axis":"{name}"}}"#
                )),
                Command::PatchDistribute {
                    ids: vec![3, 4, 5],
                    axis,
                }
            );
        }
        assert_eq!(
            ok(r#"{"v":1,"cmd":"settings.plan","plan_grid":0.25}"#),
            Command::SettingsPlan { plan_grid: 0.25 }
        );
    }

    #[test]
    fn ipc_71_a_field_of_the_wrong_type_is_an_error() {
        for bad in [
            r#"{"v":1,"cmd":"patch.place","ids":[3],"x":"1"}"#,
            r#"{"v":1,"cmd":"patch.place","x":1}"#,
            r#"{"v":1,"cmd":"patch.place_each","places":[{"id":3,"x":1}]}"#,
            r#"{"v":1,"cmd":"patch.place_each","places":[{"x":1,"y":2}]}"#,
            r#"{"v":1,"cmd":"patch.place_each","places":{"id":3}}"#,
            r#"{"v":1,"cmd":"patch.unplace"}"#,
            r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"star"}"#,
            r#"{"v":1,"cmd":"patch.arrange","ids":[3]}"#,
            r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"grid","spacing_x":1,"spacing_y":1}"#,
            r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"circle","radius":"2"}"#,
            r#"{"v":1,"cmd":"patch.align","ids":[3],"edge":"top"}"#,
            r#"{"v":1,"cmd":"patch.distribute","ids":[3],"axis":"z"}"#,
            r#"{"v":1,"cmd":"settings.plan"}"#,
            r#"{"v":1,"cmd":"settings.plan","plan_grid":"big"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
        // A value out of range is the engine's refusal, a warning (PLN-03), so it parses.
        for fine in [
            r#"{"v":1,"cmd":"patch.place","ids":[3],"x":900}"#,
            r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"grid","columns":0,"spacing_x":1,"spacing_y":1}"#,
            r#"{"v":1,"cmd":"settings.plan","plan_grid":9}"#,
        ] {
            assert!(parse_command(fine).is_ok(), "{fine}");
        }
    }

    #[test]
    fn ipc_71_snapshot_carries_place_only_when_placed_and_the_plan_grid() {
        use cmdmx_core::patch::PlaceEdit;
        let mut e = engine();
        let v = snapshot_of(&e);
        assert_eq!(v["fixtures"], json!([dimmer_entry()]), "unplaced: no place");
        assert_eq!(v["plan_settings"], json!({"plan_grid": 0.5}));
        let edit = PlaceEdit {
            x: Some(1.5),
            y: Some(2.0),
            ..Default::default()
        };
        e.patch_place(&[1], &edit).unwrap();
        e.set_plan_grid(0.25).unwrap();
        let v = snapshot_of(&e);
        assert_eq!(
            v["fixtures"][0]["place"],
            json!({"x": 1.5, "y": 2.0, "z": 0.0, "rot": 0.0})
        );
        assert_eq!(v["plan_settings"], json!({"plan_grid": 0.25}));
    }

    #[test]
    fn ipc_71_a_patch_delta_carries_the_place_and_plan_settings_follow_a_change() {
        use cmdmx_core::patch::PlaceEdit;
        let mut e = engine();
        let mut published = Published::new(&e, &[], &show_state());
        let edit = PlaceEdit {
            x: Some(3.0),
            rot: Some(90.0),
            ..Default::default()
        };
        e.patch_place(&[1], &edit).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let fixtures = deltas(&d, "fixtures");
        assert_eq!(fixtures.len(), 1, "{d:?}");
        assert_eq!(
            fixtures[0]["fixtures"][0]["place"],
            json!({"x": 3.0, "y": 0.0, "z": 0.0, "rot": 90.0})
        );
        assert!(deltas(&d, "plan_settings").is_empty(), "{d:?}");
        e.set_plan_grid(1.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let plan = deltas(&d, "plan_settings");
        assert_eq!(plan.len(), 1, "{d:?}");
        assert_eq!(plan[0]["plan_grid"], json!(1.0));
        assert!(deltas(&d, "fixtures").is_empty(), "{d:?}");
        e.patch_unplace(&[1]).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let fixtures = deltas(&d, "fixtures");
        assert!(fixtures[0]["fixtures"][0].get("place").is_none(), "{d:?}");
    }

    #[test]
    fn ipc_71_pat_52_snapshot_and_patch_delta_carry_the_uuid() {
        let mut e = engine();
        assert!(
            snapshot_of(&e)["fixtures"][0].get("uuid").is_none(),
            "none yet"
        );
        let mut published = Published::new(&e, &[], &show_state());
        e.give_uuids(&mut || "6f1c2a8e-0b4d-4c3e-9a7f-1d2e3f405162".to_string());
        let d = published.diff(&e, &[], &show_state());
        let fixtures = deltas(&d, "fixtures");
        assert_eq!(fixtures.len(), 1, "{d:?}");
        assert_eq!(
            fixtures[0]["fixtures"][0]["uuid"],
            json!("6f1c2a8e-0b4d-4c3e-9a7f-1d2e3f405162")
        );
        assert_eq!(
            snapshot_of(&e)["fixtures"][0]["uuid"],
            json!("6f1c2a8e-0b4d-4c3e-9a7f-1d2e3f405162")
        );
    }

    // PLN-19: each patched fixture carries its kind, derived in core from its profile.
    fn kind_of_fixture(v: &Value, id: u32) -> Value {
        v["fixtures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .unwrap()["kind"]
            .clone()
    }

    #[test]
    fn pln_19_the_demo_wash_has_pan_and_tilt_so_it_is_a_mover() {
        let v = snapshot_of(&crate::demo_engine().unwrap());
        for id in 101..=104 {
            assert_eq!(kind_of_fixture(&v, id), json!("mover"), "{id}");
        }
    }

    #[test]
    fn pln_19_the_demo_pars_mix_colour_so_they_are_washes() {
        let v = snapshot_of(&crate::demo_engine().unwrap());
        for id in [201, 208, 211, 216, 221, 226] {
            assert_eq!(kind_of_fixture(&v, id), json!("wash"), "{id}");
        }
    }

    #[test]
    fn pln_19_the_demo_dimmers_are_dimmers() {
        let v = snapshot_of(&crate::demo_engine().unwrap());
        for id in [1, 8, 301, 306] {
            assert_eq!(kind_of_fixture(&v, id), json!("dimmer"), "{id}");
        }
    }

    #[test]
    fn pln_19_the_kind_follows_a_profile_update_in_a_patch_delta() {
        let three = |second: &str, group: &str, third: &str| {
            Profile::from_json(&format!(
                r#"{{"manufacturer":"T","model":"Three","source":"channel-list","modes":[{{"name":"3ch","footprint":3,"attributes":[
                {{"name":"Dimmer","group":"I","kind":"Htp","channel":1}},
                {{"name":"{second}","group":"{group}","kind":"Ltp","channel":2}},
                {{"name":"{third}","group":"{group}","kind":"Ltp","channel":3}}]}}]}}"#
            ))
            .unwrap()
        };
        let mut e = engine();
        e.add_profile("T/Three", three("Gobo", "G", "Focus"))
            .unwrap();
        e.patch_add(&cmdmx_core::patch::PatchAdd {
            profile: "T/Three".into(),
            mode: None,
            count: 1,
            universe: 1,
            address: Some(10),
            number: Some(50),
        })
        .unwrap();
        let mut published = Published::new(&e, &[], &show_state());
        assert_eq!(kind_of_fixture(&snapshot_of(&e), 2), json!("other"));
        e.update_profile("T/Three", three("Pan", "P", "Tilt"))
            .unwrap();
        let d = published.diff(&e, &[], &show_state());
        let fixtures = deltas(&d, "fixtures");
        assert_eq!(fixtures.len(), 1, "{d:?}");
        assert_eq!(kind_of_fixture(&fixtures[0], 2), json!("mover"));
        assert!(
            deltas(&published.diff(&e, &[], &show_state()), "fixtures").is_empty(),
            "no change, no delta"
        );
    }

    // ---- FXM-01: size masters over IPC (FX-60) ------------------------------------------------

    #[test]
    fn fx_60_size_master_and_size_source_parse() {
        for good in [
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Size","number":2}"#,
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Size"}"#,
            r#"{"v":1,"cmd":"playback.options","id":4,"master":{"size_scale":200}}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size_source","value":"Own"}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size_source","value":{"Size":3}}"#,
        ] {
            assert!(
                parse_command(good).is_ok(),
                "{good}: {:?}",
                parse_command(good)
            );
        }
        for bad in [
            r#"{"v":1,"cmd":"master.record","page":1,"slot":4,"kind":"Size","number":5}"#,
            r#"{"v":1,"cmd":"effect.set","param":"size_source","value":{"Size":"x"}}"#,
        ] {
            let parsed = parse_command(bad);
            // Number 5 may be refused when parsed or when applied; it is never a valid command.
            if let Ok(cmd) = parsed {
                let mut e = engine();
                assert!(crate::apply(&mut e, cmd, 0.0).is_err(), "{bad}");
            }
        }
    }

    #[test]
    fn fx_60_size_master_options_refuse_other_kinds_fields() {
        use cmdmx_core::playback::SizeMaster;
        let size = Master::Size(SizeMaster {
            number: 1,
            size_scale: 100,
            level: 1.0,
        });
        let patch = |json: &str| serde_json::from_str::<MasterPatch>(json).unwrap();
        assert_eq!(
            patch(r#"{"size_scale":200}"#).over(size.clone()).unwrap(),
            Master::Size(SizeMaster {
                number: 1,
                size_scale: 200,
                level: 1.0,
            })
        );
        for other in [
            r#"{"rate_scale":100}"#,
            r#"{"bpm":90}"#,
            r#"{"mode":"Htp"}"#,
        ] {
            assert!(patch(other).over(size.clone()).is_err(), "{other}");
        }
        let rate = Master::new(MasterKind::Rate, 1);
        assert!(patch(r#"{"size_scale":200}"#).over(rate).is_err());
    }

    #[test]
    fn fx_60_a_size_master_entry_carries_kind_master_and_level() {
        let mut e = engine();
        let id = e.record_master(1, 4, MasterKind::Size, 1).unwrap();
        e.set_fader(id, 0.5, 0.0).unwrap();
        let m = entry(&snapshot_of(&e), u64::from(id));
        assert_eq!(m["kind"], json!("SizeMaster"));
        assert_eq!(
            m["master"],
            json!({"number":1,"size_scale":100,"level":0.5})
        );
        assert_eq!(m["buttons"], json!(["None", "Flash"]));
        assert_eq!(m["level"], json!(0.5));
    }

    #[test]
    fn fx_60_a_size_master_sends_the_size_flash_gives() {
        let mut e = engine();
        let id = e.record_master(1, 4, MasterKind::Size, 1).unwrap();
        e.set_fader(id, 0.0, 0.0).unwrap();
        e.set_flash(id, true, 0.0).unwrap();
        let v = snapshot_of(&e);
        let m = entry(&v, u64::from(id));
        assert_eq!(m["level"], json!(0.0), "the fader");
        assert_eq!(m["size"], json!(1.0), "the factor, Flash included");
        let mut published = Published::new(&e, &[], &show_state());
        e.set_flash(id, false, 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let small = deltas(&d, "playback");
        assert_eq!(small.len(), 1, "{d:?}");
        assert_eq!(small[0]["size"], json!(0.0), "{d:?}");
        let rate = e.record_master(1, 5, MasterKind::Rate, 1).unwrap();
        let r = entry(&snapshot_of(&e), u64::from(rate));
        assert!(r.get("size").is_none(), "only size masters: {r}");
    }

    #[test]
    fn fx_60_a_size_master_fader_move_sends_only_the_small_delta() {
        let mut e = engine();
        let id = e.record_master(1, 4, MasterKind::Size, 1).unwrap();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_fader(id, 0.3, 0.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(deltas(&d, "playbacks").is_empty(), "{d:?}");
        let small = deltas(&d, "playback");
        assert_eq!(small.len(), 1, "{d:?}");
        assert_eq!(small[0]["level"], json!(0.3));
        // The snapshot still carries the saved level.
        let m = entry(&snapshot_of(&e), u64::from(id));
        assert_eq!(m["master"]["level"], json!(0.3));
    }

    #[test]
    fn fx_60_effect_entries_carry_size_source() {
        let mut e = engine();
        e.select_fixture(1).unwrap();
        e.effect_apply(&effect::EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: None,
        })
        .unwrap();
        e.effect_set(effect::EffectSet::SizeSource(effect::SizeSource::Size(2)))
            .unwrap();
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(
            view["effects"][0]["params"]["size_source"],
            json!({"Size": 2})
        );
    }

    // ---- CYC-01: cycles over IPC (FX-61) -------------------------------------------------------

    #[test]
    fn fx_61_effect_set_takes_cycles_and_the_entries_carry_cycles_and_finished() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"effect.set","param":"cycles","value":1.5}"#).unwrap(),
            Command::EffectSet(effect::EffectSet::Cycles(1.5))
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"effect.set","param":"cycles","value":"x"}"#).is_err()
        );
        let mut e = engine();
        e.select_fixture(1).unwrap();
        e.effect_apply(&effect::EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: None,
        })
        .unwrap();
        let cmd = parse_command(r#"{"v":1,"cmd":"effect.set","param":"cycles","value":1}"#);
        crate::apply(&mut e, cmd.unwrap(), 0.0).unwrap();
        let bad = parse_command(r#"{"v":1,"cmd":"effect.set","param":"cycles","value":0.05}"#);
        assert!(crate::apply(&mut e, bad.unwrap(), 0.0).is_err());
        let view = serde_json::to_value(e.programmer_view()).unwrap();
        assert_eq!(view["effects"][0]["params"]["cycles"], json!(1.0));
        assert_eq!(view["effects"][0]["finished"], json!(false));
        e.tick(0.0);
        e.tick(0.25); // θ ½ at the default 120 BPM: still running
        let mut published = Published::new(&e, &[], &show_state());
        e.tick(30.0);
        let d = published.diff(&e, &[], &show_state());
        let programmer = deltas(&d, "programmer");
        assert_eq!(
            programmer.len(),
            1,
            "finishing sends a programmer delta: {d:?}"
        );
        assert_eq!(programmer[0]["effects"][0]["finished"], json!(true));
    }

    // ---- FXL-01: a followed master's tempo reaches the entries (FX-104) -------------------------

    #[test]
    fn fx_104_a_followed_masters_tempo_sends_the_round() {
        use cmdmx_core::effect::{EffectApply, EffectSet, SpeedSource};
        let mut e = engine();
        let master = e.record_master(9, 1, MasterKind::Bpm, 1).unwrap();
        e.set_bpm(master, 6.0).unwrap();
        e.select_fixture(1).unwrap();
        e.effect_apply(&EffectApply::Shape {
            shape: Shape::Wave(Wave::Sine),
            attribute: None,
        })
        .unwrap();
        let mut published = Published::new(&e, &[], &show_state());
        e.set_bpm(master, 12.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        assert!(deltas(&d, "programmer").is_empty(), "not followed: {d:?}");
        e.effect_set(EffectSet::SpeedSource(SpeedSource::Bpm(1)))
            .unwrap();
        published.diff(&e, &[], &show_state());
        e.set_bpm(master, 3.0).unwrap();
        let d = published.diff(&e, &[], &show_state());
        let programmer = deltas(&d, "programmer");
        assert_eq!(programmer.len(), 1, "{d:?}");
        assert_eq!(programmer[0]["effects"][0]["round_s"], json!(20.0));
        for i in 0..20 {
            e.tick(f64::from(i) * 0.025);
        }
        let d = published.diff(&e, &[], &show_state());
        assert!(
            deltas(&d, "programmer").is_empty(),
            "never the clock: {d:?}"
        );
    }

    // ---- CYC-02: a chase that runs once (CUE-80) ----------------------------------------------

    #[test]
    fn cue_80_playback_options_take_loop_release_on_a_chase() {
        let cmd =
            parse_command(r#"{"v":1,"cmd":"playback.options","id":3,"chase":{"loop":"Release"}}"#);
        assert!(cmd.is_ok(), "{cmd:?}");
        let Ok(Command::PlaybackOptions { chase, .. }) = cmd else {
            panic!("not playback.options");
        };
        let over = chase
            .unwrap()
            .over(cmdmx_core::playback::ChaseOptions::default());
        assert_eq!(over.looping, LoopAction::Release);
    }

    // ---- FXM-02: the playback chooses (FX-56, 57, 60) -----------------------------------------

    #[test]
    fn fx_60_shape_sources_and_speed_on_the_fader_parse() {
        use cmdmx_core::playback::{ShapeSizeSource, ShapeSpeed, ShapeSpeedSource};
        let c = parse_command(
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed_source":{"Rate":1},
                "shape_size_source":{"Size":2},"shape_speed":"Fader200"}"#,
        )
        .unwrap();
        assert_eq!(
            c,
            Command::PlaybackChange {
                id: 3,
                change: PlaybackChange {
                    shape_speed_source: Some(ShapeSpeedSource::Rate(1)),
                    shape_size_source: Some(ShapeSizeSource::Size(2)),
                    shape_speed: Some(ShapeSpeed::Fader200),
                    ..PlaybackChange::default()
                }
            }
        );
        for good in [
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed_source":"Entry"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed_source":"Free"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed_source":{"Bpm":8}}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_size_source":"Entry"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed":"Fader"}"#,
        ] {
            assert!(parse_command(good).is_ok(), "{good}");
        }
        for bad in [
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed_source":"Own"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_size_source":"Free"}"#,
            r#"{"v":1,"cmd":"playback.options","id":3,"shape_speed":"Fast"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn fx_60_the_snapshot_carries_the_playback_shape_options() {
        use cmdmx_core::playback::{ShapeSizeSource, ShapeSpeed, ShapeSpeedSource};
        let mut e = engine();
        e.change_playback(
            1,
            &PlaybackChange {
                shape_speed_source: Some(ShapeSpeedSource::Bpm(2)),
                shape_size_source: Some(ShapeSizeSource::Size(1)),
                shape_speed: Some(ShapeSpeed::Fader),
                ..PlaybackChange::default()
            },
        )
        .unwrap();
        let options = &entry(&snapshot_of(&e), 1)["options"];
        assert_eq!(options["shape_speed_source"], json!({"Bpm": 2}));
        assert_eq!(options["shape_size_source"], json!({"Size": 1}));
        assert_eq!(options["shape_speed"], json!("Fader"));
    }

    // ---- ZNB-01: zones on the wire (IPC-72, ZON-15 without previews) ------------------------
    //
    // API under test: `Command::ZoneCreate { name, rect }`, `ZoneFromSelection { name }`,
    // `ZoneSet { zone, sets: Vec<ZoneSet> }` (the keys given, in the order rect, plane, depth, bpm, output, top,
    // gamma, intensity; at least one), `ZoneRename { zone, name }`, `ZoneOrder { zone,
    // before: Option<ZoneId> }`, `ZoneDelete { zone }`, `ZoneExclude { zone, items }` and
    // `ZoneInclude` (`fixtures`: wire items, IPC-42), `ZoneLayerAdd { zone, content, at:
    // Option<usize> }`, `ZoneLayerRemove { zone, layer }`, `ZoneLayerMove { zone, layer, to }`,
    // `ZoneLayerSet { zone, layer, set: LayerSet }` (`param` + `value` as `effect.set`). Layers are
    // 0-based, bottom first. The snapshot carries `zones` (each: id, name, handle, rect, order
    // (0-based), members `[fixture, cell|null, u, v]`, exclude (wire items), bpm, output, top,
    // gamma, fixture, layers as the show saves them, status []), `media` [] and `ndi`
    // {available: false, sources: []}; a `zones` delta carries the whole list after any change.

    fn zone_engine() -> Engine {
        let mut e = engine();
        let edit = cmdmx_core::patch::PlaceEdit {
            x: Some(0.5),
            y: Some(0.0),
            ..Default::default()
        };
        e.patch_place(&[1], &edit).unwrap();
        e
    }

    #[test]
    fn ipc_72_the_zone_commands_parse() {
        use cmdmx_core::colour::TargetColour;
        use cmdmx_core::effect::MapOutput;
        use cmdmx_core::zone::{Blend, Content, LayerSet, Rect, ZoneSet};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let rect = Rect {
            x: 1.0,
            y: 2.0,
            z: 0.0,
            w: 4.0,
            h: 3.0,
            rot: 15.0,
        };
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"zone.create","name":"Stage","rect":{"x":1,"y":2,"w":4,"h":3,"rot":15}}"#
            ),
            Command::ZoneCreate {
                name: "Stage".into(),
                rect: Some(rect),
                template: None,
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.from_selection","name":"Front"}"#),
            Command::ZoneFromSelection {
                name: "Front".into(),
                template: None,
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.set","zone":2,"intensity":0.5,"bpm":60,"output":null}"#),
            Command::ZoneSet {
                zone: 2,
                sets: vec![
                    ZoneSet::Bpm(60.0),
                    ZoneSet::Output(None),
                    ZoneSet::Intensity(0.5)
                ]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.set","zone":2,"output":"Both","gamma":2}"#),
            Command::ZoneSet {
                zone: 2,
                sets: vec![ZoneSet::Output(Some(MapOutput::Both)), ZoneSet::Gamma(2.0)]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.rename","zone":2,"name":"Back"}"#),
            Command::ZoneRename {
                zone: 2,
                name: "Back".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.order","zone":2,"before":1}"#),
            Command::ZoneOrder {
                zone: 2,
                before: Some(1)
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.order","zone":2,"before":null}"#),
            Command::ZoneOrder {
                zone: 2,
                before: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.delete","zone":2}"#),
            Command::ZoneDelete { zone: 2 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.exclude","zone":2,"fixtures":[251,"901.2"]}"#),
            Command::ZoneExclude {
                zone: 2,
                items: vec![Item::fixture(251), Item::cell(901, 2)]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.include","zone":2,"fixtures":[251]}"#),
            Command::ZoneInclude {
                zone: 2,
                items: vec![Item::fixture(251)]
            }
        );
        let red = TargetColour {
            r: 1.0,
            g: 0.0,
            b: 0.0,
        };
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.layer_add","zone":2,
                   "content":{"kind":"Solid","colour":{"r":1,"g":0,"b":0}},"at":0}"#),
            Command::ZoneLayerAdd {
                zone: 2,
                content: Content::Solid {
                    colour: red,
                    palette: None
                },
                at: Some(0)
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.layer_add","zone":2,
                   "content":{"kind":"Ndi","source":"PC (OBS)"}}"#),
            Command::ZoneLayerAdd {
                zone: 2,
                content: Content::Ndi {
                    source: "PC (OBS)".into()
                },
                at: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.layer_remove","zone":2,"layer":1}"#),
            Command::ZoneLayerRemove { zone: 2, layer: 1 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.layer_move","zone":2,"layer":1,"to":0}"#),
            Command::ZoneLayerMove {
                zone: 2,
                layer: 1,
                to: 0
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"zone.layer_set","zone":2,"layer":0,"param":"blend","value":"Screen"}"#
            ),
            Command::ZoneLayerSet {
                zone: 2,
                layer: 0,
                set: LayerSet::Blend(Blend::Screen)
            }
        );
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"zone.layer_set","zone":2,"layer":0,"param":"offset","value":[0.5,-0.5]}"#
            ),
            Command::ZoneLayerSet {
                zone: 2,
                layer: 0,
                set: LayerSet::Offset([0.5, -0.5])
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"zone.create","name":"Z","rect":{"x":1}}"#,
            r#"{"v":1,"cmd":"zone.set","zone":2}"#,
            r#"{"v":1,"cmd":"zone.set","zone":2,"bpm":"fast"}"#,
            r#"{"v":1,"cmd":"zone.exclude","zone":2,"fixtures":["x"]}"#,
            r#"{"v":1,"cmd":"zone.layer_add","zone":2,"content":{"kind":"Hologram"}}"#,
            r#"{"v":1,"cmd":"zone.layer_set","zone":2,"layer":0,"param":"wobble","value":1}"#,
            r#"{"v":1,"cmd":"zone.layer_set","zone":2,"layer":0,"param":"blend","value":"Burn"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    // ---- ZNB-03: templates and previews (ZON-15, ZON-19) ---------------------------------------
    //
    // API under test: `ZoneCreate { name, rect: Option<Rect>, template: Option<Template> }`,
    // `ZoneFromSelection { name, template }` (`"template"`: ColourWave, Ripple, Text, Video; `media`
    // for Video), `ZonePreview { zone, on }` (class live, as `output.watch`).

    #[test]
    fn zon_19_the_template_commands_parse() {
        use cmdmx_core::zone::Template;
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.create","name":"Wave","template":"ColourWave"}"#),
            Command::ZoneCreate {
                name: "Wave".into(),
                rect: None,
                template: Some(Template::ColourWave),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.create","name":"V","template":"Video","media":3}"#),
            Command::ZoneCreate {
                name: "V".into(),
                rect: None,
                template: Some(Template::Video { media: Some(3) }),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.create","name":"V","template":"Video"}"#),
            Command::ZoneCreate {
                name: "V".into(),
                rect: None,
                template: Some(Template::Video { media: None }),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.from_selection","name":"R","template":"Ripple"}"#),
            Command::ZoneFromSelection {
                name: "R".into(),
                template: Some(Template::Ripple),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.create","name":"T","template":"Text"}"#),
            Command::ZoneCreate {
                name: "T".into(),
                rect: None,
                template: Some(Template::Text),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"zone.create","name":"X","template":"Sunset"}"#,
            r#"{"v":1,"cmd":"zone.create","name":"X","template":3}"#,
            r#"{"v":1,"cmd":"zone.create","name":"X","template":"Video","media":"a"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn zon_19_a_template_is_one_undo_step_and_leaves_intensity_0() {
        let mut e = zone_engine();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"zone.create","name":"Wave","template":"ColourWave"}"#,
        )
        .unwrap();
        let z = &e.zones()[0];
        assert_eq!(z.layers.len(), 1);
        assert_eq!(z.bpm, 10.0);
        let f = z.fixture;
        assert_eq!(
            e.programmer()
                .stored_item(cmdmx_core::programmer::Item::fixture(f), "Intensity"),
            Some(cmdmx_core::value::Stored::Value(
                cmdmx_core::value::Value::Level(0.0)
            ))
        );
        assert!(run_json(
            &mut e,
            r#"{"v":1,"cmd":"zone.create","name":"V","template":"Video"}"#
        )
        .is_err());
        assert_eq!(e.zones().len(), 1, "a refused template makes no zone");
    }

    #[test]
    fn ipc_72_zone_preview_parses() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.preview","zone":2,"on":true}"#),
            Command::ZonePreview { zone: 2, on: true }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.preview","zone":2,"on":false}"#),
            Command::ZonePreview { zone: 2, on: false }
        );
        for bad in [
            r#"{"v":1,"cmd":"zone.preview","zone":2}"#,
            r#"{"v":1,"cmd":"zone.preview","on":true}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_72_the_commands_act_on_the_engine() {
        let mut e = zone_engine();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"zone.create","name":"Stage","rect":{"x":0,"y":0,"w":2,"h":1,"rot":0}}"#,
        )
        .unwrap();
        let z = e.zones()[0].id;
        for json in [
            format!(r#"{{"v":1,"cmd":"zone.set","zone":{z},"intensity":1,"output":"Dimmer"}}"#),
            format!(
                r#"{{"v":1,"cmd":"zone.layer_add","zone":{z},"content":{{"kind":"Solid","colour":{{"r":1,"g":1,"b":1}}}}}}"#
            ),
            format!(
                r#"{{"v":1,"cmd":"zone.layer_set","zone":{z},"layer":0,"param":"opacity","value":0.5}}"#
            ),
        ] {
            run_json(&mut e, &json).unwrap();
        }
        e.tick(0.0);
        assert!(
            e.frame(1).unwrap().channel(1).unwrap().abs_diff(64) <= 1,
            "brightness 0.5 at alpha 0.5: a quarter"
        );
        let refused = format!(
            r#"{{"v":1,"cmd":"zone.layer_set","zone":{z},"layer":0,"param":"opacity","value":2}}"#
        );
        assert!(run_json(&mut e, &refused).is_err());
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"zone.delete","zone":{z}}}"#),
        )
        .unwrap();
        assert!(e.zones().is_empty());
    }

    #[test]
    fn ipc_72_the_snapshot_carries_zones_media_and_ndi() {
        let mut e = zone_engine();
        let v = snapshot_of(&e);
        assert_eq!(v["zones"], json!([]));
        assert_eq!(v["media"], json!([]));
        assert_eq!(v["ndi"], json!({"available": false, "sources": []}));
        let rect = cmdmx_core::zone::Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        e.zone_layer_add(
            z,
            cmdmx_core::zone::Content::Ndi {
                source: "PC".into(),
            },
            None,
        )
        .unwrap();
        e.tick(0.0);
        let v = snapshot_of(&e);
        let zone = &v["zones"][0];
        assert_eq!(zone["id"], json!(z));
        assert_eq!(zone["name"], json!("Stage"));
        assert!(zone["handle"]["page"].is_u64() && zone["handle"]["slot"].is_u64());
        assert_eq!(
            zone["rect"],
            json!({"x":0.0,"y":0.0,"w":2.0,"h":1.0,"rot":0.0})
        );
        assert_eq!(zone["order"], json!(0));
        assert_eq!(zone["members"], json!([[1, null, 0.75, 0.5]]));
        assert_eq!(zone["exclude"], json!([]));
        assert_eq!(zone["bpm"], json!(30.0));
        assert_eq!(zone["output"], Value::Null);
        // ZON-08: the intensity is the zone fixture's, not a key of the zone.
        assert!(zone.get("intensity").is_none());
        assert_eq!(zone["fixture"], json!(e.zone(z).unwrap().fixture));
        assert_eq!(
            zone["layers"][0]["contents"],
            json!([{"kind":"Ndi","source":"PC"}])
        );
        assert_eq!(zone["layers"][0]["blend"], json!("Over"));
        assert_eq!(zone["status"], json!([]));
    }

    // IPC-74 (ZON-25, ZDB-01): `zone.set` takes `plane` ("Top", "Front", "Side" or
    // {"Tilted": {pan, tilt}}) and `depth` ({near?, far?}) besides the keys above, in the order
    // rect, plane, depth, bpm, output, top, gamma, intensity; a rect may carry z (0 when absent).
    // The snapshot's zones carry `plane` and `depth` always ({} for no range).

    #[test]
    fn ipc_74_zone_set_takes_plane_depth_and_z() {
        use cmdmx_core::zone::{Depth, Plane, Rect, ZoneSet};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"zone.set","zone":2,"depth":{"near":3},"plane":{"Tilted":{"pan":10,"tilt":30}},"rect":{"x":1,"y":2,"z":4,"w":4,"h":3,"rot":15}}"#
            ),
            Command::ZoneSet {
                zone: 2,
                sets: vec![
                    ZoneSet::Rect(Rect {
                        x: 1.0,
                        y: 2.0,
                        z: 4.0,
                        w: 4.0,
                        h: 3.0,
                        rot: 15.0,
                    }),
                    ZoneSet::Plane(Plane::Tilted {
                        pan: 10.0,
                        tilt: 30.0
                    }),
                    ZoneSet::Depth(Depth {
                        near: Some(3.0),
                        far: None
                    }),
                ]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"zone.set","zone":2,"plane":"Front"}"#),
            Command::ZoneSet {
                zone: 2,
                sets: vec![ZoneSet::Plane(Plane::Front)]
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"zone.set","zone":2,"plane":"Up"}"#).is_err());
    }

    #[test]
    fn ipc_74_the_snapshot_carries_plane_and_depth() {
        use cmdmx_core::zone::{Depth, Plane, Rect, ZoneSet};
        let mut e = zone_engine();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        let v = snapshot_of(&e);
        assert_eq!(v["zones"][0]["plane"], json!("Top"));
        assert_eq!(v["zones"][0]["depth"], json!({}));
        let depth = Depth {
            near: None,
            far: Some(1.0),
        };
        e.zone_set(
            z,
            &[
                ZoneSet::Rect(Rect { z: 2.0, ..rect }),
                ZoneSet::Plane(Plane::Side),
                ZoneSet::Depth(depth),
            ],
        )
        .unwrap();
        let v = snapshot_of(&e);
        assert_eq!(v["zones"][0]["plane"], json!("Side"));
        assert_eq!(v["zones"][0]["depth"], json!({"far": 1.0}));
        assert_eq!(v["zones"][0]["rect"]["z"], json!(2.0));
    }

    // IPC-74 (ZON-25, ZDB-02): `zone.set` also takes `box` ({x, y, z, w, d, h, rot?}) and `slice`
    // ("Top", "Front", "Side"), in the order rect, plane, depth, box, slice, bpm, …; the snapshot's
    // zones carry `box` (null when none) and `slice` always, and a volume's members carry w:
    // `[fixture, cell|null, u, v, w]` (a flat zone's stay four long). The effect catalogue lists
    // the 3D contents as `shapes.volume`: ["Plane3", "Sphere", "Noise3"].

    #[test]
    fn ipc_74_zone_set_takes_box_and_slice() {
        use cmdmx_core::zone::{Box3, Plane, Slice, ZoneSet};
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(
                r#"{"v":1,"cmd":"zone.set","zone":2,"slice":"Top","box":{"x":1,"y":2,"z":3,"w":4,"d":5,"h":6},"plane":"Volume"}"#
            ),
            Command::ZoneSet {
                zone: 2,
                sets: vec![
                    ZoneSet::Plane(Plane::Volume),
                    ZoneSet::Box(Box3 {
                        x: 1.0,
                        y: 2.0,
                        z: 3.0,
                        w: 4.0,
                        d: 5.0,
                        h: 6.0,
                        rot: 0.0,
                    }),
                    ZoneSet::Slice(Slice::Top),
                ]
            }
        );
        assert!(parse_command(r#"{"v":1,"cmd":"zone.set","zone":2,"slice":"Up"}"#).is_err());
    }

    #[test]
    fn ipc_74_a_volume_s_snapshot_carries_box_slice_and_w() {
        use cmdmx_core::zone::{Box3, Plane, Rect, Slice, ZoneSet};
        let mut e = zone_engine();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        let v = snapshot_of(&e);
        assert_eq!(v["zones"][0]["box"], json!(null));
        assert_eq!(v["zones"][0]["slice"], json!("Front"));
        assert_eq!(v["zones"][0]["members"], json!([[1, null, 0.75, 0.5]]));
        let b = Box3 {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            d: 1.0,
            h: 2.0,
            rot: 0.0,
        };
        e.zone_set(
            z,
            &[
                ZoneSet::Box(b),
                ZoneSet::Plane(Plane::Volume),
                ZoneSet::Slice(Slice::Side),
            ],
        )
        .unwrap();
        let v = snapshot_of(&e);
        assert_eq!(v["zones"][0]["plane"], json!("Volume"));
        assert_eq!(
            v["zones"][0]["box"],
            json!({"x":0.0,"y":0.0,"z":0.0,"w":2.0,"d":1.0,"h":2.0,"rot":0.0})
        );
        assert_eq!(v["zones"][0]["slice"], json!("Side"));
        assert_eq!(v["zones"][0]["members"], json!([[1, null, 0.75, 0.5, 0.5]]));
    }

    // IPC-74 (ZON-26, 27, ZDB-03): a zone made on the plane of a view, a height for the selection,
    // and the corners of a tilted canvas.
    #[test]
    fn ipc_74_zones_are_made_on_a_plane_and_heights_arranged() {
        use cmdmx_core::patch::Arrangement;
        use cmdmx_core::zone::Plane;
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        let rect = r#""rect":{"x":0,"y":0,"z":2,"w":4,"h":4}"#;
        let made = |plane: &str| {
            let s = format!(r#"{{"v":1,"cmd":"zone.create","name":"F",{rect}{plane}}}"#);
            match ok(&s) {
                Command::ZoneCreate { plane, .. } => plane,
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(made(""), Plane::Top);
        assert_eq!(made(r#","plane":"Front""#), Plane::Front);
        match ok(r#"{"v":1,"cmd":"zone.from_selection","name":"S","plane":"Side"}"#) {
            Command::ZoneFromSelection { plane, .. } => assert_eq!(plane, Plane::Side),
            other => panic!("{other:?}"),
        }
        assert!(parse_command(r#"{"v":1,"cmd":"zone.create","name":"F","plane":"Up"}"#).is_err());
        let height = |s: &str| match ok(s) {
            Command::PatchArrange { arrangement, .. } => arrangement,
            other => panic!("{other:?}"),
        };
        assert_eq!(
            height(r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"height","first":4.5}"#),
            Arrangement::Height {
                first: 4.5,
                last: None
            }
        );
        assert_eq!(
            height(
                r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"height","first":1,"last":2}"#
            ),
            Arrangement::Height {
                first: 1.0,
                last: Some(2.0)
            }
        );
        assert!(
            parse_command(r#"{"v":1,"cmd":"patch.arrange","ids":[3],"shape":"height"}"#).is_err()
        );
    }

    #[test]
    fn ipc_74_a_tilted_zone_carries_its_corners() {
        use cmdmx_core::zone::{Plane, Rect, ZoneSet};
        let mut e = zone_engine();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 3.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        assert_eq!(snapshot_of(&e)["zones"][0]["corners"], json!(null));
        let flat = Plane::Tilted {
            pan: 0.0,
            tilt: 0.0,
        };
        e.zone_set(z, &[ZoneSet::Plane(flat)]).unwrap();
        assert_eq!(
            snapshot_of(&e)["zones"][0]["corners"],
            json!([
                [-1.0, -0.5, 3.0],
                [1.0, -0.5, 3.0],
                [1.0, 0.5, 3.0],
                [-1.0, 0.5, 3.0]
            ])
        );
    }

    #[test]
    fn ipc_74_the_catalogue_lists_the_3d_contents() {
        let v = snapshot_of(&engine());
        assert_eq!(
            v["effect_catalogue"]["shapes"]["volume"],
            json!(["Plane3", "Sphere", "Noise3"])
        );
    }

    #[test]
    fn ipc_72_a_zones_delta_follows_a_change() {
        let mut e = zone_engine();
        let mut published = Published::new(&e, &[], &show_state());
        let rect = cmdmx_core::zone::Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        let zones = deltas(&d, "zones");
        assert_eq!(zones.len(), 1, "{d:?}");
        assert_eq!(zones[0]["zones"], snapshot_of(&e)["zones"]);
        e.tick(0.05);
        assert!(deltas(&published.diff(&e, &[], &show_state()), "zones").is_empty());
        let edit = cmdmx_core::patch::PlaceEdit {
            x: Some(5.0),
            ..Default::default()
        };
        e.patch_place(&[1], &edit).unwrap(); // the member leaves
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "zones")[0]["zones"][0]["members"], json!([]));
        e.zone_rename(z, "Back").unwrap();
        e.tick(0.1);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "zones")[0]["zones"][0]["name"], json!("Back"));
    }

    // ---- ZNB-05: NDI on the wire (ZON-14, 15, 19) --------------------------------------------
    //
    // API under test: `Command::NdiSources` (`ndi.sources`, not an undo step: the main loop asks
    // the finder for 10 s more); `"template":"Ambilight"` with an optional `"ndi"` source name,
    // `Template::Ambilight { source }`. The snapshot's `ndi` is `Engine::ndi()`; an `ndi` delta
    // carries it whole after a change.

    #[test]
    fn zon_14_ndi_sources_parses() {
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"ndi.sources"}"#).unwrap(),
            Command::NdiSources
        );
    }

    #[test]
    fn zon_14_the_snapshot_and_a_delta_carry_what_the_finder_found() {
        let mut e = zone_engine();
        let mut published = Published::new(&e, &[], &show_state());
        e.ndi_set(true, vec!["STUDIO (Screen)".into()]);
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        let ndi = deltas(&d, "ndi");
        assert_eq!(ndi.len(), 1, "{d:?}");
        let want = json!({"available": true, "sources": ["STUDIO (Screen)"]});
        assert_eq!(ndi[0]["ndi"], want);
        assert_eq!(snapshot_of(&e)["ndi"], want);
        e.tick(0.05);
        assert!(deltas(&published.diff(&e, &[], &show_state()), "ndi").is_empty());
    }

    #[test]
    fn zon_19_ambilight_parses_and_takes_the_first_source() {
        use cmdmx_core::zone::Template;
        assert_eq!(
            parse_command(r#"{"v":1,"cmd":"zone.create","name":"A","template":"Ambilight"}"#)
                .unwrap(),
            Command::ZoneCreate {
                name: "A".into(),
                rect: None,
                template: Some(Template::Ambilight { source: None }),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        assert_eq!(
            parse_command(
                r#"{"v":1,"cmd":"zone.from_selection","name":"A","template":"Ambilight","ndi":"PC (1)"}"#
            )
            .unwrap(),
            Command::ZoneFromSelection {
                name: "A".into(),
                template: Some(Template::Ambilight {
                    source: Some("PC (1)".into())
                }),
                plane: cmdmx_core::zone::Plane::Top,
            }
        );
        let mut e = zone_engine();
        let json = r#"{"v":1,"cmd":"zone.create","name":"A","template":"Ambilight"}"#;
        assert!(run_json(&mut e, json).is_err(), "no source found yet");
        e.ndi_set(true, vec!["PC (1)".into()]);
        run_json(&mut e, json).unwrap();
        assert_eq!(
            e.zones()[0].layers[0].contents,
            vec![cmdmx_core::zone::Content::Ndi {
                source: "PC (1)".into()
            }]
        );
    }

    // ---- ZNB-04: the media library on the wire (ZON-12, 15) ---------------------------------
    //
    // API under test: `Command::MediaImport { path }`, `MediaRename { media, name }`,
    // `MediaRemove { media }`, `MediaRelink { media, path }`. The snapshot's `media` is the
    // library as the show saves it, each with `missing` (bool); a `media` delta carries the whole
    // list after any change; a zone's `status` names a missing file.

    fn clouds() -> cmdmx_core::zone::Media {
        cmdmx_core::zone::Media {
            id: 0,
            name: "Clouds".into(),
            file: "clouds.mov".into(),
            sha256: "ab".repeat(32),
            width: 1280,
            height: 720,
            duration: 4.0,
            fps: 25.0,
            thumbnail: String::new(),
            ..cmdmx_core::zone::Media::default()
        }
    }

    #[test]
    fn zon_12_the_media_commands_parse() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.import","path":"/tmp/a.mov"}"#),
            Command::MediaImport {
                paths: vec!["/tmp/a.mov".into()],
                timeline: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.rename","media":2,"name":"Sea"}"#),
            Command::MediaRename {
                media: 2,
                name: "Sea".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.remove","media":2}"#),
            Command::MediaRemove { media: 2 }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.relink","media":2,"path":"/tmp/b.mov"}"#),
            Command::MediaRelink {
                media: 2,
                path: "/tmp/b.mov".into()
            }
        );
        for bad in [
            r#"{"v":1,"cmd":"media.import"}"#,
            r#"{"v":1,"cmd":"media.rename","media":2}"#,
            r#"{"v":1,"cmd":"media.remove"}"#,
            r#"{"v":1,"cmd":"media.relink","media":2}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn zon_12_rename_and_remove_act_on_the_engine() {
        let mut e = engine();
        let m = e.media_add(clouds()).unwrap();
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"media.rename","media":{m},"name":"Sky"}}"#),
        )
        .unwrap();
        assert_eq!(e.media()[0].name, "Sky");
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"media.remove","media":{m}}}"#),
        )
        .unwrap();
        assert!(e.media().is_empty());
    }

    #[test]
    fn zon_12_the_snapshot_and_a_delta_carry_the_media() {
        let mut e = zone_engine();
        let mut published = Published::new(&e, &[], &show_state());
        let m = e.media_add(clouds()).unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        let media = deltas(&d, "media");
        assert_eq!(media.len(), 1, "{d:?}");
        assert_eq!(media[0]["media"], snapshot_of(&e)["media"]);
        let v = snapshot_of(&e);
        assert_eq!(v["media"][0]["id"], json!(m));
        assert_eq!(v["media"][0]["name"], json!("Clouds"));
        assert_eq!(v["media"][0]["file"], json!("clouds.mov"));
        assert_eq!(v["media"][0]["duration"], json!(4.0));
        assert_eq!(v["media"][0]["missing"], json!(false));
        e.tick(0.05);
        assert!(deltas(&published.diff(&e, &[], &show_state()), "media").is_empty());
        let rect = cmdmx_core::zone::Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        e.zone_layer_add(
            z,
            cmdmx_core::zone::Content::Video {
                media: m,
                mode: cmdmx_core::zone::VideoMode::Loop,
            },
            None,
        )
        .unwrap();
        e.media_set_missing(m, true);
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "media")[0]["media"][0]["missing"], json!(true));
        let status = &deltas(&d, "zones")[0]["zones"][0]["status"];
        assert!(
            status[0].as_str().unwrap().contains("clouds.mov"),
            "{status}"
        );
    }

    // ---- MLB-01: the media library on the wire (IPC-73, MED-08) -----------------------------
    //
    // API under test: `Command::MediaImport { paths: Vec<String> }` (`paths`, or one `path` as
    // before), `MediaSourceAdd { ndi_name, name: Option<String> }`, `MediaTag { media, tags }`,
    // `MediaRemoveUnused`, `MediaReplace { media, path }` and `Show(ShowRequest::Collect { path })`.
    // Each snapshot and `media` delta entry carries the show's fields plus `users` (the core's
    // `MediaUser`s), `missing`, `live` (a source's) and the 96 x 96 `thumbnail`.

    #[test]
    fn ipc_73_the_new_media_commands_parse() {
        let ok = |json: &str| parse_command(json).unwrap_or_else(|e| panic!("{json}: {e}"));
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.import","paths":["/tmp/a.png","/tmp/b.mov"]}"#),
            Command::MediaImport {
                paths: vec!["/tmp/a.png".into(), "/tmp/b.mov".into()],
                timeline: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.import","path":"/tmp/a.mov"}"#),
            Command::MediaImport {
                paths: vec!["/tmp/a.mov".into()],
                timeline: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.source_add","ndi_name":"PC (Beamer)"}"#),
            Command::MediaSourceAdd {
                ndi_name: "PC (Beamer)".into(),
                name: None
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.source_add","ndi_name":"PC (Beamer)","name":"Beamer"}"#),
            Command::MediaSourceAdd {
                ndi_name: "PC (Beamer)".into(),
                name: Some("Beamer".into())
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.tag","media":3,"tags":["Kerst"]}"#),
            Command::MediaTag {
                media: 3,
                tags: vec!["Kerst".into()]
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.remove_unused"}"#),
            Command::MediaRemoveUnused
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"media.replace","media":3,"path":"/tmp/c.png"}"#),
            Command::MediaReplace {
                media: 3,
                path: "/tmp/c.png".into()
            }
        );
        assert_eq!(
            ok(r#"{"v":1,"cmd":"show.collect","path":"/tmp/Kerk"}"#),
            Command::Show(ShowRequest::Collect {
                path: "/tmp/Kerk".into()
            })
        );
        for bad in [
            r#"{"v":1,"cmd":"media.import","paths":[]}"#,
            r#"{"v":1,"cmd":"media.source_add"}"#,
            r#"{"v":1,"cmd":"media.tag","media":3}"#,
            r#"{"v":1,"cmd":"media.replace","media":3}"#,
            r#"{"v":1,"cmd":"show.collect"}"#,
        ] {
            assert!(parse_command(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn ipc_73_source_add_tag_and_remove_unused_act_on_the_engine() {
        let mut e = engine();
        run_json(
            &mut e,
            r#"{"v":1,"cmd":"media.source_add","ndi_name":"PC (Beamer)","name":"Beamer"}"#,
        )
        .unwrap();
        let id = e.media()[0].id;
        run_json(
            &mut e,
            &format!(r#"{{"v":1,"cmd":"media.tag","media":{id},"tags":["Kerst"]}}"#),
        )
        .unwrap();
        assert_eq!(e.media()[0].tags, vec!["Kerst".to_string()]);
        run_json(&mut e, r#"{"v":1,"cmd":"media.remove_unused"}"#).unwrap();
        assert!(e.media().is_empty());
    }

    #[test]
    fn ipc_73_the_snapshot_carries_kind_users_missing_live_and_the_thumbnail() {
        let mut e = zone_engine();
        let mut published = Published::new(&e, &[], &show_state());
        let mut c = clouds();
        c.thumbnail = "iVBORw0KGgo=".into();
        let m = e.media_add(c).unwrap();
        let n = e.media_source_add("PC (Beamer)", None).unwrap();
        e.ndi_set(true, vec!["PC (Beamer)".into()]);
        let rect = cmdmx_core::zone::Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        e.zone_layer_add(
            z,
            cmdmx_core::zone::Content::Video {
                media: m,
                mode: cmdmx_core::zone::VideoMode::Loop,
            },
            None,
        )
        .unwrap();
        e.tick(0.025);
        let v = snapshot_of(&e);
        let video = &v["media"][0];
        assert_eq!(video["kind"], json!("Video"));
        assert_eq!(video["thumbnail"], json!("iVBORw0KGgo="));
        assert_eq!(video["missing"], json!(false));
        assert_eq!(video["users"][0]["kind"], json!("Layer"));
        assert_eq!(video["users"][0]["zone"], json!(z));
        assert_eq!(video["users"][0]["layer"], json!(0));
        assert!(video["users"][0]["label"]
            .as_str()
            .unwrap()
            .contains("Stage"));
        let source = &v["media"][1];
        assert_eq!(source["id"], json!(n));
        assert_eq!(source["kind"], json!("Source"));
        assert_eq!(source["live"], json!(true));
        assert_eq!(source["users"], json!([]));
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "media")[0]["media"], v["media"]);
        e.ndi_set_silent("PC (Beamer)", true);
        e.tick(0.05);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "media")[0]["media"][1]["live"], json!(false));
    }

    #[test]
    fn ipc_73_med_04_users_follow_an_edit_and_are_not_worked_out_every_tick() {
        let mut e = zone_engine();
        let m = e.media_add(clouds()).unwrap();
        let mut published = Published::new(&e, &[], &show_state());
        let rect = cmdmx_core::zone::Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 2.0,
            h: 1.0,
            rot: 0.0,
        };
        let mut h = cmdmx_core::undo::History::default();
        h.edit(&mut e, "Layer", None, |e| {
            let z = e.zone_create("Stage", rect)?;
            e.zone_layer_add(
                z,
                cmdmx_core::zone::Content::Video {
                    media: m,
                    mode: cmdmx_core::zone::VideoMode::Loop,
                },
                None,
            )
        })
        .unwrap();
        e.tick(0.025);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(
            deltas(&d, "media")[0]["media"][0]["users"][0]["kind"],
            json!("Layer")
        );
        assert_eq!(published.media_edits, e.edits());
        e.tick(0.05);
        assert!(deltas(&published.diff(&e, &[], &show_state()), "media").is_empty());
        h.undo(&mut e).unwrap();
        e.tick(0.075);
        let d = published.diff(&e, &[], &show_state());
        assert_eq!(deltas(&d, "media")[0]["media"][0]["users"], json!([]));
    }
}
