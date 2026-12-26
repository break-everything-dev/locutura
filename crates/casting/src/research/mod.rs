//! Finding out who is in a game, how they sound and whether they have voices already.
//!
//! ```text
//! title ──► search ──► the player picks one ──► look_up ──► Findings ──► merge ──► Profile
//!                                                              ▲
//!                  question ──► any chat ──► read_answer ──────┘
//! ```
//!
//! Which knowledge beats which is written down in `docs/research.md`.

mod answer;
mod assistant;
mod credentials;
mod hosts;
mod http;
mod merge;
mod steam;
mod vndb;
mod web;

use std::sync::Arc;

use locutura_core::{Character, Fact, Settings, Source as Credit, VoiceActing};
use thiserror::Error;

pub use answer::{question, read_answer};
pub use credentials::{Key, KeyError, assistant_key, save_assistant_key};
pub use hosts::{HOSTS, Host};
pub use http::{Address, Http, Request, Response};
pub use merge::merge;
pub use web::{Web, connection};

use vndb::age_group;

/// Somebody who knows about games.
pub trait Source {
    /// The word in front of the colon in [`FoundGame::key`].
    fn id(&self) -> &'static str;
    /// Games with that title or a similar one.
    fn search(&self, title: &str) -> Result<Vec<FoundGame>, ResearchError>;
    /// What is known about the game with that number.
    fn look_up(&self, number: &str) -> Result<Findings, ResearchError>;
}

/// A game that a source knows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundGame {
    /// The source and its number for the game, such as `vndb:v17`.
    pub key: String,
    /// The title, in English if there is an official one.
    pub title: String,
    /// The year it came out, if known.
    pub year: Option<u16>,
    /// The name of the source, for people.
    pub source: String,
}

/// What a search has found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    /// The best match first.
    pub games: Vec<FoundGame>,
    /// Who could not be asked, as sentences for people.
    pub remarks: Vec<String>,
}

/// What a source knows about a game. No spoilers: whoever has a secret is as they first appear.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Findings {
    /// The title, in English if there is an official one.
    pub title: String,
    /// What sort of story it is, when and where it is set.
    pub setting: Option<Fact<String>>,
    /// Whether it has voices of its own.
    pub voiced: Option<Fact<VoiceActing>>,
    /// Who is in it. Their ids are not unique yet; [`merge()`] sees to that.
    pub cast: Vec<Character>,
    /// Whom to credit.
    pub sources: Vec<Credit>,
    /// What went wrong on the way without spoiling the rest, as sentences for people.
    pub remarks: Vec<String>,
}

/// Why nothing was found out.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ResearchError {
    /// The player has asked for silence.
    #[error("Locutura is set to stay offline. Allow it to go online in the settings to look up games.")]
    Offline,
    /// No connection, or none that can be trusted.
    #[error("Could not reach {who}: {why}. Check the connection and try again.")]
    Unreachable {
        /// The name of the host.
        who: String,
        /// What is wrong.
        why: String,
    },
    /// It has been asked too often, by us or by others behind the same connection.
    #[error("{0} has too much to do at the moment. Try again in a few minutes.")]
    Busy(String),
    /// It has answered that it will not answer.
    #[error("{who} refused the question ({status}). {hint}")]
    Refused {
        /// The name of the host.
        who: String,
        /// The number that says why.
        status: u16,
        /// What can be done.
        hint: &'static str,
    },
    /// The answer makes no sense to this version.
    #[error(
        "{0} has answered in a way that this version of Locutura does not understand. Look for a new one."
    )]
    Unexpected(String),
    /// There is no such game.
    #[error("{0} does not know this game.")]
    UnknownGame(String),
    /// A key that no source has given out.
    #[error("‘{0}’ is not a game that was found. Search for the title first.")]
    BadKey(String),
    /// No model has been chosen.
    #[error(
        "No assistant is set up. Choose one in the settings, or take the question to any chat and paste the answer."
    )]
    NoAssistant,
    /// Everybody on the way could read the key.
    #[error("The key would travel to {0} without protection. Use an address that begins with https.")]
    Unprotected(String),
    /// The language model has not done what it was asked for.
    #[error("There is no list of characters in this answer. {0}")]
    NoAnswer(String),
    /// The language model has said nothing about a picture.
    #[error("The assistant did not say anything about the picture. Its model may not be able to see.")]
    NoDescription,
}

/// The word in front of a title that is a question for the assistant.
const ASSISTANT: &str = "assistant";

/// Everybody who can be asked.
pub struct Research {
    http: Arc<dyn Http>,
    settings: Settings,
    key: Option<Key>,
}

impl Research {
    /// Asks over the given connection, usually [`Web`]. The key is for the assistant, if it wants one.
    pub fn new(http: Arc<dyn Http>, settings: &Settings, key: Option<Key>) -> Self {
        Self { http, settings: settings.clone(), key }
    }

    /// Games with that title, the best match first. The last one stands for asking the assistant, if there
    /// is one. Fails only if nobody has answered.
    pub fn search(&self, title: &str) -> Result<Search, ResearchError> {
        let title = crate::text::tidy(title, crate::store::LONGEST_NAME);
        let (mut games, mut failures) = (Vec::new(), Vec::new());
        match self.sources() {
            Ok(sources) => {
                for source in &sources {
                    match source.search(&title) {
                        Ok(found) => games.extend(found),
                        Err(failure) => failures.push(failure),
                    }
                }
            }
            // An assistant on this computer can be asked all the same.
            Err(offline) => failures.push(offline),
        }
        games.sort_by_key(|game| crate::names::distance(&title, &game.title));
        if self.settings.may_ask_assistant() && !title.is_empty() {
            let source = format!("{}, may be wrong", self.settings.assistant.model);
            games.push(FoundGame { key: format!("{ASSISTANT}:{title}"), title, year: None, source });
        }
        let remarks = failures.iter().map(ToString::to_string).collect();
        match failures.into_iter().next() {
            Some(failure) if games.is_empty() => Err(failure),
            _ => Ok(Search { games, remarks }),
        }
    }

    /// Everything about the game with that [`FoundGame::key`]. If the source knows nobody in it and there is
    /// an assistant, that one is asked as well.
    pub fn look_up(&self, key: &str) -> Result<Findings, ResearchError> {
        let (source, number) = key.split_once(':').ok_or_else(|| ResearchError::BadKey(key.to_owned()))?;
        if source == ASSISTANT {
            return self.assistant()?.ask(number);
        }
        let sources = self.sources()?;
        let source = sources.iter().find(|known| known.id() == source);
        let mut found = source.ok_or_else(|| ResearchError::BadKey(key.to_owned()))?.look_up(number)?;
        if found.cast.is_empty() && self.settings.may_ask_assistant() {
            match self.assistant()?.ask(&found.title) {
                Ok(guessed) => found.complete(guessed),
                Err(failure) => found.remarks.push(failure.to_string()),
            }
        }
        Ok(found)
    }

    /// What can be seen on a picture, in one sentence. `png` should be small: it is sent to the assistant, and
    /// more pixels take longer without telling more.
    pub fn describe(&self, png: &[u8]) -> Result<String, ResearchError> {
        self.assistant()?.describe(png)
    }

    fn sources(&self) -> Result<Vec<Box<dyn Source + '_>>, ResearchError> {
        if self.settings.offline {
            return Err(ResearchError::Offline);
        }
        Ok(vec![Box::new(vndb::Vndb::new(&*self.http)), Box::new(steam::Steam::new(&*self.http))])
    }

    /// The assistant, unless the player wants to stay offline and it is somewhere else.
    fn assistant(&self) -> Result<assistant::Asking<'_>, ResearchError> {
        if self.settings.offline && !self.settings.assistant.is_on_this_computer() {
            return Err(ResearchError::Offline);
        }
        Ok(assistant::Asking::new(&*self.http, &self.settings.assistant, self.key.as_ref()))
    }
}

impl Findings {
    /// Adds what somebody less reliable says about things that are still open.
    fn complete(&mut self, other: Self) {
        self.setting = self.setting.take().or(other.setting);
        self.voiced = self.voiced.take().or(other.voiced);
        self.cast.extend(other.cast);
        self.sources.extend(other.sources);
        self.remarks.extend(other.remarks);
    }
}
