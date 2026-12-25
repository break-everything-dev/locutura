use locutura_core::Kind;

use super::Sighting;
use crate::layout::{Row, stacks};

/// Says of each text what it probably is.
///
/// Options are several lines of one size below each other in the middle of the picture, while the game
/// waits. Titles, places and times stand level, and either in the middle or at the edge. What leans, or
/// is written large where nothing else would be, is a sound.
pub(super) fn kinds(sightings: &[Sighting], width: f32, height: f32, waits: bool) -> Vec<Kind> {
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
        waits && list.is_some_and(|list| list.rows.len() > 1 && list.rows.iter().all(in_the_middle))
    };
    let kind = |(row, sighting): (&Row, &Sighting)| {
        let words = sighting.text.split_whitespace().count();
        let centred = (row.middle() / width - 0.5).abs() < 0.04;
        let at_the_edge = row.centre() < 0.08 * height || row.centre() > 0.92 * height;
        let large = row.height() > 0.045 * height;
        match () {
            () if !sighting.region.is_level() => Kind::Sound,
            () if is_option(row) => Kind::Choice,
            () if at_the_edge || centred || words > 3 || !large => Kind::Caption,
            () => Kind::Sound,
        }
    };
    rows.iter().zip(sightings).map(kind).collect()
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
        Sighting { region, text: text.to_owned() }
    }

    fn kinds_of(sightings: &[Sighting], waits: bool) -> Vec<Kind> {
        kinds(sightings, 1920.0, 1080.0, waits)
    }

    #[test]
    fn options_are_offered_only_while_the_game_waits() {
        let options = [
            sighting("Open the door", 960.0, 200.0, 40.0, 0.0),
            sighting("Go away", 958.0, 300.0, 41.0, 0.0),
            sighting("Ask what it wants", 961.0, 400.0, 40.0, 0.0),
        ];
        assert_eq!(kinds_of(&options, true), [Kind::Choice; 3]);
        assert_eq!(kinds_of(&options, false), [Kind::Caption; 3]);
        assert_eq!(kinds_of(&options[..1], true), [Kind::Caption], "one line is no choice");
    }

    #[test]
    fn a_sound_leans_or_stands_large_where_nothing_else_would() {
        let sightings = [
            sighting("CRASH", 500.0, 300.0, 90.0, 0.2),
            sighting("THUD", 1500.0, 500.0, 80.0, 0.0),
            sighting("Chapter 3", 960.0, 360.0, 80.0, 0.0),
            sighting("Day 12", 100.0, 30.0, 24.0, 0.0),
        ];
        assert_eq!(kinds_of(&sightings, true), [Kind::Sound, Kind::Sound, Kind::Caption, Kind::Caption]);
    }
}
