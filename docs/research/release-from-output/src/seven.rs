//! The seven situations of the try-out sheet (`letting-go-tryout.md`), on the engine of the checkout and on the simple design.
//! Times in s from the first letting go, light in %.
use crate::designs::{simple, Fault};
use crate::model::{Fx, Item, Look, PROG};
use crate::{on_engine, Act, Show, TICK};

const PAR: Item = (201, 0);
const BAR: Item = (901, 0);
const CELL1: Item = (901, 1);
const CELL2: Item = (901, 2);
const NORMAL: u8 = 1;
const HIGH: u8 = 2;

fn look(prio: u8, values: &[(Item, f64)], fade_in: f64, release: f64) -> Look {
    Look {
        prio,
        values: values.to_vec(),
        fx: None,
        fade_in,
        release,
    }
}

/// `zero`: the moment the times are counted from.
fn play(
    title: &str,
    lights: &[usize],
    looks: Vec<Look>,
    acts: &[(f64, Act)],
    zero: f64,
    at: &[f64],
) {
    let tick = |t: f64| (t / TICK).round() as i32;
    let show = Show {
        looks,
        acts: acts.iter().map(|a| (tick(a.0), a.1)).collect(),
        ticks: tick(zero + at[at.len() - 1]) + 2,
    };
    println!(
        "{title}\n  {:30}{}",
        "s",
        at.iter().map(|t| format!("{t:6}")).collect::<String>()
    );
    let names = ["par", "bar cell 1", "bar cell 2"];
    for (name, out) in [
        ("engine of this checkout", on_engine(&show)),
        ("simple", simple(&show, Fault::None, false)),
    ] {
        for &l in lights {
            let cells: String = at
                .iter()
                .map(|&t| format!("{:6.0}", out[tick(zero + t) as usize][l] / 2.55))
                .collect();
            println!("  {:30}{cells}", format!("{name}, {}", names[l]));
        }
    }
}

pub fn all() {
    use Act::*;
    let basis = || look(NORMAL, &[(PAR, 0.4)], 0.0, 2.0);
    let vol = || look(NORMAL, &[(PAR, 1.0)], 0.0, 10.0);
    let fel = || look(NORMAL, &[(PAR, 1.0)], 4.0, 10.0);
    let zacht = || look(HIGH, &[(PAR, 0.2)], 2.0, 10.0);
    let donker = || look(HIGH, &[(PAR, 0.0)], 0.0, 10.0);
    let hand = |item: Item, v: f64| look(PROG, &[(item, v)], 0.0, 0.0);
    let golf = |values: &[(Item, f64)]| Look {
        fx: Some((PAR, Fx::Dip(1.0, 12.0))),
        ..look(NORMAL, values, 0.0, 10.0)
    };
    let secs: Vec<f64> = (0..=12).map(f64::from).collect();
    play(
        "1a Vol (10 s) let go over Basis",
        &[0],
        vec![basis(), vol()],
        &[(0.0, Up(0)), (0.0, Up(1)), (1.0, Release(1))],
        1.0,
        &secs,
    );
    play(
        "1b Zacht (High, 20 %) let go over Basis",
        &[0],
        vec![basis(), zacht()],
        &[(0.0, Up(0)), (0.0, Up(1)), (3.0, Release(1))],
        3.0,
        &secs,
    );
    let mut pull: Vec<(f64, Act)> = vec![(0.0, Up(0)), (0.0, Up(1))];
    for j in 1..=200 {
        let f = 1.0 - f64::from(j) / 200.0;
        pull.push((
            3.0 + f64::from(j) * TICK,
            if j == 200 { Kill(1) } else { Fader(1, f) },
        ));
    }
    play(
        "1c the fader of Zacht pulled to 0 in 5 s",
        &[0],
        vec![basis(), zacht()],
        &pull,
        3.0,
        &[0.0, 1.0, 2.0, 2.5, 3.0, 4.0, 4.9, 5.0, 5.1, 6.0],
    );
    play(
        "2a Vol let go, 5 s later Basis (2 s)",
        &[0],
        vec![basis(), vol()],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(1)),
            (6.0, Release(0)),
        ],
        1.0,
        &secs,
    );
    play(
        "2b Zacht let go, 5 s later Basis (2 s)",
        &[0],
        vec![basis(), zacht()],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (3.0, Release(1)),
            (8.0, Release(0)),
        ],
        3.0,
        &[
            0.0, 2.0, 4.0, 5.0, 5.5, 6.0, 6.5, 7.0, 8.0, 9.0, 9.9, 10.0, 10.1, 11.0,
        ],
    );
    let third = |title: &str, other: Look| {
        play(
            title,
            &[0],
            vec![vol(), other],
            &[(0.0, Up(0)), (1.0, Release(0)), (4.0, Up(1))],
            1.0,
            &[0.0, 2.0, 2.9, 3.0, 3.1, 3.5, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0],
        );
    };
    third("3a Vol let go, at 3 s Fel comes in (Normal, in 4 s)", fel());
    third(
        "3a' the same with Fel at High",
        Look {
            prio: HIGH,
            ..fel()
        },
    );
    third("3b at 3 s Zacht comes in (High, 20 %, in 2 s)", zacht());
    third("3c at 3 s Donker comes in (High, 0 %, at once)", donker());
    play(
        "4 Vol let go, at 3 s the hand takes the lamp at 10 %, at 6.5 s Clear in a tick",
        &[0],
        vec![vol(), hand(PAR, 0.1)],
        &[
            (0.0, Up(0)),
            (1.0, Release(0)),
            (4.0, Touch(1)),
            (7.5, Clear(TICK)),
        ],
        1.0,
        &[0.0, 2.9, 3.0, 5.0, 6.4, 6.6, 7.0, 8.0, 10.0],
    );
    for (title, v) in [
        ("5a Basis, hand at 100 %", 1.0),
        ("5a Basis, hand at 0 %", 0.0),
    ] {
        play(
            &format!("{title}, Clear over 10 s"),
            &[0],
            vec![basis(), hand(PAR, v)],
            &[(0.0, Up(0)), (0.5, Touch(1)), (1.0, Clear(10.0))],
            1.0,
            &[0.0, 2.5, 5.0, 7.5, 10.0, 11.0],
        );
    }
    play(
        "5b Basis, Blind, hand at 100 %, Clear over 10 s in Blind, Blind off at 12 s",
        &[0],
        vec![basis(), hand(PAR, 1.0)],
        &[
            (0.0, Up(0)),
            (0.4, Blind),
            (0.5, Touch(1)),
            (1.0, Clear(10.0)),
            (13.0, Leave(0.0)),
        ],
        1.0,
        &[0.0, 5.0, 10.0, 11.9, 12.1],
    );
    play(
        "5c Basis, hand at 100 %, Clear over 10 s, Blind on at 3 s, off at 12 s",
        &[0],
        vec![basis(), hand(PAR, 1.0)],
        &[
            (0.0, Up(0)),
            (0.5, Touch(1)),
            (1.0, Clear(10.0)),
            (4.0, Blind),
            (13.0, Leave(0.0)),
        ],
        1.0,
        &[0.0, 2.9, 3.1, 5.0, 7.5, 10.0, 11.9, 12.1],
    );
    let wave: Vec<f64> = (0..=24).map(|j| f64::from(j) * 0.5).collect();
    play(
        "6a Basis and Golf (a dip, 5 s a wave), Golf let go over 10 s",
        &[0],
        vec![basis(), golf(&[])],
        &[(0.0, Up(0)), (0.0, Up(1)), (5.0, Release(1))],
        5.0,
        &wave,
    );
    play(
        "6b Basis and Vol+Golf, let go at the bottom of the wave",
        &[0],
        vec![basis(), golf(&[(PAR, 1.0)])],
        &[(0.0, Up(0)), (0.0, Up(1)), (5.0, Release(1))],
        5.0,
        &wave,
    );
    // Not on the sheet: the owner's choice of 2026-12-30, two looks of different priority let go together.
    for (title, upper, lower) in [
        (
            "8a Donker (High, 0 %) over Vol, let go together, 10 s both",
            10.0,
            10.0,
        ),
        ("8b the same, Donker at once and Vol over 5 s", 0.0, 5.0),
    ] {
        play(
            title,
            &[0],
            vec![
                look(NORMAL, &[(PAR, 1.0)], 0.0, lower),
                look(HIGH, &[(PAR, 0.0)], 0.0, upper),
            ],
            &[
                (0.0, Up(0)),
                (0.0, Up(1)),
                (1.0, Release(0)),
                (1.0, Release(1)),
            ],
            1.0,
            &[0.0, 0.1, 1.0, 2.5, 4.0, 5.0, 7.5, 10.0],
        );
    }
    let bar = || look(NORMAL, &[(BAR, 1.0), (CELL1, 0.2)], 0.0, 10.0);
    play(
        "7b a bar with one dimmer, cell 1 at 20 %, let go over 10 s",
        &[1, 2],
        vec![bar()],
        &[(0.0, Up(0)), (1.0, Release(0))],
        1.0,
        &secs,
    );
    play(
        "7c the same, at 3 s the hand takes cell 2 at 50 %",
        &[1, 2],
        vec![bar(), hand(CELL2, 0.5)],
        &[(0.0, Up(0)), (1.0, Release(0)), (4.0, Touch(1))],
        1.0,
        &secs,
    );
}
