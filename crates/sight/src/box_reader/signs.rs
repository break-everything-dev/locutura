//! Pages on which there is not a single letter: "...", "\u{2014}" and the like.
//!
//! Visual novels are full of them: somebody is silent. Nobody says such a page aloud, but it is a page. Whoever
//! waits for it to be complete would wait for ever if it were taken for an empty box. Dots are lower than any line
//! of letters, and "!" without neighbours is read as "1", so all of them are told by their shape. They are looked
//! for where the first line of a page begins, and nowhere else.

use std::time::Duration;

use locutura_core::Moment;

use crate::ink::{Mark, Shape};
use crate::layout::Row;

/// Dots have to stand still for so long. What is left of a page that is just vanishing does not, and dots
/// that are typed one after the other are complete by then.
const STANDS: Duration = Duration::from_millis(300);
/// The name is not looked at more often than this while a sign stands there.
const ASKS: Duration = Duration::from_millis(500);
/// More dots than this are a pattern.
const MOST: usize = 12;
/// So many places where pages begin are remembered: with a name and without, or line by line.
const PLACES: usize = 4;

/// What stands on a page without letters.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sign {
    pub(super) text: String,
    pub(super) place: Row,
}

/// Looks for signs, and remembers where they could stand.
#[derive(Debug, Default)]
pub(super) struct Signs {
    /// The first lines of pages with letters, and the size of those.
    begins: Vec<(Row, f32)>,
    /// What stands there, and since when it has not changed.
    now: Option<(Sign, Moment)>,
    /// Whether it has been said that it stands there.
    is_told: bool,
    /// When the name was last looked at since then.
    asked: Moment,
    /// Whether it has to be looked at again because something has changed.
    is_asking: bool,
}

impl Sign {
    /// Whether this may be the same page as before: another mark was typed, or the sign for "next" is one
    /// that looks like a dash. Otherwise the game shows its texts all at once, and this is the next one.
    fn goes_on_from(&self, before: &Self) -> bool {
        let grows = self.place.width() > before.place.width() - 3.0;
        let (text, earlier) = (&self.text, &before.text);
        (grows && text.starts_with(earlier)) || (text != earlier && earlier.starts_with(text))
    }
}

/// What has become of the page.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Seen {
    /// There is no sign, or not yet for long enough.
    Nothing,
    /// A page with nothing but this is complete.
    New(Sign),
    /// It is still there.
    Same,
    /// It has gone, after it had been told.
    Gone,
}

impl Signs {
    /// Notes the first line of a page that was read well.
    pub(super) fn note(&mut self, first: Row, em: f32) {
        self.begins.retain(|(row, _)| (row.top - first.top).abs() > 0.3 * em);
        self.begins.insert(0, (first, em));
        self.begins.truncate(PLACES);
    }

    /// Takes note of what stands in the box, if that is a sign and nothing else.
    pub(super) fn see(&mut self, sign: Option<Sign>, at: Moment) -> Seen {
        let Some(sign) = sign else {
            self.now = None;
            return if std::mem::take(&mut self.is_told) { Seen::Gone } else { Seen::Nothing };
        };
        let is_same = |before: &Sign| {
            before.text == sign.text
                && (before.place.left - sign.place.left).abs() < 3.0
                && (before.place.right - sign.place.right).abs() < 3.0
        };
        match &self.now {
            Some((before, since)) if is_same(before) => {
                if self.is_told {
                    Seen::Same
                } else if at.since(*since) >= STANDS {
                    Seen::New(sign)
                } else {
                    Seen::Nothing
                }
            }
            before => {
                self.is_told &= before.as_ref().is_some_and(|(before, _)| sign.goes_on_from(before));
                self.now = Some((sign, at));
                if self.is_told { Seen::Same } else { Seen::Nothing }
            }
        }
    }

    /// The sign has been handed out.
    pub(super) const fn told(&mut self, at: Moment) {
        (self.is_told, self.asked, self.is_asking) = (true, at, false);
    }

    /// Whether it has been said that a sign stands there.
    pub(super) const fn are_told(&self) -> bool {
        self.is_told
    }

    /// Something has changed while the sign stood there. Returns whether to look at the name: two people may be
    /// silent one after the other, and in games that show their texts all at once only the name tells. Now and
    /// then is enough, because a moving picture may shine through the plate.
    pub(super) fn may_be_of_another(&mut self, at: Moment) -> bool {
        let is_time = at.since(self.asked) >= ASKS;
        self.is_asking = !is_time;
        if is_time {
            self.asked = at;
        }
        is_time
    }

    /// Somebody else is silent now. The same marks are a new page.
    pub(super) const fn begin_anew(&mut self) {
        self.is_told = false;
    }

    pub(super) const fn are_there(&self) -> bool {
        self.now.is_some()
    }

    /// When to look again although nothing changes.
    pub(super) fn due(&self) -> Option<Moment> {
        let (_, since) = self.now.as_ref()?;
        if self.is_told { self.is_asking.then(|| self.asked + ASKS) } else { Some(*since + STANDS) }
    }

    /// Whether a line that has just appeared stands where the sign stood: then the text goes on.
    pub(super) fn began(&self, line: &Row) -> bool {
        self.now.as_ref().is_some_and(|(sign, _)| {
            (sign.place.left - line.left).abs() < line.height()
                && (line.top..=line.bottom).contains(&sign.place.centre())
        })
    }

    /// The sign that stands in one of the places, if there is one. `marks` says what stands where a line
    /// begins that high with letters of that size.
    pub(super) fn find(&self, mut marks: impl FnMut(f32, f32) -> Vec<Mark>) -> Option<Sign> {
        self.begins.iter().find_map(|(line, em)| sign_at(line, *em, &marks(line.top, *em)))
    }
}

/// The sign that stands where a line begins, if there is nothing else close to it.
fn sign_at(line: &Row, em: f32, marks: &[Mark]) -> Option<Sign> {
    /// What is further apart than this does not belong together, in em.
    const APART: f32 = 1.2;
    /// So many other marks may stand on the same level: a sign for "next", and a speck or two.
    const OTHERS: usize = 4;

    let belong_together = |one: &Mark, next: &Mark| next.place.left - one.place.right < APART * em;
    let mut signs = marks.chunk_by(belong_together).filter_map(|group| {
        // The sign for "next" may follow the text closely.
        let group = match group {
            [rest @ .., last, next]
                if next.shape == Shape::Other && next.place.left - last.place.right > 0.2 * em =>
            {
                &group[..=rest.len()]
            }
            _ => group,
        };
        let (first, last) = (group.first()?.place, group.last()?.place);
        let place = Row {
            left: first.left,
            top: group.iter().map(|mark| mark.place.top).fold(f32::MAX, f32::min),
            right: last.right,
            bottom: group.iter().map(|mark| mark.place.bottom).fold(0.0, f32::max),
        };
        // One dot alone could be anything, so it has to be in its place exactly, and nothing but a sign for
        // "next" may stand on the same level.
        let is_one_dot = matches!(group, [Mark { shape: Shape::Dot, .. }]);
        let (most, others) = if is_one_dot { (0.4, 1) } else { (0.9, OTHERS) };
        if marks.len() > group.len() + others {
            return None;
        }
        let near = |one: f32, other: f32| (one - other).abs() < most * em;
        let in_place = near(place.left, line.left) || near(place.middle(), line.middle());
        Some(Sign { text: text(group, em).filter(|_| in_place)?, place })
    });
    signs.next()
}

/// How a voice would have to say it, if it could: without what stands round it, and any dots as "\u{2026}".
/// Nothing if this is a text.
fn text(group: &[Mark], em: f32) -> Option<String> {
    let count = |shape| group.iter().filter(|mark| mark.shape == shape).count();
    let is_held = (count(Shape::Opens), count(Shape::Closes)) == (1, 1)
        && matches!(group, [Mark { shape: Shape::Opens, .. }, .., Mark { shape: Shape::Closes, .. }]);
    let mut text = String::new();
    for same in group.chunk_by(|one, next| one.shape == next.shape) {
        match same[0].shape {
            Shape::Dot if are_dots(same, em) => text.push('\u{2026}'),
            Shape::Dash => text.push('\u{2014}'),
            Shape::Exclamation => text.extend(same.iter().map(|_| '!')),
            Shape::Question => text.extend(same.iter().map(|_| '?')),
            Shape::Quotation => {}
            Shape::Opens | Shape::Closes if is_held => {}
            Shape::Dot | Shape::Opens | Shape::Closes | Shape::Other => return None,
        }
    }
    (!text.is_empty()).then_some(text)
}

/// Whether these are full stops of the same size on the same level. What is left of letters is not.
fn are_dots(marks: &[Mark], em: f32) -> bool {
    let rows = || marks.iter().map(|mark| mark.place);
    let gaps = marks.windows(2).map(|two| two[1].place.left - two[0].place.right);
    let (smallest, largest) = span(rows().map(|row| row.width().max(row.height())));
    let (highest, lowest) = span(rows().map(|row| row.centre()));
    let (narrowest, widest) = span(gaps);
    // Edges are blurred, so small dots may differ by a pixel or two.
    marks.len() <= MOST
        && lowest - highest < 0.12 * em
        && largest <= (1.8 * smallest).max(smallest + 2.0)
        && widest <= (1.7 * narrowest).max(narrowest + 2.0)
}

/// The least and the most.
fn span(of: impl Iterator<Item = f32>) -> (f32, f32) {
    of.fold((f32::MAX, 0.0), |(least, most), one| (least.min(one), most.max(one)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f32 = 20.0;

    /// The first line of the page before.
    fn known() -> Signs {
        let mut signs = Signs::default();
        signs.note(Row { left: 40.0, top: 10.0, right: 300.0, bottom: 30.0 }, EM);
        signs
    }

    /// Marks one after the other from `left` on: "." and "-" for dots and dashes, "x" for a letter, and a
    /// blank for a gap.
    fn marks(left: f32, text: &str) -> Vec<Mark> {
        let mark = |(at, letter): (usize, char)| {
            let (shape, width, top, bottom) = match letter {
                '.' => (Shape::Dot, 3.0, 23.0, 26.0),
                '-' => (Shape::Dash, 12.0, 18.0, 20.0),
                '!' => (Shape::Exclamation, 3.0, 10.0, 26.0),
                '?' => (Shape::Question, 8.0, 10.0, 26.0),
                '"' => (Shape::Quotation, 3.0, 10.0, 15.0),
                '(' => (Shape::Opens, 5.0, 9.0, 30.0),
                ')' => (Shape::Closes, 5.0, 9.0, 30.0),
                ' ' => return None,
                _ => (Shape::Other, 9.0, 10.0, 26.0),
            };
            let left = left + 14.0 * at as f32;
            Some(Mark { place: Row { left, top, right: left + width, bottom }, shape })
        };
        text.chars().enumerate().filter_map(mark).collect()
    }

    fn sign(marks: &[Mark]) -> Option<String> {
        known().find(|_, _| marks.to_vec()).map(|sign| sign.text)
    }

    #[test]
    fn dots_where_a_page_begins_are_a_page() {
        for count in [1, 2, 3, 6, 8] {
            assert_eq!(sign(&marks(40.0, &".".repeat(count))).as_deref(), Some("\u{2026}"), "{count}");
        }
        assert_eq!(sign(&marks(154.0, "...")).as_deref(), Some("\u{2026}"), "centred");
    }

    #[test]
    fn a_page_without_letters_is_told_without_what_stands_round_it() {
        let signs = [
            ("-", "\u{2014}"),
            ("!", "!"),
            ("?!", "?!"),
            ("...!", "\u{2026}!"),
            ("(...)", "\u{2026}"),
            ("\"\"...\"\"", "\u{2026}"),
            ("(?)", "?"),
            ("... x", "\u{2026}"),
        ];
        for (page, told) in signs {
            assert_eq!(sign(&marks(40.0, page)).as_deref(), Some(told), "{page}");
        }
    }

    #[test]
    fn other_small_marks_are_none() {
        assert_eq!(sign(&marks(500.0, "...")), None, "a sign for \"next\" that is made of dots");
        for text in ["x", ".x.", "...xx", "(", "(.", "\"\"", "()", "x..."] {
            assert_eq!(sign(&marks(40.0, text)), None, "{text}");
        }
        let mut odd = marks(40.0, "...");
        odd[1].place.top -= 8.0;
        assert_eq!(sign(&odd), None, "what is left of letters");
        odd = marks(40.0, "....");
        odd.remove(1);
        assert_eq!(sign(&odd), None, "what is left of letters");
    }

    #[test]
    fn a_sign_is_told_once_and_not_before_it_stands_still() {
        let mut signs = known();
        let at = Moment::from_millis;
        let see = |signs: &mut Signs, dots: &str, millis| {
            let sign = signs.find(|_, _| marks(40.0, dots));
            signs.see(sign, at(millis))
        };
        for (dots, millis) in [(".", 200), ("..", 400), ("...", 600)] {
            assert_eq!(see(&mut signs, dots, millis), Seen::Nothing);
        }
        assert_eq!(signs.due(), Some(at(900)));
        assert!(matches!(see(&mut signs, "...", 900), Seen::New(_)));
        signs.told(at(900));
        assert_eq!(see(&mut signs, "...", 5000), Seen::Same);
        assert_eq!(see(&mut signs, "....", 5100), Seen::Same, "one more dot is no new page");
        assert_eq!(see(&mut signs, "", 6000), Seen::Gone);
        assert_eq!(see(&mut signs, "", 6100), Seen::Nothing);
    }

    #[test]
    fn another_sign_without_a_pause_is_the_next_page() {
        for (before, after, is_same) in
            [("...", "...!", true), ("...-", "...", true), ("...", "?", false), ("......", "...", false)]
        {
            let mut signs = known();
            let mut see = |page: &str, millis| {
                let sign = signs.find(|_, _| marks(40.0, page));
                let seen = signs.see(sign, Moment::from_millis(millis));
                if matches!(seen, Seen::New(_)) {
                    signs.told(Moment::from_millis(millis));
                }
                seen
            };
            see(before, 0);
            assert!(matches!(see(before, 400), Seen::New(_)));
            see(after, 1000);
            let seen = see(after, 1400);
            assert_eq!(matches!(seen, Seen::New(_)), !is_same, "{before} and {after}: {seen:?}");
        }
    }
}
