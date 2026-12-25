//! Small questions about letters that more than one set of rules asks.

/// How many letters of a word are compared. Longer words are told apart by their beginnings.
const COMPARED: usize = 24;

/// Marks that may come after the end of a sentence and still belong to it.
pub(crate) const fn closes(c: char) -> bool {
    matches!(c, '"' | '\'' | '”' | '’' | '»' | '」' | '』' | ')' | ']' | '）' | '】')
}

/// Marks that may come before the first word of a sentence and belong to it.
pub(crate) const fn opens(c: char) -> bool {
    matches!(c, '"' | '\'' | '“' | '„' | '‘' | '«' | '「' | '『' | '(' | '[' | '（' | '【')
}

/// Whether a sentence could end with this word.
pub(crate) fn ends_sentence(word: &str) -> bool {
    word.trim_end_matches(closes).ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

/// Whether a space belongs between two pieces of text. Japanese and Chinese are written without.
pub(crate) fn space_between(before: &str, after: &str) -> bool {
    let is_dense = |c: char| matches!(c, '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}');
    !(before.ends_with(is_dense) && after.starts_with(is_dense))
}

/// Whether there is anything in it that can be spoken.
pub(crate) fn has_words(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// What stands before one of several options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptionMark {
    /// "1.", "2)", "(3)", "b)": the player may have to press it.
    Number,
    /// ">", "▶", "•".
    Pointer,
}

/// Whether the first word of a line marks an option.
pub(crate) fn option_mark(word: &str) -> Option<OptionMark> {
    if !word.is_empty() && word.chars().all(|c| matches!(c, '>' | '▶' | '►' | '▷' | '•' | '❯')) {
        return Some(OptionMark::Pointer);
    }
    let bare = word.trim_start_matches('(');
    let number = bare.trim_end_matches([')', '.', ':']);
    let digits = (1..=2).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    let letter = number.len() == 1 && bare.ends_with(')') && number.chars().all(char::is_alphabetic);
    (bare.len() > number.len() && (digits || letter)).then_some(OptionMark::Number)
}

/// Words with a full stop that are always followed by a name.
pub(crate) fn is_title(word: &str) -> bool {
    const TITLES: &[&str] =
        &["dr", "mr", "mrs", "ms", "prof", "st", "mt", "capt", "lt", "sgt", "col", "gen", "rev", "hon", "fr"];
    let word = word.trim_end_matches('.');
    TITLES.iter().any(|title| title.eq_ignore_ascii_case(word))
}

/// Whether a short text could be a name: few words, all of them capitalised, and nothing that belongs
/// to a sentence. "Dr. Ade", "Captain of the Guard" and "???" could, "Yes." and "He went" could not.
pub(crate) fn may_be_name(text: &str) -> bool {
    const SMALL: &[&str] = &["of", "the", "and", "de", "van", "von", "da", "la", "&", "/", "+"];
    let text = text.trim().trim_end_matches([':', '：']).trim_end();
    if text.len() > 28 || text.contains(['"', '“', '”', '„', '«', '»', '「', '」']) {
        return false;
    }
    if !has_words(text) {
        return text.contains("??") || text.contains("？？");
    }
    let word_fits = |word: &str| {
        let bare = word.trim_matches(|c| opens(c) || closes(c));
        let mark = bare.ends_with(['.', ',', '!', '?', ';', '…', '-', '—']);
        SMALL.contains(&bare)
            || !bare.starts_with(char::is_lowercase)
                && (!mark || is_title(bare) || (bare.ends_with('.') && bare.chars().count() == 2))
    };
    text.split_whitespace().count() <= 4
        && text.split_whitespace().all(word_fits)
        && text.trim_start_matches(opens).starts_with(|c: char| c.is_alphabetic() && !c.is_lowercase())
}

/// The letters of a word without case and punctuation, and with one shape for all those that a
/// recogniser mixes up; R and N next to each other are an M, two V are a W. It lives on the stack because words are compared many times a second.
pub(crate) struct Letters {
    shapes: [char; COMPARED],
    /// How many of the shapes are used.
    used: usize,
    /// How many letters they were made of.
    count: usize,
}

impl Letters {
    pub(crate) fn of(text: &str) -> Self {
        let mut letters = Self { shapes: ['\0'; COMPARED], used: 0, count: 0 };
        for c in text.chars().filter(|&c| c.is_alphanumeric() || c == '|') {
            letters.count += 1;
            letters.push(shape(c));
        }
        letters
    }

    fn push(&mut self, shape: char) {
        let before = self.used.checked_sub(1).map(|last| &mut self.shapes[last]);
        match (before, shape) {
            (Some(before @ 'r'), 'n') => *before = 'm',
            (Some(before @ 'v'), 'v') => *before = 'w',
            _ if self.used < COMPARED => {
                self.shapes[self.used] = shape;
                self.used += 1;
            }
            _ => {}
        }
    }

    pub(crate) const fn count(&self) -> usize {
        self.count
    }

    /// How many letters have to be changed, added or left out to get from one to the other.
    pub(crate) fn distance(&self, other: &Self) -> usize {
        let (mine, theirs) = (&self.shapes[..self.used], &other.shapes[..other.used]);
        let mut row: [usize; COMPARED + 1] = std::array::from_fn(|column| column);
        for (above, a) in mine.iter().enumerate() {
            let mut diagonal = row[0];
            row[0] = above + 1;
            for (column, b) in theirs.iter().enumerate() {
                let changed = diagonal + usize::from(a != b);
                diagonal = row[column + 1];
                row[column + 1] = changed.min(row[column] + 1).min(diagonal + 1);
            }
        }
        row[theirs.len()]
    }
}

/// One shape for capital I, small L, the digit one and the bar, and one for O and zero.
fn shape(c: char) -> char {
    match c {
        'I' | 'i' | 'l' | 'L' | '1' | '|' => 'l',
        'O' | 'o' | '0' => 'o',
        _ if c.is_ascii() => c.to_ascii_lowercase(),
        _ => c.to_lowercase().next().unwrap_or(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance(one: &str, other: &str) -> usize {
        Letters::of(one).distance(&Letters::of(other))
    }

    #[test]
    fn a_name_is_told_from_the_beginning_of_a_sentence() {
        for name in
            ["Ada", "Dr. Ade", "Captain of the Guard", "Guard 2", "???", "J. Okoro", "Ada & Ben", "ADA:"]
        {
            assert!(may_be_name(name), "{name}");
        }
        for text in
            ["Yes.", "He went", "ada", "\"Ada\"", "Ada, Ben", "2 boats", "What?", "One Two Three Four Five"]
        {
            assert!(!may_be_name(text), "{text}");
        }
    }

    #[test]
    fn options_are_numbered_or_pointed_at() {
        for mark in ["1.", "2)", "(3)", "b)", "12:"] {
            assert_eq!(option_mark(mark), Some(OptionMark::Number), "{mark}");
        }
        assert_eq!(option_mark(">"), Some(OptionMark::Pointer));
        for word in ["1", "1987.", "a", "I.", "Yes)", "."] {
            assert_eq!(option_mark(word), None, "{word}");
        }
    }

    #[test]
    fn letters_that_look_the_same_are_the_same() {
        assert_eq!(distance("I'll", "l'll"), 0);
        assert_eq!(distance("LOOK!", "l00k"), 0);
        assert_eq!(distance("modern", "modem"), 0);
        assert_eq!(distance("know", "kno"), 1);
    }

    #[test]
    fn every_other_mistake_counts_once() {
        assert_eq!(distance("harbour", "harbcur"), 1);
        assert_eq!(distance("", "abc"), 3);
    }
}
