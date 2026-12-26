//! Choosing the game, and what stands in the way of reading it.

use locutura_core::Profile;
use locutura_protocol::Target;
use serde::Serialize;

use super::engines::lacks_essentials;
use super::known::{Connection, Known};
use super::words::Choice;

/// What the page shows besides the line that is being spoken.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// The windows that could be read.
    pub targets: Vec<Row>,
    /// Which profile to read them with: the one that fits, or one of these. Empty if there is nothing to choose.
    pub profiles: Vec<Choice>,
    /// Whether the reader is there, so that it can be asked for them.
    pub connected: bool,
    /// What stands in the way, the most important first.
    pub obstacles: Vec<Obstacle>,
    /// What would make it better although nothing stands in the way.
    pub advice: Vec<Obstacle>,
    /// How long it takes from the letters to the voice. Empty as long as nobody knows.
    pub delay: String,
}

/// A window in the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The window's number, as text: numbers in QML have fewer digits than windows can have.
    pub key: String,
    /// What its title bar says.
    pub title: String,
    /// The program.
    pub program: String,
    /// Whether it is being read.
    pub watched: bool,
}

/// Something that stands in the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Obstacle {
    /// Its name, so that a list can tell them apart.
    pub key: &'static str,
    /// What is wrong.
    pub words: String,
    /// What the button says that helps. Empty if there is none.
    pub button: &'static str,
}

/// What the page shows now.
pub fn view(known: &Known) -> View {
    let connected = known.connection == Connection::Here;
    View {
        connected,
        targets: targets(known),
        profiles: profiles(known),
        obstacles: obstacles(known),
        advice: advice(known),
        delay: delay(known),
    }
}

/// The first word on a new game: who is in it can be looked up, and then nobody has a voice by chance.
fn advice(known: &Known) -> Vec<Obstacle> {
    let is_new = |profile: &Profile| profile.sources.is_empty() && profile.setting.is_none();
    let game = known.playing().filter(|profile| is_new(profile));
    game.map(|profile| Obstacle {
        key: "research",
        words: format!(
            "Nobody knows yet who is in “{}”. If you look it up, everybody gets a voice that suits them.",
            profile.title
        ),
        button: "Look it up…",
    })
    .into_iter()
    .collect()
}

fn profiles(known: &Known) -> Vec<Choice> {
    let games = known.games.iter().map(|game| Choice::new(&game.id, &game.title));
    if known.games.is_empty() {
        Vec::new()
    } else {
        [Choice::new("", "The one that fits")].into_iter().chain(games).collect()
    }
}

fn targets(known: &Known) -> Vec<Row> {
    let watched = known.status.target.as_ref();
    let row = |target: &Target| Row {
        key: target.id.to_string(),
        title: if target.title.is_empty() { "A window without a title".into() } else { target.title.clone() },
        program: target.program.clone(),
        watched: watched.is_some_and(|watched| watched.id == target.id),
    };
    // The one that is being read may be missing in the list, which is only made when somebody asks.
    let missing = watched.filter(|watched| known.targets.iter().all(|target| target.id != watched.id));
    missing.into_iter().chain(&known.targets).map(row).collect()
}

fn obstacles(known: &Known) -> Vec<Obstacle> {
    let status = &known.status;
    let mut found = Vec::new();
    if lacks_essentials(known) {
        found.push(Obstacle {
            key: "files",
            words: "Locutura cannot read letters yet. What it needs for that has to be fetched once.".into(),
            button: "See what is missing",
        });
    }
    if !known.engines.is_empty() && !known.can_speak() {
        found.push(Obstacle {
            key: "voices",
            words: "There is no voice on this computer yet, so nothing can be read aloud.".into(),
            button: "Choose voices",
        });
    }
    if status.target.is_some() && !status.has_text_box {
        found.push(Obstacle {
            key: "box",
            words:
                "Locutura does not know yet where this game writes its text. Let the game show a line, then \
                    mark the text box."
                    .into(),
            button: "Mark the text box…",
        });
    }
    if !status.trouble.is_empty() {
        let button = if status.target.is_some() { "Try again" } else { "" };
        found.push(Obstacle { key: "trouble", words: status.trouble.clone(), button });
    }
    found
}

fn delay(known: &Known) -> String {
    match known.status.delay_ms {
        None => String::new(),
        Some(delay) => {
            format!("The voice follows the letters after {:.1} seconds.", f64::from(delay) / 1000.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use locutura_core::Source;
    use locutura_protocol::{Download, EngineEntry};

    use super::*;

    fn target(id: u64) -> Target {
        Target { id, title: format!("Game {id}"), program: "game.exe".into(), process: 1 }
    }

    #[test]
    fn a_game_that_is_being_read_is_listed_even_if_the_list_is_old() {
        let mut known = Known { targets: vec![target(1), target(2)], ..Known::default() };
        known.status.target = Some(target(3));
        let rows = view(&known).targets;
        assert_eq!(rows.iter().map(|row| row.key.as_str()).collect::<Vec<_>>(), ["3", "1", "2"]);
        assert!(rows[0].watched && !rows[1].watched);
    }

    #[test]
    fn a_game_can_be_read_with_the_profile_of_another() {
        let mut known = Known::default();
        assert_eq!(view(&known).profiles, []);
        known.games.push(locutura_protocol::ProfileEntry { id: "one".into(), title: "One".into(), cast: 0 });
        let keys: Vec<_> = view(&known).profiles.into_iter().map(|choice| choice.key).collect();
        assert_eq!(keys, ["", "one"]);
    }

    #[test]
    fn a_new_game_can_be_looked_up_and_a_known_one_need_not_be() {
        let mut known = Known::default();
        assert!(view(&known).advice.is_empty(), "there is no game");
        let mut profile = Profile { id: "one".into(), title: "Lantern Harbour".into(), ..Profile::default() };
        known.status.profile = Some("one".into());
        known.profiles.insert("one".into(), profile.clone());
        let advice = view(&known).advice;
        assert!(advice[0].words.contains("Lantern Harbour") && advice[0].key == "research");
        let (name, address, licence) = ("A database".into(), String::new(), String::new());
        profile.sources.push(Source { name, address, licence });
        known.profiles.insert("one".into(), profile);
        assert_eq!(view(&known).advice, []);
    }

    #[test]
    fn everything_that_stands_in_the_way_comes_with_a_way_out() {
        let mut known = Known::default();
        assert!(view(&known).obstacles.is_empty(), "nobody is told off before they have done anything");
        let engine = EngineEntry {
            id: "e".into(),
            name: "E".into(),
            summary: String::new(),
            ready: false,
            needs: Some("voices".into()),
        };
        known.engines.push(engine);
        known.downloads.push(Download {
            id: "eyes".into(),
            name: "Reading".into(),
            purpose: String::new(),
            from: "example.org".into(),
            bytes: 1,
            licence: "MIT".into(),
            here: false,
            essential: true,
            shipped: false,
        });
        known.status.target = Some(target(1));
        known.status.trouble = "The game is minimised.".into();
        let found = view(&known).obstacles;
        assert_eq!(
            found.iter().map(|one| one.key).collect::<Vec<_>>(),
            ["files", "voices", "box", "trouble"]
        );
        assert!(found.iter().all(|one| !one.button.is_empty()));
    }

    #[test]
    fn the_delay_is_said_in_seconds() {
        let mut known = Known::default();
        known.status.delay_ms = Some(640);
        assert_eq!(view(&known).delay, "The voice follows the letters after 0.6 seconds.");
    }
}
