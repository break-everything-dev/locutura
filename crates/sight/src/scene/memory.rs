use locutura_core::Kind;

use super::{Guess, Sighting};

/// Remembers which texts stand on the picture, so that each is told once.
#[derive(Debug, Default)]
pub(super) struct Memory {
    known: Vec<Known>,
    /// Captions that were told and have gone. A place or a time that comes back is no news.
    told: Vec<Sighting>,
    /// Whether there was a look before.
    has_begun: bool,
}

#[derive(Debug)]
struct Known {
    sighting: Sighting,
    /// Looks that have seen it.
    looks: u32,
    /// Looks in a row that have read it in exactly the same way.
    same: u32,
    /// Looks in a row that have not.
    missed: u8,
    told: bool,
    is_caption: bool,
}

/// One look alone may take a pattern for a word, or see a word while it is still moving in.
const SURE: u32 = 2;
/// Something may pass in front of a text without taking it away.
const GONE: u8 = 3;
/// Looks after which a list is taken for something else than options.
const NO_CHOICE: u32 = 5;
/// So many captions that have gone are remembered.
const MOST: usize = 32;

impl Memory {
    /// Notes what a look has seen, and returns what can be told now for the first time.
    pub(super) fn see(&mut self, sightings: Vec<(Sighting, Guess)>) -> Vec<(Sighting, Kind)> {
        let is_first = !std::mem::replace(&mut self.has_begun, true);
        for known in &mut self.known {
            known.missed += 1;
        }
        // Options appear one after the other, or the detector overlooks one at first. All or none are told.
        let is_option = |guess: &Guess| *guess == Guess::Is(Kind::Choice);
        let mut options = sightings.iter().filter(|(_, guess)| is_option(guess));
        let is_complete =
            options.all(|(option, _)| self.known.iter().any(|known| known.is(option) && known.looks > 0));
        let mut new = Vec::new();
        for (sighting, guess) in sightings {
            let at = self.known.iter().position(|known| known.is(&sighting)).unwrap_or_else(|| {
                let is_option = matches!(guess, Guess::List | Guess::Is(Kind::Choice));
                let told = is_first && !is_option || self.told.iter().any(|told| told.is(&sighting));
                self.known.push(Known {
                    sighting: sighting.clone(),
                    looks: 0,
                    same: 0,
                    missed: 0,
                    told,
                    is_caption: false,
                });
                self.known.len() - 1
            });
            let known = &mut self.known[at];
            known.looks += 1;
            // A pattern is read a little differently every time.
            known.same = if known.sighting.text == sighting.text { known.same + 1 } else { 1 };
            known.missed = 0;
            if known.told {
                continue;
            }
            known.sighting = sighting;
            let kind = match guess {
                Guess::Is(kind) if known.looks >= SURE && (kind != Kind::Choice || is_complete) => kind,
                Guess::MayBe(kind) if known.same >= SURE => kind,
                Guess::List if known.looks >= NO_CHOICE => Kind::Caption,
                _ => continue,
            };
            known.told = true;
            known.is_caption = kind == Kind::Caption;
            new.push((known.sighting.clone(), kind));
        }
        let gone = self.known.extract_if(.., |known| known.missed >= GONE);
        self.told.splice(0..0, gone.filter(|known| known.is_caption).map(|known| known.sighting));
        self.told.truncate(MOST);
        new
    }
}

impl Known {
    fn is(&self, other: &Sighting) -> bool {
        self.sighting.is(other)
    }
}

impl Sighting {
    /// Whether it is the same text at about the same place. Small words may shake, and one letter may be
    /// read differently every time.
    fn is(&self, other: &Sighting) -> bool {
        let (one, two) = (&self.region, &other.region);
        let near = (one.x - two.x).abs() < one.height && (one.y - two.y).abs() < one.height;
        near && is_alike(&self.text, &other.text)
    }
}

/// Whether at most one letter in four differs.
pub(super) fn is_alike(one: &str, other: &str) -> bool {
    let (one, other): (Vec<char>, Vec<char>) = (letters(one).collect(), letters(other).collect());
    let longest = one.len().max(other.len());
    let same = one.iter().zip(&other).filter(|(one, other)| one == other).count();
    let from_the_end = one.iter().rev().zip(other.iter().rev()).filter(|(one, other)| one == other).count();
    same.max(from_the_end) * 4 >= longest * 3
}

fn letters(text: &str) -> impl Iterator<Item = char> {
    text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::networks::Region;

    fn at(text: &str, x: f32) -> Sighting {
        Sighting {
            region: Region { x, y: 50.0, width: 100.0, height: 20.0, lean: 0.0 },
            text: text.to_owned(),
            confidence: 0.95,
        }
    }

    /// A memory that has seen a picture without words before.
    fn begun() -> Memory {
        let mut memory = Memory::default();
        memory.see(Vec::new());
        memory
    }

    fn looks(memory: &mut Memory, sightings: &[Sighting], guess: Guess) -> Vec<String> {
        let new = memory.see(sightings.iter().map(|sighting| (sighting.clone(), guess)).collect());
        new.into_iter().map(|(sighting, _)| sighting.text).collect()
    }

    fn told(memory: &mut Memory, sightings: &[Sighting]) -> Vec<String> {
        looks(memory, sightings, Guess::Is(Kind::Sound))
    }

    #[test]
    fn a_text_is_told_once_when_two_looks_have_seen_it() {
        let mut memory = begun();
        let nothing: [&str; 0] = [];
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing);
        assert_eq!(told(&mut memory, &[at("CRASH", 84.0)]), ["CRASH"]);
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing);
        told(&mut memory, &[]);
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing, "something passed in front of it");
    }

    #[test]
    fn a_text_that_comes_back_is_told_again() {
        let mut memory = begun();
        for _ in 0..2 {
            told(&mut memory, &[at("THUD", 80.0)]);
            assert_eq!(told(&mut memory, &[at("THUD", 80.0)]), ["THUD"]);
            for _ in 0..GONE {
                told(&mut memory, &[]);
            }
        }
    }

    #[test]
    fn the_same_word_at_two_places_is_two_texts() {
        let mut memory = begun();
        let two = [at("tick", 80.0), at("tick", 300.0)];
        told(&mut memory, &two);
        assert_eq!(told(&mut memory, &two), ["tick", "tick"]);
    }

    #[test]
    fn what_stood_there_at_the_beginning_is_not_told_except_for_options() {
        let mut memory = Memory::default();
        for _ in 0..4 {
            assert_eq!(told(&mut memory, &[at("Chapter 3", 80.0)]).len(), 0);
        }
        let mut memory = Memory::default();
        looks(&mut memory, &[at("Go away", 80.0)], Guess::List);
        let options = Guess::Is(Kind::Choice);
        assert_eq!(looks(&mut memory, &[at("Go away", 80.0)], options), ["Go away"], "once the game waits");
    }

    #[test]
    fn options_are_told_together() {
        let mut memory = begun();
        let options = Guess::Is(Kind::Choice);
        let (one, other) = (at("Stay", 80.0), at("Leave", 300.0));
        looks(&mut memory, std::slice::from_ref(&one), options);
        assert_eq!(looks(&mut memory, &[one.clone(), other.clone()], options).len(), 0, "there is one more");
        assert_eq!(looks(&mut memory, &[one, other], options), ["Stay", "Leave"]);
    }

    #[test]
    fn a_word_that_reads_differently_every_time_is_a_pattern() {
        let mut memory = begun();
        for text in ["story", "stary", "story", "stony", "story"] {
            assert_eq!(looks(&mut memory, &[at(text, 80.0)], Guess::MayBe(Kind::Sound)).len(), 0);
        }
        assert_eq!(looks(&mut memory, &[at("story", 80.0)], Guess::MayBe(Kind::Sound)), ["story"]);
    }

    #[test]
    fn a_place_that_is_shown_again_is_no_news() {
        let mut memory = begun();
        let mut count = 0;
        for _ in 0..3 {
            for _ in 0..3 {
                count += looks(&mut memory, &[at("Harbour, evening", 80.0)], Guess::Is(Kind::Caption)).len();
            }
            for _ in 0..GONE {
                told(&mut memory, &[]);
            }
        }
        assert_eq!(count, 1);
    }
}
