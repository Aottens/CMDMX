//! VIS-67..69 (V3f): one, two or four views, each its own type, and which view takes the pointer.
//! Pure: the window places a camera in each rectangle and draws.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.
//! Window rectangles are logical pixels, x to the right, y down.

use crate::Deck;

/// VIS-68: what a view shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewType {
    Perspective,
    Top,
    Front,
    Back,
    Left,
    Right,
}

/// VIS-68: the six, in the order the list shows them.
pub const VIEW_TYPES: [ViewType; 6] = [
    ViewType::Perspective,
    ViewType::Top,
    ViewType::Front,
    ViewType::Back,
    ViewType::Left,
    ViewType::Right,
];

/// VIS-68: what an orthographic camera shows when it opens: the point it centres on and the
/// visible height in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub centre: [f32; 3],
    pub height: f32,
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a * x + b * y`.
fn along(a: [f32; 3], x: f32, b: [f32; 3], y: f32) -> [f32; 3] {
    let [a0, a1, a2] = a;
    let [b0, b1, b2] = b;
    [a0 * x + b0 * y, a1 * x + b1 * y, a2 * x + b2 * y]
}

impl ViewType {
    /// VIS-70: the lowercase name the stage file keeps.
    pub fn key(self) -> String {
        self.name().to_lowercase()
    }

    /// VIS-70: the type a file's name says.
    pub fn parse(s: &str) -> Option<ViewType> {
        VIEW_TYPES.into_iter().find(|t| t.key() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            ViewType::Perspective => "Perspective",
            ViewType::Top => "Top",
            ViewType::Front => "Front",
            ViewType::Back => "Back",
            ViewType::Left => "Left",
            ViewType::Right => "Right",
        }
    }

    /// The heading in the view's top-left corner.
    pub fn heading(self) -> String {
        format!("{} ▾", self.name())
    }

    pub fn ortho(self) -> bool {
        self != ViewType::Perspective
    }

    /// VIS-68: the direction an orthographic view looks along and its up, in plan coordinates
    /// (Front from the audience, as VIS-12).
    pub fn look(self) -> Option<([f32; 3], [f32; 3])> {
        let up = [0.0, 0.0, 1.0];
        Some(match self {
            ViewType::Perspective => return None,
            ViewType::Top => ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
            ViewType::Front => ([0.0, 1.0, 0.0], up),
            ViewType::Back => ([0.0, -1.0, 0.0], up),
            ViewType::Left => ([1.0, 0.0, 0.0], up),
            ViewType::Right => ([-1.0, 0.0, 0.0], up),
        })
    }

    /// VIS-68: the faint grid, 1 m lines from `-half` to `half` each way on the plane through the
    /// origin the view looks at; none for Perspective.
    pub fn grid(self, half: f32) -> Vec<([f32; 3], [f32; 3])> {
        let Some((dir, up)) = self.look() else {
            return Vec::new();
        };
        let right = cross(dir, up);
        let at = |r: f32, u: f32| along(right, r, up, u);
        let n = half as i32;
        (-n..=n)
            .flat_map(|i| {
                let i = i as f32;
                [(at(i, -half), at(i, half)), (at(-half, i), at(half, i))]
            })
            .collect()
    }

    /// VIS-69: the plan axes a drag moves along in this view; `None` for Perspective (VIS-38).
    pub fn drag_axes(self) -> Option<[bool; 3]> {
        match self {
            ViewType::Perspective => None,
            ViewType::Top => Some([true, true, false]),
            ViewType::Front | ViewType::Back => Some([true, false, true]),
            ViewType::Left | ViewType::Right => Some([false, true, true]),
        }
    }

    /// VIS-68: the deck (a box `x ±width/2, y 0…depth, z -height…0`) and `points` whole in the
    /// view, with a tenth margin; `aspect` is the view's width over its height.
    pub fn frame(self, deck: &Deck, points: &[[f32; 3]], aspect: f32) -> Option<Frame> {
        let (dir, up) = self.look()?;
        let right = cross(dir, up);
        let (w, d, h) = (deck.width / 2.0, deck.depth, deck.height);
        let mut corners = Vec::with_capacity(8 + points.len());
        for x in [-w, w] {
            for y in [0.0, d] {
                for z in [-h, 0.0] {
                    corners.push([x, y, z]);
                }
            }
        }
        corners.extend_from_slice(points);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in &corners {
            for (k, v) in [dot(*p, right), dot(*p, up)].into_iter().enumerate() {
                if let (Some(l), Some(h)) = (lo.get_mut(k), hi.get_mut(k)) {
                    *l = l.min(v);
                    *h = h.max(v);
                }
            }
        }
        let [(lr, lu), (hr, hu)] = [lo, hi].map(|a| (a[0], a[1]));
        let (mr, mu) = ((lr + hr) / 2.0, (lu + hu) / 2.0);
        let height = ((hu - lu).max((hr - lr) / aspect.max(0.01)) * 1.1).max(0.5);
        Some(Frame {
            centre: along(right, mr, up, mu),
            height,
        })
    }
}

/// VIS-67: how many views, and which type each starts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewLayout {
    One,
    Two,
    Four,
}

impl ViewLayout {
    /// VIS-70: the name the stage file keeps.
    pub fn key(self) -> &'static str {
        match self {
            ViewLayout::One => "one",
            ViewLayout::Two => "two",
            ViewLayout::Four => "four",
        }
    }

    pub fn parse(s: &str) -> Option<ViewLayout> {
        [ViewLayout::One, ViewLayout::Two, ViewLayout::Four]
            .into_iter()
            .find(|l| l.key() == s)
    }

    pub fn count(self) -> usize {
        self.defaults().len()
    }

    /// 3ds Max's: slot 0 top left, 1 top right, 2 bottom left, 3 bottom right.
    pub fn defaults(self) -> &'static [ViewType] {
        use ViewType::*;
        match self {
            ViewLayout::One => &[Perspective],
            ViewLayout::Two => &[Perspective, Front],
            ViewLayout::Four => &[Top, Front, Left, Perspective],
        }
    }
}

/// A rectangle in logical pixels, y down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    /// VIS-65, VIS-69 (FIX-90): whether a box lies wholly inside the rectangle.
    pub fn holds(&self, left: f32, top: f32, w: f32, h: f32) -> bool {
        left >= self.x && top >= self.y && left + w <= self.x + self.w && top + h <= self.y + self.h
    }
}

/// VIS-67..69: the layout, each view's type, the current view and the only one.
#[derive(Debug, Clone)]
pub struct Views {
    layout: ViewLayout,
    types: Vec<ViewType>,
    current: usize,
    solo: Option<usize>,
}

impl Default for Views {
    fn default() -> Self {
        Views {
            layout: ViewLayout::One,
            types: ViewLayout::One.defaults().to_vec(),
            current: 0,
            solo: None,
        }
    }
}

impl Views {
    /// VIS-70: the views a stage was left with: current 0, no solo; a wrong count is the default.
    pub fn restore(layout: ViewLayout, types: &[ViewType]) -> Views {
        if types.len() != layout.count() {
            return Views::default();
        }
        Views {
            layout,
            types: types.to_vec(),
            current: 0,
            solo: None,
        }
    }

    pub fn layout(&self) -> ViewLayout {
        self.layout
    }

    pub fn types(&self) -> &[ViewType] {
        &self.types
    }

    /// VIS-68: a choice from the list changes that view only; no such view: nothing.
    pub fn set_type(&mut self, slot: usize, t: ViewType) {
        if let Some(s) = self.types.get_mut(slot) {
            *s = t;
        }
    }

    pub fn current(&self) -> usize {
        self.current
    }

    /// VIS-69: a click in a view makes it the current one; no such view: nothing.
    pub fn click(&mut self, slot: usize) {
        if slot < self.types.len() {
            self.current = slot;
        }
    }

    pub fn solo(&self) -> Option<usize> {
        self.solo
    }

    /// VIS-67: a double-click on a heading makes that view the only one, and again returns.
    pub fn double_click(&mut self, slot: usize) {
        if slot < self.types.len() {
            self.solo = if self.solo == Some(slot) {
                None
            } else {
                Some(slot)
            };
            self.current = slot;
        }
    }

    /// VIS-67: the visible views' rectangles in `area`, a 1 px line between whole-pixel halves.
    pub fn rects(&self, area: Rect) -> Vec<(usize, Rect)> {
        if let Some(s) = self.solo {
            return vec![(s, area)];
        }
        let Rect { x, y, w, h } = area;
        let (lw, lh) = (((w - 1.0) / 2.0).floor(), ((h - 1.0) / 2.0).floor());
        let (rw, bh) = (w - 1.0 - lw, h - 1.0 - lh);
        let cell = |cx: usize, cy: usize| Rect {
            x: if cx == 0 { x } else { x + lw + 1.0 },
            y: if cy == 0 { y } else { y + lh + 1.0 },
            w: if cx == 0 { lw } else { rw },
            h: if cy == 0 { lh } else { bh },
        };
        match self.layout {
            ViewLayout::One => vec![(0, area)],
            ViewLayout::Two => vec![(0, Rect { h, ..cell(0, 0) }), (1, Rect { h, ..cell(1, 0) })],
            ViewLayout::Four => (0..4).map(|s| (s, cell(s % 2, s / 2))).collect(),
        }
    }

    /// VIS-69: the view under the point; `None` outside the area or on a line.
    pub fn at(&self, area: Rect, p: [f32; 2]) -> Option<usize> {
        (self.rects(area).into_iter())
            .find(|(_, r)| p[0] >= r.x && p[0] < r.x + r.w && p[1] >= r.y && p[1] < r.y + r.h)
            .map(|(s, _)| s)
    }

    /// VIS-67: a new layout keeps the views it had, the current one first, and adds the rest.
    /// Returns for each new slot the old slot whose view it keeps (the window keeps its camera).
    /// Each kept view takes the first free slot whose default is its type, else the first free.
    pub fn set_layout(&mut self, l: ViewLayout) -> Vec<Option<usize>> {
        let mut types = l.defaults().to_vec();
        let mut from: Vec<Option<usize>> = vec![None; types.len()];
        let kept: Vec<usize> = std::iter::once(self.current)
            .chain((0..self.types.len()).filter(|k| *k != self.current))
            .take(types.len())
            .collect();
        let mut current = 0;
        let mut loose = Vec::new();
        for &old in &kept {
            let Some(&t) = self.types.get(old) else {
                continue;
            };
            let free = |s: &usize| from.get(*s).is_some_and(Option::is_none);
            match (0..types.len()).find(|s| free(s) && types.get(*s) == Some(&t)) {
                Some(s) => {
                    if let Some(f) = from.get_mut(s) {
                        *f = Some(old);
                    }
                    if old == self.current {
                        current = s;
                    }
                }
                None => loose.push((old, t)),
            }
        }
        for (old, t) in loose {
            let free = |s: &usize| from.get(*s).is_some_and(Option::is_none);
            if let Some(s) = (0..types.len()).find(free) {
                if let (Some(f), Some(ty)) = (from.get_mut(s), types.get_mut(s)) {
                    (*f, *ty) = (Some(old), t);
                }
                if old == self.current {
                    current = s;
                }
            }
        }
        (self.layout, self.types, self.current, self.solo) = (l, types, current, None);
        from
    }
}
