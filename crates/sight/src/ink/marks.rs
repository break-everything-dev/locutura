//! What the marks of a line are if they are no letters: dots, dashes, "!", "?", quotation marks and brackets.
//!
//! The recogniser needs neighbours to tell "!" from "1" and "?" from "7". Alone on a page they have none, but
//! their shape gives them away: nothing else has a dot standing under it.

use std::ops::Range;

use super::strokes::Strokes;
use crate::layout::Row;

/// What a mark looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Dot,
    Dash,
    Exclamation,
    Question,
    /// A small mark near the top of the line: a quotation mark, or a part of one.
    Quotation,
    /// A bracket of any kind that opens, or a letter that looks like one.
    Opens,
    Closes,
    Other,
}

/// A mark that touches no other one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mark {
    pub(crate) place: Row,
    pub(crate) shape: Shape,
}

/// The marks in these rows, from left to right: columns, rows and shape. `top` is where the letters of the
/// line begin and `em` their size, all in steps. Nothing if there are more than `most`.
pub(super) fn find(
    strokes: &Strokes,
    rows: &Range<usize>,
    (top, em): (f32, f32),
    most: usize,
) -> Vec<(Range<usize>, Range<usize>, Shape)> {
    let columns = strokes.marks(rows);
    if columns.len() > most {
        return Vec::new();
    }
    let look_at = |columns: Range<usize>| {
        let runs = runs(strokes, rows, &columns);
        let inked = runs.first()?.start..runs.last()?.end;
        let shape = shape(strokes, &runs, &columns, (top, em));
        Some((columns, inked, shape))
    };
    columns.into_iter().filter_map(look_at).collect()
}

/// Rows with ink between these columns, wherever there is no gap between them.
fn runs(strokes: &Strokes, rows: &Range<usize>, columns: &Range<usize>) -> Vec<Range<usize>> {
    let mut runs: Vec<Range<usize>> = Vec::new();
    for row in rows.clone().filter(|&row| strokes.row(row)[columns.clone()].contains(&1)) {
        match runs.last_mut() {
            Some(run) if run.end == row => run.end += 1,
            _ => runs.push(row..row + 1),
        }
    }
    runs
}

fn shape(strokes: &Strokes, runs: &[Range<usize>], columns: &Range<usize>, (top, em): (f32, f32)) -> Shape {
    /// No dot is larger than this, in em.
    const DOT: f32 = 0.34;
    /// What stands higher than this is no dot, in em from the top of the line.
    const HIGH: f32 = 0.3;

    let width = columns.len() as f32 / em;
    let height = |run: &Range<usize>| run.len() as f32 / em;
    match runs {
        [only] => {
            let middle = ((only.start + only.end) as f32 / 2.0 - top) / em;
            let height = height(only);
            if middle < HIGH && height < 0.42 && width < 0.6 {
                Shape::Quotation
            } else if width < DOT && height < DOT && (0.45..2.2).contains(&(width / height)) {
                Shape::Dot
            } else if width > 0.35 && height < 0.18 {
                Shape::Dash
            } else if height > 0.4 && width < 0.5 {
                bracket(strokes, only, columns)
            } else {
                Shape::Other
            }
        }
        [upper, dot] if height(dot) < DOT && height(upper) > 0.3 && upper.len() > 3 * dot.len() / 2 => {
            let below = inked(strokes, dot.clone(), columns).len() as f32 / em;
            let above = inked(strokes, upper.clone(), columns).len() as f32 / em;
            if below > DOT || above > 0.8 {
                Shape::Other
            } else if above < 1.6 * below || above < 0.2 {
                Shape::Exclamation
            } else {
                Shape::Question
            }
        }
        _ => Shape::Other,
    }
}

/// Tells a bracket by its ends, which point to what it holds.
fn bracket(strokes: &Strokes, rows: &Range<usize>, columns: &Range<usize>) -> Shape {
    let end = (rows.len() / 5).max(1);
    let middle = inked(strokes, rows.start + 2 * end..rows.end - 2 * end, columns);
    let ends =
        [rows.start..rows.start + end, rows.end - end..rows.end].map(|end| inked(strokes, end, columns));
    let far = (rows.len() / 12).max(1);
    let to_the_right = ends.iter().any(|end| end.end >= middle.end + far);
    let to_the_left = ends.iter().any(|end| end.start + far <= middle.start);
    match (to_the_left, to_the_right) {
        (false, true) => Shape::Opens,
        (true, false) => Shape::Closes,
        _ => Shape::Other,
    }
}

/// From the first column with ink in these rows to the last.
fn inked(strokes: &Strokes, rows: Range<usize>, columns: &Range<usize>) -> Range<usize> {
    let has_ink = |column: &usize| rows.clone().any(|row| strokes.row(row)[*column] != 0);
    let first = columns.clone().find(has_ink).unwrap_or(columns.start);
    let last = columns.clone().rev().find(has_ink).unwrap_or(columns.start);
    first..last + 1
}
