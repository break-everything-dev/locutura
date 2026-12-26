//! The first start: four steps at most, and each can be left out.

use serde::Serialize;

use super::engines::{Row, lacks_essentials, needed_first};
use super::known::{Connection, Known};
use super::words::{list, size};

/// The steps, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Fetch the voices.
    Voices,
    /// Choose the game.
    Game,
    /// Mark the text box.
    Box,
    /// Hear the first line.
    Listen,
}

const STEPS: [Step; 4] = [Step::Voices, Step::Game, Step::Box, Step::Listen];

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// The steps on the left.
    pub steps: Vec<Entry>,
    /// The one that is open. Empty as long as nobody knows with which one to begin.
    pub step: &'static str,
    /// Its title.
    pub title: &'static str,
    /// What to do.
    pub words: String,
    /// Whether it is done.
    pub done: bool,
    /// What the button says that leads on. Empty if there is nothing to go on to yet.
    pub next: &'static str,
    /// Whether it is the last one.
    pub last: bool,
    /// What has to be fetched, for the first step.
    pub downloads: Vec<Row>,
    /// "Fetch 118 MB", for all of them at once. Empty if there is nothing left to press.
    pub fetch: String,
}

/// A step on the left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// Its name.
    pub key: &'static str,
    /// Its title.
    pub title: &'static str,
    /// Whether it is done.
    pub done: bool,
    /// Whether it is open.
    pub open: bool,
}

impl Step {
    const fn key(self) -> &'static str {
        match self {
            Self::Voices => "voices",
            Self::Game => "game",
            Self::Box => "box",
            Self::Listen => "listen",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Voices => "Fetch the voices",
            Self::Game => "Choose the game",
            Self::Box => "Mark the text box",
            Self::Listen => "Listen",
        }
    }

    fn done(self, known: &Known) -> bool {
        match self {
            Self::Voices => can_begin(known) && needed_first(known).is_empty(),
            Self::Game => known.status.target.is_some(),
            Self::Box => known.status.has_text_box,
            Self::Listen => known.status.line.is_some(),
        }
    }

    fn words(self, known: &Known) -> String {
        match self {
            Self::Voices if self.done(known) => {
                "The voices are here. They stay on this computer, and so does \
                                                 everything they read."
                    .into()
            }
            Self::Voices if can_begin(known) => format!(
                "Locutura can speak already, but plainly. With these voices it sounds like people. They are \
                 fetched once, from {}, and then live on your computer.",
                origins(known)
            ),
            Self::Voices => format!(
                "Locutura reads with voices that live on your computer. They have to be fetched once, from {}.",
                origins(known)
            ),
            Self::Game => {
                "Start the game, then choose it here. Locutura only looks at its window; it changes \
                           nothing in the game."
                    .into()
            }
            Self::Box => {
                "Go to a place in the game where somebody is talking, so that a line can be seen. Then \
                          show Locutura where the text is, or let it look by itself."
                    .into()
            }
            Self::Listen => {
                let panel = &known.settings.shortcuts.panel;
                let panel = if panel.is_empty() { "a click on the icon next to the clock" } else { panel };
                format!(
                    "Go on in the game. The next line is read aloud. While you play, {panel} shows a small panel."
                )
            }
        }
    }
}

/// Whether a line could be read aloud now, however plainly.
fn can_begin(known: &Known) -> bool {
    known.can_speak() && !lacks_essentials(known)
}

fn origins(known: &Known) -> String {
    let mut hosts: Vec<String> = Vec::new();
    for download in &known.downloads {
        let needed = needed_first(known).iter().any(|row| row.key == download.id);
        if needed && !hosts.contains(&download.from) {
            hosts.push(download.from.clone());
        }
    }
    if hosts.is_empty() { "the internet".into() } else { list(&hosts) }
}

/// The steps that there are to take. Players get everything together with the program, and are not sent to
/// fetch what they have. Whoever has fetched something keeps the step, ticked off.
fn steps(known: &Known) -> Vec<Step> {
    let all_shipped = Step::Voices.done(known) && known.downloads.iter().all(|one| one.shipped || !one.here);
    STEPS.into_iter().filter(|step| *step != Step::Voices || !all_shipped).collect()
}

/// Before the reader has said what is on this computer, nobody knows which step comes first. What is in the
/// way of the reader itself is said above the page.
fn waiting(known: &Known) -> Option<View> {
    let coming = matches!(known.connection, Connection::Looking | Connection::Here);
    let words = if coming { "Locutura is starting. This takes a moment." } else { "" };
    let unknown = known.engines.is_empty() || known.downloads.is_empty();
    unknown.then(|| View { title: "Welcome", words: words.into(), ..View::default() })
}

/// What the page shows while somebody is at a step, counted from 0.
pub fn view(known: &Known, at: usize) -> View {
    if let Some(view) = waiting(known) {
        return view;
    }
    let steps = steps(known);
    let step = steps[at.min(steps.len() - 1)];
    let entry =
        |one: &Step| Entry { key: one.key(), title: one.title(), done: one.done(known), open: *one == step };
    let downloads = if step == Step::Voices { needed_first(known) } else { Vec::new() };
    let waiting: u64 = known
        .downloads
        .iter()
        .filter(|download| downloads.iter().any(|row| row.key == download.id && !row.coming))
        .map(|download| download.bytes)
        .sum();
    View {
        steps: steps.iter().map(entry).collect(),
        step: step.key(),
        title: step.title(),
        words: step.words(known),
        done: step.done(known),
        next: match step {
            Step::Listen => "Finish",
            Step::Voices if can_begin(known) => "Go on",
            _ if step.done(known) => "Go on",
            Step::Voices if !downloads.is_empty() && downloads.iter().all(|row| row.coming) => {
                "Go on meanwhile"
            }
            _ => "Leave this out",
        },
        last: step == Step::Listen,
        fetch: if waiting == 0 { String::new() } else { format!("Fetch {}", size(waiting)) },
        downloads,
    }
}

/// How many steps there are.
pub fn length(known: &Known) -> usize {
    steps(known).len()
}

#[cfg(test)]
mod tests {
    use locutura_protocol::{Download, EngineEntry, Target};

    use super::super::known::Fetching;
    use super::*;

    fn known() -> Known {
        Known {
            engines: vec![EngineEntry {
                id: "e".into(),
                name: "E".into(),
                summary: String::new(),
                ready: false,
                needs: Some("voices".into()),
            }],
            downloads: vec![Download {
                id: "voices".into(),
                name: "Voices".into(),
                purpose: String::new(),
                from: "example.org".into(),
                bytes: 86_000_000,
                licence: "MIT".into(),
                here: false,
                essential: false,
                shipped: false,
            }],
            ..Known::default()
        }
    }

    #[test]
    fn nothing_is_fetched_before_people_know_how_much_and_from_whom() {
        let view = view(&known(), 0);
        assert!(view.words.contains("example.org"), "{}", view.words);
        assert_eq!(view.fetch, "Fetch 86 MB");
        assert!(!view.done);
    }

    #[test]
    fn whoever_gets_everything_with_the_program_begins_with_the_game() {
        let mut known = known();
        known.engines[0].ready = true;
        (known.downloads[0].here, known.downloads[0].shipped) = (true, true);
        let keys = |known: &Known| view(known, 0).steps.iter().map(|one| one.key).collect::<Vec<_>>();
        assert_eq!(keys(&known), ["game", "box", "listen"]);
        assert_eq!((view(&known, 0).step, length(&known)), ("game", 3));
        known.downloads[0].shipped = false;
        assert_eq!(keys(&known).len(), 4, "a step that somebody has taken does not vanish under their feet");
    }

    #[test]
    fn no_step_is_shown_before_it_is_known_which_one_is_first() {
        let known = known();
        for (engines, downloads) in [(vec![], vec![]), (vec![], known.downloads), (known.engines, vec![])] {
            let view = view(&Known { engines, downloads, ..Known::default() }, 0);
            assert_eq!((view.step, view.next, view.steps.len()), ("", "", 0));
            assert!(!view.last, "the steps can still be left out");
        }
    }

    #[test]
    fn the_good_voices_are_offered_even_if_a_plain_one_can_speak() {
        let mut known = known();
        let plain = EngineEntry { id: "plain".into(), ready: true, needs: None, ..known.engines[0].clone() };
        known.engines.push(plain);
        let view = view(&known, 0);
        assert_eq!((view.fetch.as_str(), view.next, view.done), ("Fetch 86 MB", "Go on", false));
        assert!(view.words.contains("sounds like people"), "{}", view.words);
    }

    #[test]
    fn nobody_has_to_wait_for_a_download() {
        let mut known = known();
        assert_eq!(view(&known, 0).next, "Leave this out");
        let fetching = Fetching { done: 1, total: 86_000_000, trouble: String::new() };
        known.fetching.insert("voices".into(), fetching);
        assert_eq!(view(&known, 0).next, "Go on meanwhile");
        known.engines[0].ready = true;
        known.downloads[0].here = true;
        assert_eq!(view(&known, 0).next, "Go on");
    }

    #[test]
    fn steps_tick_themselves_off() {
        let mut known = known();
        known.engines[0].ready = true;
        known.downloads[0].here = true;
        known.status.target =
            Some(Target { id: 1, title: String::new(), program: String::new(), process: 1 });
        let view = view(&known, 2);
        assert_eq!(view.steps.iter().map(|one| one.done).collect::<Vec<_>>(), [true, true, false, false]);
        assert!(view.steps[2].open);
    }

    #[test]
    fn a_player_who_has_switched_the_shortcut_off_is_not_told_to_press_it() {
        let mut known = known();
        known.settings.shortcuts.panel.clear();
        assert!(view(&known, 3).words.contains("next to the clock"));
    }
}
