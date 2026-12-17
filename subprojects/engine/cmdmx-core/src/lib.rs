//! CMDMX engine core.
//!
//! Pure, deterministic, no I/O. Time is passed in; the caller owns the clock.
//! Behavioural reference: Avolites Titan (see `specs/modules/*.md`).
//!
//! Module map (phase 1):
//! - [`attribute`]  attribute groups (I P C G B E S FX) and HTP/LTP kind
//! - [`profile`]    fixture profiles with modes (own model, importers later — ADR-006, `specs/modules/fixture-library.md`)
//! - [`library`]    fixture library importers: QLC+ `.qxf` (LIB-05..10, 15..18)
//! - [`colour`]     colour as one value: target RGB, HSI/RGB/CMY wheel views (ADR-005)
//! - [`value`]      what an attribute holds: a level or a colour
//! - [`palette`]    palettes: storage, kind detection, resolving, icons (`specs/modules/palettes.md`)
//! - [`output`]    output nodes: where a line is sent (`specs/modules/output-protocols.md` OUT-13, OUT-25..28)
//! - [`patch`]      fixtures on universes/addresses
//! - [`playback`]   playbacks: handles, cues, options, runtime level
//! - `cuelist`      cue lists running: transitions, links, tracking (`specs/modules/cuelists.md`)
//! - [`programmer`] selection, sub-selection and manual values (`specs/modules/programmer.md`)
//! - [`command`]    command line parser (`specs/modules/programmer.md` PRG-08..11)
//! - [`show`]       the show file: schema, (de)serialisation, migrations (`specs/modules/showfile.md`)
//! - [`image`]      images in the show (`specs/modules/effects.md` FX-86)
//! - [`effect`]     effects: shapes, member positions, phase, clock, looks (`specs/modules/effects.md`)
//! - [`zone`]       zones: a composed picture over a rectangle of the plan (`specs/modules/zones.md`)
//! - [`timeline`]   what a timeline holds (`specs/modules/timeline.md` TML-01..04)
//! - [`engine`]     the merge (`specs/modules/engine-merge.md`)
//! - [`scenario`]   JSON scenario format used by `tests/scenarios/*.json`

pub mod attribute;
pub mod colour;
pub mod command;
mod cuelist;
pub mod easy;
pub mod effect;
pub mod engine;
pub mod gel;
pub mod image;
pub mod intensity;
pub mod library;
pub mod merge;
pub mod mvr;
pub mod output;
pub mod palette;
pub mod patch;
pub mod playback;
pub mod profile;
pub mod programmer;
pub mod report;
pub mod scenario;
pub mod show;
pub mod timeline;
pub mod undo;
pub mod value;
pub mod zone;

/// Seconds on the caller's clock. Never read from the system clock inside core.
pub type Timestamp = f64;

/// Index of a DMX universe (1-based, as users see it).
pub type UniverseId = u16;

/// One DMX universe frame: 512 slots, start code handled by the transport layer.
pub const UNIVERSE_SIZE: usize = 512;

/// Errors the core reports instead of panicking. Every one of these is a
/// rejected action; the engine keeps ticking and keeps its previous frame.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CoreError {
    /// PRG-106: Highlight would change the stage while Blind.
    #[error("Blind: Highlight would change the stage")]
    BlindHighlight,
    /// PRG-108: a stored change would show on stage; the sentence says what.
    #[error("{0}")]
    OnStage(String),
    /// PAL-36: Edit is busy or has nothing to edit; the sentence says what.
    #[error("{0}")]
    EditRefused(String),
    /// PRG-115: Align is refused; the sentence says why.
    #[error("{0}")]
    AlignRefused(String),
    #[error("unknown fixture id {0}")]
    UnknownFixture(u32),
    #[error("fixture {fixture} has no cell {cell}")]
    UnknownCell { fixture: u32, cell: u16 },
    #[error("unknown playback id {0}")]
    UnknownPlayback(u32),
    /// IPC-46: `programmer.ct_step` named a step that does not exist.
    #[error("unknown colour temperature step \"{0}\"")]
    UnknownCtStep(String),
    #[error("unknown profile '{0}'")]
    UnknownProfile(String),
    /// PAT-42: the show's profile has no library entry to update from.
    #[error("'{0}' is not in the library")]
    NotInLibrary(String),
    #[error("profile '{profile}' has no mode '{mode}'")]
    UnknownMode { profile: String, mode: String },
    /// LIB-25: a profile edit the show's content does not allow, with the reason as plain text.
    #[error("{0}")]
    ProfileInUse(String),
    #[error("invalid profile (mode '{mode}'): {problem}")]
    InvalidProfile { mode: String, problem: String },
    #[error("fixture {fixture} at universe {universe} address {address} exceeds the universe")]
    AddressOutOfRange {
        fixture: u32,
        universe: UniverseId,
        address: u16,
    },
    #[error("{number} would overlap {other} at {universe}.{address}")]
    PatchOverlap {
        number: u32,
        other: u32,
        universe: UniverseId,
        address: u16,
    },
    /// PAT-30: a parked fixture cannot be selected (the user number).
    #[error("{0} is parked")]
    Parked(u32),
    /// PAT-31: the remembered place is taken by now.
    #[error("{number} would overlap {other} at {universe}.{address}: give it a free address")]
    UnparkOverlap {
        number: u32,
        other: u32,
        universe: UniverseId,
        address: u16,
    },
    #[error("number {0} is already in use")]
    NumberInUse(u32),
    #[error("user numbers start at 1")]
    InvalidNumber,
    #[error("no free run of addresses in universe {universe}")]
    NoFreeAddresses { universe: UniverseId },
    #[error("no free fixture numbers")]
    NoFreeNumbers,
    #[error("invalid handle page {page} slot {slot}")]
    InvalidHandle { page: u16, slot: u16 },
    #[error("invalid fixture count {0} (expected at least 1)")]
    InvalidCount(u32),
    #[error("fixture id {0} is already patched")]
    DuplicateFixture(u32),
    /// PRG-104: a typed value outside the attribute's range, worded for the operator.
    #[error("{0}")]
    ValueRefused(String),
    #[error("invalid value {0} (expected 0.0..=1.0)")]
    InvalidLevel(f32),
    #[error("page {0} does not exist (pages are 1 to {max})", max = crate::playback::PAGES)]
    InvalidPage(u16),
    /// CUE-71: `page.set` while a list is unfolded.
    #[error("cue page {page} does not exist (the list on {list} has 1 to {pages})")]
    InvalidCuePage { page: u16, pages: u16, list: String },
    #[error("fixture {fixture} attribute '{attribute}' takes a different kind of value")]
    WrongValueKind { fixture: u32, attribute: String },
    #[error("unknown group id {0}")]
    UnknownGroup(u32),
    #[error("Group {0} is empty")]
    GroupEmpty(u32),
    #[error("Group {0} is used")]
    GroupUsed(u32),
    /// PRG-97: Record over a used group without a mode.
    #[error("Group {0} is used: Replace or Merge")]
    GroupUsedRecord(u32),
    #[error("Group {0} cannot go onto itself")]
    GroupOntoItself(u32),
    #[error("Group {group} is mastered by handle {page}.{slot}: delete the master first")]
    GroupMastered { group: u32, page: u16, slot: u16 },
    #[error("fixture {fixture} has no attribute '{attribute}'")]
    UnknownAttribute { fixture: u32, attribute: String },
    /// PAT-44: a behaviour field out of range, low above high, or Colour.
    #[error("{0}")]
    InvalidBehaviour(String),
    /// PLN-01..05: a place, an arrangement parameter or the plan grid out of range, or too few
    /// placed fixtures to align or distribute.
    #[error("{0}")]
    InvalidPlace(String),
    #[error("Nothing to undo")]
    NothingToUndo,
    #[error("Nothing to redo")]
    NothingToRedo,
    #[error("nothing is selected")]
    EmptySelection,
    /// PAT-19: a range command lists the same fixture twice.
    #[error("fixture id {0} is listed twice")]
    RepeatedFixture(u32),
    /// PAT-41.
    #[error("the two ranges differ in size ({ids} and {with})")]
    SwapSizes { ids: usize, with: usize },
    /// PAT-22: `fixture` is a user number.
    #[error("{fixture} has no mode '{mode}'")]
    FixtureLacksMode { fixture: u32, mode: String },
    #[error("no selected fixture has attribute '{0}'")]
    AttributeNotInTargets(String),
    #[error("invalid pattern of {0} stages (expected 2 to 32)")]
    InvalidPattern(usize),
    /// PRG-73: a grid field is out of range.
    #[error("{0}")]
    InvalidGrid(String),
    /// PRG-71: an order tool needs two items.
    #[error("Order: select at least two fixtures")]
    OrderTooShort,
    /// PRG-75: a grid shortcut needs a selection.
    #[error("Select fixtures first")]
    SelectFirst,
    /// PRG-67: a gel table row does not parse or convert.
    #[error("invalid gel table: {0}")]
    InvalidGel(String),
    /// PRG-68: `Lee n` names a number that is not in the table.
    #[error("LEE {0} is not in the gel table")]
    UnknownGel(u32),
    #[error("unknown palette {0}")]
    UnknownPalette(u32),
    #[error("palette numbers are 1 to {max}", max = crate::palette::MAX_NUMBER)]
    InvalidPaletteNumber(u32),
    #[error("palette number {0} is already in use")]
    PaletteNumberInUse(u32),
    #[error("no free palette numbers")]
    NoFreePaletteNumbers,
    #[error("palette id {0} is already in use")]
    DuplicatePalette(u32),
    #[error("{window} cell {handle} is not a place for a palette (handles start at 1)")]
    InvalidPaletteCell { window: String, handle: u16 },
    #[error("{window} cell {handle} already holds a palette")]
    PaletteCellInUse { window: String, handle: u16 },
    #[error("Palette {0} is used: Replace, Merge or Quick Merge")]
    PaletteUsed(u32),
    #[error("Nothing in the programmer for {0}")]
    NothingToRecord(String),
    #[error("Palette {0} does not fit the selection{hint}", hint = if *.1 { ". To add these fixtures, set them and Update the palette" } else { "" })]
    PaletteDoesNotFit(String, bool),
    #[error("All: nothing in the programmer")]
    NothingForAll,
    #[error("Record as Shared: the values differ inside a fixture type")]
    SharedValuesDiffer,
    #[error("a legend is at most {max} characters", max = crate::palette::MAX_LEGEND)]
    InvalidLegend,
    #[error("invalid icon id '{0}' (expected category.name, lower case a-z 0-9 . -, at most 48 characters)")]
    InvalidIcon(String),
    #[error("import of '{source}' failed: {problem}")]
    ImportFailed {
        // `r#` keeps thiserror from treating this String as an error source.
        r#source: String,
        problem: String,
    },
    #[error("export of '{model}' failed: {problem}")]
    ExportFailed { model: String, problem: String },
    #[error("invalid palette time {0} (expected 0 to 600 s)")]
    InvalidPaletteTime(f32),
    #[error("invalid palette overlap {0} (expected 0 to 100 %)")]
    InvalidPaletteOverlap(f32),
    #[error("Handle {page}.{slot} is used: Replace or Merge")]
    HandleUsedRecord { page: u16, slot: u16 },
    #[error("Handle {page}.{slot} is used")]
    HandleUsed { page: u16, slot: u16 },
    /// PBK-50: Retain needs the sources on one page.
    #[error("Sources on {0} pages: use Bunch Up")]
    SourcesOnPages(usize),
    /// PAL-34: Retain needs the sources in one window.
    #[error("Sources in {0} windows: use Bunch Up")]
    SourcesInWindows(usize),
    /// PBK-51: a `Locked` playback of another handle sits on the target; swap cannot move it.
    #[error("Handle {page}.{slot} is locked by {by_page}.{by_slot}")]
    HandleLocked {
        page: u16,
        slot: u16,
        by_page: u16,
        by_slot: u16,
    },
    #[error("Nothing in the programmer to record")]
    NothingToRecordPlayback,
    #[error("Off: nothing of the selection is in the programmer")]
    NothingToOff,
    #[error("invalid time {0} (expected 0 to 600 s)")]
    InvalidTime(f32),
    #[error("invalid Move in dark time {0} (expected 0 to 60 s)")]
    InvalidMidTime(f32),
    #[error("invalid overlap {0} (expected 0 to 100 %)")]
    InvalidOverlap(f32),
    #[error("invalid playback group {0} (expected 1 to 99)")]
    InvalidGroup(u8),
    #[error("slot {slot} already holds a Locked playback")]
    SlotAlreadyLocked { slot: u16 },
    #[error("invalid halo colour (components are 0.0 to 1.0)")]
    InvalidHalo,
    #[error("Q{0} exists: Replace, Merge or Update")]
    CueExists(crate::playback::CueNumber),
    #[error("Name a cue: {0} is not running")]
    NameACue(String),
    #[error("Handle {page}.{slot} holds {master}")]
    HoldsMaster {
        page: u16,
        slot: u16,
        master: String,
    },
    #[error("there is no cue Q{0}")]
    UnknownCue(crate::playback::CueNumber),
    #[error("Q{0} is already in use")]
    CueNumberInUse(crate::playback::CueNumber),
    #[error("cue numbers run from 0.001 to 9999.999 with at most three decimals")]
    InvalidCueNumber,
    #[error("No room {0}: renumber")]
    NoCueRoom(String),
    #[error("Q{0} is the last cue: Delete the playback instead")]
    LastCue(crate::playback::CueNumber),
    #[error("No cue list connected")]
    NoCueListConnected,
    #[error("playback {0} is not a cue list")]
    NotACueList(u32),
    /// GRM-21: `master.group` on a playback that is no group master.
    #[error("Playback {0} is not a group master")]
    NotAGroupMaster(u32),
    /// A list action that does not apply now, e.g. "Q3 is the last cue" (CUE-10, CUE-11).
    #[error("{0}")]
    ListRefused(String),
    #[error("invalid {0}")]
    InvalidOption(String),
    #[error("invalid command: {0}")]
    InvalidCommand(String),
    /// EZY-02, EZY-04: an Easy view or code that is refused, with the reason as plain text.
    #[error("{0}")]
    InvalidEasy(String),
    /// TML-02: a timeline edit that is refused, with the sentence the operator reads.
    #[error("{0}")]
    TimelineRefused(String),
    /// OUT-28: an output node edit that is refused, with the reason as plain text.
    #[error("{0}")]
    InvalidOutput(String),
    #[error("unknown output node {0}")]
    UnknownNode(u32),
    #[error("output node {0} cannot change its kind")]
    NodeKindChanged(u32),
    #[error("not a show file: {0}")]
    InvalidShow(String),
    #[error("{name} was made by a newer CMDMX (schema {found}; this one reads up to {supported})")]
    ShowTooNew {
        name: String,
        found: u64,
        supported: u32,
    },
}

/// A non-fatal condition surfaced to the UI. The engine never stops for a warning.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub at: Timestamp,
    pub message: String,
}
