//! What is known about a game, and finding out more.

use locutura_core::{Profile, VoiceActing};
use locutura_protocol::FoundGame;
use serde::Serialize;

use super::cast::{basis, origin};
use super::known::Known;

/// What a source, or the player, knows about a game.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct View {
    /// Whether anything is known at all.
    pub known: bool,
    /// The story and its place and time. Empty if unknown.
    pub setting: String,
    /// How we know that.
    pub setting_origin: &'static str,
    /// Its name, by which the page finds its sign.
    pub setting_basis: &'static str,
    /// Whether the game has voices of its own, and what that means for the player.
    pub voiced: &'static str,
    /// Who says so.
    pub voiced_why: String,
    /// Where all of it was found.
    pub sources: Vec<Source>,
    /// Whether nobody may be asked, because the internet is switched off.
    pub offline: bool,
}

/// Where something was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Source {
    /// Who publishes it.
    pub key: String,
    /// The page.
    pub address: String,
    /// The licence. Empty if it needs no mention.
    pub licence: String,
}

/// A game that was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// What the source calls it.
    pub key: String,
    /// The title.
    pub title: String,
    /// "2019, VNDB".
    pub origin: String,
}

/// What is known about a game.
pub fn view(known: &Known, game: &str) -> View {
    // An assistant on this computer can be asked all the same.
    let offline = known.settings.offline && !known.settings.may_ask_assistant();
    let mut view = View { offline, ..View::default() };
    let Some(profile) = known.profiles.get(game) else { return view };
    if let Some(setting) = &profile.setting {
        view.setting.clone_from(&setting.value);
        view.setting_origin = origin(setting.basis);
        view.setting_basis = basis(setting.basis);
    }
    if let Some(voiced) = &profile.voiced {
        view.voiced = verdict(voiced.value);
        view.voiced_why.clone_from(&voiced.why);
    }
    view.sources = sources(profile);
    view.known = !view.setting.is_empty() || !view.voiced.is_empty() || !view.sources.is_empty();
    view
}

fn sources(profile: &Profile) -> Vec<Source> {
    let source = |source: &locutura_core::Source| Source {
        key: source.name.clone(),
        address: source.address.clone(),
        licence: source.licence.clone(),
    };
    profile.sources.iter().map(source).collect()
}

const fn verdict(voiced: VoiceActing) -> &'static str {
    match voiced {
        VoiceActing::None => "This game has no voices of its own. Locutura lends it all of them.",
        VoiceActing::Partial => {
            "Some of this game is spoken by actors. Pause Locutura while they speak, or both are heard at once."
        }
        VoiceActing::Full => "All of this game is spoken by actors. You will hardly need Locutura for it.",
    }
}

/// The games that were found, as a list.
pub fn found(games: &[FoundGame]) -> Vec<Found> {
    let row = |game: &FoundGame| Found {
        key: game.key.clone(),
        title: game.title.clone(),
        origin: game.year.map_or_else(|| game.source.clone(), |year| format!("{year}, {}", game.source)),
    };
    games.iter().map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_with_voices_of_its_own_is_no_surprise_later() {
        let mut known = Known::default();
        let profile = r#"{"id": "a", "voiced": {"value": "full", "basis": "documented", "why": "Its shop page says so."}}"#;
        known.profiles.insert("a".into(), serde_json::from_str(profile).unwrap());
        let view = view(&known, "a");
        assert!(view.voiced.contains("hardly need Locutura"));
        assert_eq!(view.voiced_why, "Its shop page says so.");
        assert!(view.known && !super::view(&known, "b").known);
    }

    #[test]
    fn what_was_found_says_when_and_where() {
        let game = |year| FoundGame { key: "k".into(), title: "T".into(), year, source: "VNDB".into() };
        let origins: Vec<_> =
            found(&[game(Some(2019)), game(None)]).into_iter().map(|one| one.origin).collect();
        assert_eq!(origins, ["2019, VNDB", "VNDB"]);
    }
}
