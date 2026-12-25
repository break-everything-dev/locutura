//! The thread for everything outside the text box. It may take as long as it likes.

use std::sync::Arc;

use crossbeam_channel::{Receiver, Sender};
use locutura_core::{Areas, Kind, Moment};
use locutura_platform::Work;
use locutura_protocol::Answer;

use crate::client::Question;
use crate::desk::Message;
use crate::eyes::Photo;
use crate::runner::yield_to_game;
use crate::world::{AreaFinder, Failure, SceneReader, Sight};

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
    /// Look for the text box.
    Find {
        /// Comes back with the areas.
        session: u64,
        /// The whole window.
        photo: Photo,
    },
    /// Say what would be read in these areas.
    Try {
        /// The whole window.
        photo: Photo,
        /// Where to look.
        areas: Areas,
        /// Who wants to know.
        question: Question,
    },
}

/// What it has to say.
#[derive(Debug, Clone, PartialEq)]
pub enum SceneNews {
    /// These words are new. There may be none.
    Words(Vec<(Kind, String)>),
    /// The text box is here, and so sure is that. Or there is none.
    Found(Option<(Areas, f32)>),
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
}

impl Scene {
    /// Nothing is loaded yet.
    pub fn new(sight: Arc<dyn Sight>, news: Sender<Message>) -> Self {
        Self { sight, news, reader: None, finder: None, session: 0 }
    }

    /// Follows orders until nobody can give any more.
    pub fn run(mut self, orders: &Receiver<SceneOrder>) {
        yield_to_game(Work::Background);
        orders.iter().for_each(|order| self.obey(order));
    }

    /// Does what it is told.
    pub fn obey(&mut self, order: SceneOrder) {
        let (session, news) = match order {
            SceneOrder::Look { session, photo, areas, waits } => {
                (session, self.look(session, &photo, &areas, waits).map(|words| words.map(SceneNews::Words)))
            }
            SceneOrder::Find { session, photo } => (session, self.find(&photo)),
            SceneOrder::Try { photo, areas, question } => {
                return match self.sight.box_reader() {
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
            (self.reader, self.session) = (None, session);
        }
        if self.reader.is_none() {
            self.reader = self.sight.scene_reader()?;
        }
        let Some(reader) = &mut self.reader else { return Ok(None) };
        reader.look(&photo.picture, areas, waits).map(Some)
    }

    fn find(&mut self, photo: &Photo) -> Result<Option<SceneNews>, Failure> {
        if self.finder.is_none() {
            self.finder = self.sight.area_finder()?;
        }
        let Some(finder) = &mut self.finder else { return Ok(None) };
        Ok(Some(SceneNews::Found(finder.find(&photo.picture)?)))
    }
}

/// What is said if a player wants something that cannot be done without the files for reading.
pub const NOT_FETCHED: &str = "The files for reading are not on this computer yet. Fetch them in the settings or with `locutura fetch`.";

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
