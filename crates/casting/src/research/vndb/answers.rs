//! What the database answers, as far as we look at it.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Page<T> {
    pub results: Vec<T>,
    /// Whether there is another page.
    #[serde(default)]
    pub more: bool,
}

#[derive(Debug, Deserialize)]
pub struct Vn {
    pub id: String,
    /// Usually in the original language, in Latin letters.
    pub title: String,
    #[serde(default)]
    pub titles: Vec<Title>,
    pub released: Option<String>,
    /// The language it was written in.
    pub olang: Option<String>,
    /// How many people have rated it.
    #[serde(default)]
    pub votecount: u32,
    /// The average of what players have reported.
    pub length_minutes: Option<u32>,
    #[serde(default)]
    pub tags: Vec<Tag>,
}

#[derive(Debug, Deserialize)]
pub struct Title {
    pub lang: String,
    #[serde(rename = "title")]
    pub original: String,
    pub latin: Option<String>,
    pub official: bool,
}

#[derive(Debug, Deserialize)]
pub struct Tag {
    pub name: String,
    /// `cont` for content; there are also `ero` and `tech`.
    pub category: String,
    /// How many agree, up to 3.
    pub rating: f32,
    pub spoiler: u8,
    #[serde(default)]
    pub lie: bool,
}

#[derive(Debug, Deserialize)]
pub struct Release {
    pub released: Option<String>,
    /// 1 no voices, 2 and 3 some, 4 everything. Nothing if nobody has entered it.
    pub voiced: Option<u8>,
    pub official: bool,
    pub patch: bool,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub languages: Vec<Language>,
    #[serde(default)]
    pub vns: Vec<ReleaseOf>,
}

#[derive(Debug, Deserialize)]
pub struct Language {
    pub lang: String,
}

#[derive(Debug, Deserialize)]
pub struct ReleaseOf {
    pub id: String,
    /// `complete`, `partial` or `trial`.
    pub rtype: String,
}

#[derive(Debug, Deserialize)]
pub struct Person {
    /// In Latin letters, the family name first if the original has it so.
    pub name: String,
    /// In the original letters.
    pub original: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub age: Option<u32>,
    /// What people take the character for, and **a spoiler**: what is true. We never look at the second.
    pub sex: Option<Vec<Option<String>>>,
    /// Likewise.
    pub gender: Option<Vec<Option<String>>>,
    #[serde(default)]
    pub vns: Vec<PersonIn>,
    #[serde(default)]
    pub traits: Vec<Trait>,
}

#[derive(Debug, Deserialize)]
pub struct PersonIn {
    pub id: String,
    /// `main` for the protagonist, `primary`, `side` or `appears`.
    pub role: String,
    /// Above 0 if it is a secret that this person is in the game at all.
    pub spoiler: u8,
}

#[derive(Debug, Deserialize)]
pub struct Trait {
    pub name: String,
    pub group_name: String,
    pub spoiler: u8,
    #[serde(default)]
    pub lie: bool,
    #[serde(default)]
    pub sexual: bool,
}

impl Vn {
    /// The official English title if there is one: that is what the window of the game will say.
    pub fn best_title(&self) -> String {
        let english = self.titles.iter().find(|title| title.lang == "en" && title.official);
        let title = english.map_or(&self.title, |title| title.latin.as_ref().unwrap_or(&title.original));
        crate::text::tidy(title, crate::store::LONGEST_NAME)
    }
}

/// The year of a date such as `2004-01-30` or `2004`. A game that is still to come has none.
pub fn year(date: Option<&str>) -> Option<u16> {
    date?.get(..4)?.parse().ok()
}
