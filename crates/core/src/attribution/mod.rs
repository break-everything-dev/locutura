//! Who says it.
//!
//! | File | Rule |
//! |---|---|
//! | `names` | whom of the cast a name means |
//! | `name_in_text` | when a name at the beginning of the text is one |
//! | `parts` | what quotation marks, brackets and asterisks say about a part of the text |
//! | `spoken_form` | how marks are written so that a voice can read them |

mod name_in_text;
mod names;
mod parts;
mod spoken_form;

use self::name_in_text::{Habits, candidate};
use self::names::{Match, find};
use self::parts::{Manner, Parts};
use self::spoken_form::spoken_form;
use crate::text::{OptionMark, has_words, option_mark};
use crate::{Character, CharacterId, Happening, Kind, PassageId, Profile, Reading, Speaker, Utterance};

/// So many of those who spoke last are remembered, to tell whom a misread name means.
const RECENT: usize = 6;

/// Finds out who says a clause, and makes it ready to be spoken.
///
/// How text is understood:
///
/// | Name | Text | Kind | Voice |
/// |---|---|---|---|
/// | yes | `Good morning.` | dialogue | the character |
/// | yes | `"Good morning." She sat down.` | dialogue, then narration | the character, then who tells the story |
/// | no | `The rain had stopped.` | narration | who tells the story |
/// | no | `"Good morning."` | dialogue | who tells the story |
/// | either | `(What a day.)`, `*What a day it was*` | thought | the character, or who tells the story |
/// | either | `*sighs*`, `(quietly) Come in.` | narration for the remark | who tells the story |
/// | no | `1. Go left`, `> Go left` | choice | who tells the story |
///
/// Whoever tells the story is [`Profile::told_by`], or the narrator. A quotation without a name is theirs
/// for two reasons: in games with name plates it is the hero whose lines often have none, and in games
/// without them it is read like a book, by one voice. A guess from the words around it would often come
/// too late, since "said Ada" follows what she has said, and a wrong voice confuses more than none.
#[derive(Debug, Default)]
pub struct Attribution {
    habits: Habits,
    has_plates: bool,
    /// Lines with a name that were in quotation marks, less those that were not.
    quoted: i32,
    recent: Vec<CharacterId>,
    /// Who was named last, so that the name is not said again before every line.
    announced: Option<CharacterId>,
    passage: Passage,
}

/// What came of a happening.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Attributed {
    /// What there is to say, in order. All of it, whether the player wants to hear it or not:
    /// [`Pacing`](crate::Pacing) knows what is left out.
    pub utterances: Vec<Utterance>,
    /// Somebody who speaks for the first time and is not in the cast. Add them to the profile, or they
    /// are new again the next time.
    pub newcomer: Option<Character>,
}

#[derive(Debug, Default)]
struct Passage {
    id: PassageId,
    /// Who speaks, according to the name plate or a name in the text.
    speaker: Option<CharacterId>,
    /// Their name for people.
    name: String,
    has_plate: bool,
    /// Whether a page begins, which is where a name can stand in the text.
    begins: bool,
    /// Whether a sentence begins: there, only the cast is looked for.
    sentence_begins: bool,
    /// Whether quotation marks separate what is said from what is told, once that is known.
    quotes: Option<bool>,
    lists_options: bool,
    parts: Parts,
}

impl Attribution {
    /// Takes note of what has happened to the text.
    pub fn attribute(&mut self, happening: &Happening, profile: &Profile, reading: &Reading) -> Attributed {
        match happening {
            Happening::Began { passage, name } => {
                self.passage =
                    Passage { id: *passage, begins: true, sentence_begins: true, ..Passage::default() };
                let newcomer = name.as_deref().and_then(|name| {
                    (self.has_plates, self.passage.has_plate) = (true, true);
                    self.give_floor_to(name, profile)
                });
                Attributed { newcomer, ..Attributed::default() }
            }
            Happening::Clause { text, ends_sentence, own_line, .. } => {
                let attributed = self.clause(text, *ends_sentence, *own_line, profile, reading);
                self.passage.sentence_begins = *ends_sentence;
                attributed
            }
            Happening::Finished { .. } => {
                self.passage.parts = Parts::default();
                self.passage.begins = true;
                if !self.passage.has_plate {
                    self.passage.speaker = None;
                }
                Attributed::default()
            }
            Happening::Gone { .. } => Attributed::default(),
        }
    }

    fn clause(
        &mut self,
        text: &str,
        ends: bool,
        own_line: bool,
        profile: &Profile,
        reading: &Reading,
    ) -> Attributed {
        let (text, newcomer) = self.take_name(text, own_line, profile);
        let begins = std::mem::replace(&mut self.passage.begins, false);
        if text.is_empty() {
            return Attributed { newcomer, ..Attributed::default() };
        }
        let teller = match &profile.told_by {
            Some(id) if profile.cast.iter().any(|person| person.id == *id) => Speaker::Character(id.clone()),
            _ => Speaker::Narrator,
        };
        if self.passage.speaker.is_none()
            && (begins || self.passage.lists_options)
            && let Some(option) = option(text)
        {
            self.passage.lists_options = true;
            let choice = (teller, Kind::Choice, option.to_owned());
            return Attributed { utterances: self.utterances(vec![choice], true, reading), newcomer };
        }
        let quotes = self.quotes_matter(text);
        let mut said = Vec::new();
        for (manner, text) in self.passage.parts.of(text, quotes) {
            let named = self.passage.speaker.clone().map(Speaker::Character);
            let (speaker, kind) = match (manner, named) {
                (Manner::Plain, Some(named)) if !quotes => (named, Kind::Dialogue),
                (Manner::Plain | Manner::Direction, _) => (teller.clone(), Kind::Narration),
                (Manner::Quoted, named) => (named.unwrap_or_else(|| teller.clone()), Kind::Dialogue),
                (Manner::Bracketed, named) => (named.unwrap_or_else(|| teller.clone()), Kind::Thought),
            };
            said.push((speaker, kind, text));
        }
        Attributed { utterances: self.utterances(said, ends, reading), newcomer }
    }

    /// Takes a name off the beginning of the text, if there is one, and lets that character speak.
    fn take_name<'a>(
        &mut self,
        text: &'a str,
        own_line: bool,
        profile: &Profile,
    ) -> (&'a str, Option<Character>) {
        let passage = &self.passage;
        if passage.has_plate || !(passage.begins || passage.sentence_begins) {
            return (text.trim(), None);
        }
        let Some(candidate) = candidate(text, own_line) else { return (text.trim(), None) };
        let in_cast = matches!(find(&profile.cast, candidate.name, &self.recent), Match::Known(_));
        if !in_cast && !passage.begins || !self.habits.believes(&candidate, in_cast, self.has_plates) {
            return (text.trim(), None);
        }
        let newcomer = self.give_floor_to(candidate.name, profile);
        (self.passage.parts, self.passage.quotes) = (Parts::default(), None);
        (candidate.rest, newcomer)
    }

    /// From now on, whoever has this name speaks. Returns them if they are new.
    fn give_floor_to(&mut self, name: &str, profile: &Profile) -> Option<Character> {
        let (id, newcomer) = match find(&profile.cast, name, &self.recent) {
            Match::Known(person) => {
                self.passage.name.clone_from(&person.name);
                (person.id.clone(), None)
            }
            Match::Stranger(name) => {
                let newcomer = Character::named(&name);
                self.passage.name = name;
                (newcomer.id.clone(), Some(newcomer))
            }
        };
        self.recent.retain(|before| *before != id);
        self.recent.insert(0, id.clone());
        self.recent.truncate(RECENT);
        self.passage.speaker = Some(id);
        newcomer
    }

    /// Whether quotation marks mean anything. Without a name they do. With one they do if the line
    /// begins with them, unless the game usually leaves them out: then somebody is quoting.
    fn quotes_matter(&mut self, text: &str) -> bool {
        if self.passage.speaker.is_none() {
            return true;
        }
        if let Some(known) = self.passage.quotes {
            return known;
        }
        let quoted = text.starts_with(['"', '“', '„', '«', '「', '『', '‘']);
        // Corner brackets are never used for anything but speech.
        let matter = quoted && (self.quoted >= 0 || text.starts_with(['「', '『']));
        self.quoted = (self.quoted + if quoted { 1 } else { -1 }).clamp(-8, 8);
        *self.passage.quotes.insert(matter)
    }

    /// Makes the parts of a clause ready to be spoken. `ends` says whether the clause ends a sentence.
    fn utterances(
        &mut self,
        said: Vec<(Speaker, Kind, String)>,
        ends: bool,
        reading: &Reading,
    ) -> Vec<Utterance> {
        let last = said.len().saturating_sub(1);
        let mut utterances = Vec::with_capacity(said.len());
        for (index, (speaker, kind, text)) in said.into_iter().enumerate() {
            let text = spoken_form(&text);
            if !has_words(&text) {
                continue;
            }
            if kind == Kind::Dialogue
                && reading.names
                && let Some(name) = self.name_to_say(&speaker)
            {
                utterances.push(self.utterance(Speaker::Narrator, Kind::Caption, name, true));
            }
            let ends_sentence = if index == last { ends } else { text.ends_with(['.', '!', '?']) };
            utterances.push(self.utterance(speaker, kind, text, ends_sentence));
        }
        utterances
    }

    fn utterance(&self, speaker: Speaker, kind: Kind, text: String, ends_sentence: bool) -> Utterance {
        Utterance { passage: self.passage.id, speaker, kind, text, ends_sentence }
    }

    /// The name on the plate or in the text, unless the same one was said last.
    fn name_to_say(&mut self, speaker: &Speaker) -> Option<String> {
        let Speaker::Character(id) = speaker else { return None };
        if self.passage.speaker.as_ref() != Some(id) || self.announced.as_ref() == Some(id) {
            return None;
        }
        self.announced = Some(id.clone());
        Some(if has_words(&self.passage.name) { self.passage.name.clone() } else { "Unknown".to_owned() })
    }
}

/// The text of an option, if the line looks like one. A number stays, because the player may have to
/// press it.
fn option(text: &str) -> Option<&str> {
    let (mark, rest) = text.split_once(' ')?;
    let option = match option_mark(mark)? {
        OptionMark::Number => text,
        OptionMark::Pointer => rest,
    };
    has_words(rest).then_some(option)
}
