//! The whole chain, from the picture to the ear, in simulated time.

use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use locutura_casting::{Http, Request as Asked, Response};
use locutura_core::{
    Area, Areas, Assistant, AssistantKind, Character, Describe, Look, Moment, OnNext, Picture, Profile,
    Reading, Settings, VoiceCard, VoiceChoice,
};
use locutura_protocol::{Answer, Host, News, Request};
use locutura_speech::{Engine, Line, SpeechError};
use locutura_testkit::{Playthrough, Stage, Story, Style};
use tempfile::TempDir;

use crate::rehearsal::{Humming, Rehearsal, rehearse, rehearse_with};
use crate::runner::Runner;
use crate::world::{AreaFinder, BoxReader, EngineCard, Failure, Places, SceneReader, Sight, Speech, World};

const SHORT: &str = "Cast: Ada, Ben\n\
    The harbour was quiet, and nobody had lit the lamps yet.\n\
    Ada: Good morning. Did you sleep at all?\n\
    Ben: No.\n\
    Ada: Then sit down, before you fall over.\n\
    He sat down.";

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// Where the made-up game has its text box and its name plate.
fn areas() -> Areas {
    Areas {
        text: Area::new(0.07, 0.70, 0.86, 0.27).ok(),
        name: Area::new(0.09, 0.66, 0.3, 0.06).ok(),
        approved: true,
        ..Areas::default()
    }
}

fn reading(on_next: OnNext) -> Settings {
    Settings { reading: Reading { on_next, ..Reading::default() }, ..Settings::default() }
}

fn cast(names: &[&str]) -> Profile {
    Profile { cast: names.iter().map(|name| Character::named(name)).collect(), ..Profile::default() }
}

/// A rehearsal of a story, typed at this speed. With `auto`, the game goes on by itself.
fn stage(
    story: &str,
    letters_per_second: f32,
    auto: Option<Duration>,
    settings: Settings,
) -> (Rehearsal, TempDir) {
    let home = tempfile::tempdir().unwrap();
    let style = Style { letters_per_second, ..Style::default() };
    let stage = Stage::new(Story::parse(story).unwrap(), style, 1280, 720);
    let mut rehearsal = rehearse(Playthrough::new(stage, auto), settings, home.path());
    rehearsal.watch(cast(&["Ada", "Ben"]), Some(areas()));
    (rehearsal, home)
}

/// The voice of somebody, as the profile has it.
fn voice_of(rehearsal: &mut Rehearsal, who: &str) -> String {
    let id = rehearsal.status.profile.clone().unwrap();
    let Some(Ok(Answer::Profile { profile })) = rehearsal.ask(Request::Profile { id }) else {
        panic!("no profile")
    };
    let voices = if who.is_empty() {
        &profile.narrator
    } else {
        &profile.cast.iter().find(|somebody| somebody.name == who).unwrap().voices
    };
    voices.on("humming").unwrap().voice.clone()
}

/// Checks that every line of the story was said once, in order and by the right voice.
fn assert_said(rehearsal: &mut Rehearsal, story: &str) {
    let story = Story::parse(story).unwrap();
    let mut heard = rehearsal.heard.clone().into_iter();
    for beat in &story.beats {
        let voice = voice_of(rehearsal, beat.plate.as_deref().unwrap_or(""));
        let mut said = String::new();
        while said.len() < beat.text.len() {
            let piece = heard.next().unwrap_or_else(|| panic!("missing: {}", beat.text));
            assert_eq!(piece.voice, voice, "who says “{}”?", piece.text);
            assert!(piece.ended.is_some(), "“{}” was cut", piece.text);
            said += if said.is_empty() { "" } else { " " };
            said += &piece.text;
        }
        assert_eq!(said, beat.text);
    }
}

/// Lets the game stand until the text is complete and everything has been said.
fn listen(rehearsal: &mut Rehearsal) {
    let done = |it: &Rehearsal| it.game.truth().complete && it.is_silent() && !it.status.speaking;
    rehearsal.play(ms(700));
    assert!(rehearsal.play_until(ms(20_000), done), "it never ends: {:?}", rehearsal.status);
}

#[test]
fn a_player_who_listens_hears_every_line_once_by_the_right_voice() {
    let (mut rehearsal, _home) = stage(SHORT, 40.0, None, Settings::default());
    for _ in 0..5 {
        listen(&mut rehearsal);
        rehearsal.game.next();
    }
    assert_said(&mut rehearsal, SHORT);
    assert_eq!(rehearsal.status.trouble, "");
}

#[test]
fn auto_play_is_followed_at_every_speed_without_missing_a_line() {
    for (letters_per_second, pause) in [(25.0, 1500), (40.0, 1200), (80.0, 2500), (0.0, 4000)] {
        let settings = reading(OnNext::FinishAll);
        let (mut rehearsal, _home) = stage(SHORT, letters_per_second, Some(ms(pause)), settings);
        let played = rehearsal.play_until(ms(60_000), |it| it.words().ends_with("He sat down."));
        assert!(played, "at {letters_per_second} letters a second: {}", rehearsal.words());
        rehearsal.play(ms(1500));
        assert_said(&mut rehearsal, SHORT);
    }
}

#[test]
fn when_the_player_goes_on_the_voice_falls_silent_and_the_next_line_begins() {
    let (mut rehearsal, _home) = stage(SHORT, 40.0, None, Settings::default());
    assert!(rehearsal.play_until(ms(5000), |it| it.heard.len() == 1));
    rehearsal.play(ms(500));
    rehearsal.game.next(); // completes the text
    rehearsal.play(ms(300));
    assert!(rehearsal.loudness.last().unwrap() > &0.1, "it is still speaking");
    rehearsal.game.next();
    let pressed = rehearsal.loudness.len();
    rehearsal.play(ms(400));
    let silent = rehearsal.loudness[pressed..].iter().position(|&loudness| loudness == 0.0).unwrap();
    // Up to 33 ms until the next look, two looks to be sure, and 35 ms to fade out.
    assert!(silent <= 11, "silent after {silent} hundredths of a second");
    assert!(rehearsal.play_until(ms(3000), |it| it.heard.last().unwrap().text == "Good morning."));
    let cut: Vec<_> = rehearsal.heard.iter().filter(|heard| heard.ended.is_none()).collect();
    assert_eq!(cut.len(), 2, "the first line, and the one that has just begun: {cut:?}");
}

#[test]
fn next_is_pressed_when_a_line_has_been_heard_but_never_for_a_choice() {
    let story =
        "Cast: Ada\nAda: Good morning.\nThe rain had stopped.\n? What now?\n- Go left.\n- Go right.\nNever.";
    let mut settings = Settings::default();
    settings.reading.press_next = true;
    let (mut rehearsal, _home) = stage(story, 40.0, None, settings);
    rehearsal.game.focus(false);
    rehearsal.play(ms(6000));
    assert_eq!(rehearsal.game.presses(), 0, "another window has the keyboard");
    rehearsal.game.focus(true);
    rehearsal.play(ms(25_000));
    assert_eq!(rehearsal.game.presses(), 2);
    assert_eq!(rehearsal.words(), "Good morning. The rain had stopped. What now? Go left. Go right.");
    let pressed = rehearsal.heard[1].began.since(rehearsal.heard[0].ended.unwrap());
    assert!(pressed > ms(600), "there is a pause before it: {pressed:?}");
}

#[test]
fn a_page_of_dots_is_shown_and_left_after_the_pause() {
    let story = "Cast: Ada, Ben\nAda: Where is the key?\nBen: ...\nAda: I thought so.";
    for press_next in [true, false] {
        let mut settings = Settings::default();
        settings.reading.press_next = press_next;
        let (mut rehearsal, _home) = stage(story, 40.0, None, settings);
        rehearsal.game.focus(true);
        let line = |rehearsal: &Rehearsal| {
            rehearsal.status.line.clone().map_or_else(Default::default, |line| (line.who, line.text))
        };
        if !press_next {
            rehearsal.play(ms(6000));
            assert_eq!(line(&rehearsal).1, "Where is the key?");
            rehearsal.game.next();
        }
        assert!(rehearsal.play_until(ms(20_000), |rehearsal| line(rehearsal).1 == "..."));
        assert_eq!(line(&rehearsal).0, "Ben");
        rehearsal.play(ms(10_000));
        if press_next {
            assert!(
                rehearsal.words().starts_with("Where is the key? I thought so."),
                "{}",
                rehearsal.words()
            );
        } else {
            assert_eq!(rehearsal.words(), "Where is the key?");
            assert_eq!(line(&rehearsal).1, "...", "the player turns the pages");
            assert_eq!(rehearsal.game.presses(), 0);
        }
    }
}

#[test]
fn a_sound_is_read_between_the_lines_and_not_over_them() {
    let story = "Cast: Ada\n! CRASH\nAda: What was that?\nSilence.";
    let (mut rehearsal, _home) = stage(story, 40.0, None, Settings::default());
    listen(&mut rehearsal);
    assert_eq!(rehearsal.words(), "What was that? CRASH");
    let narrator = voice_of(&mut rehearsal, "");
    assert_eq!(rehearsal.heard[1].voice, narrator);
    assert!(rehearsal.heard[1].began > rehearsal.heard[0].ended.unwrap());
}

#[test]
fn somebody_new_gets_a_voice_and_keeps_it_across_a_restart() {
    let story = "Cast: Zoe\nZoe: Who are you?";
    let (mut rehearsal, home) = stage(story, 40.0, None, Settings::default());
    listen(&mut rehearsal);
    let voice = voice_of(&mut rehearsal, "Zoe");
    assert_eq!(rehearsal.heard[0].voice, voice);
    assert!(rehearsal.news.iter().any(|news| matches!(news, News::Profile { .. })));
    let saved = std::fs::read_dir(home.path().join("profiles")).unwrap().next().unwrap().unwrap().path();
    assert!(std::fs::read_to_string(saved).unwrap().contains("Zoe"));

    let stage = Stage::new(Story::parse(story).unwrap(), Style::default(), 1280, 720);
    let mut again = rehearse(Playthrough::new(stage, None), Settings::default(), home.path());
    again.ask(Request::Watch { target: 7, profile: None });
    listen(&mut again);
    assert_eq!(again.heard[0].voice, voice);
}

#[test]
fn without_anybody_telling_the_text_box_is_found_and_the_name_plate_later() {
    let home = tempfile::tempdir().unwrap();
    let stage = Stage::new(Story::parse(SHORT).unwrap(), Style::default(), 1280, 720);
    let mut rehearsal = rehearse(Playthrough::new(stage, None), Settings::default(), home.path());
    rehearsal.ask(Request::Watch { target: 7, profile: None }).unwrap().unwrap();
    assert!(!rehearsal.status.has_text_box);
    listen(&mut rehearsal);
    assert!(rehearsal.status.has_text_box);
    assert!(rehearsal.words().contains("The harbour was quiet"));
    rehearsal.game.next();
    // On the first page nobody spoke, so there was no name plate to be found. It is found on this one, too
    // late for its own line, but from then on everybody has a voice of their own.
    listen(&mut rehearsal);
    rehearsal.play(ms(6000));
    rehearsal.game.next();
    listen(&mut rehearsal);
    assert_eq!(rehearsal.status.line.as_ref().unwrap().who, "Ben");
    assert_eq!(rehearsal.words().matches("Good morning").count(), 1, "nothing is said twice");
}

#[test]
fn pause_repeat_and_skip_do_what_they_say() {
    let (mut rehearsal, _home) = stage(SHORT, 0.0, None, Settings::default());
    assert!(rehearsal.play_until(ms(3000), |it| it.status.speaking));
    rehearsal.play(ms(500));
    rehearsal.ask(Request::Pause);
    rehearsal.play(ms(200));
    let before = rehearsal.loudness.len();
    rehearsal.play(ms(8000));
    assert!(rehearsal.loudness[before..].iter().all(|&loudness| loudness == 0.0));
    assert!(rehearsal.status.paused && !rehearsal.status.speaking);
    rehearsal.ask(Request::Resume);
    listen(&mut rehearsal);
    assert_eq!(
        rehearsal.words(),
        "The harbour was quiet, and nobody had lit the lamps yet.",
        "nothing is lost"
    );

    rehearsal.ask(Request::Repeat);
    listen(&mut rehearsal);
    assert_eq!(rehearsal.words().matches("lit the lamps").count(), 2);
    assert_eq!(rehearsal.status.line.as_ref().unwrap().text.matches("lamps").count(), 1, "it is one line");

    rehearsal.ask(Request::Repeat);
    rehearsal.play(ms(500));
    rehearsal.ask(Request::Skip);
    rehearsal.play(ms(100));
    assert!(rehearsal.play_until(ms(900), Rehearsal::is_silent));
}

#[test]
fn a_loudspeaker_that_is_unplugged_costs_no_words() {
    let (mut rehearsal, _home) = stage(SHORT, 0.0, None, Settings::default());
    assert!(rehearsal.play_until(ms(3000), |it| it.status.speaking));
    rehearsal.play(ms(300));
    rehearsal.plug(false);
    rehearsal.play(ms(3000));
    assert!(rehearsal.status.trouble.contains("No loudspeaker"));
    rehearsal.plug(true);
    let words = rehearsal.heard.len();
    listen(&mut rehearsal);
    let again: Vec<_> = rehearsal.heard[words..].iter().map(|heard| heard.text.as_str()).collect();
    assert_eq!(again.join(" "), "The harbour was quiet, and nobody had lit the lamps yet.");
    assert_eq!(rehearsal.status.trouble, "");
}

#[test]
fn a_window_can_be_minimised_and_closed() {
    let (mut rehearsal, _home) = stage(SHORT, 40.0, None, Settings::default());
    rehearsal.play(ms(1500));
    rehearsal.game.hide(true);
    rehearsal.play(ms(1500));
    assert!(rehearsal.status.trouble.contains("minimised"), "{:?}", rehearsal.status);
    rehearsal.game.hide(false);
    listen(&mut rehearsal);
    assert_eq!(rehearsal.status.trouble, "");
    assert_eq!(rehearsal.words(), "The harbour was quiet, and nobody had lit the lamps yet.");
    rehearsal.game.close();
    rehearsal.play(ms(1500));
    assert_eq!(rehearsal.status.target, None);
    assert!(matches!(rehearsal.ask(Request::FindAreas), Some(Err(_))));
}

#[test]
fn the_pace_counts_at_once() {
    let (mut rehearsal, _home) = stage(SHORT, 0.0, None, Settings::default());
    let mut time = |pace: f32| {
        rehearsal.ask(Request::SetPace { pace }).unwrap().unwrap();
        let heard = rehearsal.heard.len();
        rehearsal.ask(Request::Repeat);
        listen(&mut rehearsal);
        let last = rehearsal.heard.last().unwrap();
        last.ended.unwrap().since(rehearsal.heard[heard].began).as_secs_f32()
    };
    time(1.0);
    let (usual, fast) = (time(1.0), time(2.0));
    assert!((usual / fast - 2.0).abs() < 0.1, "{usual} s and {fast} s");
    assert!(matches!(rehearsal.ask(Request::SetPace { pace: 9.0 }), Some(Err(_))));
}

#[test]
fn names_are_said_if_the_player_wants_that() {
    let mut settings = Settings::default();
    settings.reading.names = true;
    let (mut rehearsal, _home) = stage("Cast: Ada\nAda: Good morning.", 40.0, None, settings);
    listen(&mut rehearsal);
    assert_eq!(rehearsal.words(), "Ada Good morning.");
    assert_ne!(rehearsal.heard[0].voice, rehearsal.heard[1].voice);
}

#[test]
fn the_player_waits_for_less_than_a_quarter_of_a_second() {
    let (mut rehearsal, _home) = stage(SHORT, 40.0, None, Settings::default());
    for _ in 0..5 {
        listen(&mut rehearsal);
        rehearsal.game.next();
    }
    // The hum costs no time, so this is what looking, being sure and the loudspeaker take.
    let delay = rehearsal.status.delay_ms.unwrap();
    assert!((20..150).contains(&delay), "{delay} ms");
}

#[test]
fn when_nothing_moves_nothing_happens() {
    let story = "Cast: Ada\nAda: Good morning.";
    let (mut rehearsal, _home) = stage(story, 40.0, None, Settings::default());
    listen(&mut rehearsal);
    rehearsal.play(ms(20_000));
    let (looks, wakes) = rehearsal.work_in(ms(60_000));
    assert!(looks <= 610, "{looks} looks in a minute");
    assert!(wakes <= 20, "the desk was woken {wakes} times in a minute");
    assert!(!rehearsal.is_awake(), "the sound card rests");
}

/// An assistant that sees the same in every picture.
struct SeesHarbour;

impl Http for SeesHarbour {
    fn send(&self, _: &Asked) -> Result<Response, String> {
        let body = br#"{"message": {"content": "A quiet harbour at dusk."}}"#.to_vec();
        Ok(Response { status: 200, body, ..Response::default() })
    }
}

#[test]
fn every_new_scene_is_described_if_the_player_wants_that_and_never_over_a_line() {
    let story = "[harbour]\nThe harbour was quiet.\nNobody came.\n[workshop]\nThe workshop was not.";
    let mut settings = Settings::default();
    settings.scene.describe = Describe::OnChange;
    settings.assistant.kind = AssistantKind::Ollama;
    settings.assistant.model = "sees".into();
    let home = tempfile::tempdir().unwrap();
    let stage = Stage::new(Story::parse(story).unwrap(), Style::default(), 1280, 720);
    let play = Playthrough::new(stage, None);
    let mut rehearsal =
        rehearse_with(play, settings, home.path(), |world| World { web: Arc::new(SeesHarbour), ..world });
    rehearsal.watch(Profile::default(), Some(areas()));
    for _ in 0..3 {
        listen(&mut rehearsal);
        // Not more often than every twenty seconds, however quickly somebody walks through the scenes.
        rehearsal.play(ms(21_000));
        rehearsal.game.next();
    }
    // The first scene stands there before a letter is typed.
    assert_eq!(
        rehearsal.words(),
        "A quiet harbour at dusk. The harbour was quiet. Nobody came. The workshop was not. A quiet harbour at dusk."
    );
    rehearsal.ask(Request::Leave);
    assert!(matches!(rehearsal.ask(Request::Describe), Some(Err(_))), "there is nothing to describe");
}

#[test]
fn a_window_with_a_strange_title_is_read_like_any_other() {
    let home = tempfile::tempdir().unwrap();
    let stage = Stage::new(Story::parse("Yes.").unwrap(), Style::default(), 640, 360);
    let mut rehearsal = rehearse(Playthrough::new(stage, None), Settings::default(), home.path());
    rehearsal.game.rename(&format!("Harbour \u{200b}Edge\u{1b}[2J {}", "very long ".repeat(60)));
    let Some(Ok(Answer::Targets { targets })) = rehearsal.ask(Request::Targets) else { panic!("no windows") };
    assert!(targets[0].title.starts_with("Harbour Edge [2J very long"), "{}", targets[0].title);
    rehearsal.ask(Request::Watch { target: 7, profile: None }).unwrap().unwrap();
    assert!(rehearsal.status.profile.is_some());
}

#[test]
fn voices_of_every_engine_can_be_kept_in_a_profile() {
    let home = tempfile::tempdir().unwrap();
    let profiles = locutura_casting::Profiles::in_folder(home.path().to_owned());
    for engine in locutura_speech::catalogue() {
        for card in &engine.voices {
            let mut profile = Profile { title: "Harbour".into(), ..Profile::default() };
            let (engine, voice) = (engine.id.to_owned(), card.id.clone());
            profile.narrator.give(VoiceChoice {
                engine,
                voice,
                shift: 0.0,
                pace: 1.0,
                chosen_by_player: true,
            });
            profiles.save(&mut profile).unwrap();
        }
    }
}

/// An engine that comes down at a certain word, and only there.
struct Fragile;

struct FragileEngine(Box<dyn Engine>);

impl Speech for Fragile {
    fn engines(&self) -> Vec<EngineCard> {
        Humming.engines()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError> {
        Ok(Box::new(FragileEngine(Humming.open(id)?)))
    }
}

impl Engine for FragileEngine {
    fn id(&self) -> &'static str {
        self.0.id()
    }

    fn sample_rate(&self) -> u32 {
        self.0.sample_rate()
    }

    fn voices(&self) -> &[VoiceCard] {
        self.0.voices()
    }

    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Result<(), SpeechError> {
        assert!(!line.text.contains("Sss"), "a hiss");
        self.0.speak(line, sound)
    }
}

#[test]
fn a_line_that_brings_the_voice_down_does_not_silence_the_next_one() {
    let home = tempfile::tempdir().unwrap();
    let stage = Stage::new(Story::parse("Sss...\nIt was a snake.").unwrap(), Style::default(), 1280, 720);
    let play = Playthrough::new(stage, None);
    let settings = Settings::default();
    let mut rehearsal =
        rehearse_with(play, settings, home.path(), |world| World { speech: Arc::new(Fragile), ..world });
    rehearsal.watch(Profile::default(), Some(areas()));
    rehearsal.play(ms(3000));
    assert!(rehearsal.status.trouble.contains("stumbled"), "{:?}", rehearsal.status.trouble);
    assert!(!rehearsal.status.speaking, "nobody waits for a line that will never be said");
    rehearsal.game.next();
    listen(&mut rehearsal);
    assert_eq!(rehearsal.words(), "It was a snake.");
    assert_eq!(rehearsal.status.trouble, "", "what is over is over");
}

/// Somebody who reads and comes down when they have read so many looks.
struct ClumsyEyes(Arc<dyn Sight>, AtomicU32, AtomicU32);

struct ClumsyReader(Box<dyn BoxReader>, u32);

impl Sight for ClumsyEyes {
    fn box_reader(&self, light: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        // The first reader fails, the second one is fine.
        let looks = if self.1.fetch_add(1, Relaxed) == 0 { 5 } else { u32::MAX };
        Ok(self
            .0
            .box_reader(light)?
            .map(|reader| Box::new(ClumsyReader(reader, looks)) as Box<dyn BoxReader>))
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        self.0.area_finder()
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        assert!(self.2.fetch_add(1, Relaxed) > 0, "the first one fails");
        self.0.scene_reader()
    }
}

impl BoxReader for ClumsyReader {
    fn look(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<Option<Look>, Failure> {
        self.1 = self.1.checked_sub(1).unwrap_or_else(|| panic!("clumsy"));
        self.0.look(text, name, at)
    }

    fn due(&self) -> Option<Moment> {
        self.0.due()
    }

    fn trouble(&self) -> Option<String> {
        self.0.trouble()
    }

    fn wider(&self, now: Area) -> Option<Area> {
        self.0.wider(now)
    }
}

#[test]
fn eyes_that_fail_are_opened_again_and_so_is_the_second_pass() {
    let mut settings = Settings::default();
    settings.reading.press_next = true;
    let home = tempfile::tempdir().unwrap();
    let story = "The harbour was quiet tonight, and nobody had lit the lamps.\nNobody came.\nNobody left.";
    let stage = Stage::new(Story::parse(story).unwrap(), Style::default(), 1280, 720);
    let play = Playthrough::new(stage, None);
    let mut rehearsal = rehearse_with(play, settings, home.path(), |world| {
        let sight = Arc::new(ClumsyEyes(world.sight.clone(), AtomicU32::new(0), AtomicU32::new(0)));
        World { sight, ..world }
    });
    rehearsal.watch(Profile::default(), Some(areas()));
    assert!(rehearsal.play_until(ms(3000), |it| it.status.trouble.contains("reading has stumbled")));
    assert!(
        rehearsal.play_until(ms(30_000), |it| it.words().ends_with("Nobody left.")),
        "{}",
        rehearsal.words()
    );
}

#[test]
fn a_clerk_who_fails_at_one_file_saves_the_next() {
    let clerk = Runner::clerk();
    let (done, saved) = crossbeam_channel::bounded(1);
    clerk.run(|| panic!("a file that cannot be"));
    clerk.run(move || done.send(()).unwrap());
    assert_eq!(saved.recv_timeout(ms(5000)), Ok(()));
}

#[test]
fn next_is_not_pressed_into_a_choice_of_which_the_player_does_not_want_to_hear() {
    let mut settings = Settings::default();
    settings.reading.press_next = true;
    settings.scene.words = false;
    settings.reading.choices = false;
    let story = "Cast: Ada\nAda: Good morning.\nWhat now?\n- Go left.\n- Go right.\nNever.";
    let (mut rehearsal, _home) = stage(story, 40.0, None, settings);
    rehearsal.play(ms(25_000));
    assert_eq!(rehearsal.game.presses(), 1);
    assert_eq!(rehearsal.words(), "Good morning. What now?");
}

#[test]
fn a_window_that_is_closed_before_its_text_box_is_known_is_left() {
    for has_files in [true, false] {
        let home = tempfile::tempdir().unwrap();
        let stage = Stage::new(Story::parse("Yes.").unwrap(), Style::default(), 640, 360);
        let play = Playthrough::new(stage, None);
        let mut rehearsal = rehearse_with(play, Settings::default(), home.path(), |world| {
            let sight: Arc<dyn Sight> = if has_files { Arc::new(NoBox) } else { Arc::new(NoFiles) };
            World { sight, ..world }
        });
        rehearsal.watch(Profile::default(), (!has_files).then(areas));
        rehearsal.play(ms(5000));
        assert!(rehearsal.status.target.is_some());
        rehearsal.game.close();
        rehearsal.play(ms(2000));
        assert_eq!(rehearsal.status.target, None, "with files: {has_files}");
    }
}

/// Sight without its files.
struct NoFiles;

impl Sight for NoFiles {
    fn box_reader(&self, _: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        Ok(None)
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        Ok(None)
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        Ok(None)
    }
}

/// Sight that finds no text box, as on a title screen.
struct NoBox;

impl Sight for NoBox {
    fn box_reader(&self, _: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        Ok(None)
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        Ok(Some(Box::new(Self)))
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        Ok(None)
    }
}

impl AreaFinder for NoBox {
    fn find(&mut self, _: &Picture, _: Option<&Areas>) -> Result<Option<Places>, Failure> {
        Ok(None)
    }
}

#[test]
fn going_back_to_a_text_box_reads_what_stands_in_it() {
    // Without a mark that blinks, so that really nothing is drawn.
    let style = Style { letters_per_second: 0.0, marker: false, ..Style::default() };
    let story =
        Story::parse("The harbour was quiet, and nobody had lit the lamps yet.\nNobody came.").unwrap();
    let home = tempfile::tempdir().unwrap();
    let play = Playthrough::new(Stage::new(story, style, 1280, 720), None);
    let mut rehearsal = rehearse(play, Settings::default(), home.path());
    rehearsal.watch(Profile::default(), Some(areas()));
    // It has begun to speak, and is not at the end.
    rehearsal.play(ms(600));
    let elsewhere = Areas { text: Area::new(0.0, 0.0, 0.5, 0.3).ok(), approved: true, ..Areas::default() };
    rehearsal.ask(Request::SetAreas { areas: elsewhere }).unwrap().unwrap();
    listen(&mut rehearsal);
    let before = rehearsal.words().matches("quiet").count();
    // The camera knows this place, and the game has not drawn since.
    rehearsal.ask(Request::SetAreas { areas: areas() }).unwrap().unwrap();
    listen(&mut rehearsal);
    assert_eq!(rehearsal.words().matches("quiet").count(), before + 1);
}

#[test]
fn whoever_asks_whom_the_reader_contacts_hears_of_the_assistant() {
    let home = tempfile::tempdir().unwrap();
    let hosts = |kind: AssistantKind, address: &str| {
        let assistant = Assistant { kind, address: address.into(), model: "sees".into() };
        let settings = Settings { assistant, ..Settings::default() };
        let mut rehearsal = rehearse(
            Playthrough::new(Stage::new(Story::parse(SHORT).unwrap(), Style::default(), 640, 360), None),
            settings,
            home.path(),
        );
        let Some(Ok(Answer::Hosts { hosts })) = rehearsal.ask(Request::Hosts) else { panic!("no hosts") };
        hosts
    };
    let names = |hosts: &[Host]| hosts.iter().map(|host| host.name.clone()).collect::<Vec<_>>();
    let without = hosts(AssistantKind::None, "http://localhost:11434");
    assert_eq!(names(&without), ["api.vndb.org", "store.steampowered.com"]);
    let with = hosts(AssistantKind::Compatible, "http://models.example/v1");
    assert_eq!(names(&with)[2], "http://models.example/v1");
    assert!(with[2].purpose.contains("a picture of the game"), "{}", with[2].purpose);
    assert!(with[2].purpose.contains("not encrypted"), "{}", with[2].purpose);
    assert!(!hosts(AssistantKind::Ollama, "http://localhost:11434")[2].purpose.contains("not encrypted"));
}

#[test]
fn whoever_does_not_want_words_from_the_picture_still_hears_what_there_is_to_choose() {
    let mut settings = Settings::default();
    settings.scene.words = false;
    let story = "The harbour was quiet.\n! CRASH\nWhat now?\n- Go left.\n- Go right.";
    let (mut rehearsal, _home) = stage(story, 40.0, None, settings);
    listen(&mut rehearsal);
    rehearsal.game.next();
    listen(&mut rehearsal);
    rehearsal.play(ms(6000));
    assert_eq!(rehearsal.words(), "The harbour was quiet. What now? Go left. Go right.");
}

#[test]
fn nobody_wakes_for_what_nobody_wants_to_know() {
    // Every combination of settings that says who looks at what.
    for (words, choices, press_next) in
        [(false, true, false), (false, false, false), (true, false, false), (false, false, true)]
    {
        let mut settings = Settings::default();
        (settings.scene.words, settings.reading.choices) = (words, choices);
        settings.reading.press_next = press_next;
        let (mut rehearsal, _home) = stage("The harbour was quiet.", 40.0, None, settings);
        listen(&mut rehearsal);
        rehearsal.game.focus(false);
        rehearsal.play(ms(20_000));
        let (looks, wakes) = rehearsal.work_in(ms(20_000));
        let what = format!("words {words}, choices {choices}, next {press_next}");
        assert!(looks <= 210, "{what}: {looks} looks in 20 s");
        // Whoever presses "next" tries again every second until the game has the keyboard.
        assert!(wakes <= if press_next { 60 } else { 10 }, "{what}: woken {wakes} times in 20 s");
    }
}

/// Finds the box in a slightly different place every time, as real eyes do.
struct WaveringEyes(Arc<dyn Sight>, Arc<AtomicU32>);

struct WaveringFinder(Box<dyn AreaFinder>, Arc<AtomicU32>);

impl Sight for WaveringEyes {
    fn box_reader(&self, light: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        self.0.box_reader(light)
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        let finder = self.0.area_finder()?;
        Ok(finder.map(|finder| Box::new(WaveringFinder(finder, self.1.clone())) as Box<dyn AreaFinder>))
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        self.0.scene_reader()
    }
}

impl AreaFinder for WaveringFinder {
    fn find(&mut self, picture: &Picture, _: Option<&Areas>) -> Result<Option<Places>, Failure> {
        // Two are the same, and so they count.
        let much = 0.03 * (self.1.fetch_add(1, Relaxed) / 2 % 4) as f32;
        let found = self.0.find(picture, None)?;
        Ok(found.map(|places| {
            let text = places.areas.text.and_then(|text| {
                Area::new(text.left() + much, text.top(), text.width() - much, text.height()).ok()
            });
            Places { areas: Areas { text, ..places.areas }, ..places }
        }))
    }
}

/// What is said of a story, without the names.
fn words_of(story: &str) -> String {
    let lines =
        story.lines().skip(1).map(|line| line.trim().split_once(": ").map_or(line.trim(), |(_, said)| said));
    lines.collect::<Vec<_>>().join(" ")
}

const LONGER: &str = "Cast: Ada, Ben\n\
    The harbour was quiet, and nobody had lit the lamps yet.\n\
    Nobody had thought of it.\n\
    Ada: Good morning. Did you sleep at all?\n\
    Ben: Not for a minute, no.\n\
    Ada: Then sit down, before you fall over.\n\
    He sat down at last.\n\
    Ada: That is much better.";

#[test]
fn while_the_text_box_is_being_found_every_line_is_said_once() {
    let home = tempfile::tempdir().unwrap();
    let finds = Arc::new(AtomicU32::new(0));
    let begin = |story: &str| {
        let stage = Stage::new(Story::parse(story).unwrap(), Style::default(), 1280, 720);
        let finds = finds.clone();
        rehearse_with(Playthrough::new(stage, None), Settings::default(), home.path(), |world| {
            let sight = Arc::new(WaveringEyes(world.sight.clone(), finds));
            World { sight, ..world }
        })
    };
    let mut rehearsal = begin(LONGER);
    rehearsal.ask(Request::Watch { target: 7, profile: None }).unwrap().unwrap();
    for _ in 0..7 {
        rehearsal.play(ms(3000));
        listen(&mut rehearsal);
        rehearsal.game.next();
    }
    // Who speaks is only known once a page with a name has been seen.
    assert_eq!(rehearsal.words(), words_of(LONGER));
    let id = rehearsal.status.profile.clone().unwrap();
    let Some(Ok(Answer::Profile { profile })) = rehearsal.ask(Request::Profile { id }) else {
        panic!("no profile")
    };
    assert!(profile.areas.proven && !profile.areas.approved, "{:?}", profile.areas);
    assert!(profile.areas.name.is_some());

    // The next time nobody has to search.
    drop(rehearsal);
    let before = finds.load(Relaxed);
    let mut again = begin(LONGER);
    again.ask(Request::Watch { target: 7, profile: None }).unwrap().unwrap();
    for _ in 0..7 {
        again.play(ms(1500));
        listen(&mut again);
        again.game.next();
    }
    assert_said(&mut again, LONGER);
    assert_eq!(again.words(), words_of(LONGER));
    assert_eq!(finds.load(Relaxed), before);
}

#[test]
fn a_line_that_was_heard_is_not_said_again_after_a_menu_or_in_another_size() {
    let (mut rehearsal, _home) = stage(SHORT, 40.0, None, Settings::default());
    for line in 0..5 {
        listen(&mut rehearsal);
        match line {
            0 => {
                rehearsal.game.cover(true);
                rehearsal.play(ms(3000));
                rehearsal.game.cover(false);
            }
            1 => rehearsal.game.resize(1600, 900),
            2 => {
                let areas = Areas { text: Area::new(0.06, 0.7, 0.88, 0.28).ok(), ..areas() };
                rehearsal.ask(Request::SetAreas { areas }).unwrap().unwrap();
            }
            _ => {}
        }
        rehearsal.play(ms(1500));
        listen(&mut rehearsal);
        rehearsal.game.next();
    }
    assert_said(&mut rehearsal, SHORT);
}

#[test]
fn whoever_was_seen_once_is_not_remembered_if_that_may_have_been_no_name() {
    let story = "Cast: Ada, Voice from the radio\nAda: Good morning.\nVoice from the radio: Good evening.\n\
        Ada: Who is that?\nVoice from the radio: Nobody.";
    let home = tempfile::tempdir().unwrap();
    let stage = Stage::new(Story::parse(story).unwrap(), Style::default(), 1280, 720);
    let mut rehearsal = rehearse(Playthrough::new(stage, None), Settings::default(), home.path());
    rehearsal.watch(Profile::default(), Some(areas()));
    let mut known = Vec::new();
    for _ in 0..4 {
        listen(&mut rehearsal);
        let id = rehearsal.status.profile.clone().unwrap();
        let Some(Ok(Answer::Profile { profile })) = rehearsal.ask(Request::Profile { id }) else {
            panic!("no profile")
        };
        known.push(profile.cast.len());
        rehearsal.game.next();
    }
    assert_eq!(known, [1, 1, 1, 2]);
    let voices: Vec<_> = rehearsal.heard.iter().map(|heard| heard.voice.clone()).collect();
    assert_eq!(voices[1], voices[3], "but they have had their voice from the beginning");
}

/// Says where the text is, whatever the picture shows, and remembers how large the pictures were that were
/// read.
struct PagingEyes {
    inner: Arc<dyn Sight>,
    /// 0 for nothing better, 1 for a page, 2 for the box.
    now: Arc<AtomicU32>,
    height: Arc<AtomicU32>,
}

struct PagingFinder(Arc<AtomicU32>);

struct PagingReader(Box<dyn BoxReader>, Arc<AtomicU32>);

impl Sight for PagingEyes {
    fn box_reader(&self, light: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        let reader = self.inner.box_reader(light)?;
        Ok(reader.map(|reader| Box::new(PagingReader(reader, self.height.clone())) as Box<dyn BoxReader>))
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        Ok(Some(Box::new(PagingFinder(self.now.clone()))))
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        self.inner.scene_reader()
    }
}

impl AreaFinder for PagingFinder {
    fn find(&mut self, _: &Picture, _: Option<&Areas>) -> Result<Option<Places>, Failure> {
        let page = Areas { text: Some(Area::WHOLE), ..Areas::default() };
        let found = match self.0.load(Relaxed) {
            0 => return Ok(None),
            1 => Places { areas: page, sure: 0.9, is_page: true },
            _ => Places { areas: Areas { approved: false, ..areas() }, sure: 0.9, is_page: false },
        };
        Ok(Some(found))
    }
}

impl BoxReader for PagingReader {
    fn look(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<Option<Look>, Failure> {
        self.1.store(text.height(), Relaxed);
        self.0.look(text, name, at)
    }

    fn due(&self) -> Option<Moment> {
        self.0.due()
    }

    fn trouble(&self) -> Option<String> {
        self.0.trouble()
    }

    fn wider(&self, text: Area) -> Option<Area> {
        self.0.wider(text)
    }
}

#[test]
fn a_page_of_text_is_read_while_it_is_there_and_then_the_box_again() {
    let (now, height) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let home = tempfile::tempdir().unwrap();
    let play = Playthrough::new(Stage::new(Story::parse(LONGER).unwrap(), Style::default(), 1280, 720), None);
    let mut rehearsal = rehearse_with(play, Settings::default(), home.path(), |world| {
        let sight = PagingEyes { inner: world.sight.clone(), now: now.clone(), height: height.clone() };
        World { sight: Arc::new(sight), ..world }
    });
    rehearsal.watch(Profile::default(), Some(areas()));
    let mut heights = Vec::new();
    for line in 0..5 {
        rehearsal.play(ms(3000));
        listen(&mut rehearsal);
        heights.push(height.load(Relaxed));
        match line {
            0 => {
                // The box goes, and a page takes its place.
                rehearsal.game.cover(true);
                now.store(1, Relaxed);
                rehearsal.play(ms(5000));
                rehearsal.game.next();
                rehearsal.game.cover(false);
                continue;
            }
            2 => now.store(2, Relaxed),
            _ => {}
        }
        rehearsal.game.next();
    }
    let box_height = heights[0];
    assert_eq!(
        heights,
        [box_height, 720, 720, 720, box_height],
        "the box is used again from the next line on"
    );
    let five: String = LONGER.lines().take(6).collect::<Vec<_>>().join("\n");
    assert_eq!(rehearsal.words(), words_of(&five));
    let id = rehearsal.status.profile.clone().unwrap();
    let Some(Ok(Answer::Profile { profile })) = rehearsal.ask(Request::Profile { id }) else {
        panic!("no profile")
    };
    assert_eq!(profile.areas, areas(), "a page is not remembered");
}

#[test]
fn a_choice_without_a_question_is_read() {
    let story = "The harbour was quiet.\nWhat now?\n- Go left.\n- Go right.";
    let (mut rehearsal, _home) = stage(story, 40.0, None, Settings::default());
    rehearsal.play(ms(1500));
    listen(&mut rehearsal);
    rehearsal.game.next();
    // The question goes at once, and only the options stay.
    rehearsal.game.blank(true);
    rehearsal.play(ms(6000));
    assert_eq!(rehearsal.words(), "The harbour was quiet. Go left. Go right.");
}
