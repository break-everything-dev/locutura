//! From what a recogniser reports to the words that are worth comparing.

use crate::text::{closes, ends_sentence, has_words};
use crate::{Look, Moment};

/// Pointers and boxes that games draw behind a finished text, and cursors that run ahead of it.
const POINTERS: &[char] = &[
    '▼', '▽', '▾', '▿', '▲', '△', '▶', '▷', '►', '▸', '▹', '◀', '◁', '◆', '◇', '■', '□', '●', '○', '◎', '◉',
    '⏎', '↵', '↓', '→', '❯', '❱', '➤', '➔', '⏷', '⬇', '✦', '✧', '★', '☆', '▌', '█', '▏', '_',
];

/// A word of a look.
#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'a> {
    pub(super) text: &'a str,
    pub(super) sure: f32,
    /// See [`crate::SeenWord::whole`].
    pub(super) whole: bool,
    /// Whether another line follows.
    pub(super) ends_line: bool,
    /// Whether there is no space before it.
    pub(super) glued: bool,
    /// Since when its letters have been there.
    pub(super) since: Moment,
}

/// The words of a look: without the marker for "next", and cut in two where a dash or dots join
/// words without a space, because a voice pauses there.
pub(super) fn tokens(look: &Look) -> Vec<Token<'_>> {
    let mut tokens: Vec<Token<'_>> = Vec::with_capacity(look.words().count() + 4);
    for line in &look.lines {
        let before = tokens.len();
        for word in &line.words {
            let since = word.since.unwrap_or(look.at);
            let mut rest = word.text.trim();
            let mut glued = false;
            while let Some(cut) = joint(rest) {
                let (text, behind) = rest.split_at(cut);
                tokens.push(Token {
                    text,
                    sure: word.confidence,
                    whole: true,
                    ends_line: false,
                    glued,
                    since,
                });
                (rest, glued) = (behind, true);
            }
            if !rest.is_empty() {
                let whole = word.whole;
                tokens.push(Token {
                    text: rest,
                    sure: word.confidence,
                    whole,
                    ends_line: false,
                    glued,
                    since,
                });
            }
        }
        if tokens.len() > before
            && let Some(last) = tokens.last_mut()
        {
            last.ends_line = true;
        }
    }
    drop_marker(&mut tokens);
    if let Some(last) = tokens.last_mut() {
        last.ends_line = false;
    }
    tokens
}

/// Where the second word begins in "wait—what" or "so...yes".
fn joint(text: &str) -> Option<usize> {
    if text.is_ascii() && !text.contains("..") && !text.contains("--") {
        return None;
    }
    let (mut after_word, mut in_joint, mut previous) = (false, false, ' ');
    for (at, c) in text.char_indices() {
        match c {
            '—' | '―' | '…' => in_joint = true,
            '-' | '.' | '–' => in_joint |= previous == c,
            _ if after_word && in_joint && !closes(c) => return Some(at),
            _ => {
                after_word |= c.is_alphanumeric();
                in_joint = false;
            }
        }
        previous = c;
    }
    None
}

/// Takes the marker for "next" off the end. The word before it is then the growing edge again: what
/// blinks there may be a cursor that runs ahead of the letters.
fn drop_marker(tokens: &mut Vec<Token<'_>>) {
    // In »this« and «this» way of quoting, the pointer is a quotation mark.
    let quotes = tokens.iter().any(|token| token.text.contains(['«', '‹']));
    while let Some(last) = tokens.last() {
        let before = tokens.len().checked_sub(2).map(|index| tokens[index].text);
        if !is_marker(last.text, before, quotes) {
            break;
        }
        tokens.pop();
        if let Some(edge) = tokens.last_mut() {
            edge.whole = false;
        }
    }
    if let Some(last) = tokens.last_mut() {
        let text = without_attached_marker(last.text, quotes);
        if text.len() < last.text.len() {
            (last.text, last.whole) = (text, false);
        }
    }
}

/// Whether the last thing in the box is no word. `before` is the word before it, if there is one.
fn is_marker(last: &str, before: Option<&str>, quotes: bool) -> bool {
    if last.chars().all(|c| POINTERS.contains(&c)) {
        return true;
    }
    let mut chars = last.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else { return false };
    let Some(before) = before else { return matches!(c, '»' | '>' | '›') };
    match c {
        '»' | '>' | '›' => !quotes,
        'v' | 'V' | 'y' | 'Y' | 'w' | 'W' => true,
        // A pointer that was read as a letter, or the first letter of the next sentence. That one is
        // missed for no longer than it takes the game to type the second letter.
        _ if c.is_alphabetic() => ends_sentence(before),
        _ => !(c.is_numeric() || closes(c) || matches!(c, '!' | '?' | '…' | '—' | '。' | '！' | '？')),
    }
}

/// "friend.▼" and "friend.v" without what does not belong to them.
fn without_attached_marker(text: &str, quotes: bool) -> &str {
    let bare = text.trim_end_matches(POINTERS);
    let without = bare.strip_suffix(['v', 'V', 'y', 'Y']).or_else(|| {
        let pointer = if quotes { None } else { bare.strip_suffix(['»', '>', '›']) };
        pointer.filter(|_| !bare.starts_with('<'))
    });
    match without {
        Some(without) if ends_sentence(without) && has_words(without) => without,
        _ => bare,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SeenLine;

    fn read(lines: &[&str]) -> Vec<String> {
        let look = Look { lines: lines.iter().map(|line| SeenLine::of(line)).collect(), ..Look::default() };
        tokens(&look).iter().map(|token| token.text.to_owned()).collect()
    }

    #[test]
    fn a_marker_is_no_word_whatever_it_is_read_as() {
        for marked in
            ["We are here. v", "We are here. ▼", "We are here.»", "We are here.▼ .", "We are here. l"]
        {
            assert_eq!(read(&[marked]), ["We", "are", "here."], "{marked}");
        }
        assert_eq!(read(&["We are here", "▼"]), ["We", "are", "here"]);
        assert_eq!(read(&["▼"]), [""; 0]);
        assert_eq!(read(&["»"]), [""; 0]);
    }

    #[test]
    fn words_that_look_like_markers_stay() {
        assert_eq!(read(&["That was I"]), ["That", "was", "I"]);
        assert_eq!(read(&["Go now !"]), ["Go", "now", "!"]);
        assert_eq!(read(&["« We go »"]), ["«", "We", "go", "»"]);
        assert_eq!(read(&["..."]), ["..."]);
        assert_eq!(read(&["."]), ["."], "the first of three dots");
    }

    #[test]
    fn words_joined_by_a_dash_or_by_dots_are_two() {
        assert_eq!(read(&["wait—what so...yes no--no"]), ["wait—", "what", "so...", "yes", "no--", "no"]);
        assert_eq!(
            read(&["...what? well-known 3.5 e.g. “No—”"]),
            ["...what?", "well-known", "3.5", "e.g.", "“No—”"]
        );
    }

    #[test]
    fn the_word_before_a_cursor_is_not_finished() {
        let look = Look { lines: vec![SeenLine::of("my frie ▌")], ..Look::default() };
        assert!(!tokens(&look)[1].whole);
    }
}
