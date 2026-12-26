//! What belongs to the game as a program and not to its story: rows of buttons, menus, notes that
//! something has been saved. Nobody wants to have that read aloud.

use super::Sighting;
use super::controls::is_control;
use crate::layout::{Row, has_menu, page_of_text};

/// So many short labels beside each other are buttons, whatever they say.
const IN_A_ROW: usize = 3;
/// Labels are not longer than this, in words.
const LABEL: usize = 2;
/// Texts outside the box and its buttons from which on a picture is a list, a menu or a page of text. An
/// option or two, a title and a sound are fewer.
const FULL: usize = 9;
/// Buttons from which on it is a menu.
const BUTTONS: usize = 4;
/// So many rows are remembered.
const MOST: usize = 12;

/// Where the furniture of a game stands.
#[derive(Debug, Default)]
pub(super) struct Furniture {
    /// Rows of buttons that were seen before. What stands in one of them later belongs to it.
    known: Vec<Row>,
}

impl Furniture {
    /// Leaves out what belongs to the furniture. Nothing if the whole picture is a menu or a page of text.
    pub(super) fn without(
        &mut self,
        sightings: Vec<Sighting>,
        (width, height): (f32, f32),
    ) -> Option<Vec<Sighting>> {
        let rows: Vec<Row> = sightings.iter().map(|sighting| Row::from(&sighting.region)).collect();
        let is_button: Vec<bool> = sightings.iter().map(|sighting| is_control(&sighting.text)).collect();
        let mut is_known: Vec<bool> = rows.iter().map(|row| self.is_known(row)).collect();
        let mut new_buttons = 0;
        for (at, row) in rows.iter().enumerate() {
            if is_known[at] {
                continue;
            }
            let beside = |other: &usize| is_beside(row, &rows[*other]);
            let labels = (0..rows.len()).filter(beside).filter(|&other| sightings[other].words() <= LABEL);
            let labels: Vec<usize> = labels.collect();
            let buttons = labels.iter().filter(|&&label| is_button[label]).count();
            // Two short sounds may stand beside each other, so one of the labels has to be a button.
            let is_row =
                labels.len() >= IN_A_ROW && (buttons > 0 || row.height() < 0.8 * usual_height(&rows));
            if is_button[at] || is_row {
                is_known[at] = true;
                new_buttons += usize::from(is_button[at]);
            }
            if is_row || (is_button[at] && buttons > 1) {
                self.remember(row);
            }
        }
        // A button that stands below others in a menu is no row, and the menu will be gone soon.
        let others = is_known.iter().filter(|known| !**known).count();
        let is_full =
            others >= FULL || has_menu(&rows, height) || page_of_text(&rows, width, height).is_some();
        if is_full || new_buttons >= BUTTONS && !self.has_all(&rows, &is_button) {
            return None;
        }
        let kept = sightings.into_iter().zip(is_known).filter(|(_, known)| !known);
        Some(kept.map(|(sighting, _)| sighting).collect())
    }

    fn is_known(&self, row: &Row) -> bool {
        self.known.iter().any(|known| is_beside(known, row))
    }

    fn remember(&mut self, row: &Row) {
        if !self.is_known(row) {
            self.known.insert(0, *row);
            self.known.truncate(MOST);
        }
    }

    /// Whether all buttons stand in rows, as they do beside a text box, and not in a list.
    fn has_all(&self, rows: &[Row], is_button: &[bool]) -> bool {
        rows.iter().zip(is_button).filter(|(_, button)| **button).all(|(row, _)| self.is_known(row))
    }
}

/// Whether two texts of about the same size stand on the same line.
fn is_beside(one: &Row, other: &Row) -> bool {
    let height = one.height().max(other.height());
    (one.centre() - other.centre()).abs() < 0.4 * height && one.height().min(other.height()) > 0.5 * height
}

/// The height that most of the text has.
fn usual_height(rows: &[Row]) -> f32 {
    let mut heights: Vec<f32> = rows.iter().map(Row::height).collect();
    heights.sort_by(f32::total_cmp);
    heights.get(heights.len() / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::networks::Region;

    fn at(text: &str, x: f32, y: f32) -> Sighting {
        let region = Region { x, y, width: text.len() as f32 * 9.0, height: 20.0, lean: 0.0 };
        Sighting { region, text: text.to_owned(), confidence: 0.99 }
    }

    fn left(furniture: &mut Furniture, sightings: &[Sighting]) -> Option<Vec<String>> {
        let kept = furniture.without(sightings.to_vec(), (1280.0, 720.0))?;
        Some(kept.into_iter().map(|sighting| sighting.text).collect())
    }

    #[test]
    fn the_row_of_buttons_under_the_box_is_never_read() {
        let mut furniture = Furniture::default();
        let row = [at("Back", 400.0, 700.0), at("Q.Save", 500.0, 701.0), at("Prefs", 600.0, 699.0)];
        let mut all = row.to_vec();
        all.push(at("The old stairs", 640.0, 200.0));
        assert_eq!(left(&mut furniture, &all), Some(vec!["The old stairs".to_owned()]));
        // One of them alone, and one that is read wrongly, stand in the same row.
        for text in ["Prefs", "Q.Loao", "Skp"] {
            assert_eq!(left(&mut furniture, &[at(text, 560.0, 700.0)]), Some(vec![]), "{text}");
        }
    }

    #[test]
    fn a_menu_says_nothing() {
        let mut furniture = Furniture::default();
        let title: Vec<_> = ["Start", "Load", "Preferences", "Help", "Quit", "Calder Point"]
            .iter()
            .enumerate()
            .map(|(at_line, text)| at(text, 100.0, 270.0 + 34.0 * at_line as f32))
            .collect();
        assert_eq!(left(&mut furniture, &title), None);
        let history: Vec<_> =
            (0..12).map(|line| at("What somebody said", 500.0, 40.0 + 50.0 * line as f32)).collect();
        assert_eq!(left(&mut furniture, &history), None);
    }

    #[test]
    fn options_and_sounds_are_no_furniture() {
        let mut furniture = Furniture::default();
        let story = [at("Stay", 640.0, 200.0), at("Leave", 640.0, 260.0), at("CRASH", 300.0, 400.0)];
        assert_eq!(left(&mut furniture, &story).map(|kept| kept.len()), Some(3));
    }
}
