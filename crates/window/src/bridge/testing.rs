//! What the tests in QML need: Qt's test programme, and the pretend reader as an object.

use core::pin::Pin;
use std::ffi::{CString, c_char};
use std::path::Path;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::QString;
use locutura_core::Kind;
use locutura_protocol::News;

use crate::testing::{Scene, Stage, line};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!(<QtQuickTest/quicktest.h>);
        unsafe fn quick_test_main(
            count: i32,
            arguments: *mut *mut c_char,
            name: *const c_char,
            folder: *const c_char,
        ) -> i32;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type PretendReader = super::PretendReaderRust;

        /// Starts it, in the scene `playing`, `fresh` or `unmarked`.
        #[qinvokable]
        fn start(self: Pin<&mut PretendReader>, scene: &QString);
        /// Ends it without a word, as a crash would.
        #[qinvokable]
        fn stop(self: Pin<&mut PretendReader>);
        /// Everything that was asked for since the start, one JSON object in each line.
        #[qinvokable]
        fn letters(self: &PretendReader) -> QString;
        /// Somebody, by their id, says a line, and these letters of it now.
        #[qinvokable]
        fn say(self: &PretendReader, who: &QString, text: &QString, from: i32, to: i32);
        /// Something stands in the way.
        #[qinvokable]
        fn trouble(self: &PretendReader, words: &QString);
        /// A download is over.
        #[qinvokable]
        fn fetched(self: &PretendReader, id: &QString);
        /// The shortcut for the panel was pressed.
        #[qinvokable]
        #[cxx_name = "pressShortcut"]
        fn press_shortcut(self: &PretendReader);
        /// The folder for pictures, if somebody wants any, and which ones.
        #[qinvokable]
        fn pictures(self: &PretendReader) -> QString;
        #[qinvokable]
        #[cxx_name = "picturesOf"]
        fn pictures_of(self: &PretendReader) -> QString;
        /// Changes a setting without being asked, as the command line might.
        #[qinvokable]
        fn set(self: &PretendReader, key: &QString, value: &QString);
    }
}

/// The pretend reader as an object.
#[derive(Default)]
pub struct PretendReaderRust {
    stage: Option<Stage>,
}

impl qobject::PretendReader {
    fn start(mut self: Pin<&mut Self>, scene: &QString) {
        self.as_mut().stop();
        // Every test begins as if nothing had ever been set up.
        let _ = std::fs::remove_dir_all(locutura_protocol::home());
        match Stage::open(Scene::named(&scene.to_string())) {
            Ok(stage) => self.rust_mut().stage = Some(stage),
            Err(why) => complain(&format!("The pretend reader could not start: {why}")),
        }
    }

    fn stop(self: Pin<&mut Self>) {
        if let Some(stage) = self.rust_mut().stage.take() {
            stage.close();
        }
    }

    fn letters(&self) -> QString {
        self.stage.as_ref().map_or_else(QString::default, |stage| QString::from(&stage.letters()))
    }

    fn say(&self, who: &QString, text: &QString, from: i32, to: i32) {
        let Some(stage) = &self.stage else { return };
        let (who, text) = (who.to_string(), text.to_string());
        let kind = if who.is_empty() { Kind::Narration } else { Kind::Dialogue };
        stage.change(|state| {
            state.status.line = Some(line(&who, kind, &text));
            state.status.speaking = true;
        });
        if let (Ok(from), Ok(to)) = (usize::try_from(from), usize::try_from(to)) {
            stage.tell(News::Saying { from, to });
        }
    }

    fn trouble(&self, words: &QString) {
        if let Some(stage) = &self.stage {
            stage.change(|state| state.status.trouble = words.to_string());
        }
    }

    fn fetched(&self, id: &QString) {
        if let Some(stage) = &self.stage {
            stage.fetched(&id.to_string());
        }
    }

    fn pictures(&self) -> QString {
        QString::from(&std::env::var("LOCUTURA_PICTURES").unwrap_or_default())
    }

    fn pictures_of(&self) -> QString {
        QString::from(&std::env::var("LOCUTURA_PICTURES_OF").unwrap_or_default())
    }

    fn press_shortcut(&self) {
        if let Some(stage) = &self.stage {
            stage.tell(News::TogglePanel);
        }
    }

    fn set(&self, key: &QString, value: &QString) {
        let Some(stage) = &self.stage else { return };
        let Ok(value) = serde_json::from_str(&value.to_string()) else { return };
        let mut settings = None;
        stage.change(|state| {
            if let Some(changed) = crate::model::settings::changed(&state.settings, &key.to_string(), value) {
                state.settings = changed;
            }
            settings = Some(state.settings.clone());
        });
        if let Some(settings) = settings {
            stage.tell(News::Settings { settings: Box::new(settings) });
        }
    }
}

/// Runs the tests in a folder, as `qmltestrunner` would, and returns the exit code. The arguments are Qt's:
/// after the name of the program for instance the name of a test, to run only that.
pub fn run_qml_tests(folder: &Path, arguments: impl Iterator<Item = String>) -> i32 {
    crate::draw_with_the_processor();
    crate::use_our_module();
    let words = arguments.filter_map(|word| CString::new(word).ok());
    let mut arguments: Vec<*mut c_char> = words.map(CString::into_raw).collect();
    let count = i32::try_from(arguments.len()).unwrap_or_default();
    arguments.push(std::ptr::null_mut());
    let folder = CString::new(folder.to_string_lossy().into_owned()).unwrap_or_default();
    // SAFETY: the arguments are what a `main` in C gets, ending with a null pointer, and like those they
    // are never freed. Name and folder live until the function returns.
    #[allow(unsafe_code)]
    unsafe {
        qobject::quick_test_main(count, arguments.as_mut_ptr(), c"window".as_ptr(), folder.as_ptr())
    }
}

#[allow(clippy::print_stderr)]
fn complain(words: &str) {
    eprintln!("{words}");
}
