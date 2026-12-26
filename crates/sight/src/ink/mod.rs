//! Finds lines, words and the edge at which a game is typing, without a network.
//!
//! The picture is looked at through a mask: pixels that have the colour of the letters and stand on a
//! thin stroke. Rows with strokes make bands, one for each line. In a band, columns with ink make
//! stretches, and the empty columns between them are what could be blanks.
//!
//! | File | Rule |
//! |---|---|
//! | `strokes` | which pixels belong to letters, row by row |
//! | `bands` | which rows belong to one line |
//! | `stretches` | where words begin and end in a line |

mod bands;
mod marks;
mod stretches;
mod strokes;
#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::layout::Row;
use locutura_core::{PIXEL, Picture};

pub(crate) use self::marks::{Mark, Shape};
use self::strokes::Strokes;

/// How the letters of a game look. All lengths called "em" are measured in the size of its letters.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Style {
    /// The size of the letters in pixels, from the top of an `l` to the bottom of a `g`.
    pub(crate) em: f32,
    /// The colours they have: that of most letters first, then those of marked words.
    pub(crate) inks: Vec<Ink>,
    /// Empty columns between two words, in em. See [`Style::may_be_blank`].
    pub(crate) blank: f32,
    /// Whether the script does without blanks, as Japanese does. Then only the space that belongs to a
    /// full stop is a wide gap, and letters may have narrow ones inside.
    pub(crate) blankless: bool,
}

/// One colour of letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ink {
    /// Blue, green, red.
    pub(crate) colour: [u8; 3],
    /// How far a thin upright stroke may be from that colour. One that falls between two columns of
    /// pixels has only half of it in each, and an `l` would be taken for a blank.
    pub(crate) loose: u8,
    /// The colour of the outline, if letters have one that has to be there on both sides of a stroke.
    /// That is what tells letters without a box from the picture behind them.
    pub(crate) outline: Option<[u8; 3]>,
}

/// So far may a pixel be from the colour of the letters. Less loses letters that are thin or not quite
/// even, more lets the picture behind the box in.
pub(crate) const TOLERANCE: u8 = 55;

/// Between words, before anything has been learnt: right for most fonts.
pub(crate) const USUAL_BLANK: f32 = 0.24;

impl Style {
    /// Narrower gaps than this, in pixels, are never blanks.
    pub(crate) fn may_be_blank(&self) -> f32 {
        self.em * if self.blankless { 0.04 } else { 0.6 * self.blank }
    }

    /// Gaps of this width are surely blanks. What lies between the two is for the recogniser to say.
    pub(crate) fn surely_blank(&self) -> f32 {
        self.em * if self.blankless { 0.45 } else { 1.25 * self.blank }
    }

    /// Every so many pixels are looked at. Letters of 22 pixels show all that is needed.
    fn step(&self) -> usize {
        ((self.em / 22.0) as usize).max(1)
    }
}

/// Whether letters are still being added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Typing {
    /// Letters at the end may be fading in and look like thin ones. They do not count yet.
    Goes,
    /// What stands at the end is there to stay, however thin.
    Rests,
}

/// A line of text: rows from `top` to `bottom`, in pixels of the picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Band {
    pub(crate) top: u32,
    pub(crate) bottom: u32,
    /// Its stretches are these of all that were found.
    stretches: Range<usize>,
}

/// Columns with ink from `left` to `right`, with no gap between them that could be a blank.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub(crate) left: u32,
    pub(crate) right: u32,
    /// How much ink there is, in pixels of a picture that may have been shrunk. Only good to compare it
    /// with that of another look.
    pub(crate) ink: u32,
    /// Whether it ends with a full stop, a comma or the like. Only known before a blank and at the end of
    /// a line.
    pub(crate) ends_clause: bool,
}

/// Finds ink. Keeps its memory from picture to picture, so that looking costs no allocation.
#[derive(Debug, Default)]
pub(crate) struct Finder {
    strokes: Strokes,
    columns: stretches::Columns,
    rows: Vec<Range<usize>>,
    bands: Vec<Band>,
    stretches: Vec<Stretch>,
}

impl Finder {
    /// Looks at a picture. The result stays until the next look.
    pub(crate) fn find(&mut self, picture: &Picture, style: &Style, typing: Typing) {
        self.bands.clear();
        self.stretches.clear();
        let grid = Grid::of(picture, style);
        if grid.width == 0 || grid.height == 0 {
            return;
        }
        self.strokes.mark(&grid, style);
        bands::find(self.strokes.in_rows(), grid.em, &mut self.rows);
        let step = grid.step as u32;
        for rows in &self.rows {
            let first = self.stretches.len();
            self.columns.collect(&grid, style, &self.strokes, rows.clone(), typing);
            self.columns.stretches(style.may_be_blank() / grid.step as f32, |columns, ink| {
                let stretch = Stretch {
                    left: columns.start as u32 * step,
                    right: (columns.end as u32 * step).min(picture.width()),
                    ink,
                    ends_clause: false,
                };
                self.stretches.push(stretch);
            });
            for at in first..self.stretches.len() {
                let (one, next) = (self.stretches[at], self.stretches.get(at + 1));
                if next.is_none_or(|next| (next.left - one.right) as f32 >= style.surely_blank()) {
                    let columns = (one.left / step) as usize..(one.right / step) as usize;
                    self.stretches[at].ends_clause =
                        self.strokes.end_with_mark(rows.clone(), columns, grid.em);
                }
            }
            if self.stretches.len() > first {
                self.bands.push(Band {
                    top: rows.start as u32 * step,
                    bottom: (rows.end as u32 * step).min(picture.height()),
                    stretches: first..self.stretches.len(),
                });
            }
        }
    }

    /// The lines of the last look, from top to bottom.
    pub(crate) fn bands(&self) -> &[Band] {
        &self.bands
    }

    /// The marks on the last picture where a line with letters of the size `em` begins at `top`, from left to
    /// right. Nothing if there are so many that they are a text or a pattern.
    pub(crate) fn marks(&self, picture: &Picture, style: &Style, top: f32, em: f32) -> Vec<Mark> {
        const MOST: usize = 20;

        let grid = Grid::of(picture, style);
        let step = grid.step as f32;
        let row = |at: f32| ((at / step).max(0.0) as usize).min(grid.height);
        let rows = row(top - 0.2 * em)..row(top + 1.1 * em);
        let marks = marks::find(&self.strokes, &rows, (top / step, em / step), MOST);
        let place = |columns: Range<usize>, rows: Range<usize>| Row {
            left: columns.start as f32 * step,
            top: rows.start as f32 * step,
            right: columns.end as f32 * step,
            bottom: rows.end as f32 * step,
        };
        marks.into_iter().map(|(columns, rows, shape)| Mark { place: place(columns, rows), shape }).collect()
    }

    /// What stands in one of them, from left to right. Never empty.
    pub(crate) fn stretches(&self, band: &Band) -> &[Stretch] {
        &self.stretches[band.stretches.clone()]
    }
}

impl Ink {
    /// Whether letters of the other colour would not be seen with this one.
    pub(crate) fn is_other_than(self, other: Self) -> bool {
        (0..3).any(|part| self.colour[part].abs_diff(other.colour[part]) > TOLERANCE * 2 / 3)
    }
}

impl Stretch {
    pub(crate) const fn width(self) -> u32 {
        self.right - self.left
    }
}

/// The picture as it is looked at: every `step`-th pixel of every `step`-th row. Nothing is averaged,
/// because that would mix the colours.
struct Grid<'a> {
    picture: &'a Picture,
    step: usize,
    width: usize,
    height: usize,
    /// The size of the letters in steps.
    em: f32,
}

impl<'a> Grid<'a> {
    fn of(picture: &'a Picture, style: &Style) -> Self {
        let step = style.step();
        Self {
            picture,
            step,
            width: picture.width() as usize / step,
            height: picture.height() as usize / step,
            em: style.em / step as f32,
        }
    }

    /// The pixels of one row, four bytes each. `room` is used if they have to be gathered.
    fn row<'b>(&'b self, row: usize, room: &'b mut Vec<u8>) -> &'b [u8] {
        let all = self.picture.row((row * self.step) as u32);
        if self.step == 1 {
            return all;
        }
        room.clear();
        for pixel in all.chunks_exact(PIXEL * self.step) {
            room.extend_from_slice(&pixel[..PIXEL]);
        }
        room
    }
}
