//! The engines themselves. `LOCUTURA_ONNXRUNTIME` says where the library is, `LOCUTURA_MODELS` where the files of
//! Phonon are.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::{env, ops::ControlFlow, path::PathBuf};

use locutura_core::Pronunciation;
use locutura_onnx::Runtime;
use locutura_speech::{Engine, Line, SpeechError, catalogue, open};

fn engine(id: &str) -> Box<dyn Engine> {
    let path = |name: &str| PathBuf::from(env::var_os(name).unwrap_or_default());
    let runtime = Runtime::open(&path("LOCUTURA_ONNXRUNTIME")).unwrap();
    open(id, Some(&runtime), &path("LOCUTURA_MODELS")).unwrap()
}

fn line<'a>(text: &'a str, voice: &'a str) -> Line<'a> {
    Line { text, voice, pace: 1.0, ends_sentence: true }
}

/// The sound of a line, in the pieces in which it came.
fn pieces(engine: &mut dyn Engine, text: &str, voice: &str) -> Vec<Vec<f32>> {
    let mut pieces = Vec::new();
    let mut take = |sound: &[f32]| {
        pieces.push(sound.to_vec());
        ControlFlow::Continue(())
    };
    engine.speak(&line(text, voice), &mut take).unwrap();
    pieces
}

fn seconds(engine: &mut dyn Engine, text: &str, voice: &str) -> f32 {
    pieces(engine, text, voice).concat().len() as f32 / engine.sample_rate() as f32
}

/// What any engine of ours has to do.
fn keeps_the_contract(id: &str) {
    let mut engine = engine(id);
    let engine = engine.as_mut();
    let voices: Vec<String> = engine.voices().iter().map(|card| card.id.clone()).collect();
    let voice = voices[0].as_str();
    assert_eq!(engine.id(), id);
    assert!(voices.iter().all(|voice| !voice.contains(['/', '\\'])), "a profile takes no paths: {voices:?}");
    engine.prepare(voice).unwrap();

    let text = "I keep thinking about that summer, and about the promise we made.";
    let sound = pieces(engine, text, voice);
    assert!(sound.len() > 2, "the sound comes in pieces, the first as soon as it is there");
    let whole = sound.concat();
    let length = whole.len() as f32 / engine.sample_rate() as f32;
    assert!((2.0..7.0).contains(&length), "{length} seconds");
    assert!(whole.iter().all(|sample| sample.abs() < 1.0));
    let loud = |samples: &[f32]| samples.iter().any(|sample| sample.abs() > 0.01);
    let tenth = engine.sample_rate() as usize / 10;
    assert!(loud(&whole[..tenth]) && loud(&whole[whole.len() - tenth..]), "no silence at the ends");

    let again = pieces(engine, text, voice).concat();
    if id == "system" {
        // Windows never makes quite the same sound twice: a few samples more or less, and other noise.
        let longer = again.len() as f32 / whole.len() as f32;
        assert!((0.99..1.01).contains(&longer), "said again, a line takes as long: {longer}");
    } else {
        assert!(again == whole, "said again, a line sounds the same");
    }
    if let Some(other) = voices.get(1) {
        assert_ne!(pieces(engine, text, other).concat(), whole);
    }

    let mut heard = 0;
    let mut stop = |_: &[f32]| {
        heard += 1;
        ControlFlow::Break(())
    };
    engine.speak(&line(text, voice), &mut stop).unwrap();
    assert_eq!(heard, 1, "whoever has gone on hears nothing more");

    for nothing in ["", "...", "♪"] {
        assert!(pieces(engine, nothing, voice).is_empty(), "“{nothing}”");
    }
    let error = engine.speak(&line("Hello.", "nobody"), &mut |_| ControlFlow::Continue(())).unwrap_err();
    assert!(matches!(error, SpeechError::NoSuchVoice { .. }), "{error}");

    let before = seconds(engine, "Quorvath!", voice);
    engine.learn(&[Pronunciation { word: "Quorvath".into(), sounds: "KWOR-vuh-lee-AN-dur-ath".into() }]);
    assert!(seconds(engine, "Quorvath!", voice) > before * 1.3, "what was taught is heard");
}

#[test]
#[ignore = "needs ONNX Runtime"]
fn chotu_keeps_the_contract() {
    keeps_the_contract("chotu");
}

#[test]
#[ignore = "needs the models"]
fn phonon_keeps_the_contract() {
    keeps_the_contract("phonon");
}

#[test]
#[cfg(windows)]
#[ignore = "needs the voices of Windows and ONNX Runtime"]
fn windows_keeps_the_contract() {
    keeps_the_contract("system");
}

#[test]
#[ignore = "needs ONNX Runtime"]
fn whatever_a_game_writes_can_be_said() {
    let mut engine = engine("chotu");
    let lines = include_str!("lines/novels.tsv").lines().filter_map(|line| line.split('\t').next());
    let odd = [
        "???",
        "Ngh-!",
        "Ｋｙａａａ！！",
        "R2-D2 → C-3PO",
        "Þór & Łukasz",
        "1/0",
        "𝓗𝓮𝓵𝓵𝓸",
        "猫だ！",
        "x".repeat(300).as_str(),
    ]
    .map(str::to_owned);
    for text in lines.map(str::to_owned).chain(odd) {
        for voice in ["af_heart", "bm_lewis"] {
            let _ = pieces(engine.as_mut(), &text, voice);
        }
    }
}

#[test]
#[ignore = "needs ONNX Runtime"]
fn a_missing_file_is_said_and_not_a_riddle() {
    let runtime = Runtime::open(&PathBuf::from(env::var_os("LOCUTURA_ONNXRUNTIME").unwrap())).unwrap();
    let error = open("phonon", Some(&runtime), &PathBuf::from("/nowhere")).err().unwrap();
    assert!(matches!(error, SpeechError::NotFetched(_)), "{error}");
    assert!(open("harp", Some(&runtime), &PathBuf::new()).is_err());
    assert!(catalogue().iter().all(|info| !info.summary.is_empty()));
}
