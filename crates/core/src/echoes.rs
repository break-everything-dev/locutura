//! A line that comes back is not a new one.
//!
//! The player opens a menu, hides the box, or makes the window larger, and then the same line stands there
//! again. Who has heard it to its end does not want to hear it once more. But two people may well say "No."
//! one after the other, so it takes more than the same words: something has to have come between.

use std::time::Duration;

use crate::text::Letters;
use crate::{Happening, Moment, PassageId, Utterance};

/// So long the box has to have been empty. Between two lines games clear it for a moment at most.
const AWAY: Duration = Duration::from_millis(500);
/// Whatever takes longer to appear is typed.
const TYPED: Duration = Duration::from_millis(100);
/// After so many typed texts, one that is there at once is no line of the story but a menu on top of it.
const USUAL: u32 = 3;
/// One letter of so many may have been read in another way.
const LETTERS_FOR_A_MISTAKE: usize = 12;

/// Holds back what has been said already.
///
/// While a text could still be the one before, nothing of it is handed out. As soon as it says something
/// else, all of it is.
#[derive(Debug, Default)]
pub struct Echoes {
    /// The last text that was heard to its end, and when it went.
    before: Option<(Vec<String>, Moment)>,
    current: Option<Current>,
    /// The box has moved, or the window has another size.
    disturbed: bool,
    /// Texts that were typed.
    typed: u32,
}

#[derive(Debug)]
struct Current {
    passage: PassageId,
    began: Moment,
    is_typed: bool,
    words: Vec<String>,
    /// What is held back, while this may be an echo.
    held: Option<Vec<Utterance>>,
}

impl Echoes {
    /// What is read from now on comes from another place, or has another size.
    pub const fn disturb(&mut self) {
        self.disturbed = true;
    }

    /// Takes note of what has happened to the text, and returns those utterances that are to be said.
    /// `heard` is whether the player has heard the text to its end, which counts when it goes.
    pub fn let_through(
        &mut self,
        happening: &Happening,
        utterances: Vec<Utterance>,
        heard: bool,
        now: Moment,
    ) -> Vec<Utterance> {
        match happening {
            Happening::Began { passage, .. } => {
                let disturbed = std::mem::take(&mut self.disturbed);
                let gone = self.before.as_ref().map(|(_, gone)| *gone);
                let may_be_echo = gone.is_some_and(|gone| disturbed || now.since(gone) >= AWAY);
                let (held, say) =
                    if may_be_echo { (Some(utterances), Vec::new()) } else { (None, utterances) };
                let (began, is_typed) = (now, false);
                self.current = Some(Current { passage: *passage, began, is_typed, words: Vec::new(), held });
                say
            }
            Happening::Clause { passage, text, since, .. } => {
                let Some(current) = self.current.as_mut().filter(|current| current.passage == *passage)
                else {
                    return utterances;
                };
                current.words.extend(words(text));
                current.is_typed |= since.since(current.began) >= TYPED;
                let Some(mut held) = current.held.take() else { return utterances };
                held.extend(utterances);
                let before = self.before.as_ref().map_or(&[][..], |(words, _)| words);
                if !is_beginning(&current.words, before) {
                    return held;
                }
                current.held = Some(held);
                Vec::new()
            }
            Happening::Finished { .. } => {
                let Some(current) = &mut self.current else { return utterances };
                let before = self.before.as_ref().map_or(&[][..], |(words, _)| words);
                // A part of what was there is something new after all, though not much.
                if current.words.len() < before.len() {
                    current.held.take().unwrap_or_default()
                } else {
                    Vec::new()
                }
            }
            Happening::Gone { passage } => {
                if let Some(current) = self.current.take_if(|current| current.passage == *passage) {
                    let is_echo = current.held.is_some();
                    let is_menu = self.typed >= USUAL && !current.is_typed && !is_echo;
                    self.typed += u32::from(current.is_typed);
                    if is_menu && self.before.is_some() {
                        // The line may still be there behind it.
                        self.disturbed = true;
                    } else if (heard || is_echo) && !current.words.is_empty() {
                        self.before = Some((current.words, now));
                    } else {
                        self.before = None;
                    }
                }
                utterances
            }
        }
    }
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    let bare = |word: &str| word.chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    text.split_whitespace().map(bare).filter(|word| !word.is_empty())
}

/// Whether the text says the same as the one before, as far as it goes.
fn is_beginning(text: &[String], before: &[String]) -> bool {
    if text.len() > before.len() {
        return false;
    }
    let letters: usize = text.iter().map(String::len).sum();
    let mistakes: usize = text
        .iter()
        .zip(before)
        .map(|(one, other)| if one == other { 0 } else { Letters::of(one).distance(&Letters::of(other)) })
        .sum();
    mistakes <= letters / LETTERS_FOR_A_MISTAKE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, Speaker};

    /// A voice that says what it is allowed to.
    #[derive(Default)]
    struct Play {
        /// How long the game types.
        types: u64,
        echoes: Echoes,
        now: u64,
        texts: u64,
        said: Vec<String>,
    }

    impl Play {
        fn tell(&mut self, happening: &Happening, text: Option<&str>, heard: bool) {
            let utterance = |text: &str| Utterance {
                passage: PassageId(self.texts),
                speaker: Speaker::Narrator,
                kind: Kind::Narration,
                text: text.to_owned(),
                ends_sentence: true,
            };
            let utterances = text.map(utterance).into_iter().collect();
            let now = Moment::from_millis(self.now);
            let said = self.echoes.let_through(happening, utterances, heard, now);
            self.said.extend(said.into_iter().map(|utterance| utterance.text));
        }

        /// A text comes, clause by clause, and goes after a second.
        fn show(&mut self, clauses: &[&str], heard: bool) {
            self.texts += 1;
            let passage = PassageId(self.texts);
            self.tell(&Happening::Began { passage, name: None }, None, false);
            self.now += self.types;
            for clause in clauses {
                let since = Moment::from_millis(self.now);
                let (text, own_line) = ((*clause).to_owned(), false);
                let clause = Happening::Clause { passage, text, ends_sentence: true, own_line, since };
                let Happening::Clause { text, .. } = &clause else { unreachable!() };
                self.tell(&clause, Some(text), false);
            }
            self.tell(&Happening::Finished { passage }, None, false);
            self.now += 1000;
            self.tell(&Happening::Gone { passage }, None, heard);
        }
    }

    const LINE: [&str; 2] = ["The harbour was quiet.", "Nobody had lit the lamps."];

    #[test]
    fn a_line_that_was_heard_is_not_said_again_after_a_menu() {
        let mut play = Play::default();
        play.show(&LINE, true);
        play.now += 4000;
        play.show(&LINE, false);
        play.now += 4000;
        // Read a little differently, and once more.
        play.show(&["The harb0ur was quiet.", "Nobody had lit the 1amps."], false);
        assert_eq!(play.said, LINE);
    }

    #[test]
    fn what_was_not_heard_is_said_again() {
        let mut play = Play::default();
        play.show(&LINE, false);
        play.now += 4000;
        play.show(&LINE, true);
        assert_eq!(play.said, [LINE, LINE].concat());
    }

    #[test]
    fn two_people_may_say_the_same() {
        let mut play = Play::default();
        play.show(&["No."], true);
        play.now += 200;
        play.show(&["No."], true);
        assert_eq!(play.said, ["No.", "No."]);
    }

    #[test]
    fn a_line_that_only_begins_like_the_one_before_is_said_from_its_beginning() {
        let mut play = Play::default();
        play.show(&["No."], true);
        play.now += 4000;
        play.show(&["No.", "I will not."], true);
        play.now += 4000;
        play.show(&["No."], true);
        assert_eq!(play.said, ["No.", "No.", "I will not.", "No."]);
    }

    #[test]
    fn if_the_box_moves_nothing_has_to_be_empty() {
        let mut play = Play::default();
        play.show(&LINE, true);
        play.echoes.disturb();
        play.show(&LINE, false);
        assert_eq!(play.said, LINE);
    }

    #[test]
    fn a_menu_that_was_read_by_mistake_is_not_a_line_between_two() {
        let mut play = Play { types: 800, ..Play::default() };
        for line in ["Nobody came.", "Nobody left.", "It rained."] {
            play.show(&[line], true);
        }
        play.show(&LINE, true);
        play.types = 0;
        play.show(&["Empty slot.", "Empty slot."], false);
        play.show(&LINE, false);
        assert_eq!(
            play.said[3..],
            ["The harbour was quiet.", "Nobody had lit the lamps.", "Empty slot.", "Empty slot."]
        );
        // Whoever goes back in the story wants to hear it again.
        play.types = 800;
        play.show(&["It stopped raining."], true);
        play.show(&LINE, true);
        assert_eq!(play.said.len(), 10);
    }
}
