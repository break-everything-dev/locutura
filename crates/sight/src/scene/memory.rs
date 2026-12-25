use super::Sighting;

/// Remembers which texts stand on the picture, so that each is told once.
#[derive(Debug, Default)]
pub(super) struct Memory {
    known: Vec<Known>,
}

#[derive(Debug)]
struct Known {
    sighting: Sighting,
    /// Looks that have seen it.
    looks: u32,
    /// Looks in a row that have not.
    missed: u8,
    told: bool,
}

/// One look alone may take a pattern for a word, or see a word while it is still moving in.
const SURE: u32 = 2;
/// Something may pass in front of a text without taking it away.
const GONE: u8 = 3;

impl Memory {
    /// Notes what a look has seen, and returns what can be told now for the first time.
    pub(super) fn see(&mut self, sightings: Vec<Sighting>) -> Vec<Sighting> {
        for known in &mut self.known {
            known.missed += 1;
        }
        for sighting in sightings {
            match self.known.iter_mut().find(|known| known.is(&sighting)) {
                Some(known) => {
                    known.looks += 1;
                    known.missed = 0;
                    if !known.told {
                        known.sighting = sighting;
                    }
                }
                None => self.known.push(Known { sighting, looks: 1, missed: 0, told: false }),
            }
        }
        self.known.retain(|known| known.missed < GONE);
        let new =
            self.known.iter_mut().filter(|known| known.missed == 0 && known.looks >= SURE && !known.told);
        new.map(|known| {
            known.told = true;
            known.sighting.clone()
        })
        .collect()
    }
}

impl Known {
    /// Whether it is the same text at about the same place. Small words may shake, and one letter may be
    /// read differently every time.
    fn is(&self, other: &Sighting) -> bool {
        let (one, two) = (&self.sighting.region, &other.region);
        let near = (one.x - two.x).abs() < one.height && (one.y - two.y).abs() < one.height;
        near && is_alike(&self.sighting.text, &other.text)
    }
}

/// Whether at most one letter in four differs.
fn is_alike(one: &str, other: &str) -> bool {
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
        }
    }

    fn told(memory: &mut Memory, sightings: &[Sighting]) -> Vec<String> {
        memory.see(sightings.to_vec()).into_iter().map(|sighting| sighting.text).collect()
    }

    #[test]
    fn a_text_is_told_once_when_two_looks_have_seen_it() {
        let mut memory = Memory::default();
        let nothing: [&str; 0] = [];
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing);
        assert_eq!(told(&mut memory, &[at("CRASH", 84.0)]), ["CRASH"]);
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing);
        told(&mut memory, &[]);
        assert_eq!(told(&mut memory, &[at("CRASH!", 80.0)]), nothing, "something passed in front of it");
    }

    #[test]
    fn a_text_that_comes_back_is_told_again() {
        let mut memory = Memory::default();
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
        let mut memory = Memory::default();
        let two = [at("tick", 80.0), at("tick", 300.0)];
        told(&mut memory, &two);
        assert_eq!(told(&mut memory, &two), ["tick", "tick"]);
    }
}
