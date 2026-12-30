//! Playbacks: a handle with content, a priority, a fader mode and a live level.
//!
//! Storage and options (`specs/modules/playbacks.md` PBK-06..14, 24, 31..34); the engine owns
//! the state and the actions.
//!
//! Cue lists run in `cuelist`: the live state of a list sits in [`PlaybackState::run`].
//!
//! Behaviour on the frame (VS2-21, PBK-15..23, 25..30): the live [`PlaybackState`] holds the
//! fader, Flash/Swop/Latch, the intensity master *m* and its timers. An action (fader, Flash,
//! Swop, Latch, Release) changes the inputs and fires or blocks the playback at once; the next
//! `Engine::tick` starts every timer from its own timestamp (as palette fades do, PAL-13), moves
//! *m*, captures the values LTP attributes fade from, and kills what has reached its kill
//! point. A kill turns the masked LTP attributes into a [`Release`] that fades back to what is
//! underneath. Nothing here reads a clock.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::attribute::AttributeGroup;
use crate::colour::TargetColour;
use crate::cuelist::ListRun;
use crate::effect::{Entry, Stack};
use crate::palette::{RecordBy, RecordMode};
use crate::patch::FixtureId;
use crate::programmer::{GroupId, Item};
use crate::timeline::Timeline;
use crate::value::{Stored, Value};
use crate::{CoreError, Timestamp};

pub type PlaybackId = u32;

/// PBK-06: the number of pages of playbacks.
pub const PAGES: u16 = 10;

/// Titan's five priority levels, lowest first. Ordering is meaningful.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Normal,
    High,
    /// Same level as manually set attributes in the programmer.
    Programmer,
    VeryHigh,
}

/// Titan cue fader modes. Mode 3 (crossfade) is phase 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum FaderMode {
    /// HTP follows the fader; LTP snaps at the trigger point. Fade-out time ignored.
    Mode0,
    /// HTP fades in/out with times; LTP fades in then stays.
    Mode1,
    /// Both HTP and LTP follow the fader proportionally.
    Mode2,
}

impl From<u8> for FaderMode {
    fn from(v: u8) -> Self {
        match v {
            1 => FaderMode::Mode1,
            2 => FaderMode::Mode2,
            _ => FaderMode::Mode0,
        }
    }
}

impl From<FaderMode> for u8 {
    fn from(m: FaderMode) -> Self {
        match m {
            FaderMode::Mode0 => 0,
            FaderMode::Mode1 => 1,
            FaderMode::Mode2 => 2,
        }
    }
}

/// Attribute values a playback proposes: item (a fixture or one of its cells, PRG-52) →
/// attribute name → value or palette reference.
pub type Values = BTreeMap<Item, BTreeMap<String, Stored>>;

/// PBK-19: when a playback leaves the merge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum KillPoint {
    /// Effective level 0 and the intensity master has reached 0.
    #[default]
    FadeOutComplete,
    /// As soon as the effective level is 0.
    FaderAtZero,
}

/// FX-46: whether the playback's master scales its effects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeSize {
    /// FX-25: the master scales every effect.
    #[default]
    Fader,
    /// No effect follows the master.
    Fixed,
    /// Only effects on `Htp` attributes follow the master.
    HtpFader,
}

/// FX-47: which other playbacks' shapes a held Swop stops.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwopShapes {
    /// All of them.
    #[default]
    All,
    /// Only those on `Htp` attributes.
    Intensity,
}

pub(crate) fn is_default_swop_shapes(v: &SwopShapes) -> bool {
    *v == SwopShapes::default()
}

fn is_default_shape_size(v: &ShapeSize) -> bool {
    *v == ShapeSize::default()
}

/// FX-56: where a playback's shapes take their speed from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeSpeedSource {
    /// Each shape's own source.
    #[default]
    Entry,
    /// No master: each shape's own BPM.
    Free,
    /// BPM master 1-8.
    Bpm(u8),
    /// Rate master 1-4.
    Rate(u8),
}

/// FX-56: where a playback's shapes take their size from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeSizeSource {
    /// Each shape's own source.
    #[default]
    Entry,
    /// Size master 1-4.
    Size(u8),
}

/// FX-57: whether the playback's fader sets the speed of its shapes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShapeSpeed {
    #[default]
    Fixed,
    /// Speed × *f*.
    Fader,
    /// Speed × 2*f*.
    Fader200,
}

/// PBK-50: how a list of playbacks lands on its target handles.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Keep the gaps between the sources (they must share a page).
    #[default]
    Retain,
    /// Consecutive slots in handle order.
    Bunch,
}

/// PBK-52: which active playbacks a release takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum ReleaseScope {
    All,
    Page { page: u16 },
    OtherPages { page: u16 },
}

/// PBK-07: Titan's Handle Paging.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Paging {
    /// Shown only on its home page.
    #[default]
    Unlocked,
    /// Shown at its slot on every page.
    Locked,
    /// Shown at its slot on every page whose own slot is empty.
    TransparentLock,
}

/// CUE-02: a cue number in thousandths (0.001–9999.999, at most three decimals), written
/// "Q2.5"; a plain JSON number. Any JSON number parses (CUE-39): one that breaks the rules
/// becomes the invalid number 0, which `Engine::from_show` leaves out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(from = "f64", into = "f64")]
pub struct CueNumber(u32);

/// The largest cue number in thousandths.
const MAX_CUE_NUMBER: u32 = 9_999_999;

impl CueNumber {
    pub fn new(number: f64) -> Option<CueNumber> {
        let thousandths = (number * 1000.0).round();
        let exact = (number * 1000.0 - thousandths).abs() < 1e-6;
        if !(1.0..=f64::from(MAX_CUE_NUMBER)).contains(&thousandths) || !exact {
            return None;
        }
        // In range, so the cast is exact.
        Some(CueNumber(thousandths as u32))
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 1000.0
    }

    /// False for the number a show file's bad number was read as (CUE-39).
    pub fn is_valid(self) -> bool {
        (1..=MAX_CUE_NUMBER).contains(&self.0)
    }

    /// CUE-74: halfway between the cue before `n` and `n`, `n` / 2 for the first cue, cut to three
    /// decimals. `None` when no number fits.
    pub fn halfway_before(n: CueNumber, before: Option<CueNumber>) -> Option<CueNumber> {
        let at = match before {
            Some(b) => b.0 + n.0.saturating_sub(b.0) / 2,
            None => n.0 / 2,
        };
        let fits = at >= 1 && before.is_none_or(|b| at > b.0) && at < n.0;
        fits.then_some(CueNumber(at))
    }

    /// CUE-05: halfway between `current` and `next`, cut to three decimals; ⌊current⌋ + 1
    /// without a next cue. `None` when no number fits.
    pub fn between(current: CueNumber, next: Option<CueNumber>) -> Option<CueNumber> {
        let at = match next {
            Some(next) => current.0 + (next.0.saturating_sub(current.0)) / 2,
            None => (current.0 / 1000 + 1) * 1000,
        };
        let fits = at > current.0 && next.is_none_or(|n| at < n.0) && at <= MAX_CUE_NUMBER;
        fits.then_some(CueNumber(at))
    }
}

impl Default for CueNumber {
    fn default() -> Self {
        CueNumber(1000)
    }
}

impl From<f64> for CueNumber {
    fn from(number: f64) -> Self {
        CueNumber::new(number).unwrap_or(CueNumber(0))
    }
}

impl From<CueNumber> for f64 {
    fn from(number: CueNumber) -> Self {
        number.as_f64()
    }
}

impl std::fmt::Display for CueNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_f64())
    }
}

/// CUE-20: how a cue follows the one before it. Offsets are seconds, 0–600.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Link {
    /// Waits for Go.
    #[default]
    Wait,
    /// Starts `offset` seconds after the previous cue has finished.
    After { offset: f32 },
    /// Starts `offset` seconds after the previous cue started.
    With { offset: f32 },
}

/// CUE-51: what a cue does with the values before it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Track {
    #[default]
    Track,
    Block,
    CueOnly,
    Solo,
}

/// CUE-14: delay and fade (seconds, 0–600) of one attribute group in a cue.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GroupTime {
    pub delay: f32,
    pub fade: f32,
}

/// PBK-34, CUE-02: one cue, its number, times (seconds 0–600, overlap 0–100 %) and values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    #[serde(default)]
    pub delay: f32,
    #[serde(default)]
    pub fade_in: f32,
    /// CUE-56: a time, or `None` = As In (the value of `fade_in`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<f32>,
    /// CUE-56: a time, or `None` = As In (the value of `delay`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_out: Option<f32>,
    #[serde(default = "full_overlap")]
    pub overlap: f32,
    #[serde(default)]
    pub number: CueNumber,
    /// 0–32 characters.
    #[serde(default)]
    pub legend: String,
    #[serde(default)]
    pub link: Link,
    #[serde(default)]
    pub track: Track,
    #[serde(default)]
    pub group_times: BTreeMap<AttributeGroup, GroupTime>,
    pub values: Values,
    /// FX-21: the effect entries the cue starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Entry>,
    /// PRG-80: each item's position in the recorded selection order; empty = no order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub order: BTreeMap<Item, u32>,
    /// CUE-61: the hard values that are off; nothing that plays reads them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dormant: Values,
    /// CUE-75: `Never` keeps Move In Dark from running while this cue is current.
    #[serde(default, skip_serializing_if = "is_default")]
    pub mid: Mid,
}

fn full_overlap() -> f32 {
    100.0
}

impl Cue {
    /// CUE-61: what the cue holds, on or off; bookkeeping (fixture removal, palettes) treats both alike.
    pub(crate) fn stored_items(&self) -> impl Iterator<Item = (&Item, &BTreeMap<String, Stored>)> {
        self.values.iter().chain(&self.dormant)
    }

    /// CUE-56: the fade out in force, As In = `fade_in`.
    pub fn fade_out_in_force(&self) -> f32 {
        self.fade_out.unwrap_or(self.fade_in)
    }

    /// CUE-56: the delay out in force, As In = `delay`.
    pub fn delay_out_in_force(&self) -> f32 {
        self.delay_out.unwrap_or(self.delay)
    }

    /// Number 1, zero times, full overlap, link `Wait`, tracking.
    pub fn new(values: Values) -> Self {
        Cue {
            delay: 0.0,
            fade_in: 0.0,
            fade_out: None,
            delay_out: None,
            overlap: full_overlap(),
            number: CueNumber::default(),
            legend: String::new(),
            link: Link::Wait,
            track: Track::Track,
            group_times: BTreeMap::new(),
            values,
            effects: Vec::new(),
            order: BTreeMap::new(),
            dormant: BTreeMap::new(),
            mid: Mid::List,
        }
    }
}

/// PRG-80, PBK-15: the start rank of each item, `(user number, item)` in. An item takes its
/// position in `order` (or its fixture's); the others follow after the highest, one rank per
/// fixture in user-number order. An empty `order` is the plain user-number order.
pub(crate) fn stagger_ranks(
    order: &BTreeMap<Item, u32>,
    items: impl IntoIterator<Item = (u32, Item)>,
) -> BTreeMap<Item, u32> {
    let mut items: Vec<(u32, Item)> = items.into_iter().collect();
    items.dedup(); // the repeats of one item come together
    items.sort_unstable();
    items.dedup();
    let first = order.values().max().map_or(0, |m| m.saturating_add(1));
    let mut tail: Option<(FixtureId, u32)> = None;
    let mut out = BTreeMap::new();
    for (_, item) in items {
        let given = (order.get(&item))
            .or_else(|| order.get(&Item::fixture(item.fixture)))
            .copied();
        let k = given.unwrap_or_else(|| {
            let k = match tail {
                Some((f, k)) if f == item.fixture => k,
                Some((_, k)) => k.saturating_add(1),
                None => first,
            };
            tail = Some((item.fixture, k));
            k
        });
        out.insert(item, k);
    }
    out
}

/// PRG-80: Merge and Update keep the positions the cue has; the items it lacks follow after its
/// highest, in the order of `fresh` with ties kept.
pub(crate) fn merge_order(
    mut base: BTreeMap<Item, u32>,
    fresh: &BTreeMap<Item, u32>,
) -> BTreeMap<Item, u32> {
    let top = base.values().max().map_or(0, |m| m.saturating_add(1));
    let new: BTreeSet<u32> = (fresh.iter())
        .filter(|(i, _)| !base.contains_key(i))
        .map(|(_, &k)| k)
        .collect();
    for (&item, k) in fresh {
        if let Some(rank) = new.iter().position(|n| n == k) {
            base.entry(item)
                .or_insert(top.saturating_add(u32::try_from(rank).unwrap_or(u32::MAX)));
        }
    }
    base
}

/// CUE-01: what a playback is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// One cue is a memory, two or more a cue list.
    #[default]
    Cues,
    Chase,
    BpmMaster,
    RateMaster,
    /// GRM-03: masters the intensity of a group.
    GroupMaster,
    /// FX-54: masters the size of the effects that follow it.
    SizeMaster,
    /// TML-01: tracks of clips and cue events over time; it has no cues.
    Timeline,
}

impl Kind {
    pub fn is_master(self) -> bool {
        matches!(
            self,
            Kind::BpmMaster | Kind::RateMaster | Kind::GroupMaster | Kind::SizeMaster
        )
    }
}

/// CUE-15: what 0 means on a cue list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListFader {
    #[default]
    KillWithOff,
    KillAtZero,
}

/// CUE-21, CUE-30: what a list does after its last cue or step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LoopAction {
    StopOnFinal,
    Loop,
    /// CUE-80: a chase runs one round and is then released; a cue list refuses it.
    Release,
}

/// CUE-38: the options of a cue list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListOptions {
    pub tracking: bool,
    pub fader: ListFader,
    pub fire_first_cue: bool,
    #[serde(rename = "loop")]
    pub looping: LoopAction,
    /// CUE-75: when a dark fixture moves to its next lit cue's values.
    #[serde(default, skip_serializing_if = "is_default")]
    pub move_in_dark: MoveInDark,
    /// CUE-75: seconds from the cue's completion to the move, 0–60.
    #[serde(default = "mid_delay", skip_serializing_if = "is_mid_delay")]
    pub mid_delay: f32,
    /// CUE-75: seconds the move takes, 0–60.
    #[serde(default = "mid_fade", skip_serializing_if = "is_mid_fade")]
    pub mid_fade: f32,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn mid_delay() -> f32 {
    1.0
}

fn mid_fade() -> f32 {
    2.0
}

fn is_mid_delay(v: &f32) -> bool {
    *v == mid_delay()
}

fn is_mid_fade(v: &f32) -> bool {
    *v == mid_fade()
}

/// CUE-75: Move In Dark of a list.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoveInDark {
    #[default]
    Off,
    /// As soon as the cue is complete.
    Early,
    /// Only in the cue right before the one that lights the fixture.
    Late,
}

/// CUE-75: whether a cue takes part in Move In Dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mid {
    #[default]
    List,
    /// Nothing moves in the dark while this cue is current.
    Never,
}

impl Default for ListOptions {
    fn default() -> Self {
        ListOptions {
            tracking: true,
            fader: ListFader::KillWithOff,
            fire_first_cue: true,
            looping: LoopAction::StopOnFinal,
            move_in_dark: MoveInDark::Off,
            mid_delay: mid_delay(),
            mid_fade: mid_fade(),
        }
    }
}

/// CUE-30.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Forward,
    Backward,
    Bounce,
    Random,
}

/// CUE-29: where a chase gets its tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedSource {
    Free,
    /// BPM master 1–8.
    Bpm(u8),
    /// Rate master 1–4.
    Rate(u8),
}

/// CUE-29, CUE-38: the options of a chase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChaseOptions {
    /// 1–600.
    pub bpm: f32,
    /// 0–100 %.
    pub crossfade: f32,
    pub direction: Direction,
    #[serde(rename = "loop")]
    pub looping: LoopAction,
    pub speed_source: SpeedSource,
}

impl Default for ChaseOptions {
    fn default() -> Self {
        ChaseOptions {
            bpm: 120.0,
            crossfade: 0.0,
            direction: Direction::Forward,
            looping: LoopAction::Loop,
            speed_source: SpeedSource::Free,
        }
    }
}

impl ChaseOptions {
    pub fn check(&self) -> Result<(), CoreError> {
        check_bpm(self.bpm)?;
        if !(0.0..=100.0).contains(&self.crossfade) {
            return Err(CoreError::InvalidOption(format!(
                "crossfade {} (expected 0 to 100 %)",
                self.crossfade
            )));
        }
        match self.speed_source {
            SpeedSource::Free => Ok(()),
            SpeedSource::Bpm(n) => MasterKind::Bpm.check_number(n),
            SpeedSource::Rate(n) => MasterKind::Rate.check_number(n),
        }
    }
}

pub(crate) fn check_bpm(bpm: f32) -> Result<(), CoreError> {
    if (1.0..=600.0).contains(&bpm) {
        Ok(())
    } else {
        Err(CoreError::InvalidOption(format!(
            "BPM {bpm} (expected 1 to 600)"
        )))
    }
}

/// CUE-35, CUE-36.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MasterKind {
    Bpm,
    Rate,
    /// FX-54.
    Size,
}

impl MasterKind {
    /// BPM masters are 1–8, Rate and Size masters 1–4.
    pub fn max(self) -> u8 {
        match self {
            MasterKind::Bpm => 8,
            MasterKind::Rate | MasterKind::Size => 4,
        }
    }

    pub fn check_number(self, number: u8) -> Result<(), CoreError> {
        if (1..=self.max()).contains(&number) {
            Ok(())
        } else {
            Err(CoreError::InvalidOption(format!(
                "master number {number} (expected 1 to {})",
                self.max()
            )))
        }
    }
}

/// CUE-35: what the fader of a BPM master does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BpmFader {
    #[serde(rename = "None")]
    Unused,
    Bpm,
    Multiplier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BpmMaster {
    /// 1–8.
    pub number: u8,
    /// 1–600.
    pub bpm: f32,
    /// 1/4, 1/2, 1, 2 or 4.
    pub multiplier: f32,
    pub fader: BpmFader,
    /// The BPM at fader 100 %, 1–600.
    pub fader_max: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateMaster {
    /// 1–4.
    pub number: u8,
    /// 100 or 200 %.
    pub rate_scale: u16,
}

/// FX-54: the master of a `SizeMaster` playback. Field order is the key order in the show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SizeMaster {
    /// 1–4.
    pub number: u8,
    /// 100 or 200 %.
    pub size_scale: u16,
    /// The fader, saved as GRM-05 does.
    pub level: f32,
}

impl SizeMaster {
    /// FX-54: the level at which a master of this scale changes nothing.
    pub fn neutral_level(size_scale: u16) -> f32 {
        100.0 / f32::from(size_scale.max(1))
    }
}

/// GRM-04: what a group master does to the intensity of its group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupMode {
    Scale,
    Htp,
    Limit,
    TakeOver,
    /// GRM-14: a mode this version does not know. `from_show` loads it as `Scale` with a
    /// warning; `Master::check` refuses it.
    #[serde(other)]
    Unknown,
}

/// The scales of a `Scale` group master, in percent (GRM-04).
pub const GROUP_SCALES: [u16; 5] = [100, 200, 400, 600, 1000];

/// GRM-04, 13: the master of a `GroupMaster` playback. Field order is the key order in the show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupMaster {
    pub group: GroupId,
    pub mode: GroupMode,
    /// 100, 200, 400, 600 or 1000 %; used by `Scale` only.
    pub scale: u16,
    /// False = Titan's *Disabled*: locked at `level` (GRM-11).
    pub enabled: bool,
    /// The level the fader last had while enabled, the one live level that is saved (GRM-05).
    pub level: f32,
}

impl GroupMaster {
    /// GRM-04, 05: Scale, 100 %, enabled, at the level where it changes nothing.
    pub fn new(group: GroupId) -> Self {
        GroupMaster {
            group,
            mode: GroupMode::Scale,
            scale: 100,
            enabled: true,
            level: 1.0,
        }
    }

    /// GRM-05: the level at which a master of this mode changes nothing.
    pub fn neutral_level(mode: GroupMode) -> f32 {
        if mode == GroupMode::Htp {
            0.0
        } else {
            1.0
        }
    }
}

/// CUE-35, CUE-36, GRM-04: the master of a master playback.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Master {
    Bpm(BpmMaster),
    Rate(RateMaster),
    Group(GroupMaster),
    Size(SizeMaster),
}

impl Master {
    /// A master with its defaults.
    pub fn new(kind: MasterKind, number: u8) -> Master {
        match kind {
            MasterKind::Bpm => Master::Bpm(BpmMaster {
                number,
                bpm: 120.0,
                multiplier: 1.0,
                fader: BpmFader::Unused,
                fader_max: 240.0,
            }),
            MasterKind::Rate => Master::Rate(RateMaster {
                number,
                rate_scale: 200,
            }),
            MasterKind::Size => Master::Size(SizeMaster {
                number,
                size_scale: 100,
                level: 1.0,
            }),
        }
    }

    /// The kind of speed master; `None` for a group master.
    pub fn kind(&self) -> Option<MasterKind> {
        match self {
            Master::Bpm(_) => Some(MasterKind::Bpm),
            Master::Rate(_) => Some(MasterKind::Rate),
            Master::Size(_) => Some(MasterKind::Size),
            Master::Group(_) => None,
        }
    }

    /// The number of a speed master; 0 for a group master, which has none.
    pub fn number(&self) -> u8 {
        match self {
            Master::Bpm(m) => m.number,
            Master::Rate(m) => m.number,
            Master::Size(m) => m.number,
            Master::Group(_) => 0,
        }
    }

    pub fn set_number(&mut self, number: u8) {
        match self {
            Master::Bpm(m) => m.number = number,
            Master::Rate(m) => m.number = number,
            Master::Size(m) => m.number = number,
            Master::Group(_) => {}
        }
    }

    /// The options, not the number.
    pub fn check(&self) -> Result<(), CoreError> {
        let bad = |what: String| Err(CoreError::InvalidOption(what));
        match self {
            Master::Bpm(m) => {
                check_bpm(m.bpm)?;
                if ![0.25, 0.5, 1.0, 2.0, 4.0].contains(&m.multiplier) {
                    return bad(format!(
                        "multiplier {} (expected /4, /2, 1, 2 or 4)",
                        m.multiplier
                    ));
                }
                check_bpm(m.fader_max)
            }
            Master::Rate(m) if ![100, 200].contains(&m.rate_scale) => bad(format!(
                "rate scale {} (expected 100 or 200 %)",
                m.rate_scale
            )),
            Master::Rate(_) => Ok(()),
            Master::Group(m) if m.mode == GroupMode::Unknown => bad("mode".into()),
            Master::Group(m) if !GROUP_SCALES.contains(&m.scale) => bad(format!(
                "scale {} (expected 100, 200, 400, 600 or 1000 %)",
                m.scale
            )),
            Master::Group(m) if !(0.0..=1.0).contains(&m.level) => {
                bad(format!("level {} (expected 0 to 1)", m.level))
            }
            Master::Group(_) => Ok(()),
            Master::Size(m) if ![100, 200].contains(&m.size_scale) => bad(format!(
                "size scale {} (expected 100 or 200 %)",
                m.size_scale
            )),
            Master::Size(m) if !(0.0..=1.0).contains(&m.level) => {
                bad(format!("level {} (expected 0 to 1)", m.level))
            }
            Master::Size(_) => Ok(()),
        }
    }
}

impl std::fmt::Display for Master {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Master::Bpm(m) => write!(f, "BPM {}", m.number),
            Master::Rate(m) => write!(f, "RATE {}", m.number),
            Master::Size(m) => write!(f, "SIZE {}", m.number),
            Master::Group(m) => write!(f, "the master of group {}", m.group),
        }
    }
}

/// CUE-52: Titan's *Update* modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateMode {
    #[default]
    Forwards,
    CueOnly,
    Backwards,
    Both,
}

/// CUE-25: the kinds of handle the buttons are assigned for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ButtonKind {
    Memory,
    CueList,
    Chase,
    BpmMaster,
    RateMaster,
    GroupMaster,
    SizeMaster,
    Timeline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Button {
    Flash,
    Swop,
    Go,
    Back,
    Stop,
    Tap,
    Release,
    None,
}

impl ButtonKind {
    /// CUE-25: the upper and lower button of `BestPractice`.
    pub fn best_practice(self) -> [Button; 2] {
        match self {
            ButtonKind::Memory => [Button::Swop, Button::Flash],
            ButtonKind::CueList => [Button::Go, Button::Flash],
            ButtonKind::Chase => [Button::Tap, Button::Flash],
            ButtonKind::BpmMaster => [Button::None, Button::Tap],
            ButtonKind::RateMaster => [Button::None, Button::None],
            ButtonKind::GroupMaster | ButtonKind::SizeMaster => [Button::None, Button::Flash],
            ButtonKind::Timeline => [Button::Go, Button::Stop],
        }
    }

    /// CUE-25: Go, Back and Stop are for lists, Tap for chases and BPM masters, Flash, Swop and
    /// Release for everything but masters.
    pub fn allows(self, button: Button) -> bool {
        use Button::{Back, Flash, Go, Release, Stop, Swop, Tap};
        matches!(
            (self, button),
            (_, Button::None)
                | (ButtonKind::Memory, Flash | Swop | Release)
                | (
                    ButtonKind::CueList,
                    Flash | Swop | Release | Go | Back | Stop
                )
                | (ButtonKind::Chase, Flash | Swop | Release | Tap)
                | (ButtonKind::BpmMaster, Tap)
                | (ButtonKind::GroupMaster, Flash | Swop)
                | (ButtonKind::SizeMaster, Flash)
                | (ButtonKind::Timeline, Go | Back | Stop | Release)
        )
    }
}

/// CUE-25: the setting `handle_buttons`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum HandleButtons {
    #[default]
    BestPractice,
    Titan,
    /// A pair per kind; a kind left out uses `BestPractice`.
    Custom(BTreeMap<ButtonKind, [Button; 2]>),
}

impl HandleButtons {
    pub fn check(&self) -> Result<(), CoreError> {
        let Self::Custom(pairs) = self else {
            return Ok(());
        };
        for (kind, pair) in pairs {
            if let Some(button) = pair.iter().find(|&&b| !kind.allows(b)) {
                return Err(CoreError::InvalidOption(format!(
                    "button {button:?} (not one of a {kind:?} handle)"
                )));
            }
        }
        Ok(())
    }
}

/// PBK-34: a handle's content and options. Field order is the key order in the show file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playback {
    pub id: PlaybackId,
    /// Home handle (PBK-06): page 1..=`PAGES`, slot 1-based.
    pub page: u16,
    pub slot: u16,
    /// 0–32 characters (PBK-31).
    pub legend: String,
    /// A built-in icon id, else the automatic icon (PBK-31).
    pub icon: Option<String>,
    /// `None` = automatic (PBK-33).
    pub halo: Option<TargetColour>,
    pub priority: Priority,
    pub fader_mode: FaderMode,
    pub kill_point: KillPoint,
    #[serde(default, skip_serializing_if = "is_default_shape_size")]
    pub shape_size: ShapeSize,
    /// FX-56, 57.
    #[serde(default, skip_serializing_if = "is_default")]
    pub shape_speed_source: ShapeSpeedSource,
    #[serde(default, skip_serializing_if = "is_default")]
    pub shape_size_source: ShapeSizeSource,
    #[serde(default, skip_serializing_if = "is_default")]
    pub shape_speed: ShapeSpeed,
    /// FX-48: the groups whose earlier, same-or-lower priority shapes this playback holds still.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mask_shapes: Vec<AttributeGroup>,
    /// FX-66: how this playback's shapes meet a later value of the same attribute.
    #[serde(default, skip_serializing_if = "is_default")]
    pub shape_behaviour: ShapeBehaviour,
    /// `None` = the global setting (PBK-20).
    pub release_mask: Option<Vec<AttributeGroup>>,
    pub release_time: Option<f32>,
    pub paging: Paging,
    /// 1–99 (PBK-25).
    pub group: Option<u8>,
    /// CUE-01.
    pub kind: Kind,
    /// CUE-38: used while the playback is a cue list.
    pub list: ListOptions,
    /// CUE-29: used while it is a chase.
    pub chase: ChaseOptions,
    /// CUE-35, CUE-36: on a speed master only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<Master>,
    /// TML-01, 02: on a timeline only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeline: Option<Timeline>,
    /// In cue-number order (CUE-02); the merge reads the first until VS3-03. None on a master.
    pub cues: Vec<Cue>,
}

impl Playback {
    /// One cue with zero times; everything else at its default.
    pub fn new(id: PlaybackId, page: u16, slot: u16, values: Values) -> Self {
        Playback {
            id,
            page,
            slot,
            legend: String::new(),
            icon: None,
            halo: None,
            priority: Priority::Normal,
            fader_mode: FaderMode::Mode0,
            kill_point: KillPoint::default(),
            shape_size: ShapeSize::default(),
            shape_speed_source: ShapeSpeedSource::default(),
            shape_size_source: ShapeSizeSource::default(),
            shape_speed: ShapeSpeed::default(),
            mask_shapes: Vec::new(),
            shape_behaviour: ShapeBehaviour::default(),
            release_mask: None,
            release_time: None,
            paging: Paging::default(),
            group: None,
            kind: Kind::Cues,
            list: ListOptions::default(),
            chase: ChaseOptions::default(),
            master: None,
            timeline: None,
            cues: vec![Cue::new(values)],
        }
    }

    /// CUE, Definitions: kind `Cues` with two or more cues.
    pub fn is_cue_list(&self) -> bool {
        self.kind == Kind::Cues && self.cues.len() >= 2
    }

    /// The first cue's values (phase 1 has one cue).
    pub fn values(&self) -> Option<&Values> {
        self.cues.first().map(|c| &c.values)
    }

    /// CUE-50, 51: the state of the cue at index `at`: per fixture and attribute its value and the
    /// index of the cue it is hard in. With tracking it looks back to the nearest Block cue before
    /// `at` (none when `at` is Block or Solo), skipping Cue Only and Solo cues; without, only `at`.
    pub(crate) fn cue_state(&self, at: usize) -> State<'_> {
        let mut state = State::new();
        for (i, c) in self.state_cues(at) {
            for (fixture, attributes) in &c.values {
                let held = attributes.iter().map(|(n, s)| (n.as_str(), (*s, i)));
                match state.get_mut(fixture) {
                    Some(m) => m.extend(held),
                    // The first to hold the item: its names are in order already.
                    None => {
                        state.insert(*fixture, held.collect());
                    }
                }
            }
        }
        state
    }

    /// The values of the cues that make up `cue_state(at)`, the earliest first.
    pub(crate) fn state_values(&self, at: usize) -> impl Iterator<Item = &Values> {
        (self.state_cues(at)).map(|(_, c)| &c.values)
    }

    /// The cues (with their index) whose values make up the state of the cue at `at`.
    pub(crate) fn state_cues(&self, at: usize) -> impl Iterator<Item = (usize, &Cue)> {
        let cue = self.cues.get(at);
        // A chase never tracks: a step is its own values (CUE-29).
        let tracks = self.list.tracking && self.kind != Kind::Chase;
        let first = match cue {
            Some(cue) if tracks && !matches!(cue.track, Track::Block | Track::Solo) => {
                let before = self.cues.get(..at).unwrap_or_default();
                (before.iter())
                    .rposition(|c| c.track == Track::Block)
                    .unwrap_or(0)
            }
            _ => at,
        };
        let last = if cue.is_some() { at + 1 } else { 0 };
        (self.cues.iter().enumerate().take(last).skip(first))
            .filter(move |(i, c)| *i >= at || !matches!(c.track, Track::CueOnly | Track::Solo))
    }

    /// FX-27: the effect entries running in the cue at `at`, per member and attribute. With
    /// tracking each cue's entries replace the earlier ones where they overlap; a Block cue
    /// stops a tracked entry only where it holds a value or an entry of its own.
    pub(crate) fn effect_state(&self, at: usize) -> Vec<Entry> {
        let mut out: Vec<Entry> = Vec::new();
        let Some(cue) = self.cues.get(at) else {
            return out;
        };
        let tracks = self.list.tracking && self.kind != Kind::Chase && cue.track != Track::Solo;
        let first = if tracks { 0 } else { at };
        for (i, c) in self.cues.iter().enumerate().take(at + 1).skip(first) {
            if i < at && matches!(c.track, Track::CueOnly | Track::Solo) {
                continue;
            }
            if matches!(c.track, Track::Block | Track::Solo) {
                for o in &mut out {
                    let names = o.attributes.clone();
                    o.drop_members(|m| {
                        let holds = |a: &String| c.values.get(m).is_some_and(|v| v.contains_key(a));
                        names.iter().any(holds)
                    });
                }
            }
            for e in &c.effects {
                for o in &mut out {
                    let shared = o.attributes.iter().any(|a| e.attributes.contains(a));
                    if shared && e.stack == Stack::Replace {
                        o.drop_members(|m| e.members.contains(m));
                    }
                }
                out.retain(|o| !o.members.is_empty());
                out.push(e.clone());
            }
            out.retain(|o| !o.members.is_empty());
        }
        out
    }

    /// CUE-21: the cue after `number` in number order, the first one after the last with `Loop`.
    pub(crate) fn cue_after(&self, number: CueNumber) -> Option<CueNumber> {
        let after = self.cues.iter().map(|c| c.number).find(|&n| n > number);
        let first = (self.list.looping == LoopAction::Loop).then(|| self.cues.first());
        after.or(first.flatten().map(|c| c.number))
    }

    /// CUE-11: the cue before `number` in number order; never wraps.
    pub(crate) fn cue_before(&self, number: CueNumber) -> Option<CueNumber> {
        (self.cues.iter().rev().map(|c| c.number)).find(|&n| n < number)
    }

    /// CUE-52: store recorded values in the cue at `at` of a tracking list by update mode.
    /// `is_htp` says whether an item's attribute is HTP (`None` when it is unknown).
    pub(crate) fn store_tracked(
        &mut self,
        at: usize,
        values: Values,
        mode: UpdateMode,
        is_htp: impl Fn(Item, &str) -> Option<bool>,
    ) {
        // Owned: the cues change below.
        let old: BTreeMap<Item, BTreeMap<String, (Stored, usize)>> =
            (self.cue_state(at).into_iter())
                .map(|(i, a)| (i, a.into_iter().map(|(n, v)| (n.to_string(), v)).collect()))
                .collect();
        for (fixture, attributes) in values {
            for (name, stored) in attributes {
                let before = old.get(&fixture).and_then(|a| a.get(&name));
                let source = match mode {
                    UpdateMode::Forwards | UpdateMode::CueOnly => at,
                    UpdateMode::Backwards | UpdateMode::Both => before.map_or(at, |&(_, i)| i),
                };
                if let Some(cue) = self.cues.get_mut(source) {
                    (cue.values.entry(fixture).or_default()).insert(name.clone(), stored);
                }
                if !matches!(mode, UpdateMode::CueOnly | UpdateMode::Backwards) {
                    continue;
                }
                // The cue after keeps what it had: the old state value, HTP 0 when there was none
                // (an LTP value just tracks on).
                let zero = || Stored::Value(Value::Level(0.0));
                let keep = match before {
                    Some(&(old, _)) => Some(old),
                    None => is_htp(fixture, &name).unwrap_or(false).then(zero),
                };
                let after = self.cues.get_mut(at + 1);
                if let (Some(keep), Some(after)) = (keep, after) {
                    let holds = after
                        .values
                        .get(&fixture)
                        .is_some_and(|a| a.contains_key(&name));
                    if !holds && !matches!(after.track, Track::Block | Track::Solo) {
                        after.values.entry(fixture).or_default().insert(name, keep);
                    }
                }
            }
        }
    }

    /// CUE-14: the delay and fade of an LTP attribute of `group` on trigger, from the first cue.
    pub(crate) fn ltp_times(&self, group: AttributeGroup) -> (f32, f32) {
        let times = self.times();
        (self.cues.first())
            .and_then(|c| c.group_times.get(&group))
            .map_or((times.delay, times.fade_in), |g| (g.delay, g.fade))
    }
}

/// CUE-54: a value of a cue's state and the cue it is hard in.
#[derive(Debug, Clone, PartialEq)]
pub struct CueValue {
    pub value: Stored,
    pub from: CueNumber,
}

/// CUE-59: an effect entry of a cue's state and the cue it is hard in.
#[derive(Debug, Clone, PartialEq)]
pub struct CueEffect {
    pub entry: crate::effect::Entry,
    pub from: CueNumber,
}

/// PBK-49: a cue Update can store into.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdateTarget {
    pub id: PlaybackId,
    pub cue: CueNumber,
}

/// PBK-49: what the Update softkeys offer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateTargets {
    pub playbacks: Vec<UpdateTarget>,
    pub palettes: Vec<u32>,
}

/// CUE-54: the state of one cue per item (fixture or cell) and attribute.
pub type CueView = BTreeMap<Item, BTreeMap<String, CueValue>>;

/// CUE-50: item → attribute → (value, index of the cue it is hard in).
pub(crate) type State<'a> = BTreeMap<Item, BTreeMap<&'a str, (Stored, usize)>>;

/// FX-66: what a playback's shapes do when a later source (the programmer, another playback)
/// sets the attribute they shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ShapeBehaviour {
    /// The shapes keep running around the later value.
    #[default]
    Overlay,
    /// The later value wins the attribute as any LTP value does: the shapes stop on it until the
    /// next cue starts or the playback is fired again.
    Ltp,
}

/// `playback.options` and `playback.times` (PBK-36): every field optional; `Option<Option<_>>`
/// for the nullable ones (`Some(None)` clears). The times are the first cue's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackChange {
    pub priority: Option<Priority>,
    pub fader_mode: Option<FaderMode>,
    pub kill_point: Option<KillPoint>,
    pub shape_size: Option<ShapeSize>,
    pub shape_speed_source: Option<ShapeSpeedSource>,
    pub shape_size_source: Option<ShapeSizeSource>,
    pub shape_speed: Option<ShapeSpeed>,
    pub mask_shapes: Option<Vec<AttributeGroup>>,
    pub shape_behaviour: Option<ShapeBehaviour>,
    pub release_mask: Option<Option<Vec<AttributeGroup>>>,
    pub release_time: Option<Option<f32>>,
    pub paging: Option<Paging>,
    pub group: Option<Option<u8>>,
    pub delay: Option<f32>,
    pub fade_in: Option<f32>,
    /// CUE-56: `Some(None)` = As In.
    pub fade_out: Option<Option<f32>>,
    pub delay_out: Option<Option<f32>>,
    pub overlap: Option<f32>,
    /// CUE-01: `Cues` or `Chase`, never to or from a master.
    pub kind: Option<Kind>,
    /// CUE-38, CUE-29, CUE-35: each the whole struct, checked.
    pub list: Option<ListOptions>,
    pub chase: Option<ChaseOptions>,
    pub master: Option<Master>,
}

/// `cue.times`, `cue.legend`, `cue.track` (CUE-09, CUE-51): every field optional, all or nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CueChange {
    pub legend: Option<String>,
    pub delay: Option<f32>,
    pub fade_in: Option<f32>,
    /// CUE-56: `Some(None)` = As In.
    pub fade_out: Option<Option<f32>>,
    pub delay_out: Option<Option<f32>>,
    pub overlap: Option<f32>,
    pub link: Option<Link>,
    pub track: Option<Track>,
    /// Replaces the cue's group times.
    pub group_times: Option<BTreeMap<AttributeGroup, GroupTime>>,
    pub mid: Option<Mid>,
}

/// CUE-03, CUE-05: add a cue instead of recording to a held one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddCue {
    Append,
    Insert,
}

/// CUE-69: where a block of cues goes: the first number, or after the target's last cue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockTo {
    Number(CueNumber),
    End,
}

/// CUE-10..12, 18, 19, 27: what `cuelist.go/back/stop/goto/next` and `playback.release` ask.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListAction {
    Go,
    Back,
    Stop,
    Goto(CueNumber),
    Next(CueNumber),
    Release,
}

/// CUE-55: the two buttons of a handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HandleButton {
    Upper,
    Lower,
}

/// CUE-40: the live state of a cue list (not saved, CUE-24).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ListLive {
    pub current: Option<CueNumber>,
    pub next: Option<CueNumber>,
    pub paused: bool,
    /// Progress of the current transition, 0.0–1.0 (0 while off).
    pub progress: f32,
    /// CUE-76: fixtures whose move in the dark is decided and not finished (the delay counts).
    pub mid_moving: u32,
}

/// `playback.record` (PBK-36): the handle, the rest optional.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackRecord {
    pub page: u16,
    pub slot: u16,
    /// Default: every group.
    pub mask: Option<Vec<AttributeGroup>>,
    /// Default: the setting `cue_record_by`.
    pub record_by: Option<RecordBy>,
    /// Only for a used handle; `QuickMerge` is the Update function (PBK-13).
    pub mode: Option<RecordMode>,
    /// CUE-04: record to this cue number.
    pub cue: Option<CueNumber>,
    /// CUE-03, CUE-05; not together with `mode` or `cue`.
    pub add: Option<AddCue>,
    /// CUE-52: for Merge and Update on a tracking list.
    pub update_mode: Option<UpdateMode>,
    /// CUE-62: `Chase` or `Cues`, honoured only on a new playback.
    pub kind: Option<Kind>,
    /// CUE-74: with `add: Insert`, record a new cue right before this one.
    pub before: Option<CueNumber>,
}

impl PlaybackRecord {
    pub fn at(page: u16, slot: u16) -> Self {
        PlaybackRecord {
            page,
            slot,
            mask: None,
            record_by: None,
            mode: None,
            cue: None,
            add: None,
            update_mode: None,
            kind: None,
            before: None,
        }
    }
}

/// CUE-70: the unfolded list and the cue page the faders show (live state, never saved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unfold {
    pub playback: PlaybackId,
    pub cue_page: u16,
    pub cue_pages: u16,
}

/// CUE-71: what a fader slot shows while a list is unfolded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnfoldSlot {
    Cue(CueNumber),
    Append,
    Empty,
}

/// The first cue's times (phase 1 has one cue); zero times and full overlap without a cue.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Times {
    pub(crate) delay: f32,
    pub(crate) fade_in: f32,
    pub(crate) fade_out: f32,
    pub(crate) overlap: f32,
}

impl Playback {
    pub(crate) fn times(&self) -> Times {
        self.cues.first().map_or(
            Times {
                delay: 0.0,
                fade_in: 0.0,
                fade_out: 0.0,
                overlap: full_overlap(),
            },
            |c| Times {
                delay: c.delay,
                fade_in: c.fade_in,
                fade_out: c.fade_out_in_force(),
                overlap: c.overlap,
            },
        )
    }
}

/// Where an LTP attribute of a playback fades from (PBK-15, 17), and what a release returns to
/// when nothing else proposes it (PBK-20, "underneath"): its output in the tick before the
/// playback first asserted it. `lag` is the fixture's overlap stagger in seconds (PAL-14).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Origin {
    pub(crate) value: Value,
    pub(crate) lag: f32,
}

/// item → attribute → origin.
pub(crate) type Origins = BTreeMap<Item, BTreeMap<String, Origin>>;

/// ENG-29: item → attribute → the widest cover of each [`Priority`] in the last tick, a Swop's silencing not counted.
pub(crate) type Covers = BTreeMap<Item, BTreeMap<String, [f32; 5]>>;

/// ENG-29, *Changing over*: item → attribute → the cover a playback that fired starts from.
pub(crate) type StartCovers = BTreeMap<Item, BTreeMap<String, f32>>;

/// ENG-29: the widest cover of `priority` in the last tick. A cell that is out of play keeps an entry of zeros: its fixture's
/// counts then.
pub(crate) fn covered(covers: &Covers, priority: Priority, item: Item, name: &str) -> f32 {
    let own = |i: Item| covers.get(&i).and_then(|a| a.get(name));
    own(item)
        .filter(|c| c.iter().any(|c| *c > 0.0))
        .or_else(|| own(Item::fixture(item.fixture)))
        .and_then(|c| c.get(priority as usize).copied())
        .unwrap_or(0.0)
}

/// The entry of an item's attribute; a cell without one of its own has its fixture's.
pub(crate) fn of_item<V: Copy>(
    map: &BTreeMap<Item, BTreeMap<String, V>>,
    item: Item,
    name: &str,
) -> Option<V> {
    let own = |i: Item| map.get(&i).and_then(|a| a.get(name));
    own(item)
        .or_else(|| own(Item::fixture(item.fixture)))
        .copied()
}

/// PBK-20: the LTP attributes of a killed playback fading back, per fixture and attribute from
/// the output at the kill to what is underneath (`to` is the playback's origin, used when no
/// other source proposes the attribute). Live state, never saved.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Release {
    /// Set by the first tick after the kill (PBK, Timing).
    pub(crate) start: Option<Timestamp>,
    pub(crate) duration: f32,
    pub(crate) entries: BTreeMap<Item, BTreeMap<String, (Value, Value)>>,
}

impl Release {
    /// 0.0–1.0 at `now`; a zero release time is done as soon as the clock has started.
    pub(crate) fn progress(&self, now: Timestamp) -> f32 {
        let elapsed = self.start.map_or(0.0, |s| (now - s) as f32);
        fade_progress(elapsed, self.duration)
    }

    pub(crate) fn finished(&self, now: Timestamp) -> bool {
        self.start
            .is_some_and(|s| (now - s) as f32 >= self.duration)
    }
}

/// ENG-30: a look that was let go: what it showed then, on its way out. Live state, never saved.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fall {
    /// Set by the first tick after it.
    pub(crate) start: Option<Timestamp>,
    pub(crate) duration: f32,
    pub(crate) entries: BTreeMap<Item, BTreeMap<String, Held>>,
    /// FX-108: the factor each virtual cell Dimmer under a master Dimmer of it had then.
    pub(crate) cells: BTreeMap<Item, f32>,
    /// PBK-52: `entries` and `cells` before a release since the last tick acted on them.
    #[allow(clippy::type_complexity)]
    pub(crate) before: Option<(BTreeMap<Item, BTreeMap<String, Held>>, BTreeMap<Item, f32>)>,
}

/// ENG-30: one attribute of a [`Fall`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Held {
    pub(crate) level: f32,
    pub(crate) cover: f32,
    /// How far the falls above it covered it at most.
    pub(crate) under: f32,
}

impl Fall {
    /// What is left of it at `now`, 1 to 0; 1 until its clock starts.
    pub(crate) fn left(&self, now: Timestamp) -> f32 {
        self.start.map_or(1.0, |s| {
            1.0 - fade_progress((now - s) as f32, self.duration)
        })
    }

    pub(crate) fn finished(&self, now: Timestamp) -> bool {
        self.start
            .is_some_and(|s| (now - s) as f32 >= self.duration)
    }
}

/// Linear 0.0–1.0 progress `elapsed` seconds into a fade of `fade` seconds. Before it starts
/// (`elapsed` < 0) it is 0; a zero fade is a jump at 0.
pub(crate) fn fade_progress(elapsed: f32, fade: f32) -> f32 {
    if elapsed < 0.0 {
        0.0
    } else if fade <= 0.0 {
        1.0
    } else {
        (elapsed / fade).min(1.0)
    }
}

/// Live state of a playback inside the engine.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaybackState {
    /// Fader position 0.0..=1.0.
    pub level: f32,
    /// Set (to a monotonic counter) as soon as the effective level rises above 0: from here
    /// on the playback is in the merge (fired). A counter, not a timestamp, so two actions in
    /// the same tick still have a defined order. Cleared by a kill.
    pub activated: Option<u64>,
    /// Set when the effective level first reaches the LTP trigger point: from here on
    /// the playback's LTP values are asserted (fader modes 0/1). Later trigger
    /// wins for LTP at equal priority. Cleared together with `activated`.
    pub triggered: Option<u64>,
    /// PBK-26: Flash held.
    pub flash: bool,
    /// PBK-27: Swop held.
    pub swop: bool,
    /// PBK-28: Flash latched on.
    pub latched: bool,
    /// Order of the Swop presses: the later one wins (PBK-27).
    pub(crate) swop_seq: u64,
    /// Killed by a group or Release with the fader still up: it has to see an effective level
    /// of 0 before it fires again (PBK-22, 25).
    pub(crate) blocked: bool,
    /// The tick in which the fire / trigger reached the engine (PBK, Timing).
    pub(crate) fired_at: Option<Timestamp>,
    pub(crate) trigger_at: Option<Timestamp>,
    /// Intensity master *m* (PBK-15..17).
    pub(crate) master: f32,
    /// Mode 1: a fall of *m* in progress, from `(tick it started, m then)` (PBK-16).
    pub(crate) fall: Option<(Timestamp, f32)>,
    /// Flash/Swop/Latch ended the fade-in (PBK-26); reset by a kill.
    pub(crate) faded_in: bool,
    /// ENG-29: how far a memory's fade in is (0..=1).
    pub(crate) came_in: f32,
    /// ENG-29: what the covers of its priority were when it fired.
    pub(crate) start_covers: StartCovers,
    /// Flash/Swop/Latch was on at the last tick: its release ignores `fade_out` (PBK-26).
    pub(crate) was_holding: bool,
    pub(crate) from: Origins,
    /// PBK-13, 17: a Mode 2 playback's copy of the held output, taken in the first tick that sees
    /// it fired (shared by those of one tick), for what is merged into the cue later.
    pub(crate) before: Option<Arc<BTreeMap<Item, BTreeMap<String, Value>>>>,
    pub(crate) release: Option<Release>,
    /// PBK-47: the HTP falls of Releases; each runs on its own clock, firing again does not
    /// stop them.
    pub(crate) falls: Vec<Fall>,
    /// CUE-10..24: a cue list's current and next cue, pause, fades and link timer.
    pub(crate) run: ListRun,
    /// CUE-68: when the last Go this list accepted reached the daemon.
    pub(crate) last_go: Option<Timestamp>,
    /// CUE-33: the receive times of the last taps of this playback, the current series.
    pub(crate) taps: Vec<Timestamp>,
    /// CUE-35: a BPM master's fader moved after the last tap or typed tempo.
    pub(crate) fader_moved: bool,
    /// The effective level at the last input: a kill at 0 needs a fall (CUE-15, 31).
    pub(crate) settled: f32,
    /// GRM-10: a Take Over master's level at the previous tick (`None` before its first).
    pub(crate) takeover_prev: Option<f32>,
    /// GRM-10: the fixtures a Take Over master has put in the programmer.
    pub(crate) taken: BTreeSet<FixtureId>,
    /// TML-08: the fader of the timeline that drives this playback; `None` is 1.
    pub(crate) over: Option<f32>,
    /// TML-09: when the intensity master was last moved, so that a timeline's fall in Mode 1
    /// does not depend on where the ticks lie.
    pub(crate) moved: Option<Timestamp>,
}

impl PlaybackState {
    /// TML-08: the intensity master as the merge reads it, times the timeline's fader.
    pub(crate) fn out_master(&self) -> f32 {
        self.master * self.over.unwrap_or(1.0)
    }

    /// TML-08: `effective_level` times the timeline's fader, for the Mode 2 crossfade.
    pub(crate) fn out_level(&self) -> f32 {
        self.effective_level() * self.over.unwrap_or(1.0)
    }

    /// In the merge.
    pub fn is_active(&self) -> bool {
        self.activated.is_some()
    }

    /// PBK-20, 47: killed, with LTP attributes still fading back or HTP levels still falling.
    pub fn is_releasing(&self) -> bool {
        self.release.is_some() || !self.falls.is_empty()
    }

    /// PBK-15, 16, 35: active and its intensity master is still on its way to the fader level
    /// (fading in after a fire, delay included, or a mode-1 fall in progress).
    pub fn is_fading(&self) -> bool {
        self.activated.is_some() && (self.fall.is_some() || self.master < self.effective_level())
    }

    /// PBK, Definitions: the fader level, or 1.0 while Flash or Swop is held or Flash is latched.
    pub fn effective_level(&self) -> f32 {
        if self.flash || self.swop || self.latched {
            1.0
        } else {
            self.level
        }
    }
}
