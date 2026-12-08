//! FX-80 (P2-09): spreads allocate nothing per tick (ENG-13, FX-13). A counting allocator (per
//! thread, so parallel tests do not mix) compares the steady-state ticks of two engines that differ
//! only in the Dimmer wave on pars 201–208: plain, or with `size_to`, `speed_to` (a clock per
//! member, FX-77) and beats from the spread; and a playback running the same.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use cmdmx_core::effect::{Beats, EffectApply, EffectSet};
use cmdmx_core::engine::Engine;
use cmdmx_core::playback::PlaybackRecord;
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

/// Pars 201–208 with a Dimmer wave in the programmer (and, `played`, the same on playback 1.1),
/// with spreads (`spread`) or without.
fn engine(spread: bool, played: bool) -> Engine {
    let mut e = church();
    let pars: Vec<u32> = (201..=208).collect();
    let wave = |e: &mut Engine| {
        select(e, &pars);
        e.effect_apply(&EffectApply::Look("Dimmer wave".into()))
            .unwrap();
        if spread {
            for set in [
                EffectSet::SizeTo(0.5),
                EffectSet::SpeedTo(2.0),
                EffectSet::Beats(Beats::Spread),
            ] {
                e.effect_set(set).unwrap();
            }
        }
    };
    if played {
        wave(&mut e);
        let pb = e.record_playback(&PlaybackRecord::at(1, 1)).unwrap();
        e.clear();
        e.clear();
        e.set_fader(pb, 1.0, 0.0).unwrap();
    }
    wave(&mut e);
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
fn fx_80_spreads_allocate_nothing_per_tick() {
    for played in [false, true] {
        let (mut plain, mut spread) = (engine(false, played), engine(true, played));
        let (p, s) = (steady(&mut plain), steady(&mut spread));
        assert_eq!(
            s, p,
            "played {played}: spreads {s} allocations in 40 ticks, plain {p}"
        );
    }
}
