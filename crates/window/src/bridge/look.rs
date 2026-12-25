//! Colours, the size of the letters, and how much may move.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::QVariant;
use serde::Serialize;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::colours::{Palette, palette};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(bool, system_dark, cxx_name = "systemDark", READ, WRITE = set_system_dark, NOTIFY)]
        type Look = super::LookRust;

        #[cxx_name = "setSystemDark"]
        fn set_system_dark(self: Pin<&mut Look>, dark: bool);
    }

    impl cxx_qt::Initialize for Look {}
    impl cxx_qt::Threading for Look {}
}

/// How the window looks.
#[derive(Default)]
pub struct LookRust {
    view: QVariant,
    shown: Option<View>,
    system_dark: bool,
}

/// What `Theme.qml` makes its colours and sizes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    colours: &'static Palette,
    letters: f32,
    less_motion: bool,
}

shows_a_view!(qobject::Look);

impl qobject::Look {
    fn current(&self) -> View {
        let hub = hub();
        let window = &hub.known().settings.window;
        View {
            colours: palette(window.theme, self.system_dark),
            letters: window.letters,
            less_motion: window.less_motion,
        }
    }

    fn set_system_dark(mut self: Pin<&mut Self>, dark: bool) {
        if self.system_dark != dark {
            self.as_mut().rust_mut().system_dark = dark;
            self.as_mut().system_dark_changed();
            self.renew();
        }
    }
}
