//! Choosing the game.

use std::fs;

use base64::Engine as _;
use base64::prelude::BASE64_STANDARD;
use cxx_qt_lib::{QString, QUrl, QVariant};
use locutura_protocol::{Answer, Request};

use super::shows_a_view;
use super::value::path;
use crate::hub::hub;
use crate::model::play::{View, view};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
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
        /// Reads the window with this key, with this profile or, without one, with the one that fits.
        #[qinvokable]
        fn watch(self: &Play, key: &QString, profile: &QString);
        /// Saves a picture of the game to a file, in its full size.
        #[qinvokable]
        #[cxx_name = "savePicture"]
        fn save_picture(self: &Play, file: &QUrl);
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

    fn watch(&self, key: &QString, profile: &QString) {
        if let Ok(target) = key.to_string().parse() {
            let profile = Some(profile.to_string()).filter(|profile| !profile.is_empty());
            hub().send(Request::Watch { target, profile });
        }
    }

    fn save_picture(&self, file: &QUrl) {
        let Some(file) = path(file) else { return };
        hub().ask(Request::Picture { widest: u32::MAX }, move |hub, answer| {
            let saved = match answer {
                Ok(Answer::Picture { png }) => BASE64_STANDARD
                    .decode(png)
                    .map_err(|why| why.to_string())
                    .and_then(|png| fs::write(&file, png).map_err(|why| why.to_string()))
                    .map_err(|why| format!("{} could not be written: {why}.", file.display())),
                Ok(_) => return,
                Err(why) => Err(why),
            };
            if let Err(why) = saved {
                hub.notice(why);
            }
        });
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
