use locutura_core::Kind;

use super::Sighting;
use crate::layout::{Row, Stack, stacks};

/// Text that is higher than this, as a part of the height of the picture, is there to be seen at once.
pub(super) const LARGE: f32 = 0.045;

/// What a text on the picture probably is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guess {
    /// It is this, and two looks are enough to believe it.
    Is(Kind),
    /// It is this if it stays the same for some looks: a word or two, which a pattern may look like.
    MayBe(Kind),
    /// A list. Options are offered when the text in the box is complete, so that has to be awaited.
    List,
    /// Something on the picture that only looks like a word, or a word that belongs to a thing.
    Nothing,
}

/// Says of each text what it probably is.
///
/// Options are several lines of one size below each other in the middle of the picture, while the game
/// waits. Titles, places and times stand level, and either in the middle or at the edge. What leans, or
/// is written large where nothing else would be, is a sound. A small word anywhere else belongs to a thing
/// in the picture, or is none: the spiral of a notebook looks like "story".
pub(super) fn guesses(sightings: &[Sighting], width: f32, height: f32, waits: bool) -> Vec<Guess> {
    /// As a part of the height of the picture.
    const SMALL: f32 = 0.022;
    /// Options that are not centred are shorter than this, as a part of the width.
    const LONGEST_OPTION: f32 = 0.33;
    /// So sure the recogniser has to be of a word or two, from 0 to 1.
    const SURE: f32 = 0.85;

    let rows: Vec<Row> = sightings.iter().map(|sighting| Row::from(&sighting.region)).collect();
    let level: Vec<Row> = rows
        .iter()
        .zip(sightings)
        .filter(|(_, sighting)| sighting.region.is_level())
        .map(|(row, _)| *row)
        .collect();
    let in_the_middle = |row: &Row| {
        (0.25..0.75).contains(&(row.middle() / width)) && (0.08..0.92).contains(&(row.centre() / height))
    };
    let lists = stacks(&spread_out(&level));
    let is_option = |row: &Row| {
        let spread = spread_out(&[*row]);
        let list = lists.iter().find(|list| list.rows.contains(&spread[0]));
        // The lines of a page begin at the same place and are long.
        let is_page = |list: &Stack| {
            !list.is_centred() && list.rows.iter().any(|row| row.width() > LONGEST_OPTION * width)
        };
        list.is_some_and(|list| list.rows.len() > 1 && list.rows.iter().all(in_the_middle) && !is_page(list))
    };
    let guess = |(row, sighting): (&Row, &Sighting)| {
        let is_level = sighting.region.is_level();
        if is_level && is_option(row) {
            return if waits { Guess::Is(Kind::Choice) } else { Guess::List };
        }
        let place = row.centre() / height;
        let centred = (row.middle() / width - 0.5).abs() < 0.04;
        let at_the_edge = !(0.08..=0.92).contains(&place);
        let large = row.height() > LARGE * height;
        let letters = sighting.text.chars().filter(|letter| letter.is_alphabetic()).count();
        let words = sighting.words();
        let kind = if is_level && (at_the_edge || centred || words > 3 || !large) {
            Kind::Caption
        } else {
            Kind::Sound
        };
        match words {
            _ if letters < 2 => Guess::Nothing,
            3.. => Guess::Is(kind),
            _ if sighting.confidence < SURE => Guess::Nothing,
            // A place or a time stands in a corner or in the middle.
            _ if kind == Kind::Caption
                && !(large || row.height() > SMALL * height && (centred || place < 0.15)) =>
            {
                Guess::Nothing
            }
            _ => Guess::MayBe(kind),
        }
    };
    rows.iter().zip(sightings).map(guess).collect()
}

/// Options stand further apart than the lines of a text, because each of them is a button. Their heights
/// are stretched to the distance, so that the same rule finds them.
fn spread_out(rows: &[Row]) -> Vec<Row> {
    /// The distance of buttons, in heights of their text, that is still taken for a list.
    const APART: f32 = 1.8;

    let grown = |row: &Row| {
        let growth = (APART - 1.0) / 2.0 * row.height();
        Row { top: row.top - growth, bottom: row.bottom + growth, ..*row }
    };
    rows.iter().map(grown).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::networks::Region;

    fn sighting(text: &str, x: f32, y: f32, height: f32, lean: f32) -> Sighting {
        let region = Region { x, y, width: text.len() as f32 * height * 0.5, height, lean };
        Sighting { region, text: text.to_owned(), confidence: 0.95 }
    }

    fn guesses_of(sightings: &[Sighting], waits: bool) -> Vec<Guess> {
        guesses(sightings, 1920.0, 1080.0, waits)
    }

    #[test]
    fn options_are_offered_only_while_the_game_waits() {
        let options = [
            sighting("Open the door", 960.0, 200.0, 40.0, 0.0),
            sighting("Go away", 958.0, 300.0, 41.0, 0.0),
            sighting("Ask what it wants", 961.0, 400.0, 40.0, 0.0),
        ];
        assert_eq!(guesses_of(&options, true), [Guess::Is(Kind::Choice); 3]);
        assert_eq!(guesses_of(&options, false), [Guess::List; 3]);
        assert_eq!(guesses_of(&options[..1], true), [Guess::Is(Kind::Caption)], "one line is no choice");
    }

    #[test]
    fn a_sound_leans_or_stands_large_where_nothing_else_would() {
        let sightings = [
            sighting("CRASH", 500.0, 300.0, 90.0, 0.2),
            sighting("THUD", 1500.0, 500.0, 80.0, 0.0),
            sighting("Chapter 3", 960.0, 360.0, 80.0, 0.0),
            sighting("Day 12", 100.0, 30.0, 24.0, 0.0),
        ];
        let (sound, caption) = (Guess::MayBe(Kind::Sound), Guess::MayBe(Kind::Caption));
        assert_eq!(guesses_of(&sightings, true), [sound, sound, caption, caption]);
    }
    #[test]
    fn a_small_word_in_the_middle_of_the_scene_is_none() {
        let story = sighting("story", 700.0, 620.0, 40.0, 0.0);
        let number = sighting("12", 960.0, 500.0, 90.0, 0.0);
        let unsure = Sighting { confidence: 0.78, ..sighting("THUD", 500.0, 300.0, 90.0, 0.2) };
        assert_eq!(guesses_of(&[story, number, unsure], true), [Guess::Nothing; 3]);
    }
}
