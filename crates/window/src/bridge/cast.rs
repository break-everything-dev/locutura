//! Who is in the game, and what the player wants to be different about them.

use core::pin::Pin;
use std::path::PathBuf;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QUrl, QVariant};
use locutura_core::{CharacterId, VoiceChoice};
use locutura_protocol::{Answer, Request};

use super::shows_a_view;
use super::value::to_qml;
use crate::hub::hub;
use crate::model::cast::{self, Change, NARRATOR, View, change, pronounce, view};
use crate::model::now::wanted;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        type Cast = super::CastRust;

        /// The genders and ages that a sheet offers.
        #[qinvokable]
        fn choices(self: &Cast) -> QVariant;

        /// Shows the cast of this game.
        #[qinvokable]
        #[cxx_name = "chooseGame"]
        fn choose_game(self: Pin<&mut Cast>, key: &QString);
        /// Forgets the game that is shown, with everybody in it.
        #[qinvokable]
        #[cxx_name = "forgetGame"]
        fn forget_game(self: Pin<&mut Cast>);
        /// Takes a game over from a file, and shows it.
        #[qinvokable]
        #[cxx_name = "takeOver"]
        fn take_over(self: &Cast, file: &QUrl);
        /// Copies the game that is shown to a file. `passedOn` follows.
        #[qinvokable]
        #[cxx_name = "passOn"]
        fn pass_on(self: &Cast, file: &QUrl);
        /// The game is in the file.
        #[qsignal]
        #[cxx_name = "passedOn"]
        fn passed_on(self: Pin<&mut Cast>);
        /// Opens somebody's sheet. An empty key is the narrator's.
        #[qinvokable]
        fn open(self: Pin<&mut Cast>, key: &QString);
        /// Says a sentence in somebody's voice.
        #[qinvokable]
        fn hear(self: &Cast, key: &QString);

        // Everything below is about whoever's sheet is open.

        /// Another voice: `another`, `woman`, `man`, `younger` or `older`.
        #[qinvokable]
        fn recast(self: &Cast, wanted: &QString);
        /// This voice and no other.
        #[qinvokable]
        #[cxx_name = "chooseVoice"]
        fn choose_voice(self: &Cast, engine: &QString, voice: &QString);
        /// Nobody but the player may change the voice, or the reader may again.
        #[qinvokable]
        fn keep(self: &Cast, on: bool);
        #[qinvokable]
        #[cxx_name = "setGender"]
        fn set_gender(self: &Cast, key: &QString);
        #[qinvokable]
        #[cxx_name = "setAge"]
        fn set_age(self: &Cast, key: &QString);
        #[qinvokable]
        #[cxx_name = "setShift"]
        fn set_shift(self: &Cast, semitones: f64);
        #[qinvokable]
        #[cxx_name = "setPace"]
        fn set_pace(self: &Cast, pace: f64);
        /// The other names, with commas between them.
        #[qinvokable]
        #[cxx_name = "setAliases"]
        fn set_aliases(self: &Cast, names: &QString);
        #[qinvokable]
        #[cxx_name = "addManner"]
        fn add_manner(self: &Cast, words: &QString);
        #[qinvokable]
        #[cxx_name = "removeManner"]
        fn remove_manner(self: &Cast, key: &QString);
        /// Who tells the story.
        #[qinvokable]
        #[cxx_name = "setToldBy"]
        fn set_told_by(self: &Cast, key: &QString);
        /// They are not in the game.
        #[qinvokable]
        fn remove(self: Pin<&mut Cast>);

        /// How a word is said; with nothing in `sounds`, as it stands.
        #[qinvokable]
        fn pronounce(self: &Cast, word: &QString, sounds: &QString);
        /// Says a word as it would be pronounced, in the narrator's voice.
        #[qinvokable]
        #[cxx_name = "hearWord"]
        fn hear_word(self: &Cast, sounds: &QString);
    }

    impl cxx_qt::Initialize for Cast {}
    impl cxx_qt::Threading for Cast {}
}

/// The path of a file that a dialog has given us.
fn path(file: &QUrl) -> Option<PathBuf> {
    file.to_local_file().map(|path| PathBuf::from(path.to_string()))
}

/// Who is in the game.
#[derive(Default)]
pub struct CastRust {
    view: QVariant,
    shown: Option<View>,
    /// The game that somebody has chosen. Empty for the one that is being read.
    game: String,
    /// Whose sheet is open.
    open: String,
}

shows_a_view!(qobject::Cast);

impl qobject::Cast {
    fn game(&self) -> String {
        cast::game(&hub().known(), &self.game)
    }

    fn current(&self) -> View {
        view(&hub().known(), &self.game(), &self.open)
    }

    fn choices(&self) -> QVariant {
        to_qml(&cast::choices())
    }

    fn choose_game(mut self: Pin<&mut Self>, key: &QString) {
        self.as_mut().rust_mut().game = key.to_string();
        NARRATOR.clone_into(&mut self.as_mut().rust_mut().open);
        let missing = !hub().known().profiles.contains_key(&self.game);
        if missing {
            hub().send(Request::Profile { id: self.game.clone() });
        }
        self.renew();
    }

    fn forget_game(mut self: Pin<&mut Self>) {
        hub().send(Request::DeleteProfile { id: self.game() });
        hub().send(Request::Profiles);
        self.as_mut().rust_mut().game.clear();
        self.renew();
    }

    fn take_over(&self, file: &QUrl) {
        let Some(path) = path(file) else { return };
        let thread = self.qt_thread();
        hub().ask(Request::ImportProfile { path }, move |hub, answer| match answer {
            Ok(answer) => {
                hub.learn(&answer);
                hub.send(Request::Profiles);
                if let Answer::Profile { profile } = answer {
                    let _ = thread.queue(move |cast| cast.choose_game(&QString::from(&profile.id)));
                }
            }
            Err(why) => hub.notice(why),
        });
    }

    fn pass_on(&self, file: &QUrl) {
        let Some(path) = path(file) else { return };
        let thread = self.qt_thread();
        hub().ask(Request::ExportProfile { id: self.game(), path }, move |hub, answer| match answer {
            Ok(_) => drop(thread.queue(Self::passed_on)),
            Err(why) => hub.notice(why),
        });
    }

    fn open(mut self: Pin<&mut Self>, key: &QString) {
        self.as_mut().rust_mut().open = key.to_string();
        self.renew();
    }

    fn hear(&self, key: &QString) {
        let voice = self.voice_of(&key.to_string());
        if let Some(voice) = voice {
            hub().send(Request::Hear { voice, text: None });
        }
    }

    fn voice_of(&self, who: &str) -> Option<VoiceChoice> {
        let hub = hub();
        let known = hub.known();
        let profile = known.profiles.get(&self.game())?;
        known.voice_of(cast::voices_of(profile, who)?).cloned()
    }

    fn recast(&self, wanted: &QString) {
        let Some(wanted) = self::wanted(&wanted.to_string()) else { return };
        let character = (self.open != NARRATOR).then(|| CharacterId(self.open.clone()));
        hub().send(Request::Recast { profile: self.game(), character, wanted });
    }

    fn change(&self, wanted: Change) {
        let who = self.open.clone();
        let engine = hub().known().engine().map(|engine| engine.id.clone()).unwrap_or_default();
        hub().change_profile(&self.game(), move |profile| change(profile, &who, &engine, &wanted));
    }

    fn choose_voice(&self, engine: &QString, voice: &QString) {
        self.change(Change::Voice { engine: engine.to_string(), voice: voice.to_string() });
    }

    fn keep(&self, on: bool) {
        self.change(Change::Keep(on));
    }

    fn set_gender(&self, key: &QString) {
        self.change(Change::Gender(key.to_string()));
    }

    fn set_age(&self, key: &QString) {
        self.change(Change::Age(key.to_string()));
    }

    fn set_shift(&self, semitones: f64) {
        self.change(Change::Shift(semitones as f32));
    }

    fn set_pace(&self, pace: f64) {
        self.change(Change::Pace(pace as f32));
    }

    fn set_aliases(&self, names: &QString) {
        self.change(Change::Aliases(names.to_string()));
    }

    fn add_manner(&self, words: &QString) {
        self.change(Change::AddManner(words.to_string()));
    }

    fn remove_manner(&self, key: &QString) {
        if let Ok(place) = key.to_string().parse() {
            self.change(Change::RemoveManner(place));
        }
    }

    fn set_told_by(&self, key: &QString) {
        self.change(Change::ToldBy(key.to_string()));
    }

    fn remove(mut self: Pin<&mut Self>) {
        self.change(Change::Remove);
        NARRATOR.clone_into(&mut self.as_mut().rust_mut().open);
        self.renew();
    }

    fn pronounce(&self, word: &QString, sounds: &QString) {
        let (word, sounds) = (word.to_string(), sounds.to_string());
        hub().change_profile(&self.game(), move |profile| pronounce(profile, &word, &sounds));
    }

    fn hear_word(&self, sounds: &QString) {
        if let Some(voice) = self.voice_of(NARRATOR) {
            hub().send(Request::Hear { voice, text: Some(sounds.to_string()) });
        }
    }
}
