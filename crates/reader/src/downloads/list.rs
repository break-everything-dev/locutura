use locutura_protocol::Host;
use locutura_speech::{EngineInfo, catalogue};

use super::{Package, PinnedFile};

/// The package with ONNX Runtime.
pub const LIBRARY: &str = "onnxruntime";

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
            "NuGet, by Microsoft: the library that runs the networks, when you fetch it. The installer brings \
             it along, so only those who build Locutura themselves need it. It learns which file you fetch.",
        ),
    ]
}

/// Everything that can be fetched. `library_is_here` says that ONNX Runtime came with the program.
pub fn packages(library_is_here: bool) -> Vec<Package> {
    let mut packages = Vec::new();
    if !library_is_here {
        packages.extend(onnx_runtime());
    }
    packages.extend(catalogue().iter().filter(|engine| !engine.files.is_empty()).map(engine));
    packages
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
        // Whoever builds for another system puts the library beside the program.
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

    #[test]
    fn every_file_is_pinned_and_comes_from_a_host_that_is_listed() {
        let hosts = hosts();
        for package in packages(false) {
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
            packages(false),
            Box::new(super::super::Web::new()),
        );
        assert!(super::super::Web::new().bring("https://api.nuget.org/nothing", 0, 1).is_err());
        for download in shop.downloads() {
            shop.fetch(&download.id, &mut |_, _| true).unwrap();
            assert!(shop.complete(&download.id).is_some(), "{}", download.id);
        }
    }
}
