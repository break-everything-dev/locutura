//! Makes any row of sounds something that a mouth can say.
//!
//! 'Krk' has no vowel at all, and a voice that finds none spells the word out or swallows it. People do not:
//! they slip a neutral vowel in where the consonants pile up. So does this, as rarely as possible.

use super::{
    phone::{Phone, Sound, Word, stressed},
    syllables::{can_begin, can_end, openness},
};

/// Returns the sounds with neutral vowels where nobody could go without.
pub(crate) fn made_sayable(word: &[Phone]) -> Word {
    let (mut spoken, mut run) = (Word::new(), Vec::new());
    let mut has_vowel = false;
    for &phone in word {
        if phone.is_vowel() {
            spoken.extend(loosened(&run, !has_vowel, false));
            spoken.push(phone);
            run.clear();
            has_vowel = true;
        } else if run.last() != Some(&phone.sound) {
            run.push(phone.sound);
        }
    }
    spoken.extend(loosened(&run, !has_vowel, true));
    stressed(spoken)
}

/// Puts as few vowels as possible between consonants that follow each other.
fn loosened(run: &[Sound], opens: bool, closes: bool) -> Word {
    let fewest = usize::from(opens && closes);
    let places = (fewest..=run.len()).flat_map(|count| choices(run.len() + 1, count));
    // A vowel after every consonant can always be said, so there is an answer even for the longest heap.
    let everywhere = || (1..=run.len()).collect();
    let chosen = if run.is_empty() {
        Vec::new()
    } else {
        places.take(5000).find(|places| fits(run, places, opens, closes)).unwrap_or_else(everywhere)
    };
    let mut spoken = Word::new();
    for (at, sound) in run.iter().enumerate() {
        if chosen.contains(&at) {
            spoken.push(Phone::plain("ə"));
        }
        spoken.push(Phone::plain(sound));
    }
    if chosen.contains(&run.len()) && !run.is_empty() {
        spoken.push(Phone::plain("ə"));
    }
    spoken
}

/// All ways to take `count` of the places from 0 on. Those with a vowel before everything come last: 'muh-ksiz' is
/// nearer to 'Mx…' than 'umk…'.
fn choices(places: usize, count: usize) -> Vec<Vec<usize>> {
    let mut found = vec![Vec::new()];
    for left in (1..=count).rev() {
        found = found
            .iter()
            .flat_map(|taken: &Vec<usize>| {
                let next = taken.last().map_or(0, |last| last + 1);
                (next..=places.saturating_sub(left)).map(|place| {
                    let mut more = taken.clone();
                    more.push(place);
                    more
                })
            })
            .take(5000)
            .collect();
    }
    found.sort_by_key(|taken| taken.first() == Some(&0));
    found
}

fn fits(run: &[Sound], places: &[usize], opens: bool, closes: bool) -> bool {
    let mut from = 0;
    let ends = places.iter().copied().chain([run.len()]);
    ends.enumerate().all(|(index, end)| {
        let group = &run[from..end];
        from = end;
        if index == 0 && opens {
            can_open(group)
        } else if index == places.len() && closes {
            can_end(group)
        } else {
            (0..=group.len()).any(|cut| can_end(&group[..cut]) && can_open(&group[cut..]))
        }
    })
}

/// Whether a reader could begin a syllable so, if need be: 'kvas', 'zbig', 'pfennig'.
fn can_open(consonants: &[Sound]) -> bool {
    if can_begin(consonants) {
        return true;
    }
    let hisses = ["s", "z", "ʃ", "ʒ"].contains(&consonants[0]);
    let rest = if hisses { &consonants[1..] } else { consonants };
    rest.len() <= 2
        && !rest.contains(&"ŋ")
        && rest.windows(2).all(|pair| openness(pair[0]).min(4) <= openness(pair[1]).min(4))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::ipa::written;

    fn said(sounds: &[Sound]) -> String {
        written(&made_sayable(&sounds.iter().map(|sound| Phone::plain(sound)).collect::<Vec<_>>()))
    }

    #[test]
    fn vowels_are_slipped_in_only_where_nobody_can_go_without() {
        assert_eq!(said(&["k", "r", "k"]), "kˈərk");
        assert_eq!(said(&["s", "t", "r", "ɪ", "ŋ"]), "strˈɪŋ");
    }

    #[test]
    fn even_the_longest_heap_can_be_said() {
        let heap = ["k", "ʃ", "t", "p", "f", "k", "ʒ", "b", "ɡ", "t", "m", "k", "s", "d", "f", "ɡ"];
        assert!(made_sayable(&heap.map(Phone::plain)).iter().any(|phone| phone.is_vowel()));
    }
}
