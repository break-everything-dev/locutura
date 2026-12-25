//! Makes text fit for a voice. Only its form changes, never its words: numbers and abbreviations stay as
//! they are, because how they are said is a question of pronunciation.

/// What becomes of the marks:
///
/// | In the game | For the voice |
/// |---|---|
/// | `...`, `......`, `. . .`, `…`, `・・・` | `…` |
/// | `--`, `―`, `—` | `—` |
/// | `!!!???`, `？！` | `?!`, `!!!` becomes `!` |
/// | `~`, `♪`, `★`, `→`, `*` and the like | nothing, but `5~10` becomes `5–10` |
/// | `“”`, `«»`, `「」` around a citation | `"` |
/// | `NOT NOW!` | `Not now!`, but `TV` and `FBI` stay |
pub(super) fn spoken_form(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '.' | '…' | '・' | '‥' => {
                let mut dots = usize::from(c != '…') + 3 * usize::from(c == '…');
                while let Some(next) = chars.next_if(|next| matches!(next, '.' | '…' | '・' | '‥')) {
                    dots += if next == '…' { 3 } else { 1 };
                }
                let spaced = out.trim_end().ends_with(['.', '…']) && out.ends_with(' ');
                if spaced || dots > 1 {
                    trim_dots(&mut out);
                    out.push('…');
                } else {
                    push_mark(&mut out, '.');
                }
            }
            '!' | '?' | '！' | '？' => {
                let (mut asks, mut calls) = (false, false);
                let mut mark = Some(c);
                while let Some(c) = mark {
                    asks |= matches!(c, '?' | '？');
                    calls |= matches!(c, '!' | '！');
                    mark = chars.next_if(|next| matches!(next, '!' | '?' | '！' | '？'));
                }
                if asks {
                    push_mark(&mut out, '?');
                }
                if calls {
                    push_mark(&mut out, '!');
                }
            }
            '-' if chars.next_if_eq(&'-').is_some() => push_dash(&mut out, &mut chars),
            '—' | '―' => push_dash(&mut out, &mut chars),
            '~' | '～' | '〜' => {
                let range = out.ends_with(|c: char| c.is_ascii_digit())
                    && chars.peek().is_some_and(char::is_ascii_digit);
                if range {
                    out.push('–');
                }
            }
            '’' | '‘' => out.push('\''),
            '“' | '”' | '„' | '«' | '»' | '「' | '」' | '『' | '』' => out.push('"'),
            ',' | ';' | ':' => push_mark(&mut out, c),
            _ if c.is_whitespace() => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            _ if is_decoration(c) => {}
            _ => out.push(c),
        }
    }
    calm(out.trim().trim_start_matches([',', ';', ':']).trim_start())
}

/// Marks stand directly behind the word.
fn push_mark(out: &mut String, mark: char) {
    if out.ends_with(' ') {
        out.pop();
    }
    out.push(mark);
}

fn push_dash(out: &mut String, rest: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while rest.next_if(|next| matches!(next, '-' | '—' | '―')).is_some() {}
    out.push('—');
}

fn trim_dots(out: &mut String) {
    let bare = out.trim_end_matches(['.', '…', ' ']).len();
    if out[bare..].contains(['.', '…']) {
        out.truncate(bare);
    }
}

/// Arrows, boxes, stars, notes and hearts, and the marks for bold and italics that show by mistake.
const fn is_decoration(c: char) -> bool {
    matches!(c, '*' | '_' | '|' | '^' | '\\' | '♠'..='♯' | '\u{2190}'..='\u{21FF}' | '\u{2500}'..='\u{27BF}')
        || matches!(c, '\u{2900}'..='\u{297F}' | '\u{2B00}'..='\u{2BFF}' | '\u{1F000}'..='\u{1FAFF}' | '\u{FE0F}')
}

/// Shouting in capitals makes a voice spell. The exclamation mark says enough.
fn calm(text: &str) -> String {
    let shouted = |word: Option<&&str>| word.is_some_and(|word| is_shouted(word));
    let words: Vec<&str> = text.split(' ').collect();
    let mut out = String::with_capacity(text.len());
    for (index, word) in words.iter().enumerate() {
        let begins = out.is_empty() || out.trim_end_matches(['"', '\'', ' ']).ends_with(['.', '!', '?', '…']);
        if index > 0 {
            out.push(' ');
        }
        let small_word = *word == "A" && !begins && shouted(words.get(index + 1));
        if !small_word && !is_shouted(word) {
            out.push_str(word);
            continue;
        }
        let mut capital = begins;
        for c in word.chars() {
            if capital && c.is_alphabetic() {
                out.push(c);
                capital = false;
            } else {
                out.extend(c.to_lowercase());
            }
        }
    }
    out
}

fn is_shouted(word: &str) -> bool {
    let letters = || word.chars().filter(|c| c.is_alphabetic());
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
    letters().count() > 1
        && letters().all(char::is_uppercase)
        && !bare.contains('.') // U.S.A
        && !bare.contains(|c: char| c.is_ascii_digit())
        && !is_abbreviation(bare)
}

/// Known ones, and short ones without a vowel, for nobody can say them otherwise. "SHH" is no
/// abbreviation, and neither is "HMM".
fn is_abbreviation(word: &str) -> bool {
    const KNOWN: &[&str] = &[
        "AI", "AKA", "API", "ASAP", "ATM", "CEO", "CIA", "DIY", "DNA", "EU", "FAQ", "FBI", "GPA", "ICU",
        "ID", "IOU", "IQ", "NASA", "OK", "SOS", "SUV", "UFO", "UK", "URL", "USA", "USB", "VIP", "II", "III",
        "IV", "VI", "VII", "VIII", "IX", "XI", "XII", "XIII", "XIV", "XVI",
    ];
    const SPOKEN: &[&str] = &["DR", "HM", "MR", "MRS", "MS", "PST", "SH", "ST", "TSK"];
    let vowel = word.contains(['A', 'E', 'I', 'O', 'U', 'Y']);
    let letters: Vec<char> = word.chars().collect();
    let drawn_out = letters.windows(2).any(|two| two[0] == two[1]);
    KNOWN.contains(&word) || (!vowel && !drawn_out && letters.len() <= 4 && !SPOKEN.contains(&word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[track_caller]
    fn becomes(game: &str, voice: &str) {
        assert_eq!(spoken_form(game), voice);
    }

    #[test]
    fn dots_and_dashes_have_one_form() {
        becomes("Well......I see", "Well…I see");
        becomes("So . . . you came.", "So… you came.");
        becomes("...what?", "…what?");
        becomes("Wait -- no—no----stop", "Wait — no—no—stop");
        becomes("It costs 3.5 coins, e.g. today.", "It costs 3.5 coins, e.g. today.");
    }

    #[test]
    fn excitement_is_said_once() {
        becomes("What!!!???", "What?!");
        becomes("No!!!!", "No!");
        becomes("Really ？", "Really?");
    }

    #[test]
    fn decorations_are_not_read() {
        becomes("La la la~♪", "La la la");
        becomes("★ Good morning ★", "Good morning");
        becomes("Pages 5~10", "Pages 5–10");
        becomes("I *really* mean it", "I really mean it");
    }

    #[test]
    fn shouting_is_not_spelt() {
        becomes("STOP RIGHT THERE!", "Stop right there!");
        becomes("I said NO!", "I said no!");
        becomes("DON'T! IT'S A TRAP!", "Don't! It's a trap!");
        becomes("SHH! MR. HALE!", "Shh! Mr. Hale!");
    }

    #[test]
    fn abbreviations_stay() {
        becomes("The FBI watches TV.", "The FBI watches TV.");
        becomes("CHAPTER IV OF ROOM B2", "Chapter IV of room B2");
        becomes("The U.S.A. is far.", "The U.S.A. is far.");
        becomes("Plan A", "Plan A");
    }
}
