#![allow(clippy::all, clippy::unwrap_used, clippy::indexing_slicing, clippy::panic, clippy::expect_used)]
mod common;
use cmdmx_core::playback::{Cue, CueNumber, Kind, Playback, Priority, Values};
use common::dmx;

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

#[test]
fn tmp_random() {
    for count in [2u32, 3] {
        let (mut shows, mut steps, mut by, mut worst) = (0, [0u32; 3], [0u32; 3], (0i32, String::new()));
        for seed in 0..20000u64 {
            let mut r = Rng(seed * 7919 + u64::from(count));
            let mut e = common::church();
            let mut events = Vec::new();
            let mut text = String::new();
            for id in 1..=count {
                let prio = [Priority::Low, Priority::Normal, Priority::High, Priority::VeryHigh][r.next(4) as usize];
                let list = r.next(2) == 1;
                let level = [0.0, 0.3, 0.5, 0.8, 1.0][r.next(5) as usize];
                let (fi, rel) = (1.0 + r.next(4) as f32, 1.0 + r.next(4) as f32);
                let mut v = Values::new();
                v.entry(201u32.into()).or_default().insert("Dimmer".into(), (level as f32).into());
                let cue = |n: f64| Cue { number: CueNumber::new(n).unwrap(), fade_in: fi, ..Cue::new(v.clone()) };
                let cues = if list { vec![cue(1.0), cue(2.0)] } else { vec![cue(1.0)] };
                e.add_playback(Playback { priority: prio, kind: Kind::Cues, release_time: Some(rel), cues,
                    ..Playback::new(id, 1, id as u16, Values::new()) });
                let on = 4 + r.next(200);
                let off = on + 1 + r.next(240);
                events.push((on, id, true));
                events.push((off, id, false));
                text += &format!("\n  {id}: {prio:?} list={list} level={level} fade={fi} rel={rel} fire={:.3} release={:.3}", on as f64 * 0.025, off as f64 * 0.025);
            }
            let (mut last, mut any) = (0i32, false);
            for k in 0..700u64 {
                let t = k as f64 * 0.025;
                let mut kind = 2;
                for &(at, id, on) in &events {
                    if at == k {
                        if on { e.set_fader(id, 1.0, t).unwrap(); if kind == 2 { kind = 1; } }
                        else { let _ = e.release_playback(id, t); kind = 0; }
                    }
                }
                e.tick(t);
                let got = i32::from(dmx(&e, 21));
                let d = (got - last).abs();
                // The tick after an action is where a fall or fade starts.
                if k > 0 && d > 16 {
                    steps[kind] += 1;
                    any = true;
                    if d > worst.0 { worst = (d, format!("seed {seed} t={t:.3} {last}->{got} kind={kind}{text}")); }
                }
                last = got;
            }
            if any { shows += 1; }
        }
        by[0] = steps[0];
        println!("{count} playbacks: {shows}/20000 shows with a step; steps at release {}, at fire {}, other {}", steps[0], steps[1], steps[2]);
        let _ = by;
        println!("worst {} DMX: {}", worst.0, worst.1);
    }
}
