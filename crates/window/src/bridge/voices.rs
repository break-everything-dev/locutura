//! Who can speak, what can be fetched for it, and the voices that an engine brings along.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::{QString, QVariant};
use locutura_core::VoiceChoice;
use locutura_protocol::Request;
use serde::Serialize;
use serde_json::Value;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::engines;
use crate::model::voices::{Row, Sort, rows};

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
        type Engines = super::EnginesRust;

        /// Has this engine speak, or `auto`.
        #[qinvokable]
        fn choose(self: &Engines, key: &QString);
        /// Fetches something.
        #[qinvokable]
        fn fetch(self: &Engines, key: &QString);
        /// Deletes it again, or stops fetching it.
        #[qinvokable]
        fn discard(self: &Engines, key: &QString);
        /// Allows the internet.
        #[qinvokable]
        #[cxx_name = "goOnline"]
        fn go_online(self: &Engines);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(QString, engine, READ, WRITE = set_engine, NOTIFY)]
        #[qproperty(QString, chosen, READ, WRITE = set_chosen, NOTIFY)]
        #[qproperty(QString, sort, READ, WRITE = set_sort, NOTIFY)]
        type VoiceList = super::VoiceListRust;

        /// Whose voices are listed.
        #[cxx_name = "setEngine"]
        fn set_engine(self: Pin<&mut VoiceList>, engine: QString);
        /// The voice that is in use, if one is.
        #[cxx_name = "setChosen"]
        fn set_chosen(self: Pin<&mut VoiceList>, chosen: QString);
        /// `all`, `women` or `men`.
        #[cxx_name = "setSort"]
        fn set_sort(self: Pin<&mut VoiceList>, sort: QString);
        /// Says these words in this voice, or without any a sentence of its own.
        #[qinvokable]
        fn hear(self: &VoiceList, key: &QString, words: &QString);
    }

    impl cxx_qt::Initialize for Engines {}
    impl cxx_qt::Threading for Engines {}
    impl cxx_qt::Initialize for VoiceList {}
    impl cxx_qt::Threading for VoiceList {}
}

/// Who can speak.
#[derive(Default)]
pub struct EnginesRust {
    view: QVariant,
    shown: Option<engines::View>,
}

shows_a_view!(qobject::Engines);

impl qobject::Engines {
    fn current(&self) -> engines::View {
        engines::view(&hub().known())
    }

    fn choose(&self, key: &QString) {
        hub().set("speech.engine", Value::from(key.to_string()));
    }

    fn fetch(&self, key: &QString) {
        hub().send(Request::Fetch { id: key.to_string() });
    }

    fn discard(&self, key: &QString) {
        hub().discard(&key.to_string());
    }

    fn go_online(&self) {
        hub().set("offline", Value::from(false));
    }
}

/// The voices of an engine.
#[derive(Default)]
pub struct VoiceListRust {
    view: QVariant,
    shown: Option<Voices>,
    engine: QString,
    chosen: QString,
    sort: QString,
}

/// What the list shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Voices {
    voices: Vec<Row>,
}

shows_a_view!(qobject::VoiceList);

impl qobject::VoiceList {
    fn current(&self) -> Voices {
        let hub = hub();
        let known = hub.known();
        let cards = known.voices.get(&self.engine.to_string()).map_or(&[][..], Vec::as_slice);
        Voices { voices: rows(cards, Sort::named(&self.sort.to_string()), Some(&self.chosen.to_string())) }
    }

    fn set_engine(mut self: Pin<&mut Self>, engine: QString) {
        if self.engine != engine {
            hub().look_up_voices(&engine.to_string());
            self.as_mut().rust_mut().engine = engine;
            self.as_mut().engine_changed();
            self.renew();
        }
    }

    fn set_chosen(mut self: Pin<&mut Self>, chosen: QString) {
        if self.chosen != chosen {
            self.as_mut().rust_mut().chosen = chosen;
            self.as_mut().chosen_changed();
            self.renew();
        }
    }

    fn set_sort(mut self: Pin<&mut Self>, sort: QString) {
        if self.sort != sort {
            self.as_mut().rust_mut().sort = sort;
            self.as_mut().sort_changed();
            self.renew();
        }
    }

    fn hear(&self, key: &QString, words: &QString) {
        let voice = VoiceChoice {
            engine: self.engine.to_string(),
            voice: key.to_string(),
            shift: 0.0,
            pace: 1.0,
            chosen_by_player: false,
        };
        let text = Some(words.to_string()).filter(|words| !words.trim().is_empty());
        hub().send(Request::Hear { voice, text });
    }
}
