//! Where a text may be cut so that the pieces sound right, and how its lines are joined.
//!
//! What a voice needs is a phrase that can be said in one breath. What the player needs is that it
//! begins soon. So the first piece may be short, and the later ones are longer: while the first is being
//! said there is time for the game to type more.

use super::word::Word;
use crate::text::{closes, has_words, is_title, may_be_name, opens, option_mark, space_between};

/// The shortest pieces that end at a comma, in letters: the first of a page, and the others. At 15
/// letters a second the first lasts 0.8 seconds, in which a game types about 25 more.
const SHORTEST: [usize; 2] = [12, 25];
/// From this length on a piece may also end where a speaker could take a breath without a comma.
const LONG: [usize; 2] = [40, 60];

/// Whether the game is still typing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Typing {
    /// It is, or it has only just stopped.
    Goes,
    /// It has stopped for longer than letters take.
    Pauses,
    /// It has ended.
    Over,
}

/// The end of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cut {
    /// The number of the first word that does not belong to it.
    pub(super) end: usize,
    pub(super) ends_sentence: bool,
    pub(super) own_line: bool,
}

/// What comes after a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// The phrase goes on.
    None,
    /// It depends on the next word, which is not there yet.
    Open,
    /// No mark, but a breath can be taken.
    Breath,
    /// A comma, a dash, dots.
    Pause,
    /// The end of a sentence.
    Full,
}

/// Finds the end of the piece that begins at `from`, looking only at words before `until`: they are
/// certain, the ones behind them are not and are only asked what the text goes on with. `fresh` is the
/// first piece of a page.
pub(super) fn cut(words: &[Word], from: usize, until: usize, fresh: bool, typing: Typing) -> Option<Cut> {
    let (shortest, long) = if fresh { (SHORTEST[0], LONG[0]) } else { (SHORTEST[1], LONG[1]) };
    let (mut length, mut speakable, mut ending) = (0, false, "");
    for here in from..until {
        let word = &words[here];
        length += word.text.len() + 1;
        speakable |= has_words(&word.text);
        if !is_only_closing(&word.text) {
            ending = &word.text;
        }
        let next = words.get(here + 1);
        if !speakable || next.is_some_and(|next| is_only_closing(&next.text)) {
            continue;
        }
        let end = here + 1;
        if next.is_some_and(|next| stands_alone(words, here, next)) {
            let own_line = from == line_begin(words, here);
            return Some(Cut { end, ends_sentence: true, own_line });
        }
        let begins_line = here == 0 || words[here - 1].ends_line;
        let at_edge = next.is_none() && typing != Typing::Goes;
        match stop(ending, begins_line, word.ends_line, next) {
            Stop::Full => return Some(Cut { end, ends_sentence: true, own_line: false }),
            Stop::Open if at_edge => return Some(Cut { end, ends_sentence: true, own_line: false }),
            Stop::Pause if length > shortest || at_edge => {
                return Some(Cut { end, ends_sentence: false, own_line: false });
            }
            Stop::Breath if length > long => return Some(Cut { end, ends_sentence: false, own_line: false }),
            _ => {}
        }
    }
    let rest = typing == Typing::Over && from < until;
    rest.then(|| Cut { end: until, ends_sentence: !ends_open(&words[until - 1].text), own_line: false })
}

/// The words as they are to be read: lines run on, and words that were divided are whole again.
pub(super) fn joined(words: &[Word]) -> String {
    let mut text = String::with_capacity(words.iter().map(|word| word.text.len() + 1).sum());
    for (index, word) in words.iter().enumerate() {
        match index.checked_sub(1).map(|before| &words[before]) {
            None => {}
            Some(_) if word.glued => {}
            Some(before) => match hyphen(before, word) {
                Hyphen::None => text.extend(space_between(&before.text, &word.text).then_some(' ')),
                Hyphen::Belongs => {}
                Hyphen::Divides => {
                    text.pop();
                }
            },
        }
        text.push_str(&word.text);
    }
    text
}

/// Whether the line that ends with the word `here` is no part of the text below it: a name, a heading,
/// or one option above another.
fn stands_alone(words: &[Word], here: usize, next: &Word) -> bool {
    if !words[here].ends_line {
        return false;
    }
    if option_mark(&next.text).is_some() {
        return true;
    }
    let begins = next.text.starts_with(|c: char| c.is_uppercase() || opens(c) || matches!(c, '.' | '…'));
    // In a narrow box ordinary lines are as short as names, but their words are not all capitalised.
    begins && may_be_name(&joined(&words[line_begin(words, here)..=here]))
}

fn line_begin(words: &[Word], here: usize) -> usize {
    words[..here].iter().rposition(|word| word.ends_line).map_or(0, |before| before + 1)
}

fn stop(text: &str, begins_line: bool, ends_line: bool, next: Option<&Word>) -> Stop {
    let core = text.trim_end_matches(closes);
    let begins_small = next.is_some_and(|next| next.text.starts_with(char::is_lowercase));
    match core.chars().next_back() {
        Some('!' | '?' | '。' | '！' | '？') => Stop::Full,
        Some('…') => {
            if next.is_some() && !begins_small {
                Stop::Full
            } else {
                Stop::Pause
            }
        }
        Some('.') if core.ends_with("..") => {
            if next.is_some() && !begins_small {
                Stop::Full
            } else {
                Stop::Pause
            }
        }
        Some('.') => full_stop(core.trim_start_matches(opens).trim_end_matches('.'), begins_line, next),
        Some(',' | ':') if next.is_none() && ends_with_digit(core) => Stop::None, // 1,000 or 10:30
        Some(',' | ';' | ':' | '—' | '–' | '―' | '、' | '，') => Stop::Pause,
        // A hyphen with a space behind it is meant as a dash. At the end of a line nobody can tell.
        Some('-') if core.ends_with("--") || (next.is_some() && !ends_line) => Stop::Pause,
        Some(_) if next.is_some_and(|next| next.is_whole() && takes_a_breath(&next.text)) => Stop::Breath,
        _ => Stop::None,
    }
}

/// What a full stop means after this word.
fn full_stop(word: &str, begins_line: bool, next: Option<&Word>) -> Stop {
    let small = word.to_ascii_lowercase();
    let next_begins = next.and_then(|next| next.text.trim_start_matches(opens).chars().next());
    let digits = !word.is_empty() && word.chars().all(|c| c.is_ascii_digit());
    if is_title(word) || matches!(small.as_str(), "e.g" | "i.e" | "cf" | "vs" | "approx") {
        return Stop::None;
    }
    if digits && begins_line {
        return Stop::None; // 1. An option
    }
    let mut letters = word.split('.').map(|part| part.chars().count());
    let initials = letters.all(|count| count == 1) && !digits;
    match (next_begins, small.as_str()) {
        (None, _) if digits || initials => Stop::None, // 3.5 or i.e.: games pause at every full stop
        (None, "no" | "nos" | "vol" | "ch" | "p" | "pp" | "etc" | "jr" | "sr" | "inc" | "ltd" | "co") => {
            Stop::Open
        }
        (Some(c), "no" | "nos" | "vol" | "ch" | "p" | "pp") if c.is_ascii_digit() => Stop::None,
        (Some(c), "etc" | "jr" | "sr" | "inc" | "ltd" | "co" | "a.m" | "p.m") if !c.is_uppercase() => {
            Stop::None
        }
        (Some(_), "a.m" | "p.m") => Stop::Full,
        _ if initials => Stop::None,
        _ => Stop::Full,
    }
}

/// Words before which a speaker can pause where nobody has written a comma.
fn takes_a_breath(word: &str) -> bool {
    const BEFORE: &[&str] = &[
        "and", "but", "or", "because", "while", "when", "where", "which", "who", "until", "before", "after",
        "although", "though", "unless", "since", "whether", "without",
    ];
    BEFORE.contains(&word)
}

fn ends_with_digit(core: &str) -> bool {
    core.trim_end_matches([',', ':']).ends_with(|c: char| c.is_ascii_digit())
}

fn is_only_closing(word: &str) -> bool {
    word.chars().all(closes)
}

/// Whether the text breaks off rather than ends.
fn ends_open(word: &str) -> bool {
    word.trim_end_matches(closes).ends_with([',', ';', ':', '-', '—', '–'])
}

/// What a hyphen between two words is.
enum Hyphen {
    None,
    /// It is part of the word: "well-known".
    Belongs,
    /// It is only there because the line has ended: "under-standing".
    Divides,
}

/// Decides by the first half alone, since a list of all words is not worth its memory here. A compound
/// whose first half is not listed loses its hyphen ("sea-" / "green" is said as "seagreen"); that is the
/// smaller evil, because the voice says nearly the same.
fn hyphen(before: &Word, after: &Word) -> Hyphen {
    const FIRST_HALVES: &[&str] = &[
        "well", "self", "half", "ill", "all", "ever", "non", "ex", "high", "low", "long", "short", "old",
        "new", "so", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "twenty",
        "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "first", "second", "third",
        "left", "right", "full", "part", "good", "hard", "deep", "dark", "light", "cold", "warm", "far",
        "co", "anti", "semi", "great", "step", "mid", "no", "by", "on", "off", "open", "single", "double",
        "wide", "much", "able",
    ];
    let Some(half) = before.text.strip_suffix('-').filter(|half| !half.ends_with('-')) else {
        return Hyphen::None;
    };
    let half = half.trim_start_matches(opens);
    if !before.ends_line || !half.ends_with(char::is_alphanumeric) {
        return Hyphen::None;
    }
    let stutters = after.text.to_lowercase().starts_with(&half.to_lowercase());
    let listed = FIRST_HALVES.iter().any(|first| first.eq_ignore_ascii_case(half));
    let divided = after.text.starts_with(char::is_lowercase) && half.chars().all(char::is_alphabetic);
    if divided && !listed && !stutters { Hyphen::Divides } else { Hyphen::Belongs }
}

#[cfg(test)]
mod tests {
    use super::super::tokens::{Token, tokens};
    use super::*;
    use crate::{Look, SeenLine};

    fn words(lines: &[&str]) -> Vec<Word> {
        let look = Look { lines: lines.iter().map(|line| SeenLine::of(line)).collect(), ..Look::default() };
        tokens(&look).iter().map(|token: &Token<'_>| Word::new(token)).collect()
    }

    /// All pieces of a text, separated by bars, a dot behind those that end a sentence.
    fn pieces(lines: &[&str], typing: Typing) -> String {
        let words = words(lines);
        let (mut from, mut pieces) = (0, Vec::new());
        while let Some(cut) = cut(&words, from, words.len(), from == 0, typing) {
            pieces.push(joined(&words[from..cut.end]));
            from = cut.end;
        }
        pieces.join(" | ")
    }

    #[test]
    fn sentences_are_said_one_by_one() {
        assert_eq!(pieces(&["Stop! Who is there? Nobody."], Typing::Over), "Stop! | Who is there? | Nobody.");
        assert_eq!(pieces(&["\"Stop!\" \"Who is there?\""], Typing::Over), "\"Stop!\" | \"Who is there?\"");
        assert_eq!(pieces(&["He left (at last.) Good."], Typing::Over), "He left (at last.) | Good.");
    }

    #[test]
    fn not_every_full_stop_ends_a_sentence() {
        for whole in [
            "Dr. Ade is with Mr. Hale and J. Okoro.",
            "It costs 3.5 coins e.g. today.",
            "No. 5 is red.",
            "At 6 a.m. they left.",
            "The U.S. Navy came.",
            "...what?",
        ] {
            assert!(!pieces(&[whole], Typing::Over).contains('|'), "{}", pieces(&[whole], Typing::Over));
        }
        assert_eq!(pieces(&["No. That is all."], Typing::Over), "No. | That is all.");
        assert_eq!(pieces(&["It was 1987. Nobody knew."], Typing::Over), "It was 1987. | Nobody knew.");
    }

    #[test]
    fn a_full_stop_that_may_be_none_waits_for_the_next_word() {
        for open in ["It costs 3.", "Ask Dr.", "Ask J.", "Some, e.g."] {
            assert_eq!(pieces(&[open], Typing::Pauses), "", "{open}");
        }
        assert_eq!(pieces(&["No."], Typing::Goes), "", "it could be No. 5");
        assert_eq!(pieces(&["No."], Typing::Pauses), "No.");
    }

    #[test]
    fn the_first_piece_may_be_shorter_than_the_others() {
        assert_eq!(
            pieces(
                &["You see, my dear, the old mill, the barn, and the bridge are gone, all of them."],
                Typing::Over
            ),
            "You see, my dear, | the old mill, the barn, and the bridge are gone, | all of them."
        );
    }

    #[test]
    fn a_long_phrase_ends_where_a_speaker_would_breathe() {
        assert_eq!(
            pieces(
                &["The people here keep bees in the walls of their houses and swear that it"],
                Typing::Goes
            ),
            "The people here keep bees in the walls of their houses"
        );
    }

    #[test]
    fn a_pause_hands_out_only_what_ends_sensibly() {
        assert_eq!(pieces(&["Well,"], Typing::Goes), "");
        assert_eq!(pieces(&["Well,"], Typing::Pauses), "Well,");
        assert_eq!(pieces(&["Well, I"], Typing::Pauses), "");
        assert_eq!(pieces(&["Well, I"], Typing::Over), "Well, I");
    }

    #[test]
    fn names_and_options_stand_alone_on_their_lines() {
        let lines = |lines: &[&str]| {
            let words = words(lines);
            cut(&words, 0, words.len(), true, Typing::Goes).filter(|cut| cut.own_line).map(|cut| cut.end)
        };
        assert_eq!(lines(&["Dr. Ade", "Good morning."]), Some(2));
        assert_eq!(lines(&["1. Go left", "2. Go right"]), Some(3));
        assert_eq!(lines(&["I went down", "to the harbour"]), None, "a narrow box");
    }

    #[test]
    fn words_that_were_divided_are_joined() {
        for (lines, text) in [
            (["a misunder-", "standing"], "a misunderstanding"),
            (["a well-", "known man"], "a well-known man"),
            (["my mother-in-", "law"], "my mother-in-law"),
            (["W-", "what?"], "W-what?"),
            (["the Anglo-", "Saxon"], "the Anglo-Saxon"),
            (["No -", "never"], "No - never"),
        ] {
            assert_eq!(joined(&words(&lines)), text);
        }
        assert_eq!(joined(&words(&["wait—what"])), "wait—what");
        assert_eq!(joined(&words(&["「はい、 そうです。」", "と Ada は"])), "「はい、そうです。」と Ada は");
    }
}
