//! The thread that owns the loudspeaker.
//!
//! Opening one can take a while, and some systems want it to be opened, used and closed by the same thread.
//! It sleeps, but for two short looks a second while sound is on.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use locutura_audio::{Feed, Output, Sounding};

use crate::desk::Message;
use crate::guard::{guarded, has_stumbled};
use crate::world::Sound;

/// How often to see whether the device is still there while it plays.
const CHECK: Duration = Duration::from_millis(500);
/// How often to look for a device if there is none.
const SEARCH: Duration = Duration::from_secs(2);

/// What the thread is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundOrder {
    /// Play on this device from now on, or on the one that the system uses.
    Device(Option<String>),
    /// There will be something to say.
    Wake,
    /// There has been nothing to say for a while.
    Rest,
}

/// What it has to say.
#[derive(Clone)]
pub enum SoundNews {
    /// Here is where sound goes in from now on. What went in elsewhere is lost.
    Open(Feed),
    /// Nothing can be heard, for this reason.
    Silent(String),
}

/// Follows orders until nobody can give any more.
pub fn run(
    sound: &Arc<dyn Sound>,
    orders: &Receiver<SoundOrder>,
    news: &Sender<Message>,
    soundings: &Sender<Sounding>,
) {
    let mut device = None;
    while guarded(|| follow(&mut device, sound, orders, news, soundings)).is_none() {
        let _ = news.send(Message::Sound(SoundNews::Silent(has_stumbled("The loudspeaker"))));
        thread::sleep(SEARCH);
    }
}

fn follow(
    device: &mut Option<String>,
    sound: &Arc<dyn Sound>,
    orders: &Receiver<SoundOrder>,
    news: &Sender<Message>,
    soundings: &Sender<Sounding>,
) {
    let mut output: Option<Box<dyn Output>> = None;
    let mut awake = true;
    let mut complained = String::new();
    loop {
        if output.as_ref().is_some_and(|output| output.is_broken()) {
            output = None;
        }
        if output.is_none() {
            let told = match sound.open(device.as_deref(), soundings.clone()) {
                Ok(opened) => {
                    complained.clear();
                    let feed = opened.feed().clone();
                    (output, awake) = (Some(opened), true);
                    news.send(Message::Sound(SoundNews::Open(feed)))
                }
                Err(error) if error.to_string() == complained => Ok(()),
                Err(error) => {
                    complained = error.to_string();
                    news.send(Message::Sound(SoundNews::Silent(complained.clone())))
                }
            };
            if told.is_err() {
                return;
            }
        }
        let order = match &output {
            Some(_) if !awake => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(_) => orders.recv_timeout(CHECK),
            None => orders.recv_timeout(SEARCH),
        };
        match order {
            Ok(SoundOrder::Device(wanted)) if wanted == *device => {}
            Ok(SoundOrder::Device(wanted)) => (*device, output) = (wanted, None),
            Ok(order) => {
                awake = order == SoundOrder::Wake;
                let Some(playing) = &output else { continue };
                let done = if awake { playing.wake() } else { playing.rest() };
                if let Err(error) = done {
                    tracing::warn!(%error, "the sound card does not do as it is told");
                    // Another one is opened instead.
                    output = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}
