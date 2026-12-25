//! Which files are needed. Fetching them is not the business of this crate.

/// A file somewhere on Hugging Face, pinned to the last bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelFile {
    /// The repository, `owner/name`.
    pub repository: &'static str,
    /// The commit.
    pub revision: &'static str,
    /// The file in it.
    pub file: &'static str,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its SHA-256, in hexadecimal.
    pub sha256: &'static str,
    /// The licence under which it may be used.
    pub licence: &'static str,
}

/// A network that reads lines, and the letters it knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineModel {
    /// The network.
    pub network: ModelFile,
    /// The letters in the order in which it numbers them.
    pub letters: ModelFile,
}

/// Reads English, other languages with Latin letters, Japanese and Chinese. The one to take.
pub const SMALL: LineModel = LineModel {
    network: ModelFile {
        repository: "PaddlePaddle/PP-OCRv6_small_rec_onnx",
        revision: "b8f84f0b80c529de40b4fbb3544b84fa7233a513",
        file: "inference.onnx",
        bytes: 21_159_378,
        sha256: "5435fd747c9e0efe15a96d0b378d5bd157e9492ed8fd80edf08f30d02fa24634",
        licence: "Apache-2.0",
    },
    letters: ModelFile {
        repository: "PaddlePaddle/PP-OCRv6_small_rec_onnx",
        revision: "b8f84f0b80c529de40b4fbb3544b84fa7233a513",
        file: "inference.yml",
        bytes: 150_579,
        sha256: "ab078671bb49f06228eadccd34f1bb501e157f7a047095ffb943ba81512c77d1",
        licence: "Apache-2.0",
    },
};

/// Needs a fifth of the processor time and makes about three times the mistakes. It does not know the
/// Japanese syllables.
pub const TINY: LineModel = LineModel {
    network: ModelFile {
        repository: "PaddlePaddle/PP-OCRv6_tiny_rec_onnx",
        revision: "2612ab37152ae0a677521bae4e1e3d4fb4cf7c30",
        file: "inference.onnx",
        bytes: 4_462_639,
        sha256: "9ef676d6ed3c88256a2d92c640c44f25b0c40947e111b14b8be8f594091563e6",
        licence: "Apache-2.0",
    },
    letters: ModelFile {
        repository: "PaddlePaddle/PP-OCRv6_tiny_rec_onnx",
        revision: "2612ab37152ae0a677521bae4e1e3d4fb4cf7c30",
        file: "inference.yml",
        bytes: 55_571,
        sha256: "66170210bad538e83fff3c4a3867e547d6bf20b50d64b20347c4b913f3034ea1",
        licence: "Apache-2.0",
    },
};

/// Finds where on a picture there is text, whatever it looks like.
pub const DETECTOR: ModelFile = ModelFile {
    repository: "PaddlePaddle/PP-OCRv6_tiny_det_onnx",
    revision: "2ba1506c0380b8f0b03dd142459aac66d4421f6c",
    file: "inference.onnx",
    bytes: 1_780_590,
    sha256: "193bab7a04fca699a6c82e6abb5b81bdb28177f0abd4062552b04908dafb19f8",
    licence: "Apache-2.0",
};
