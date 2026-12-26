//! What is heard when the player goes on, and whether the voice keeps up with a game that does not wait.

mod typist;

use std::time::Duration;

use locutura_core::{Happening, Kind, OnNext, PassageId, Reading, Speaker, Utterance};
use typist::loudspeaker::{Loudspeaker, clause};
use typist::{Eyes, Game, compare, scripts, written};

fn reading(on_next: OnNext) -> Reading {
    Reading { on_next, ..Reading::default() }
}

/// Tells of a clause and what is to be said for it.
fn say(speaker: &mut Loudspeaker, id: u64, text: &str) {
    say_as(speaker, id, text, Kind::Dialogue);
}

fn say_as(speaker: &mut Loudspeaker, id: u64, text: &str, kind: Kind) {
    let ends_sentence = text.ends_with(['.', '!', '?']);
    speaker.pacing.happened(&clause(id, text));
    let passage = PassageId(id);
    speaker.pacing.add(Utterance {
        passage,
        speaker: Speaker::Narrator,
        kind,
        text: text.to_owned(),
        ends_sentence,
    });
}

fn finish(speaker: &mut Loudspeaker, id: u64) {
    speaker.pacing.happened(&Happening::Finished { passage: PassageId(id) });
}

fn leave(speaker: &mut Loudspeaker, id: u64) {
    speaker.pacing.happened(&Happening::Gone { passage: PassageId(id) });
}

fn texts(utterances: &[Utterance]) -> Vec<&str> {
    utterances.iter().map(|utterance| utterance.text.as_str()).collect()
}

const LONG: &str = "The bridge was closed, so I had to walk all the way around the old mill.";

#[test]
fn a_click_stops_the_line_at_once() {
    let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
    say(&mut speaker, 1, LONG);
    say(&mut speaker, 1, "It rained.");
    speaker.run(1500);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "In this weather?");
    speaker.run(3000);
    assert_eq!(texts(&speaker.interrupted), [LONG]);
    assert_eq!(speaker.heard(), "In this weather?");
    assert!(speaker.began[1].0.since(speaker.began[0].0) < Duration::from_millis(1800));
}

#[test]
fn a_sentence_is_finished_but_no_other_is_begun() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishSentence), 1.0);
    say(&mut speaker, 1, "You see,");
    say(&mut speaker, 1, "the bridge was closed.");
    say(&mut speaker, 1, "I had to walk.");
    speaker.run(400);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "In this weather?");
    speaker.run(6000);
    assert_eq!(speaker.heard(), "You see, the bridge was closed. In this weather?");
}

#[test]
fn everything_is_said_if_the_player_wants_that() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
    say(&mut speaker, 1, LONG);
    say(&mut speaker, 1, "It rained.");
    speaker.run(500);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "In this weather?");
    speaker.run(12_000);
    assert_eq!(speaker.heard(), format!("{LONG} It rained. In this weather?"));
}

#[test]
fn the_pace_rises_while_lines_wait_and_falls_back_without_a_jump() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
    for id in 1..=4 {
        say(&mut speaker, id, LONG);
        speaker.run(1500);
        leave(&mut speaker, id);
    }
    speaker.run(40_000);
    assert_eq!(speaker.said.len(), 4);
    let highest = speaker.paces.iter().map(|(_, pace)| *pace).fold(0.0, f32::max);
    assert!(highest > 1.3 && highest <= 1.6, "{highest}");
    // As long as somebody speaks. In silence nobody hears it.
    let steps = speaker.paces.windows(2).filter(|two| two[1].1 > 1.0).map(|two| (two[1].1 - two[0].1).abs());
    assert!(steps.fold(0.0, f32::max) < 0.04, "{:?}", speaker.paces);
    assert!((speaker.pace() - 1.0).abs() < 1e-6);
}

#[test]
fn a_player_who_likes_it_faster_than_the_limit_is_not_slowed_down() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 2.5);
    for id in 1..=3 {
        say(&mut speaker, id, LONG);
        speaker.run(500);
        leave(&mut speaker, id);
    }
    speaker.run(20_000);
    assert!(speaker.paces.iter().all(|(_, pace)| (pace - 2.5).abs() < 1e-6), "{:?}", speaker.paces);
}

#[test]
fn a_change_of_the_pace_is_heard_at_once() {
    let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
    say(&mut speaker, 1, LONG);
    speaker.run(1000);
    speaker.pacing.set_pace(1.5);
    speaker.run(20);
    assert!((speaker.pace() - 1.5).abs() < 1e-6);
}

#[test]
fn if_the_game_is_much_too_fast_whole_passages_are_left_out_and_that_is_said() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
    for id in 1..=30 {
        say(&mut speaker, id, LONG);
        speaker.run(1000);
        leave(&mut speaker, id);
    }
    speaker.run(30_000);
    assert!(speaker.left_out.len() > 5, "{:?}", speaker.left_out);
    assert_eq!(speaker.left_out.len() + speaker.said.len(), 30, "each one is either said or reported");
    assert_eq!(speaker.interrupted.len(), 0, "nothing is cut in the middle");
    assert_eq!(
        speaker.said.last().map(|said| said.passage),
        Some(PassageId(30)),
        "the newest is always said"
    );
}

#[test]
fn next_is_pressed_once_when_the_line_has_been_said() {
    let mut speaker = Loudspeaker::new(Reading { press_next: true, ..Reading::default() }, 1.0);
    say(&mut speaker, 1, "Good morning.");
    speaker.run(3000);
    assert_eq!(speaker.pressed.len(), 0, "the game is still typing");
    finish(&mut speaker, 1);
    speaker.run(5000);
    assert_eq!(speaker.pressed.len(), 1);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "Did you sleep well?");
    finish(&mut speaker, 2);
    let shown = speaker.now;
    speaker.run(5000);
    let (at, passage) = speaker.pressed[1];
    assert_eq!(passage, PassageId(2));
    let length = speaker.said[1].estimated_length() + Duration::from_millis(200 + 600);
    let pause = at.since(shown);
    assert!(
        pause >= length && pause < length + Duration::from_millis(100),
        "{pause:?} instead of {length:?}"
    );
}

#[test]
fn next_is_never_pressed_where_the_player_has_to_choose_or_to_read() {
    let quiet = Reading { press_next: true, narration: false, choices: false, ..Reading::default() };
    for kind in [Kind::Choice, Kind::Narration] {
        let mut speaker = Loudspeaker::new(quiet.clone(), 1.0);
        say_as(&mut speaker, 1, "Go left", kind);
        finish(&mut speaker, 1);
        speaker.run(5000);
        assert_eq!((speaker.said.len(), speaker.pressed.len()), (0, 0), "{kind:?}");
    }
    let mut speaker = Loudspeaker::new(Reading { press_next: true, ..Reading::default() }, 1.0);
    say_as(&mut speaker, 1, "Go left", Kind::Choice);
    finish(&mut speaker, 1);
    speaker.run(5000);
    assert_eq!((speaker.said.len(), speaker.pressed.len()), (1, 0));
}

#[test]
fn a_line_without_words_is_left_after_the_usual_pause() {
    let mut speaker = Loudspeaker::new(Reading { press_next: true, ..Reading::default() }, 1.0);
    // Several people may be silent one after the other.
    for passage in 1..4 {
        speaker.pacing.happened(&clause(passage, "..."));
        finish(&mut speaker, passage);
        speaker.run(500);
        assert_eq!(speaker.pressed.len() as u64, passage - 1, "there is time to look at it");
        speaker.run(500);
        assert_eq!(speaker.pressed.len() as u64, passage);
    }
}

#[test]
fn a_page_that_is_added_is_left_like_any_other() {
    let mut speaker = Loudspeaker::new(Reading { press_next: true, ..Reading::default() }, 1.0);
    for text in ["The town had two clocks.", "Nobody trusted them."] {
        say(&mut speaker, 1, text);
        finish(&mut speaker, 1);
        speaker.run(5000);
    }
    assert_eq!(speaker.pressed.len(), 2);
}

#[test]
fn a_line_is_repeated_from_its_beginning() {
    let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
    say(&mut speaker, 1, "You see,");
    say(&mut speaker, 1, "the bridge was closed.");
    speaker.run(5000);
    speaker.pacing.repeat();
    speaker.run(5000);
    assert_eq!(speaker.heard(), "You see, the bridge was closed. You see, the bridge was closed.");
    speaker.pacing.repeat();
    speaker.run(600);
    speaker.pacing.repeat();
    speaker.run(5000);
    assert_eq!(speaker.said.len(), 6, "a repetition can be repeated");
}

#[test]
fn the_last_line_can_be_repeated_after_the_player_has_gone_on() {
    let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
    say(&mut speaker, 1, LONG);
    speaker.run(1000);
    leave(&mut speaker, 1);
    speaker.run(200);
    speaker.pacing.repeat();
    speaker.run(8000);
    assert_eq!(speaker.heard(), LONG);
    assert!((speaker.pace() - 1.0).abs() < 1e-6, "nobody is late");
}

#[test]
fn skipping_leaves_out_the_rest_of_the_line_even_if_it_is_still_being_typed() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
    say(&mut speaker, 1, LONG);
    speaker.run(1000);
    speaker.pacing.skip();
    speaker.run(100);
    say(&mut speaker, 1, "It rained.");
    finish(&mut speaker, 1);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "In this weather?");
    speaker.run(5000);
    assert_eq!(speaker.heard(), "In this weather?");
}

#[test]
fn a_sound_that_comes_before_its_text_is_said_first_and_goes_with_it() {
    for goes_on in [false, true] {
        let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
        say(&mut speaker, 1, "I see.");
        speaker.run(2000);
        leave(&mut speaker, 1);
        let sound = Utterance {
            passage: PassageId(2),
            speaker: Speaker::Narrator,
            kind: Kind::Sound,
            text: "Crash!".into(),
            ends_sentence: true,
        };
        speaker.pacing.add(sound);
        speaker.pacing.happened(&Happening::Began { passage: PassageId(2), name: None });
        say(&mut speaker, 2, "What was that?");
        if goes_on {
            leave(&mut speaker, 2);
        }
        speaker.run(4000);
        assert_eq!(speaker.heard(), if goes_on { "I see." } else { "I see. Crash! What was that?" });
    }
}

#[test]
fn in_a_pause_nothing_is_said_and_nothing_piles_up() {
    let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
    say(&mut speaker, 1, LONG);
    speaker.run(1000);
    speaker.pacing.pause();
    speaker.paused = true;
    speaker.run(500);
    leave(&mut speaker, 1);
    say(&mut speaker, 2, "In this weather?");
    speaker.run(5000);
    leave(&mut speaker, 2);
    say(&mut speaker, 3, "I see.");
    speaker.run(5000);
    assert_eq!(speaker.said.len(), 0);
    speaker.pacing.resume();
    speaker.paused = false;
    speaker.run(3000);
    assert_eq!(speaker.heard(), "I see.");
}

#[test]
fn pieces_of_a_sentence_are_said_in_one_go_if_nobody_has_to_wait_for_that() {
    let mut speaker = Loudspeaker::new(reading(OnNext::Stop), 1.0);
    say(&mut speaker, 1, "You see, my dear,");
    speaker.run(100);
    say(&mut speaker, 1, "the old mill,");
    say(&mut speaker, 1, "the barn");
    say(&mut speaker, 1, "and the bridge are gone.");
    say(&mut speaker, 1, "All of them.");
    speaker.run(9000);
    assert_eq!(
        texts(&speaker.said),
        ["You see, my dear,", "the old mill, the barn and the bridge are gone.", "All of them."]
    );
}

/// In auto-play a game shows a line for some time, and longer the longer it is.
#[test]
fn no_line_is_missed_in_ordinary_auto_play() {
    for (letters_a_second, base, per_letter) in
        [(30.0, 1500.0, 35.0), (50.0, 1500.0, 50.0), (100.0, 2000.0, 50.0)]
    {
        for (name, pages) in scripts::all() {
            let performance = Game { letters_a_second: Some(letters_a_second), ..Game::default() }
                .perform_for(&pages, |letters| base + per_letter * letters as f64);
            let mut speaker = Loudspeaker::new(reading(OnNext::FinishAll), 1.0);
            speaker.read_aloud(&performance.looks(Eyes::PERFECT, 1));
            let verdict = compare(&written(&pages), &speaker.heard());
            assert!(verdict.is_complete(), "{name} at {letters_a_second}: {verdict:?}");
            assert_eq!((speaker.left_out.len(), speaker.interrupted.len()), (0, 0));
        }
    }
}
