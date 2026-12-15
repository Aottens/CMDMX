//! VIS-98: a gobo's picture read from a PNG or an SVG file (the QLC+ set, a GDTF file's wheel).

use crate::gobo::{Picture, GOBO_TEXELS};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

/// The most a PNG may have a side, in pixels.
const MAX_SIDE: u32 = 4096;
/// An SVG is drawn this many pixels a side, stretched to a square.
const SVG_SIDE: u32 = 2 * GOBO_TEXELS as u32;
/// The circle is this much smaller than the box of the opaque pixels, and at least this many pixels
/// on each side, so no bright rim shows (most PNGs of the set are 64 pixels wide).
const CIRCLE: f32 = 0.98;
const RIM: f32 = 1.5;
/// An opaque box counts as the gobo's own when each side is this share of the picture's.
const BOX_SHARE: f32 = 0.8;

impl Picture {
    /// VIS-98: a PNG (by its signature) or else an SVG, as a gobo: the light each pixel lets
    /// through is its brightness over white, linear; the circle is the box of the opaque
    /// pixels when that is most of the picture, else the whole picture. A broken or huge file,
    /// or a parser that panics, is an error.
    pub fn read(bytes: &[u8]) -> Result<Picture, String> {
        std::panic::catch_unwind(|| read_inner(bytes))
            .unwrap_or_else(|_| Err("the picture parser failed".into()))
    }
}

fn read_inner(bytes: &[u8]) -> Result<Picture, String> {
    let pixmap = if let Some(head) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        // IHDR: length and name, then width and height.
        let side = |at: usize| {
            let b = head.get(at..at + 4)?;
            Some(u32::from_be_bytes([
                *b.first()?,
                *b.get(1)?,
                *b.get(2)?,
                *b.get(3)?,
            ]))
        };
        match (side(8), side(12)) {
            (Some(w), Some(h)) if (1..=MAX_SIDE).contains(&w) && (1..=MAX_SIDE).contains(&h) => {}
            _ => {
                return Err(format!(
                    "a PNG of more than {MAX_SIDE} pixels a side, or none"
                ))
            }
        }
        Pixmap::decode_png(bytes).map_err(|e| e.to_string())?
    } else {
        // An SVG reads no file and no picture inside it.
        let mut resolvers = usvg::Resolvers::default();
        resolvers.image_href.resolve_data = Box::new(|_, _, _, _| None);
        resolvers.image_href.resolve_string = Box::new(|_, _, _| None);
        let tree = usvg::Tree::from_data(bytes, &usvg::Options::default(), &resolvers)
            .map_err(|e| e.to_string())?;
        let mut pixmap = Pixmap::new(SVG_SIDE, SVG_SIDE).ok_or("no room for the picture")?;
        let size = tree.size();
        let scale = Transform::from_scale(
            SVG_SIDE as f32 / size.width(),
            SVG_SIDE as f32 / size.height(),
        );
        resvg::render(&tree, scale, &mut pixmap.as_mut());
        pixmap
    };
    Ok(gobo_of(&pixmap))
}

/// sRGB (0..255) to linear, once.
fn linear() -> [f32; 256] {
    let mut lut = [0.0; 256];
    for (i, v) in lut.iter_mut().enumerate() {
        let c = i as f32 / 255.0;
        *v = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
    }
    lut
}

fn gobo_of(pixmap: &Pixmap) -> Picture {
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    let lut = linear();
    let at = |c: u8| lut.get(usize::from(c)).copied().unwrap_or(0.0);
    // The light of each pixel, and the box of the opaque ones (x0, y0, x1, y1, ends included).
    let mut light = Vec::with_capacity(w * h);
    let mut bounds: Option<[usize; 4]> = None;
    for (i, p) in pixmap.pixels().iter().enumerate() {
        // Premultiplied, so what is behind the pixel is white.
        let over = |c: u8| at(c.saturating_add(255 - p.alpha()));
        light.push(0.2126 * over(p.red()) + 0.7152 * over(p.green()) + 0.0722 * over(p.blue()));
        if p.alpha() > 127 {
            let (x, y) = (i % w, i / w);
            bounds = Some(match bounds {
                None => [x, y, x, y],
                Some([a, b, c, d]) => [a.min(x), b.min(y), c.max(x), d.max(y)],
            });
        }
    }
    let whole = [0, 0, w - 1, h - 1];
    let [x0, y0, x1, y1] = bounds
        .filter(|[a, b, c, d]| {
            let share =
                |lo: usize, hi: usize, of: usize| (hi - lo + 1) as f32 >= BOX_SHARE * of as f32;
            share(*a, *c, w) && share(*b, *d, h)
        })
        .unwrap_or(whole);
    let centre = [(x0 + x1 + 1) as f32 / 2.0, (y0 + y1 + 1) as f32 / 2.0];
    let half = ((x1 - x0 + 1).min(y1 - y0 + 1)) as f32 / 2.0;
    let radius = (CIRCLE * half).min(half - RIM).max(half / 2.0);
    let texel = |x: isize, y: isize| {
        let (x, y) = (x.clamp(0, w as isize - 1), y.clamp(0, h as isize - 1));
        light
            .get(y as usize * w + x as usize)
            .copied()
            .unwrap_or(0.0)
    };
    Picture::draw(|x, y| {
        // Bilinear, texel centres at half pixels.
        let (px, py) = (centre[0] + x * radius - 0.5, centre[1] - y * radius - 0.5);
        let (fx, fy) = (px.floor(), py.floor());
        let (i, j, tx, ty) = (fx as isize, fy as isize, px - fx, py - fy);
        let top = texel(i, j) * (1.0 - tx) + texel(i + 1, j) * tx;
        let bottom = texel(i, j + 1) * (1.0 - tx) + texel(i + 1, j + 1) * tx;
        top * (1.0 - ty) + bottom * ty
    })
}
