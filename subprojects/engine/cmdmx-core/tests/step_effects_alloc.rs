//! FX-74 (P2-08): a step entry allocates nothing per tick (ENG-13, FX-13). A counting allocator
//! (per thread, so parallel tests do not mix) compares the steady-state ticks of two engines that
//! differ only in the programmer entry on pars 201–208: a Dimmer wave, or a `Steps` entry with
//! eight steps (uneven times, fades and curves, one from a palette) played relative.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::effect::{EffectApply, EffectSet, Entry};
use cmdmx_core::engine::Engine;
use cmdmx_core::palette::{Palette, Window};
use cmdmx_core::programmer::Item;
use common::{church, select};
use serde_json::json;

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

fn palette(id: u32, number: u32) -> Palette {
    Palette {
        id,
        number,
        window: Window::Beams,
        handle: u16::try_from(number).unwrap(),
        legend: String::new(),
        icon: None,
        global: Default::default(),
        shared: Default::default(),
        shared_cells: Default::default(),
        fixtures: Default::default(),
        effects: Vec::new(),
    }
}

/// Pars 201–208 at Dimmer 50 % with a Dimmer wave (`steps` false) or a step entry, spread 360°.
fn engine(steps: bool) -> Engine {
    let mut e = church();
    let pars: Vec<u32> = (201..=208).collect();
    for &f in &pars {
        e.set_programmer_value(f, "Dimmer", 0.5).unwrap();
    }
    let mut levels = palette(101, 1);
    for &f in &pars {
        levels
            .fixtures
            .entry(Item::fixture(f))
            .or_default()
            .insert("Dimmer".into(), (f as f32 / 1000.0).into());
    }
    e.add_palette(levels).unwrap();
    let eases = ["Linear", "Smooth", "In", "Out"];
    let list: Vec<serde_json::Value> = (0..8)
        .map(|k| {
            let value = if k == 3 {
                json!({"palette": 101, "value": 0.2})
            } else {
                json!(k as f32 / 8.0)
            };
            json!({"time": 1 + k % 4, "fade": 0.25 * (k % 5) as f32, "ease": eases[k % 4],
                   "values": {"Dimmer": value}})
        })
        .collect();
    let entry: Entry = serde_json::from_value(json!({
        "shape": "Steps", "attributes": ["Dimmer"],
        "params": {"size": 0.5, "bpm": 90.0, "spread": 360.0, "mode": "Relative"},
        "steps": list,
    }))
    .unwrap();
    let mut fx = palette(102, 2);
    fx.effects.push(entry);
    e.add_palette(fx).unwrap();
    select(&mut e, &pars);
    if steps {
        e.effect_apply(&EffectApply::Palette(2)).unwrap();
    } else {
        e.effect_apply(&EffectApply::Look("Dimmer wave".into()))
            .unwrap();
    }
    e.effect_set(EffectSet::Size(0.5)).unwrap();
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
fn fx_74_a_step_entry_allocates_nothing_per_tick() {
    let mut wave = engine(false);
    let mut steps = engine(true);
    let (w, s) = (steady(&mut wave), steady(&mut steps));
    assert_eq!(s, w, "steps: {s} allocations in 40 ticks, wave: {w}");
}
