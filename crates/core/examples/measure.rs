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
use typist::{Eyes, Game, Page, Performance, Said, Verdict};
use typist::{compare, delays, follow, follow_ink, head_starts, scripts, spoken, times, written};

const SEEDS: u64 = 100;

fn main() {
    let game = Game::default();
    let games = [
        ("20 a second", Game { letters_a_second: Some(20.0), pause: 120.0, ..game }),
        ("40, fading", Game { pause: 60.0, fade: 80.0, marker: Some(" ▼"), ..game }),
        ("90 a second", Game { letters_a_second: Some(90.0), marker: Some(" v"), ..game }),
        ("at once", Game { letters_a_second: None, marker: Some("\n»"), ..game }),
    ];
    println!(
        "game         looks/s  eyes     clauses   looks 1/2/3/4+ %     ms 50/90/99 %    words  lost twice misread"
    );
    for (name, game) in games {
        for looks_a_second in [10.0, 20.0, 30.0] {
            let row = format!("{name:12} {looks_a_second:5} ");
            // Whoever knows the ink does not take a marker for a word.
            quality(&format!("{row}  ink    "), Game { marker: None, ..game }, |performance, seed| {
                let looks = performance.ink_looks(looks_a_second, seed);
                (looks.iter().map(|(at, _)| *at).collect(), follow_ink(&looks))
            });
            for (eyes_name, eyes) in [("perfect", Eyes::PERFECT), ("tired  ", Eyes::TIRED)] {
                quality(&format!("{row}  {eyes_name}"), game, |performance, seed| {
                    let looks = performance.looks(Eyes { looks_a_second, ..eyes }, seed);
                    (times(&looks), follow(&looks))
                });
            }
        }
    }
    println!();
    for letters_a_second in [20.0, 40.0, 90.0] {
        head_start(Game { letters_a_second: Some(letters_a_second), ..game });
    }
    println!();
    cost("one passage of 30 words", &scripts::letter());
    cost("a screen of 300 words", &full_screen());
    println!();
    println!("auto-play: a page stays for           without limit                 up to 1.6");
    println!("letters/s  seconds + ms a letter      highest pace  longest wait    left out  longest wait");
    for letters_a_second in [30.0, 60.0, 120.0] {
        for (base, per_letter) in [(2.0, 50.0), (1.5, 40.0), (1.0, 30.0), (0.5, 20.0)] {
            auto_play(letters_a_second, base, per_letter);
        }
    }
}

/// How soon clauses come, and how many words suffer. `read` returns the times of all looks and what was
/// handed out.
fn quality(row: &str, game: Game, read: impl Fn(&Performance, u64) -> (Vec<f64>, Vec<Said>)) {
    let (mut verdict, mut late) = (Verdict::default(), Vec::new());
    for (_, pages) in scripts::all() {
        let performance = game.perform(&pages);
        for seed in 0..SEEDS {
            let (looks, said) = read(&performance, seed);
            let one = compare(&written(&pages), &spoken(&said));
            if one.is_complete() {
                late.extend(delays(&performance, &looks, &said));
            }
            verdict.include(one);
        }
    }
    let share = |fits: fn(usize) -> bool| {
        100 * late.iter().filter(|(looks, _)| fits(*looks)).count() / late.len().max(1)
    };
    let shares = [share(|n| n <= 1), share(|n| n == 2), share(|n| n == 3), share(|n| n > 3)];
    let mut millis: Vec<f64> = late.iter().map(|(_, millis)| *millis).collect();
    millis.sort_by(f64::total_cmp);
    let at = |part: f64| millis.get((millis.len() as f64 * part) as usize).copied().unwrap_or_default();
    println!(
        "{row}  {:6}    {:3} {:3} {:3} {:3}    {:5.0} {:5.0} {:5.0}   {:6} {:5} {:5} {:5}",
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

/// How much sooner the voice can begin than if it waited for the whole line.
fn head_start(game: Game) {
    let mut times: Vec<(f64, f64)> = Vec::new();
    for (_, pages) in scripts::all() {
        let performance = game.perform(&pages);
        times.extend(head_starts(&performance, &follow_ink(&performance.ink_looks(20.0, 1))));
    }
    // A short answer is over before anybody could begin.
    times.retain(|(_, complete)| *complete > 1500.0);
    let mean = |of: fn(&(f64, f64)) -> f64| times.iter().map(of).sum::<f64>() / times.len() as f64 / 1000.0;
    println!(
        "{:?} letters a second: first clause after {:.1} s, whole line after {:.1} s ({} lines)",
        game.letters_a_second.unwrap_or_default(),
        mean(|time| time.0),
        mean(|time| time.1),
        times.len(),
    );
}

/// The page-by-page style at its worst: nothing is cleared until the screen is full.
fn full_screen() -> Vec<Page> {
    let pages = [scripts::letter(), scripts::harbour()].concat();
    pages.into_iter().map(|page| Page { added: true, ..page }).collect()
}

fn cost(name: &str, pages: &[Page]) {
    let performance = Game::default().perform(pages);
    let mut times: Vec<Duration> = Vec::new();
    for seed in 0..SEEDS {
        let mut follower = Follower::default();
        for look in performance.looks(Eyes::TIRED, seed) {
            let start = Instant::now();
            std::hint::black_box(follower.look(&look));
            times.push(start.elapsed());
        }
    }
    times.sort();
    let at = |part: f64| times[(times.len() as f64 * part) as usize].as_secs_f64() * 1e6;
    println!("{name}: a look costs {:.1} µs, one in a hundred {:.1} µs or more", at(0.5), at(0.99));
}

/// How fast the voice becomes if there is no limit, and what is lost if there is one.
fn auto_play(letters_a_second: f64, base: f64, per_letter: f64) {
    let pages: Vec<Page> = scripts::all().into_iter().flat_map(|(_, pages)| pages).collect();
    let game = Game { letters_a_second: Some(letters_a_second), ..Game::default() };
    let performance = game.perform_for(&pages, |letters| base * 1000.0 + per_letter * letters as f64);
    let looks: Vec<Look> = performance.looks(Eyes::PERFECT, 1);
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
