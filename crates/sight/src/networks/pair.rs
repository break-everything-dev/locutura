use std::path::PathBuf;

use locutura_core::{Picture, PixelArea};
use locutura_onnx::Runtime;

use super::{Detector, Reading, Recogniser, Region};
use crate::SightError;

/// What the rules need from the networks. Tests answer in their place.
pub(crate) trait Networks {
    /// Reads the line that stands in a part of a picture.
    fn read(&mut self, picture: &Picture, area: PixelArea) -> Result<Reading, SightError>;

    /// Finds text on a picture, shrunk until its longer side has that many pixels.
    fn find(&mut self, picture: &Picture, longest: usize) -> Result<Vec<Region>, SightError>;
}

/// Where the files are that a reader needs. Which ones to fetch says [`crate::models`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelPaths {
    /// The network that reads lines, [`crate::models::LineModel::network`].
    pub lines: PathBuf,
    /// The letters it knows, [`crate::models::LineModel::letters`].
    pub letters: PathBuf,
    /// The network that finds text, [`crate::models::DETECTOR`].
    pub detector: PathBuf,
}

/// Both networks. The second one is loaded when it is asked for the first time.
#[derive(Debug)]
pub(crate) struct Pair {
    runtime: Runtime,
    detector_path: PathBuf,
    recogniser: Recogniser,
    detector: Option<Detector>,
}

impl Pair {
    pub(crate) fn open(runtime: &Runtime, paths: &ModelPaths) -> Result<Self, SightError> {
        Ok(Self {
            runtime: runtime.clone(),
            detector_path: paths.detector.clone(),
            recogniser: Recogniser::open(runtime, &paths.lines, &paths.letters)?,
            detector: None,
        })
    }
}

impl Networks for Pair {
    fn read(&mut self, picture: &Picture, area: PixelArea) -> Result<Reading, SightError> {
        self.recogniser.read(picture, area)
    }

    fn find(&mut self, picture: &Picture, longest: usize) -> Result<Vec<Region>, SightError> {
        let detector = match &mut self.detector {
            Some(detector) => detector,
            none => none.insert(Detector::open(&self.runtime, &self.detector_path)?),
        };
        detector.find(picture, longest)
    }
}
