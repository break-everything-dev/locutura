//! What the reader, the window and the command line say to each other.
//!
//! One program reads the game; the window and the command line are its clients and can do the same
//! things. They talk over a socket of the system that only the same user can open, one JSON object in
//! each line:
//!
//! ```text
//! client ► {"id": 7, "ask": {"do": "set_pace", "pace": 1.2}}
//! reader ◄ {"id": 7, "ok": {"is": "done"}}
//! reader ◄ {"news": {"is": "speaking", ...}}      (only after `follow`)
//! ```

mod place;

use std::path::PathBuf;

use locutura_core::{Areas, CharacterId, Kind, OnNext, Profile, Settings, VoiceCard, VoiceChoice};
pub use locutura_platform::Target;
use serde::{Deserialize, Serialize};

pub use place::{address, home};

/// Raised whenever an old client would misunderstand a new reader, or the other way round.
pub const VERSION: u32 = 1;

/// A line from a client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    /// Comes back with the answer.
    pub id: u64,
    /// What is wanted.
    pub ask: Request,
}

/// A line from the reader.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Reply {
    /// It worked.
    Ok {
        /// The number of the letter.
        id: u64,
        /// What came of it.
        ok: Box<Answer>,
    },
    /// It did not.
    Failed {
        /// The number of the letter.
        id: u64,
        /// What happened and what can be done, as sentences for people.
        failed: String,
    },
    /// Something has happened that nobody asked for just now.
    News {
        /// What it is.
        news: Box<News>,
    },
}

/// What a client can ask for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Request {
    /// The first letter of every client.
    Hello {
        /// The client's [`VERSION`].
        version: u32,
    },
    /// How things are.
    Status,
    /// Send [`News`] from now on.
    Follow,
    /// End the reader.
    Quit,

    /// The windows that could be read.
    Targets,
    /// Read this window, with the profile that fits it or that is named.
    Watch {
        /// [`Target::id`].
        target: u64,
        /// The profile to use.
        #[serde(default)]
        profile: Option<String>,
    },
    /// Stop reading the window.
    Leave,

    /// Be quiet until `Resume`.
    Pause,
    /// Speak again.
    Resume,
    /// Say the last line again.
    Repeat,
    /// Skip the rest of the line.
    Skip,
    /// Describe the picture now.
    Describe,
    /// The pace, without writing a whole set of settings. It counts at once.
    SetPace {
        /// 1 is usual.
        pace: f32,
    },
    /// How loud, likewise.
    SetVolume {
        /// From 0 to 1.
        volume: f32,
    },
    /// What to do with a line when the next one comes, likewise.
    SetOnNext {
        /// The new rule.
        on_next: OnNext,
    },

    /// The settings.
    Settings,
    /// Replace the settings.
    SaveSettings {
        /// All of them.
        settings: Box<Settings>,
    },

    /// A picture of the game to draw areas on.
    Picture {
        /// Made smaller until it is no wider than this.
        widest: u32,
    },
    /// Where on the screen that picture is, to draw areas on the game itself.
    Place,
    /// Look for the text box and the name plate. The game should be typing meanwhile.
    FindAreas,
    /// What would be read in these areas now. Nothing is said, kept or remembered.
    TryAreas {
        /// Where to look.
        areas: Areas,
    },
    /// Use these areas and remember them.
    SetAreas {
        /// Where to look.
        areas: Areas,
    },

    /// The profiles that there are.
    Profiles,
    /// One of them.
    Profile {
        /// [`Profile::id`].
        id: String,
    },
    /// Write one. An empty id makes a new one from the title.
    SaveProfile {
        /// The profile.
        profile: Box<Profile>,
    },
    /// Delete one.
    DeleteProfile {
        /// [`Profile::id`].
        id: String,
    },

    /// Take over a profile from a file, for instance one that somebody else has made. It gets an id that
    /// is still free.
    ImportProfile {
        /// The complete path of the file.
        path: PathBuf,
    },
    /// Copy a profile to a file, to pass it on. What is there is replaced.
    ExportProfile {
        /// [`Profile::id`].
        id: String,
        /// The complete path of the file.
        path: PathBuf,
    },

    /// Games with that title, from the sources on the internet.
    SearchGames {
        /// The title or a part of it.
        title: String,
    },
    /// Find out who is in a game and how they sound, and put it into a profile. What the player has
    /// decided is not touched.
    Research {
        /// [`FoundGame::key`].
        key: String,
        /// The profile to add to, or nothing for a new one.
        #[serde(default)]
        profile: Option<String>,
    },
    /// A question about a game that can be pasted into any chat with a language model, for games that no
    /// source knows and players without an assistant.
    ResearchQuestion {
        /// The title.
        title: String,
    },
    /// What the chat has answered, to be put into a profile like a `Research`.
    ResearchAnswer {
        /// The title.
        title: String,
        /// The whole answer.
        text: String,
        /// The profile to add to, or nothing for a new one.
        #[serde(default)]
        profile: Option<String>,
    },
    /// Keep the key of the assistant in the credential store of the system, or forget it.
    SaveKey {
        /// The key, or nothing to forget it. It is never sent back.
        key: Option<String>,
    },
    /// Whether there is such a key.
    HasKey,

    /// The engines and whether they can speak.
    Engines,
    /// The voices of an engine.
    Voices {
        /// The engine.
        engine: String,
    },
    /// Give somebody another voice, because this one does not suit them. What the player says about them
    /// becomes a fact that nothing overrules, and the reader finds the next best voice for it.
    Recast {
        /// [`Profile::id`].
        profile: String,
        /// Who, or nobody for the narrator.
        #[serde(default)]
        character: Option<CharacterId>,
        /// What the voice should be instead.
        wanted: Wanted,
    },
    /// Say something in a voice to hear what it is like.
    Hear {
        /// The voice.
        voice: VoiceChoice,
        /// What to say, or nothing for a sentence that suits everybody.
        #[serde(default)]
        text: Option<String>,
    },

    /// What can be fetched and what is there.
    Downloads,
    /// Fetch one of them.
    Fetch {
        /// [`Download::id`].
        id: String,
    },
    /// Delete one of them, or stop fetching it.
    Discard {
        /// [`Download::id`].
        id: String,
    },

    /// The loudspeakers that there are.
    Devices,
    /// Everybody on the internet whom the reader might ever contact.
    Hosts,
}

/// What a voice should be instead of what it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wanted {
    /// Just another one that suits as well.
    Another,
    /// A woman's or a girl's.
    Woman,
    /// A man's or a boy's.
    Man,
    /// One age group younger.
    Younger,
    /// One age group older.
    Older,
}

/// What comes back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Answer {
    /// It has been done and there is nothing more to say.
    Done,
    /// To `Hello`.
    Hello {
        /// The reader's [`VERSION`].
        version: u32,
        /// Its version for people.
        program: String,
    },
    /// To `Status`.
    Status {
        /// How things are.
        status: Box<Status>,
    },
    /// To `Targets`.
    Targets {
        /// The windows, the most likely games first.
        targets: Vec<Target>,
    },
    /// To `Settings`.
    Settings {
        /// All of them.
        settings: Box<Settings>,
    },
    /// To `Picture`.
    Picture {
        /// A PNG in Base64.
        png: String,
    },
    /// To `Place`: in pixels of the screen, whatever scale the system applies to them.
    Place {
        /// Distance from the left edge of the first screen; screens to the left of it are below zero.
        left: i32,
        /// Distance from its top edge.
        top: i32,
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
    /// To `TryAreas`.
    Read {
        /// The words in the text box, empty if there are none.
        text: String,
        /// What the name plate says, if there is one and it says something.
        name: Option<String>,
    },
    /// To `FindAreas`.
    Areas {
        /// What was found.
        areas: Areas,
        /// How sure, from 0 to 1.
        confidence: f32,
    },
    /// To `Profiles`.
    Profiles {
        /// Their ids and titles.
        profiles: Vec<ProfileEntry>,
    },
    /// To `Profile`, `SaveProfile`, `ImportProfile`, `Recast`, `Research` and `ResearchAnswer`.
    Profile {
        /// As it is now stored.
        profile: Box<Profile>,
    },
    /// To `SearchGames`.
    Games {
        /// The best match first.
        games: Vec<FoundGame>,
    },
    /// To `ResearchQuestion`.
    Question {
        /// The text to paste.
        text: String,
    },
    /// To `Engines`.
    Engines {
        /// The best one first.
        engines: Vec<EngineEntry>,
    },
    /// To `Voices`.
    Voices {
        /// Their cards.
        voices: Vec<VoiceCard>,
    },
    /// To `Downloads`.
    Downloads {
        /// All of them.
        downloads: Vec<Download>,
    },
    /// To `HasKey`.
    Key {
        /// Whether one is kept.
        kept: bool,
    },
    /// To `Devices`.
    Devices {
        /// Their names, the one that the system uses first.
        devices: Vec<String>,
    },
    /// To `Hosts`.
    Hosts {
        /// All of them.
        hosts: Vec<Host>,
    },
}

/// How things are.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    /// The window that is being read.
    pub target: Option<Target>,
    /// The profile that is used for it.
    pub profile: Option<String>,
    /// Whether the player wants quiet.
    pub paused: bool,
    /// Whether there is a text box to look at.
    pub has_text_box: bool,
    /// Whether somebody is speaking at the moment.
    pub speaking: bool,
    /// What is being said, or was said last.
    pub line: Option<SpokenLine>,
    /// The pace that is heard at the moment: what is set, times what catching up adds.
    pub pace: f32,
    /// What stands in the way, as a sentence for people. Empty if all is well.
    pub trouble: String,
    /// Milliseconds from a piece of text being on the screen to its first sound, the middle of the last
    /// few. Nothing before the first line.
    pub delay_ms: Option<u32>,
}

/// A line as it is shown to people.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpokenLine {
    /// The name of whoever speaks, empty for the narrator.
    pub who: String,
    /// The character in the profile.
    pub character: Option<String>,
    /// What kind of text it is.
    pub kind: Kind,
    /// The words so far.
    pub text: String,
}

/// Something has happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum News {
    /// How things are has changed.
    Status {
        /// How they are now.
        status: Box<Status>,
    },
    /// These words of the line are being said now. An estimate from how long the sound is: no engine says
    /// where in it a word begins.
    Saying {
        /// Where they begin in [`SpokenLine::text`], in letters.
        from: usize,
        /// Where they end.
        to: usize,
    },
    /// Settings have changed, whoever has changed them.
    Settings {
        /// All of them.
        settings: Box<Settings>,
    },
    /// A profile has changed, for instance because somebody new has spoken.
    Profile {
        /// Which one.
        id: String,
    },
    /// The shortcut for the panel was pressed.
    TogglePanel,
    /// Something is being fetched.
    Fetching {
        /// [`Download::id`].
        id: String,
        /// Bytes so far.
        done: u64,
        /// Bytes altogether.
        total: u64,
        /// Why it has stopped, if it has. Empty if all is well.
        trouble: String,
    },
    /// The reader is about to end.
    Bye,
}

/// A profile in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEntry {
    /// [`Profile::id`].
    pub id: String,
    /// [`Profile::title`].
    pub title: String,
    /// How many characters it knows.
    pub cast: usize,
}

/// A game that a source knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoundGame {
    /// The source and its number for the game, such as `vndb:v17`.
    pub key: String,
    /// The title.
    pub title: String,
    /// The year it came out, if known.
    pub year: Option<u16>,
    /// The name of the source.
    pub source: String,
}

/// An engine in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineEntry {
    /// The name for settings.
    pub id: String,
    /// The name for people.
    pub name: String,
    /// What it is good for, in a sentence.
    pub summary: String,
    /// Whether it can speak now.
    pub ready: bool,
    /// What is missing if it cannot, and the [`Download::id`] that helps.
    pub needs: Option<String>,
}

/// Something that can be fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Download {
    /// The name for commands.
    pub id: String,
    /// The name for people.
    pub name: String,
    /// What it is needed for, in a sentence.
    pub purpose: String,
    /// The host it comes from.
    pub from: String,
    /// How large it is, in bytes.
    pub bytes: u64,
    /// Its licence and whom to credit.
    pub licence: String,
    /// Whether it is on this computer.
    pub here: bool,
    /// Whether Locutura cannot do without it.
    pub essential: bool,
}

/// Somebody on the internet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Host {
    /// The name, such as `api.vndb.org`.
    pub name: String,
    /// What is asked there and when, in a sentence.
    pub purpose: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn there_and_back<T>(value: &T) -> T
    where
        T: Serialize + serde::de::DeserializeOwned,
    {
        serde_json::from_str(&serde_json::to_string(value).unwrap()).unwrap()
    }

    #[test]
    fn a_letter_is_one_readable_line() {
        let letter = Letter { id: 7, ask: Request::SetPace { pace: 1.25 } };
        let line = serde_json::to_string(&letter).unwrap();
        assert_eq!(line, r#"{"id":7,"ask":{"do":"set_pace","pace":1.25}}"#);
        assert_eq!(there_and_back(&letter), letter);
    }

    #[test]
    fn answers_failures_and_news_are_told_apart() {
        for reply in [
            Reply::Ok { id: 1, ok: Box::new(Answer::Done) },
            Reply::Failed { id: 2, failed: "There is no such window.".into() },
            Reply::News { news: Box::new(News::TogglePanel) },
        ] {
            assert_eq!(there_and_back(&reply), reply);
        }
    }

    #[test]
    fn settings_from_a_file_with_one_line_are_complete() {
        let settings: Settings = serde_json::from_str(r#"{"speech":{"pace":1.5}}"#).unwrap();
        assert!((settings.speech.pace - 1.5).abs() < f32::EPSILON);
        assert_eq!(settings.shortcuts.panel, "Shift+F1");
    }
}
