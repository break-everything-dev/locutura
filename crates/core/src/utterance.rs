use serde::{Deserialize, Serialize};

use crate::CharacterId;

/// Counts the texts that the box has shown: everything between two clicks on "next" is one passage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PassageId(pub u64);

/// Something that has become certain about the text in the box.
#[derive(Debug, Clone, PartialEq)]
pub enum Happening {
    /// A new passage has begun to appear.
    Began {
        /// The passage that is beginning.
        passage: PassageId,
        /// What the name plate said, exactly as it was read.
        name: Option<String>,
    },
    /// The next piece of the passage is certain and can be said, although more may follow.
    Clause {
        /// The passage it belongs to.
        passage: PassageId,
        /// The words, joined as they are to be read: lines run on, and words divided at the end of a
        /// line are whole again.
        text: String,
        /// Whether a sentence ends here, for the melody and for the pause that follows.
        ends_sentence: bool,
    },
    /// The game has finished typing the passage and all of it has been handed out.
    Finished {
        /// The passage that is complete.
        passage: PassageId,
    },
    /// The passage is no longer on the screen: the player went on, or the game did.
    Gone {
        /// The passage that has disappeared.
        passage: PassageId,
    },
}

/// Who says something.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    /// Nobody in particular: the voice that tells the story.
    #[default]
    Narrator,
    /// Somebody of the cast.
    Character(CharacterId),
}

/// What kind of text it is. It decides how it is said and whether it is said at all.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The telling of the story.
    #[default]
    Narration,
    /// Somebody speaks.
    Dialogue,
    /// Somebody thinks, which is said more quietly.
    Thought,
    /// A sound that is drawn or written on the picture: "CRASH".
    Sound,
    /// Something else on the picture, such as the title of a chapter or a place and a time.
    Caption,
    /// The options of which the player has to take one.
    Choice,
    /// A description of the picture that Locutura has made itself.
    Scene,
}

/// A piece of text that is ready to be spoken.
#[derive(Debug, Clone, PartialEq)]
pub struct Utterance {
    /// The passage it belongs to.
    pub passage: PassageId,
    /// Who says it.
    pub speaker: Speaker,
    /// What kind of text it is.
    pub kind: Kind,
    /// The words.
    pub text: String,
    /// Whether a sentence ends here.
    pub ends_sentence: bool,
}
