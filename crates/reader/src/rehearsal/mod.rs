//! A world for tests and measurements: the made-up game instead of a window, somebody who knows what is
//! written on it instead of the networks, a voice that hums, and a clock that is not in a hurry.
//!
//! Everything between them is the real thing. [`Rehearsal`] runs it on one thread and in simulated time, so
//! that a minute of play takes a moment and always goes the same way.

mod game;
mod humming;
mod knowing;
mod simulation;

pub use game::{MadeUpGame, Sight, Time};
pub use humming::Humming;
pub use knowing::Knowing;
pub use simulation::{Heard, Rehearsal, rehearse, rehearse_with};

use std::sync::Arc;

use locutura_audio::{AudioError, Output, Silence, Sounding};
use locutura_casting::{Http, Request, Response};
use locutura_protocol::{Download, Host};

use crate::world::{Failure, Shop, Sound};

/// Plays to nobody, in real time.
pub struct NobodyListens;

impl Sound for NobodyListens {
    fn open(
        &self,
        _: Option<&str>,
        news: crossbeam_channel::Sender<Sounding>,
    ) -> Result<Box<dyn Output>, AudioError> {
        Ok(Box::new(Silence::open(news, |_| {})))
    }

    fn devices(&self) -> Result<Vec<String>, AudioError> {
        Ok(Vec::new())
    }
}

/// An internet that is not there, with nothing to fetch.
pub struct NoInternet;

impl Http for NoInternet {
    fn send(&self, _: &Request) -> Result<Response, String> {
        Err("there is no internet in a rehearsal".to_owned())
    }
}

impl Shop for NoInternet {
    fn downloads(&self) -> Vec<Download> {
        Vec::new()
    }

    fn hosts(&self) -> Vec<Host> {
        Vec::new()
    }

    fn fetch(&self, id: &str, _: &mut dyn FnMut(u64, u64) -> bool) -> Result<u64, Failure> {
        Err(format!("There is nothing called “{id}” in a rehearsal.").into())
    }

    fn discard(&self, _: &str) -> Result<(), Failure> {
        Ok(())
    }
}

/// The world of a rehearsal in which this game is played.
pub fn world(game: &Arc<MadeUpGame>, sound: Arc<dyn Sound>) -> crate::world::World {
    crate::world::World {
        windows: game.clone(),
        sight: Arc::new(Knowing::the(game)),
        speech: Arc::new(Humming),
        sound,
        web: Arc::new(NoInternet),
        shop: Arc::new(NoInternet),
    }
}
