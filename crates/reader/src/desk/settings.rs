//! What the player changes while the reader runs, and shortcuts.

use std::time::Duration;

use locutura_casting::SettingsFile;
use locutura_core::{OnNext, PACES, Settings};
use locutura_platform::Shortcut;
use locutura_protocol::News;

use super::Desk;
use super::troubles::Place;
use crate::client::Question;
use crate::eyes::EyesOrder;
use crate::sound::SoundOrder;
use crate::world::Key;

/// How much faster or slower with each press of a shortcut.
const STEP: f32 = 0.1;
/// Whoever moves a slider changes the settings many times a second. They are written when it has come to rest.
const COMES_TO_REST: Duration = Duration::from_secs(1);

impl Desk {
    /// Replaces all settings.
    pub(super) fn keep_settings(&mut self, question: Question, settings: Settings) {
        self.save_settings_at = None;
        self.later(
            &self.ways.clerk,
            move |ways| SettingsFile::at(ways.folders.settings()).save(&settings).map(|()| settings),
            |desk, saved| match saved {
                Err(error) => question.fail(error),
                Ok(settings) => {
                    desk.troubles.set(Place::Settings, None);
                    desk.use_settings(settings);
                    question.done();
                }
            },
        );
    }

    fn use_settings(&mut self, settings: Settings) {
        let before = std::mem::replace(&mut self.settings, settings);
        let now = &self.settings;
        let (device, shortcuts, engine) = (
            (before.speech.device != now.speech.device).then(|| now.speech.device.clone()),
            before.shortcuts != now.shortcuts,
            before.speech.engine != now.speech.engine,
        );
        let light = before.reading.light;
        if let Some(device) = device {
            self.order_sound(SoundOrder::Device(device));
        }
        if shortcuts {
            self.listen_for_shortcuts();
        }
        if engine {
            self.forgive_engines();
        }
        if self.settings.offline {
            self.stop_fetching();
        }
        if light != self.settings.reading.light {
            self.order_eyes(EyesOrder::Light(!light));
        }
        self.follow_settings();
        self.tell(&News::Settings { settings: Box::new(self.settings.clone()) });
    }

    /// Pace, volume and rules for reading count at once.
    fn follow_settings(&mut self) {
        if let Some(game) = &mut self.game {
            game.pacing.set_reading(self.settings.reading.clone());
            game.pacing.set_pace(self.settings.speech.pace);
        }
        let pace = self.pace();
        if let Some(feed) = self.mouth.feed() {
            feed.controls().set_volume(self.settings.speech.volume);
            feed.controls().set_pace(pace);
        }
    }

    /// Changes something in passing: it counts at once and is written to the disk a little later.
    fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.follow_settings();
        self.save_settings_at = Some(self.now + COMES_TO_REST);
        self.tell(&News::Settings { settings: Box::new(self.settings.clone()) });
    }

    pub(super) fn set_pace(&mut self, question: Question, pace: f32) {
        if !PACES.contains(&pace) {
            let (least, most) = (PACES.start(), PACES.end());
            return question.fail(format!("The pace has to lie between {least} and {most}. 1 is usual."));
        }
        self.change(|settings| settings.speech.pace = pace);
        question.done();
    }

    pub(super) fn set_volume(&mut self, question: Question, volume: f32) {
        if !(0.0..=1.0).contains(&volume) {
            return question.fail("The volume has to lie between 0 and 1.");
        }
        self.change(|settings| settings.speech.volume = volume);
        question.done();
    }

    pub(super) fn set_on_next(&mut self, on_next: OnNext) {
        self.change(|settings| settings.reading.on_next = on_next);
    }

    /// Writes what was changed in passing.
    pub(super) fn save_settings(&mut self) {
        self.save_settings_at = None;
        let settings = self.settings.clone();
        self.later(
            &self.ways.clerk,
            move |ways| SettingsFile::at(ways.folders.settings()).save(&settings),
            |desk, saved| desk.troubles.set(Place::Settings, saved.err().map(|error| error.to_string())),
        );
    }

    /// Takes the shortcuts from the settings.
    pub(super) fn listen_for_shortcuts(&mut self) {
        // The old ones first: a shortcut belongs to one at a time, even if both are us.
        self.keys = None;
        let shortcuts = &self.settings.shortcuts;
        let mut troubles = Vec::new();
        let mut wanted = Vec::new();
        for (text, key) in [
            (&shortcuts.panel, Key::Panel),
            (&shortcuts.pause, Key::Pause),
            (&shortcuts.repeat, Key::Repeat),
            (&shortcuts.skip, Key::Skip),
            (&shortcuts.slower, Key::Slower),
            (&shortcuts.faster, Key::Faster),
            (&shortcuts.describe, Key::Describe),
        ] {
            match text.parse::<Shortcut>() {
                _ if text.trim().is_empty() => {}
                Ok(shortcut) => wanted.push((shortcut, key)),
                Err(error) => troubles.push(error.to_string()),
            }
        }
        let (keys, refused) = self.ways.world.windows.listen(&wanted, self.ways.keys.clone());
        self.keys = Some(keys);
        troubles.extend(refused);
        self.troubles.set(Place::Shortcuts, Some(troubles.join(" ")));
    }

    /// A shortcut was pressed.
    pub fn press(&mut self, key: Key, now: locutura_core::Moment) {
        self.now = now;
        match key {
            Key::Panel => self.tell(&News::TogglePanel),
            Key::Pause => self.pause(!self.paused),
            Key::Repeat => self.repeat(),
            Key::Skip => self.skip(),
            Key::Slower => self.step_pace(-STEP),
            Key::Faster => self.step_pace(STEP),
            Key::Describe => self.describe(None),
        }
    }

    fn step_pace(&mut self, step: f32) {
        // Tenths are not exact in binary, and people read this number.
        let pace = ((self.settings.speech.pace + step) * 20.0).round() / 20.0;
        self.change(|settings| settings.speech.pace = pace.clamp(*PACES.start(), *PACES.end()));
    }
}
