//! ZON-15, IPC-72 (ZNB-03): `zone.preview`, the Composer's live pictures. Made on the daemon loop
//! between ticks (never inside `Engine::tick`) from `Engine::zone_preview` and `Engine::zone_look`,
//! per client and per zone, at most 10 per second, and only when a picture or a value changed.
//!
//! API (the tests below): `Previews::default()`, `set(client, reply, zone, on, &engine) ->
//! Result<(), String>` (an unknown zone is refused when turning on; off is always fine),
//! `send(&engine, now)` (a watcher whose connection is gone is dropped; a zone that is gone is
//! dropped silently), `len()` (the number of (client, zone) pairs).

use std::collections::BTreeMap;
use std::sync::mpsc::{SyncSender, TrySendError};

use cmdmx_core::engine::Engine;
use cmdmx_core::image::base64_encode;
use cmdmx_core::zone::{LayerLook, ZoneId};
use serde_json::{json, Value};

use crate::ipc::PROTOCOL;

/// The picture's side in pixels.
const SIDE: usize = 64;
/// At most 10 messages a second per (client, zone).
const EVERY: f64 = 0.1;

/// What was sent last: the pictures (composite first, then each layer) and the values.
struct Sent {
    images: Vec<Vec<u8>>,
    values: (f64, Vec<Value>),
}

struct Entry {
    reply: SyncSender<String>,
    last: Option<Sent>,
    next: f64,
}

/// ZON-15: who watches which zone.
#[derive(Default)]
pub struct Previews {
    by_watch: BTreeMap<(u64, ZoneId), Entry>,
}

/// Four decimals, so float noise neither resends nor breaks a compare with `json!(1.0)`.
fn r(x: f32) -> f64 {
    (f64::from(x) * 1e4).round() / 1e4 + 0.0
}

fn layer_values(l: &LayerLook) -> Value {
    json!({
        "opacity": r(l.opacity), "content": l.content,
        "offset": [r(l.offset[0]), r(l.offset[1])], "scale": r(l.scale),
        "rotation": r(l.rotation),
        "tint": {"r": r(l.tint.r), "g": r(l.tint.g), "b": r(l.tint.b)},
        "speed": r(l.speed), "brightness": r(l.brightness),
    })
}

impl Previews {
    /// Turn `client`'s preview of `zone` on or off. An unknown zone is refused when turning on.
    pub fn set(
        &mut self,
        client: u64,
        reply: SyncSender<String>,
        zone: ZoneId,
        on: bool,
        engine: &Engine,
    ) -> Result<(), String> {
        if !on {
            self.by_watch.remove(&(client, zone));
            return Ok(());
        }
        if engine.zone(zone).is_none() {
            return Err(format!("Unknown zone {zone}"));
        }
        self.by_watch.insert(
            (client, zone),
            Entry {
                reply,
                last: None,
                next: f64::NEG_INFINITY,
            },
        );
        Ok(())
    }

    /// Send each watcher what changed since its last message, at most every [`EVERY`]. A zone
    /// that is gone or a connection that is gone drops the watch.
    /// ponytail: every look makes the pictures to compare them, ~5 ms for 8 noise layers
    /// (`zon_11_preview_cost_8_layers`), so ~5 % of the loop per watched zone. Upgrade: a dirty
    /// flag from the core, or fewer pixels for a zone nobody shows large.
    pub fn send(&mut self, engine: &Engine, now: f64) {
        self.by_watch.retain(|&(_, zone), w| {
            if now < w.next - 1e-9 {
                return true;
            }
            // At most one look per EVERY, sent or not: the pictures are only made then.
            w.next = now + EVERY;
            let Some(look) = engine.zone_look(zone) else {
                return false;
            };
            let mut images = Vec::with_capacity(look.layers.len() + 1);
            for layer in std::iter::once(None).chain((0..look.layers.len()).map(Some)) {
                let mut buf = Vec::new();
                if !engine.zone_preview(zone, layer, SIDE, &mut buf) {
                    return false;
                }
                images.push(buf);
            }
            let values = (
                r(look.intensity),
                look.layers.iter().map(layer_values).collect::<Vec<_>>(),
            );
            if w.last
                .as_ref()
                .is_some_and(|l| l.images == images && l.values == values)
            {
                return true;
            }
            let mut it = images.iter().map(|b| base64_encode(b));
            let composite = it.next().unwrap_or_default();
            let layers: Vec<Value> = it
                .zip(&values.1)
                .map(|(image, v)| {
                    let mut v = v.clone();
                    if let Some(o) = v.as_object_mut() {
                        o.insert("image".into(), Value::String(image));
                    }
                    v
                })
                .collect();
            let msg = json!({
                "v": PROTOCOL, "type": "zone_preview", "zone": zone, "size": SIDE,
                "intensity": values.0, "composite": composite, "layers": layers,
            })
            .to_string();
            match w.reply.try_send(msg) {
                Ok(()) => {
                    w.last = Some(Sent { images, values });
                    true
                }
                // A slow client keeps its place and gets the whole change at the next look.
                Err(TrySendError::Full(_)) => true,
                Err(TrySendError::Disconnected(_)) => false,
            }
        });
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.by_watch.len()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod tests {
    use super::*;
    use cmdmx_core::colour::TargetColour;
    use cmdmx_core::engine::{Engine, Settings};
    use cmdmx_core::zone::{Content, LayerSet, Rect, ZoneSet};
    use serde_json::{json, Value};
    use std::sync::mpsc::{sync_channel, Receiver};

    fn drain(rx: &Receiver<String>) -> Vec<Value> {
        rx.try_iter()
            .map(|s| serde_json::from_str(&s).unwrap())
            .collect()
    }

    fn unbase64(s: &str) -> Vec<u8> {
        let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let (mut bits, mut n, mut out) = (0u32, 0, Vec::new());
        for c in s.bytes().filter(|&c| c != b'=') {
            bits = (bits << 6) | table.iter().position(|&t| t == c).unwrap() as u32;
            n += 6;
            if n >= 8 {
                n -= 8;
                out.push((bits >> n) as u8);
            }
        }
        out
    }

    const RED: TargetColour = TargetColour {
        r: 1.0,
        g: 0.0,
        b: 0.0,
    };

    /// One zone with a solid red layer, ticked once.
    fn engine() -> (Engine, u32) {
        let mut e = Engine::new(Settings::default());
        let rect = Rect {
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
            Content::Solid {
                colour: RED,
                palette: None,
            },
            None,
        )
        .unwrap();
        e.tick(0.0);
        (e, z)
    }

    #[test]
    fn ipc_72_a_preview_sends_the_composite_each_layer_and_the_values() {
        let (e, z) = engine();
        let mut p = Previews::default();
        let (tx, rx) = sync_channel(16);
        p.set(1, tx, z, true, &e).unwrap();
        p.send(&e, 0.0);
        let m = drain(&rx);
        assert_eq!(m.len(), 1);
        let m = &m[0];
        assert_eq!(m["v"], 1);
        assert_eq!(m["type"], "zone_preview");
        assert_eq!(m["zone"], z);
        assert_eq!(m["size"], 64);
        assert_eq!(m["intensity"], json!(0.0));
        let composite = unbase64(m["composite"].as_str().unwrap());
        assert_eq!(composite.len(), 64 * 64 * 4);
        assert_eq!(&composite[..4], &[255, 0, 0, 255]);
        let layers = m["layers"].as_array().unwrap();
        assert_eq!(layers.len(), 1);
        assert_eq!(
            unbase64(layers[0]["image"].as_str().unwrap()).len(),
            64 * 64 * 4
        );
        assert_eq!(layers[0]["opacity"], json!(1.0));
        assert_eq!(layers[0]["content"], 0);
        assert_eq!(layers[0]["offset"], json!([0.0, 0.0]));
        assert_eq!(layers[0]["scale"], json!(1.0));
        assert_eq!(layers[0]["tint"], json!({"r":1.0,"g":1.0,"b":1.0}));
    }

    #[test]
    fn ipc_72_previews_only_when_something_changed_and_at_most_10_a_second() {
        let (mut e, z) = engine();
        let mut p = Previews::default();
        let (tx, rx) = sync_channel(16);
        p.set(1, tx, z, true, &e).unwrap();
        p.send(&e, 0.0);
        assert_eq!(drain(&rx).len(), 1);
        e.tick(0.2);
        p.send(&e, 0.2);
        assert!(drain(&rx).is_empty(), "a still picture is sent once");
        e.zone_layer_set(z, 0, LayerSet::Opacity(0.5)).unwrap();
        e.tick(0.25);
        p.send(&e, 0.25);
        assert!(drain(&rx).is_empty(), "less than 0.1 s after the last look");
        p.send(&e, 0.3);
        let m = drain(&rx);
        assert_eq!(m.len(), 1, "a value changed");
        assert_eq!(m[0]["layers"][0]["opacity"], json!(0.5));
        e.zone_set(z, &[ZoneSet::Intensity(1.0)]).unwrap();
        e.tick(0.35);
        p.send(&e, 0.35);
        assert!(drain(&rx).is_empty(), "less than 0.1 s after the last");
        p.send(&e, 0.4);
        assert_eq!(drain(&rx)[0]["intensity"], json!(1.0));
    }

    #[test]
    fn ipc_72_preview_off_an_unknown_zone_a_gone_client_and_a_deleted_zone() {
        let (mut e, z) = engine();
        let mut p = Previews::default();
        let (tx, rx) = sync_channel(16);
        assert!(p.set(1, tx.clone(), z + 9, true, &e).is_err());
        assert_eq!(p.len(), 0);
        p.set(1, tx.clone(), z, true, &e).unwrap();
        let y = e
            .zone_create(
                "Back",
                Rect {
                    x: 0.0,
                    y: 3.0,
                    z: 0.0,
                    w: 2.0,
                    h: 1.0,
                    rot: 0.0,
                },
            )
            .unwrap();
        e.tick(0.0);
        p.set(1, tx.clone(), y, true, &e).unwrap();
        assert_eq!(p.len(), 2, "a client may watch several zones");
        p.send(&e, 0.0);
        assert_eq!(drain(&rx).len(), 2);
        p.set(1, tx.clone(), y, false, &e).unwrap();
        assert_eq!(p.len(), 1);
        e.zone_delete(z).unwrap();
        e.tick(0.5);
        p.send(&e, 0.5);
        assert_eq!(p.len(), 0, "a deleted zone is dropped");
        assert!(drain(&rx).is_empty());
        let (tx2, rx2) = sync_channel(16);
        p.set(2, tx2, y, true, &e).unwrap();
        drop(rx2);
        p.send(&e, 1.0);
        assert_eq!(p.len(), 0, "a gone connection is dropped");
        drop(tx);
    }

    /// ZON-11: what one preview message costs for 8 Generator Noise layers (run in release:
    /// `cargo test -p cmdmx-daemon --release zon_11_preview_cost_8_layers -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn zon_11_preview_cost_8_layers() {
        use cmdmx_core::effect::{Map, MapSource};
        let mut e = Engine::new(Settings::default());
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            z: 0.0,
            w: 4.0,
            h: 3.0,
            rot: 0.0,
        };
        let z = e.zone_create("Stage", rect).unwrap();
        for _ in 0..8 {
            let c = Content::Generator {
                source: MapSource::Noise,
                map: Map::default(),
                colours: vec![RED, TargetColour::WHITE],
                crossfade: 1.0,
            };
            e.zone_layer_add(z, c, None).unwrap();
        }
        e.tick(0.0);
        let mut p = Previews::default();
        let (tx, rx) = sync_channel(4);
        p.set(1, tx, z, true, &e).unwrap();
        let n = 50;
        let t = std::time::Instant::now();
        for i in 0..n {
            // A moving picture: every send makes and encodes all nine pictures.
            e.tick(f64::from(i) * 0.2);
            p.send(&e, f64::from(i) * 0.2);
            drop(drain(&rx));
        }
        println!(
            "preview of 8 Noise layers: {:?} per message",
            t.elapsed() / n
        );
    }
}
