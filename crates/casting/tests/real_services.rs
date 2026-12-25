//! The real services, asked for real. Run it by hand, with titles of your own:
//!
//! ```text
//! LOCUTURA_TITLES="One Title|Another Title" cargo test -p locutura-casting --test real_services -- --ignored --nocapture
//! ```
#![allow(clippy::unwrap_used, clippy::print_stdout)] // Everything in here is a test, meant to be read.

mod common;

use std::sync::Arc;

use locutura_casting::{Research, Web, Wish, cast, merge};
use locutura_core::{Profile, Settings};

#[test]
#[ignore = "needs the internet"]
fn what_the_real_services_say_can_be_read() {
    let titles = std::env::var("LOCUTURA_TITLES").expect("titles in LOCUTURA_TITLES, separated by |");
    let research = Research::new(Arc::new(Web::new()), &Settings::default(), None);
    for title in titles.split('|') {
        let search = research.search(title).unwrap();
        println!("\n=== {title}: {:?} {:?}", search.games.first(), search.remarks);
        for source in ["vndb", "steam"] {
            let Some(game) = search.games.iter().find(|game| game.key.starts_with(source)) else { continue };
            let found = research.look_up(&game.key).unwrap();
            let voiced = found.voiced.as_ref().map(|voiced| (voiced.value, voiced.why.as_str()));
            println!(
                "--- {}: {} | {:?} | {voiced:?}",
                game.key,
                found.title,
                found.setting.as_ref().map(|s| &s.value)
            );
            let mut profile = Profile::default();
            println!("remarks: {:?}", merge(&mut profile, found));
            cast(&mut profile, "invented", &common::sixty_voices());
            for one in &profile.cast {
                let manner: Vec<_> = one.manner.iter().map(|manner| manner.value.as_str()).collect();
                let voice = one.voices.on("invented").map(|choice| (choice.voice.as_str(), choice.shift));
                println!(
                    "{:>4} {:28} {:7} {:7} {voice:?} {manner:?} {:?}",
                    one.weight,
                    one.name,
                    format!("{:?}", one.gender.value),
                    format!("{:?}", one.age.value),
                    one.aliases,
                );
            }
            if let Some(first) = profile.cast.first() {
                println!("{:#?}", Wish::of(first));
            }
        }
    }
}
