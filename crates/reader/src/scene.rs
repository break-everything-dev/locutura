//! The thread for everything outside the text box. It may take as long as it likes.

use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use locutura_core::{Areas, Kind, Moment, PIXEL, Picture, PixelArea};
use locutura_platform::Work;
use locutura_protocol::Answer;

use crate::client::Question;
use crate::desk::Message;
use crate::eyes::Photo;
use crate::guard::{guarded, has_stumbled};
use crate::runner::yield_to_game;
use crate::world::{AreaFinder, Failure, Places, SceneReader, Sight};

/// What the thread is told.
pub enum SceneOrder {
    /// Look for words outside the text box.
    Look {
        /// Comes back with the words.
        session: u64,
        /// The whole window.
        photo: Photo,
        /// What is read already.
        areas: Areas,
        /// Whether the text in the box is complete.
        waits: bool,
    },
    /// Look for the text box, or for a better one.
    Find {
        /// Comes back with the areas.
        session: u64,
        /// The whole window.
        photo: Photo,
        /// Where it is thought to be.
        known: Option<Areas>,
    },
    /// Say what would be read in these areas.
    Try {
        /// The whole window.
        photo: Photo,
        /// Where to look.
        areas: Areas,
        /// Who wants to know.
        question: Question,
        /// Whether to read with the small network.
        light: bool,
    },
}

/// What it has to say.
#[derive(Debug, Clone, PartialEq)]
pub enum SceneNews {
    /// These words are new. There may be none.
    Words(Vec<(Kind, String)>),
    /// The text box is here. Or there is none, or none better than the one that is known.
    Found(Option<Places>),
    /// It cannot be done, because of this, or because the files for it are missing.
    Cannot(Option<String>),
}

/// Looks at whole pictures.
pub struct Scene {
    sight: Arc<dyn Sight>,
    news: Sender<Message>,
    /// Loaded when they are needed for the first time. Few games need the finder more than once, so it
    /// goes again.
    reader: Option<Box<dyn SceneReader>>,
    finder: Option<Box<dyn AreaFinder>>,
    session: u64,
    /// What the last picture looked like outside the text box, whether the text was complete, and how often
    /// that has been looked at.
    known: Option<(u64, bool, u32)>,
}

/// So many looks at the same picture see everything that there is to be seen.
const LOOKS: u32 = 2;

impl Scene {
    /// Nothing is loaded yet.
    pub fn new(sight: Arc<dyn Sight>, news: Sender<Message>) -> Self {
        Self { sight, news, reader: None, finder: None, session: 0, known: None }
    }

    /// Follows orders until nobody can give any more.
    pub fn run(mut self, orders: &Receiver<SceneOrder>) {
        yield_to_game(Work::Background);
        orders.iter().for_each(|order| self.obey(order));
    }

    /// Does what it is told.
    pub fn obey(&mut self, order: SceneOrder) {
        let session = match &order {
            SceneOrder::Look { session, .. } | SceneOrder::Find { session, .. } => Some(*session),
            // The question says itself that nothing came of it.
            SceneOrder::Try { .. } => None,
        };
        if guarded(|| self.do_as_told(order)).is_none() {
            let broken = (self.reader.take(), self.finder.take());
            guarded(|| drop(broken));
            if let Some(session) = session {
                let why = has_stumbled("The look at the whole picture");
                let _ = self.news.send(Message::Scene(session, SceneNews::Cannot(Some(why))));
            }
        }
    }

    fn do_as_told(&mut self, order: SceneOrder) {
        let (session, news) = match order {
            SceneOrder::Look { session, photo, areas, waits } => {
                (session, self.look(session, &photo, &areas, waits).map(|words| words.map(SceneNews::Words)))
            }
            SceneOrder::Find { session, photo, known } => (session, self.find(&photo, known.as_ref())),
            SceneOrder::Try { photo, areas, question, light } => {
                return match self.sight.box_reader(light) {
                    Ok(Some(reader)) => question.settle(read_still(reader, &photo, &areas)),
                    Ok(None) => question.fail(NOT_FETCHED),
                    Err(failure) => question.fail(failure),
                };
            }
        };
        let news = match news {
            Ok(Some(news)) => news,
            Ok(None) => SceneNews::Cannot(None),
            Err(failure) => SceneNews::Cannot(Some(failure.to_string())),
        };
        // If nobody listens, the program is about to end.
        let _ = self.news.send(Message::Scene(session, news));
    }

    fn look(
        &mut self,
        session: u64,
        photo: &Photo,
        areas: &Areas,
        waits: bool,
    ) -> Result<Option<Vec<(Kind, String)>>, Failure> {
        self.finder = None;
        if session != self.session {
            // It remembers what it has seen, which belongs to another game.
            (self.reader, self.session, self.known) = (None, session, None);
        }
        if self.reader.is_none() {
            self.reader = self.sight.scene_reader()?;
        }
        let Some(reader) = &mut self.reader else { return Ok(None) };
        // In the text box a mark blinks, which makes every picture a new one. A look costs a tenth of a second.
        let around = fingerprint_around(&photo.picture, areas);
        let looks =
            self.known.filter(|known| (known.0, known.1) == (around, waits)).map_or(0, |known| known.2);
        self.known = Some((around, waits, (looks + 1).min(LOOKS)));
        if looks >= LOOKS {
            return Ok(Some(Vec::new()));
        }
        reader.look(&photo.picture, areas, waits).map(Some)
    }

    fn find(&mut self, photo: &Photo, known: Option<&Areas>) -> Result<Option<SceneNews>, Failure> {
        if self.finder.is_none() {
            self.finder = self.sight.area_finder()?;
        }
        let Some(finder) = &mut self.finder else { return Ok(None) };
        Ok(Some(SceneNews::Found(finder.find(&photo.picture, known)?)))
    }
}

/// A number that is another one if anything has changed.
pub fn fingerprint(picture: &Picture) -> u64 {
    fingerprint_around(picture, &Areas::default())
}

/// A number that is another one if anything has changed outside these areas.
fn fingerprint_around(picture: &Picture, areas: &Areas) -> u64 {
    /// Two pixels, without the bytes that mean nothing.
    const COLOURS: u64 = 0x00ff_ffff_00ff_ffff;
    const PRIME: u64 = 0x0100_0000_01b3;

    let (width, height) = (picture.width(), picture.height());
    let inside: Vec<PixelArea> =
        [areas.text, areas.name].into_iter().flatten().map(|area| area.in_pixels(width, height)).collect();
    let mut sum = 0xcbf2_9ce4_8422_2325_u64;
    for y in 0..height {
        let row = picture.row(y);
        let mut from = 0;
        while from < width {
            let ahead = inside.iter().filter(|area| {
                (area.top..area.top + area.height).contains(&y) && area.left + area.width > from
            });
            let next = ahead.min_by_key(|area| area.left);
            let to = next.map_or(width, |area| area.left.max(from));
            for pixels in row[from as usize * PIXEL..to as usize * PIXEL].chunks(8) {
                let mut two = [0; 8];
                two[..pixels.len()].copy_from_slice(pixels);
                sum = (sum ^ (u64::from_le_bytes(two) & COLOURS)).wrapping_mul(PRIME);
            }
            from = next.map_or(width, |area| area.left + area.width);
        }
    }
    sum
}

/// What is said if a player wants something that cannot be done without the files for reading.
pub const NOT_FETCHED: &str = "The files for reading are not on this computer yet.";

/// Reads a picture that does not change, as if it had been there for a while.
fn read_still(
    mut reader: Box<dyn crate::world::BoxReader>,
    photo: &Photo,
    areas: &Areas,
) -> Result<Answer, Failure> {
    /// After this time without a text there is none.
    const LONG_ENOUGH: Moment = Moment::from_millis(2000);

    let picture = &photo.picture;
    let part = |area: locutura_core::Area| picture.part(area.in_pixels(picture.width(), picture.height()));
    let text = areas.text.map(part).ok_or("There is no text box to try. Mark one first.")?;
    let name = areas.name.map(part);
    let (mut last, mut at) = (None, Moment::default());
    while at <= LONG_ENOUGH {
        if let Some(look) = reader.look(&text, name.as_ref(), at)? {
            last = Some(look);
        }
        let Some(due) = reader.due() else { break };
        at = due.max(Moment(at.0 + std::time::Duration::from_millis(1)));
    }
    let look = last.unwrap_or_default();
    let words: Vec<&str> = look.words().map(|word| word.text.as_str()).collect();
    Ok(Answer::Read { text: words.join(" "), name: look.name })
}

#[cfg(test)]
mod tests {
    use locutura_core::Area;

    use super::*;

    #[test]
    fn only_what_is_outside_the_text_box_makes_another_picture() {
        let areas = Areas {
            text: Area::new(0.1, 0.5, 0.8, 0.4).ok(),
            name: Area::new(0.1, 0.4, 0.2, 0.1).ok(),
            approved: true,
            ..Areas::default()
        };
        let with_dot = |x: usize, y: usize, colour: u8| {
            let mut picture = Picture::new(100, 50);
            picture.reset(100, 50)[(y * 100 + x) * PIXEL] = colour;
            fingerprint_around(&picture, &areas)
        };
        let empty = with_dot(50, 30, 0);
        assert_eq!(with_dot(50, 30, 9), empty, "in the text box");
        assert_eq!(with_dot(15, 22, 9), empty, "on the name plate");
        for (x, y) in [(5, 30), (95, 30), (50, 22), (50, 48), (0, 0), (99, 49)] {
            assert_ne!(with_dot(x, y, 9), empty, "at {x}, {y}");
        }
    }
}
