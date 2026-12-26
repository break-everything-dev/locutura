//! Who deals with which request.

use locutura_casting::{Address, HOSTS, Key, assistant_key, question, save_assistant_key};
use locutura_core::{Areas, AssistantKind};
use locutura_protocol::{Answer, EngineEntry, Host, News, Request};

use super::Desk;
use crate::client::Question;
use crate::eyes::EyesOrder;
use crate::guard::{guarded, has_stumbled};
use crate::photograph;
use crate::scene::SceneOrder;
use crate::world::EngineCard;

/// What is said if something needs a window and there is none.
pub(super) const NO_GAME: &str = "No game is being read. Choose its window first.";

impl Desk {
    pub(super) fn deal_with(&mut self, question: Question, request: Request) {
        match request {
            // The door has dealt with it already.
            Request::Hello { .. } => question.done(),
            Request::Status => question.answer(Answer::Status { status: Box::new(self.status()) }),
            Request::Follow => {
                let client = question.client().clone();
                question.done();
                self.follow(client);
            }
            Request::Quit => {
                self.over = true;
                question.done();
            }

            Request::Targets => {
                let ways = self.ways.clone();
                self.ways.errands.run(move || {
                    question.settle(ways.targets().map(|targets| Answer::Targets { targets }));
                });
            }
            Request::Watch { target, profile } => self.watch(question, target, profile),
            Request::Leave => {
                self.leave();
                question.done();
            }

            Request::Pause => self.at_once(question, |desk| desk.pause(true)),
            Request::Resume => self.at_once(question, |desk| desk.pause(false)),
            Request::Repeat => self.at_once(question, Self::repeat),
            Request::Skip => self.at_once(question, Self::skip),
            Request::Describe => self.describe(Some(question)),
            Request::SetPace { pace } => self.set_pace(question, pace),
            Request::SetVolume { volume } => self.set_volume(question, volume),
            Request::SetOnNext { on_next } => self.at_once(question, |desk| desk.set_on_next(on_next)),

            Request::Settings => {
                question.answer(Answer::Settings { settings: Box::new(self.settings.clone()) });
            }
            Request::SaveSettings { settings } => self.keep_settings(question, *settings),

            Request::Picture { widest } => self.show_picture(question, widest),
            Request::Place => self.show_place(question),
            Request::FindAreas => self.find_areas(question),
            Request::TryAreas { areas } => self.try_areas(question, areas),
            Request::SetAreas { areas } if self.game.is_none() || areas.text.is_none() => {
                let why = if self.game.is_none() { NO_GAME } else { "There has to be a text box." };
                question.fail(why);
            }
            Request::SetAreas { areas } => {
                self.at_once(question, |desk| desk.use_areas(Areas { approved: true, ..areas }));
                self.tell_profile();
            }

            Request::Profiles => self.list_profiles(question),
            Request::Profile { id } => self.show_profile(question, id),
            Request::SaveProfile { profile } => self.keep_profile(question, *profile),
            Request::DeleteProfile { id } => self.delete_profile(question, id),
            Request::ImportProfile { path } => self.import_profile(question, path),
            Request::ExportProfile { id, path } => self.export_profile(question, id, path),

            Request::SearchGames { title } => self.search_games(question, title),
            Request::Research { key, profile } => self.research(question, key, profile),
            Request::ResearchQuestion { title } => {
                question.answer(Answer::Question { text: self::question(&title) });
            }
            Request::ResearchAnswer { title, text, profile } => {
                self.research_by_hand(question, &title, &text, profile);
            }
            Request::SaveKey { key } => {
                self.ways.clerk.run(move || question.settle(keep_key(key.as_deref())));
            }
            Request::HasKey => self.ways.clerk.run(move || {
                question.settle(assistant_key().map(|key| Answer::Key { kept: key.is_some() }));
            }),

            Request::Engines => self.ask_world(question, |world| {
                Ok::<_, String>(Answer::Engines {
                    engines: world.speech.engines().iter().map(entry).collect(),
                })
            }),
            Request::Voices { engine } => self.show_voices(question, engine),
            Request::Recast { profile, character, wanted } => {
                self.recast_in_profile(question, profile, character, wanted);
            }
            Request::Hear { voice, text } => self.at_once(question, |desk| desk.try_out(voice, text)),

            Request::Downloads => self.ask_world(question, |world| {
                Ok::<_, String>(Answer::Downloads { downloads: world.shop.downloads() })
            }),
            Request::Fetch { id } => self.fetch(question, id),
            Request::Discard { id } => self.discard(question, id),

            Request::Devices => self.ask_world(question, |world| {
                world.sound.devices().map(|devices| Answer::Devices { devices })
            }),
            Request::Hosts => question.answer(Answer::Hosts { hosts: self.hosts() }),
        }
    }

    fn at_once(&mut self, question: Question, what: impl FnOnce(&mut Self)) {
        what(self);
        question.done();
    }

    /// Asks the system for something that takes too long for the desk and does not concern it.
    fn ask_world<E: std::fmt::Display>(
        &self,
        question: Question,
        what: impl FnOnce(&crate::world::World) -> Result<Answer, E> + Send + 'static,
    ) {
        let world = self.ways.world.clone();
        self.ways.errands.run(move || question.settle(what(&world)));
    }

    fn show_picture(&self, question: Question, widest: u32) {
        if self.game.is_none() {
            return question.fail(NO_GAME);
        }
        let errands = self.ways.errands.clone();
        let whom = move |photo: Result<crate::eyes::Photo, String>| match photo {
            Err(why) => question.fail(why),
            Ok(photo) => errands.run(move || {
                let png = photograph::png_within(&photo.picture, widest.max(16), u32::MAX);
                question.settle(png.map(|png| Answer::Picture { png: photograph::as_text(&png) }));
            }),
        };
        self.order_eyes(EyesOrder::Photograph(Box::new(whom)));
    }

    fn show_place(&self, question: Question) {
        let Some(target) = self.game.as_ref().map(|game| game.target.clone()) else {
            return question.fail(NO_GAME);
        };
        self.ask_world(question, move |world| {
            let place = world.windows.place(&target)?;
            let (left, top, width, height) = (place.left, place.top, place.width, place.height);
            Ok::<_, locutura_platform::PlatformError>(Answer::Place { left, top, width, height })
        });
    }

    fn try_areas(&self, question: Question, areas: Areas) {
        if self.game.is_none() {
            return question.fail(NO_GAME);
        }
        let (scene, light) = (self.ways.scene.clone(), self.settings.reading.light);
        let whom = move |photo: Result<crate::eyes::Photo, String>| match photo {
            Err(why) => question.fail(why),
            // Without that thread, the question is dropped and says so.
            Ok(photo) => drop(scene.send(SceneOrder::Try { photo, areas, question, light })),
        };
        self.order_eyes(EyesOrder::Photograph(Box::new(whom)));
    }

    fn show_voices(&self, question: Question, engine: String) {
        // The voices of the system are only known to the engine itself, which is open if it speaks.
        let on_duty = self.engine.as_ref().filter(|duty| duty.id == engine).map(|duty| duty.voices.clone());
        self.ask_world(question, move |world| {
            let known = world.speech.engines().into_iter().find(|known| known.id == engine);
            let known = known.ok_or_else(|| format!("There is no engine called “{engine}”."))?;
            let voices = match on_duty {
                Some(voices) => voices,
                None if known.voices.is_empty() && known.needs.is_none() => {
                    world.speech.open(&engine).map_err(|error| error.to_string())?.voices().to_vec()
                }
                None => known.voices,
            };
            Ok::<_, String>(Answer::Voices { voices })
        });
    }

    /// Everybody whom the reader might ever contact.
    fn hosts(&self) -> Vec<Host> {
        let research = HOSTS.iter().map(|host| Host {
            name: host.host.to_owned(),
            purpose: format!("{}: {}. It learns {}.", host.name, host.purpose, host.learns),
        });
        research.chain(self.assistant()).chain(self.ways.world.shop.hosts()).collect()
    }

    /// The assistant of the player, if there is one that could be asked.
    fn assistant(&self) -> Option<Host> {
        let assistant = &self.settings.assistant;
        let address: Address = assistant.address.parse().ok()?;
        let open = if address.is_private() {
            ""
        } else {
            " The connection is not encrypted, so others on the way can see that too."
        };
        (assistant.kind != AssistantKind::None).then(|| Host {
            name: address.to_string(),
            purpose: format!(
                "Your assistant: who is in a game that nobody else knows, and what can be seen in a scene. It \
                 learns the title you search for, and gets a picture of the game whenever a scene is to be \
                 described.{open}"
            ),
        })
    }

    /// Fetches files, and tells everybody how far that is.
    fn fetch(&mut self, question: Question, id: String) {
        if self.settings.offline {
            return question.fail(
                "Locutura is set to stay offline. Allow it to go online in the settings to fetch files.",
            );
        }
        let world = &self.ways.world;
        if !world.shop.downloads().iter().any(|download| download.id == id) {
            return question.fail(format!("There is nothing called “{id}” to fetch."));
        }
        question.done();
        if self.fetching.contains_key(&id) {
            return;
        }
        let stop = std::sync::Arc::<std::sync::atomic::AtomicBool>::default();
        self.fetching.insert(id.clone(), stop.clone());
        let desk = self.ways.desk.clone();
        let (name, fetched) = (id.clone(), id);
        self.later(
            &self.ways.errands,
            move |ways| {
                let mut progress = |done, total| {
                    let id = name.clone();
                    let news = News::Fetching { id, done, total, trouble: String::new() };
                    let _ = desk.send(super::Message::Then(Box::new(move |desk| desk.tell(&news))));
                    !stop.load(std::sync::atomic::Ordering::Relaxed)
                };
                let fetched = guarded(|| ways.world.shop.fetch(&name, &mut progress));
                fetched.map_or_else(
                    || Err(has_stumbled("The download")),
                    |it| it.map_err(|failure| failure.to_string()),
                )
            },
            move |desk, fetched_all| desk.has_fetched(fetched, fetched_all),
        );
    }

    fn has_fetched(&mut self, id: String, result: Result<u64, String>) {
        self.fetching.remove(&id);
        match result {
            Ok(total) => {
                self.use_new_files();
                self.tell(&News::Fetching { id, done: total, total, trouble: String::new() });
            }
            Err(trouble) => self.tell(&News::Fetching { id, done: 0, total: 0, trouble }),
        }
    }

    /// Files have come or gone, so everybody who needs some looks again.
    fn use_new_files(&mut self) {
        self.is_blind = false;
        self.order_eyes(EyesOrder::TryAgain);
        self.forgive_engines();
        self.doubt_text_box();
    }

    /// What has come already stays, and the rest can come later.
    pub(super) fn stop_fetching(&self) {
        for stop in self.fetching.values() {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    fn discard(&mut self, question: Question, id: String) {
        if let Some(stop) = self.fetching.get(&id) {
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
            return question.done();
        }
        self.later(
            &self.ways.errands,
            move |ways| ways.world.shop.discard(&id).map_err(|failure| failure.to_string()),
            |desk, discarded| {
                desk.forgive_engines();
                question.settle(discarded.map(|()| Answer::Done));
            },
        );
    }
}

fn keep_key(key: Option<&str>) -> Result<Answer, locutura_casting::KeyError> {
    let key = key.map(Key::new).transpose()?;
    save_assistant_key(key.as_ref()).map(|()| Answer::Done)
}

fn entry(engine: &EngineCard) -> EngineEntry {
    EngineEntry {
        id: engine.id.clone(),
        name: engine.name.clone(),
        summary: engine.summary.clone(),
        ready: engine.needs.is_none(),
        needs: engine.needs.clone(),
    }
}
