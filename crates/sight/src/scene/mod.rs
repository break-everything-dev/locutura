//! Words on the picture outside the text box: drawn sounds, titles, options.
//!
//! | File | Rule |
//! |---|---|
//! | `furniture` | what belongs to the program and not to the story: buttons and menus |
//! | `controls` | the words that stand on buttons |
//! | `kinds` | what sort of text it is, as far as its place and size tell |
//! | `memory` | what has been told already |

mod controls;
mod furniture;
mod kinds;
mod memory;

use locutura_core::{Area, Areas, Kind, Picture, PixelArea};
use locutura_onnx::Runtime;

use self::furniture::Furniture;
use self::kinds::{Guess, LARGE, guesses};
use self::memory::{Memory, is_alike};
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
        Ok(Self(Watcher::new(Pair::open(runtime, paths)?)))
    }

    /// Looks at the whole picture and returns what is new: words that two looks have seen and that have
    /// not been returned since they appeared, from top to bottom. `areas` are those that are read
    /// already. `waits` says that the text in the box is complete: only then does a game offer a choice.
    ///
    /// Buttons and menus are never returned, nor what stood there at the first look already: whoever begins
    /// in the middle of a game does not want to hear its furniture. Options are the exception.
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
    furniture: Furniture,
    memory: Memory,
}

/// Text that was found on the picture.
#[derive(Debug, Clone, PartialEq)]
struct Sighting {
    region: Region,
    text: String,
    confidence: f32,
}

impl Sighting {
    fn words(&self) -> usize {
        self.text.split_whitespace().count()
    }
}

/// The picture is shrunk until its longer side has so many pixels. What matters outside the box is
/// written large.
const LONGEST: usize = 640;

impl<N: Networks> Watcher<N> {
    fn new(networks: N) -> Self {
        Self { networks, furniture: Furniture::default(), memory: Memory::default() }
    }

    fn look(&mut self, picture: &Picture, areas: &Areas, waits: bool) -> Result<Vec<SceneWord>, SightError> {
        let (width, height) = (picture.width(), picture.height());
        let read_already: Vec<PixelArea> = [areas.text, areas.name]
            .into_iter()
            .flatten()
            .map(|area| area.in_pixels(width, height))
            .collect();
        let mut regions = self.networks.find(picture, LONGEST)?;
        if waits {
            self.look_closer(picture, &mut regions)?;
        }
        // Names are written no larger than this, as a part of the height of the picture.
        let is_small = |region: &Region| region.height < 0.065 * height as f32;
        let mut sightings = Vec::new();
        for region in regions {
            let may_be_name = areas.name.is_none()
                && is_small(&region)
                && read_already.iter().any(|area| is_above(&region, area));
            if may_be_name || read_already.iter().any(|area| is_in(&region, area)) {
                continue;
            }
            sightings.extend(self.read(picture, &region)?);
        }
        sightings.sort_by(|one, other| one.region.top().total_cmp(&other.region.top()));
        // While a menu lies on the picture, nothing of the scene has gone or come.
        let Some(sightings) = self.furniture.without(sightings, (width as f32, height as f32)) else {
            return Ok(Vec::new());
        };
        let guesses = guesses(&sightings, width as f32, height as f32, waits);
        let new = self.memory.see(sightings.into_iter().zip(guesses).collect());
        let words = new.into_iter().filter_map(|(sighting, kind)| {
            let area = sighting.region.area(picture)?.of(width, height).ok()?;
            Some(SceneWord { kind, text: sighting.text, area })
        });
        Ok(words.collect())
    }

    /// Options may be written small, or in a pale colour if they are not the chosen one. If there seems to be
    /// one, the middle of the picture is worth a second look without shrinking it so much.
    fn look_closer(&mut self, picture: &Picture, regions: &mut Vec<Region>) -> Result<(), SightError> {
        /// The middle of the picture, in parts of it: where options stand.
        const LEFT: f32 = 0.18;
        const TOP: f32 = 0.1;
        const BOTTOM: f32 = 0.78;

        let (width, height) = (picture.width() as f32, picture.height() as f32);
        let middle = PixelArea {
            left: (LEFT * width) as u32,
            top: (TOP * height) as u32,
            width: (2.0f32.mul_add(-LEFT, 1.0) * width) as u32,
            height: ((BOTTOM - TOP) * height) as u32,
        };
        let may_be_option = |region: &Region| {
            is_in(region, &middle)
                && region.is_level()
                && region.width > 4.0 * region.height
                && (region.x / width - 0.5).abs() < 0.05
        };
        if middle.width == 0 || middle.height == 0 || !regions.iter().any(may_be_option) {
            return Ok(());
        }
        let closer = self.networks.find(&picture.part(middle), LONGEST)?.into_iter().map(|region| Region {
            x: region.x + middle.left as f32,
            y: region.y + middle.top as f32,
            ..region
        });
        // Large words may be too large for the closer look, so what it does not see stays.
        for region in closer {
            let covers = |other: &Region| {
                (region.x - other.x).abs() < 0.5 * region.width.max(other.width)
                    && (region.y - other.y).abs() < 0.5 * region.height.max(other.height)
            };
            if !regions.iter().any(|other| covers(other) && other.width >= 0.8 * region.width) {
                regions.retain(|other| !covers(other));
                regions.push(region);
            }
        }
        Ok(())
    }

    /// Reads a region, if there are words in it. A picture has many places that only look like some.
    fn read(&mut self, picture: &Picture, region: &Region) -> Result<Option<Sighting>, SightError> {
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
        let sighting = Sighting {
            region: *region,
            text: reading.text().trim().to_owned(),
            confidence: reading.confidence(),
        };
        if letters < 2 || sighting.confidence < LEGIBLE {
            return Ok(None);
        }
        let is_sure =
            sighting.words() > 2 || !region.is_level() || self.reads_it_again(picture, &sighting)?;
        Ok(is_sure.then_some(sighting))
    }

    /// Reads a word or two once more with a little more around it. A word stays the same, but a pattern
    /// that only looks like one becomes another. To look at the same picture again would prove nothing.
    fn reads_it_again(&mut self, picture: &Picture, sighting: &Sighting) -> Result<bool, SightError> {
        /// More on each side, in heights of the text.
        const MORE: f32 = 0.12;

        let mut around = sighting.region;
        around.width += 2.0 * MORE * around.height;
        around.height *= 2.0f32.mul_add(MORE, 1.0);
        let Some(area) = around.area(picture) else { return Ok(false) };
        let again = self.networks.read(picture, area)?.text();
        if sighting.region.height > LARGE * picture.height() as f32 {
            // Letters of a drawn sound are often odd, but patterns are small.
            return Ok(is_alike(&again, &sighting.text));
        }
        let plain = |text: &str| -> String {
            text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect()
        };
        Ok(plain(&again) == plain(&sighting.text))
    }
}

/// Whether a short text stands right above the text box, where games show who speaks.
fn is_above(region: &Region, area: &PixelArea) -> bool {
    let (left, top) = (area.left as f32, area.top as f32);
    let distance = top - region.y;
    region.width < 9.0 * region.height
        && (0.0..2.2 * region.height).contains(&distance)
        && (left - 4.0 * region.height..left + 0.6 * area.width as f32).contains(&region.x)
}

/// Whether the middle of a region lies in an area.
fn is_in(region: &Region, area: &PixelArea) -> bool {
    let (left, top) = (area.left as f32, area.top as f32);
    (left..left + area.width as f32).contains(&region.x)
        && (top..top + area.height as f32).contains(&region.y)
}
