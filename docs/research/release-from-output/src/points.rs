//! The hard points as small shows, on the model and on the engine. Times in s, light in %.
use crate::*;

const PAR: Item = (201, 0);
const BARS: Item = (901, 0);
const CELL: Item = (901, 1);
const LOW: u8 = 0;
const NORMAL: u8 = 1;
const HIGH: u8 = 2;
const VERY: u8 = 4;

fn look(prio: u8, item: Item, level: f64, fade_in: f64, release: f64) -> Look {
    Look {
        prio,
        values: vec![(item, level)],
        fx: None,
        fade_in,
        release,
    }
}
fn dip(size: f64, bpm: f64, release: f64) -> Look {
    Look {
        prio: NORMAL,
        values: vec![],
        fx: Some((PAR, Fx::Dip(size, bpm))),
        fade_in: 0.0,
        release,
    }
}

fn play(title: &str, light: usize, looks: Vec<Look>, acts: &[(f64, Act)], at: &[f64], bar: bool) {
    let tick = |t: f64| (t / TICK).round() as i32;
    let show = Show {
        looks,
        acts: acts.iter().map(|a| (tick(a.0), a.1)).collect(),
        ticks: tick(at[at.len() - 1]) + 1,
    };
    let row = |name: &str, out: &[[f64; 7]]| {
        let cells: String = at
            .iter()
            .map(|&t| format!("{:6.0}", out[tick(t) as usize][light] / 2.55))
            .collect();
        println!("  {name:27}{cells}");
    };
    println!(
        "{title}\n  {:27}{}",
        "s",
        at.iter().map(|t| format!("{t:6}")).collect::<String>()
    );
    row("engine of this branch", &on_engine(&show));
    row(
        "simple (letting-go-simple)",
        &crate::designs::simple(&show, crate::designs::Fault::None, true),
    );
    row(
        "model, the bare rule",
        &on_model(&show, PLAIN, false, false).out,
    );
    row(
        "model, comes in over",
        &on_model(&show, OVER, false, false).out,
    );
    if bar {
        row("model, bar too", &on_model(&show, FULL, false, false).out);
    }
    row(
        "model, last sets time",
        &on_model(
            &show,
            Rules {
                time: Time::Last,
                ..OVER
            },
            false,
            false,
        )
        .out,
    );
}

pub fn all() {
    use Act::*;
    let full = |release| look(NORMAL, PAR, 1.0, 0.0, release);
    play(
        "1a full (4 s) let go at 1, 50 % (1 s) at 2",
        0,
        vec![full(4.0), look(NORMAL, PAR, 0.5, 0.0, 1.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(0)),
            (2.0, Release(1)),
        ],
        &[0.9, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0],
        false,
    );
    play(
        "1b full (10 s) let go at 1, 10 % (0 s) at 2",
        0,
        vec![full(10.0), look(NORMAL, PAR, 0.1, 0.0, 0.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(0)),
            (2.0, Release(1)),
        ],
        &[0.9, 1.975, 2.0, 3.0, 6.0, 11.0],
        false,
    );
    play(
        "1c High 20 % (10 s) let go at 1, the full Normal look below it (1 s) at 6",
        0,
        vec![full(1.0), look(HIGH, PAR, 0.2, 0.0, 10.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(1)),
            (6.0, Release(0)),
        ],
        &[0.9, 3.0, 5.975, 6.5, 7.0, 9.0, 11.0],
        false,
    );
    play(
        "1d High 30 % (0 s) and full Normal (5 s) let go together",
        0,
        vec![full(5.0), look(HIGH, PAR, 0.3, 0.0, 0.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(0)),
            (1.0, Release(1)),
        ],
        &[0.9, 1.0, 1.5, 3.0],
        false,
    );
    play(
        "2a full (5 s) let go at 1, a new Normal look at full at 3, fade 0",
        0,
        vec![full(5.0), full(2.0)],
        &[(0.0, Up(0)), (1.0, Release(0)), (3.0, Up(1))],
        &[0.9, 2.0, 2.975, 3.0, 4.0, 6.0],
        false,
    );
    play(
        "2b the same with a new look at 30 %",
        0,
        vec![full(5.0), look(NORMAL, PAR, 0.3, 0.0, 2.0)],
        &[(0.0, Up(0)), (1.0, Release(0)), (3.0, Up(1))],
        &[0.9, 2.0, 2.975, 3.0, 4.0, 6.0],
        false,
    );
    play(
        "2c the same with a dark High look, fade 0",
        0,
        vec![full(5.0), look(HIGH, PAR, 0.0, 0.0, 2.0)],
        &[(0.0, Up(0)), (1.0, Release(0)), (3.0, Up(1))],
        &[0.9, 2.0, 2.975, 3.0, 4.0, 6.0],
        false,
    );
    play(
        "2d a dark High look comes in over 1 s at 1, the full look (5 s) let go at 1.1",
        0,
        vec![full(5.0), look(HIGH, PAR, 0.0, 1.0, 2.0)],
        &[(0.0, Up(0)), (1.0, Up(1)), (1.1, Release(0))],
        &[0.9, 1.1, 1.5, 2.0, 3.0, 4.0, 6.0],
        false,
    );
    play(
        "2e High 20 % (10 s) let go at 1, a full Normal look at 2, fade 0",
        0,
        vec![look(HIGH, PAR, 0.2, 0.0, 10.0), full(2.0)],
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Up(1))],
        &[0.9, 1.975, 2.0, 4.0, 6.0, 11.0],
        false,
    );
    play("2f a dark High look stands with its fader down; the full look (5 s) let go at 1, that fader up at 2", 0,
        vec![full(5.0), look(HIGH, PAR, 0.0, 0.0, 2.0)],
        &[(0.0, Up(0)), (0.5, Up(1)), (0.525, Fader(1, 0.01)), (1.0, Release(0)), (2.0, Fader(1, 1.0))], &[0.9, 1.975, 2.0, 3.0, 4.0, 6.0], false);
    play(
        "3 50 % let go beside a look at full",
        0,
        vec![look(NORMAL, PAR, 0.5, 0.0, 4.0), full(4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (1.0, Release(0))],
        &[0.9, 1.0, 2.0, 5.0],
        false,
    );
    play("4a full High (4 s) let go at 1; the Normal look below, 50 %, has its fader pulled to 0 at 2", 0,
        vec![look(NORMAL, PAR, 0.5, 0.0, 2.0), look(HIGH, PAR, 1.0, 0.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (1.0, Release(1)), (2.0, Kill(0))], &[0.9, 1.5, 1.975, 2.0, 3.0, 5.0], false);
    play(
        "4b a dip of 50 % (4 s) let go at 1; the look at full below it cut by its fader at 2",
        0,
        vec![full(2.0), dip(0.5, 0.0, 4.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(1)),
            (2.0, Kill(0)),
        ],
        &[0.9, 1.5, 1.975, 2.0, 3.0, 5.0],
        false,
    );
    play("4c a dark High look (4 s) let go at 1 over a look with a dip of 80 % that runs on, 30 a minute", 0,
        vec![full(2.0), dip(0.8, 30.0, 4.0), look(HIGH, PAR, 0.0, 0.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (0.0, Up(2)), (1.0, Release(2))], &[0.9, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0], false);
    play(
        "5 a dark High look (4 s) let go at 1, the full look under it (4 s) at 2",
        0,
        vec![full(4.0), look(HIGH, PAR, 0.0, 0.0, 4.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.0, Release(1)),
            (2.0, Release(0)),
        ],
        &[0.9, 1.5, 2.0, 2.5, 3.0, 4.0, 6.0],
        false,
    );
    let bar = || {
        vec![
            look(NORMAL, BARS, 1.0, 0.0, 4.0),
            look(PROG, CELL, 1.0, 0.0, 2.0),
        ]
    };
    play(
        "6a the bar (4 s) let go at 1, the hand sets one cell to full at 2 (light of that cell)",
        1,
        bar(),
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Touch(1))],
        &[0.9, 1.5, 1.975, 2.0, 3.0, 5.0],
        true,
    );
    let mut half = bar();
    half[1].values[0].1 = 0.5;
    play(
        "6b the same, the cell to 50 %",
        1,
        half,
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Touch(1))],
        &[0.9, 1.5, 1.975, 2.0, 3.0, 5.0],
        true,
    );
    let mut dark = bar();
    dark[0].values.push((CELL, 0.0));
    play(
        "6c the same, the look had the cell at 0 % and the hand sets it to full",
        1,
        dark,
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Touch(1))],
        &[0.9, 1.5, 1.975, 2.0, 3.0, 5.0],
        true,
    );
    play(
        "6d a full Normal look (4 s) let go at 1, the hand sets the par to 0 % at 2",
        0,
        vec![full(4.0), look(PROG, PAR, 0.0, 0.0, 2.0)],
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Touch(1))],
        &[0.9, 1.975, 2.0, 3.0, 5.0],
        false,
    );
    play(
        "6e the same with a full Very High look",
        0,
        vec![
            look(VERY, PAR, 1.0, 0.0, 4.0),
            look(PROG, PAR, 0.0, 0.0, 2.0),
        ],
        &[(0.0, Up(0)), (1.0, Release(0)), (2.0, Touch(1))],
        &[0.9, 1.975, 2.0, 3.0, 5.0],
        false,
    );
    play(
        "8a a dip of 80 %, 30 a minute, over a look at full, let go at 1 over 4 s",
        0,
        vec![full(2.0), dip(0.8, 30.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (1.0, Release(1))],
        &[0.9, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0],
        false,
    );
    play(
        "8b the same, let go at 2, when the wave is at its lowest",
        0,
        vec![full(2.0), dip(0.8, 30.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (2.0, Release(1))],
        &[1.9, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0],
        false,
    );
    play(
        "8c Low full look, its dip, both let go together",
        0,
        vec![look(LOW, PAR, 1.0, 0.0, 4.0), dip(0.8, 30.0, 2.0)],
        &[
            (0.0, Up(0)),
            (0.0, Up(1)),
            (1.5, Release(0)),
            (1.5, Release(1)),
        ],
        &[1.4, 1.5, 2.0, 2.5, 3.0, 4.0, 5.5],
        false,
    );
    // The two open defects of the engine, as their files describe them.
    let moved = Look {
        fx: Some((PAR, Fx::Relative(1.0, 30.0))),
        ..look(HIGH, PAR, 1.0, 0.0, 4.0)
    };
    play("9a FIX-302: Very High 20 % (4 s) let go at 1, a full High look with a relative effect (4 s) at 2.7", 0,
        vec![moved, look(VERY, PAR, 0.2, 0.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (1.0, Release(1)), (2.7, Release(0))], &[0.9, 2.0, 2.65, 2.675, 2.7, 3.0, 4.0, 6.5], false);
    play("9b FIX-303: bar at full, Very High has the cell at 20 %, the hand has it at full; looks (4 s) let go at 1, Clear (4 s) at 2", 1,
        vec![look(NORMAL, BARS, 1.0, 0.0, 4.0), look(VERY, CELL, 0.2, 0.0, 4.0), look(PROG, CELL, 1.0, 0.0, 4.0)],
        &[(0.0, Up(0)), (0.0, Up(1)), (0.0, Touch(2)), (1.0, Release(0)), (1.0, Release(1)), (2.0, Clear(4.0))],
        &[0.9, 1.0, 1.5, 1.975, 2.0, 3.0, 5.0], true);
    // The third review of PR 679. Times are ticks of 25 ms.
    let k = |n: i32| f64::from(n) * TICK;
    let hand = |item: Item, v: f64| look(PROG, item, v, 0.0, 5.0);
    play(
        "10a a full look; in Blind 0 % by hand and Clear in 2 s; Blind off 0.5 s later, at 2",
        0,
        vec![full(2.0), hand(PAR, 0.0)],
        &[
            (0.0, Up(0)),
            (1.0, Blind),
            (1.25, Touch(1)),
            (1.5, Clear(2.0)),
            (2.0, Leave(0.0)),
        ],
        &[0.9, 1.25, 1.975, 2.0, 2.5, 3.5],
        false,
    );
    play("10b dark Very High (1 s) over 100 % by hand; Clear 5 s at 0.5, Blind at 0.75, Release at 1, Blind off at 2.5", 0,
        vec![look(VERY, PAR, 0.0, 0.0, 1.0), hand(PAR, 1.0)],
        &[(0.0, Up(0)), (0.0, Touch(1)), (k(20), Clear(5.0)), (k(30), Blind), (k(40), Release(0)), (k(100), Leave(0.0))],
        &[0.475, 1.5, 2.475, 2.5, 3.0, 5.0], false);
    let strip = |first: f64, second: f64| {
        let d = Look {
            prio: VERY,
            values: vec![],
            fx: Some(((902, 1), Fx::Dip(0.5, 0.0))),
            fade_in: 0.0,
            release: 1.0,
        };
        vec![hand((902, 1), first), d, hand((902, 0), second)]
    };
    let acts = [
        (0.0, Touch(0)),
        (k(20), Clear(5.0)),
        (k(30), Up(1)),
        (k(40), Touch(2)),
        (k(60), Clear(5.0)),
    ];
    let at = [0.475, 0.975, 1.0, 1.475, 1.5, 1.525, 3.0, 6.5];
    play("10c strip cell 100 % by hand, Clear 5 s at 0.5, dip of 50 % at 0.75, whole strip 40 % at 1, Clear 5 s at 1.5", 3, strip(1.0, 0.4), &acts, &at, false);
    play(
        "10d the same with 20 % first and 100 % second",
        3,
        strip(0.2, 1.0),
        &acts,
        &at,
        false,
    );
}

pub fn one(s: &Show, l: usize, from: usize, to: usize) {
    for k in &s.looks {
        println!("{k:?}");
    }
    println!("{:?}", s.acts);
    let (e, m, b) = (
        on_engine(s),
        on_model(s, OVER, false, false),
        on_model(s, PLAIN, false, false),
    );
    let simple = crate::designs::simple(s, crate::designs::Fault::None, false);
    println!("{}", NAMES[l]);
    for i in from..to {
        println!(
            "{i:4} engine {:6.1} model {:6.1} bare {:6.1} live {:6.1} simple {:6.1}",
            e[i][l], m.out[i][l], b.out[i][l], m.live[i][l], simple[i][l]
        );
    }
}
