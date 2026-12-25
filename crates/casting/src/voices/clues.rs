//! What words about somebody say about their voice.
//!
//! A plain table, so that a decision can be argued with and changed without touching any logic. The words
//! come from Recitara, <https://github.com/break-everything-dev/recitara>, which has cast many books with
//! them.

/// Words, and which way they pull a voice.
#[derive(Debug, PartialEq)]
pub struct Clue {
    /// Any of these, separated by `|`.
    words: &'static str,
    /// In semitones.
    pub pitch: f32,
    /// From -1 to 1: how much the melody moves.
    pub liveliness: f32,
    /// As a part of the usual pace.
    pub pace: f32,
    /// From -1 (dark) to 1 (bright).
    pub brightness: f32,
}

const fn clue(words: &'static str, pitch: f32, liveliness: f32, pace: f32, brightness: f32) -> Clue {
    Clue { words, pitch, liveliness, pace, brightness }
}

#[rustfmt::skip]
const CLUES: [Clue; 51] = [
    // The voice itself                                               pitch  lively  pace   bright
    clue("low|low-pitched|deep|bass|baritone",                         -2.5,  0.0,  0.0,  -0.7),
    clue("high|high-pitched|piping|squeaky|shrill",                     2.5,  0.2,  0.0,   0.8),
    clue("booming|thunderous|resonant",                                -1.5,  0.5, -0.02, -0.4),
    clue("gruff|rough|hoarse|husky|gravelly|raspy|growling",           -1.5,  0.0,  0.0,  -0.6),
    clue("whispering|breathy|airy",                                     0.0, -0.4, -0.02,  0.0),
    clue("soft|soft-spoken|quiet|quietly|hushed",                       0.0, -0.4, -0.02,  0.0),
    clue("loud|noisy|shouting",                                         0.0,  0.6,  0.03,  0.3),
    clue("clear|bright|ringing|silvery",                                0.5,  0.2,  0.0,   0.6),
    clue("smooth|silky|velvety|suave|melodious",                       -0.3,  0.0, -0.03, -0.2),
    clue("crisp|clipped|precise|brisk",                                 0.0,  0.1,  0.04,  0.3),
    clue("slow|slowly|drawling|measured|unhurried|deliberate",          0.0, -0.2, -0.1,   0.0),
    clue("fast|quick|quickly|rapid|hurried",                            0.0,  0.2,  0.1,   0.0),
    clue("monotone|monotonous|flat|expressionless|mechanical|robotic",  0.0, -0.9,  0.0,   0.0),
    clue("talkative|chatty|gossipy",                                    0.2,  0.4,  0.07,  0.1),
    clue("taciturn|laconic|terse",                                     -0.4, -0.4, -0.04, -0.2),
    clue("stuttering|stammering",                                       0.4,  0.0, -0.03,  0.0),
    // The temper
    clue("energetic|enthusiastic|excitable|hyperactive|genki",          0.8,  0.8,  0.07,  0.4),
    clue("hot-blooded|passionate|impulsive|fiery",                      0.0,  0.8,  0.06,  0.2),
    clue("cheerful|merry|lively|jolly|bubbly|sunny|outgoing",           0.8,  0.6,  0.04,  0.5),
    clue("playful|mischievous|cheeky|teasing|impish",                   0.6,  0.6,  0.04,  0.4),
    clue("childish|childlike|boyish",                                   1.0,  0.4,  0.03,  0.4),
    clue("innocent|naive|sweet",                                        0.8,  0.1, -0.02,  0.3),
    clue("curious|eager",                                               0.4,  0.4,  0.03,  0.2),
    clue("emotional|dramatic|theatrical",                               0.0,  0.8,  0.0,   0.1),
    clue("friendly|warm|affectionate|carefree|easygoing",               0.0,  0.2,  0.0,   0.1),
    clue("kind|gentle|tender|motherly|caring|meek|modest",              0.2, -0.2, -0.03,  0.0),
    clue("shy|timid|bashful|nervous|anxious|insecure",                  0.8, -0.3,  0.02,  0.1),
    clue("dreamy|absent-minded|airheaded|spacey",                       0.4, -0.2, -0.07,  0.1),
    clue("calm|composed|serene|patient|relaxed|laid-back",             -0.3, -0.4, -0.04, -0.1),
    clue("lazy|sleepy|weary|tired|listless|apathetic|languid",         -0.4, -0.7, -0.08, -0.2),
    clue("gloomy|sad|melancholic|melancholy|mournful|brooding",        -0.8, -0.6, -0.07, -0.4),
    clue("stoic|emotionless|aloof|detached|cool",                      -0.5, -0.8, -0.02, -0.2),
    clue("cold|icy|ruthless|cruel|menacing|sinister",                  -1.0, -0.4, -0.04, -0.5),
    clue("mysterious|enigmatic|eerie",                                 -0.6, -0.3, -0.07, -0.4),
    clue("reserved|serious|solemn|grave",                              -0.5, -0.4, -0.02, -0.2),
    clue("strict|stern|severe|commanding|authoritative|imperious",     -0.8,  0.1, -0.01, -0.2),
    clue("confident|assertive|charismatic|bold",                       -0.2,  0.3,  0.01,  0.1),
    clue("arrogant|haughty|boastful|smug|condescending|proud",         -0.2,  0.3, -0.03,  0.1),
    clue("pompous|formal|dignified|regal|noble",                       -0.5, -0.1, -0.05, -0.1),
    clue("refined|elegant|graceful|polite|ladylike",                    0.0, -0.1, -0.04,  0.1),
    clue("mature|sultry|seductive",                                    -0.8, -0.1, -0.04, -0.4),
    clue("wise|old-fashioned|archaic|sagely",                          -0.6, -0.2, -0.07, -0.2),
    clue("sharp-tongued|sarcastic|sardonic|blunt|dry|prickly",          0.0,  0.2,  0.03,  0.2),
    clue("short-tempered|irritable|angry|aggressive|rebellious|rude",  -0.3,  0.6,  0.05,  0.0),
    clue("grumpy|surly|cantankerous|gruffly",                          -1.0,  0.1, -0.02, -0.5),
    clue("sly|cunning|scheming|crafty|insinuating",                     0.0,  0.0, -0.04, -0.1),
    clue("matter-of-fact|businesslike|practical|professional",          0.0, -0.3,  0.02,  0.1),
    clue("eccentric|quirky|zany|manic|crazy",                           0.5,  0.8,  0.05,  0.3),
    clue("tomboyish|tough",                                            -0.8,  0.4,  0.03,  0.0),
    clue("burly|hulking|huge|giant",                                   -2.0,  0.0, -0.04, -0.5),
    clue("tiny|petite|small",                                           1.0,  0.0,  0.0,   0.3),
];

/// Words that say where somebody learnt to speak, and the beginning of the language tags they mean.
const ACCENTS: [(&str, &str); 8] = [
    ("british|english|posh|cockney|london", "en-GB"),
    ("scottish|scots", "en-GB-SCT"),
    ("irish", "en-IE"),
    ("welsh", "en-GB-WLS"),
    ("american|texan|southern drawl", "en-US"),
    ("australian", "en-AU"),
    ("canadian", "en-CA"),
    ("indian", "en-IN"),
];

const NEGATIONS: [&str; 6] = ["not", "no", "never", "hardly", "isn't", "without"];

/// The clues in a phrase, each with the word that gave it away. "Not at all shy" is no clue.
pub fn clues_in(phrase: &str) -> Vec<(&'static str, &'static Clue)> {
    let phrase = Phrase::of(phrase);
    CLUES.iter().filter_map(|clue| Some((phrase.first_of(clue.words)?, clue))).collect()
}

/// The accent that a phrase speaks of, with the word that gave it away.
pub fn accent_in(phrase: &str) -> Option<(&'static str, &'static str)> {
    let phrase = Phrase::of(phrase);
    ACCENTS.iter().find_map(|(words, tag)| Some((phrase.first_of(words)?, *tag)))
}

/// Whether a phrase says anything about a voice.
pub fn says_something(phrase: &str) -> bool {
    !clues_in(phrase).is_empty() || accent_in(phrase).is_some()
}

/// Words with a space around each of them, so that only whole words are found.
struct Phrase(String);

impl Phrase {
    fn of(text: &str) -> Self {
        let text = text.to_lowercase().replace('’', "'");
        let words: Vec<&str> =
            text.split(|l: char| !l.is_alphanumeric() && l != '\'').filter(|word| !word.is_empty()).collect();
        if words.iter().any(|word| NEGATIONS.contains(word)) {
            return Self(String::new());
        }
        Self(format!(" {} ", words.join(" ")))
    }

    fn first_of(&self, words: &'static str) -> Option<&'static str> {
        words.split('|').find(|word| self.0.contains(&format!(" {} ", word.replace('-', " "))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_words_count_and_hyphens_do_not() {
        assert_eq!(clues_in("speaks in a Soft-Spoken way")[0].0, "soft");
        assert!(clues_in("lowly").is_empty());
        assert_eq!(clues_in("hot blooded")[0].0, "hot-blooded");
    }

    #[test]
    fn what_somebody_is_not_is_no_clue() {
        assert!(!says_something("not at all shy"));
        assert!(!says_something("isn’t loud"));
        assert!(says_something("shy"));
    }

    #[test]
    fn an_accent_is_heard_too() {
        assert_eq!(accent_in("a thick Scottish accent"), Some(("scottish", "en-GB-SCT")));
        assert!(says_something("sounds Irish"));
    }

    #[test]
    fn words_that_have_nothing_to_do_with_a_voice_say_nothing() {
        for phrase in ["secretly the murderer", "loves cake", ""] {
            assert!(!says_something(phrase), "{phrase}");
        }
    }
}
