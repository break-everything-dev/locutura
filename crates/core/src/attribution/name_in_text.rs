//! Names in the text itself, for games without a name plate.
//!
//! "Ada: Good morning." can be the way in which a game shows who speaks. "Note: Bring water." looks the
//! same and is not. One line cannot tell, so the habits of the game do:
//!
//! - A name of the cast is believed at once, and it proves the habit.
//! - A name directly before a corner bracket, `Ada「Good morning.」`, and `???: Who is there?` are
//!   believed at once, for nothing else looks like that.
//! - Any other name is read out as ordinary text at first. It is believed when the same name comes a
//!   second time in the same way, when three passages have begun with something like a name in this way,
//!   or when the habit is proved already.
//! - Words that often stand before a colon or above a text without speaking, such as "Note" and
//!   "Chapter", are never believed unless somebody in the cast is called that.
//! - Where a game has shown a name plate, it has no other habit; only the cast is believed in its texts.

use crate::text::{has_words, may_be_name};

/// The ways in which games write a name into the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    /// `Ada: Good morning.`
    Colon,
    /// `[Ada] Good morning.` or `【Ada】Good morning.`
    Brackets,
    /// `Ada "Good morning."`
    Quotes,
    /// `Ada「Good morning.」`
    Corners,
    /// On a line of its own above the text.
    Line,
}

/// What could be a name at the beginning of a clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Candidate<'a> {
    way: Way,
    pub(super) name: &'a str,
    /// What is left to be said.
    pub(super) rest: &'a str,
}

/// Looks for a name at the beginning.
pub(super) fn candidate(clause: &str, own_line: bool) -> Option<Candidate<'_>> {
    let clause = clause.trim();
    let found = in_brackets(clause)
        .or_else(|| {
            let (name, rest) = clause.split_once([':', '：'])?;
            let separated = rest.is_empty() || !rest.starts_with(|c: char| c.is_alphanumeric());
            separated.then_some(Candidate { way: Way::Colon, name, rest })
        })
        .or_else(|| {
            let at = clause.find(['「', '『', '“', '"']).filter(|&at| at > 0)?;
            let (name, rest) = clause.split_at(at);
            let way = if rest.starts_with(['「', '『']) { Way::Corners } else { Way::Quotes };
            Some(Candidate { way, name, rest })
        })
        .or_else(|| own_line.then_some(Candidate { way: Way::Line, name: clause, rest: "" }))?;
    let name = found.name.trim();
    may_be_name(name).then_some(Candidate { name, rest: found.rest.trim_start(), ..found })
}

fn in_brackets(clause: &str) -> Option<Candidate<'_>> {
    let mut letters = clause.chars();
    let close = match letters.next()? {
        '[' => ']',
        '【' => '】',
        '<' => '>',
        '〔' => '〕',
        _ => return None,
    };
    let (name, rest) = letters.as_str().split_once(close)?;
    // With nothing behind it, the brackets are around the whole text.
    has_words(rest).then_some(Candidate { way: Way::Brackets, name, rest })
}

/// What the game has done so far.
#[derive(Debug, Default)]
pub(super) struct Habits([Habit; 5]);

#[derive(Debug, Default)]
struct Habit {
    proved: bool,
    /// The names that have come up so far, until the habit is proved.
    names: Vec<String>,
}

impl Habits {
    /// Whether to believe that this is a name. `in_cast` says whether the profile knows it, `has_plates`
    /// whether the game has a name plate. To be asked once for each passage or page.
    pub(super) fn believes(&mut self, candidate: &Candidate<'_>, in_cast: bool, has_plates: bool) -> bool {
        let habit = &mut self.0[candidate.way as usize];
        if in_cast {
            habit.proved = true;
            return true;
        }
        if has_plates || is_label(candidate.name) {
            return false;
        }
        if candidate.way == Way::Corners || !has_words(candidate.name) || habit.proved {
            return true;
        }
        let again = habit.names.iter().any(|name| name == candidate.name);
        habit.names.push(candidate.name.to_owned());
        habit.proved = again || habit.names.len() >= 3;
        habit.proved
    }
}

fn is_label(name: &str) -> bool {
    const LABELS: &[&str] = &[
        "act",
        "answer",
        "chapter",
        "date",
        "day",
        "episode",
        "example",
        "goal",
        "hint",
        "item",
        "listen",
        "location",
        "look",
        "mission",
        "news",
        "no",
        "note",
        "objective",
        "part",
        "place",
        "prologue",
        "epilogue",
        "question",
        "quest",
        "remember",
        "scene",
        "source",
        "system",
        "time",
        "tip",
        "today",
        "tomorrow",
        "tutorial",
        "wait",
        "warning",
        "week",
        "yes",
        "yesterday",
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    let first = name.split_whitespace().next().unwrap_or_default().to_lowercase();
    LABELS.contains(&first.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(clause: &str, own_line: bool) -> Option<(Way, &str, &str)> {
        candidate(clause, own_line).map(|found| (found.way, found.name, found.rest))
    }

    #[test]
    fn a_name_is_seen_in_every_way_of_writing_it() {
        assert_eq!(found("Ada: Good morning.", false), Some((Way::Colon, "Ada", "Good morning.")));
        assert_eq!(found("[Ada] Good morning.", false), Some((Way::Brackets, "Ada", "Good morning.")));
        assert_eq!(found("Ada「Good morning.」", false), Some((Way::Corners, "Ada", "「Good morning.」")));
        assert_eq!(found("Ada \"Good morning.\"", false), Some((Way::Quotes, "Ada", "\"Good morning.\"")));
        assert_eq!(found("Dr. Ade", true), Some((Way::Line, "Dr. Ade", "")));
        assert_eq!(found("???: Who is there?", false), Some((Way::Colon, "???", "Who is there?")));
    }

    #[test]
    fn ordinary_text_has_no_name_in_front() {
        for text in [
            "He said: go.",
            "It is 10:45 now.",
            "She called me \"friend\".",
            "[You found a key.]",
            "Good morning.",
        ] {
            assert_eq!(found(text, false), None, "{text}");
        }
    }

    #[test]
    fn an_unknown_name_is_believed_when_it_comes_again() {
        let mut habits = Habits::default();
        let mut believes = |text| habits.believes(&candidate(text, false).unwrap(), false, false);
        assert!(!believes("Ada: Good morning."));
        assert!(!believes("Ben: Is it?"));
        assert!(believes("Ada: Better than yesterday."));
        assert!(believes("Mia: Shush."), "now the habit is known");
        assert!(!believes("Note: Bring water."));
    }

    #[test]
    fn one_known_name_proves_the_habit() {
        let mut habits = Habits::default();
        assert!(habits.believes(&candidate("Ada: Good morning.", false).unwrap(), true, false));
        assert!(habits.believes(&candidate("Guard: Halt!", false).unwrap(), false, false));
    }

    #[test]
    fn a_game_with_name_plates_needs_no_names_in_the_text() {
        let mut habits = Habits::default();
        for _ in 0..5 {
            assert!(!habits.believes(&candidate("Rule One: No running.", false).unwrap(), false, true));
        }
    }
}
