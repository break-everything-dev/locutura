//! The styles that a game has shown before.
//!
//! Many games write thoughts, letters or shouting in other clothes, and come back to the usual ones. What
//! has been learnt once is worth keeping: to try it on takes a look at the ink and the reading of a line.

use locutura_core::Picture;

use super::lessons::{Lessons, misfit};
use super::sorted;
use crate::SightError;
use crate::ink::{Finder, Style, Typing};
use crate::layout::{InBox, Row};
use crate::networks::Networks;
use crate::page::Found;

/// So many styles are remembered.
const MOST: usize = 4;

/// Styles that are not worn at the moment, the last one first.
#[derive(Debug, Default)]
pub(super) struct Wardrobe(Vec<Worn>);

/// A style, and everything that has been learnt with it.
#[derive(Debug)]
pub(super) struct Worn {
    pub(super) style: Style,
    pub(super) layout: InBox,
    pub(super) lessons: Lessons,
}

impl Wardrobe {
    pub(super) const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Keeps a style with which pages could be read.
    pub(super) fn put(&mut self, worn: Worn) {
        self.0.insert(0, worn);
        self.0.truncate(MOST);
    }

    /// Takes out the style with which the longest line of a picture can be read, if there is one.
    pub(super) fn fitting(
        &mut self,
        picture: &Picture,
        finder: &mut Finder,
        networks: &mut impl Networks,
    ) -> Result<Option<Worn>, SightError> {
        for at in 0..self.0.len() {
            let Worn { style, layout, .. } = &self.0[at];
            if fits(picture, style, layout, finder, networks)? {
                return Ok(Some(self.0.remove(at)));
            }
        }
        Ok(None)
    }
}

fn fits(
    picture: &Picture,
    style: &Style,
    layout: &InBox,
    finder: &mut Finder,
    networks: &mut impl Networks,
) -> Result<bool, SightError> {
    /// A line has to be so long, in em, that one can tell.
    const TELLING: f32 = 3.0;
    /// How sure the recogniser has to be, and how well the gaps have to match the blanks.
    const LEGIBLE: f32 = 0.85;
    const MISFIT: f32 = 0.3;

    finder.find(picture, style, Typing::Rests);
    let (lines, _) = sorted(finder, style, layout);
    let rows = lines.iter().map(Found::row);
    let Some(line) = rows.max_by(|one, other| one.width().total_cmp(&other.width())) else {
        return Ok(false);
    };
    let air = 0.15 * style.em;
    let line = Row {
        left: line.left - air,
        top: line.top - air,
        right: line.right + air,
        bottom: line.bottom + air,
    };
    let Some(area) = line.area(picture).filter(|_| line.width() > TELLING * style.em) else {
        return Ok(false);
    };
    let reading = networks.read(picture, area)?;
    let text = reading.text();
    if reading.confidence() < LEGIBLE || text.chars().filter(|letter| letter.is_alphanumeric()).count() < 4 {
        return Ok(false);
    }
    Ok(misfit(&[(line, text.trim().matches(' ').count())], picture, style, finder) <= MISFIT)
}
