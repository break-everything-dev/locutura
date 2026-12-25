//! QML cannot check the names of what a view has. This does.
#![allow(clippy::unwrap_used)] // If a file of our own cannot be read, the test has to fail.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The names after `view.`, `row.` and the like in QML.
fn asked_for(qml: &str) -> BTreeSet<String> {
    const CARRIERS: [&str; 7] = ["view.", "row.", "voice.", "person.", "about.", "preview.", "obstacle?."];
    let mut names = BTreeSet::new();
    for carrier in CARRIERS {
        for (at, _) in qml.match_indices(carrier) {
            // `preview.` ends with `view.` and `overview.` is no view.
            let before = qml[..at].chars().next_back();
            if before.is_some_and(char::is_alphanumeric) {
                continue;
            }
            let rest = &qml[at + carrier.len()..];
            let name: String =
                rest.chars().take_while(|one| one.is_ascii_lowercase() || *one == '_').collect();
            // Functions and Qt's own properties have capitals or brackets in them.
            let end = rest[name.len()..].chars().next();
            if !name.is_empty() && !end.is_some_and(|end| end == '(' || end.is_alphanumeric()) {
                names.insert(name);
            }
        }
    }
    names
}

/// The names of all fields of all structures that go to QML.
fn offered(folder: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for file in files(folder, "rs") {
        let code = fs::read_to_string(file).unwrap();
        for line in code.lines().map(str::trim) {
            let line = line.strip_prefix("pub ").unwrap_or(line);
            if let Some((name, _)) = line.split_once(": ")
                && name.chars().all(|one| one.is_ascii_lowercase() || one == '_')
            {
                names.insert(name.to_owned());
            }
        }
    }
    names
}

fn files(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path, extension));
        } else if path.extension().is_some_and(|one| one == extension) {
            found.push(path);
        }
    }
    found
}

#[test]
fn whatever_qml_asks_for_is_there() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut offered = offered(&here.join("src/model"));
    offered.extend(self::offered(&here.join("src/bridge")));
    // Properties that Qt's own objects have under these names.
    let of_qt = ["width", "height", "length", "x", "y"].map(str::to_owned);
    for file in files(&here.join("qml"), "qml") {
        let missing: Vec<_> = asked_for(&fs::read_to_string(&file).unwrap())
            .into_iter()
            .filter(|name| !offered.contains(name) && !of_qt.contains(name))
            .collect();
        assert!(missing.is_empty(), "{} asks for {missing:?}, which no view has", file.display());
    }
}
