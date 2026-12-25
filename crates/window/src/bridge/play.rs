//! Choosing the game.

use cxx_qt_lib::{QString, QVariant};
use locutura_protocol::Request;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::play::{View, view};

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
        type Play = super::PlayRust;

        /// Looks which windows there are.
        #[qinvokable]
        #[cxx_name = "lookAgain"]
        fn look_again(self: &Play);
        /// Reads the window with this key.
        #[qinvokable]
        fn watch(self: &Play, key: &QString);
        /// Stops reading it.
        #[qinvokable]
        fn leave(self: &Play);
        /// Tries the same window once more.
        #[qinvokable]
        #[cxx_name = "tryAgain"]
        fn try_again(self: &Play);
    }

    impl cxx_qt::Initialize for Play {}
    impl cxx_qt::Threading for Play {}
}

/// Choosing the game.
#[derive(Default)]
pub struct PlayRust {
    view: QVariant,
    shown: Option<View>,
}

shows_a_view!(qobject::Play);

impl qobject::Play {
    fn current(&self) -> View {
        view(&hub().known())
    }

    fn look_again(&self) {
        hub().send(Request::Targets);
    }

    fn watch(&self, key: &QString) {
        if let Ok(target) = key.to_string().parse() {
            hub().send(Request::Watch { target, profile: None });
        }
    }

    fn leave(&self) {
        hub().send(Request::Leave);
    }

    fn try_again(&self) {
        let again = {
            let hub = hub();
            let status = &hub.known().status;
            status
                .target
                .as_ref()
                .map(|target| Request::Watch { target: target.id, profile: status.profile.clone() })
        };
        if let Some(request) = again {
            hub().send(request);
        }
    }
}
