//! The page *Voices*: what can speak, and what can be fetched for it.

use locutura_protocol::{Download, EngineEntry};
use serde::Serialize;

use super::known::{Fetching, Known};
use super::words::size;

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// Who can speak; the first row leaves the choice to Locutura.
    pub engines: Vec<Engine>,
    /// What can be fetched.
    pub downloads: Vec<Row>,
    /// Whether nothing may be fetched, because the internet is switched off.
    pub offline: bool,
    /// The engine whose voices can be listened to. Empty if none can speak.
    pub speaking: String,
}

/// An engine in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Engine {
    /// Its id, or `auto`.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What it is good for.
    pub summary: String,
    /// Whether it can speak.
    pub ready: bool,
    /// Whether it is the one that is set.
    pub chosen: bool,
    /// What it lacks, as a sentence. Empty if nothing.
    pub lacks: String,
}

/// Something that can be fetched.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The id of the download.
    pub key: String,
    /// Its name.
    pub name: String,
    /// What it is for.
    pub purpose: String,
    /// "86 MB from huggingface.co".
    pub origin: String,
    /// Its licence.
    pub licence: String,
    /// What the button says: "Fetch 86 MB".
    pub button: String,
    /// Whether it is on this computer.
    pub here: bool,
    /// "On this computer", or that it came with Locutura. Empty if it is not here.
    pub whence: &'static str,
    /// Whether it can be deleted. What came with Locutura goes with Locutura.
    pub can_go: bool,
    /// Whether Locutura cannot do without it.
    pub essential: bool,
    /// Whether it is on its way.
    pub coming: bool,
    /// How much of it is there, from 0 to 1.
    pub share: f64,
    /// "40 MB of 86 MB".
    pub progress: String,
    /// Why it has stopped. Empty if it has not.
    pub trouble: String,
}

/// The name of the choice that leaves the choice to Locutura.
pub const BEST: &str = "auto";

/// What the page shows now.
pub fn view(known: &Known) -> View {
    let chosen = &known.settings.speech.engine;
    let best = known.engines.iter().find(|engine| engine.ready);
    let auto = Engine {
        key: BEST.into(),
        name: "The best one that is here".into(),
        summary: best.map_or_else(
            || "None is here yet.".to_owned(),
            |engine| format!("At the moment that is {}.", engine.name),
        ),
        ready: best.is_some(),
        chosen: chosen == BEST,
        lacks: String::new(),
    };
    let engine = |engine: &EngineEntry| Engine {
        key: engine.id.clone(),
        name: engine.name.clone(),
        summary: engine.summary.clone(),
        ready: engine.ready,
        chosen: *chosen == engine.id,
        lacks: lacks(known, engine),
    };
    let engines = if known.engines.is_empty() {
        Vec::new()
    } else {
        std::iter::once(auto).chain(known.engines.iter().map(engine)).collect()
    };
    View {
        engines,
        downloads: known.downloads.iter().map(|download| row(known, download)).collect(),
        offline: known.settings.offline,
        speaking: known
            .engine()
            .filter(|engine| engine.ready)
            .map(|engine| engine.id.clone())
            .unwrap_or_default(),
    }
}

fn lacks(known: &Known, engine: &EngineEntry) -> String {
    let Some(needs) = engine.needs.as_ref().filter(|_| !engine.ready) else { return String::new() };
    let download = known.downloads.iter().find(|download| download.id == *needs);
    download.map_or_else(
        || "It cannot speak on this computer.".to_owned(),
        |download| format!("Needs “{}”, {}.", download.name, size(download.bytes)),
    )
}

/// One download, with whatever is known about its progress.
pub fn row(known: &Known, download: &Download) -> Row {
    let nothing = Fetching::default();
    let fetching = known.fetching.get(&download.id);
    let Fetching { done, total, trouble } = fetching.unwrap_or(&nothing);
    let coming = fetching.is_some() && trouble.is_empty();
    let total = (*total).max(download.bytes).max(1);
    Row {
        key: download.id.clone(),
        name: download.name.clone(),
        purpose: download.purpose.clone(),
        origin: format!("{} from {}", size(download.bytes), download.from),
        // Some end like a sentence, and the page puts a full stop behind each.
        licence: download.licence.trim_end_matches('.').to_owned(),
        button: if trouble.is_empty() { format!("Fetch {}", size(download.bytes)) } else { "Go on".into() },
        here: download.here,
        whence: match (download.here, download.shipped) {
            (false, _) => "",
            (true, true) => "Came with Locutura",
            (true, false) => "On this computer",
        },
        can_go: download.here && !download.shipped,
        essential: download.essential,
        coming,
        share: *done as f64 / total as f64,
        progress: if coming { format!("{} of {}", size(*done), size(total)) } else { String::new() },
        trouble: trouble.clone(),
    }
}

/// Whether something that Locutura cannot do without is missing.
pub fn lacks_essentials(known: &Known) -> bool {
    known.downloads.iter().any(|download| download.essential && !download.here)
}

/// What the first start offers to fetch: what is essential, and whatever the best engine still needs, even
/// if a plainer one can speak already. First impressions count.
pub fn needed_first(known: &Known) -> Vec<Row> {
    let best = known.engines.first().filter(|engine| !engine.ready).and_then(|engine| engine.needs.as_ref());
    let needed = |download: &&Download| !download.here && (download.essential || best == Some(&download.id));
    known.downloads.iter().filter(needed).map(|download| row(known, download)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        let engine = |id: &str, ready| EngineEntry {
            id: id.into(),
            name: id.to_uppercase(),
            summary: String::new(),
            ready,
            needs: (!ready).then(|| format!("{id}-voices")),
        };
        let download = |id: &str, essential, here| Download {
            id: id.into(),
            name: id.into(),
            purpose: String::new(),
            from: "example.org".into(),
            bytes: 86_000_000,
            licence: "MIT".into(),
            here,
            essential,
            shipped: false,
        };
        Known {
            engines: vec![engine("fine", false), engine("small", false)],
            downloads: vec![
                download("eyes", true, true),
                download("fine-voices", false, false),
                download("small-voices", false, false),
            ],
            ..Known::default()
        }
    }

    #[test]
    fn the_player_knows_what_comes_from_where_before_pressing_anything() {
        let row = &view(&known()).downloads[1];
        assert_eq!((row.origin.as_str(), row.button.as_str()), ("86 MB from example.org", "Fetch 86 MB"));
        assert_eq!(view(&known()).engines[1].lacks, "Needs “fine-voices”, 86 MB.");
    }

    #[test]
    fn what_came_with_locutura_cannot_be_deleted_and_says_so() {
        let mut known = known();
        known.downloads[0].shipped = true;
        let row = &view(&known).downloads[0];
        assert_eq!((row.whence, row.can_go), ("Came with Locutura", false));
        known.downloads[0].shipped = false;
        let row = &view(&known).downloads[0];
        assert_eq!((row.whence, row.can_go), ("On this computer", true));
    }

    #[test]
    fn a_download_that_broke_off_can_go_on() {
        let mut known = known();
        let trouble = "The connection broke off.".to_owned();
        known
            .fetching
            .insert("fine-voices".into(), Fetching { done: 43_000_000, total: 86_000_000, trouble });
        let row = &view(&known).downloads[1];
        assert!(!row.coming && (row.share - 0.5).abs() < 1e-9);
        assert_eq!(row.button, "Go on");
    }

    #[test]
    fn the_first_start_fetches_what_the_best_engine_needs_and_no_more() {
        let mut known = known();
        let keys = |known: &Known| needed_first(known).into_iter().map(|row| row.key).collect::<Vec<_>>();
        assert_eq!(keys(&known), ["fine-voices"]);
        known.engines[1].ready = true;
        assert_eq!(keys(&known), ["fine-voices"], "somebody can speak, but the best one cannot");
        known.engines[0].ready = true;
        assert_eq!(keys(&known), [""; 0]);
        known.downloads[0].here = false;
        assert_eq!(keys(&known), ["eyes"]);
    }
}
