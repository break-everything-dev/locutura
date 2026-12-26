use std::ops::Range;

use locutura_core::PIXEL;

use super::{Grid, Ink, Style, TOLERANCE};

/// Which pixels belong to letters.
#[derive(Debug, Default)]
pub(super) struct Strokes {
    /// One byte for every pixel of the grid, 1 where there is a stroke.
    mask: Vec<u8>,
    width: usize,
    /// How many strokes each row crosses.
    in_rows: Vec<u32>,
    /// For each column, how many pixels with ink stand above each other without a gap, up to this row.
    above: Vec<u8>,
    /// Columns in which that was more than any letter has: the edge of a box.
    ruled: Vec<u8>,
    room: Vec<u8>,
}

/// What a stroke is, in steps of the grid.
struct Shape {
    /// Strokes are thinner than this. What is larger in both directions is a surface that happens to
    /// have the colour.
    thick: u8,
    /// Nothing in a letter is as long as this. The edge of a box is, and so is a line under a word.
    longest: usize,
    /// Nothing in a line is as high as this.
    highest: u8,
    /// How far the outline may be from the stroke.
    reach: usize,
}

impl Shape {
    fn of(em: f32) -> Self {
        Self {
            thick: (0.34 * em).max(3.0) as u8,
            longest: (2.85 * em).max(15.0) as usize,
            highest: (1.9 * em).max(10.0) as u8,
            reach: (0.16 * em).max(3.0) as usize,
        }
    }
}

impl Strokes {
    /// Marks the strokes of a whole picture.
    pub(super) fn mark(&mut self, grid: &Grid<'_>, style: &Style) {
        let shape = Shape::of(grid.em);
        self.width = grid.width;
        self.mask.clear();
        self.mask.resize(grid.width * grid.height, 0);
        self.in_rows.clear();
        for columns in [&mut self.above, &mut self.ruled] {
            columns.clear();
            columns.resize(grid.width, 0);
        }
        for (row, mask) in self.mask.chunks_exact_mut(grid.width).enumerate() {
            let pixels = grid.row(row, &mut self.room);
            for ink in &style.inks {
                mark_near(pixels, ink.colour, TOLERANCE, mask);
            }
            for ((above, ruled), &marked) in self.above.iter_mut().zip(&mut self.ruled).zip(&*mask) {
                *above = count_on(*above, marked);
                *ruled |= u8::from(*above > shape.highest);
            }
            self.in_rows.push(keep_strokes(mask, &self.above, pixels, &style.inks, &shape));
        }
        if self.ruled.contains(&1) {
            self.leave_out_ruled();
        }
    }

    pub(super) fn in_rows(&self) -> &[u32] {
        &self.in_rows
    }

    /// Whether what stands at the right end of these columns has something short at its foot: a full stop,
    /// a comma, or the dot under an exclamation mark. Letters stand on longer strokes. A closing quotation
    /// mark behind it changes nothing.
    pub(super) fn end_with_mark(&self, rows: Range<usize>, columns: Range<usize>, em: f32) -> bool {
        /// In em: a question mark is so wide, and a comma so high.
        const WIDEST: f32 = 0.5;
        const HIGHEST: f32 = 0.3;
        /// From this part of the line on, from the top, is its foot. Quotation marks end above it.
        const FOOT: f32 = 0.55;
        /// A quotation mark has two strokes, and there may be a second one.
        const GLYPHS: usize = 4;

        let has_ink = |column: &usize| rows.clone().any(|row| self.row(row)[*column] != 0);
        let widest = (WIDEST * em) as usize;
        let mut end = columns.end;
        for _ in 0..GLYPHS {
            let from = columns.start.min(end)..end;
            let Some(last) = from.clone().rev().take(widest).find(has_ink) else { return false };
            let width = (from.start..=last).rev().take(widest + 1).take_while(has_ink).count();
            if width > widest {
                return false;
            }
            let glyph = last + 1 - width..last + 1;
            let is_inked = |row: &usize| self.row(*row)[glyph.clone()].contains(&1);
            let Some(foot) = rows.clone().rev().find(is_inked) else { return false };
            if (foot - rows.start) as f32 > FOOT * rows.len() as f32 {
                let height = (rows.start..=foot).rev().take_while(is_inked).count();
                return height as f32 <= HIGHEST * em;
            }
            end = glyph.start;
        }
        false
    }

    /// Groups of columns with ink in these rows, with an empty one between them.
    pub(super) fn marks(&self, rows: &Range<usize>) -> Vec<Range<usize>> {
        let has_ink = |column: usize| rows.clone().any(|row| self.row(row)[column] != 0);
        let mut marks: Vec<Range<usize>> = Vec::new();
        for column in (0..self.width).filter(|&column| has_ink(column)) {
            match marks.last_mut() {
                Some(mark) if mark.end == column => mark.end += 1,
                _ => marks.push(column..column + 1),
            }
        }
        marks
    }

    /// The marks of one row.
    pub(super) fn row(&self, row: usize) -> &[u8] {
        &self.mask[row * self.width..][..self.width]
    }

    /// Takes upright lines out again: they would tie all rows together.
    fn leave_out_ruled(&mut self) {
        for (mask, strokes) in self.mask.chunks_exact_mut(self.width).zip(&mut self.in_rows) {
            let mut before = 0;
            *strokes = 0;
            for (marked, ruled) in mask.iter_mut().zip(&self.ruled) {
                *marked &= 1 ^ ruled;
                *strokes += u32::from(*marked > before);
                before = *marked;
            }
        }
    }
}

/// Marks the pixels that are no farther from a colour than that. Written so that the compiler makes
/// vector instructions of it: this loop sees every pixel of every picture that has changed.
pub(super) fn mark_near(pixels: &[u8], colour: [u8; 3], tolerance: u8, mask: &mut [u8]) {
    for (marked, pixel) in mask.iter_mut().zip(pixels.as_chunks::<PIXEL>().0) {
        let near = |part: usize| pixel[part].abs_diff(colour[part]) <= tolerance;
        *marked |= u8::from(near(0) & near(1) & near(2));
    }
}

/// One more if there is a mark, otherwise none.
pub(super) const fn count_on(count: u8, marked: u8) -> u8 {
    count.saturating_add(1) & 0_u8.wrapping_sub(marked)
}

/// Goes through the runs of marks in a row, removes those that cannot be strokes, and counts the rest.
fn keep_strokes(mask: &mut [u8], above: &[u8], pixels: &[u8], inks: &[Ink], shape: &Shape) -> u32 {
    let mut strokes = 0;
    let mut at = 0;
    while let Some(begin) = next_mark(mask, at) {
        let end = mask[begin..].iter().position(|&marked| marked == 0).map_or(mask.len(), |run| begin + run);
        let length = end - begin;
        let deep = || above[begin..end].iter().filter(|&&above| above > shape.thick).count();
        let surface = length > usize::from(shape.thick) && deep() * 2 > length;
        let is_stroke = length <= shape.longest
            && !surface
            && inks.iter().any(|ink| {
                ink.outline.is_none_or(|outline| is_outlined(pixels, begin, end, outline, shape.reach))
            });
        if is_stroke {
            strokes += 1;
        } else {
            mask[begin..end].fill(0);
        }
        at = end;
    }
    strokes
}

/// The first mark from there on. Most of a text box is empty, so eight pixels are skipped at a time.
fn next_mark(mask: &[u8], from: usize) -> Option<usize> {
    let (eights, rest) = mask[from..].as_chunks::<8>();
    let empty = eights.iter().take_while(|eight| u64::from_ne_bytes(**eight) == 0).count() * 8;
    let behind = if empty < eights.len() * 8 { &mask[from + empty..] } else { rest };
    behind.iter().position(|&marked| marked != 0).map(|at| from + empty + at)
}

/// Whether the colour of the outline stands close by on both sides of a run.
fn is_outlined(pixels: &[u8], begin: usize, end: usize, outline: [u8; 3], reach: usize) -> bool {
    /// Outlines are blurred at their edges and so are never quite even.
    const EVEN: u8 = 60;
    let pixels = pixels.as_chunks::<PIXEL>().0;
    let has_outline = |side: &[[u8; PIXEL]]| {
        side.iter().any(|pixel| (0..3).all(|part| pixel[part].abs_diff(outline[part]) <= EVEN))
    };
    has_outline(&pixels[begin.saturating_sub(reach)..begin])
        && has_outline(&pixels[end..(end + reach).min(pixels.len())])
}
