use std::ops::Range;
use std::time::Duration;

use locutura_core::{Kind, PassageId, Speaker, Utterance};
use locutura_protocol::SpokenLine;

/// The line that is being said, as people see it: whole, although it is said in pieces.
#[derive(Debug, Default)]
pub struct Shown {
    line: Option<SpokenLine>,
    of: Option<(PassageId, Speaker, Kind)>,
    /// The piece that is being said, and its place in the line, in letters.
    piece: Option<(u64, Range<usize>)>,
}

impl Shown {
    /// The line that is being said, or was said last.
    pub const fn line(&self) -> Option<&SpokenLine> {
        self.line.as_ref()
    }

    /// Whatever comes next is a new line, even if it is the same passage: it is being repeated.
    pub fn close(&mut self) {
        self.of = None;
    }

    /// A piece begins to be heard. If it goes on with the line, it is added to it.
    pub fn begin(&mut self, tag: u64, utterance: &Utterance, name: &str) {
        let of = (utterance.passage, utterance.speaker.clone(), utterance.kind);
        let goes_on = self.of.as_ref() == Some(&of);
        let mut text = match &mut self.line {
            Some(line) if goes_on => std::mem::take(&mut line.text) + " ",
            _ => String::new(),
        };
        let from = text.chars().count();
        text.push_str(&utterance.text);
        let character = match &utterance.speaker {
            Speaker::Narrator => None,
            Speaker::Character(id) => Some(id.0.clone()),
        };
        self.piece = Some((tag, from..text.chars().count()));
        self.line = Some(SpokenLine { who: name.to_owned(), character, kind: utterance.kind, text });
        self.of = Some(of);
    }

    /// There is a line that no voice can say, such as "...".
    pub fn rest(&mut self, utterance: &Utterance, name: &str) {
        self.of = None;
        self.begin(0, utterance, name);
        (self.of, self.piece) = (None, None);
    }

    /// The word that is being said when `heard` of a piece has been heard, which is `length` long, as its
    /// place in the line. No engine tells, so it is guessed: every letter takes as long as every other
    /// one, and marks take a little longer.
    pub fn word(&self, tag: u64, heard: Duration, length: Duration) -> Option<(usize, usize)> {
        let (_, place) = self.piece.as_ref().filter(|(piece, _)| *piece == tag)?;
        let letters: Vec<char> = self.line.as_ref()?.text.chars().skip(place.start).collect();
        let whole: u32 = letters.iter().map(|&letter| weight(letter)).sum();
        let part = (heard.as_secs_f32() / length.as_secs_f32().max(0.01)).min(1.0) * whole as f32;
        let mut passed = 0;
        let here = letters.iter().position(|&letter| {
            passed += weight(letter);
            passed as f32 > part
        });
        let here = here.unwrap_or(letters.len().checked_sub(1)?);
        let is_gap = |letter: &char| letter.is_whitespace();
        // In a gap the word before it is still the one.
        let end_before = letters[..=here].iter().rposition(|letter| !is_gap(letter))?;
        let from = letters[..end_before].iter().rposition(is_gap).map_or(0, |gap| gap + 1);
        let to = letters[end_before..].iter().position(is_gap).map_or(letters.len(), |gap| end_before + gap);
        Some((place.start + from, place.start + to))
    }
}

/// How long a letter takes compared with others.
const fn weight(letter: char) -> u32 {
    match letter {
        ',' | ';' | ':' | '—' => 3,
        '.' | '!' | '?' | '…' => 4,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use locutura_core::CharacterId;

    use super::*;

    fn utterance(passage: u64, text: &str) -> Utterance {
        Utterance {
            passage: PassageId(passage),
            speaker: Speaker::Character(CharacterId("ada".into())),
            kind: Kind::Dialogue,
            text: text.into(),
            ends_sentence: false,
        }
    }

    fn seconds(seconds: f32) -> Duration {
        Duration::from_secs_f32(seconds)
    }

    #[test]
    fn pieces_of_a_passage_become_one_line() {
        let mut shown = Shown::default();
        shown.begin(1, &utterance(1, "Well, my dear,"), "Ada");
        shown.begin(2, &utterance(1, "it rains."), "Ada");
        assert_eq!(shown.line().unwrap().text, "Well, my dear, it rains.");
        shown.begin(3, &utterance(2, "It does."), "Ada");
        assert_eq!(shown.line().unwrap().text, "It does.");
    }

    #[test]
    fn the_word_that_is_being_said_moves_through_the_line() {
        let mut shown = Shown::default();
        shown.begin(1, &utterance(1, "Über den"), "Ada");
        shown.begin(2, &utterance(1, "wide wide sea."), "Ada");
        let text: Vec<char> = shown.line().unwrap().text.chars().collect();
        let word = |heard: f32| {
            let (from, to) = shown.word(2, seconds(heard), seconds(2.0)).unwrap();
            text[from..to].iter().collect::<String>()
        };
        assert_eq!([word(0.0), word(0.8), word(1.3), word(9.0)], ["wide", "wide", "sea.", "sea."]);
        assert_eq!(shown.word(2, seconds(0.0), seconds(2.0)), Some((9, 13)));
        assert_eq!(shown.word(1, seconds(0.0), seconds(1.0)), None, "that one is over");
    }

    #[test]
    fn a_line_without_words_is_shown_on_its_own() {
        let mut shown = Shown::default();
        shown.begin(1, &utterance(1, "Yes."), "Ada");
        shown.rest(&utterance(1, "…"), "Ada");
        assert_eq!(shown.line().unwrap().text, "…");
        assert_eq!(shown.word(1, seconds(0.0), seconds(1.0)), None, "nothing is being said");
        shown.begin(2, &utterance(2, "No."), "Ada");
        assert_eq!(shown.line().unwrap().text, "No.");
    }

    #[test]
    fn a_line_that_is_repeated_begins_anew() {
        let mut shown = Shown::default();
        shown.begin(1, &utterance(1, "Yes."), "Ada");
        shown.close();
        shown.begin(2, &utterance(1, "Yes."), "Ada");
        assert_eq!(shown.line().unwrap().text, "Yes.");
    }
}
