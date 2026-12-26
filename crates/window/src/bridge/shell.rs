//! What surrounds the pages, and the only object that opens the connection to the reader.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use locutura_protocol::Request;

use super::value::to_qml;
use crate::client::Client;
use crate::desktop;
use crate::hub::{self, Happening, hub};
use crate::model::shell::{View, view};
use crate::remembered::Remembered;
use crate::single::{Call, wait_for_others};
use crate::start::{remove_everything, start_reader};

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
        type Shell = super::ShellRust;

        /// The shortcut for the panel was pressed.
        #[qsignal]
        #[cxx_name = "togglePanel"]
        fn toggle_panel(self: Pin<&mut Shell>);

        /// Somebody has started the program a second time and wants to see the window.
        #[qsignal]
        #[cxx_name = "comeForward"]
        fn come_forward(self: Pin<&mut Shell>);

        /// Something is worth saying that belongs to no page.
        #[qsignal]
        fn notice(self: Pin<&mut Shell>, words: QString);

        /// The reader has ended, and the window may do the same.
        #[qsignal]
        fn finished(self: Pin<&mut Shell>);

        /// Looks for the reader again, after it has gone away.
        #[qinvokable]
        #[cxx_name = "connectAgain"]
        fn connect_again(self: &Shell);

        /// What is wrong with the way in which Qt talks to the desktop, by the name of its plugin. Empty if
        /// nothing is.
        #[qinvokable]
        #[cxx_name = "desktopTrouble"]
        fn desktop_trouble(self: &Shell, plugin: &QString) -> QString;

        /// Whether anybody can see the pages.
        #[qinvokable]
        #[cxx_name = "setLooking"]
        fn set_looking(self: &Shell, looking: bool);

        /// Quiet, or no longer.
        #[qinvokable]
        #[cxx_name = "togglePause"]
        fn toggle_pause(self: &Shell);

        /// Everything that Locutura has stored is gone, or `why` says what is not.
        #[qsignal]
        fn removed(self: Pin<&mut Shell>, why: QString);

        /// Ends the reader and deletes everything that Locutura has stored, perhaps except for the profiles.
        /// `removed` follows.
        #[qinvokable]
        #[cxx_name = "removeEverything"]
        fn remove_everything(self: Pin<&mut Shell>, keep_profiles: bool);

        /// Ends the reader; `finished` follows.
        #[qinvokable]
        fn quit(self: Pin<&mut Shell>);

        /// Whether the first steps have been taken, or left out.
        #[qinvokable]
        #[cxx_name = "isSettledIn"]
        fn is_settled_in(self: &Shell) -> bool;

        /// Whether the player knows that closing the window does not end the reading.
        #[qinvokable]
        #[cxx_name = "knowsAboutClosing"]
        fn knows_about_closing(self: &Shell) -> bool;

        /// Now they do.
        #[qinvokable]
        #[cxx_name = "toldAboutClosing"]
        fn told_about_closing(self: &Shell);

        /// Whether the panel has a place of its own already.
        #[qinvokable]
        #[cxx_name = "hasPanelPlace"]
        fn has_panel_place(self: &Shell) -> bool;

        /// Where that is, from the left.
        #[qinvokable]
        #[cxx_name = "panelX"]
        fn panel_x(self: &Shell) -> i32;

        /// And from the top.
        #[qinvokable]
        #[cxx_name = "panelY"]
        fn panel_y(self: &Shell) -> i32;

        /// Remembers it.
        #[qinvokable]
        #[cxx_name = "placePanel"]
        fn place_panel(self: &Shell, x: i32, y: i32);
    }

    impl cxx_qt::Initialize for Shell {}
    impl cxx_qt::Threading for Shell {}
}

/// What surrounds the pages.
#[derive(Default)]
pub struct ShellRust {
    view: QVariant,
    shown: Option<View>,
}

impl cxx_qt::Initialize for qobject::Shell {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        let tell = move |event| {
            // If the window is gone, nobody needs to know any more.
            let _ = thread.queue(|_| hub().handle(event));
        };
        let client = Client::new(locutura_protocol::address(), start_reader, tell);
        let hub = hub::open(client, Remembered::load(&locutura_protocol::home()));

        let thread = self.qt_thread();
        hub.listen(move |happening| {
            let told = match happening {
                Happening::Changed => thread.queue(Self::renew),
                Happening::TogglePanel => thread.queue(Self::toggle_panel),
                Happening::Notice(words) => {
                    let words = words.clone();
                    thread.queue(move |shell| shell.notice(QString::from(&words)))
                }
            };
            told.is_ok()
        });
        let thread = self.qt_thread();
        // Without this a second window opens, which is a nuisance and no more.
        let _ = wait_for_others(move |call| {
            let answer = match call {
                Call::Come => Self::come_forward,
                Call::Leave => Self::finished,
            };
            drop(thread.queue(answer));
        });

        self.renew();
        hub.connect();
    }
}

impl qobject::Shell {
    fn renew(mut self: Pin<&mut Self>) {
        let view = view(&hub().known());
        if self.shown.as_ref() == Some(&view) {
            return;
        }
        let mut fields = self.as_mut().rust_mut();
        fields.view = to_qml(&view);
        fields.shown = Some(view);
        self.view_changed();
    }

    fn connect_again(&self) {
        hub().connect_again();
    }

    fn desktop_trouble(&self, plugin: &QString) -> QString {
        QString::from(desktop::trouble(&plugin.to_string()))
    }

    fn set_looking(&self, looking: bool) {
        hub().set_looking(looking);
    }

    fn toggle_pause(&self) {
        let paused = hub().known().status.paused;
        hub().send(if paused { Request::Resume } else { Request::Pause });
    }

    fn quit(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        // Whether it has heard us or was gone already, there is nothing left to wait for.
        hub().ask(Request::Quit, move |_, _| drop(thread.queue(Self::finished)));
    }

    fn remove_everything(self: Pin<&mut Self>, keep_profiles: bool) {
        // From now on nothing is written down any more, or it would be there again at once.
        hub().forget();
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let why = remove_everything(keep_profiles).err().unwrap_or_default();
            let _ = thread.queue(move |shell| shell.removed(QString::from(&why)));
        });
    }

    fn is_settled_in(&self) -> bool {
        hub().remembered().settled_in
    }

    fn knows_about_closing(&self) -> bool {
        hub().remembered().told_about_closing
    }

    fn told_about_closing(&self) {
        hub().remember(|window| window.told_about_closing = true);
    }

    fn has_panel_place(&self) -> bool {
        hub().remembered().panel.is_some()
    }

    fn panel_x(&self) -> i32 {
        hub().remembered().panel.unwrap_or_default().0
    }

    fn panel_y(&self) -> i32 {
        hub().remembered().panel.unwrap_or_default().1
    }

    fn place_panel(&self, x: i32, y: i32) {
        hub().remember(|window| window.panel = Some((x, y)));
    }
}
