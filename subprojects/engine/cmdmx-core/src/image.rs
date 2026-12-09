//! FX-86: images in the show. Pure data: the daemon decodes files, the core only keeps pixels
//! (RGB, row by row from the top), scales them down and saves them as base64 (SHW-41).

use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub type ImageId = u32;

/// FX-86: the longest side an image keeps.
pub const MAX_SIDE: u16 = 256;

/// An image of the show. The pixels are shared, so the undo snapshots do not copy them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Image {
    pub id: ImageId,
    pub name: String,
    pub width: u16,
    pub height: u16,
    #[serde(serialize_with = "pixels_out")]
    pub pixels: Arc<[u8]>,
}

fn pixels_out<S: serde::Serializer>(p: &Arc<[u8]>, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&base64_encode(p))
}

/// The saved form; `Image` is only made from one that is sound (FX-89).
#[derive(Deserialize)]
struct Saved {
    id: ImageId,
    name: String,
    width: u16,
    height: u16,
    pixels: String,
}

impl<'de> Deserialize<'de> for Image {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let s = Saved::deserialize(deserializer)?;
        let pixels = base64_decode(&s.pixels).ok_or_else(|| D::Error::custom("bad base64"))?;
        let sides = 1..=MAX_SIDE;
        if !sides.contains(&s.width) || !sides.contains(&s.height) {
            return Err(D::Error::custom("a side is 0 or over 256"));
        }
        if pixels.len() != usize::from(s.width) * usize::from(s.height) * 3 {
            return Err(D::Error::custom("the pixel count does not fit the size"));
        }
        Ok(Image {
            id: s.id,
            name: s.name,
            width: s.width,
            height: s.height,
            pixels: pixels.into(),
        })
    }
}

impl Image {
    /// The pixel at (x, y) as bytes; `None` outside the image.
    pub fn at(&self, x: usize, y: usize) -> Option<[u8; 3]> {
        if x >= usize::from(self.width) || y >= usize::from(self.height) {
            return None;
        }
        let i = (y * usize::from(self.width) + x) * 3;
        Some([
            *self.pixels.get(i)?,
            *self.pixels.get(i + 1)?,
            *self.pixels.get(i + 2)?,
        ])
    }
}

/// FX-86: scale RGB pixels down so the longer side is at most `max_side`, keeping the aspect
/// (rounded, at least 1), each target pixel the average of the source pixels it covers. Never
/// up. `None` for a zero side or a pixel count that does not fit.
pub fn fit(width: u32, height: u32, rgb: &[u8], max_side: u32) -> Option<(u16, u16, Vec<u8>)> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgb.len() != w.checked_mul(h)?.checked_mul(3)? {
        return None;
    }
    let long = width.max(height);
    if long <= max_side {
        return Some((
            u16::try_from(width).ok()?,
            u16::try_from(height).ok()?,
            rgb.to_vec(),
        ));
    }
    let scale = f64::from(max_side) / f64::from(long);
    let side = |n: u32| ((f64::from(n) * scale).round() as u32).clamp(1, max_side);
    let (tw, th) = (side(width) as usize, side(height) as usize);
    let mut out = Vec::with_capacity(tw * th * 3);
    for ty in 0..th {
        let (y0, y1) = (ty * h / th, ((ty + 1) * h / th).max(ty * h / th + 1).min(h));
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w / tw).max(tx * w / tw + 1).min(w));
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            for c in 0..3 {
                let mut sum = 0u32;
                for y in y0..y1 {
                    for x in x0..x1 {
                        sum += u32::from(*rgb.get((y * w + x) * 3 + c)?);
                    }
                }
                out.push(((sum + n / 2) / n) as u8);
            }
        }
    }
    Some((u16::try_from(tw).ok()?, u16::try_from(th).ok()?, out))
}

const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (b(0) << 16) | (b(1) << 8) | b(2);
        for k in 0..4 {
            if k <= chunk.len() {
                let i = ((n >> (18 - 6 * k)) & 63) as usize;
                out.push(TABLE.get(i).copied().map_or('=', char::from));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Standard base64 with padding; `None` for anything else.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (n, quad) in bytes.chunks(4).enumerate() {
        let last = (n + 1) * 4 == bytes.len();
        let pad = quad.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 || (pad > 0 && !last) {
            return None;
        }
        let mut bits = 0u32;
        for &c in quad.iter().take(4 - pad) {
            let v = TABLE.iter().position(|&t| t == c)?;
            bits = (bits << 6) | v as u32;
        }
        bits <<= 6 * pad as u32;
        for k in 0..3 - pad {
            out.push((bits >> (16 - 8 * k)) as u8);
        }
    }
    Some(out)
}
