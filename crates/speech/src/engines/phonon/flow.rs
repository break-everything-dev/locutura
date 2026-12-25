//! The first of Phonon's networks: from text to a row of latents, one for each 80 ms of sound.

use std::path::Path;

use locutura_onnx::{
    OnnxError, Runtime,
    ort::{session::Session, value::DynValue},
};

use super::super::{integers, tensor, zeros};

/// Numbers in a latent.
pub(super) const LATENT: usize = 32;
const LAYERS: usize = 6;

/// What the network has heard so far: a voice, a text, its own latents. It is only ever read, so many lines can
/// begin with the same one.
pub(super) struct Heard(Vec<(String, DynValue)>);

pub(super) struct Flow {
    network: Session,
    speakers: DynValue,
}

/// What comes next.
pub(super) struct Step {
    pub(super) latent: DynValue,
    /// How sure the network is that the line is over.
    pub(super) end: f32,
}

/// What it is given in one call. Whatever is not mentioned has no length.
struct Given {
    text: Option<DynValue>,
    voice: Option<DynValue>,
    noise: Option<DynValue>,
}

impl Flow {
    pub(super) fn open(runtime: &Runtime, file: &Path) -> Result<Self, OnnxError> {
        Ok(Self { network: runtime.network(file, 1)?, speakers: integers(&[1], vec![1])? })
    }

    /// Listens to a voice. This takes longer than the beginning of a line, so it is done in advance.
    pub(super) fn listen(&mut self, voice: Vec<f32>) -> Result<Heard, OnnxError> {
        let moments = voice.len() / super::voice::WIDTH;
        let voice = Some(tensor(&[1, super::voice::WIDTH, moments], voice)?);
        let nothing = Heard::nothing()?;
        let latent = zeros(&[1, 0, LATENT])?;
        Ok(self.run(&Given { text: None, voice, noise: None }, &latent, 0.0, &nothing)?.1)
    }

    /// Reads a text to be said in the voice that was heard. `longer` is above 0 for a slow voice and below for
    /// a fast one.
    pub(super) fn read(&mut self, text: Vec<i64>, longer: f32, voice: &Heard) -> Result<Heard, OnnxError> {
        let text = Some(integers(&[1, text.len()], text)?);
        let latent = zeros(&[1, 0, LATENT])?;
        Ok(self.run(&Given { text, voice: None, noise: None }, &latent, longer, voice)?.1)
    }

    /// The next latent after the last one.
    pub(super) fn next(
        &mut self,
        last: &DynValue,
        noise: Vec<f32>,
        longer: f32,
        heard: &Heard,
    ) -> Result<(Step, Heard), OnnxError> {
        let noise = Some(tensor(&[1, LATENT], noise)?);
        self.run(&Given { text: None, voice: None, noise }, last, longer, heard)
    }

    /// Before the first latent there is none, which is written as "not a number".
    pub(super) fn beginning() -> Result<DynValue, OnnxError> {
        tensor(&[1, 1, LATENT], vec![f32::NAN; LATENT])
    }

    fn run(
        &mut self,
        given: &Given,
        latent: &DynValue,
        longer: f32,
        heard: &Heard,
    ) -> Result<(Step, Heard), OnnxError> {
        let (no_text, no_voice) = (integers(&[1, 0], Vec::new())?, zeros(&[1, super::voice::WIDTH, 0])?);
        let (no_noise, longer) = (zeros(&[1, LATENT])?, tensor(&[1], vec![longer])?);
        let mut inputs = vec![
            ("text_ids", given.text.as_ref().unwrap_or(&no_text)),
            ("voice_latents", given.voice.as_ref().unwrap_or(&no_voice)),
            ("noise", given.noise.as_ref().unwrap_or(&no_noise)),
            ("latent", latent),
            ("num_speakers", &self.speakers),
            ("duration_delta", &longer),
        ];
        inputs.extend(heard.0.iter().map(|(name, value)| (name.as_str(), value)));
        let mut outputs = self.network.run(inputs)?;
        let end = outputs["eos_logit"].try_extract_tensor::<f32>()?.1.first().copied().unwrap_or(f32::MAX);
        let mut take = |name: &str| outputs.remove(name).ok_or_else(|| missing(name));
        let latent = take("latent_out")?;
        let mut now = Vec::with_capacity(2 * LAYERS);
        for (past, present) in caches(LAYERS) {
            now.push((past, take(&present)?));
        }
        Ok((Step { latent, end }, Heard(now)))
    }
}

impl Heard {
    fn nothing() -> Result<Self, OnnxError> {
        let empty = caches(LAYERS).map(|(past, _)| Ok((past, zeros(&[1, 8, 0, 64])?)));
        empty.collect::<Result<_, OnnxError>>().map(Self)
    }

    /// The memory that it takes.
    pub(super) fn bytes(&self) -> usize {
        let numbers = |value: &DynValue| {
            value.try_extract_tensor::<f32>().map_or(0, |(_, numbers)| size_of_val(numbers))
        };
        self.0.iter().map(|(_, value)| numbers(value)).sum()
    }
}

/// The names of what a network is given back as its memory, and those under which it returns it.
pub(super) fn caches(layers: usize) -> impl Iterator<Item = (String, String)> {
    (0..layers).flat_map(|layer| {
        ["key", "value"]
            .map(|kind| (format!("past_key_values.{layer}.{kind}"), format!("present.{layer}.{kind}")))
    })
}

pub(super) fn missing(name: &str) -> OnnxError {
    OnnxError::Run(format!("It did not return “{name}”."))
}
