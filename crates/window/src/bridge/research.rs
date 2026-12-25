//! Finding out more about a game.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use locutura_protocol::{Answer, Request};
use serde::Serialize;

use super::shows_a_view;
use crate::hub::hub;
use crate::model::research::{self, Found, found};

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
        #[qproperty(QString, game, READ, WRITE = set_game, NOTIFY)]
        type Research = super::ResearchRust;

        /// About which game, by the id of its profile. Empty for a game that is not remembered yet.
        #[cxx_name = "setGame"]
        fn set_game(self: Pin<&mut Research>, game: QString);
        /// Looks for games with this title.
        #[qinvokable]
        fn search(self: Pin<&mut Research>, title: &QString);
        /// Puts what a source knows about one of those that were found into the profile.
        #[qinvokable]
        fn take(self: Pin<&mut Research>, key: &QString);
        /// Asks for the question that can be pasted into a chat.
        #[qinvokable]
        fn question(self: Pin<&mut Research>, title: &QString);
        /// Puts what the chat has answered into the profile.
        #[qinvokable]
        fn answer(self: Pin<&mut Research>, title: &QString, text: &QString);

        /// Something new is known about this game.
        #[qsignal]
        fn found(self: Pin<&mut Research>, game: QString);
    }

    impl cxx_qt::Initialize for Research {}
    impl cxx_qt::Threading for Research {}
}

/// Finding out more about a game.
#[derive(Default)]
pub struct ResearchRust {
    view: QVariant,
    shown: Option<View>,
    game: QString,
    /// What is being done, or an empty string.
    busy: &'static str,
    results: Vec<Found>,
    /// Whether anybody has searched, so that an empty list means something.
    searched: bool,
    question: String,
    trouble: String,
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    about: research::View,
    busy: &'static str,
    results: Vec<Found>,
    nothing: bool,
    question: String,
    trouble: String,
}

shows_a_view!(qobject::Research);

impl qobject::Research {
    fn current(&self) -> View {
        View {
            about: research::view(&hub().known(), &self.game.to_string()),
            busy: self.busy,
            results: self.results.clone(),
            nothing: self.searched && self.results.is_empty() && self.busy.is_empty(),
            question: self.question.clone(),
            trouble: self.trouble.clone(),
        }
    }

    fn set_game(mut self: Pin<&mut Self>, game: QString) {
        if self.game != game {
            let mut fields = self.as_mut().rust_mut();
            fields.game = game;
            fields.results.clear();
            fields.searched = false;
            fields.question.clear();
            fields.trouble.clear();
            self.as_mut().game_changed();
            self.renew();
        }
    }

    fn ask(
        mut self: Pin<&mut Self>,
        busy: &'static str,
        request: Request,
        then: impl FnOnce(Pin<&mut Self>, Answer) + Send + 'static,
    ) {
        let mut fields = self.as_mut().rust_mut();
        fields.busy = busy;
        fields.trouble.clear();
        let thread = self.qt_thread();
        hub().ask(request, move |_, answer| {
            let _ = thread.queue(move |mut research| {
                research.as_mut().rust_mut().busy = "";
                match answer {
                    Ok(answer) => then(research.as_mut(), answer),
                    Err(why) => research.as_mut().rust_mut().trouble = why,
                }
                research.renew();
            });
        });
        self.renew();
    }

    fn profile(&self) -> Option<String> {
        Some(self.game.to_string()).filter(|game| !game.is_empty())
    }

    fn search(self: Pin<&mut Self>, title: &QString) {
        let title = title.to_string();
        if title.trim().is_empty() {
            return;
        }
        self.ask("Searching…", Request::SearchGames { title }, |research, answer| {
            if let Answer::Games { games } = answer {
                let mut fields = research.rust_mut();
                fields.results = found(&games);
                fields.searched = true;
            }
        });
    }

    fn take(self: Pin<&mut Self>, key: &QString) {
        let request = Request::Research { key: key.to_string(), profile: self.profile() };
        self.ask("Finding out who is in it…", request, |research, answer| research.taken(&answer));
    }

    fn question(self: Pin<&mut Self>, title: &QString) {
        self.ask("", Request::ResearchQuestion { title: title.to_string() }, |research, answer| {
            if let Answer::Question { text } = answer {
                research.rust_mut().question = text;
            }
        });
    }

    fn answer(self: Pin<&mut Self>, title: &QString, text: &QString) {
        let request = Request::ResearchAnswer {
            title: title.to_string(),
            text: text.to_string(),
            profile: self.profile(),
        };
        self.ask("Reading the answer…", request, |research, answer| research.taken(&answer));
    }

    fn taken(mut self: Pin<&mut Self>, answer: &Answer) {
        let Answer::Profile { profile } = answer else { return };
        let game = QString::from(&profile.id);
        let mut fields = self.as_mut().rust_mut();
        fields.results.clear();
        fields.searched = false;
        fields.question.clear();
        hub().learn(answer);
        self.found(game);
    }
}
