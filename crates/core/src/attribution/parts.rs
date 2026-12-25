//! Quotation marks, brackets and asterisks: which part of a text is said, thought or told.

use crate::text::has_words;

/// How a part of a text is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Manner {
    /// Not at all.
    Plain,
    /// In quotation marks.
    Quoted,
    /// In brackets, or as several words between asterisks.
    Bracketed,
    /// What somebody does while speaking: `*sighs*`, `(quietly)`.
    Direction,
}

/// Cuts the clauses of one passage into parts. What is opened in one clause may be closed in a later one.
#[derive(Debug, Default)]
pub(super) struct Parts {
    /// What is open, and the mark that closes it.
    open: Option<(Manner, char)>,
    /// Whether a citation is open, which is no part of its own: he called me "friend".
    citing: bool,
    /// The last letter or mark so far.
    before: Option<char>,
}

impl Parts {
    /// The parts of the next clause. Without `quotes`, quotation marks are like any other mark.
    pub(super) fn of(&mut self, clause: &str, quotes: bool) -> Vec<(Manner, String)> {
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut skip_until = 0;
        for (at, c) in clause.char_indices() {
            if at < skip_until {
                continue;
            }
            let rest = &clause[at + c.len_utf8()..];
            if let Some((manner, close)) = self.open {
                if closes(c, close, self.before, rest) {
                    push(&mut parts, manner, &mut text);
                    self.open = None;
                } else {
                    text.push(c);
                }
            } else if let Some(close) = quotes.then(|| self.opened_quote(c, rest)).flatten() {
                push(&mut parts, Manner::Plain, &mut text);
                self.open = Some((Manner::Quoted, close));
            } else if let Some(close) = self.opened_bracket(c) {
                push(&mut parts, Manner::Plain, &mut text);
                let inside = rest.find(close).map(|end| &rest[..end]);
                let inside =
                    inside.filter(|text| is_direction(text, &rest[text.len() + close.len_utf8()..], c));
                if let Some(inside) = inside {
                    push(&mut parts, Manner::Direction, &mut inside.to_owned());
                    skip_until = at + c.len_utf8() + inside.len() + close.len_utf8();
                } else {
                    self.open = Some((Manner::Bracketed, close));
                }
            } else {
                self.citing ^= matches!(c, '"' | '“' | '”');
                text.push(c);
            }
            if !c.is_whitespace() {
                self.before = Some(c);
            }
        }
        push(&mut parts, self.open.map_or(Manner::Plain, |(manner, _)| manner), &mut text);
        // Clauses are joined with a space, which is never part of them.
        parts
    }

    /// Whether a sentence could begin here.
    fn begins(&self) -> bool {
        self.before.is_none_or(|before| {
            matches!(
                before,
                '.' | '!' | '?' | '…' | '。' | '！' | '？' | '"' | '”' | '’' | '»' | '」' | ')' | '*'
            )
        })
    }

    /// The closing mark, if this one opens something that is said. Behind a word without a comma it is
    /// a citation, unless there is a whole sentence in it: She called "Stop!".
    fn opened_quote(&self, c: char, rest: &str) -> Option<char> {
        let close = match c {
            '"' => '"',
            '“' | '„' => '”',
            '«' => '»',
            '「' => '」',
            '『' => '』',
            '‘' | '\'' => '\'',
            _ => return None,
        };
        if rest.is_empty() || rest.starts_with(char::is_whitespace) && c != '«' || self.citing {
            return None;
        }
        if close == '\'' {
            return (self.introduced() && !is_elision(rest)).then_some(close);
        }
        let inside = rest.find([close, '"']).map_or(rest, |end| &rest[..end]);
        let sentence = inside.ends_with([',', '.', '!', '?', '…', '—', '-', '。', '！', '？']);
        (self.introduced() || sentence).then_some(close)
    }

    fn introduced(&self) -> bool {
        self.begins() || self.before.is_some_and(|before| matches!(before, ',' | ':' | ';' | '—' | '-'))
    }

    fn opened_bracket(&self, c: char) -> Option<char> {
        let close = match c {
            '(' => ')',
            '（' => '）',
            '*' => '*',
            _ => return None,
        };
        self.begins().then_some(close)
    }
}

fn push(parts: &mut Vec<(Manner, String)>, manner: Manner, text: &mut String) {
    let text = std::mem::take(text);
    if has_words(&text) {
        parts.push((manner, text));
    } else if let Some((_, before)) = parts.last_mut() {
        before.push_str(text.trim_end());
    }
}

/// Whether the mark closes what was opened. An apostrophe closes only behind the end of a sentence or a
/// comma, because it stands in the middle of words, too.
fn closes(c: char, close: char, before: Option<char>, rest: &str) -> bool {
    match close {
        '\'' => {
            matches!(c, '\'' | '’')
                && before.is_some_and(|before| matches!(before, '.' | ',' | '!' | '?' | '…' | '—' | '-'))
                && !rest.starts_with(char::is_alphanumeric)
        }
        '”' => matches!(c, '”' | '“' | '"'),
        '"' => matches!(c, '"' | '”'),
        _ => c == close,
    }
}

/// Up to three words that say how something is said, when what is said comes after them. Between
/// asterisks they may also stand alone.
fn is_direction(inside: &str, after: &str, mark: char) -> bool {
    let few = (1..=3).contains(&inside.split_whitespace().count());
    let small = inside.trim_start().starts_with(char::is_lowercase);
    let sentence = inside.trim_end().ends_with(['.', '!', '?', '…']);
    few && !sentence && (mark == '*' || (small && has_words(after)))
}

/// Words that begin with an apostrophe.
fn is_elision(rest: &str) -> bool {
    const ELISIONS: &[&str] =
        &["bout", "cause", "cos", "cuz", "em", "neath", "round", "til", "till", "tis", "twas"];
    let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
    ELISIONS.contains(&word.to_lowercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::Manner::{Bracketed, Direction, Plain, Quoted};
    use super::*;

    #[track_caller]
    fn are(clauses: &[&str], expected: &[(Manner, &str)]) {
        let mut parts = Parts::default();
        let found: Vec<_> = clauses.iter().flat_map(|clause| parts.of(clause, true)).collect();
        let found: Vec<_> = found.iter().map(|(manner, text)| (*manner, text.trim())).collect();
        assert_eq!(found, expected);
    }

    #[test]
    fn quotation_marks_separate_what_is_said_from_what_is_told() {
        are(
            &["\"I know,\" she said, \"but wait.\""],
            &[(Quoted, "I know,"), (Plain, "she said,"), (Quoted, "but wait.")],
        );
        are(&["“Go!” He went."], &[(Quoted, "Go!"), (Plain, "He went.")]);
        are(
            &["Then she called \"Stop!\" and ran."],
            &[(Plain, "Then she called"), (Quoted, "Stop!"), (Plain, "and ran.")],
        );
    }

    #[test]
    fn a_quotation_may_go_on_through_several_clauses() {
        are(
            &["\"Well, my friend,", "that is all.\"", "He left."],
            &[(Quoted, "Well, my friend,"), (Quoted, "that is all."), (Plain, "He left.")],
        );
    }

    #[test]
    fn a_citation_is_not_said_by_anybody() {
        are(&["He called me \"friend\" again."], &[(Plain, "He called me \"friend\" again.")]);
    }

    #[test]
    fn single_quotation_marks_are_told_from_apostrophes() {
        are(&["'I don't know,' he said."], &[(Quoted, "I don't know,"), (Plain, "he said.")]);
        are(&["'Cause I said so."], &[(Plain, "'Cause I said so.")]);
    }

    #[test]
    fn brackets_are_thoughts_and_short_remarks_are_directions() {
        are(&["(What does he want?)"], &[(Bracketed, "What does he want?")]);
        are(&["*Why is she looking at me*"], &[(Bracketed, "Why is she looking at me")]);
        are(&["*sighs* If you say so."], &[(Direction, "sighs"), (Plain, "If you say so.")]);
        are(&["(quietly) Come in."], &[(Direction, "quietly"), (Plain, "Come in.")]);
        are(&["It was (as always) late."], &[(Plain, "It was (as always) late.")]);
        are(&["I *really* mean it."], &[(Plain, "I *really* mean it.")]);
    }
}
