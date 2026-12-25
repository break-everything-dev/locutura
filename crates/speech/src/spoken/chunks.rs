//! Divides a text at its spaces, and takes the signs off.

use super::{Mark, noises};

/// What stands between two spaces: "“Well,", "3:45", "W-w-what?!"
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Chunk {
    /// Without the signs around it.
    pub(super) core: String,
    /// What the signs behind it say.
    pub(super) mark: Option<Mark>,
}

pub(super) fn chunks(text: &str) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    for raw in tidied(text).split_whitespace() {
        let is_sound = |sign: char| belongs(sign) && sign != '\'';
        let (Some(start), Some(end)) = (raw.find(belongs), raw.rfind(belongs)) else {
            // A dash between two words, or a sign that has lost its word: "What… ?!"
            let mark = if raw == "-" { Some(Mark::Comma) } else { mark_of(raw) };
            if let Some(last) = chunks.last_mut() {
                last.mark = stronger(last.mark, mark);
            }
            continue;
        };
        let end = raw[end..].chars().next().map_or(end, |last| end + last.len_utf8());
        let is_negative =
            raw[..start].ends_with('-') && raw[start..].starts_with(|sign: char| sign.is_ascii_digit());
        let core = &raw[start - usize::from(is_negative)..end];
        // An apostrophe may stand for letters in front, "'em", or behind, "doin'". Both together are a quotation.
        let core = core.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')).unwrap_or(core);
        if core.contains(is_sound) {
            chunks.push(Chunk { core: core.to_owned(), mark: mark_of(&raw[end..]) });
        }
    }
    chunks
}

/// Whether a sign belongs to a word or a number, wherever it stands.
fn belongs(sign: char) -> bool {
    sign.is_alphanumeric() || "'$€£¥%#&+=@°′″".contains(sign)
}

/// What signs say that follow each other: "?!", "!!", "…?"
fn mark_of(signs: &str) -> Option<Mark> {
    let has = |sign: char| signs.contains(sign);
    if has('?') && has('!') {
        Some(Mark::Astonishment)
    } else if has('?') {
        Some(Mark::Question)
    } else if has('!') {
        Some(Mark::Exclamation)
    } else if has('…') {
        Some(Mark::Trail)
    } else if has('.') {
        Some(Mark::Stop)
    } else if signs.contains([',', ';', ':', '—', ')', ']']) {
        Some(Mark::Comma)
    } else {
        None
    }
}

/// Of two marks that come together, the one that says more: "What… ?!"
fn stronger(first: Option<Mark>, second: Option<Mark>) -> Option<Mark> {
    let weight = |mark: Option<Mark>| match mark {
        None => 0,
        Some(Mark::Comma) => 1,
        Some(Mark::Stop) => 2,
        Some(Mark::Trail) => 3,
        Some(Mark::Exclamation) => 4,
        Some(Mark::Question) => 5,
        Some(Mark::Astonishment) => 6,
    };
    if weight(second) > weight(first) { second } else { first }
}

/// One way to write each sign, and nothing that has no sound.
fn tidied(text: &str) -> String {
    let signs: Vec<char> = text.chars().map(plain).collect();
    let mut tidy = String::with_capacity(text.len() + 8);
    let mut at = 0;
    while at < signs.len() {
        let next = signs.get(at + 1).copied();
        match signs[at] {
            opening @ ('*' | '(' | '[' | '<') => {
                let closing = match opening {
                    '(' => ')',
                    '[' => ']',
                    '<' => '>',
                    same => same,
                };
                let length = signs[at + 1..].iter().position(|&sign| sign == closing);
                let inside: String = signs[at + 1..at + 1 + length.unwrap_or(0)].iter().collect();
                // "*sigh*" is not read, it is done.
                if let (Some(length), Some(noise)) = (length, noises::action(&inside)) {
                    tidy.extend([" ", noise, " "]);
                    at += length + 1;
                } else {
                    tidy.push(if opening == '(' { ' ' } else { '\u{200b}' });
                }
            }
            // Two or more full stops are what "…" stands for.
            '.' if next == Some('.') => {
                tidy.push_str("… ");
                while signs.get(at + 1) == Some(&'.') {
                    at += 1;
                }
            }
            // A pause, but not between figures: "3-5" is a range, and "-5" a number.
            '-' if next == Some('-') => {
                tidy.push_str("— ");
                while signs.get(at + 1) == Some(&'-') {
                    at += 1;
                }
            }
            '—' if tidy.ends_with(|sign: char| sign.is_ascii_digit())
                && next.is_some_and(|sign| sign.is_ascii_digit()) =>
            {
                tidy.push('-');
            }
            sign @ ('—' | '…') => tidy.extend([sign, ' ']),
            // Signs before a word that has begun would tie two words together: "Yes!No", "one,two".
            sign @ ('!' | '?' | ';') => {
                tidy.push(sign);
                if next.is_some_and(char::is_alphanumeric) {
                    tidy.push(' ');
                }
            }
            sign => tidy.push(sign),
        }
        at += 1;
    }
    tidy.replace('\u{200b}', "")
}

/// Quotation marks, hearts and notes have no sound. Of the rest, the form that English uses.
fn plain(sign: char) -> char {
    match sign {
        '\u{ff01}'..='\u{ff5d}' => char::from_u32(sign as u32 - 0xfee0).unwrap_or(sign),
        '’' | '‘' | 'ʼ' | '`' | '´' => '\'',
        '–' | '—' | '―' | '─' | '‒' | '−' => '—',
        '…' | '‥' | '⋯' => '…',
        '。' | '｡' => '.',
        '、' | '､' => ',',
        '‐' | '‑' => '-',
        // A name that is divided: "Jean・Luc".
        '・' | '·' | '\u{3000}' | '\u{a0}' => ' ',
        '“' | '”' | '„' | '«' | '»' | '「' | '」' | '『' | '』' | '"' | '~' | '～' | '〜' | '♪' | '♫'
        | '♬' | '♡' | '♥' | '❤' | '★' | '☆' | '※' | '|' | '^' | '{' | '}' | '\u{200b}' | '\u{feff}' => {
            '\u{200b}'
        }
        same => same,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(core: &str, mark: impl Into<Option<Mark>>) -> Chunk {
        Chunk { core: core.to_owned(), mark: mark.into() }
    }

    #[test]
    fn signs_are_taken_off_and_understood() {
        assert_eq!(
            chunks("“Well,” he said… it's -5, no?!"),
            [
                chunk("Well", Mark::Comma),
                chunk("he", None),
                chunk("said", Mark::Trail),
                chunk("it's", None),
                chunk("-5", Mark::Comma),
                chunk("no", Mark::Astonishment),
            ]
        );
    }

    #[test]
    fn a_sign_of_its_own_belongs_to_the_word_before() {
        assert_eq!(chunks("Wait - what ?"), [chunk("Wait", Mark::Comma), chunk("what", Mark::Question)]);
        assert_eq!(chunks("Oh -- no"), [chunk("Oh", Mark::Comma), chunk("no", None)]);
    }

    #[test]
    fn an_apostrophe_in_front_is_no_quotation() {
        assert_eq!(chunks("Tell 'em!")[1].core, "'em");
        assert_eq!(chunks("'Yes'")[0].core, "Yes");
    }
}
