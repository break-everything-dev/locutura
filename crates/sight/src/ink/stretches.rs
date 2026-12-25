use std::ops::Range;

use super::strokes::{Strokes, count_on, mark_near};
use super::{Grid, Style, Typing};

/// The columns of one band.
#[derive(Debug, Default)]
pub(super) struct Columns {
    /// 1 where there is ink.
    inked: Vec<u8>,
    /// How many pixels of each column have ink.
    amount: Vec<u16>,
    /// Marks of one row, with the tolerance for thin strokes.
    loose: Vec<u8>,
    /// For each column how many of them stand above each other up to this row, and the most there were.
    above: Vec<u8>,
    most: Vec<u8>,
    room: Vec<u8>,
}

impl Columns {
    /// Notes which columns have ink in these rows.
    pub(super) fn collect(
        &mut self,
        grid: &Grid<'_>,
        style: &Style,
        strokes: &Strokes,
        rows: Range<usize>,
        typing: Typing,
    ) {
        for columns in [&mut self.inked, &mut self.above, &mut self.most] {
            columns.clear();
            columns.resize(grid.width, 0);
        }
        self.amount.clear();
        self.amount.resize(grid.width, 0);
        for row in rows.clone() {
            for (amount, &marked) in self.amount.iter_mut().zip(strokes.row(row)) {
                *amount += u16::from(marked);
            }
        }
        for (inked, &amount) in self.inked.iter_mut().zip(&self.amount) {
            *inked = u8::from(amount != 0);
        }
        let Some(first) = self.inked.iter().position(|&inked| inked != 0) else { return };
        let last = self.inked.iter().rposition(|&inked| inked != 0).unwrap_or(first);
        // Farther away than this there is no letter of the same line.
        let reach = (1.2 * grid.em) as usize;
        let end = if typing == Typing::Rests { (last + reach).min(grid.width) } else { last };
        self.find_stems(grid, style, rows, first..end);
    }

    /// Adds columns that hold a thin upright stroke, if there is ink close by on the left.
    fn find_stems(&mut self, grid: &Grid<'_>, style: &Style, rows: Range<usize>, columns: Range<usize>) {
        /// The part of a line that an upright stroke fills, at least: that of an i.
        const STEM: f32 = 0.38;
        let bytes = columns.start * 4..columns.end * 4;
        for row in rows {
            self.loose.clear();
            self.loose.resize(columns.len(), 0);
            let pixels = &grid.row(row, &mut self.room)[bytes.clone()];
            for ink in &style.inks {
                mark_near(pixels, ink.colour, ink.loose, &mut self.loose);
            }
            for ((above, most), &marked) in self.above.iter_mut().zip(&mut self.most).zip(&self.loose) {
                *above = count_on(*above, marked);
                *most = (*most).max(*above);
            }
        }
        let stem = (STEM * grid.em).max(4.0) as u8;
        let reach = (1.2 * grid.em) as usize;
        let mut since_ink = 0;
        for (inked, &most) in self.inked[columns].iter_mut().zip(&self.most) {
            if *inked == 0 && since_ink <= reach && most >= stem {
                *inked = 1;
            }
            since_ink = if *inked == 0 { since_ink + 1 } else { 0 };
        }
    }

    /// Calls back for every group of columns with ink between which there is no gap of that width, with
    /// the number of their pixels.
    pub(super) fn stretches(&self, gap: f32, mut found: impl FnMut(Range<usize>, u32)) {
        let gap = gap.round().max(1.0) as usize;
        let mut at = 0;
        while let Some(skipped) = self.inked[at..].iter().position(|&inked| inked != 0) {
            let begin = at + skipped;
            let mut end = begin + 1;
            while let Some(empty) = self.inked[end..].iter().take(gap).position(|&inked| inked != 0) {
                end += empty + 1;
            }
            found(begin..end, self.amount[begin..end].iter().copied().map(u32::from).sum());
            at = end;
        }
    }
}
