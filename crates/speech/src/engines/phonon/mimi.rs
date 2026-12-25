//! The second of Phonon's networks: from latents to sound. It goes on where it stopped, so the pieces fit.

use std::path::Path;

use locutura_onnx::{
    OnnxError, Runtime,
    ort::{session::Session, value::DynValue},
};

use super::{
    super::{integers, tensor, zeros},
    flow::{LATENT, caches, missing},
};

const LAYERS: usize = 2;
/// The last samples that each convolution has seen: they are needed at the beginning of the next piece.
const EDGES: [(&str, &[usize]); 9] = [
    ("upsample", &[1, 512, 16]),
    ("init_conv", &[1, 512, 6]),
    ("up0", &[1, 256, 6]),
    ("up0.res0.conv1", &[1, 256, 2]),
    ("up1", &[1, 128, 5]),
    ("up1.res0.conv1", &[1, 128, 2]),
    ("up2", &[1, 64, 4]),
    ("up2.res0.conv1", &[1, 64, 2]),
    ("final_conv", &[1, 64, 2]),
];

pub(super) struct Mimi {
    network: Session,
}

/// What the network remembers of a line: name to give, name under which it comes back, value.
pub(super) struct Memory(Vec<(String, String, DynValue)>);

impl Mimi {
    pub(super) fn open(runtime: &Runtime, file: &Path) -> Result<Self, OnnxError> {
        Ok(Self { network: runtime.network(file, 1)? })
    }

    /// The sound of some latents, one after the other in a row.
    pub(super) fn sound(&mut self, latents: Vec<f32>, memory: &mut Memory) -> Result<Vec<f32>, OnnxError> {
        let latents = tensor(&[1, latents.len() / LATENT, LATENT], latents)?;
        let mut inputs = vec![("latent", &latents)];
        inputs.extend(memory.0.iter().map(|(past, _, value)| (past.as_str(), value)));
        let mut outputs = self.network.run(inputs)?;
        let samples = outputs["audio"].try_extract_tensor::<f32>()?.1.to_vec();
        for (_, present, value) in &mut memory.0 {
            *value = outputs.remove(present.as_str()).ok_or_else(|| missing(present))?;
        }
        Ok(samples)
    }
}

impl Memory {
    /// Before the first sound.
    pub(super) fn empty() -> Result<Self, OnnxError> {
        let mut all = vec![("past_offset".to_owned(), "present_offset".to_owned(), integers(&[1], vec![0])?)];
        for (past, present) in caches(LAYERS) {
            all.push((past, present, zeros(&[1, 8, 0, 64])?));
        }
        for (name, shape) in EDGES {
            all.push((format!("past_conv.{name}"), format!("present_conv.{name}"), zeros(shape)?));
        }
        Ok(Self(all))
    }
}
