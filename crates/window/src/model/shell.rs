//! What surrounds the pages: the column on the left, what the reader is up to, the icon next to the clock.

use serde::Serialize;

use super::cast;
use super::known::{Connection, Known};
use super::words::{capital, count};

/// What surrounds the pages.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// The pages.
    pub pages: Vec<Page>,
    /// Whether the reader listens.
    pub connected: bool,
    /// What is wrong with the reader. Empty if it listens, or if it is still being looked for.
    pub trouble: String,
    /// What the button says that helps.
    pub button: &'static str,
    /// What the icon next to the clock says under the mouse.
    pub tip: String,
    /// What the menu of that icon offers for quiet.
    pub pause: &'static str,
}

/// A page in the column on the left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Page {
    /// Its name.
    pub key: &'static str,
    /// Its title.
    pub title: &'static str,
    /// How things stand there.
    pub note: String,
}

/// What surrounds the pages now.
pub fn view(known: &Known) -> View {
    let title = known.playing().map(|profile| profile.title.clone()).filter(|title| !title.is_empty());
    let title = title.or_else(|| known.status.target.as_ref().map(|target| target.title.clone()));
    let page = |key, title, note| Page { key, title, note };
    let cast = known.profiles.get(&cast::game(known, "")).map(cast::summary);
    let here = known.engines.iter().filter(|engine| engine.ready).count();
    let (trouble, button) = match &known.connection {
        Connection::Looking | Connection::Here => (String::new(), ""),
        Connection::Ended => ("The reader has ended, so nothing is read aloud.".to_owned(), "Start it again"),
        Connection::Unreachable(why) => (why.clone(), "Try again"),
    };
    let tip = match &title {
        Some(title) if known.status.paused => format!("Locutura is paused ({title})"),
        Some(title) => format!("Locutura is reading {title}"),
        None => "Locutura".to_owned(),
    };
    View {
        pages: vec![
            page("play", "Play", title.unwrap_or_else(|| "No game yet".into())),
            page("cast", "Cast", cast.unwrap_or_else(|| "Nobody yet".into())),
            page("voices", "Voices", capital(&format!("{} here", count(here, "engine")))),
            page(
                "settings",
                "Settings",
                if known.settings.offline { "Offline".into() } else { String::new() },
            ),
        ],
        connected: known.connection == Connection::Here,
        trouble,
        button,
        tip,
        pause: if known.status.paused { "Go on reading" } else { "Pause" },
    }
}

#[cfg(test)]
mod tests {
    use locutura_protocol::Target;

    use super::*;

    #[test]
    fn a_reader_that_has_ended_can_be_started_again() {
        let mut known = Known::default();
        assert_eq!(view(&known).trouble, "", "nobody is alarmed while it is still being looked for");
        known.connection = Connection::Ended;
        assert_eq!(view(&known).button, "Start it again");
        known.connection = Connection::Unreachable("It is missing.".into());
        assert_eq!(view(&known).trouble, "It is missing.");
    }

    #[test]
    fn the_icon_says_what_is_being_read() {
        let mut known = Known::default();
        assert_eq!(view(&known).tip, "Locutura");
        known.status.target =
            Some(Target { id: 1, title: "The Lantern House".into(), program: String::new(), process: 1 });
        assert_eq!(view(&known).tip, "Locutura is reading The Lantern House");
        known.status.paused = true;
        assert_eq!(view(&known).pause, "Go on reading");
    }
}
