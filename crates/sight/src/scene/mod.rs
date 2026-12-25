//! Words on the picture outside the text box: drawn sounds, titles, options.
//!
//! | File | Rule |
//! |---|---|
//! | `kinds` | what sort of text it is, as far as its place and size tell |
//! | `memory` | what has been told already |

mod kinds;
mod memory;

use locutura_core::{Area, Areas, Kind, Picture, PixelArea};
use locutura_onnx::Runtime;

use self::kinds::kinds;
use self::memory::Memory;
use crate::SightError;
use crate::networks::{ModelPaths, Networks, Pair, Region};

/// Looks at the whole picture for words outside the text box.
///
/// It has networks of its own, so that it can work on a thread with low priority while the text box is
/// read on another one: neither ever waits for the other. A look takes a while; one or two a second are
/// enough, and only if the picture has changed.
#[derive(Debug)]
pub struct SceneWords(Watcher<Pair>);

/// Words on the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneWord {
    /// [`Kind::Sound`], [`Kind::Caption`] or [`Kind::Choice`].
    pub kind: Kind,
    /// What they say.
    pub text: String,
    /// Where they stand.
    pub area: Area,
}

impl SceneWords {
    /// Loads the networks. The small one that reads lines, [`crate::models::TINY`], does for Latin letters.
    pub fn open(runtime: &Runtime, paths: &ModelPaths) -> Result<Self, SightError> {
        Ok(Self(Watcher { networks: Pair::open(runtime, paths)?, memory: Memory::default() }))
    }

    /// Looks at the whole picture and returns what is new: words that two looks have seen and that have
    /// not been returned since they appeared, from top to bottom. `areas` are those that are read
    /// already. `waits` says that the text in the box is complete: only then does a game offer a choice.
    pub fn look(
        &mut self,
        picture: &Picture,
        areas: &Areas,
        waits: bool,
    ) -> Result<Vec<SceneWord>, SightError> {
        self.0.look(picture, areas, waits)
    }
}

#[derive(Debug)]
struct Watcher<N> {
    networks: N,
    memory: Memory,
}

/// Text that was found on the picture.
#[derive(Debug, Clone, PartialEq)]
struct Sighting {
    region: Region,
    text: String,
}

/// The picture is shrunk until its longer side has so many pixels. What matters outside the box is
/// written large.
const LONGEST: usize = 640;

impl<N: Networks> Watcher<N> {
    fn look(&mut self, picture: &Picture, areas: &Areas, waits: bool) -> Result<Vec<SceneWord>, SightError> {
        let (width, height) = (picture.width(), picture.height());
        let read_already: Vec<PixelArea> = [areas.text, areas.name]
            .into_iter()
            .flatten()
            .map(|area| area.in_pixels(width, height))
            .collect();
        let mut sightings = Vec::new();
        for region in self.networks.find(picture, LONGEST)? {
            if read_already.iter().any(|area| is_in(&region, area)) {
                continue;
            }
            if let Some(text) = self.read(picture, &region)? {
                sightings.push(Sighting { region, text });
            }
        }
        sightings.sort_by(|one, other| one.region.top().total_cmp(&other.region.top()));
        let new = self.memory.see(sightings);
        let kinds = kinds(&new, width as f32, height as f32, waits);
        let words = new.into_iter().zip(kinds).filter_map(|(sighting, kind)| {
            let area = sighting.region.area(picture)?.of(width, height).ok()?;
            Some(SceneWord { kind, text: sighting.text, area })
        });
        Ok(words.collect())
    }

    /// Reads a region, if there are words in it. A picture has many places that only look like some.
    fn read(&mut self, picture: &Picture, region: &Region) -> Result<Option<String>, SightError> {
        /// What is read with less confidence, from 0 to 1, is no text.
        const LEGIBLE: f32 = 0.75;

        let reading = if region.is_level() {
            let Some(area) = region.area(picture) else { return Ok(None) };
            self.networks.read(picture, area)?
        } else {
            let level = region.levelled(picture);
            let all = PixelArea { left: 0, top: 0, width: level.width(), height: level.height() };
            self.networks.read(&level, all)?
        };
        let letters = reading.letters.iter().filter(|letter| letter.glyph.is_alphanumeric()).count();
        let text = reading.text().trim().to_owned();
        Ok((letters >= 2 && reading.confidence() >= LEGIBLE).then_some(text))
    }
}

/// Whether the middle of a region lies in an area.
fn is_in(region: &Region, area: &PixelArea) -> bool {
    let (left, top) = (area.left as f32, area.top as f32);
    (left..left + area.width as f32).contains(&region.x)
        && (top..top + area.height as f32).contains(&region.y)
}
