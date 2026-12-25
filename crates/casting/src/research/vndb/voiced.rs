//! Whether a game has voices of its own. It is not one question but one for each edition: many games were
//! silent when they came out and got voices for a console years later, or the other way round.

use std::fmt::Write;

use locutura_core::{Basis, Fact, VoiceActing};

use super::answers::{Release, year};
use crate::text::list;

const LANGUAGE: &str = "en";
const COMPUTERS: [&str; 4] = ["win", "lin", "mac", "web"];
/// More years than this are not listed one by one.
const MOST_YEARS: usize = 4;

/// An edition of which it is known whether it has voices.
struct Edition<'a> {
    year: u16,
    voiced: VoiceActing,
    release: &'a Release,
}

/// What the newest edition offers that fits the player: in English and for a computer, if there is one. The
/// reason says how the others differ.
pub fn judge(releases: &[Release], game: &str, original: Option<&str>) -> Option<Fact<VoiceActing>> {
    let all: Vec<Edition> = releases.iter().filter_map(|release| edition(release, game)).collect();
    let is_english = |edition: &&Edition| edition.release.languages.iter().any(|one| one.lang == LANGUAGE);
    let is_for_computers = |edition: &&Edition| {
        edition.release.platforms.iter().any(|platform| COMPUTERS.contains(&platform.as_str()))
    };
    let english: Vec<&Edition> = all.iter().filter(is_english).collect();
    let mut fitting = if english.is_empty() { all.iter().collect() } else { english.clone() };
    if fitting.iter().any(is_for_computers) {
        fitting.retain(is_for_computers);
    }
    let newest = fitting.iter().map(|edition| edition.year).max()?;
    let voiced = fitting
        .iter()
        .filter(|one| one.year == newest)
        .map(|one| one.voiced)
        .max_by_key(|voiced| rank(*voiced))?;

    let mut why = if all.iter().all(|edition| edition.voiced == voiced) {
        match voiced {
            VoiceActing::None => "No edition that VNDB knows about has voices.".to_owned(),
            _ => format!("{} in every edition that VNDB knows about.", words(voiced)),
        }
    } else {
        format!("{} in the {newest} edition.", words(voiced))
    };
    // English texts with Japanese voices are common, and not what everybody hopes for.
    if voiced != VoiceActing::None && original.is_some_and(|original| original != LANGUAGE) {
        why.push_str(" VNDB does not say in which language.");
    }
    for other in [VoiceActing::Full, VoiceActing::Partial, VoiceActing::None] {
        let others: Vec<&Edition> = all.iter().filter(|edition| edition.voiced == other).collect();
        if other != voiced && !others.is_empty() {
            let translated = english.is_empty() || others.iter().any(is_english);
            let language = if translated { "" } else { " (not in English)" };
            let _ = write!(why, " {} in {}{language}.", words(other), editions_of(&others));
        }
    }
    if english.is_empty() {
        why.push_str(" It says nothing about an edition in English.");
    }
    Some(Fact { value: voiced, basis: Basis::Documented, why })
}

/// Trials, translations by fans and parts of a game say little about what is in a shop.
fn edition<'a>(release: &'a Release, game: &str) -> Option<Edition<'a>> {
    let is_complete = release.vns.iter().any(|part| part.id == game && part.rtype == "complete");
    let voiced = match release.voiced? {
        1 => VoiceActing::None,
        2 | 3 => VoiceActing::Partial,
        4 => VoiceActing::Full,
        _ => return None,
    };
    let year = year(release.released.as_deref())?;
    (is_complete && release.official && !release.patch).then_some(Edition { year, voiced, release })
}

fn editions_of(editions: &[&Edition]) -> String {
    let mut years: Vec<u16> = editions.iter().map(|edition| edition.year).collect();
    years.sort_unstable();
    years.dedup();
    match years.as_slice() {
        [year] => format!("the {year} edition"),
        [first, .., last] if years.len() > MOST_YEARS => format!("others from {first} to {last}"),
        _ => format!("the editions of {}", list(&years.iter().map(ToString::to_string).collect::<Vec<_>>())),
    }
}

const fn words(voiced: VoiceActing) -> &'static str {
    match voiced {
        VoiceActing::None => "No voices",
        VoiceActing::Partial => "Partly voiced",
        VoiceActing::Full => "Fully voiced",
    }
}

const fn rank(voiced: VoiceActing) -> u8 {
    match voiced {
        VoiceActing::None => 0,
        VoiceActing::Partial => 1,
        VoiceActing::Full => 2,
    }
}
