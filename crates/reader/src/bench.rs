//! What the reader takes and how well it does, measured on the made-up game at true speed.
//!
//! Everything is as it will be in earnest: the threads, the networks, the voices. Only the window and the
//! loudspeaker are made up, so it can be done on any computer, also without a screen.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use locutura_audio::{AudioError, Output, Silence, Sounding};
use locutura_casting::{Folders, Profiles, StoreError};
use locutura_core::{Area, Areas, Character, OnNext, Profile, Settings};
use locutura_platform::{PlatformError, memory_in_use, processor_time};
use locutura_protocol::Request;
use locutura_speech::{Engine, Line, SpeechError};
use locutura_testkit::{Playthrough, Stage, Story, Style};
use serde::Serialize;
use thiserror::Error;

use crate::client::{Client, Outgoing, Question};
use crate::desk::Message;
use crate::real;
use crate::rehearsal::{MadeUpGame, Sight};
use crate::run::{House, models};
use crate::world::{EngineCard, Sound, Speech, World};

/// What is louder than this can be heard: -40 dB.
const AUDIBLE: f32 = 0.01;
/// After so much silence a player who listens goes on.
const HEARD: Duration = Duration::from_millis(700);
/// How long nothing happens at the end, after everything has come to rest.
const IDLE: Duration = Duration::from_secs(15);
/// Until everything has come to rest.
const COMES_TO_REST: Duration = Duration::from_secs(8);

/// How the game is played.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// The engine, or the best one that there is.
    pub engine: Option<String>,
    /// Read with the small network.
    pub light: bool,
    /// The game goes on by itself, that long after each line is complete. Otherwise somebody listens and
    /// presses "next".
    pub auto: Option<Duration>,
    /// The picture behind the text box moves.
    pub moving: bool,
}

/// What was measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The engine that has spoken.
    pub engine: String,
    /// Milliseconds from the picture with the last letter of a clause to its first sound that can be heard, if
    /// nobody was speaking: the middle, and what nine of ten stay below.
    pub delay_ms: Option<[u32; 2]>,
    /// How many clauses that is taken from.
    pub delays: usize,
    /// Words in the game.
    pub words: usize,
    /// Words that were never said.
    pub missed: usize,
    /// Words that were said instead of others.
    pub wrong: usize,
    /// Words that were said too much.
    pub extra: usize,
    /// Pieces that were said by somebody else's voice.
    pub wrong_voices: usize,
    /// The processor time while the game was played, in parts of one core.
    pub busy: f64,
    /// The same while nothing happens.
    pub idle: f64,
    /// The same while the text box is where there is no text, as on a title screen.
    pub empty: f64,
    /// Bytes.
    pub memory: u64,
}

/// Why nothing was measured.
#[derive(Debug, Error)]
pub enum BenchError {
    /// Files are missing.
    #[error("There is nothing to measure without {0}. Type `locutura fetch {0}`.")]
    Missing(String),
    /// Where the files are, or the profile of the game.
    #[error(transparent)]
    Store(#[from] StoreError),
    /// The system does not say.
    #[error(transparent)]
    Platform(#[from] PlatformError),
    /// A folder for the profile.
    #[error("There is no room for the files of the measurement: {0}.")]
    Disk(#[from] std::io::Error),
    /// Something has gone wrong while it ran.
    #[error("{0}")]
    Failed(String),
}

/// Plays the game once and measures. Takes two to four minutes.
pub fn bench(options: &Options) -> Result<Report, BenchError> {
    locutura_platform::set_up_process()?;
    let files = real::world(models(&Folders::usual()?), true);
    let engine = check_files(&files, options)?;
    let home = tempfile::tempdir()?;
    let folders = Folders::within(home.path());

    let style = Style { moving: options.moving, ..Style::default() };
    let story = Story::sample();
    let stage = Stage::new(story.clone(), style, 1280, 720);
    let began = Instant::now();
    let time = Arc::new(move || began.elapsed());
    let game = MadeUpGame::new(Playthrough::new(stage, options.auto), (1280, 720), time);
    let mut profile = profile_of(&story);
    Profiles::in_folder(folders.profiles()).save(&mut profile)?;

    let notes = Arc::new(Notes { began, inside: Mutex::default() });
    let world = World {
        windows: game.clone(),
        speech: Arc::new(Overheard { inner: files.speech.clone(), notes: notes.clone() }),
        sound: Arc::new(Ear(notes.clone())),
        ..files
    };
    let mut settings = Settings::default();
    settings.speech.engine.clone_from(&engine);
    settings.reading.light = options.light;
    if options.auto.is_some() {
        settings.reading.on_next = OnNext::FinishAll;
    }
    let house = House::furnish(world, &folders);
    let desk = house.ways.desk.clone();
    let life = thread::spawn(move || house.live(settings, ""));
    let (client, replies) = Client::new();
    let ask = |id, request| {
        let sent = desk.send(Message::Asked(Question::new(client.clone(), id), request));
        sent.map_err(|_| BenchError::Failed("The reader has ended in the middle.".to_owned()))
    };
    // Voices are loaded first. That is not what is measured.
    thread::sleep(Duration::from_secs(2));
    let start = Usage::now(&game)?;
    ask(1, Request::Watch { target: MadeUpGame::WINDOW, profile: None })?;
    play_through(&game, &notes, story.beats.len(), options.auto.is_some());
    let busy = Usage::now(&game)?.since(&start);
    thread::sleep(COMES_TO_REST);
    let rest = Usage::now(&game)?;
    thread::sleep(IDLE);
    let idle = Usage::now(&game)?.since(&rest);
    // From here on nothing counts but the time: the last line is outside the box now, and may be read there.
    let said = words(notes.lock().said.iter().map(|said| &said.text[..]));
    let wrong_voices = wrong_voices(&story, &game.seen(), &notes.lock(), options.auto.is_some());
    ask(2, Request::SetAreas { areas: without_text() })?;
    let moved = Instant::now();
    while moved.elapsed() < COMES_TO_REST || notes.quiet_for() < COMES_TO_REST {
        thread::sleep(Duration::from_millis(100));
    }
    let rest = Usage::now(&game)?;
    thread::sleep(IDLE);
    let empty = Usage::now(&game)?.since(&rest);
    let memory = memory_in_use()?;
    ask(3, Request::Quit)?;
    let _ = life.join();
    if let Some(failed) = replies.try_iter().find_map(failure) {
        return Err(BenchError::Failed(failed));
    }

    let notes = notes.lock();
    let delays = delays(&story, &game.seen(), &notes);
    let [missed, wrong, extra] = compare(&truth(&story), &said);
    Ok(Report {
        engine,
        delay_ms: middle_and_most(&delays),
        delays: delays.len(),
        words: truth(&story).len(),
        missed,
        wrong,
        extra,
        wrong_voices,
        busy,
        idle,
        empty,
        memory,
    })
}

/// A place in the picture where the made-up game never writes.
fn without_text() -> Areas {
    Areas { text: Area::new(0.02, 0.02, 0.9, 0.2).ok(), approved: true, ..Areas::default() }
}

/// The engine that will speak, if everything is there that it needs.
fn check_files(files: &World, options: &Options) -> Result<String, BenchError> {
    for download in files.shop.downloads() {
        if download.essential && !download.here {
            return Err(BenchError::Missing(download.id));
        }
    }
    let engines = files.speech.engines();
    let engine = match &options.engine {
        Some(wanted) => engines.iter().find(|engine| engine.id == *wanted),
        None => engines.iter().find(|engine| engine.needs.is_none()),
    };
    let engine = engine.ok_or_else(|| BenchError::Failed("There is no such engine.".to_owned()))?;
    engine.needs.clone().map_or_else(|| Ok(engine.id.clone()), |needs| Err(BenchError::Missing(needs)))
}

/// What a player would have found out before: who is in it, and where the text is.
fn profile_of(story: &Story) -> Profile {
    Profile {
        title: story.title.clone(),
        programs: vec!["lamp.exe".to_owned()],
        areas: Areas {
            text: Area::new(0.07, 0.70, 0.86, 0.27).ok(),
            name: Area::new(0.09, 0.66, 0.3, 0.06).ok(),
            approved: true,
            ..Areas::default()
        },
        cast: story.cast.iter().map(|name| Character::named(name)).collect(),
        ..Profile::default()
    }
}

/// Plays until the last line has been heard.
fn play_through(game: &MadeUpGame, notes: &Notes, lines: usize, goes_by_itself: bool) {
    let longest = Instant::now() + Duration::from_secs(30) * lines as u32;
    while Instant::now() < longest {
        thread::sleep(Duration::from_millis(20));
        let truth = game.truth();
        let is_quiet = notes.quiet_for() > HEARD && truth.complete;
        let is_last = truth.beat + 1 == lines;
        if is_last {
            game.stop();
            if is_quiet {
                return;
            }
        }
        if is_quiet && !goes_by_itself && notes.has_said(&truth.text, game.line_began()) {
            game.next();
        }
    }
}

/// How much of the processor has been used.
struct Usage {
    at: Instant,
    ours: Duration,
}

impl Usage {
    fn now(game: &MadeUpGame) -> Result<Self, PlatformError> {
        // A real game draws itself.
        Ok(Self { at: Instant::now(), ours: processor_time()?.saturating_sub(game.drawing()) })
    }

    fn since(&self, before: &Self) -> f64 {
        self.ours.saturating_sub(before.ours).div_duration_f64(self.at.duration_since(before.at))
    }
}

/// What has been said and heard.
struct Notes {
    began: Instant,
    inside: Mutex<Inside>,
}

#[derive(Default)]
struct Inside {
    said: Vec<Said>,
    /// When it became loud after a silence.
    onsets: Vec<Duration>,
    last_heard: Duration,
}

struct Said {
    /// When the engine was asked.
    at: Duration,
    text: String,
    voice: String,
}

impl Notes {
    fn lock(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn quiet_for(&self) -> Duration {
        self.began.elapsed().saturating_sub(self.lock().last_heard)
    }

    /// Whether the end of a line has been said since it began. Whoever waits for that in vain, as after a line
    /// of nothing but dots, goes on after a while.
    fn has_said(&self, line: &str, began: Duration) -> bool {
        const PATIENCE: Duration = Duration::from_secs(12);
        const NO_WORDS: Duration = Duration::from_secs(2);

        let last = words([line].into_iter()).pop();
        let patience = if last.is_some() { PATIENCE } else { NO_WORDS };
        let inside = self.lock();
        let since = inside.said.iter().rev().take_while(|said| said.at > began);
        let said = words(since.map(|said| said.text.as_str()));
        last.is_some_and(|last| said.contains(&last)) || self.began.elapsed().saturating_sub(began) > patience
    }

    /// Listens to 10 ms of sound.
    fn listen(&self, sound: &[f32]) {
        /// Shorter silences are pauses between words.
        const SILENCE: Duration = Duration::from_millis(400);

        if sound.iter().all(|sample| sample.abs() < AUDIBLE) {
            return;
        }
        let now = self.began.elapsed();
        let mut inside = self.lock();
        if inside.onsets.is_empty() || now.saturating_sub(inside.last_heard) > SILENCE {
            inside.onsets.push(now);
        }
        inside.last_heard = now;
    }
}

/// The engines, with somebody who writes down what they are asked to say.
struct Overheard {
    inner: Arc<dyn Speech>,
    notes: Arc<Notes>,
}

impl Speech for Overheard {
    fn engines(&self) -> Vec<EngineCard> {
        self.inner.engines()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError> {
        Ok(Box::new(OverheardEngine { inner: self.inner.open(id)?, notes: self.notes.clone() }))
    }
}

struct OverheardEngine {
    inner: Box<dyn Engine>,
    notes: Arc<Notes>,
}

impl Engine for OverheardEngine {
    fn id(&self) -> &'static str {
        self.inner.id()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn voices(&self) -> &[locutura_core::VoiceCard] {
        self.inner.voices()
    }

    fn prepare(&mut self, voice: &str) -> Result<(), SpeechError> {
        self.inner.prepare(voice)
    }

    fn learn(&mut self, words: &[locutura_core::Pronunciation]) {
        self.inner.learn(words);
    }

    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> std::ops::ControlFlow<()>,
    ) -> Result<(), SpeechError> {
        let said =
            Said { at: self.notes.began.elapsed(), text: line.text.to_owned(), voice: line.voice.to_owned() };
        self.notes.lock().said.push(said);
        self.inner.speak(line, sound)
    }
}

struct Ear(Arc<Notes>);

impl Sound for Ear {
    fn open(
        &self,
        _: Option<&str>,
        news: crossbeam_channel::Sender<Sounding>,
    ) -> Result<Box<dyn Output>, AudioError> {
        let notes = self.0.clone();
        Ok(Box::new(Silence::open(news, move |sound| notes.listen(sound))))
    }

    fn devices(&self) -> Result<Vec<String>, AudioError> {
        Ok(Vec::new())
    }
}

fn failure(outgoing: Outgoing) -> Option<String> {
    match outgoing {
        Outgoing::Reply(locutura_protocol::Reply::Failed { failed, .. }) => Some(failed),
        _ => None,
    }
}

/// For every clause that was said into silence: from the picture with its last letter to its first sound.
fn delays(story: &Story, seen: &[Sight], notes: &Inside) -> Vec<Duration> {
    let of = |onset: &Duration| {
        // The piece that is heard was the last to be ordered before that, or the first after the silence.
        let place = notes.said.iter().rposition(|said| said.at <= *onset)?;
        let first =
            (0..=place).rev().take_while(|&at| onset.saturating_sub(notes.said[at].at) < HEARD).last()?;
        let said = &notes.said[first];
        let beat = seen.iter().rfind(|sight| sight.at <= said.at)?.beat;
        let letters = end_of(&said.text, &story.beats[beat].text)?;
        let picture = seen.iter().find(|sight| {
            sight.beat == beat && sight.letters >= letters && onset.saturating_sub(sight.at) < 30 * HEARD
        })?;
        onset.checked_sub(picture.at)
    };
    notes.onsets.iter().filter_map(of).collect()
}

/// How many letters of a line have to be there for a piece at its beginning to be complete. Nothing if the line
/// does not begin like that.
fn end_of(piece: &str, line: &str) -> Option<usize> {
    let letters =
        |text: &str| text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let (piece, whole) = (letters(piece), letters(line));
    if piece.is_empty() || !whole.starts_with(&piece) {
        return None;
    }
    let count = piece.chars().count();
    let (last, _) = line.chars().enumerate().filter(|(_, c)| c.is_alphanumeric()).nth(count - 1)?;
    Some(last + 1)
}

fn middle_and_most(delays: &[Duration]) -> Option<[u32; 2]> {
    let mut sorted: Vec<u32> = delays.iter().map(|delay| delay.as_millis() as u32).collect();
    sorted.sort_unstable();
    let at = |part: usize| sorted.get(sorted.len() * part / 10).copied();
    Some([at(5)?, at(9)?])
}

/// Everything that is to be said, in order.
fn truth(story: &Story) -> Vec<String> {
    let texts = story.beats.iter().flat_map(|beat| {
        std::iter::once(&beat.text).chain(&beat.choices).chain(&beat.sound).map(String::as_str)
    });
    words(texts)
}

/// Words as an ear tells them apart.
fn words<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let plain = |word: &str| word.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    texts
        .flat_map(|text| text.split(|c: char| c.is_whitespace() || "—-…".contains(c)))
        .map(plain)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Lays what was said beside what should have been, with as few differences as possible: missed, wrong, extra.
fn compare(truth: &[String], said: &[String]) -> [usize; 3] {
    // Each place holds the number of differences so far, and of which kinds they are.
    let mut row: Vec<(usize, [usize; 3])> = (0..=said.len()).map(|extra| (extra, [0, 0, extra])).collect();
    for word in truth {
        let mut before = row[0];
        row[0] = (before.0 + 1, [before.1[0] + 1, 0, 0]);
        for place in 1..row.len() {
            let above = row[place];
            let same = said[place - 1] == *word;
            let step = |(count, mut kinds): (usize, [usize; 3]), kind: usize| {
                kinds[kind] += 1;
                (count + 1, kinds)
            };
            let across = if same { before } else { step(before, 1) };
            row[place] = [across, step(above, 0), step(row[place - 1], 2)]
                .into_iter()
                .min_by_key(|(count, _)| *count)
                .unwrap_or(across);
            before = above;
        }
    }
    row.last().map_or([0; 3], |(_, kinds)| *kinds)
}

/// Pieces that somebody else has said than most of the lines with the same name on the plate.
fn wrong_voices(story: &Story, seen: &[Sight], notes: &Inside, is_auto: bool) -> usize {
    if is_auto {
        // A piece may be said when the next line is there already. Nobody knows whose it was.
        return 0;
    }
    let mut by_plate: Vec<(&str, Vec<&str>)> = Vec::new();
    for said in &notes.said {
        let Some(sight) = seen.iter().rfind(|sight| sight.at <= said.at) else { continue };
        let beat = &story.beats[sight.beat];
        if beat.sound.iter().chain(&beat.choices).any(|aside| *aside == said.text) {
            continue;
        }
        let plate = beat.plate.as_deref().unwrap_or("");
        match by_plate.iter_mut().find(|(known, _)| *known == plate) {
            Some((_, voices)) => voices.push(&said.voice),
            None => by_plate.push((plate, vec![&said.voice])),
        }
    }
    let odd = by_plate.iter().map(|(_, voices)| {
        let same = |voice: &&&str| voices.iter().filter(|other| *other == *voice).count();
        voices.len() - voices.iter().max_by_key(same).map_or(0, |usual| same(&usual))
    });
    odd.sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(truth: &str, said: &str) -> [usize; 3] {
        compare(&words([truth].into_iter()), &words([said].into_iter()))
    }

    #[test]
    fn words_are_compared_as_an_ear_does_it() {
        assert_eq!(count("Well... I'm here!", "well… I'm here."), [0, 0, 0]);
        assert_eq!(count("the old mill is gone", "the mill was gone too"), [1, 1, 1]);
        assert_eq!(count("one two three", ""), [3, 0, 0]);
    }

    #[test]
    fn the_end_of_a_piece_is_found_in_its_line() {
        assert_eq!(end_of("Oh no.", "Oh no. No, no, no!"), Some(5));
        assert_eq!(end_of("I'm… delivering", "I'm... delivering it."), Some(17));
        assert_eq!(end_of("delivering it.", "I'm... delivering it."), None);
    }
}
