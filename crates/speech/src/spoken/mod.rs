//! From what stands in the game to what is said.
//!
//! ```text
//! “W-w-what?! It's 3:45, Kaede-chan…”
//!   ──► chunks      W-w-what ?!   It's   3:45 ,   Kaede-chan …
//!   ──► rules       each chunk goes to the first rule that knows what it is
//!   ──► parts       wuh wuh what ?!  it's  three forty-five ,  Kaede chan …
//! ```
//!
//! Voices that take text are given [`Part::Word`]s as text, voices that take sounds ask for the sounds. The rule
//! behind all rules: a word may be said wrongly but is never spelt out, unless letters are meant.

mod capitals;
mod chunks;
mod drawn_out;
mod figures;
mod names;
mod noises;
mod numbers;
mod shortened;
mod stammer;
mod taught;
mod written;

pub(crate) use taught::Taught;
pub(crate) use written::written;

use crate::sounds::{self, Word};
use chunks::{Chunk, chunks};

/// Something to say, or a sign that says how.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    Word(Say),
    Mark(Mark),
}

/// One word, for both kinds of voices.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Say {
    /// What a voice is given that reads text.
    pub(crate) text: String,
    /// How it sounds, if the letters do not say it.
    pub(crate) sounds: Option<Word>,
    /// Whether somebody gets stuck here and begins again: "for, forgive me".
    pub(crate) breaks_off: bool,
}

/// What a sign does to the melody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// A short pause.
    Comma,
    /// The end of a sentence.
    Stop,
    Question,
    Exclamation,
    /// "?!"
    Astonishment,
    /// "…": the voice trails off.
    Trail,
}

impl Say {
    /// A word that every voice can read.
    pub(crate) fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), sounds: None, breaks_off: false }
    }

    /// A word that sounds otherwise than it looks.
    pub(crate) fn sounding(text: impl Into<String>, sounds: Word) -> Self {
        Self { text: text.into(), sounds: Some(sounds), breaks_off: false }
    }
}

/// What a rule makes of a chunk.
struct Reading {
    parts: Vec<Part>,
    /// How many of the chunks that follow are used up as well: "5 km" is read in one go.
    also: usize,
    /// Whether the full stop behind it belongs to it, as in "Dr."
    owns_stop: bool,
}

impl Reading {
    fn of(words: impl IntoIterator<Item = Say>) -> Self {
        Self { parts: words.into_iter().map(Part::Word).collect(), also: 0, owns_stop: false }
    }

    /// Several words that need no explanation, divided by spaces.
    fn text(words: &str) -> Self {
        Self::of(words.split_whitespace().map(Say::plain))
    }

    const fn also(mut self, chunks: usize) -> Self {
        self.also = chunks;
        self
    }

    const fn owning_stop(mut self) -> Self {
        self.owns_stop = true;
        self
    }
}

/// What a rule can see: the chunk, and those around it.
struct Near<'a> {
    chunks: &'a [Chunk],
    at: usize,
    /// Whether everything is in capitals, so that they mean nothing.
    all_capitals: bool,
}

impl<'a> Near<'a> {
    fn core(&self) -> &'a str {
        &self.chunks[self.at].core
    }

    /// The chunk before it, unless something divides them.
    fn before(&self) -> &'a str {
        let before = self.at.checked_sub(1).map(|at| &self.chunks[at]);
        before.filter(|before| before.mark.is_none()).map_or("", |before| &before.core)
    }

    /// The chunk after it, unless something divides them.
    fn after(&self) -> &'a str {
        if self.chunks[self.at].mark.is_none() { self.next() } else { "" }
    }

    /// The chunk after it, whatever stands between them.
    fn next(&self) -> &'a str {
        self.chunks.get(self.at + 1).map_or("", |next| &next.core)
    }
}

/// Takes a piece of text apart. `taught` is how the words of this game are said.
pub(crate) fn spoken(text: &str, taught: &Taught) -> Vec<Part> {
    let chunks = chunks(text);
    let letters =
        || chunks.iter().flat_map(|chunk| chunk.core.chars()).filter(|letter| letter.is_alphabetic());
    let all_capitals = letters().count() > 5 && !letters().any(char::is_lowercase);
    let mut parts = Vec::new();
    let mut at = 0;
    while at < chunks.len() {
        let near = Near { chunks: &chunks, at, all_capitals };
        let reading = read(&near, taught);
        at += reading.also;
        let mark = chunks[at.min(chunks.len() - 1)].mark;
        parts.extend(reading.parts);
        let owned = reading.owns_stop && mark == Some(Mark::Stop) && at + 1 < chunks.len();
        // A sign with nothing before it, as in "...right", says nothing.
        if let Some(mark) = mark.filter(|_| !owned && matches!(parts.last(), Some(Part::Word(_)))) {
            parts.push(Part::Mark(mark));
        }
        at += 1;
    }
    parts
}

fn read(near: &Near, taught: &Taught) -> Reading {
    let rules = [
        stammer::read,
        noises::read,
        shortened::read,
        figures::read,
        names::read,
        capitals::read,
        drawn_out::read,
    ];
    taught
        .read(near.core())
        .or_else(|| rules.into_iter().find_map(|rule| rule(near, taught)))
        .unwrap_or_else(|| Reading::of(words(near.core(), taught)))
}

/// The words of a chunk that no rule claims: one, or several with hyphens between them.
fn words(core: &str, taught: &Taught) -> Vec<Say> {
    let parts = core.split(['-', '/', '_']).filter(|part| part.chars().any(char::is_alphanumeric));
    parts.flat_map(|part| word(part, taught)).collect()
}

fn word(part: &str, taught: &Taught) -> Vec<Say> {
    if let Some(say) = taught.say(part) {
        return vec![say];
    }
    if part.chars().any(|sign| sign.is_ascii_digit()) {
        return figures::mixed(part);
    }
    let mut letters = part.chars();
    if let (Some(letter), None) = (letters.next(), letters.next())
        && !"aAiI".contains(letter)
        && let Some(name) = sounds::letters::name_of(letter, false)
    {
        return vec![Say::sounding(part, name)];
    }
    let (sounds, certainty) = sounds::sounds_of(part);
    // A voice that reads text has seen more names than we have. What we know better is its spelling.
    if certainty == sounds::Certainty::Known || sounds.is_empty() {
        vec![Say::plain(part)]
    } else {
        vec![Say::sounding(part, sounds)]
    }
}

/// As a voice reads it, but for the beginning and the end.
#[cfg(test)]
fn as_text(text: &str) -> String {
    written::joined(&spoken(text, &Taught::default()))
}

impl Mark {
    /// As people write it.
    pub(crate) const fn sign(self) -> &'static str {
        match self {
            Self::Comma => ",",
            Self::Stop => ".",
            Self::Question => "?",
            Self::Exclamation => "!",
            Self::Astonishment => "?!",
            Self::Trail => "...",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_sentences_stay_as_they_are() {
        for line in
            ["Wait, what are you doing here?", "She's my sister's best friend.", "Well, if you insist..."]
        {
            assert_eq!(as_text(line), line);
        }
    }

    #[test]
    fn signs_that_nobody_says_disappear() {
        for (written, said) in [
            ("“Really?” she asked.", "Really? she asked."),
            ("...right.", "right."),
            ("I love you ♥", "I love you"),
            ("Good morning~!", "Good morning!"),
            ("Wait—what?", "Wait, what?"),
            ("Ｈｅｌｌｏ！", "Hello!"),
            ("What...?!", "What?!"),
            ("「No.」", "No."),
        ] {
            assert_eq!(as_text(written), said, "{written}");
        }
    }

    #[test]
    fn nothing_comes_of_nothing() {
        for line in ["", "...", "?!", "♪", "—", "***"] {
            assert_eq!(as_text(line), "", "{line}");
        }
    }

    #[test]
    fn a_hiss_is_no_word_with_an_ending() {
        for hiss in ["Sss...", "Ssss", "Sssss!", "Fuuul", "$s", "+s", "s", "eeed", "lyyy", "'s"] {
            // How it sounds is a matter of taste. That it does not end the program is not.
            let _ = spoken(hiss, &Taught::default());
        }
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(2000))]

        /// Whatever a game writes and a recogniser makes of it.
        #[test]
        fn no_text_is_too_strange(text in "([a-zA-Z]{0,4}[sedlyingfut]{0,6}[ '.,!?$+*~0-9\\-…—]{0,3}){0,8}|\\PC{0,40}") {
            let _ = spoken(&text, &Taught::default());
        }
    }
}
