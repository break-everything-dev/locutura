//! Phonon 31M: a large cast that sounds like people.
//!
//! ```text
//! voice ──► Flow::listen ──► Heard ─┐ (kept)
//! text ──► Tokenizer ──► Flow::read ┴─► Flow::next ⟲ latents ──► Mimi ──► sound
//! ```

mod flow;
mod line;
mod mimi;
mod noise;
mod tokenizer;
mod voice;

use std::{
    ops::ControlFlow,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use locutura_core::{Pronunciation, VoiceCard};
use locutura_onnx::Runtime;

use super::trim::Trim;
use crate::{
    Engine, EngineInfo, Line, ModelFile, SpeechError,
    sounds::warm_up,
    spoken::{Taught, spoken, written},
    voices::{Measured, cards, table},
};
use flow::{Flow, Heard, LATENT};
use line::Progress;
use mimi::{Memory, Mimi};
use noise::Noise;
use tokenizer::Tokenizer;

pub(crate) const ID: &str = "phonon";
const NAME: &str = "Phonon";
const SAMPLE_RATE: u32 = 24_000;
const LICENCE: &str = "Apache-2.0";

/// The revision matters: later ones hold networks that work in another way.
const NETWORKS: (&str, &str) =
    ("onnx-community/phonon-31m-en-ONNX", "4f0cda7c60dddb4862d0e68ff9ff60c32ffdc9f4");
const VOICE_FILES: (&str, &str) = ("gradium/phonon-voices", "6eb682034a8b7ddf8b0cc14664975b93f1bcb403");
const VOICE_BYTES: u64 = 256_136;

const FLOW: &str = "onnx/flow_lm_q4.onnx";
const MIMI: &str = "onnx/mimi_decoder.onnx";
const TOKENIZER: &str = "tokenizer.json";
const FILES: [(&str, u64, &str); 4] = [
    (FLOW, 84_132, "84b113376e3a768f833a0fcd1fc596af3fa5b9f33aed62ee4a40e0f1c21862be"),
    (
        "onnx/flow_lm_q4.onnx_data",
        26_073_088,
        "77420b5f392d2573d61b7cafcde2ec2a1a36ebe3d62be8ca3b3ef3b3ad73a6c5",
    ),
    (MIMI, 41_267_821, "842ba85dc849f9ed19d2a34dfaed2985fde729de75c7647f6033707454ec1d3d"),
    (TOKENIZER, 303_009, "401de2690406fccc33f139921ba2d4fc22784b5c32f52c7b6db33ff0f635bf4a"),
];

/// How much chance there is in a line. Less sounds bored, more gets lost.
const TEMPERATURE: f32 = 0.3;
/// Memory for voices that have been heard. One takes 3 MB, so this is enough for a large scene.
const KEPT_BYTES: usize = 48 << 20;

static VOICES: LazyLock<Vec<Measured>> =
    LazyLock::new(|| table(include_str!("../../../data/voices/phonon.json")));

pub(crate) struct Phonon {
    folder: PathBuf,
    tokenizer: Tokenizer,
    flow: Flow,
    mimi: Mimi,
    cards: Vec<VoiceCard>,
    taught: Taught,
    /// The voices that have been heard, the last one used at the end.
    kept: Vec<(String, Heard)>,
}

pub(crate) fn info() -> EngineInfo {
    let file = |(repository, revision), file: String, bytes, sha256: &str| ModelFile {
        repository,
        revision,
        file,
        bytes,
        sha256: sha256.to_owned(),
        licence: LICENCE,
    };
    EngineInfo {
        id: ID,
        name: NAME,
        summary: "42 voices that sound like people: young and old, a child, a few creatures. The best choice for \
                  any computer that also runs a game. English only.",
        credit: "Phonon 31M and its voices by Gradium (Apache-2.0), which builds on Pocket TTS and the Mimi codec by \
                 Kyutai. Conversion to ONNX by onnx-community.",
        voices: cards(&VOICES),
        files: FILES
            .iter()
            .map(|(name, bytes, sha256)| file(NETWORKS, (*name).to_owned(), *bytes, sha256))
            .collect(),
        needs_runtime: true,
        voice_files: VOICES
            .iter()
            .map(|voice| file(VOICE_FILES, voice_file(&voice.id), VOICE_BYTES, &voice.sha256))
            .collect(),
    }
}

fn voice_file(voice: &str) -> String {
    format!("voices/{voice}.safetensors")
}

impl Phonon {
    pub(crate) fn open(runtime: &Runtime, folder: &Path) -> Result<Self, SpeechError> {
        if FILES.iter().any(|(name, ..)| !folder.join(name).is_file()) {
            return Err(SpeechError::NotFetched(NAME.to_owned()));
        }
        warm_up();
        // The networks need a little more memory for a moment, and give it back.
        let runtime = runtime.clone().frugal();
        Ok(Self {
            folder: folder.to_owned(),
            tokenizer: Tokenizer::open(&folder.join(TOKENIZER)).map_err(failed)?,
            flow: Flow::open(&runtime, &folder.join(FLOW))?,
            mimi: Mimi::open(&runtime, &folder.join(MIMI))?,
            cards: cards(&VOICES),
            taught: Taught::default(),
            kept: Vec::new(),
        })
    }

    /// Makes the voice the last of those that are kept, and forgets the oldest if there are too many.
    fn hear(&mut self, voice: &str) -> Result<(), SpeechError> {
        if let Some(place) = self.kept.iter().position(|(kept, _)| kept == voice) {
            let known = self.kept.remove(place);
            self.kept.push(known);
            return Ok(());
        }
        let measured = VOICES
            .iter()
            .find(|measured| measured.id == voice)
            .ok_or_else(|| SpeechError::NoSuchVoice { engine: NAME.to_owned(), voice: voice.to_owned() })?;
        let file = self.folder.join(voice_file(&measured.id));
        if !file.is_file() {
            return Err(SpeechError::NotFetched(NAME.to_owned()));
        }
        let heard = self.flow.listen(voice::open(&file).map_err(failed)?)?;
        self.kept.push((voice.to_owned(), heard));
        while self.kept.len() > 1
            && self.kept.iter().map(|(_, heard)| heard.bytes()).sum::<usize>() > KEPT_BYTES
        {
            self.kept.remove(0);
        }
        Ok(())
    }
}

fn failed(why: String) -> SpeechError {
    SpeechError::Failed { engine: NAME.to_owned(), why }
}

/// How the network is told about the pace: 0 is usual, and with 0.4 a line takes about a third longer. Beyond that
/// it hardly changes any more.
fn longer(pace: f32) -> f32 {
    (1.2 * (1.0 / pace.max(0.1) - 1.0)).clamp(-0.4, 0.4)
}

impl Engine for Phonon {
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

    fn prepare(&mut self, voice: &str) -> Result<(), SpeechError> {
        self.hear(voice)
    }

    fn speak(
        &mut self,
        line: &Line<'_>,
        sound: &mut dyn FnMut(&[f32]) -> ControlFlow<()>,
    ) -> Result<(), SpeechError> {
        self.hear(line.voice)?;
        let text = written(&spoken(line.text, &self.taught), line.ends_sentence);
        let gain = VOICES.iter().find(|voice| voice.id == line.voice).map_or(1.0, Measured::gain);
        let Some((_, voice)) = self.kept.last().filter(|_| !text.is_empty()) else { return Ok(()) };

        let (mut trim, mut noise) = (Trim::new(SAMPLE_RATE, gain, sound), Noise::of(line.voice, &text));
        let pieces = self.tokenizer.numbers(&text);
        let mut progress = Progress::new(pieces.len(), text.split(' ').count(), line::pauses(&text));
        let longer = longer(line.pace);
        let mut heard = self.flow.read(pieces, longer, voice)?;
        let (mut latent, mut memory) = (Flow::beginning()?, Memory::empty()?);
        while !progress.is_over() {
            let mut row = vec![0.0; LATENT];
            noise.fill(&mut row, TEMPERATURE.sqrt());
            let (step, now) = self.flow.next(&latent, row, longer, &heard)?;
            (latent, heard) = (step.latent, now);
            let numbers = latent.try_extract_tensor::<f32>().map_err(locutura_onnx::OnnxError::from)?.1;
            if let Some(latents) = progress.add(numbers, step.end) {
                let samples = self.mimi.sound(latents, &mut memory)?;
                progress.listen(&samples);
                if trim.push(&samples).is_break() {
                    break;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_voice_is_told_to_take_longer() {
        assert!((longer(1.0)).abs() < 1e-6);
        assert!(longer(0.9) > 0.1 && longer(1.1) < -0.1);
        assert!((longer(0.2) - 0.4).abs() < 1e-6 && (longer(9.0) + 0.4).abs() < 1e-6);
    }
}
