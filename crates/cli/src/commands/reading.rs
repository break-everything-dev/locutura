//! Choosing a window, following what is said, and where to look.

use std::fs;
use std::io::{self, Write as _};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use locutura_core::Areas as Places;
use locutura_protocol::{Answer, News, Request, Status, Target};

use super::{Done, NONSENSE, Session, print_json, say};
use crate::arguments::Areas;
use crate::client::Trouble;
use crate::show;

impl Session {
    pub(super) fn play(&mut self, window: Option<&str>, profile: Option<String>) -> Done {
        let Answer::Targets { targets } = self.client.ask(Request::Targets)? else {
            return Err(NONSENSE.into());
        };
        let target = choose(&targets, window)?.clone();
        self.client.ask(Request::Watch { target: target.id, profile })?;
        let status = self.how_things_are()?;
        if self.json {
            return print_json(&Answer::Status { status: Box::new(status) });
        }
        say(&format!("Reading “{}”.", target.title))?;
        if !status.has_text_box {
            say("Looking for the text box. That takes a line of dialogue or two.")?;
        }
        self.say_what_is_missing()
    }

    /// Says which files have to be fetched before anything can be read.
    fn say_what_is_missing(&mut self) -> Done {
        let Answer::Downloads { downloads } = self.client.ask(Request::Downloads)? else {
            return Err(NONSENSE.into());
        };
        let missing: Vec<&str> = downloads
            .iter()
            .filter(|download| download.essential && !download.here)
            .map(|download| download.name.as_str())
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        say(&format!(
            "Nothing can be read yet, because this is missing: {}. Type `locutura fetch`.",
            missing.join(", ")
        ))
    }

    pub(super) fn status(&mut self, follow: bool) -> Done {
        if !follow {
            self.show(Request::Status)?;
            return if self.json { Ok(()) } else { self.say_what_is_missing() };
        }
        self.client.ask(Request::Follow)?;
        let (mut last, mut is_first) = (Status::default(), true);
        loop {
            let news = self.client.next_news()?;
            if self.json {
                print_json(&news)?;
            }
            match news {
                News::Bye => return Ok(()),
                News::Status { status } if !self.json => {
                    let text = show::changes(&last, &status);
                    // The very first line of a terminal need not be empty.
                    let text = if is_first { text.trim_start() } else { &text };
                    is_first &= text.is_empty();
                    let mut out = io::stdout();
                    if write!(out, "{text}").and_then(|()| out.flush()).is_err() {
                        return Ok(());
                    }
                    last = *status;
                }
                _ => {}
            }
        }
    }

    pub(super) fn areas(&mut self, areas: Areas) -> Done {
        match areas {
            Areas::Show => {
                let areas = self.present_areas()?;
                self.print(&Answer::Areas { areas, confidence: 1.0 })
            }
            Areas::Find { r#use } => {
                let answer = self.client.ask(Request::FindAreas)?;
                self.print(&answer)?;
                let Answer::Areas { areas, .. } = answer else { return Err(NONSENSE.into()) };
                if r#use {
                    return self.tell(Request::SetAreas { areas });
                }
                if self.json {
                    Ok(())
                } else {
                    say("To read there, type the same with --use, or `locutura areas set`.")
                }
            }
            Areas::Set(places) => {
                let before = self.present_areas()?;
                let text = places.text.or(before.text);
                let name = places.name.or(before.name);
                self.tell(Request::SetAreas {
                    areas: Places { text, name, approved: true, ..Places::default() },
                })
            }
            Areas::Try(places) => {
                let before = self.present_areas()?;
                let (text, name) = (places.text.or(before.text), places.name.or(before.name));
                self.show(Request::TryAreas { areas: Places { text, name, ..Places::default() } })
            }
            Areas::Picture { file } => {
                let Answer::Picture { png } = self.client.ask(Request::Picture { widest: u32::MAX })? else {
                    return Err(NONSENSE.into());
                };
                let png = BASE64_STANDARD.decode(png).map_err(|error| error.to_string())?;
                fs::write(&file, png)
                    .map_err(|error| format!("{} could not be written: {error}.", file.display()).into())
            }
        }
    }

    fn present_areas(&mut self) -> Result<Places, Trouble> {
        let id = self.game_or_current(None)?;
        Ok(self.profile(id)?.areas)
    }
}

/// The window that is meant.
fn choose<'a>(targets: &'a [Target], title: Option<&str>) -> Result<&'a Target, Trouble> {
    let Some(title) = title else {
        return targets
            .first()
            .ok_or_else(|| "There is no window that could be read. Start the game first.".into());
    };
    let wanted = title.to_lowercase();
    targets.iter().find(|target| target.title.to_lowercase().contains(&wanted)).ok_or_else(|| {
        format!("No window has “{title}” in its title. `locutura targets` lists those that there are.").into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_found_by_a_part_of_its_title() {
        let target = |id, title: &str| Target { id, title: title.into(), program: String::new(), process: 0 };
        let targets = [target(1, "Lantern Harbour"), target(2, "Notes")];
        assert_eq!(choose(&targets, None).unwrap().id, 1);
        assert_eq!(choose(&targets, Some("NOTE")).unwrap().id, 2);
        assert!(choose(&targets, Some("Chess")).is_err());
        assert!(choose(&[], None).is_err());
    }
}
