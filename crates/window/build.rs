//! Has CXX-Qt turn the bridges and the QML into a part of the program.

use std::path::{Path, PathBuf};
use std::{env, fs, io};

use cxx_qt_build::{CxxQtBuilder, QResource, QResources, QmlFile, QmlModule};

fn main() -> io::Result<()> {
    let mut qml = Vec::new();
    collect(Path::new("qml"), "qml", &mut qml)?;
    let mut module = QmlModule::new("Locutura").depend("QtQuick");
    for path in &qml {
        let singleton = fs::read_to_string(path)?.contains("pragma Singleton");
        module = module.qml_file(QmlFile::from(path).singleton(singleton));
    }

    // Qt wants all bridges of a module in one folder (QTBUG-93443), so the one for the tests is there as well.
    let testing = env::var_os("CARGO_FEATURE_TESTING").is_some();
    let mut bridges = Vec::new();
    collect(Path::new("src/bridge"), "rs", &mut bridges)?;
    bridges.retain(|path| fs::read_to_string(path).is_ok_and(|code| code.contains("::bridge]")));
    bridges.retain(|path| testing || !path.ends_with("testing.rs"));
    let mut builder = CxxQtBuilder::new_qml_module(module).crate_include_root(Some("cpp".into()));
    if testing {
        builder = builder.qt_module("QuickTest");
    }

    if env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|kind| kind == "msvc") {
        // Qt turns QML into C++ in UTF-8, which Microsoft's compiler would take for Windows-1252: every symbol
        // and every curly quote in an expression would become two or three wrong letters.
        // SAFETY: this only says how the source is written; it neither removes nor replaces anything.
        #[allow(unsafe_code)]
        unsafe {
            builder = builder.cc_builder(|compiler| {
                compiler.flag("/utf-8");
            });
        }
    }

    let mut assets = Vec::new();
    collect(Path::new("assets"), "ttf", &mut assets)?;
    collect(Path::new("assets"), "png", &mut assets)?;
    builder
        .qrc_resources(QResources::new().resource(QResource::new().prefix("/locutura").files(assets)))
        .files(bridges)
        .build();

    // The icon of the file itself, which the task bar shows as well.
    if cfg!(windows) && env::var_os("CARGO_CFG_WINDOWS").is_some() {
        winresource::WindowsResource::new().set_icon("assets/locutura.ico").compile()?;
    }
    Ok(())
}

/// The files with this extension in a folder and in those below it, always in the same order.
fn collect(folder: &Path, extension: &str, into: &mut Vec<PathBuf>) -> io::Result<()> {
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut entries: Vec<_> =
        fs::read_dir(folder)?.map(|entry| entry.map(|entry| entry.path())).collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect(&path, extension, into)?;
        } else if path.extension().is_some_and(|found| found == extension) {
            // In the program every path has these strokes, on Windows too.
            into.push(path.to_string_lossy().replace('\\', "/").into());
        }
    }
    Ok(())
}
