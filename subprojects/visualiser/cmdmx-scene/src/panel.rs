//! VIS-40, VIS-41 (V3b): the panel's rows for the selection, the command a typed field makes,
//! the buttons' parts and where the middle of the view lands. Pure: the window draws and types.
//! Plan coordinates: x to the audience's right, y from the front edge to the back, z up, metres.

use crate::{At, Item, Part, Scene, Shape, Stage};

/// What a row shows when the selection does not share its value.
pub const NOT_SHARED: &str = "—";

/// VIS-41: the buttons' kinds, in order.
pub const ADDABLE: [&str; 8] = [
    "Room", "Deck", "Box", "Stairs", "Screen", "LED wall", "Truss", "Pipe",
];

/// The place fields: a fixture's place, or a part's `at` and turns.
const PLACE: [&str; 6] = ["x", "y", "z", "rot", "tilt", "roll"];
/// Every number a shape can have.
const SIZES: [&str; 8] = [
    "width", "depth", "height", "steps", "length", "size", "diameter", "scale",
];

/// One line of the panel; `None` is a value the selection does not share.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub field: &'static str,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    pub title: String,
    pub rows: Vec<Row>,
}

/// What a typed field asks for: one `patch.place` for the fixtures, edited parts for one
/// `Stage::edit_each`.
#[derive(Debug, Default, PartialEq)]
pub struct Typed {
    pub place: Option<String>,
    pub parts: Vec<Part>,
}

/// At most 3 decimals, trailing zeros and dot trimmed, never "-0".
pub(crate) fn fmt(v: f32) -> String {
    let s = format!("{v:.3}");
    match s.trim_end_matches('0').trim_end_matches('.') {
        "-0" => "0".into(),
        s => s.into(),
    }
}

/// The numbers of a shape by field name (a Stairs' steps included).
fn sizes(shape: &Shape) -> Vec<(&'static str, f32)> {
    match *shape {
        Shape::Room {
            width,
            depth,
            height,
        }
        | Shape::Deck {
            width,
            depth,
            height,
        }
        | Shape::Box {
            width,
            depth,
            height,
        } => vec![("width", width), ("depth", depth), ("height", height)],
        Shape::Stairs {
            width,
            depth,
            height,
            steps,
        } => vec![
            ("width", width),
            ("depth", depth),
            ("height", height),
            ("steps", steps as f32),
        ],
        Shape::Screen { width, height } | Shape::LedWall { width, height } => {
            vec![("width", width), ("height", height)]
        }
        Shape::Truss { length, size } => vec![("length", length), ("size", size)],
        Shape::Pipe { length, diameter } => vec![("length", length), ("diameter", diameter)],
        Shape::Mesh { scale, .. } => vec![("scale", scale)],
    }
}

/// Sets a shape's number; false when the shape has no such field.
fn set_size(shape: &mut Shape, field: &str, v: f32) -> bool {
    let slot = match (shape, field) {
        (
            Shape::Room { width, .. }
            | Shape::Deck { width, .. }
            | Shape::Box { width, .. }
            | Shape::Stairs { width, .. }
            | Shape::Screen { width, .. }
            | Shape::LedWall { width, .. },
            "width",
        ) => width,
        (
            Shape::Room { depth, .. }
            | Shape::Deck { depth, .. }
            | Shape::Box { depth, .. }
            | Shape::Stairs { depth, .. },
            "depth",
        ) => depth,
        (
            Shape::Room { height, .. }
            | Shape::Deck { height, .. }
            | Shape::Box { height, .. }
            | Shape::Stairs { height, .. }
            | Shape::Screen { height, .. }
            | Shape::LedWall { height, .. },
            "height",
        ) => height,
        (Shape::Truss { length, .. } | Shape::Pipe { length, .. }, "length") => length,
        (Shape::Truss { size, .. }, "size") => size,
        (Shape::Pipe { diameter, .. }, "diameter") => diameter,
        (Shape::Mesh { scale, .. }, "scale") => scale,
        _ => return false,
    };
    *slot = v;
    true
}

/// VIS-40: what the panel shows for `items`; `None` when none of them is there any more.
pub fn panel(scene: Option<&Scene>, stage: &Stage, items: &[Item]) -> Option<Panel> {
    let bodies: Vec<_> = (items.iter())
        .filter_map(|i| match i {
            Item::Fixture(id) => scene?.body(*id),
            _ => None,
        })
        .collect();
    let parts: Vec<&Part> = (items.iter())
        .filter_map(|i| match i {
            Item::Part(id) => stage.parts().iter().find(|p| p.id == *id),
            _ => None,
        })
        .collect();
    let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let title = match (bodies.as_slice(), parts.as_slice()) {
        ([], []) => return None,
        ([b], []) if b.name.is_empty() => b.number.to_string(),
        ([b], []) => format!("{} {}", b.number, b.name),
        ([], [p]) if p.name.is_empty() => p.shape.kind().to_string(),
        ([], [p]) => p.name.clone(),
        _ => match (bodies.len(), parts.len()) {
            (n, 0) => plural(n, "fixture"),
            (0, n) => plural(n, "part"),
            (f, p) => format!("{}, {}", plural(f, "fixture"), plural(p, "part")),
        },
    };
    // Each field with the text of every selected item; an unplaced fixture has no place.
    let mut rows: Vec<(&'static str, Vec<Option<String>>)> = Vec::new();
    let place = |rows: &mut Vec<_>| {
        for (k, f) in PLACE.into_iter().enumerate() {
            let all = (bodies.iter())
                .map(|b| {
                    let [x, y, z] = b.at;
                    b.placed.then(|| {
                        fmt([x, y, z, b.rot, b.tilt, b.roll]
                            .get(k)
                            .copied()
                            .unwrap_or(0.0))
                    })
                })
                .chain(parts.iter().map(|p| {
                    let v = [p.at.x, p.at.y, p.at.z, p.rot, p.tilt, p.roll];
                    v.get(k).map(|v| fmt(*v))
                }))
                .collect();
            rows.push((f, all));
        }
    };
    if parts.is_empty() || !bodies.is_empty() {
        place(&mut rows);
    } else {
        rows.push(("name", parts.iter().map(|p| Some(p.name.clone())).collect()));
        let first = parts.first().map(|p| sizes(&p.shape)).unwrap_or_default();
        for (f, _) in first {
            let all: Vec<_> = (parts.iter())
                .map(|p| (sizes(&p.shape).iter().find(|(g, _)| *g == f)).map(|(_, v)| fmt(*v)))
                .collect();
            if all.iter().all(Option::is_some) {
                rows.push((f, all));
            }
        }
        place(&mut rows);
        let colour = parts
            .iter()
            .map(|p| Some(p.colour.clone().unwrap_or_default()));
        rows.push(("colour", colour.collect()));
    }
    let rows = (rows.into_iter())
        .map(|(field, all)| Row {
            field,
            value: match all.split_first() {
                Some((Some(v), rest)) if rest.iter().all(|o| o.as_ref() == Some(v)) => {
                    Some(v.clone())
                }
                _ => None,
            },
        })
        .collect();
    Some(Panel { title, rows })
}

fn number(field: &str, text: &str) -> Result<f32, String> {
    (text.parse::<f32>().ok())
        .filter(|v| v.is_finite())
        .ok_or_else(|| format!("{field}: {text:?} is not a number"))
}

/// Sets `field` on a part; an error names a field its kind does not have.
fn set(part: &mut Part, field: &str, text: &str) -> Result<(), String> {
    match field {
        "name" => part.name = text.to_string(),
        "colour" if text.is_empty() => part.colour = None,
        "colour" => {
            let hex = text.strip_prefix('#').filter(|h| h.len() == 6);
            if !hex.is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit())) {
                return Err(format!("colour: {text:?} is not #rrggbb"));
            }
            part.colour = Some(text.to_string());
        }
        "x" | "y" | "z" | "rot" | "tilt" | "roll" => {
            let v = number(field, text)?;
            let At { x, y, z } = &mut part.at;
            *match field {
                "x" => x,
                "y" => y,
                "z" => z,
                "rot" => &mut part.rot,
                "tilt" => &mut part.tilt,
                _ => &mut part.roll,
            } = v;
        }
        "steps" => {
            let n = (text.parse::<u32>().ok())
                .ok_or_else(|| format!("steps: {text:?} is not a number"))?;
            match &mut part.shape {
                Shape::Stairs { steps, .. } => *steps = n,
                s => return Err(format!("a {} has no steps", s.kind())),
            }
        }
        _ => {
            let v = number(field, text)?;
            if !set_size(&mut part.shape, field, v) {
                return Err(format!("a {} has no {field}", part.shape.kind()));
            }
        }
    }
    Ok(())
}

/// VIS-40: what Return sends for `field` typed as `text` on `items`. Range checks are the
/// stage's (VIS-26), not made here.
pub fn typed(
    scene: Option<&Scene>,
    stage: &Stage,
    items: &[Item],
    field: &str,
    text: &str,
) -> Result<Typed, String> {
    let text = text.trim();
    let place = PLACE.contains(&field);
    if !(place || SIZES.contains(&field) || matches!(field, "name" | "colour" | "pitch")) {
        return Err(format!("no field {field}"));
    }
    let mut out = Typed::default();
    let ids: Vec<u32> = (items.iter())
        .filter_map(|i| match i {
            Item::Fixture(id) => scene?.body(*id).map(|b| b.id),
            _ => None,
        })
        .collect();
    if !ids.is_empty() {
        if !(place || field == "pitch") {
            return Err(format!("a fixture has no {field}"));
        }
        // VIS-64: the pitch is PLN-27's cell pitch.
        let key = if field == "pitch" {
            "cell_pitch"
        } else {
            field
        };
        // The f32's own digits, so 5.2 goes out as 5.2.
        let v = number(field, text)?.to_string().parse::<f64>();
        let v = v.map_err(|e| e.to_string())?;
        out.place =
            Some(serde_json::json!({"v": 1, "cmd": "patch.place", "ids": ids, key: v}).to_string());
    }
    for item in items {
        let Item::Part(id) = item else { continue };
        let Some(p) = stage.parts().iter().find(|p| p.id == *id) else {
            continue;
        };
        let mut p = p.clone();
        set(&mut p, field, text)?;
        out.parts.push(p);
    }
    match out.place.is_none() && out.parts.is_empty() {
        true => Err("nothing selected".into()),
        false => Ok(out),
    }
}

/// VIS-41: a new part of the button `label`, its middle on the point `at` (a bar hangs at 4 m).
pub fn new_part(label: &str, id: String, at: [f32; 3]) -> Option<Part> {
    let shape = match label {
        "Room" => Shape::Room {
            width: 20.0,
            depth: 15.0,
            height: 6.0,
        },
        "Deck" => Shape::Deck {
            width: 2.0,
            depth: 2.0,
            height: 0.6,
        },
        "Box" => Shape::Box {
            width: 1.0,
            depth: 1.0,
            height: 1.0,
        },
        "Stairs" => Shape::Stairs {
            width: 1.0,
            depth: 1.0,
            height: 0.6,
            steps: 4,
        },
        "Screen" => Shape::Screen {
            width: 4.0,
            height: 2.25,
        },
        "LED wall" => Shape::LedWall {
            width: 3.0,
            height: 2.0,
        },
        "Truss" => Shape::Truss {
            length: 3.0,
            size: 0.29,
        },
        "Pipe" => Shape::Pipe {
            length: 3.0,
            diameter: 0.048,
        },
        _ => return None,
    };
    let [x, y, z] = at;
    let at = match shape {
        Shape::Truss { .. } | Shape::Pipe { .. } => At { x, y, z: 4.0 },
        Shape::Room { depth, .. }
        | Shape::Deck { depth, .. }
        | Shape::Box { depth, .. }
        | Shape::Stairs { depth, .. } => At {
            x,
            y: y - depth / 2.0,
            z,
        },
        _ => At { x, y, z },
    };
    Some(Part {
        id,
        name: label.to_string(),
        at,
        rot: 0.0,
        tilt: 0.0,
        roll: 0.0,
        colour: None,
        shape,
    })
}

/// VIS-41: where a ray from the middle of the view lands: the first part surface it hits when
/// that faces up, else the floor when it goes down, else the origin.
pub fn landing(stage: &Stage, from: [f32; 3], dir: [f32; 3]) -> [f32; 3] {
    match stage.hit(from, dir) {
        Some(h) if h.normal[2] > 0.7 => h.at,
        _ if dir[2] < 0.0 => {
            let floor = -stage.deck().height;
            let t = (floor - from[2]) / dir[2];
            [from[0] + t * dir[0], from[1] + t * dir[1], floor]
        }
        _ => [0.0; 3],
    }
}
