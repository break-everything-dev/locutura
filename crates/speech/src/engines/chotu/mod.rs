//! Chotu: eight light voices that are part of the program.
//!
//! The network reads a few signs at a time and gives back the sound of those, so the first sound is there after
//! a few milliseconds. It is given its own memory of the line again with each call.

mod script;

use std::{ops::ControlFlow, sync::LazyLock};

use locutura_core::{Pronunciation, VoiceCard};
use locutura_onnx::{
    OnnxError, Runtime,
    ort::{session::Session, value::DynValue},
};

use super::{integers, tensor, trim::Trim, zeros};
use crate::{
    Engine, EngineInfo, Line, SpeechError,
    sounds::{accent::Accent, warm_up},
    spoken::{Taught, spoken},
    voices::{Measured, cards, table},
};

pub(crate) const ID: &str = "chotu";
const NAME: &str = "Chotu";
const SAMPLE_RATE: u32 = 24_000;

static NETWORK: &[u8] = include_bytes!("../../../data/chotu/chotu.onnx");
static VOICES: LazyLock<Vec<Measured>> =
    LazyLock::new(|| table(include_str!("../../../data/voices/chotu.json")));
/// What makes a voice sound like itself: 224 numbers.
const TIMBRES: [(&str, &[u8; TIMBRE_BYTES]); 8] = [
    ("af_bella", include_bytes!("../../../data/chotu/voices/af_bella.bin")),
    ("af_heart", include_bytes!("../../../data/chotu/voices/af_heart.bin")),
    ("af_nicole", include_bytes!("../../../data/chotu/voices/af_nicole.bin")),
    ("am_adam", include_bytes!("../../../data/chotu/voices/am_adam.bin")),
    ("am_fenrir", include_bytes!("../../../data/chotu/voices/am_fenrir.bin")),
    ("am_michael", include_bytes!("../../../data/chotu/voices/am_michael.bin")),
    ("bf_emma", include_bytes!("../../../data/chotu/voices/bf_emma.bin")),
    ("bm_lewis", include_bytes!("../../../data/chotu/voices/bm_lewis.bin")),
];
const TIMBRE_BYTES: usize = 896;

/// What the network remembers from call to call. It gives each back under the same name with "new_" before it.
const MEMORY: [(&str, &[usize]); 6] = [
    ("enc_kv", &[4, 2, 1, 4, 60, 24]),
    ("dec_kv", &[4, 2, 1, 4, 122, 40]),
    ("stem_buf", &[1, 88, 3]),
    ("conv_buf", &[1, 120, 90]),
    ("phase_state", &[1]),
    ("ola_tail", &[1, 212]),
];
const POSITIONS: [&str; 3] = ["enc_pos", "dec_pos", "noise_pos"];

/// Signs of the first call. Few, because the player is waiting,
const FIRST: usize = 2;
/// and so many more with each call, because longer pieces cost less.
const GROWTH: usize = 8;
/// How many of the signs that follow the network sees without saying them yet.
const LOOK_AHEAD: usize = 2;

pub(crate) struct Chotu {
    network: Session,
    cards: Vec<VoiceCard>,
    taught: Taught,
}

pub(crate) fn info() -> EngineInfo {
    EngineInfo {
        id: ID,
        name: NAME,
        summary: "Eight light voices that are part of the program and work as soon as it can read. They start at \
                  once and need next to nothing, for weak computers. English only.",
        credit: "Chotu-TTS v0.3 by KingNish (Apache-2.0), which learnt from Kokoro-82M by hexgrad (Apache-2.0).",
        voices: cards(&VOICES),
        files: Vec::new(),
        voice_files: Vec::new(),
        needs_runtime: true,
    }
}

impl Chotu {
    pub(crate) fn open(runtime: &Runtime) -> Result<Self, SpeechError> {
        warm_up();
        let network = runtime.embedded(NAME, NETWORK, 1)?;
        Ok(Self { network, cards: cards(&VOICES), taught: Taught::default() })
    }

    /// Says the signs, a few at a time.
    fn say(&mut self, signs: &[i64], timbre: &[u8], trim: &mut Trim) -> Result<(), OnnxError> {
        let numbers = timbre.as_chunks::<4>().0.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect();
        let timbre = tensor(&[1, TIMBRE_BYTES / 4], numbers)?;
        let mut memory = empty_memory()?;
        let (mut at, mut count) = (0, FIRST);
        while at < signs.len() {
            let end = (at + count).min(signs.len());
            let seen = &signs[at..(end + LOOK_AHEAD).min(signs.len())];
            let said = integers(&[1], vec![(end - at).cast_signed() as i64])?;
            let seen = integers(&[1, seen.len()], seen.to_vec())?;
            let mut inputs = vec![("phoneme_chunk", &seen), ("commit_len", &said), ("voice_vec", &timbre)];
            inputs.extend(memory.iter().map(|(name, value)| (*name, value)));
            let mut outputs = self.network.run(inputs)?;
            let (_, samples) = outputs["audio_chunk"].try_extract_tensor::<f32>()?;
            if trim.push(samples).is_break() {
                break;
            }
            for (name, value) in &mut memory {
                if let Some(new) = outputs.remove(format!("new_{name}")) {
                    *value = new;
                }
            }
            at = end;
            count += GROWTH;
        }
        Ok(())
    }
}

fn empty_memory() -> Result<Vec<(&'static str, DynValue)>, OnnxError> {
    let sounds = MEMORY.iter().map(|(name, shape)| Ok((*name, zeros(shape)?)));
    let positions = POSITIONS.iter().map(|name| Ok((*name, integers(&[1], vec![0])?)));
    sounds.chain(positions).collect()
}

impl Engine for Chotu {
    fn id(&self) -> &'static str {
        ID
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn voices(&self) -> &[VoiceCard] {
        &self.cards
    }

    fn learn(&mut self, words: &[Pronunciation]) {
        self.taught = Taught::new(words);
    }

    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Result<(), SpeechError> {
        let voice = VOICES.iter().find(|voice| voice.id == line.voice);
        let timbre = TIMBRES.iter().find(|(id, _)| *id == line.voice);
        let (Some(voice), Some((_, timbre))) = (voice, timbre) else {
            return Err(SpeechError::NoSuchVoice { engine: NAME.to_owned(), voice: line.voice.to_owned() });
        };
        let accent = if voice.accent == "en-GB" { Accent::British } else { Accent::American };
        let script = script::script(&spoken(line.text, &self.taught), line.ends_sentence, accent);
        if script.is_empty() {
            return Ok(());
        }
        let mut trim = Trim::new(SAMPLE_RATE, voice.gain(), sound);
        self.say(&script::numbers(&script), *timbre, &mut trim)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_voice_of_the_table_has_its_timbre() {
        assert_eq!(VOICES.len(), TIMBRES.len());
        assert!(VOICES.iter().all(|voice| TIMBRES.iter().any(|(id, _)| *id == voice.id)));
    }
}
