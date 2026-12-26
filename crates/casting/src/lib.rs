//! Who is in a game, how they sound, and which voice suits whom.
//!
//! Four parts, each of which can be understood without the others:
//!
//! - **store**: [`Profiles`] and [`SettingsFile`] keep on disk what is known and what the player has decided.
//! - **research**: [`Research`] asks the internet or a language model about a game, [`merge()`] puts the
//!   answers into a profile.
//! - **names**: what a name tells about its owner, and which names are the same person's.
//! - **voices**: [`cast`] gives everybody a voice, [`welcome`] does so for whoever turns up in the game,
//!   and [`recast`] when the player does not like it.

mod names;
mod research;
mod store;
mod text;
mod voices;

pub use names::Introductions;
pub use research::{
    Address, Findings, FoundGame, HOSTS, Host, Http, Key, KeyError, Request, Research, ResearchError,
    Response, Search, Source, Web, assistant_key, connection, merge, question, read_answer,
    save_assistant_key,
};
pub use store::{Folders, LoadedSettings, Profiles, SettingsFile, Shelf, StoreError};
pub use text::tidy;
pub use voices::{Register, Wish, cast, recast, weight, welcome};
