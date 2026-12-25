//! Noises that people write down: "Hmph.", "Tch!", "Kyaa!", "*sigh*".
//!
//! Everybody spells them differently, and no two voices do the same with them. So each noise has a form for voices
//! that read text and one for voices that are given sounds. They were chosen with a speech recogniser: it had to
//! hear something like the noise, no letters, and the whole sentence after it. See `docs/speech.md`.

use super::{Near, Reading, Say, Taught};
use crate::sounds::ipa;

/// The spelling with every row of equal letters shortened to one, the form in text, and the sounds.
const NOISES: &[(&str, &str, &str)] = &[
    ("hmph", "Humph", "ˈhʌmf"),
    ("hmpf", "Humph", "ˈhʌmf"),
    ("humph", "Humph", "ˈhʌmf"),
    ("mph", "Humph", "ˈhʌmf"),
    ("hm", "Hm", "ˈhʌm"),
    ("hrm", "Hm", "ˈhʌm"),
    ("mhm", "Uh-huh", "ˌʌˈhʌ"),
    ("mm-hm", "Uh-huh", "ˌʌˈhʌ"),
    ("m-hm", "Uh-huh", "ˌʌˈhʌ"),
    ("uh-huh", "Uh-huh", "ˌʌˈhʌ"),
    ("uh-uh", "Uh-uh", "ˈʌˌʌ"),
    ("nuh-uh", "Nuh-uh", "ˈnʌˌʌ"),
    ("ugh", "Ugh", "ˈʌɡ"),
    ("urgh", "Ugh", "ˈʌɡ"),
    ("argh", "Aargh", "ˈɑːrɡ"),
    ("agh", "Aargh", "ˈɑːrɡ"),
    ("gah", "Gah", "ˈɡɑː"),
    ("gyah", "Gyah", "ˈɡjɑː"),
    ("gya", "Gyah", "ˈɡjɑː"),
    ("tch", "Tisk", "ˈtɪsk"),
    ("tsk", "Tisk", "ˈtɪsk"),
    ("sh", "Shush", "ˈʃʌʃ"),
    ("pft", "Puft", "ˈpʌft"),
    ("pf", "Puft", "ˈpʌft"),
    ("pst", "Psst", "ˈpəst"),
    ("kya", "Kyah", "ˈkjɑː"),
    ("kyah", "Kyah", "ˈkjɑː"),
    ("ek", "Eek", "ˈiːk"),
    ("ep", "Eep", "ˈiːp"),
    ("ew", "Eww", "ˈiːuː"),
    ("ha", "Haah", "ˈhɑː"),
    ("hah", "Haah", "ˈhɑː"),
    ("ah", "Ah", "ˈɑː"),
    ("a", "Aah", "ˈɑː"),
    ("oh", "Oh", "ˈoʊ"),
    ("oh-oh", "Uh-oh", "ˈʌˌoʊ"),
    ("uh-oh", "Uh-oh", "ˈʌˌoʊ"),
    ("uh", "Uh", "ˈʌ"),
    ("uhm", "Um", "ˈʌm"),
    ("erm", "Um", "ˈʌm"),
    ("er", "Uh", "ˈʌ"),
    ("eh", "Eh", "ˈɛ"),
    ("e", "Eh", "ˈɛ"),
    ("geh", "Geh", "ˈɡɛ"),
    ("huh", "Huh", "ˈhʌ"),
    ("heh", "Heh", "ˈhɛ"),
    ("uwa", "Waah", "ˈwɑː"),
    ("uwah", "Waah", "ˈwɑː"),
    ("wa", "Waah", "ˈwɑː"),
    ("wah", "Waah", "ˈwɑː"),
    ("nya", "Nyah", "ˈnjɑː"),
    ("nyah", "Nyah", "ˈnjɑː"),
    ("bleh", "Bleh", "ˈblɛ"),
    ("meh", "Meh", "ˈmɛ"),
    ("gr", "Grr", "ˈɡɜːr"),
    ("br", "Brr", "ˈbɜːr"),
    ("z", "Zuzz", "ˈzʌz"),
    ("ngh", "Unh", "ˈʌŋ"),
    ("mn", "Mmm", "ˈmʌm"),
    ("m", "Mmm", "ˈmʌm"),
    ("n", "Mmm", "ˈmʌm"),
    ("achu", "Ah-choo", "əˈtʃuː"),
    ("acho", "Ah-choo", "əˈtʃuː"),
    ("ah-cho", "Ah-choo", "əˈtʃuː"),
    ("hachu", "Ah-choo", "əˈtʃuː"),
    ("tada", "Ta-da", "təˈdɑː"),
    ("ta-da", "Ta-da", "təˈdɑː"),
    ("phew", "Phew", "ˈfjuː"),
    ("whew", "Phew", "ˈfjuː"),
    ("ahem", "Ahem", "əˈhɛm"),
    ("ow", "Ow", "ˈaʊ"),
    ("ouch", "Ouch", "ˈaʊtʃ"),
    ("gulp", "Gulp", "ˈɡʌlp"),
];
/// Said in a sentence like any other word, so they are noises only if they are drawn out: "Ahhh", "Shhh", "Eeek".
const ALSO_WORDS: [&str; 10] = ["a", "e", "m", "n", "z", "ha", "wa", "sh", "ek", "er"];

/// What people do between asterisks, and the noise that it makes. Whatever makes none is read as it stands.
const ACTIONS: &[(&str, &str)] = &[
    ("sigh", "Haah."),
    ("exhale", "Haah."),
    ("pant", "Hah, hah."),
    ("yawn", "Haah."),
    ("gasp", "Ah!"),
    ("groan", "Ugh."),
    ("cough", "Ahem."),
    ("clears throat", "Ahem."),
    ("laugh", "Hahaha!"),
    ("giggle", "Hehehe."),
    ("chuckle", "Hehe."),
    ("snicker", "Hehe."),
    ("sneeze", "Achoo!"),
    ("scream", "Aaah!"),
    ("sob", "Uh, uhh."),
    ("scoff", "Hmph."),
    ("shiver", "Brr."),
    ("nod", ""),
    ("sniff", ""),
    ("sniffle", ""),
    ("gulp", ""),
    ("silence", ""),
];

pub(super) fn read(near: &Near, _: &Taught) -> Option<Reading> {
    noise(near.core()).map(Reading::of)
}

/// The noise for "sigh", "sighs" or "sighing".
pub(super) fn action(inside: &str) -> Option<&'static str> {
    let inside = inside.trim().to_lowercase();
    let is = |verb: &str| {
        inside == verb
            || [format!("{verb}s"), format!("{verb}ing")].contains(&inside)
            || inside.split(' ').any(|word| word == verb && inside.split(' ').count() < 3)
    };
    ACTIONS.iter().find(|(verb, _)| is(verb)).map(|(_, noise)| *noise)
}

fn noise(core: &str) -> Option<Vec<Say>> {
    let lowered = core.to_lowercase();
    if let Some(laughter) = laughter(&lowered) {
        return Some(vec![laughter]);
    }
    let short = shortened(&lowered);
    let (_, text, sounds) = NOISES.iter().find(|(spelling, ..)| *spelling == short)?;
    // 'Eh', 'oh' and 'shh' may be written short; 'a' and 'she' may not.
    let is_drawn_out = lowered.len() > short.len();
    let is_word = ALSO_WORDS.contains(&short.as_str()) && lowered.len() < short.len() + 2;
    (!is_word && (is_drawn_out || !ALSO_WORDS.contains(&short.as_str())))
        .then(|| vec![Say::sounding(*text, ipa::known(sounds))])
}

/// "Hmmmph" and "Hmph" are one noise.
fn shortened(word: &str) -> String {
    let mut short = String::with_capacity(word.len());
    for letter in word.chars() {
        if !short.ends_with(letter) {
            short.push(letter);
        }
    }
    short
}

/// "Ahahaha", "hehe", "fufu", "kukuku": as long as it is written, up to a point.
fn laughter(word: &str) -> Option<Say> {
    let bare: String = word.chars().filter(|letter| letter.is_alphabetic()).collect();
    let (start, rest) = match bare.strip_prefix(['a', 'b', 'g', 'm', 'w']) {
        Some(rest) if rest.len() > 3 => (bare.starts_with('a'), rest),
        _ => (false, bare.as_str()),
    };
    let (beat, text, sounds) = [
        ("ha", "ha", "hɑː"),
        ("he", "hee", "hiː"),
        ("hi", "hee", "hiː"),
        ("ho", "ho", "hoʊ"),
        ("hu", "hoo", "huː"),
        ("fu", "foo", "fuː"),
        ("ku", "koo", "kʊ"),
        ("ke", "keh", "kɛ"),
    ]
    .into_iter()
    .find(|(beat, ..)| rest.starts_with(beat))?;
    let count = rest.matches(beat).count();
    let left = rest.replace(beat, "");
    if count < 2 || !left.chars().all(|letter| beat.contains(letter)) {
        return None;
    }
    let count = count.min(4);
    let mut said = if start { "ə".to_owned() } else { String::new() };
    let mut written = if start { "Ah " } else { "" }.to_owned();
    for at in 0..count {
        // The weight falls on every other beat, as it does when somebody really laughs.
        said.push_str(if at % 2 == count % 2 { "ˈ" } else { "ˌ" });
        said.push_str(sounds);
        written.push_str(if at == 0 { "" } else { " " });
        written.push_str(text);
    }
    let mut letters = written.chars();
    let written = letters.next()?.to_uppercase().chain(letters).collect::<String>();
    Some(Say::sounding(written, ipa::known(&said)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(word: &str) -> Option<String> {
        noise(word).map(|said| ipa::written(said[0].sounds.as_deref().unwrap_or_default()))
    }

    #[test]
    fn a_noise_is_known_however_long_it_is_written() {
        for word in ["Hmph", "hmmmph", "HMPH", "Hmmph"] {
            assert_eq!(heard(word).as_deref(), Some("hˈʌmf"), "{word}");
        }
        for word in [
            "Kyaa", "Kyaaaah", "Tch", "Tchhh", "Ugh", "Haah", "Pfffft", "Zzz", "Mm-hm", "Uwaaa", "Shhh",
            "Brrr",
        ] {
            assert!(heard(word).is_some(), "{word}");
        }
    }

    #[test]
    fn words_are_no_noises() {
        for word in
            ["a", "she", "her", "ha", "me", "we", "ask", "hum", "off", "see", "been", "too", "Anna", "hash"]
        {
            assert_eq!(heard(word), None, "{word}");
        }
    }

    #[test]
    fn laughter_is_as_long_as_it_is_written() {
        assert_eq!(noise("Haha").unwrap()[0].text, "Ha ha");
        assert_eq!(noise("Ahahaha").unwrap()[0].text, "Ah ha ha ha");
        assert_eq!(noise("fufufu").unwrap()[0].text, "Foo foo foo");
        assert_eq!(noise("hahahahahahahaha").unwrap()[0].text, "Ha ha ha ha");
        assert!(noise("hehe").is_some() && noise("her").is_none() && noise("hoho").is_some());
    }

    #[test]
    fn what_people_do_makes_a_noise_or_none() {
        assert_eq!(action("sighs"), Some("Haah."));
        assert_eq!(action("deep sigh"), Some("Haah."));
        assert_eq!(action("nods"), Some(""));
        assert_eq!(action("walks to the window"), None);
    }
}
