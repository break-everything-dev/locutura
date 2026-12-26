use locutura_core::Picture;

use super::watch::Watch;
use crate::SightError;
use crate::networks::Networks;

/// Reads the name of whoever speaks.
///
/// Names have other colours than the text, and often one for each character, so there is no style to
/// be learnt. But a plate is small and changes only from page to page, so the detector can look at it.
#[derive(Debug, Default)]
pub(super) struct Plate {
    watch: Watch,
    /// What it says on this page, once it has been read.
    name: Option<String>,
    /// How often it has been read on this page.
    readings: u8,
    /// Whether the page seemed to be complete.
    complete: bool,
}

impl Plate {
    /// A new page begins, perhaps with another name.
    pub(super) fn begin_page(&mut self) {
        self.readings = 0;
    }

    /// Reads the plate when the first words of a page are there, and once more when the page is
    /// complete, if it does not look the same any more: plates fade in as well. Returns whether the name
    /// is another one now.
    pub(super) fn see(
        &mut self,
        picture: &Picture,
        page_is_complete: bool,
        networks: &mut impl Networks,
    ) -> Result<bool, SightError> {
        if std::mem::replace(&mut self.complete, page_is_complete) && !page_is_complete {
            // On a busy computer a short page may be followed by the next one between two looks. That looks as if
            // the same page went on, but somebody else may be speaking.
            self.readings = 0;
        }
        let wanted = self.readings == 0 || (self.readings == 1 && page_is_complete);
        if !wanted {
            return Ok(false);
        }
        self.readings += 1;
        if !self.watch.differs(picture, None) {
            return Ok(false);
        }
        let name = read(picture, networks)?;
        let differs = name != self.name;
        self.name = name;
        Ok(differs)
    }

    /// Nobody speaks on this page. Returns whether that is news.
    pub(super) fn is_missing(&mut self) -> bool {
        self.watch = Watch::default();
        self.name.take().is_some()
    }

    pub(super) fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// The largest text on a picture, if it is legible.
fn read(picture: &Picture, networks: &mut impl Networks) -> Result<Option<String>, SightError> {
    /// Plates are small. More pixels than this do not help.
    const LONGEST: usize = 320;
    const MOST_WORDS: usize = 5;
    /// What is read with less confidence is an ornament.
    const LEGIBLE: f32 = 0.6;

    let regions = networks.find(picture, LONGEST)?;
    let largest = regions
        .iter()
        .filter(|region| region.is_level())
        .max_by(|one, other| (one.width * one.height).total_cmp(&(other.width * other.height)));
    let Some(area) = largest.and_then(|region| region.area(picture)) else { return Ok(None) };
    let reading = networks.read(picture, area)?;
    let text = reading.text();
    let name = text.trim();
    // "The captain of the guard" is a name, a sentence is none.
    let is_short = name.split_whitespace().count() <= MOST_WORDS;
    let says_something =
        name.contains(|letter: char| letter.is_alphanumeric() || matches!(letter, '?' | '？'));
    Ok((is_short && says_something && reading.confidence() >= LEGIBLE).then(|| name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawn::{Knowing, Pen, Sheet};

    #[test]
    fn a_page_that_goes_on_may_be_the_next_one_with_another_name() {
        let mut networks = Knowing::default();
        let mut plate = Plate::default();
        let drawn = |name: &str| {
            let mut sheet = Sheet::new(320, 60, [20, 20, 30]);
            sheet.write(10, 10, name, Pen::default());
            sheet
        };
        let mut see = |name: &str, complete: bool| {
            let sheet = drawn(name);
            networks.show(&sheet);
            plate.see(&sheet.picture, complete, &mut networks).unwrap();
            plate.name().unwrap_or_default().to_owned()
        };
        assert_eq!(see("Wren", false), "Wren");
        assert_eq!(see("Wren", true), "Wren");
        assert_eq!(see("Ines", false), "Ines", "nobody has said that a new page has begun");
    }
}
