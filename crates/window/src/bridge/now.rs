//! Who speaks, and what the player can do about it. The panel has one of these, and so has the page *Play*.

use cxx_qt_lib::{QString, QVariant};
use locutura_protocol::Request;
use serde_json::Value;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::now::{View, current_voice, recast, view};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        type Now = super::NowRust;

        #[qinvokable]
        fn pause(self: &Now);
        #[qinvokable]
        fn resume(self: &Now);
        #[qinvokable]
        #[cxx_name = "sayAgain"]
        fn say_again(self: &Now);
        #[qinvokable]
        fn skip(self: &Now);
        /// Describes the picture.
        #[qinvokable]
        fn describe(self: &Now);
        #[qinvokable]
        #[cxx_name = "setPace"]
        fn set_pace(self: &Now, pace: f64);
        #[qinvokable]
        #[cxx_name = "setVolume"]
        fn set_volume(self: &Now, volume: f64);
        /// `stop`, `finish_sentence` or `finish_all`.
        #[qinvokable]
        #[cxx_name = "setOnNext"]
        fn set_on_next(self: &Now, rule: &QString);
        #[qinvokable]
        #[cxx_name = "setPressNext"]
        fn set_press_next(self: &Now, on: bool);
        /// Says a sentence in the voice of whoever speaks now.
        #[qinvokable]
        fn hear(self: &Now);
        /// Gives them another one: `another`, `woman`, `man`, `younger` or `older`.
        #[qinvokable]
        fn recast(self: &Now, wanted: &QString);
    }

    impl cxx_qt::Initialize for Now {}
    impl cxx_qt::Threading for Now {}
}

/// Who speaks now.
#[derive(Default)]
pub struct NowRust {
    view: QVariant,
    shown: Option<View>,
}

shows_a_view!(qobject::Now);

impl qobject::Now {
    fn current(&self) -> View {
        view(&hub().known())
    }

    fn pause(&self) {
        hub().send(Request::Pause);
    }

    fn resume(&self) {
        hub().send(Request::Resume);
    }

    fn say_again(&self) {
        hub().send(Request::Repeat);
    }

    fn skip(&self) {
        hub().send(Request::Skip);
    }

    fn describe(&self) {
        hub().send(Request::Describe);
    }

    fn set_pace(&self, pace: f64) {
        hub().set("speech.pace", Value::from(pace));
    }

    fn set_volume(&self, volume: f64) {
        hub().set("speech.volume", Value::from(volume));
    }

    fn set_on_next(&self, rule: &QString) {
        hub().set("reading.on_next", Value::from(rule.to_string()));
    }

    fn set_press_next(&self, on: bool) {
        hub().set("reading.press_next", Value::from(on));
    }

    fn hear(&self) {
        let voice = current_voice(&hub().known());
        if let Some(voice) = voice {
            hub().send(Request::Hear { voice, text: None });
        }
    }

    fn recast(&self, wanted: &QString) {
        let request = recast(&hub().known(), &wanted.to_string());
        if let Some(request) = request {
            hub().send(request);
        }
    }
}
