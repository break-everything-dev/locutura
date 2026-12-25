//! A sound card that nobody hears.

use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded};

use crate::feed::Feed;
use crate::mixer::{Mixer, Sounding, mixer};
use crate::{AudioError, Output};

const RATE: u32 = 48_000;
/// As often as a real one asks for more.
const PIECE: Duration = Duration::from_millis(10);
const SAMPLES: usize = RATE as usize / 100;

/// Takes the sound exactly as fast as a loudspeaker does, and plays it to nobody: for machines without
/// one, and for measurements.
pub struct Silence {
    feed: Feed,
    awake: Sender<bool>,
}

impl Silence {
    /// What would be heard is reported to `news`, and handed to `listener` in pieces of 10 ms with 48000
    /// samples a second.
    pub fn open(news: Sender<Sounding>, listener: impl FnMut(&[f32]) + Send + 'static) -> Self {
        let (feed, mixer) = mixer(RATE, news);
        let (awake, orders) = bounded(4);
        thread::spawn(move || play(mixer, &orders, listener));
        Self { feed, awake }
    }
}

impl Output for Silence {
    fn feed(&self) -> &Feed {
        &self.feed
    }

    fn is_broken(&self) -> bool {
        false
    }

    fn rest(&self) -> Result<(), AudioError> {
        let _ = self.awake.send(false);
        Ok(())
    }

    fn wake(&self) -> Result<(), AudioError> {
        let _ = self.awake.send(true);
        Ok(())
    }
}

/// Plays until the owner is gone.
fn play(mut mixer: Mixer, orders: &Receiver<bool>, mut listener: impl FnMut(&[f32])) {
    let mut out = [0.0; SAMPLES];
    let mut next = Instant::now();
    loop {
        match orders.recv_deadline(next) {
            Ok(true) => {}
            Ok(false) => {
                while matches!(orders.recv(), Ok(false)) {}
                next = Instant::now();
            }
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                mixer.fill(&mut out);
                listener(&out);
                next += PIECE;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_of_sound_takes_a_second_and_none_while_it_rests() {
        let (news_in, news) = bounded(8);
        let silence = Silence::open(news_in, |_| {});
        silence.rest().unwrap();
        let mut piece = silence.feed().begin(1, RATE, 0.0);
        assert!(piece.push(&vec![0.1; SAMPLES * 20]).is_continue());
        assert!(piece.finish(Duration::ZERO).is_continue());
        assert!(news.recv_timeout(Duration::from_millis(50)).is_err(), "it rests");
        silence.wake().unwrap();
        assert_eq!(news.recv(), Ok(Sounding::Started(1)));
        let begun = Instant::now();
        assert_eq!(news.recv(), Ok(Sounding::Ended(1)));
        assert!(begun.elapsed() > Duration::from_millis(150), "{:?}", begun.elapsed());
    }
}
