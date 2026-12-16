//! RMT-20, 21, 25: what the Easy page's tablets are told. Made once per update for all of them, on
//! the tick's loop after the frame is out, at most 10 times a second.

use cmdmx_core::easy::{Tile, TileKind};
use cmdmx_core::engine::Engine;
use cmdmx_core::output::NodeKind;
use cmdmx_core::playback::{CueNumber, Kind, Master, Playback, PlaybackId, PlaybackState};
use serde_json::{json, Map, Value};

use crate::ipc::PROTOCOL;
use crate::output::{shown, OutputStatus};

/// RMT-21: at most one message per this many seconds (a little slack for float steps).
const EVERY: f64 = 0.1 - 1e-6;

/// What a page is made of, borrowed from the tick.
pub struct View<'a> {
    pub engine: &'a Engine,
    pub outputs: &'a [OutputStatus],
    pub show: &'a str,
    pub locked: bool,
    pub show_gen: u64,
}

/// What a tablet must redraw from scratch when it changes: all but the tiles' live values.
/// A tile's own legend is in it (the view changed), a playback's legend is not.
#[derive(PartialEq)]
struct Frame {
    show: String,
    locked: bool,
    outputs: Vec<Value>,
    rev: u64,
    sections: Vec<(String, Vec<Own>)>,
}

/// A tile as the view has it: kind, cap and own legend.
type Own = (TileKind, Option<f32>, Option<String>);

/// A page as rendered: its frame and every tile's fields.
struct Snap {
    frame: Frame,
    tiles: Vec<Vec<Map<String, Value>>>,
}

type Shape = Vec<Vec<(TileKind, Option<PlaybackId>)>>;

#[derive(Default)]
pub struct EasyFeed {
    rev: u64,
    shape: Option<(u64, Shape)>,
    /// What every tablet has, once the last message reached it.
    base: Option<Snap>,
    sent: Option<f64>,
}

impl EasyFeed {
    /// RMT-20: goes up when the show or the tiles' kinds and playbacks differ from the last seen;
    /// never repeats, also when an earlier view comes back.
    pub fn rev(&mut self, engine: &Engine, show_gen: u64) -> u64 {
        let sections = &engine.easy().sections;
        let same = self.shape.as_ref().is_some_and(|(gen, shape)| {
            *gen == show_gen
                && shape.len() == sections.len()
                && shape.iter().zip(sections).all(|(old, s)| {
                    old.len() == s.tiles.len()
                        && old
                            .iter()
                            .zip(&s.tiles)
                            .all(|(o, t)| *o == (t.kind, t.playback))
                })
        });
        if !same {
            self.rev += 1;
            let shape = (sections.iter())
                .map(|s| s.tiles.iter().map(|t| (t.kind, t.playback)).collect())
                .collect();
            self.shape = Some((show_gen, shape));
        }
        self.rev
    }

    /// RMT-21: the page for a tablet that just logged in. The first one gets a fresh render; the
    /// others the baseline the rest have, so the next `update` brings all to the same state.
    pub fn joined(&mut self, view: &View, first: bool) -> String {
        if first || self.base.is_none() {
            let rev = self.rev(view.engine, view.show_gen);
            self.base = Some(render(view, rev));
        }
        self.base.as_ref().map_or_else(String::new, page)
    }

    /// RMT-21: a whole page when the frame changed, else the changed fields of the changed tiles,
    /// else nothing; at most one message per 0.1 s of `now`.
    pub fn update(&mut self, view: &View, now: f64) -> Option<String> {
        if self.sent.is_some_and(|at| now - at < EVERY) {
            return None;
        }
        let rev = self.rev(view.engine, view.show_gen);
        let snap = render(view, rev);
        let msg = match &self.base {
            Some(old) if old.frame == snap.frame => {
                let mut changed = Vec::new();
                for (s, (a, b)) in old.tiles.iter().zip(&snap.tiles).enumerate() {
                    for (t, (x, y)) in a.iter().zip(b).enumerate() {
                        let mut d: Map<String, Value> = (y.iter())
                            .filter(|(k, v)| x.get(*k) != Some(*v))
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect();
                        if !d.is_empty() {
                            d.insert("section".into(), json!(s));
                            d.insert("tile".into(), json!(t));
                            changed.push(Value::Object(d));
                        }
                    }
                }
                if changed.is_empty() {
                    return None;
                }
                json!({"v": PROTOCOL, "type": "easy_tiles", "tiles": changed}).to_string()
            }
            _ => page(&snap),
        };
        self.base = Some(snap);
        self.sent = Some(now);
        Some(msg)
    }
}

fn page(s: &Snap) -> String {
    let sections: Vec<Value> = (s.frame.sections.iter().zip(&s.tiles))
        .map(|((name, _), tiles)| json!({"name": name, "tiles": tiles}))
        .collect();
    json!({"v": PROTOCOL, "type": "easy_page", "show": s.frame.show, "locked": s.frame.locked,
        "outputs": s.frame.outputs, "rev": s.frame.rev, "sections": sections})
    .to_string()
}

fn render(view: &View, rev: u64) -> Snap {
    let sections = &view.engine.easy().sections;
    let frame = Frame {
        show: view.show.to_string(),
        locked: view.locked,
        outputs: outputs(view.outputs),
        rev,
        sections: (sections.iter())
            .map(|s| {
                let tiles = (s.tiles.iter())
                    .map(|t| (t.kind, t.max, t.legend.clone()))
                    .collect();
                (s.name.clone(), tiles)
            })
            .collect(),
    };
    let tiles = (sections.iter())
        .map(|s| s.tiles.iter().map(|t| tile(view.engine, t)).collect())
        .collect();
    Snap { frame, tiles }
}

/// RMT-21: three decimals, as a JSON number without the noise of an f32.
fn num(x: f32) -> Value {
    json!((f64::from(x) * 1000.0).round() / 1000.0)
}

/// RMT-21: one dot per kind that has an enabled node, the worst state of its nodes.
fn outputs(statuses: &[OutputStatus]) -> Vec<Value> {
    let mut dots = [
        ("artnet", 0, ("ok", 0)),
        ("sacn", 0, ("ok", 0)),
        ("serial", 0, ("ok", 0)),
    ];
    for o in statuses.iter().filter(|o| o.node.enabled) {
        let at = match o.node.kind {
            NodeKind::Artnet { .. } => 0,
            NodeKind::Sacn { .. } => 1,
            NodeKind::Serial { .. } => 2,
        };
        let state = match shown(o.state, &o.detail).0 {
            "Ok" => ("ok", 0),
            "Disabled" => ("disabled", 1),
            "Degraded" => ("degraded", 2),
            _ => ("stopped", 3),
        };
        if let Some(d) = dots.get_mut(at) {
            d.1 += 1;
            if state.1 > d.2 .1 {
                d.2 = state;
            }
        }
    }
    (dots.iter())
        .filter(|d| d.1 > 0)
        .map(|(kind, nodes, (state, _))| json!({"kind": kind, "nodes": nodes, "state": state}))
        .collect()
}

/// EZY-09, as the app's tile: active comes first, so a look fired again during its release is not
/// shown as leaving.
fn state(s: Option<&PlaybackState>) -> &'static str {
    match s {
        Some(s) if s.is_active() && !s.is_fading() => "on",
        Some(s) if s.is_active() || s.is_releasing() => "fading",
        _ => "off",
    }
}

/// `Q1 Welcome`, `Q2`, `S3`: the cue or chase step to show, or null.
fn cue_text(pb: Option<&Playback>, n: Option<CueNumber>) -> Value {
    let (Some(pb), Some(n)) = (pb, n) else {
        return Value::Null;
    };
    let head = if pb.kind == Kind::Chase { "S" } else { "Q" };
    let legend = (pb.cues.iter())
        .find(|c| c.number == n)
        .map(|c| c.legend.as_str())
        .filter(|l| !l.is_empty());
    match legend {
        Some(l) => json!(format!("{head}{n} {l}")),
        None => json!(format!("{head}{n}")),
    }
}

/// The tile's own legend, else the playback's, its group's (a group master) or its handle.
fn legend(engine: &Engine, t: &Tile, pb: Option<&Playback>) -> String {
    if let Some(l) = t.legend.as_deref().filter(|l| !l.is_empty()) {
        return l.to_string();
    }
    match (t.kind, pb) {
        (TileKind::GrandMaster, _) => "Grand Master".into(),
        (TileKind::Blackout, _) => "Blackout".into(),
        (_, None) => String::new(),
        (_, Some(p)) if !p.legend.is_empty() => p.legend.clone(),
        (_, Some(p)) => match &p.master {
            Some(Master::Group(g)) => (engine.group_legend(g.group))
                .filter(|l| !l.is_empty())
                .map_or_else(|| format!("Group {}", g.group), String::from),
            _ => format!("{}.{}", p.page, p.slot),
        },
    }
}

/// RMT-21: the fields a tablet needs for one tile, and nothing else.
fn tile(engine: &Engine, t: &Tile) -> Map<String, Value> {
    let pb = t.playback.and_then(|id| engine.playback(id));
    let st = t.playback.and_then(|id| engine.playback_state(id));
    let level = st.map_or(0.0, |s| s.level);
    let max = t.max.map_or(1.0, |m| m / 100.0);
    let mut m = Map::new();
    m.insert("kind".into(), json!(t.kind));
    m.insert("legend".into(), json!(legend(engine, t, pb)));
    match t.kind {
        TileKind::Look => {
            m.insert("state".into(), json!(state(st)));
            let halo = t.playback.and_then(|id| engine.playback_halo(id));
            let halo = halo.map(|c| json!({"r": num(c.r), "g": num(c.g), "b": num(c.b)}));
            m.insert("halo".into(), json!(halo));
        }
        TileKind::List => {
            let live = t.playback.and_then(|id| engine.list_live(id));
            m.insert("state".into(), json!(state(st)));
            m.insert(
                "cue".into(),
                cue_text(pb, live.as_ref().and_then(|l| l.current)),
            );
            m.insert(
                "next".into(),
                cue_text(pb, live.as_ref().and_then(|l| l.next)),
            );
            m.insert("level".into(), num(level));
        }
        TileKind::Fader => {
            m.insert("level".into(), num(level));
            m.insert("max".into(), num(max));
        }
        TileKind::GrandMaster => {
            m.insert("level".into(), num(engine.grand_master()));
            m.insert("max".into(), num(max));
        }
        TileKind::Blackout => {
            m.insert("on".into(), json!(engine.dbo()));
        }
        TileKind::Unknown => {}
    }
    m
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use cmdmx_core::easy::{Section, Tile, TileKind};
    use cmdmx_core::engine::{Engine, Settings};
    use serde_json::{json, Value};

    fn view(engine: &Engine, show_gen: u64) -> View<'_> {
        View {
            engine,
            outputs: &[],
            show: "Sunday",
            locked: false,
            show_gen,
        }
    }

    fn engine() -> Engine {
        let mut e = Engine::new(Settings::default());
        let tile = |kind| Tile {
            kind,
            playback: None,
            max: None,
            legend: None,
        };
        e.set_easy(vec![Section {
            name: "Master".into(),
            solo: false,
            tiles: vec![tile(TileKind::GrandMaster), tile(TileKind::Blackout)],
        }])
        .unwrap();
        e
    }

    /// As the page does: the changed fields laid over the page's tiles.
    fn lay(page: &mut Value, msg: &str) {
        let m: Value = serde_json::from_str(msg).unwrap();
        if m["type"] == "easy_page" {
            *page = m;
            return;
        }
        for t in m["tiles"].as_array().unwrap() {
            let (s, i) = (t["section"].as_u64().unwrap(), t["tile"].as_u64().unwrap());
            let tile = &mut page["sections"][s as usize]["tiles"][i as usize];
            for (k, v) in t.as_object().unwrap() {
                if k != "section" && k != "tile" {
                    tile[k] = v.clone();
                }
            }
        }
    }

    /// A tablet that joins between two updates must end up with the same tiles as the others, also
    /// when a value went up before it joined and back down after.
    #[test]
    fn rmt_21_a_tablet_that_joins_between_two_updates_never_keeps_an_old_value() {
        let mut e = engine();
        let mut feed = EasyFeed::default();
        let mut first: Value = serde_json::from_str(&feed.joined(&view(&e, 0), true)).unwrap();
        assert!(feed.update(&view(&e, 0), 1.0).is_none(), "nothing changed");

        e.set_grand_master(0.3).unwrap();
        let mut second: Value = serde_json::from_str(&feed.joined(&view(&e, 0), false)).unwrap();
        e.set_grand_master(1.0).unwrap();
        e.set_dbo(true);
        let msg = feed.update(&view(&e, 0), 1.1).unwrap();
        lay(&mut first, &msg);
        lay(&mut second, &msg);
        assert_eq!(first, second);
        assert_eq!(second["sections"][0]["tiles"][0]["level"], json!(1.0));
        assert_eq!(second["sections"][0]["tiles"][1]["on"], true);
    }

    #[test]
    fn rmt_21_ten_a_second_by_the_engines_clock() {
        let mut e = engine();
        let mut feed = EasyFeed::default();
        feed.joined(&view(&e, 0), true);
        let mut sent = 0;
        for tick in 0..400 {
            e.set_grand_master(if tick % 2 == 0 { 0.4 } else { 0.6 } - tick as f32 / 4_000.0)
                .unwrap();
            if feed.update(&view(&e, 0), f64::from(tick) * 0.025).is_some() {
                sent += 1;
            }
        }
        assert!((95..=100).contains(&sent), "{sent} in 10 s");
    }

    #[test]
    fn rmt_21_rev_goes_up_at_once_and_never_repeats() {
        let mut e = engine();
        let mut feed = EasyFeed::default();
        let first = feed.rev(&e, 0);
        assert!(first > 0);
        assert_eq!(feed.rev(&e, 0), first);
        let sections = e.easy().sections.clone();
        e.set_easy(Vec::new()).unwrap();
        let none = feed.rev(&e, 0);
        assert!(none > first);
        e.set_easy(sections).unwrap();
        let back = feed.rev(&e, 0);
        assert!(back > none, "the first view again gets a new number");
        // Another show with the same view.
        assert!(feed.rev(&e, 1) > back);
    }

    #[test]
    fn rmt_21_a_cue_is_named_as_the_app_names_it() {
        use cmdmx_core::playback::Cue;
        let mut pb = Playback::new(1, 1, 1, Default::default());
        pb.cues = vec![Cue::new(Default::default())];
        pb.cues[0].number = CueNumber::from(2.5);
        let n = Some(CueNumber::from(2.5));
        assert_eq!(cue_text(Some(&pb), n), "Q2.5");
        pb.cues[0].legend = "Welcome".into();
        assert_eq!(cue_text(Some(&pb), n), "Q2.5 Welcome");
        pb.kind = Kind::Chase;
        assert_eq!(cue_text(Some(&pb), n), "S2.5 Welcome");
        assert_eq!(cue_text(Some(&pb), None), Value::Null);
    }
}
