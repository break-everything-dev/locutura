//! The first start.

use core::pin::Pin;

use cxx_qt::CxxQtType as _;
use cxx_qt_lib::QVariant;
use locutura_protocol::Request;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::first_run::{View, length, view};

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
        type Welcome = super::WelcomeRust;

        /// The first steps are over, or the player does without them.
        #[qsignal]
        fn finished(self: Pin<&mut Welcome>);

        /// Fetches everything that is needed.
        #[qinvokable]
        #[cxx_name = "fetchAll"]
        fn fetch_all(self: &Welcome);
        /// The next step, whether this one is done or not. After the last one `finished` follows.
        #[qinvokable]
        fn next(self: Pin<&mut Welcome>);
        /// Back to a step, counted from 0.
        #[qinvokable]
        #[cxx_name = "goTo"]
        fn go_to(self: Pin<&mut Welcome>, step: i32);
        /// Leaves out all that is left.
        #[qinvokable]
        fn finish(self: Pin<&mut Welcome>);
    }

    impl cxx_qt::Initialize for Welcome {}
    impl cxx_qt::Threading for Welcome {}
}

/// The first start.
#[derive(Default)]
pub struct WelcomeRust {
    view: QVariant,
    shown: Option<View>,
    step: usize,
}

shows_a_view!(qobject::Welcome);

impl qobject::Welcome {
    fn current(&self) -> View {
        view(&hub().known(), self.step)
    }

    fn fetch_all(&self) {
        let downloads = self.current().downloads;
        for download in downloads.into_iter().filter(|download| !download.coming) {
            hub().send(Request::Fetch { id: download.key });
        }
    }

    fn next(mut self: Pin<&mut Self>) {
        if self.step + 1 >= length(&hub().known()) {
            return self.finish();
        }
        self.as_mut().rust_mut().step += 1;
        self.renew();
    }

    fn go_to(mut self: Pin<&mut Self>, step: i32) {
        self.as_mut().rust_mut().step =
            usize::try_from(step).unwrap_or_default().min(length(&hub().known()) - 1);
        self.renew();
    }

    fn finish(self: Pin<&mut Self>) {
        hub().remember(|window| window.settled_in = true);
        self.finished();
    }
}
