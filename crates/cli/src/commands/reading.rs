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
        if let Some(others) = others(&targets, &target, window) {
            say(&others)?;
        }
        if let Some(missing) = self.what_is_missing()? {
            return Err(missing.into());
        }
        let areas = status.profile.map(|id| self.profile(id)).transpose()?;
        let Some(profile) = areas else { return Ok(()) };
        say_if_any(show::how_sure_of_the_box(&profile.areas))?;
        if profile.sources.is_empty() {
            say(&format!(
                "Who is in it? `locutura research \"{}\"` asks the Visual Novel Database and Steam, so that \
                 everybody gets a voice that suits them.",
                show::short(profile.title.replace('"', "").trim(), 50)
            ))?;
        }
        say_if_any(self.better_voices()?)
    }

    /// Stops reading, if anything is being read.
    pub(super) fn stop(&mut self) -> Done {
        let target = self.how_things_are()?.target;
        let text = target.map_or_else(
            || super::NOTHING_READ.to_owned(),
            |target| format!("“{}” is not read any more.", target.title),
        );
        self.tell_and_say(Request::Leave, &text)
    }

    /// Leaves out the rest of a line, if there is one.
    pub(super) fn skip(&mut self) -> Done {
        let is_speaking = self.how_things_are()?.speaking;
        let text = if is_speaking { "The rest of the line is left out." } else { "Nobody is speaking." };
        self.tell_and_say(Request::Skip, text)
    }

    /// Says the last line again, if there was one.
    pub(super) fn repeat(&mut self) -> Done {
        let has_line = self.how_things_are()?.line.is_some();
        let text = if has_line { "Once more." } else { "Nothing has been said yet." };
        self.tell_and_say(Request::Repeat, text)
    }

    /// Which voices could be here but are not, if the light ones are speaking for them.
    pub(super) fn better_voices(&mut self) -> Result<Option<String>, Trouble> {
        let Answer::Engines { engines } = self.client.ask(Request::Engines)? else {
            return Err(NONSENSE.into());
        };
        let Answer::Downloads { downloads } = self.client.ask(Request::Downloads)? else {
            return Err(NONSENSE.into());
        };
        let Answer::Settings { settings } = self.client.ask(Request::Settings)? else {
            return Err(NONSENSE.into());
        };
        if settings.speech.engine != "auto" {
            return Ok(None); // Somebody has chosen, and knows what there is.
        }
        // The best engine comes first.
        let mut better = engines.iter().take_while(|engine| !engine.ready);
        let better = better.find_map(|engine| downloads.iter().find(|one| one.id == engine.id));
        Ok(better.map(|download| {
            format!(
                "The light voices speak for now. Better ones are one command away: `locutura fetch {}`, {}.",
                download.id,
                show::size(download.bytes)
            )
        }))
    }

    /// Which files have to be fetched before anything can be read.
    pub(super) fn what_is_missing(&mut self) -> Result<Option<String>, Trouble> {
        let Answer::Downloads { downloads } = self.client.ask(Request::Downloads)? else {
            return Err(NONSENSE.into());
        };
        let missing: Vec<&str> = downloads
            .iter()
            .filter(|download| download.essential && !download.here)
            .map(|download| download.name.as_str())
            .collect();
        Ok((!missing.is_empty()).then(|| {
            format!(
                "Nothing can be read yet, because this is missing: {}. Type `locutura fetch`.",
                missing.join(", ")
            )
        }))
    }

    pub(super) fn status(&mut self, follow: bool) -> Done {
        if !follow {
            let status = self.how_things_are()?;
            self.print(&Answer::Status { status: Box::new(status.clone()) })?;
            if self.json {
                return Ok(());
            }
            say_if_any(self.what_is_missing()?)?;
            let profile =
                status.profile.filter(|_| status.has_text_box).map(|id| self.profile(id)).transpose()?;
            return say_if_any(profile.and_then(|profile| show::how_sure_of_the_box(&profile.areas)));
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
                    say(
                        "If that is where the dialogue stands, type the same with --use. Otherwise try again while \
                         a line is on the screen, or see `locutura areas set`.",
                    )
                }
            }
            Areas::Set { places, no_name } => {
                let before = self.present_areas()?;
                let text = places.text.or(before.text);
                let name = places.name.or(before.name).filter(|_| !no_name);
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

fn say_if_any(text: Option<String>) -> Done {
    text.map_or(Ok(()), |text| say(&text))
}

/// Which other windows could have been meant, if nobody has said which one.
fn others(targets: &[Target], chosen: &Target, wanted: Option<&str>) -> Option<String> {
    /// More would be a list, and there is a command for that.
    const MOST: usize = 3;

    let others: Vec<String> = targets
        .iter()
        .filter(|target| target.id != chosen.id && wanted.is_none())
        .take(MOST)
        .map(|target| format!("“{}”", show::short(&target.title, 40)))
        .collect();
    let others = others.join(", ");
    (!others.is_empty())
        .then(|| format!("There is also {others}. `locutura play --window TITLE` reads another one."))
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
        assert!(others(&targets, &targets[0], None).unwrap().contains("“Notes”"));
        assert_eq!(
            others(&targets, &targets[0], Some("lantern")),
            None,
            "whoever names one knows what they want"
        );
        assert_eq!(others(&targets[..1], &targets[0], None), None);
    }
}
