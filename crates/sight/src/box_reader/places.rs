//! Where the text of a game begins, and whether something lies on top of its box.
//!
//! A box has one or two places at which the first line of a page stands. A list of old lines, a menu for
//! saving or a map that covers the box has its words somewhere else, and shows them all at once, while the
//! game types its story. Whoever listens wants to hear nothing of them.

use std::time::Duration;

use locutura_core::Moment;

use crate::layout::Row;

/// After so many pages the places are known.
const ENOUGH: u8 = 3;
/// So many places are remembered: with a name and without, narration and speech.
const MOST: usize = 6;
/// A page that is not typed shows so much, in em, within so short a time.
const AT_ONCE: f32 = 6.0;
const SOON: Duration = Duration::from_millis(150);

/// The places of first lines.
#[derive(Debug, Default)]
pub(super) struct Places {
    /// The top of the line, and the size of its letters.
    known: Vec<(f32, f32)>,
    pages: u8,
    /// Whether something lies on the box.
    covered: bool,
}

impl Places {
    /// Notes the first line of a page that could be read and was typed. The title of the game was not.
    pub(super) fn note(&mut self, first: &Row, em: f32) {
        self.pages = self.pages.saturating_add(1);
        if !self.is_known(first, em) {
            self.known.insert(0, (first.top, em));
            self.known.truncate(MOST);
        }
    }

    /// Whether what stands in the box now is not the story. `begun` is when the page began, `ink` how much
    /// there is of it in em, and `types` whether the game writes its texts letter by letter.
    pub(super) fn are_covered(
        &mut self,
        first: Option<&Row>,
        em: f32,
        (begun, at): (Option<Moment>, Moment),
        ink: f32,
        types: bool,
    ) -> bool {
        let Some(first) = first.filter(|_| types && self.pages >= ENOUGH) else {
            self.covered = false;
            return false;
        };
        let at_once = ink > AT_ONCE && begun.is_none_or(|begun| at.since(begun) < SOON);
        self.covered = !self.is_known(first, em) && (self.covered || at_once);
        self.covered
    }

    /// Lines that are centred begin elsewhere every time, but at the same height. Much larger letters are
    /// those of a title.
    fn is_known(&self, first: &Row, em: f32) -> bool {
        self.known
            .iter()
            .any(|(top, usual)| (top - first.top).abs() < 0.5 * usual && (0.66..1.5).contains(&(em / usual)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f32 = 20.0;

    fn line(top: f32) -> Row {
        Row { left: 40.0, top, right: 400.0, bottom: top + EM }
    }

    fn at(millis: u64) -> Moment {
        Moment::from_millis(millis)
    }

    fn known() -> Places {
        let mut places = Places::default();
        for top in [10.0, 12.0, 11.0] {
            places.note(&line(top), EM);
        }
        places
    }

    #[test]
    fn a_menu_on_top_of_the_box_is_not_the_story() {
        let mut places = known();
        let menu = line(60.0);
        assert!(places.are_covered(Some(&menu), EM, (None, at(0)), 30.0, true));
        assert!(places.are_covered(Some(&menu), EM, (None, at(9000)), 30.0, true), "as long as it is there");
        assert!(!places.are_covered(Some(&line(10.0)), EM, (None, at(9100)), 1.0, true), "the text is back");
    }

    #[test]
    fn the_title_of_the_game_is_not_the_story_either() {
        let title = Row { bottom: 60.0, ..line(14.0) };
        assert!(known().are_covered(Some(&title), 2.0 * EM, (None, at(0)), 12.0, true));
    }

    #[test]
    fn text_that_is_typed_belongs_to_the_story_wherever_it_stands() {
        let mut places = known();
        assert!(!places.are_covered(Some(&line(60.0)), EM, (None, at(0)), 1.0, true));
        assert!(!places.are_covered(Some(&line(60.0)), EM, (Some(at(0)), at(900)), 20.0, true));
        assert!(
            !places.are_covered(Some(&line(60.0)), EM, (None, at(0)), 30.0, false),
            "nothing is typed here"
        );
    }

    #[test]
    fn at_first_nobody_knows_where_the_text_belongs() {
        let mut places = Places::default();
        places.note(&line(10.0), EM);
        assert!(!places.are_covered(Some(&line(60.0)), EM, (None, at(0)), 30.0, true));
    }
}
