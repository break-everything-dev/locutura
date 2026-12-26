//! Speaks through `Windows.Media.SpeechSynthesis`.

use std::ops::ControlFlow;

use locutura_core::{Accent, AgeGroup, Gender, Pronunciation, VoiceCard};
use windows::{
    Media::SpeechSynthesis::{SpeechSynthesizer, VoiceGender, VoiceInformation},
    Storage::Streams::DataReader,
};

use super::ID;
use crate::{
    Engine, Line, SpeechError,
    engines::trim::Trim,
    spoken::{Taught, spoken, written},
};

/// What most voices of Windows give. The others are brought to it.
const SAMPLE_RATE: u32 = 16_000;
/// Windows says nothing about pitch, so we take what is usual.
const USUAL_WOMAN_HZ: f32 = 200.0;
const USUAL_MAN_HZ: f32 = 115.0;

pub(crate) struct System {
    synthesiser: SpeechSynthesizer,
    installed: Vec<VoiceInformation>,
    cards: Vec<VoiceCard>,
    taught: Taught,
}

impl System {
    pub(crate) fn open() -> Result<Self, SpeechError> {
        let installed: Vec<_> = SpeechSynthesizer::AllVoices().map_err(failed)?.into_iter().collect();
        let cards = installed.iter().map(card).collect::<windows::core::Result<_>>().map_err(failed)?;
        let synthesiser = SpeechSynthesizer::new().map_err(failed)?;
        Ok(Self { synthesiser, installed, cards, taught: Taught::default() })
    }

    /// The whole line as a WAV file. Windows gives nothing before all of it is ready.
    fn file(&self, text: &str, voice: &VoiceInformation, pace: f32) -> windows::core::Result<Vec<u8>> {
        self.synthesiser.SetVoice(voice)?;
        self.synthesiser.Options()?.SetSpeakingRate(f64::from(pace.clamp(0.5, 3.0)))?;
        let stream = self.synthesiser.SynthesizeTextToStreamAsync(&text.into())?.join()?;
        let size = u32::try_from(stream.Size()?).unwrap_or(u32::MAX);
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        let loaded = reader.LoadAsync(size)?.join()?;
        let mut file = vec![0; loaded as usize];
        reader.ReadBytes(&mut file)?;
        Ok(file)
    }
}

#[expect(clippy::needless_pass_by_value, reason = "it is handed to `map_err`")]
fn failed(error: windows::core::Error) -> SpeechError {
    SpeechError::Failed { engine: "Windows".to_owned(), why: error.message() }
}

/// Windows names a voice by its place in the registry. What tells voices apart is the end of that, and a
/// profile takes no name with a path in it.
fn last_part(id: &str) -> &str {
    id.rsplit(['\\', '/']).next().unwrap_or(id)
}

fn card(voice: &VoiceInformation) -> windows::core::Result<VoiceCard> {
    let is_man = voice.Gender()? == VoiceGender::Male;
    Ok(VoiceCard {
        id: last_part(&voice.Id()?.to_string_lossy()).to_owned(),
        name: voice.DisplayName()?.to_string_lossy(),
        gender: if is_man { Gender::Male } else { Gender::Female },
        age: AgeGroup::Young,
        accent: Accent(voice.Language()?.to_string_lossy()),
        pitch_hz: if is_man { USUAL_MAN_HZ } else { USUAL_WOMAN_HZ },
        liveliness: 5.0,
        brightness: 0.5,
        pace: 1.0,
        quality: 0.5,
        alike: Vec::new(),
    })
}

impl Engine for System {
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
        let place = self.cards.iter().position(|card| card.id == line.voice);
        let voice = place.map(|place| &self.installed[place]).ok_or_else(|| SpeechError::NoSuchVoice {
            engine: "Windows".to_owned(),
            voice: line.voice.to_owned(),
        })?;
        let text = written(&spoken(line.text, &self.taught), line.ends_sentence);
        if text.is_empty() {
            return Ok(());
        }
        let file = self.file(&text, voice, line.pace).map_err(failed)?;
        let samples = super::wav::samples(&file, SAMPLE_RATE).ok_or_else(|| SpeechError::Failed {
            engine: "Windows".to_owned(),
            why: "It gave back something that is no sound.".to_owned(),
        })?;
        let mut trim = Trim::new(SAMPLE_RATE, 1.0, sound);
        for piece in samples.chunks(SAMPLE_RATE as usize / 10) {
            if trim.push(piece).is_break() {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_is_named_by_the_end_of_its_place_in_the_registry() {
        let id = r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Speech_OneCore\Voices\Tokens\MSTTS_V110_enUS_ZiraM";
        assert_eq!(last_part(id), "MSTTS_V110_enUS_ZiraM");
        assert_eq!(last_part("Zira"), "Zira");
    }
}
