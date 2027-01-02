//! FX-67 (P2-07): the stack allocates nothing per tick (ENG-13). A counting allocator (per thread,
//! so parallel tests do not mix) compares the steady-state ticks of two engines that differ only in
//! whether the programmer's Tilt wave is stacked on the playback's Circle: the walk down and back
//! up the sources must not add a single allocation.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::effect::{EffectApply, EffectSet, Stack};
use cmdmx_core::engine::Engine;
use cmdmx_core::patch::Fixture;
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

const SPOT: &str = r#"{ "manufacturer": "T", "model": "Spot", "source": "channel-list", "modes": [ {
  "name": "2ch", "footprint": 2, "pan_degrees": 540, "tilt_degrees": 270,
  "attributes": [
    { "name": "Pan", "group": "P", "kind": "Ltp", "channel": 1 },
    { "name": "Tilt", "group": "P", "kind": "Ltp", "channel": 2 } ] } ] }"#;

/// Eight spots on a playback Circle, the programmer's Tilt wave on them stacked `stack`.
fn engine(stack: Stack) -> Engine {
    let mut e = church();
    e.add_profile("spot", Profile::from_json(SPOT).unwrap())
        .unwrap();
    for n in 0..8u16 {
        e.patch(Fixture {
            parked: false,
            behaviour: Default::default(),
            swap_pan_tilt: false,
            ignore_masters: false,
            frozen_cells: Default::default(),
            place: None,
            uuid: None,
            id: 400 + u32::from(n),
            number: 0,
            name: String::new(),
            handle: None,
            profile: "spot".into(),
            mode: None,
            universe: 1,
            address: 49 + 2 * n,
        })
        .unwrap();
    }
    let spots: Vec<u32> = (400..408).collect();
    select(&mut e, &spots);
    e.effect_apply(&EffectApply::Look("Circle".into())).unwrap();
    let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
    e.clear();
    e.clear();
    e.set_fader(pb, 1.0, 0.0).unwrap();
    select(&mut e, &spots);
    e.effect_apply_stacked(&EffectApply::Look("Tilt wave".into()), stack)
        .unwrap();
    e.effect_set(EffectSet::Size(0.1)).unwrap();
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
fn fx_67_the_stack_allocates_nothing_per_tick() {
    let mut replace = engine(Stack::Replace);
    let mut add = engine(Stack::Add);
    let (r, a) = (steady(&mut replace), steady(&mut add));
    assert_eq!(a, r, "stacked: {a} allocations in 40 ticks, replaced: {r}");
}
