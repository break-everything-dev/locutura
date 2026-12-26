use super::{FirstRow, Row, Stack, rows, stacks};
use crate::networks::Region;

/// What stands where in the text box.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct InBox {
    /// Where lines begin, and where their middle is if they are centred.
    left: f32,
    middle: Option<f32>,
    /// Small texts that are not part of the story, such as "Save" and "Skip".
    furniture: Vec<Row>,
    /// A row of buttons at the foot of the box. It stays, even if the detector overlooks it once.
    buttons: Option<Row>,
    /// The line above the text with the name of whoever speaks.
    pub(crate) name: Option<Row>,
    /// A short first line that may be a name, and on how many pages more there was one than there was
    /// none. To read a name aloud once or twice does no harm. To leave out a line of the story does.
    perhaps: Option<(Row, u8)>,
}

/// What a line in the box is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Text,
    /// It stands where names stand, and is short enough.
    Name,
    Other,
}

/// No name is longer, in heights of a line.
const LONGEST_NAME: f32 = 12.0;
/// More lines fill the screen, and there names stand beside the text or nowhere.
const MOST_LINES: usize = 5;

impl InBox {
    /// Sorts what the detector has found on a complete page.
    ///
    /// `buttons` is a row of buttons that was found in the box.
    pub(crate) fn of(regions: &[Region], buttons: Option<Row>) -> Self {
        let rows = rows(regions);
        // Text is larger than what surrounds it, even if there are only a few words of it.
        let weight = |stack: &Stack| {
            let width: f32 = stack.rows.iter().map(Row::width).sum();
            width * stack.height() * stack.height()
        };
        let Some(mut text) =
            stacks(&rows).into_iter().max_by(|one, other| weight(one).total_cmp(&weight(other)))
        else {
            return Self { buttons, ..Self::default() };
        };
        let height = text.height();
        let above = |row: &&Row| {
            let distance = text.top() - row.centre();
            (0.0..2.5 * height).contains(&distance)
                && row.width() < LONGEST_NAME * height
                && (0.6..1.7).contains(&(row.height() / height))
        };
        let is_box = rows.iter().filter(|row| row.height() > 0.72 * height).count() <= MOST_LINES;
        let stands_above = rows
            .iter()
            .filter(above)
            .filter(|_| is_box)
            .max_by(|one, other| one.top.total_cmp(&other.top))
            .copied();
        let first = text.rows[0];
        let (name, perhaps) = match text.first_row() {
            FirstRow::Name => (Some(first), None),
            FirstRow::PerhapsName => (stands_above, Some((first, 0))),
            FirstRow::Text => (stands_above, None),
        };
        if name == Some(first) {
            text.rows.remove(0);
        }
        let is_small = |row: &&Row| row.height() < 0.72 * height && !text.rows.contains(row);
        let furniture = rows.iter().filter(is_small).filter(|row| Some(**row) != name).copied().collect();
        // One line alone may be the first of several centred ones.
        let may_be_centred = text.rows.len() == 1 || text.is_centred();
        let middle =
            may_be_centred.then(|| text.rows.iter().map(Row::middle).sum::<f32>() / text.rows.len() as f32);
        Self { left: text.left(), middle, furniture, buttons, name, perhaps }
    }

    /// Keeps the row of buttons that was known before, if there is no other.
    pub(crate) fn with_buttons_of(mut self, before: &Self) -> Self {
        self.buttons = self.buttons.or(before.buttons);
        self
    }

    /// Takes over what the next complete page shows.
    pub(crate) fn follow(&mut self, regions: &[Region], buttons: Option<Row>) {
        /// Pages with a short first line after which it is believed to be a name.
        const ENOUGH: u8 = 2;
        /// More are not counted, so that a wrong belief ends soon.
        const MOST: u8 = 4;

        let mut now = Self::of(regions, buttons);
        let same_place = |row: &Row, other: &Row| row.shared(other) > 0.5 * row.height().min(other.height());
        now.perhaps = match (self.perhaps, now.perhaps) {
            (Some((before, pages)), Some((row, _))) if same_place(&before, &row) => {
                Some((row, (pages + 1).min(MOST)))
            }
            (Some((before, pages)), None) if pages > 1 => Some((before, pages - 1)),
            (_, new) => new.map(|(row, _)| (row, 1)),
        };
        let believed = now.perhaps.filter(|&(_, pages)| pages >= ENOUGH).map(|(row, _)| row);
        now.name = now.name.or(believed);
        now.buttons = now.buttons.or(self.buttons);
        *self = now;
    }

    /// What a line is. `em` is the size of the letters.
    pub(crate) fn kind(&self, line: &Row, em: f32) -> Kind {
        let covers = |other: &Row| {
            let across = other.right.min(line.right) - other.left.max(line.left);
            other.shared(line) > 0.5 * line.height() && across > 0.5 * line.width()
        };
        let is_name = |name: &Row| {
            name.shared(line) > 0.5 * line.height().min(name.height()) && line.width() < LONGEST_NAME * em
        };
        // One letter alone is the beginning of a line, or else a marker for "next".
        let near = |one: f32, other: f32| (one - other).abs() < 1.5 * em;
        let in_place = line.width() >= 0.9 * em
            || near(line.left, self.left)
            || self.middle.is_some_and(|middle| near(line.middle(), middle));
        let is_button = |row: &Row| row.shared(line) > 0.5 * line.height().min(row.height());
        if self.buttons.as_ref().is_some_and(is_button) {
            Kind::Other
        } else if self.name.as_ref().is_some_and(is_name) {
            Kind::Name
        } else if in_place && !self.furniture.iter().any(covers) {
            Kind::Text
        } else {
            Kind::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f32 = 20.0;

    fn region(left: f32, top: f32, width: f32, height: f32) -> Region {
        Region { x: left + width / 2.0, y: top + height / 2.0, width, height, lean: 0.0 }
    }

    fn line(left: f32, top: f32, width: f32) -> Row {
        Row { left, top, right: left + width, bottom: top + 20.0 }
    }

    #[test]
    fn a_menu_is_no_text() {
        let layout = InBox::of(&[region(50.0, 10.0, 200.0, 26.0), region(300.0, 120.0, 400.0, 12.0)], None);
        assert_eq!(layout.kind(&line(50.0, 10.0, 200.0), EM), Kind::Text);
        assert_eq!(layout.kind(&line(50.0, 40.0, 300.0), EM), Kind::Text, "the next line");
        assert_eq!(layout.kind(&line(310.0, 118.0, 380.0), EM), Kind::Other);
    }

    #[test]
    fn a_short_first_line_is_a_name_if_there_is_one_on_the_next_page_too() {
        let page =
            [region(50.0, 10.0, 90.0, 26.0), region(54.0, 44.0, 500.0, 26.0), region(54.0, 76.0, 60.0, 26.0)];
        let mut layout = InBox::of(&page, None);
        assert_eq!(layout.kind(&line(52.0, 12.0, 120.0), EM), Kind::Text, "one page is no proof");
        layout.follow(&page, None);
        assert_eq!(layout.kind(&line(52.0, 12.0, 120.0), EM), Kind::Text);
        layout.follow(&page, None);
        assert_eq!(layout.kind(&line(52.0, 12.0, 120.0), EM), Kind::Name, "another name");
        assert_eq!(layout.kind(&line(54.0, 12.0, 480.0), EM), Kind::Text, "too long for a name");
        assert_eq!(layout.kind(&line(54.0, 46.0, 100.0), EM), Kind::Text);
        // Pages whose first line is full speak against it.
        for _ in 0..2 {
            layout.follow(&[region(54.0, 10.0, 480.0, 26.0), region(54.0, 44.0, 500.0, 26.0)], None);
        }
        assert_eq!(layout.name, None);
    }

    #[test]
    fn a_line_that_stands_apart_is_a_name_at_once() {
        let page =
            [region(50.0, 10.0, 90.0, 26.0), region(54.0, 56.0, 500.0, 26.0), region(54.0, 88.0, 60.0, 26.0)];
        assert_eq!(InBox::of(&page, None).name.map(|name| name.width()), Some(90.0));
    }

    #[test]
    fn a_marker_is_told_from_the_first_letter_of_a_line() {
        let layout = InBox::of(&[region(50.0, 10.0, 400.0, 26.0)], None);
        assert_eq!(layout.kind(&line(52.0, 40.0, 8.0), EM), Kind::Text);
        assert_eq!(layout.kind(&line(600.0, 90.0, 12.0), EM), Kind::Other);
    }
}
