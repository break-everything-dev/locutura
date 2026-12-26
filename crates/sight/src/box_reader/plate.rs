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
