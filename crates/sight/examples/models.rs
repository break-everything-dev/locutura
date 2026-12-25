//! Lists the files that the reader needs, for `scripts/check-sight.sh`: the SHA-256 of each of them, the name
//! under which the tests look for it, and where it is.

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
        println!("{sha256} {name} https://huggingface.co/{repository}/resolve/{revision}/{file}");
    }
}
