//! Lists the files that the reader needs, for `scripts/sight-models.sh`: the name under which the tests
//! look for each of them, its SHA-256, and where it is.

#![expect(clippy::print_stdout, reason = "that is what it is for")]

use locutura_sight::models::{DETECTOR, ModelFile, SMALL, TINY};

fn main() {
    let files = [
        ("small.onnx", SMALL.network),
        ("small.yml", SMALL.letters),
        ("tiny.onnx", TINY.network),
        ("tiny.yml", TINY.letters),
        ("detector.onnx", DETECTOR),
    ];
    for (name, ModelFile { repository, revision, file, sha256, .. }) in files {
        println!("{name} {sha256} https://huggingface.co/{repository}/resolve/{revision}/{file}");
    }
}
