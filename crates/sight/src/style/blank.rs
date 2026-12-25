use crate::ink::USUAL_BLANK;

/// Lines from which the width of a blank is learnt.
///
/// The shapes alone do not tell: thin letters stand far apart, slanted words close together. But the
/// recogniser says how many blanks a line has. The border is put where as many gaps are wider.
#[derive(Debug, Clone, Default)]
pub(crate) struct Blanks {
    lines: Vec<Line>,
}

#[derive(Debug, Clone)]
struct Line {
    /// The gaps between inked columns, in em.
    gaps: Vec<f32>,
    /// How many blanks were read.
    blanks: usize,
}

/// So many lines are enough.
const ENOUGH: usize = 8;
/// No game puts words closer together, in em. Without this limit a line that was read without blanks
/// can pull the border down to the gaps between letters.
const NARROWEST: f32 = 0.16;
const WIDEST: f32 = 0.9;

impl Blanks {
    pub(crate) fn has_enough(&self) -> bool {
        self.lines.len() >= ENOUGH
    }

    /// Adds a finished line: its gaps, in em, and how many blanks were read in it.
    pub(crate) fn add(&mut self, gaps: impl Iterator<Item = f32>, blanks: usize) {
        self.lines.push(Line { gaps: gaps.filter(|gap| (0.05..2.0).contains(gap)).collect(), blanks });
    }

    /// The width of a blank in em, or nothing if there is too little to say.
    pub(crate) fn width(&self) -> Option<f32> {
        /// What a border costs that is `e` times as wide as usual, in blanks that do not fit. One blank
        /// that the recogniser has missed must not pull it far away.
        const STRANGE: f32 = 3.0;
        /// What it earns to lie in the middle of nothing.
        const CLEAR: f32 = 10.0;

        let mut gaps: Vec<f32> = self.lines.iter().flat_map(|line| line.gaps.iter().copied()).collect();
        if self.lines.iter().map(|line| line.blanks).sum::<usize>() < 3 {
            return None;
        }
        gaps.sort_by(f32::total_cmp);
        let price = |narrow: f32, wide: f32| {
            let border = f32::midpoint(narrow, wide);
            let wrong: usize = self.lines.iter().map(|line| line.wrong_at(border)).sum();
            let strange = STRANGE * (border / USUAL_BLANK).ln().abs();
            (wrong as f32 + strange - CLEAR * (wide - narrow).min(0.1), border)
        };
        gaps.windows(2)
            .map(|two| price(two[0], two[1]))
            .filter(|(_, border)| (NARROWEST..=WIDEST).contains(border))
            .min_by(|one, other| one.0.total_cmp(&other.0))
            .map(|(_, border)| border)
    }
}

impl Line {
    /// How many blanks too many or too few there are if wider gaps than this are blanks.
    fn wrong_at(&self, border: f32) -> usize {
        self.gaps.iter().filter(|&&gap| gap > border).count().abs_diff(self.blanks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learnt(lines: &[(&[f32], usize)]) -> Option<f32> {
        let mut blanks = Blanks::default();
        for (gaps, count) in lines {
            blanks.add(gaps.iter().copied(), *count);
        }
        blanks.width()
    }

    #[test]
    fn the_border_lies_between_letters_and_words() {
        let width = learnt(&[(&[0.07, 0.1, 0.33, 0.12, 0.35, 0.08, 0.36], 3)]).unwrap();
        assert!((0.13..0.33).contains(&width), "{width}");
    }

    #[test]
    fn letters_that_stand_far_apart_are_no_words() {
        let line: (&[f32], usize) = (&[0.35, 0.3, 1.0, 0.35, 0.3, 0.38, 1.05, 0.3, 1.0], 3);
        let width = learnt(&[line, line, line]).unwrap();
        assert!((0.38..1.0).contains(&width), "{width}");
    }

    #[test]
    fn a_blank_that_was_not_read_does_not_matter() {
        let width = learnt(&[(&[0.1, 0.3, 0.1, 0.31, 0.1, 0.35, 0.1, 0.4], 3)]).unwrap();
        assert!((0.1..0.3).contains(&width), "{width}");
    }

    #[test]
    fn a_line_without_blanks_does_not_pull_the_border_to_the_letters() {
        let width = learnt(&[(&[0.07, 0.1, 0.13, 0.4, 0.45], 5), (&[0.1, 0.12, 0.13, 0.5], 4)]).unwrap();
        assert!(width >= NARROWEST, "{width}");
    }

    #[test]
    fn one_word_says_nothing() {
        assert_eq!(learnt(&[(&[0.1, 0.1], 0)]), None);
    }
}
