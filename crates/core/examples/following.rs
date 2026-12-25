//! Measures the follower on the scripts of the tests: how soon a clause is handed out, how many words
//! are lost, said twice or misread, and what a look costs.
//!
//! `cargo run --release -p locutura-core --example following`

#![allow(clippy::print_stdout)] // That is what it is for.

#[path = "../tests/typist/mod.rs"]
mod typist;

use std::time::{Duration, Instant};

use locutura_core::{Follower, Look};
use typist::{Eyes, Game, Page, Verdict, compare, delays, follow, scripts, spoken, written};

const SEEDS: u64 = 100;

fn main() {
    let slow_letters = Game { letters_a_second: Some(20.0), pause: 120.0, ..Game::default() };
    let usual =
        Game {
            letters_a_second: Some(40.0), pause: 60.0, fade: 80.0, marker: Some(" ▼"), ..Game::default()
        };
    let quick = Game { letters_a_second: Some(90.0), marker: Some(" v"), ..Game::default() };
    let at_once = Game { letters_a_second: None, marker: Some("\n»"), ..Game::default() };
    println!(
        "game        looks/s eyes     clauses  looks 1/2/3/4+ %      ms 50/90/99 %   words  lost added misread"
    );
    for (name, game) in
        [("20 a second", slow_letters), ("40, fading", usual), ("90 a second", quick), ("at once", at_once)]
    {
        for looks_a_second in [10.0, 20.0, 30.0] {
            measure(name, game, "perfect", Eyes { looks_a_second, ..Eyes::PERFECT });
            measure(name, game, "tired", Eyes { looks_a_second, ..Eyes::TIRED });
        }
    }
    println!();
    for (name, pages) in
        [("one passage of 30 words", scripts::letter()), ("a screen of 300 words", full_screen())]
    {
        cost(name, &pages);
    }
}

fn measure(name: &str, game: Game, eyes_name: &str, eyes: Eyes) {
    let (mut verdict, mut late) = (Verdict::default(), Vec::new());
    for (_, pages) in scripts::all() {
        let performance = game.perform(&pages);
        for seed in 0..SEEDS {
            let looks = performance.looks(eyes, seed);
            let said = follow(&looks);
            let one = compare(&written(&pages), &spoken(&said));
            if one.is_complete() {
                late.extend(delays(&performance, &looks, &said));
            }
            verdict.include(one);
        }
    }
    let share = |fits: &dyn Fn(usize) -> bool| {
        100 * late.iter().filter(|(looks, _)| fits(*looks)).count() / late.len().max(1)
    };
    let shares = [share(&|n| n <= 1), share(&|n| n == 2), share(&|n| n == 3), share(&|n| n > 3)];
    let mut millis: Vec<f64> = late.iter().map(|(_, ms)| *ms).collect();
    millis.sort_by(f64::total_cmp);
    let at = |part: f64| millis.get((millis.len() as f64 * part) as usize).copied().unwrap_or_default();
    println!(
        "{name:12}{:4}    {eyes_name:8}{:7}    {:3} {:3} {:3} {:3}      {:5.0} {:5.0} {:5.0}  {:7} {:5} {:5} {:6}",
        eyes.looks_a_second,
        late.len(),
        shares[0],
        shares[1],
        shares[2],
        shares[3],
        at(0.5),
        at(0.9),
        at(0.99),
        verdict.words,
        verdict.lost.len(),
        verdict.added.len(),
        verdict.misread.len(),
    );
}

/// The page-by-page style at its worst: nothing is cleared until the screen is full.
fn full_screen() -> Vec<Page> {
    let pages = [scripts::letter(), scripts::harbour()].concat();
    pages.into_iter().map(|page| Page { added: true, ..page }).collect()
}

fn cost(name: &str, pages: &[Page]) {
    let looks: Vec<Look> =
        (0..20).flat_map(|seed| Game::default().perform(pages).looks(Eyes::TIRED, seed)).collect();
    let mut follower = Follower::default();
    let mut times: Vec<Duration> = Vec::with_capacity(looks.len());
    let mut offset = Duration::ZERO;
    let mut before = Duration::ZERO;
    for look in looks {
        if look.at.0 < before {
            offset += before;
        }
        before = look.at.0;
        let look = Look { at: look.at + offset, ..look };
        let start = Instant::now();
        std::hint::black_box(follower.look(&look));
        times.push(start.elapsed());
    }
    times.sort();
    let at = |part: f64| times[(times.len() as f64 * part) as usize].as_nanos() as f64 / 1000.0;
    println!(
        "{name}: a look costs {:.1} µs, in one of a hundred {:.1} µs, never more than {:.1} µs",
        at(0.5),
        at(0.99),
        at(0.9999)
    );
}
