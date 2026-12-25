use serde::{Deserialize, Serialize};

use crate::Voices;

/// The name by which a profile knows somebody. It never changes, however the game writes the name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CharacterId(pub String);

impl CharacterId {
    /// The id for somebody of whom nothing but the name is known. The same name always gives the same id:
    /// letters and digits in lower case, with a hyphen for everything between them.
    pub fn from_name(name: &str) -> Self {
        let words = name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        let id = words.map(str::to_lowercase).collect::<Vec<_>>().join("-");
        Self(if id.is_empty() { "unknown".to_owned() } else { id })
    }
}

/// Whom a voice should sound like.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    /// A woman or a girl.
    Female,
    /// A man or a boy.
    Male,
    /// Neither, or nobody knows.
    #[default]
    Unknown,
}

/// How old somebody sounds. Nobody hears the difference between 31 and 36.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgeGroup {
    /// Up to about 12.
    Child,
    /// About 13 to 19.
    Teen,
    /// About 20 to 34.
    #[default]
    Young,
    /// About 35 to 59.
    Middle,
    /// 60 and older.
    Old,
}

/// How we know something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    /// The player has said so. Nothing overrules this.
    Player,
    /// A source says so in as many words.
    Documented,
    /// Concluded from something else, and `why` says from what.
    Inferred,
    /// Nobody knows; something had to be taken.
    #[default]
    Default,
}

/// A piece of knowledge, together with where it comes from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Fact<T> {
    /// What is known.
    pub value: T,
    /// How it is known.
    #[serde(default)]
    pub basis: Basis,
    /// Where it was found or what it was concluded from, as a sentence for people.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}

/// Somebody who speaks in the game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    /// Never changes.
    pub id: CharacterId,
    /// The name as people write it.
    pub name: String,
    /// Other names that the game may show for the same person: "Mum", "Dr. Ade". "???" is never one of
    /// them: the voice would give away what the game keeps secret.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    /// Whom the voice should sound like.
    #[serde(default)]
    pub gender: Fact<Gender>,
    /// How old the voice should sound.
    #[serde(default)]
    pub age: Fact<AgeGroup>,
    /// Words about the way of speaking and the temper, such as "soft-spoken" or "energetic".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manner: Vec<Fact<String>>,
    /// How much this one matters: whoever matters more gets the better and more distinct voice.
    #[serde(default)]
    pub weight: u32,
    /// The voice on each engine, once there is one.
    #[serde(default, skip_serializing_if = "Voices::is_empty")]
    pub voices: Voices,
}

impl Character {
    /// Somebody of whom nothing but the name is known.
    pub fn named(name: &str) -> Self {
        Self {
            id: CharacterId::from_name(name),
            name: name.to_owned(),
            aliases: Vec::new(),
            gender: Fact::default(),
            age: Fact::default(),
            manner: Vec::new(),
            weight: 0,
            voices: Voices::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_id_is_made_of_the_letters_of_the_name() {
        assert_eq!(CharacterId::from_name("Dr. Ade  Okoro").0, "dr-ade-okoro");
        assert_eq!(CharacterId::from_name("【René】").0, "rené");
        assert_eq!(CharacterId::from_name("???").0, "unknown");
    }
}
