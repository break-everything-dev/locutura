//! The settings.

use cxx_qt_lib::{QString, QVariant};
use locutura_protocol::Request;
use serde_json::Value;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::settings::{View, used_for, view};
use crate::model::shortcuts::{Pressed, pressed};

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
        type Preferences = super::PreferencesRust;

        /// Asks for the few things that only this page needs: loudspeakers, hosts, whether there is a key.
        #[qinvokable]
        #[cxx_name = "lookUp"]
        fn look_up(self: &Preferences);
        /// Sets a switch.
        #[qinvokable]
        #[cxx_name = "switchTo"]
        fn switch_to(self: &Preferences, key: &QString, on: bool);
        /// Sets a slider.
        #[qinvokable]
        fn slide(self: &Preferences, key: &QString, number: f64);
        /// Sets a choice or a text.
        #[qinvokable]
        fn write(self: &Preferences, key: &QString, value: &QString);
        /// Records a shortcut from Qt's key and modifiers. Returns nothing while only Shift or the like is
        /// held, `ok` when the shortcut is set, and otherwise why it cannot be used.
        #[qinvokable]
        fn record(self: &Preferences, key: &QString, pressed: i32, modifiers: i32) -> QString;
        /// Keeps the key of the assistant, or forgets it if it is empty.
        #[qinvokable]
        #[cxx_name = "saveKey"]
        fn save_key(self: &Preferences, key: &QString);
    }

    impl cxx_qt::Initialize for Preferences {}
    impl cxx_qt::Threading for Preferences {}
}

/// The settings.
#[derive(Default)]
pub struct PreferencesRust {
    view: QVariant,
    shown: Option<View>,
}

shows_a_view!(qobject::Preferences);

impl qobject::Preferences {
    fn current(&self) -> View {
        view(&hub().known())
    }

    fn look_up(&self) {
        for question in [Request::Devices, Request::Hosts, Request::HasKey, Request::Engines] {
            hub().send(question);
        }
    }

    fn switch_to(&self, key: &QString, on: bool) {
        hub().set_named(&key.to_string(), Value::from(on));
    }

    fn slide(&self, key: &QString, number: f64) {
        hub().set_named(&key.to_string(), Value::from(number));
    }

    fn write(&self, key: &QString, value: &QString) {
        hub().set_named(&key.to_string(), Value::from(value.to_string()));
    }

    fn record(&self, key: &QString, pressed: i32, modifiers: i32) -> QString {
        let key = key.to_string();
        let shortcut = match self::pressed(pressed, modifiers) {
            Pressed::NotYet => return QString::default(),
            Pressed::Refused(why) => return QString::from(why),
            Pressed::Taken(shortcut) => shortcut,
        };
        let taken = used_for(&hub().known().settings, &shortcut, &key);
        if let Some(title) = taken {
            return QString::from(&format!("{shortcut} is already used for “{title}”."));
        }
        hub().set_named(&key, Value::from(shortcut));
        QString::from("ok")
    }

    fn save_key(&self, key: &QString) {
        let key = Some(key.to_string()).filter(|key| !key.is_empty());
        hub().send(Request::SaveKey { key });
        hub().send(Request::HasKey);
    }
}
