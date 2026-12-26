//! What all pages share: the connection to the reader, and what it has told us.
//!
//! The hub lives in the window's thread. Pages ask it, and listen to it; it never knows who they are.

use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use locutura_core::{Profile, Settings};
use locutura_protocol::{Answer, Letter, News, Reply, Request, VERSION};

use crate::client::{Client, Event};
use crate::model::known::{Connection, Known};
use crate::model::settings;
use crate::remembered::Remembered;

/// How often a reader that has crashed is started again before we leave it to the player.
const ATTEMPTS: u32 = 3;
/// How long it has to hold out for its earlier crashes to be forgotten.
const STEADY: Duration = Duration::from_secs(60);

/// Hears what came of a request, in the window's thread.
type Hearer = Box<dyn FnOnce(&Hub, Result<Answer, String>)>;
/// Hears that something has happened, and says whether it wants to go on listening.
type Listener = Box<dyn Fn(&Happening) -> bool>;

/// What the hub tells everybody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Happening {
    /// Something is known that was not known before.
    Changed,
    /// Something went wrong that belongs to no page in particular, or is worth saying.
    Notice(String),
    /// The shortcut for the panel was pressed.
    TogglePanel,
}

/// What all pages share.
pub struct Hub {
    client: RefCell<Client>,
    known: RefCell<Known>,
    remembered: RefCell<Remembered>,
    waiting: RefCell<HashMap<u64, Hearer>>,
    listeners: RefCell<Vec<Listener>>,
    last_id: Cell<u64>,
    attempts: Cell<u32>,
    connected: Cell<Option<Instant>>,
    /// Requests of which only the latest counts: one is on its way, and another may be waiting.
    sliding: RefCell<HashMap<&'static str, Option<Request>>>,
    /// Changes of the settings that the reader has not confirmed yet. Until then its news are old.
    saving: Cell<u32>,
    /// Whether anybody can see the pages. Without them, less has to be asked.
    looking: Cell<bool>,
}

thread_local! {
    static HUB: RefCell<Option<Rc<Hub>>> = const { RefCell::new(None) };
}

/// The hub, once [`open`] has made it. In a window's thread there is none without it.
pub fn hub() -> Rc<Hub> {
    HUB.with_borrow(Clone::clone).unwrap_or_else(|| {
        // Only a tool that shows a page by itself, such as a designer, gets here: nobody ever answers it.
        let client = Client::new(locutura_protocol::address(), || Err(String::new()), |_| ());
        open(client, Remembered::default())
    })
}

/// Gives the hub its connection. There is one hub in a program and it stays the same, since some of its
/// listeners, such as the colours, live as long as the program; what it knew before is forgotten.
pub fn open(client: Client, remembered: Remembered) -> Rc<Hub> {
    let hub = HUB.with_borrow_mut(|place| {
        let new = || {
            Rc::new(Hub {
                client: RefCell::new(client.clone()),
                known: RefCell::default(),
                remembered: RefCell::default(),
                waiting: RefCell::default(),
                listeners: RefCell::default(),
                last_id: Cell::new(0),
                attempts: Cell::new(0),
                connected: Cell::new(None),
                sliding: RefCell::default(),
                saving: Cell::new(0),
                looking: Cell::new(false),
            })
        };
        Rc::clone(place.get_or_insert_with(new))
    });
    hub.client.replace(client);
    hub.known.take();
    hub.remembered.replace(remembered);
    hub.waiting.take();
    hub.sliding.take();
    hub.saving.set(0);
    hub.attempts.set(0);
    hub
}

impl Hub {
    /// What the reader has told us.
    pub fn known(&self) -> Ref<'_, Known> {
        self.known.borrow()
    }

    /// What the window itself remembers.
    pub fn remembered(&self) -> Ref<'_, Remembered> {
        self.remembered.borrow()
    }

    /// Changes what the window itself remembers.
    pub fn remember(&self, change: impl FnOnce(&mut Remembered)) {
        change(&mut self.remembered.borrow_mut());
        if let Err(why) = self.remembered.borrow().save() {
            self.tell(&Happening::Notice(format!("The window could not write down where it was: {why}.")));
        }
    }

    /// Writes nothing down any more, because everything that has been is about to be deleted.
    pub fn forget(&self) {
        let remembered = self.remembered.take();
        self.remembered.replace(remembered.without_a_file());
    }

    /// Calls the listener whenever something happens, until it returns `false`.
    pub fn listen(&self, listener: impl Fn(&Happening) -> bool + 'static) {
        self.listeners.borrow_mut().push(Box::new(listener));
    }

    fn tell(&self, happening: &Happening) {
        self.listeners.borrow_mut().retain(|listener| listener(happening));
    }

    /// Says something to the player that belongs to no page in particular.
    pub fn notice(&self, words: String) {
        self.tell(&Happening::Notice(words));
    }

    // ---- asking ----

    /// Asks the reader, and calls `hear` with what it says.
    pub fn ask(&self, request: Request, hear: impl FnOnce(&Self, Result<Answer, String>) + 'static) {
        if self.known().connection != Connection::Here {
            return hear(self, Err("The reader is not there at the moment.".into()));
        }
        let id = self.last_id.get() + 1;
        self.last_id.set(id);
        self.waiting.borrow_mut().insert(id, Box::new(hear));
        self.client.borrow().send(Letter { id, ask: request });
    }

    /// Asks for something that everybody may want to know, or has the reader do something. What goes wrong is
    /// said to the player.
    pub fn send(&self, request: Request) {
        self.ask(request, |hub, answer| match answer {
            Ok(answer) => hub.learn(&answer),
            Err(why) => hub.notice(why),
        });
    }

    /// Takes in an answer that matters to everybody.
    pub fn learn(&self, answer: &Answer) {
        self.known.borrow_mut().learn(answer);
        match answer {
            Answer::Status { .. } => self.fill_in(),
            Answer::Profile { .. } => self.know_voices(),
            _ => {}
        }
        self.tell(&Happening::Changed);
    }

    /// Sends the newest of many, such as the places of a slider while it is being dragged. A new one waits
    /// until the reader has answered the last one, and those in between are left out.
    fn slide(&self, name: &'static str, request: Request) {
        if let Some(waiting) = self.sliding.borrow_mut().get_mut(name) {
            *waiting = Some(request);
            return;
        }
        self.sliding.borrow_mut().insert(name, None);
        self.saving.set(self.saving.get() + 1);
        self.ask(request, move |hub, answer| {
            let next = hub.sliding.borrow_mut().remove(name).flatten();
            if let Some(request) = next {
                hub.slide(name, request);
            }
            hub.saved(answer);
        });
    }

    fn saved(&self, answer: Result<Answer, String>) {
        self.saving.set(self.saving.get().saturating_sub(1));
        if let Err(why) = answer {
            self.notice(why);
        }
        if self.saving.get() == 0 {
            self.send(Request::Settings);
        }
    }

    // ---- changing ----

    /// Changes one setting. It shows and counts at once; if the reader refuses, it jumps back.
    pub fn set(&self, key: &'static str, value: serde_json::Value) {
        let Some(settings) = settings::changed(&self.known().settings, key, value) else { return };
        self.save(key, settings);
    }

    /// The same for keys that come from a page.
    pub fn set_named(&self, key: &str, value: serde_json::Value) {
        let groups = settings::view(&self.known()).groups;
        let known = groups.iter().flat_map(|group| &group.items).find(|item| item.key == key);
        if let Some(item) = known {
            self.set(item.key, value);
        }
    }

    fn save(&self, key: &'static str, settings: Settings) {
        let request = settings::request(&settings, key);
        self.known.borrow_mut().settings = settings;
        self.tell(&Happening::Changed);
        self.slide(key, request);
    }

    /// Changes what is remembered about a game.
    ///
    /// The reader may have met somebody new meanwhile, so the change is made on what it knows now, not on
    /// what we have heard last. If `change` says that there was nothing to change, nothing is written.
    pub fn change_profile(&self, id: &str, change: impl FnOnce(&mut Profile) -> bool + 'static) {
        self.ask(Request::Profile { id: id.to_owned() }, |hub, answer| match answer {
            Ok(Answer::Profile { mut profile }) => {
                if change(&mut profile) {
                    hub.send(Request::SaveProfile { profile });
                }
            }
            Ok(_) => {}
            Err(why) => hub.notice(why),
        });
    }

    /// Deletes something that was fetched, or stops fetching it.
    pub fn discard(&self, id: &str) {
        self.known.borrow_mut().fetching.remove(id);
        self.tell(&Happening::Changed);
        self.ask(Request::Discard { id: id.to_owned() }, |hub, answer| {
            if let Err(why) = answer {
                hub.notice(why);
            }
            hub.send(Request::Downloads);
            hub.send(Request::Engines);
        });
    }

    // ---- the reader comes and goes ----

    /// Looks for the reader, and starts it if need be.
    pub fn connect(&self) {
        self.known.borrow_mut().connection = Connection::Looking;
        self.tell(&Happening::Changed);
        self.client.borrow().connect();
    }

    /// The player wants the reader back.
    pub fn connect_again(&self) {
        self.attempts.set(0);
        self.connect();
    }

    /// Somebody has opened the pages, or closed them.
    pub fn set_looking(&self, looking: bool) {
        self.looking.set(looking);
        if looking && self.known().connection == Connection::Here {
            self.fill_in();
        }
    }

    /// Takes in what the client has to say.
    pub fn handle(&self, event: Event) {
        match event {
            Event::Connected => self.greet(),
            Event::Said(Reply::Ok { id, ok }) => self.answer(id, Ok(*ok)),
            Event::Said(Reply::Failed { id, failed }) => self.answer(id, Err(failed)),
            Event::Said(Reply::News { news }) => self.hear(*news),
            Event::Lost => self.lost(),
            Event::Unreachable(why) => {
                self.known.borrow_mut().connection = Connection::Unreachable(why);
                self.tell(&Happening::Changed);
            }
        }
    }

    fn greet(&self) {
        self.connected.set(Some(Instant::now()));
        self.known.borrow_mut().connection = Connection::Here;
        self.ask(Request::Hello { version: VERSION }, |hub, answer| match answer {
            Ok(_) => {
                hub.send(Request::Follow);
                hub.send(Request::Settings);
                hub.send(Request::Status);
            }
            Err(why) => {
                hub.known.borrow_mut().connection = Connection::Unreachable(why);
                hub.tell(&Happening::Changed);
            }
        });
        self.tell(&Happening::Changed);
    }

    fn answer(&self, id: u64, answer: Result<Answer, String>) {
        // The borrow has to end before the hearer asks the next question.
        let hearer = self.waiting.borrow_mut().remove(&id);
        if let Some(hear) = hearer {
            hear(self, answer);
        }
    }

    fn hear(&self, news: News) {
        if news == News::TogglePanel {
            return self.tell(&Happening::TogglePanel);
        }
        if matches!(news, News::Settings { .. }) && self.saving.get() > 0 {
            return;
        }
        let new_status = matches!(news, News::Status { .. });
        let questions = self.known.borrow_mut().hear(news);
        for question in questions {
            self.send(question);
        }
        if new_status {
            self.know_voices();
        }
        self.tell(&Happening::Changed);
    }

    fn lost(&self) {
        let waiting = std::mem::take(&mut *self.waiting.borrow_mut());
        self.sliding.borrow_mut().clear();
        self.saving.set(0);
        let on_purpose = self.known().connection == Connection::Ended;
        if !on_purpose {
            // So that nobody asks again from within the loop below.
            self.known.borrow_mut().connection = Connection::Looking;
        }
        for (_, hear) in waiting {
            hear(self, Err("The reader has ended before it could answer.".into()));
        }
        if on_purpose {
            return self.tell(&Happening::Changed);
        }
        let steady = self.connected.take().is_some_and(|since| since.elapsed() > STEADY);
        self.attempts.set(if steady { 1 } else { self.attempts.get() + 1 });
        if self.attempts.get() <= ATTEMPTS {
            self.connect();
        } else {
            let why = "The reader keeps ending by itself. “locutura service” in a terminal shows why.";
            self.known.borrow_mut().connection = Connection::Unreachable(why.into());
            self.tell(&Happening::Changed);
        }
    }

    /// Asks for what the pages and the panel need and nobody has asked for yet.
    fn fill_in(&self) {
        let mut questions = Vec::new();
        {
            let known = self.known();
            questions.extend(known.missing_profile());
            if known.engines.is_empty() {
                questions.push(Request::Engines);
            }
            if known.downloads.is_empty() {
                questions.push(Request::Downloads);
            }
            if self.looking.get() {
                questions.push(Request::Profiles);
            }
        }
        for question in questions {
            self.send(question);
        }
        self.know_voices();
    }

    /// Sees to it that the voices of the running game have names.
    fn know_voices(&self) {
        let missing = {
            let known = self.known();
            let choices = known.playing().into_iter().flat_map(|profile| {
                profile.narrator.iter().chain(profile.cast.iter().flat_map(|somebody| somebody.voices.iter()))
            });
            let mut engines: Vec<String> = choices
                .map(|choice| choice.engine.clone())
                .filter(|engine| !known.voices.contains_key(engine))
                .collect();
            engines.sort_unstable();
            engines.dedup();
            engines
        };
        for engine in missing {
            self.look_up_voices(&engine);
        }
    }

    /// Asks for the voices of an engine, unless they are known.
    pub fn look_up_voices(&self, engine: &str) {
        if engine.is_empty() || self.known().voices.contains_key(engine) {
            return;
        }
        // An empty list keeps us from asking twice.
        self.known.borrow_mut().voices.insert(engine.to_owned(), Vec::new());
        let name = engine.to_owned();
        self.ask(Request::Voices { engine: name.clone() }, move |hub, answer| match answer {
            Ok(Answer::Voices { voices }) => {
                hub.known.borrow_mut().voices.insert(name, voices);
                hub.tell(&Happening::Changed);
            }
            Ok(_) => {}
            Err(_) => drop(hub.known.borrow_mut().voices.remove(&name)),
        });
    }
}
