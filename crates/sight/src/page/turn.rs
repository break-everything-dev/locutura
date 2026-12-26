//! Whether the ink of a look belongs to the page that is known, or to another one.

use super::line::Line;
use crate::ink::Stretch;
use crate::layout::Row;

/// Which known line each line of a look is, if it is one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Fit {
    pub(super) lines: Vec<Option<usize>>,
    /// The known lines before this one have left at the top.
    pub(super) scrolled: usize,
}

/// A line of a look.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Found<'a> {
    pub(crate) top: u32,
    pub(crate) bottom: u32,
    pub(crate) stretches: &'a [Stretch],
}

impl Found<'_> {
    /// The place that its ink takes.
    pub(crate) fn row(&self) -> Row {
        let (first, last) = (self.stretches[0], self.stretches[self.stretches.len() - 1]);
        Row {
            left: first.left as f32,
            top: self.top as f32,
            right: last.right as f32,
            bottom: self.bottom as f32,
        }
    }
}

/// Compares a look with the lines that are known. Nothing if it shows another page: then less than half
/// of the ink still stands where it stood.
///
/// The end of the text alone is no sign, because a marker for "next" may blink there.
pub(super) fn fit(known: &[Line], found: &[Found<'_>], em: f32) -> Option<Fit> {
    let ink = |line: &Line| line.stretches.iter().map(|stretch| stretch.width()).sum::<u32>();
    let mut lines = Vec::with_capacity(found.len());
    let (mut next, mut first, mut stands) = (0, None, 0);
    for line in found {
        let shares = |known: &Line| {
            let rows = known.bottom.min(line.bottom).saturating_sub(known.top.max(line.top));
            rows * 2 > (line.bottom - line.top).min(known.bottom - known.top)
        };
        // After a page has scrolled, a line may look a little like the one that stood there before. But a
        // few letters look like the beginning of any line.
        let likeness = |&(at, standing): &(usize, u32)| {
            standing * 100 / ink(&known[at]).max(1) + if shares(&known[at]) { 15 } else { 0 }
        };
        let place = (next..known.len())
            .filter(|&at| shares(&known[at]) || ink(&known[at]) as f32 > 2.0 * em)
            .map(|at| (at, standing(&known[at], line.stretches, em)))
            .filter(|&(at, standing)| standing * 2 >= ink(&known[at]).max(1))
            .rev()
            .max_by_key(likeness);
        // The first letters of a line may look quite different when the next ones have come.
        let place = place.or_else(|| {
            let same_rows = (next..known.len()).find(|&at| shares(&known[at]));
            same_rows.filter(|_| first.is_some()).map(|at| (at, 0))
        });
        if let Some((at, standing)) = place {
            first.get_or_insert((at, line.top));
            stands += standing;
            next = at + 1;
        }
        lines.push(place.map(|(at, _)| at));
    }
    let (first, top) = first?;
    // Lines above it may only be missing because all have moved up.
    let moved_up = known[first].top as f32 - top as f32 > 0.5 * em;
    if moved_up && first + 1 == known.len() && lines.len() == 1 {
        // A page that scrolls to its last line has nothing else to show. This is the next page.
        return None;
    }
    let scrolled = if moved_up { first } else { 0 };
    let all: u32 = known[scrolled..].iter().map(ink).sum();
    (stands * 2 >= all).then_some(Fit { lines, scrolled })
}

/// How much ink of a known line, in columns, still stands in a line of the look. It may have moved as a
/// whole: centred lines do that with every letter.
fn standing(known: &Line, found: &[Stretch], em: f32) -> u32 {
    let near = |one: u32, other: i64| (i64::from(one) - other).unsigned_abs() as f32 <= 0.15 * em;
    let moved = found.first().map_or(0, |first| i64::from(first.left) - i64::from(known.left()));
    // Another word may be as long, but it seldom takes as much ink.
    let alike = |one: u32, other: u32| one.abs_diff(other) * 4 <= one.max(other);
    let with = |moved: i64| -> u32 {
        let last = known.stretches.len() - 1;
        let stands = |(at, stretch): &(usize, &Stretch)| {
            let (left, right) = (i64::from(stretch.left) + moved, i64::from(stretch.right) + moved);
            let mut now = found.iter().skip_while(|now| !near(now.left, left));
            let Some(begins) = now.next() else { return false };
            if near(begins.right, right) {
                alike(begins.ink, stretch.ink)
            } else if i64::from(begins.right) > right {
                // Letters may have been added to the last one.
                *at == last && begins.ink * 4 > stretch.ink * 3
            } else {
                // It may have fallen apart into two.
                now.any(|now| near(now.right, right))
            }
        };
        known.stretches.iter().enumerate().filter(stands).map(|(_, stretch)| stretch.width()).sum()
    };
    with(0).max(with(moved))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EM: f32 = 20.0;

    fn stretches(ink: &[(u32, u32)]) -> Vec<Stretch> {
        ink.iter()
            .map(|&(left, right)| Stretch { left, right, ink: 6 * (right - left), ends_clause: false })
            .collect()
    }

    fn line(top: u32, ink: &[(u32, u32)]) -> Line {
        Line::new(
            &Found { top, bottom: top + 20, stretches: &stretches(ink) },
            locutura_core::Moment::default(),
        )
    }

    fn fitted(known: &[Line], look: &[(u32, &[(u32, u32)])]) -> Option<(Vec<Option<usize>>, usize)> {
        let ink: Vec<_> = look.iter().map(|(_, ink)| stretches(ink)).collect();
        let found: Vec<_> = look
            .iter()
            .zip(&ink)
            .map(|((top, _), stretches)| Found { top: *top, bottom: top + 20, stretches })
            .collect();
        fit(known, &found, EM).map(|fit| (fit.lines, fit.scrolled))
    }

    const FIRST: &[(u32, u32)] = &[(10, 40), (50, 90), (100, 190)];

    #[test]
    fn a_text_that_grows_is_the_same() {
        let known = [line(0, FIRST), line(30, &[(10, 35)])];
        assert_eq!(
            fitted(&known, &[(0, FIRST), (30, &[(10, 62), (70, 90)])]),
            Some((vec![Some(0), Some(1)], 0))
        );
        assert_eq!(fitted(&known[..1], &[(0, FIRST), (30, &[(10, 20)])]), Some((vec![Some(0), None], 0)));
    }

    #[test]
    fn a_line_whose_first_letters_look_different_now_is_still_the_same_line() {
        let known = [line(0, FIRST), line(30, &[(10, 13), (16, 25)])];
        assert_eq!(fitted(&known, &[(0, FIRST), (28, &[(10, 60)])]), Some((vec![Some(0), Some(1)], 0)));
    }

    #[test]
    fn a_line_that_was_only_a_faint_stroke_at_first_is_still_the_same_line() {
        let known = [line(0, FIRST), line(40, &[(10, 14)])];
        let ink = [stretches(FIRST), stretches(&[(9, 60)])];
        let found = [
            Found { top: 0, bottom: 20, stretches: &ink[0] },
            Found { top: 30, bottom: 71, stretches: &ink[1] },
        ];
        assert_eq!(fit(&known, &found, EM).map(|fit| fit.lines), Some(vec![Some(0), Some(1)]));
    }

    #[test]
    fn a_marker_that_blinks_changes_nothing() {
        let known = [line(0, &[(10, 40), (50, 90), (100, 190), (200, 210)])];
        assert_eq!(fitted(&known, &[(0, FIRST)]), Some((vec![Some(0)], 0)));
    }

    #[test]
    fn the_first_letters_of_the_next_page_are_another_text() {
        let known = [line(0, FIRST)];
        assert_eq!(fitted(&known, &[(0, &[(10, 22)])]), None);
        assert_eq!(fitted(&known, &[(0, &[(10, 40)])]), None, "even if it begins with the same word");
        assert_eq!(fitted(&known, &[]), None);
    }

    #[test]
    fn a_text_of_the_same_length_is_another_one_too() {
        assert_eq!(fitted(&[line(0, FIRST)], &[(0, &[(10, 60), (70, 120), (130, 190)])]), None);
    }

    #[test]
    fn a_word_of_the_same_length_with_less_ink_is_another_one() {
        let known = [line(0, &[(10, 60)])];
        let found = [Stretch { left: 10, right: 60, ink: 200, ends_clause: false }];
        assert_eq!(fit(&known, &[Found { top: 0, bottom: 20, stretches: &found }], EM), None);
    }

    #[test]
    fn a_first_line_that_begins_like_the_last_one_is_another_text() {
        let known = [line(0, FIRST), line(30, &[(10, 40)])];
        assert_eq!(fitted(&known, &[(0, &[(10, 46)])]), None);
    }

    #[test]
    fn a_centred_line_moves_while_it_grows() {
        let known = [line(0, &[(100, 130), (140, 180)])];
        assert_eq!(fitted(&known, &[(0, &[(94, 124), (134, 188)])]), Some((vec![Some(0)], 0)));
    }

    #[test]
    fn lines_that_have_scrolled_away_do_not_count() {
        let second = &[(10, 80), (90, 130)];
        let known = [line(0, FIRST), line(30, second)];
        assert_eq!(fitted(&known, &[(0, second), (30, &[(10, 30)])]), Some((vec![Some(1), None], 1)));
    }
}
