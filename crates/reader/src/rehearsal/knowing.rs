use std::sync::Arc;
use std::time::Duration;

use locutura_core::{Area, Areas, Kind, Look, Moment, Picture, PixelArea, SeenLine, SeenWord};
use locutura_testkit::Truth;

use super::MadeUpGame;
use crate::world::{AreaFinder, BoxReader, Failure, Places, SceneReader, Sight};

/// Somebody who reads without mistakes, because the game says what is written on it. Otherwise it behaves like
/// the real reader: a word is told when something follows it, and that the text rests, 120 ms after the last letter.
pub struct Knowing {
    game: Arc<MadeUpGame>,
}

/// So long after the last letter the text counts as resting.
const RESTS: Duration = Duration::from_millis(120);

impl Knowing {
    /// Knows this game.
    pub fn the(game: &Arc<MadeUpGame>) -> Self {
        Self { game: game.clone() }
    }
}

impl Sight for Knowing {
    fn box_reader(&self, _: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        Ok(Some(Box::new(KnowsBox::nothing(self.game.clone()))))
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        Ok(Some(Box::new(KnowsPlaces(self.game.clone()))))
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        Ok(Some(Box::new(KnowsScene { game: self.game.clone(), once: Vec::new(), told: Vec::new() })))
    }
}

struct KnowsBox {
    game: Arc<MadeUpGame>,
    beat: Option<usize>,
    /// When which word was complete for the first time.
    since: Vec<Moment>,
    letters: usize,
    grown_at: Moment,
    told: Option<Look>,
    due: Option<Moment>,
}

impl KnowsBox {
    const fn nothing(game: Arc<MadeUpGame>) -> Self {
        Self {
            game,
            beat: None,
            since: Vec::new(),
            letters: 0,
            grown_at: Moment::from_millis(0),
            told: None,
            due: None,
        }
    }
}

impl BoxReader for KnowsBox {
    fn look(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<Option<Look>, Failure> {
        let mut truth = self.game.truth();
        if text.width() < truth.text_box.width * 3 / 4 {
            // Whoever looks at the wrong place sees no text there.
            (truth.text, truth.lines) = (String::new(), Vec::new());
        }
        let turned = self.beat.replace(truth.beat) != Some(truth.beat);
        if turned {
            (self.letters, self.grown_at) = (0, at);
            self.since.clear();
        }
        let letters = truth.text.trim_end().chars().count();
        if letters > self.letters {
            (self.letters, self.grown_at) = (letters, at);
        }
        let still = at.since(self.grown_at) >= RESTS;
        self.due = (!still).then(|| self.grown_at + RESTS);
        let look = Look {
            at,
            lines: self.lines(&truth, still, at),
            name: name.and(truth.plate).map(|plate| plate.text),
            still,
            fresh_page: turned,
        };
        let same = self.told.as_ref().is_some_and(|told| {
            !turned && (&told.lines, &told.name, told.still) == (&look.lines, &look.name, look.still)
        });
        if same {
            return Ok(None);
        }
        self.told = Some(look.clone());
        Ok(Some(look))
    }

    fn due(&self) -> Option<Moment> {
        self.due
    }

    fn trouble(&self) -> Option<String> {
        None
    }

    fn wider(&self, _: Area) -> Option<Area> {
        None
    }
}

impl KnowsBox {
    /// The words that are finished.
    fn lines(&mut self, truth: &Truth, still: bool, at: Moment) -> Vec<SeenLine> {
        let mut number = 0;
        let ends_with_blank = truth.text.ends_with(' ');
        let count = truth.lines.iter().map(|line| line.text.split_whitespace().count()).sum::<usize>();
        let lines = truth.lines.iter().map(|line| {
            let words = line.text.split_whitespace().filter_map(|word| {
                number += 1;
                let whole = number < count || still || ends_with_blank;
                if self.since.len() < number && whole {
                    // A blank has followed it, or time has passed. The last letter was there before.
                    self.since.push(if number < count { at } else { self.grown_at });
                }
                whole.then(|| SeenWord {
                    text: word.to_owned(),
                    confidence: 1.0,
                    whole: true,
                    since: self.since.get(number - 1).copied(),
                })
            });
            SeenLine { words: words.collect() }
        });
        lines.collect::<Vec<_>>().into_iter().filter(|line| !line.words.is_empty()).collect()
    }
}

struct KnowsPlaces(Arc<MadeUpGame>);

impl AreaFinder for KnowsPlaces {
    fn find(&mut self, picture: &Picture, known: Option<&Areas>) -> Result<Option<Places>, Failure> {
        let truth = self.0.truth();
        let part = |area: PixelArea| area.of(picture.width(), picture.height()).ok();
        let name = truth.plate.and_then(|plate| {
            let place = part(plate.area)?;
            // Other names are longer.
            Area::new(place.left(), place.top(), place.width().max(0.25), place.height()).ok()
        });
        let areas = Areas { text: part(truth.text_box), name, ..Areas::default() };
        let is_right = known.is_some_and(|known| {
            let holds = known.text.zip(areas.text).is_some_and(|(known, text)| known.holds(text));
            holds && (known.name.is_some() || name.is_none())
        });
        Ok((!is_right).then_some(Places { areas, sure: 0.9, is_page: false }))
    }
}

struct KnowsScene {
    game: Arc<MadeUpGame>,
    /// What one look has seen, and what has been told.
    once: Vec<(Kind, String)>,
    told: Vec<(Kind, String)>,
}

impl SceneReader for KnowsScene {
    fn look(&mut self, _: &Picture, _: &Areas, _: bool) -> Result<Vec<(Kind, String)>, Failure> {
        let truth = self.game.truth();
        let sounds = truth.sound.into_iter().map(|written| (Kind::Sound, written.text));
        let choices = truth.choices.into_iter().map(|written| (Kind::Choice, written.text));
        let seen: Vec<_> = sounds.chain(choices).collect();
        self.told.retain(|told| seen.contains(told));
        let new: Vec<_> = seen
            .iter()
            .filter(|word| self.once.contains(word) && !self.told.contains(word))
            .cloned()
            .collect();
        self.told.extend(new.iter().cloned());
        self.once = seen;
        Ok(new)
    }
}
