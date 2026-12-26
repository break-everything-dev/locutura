use std::path::Path;

use locutura_protocol::Host;
use locutura_sight::ModelPaths;
use locutura_sight::models::{DETECTOR, ModelFile, SMALL, TINY};
use locutura_speech::{EngineInfo, catalogue};

use super::{Package, PinnedFile};

/// The package with ONNX Runtime.
pub const LIBRARY: &str = "onnxruntime";

/// The package with the networks for reading.
pub const READING: &str = "reading";

/// The name of ONNX Runtime's library on this system.
pub const fn library_name() -> &'static str {
    if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" }
}

/// Everybody who is asked for files.
pub fn hosts() -> Vec<Host> {
    let host = |name: &str, purpose: &str| Host { name: name.to_owned(), purpose: purpose.to_owned() };
    vec![
        host(
            "huggingface.co",
            "Hugging Face: the networks that read and speak, when you fetch them. It sends us on to its own \
             servers whose names end in hf.co or huggingface.co. It learns which files you fetch.",
        ),
        host(
            "api.nuget.org",
            "NuGet, by Microsoft: the library that runs the networks, when you fetch it. It learns which file \
             you fetch.",
        ),
    ]
}

/// Everything that can be fetched.
pub fn packages() -> Vec<Package> {
    let mut packages: Vec<Package> = onnx_runtime().into_iter().collect();
    packages.push(reading());
    packages.extend(catalogue().iter().filter(|engine| !engine.files.is_empty()).map(engine));
    packages
}

/// The networks for reading and where each of them goes.
fn networks() -> [(&'static str, ModelFile); 5] {
    [
        ("small/network.onnx", SMALL.network),
        ("small/letters.yml", SMALL.letters),
        ("tiny/network.onnx", TINY.network),
        ("tiny/letters.yml", TINY.letters),
        ("detector.onnx", DETECTOR),
    ]
}

fn reading() -> Package {
    let file = |(place, file): (&str, ModelFile)| {
        let address = on_hugging_face(file.repository, file.revision, file.file, file.bytes, file.sha256);
        PinnedFile { place: place.into(), ..address }
    };
    Package {
        id: READING,
        name: "The networks for reading".to_owned(),
        purpose: "They find the text on the picture and read it.".to_owned(),
        licence: "Apache-2.0. PP-OCRv6 by the PaddlePaddle authors".to_owned(),
        essential: true,
        files: networks().into_iter().map(file).collect(),
    }
}

/// Where the networks lie in the folder of that package. `light` takes the small one for reading lines.
pub fn reading_paths(folder: &Path, light: bool) -> ModelPaths {
    let size = folder.join(if light { "tiny" } else { "small" });
    ModelPaths {
        lines: size.join("network.onnx"),
        letters: size.join("letters.yml"),
        detector: folder.join("detector.onnx"),
    }
}

fn engine(engine: &EngineInfo) -> Package {
    let file = |file: &locutura_speech::ModelFile| {
        on_hugging_face(file.repository, file.revision, &file.file, file.bytes, &file.sha256)
    };
    let licence = engine.files.first().map_or("", |file| file.licence);
    Package {
        id: engine.id,
        name: format!("{} and its voices", engine.name),
        purpose: engine.summary.to_owned(),
        licence: format!("{licence}. {}", engine.credit),
        essential: false,
        files: engine.files.iter().chain(&engine.voice_files).map(file).collect(),
    }
}

fn on_hugging_face(repository: &str, revision: &str, file: &str, bytes: u64, sha256: &str) -> PinnedFile {
    PinnedFile {
        address: format!("https://huggingface.co/{repository}/resolve/{revision}/{file}"),
        place: file.into(),
        bytes,
        sha256: sha256.to_owned(),
        packed_at: None,
    }
}

/// ONNX Runtime out of its official package for .NET, which holds the libraries for all systems. Only the
/// one for this system is fetched: it lies packed between these two places of the file, which never changes.
fn onnx_runtime() -> Option<Package> {
    const PACKAGE: &str = "https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.32.0/\
                           microsoft.ml.onnxruntime.1.32.0.nupkg";
    let (packed_at, bytes, sha256) = if cfg!(all(windows, target_arch = "x86_64")) {
        (171_375_657, 7_192_376, "348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        (132_385_594, 13_161_265, "4213d6d8c42ac4754865849cb139d31fc39127db6a326babf90bbc81a6eb52fc")
    } else {
        // On another system there is no library that we have tried.
        return None;
    };
    Some(Package {
        id: LIBRARY,
        name: "ONNX Runtime 1.32.0".to_owned(),
        purpose: "The library that runs the networks for reading and speaking.".to_owned(),
        licence: "MIT, by Microsoft".to_owned(),
        essential: true,
        files: vec![PinnedFile {
            address: PACKAGE.to_owned(),
            place: library_name().into(),
            bytes,
            sha256: sha256.to_owned(),
            packed_at: Some(packed_at),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::super::{Carrier as _, Shop as _, host_of};
    use super::*;

    /// Its licence and those of the code inside it have to go with it, and they change with the version.
    #[test]
    fn the_licences_in_the_package_are_those_of_this_version() {
        let licences = include_str!("../../../../packaging/licences/onnxruntime.txt");
        let name = onnx_runtime().map(|package| package.name);
        assert_eq!(licences.lines().next(), name.as_deref());
    }

    #[test]
    fn every_file_is_pinned_and_comes_from_a_host_that_is_listed() {
        let hosts = hosts();
        for package in packages() {
            assert!(!package.files.is_empty() && !package.licence.is_empty(), "{package:?}");
            for file in &package.files {
                assert!(file.address.starts_with("https://"));
                assert!(hosts.iter().any(|host| host.name == host_of(&file.address)), "{file:?}");
                assert_eq!(file.sha256.len(), 64, "{file:?}");
                assert!(file.bytes > 0 && file.place.is_relative());
            }
        }
    }

    #[test]
    #[ignore = "needs the internet"]
    fn everything_can_be_fetched() {
        let home = tempfile::tempdir().unwrap();
        let shop = super::super::Packages::new(
            home.path().to_owned(),
            None,
            packages(),
            Box::new(super::super::Web::new()),
        );
        assert!(super::super::Web::new().bring("https://api.nuget.org/nothing", 0, 1).is_err());
        for download in shop.downloads() {
            shop.fetch(&download.id, &mut |_, _| true).unwrap();
            assert!(shop.complete(&download.id).is_some(), "{}", download.id);
        }
    }
}
