//! Measures the rules on the scripts of the tests: how soon a clause is handed out, how many words are
//! lost, said twice or misread, what a look costs, and how fast the voice has to be in auto-play.
//!
//! `cargo run --release -p locutura-core --example measure`

#![allow(clippy::print_stdout)] // That is what it is for.

#[path = "../tests/typist/mod.rs"]
mod typist;

use std::time::{Duration, Instant};

use locutura_core::{Follower, Look, OnNext, Reading};
use typist::loudspeaker::Loudspeaker;
use typist::{Eyes, Game, Page, Verdict, compare, delays, follow, head_starts, scripts, spoken, written};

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
    println!();
    println!("auto-play: a page stays for           without limit                 up to 1.6");
    println!("letters/s  seconds + ms a letter      highest pace  longest wait    left out  longest wait");
    for letters_a_second in [30.0, 60.0, 120.0] {
        for (base, per_letter) in [(1.0, 30.0), (1.5, 40.0), (2.0, 50.0), (0.5, 20.0)] {
            auto_play(letters_a_second, base, per_letter);
        }
    }
}

fn head_start(letters_a_second: f64) {
    let game = Game { letters_a_second: Some(letters_a_second), ..Game::default() };
    let mut times: Vec<(f64, f64)> = Vec::new();
    for (_, pages) in scripts::all() {
        let performance = game.perform(&pages);
        times.extend(head_starts(&performance, &follow(&performance.looks(Eyes::PERFECT, 1))));
    }
    // Short answers have no head start to be gained.
    times.retain(|(_, complete)| *complete > 1500.0);
    let mean =
        |of: &dyn Fn(&(f64, f64)) -> f64| times.iter().map(of).sum::<f64>() / times.len() as f64 / 1000.0;
    println!(
        "{letters_a_second} letters a second: the first clause after {:.1} s, the whole line after {:.1} s ({} lines)",
        mean(&|time| time.0),
        mean(&|time| time.1),
        times.len(),
    );
}

fn auto_play(letters_a_second: f64, base: f64, per_letter: f64) {
    let pages: Vec<Page> = scripts::all().into_iter().flat_map(|(_, pages)| pages).collect();
    let game = Game { letters_a_second: Some(letters_a_second), ..Game::default() };
    let performance = game.perform_for(&pages, |letters| base * 1000.0 + per_letter * letters as f64);
    let looks = performance.looks(Eyes::PERFECT, 1);
    let play = |fastest: f32| {
        let reading = Reading { on_next: OnNext::FinishAll, fastest, ..Reading::default() };
        let mut speaker = Loudspeaker::new(reading, 1.0);
        speaker.read_aloud(&looks);
        speaker
    };
    let (free, limited) = (play(3.0), play(1.6));
    let highest = free.paces.iter().map(|(_, pace)| *pace).fold(1.0, f32::max);
    println!(
        "{letters_a_second:6}     {base:.1} + {per_letter:2}                   {highest:.2}          {:4.1} s          {:3}       {:4.1} s",
        free.longest_wait().as_secs_f32(),
        limited.left_out.len(),
        limited.longest_wait().as_secs_f32(),
    );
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
