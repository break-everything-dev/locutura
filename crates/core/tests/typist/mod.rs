//! A game that types, and eyes that make mistakes.
//!
//! [`Game`] decides when each letter of a script appears, [`Eyes`] when somebody looks and what is read
//! wrongly. Everything random comes from one seed, so every run can be repeated.

#![allow(dead_code)] // Each test takes what it needs.

pub mod loudspeaker;
pub mod scripts;

use locutura_core::{Follower, Happening, Look, Moment, SeenLine, SeenWord};

/// What the box shows between two clicks.
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub name: Option<String>,
    /// A line feed begins a new line wherever the box would have ended it.
    pub text: String,
    /// Whether it is added to what is in the box already.
    pub added: bool,
}

/// How a game shows its text.
#[derive(Debug, Clone, Copy)]
pub struct Game {
    /// Nothing means that all of a page is there at once.
    pub letters_a_second: Option<f64>,
    /// Milliseconds that the typing pauses at a comma. At the end of a sentence it is twice that.
    pub pause: f64,
    /// Milliseconds in which a letter fades in.
    pub fade: f64,
    /// What blinks behind a finished text, whether it stands on its own, and whether it is on a line
    /// of its own.
    pub marker: Option<&'static str>,
    /// Milliseconds that a finished page stays.
    pub hold: f64,
    /// Milliseconds that the box is empty between two pages.
    pub gap: f64,
    /// Letters in a line.
    pub width: usize,
    /// The box shows so many lines; older ones leave at the top.
    pub lines: usize,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            letters_a_second: Some(40.0),
            pause: 0.0,
            fade: 0.0,
            marker: None,
            hold: 1500.0,
            gap: 0.0,
            width: 48,
            lines: 100,
        }
    }
}

/// How it is looked at.
#[derive(Debug, Clone, Copy)]
pub struct Eyes {
    pub looks_a_second: f64,
    /// How far the time between two looks strays, as a part of it.
    pub irregular: f64,
    /// How many words are misread in each look, from 0 to 1.
    pub misread: f64,
    /// How many lines are missed in each look, from 0 to 1.
    pub lost: f64,
}

impl Eyes {
    /// Regular and never wrong.
    pub const PERFECT: Self = Self { looks_a_second: 20.0, irregular: 0.0, misread: 0.0, lost: 0.0 };
    /// Worse than what a good recogniser does with clean letters.
    pub const TIRED: Self = Self { looks_a_second: 20.0, irregular: 0.7, misread: 0.03, lost: 0.005 };
}

/// Splitmix64: a few lines instead of a dependency.
#[derive(Debug, Clone)]
pub struct Chance(pub u64);

impl Chance {
    pub fn number(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn happens(&mut self, probability: f64) -> bool {
        self.number() < probability
    }

    pub fn one_of<'a, T>(&mut self, things: &'a [T]) -> &'a T {
        &things[(self.number() * things.len() as f64) as usize]
    }
}

/// One letter in the box, and when it has come.
#[derive(Debug, Clone, Copy)]
struct Letter {
    letter: char,
    at: f64,
}

/// What the box shows from one click to the next: lines of letters.
#[derive(Debug, Clone)]
struct Shown {
    page: usize,
    name: Option<String>,
    /// With those of the pages before, if this one was added to them.
    lines: Vec<Vec<Letter>>,
    added: bool,
    begins: f64,
    /// When the last letter has come.
    complete: f64,
    /// When all of it disappears.
    ends: f64,
}

/// A script as it runs.
pub struct Performance {
    shown: Vec<Shown>,
    game: Game,
    /// Every word of the script, in order, with the page it is on and the time at which it is complete.
    pub words: Vec<(String, usize, f64)>,
    pub ends: f64,
}

impl Game {
    pub fn perform(self, pages: &[Page]) -> Performance {
        self.perform_for(pages, |_| self.hold)
    }

    /// The same if a finished page stays for a time that depends on the number of its letters.
    pub fn perform_for(self, pages: &[Page], hold: impl Fn(usize) -> f64) -> Performance {
        let mut shown: Vec<Shown> = Vec::new();
        let mut words = Vec::new();
        let mut now = 100.0;
        for (number, page) in pages.iter().enumerate() {
            let begins = now;
            let mut lines = match shown.last() {
                Some(before) if page.added => before.lines.clone(),
                _ => Vec::new(),
            };
            for line in wrapped(&page.text, self.width) {
                let mut letters = Vec::new();
                let (mut word, mut complete) = (String::new(), now);
                for letter in line.chars().chain([' ']) {
                    if letter == ' ' && !word.is_empty() {
                        words.push((std::mem::take(&mut word), number, complete));
                    }
                    letters.push(Letter { letter, at: now });
                    complete = now;
                    let Some(speed) = self.letters_a_second else {
                        word.extend((letter != ' ').then_some(letter));
                        continue;
                    };
                    if letter != ' ' {
                        word.push(letter);
                    }
                    let pause = match letter {
                        ',' | ';' | ':' | '—' => self.pause,
                        '.' | '!' | '?' | '…' => self.pause * 2.0,
                        _ => 0.0,
                    };
                    now += 1000.0 / speed + pause;
                }
                lines.push(letters);
            }
            let complete = now + self.fade;
            let ends = complete + hold(page.text.chars().count());
            shown.push(Shown {
                page: number,
                added: page.added,
                name: page.name.clone(),
                lines,
                begins,
                complete,
                ends,
            });
            now = ends + if pages.get(number + 1).is_some_and(|next| next.added) { 0.0 } else { self.gap };
        }
        Performance { shown, game: self, words, ends: now + 2000.0 }
    }
}

/// How long each page takes from its first letter to its first clause, and to its last letter.
pub fn head_starts(performance: &Performance, said: &[Said]) -> Vec<(f64, f64)> {
    let first_clause = |from: f64, until: f64| {
        let clause = |said: &&Said| matches!(said.happening, Happening::Clause { .. });
        said.iter().filter(clause).map(|said| said.at).find(|&at| at > from && at < until)
    };
    let pages = performance.shown.iter();
    pages
        .filter_map(|page| {
            Some((first_clause(page.begins, page.ends)? - page.begins, page.complete - page.begins))
        })
        .collect()
}

/// Lines no longer than the box is wide. Words are not divided, except where the text says so.
fn wrapped(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

impl Performance {
    /// What is read at that moment.
    fn look(&self, now: f64, eyes: Eyes, chance: &mut Chance) -> Look {
        let mut look = Look { at: Moment::from_millis(now as u64), ..Look::default() };
        let Some(shown) = self.shown.iter().rfind(|shown| shown.begins <= now) else { return look };
        if now >= shown.ends && self.game.gap > 0.0 {
            return look;
        }
        look.name.clone_from(&shown.name);
        let begun: Vec<_> = shown.lines.iter().filter(|line| line[0].at <= now).collect();
        for line in &begun[begun.len().saturating_sub(self.game.lines)..] {
            if let Some(line) = self.line(line, now, eyes, chance) {
                look.lines.push(line);
            }
        }
        // All lines but the last have ended.
        let count = look.lines.len();
        for line in look.lines.iter_mut().take(count.saturating_sub(1)) {
            if let Some(last) = line.words.last_mut() {
                last.whole = true;
            }
        }
        let blinks = now > shown.complete && (now - shown.complete) % 800.0 < 400.0;
        if let Some(marker) = self.game.marker.filter(|_| blinks) {
            let word =
                SeenWord { text: marker.trim().to_owned(), confidence: 0.8, whole: false, since: None };
            if marker.starts_with('\n') {
                look.lines.push(SeenLine { words: vec![word] });
            } else if let Some(line) = look.lines.last_mut() {
                match line.words.last_mut() {
                    Some(last) if !marker.starts_with(' ') => last.text.push_str(marker),
                    _ => line.words.push(word),
                }
            }
        }
        look
    }

    fn line(&self, line: &[Letter], now: f64, eyes: Eyes, chance: &mut Chance) -> Option<SeenLine> {
        let mut words: Vec<SeenWord> = Vec::new();
        let mut inside = false;
        for letter in line.iter().filter(|letter| letter.at <= now) {
            // A letter that has only just begun to fade in is not seen, a pale one is seen badly.
            let visible =
                if self.game.fade > 0.0 { ((now - letter.at) / self.game.fade).min(1.0) } else { 1.0 };
            if letter.letter == ' ' {
                inside = false;
            } else if visible > 0.3 {
                if !inside {
                    if let Some(before) = words.last_mut() {
                        before.whole = true;
                    }
                    words.push(SeenWord { text: String::new(), confidence: 1.0, whole: false, since: None });
                    inside = true;
                }
                if let Some(word) = words.last_mut() {
                    word.since = Some(Moment::from_millis((letter.at + self.game.fade) as u64));
                    let wrong = visible < 0.8 && chance.happens(0.3);
                    word.text.push(if wrong { *chance.one_of(&['c', 'l', '.', 'n']) } else { letter.letter });
                    word.confidence = word.confidence.min((0.5 + visible / 2.0) as f32);
                }
            }
        }
        for word in &mut words {
            word.confidence = word.confidence.min(0.9 + 0.099 * chance.number() as f32);
            if chance.happens(eyes.misread) {
                word.text = misread(&word.text, chance);
                word.confidence = word.confidence.min(0.6 + 0.35 * chance.number() as f32);
            }
        }
        (!words.is_empty() && !chance.happens(eyes.lost)).then_some(SeenLine { words })
    }

    /// The page that is shown at that moment, if the box is not empty.
    fn shown(&self, now: f64) -> Option<&Shown> {
        let shown = self.shown.iter().rfind(|shown| shown.begins <= now)?;
        (now < shown.ends || self.game.gap <= 0.0).then_some(shown)
    }

    /// What [`Look::still`] promises: no letter for as long as three of them take, and for 120 ms.
    fn is_still(&self, now: f64) -> bool {
        let Some(shown) = self.shown(now) else { return true };
        let letters = shown.lines.iter().flatten().filter(|letter| letter.at <= now && letter.letter != ' ');
        let last = letters.map(|letter| letter.at).fold(0.0, f64::max) + self.game.fade;
        let three = self.game.letters_a_second.map_or(0.0, |speed| 3000.0 / speed);
        now - last >= f64::max(120.0, three)
    }

    /// Looks like those of a reader that knows the ink. It reads a word when more ink follows it, or when
    /// the typing rests; it never reads the same word again; and it says when a page begins. Where it has
    /// nothing to add, there is no look. It also knows when the last letter of a word came.
    pub fn ink_looks(&self, looks_a_second: f64, seed: u64) -> Vec<(f64, Option<Look>)> {
        let mut chance = Chance(seed);
        let mut looks: Vec<(f64, Option<Look>)> = Vec::new();
        let (mut told, mut page, mut now) = (Look::default(), None, 0.0);
        while now < self.ends {
            let mut look =
                Look { at: Moment::from_millis(now as u64), still: self.is_still(now), ..Look::default() };
            if let Some(shown) = self.shown(now) {
                look.name.clone_from(&shown.name);
                look.fresh_page = page.is_some_and(|page| page != shown.page) && !shown.added;
                page = Some(shown.page);
                let lines =
                    shown.lines.iter().filter_map(|line| self.line(line, now, Eyes::PERFECT, &mut chance));
                look.lines = lines.collect();
                let last = look.lines.last().map_or(0, |line| line.words.len());
                if let Some(line) = look.lines.last_mut().filter(|_| !look.still) {
                    line.words.truncate(last - 1);
                }
                let count = look.words().count();
                for (index, word) in look.lines.iter_mut().flat_map(|line| &mut line.words).enumerate() {
                    word.whole = index + 1 < count || !look.still;
                }
                look.lines.retain(|line| !line.words.is_empty());
            }
            let texts =
                |look: &Look| look.words().map(|word| (word.text.clone(), word.whole)).collect::<Vec<_>>();
            let news = look.fresh_page || look.still != told.still || texts(&look) != texts(&told);
            looks.push((now, news.then(|| look.clone())));
            told = look;
            now += 1000.0 / looks_a_second * (1.0 + 0.4 * (chance.number() * 2.0 - 1.0));
        }
        looks
    }

    /// Every look at the performance, from the beginning to the end.
    pub fn looks(&self, eyes: Eyes, seed: u64) -> Vec<Look> {
        let mut chance = Chance(seed);
        let mut looks: Vec<Look> = Vec::new();
        let mut now = 0.0;
        while now < self.ends {
            let mut look = self.look(now, eyes, &mut chance);
            look.lines.iter_mut().flat_map(|line| &mut line.words).for_each(|word| word.since = None);
            look.still = self.is_still(now);
            looks.push(look);
            let stray = 1.0 + eyes.irregular * (chance.number() * 2.0 - 1.0);
            now += 1000.0 / eyes.looks_a_second * stray;
        }
        looks
    }
}

/// A word as a recogniser gets it wrong: one letter is another, is missing, or there is one too many.
fn misread(word: &str, chance: &mut Chance) -> String {
    const ALIKE: &[(&str, &str)] = &[
        ("I", "l"),
        ("l", "I"),
        ("rn", "m"),
        ("m", "rn"),
        ("e", "c"),
        ("o", "0"),
        ("a", "o"),
        ("h", "b"),
        ("u", "v"),
        ("n", "r"),
        ("t", "f"),
        ("i", "l"),
        (".", ","),
        (",", "."),
        ("’", "'"),
        ("g", "q"),
    ];
    let possible: Vec<_> = ALIKE.iter().filter(|(from, _)| word.contains(from)).collect();
    if possible.is_empty() || chance.happens(0.1) {
        let mut letters: Vec<char> = word.chars().collect();
        if letters.len() > 3 {
            letters.remove((chance.number() * letters.len() as f64) as usize);
        }
        return letters.into_iter().collect();
    }
    let (from, to) = chance.one_of(&possible);
    word.replacen(from, to, 1)
}

/// A piece that was handed out, and when.
#[derive(Debug, Clone)]
pub struct Said {
    pub at: f64,
    pub look: usize,
    pub happening: Happening,
}

/// Lets a follower see all looks.
pub fn follow(looks: &[Look]) -> Vec<Said> {
    let mut follower = Follower::default();
    let mut said = Vec::new();
    for (number, look) in looks.iter().enumerate() {
        let news = follower.look(look);
        let at = look.at.0.as_secs_f64() * 1000.0;
        said.extend(news.into_iter().map(|happening| Said { at, look: number, happening }));
    }
    said
}

/// The same for looks that come only when there is something new. In between, the follower is asked when
/// it wants to be.
pub fn follow_ink(looks: &[(f64, Option<Look>)]) -> Vec<Said> {
    let mut follower = Follower::default();
    let mut said = Vec::new();
    for (number, (at, look)) in looks.iter().enumerate() {
        let now = Moment::from_millis(*at as u64);
        let news = match look {
            Some(look) => follower.look(look),
            None if follower.due().is_some_and(|due| due <= now) => follower.unchanged(now),
            None => Vec::new(),
        };
        said.extend(news.into_iter().map(|happening| Said { at: *at, look: number, happening }));
    }
    said
}

/// The words of a text without punctuation; dashes and dots separate.
pub fn bare_words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|word| word.trim_matches(['\'', '’']).to_owned())
        .filter(|word| !word.is_empty())
        .collect()
}

/// How what was said compares with the script.
#[derive(Debug, Default, Clone)]
pub struct Verdict {
    pub words: usize,
    pub lost: Vec<String>,
    pub added: Vec<String>,
    pub misread: Vec<(String, String)>,
}

impl Verdict {
    pub fn is_perfect(&self) -> bool {
        self.is_complete() && self.misread.is_empty()
    }

    /// Every word was said once and in order, though a few may have been misread.
    pub fn is_complete(&self) -> bool {
        self.lost.is_empty() && self.added.is_empty()
    }

    pub fn include(&mut self, other: Self) {
        self.words += other.words;
        self.lost.extend(other.lost);
        self.added.extend(other.added);
        self.misread.extend(other.misread);
    }
}

/// Compares two texts word by word, by the shortest way from one to the other.
pub fn compare(script: &str, said: &str) -> Verdict {
    let (script, said) = (bare_words(script), bare_words(said));
    let mut cost = vec![vec![0_usize; said.len() + 1]; script.len() + 1];
    for (row, line) in cost.iter_mut().enumerate() {
        line[0] = row * 2;
    }
    for (column, cost) in cost[0].iter_mut().enumerate() {
        *cost = column * 2;
    }
    let swap = |one: &String, other: &String| match distance(one, other) {
        0 => 0,
        some if some * 2 <= one.chars().count().max(other.chars().count()) + 1 => 1,
        _ => 5,
    };
    for row in 0..script.len() {
        for column in 0..said.len() {
            cost[row + 1][column + 1] = (cost[row][column] + swap(&script[row], &said[column]))
                .min(cost[row][column + 1] + 2)
                .min(cost[row + 1][column] + 2);
        }
    }
    let mut verdict = Verdict { words: script.len(), ..Verdict::default() };
    let (mut row, mut column) = (script.len(), said.len());
    while row > 0 || column > 0 {
        if row > 0 && column > 0 {
            let step = swap(&script[row - 1], &said[column - 1]);
            if cost[row][column] == cost[row - 1][column - 1] + step {
                if step > 0 {
                    verdict.misread.push((script[row - 1].clone(), said[column - 1].clone()));
                }
                (row, column) = (row - 1, column - 1);
                continue;
            }
        }
        if row > 0 && cost[row][column] == cost[row - 1][column] + 2 {
            row -= 1;
            verdict.lost.push(script[row].clone());
        } else {
            column -= 1;
            verdict.added.push(said[column].clone());
        }
    }
    verdict
}

/// How many letters have to be changed to get from one word to the other.
pub fn distance(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (above, a) in one.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = above + 1;
        for (column, &b) in other.iter().enumerate() {
            let changed = diagonal + usize::from(a != b);
            diagonal = row[column + 1];
            row[column + 1] = changed.min(row[column] + 1).min(diagonal + 1);
        }
    }
    row[other.len()]
}

/// All clauses, one after the other.
pub fn spoken(said: &[Said]) -> String {
    let clauses = said.iter().filter_map(|said| match &said.happening {
        Happening::Clause { text, .. } => Some(text.as_str()),
        _ => None,
    });
    clauses.collect::<Vec<_>>().join(" ")
}

/// The whole script as one text, with words divided at the end of a line made whole.
pub fn written(pages: &[Page]) -> String {
    pages.iter().map(|page| page.text.replace('\n', " ")).collect::<Vec<_>>().join(" ")
}

/// The times of looks.
pub fn times(looks: &[Look]) -> Vec<f64> {
    looks.iter().map(|look| look.at.0.as_secs_f64() * 1000.0).collect()
}

/// For each clause how long it has been complete on the screen when it is handed out: in looks that
/// show it, that one included, and in milliseconds.
pub fn delays(performance: &Performance, looks: &[f64], said: &[Said]) -> Vec<(usize, f64)> {
    let times =
        performance.words.iter().flat_map(|(word, _, at)| bare_words(word).into_iter().map(move |_| *at));
    let times: Vec<f64> = times.collect();
    let mut count = 0;
    let mut delays = Vec::new();
    for said in said {
        if let Happening::Clause { text, .. } = &said.happening {
            let words = bare_words(text).len();
            count += words;
            let Some(&complete) = count.checked_sub(1).filter(|_| words > 0).and_then(|last| times.get(last))
            else {
                continue;
            };
            let complete = complete + performance.game.fade;
            let seen = looks[..=said.look].iter().filter(|&&at| at >= complete).count();
            delays.push((seen, said.at - complete));
        }
    }
    delays
}
