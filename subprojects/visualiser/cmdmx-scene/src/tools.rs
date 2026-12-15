//! VIS-86..89 (V3i): the tools, Add's list, placing with a ghost and the hint line. Pure: the
//! window draws the ghost, sets the pointer and sends the part.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::{new_part, Action, Part, Shape, Stage, ViewType};

/// VIS-87, VIS-88: what placing puts down: a kind of VIS-41 (its label in `ADDABLE`), or the model
/// **Import model…** read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing {
    Kind(&'static str),
    Model,
}

/// VIS-86: the tool that is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Orbit,
    Pan,
    Zoom,
    /// VIS-88: placing a part.
    Place(Placing),
}

/// VIS-86: what a drag on nothing does to the view's camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nav {
    Orbit,
    Pan,
    Zoom,
}

/// VIS-86: the pointer a tool shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Arrow,
    /// An open hand; `Closed` while dragging.
    Open,
    Closed,
    Cross,
}

impl Tool {
    /// VIS-86: what a drag that does not grab the selection does: Select as VIS-12 and VIS-69 (an
    /// orthographic view or ⇧ pans, else it orbits); Orbit orbits, but pans in an orthographic view;
    /// Pan pans; Zoom zooms; placing does not move the camera (`None`).
    pub fn nav(self, ortho: bool, shift: bool) -> Option<Nav> {
        Some(match self {
            Tool::Select if ortho || shift => Nav::Pan,
            Tool::Select | Tool::Orbit if !ortho => Nav::Orbit,
            Tool::Select | Tool::Orbit | Tool::Pan => Nav::Pan,
            Tool::Zoom => Nav::Zoom,
            Tool::Place(_) => return None,
        })
    }

    /// VIS-86: an arrow for Select, Orbit and Zoom, an open hand for Pan that closes while
    /// `dragging`, a crosshair while placing.
    pub fn pointer(self, dragging: bool) -> Pointer {
        match self {
            Tool::Pan if dragging => Pointer::Closed,
            Tool::Pan => Pointer::Open,
            Tool::Place(_) => Pointer::Cross,
            _ => Pointer::Arrow,
        }
    }
}

/// VIS-86, VIS-87: what a key does among the tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKey {
    Tool(Tool),
    /// **F**: frames the deck (VIS-12, VIS-69); a button, not a tool.
    Frame,
    /// **+** (or **=**, the same key unshifted): opens or closes Add's list.
    Add,
}

/// VIS-86, VIS-87: the tool key `key` (a lowercase character) names: V, O, H, Z, F, + and =.
/// The window asks only when no field is typed in and ⌘ is not held (⌘Z stays undo).
pub fn tool_key(key: char) -> Option<ToolKey> {
    Some(match key {
        'v' => ToolKey::Tool(Tool::Select),
        'o' => ToolKey::Tool(Tool::Orbit),
        'h' => ToolKey::Tool(Tool::Pan),
        'z' => ToolKey::Tool(Tool::Zoom),
        'f' => ToolKey::Frame,
        '+' | '=' => ToolKey::Add,
        _ => return None,
    })
}

/// VIS-86: Zoom's drag: the factor on the camera's distance for `dy` window pixels (y down), so a
/// drag up (`dy` < 0) comes closer.
pub fn drag_zoom(dy: f32) -> f32 {
    (dy * 0.01).exp()
}

/// VIS-87: the tool a pick from Add's list starts: placing that kind; `None` for **Import model…**
/// (the file dialog comes first, then `Tool::Place(Placing::Model)`) and anything else.
pub fn placing(action: Action) -> Option<Tool> {
    match action {
        Action::Add(kind) => Some(Tool::Place(Placing::Kind(kind))),
        _ => None,
    }
}

/// VIS-86, VIS-87: the tool picked, whether Space is held, and whether Add's list is open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tools {
    picked: Tool,
    space: bool,
    list: bool,
}

impl Tools {
    /// The tool at work: Pan while Space is held, else the one picked.
    pub fn tool(&self) -> Tool {
        match self.space {
            true => Tool::Pan,
            false => self.picked,
        }
    }

    /// A tool from the sidebar, a key or Add's list. Add's list stays open: the window closes it
    /// when the button is let go, so a part can be dragged from the list into a view.
    pub fn pick(&mut self, tool: Tool) {
        self.picked = tool;
    }

    /// Esc: back to Select, nothing placed, the list closed.
    pub fn escape(&mut self) {
        self.picked = Tool::Select;
        self.list = false;
    }

    /// Space pressed (`true`) or let go: Pan is lent while it is held, then the tool before is back.
    pub fn space(&mut self, held: bool) {
        self.space = held;
    }

    pub fn list_open(&self) -> bool {
        self.list
    }

    /// **+** or a click on Add.
    pub fn toggle_list(&mut self) {
        self.list = !self.list;
    }

    /// Esc, a click elsewhere, or the button let go after a pick.
    pub fn close_list(&mut self) {
        self.list = false;
    }

    /// VIS-88: a part was placed: back to Select, unless ⇧ was held (`more`).
    pub fn placed(&mut self, more: bool) {
        if !more {
            self.picked = Tool::Select;
        }
    }
}

/// VIS-88: a place is refused beyond this many metres from the origin on any axis (PLN-01's range).
pub const PLACE_RANGE: f32 = 500.0;

/// VIS-88: where a part being placed stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// The middle of the part's base, on the surface (a bar's mark: the bar hangs above it).
    pub at: [f32; 3],
    /// The name of the part it stands on (its kind when it has no name); `None` is the floor (a
    /// Room's floor or the floor plane).
    pub on: Option<String>,
    /// False beyond `PLACE_RANGE`: the ghost is red and a click places nothing.
    pub ok: bool,
}

/// VIS-88: where the pointer's ray `from`, `dir` (as the window casts it in a view of type `view`)
/// puts a part. Its surfaces are the tops of Decks, Boxes and Stairs, else a Room's floor, else the
/// floor plane under the lowest room or deck (`Stage::deck`).
/// - Perspective and Top: the first such top the ray meets, else the floor plane; `None` when the
///   ray does not go down.
/// - Front, Back, Left and Right: the pointer gives the view's two axes (across and up). The depth
///   is the middle of the first Deck, Box or Stairs the ray meets, else the middle of the deck; the
///   part stands on the highest top there whose part starts at or below the pointer's height, else
///   on the floor.
///
/// The spot's x and y snap to `grid` (VIS-38: the show's `plan_grid` or `OWN_GRID`; `None` while ⌘
/// is held) before the surface under them is found.
pub fn spot(
    stage: &Stage,
    from: [f32; 3],
    dir: [f32; 3],
    view: ViewType,
    grid: Option<f32>,
) -> Option<Spot> {
    let deck = stage.deck();
    let floor = -deck.height;
    let surface = |p: &Part| {
        matches!(
            p.shape,
            Shape::Deck { .. } | Shape::Box { .. } | Shape::Stairs { .. }
        )
    };
    let (mut x, mut y, h) = match view.look() {
        Some((look, _)) if view != ViewType::Top => {
            let along = usize::from(look[1] != 0.0);
            // The first Deck, Box or Stairs the ray meets: its middle gives the depth.
            let mid = (stage.hits(from, dir))
                .filter(|(p, _)| surface(p))
                .min_by(|a, b| a.1.t.total_cmp(&b.1.t))
                .map(|(p, _)| {
                    let c = p.corners();
                    let mean = c
                        .iter()
                        .map(|v| v.get(along).copied().unwrap_or(0.0))
                        .sum::<f32>()
                        / c.len().max(1) as f32;
                    mean + if along == 0 { p.at.x } else { p.at.y }
                })
                .unwrap_or(if along == 0 { 0.0 } else { deck.depth / 2.0 });
            let [fx, fy, fz] = from;
            match along {
                0 => (mid, fy, fz),
                _ => (fx, mid, fz),
            }
        }
        _ => {
            let top = (stage.hits(from, dir))
                .filter(|(p, h)| surface(p) && h.normal[2] > 0.7)
                .map(|(_, h)| h)
                .min_by(|a, b| a.t.total_cmp(&b.t));
            match top {
                Some(h) => (h.at[0], h.at[1], h.at[2]),
                None if dir[2] < 0.0 && from[2] > floor => {
                    let t = (floor - from[2]) / dir[2];
                    (from[0] + t * dir[0], from[1] + t * dir[1], floor)
                }
                None => return None,
            }
        }
    };
    if let Some(g) = grid.filter(|g| *g > 0.0) {
        x = (x / g).round() * g;
        y = (y / g).round() * g;
    }
    // The column at (x, y): the highest top whose part starts at or below `h`, else the floor.
    let mut best: Option<(f32, &Part)> = None;
    for (p, hit) in stage.hits([x, y, 1000.0], [0.0, 0.0, -1.0]) {
        let bottom = p
            .corners()
            .iter()
            .map(|v| v.get(2).copied().unwrap_or(0.0))
            .fold(f32::MAX, f32::min)
            + p.at.z;
        if surface(p)
            && hit.normal[2] > 0.7
            && bottom <= h + 0.01
            && best.is_none_or(|(z, _)| hit.at[2] > z)
        {
            best = Some((hit.at[2], p));
        }
    }
    let (z, on) = match best {
        Some((z, p)) => (
            z,
            Some(match p.name.is_empty() {
                true => p.shape.kind().to_string(),
                false => p.name.clone(),
            }),
        ),
        None => (floor, None),
    };
    let at = [x, y, z];
    Some(Spot {
        at,
        on,
        ok: at.iter().all(|v| v.abs() <= PLACE_RANGE),
    })
}

/// VIS-88: the part a click places at `spot`: kind `label` (VIS-41's size, a bar at its height above
/// the spot) with `id`; `None` where it cannot go or for an unknown kind.
pub fn place(label: &str, spot: &Spot, id: String) -> Option<Part> {
    new_part(label, id, spot.at).filter(|_| spot.ok)
}

/// VIS-88 (FIX-92): where a model's origin goes so the middle of its base stands at `at`: minus the
/// middle of the bounds in x and y, minus the lowest z.
pub fn model_at(at: [f32; 3], (lo, hi): ([f32; 3], [f32; 3])) -> [f32; 3] {
    let [x, y, z] = at;
    let [x0, y0, z0] = lo;
    let [x1, y1, _] = hi;
    [x - (x0 + x1) / 2.0, y - (y0 + y1) / 2.0, z - z0]
}

/// VIS-88: a Truss's or Pipe's thin line from its axis down to the mark on the surface; `None` for
/// every other kind.
pub fn drop_line(part: &Part, spot: &Spot) -> Option<([f32; 3], [f32; 3])> {
    matches!(part.shape, Shape::Truss { .. } | Shape::Pipe { .. })
        .then(|| ([part.at.x, part.at.y, part.at.z], spot.at))
}

/// VIS-89: the hint line under the current view: what a click does now and how to stop; `None`
/// for Select. `ortho`: the current view is orthographic (Orbit pans there). While placing, the
/// surface under the ghost is added ("On Deck 2", "On the floor").
pub fn hint(tool: Tool, ortho: bool, spot: Option<&Spot>) -> Option<String> {
    let what = match tool {
        Tool::Select => return None,
        Tool::Orbit if !ortho => "Drag to orbit".to_string(),
        Tool::Orbit | Tool::Pan => "Drag to pan".to_string(),
        Tool::Zoom => "Drag up to zoom in".to_string(),
        Tool::Place(p) => {
            let name = match p {
                Placing::Model => "the model".to_string(),
                Placing::Kind("Stairs") => "Stairs".to_string(),
                Placing::Kind(k) if k == "LED wall" => {
                    format!("an {k}")
                }
                Placing::Kind(k) => format!("a {k}"),
            };
            let mut t = format!("Click to place {name} · Shift-click to place more · Esc to stop");
            if let Some(s) = spot {
                match &s.on {
                    Some(n) => t.push_str(&format!(" · On {n}")),
                    None => t.push_str(" · On the floor"),
                }
            }
            return Some(t);
        }
    };
    Some(format!("{what} · Esc for Select"))
}
