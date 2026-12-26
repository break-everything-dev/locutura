use serde::{Deserialize, Serialize};

use crate::{Area, Character, CharacterId, Fact, Voices};

/// Everything that is remembered about a game, so that it sounds the same the next time.
///
/// It is written to a file that people can read, change and pass on. It never contains sound or
/// pictures, and nothing about the player.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The file name, made from the title once and kept from then on.
    pub id: String,
    /// The title as people write it.
    pub title: String,
    /// File names of programs by which the game is recognised when its window appears.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub programs: Vec<String>,
    /// Where on the screen to look. Without a text box it is searched for.
    pub areas: Areas,
    /// What sort of story it is and when and where it is set, in a sentence or two.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setting: Option<Fact<String>>,
    /// Whether the game has voices of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voiced: Option<Fact<VoiceActing>>,
    /// The voice that tells the story, on each engine.
    #[serde(skip_serializing_if = "Voices::is_empty")]
    pub narrator: Voices,
    /// Who tells the story, if it is one of the characters: they lend the narration their voice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub told_by: Option<CharacterId>,
    /// Everybody who speaks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cast: Vec<Character>,
    /// How words of this game are pronounced: the word, and how it sounds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Pronunciation>,
    /// Where the knowledge comes from, for the credits and for whoever wants to look it up.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
}

/// The parts of the picture that are read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Areas {
    /// The text box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<Area>,
    /// The plate with the name of whoever speaks, if there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Area>,
    /// Whether a person has drawn or approved them. What a person has approved is not searched again.
    pub approved: bool,
    /// Whether several lines have been read well there. Then nobody searches either, but no person has said
    /// that it is right, so the player is still asked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub proven: bool,
}

impl Areas {
    /// Whether they stay until a person says otherwise.
    pub const fn are_kept(&self) -> bool {
        self.approved || self.proven
    }
}

/// How much of a game is spoken by actors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceActing {
    /// Nothing.
    None,
    /// Some scenes or some characters.
    Partial,
    /// Everything.
    Full,
}

/// How a word is said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pronunciation {
    /// The word as the game writes it.
    pub word: String,
    /// Phonetic script between slashes, syllables such as `shih-VAWN`, or any spelling that is read right.
    pub sounds: String,
}

/// Where knowledge about a game was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// Who publishes it.
    pub name: String,
    /// The page for people.
    pub address: String,
    /// Under which licence it may be kept, if that has to be said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
}
