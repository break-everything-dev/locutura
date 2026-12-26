//! Profiles and research.

use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, path};

use locutura_core::Profile;
use locutura_protocol::{Answer, Request};

use super::{Done, NONSENSE, Session, print_json, say};
use crate::arguments::{Game, Research};
use crate::client::Trouble;
use crate::show;

impl Session {
    pub(super) fn game(&mut self, game: Game) -> Done {
        match game {
            Game::List => self.show(Request::Profiles),
            Game::Show { id } => {
                let id = self.game_or_current(id)?;
                let profile = self.profile(id)?;
                if self.json { print_json(&profile) } else { say(&as_file(&profile)?) }
            }
            Game::Edit { id } => {
                let id = self.game_or_current(id)?;
                self.edit(id)
            }
            Game::Delete { id } => self.tell(Request::DeleteProfile { id }),
            Game::Import { file } => self.show(Request::ImportProfile { path: complete(&file)? }),
            Game::Export { id, file } => self.tell(Request::ExportProfile { id, path: complete(&file)? }),
        }
    }

    pub(super) fn profile(&mut self, id: String) -> Result<Profile, Trouble> {
        match self.client.ask(Request::Profile { id })? {
            Answer::Profile { profile } => Ok(*profile),
            _ => Err(NONSENSE.into()),
        }
    }

    /// Lets the player change a profile in their editor, and takes it back if it is still one.
    fn edit(&mut self, id: String) -> Done {
        let before = self.profile(id)?;
        let failed = |error: io::Error| format!("The profile could not be written for the editor: {error}.");
        let mut file = tempfile::Builder::new().suffix(".toml").tempfile().map_err(failed)?;
        file.write_all(as_file(&before)?.as_bytes()).map_err(failed)?;
        // Some editors on Windows want the file for themselves.
        let path = file.into_temp_path();
        run_editor(&path)?;
        let text = fs::read_to_string(&path).map_err(failed)?;
        let mut profile: Profile = toml::from_str(&text).map_err(|error| {
            format!("Nothing has been changed, because there is a mistake in it. {error}")
        })?;
        profile.id.clone_from(&before.id);
        if profile == before {
            return say("Nothing has changed.");
        }
        self.client.ask(Request::SaveProfile { profile: Box::new(profile) }).map(drop)
    }

    pub(super) fn research(&mut self, research: Research) -> Done {
        let Research { title, take, game, question, answer } = research;
        if question {
            return self.show(Request::ResearchQuestion { title });
        }
        // What is found out while a game is being read is about that game.
        let profile = if game.is_some() { game } else { self.how_things_are()?.profile };
        if let Some(file) = answer {
            let text = read(&file)?;
            return self.show(Request::ResearchAnswer { title, text, profile });
        }
        if let Some(key) = take {
            return self.show(Request::Research { key, profile });
        }
        let games = self.client.ask(Request::SearchGames { title: title.clone() })?;
        if matches!(&games, Answer::Games { games } if games.is_empty()) && !self.json {
            return Err(show::text(&games).into());
        }
        self.print(&games)?;
        if self.json { Ok(()) } else { say(&format!("Take one: locutura research \"{title}\" --take KEY")) }
    }
}

fn as_file(profile: &Profile) -> Result<String, Trouble> {
    toml::to_string(profile).map_err(|error| error.to_string().into())
}

/// The reader runs in another folder.
fn complete(file: &Path) -> Result<PathBuf, Trouble> {
    path::absolute(file).map_err(|error| format!("{} is no file: {error}.", file.display()).into())
}

fn read(file: &Path) -> Result<String, Trouble> {
    let mut text = String::new();
    let result = if file == Path::new("-") {
        io::stdin().read_to_string(&mut text).map(drop)
    } else {
        fs::read_to_string(file).map(|read| text = read)
    };
    result.map_err(|error| format!("{} could not be read: {error}.", file.display()))?;
    Ok(text)
}

fn run_editor(file: &Path) -> Done {
    let editor = env::var("VISUAL").or_else(|_| env::var("EDITOR"));
    let editor = editor.unwrap_or_else(|_| if cfg!(windows) { "notepad" } else { "nano" }.to_owned());
    // It may come with arguments, as in `code --wait`.
    let mut words = editor.split_whitespace();
    let program = words.next().unwrap_or_default();
    let ended = Command::new(program).args(words).arg(file).status();
    match ended {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("The editor ended with an error, so nothing has been changed.".into()),
        Err(error) => Err(format!(
            "The editor “{program}” did not start: {error}. Set the variable EDITOR to another one."
        )
        .into()),
    }
}
