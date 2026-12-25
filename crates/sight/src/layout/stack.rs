use locutura_core::{Picture, PixelArea};

use crate::networks::Region;

/// A line of text on a picture, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Row {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

/// Rows that belong to one text, from top to bottom. Never empty.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Stack {
    pub(crate) rows: Vec<Row>,
}

/// Puts together what the detector has found in pieces on one line. Slanted text is left out.
pub(crate) fn rows(regions: &[Region]) -> Vec<Row> {
    let mut pieces: Vec<Row> = regions.iter().filter(|region| region.is_level()).map(Row::from).collect();
    pieces.sort_by(|one, other| one.left.total_cmp(&other.left));
    let mut rows: Vec<Row> = Vec::new();
    for piece in pieces {
        match rows.iter_mut().find(|row| row.goes_on_with(&piece)) {
            Some(row) => {
                row.top = row.top.min(piece.top);
                row.right = row.right.max(piece.right);
                row.bottom = row.bottom.max(piece.bottom);
            }
            None => rows.push(piece),
        }
    }
    rows.sort_by(|one, other| one.top.total_cmp(&other.top));
    rows
}

/// Sorts rows into texts: letters of about the same size, one below the other at an even distance, with
/// the same beginning or the same middle.
pub(crate) fn stacks(rows: &[Row]) -> Vec<Stack> {
    let mut stacks: Vec<Stack> = Vec::new();
    for row in rows {
        match stacks.iter_mut().find(|stack| stack.goes_on_with(row)) {
            Some(stack) => stack.rows.push(*row),
            None => stacks.push(Stack { rows: vec![*row] }),
        }
    }
    stacks
}

impl Row {
    pub(crate) const fn width(&self) -> f32 {
        self.right - self.left
    }

    pub(crate) const fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub(crate) const fn middle(&self) -> f32 {
        f32::midpoint(self.left, self.right)
    }

    pub(crate) const fn centre(&self) -> f32 {
        f32::midpoint(self.top, self.bottom)
    }

    /// The pixels it covers in a picture. Nothing if it lies outside.
    pub(crate) fn area(&self, picture: &Picture) -> Option<PixelArea> {
        let along = |from: f32, to: f32, length: u32| {
            let from = from.max(0.0) as u32;
            let to = (to.ceil().max(0.0) as u32).min(length);
            (to > from).then(|| (from, to - from))
        };
        let (left, width) = along(self.left, self.right, picture.width())?;
        let (top, height) = along(self.top, self.bottom, picture.height())?;
        Some(PixelArea { left, top, width, height })
    }

    /// How many pixels of height two rows share.
    pub(crate) fn shared(&self, other: &Self) -> f32 {
        (self.bottom.min(other.bottom) - self.top.max(other.top)).max(0.0)
    }

    /// Whether a piece to the right is part of the same line.
    fn goes_on_with(&self, piece: &Self) -> bool {
        let (low, high) = (self.height().min(piece.height()), self.height().max(piece.height()));
        self.shared(piece) > 0.6 * low && piece.left - self.right < 1.2 * low && high < 1.6 * low
    }
}

impl From<&Region> for Row {
    fn from(region: &Region) -> Self {
        Self { left: region.left(), top: region.top(), right: region.right(), bottom: region.bottom() }
    }
}

impl Stack {
    /// The usual height of its rows.
    pub(crate) fn height(&self) -> f32 {
        let mut heights: Vec<f32> = self.rows.iter().map(Row::height).collect();
        heights.sort_by(f32::total_cmp);
        heights[heights.len() / 2]
    }

    pub(crate) fn left(&self) -> f32 {
        self.rows.iter().map(|row| row.left).fold(f32::MAX, f32::min)
    }

    pub(crate) fn right(&self) -> f32 {
        self.rows.iter().map(|row| row.right).fold(f32::MIN, f32::max)
    }

    pub(crate) fn top(&self) -> f32 {
        self.rows[0].top
    }

    pub(crate) fn bottom(&self) -> f32 {
        self.rows[self.rows.len() - 1].bottom
    }

    /// Whether its rows have the same middle rather than the same beginning. One row alone does not tell.
    pub(crate) fn is_centred(&self) -> bool {
        let spread = |place: fn(&Row) -> f32| {
            let places = self.rows.iter().map(place);
            places.clone().fold(f32::MIN, f32::max) - places.fold(f32::MAX, f32::min)
        };
        let half = 0.5 * self.height();
        self.rows.len() > 1 && spread(Row::middle) < half && spread(|row| row.left) > half
    }

    fn goes_on_with(&self, row: &Row) -> bool {
        let last = &self.rows[self.rows.len() - 1];
        let height = last.height();
        let distance = row.centre() - last.centre();
        (0.65..1.5).contains(&(row.height() / height))
            && (0.7 * height..2.3 * height).contains(&distance)
            && ((row.left - last.left).abs() < 1.3 * height
                || (row.middle() - last.middle()).abs() < 1.5 * height)
    }

    /// What the first row is. A line that was broken because the next word did not fit is nearly full.
    /// One that is much shorter than a later one was not broken, so it may be the name of whoever
    /// speaks. If it also stands apart from the rest, it is one.
    pub(crate) fn first_row(&self) -> FirstRow {
        /// No name is longer, in heights of a row.
        const LONGEST: f32 = 16.0;
        /// A page of more lines fills the screen, and paragraphs begin and end anywhere on it.
        const MOST_LINES: usize = 5;

        let [first, text @ ..] = self.rows.as_slice() else { return FirstRow::Text };
        let Some(second) = text.first() else { return FirstRow::Text };
        if text.len() > MOST_LINES || first.width() > LONGEST * self.height() {
            return FirstRow::Text;
        }
        let distances = || text.windows(2).map(|two| two[1].centre() - two[0].centre());
        let (closest, farthest) = (distances().fold(f32::MAX, f32::min), distances().fold(0.0, f32::max));
        let to_second = second.centre() - first.centre();
        let longest = text.iter().map(Row::width).fold(0.0, f32::max);
        if text.len() > 1 && to_second > 1.35 * closest && farthest < 1.2 * closest {
            FirstRow::Name
        } else if first.width() < 0.75 * longest {
            FirstRow::PerhapsName
        } else {
            FirstRow::Text
        }
    }

    /// Takes the first row off if it may be a name.
    pub(crate) fn take_name(&mut self) -> Option<Row> {
        (self.first_row() != FirstRow::Text).then(|| self.rows.remove(0))
    }
}

/// What the first row of a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstRow {
    Text,
    /// A name, or a short line of text. One page cannot tell.
    PerhapsName,
    Name,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(left: f32, top: f32, width: f32) -> Row {
        Row { left, top, right: left + width, bottom: top + 20.0 }
    }

    #[test]
    fn pieces_of_a_line_come_together() {
        let region = |x: f32, y: f32, width: f32| Region { x, y, width, height: 20.0, lean: 0.0 };
        let rows = rows(&[region(200.0, 41.0, 90.0), region(100.0, 40.0, 100.0), region(100.0, 80.0, 60.0)]);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0].left, rows[0].right), (50.0, 245.0));
    }

    #[test]
    fn a_text_is_told_from_what_stands_around_it() {
        let menu = Row { left: 300.0, top: 200.0, right: 500.0, bottom: 210.0 };
        let stacks =
            stacks(&[row(10.0, 0.0, 80.0), row(100.0, 100.0, 400.0), row(100.0, 130.0, 300.0), menu]);
        assert_eq!(stacks.iter().map(|stack| stack.rows.len()).collect::<Vec<_>>(), [1, 2, 1]);
        assert!(!stacks[1].is_centred());
    }

    #[test]
    fn centred_lines_belong_together() {
        let stacks = stacks(&[row(100.0, 0.0, 400.0), row(200.0, 30.0, 200.0), row(150.0, 60.0, 300.0)]);
        assert_eq!(stacks.len(), 1);
        assert!(stacks[0].is_centred());
    }

    #[test]
    fn a_short_first_line_is_a_name() {
        let mut stack =
            Stack { rows: vec![row(100.0, 0.0, 70.0), row(104.0, 32.0, 500.0), row(104.0, 62.0, 90.0)] };
        assert_eq!(stack.first_row(), FirstRow::PerhapsName, "nothing else sets it apart");
        assert_eq!(stack.take_name().map(|name| name.width()), Some(70.0));
        assert_eq!(stack.rows.len(), 2);
        assert_eq!(stack.take_name(), None, "a full line is text");
    }
    #[test]
    fn a_first_line_that_stands_apart_is_a_name() {
        let apart = [row(100.0, 0.0, 70.0), row(100.0, 46.0, 300.0), row(100.0, 76.0, 90.0)];
        assert_eq!(Stack { rows: apart.to_vec() }.first_row(), FirstRow::Name);
        let paragraphs = [apart[0], apart[1], apart[2], row(100.0, 122.0, 300.0)];
        assert_eq!(Stack { rows: paragraphs.to_vec() }.first_row(), FirstRow::PerhapsName);
    }

    #[test]
    fn a_page_of_many_lines_has_no_name() {
        let rows = (0..8).map(|at| row(100.0, 30.0 * at as f32, 100.0 + 50.0 * at as f32));
        assert_eq!(Stack { rows: rows.collect() }.first_row(), FirstRow::Text);
    }
}
