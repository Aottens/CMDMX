//! FX-89 (P2-10): a `Map` entry allocates nothing per tick (ENG-13, FX-13). A counting allocator
//! (per thread, so parallel tests do not mix) compares the steady-state ticks of two engines that
//! differ only in the look on RGB pars 251–254 placed in a row: `Rainbow`, or `Plasma` (a `Noise`
//! map); each in the programmer and, `played`, also on playback 1.1.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::effect::EffectApply;
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::{Fixture, PlaceEdit};
use cmdmx_core::playback::PlaybackRecord;
use cmdmx_core::profile::Profile;
use common::{church, select};

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const RGB_PAR: &str = r#"{ "manufacturer": "T", "model": "RGB Par", "source": "channel-list", "modes": [ {
  "name": "4ch", "footprint": 4,
  "colour": { "system": "RGB", "components": [ { "channel": 2 }, { "channel": 3 }, { "channel": 4 } ] },
  "attributes": [ { "name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1 } ] } ] }"#;

fn engine(look: &str, played: bool) -> Engine {
    let mut e = church();
    e.add_profile("rgb", Profile::from_json(RGB_PAR).unwrap())
        .unwrap();
    let pars: Vec<u32> = (251..=254).collect();
    for (n, &id) in pars.iter().enumerate() {
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id,
            number: 0,
            name: String::new(),
            handle: None,
            profile: "rgb".into(),
            mode: None,
            universe: 1,
            address: 41 + 4 * u16::try_from(n).unwrap(),
        })
        .unwrap();
        let edit = PlaceEdit {
            x: Some(n as f32),
            ..Default::default()
        };
        e.patch_place(&[id], &edit).unwrap();
    }
    let apply = |e: &mut Engine| {
        select(e, &pars);
        e.effect_apply(&EffectApply::Look(look.into())).unwrap();
    };
    if played {
        apply(&mut e);
        let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        e.clear();
        e.clear();
        e.set_fader(pb, 1.0, 0.0).unwrap();
    }
    apply(&mut e);
    e
}

/// Allocations of ticks 41..=80 after 40 to settle.
fn steady(e: &mut Engine) -> u64 {
    for i in 0..40 {
        e.tick(f64::from(i) * 0.025);
    }
    let before = ALLOCS.with(Cell::get);
    for i in 40..80 {
        e.tick(f64::from(i) * 0.025);
    }
    ALLOCS.with(Cell::get) - before
}

#[test]
fn fx_89_a_map_allocates_nothing_per_tick() {
    for played in [false, true] {
        let (mut plain, mut map) = (engine("Rainbow", played), engine("Plasma", played));
        let (p, m) = (steady(&mut plain), steady(&mut map));
        assert_eq!(
            m, p,
            "played {played}: a map {m} allocations in 40 ticks, Rainbow {p}"
        );
    }
}
