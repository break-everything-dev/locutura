use crate::ink::{Stretch, Style};
use crate::networks::Reading;

/// A word as it was read.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Word {
    pub(super) text: String,
    /// That of its least certain letter would punish long words; this is the average.
    pub(super) confidence: f32,
    /// Whether nothing can be added to it. In a script without blanks that is so behind a full stop.
    pub(super) ends: bool,
    /// Where its last letter ends on the picture.
    pub(super) right: u32,
}

/// From this part of a usual blank on, a gap is one even if the recogniser has seen none.
const BLANK: f32 = 1.05;

/// Puts letters together to words. Where a blank is, the ink says better than the recogniser, which
/// loses blanks more often than anything else. Only where the ink leaves it open is the recogniser asked.
///
/// Also returns how far the two agree.
pub(super) fn words_in(reading: &Reading, stretches: &[Stretch], style: &Style) -> (Vec<Word>, Agreement) {
    let parts = spread(reading, stretches);
    if style.blankless || is_blankless(&reading.text()) {
        return (sentences(parts), Agreement::default());
    }
    let mut agreement = Agreement::default();
    let mut words: Vec<Vec<Part>> = Vec::new();
    for part in parts {
        let gap = part.before.map_or(f32::MAX, |before| (part.stretch.left - before.right) as f32);
        if part.before.is_some() {
            agreement.note(gap >= BLANK * style.blank * style.em, part.after_blank);
        }
        match words.last_mut() {
            Some(word) if gap < BLANK * style.blank * style.em && !part.after_blank => word.push(part),
            _ => words.push(vec![part]),
        }
    }
    let mut words: Vec<Word> =
        words.into_iter().flat_map(|word| divided(word, style)).filter_map(|word| finished(&word)).collect();
    give_back_dots(&mut words);
    (words, agreement)
}

/// Whether the ink has gaps where the recogniser reads blanks. With the right idea of the letters the two
/// agree but for a few places.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Agreement {
    /// Places where at least one of them sees a blank.
    pub(super) blanks: usize,
    /// Those where only one of them does.
    pub(super) disputed: usize,
}

impl Agreement {
    const fn note(&mut self, in_ink: bool, was_read: bool) {
        self.blanks += (in_ink || was_read) as usize;
        self.disputed += (in_ink != was_read) as usize;
    }

    pub(super) const fn add(&mut self, other: Self) {
        self.blanks += other.blanks;
        self.disputed += other.disputed;
    }
}

/// In many fonts three dots stand so far apart that they seem to be words, or parts of the next one. No
/// word begins with a dot.
fn give_back_dots(words: &mut Vec<Word>) {
    for at in 1..words.len() {
        let dots = words[at].text.len() - words[at].text.trim_start_matches('.').len();
        // Whatever words are empty now have given all their dots away.
        let Some(before) = (0..at).rev().find(|&before| !words[before].text.is_empty()) else { continue };
        if dots > 0 && words[before].text.ends_with('.') {
            let rest = words[at].text.split_off(dots);
            let dots = std::mem::replace(&mut words[at].text, rest);
            words[before].text.push_str(&dots);
        }
    }
    words.retain(|word| !word.text.is_empty());
}

/// The letters that stand on one stretch of ink.
#[derive(Debug, Clone)]
struct Part {
    text: String,
    confidence: f32,
    stretch: Stretch,
    before: Option<Stretch>,
    /// Whether the recogniser has seen a blank between this and the letters before.
    after_blank: bool,
}

/// Hands every letter to the stretch it stands on, or the nearest one.
fn spread(reading: &Reading, stretches: &[Stretch]) -> Vec<Part> {
    let mut parts: Vec<Part> = stretches
        .iter()
        .enumerate()
        .map(|(at, &stretch)| Part {
            text: String::new(),
            confidence: 0.0,
            stretch,
            before: at.checked_sub(1).map(|before| stretches[before]),
            after_blank: false,
        })
        .collect();
    let distance = |part: &Part, column: f32| {
        let (left, right) = (part.stretch.left as f32, part.stretch.right as f32);
        (left - column).max(column - right).max(0.0)
    };
    // Letters come from left to right, so none can stand before the one that was read last.
    let (mut at, mut blank) = (0, false);
    for letter in &reading.letters {
        if letter.glyph == ' ' {
            blank = true;
            continue;
        }
        let nearest = (at..parts.len()).min_by(|&one, &other| {
            distance(&parts[one], letter.column).total_cmp(&distance(&parts[other], letter.column))
        });
        let Some(nearest) = nearest else { break };
        let part = &mut parts[nearest];
        part.after_blank |= blank && part.text.is_empty();
        part.text.push(letter.glyph);
        part.confidence += letter.confidence;
        (at, blank) = (nearest, false);
    }
    parts
}

/// Cuts what is too long for a word: the recogniser has lost all blanks in it, as happens with slanted
/// letters. Then every gap that is more likely a blank than not is taken for one.
fn divided(word: Vec<Part>, style: &Style) -> Vec<Vec<Part>> {
    /// Letters of the longest words that are common.
    const LONGEST: usize = 12;

    let letters: usize = word.iter().map(|part| part.text.chars().count()).sum();
    if letters <= LONGEST {
        return vec![word];
    }
    let mut words: Vec<Vec<Part>> = Vec::new();
    for part in word {
        let gap = part.before.map_or(0.0, |before| (part.stretch.left - before.right) as f32);
        match words.last_mut() {
            Some(last) if gap < style.blank * style.em => last.push(part),
            _ => words.push(vec![part]),
        }
    }
    words
}

fn finished(word: &[Part]) -> Option<Word> {
    let text: String = word.iter().map(|part| part.text.as_str()).collect();
    let sure: f32 = word.iter().map(|part| part.confidence).sum();
    let confidence = sure / text.chars().count().max(1) as f32;
    (!text.is_empty()).then(|| Word {
        text: tidy(text),
        confidence,
        ends: true,
        right: word.last().map_or(0, |part| part.stretch.right),
    })
}

/// Words of a script without blanks: everything up to the next mark.
fn sentences(parts: Vec<Part>) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    for part in parts {
        let each = part.confidence / part.text.chars().count().max(1) as f32;
        for letter in part.text.chars() {
            match words.last_mut() {
                Some(word) if !word.ends || is_mark(letter) => {
                    word.text.push(letter);
                    word.confidence = word.confidence.min(each);
                    (word.ends, word.right) = (is_mark(letter), part.stretch.right);
                }
                _ => words.push(Word {
                    text: letter.into(),
                    confidence: each,
                    ends: is_mark(letter),
                    right: part.stretch.right,
                }),
            }
        }
    }
    words
}

/// Marks behind which a voice pauses, and those that close what was said.
const fn is_mark(letter: char) -> bool {
    matches!(
        letter,
        '、' | '。' | '，' | '！' | '？' | '!' | '?' | '…' | '」' | '』' | '）' | '】' | '〉' | '》'
    )
}

/// Whether a text is written without blanks: most of it is Japanese or Chinese.
pub(crate) fn is_blankless(text: &str) -> bool {
    let is_wide = |letter: &char| matches!(letter, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{ff00}'..='\u{ff60}');
    text.chars().filter(is_wide).count() * 2 > text.chars().filter(|letter| *letter != ' ').count()
}

/// The upright strokes of I, l and | look the same in most fonts. Alone, or before an apostrophe, only
/// one of them makes a word.
fn tidy(word: String) -> String {
    let is_stroke = |letter: char| matches!(letter, 'l' | 'I' | '|');
    let begin =
        word.find(|letter: char| !matches!(letter, '"' | '\'' | '“' | '‘' | '(' | '[' | '«')).unwrap_or(0);
    let (opening, bare) = word.split_at(begin);
    let strokes = bare.chars().take_while(|&letter| is_stroke(letter)).count();
    let behind = &bare[strokes..];
    let alone = strokes == 1 && !behind.contains(char::is_alphanumeric);
    // "Il'm" for "I'm" and "l'l" for "I'll" as well.
    let short = |ending: &str| {
        behind.strip_prefix(['\'', '’']).is_some_and(|rest| {
            rest.strip_prefix(ending).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        })
    };
    if alone || ((1..=2).contains(&strokes) && ["m", "ve", "d", "ll"].into_iter().any(short)) {
        return format!("{opening}I{behind}");
    }
    let will =
        (strokes == 1).then(|| behind.char_indices().nth(1)).flatten().map(|(at, _)| behind.split_at(at));
    if let Some((apostrophe @ ("'" | "’"), rest)) = will {
        let cut = rest.find(|letter| !is_stroke(letter)).unwrap_or(rest.len());
        if (1..=2).contains(&cut) && !rest[cut..].contains(char::is_alphanumeric) {
            return format!("{opening}I{apostrophe}ll{}", &rest[cut..]);
        }
    }
    word
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::networks::Letter;

    const STYLE: Style = Style { em: 20.0, inks: Vec::new(), blank: 0.24, blankless: false };

    /// Letters that are ten pixels wide; the stretches are those of the ink, blanks included or not.
    fn read(text: &str, ink: &[(u32, u32)]) -> Vec<String> {
        let letters = text.chars().enumerate().map(|(at, glyph)| Letter {
            glyph,
            column: at as f32 * 10.0 + 5.0,
            confidence: 0.9,
        });
        let stretches: Vec<_> =
            ink.iter().map(|&(left, right)| Stretch { left, right, ink: 0, ends_clause: false }).collect();
        let reading = Reading { letters: letters.collect() };
        words_in(&reading, &stretches, &STYLE).0.into_iter().map(|word| word.text).collect()
    }

    #[test]
    fn dots_belong_to_the_word_before_them() {
        let ink = &[(0, 10), (11, 14), (22, 24), (32, 34), (42, 70)];
        assert_eq!(read("m.. .and", ink), ["m...", "and"]);
    }

    #[test]
    fn a_wide_gap_is_a_blank_whatever_was_read() {
        assert_eq!(read("no yes", &[(0, 20), (30, 60)]), ["no", "yes"]);
        assert_eq!(
            read("noxyes", &[(0, 18), (30, 60)]),
            ["no", "xyes"],
            "a letter that fills no ink goes on"
        );
    }

    #[test]
    fn a_narrow_gap_is_a_blank_if_one_was_read() {
        assert_eq!(read("no yes", &[(0, 24), (28, 60)]), ["no", "yes"]);
        assert_eq!(read("nooyes", &[(0, 24), (28, 60)]), ["nooyes"]);
        assert_eq!(read("no yes", &[(0, 60)]), ["noyes"], "without any gap there is no blank");
    }

    #[test]
    fn many_letters_without_a_blank_are_cut_at_likely_gaps() {
        let ink = [(0, 65), (70, 105), (110, 150)];
        assert_eq!(read("answerxthexphon", &ink), ["answerx", "thex", "phon"]);
        assert_eq!(read("answer", &[(0, 26), (30, 60)]), ["answer"], "a short word stays whole");
    }

    #[test]
    fn a_stroke_that_stands_alone_is_the_word_i() {
        for (read, meant) in [
            ("l", "I"),
            ("|", "I"),
            ("(l", "(I"),
            ("l'm", "I'm"),
            ("Il'm", "I'm"),
            ("l’ve", "I’ve"),
            ("l'lI", "I'll"),
            ("l'l", "I'll"),
            ("\"l,", "\"I,"),
        ] {
            assert_eq!(tidy(read.into()), meant, "{read}");
        }
        for word in ["ill", "I'd", "l'eau", "lamp", "It's", "14", "..."] {
            assert_eq!(tidy(word.into()), word);
        }
    }

    #[test]
    fn a_script_without_blanks_is_cut_behind_its_marks() {
        let text = "雨だ。大事な話をする時は、いつも";
        let ink: Vec<_> = (0..text.chars().count() as u32).map(|at| (at * 10 + 1, at * 10 + 9)).collect();
        assert_eq!(read(text, &ink), ["雨だ。", "大事な話をする時は、", "いつも"]);
        assert!(!is_blankless("Cafe 猫"));
    }
}
