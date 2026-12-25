//! When a line is over, and how many latents are turned into sound at a time.

use super::flow::LATENT;

/// Samples in the sound of one latent: 80 ms.
pub(super) const FRAME: usize = 1920;
/// How sure the network must be that the line is over.
const SURE: f32 = 4.0;
/// Quieter than this is silence, as the root of the mean square: 60 decibels below the loudest.
const SILENCE: f32 = 0.001;
/// Louder than this is a voice.
const VOICE: f32 = 0.01;
/// Silent frames after which a clause without a pause inside is over. The network itself says so half a second
/// later. Tried with 150 clauses in six voices: none was cut off.
const ENOUGH: usize = 2;

/// Follows a line from latent to latent.
pub(super) struct Progress {
    /// Latents that have not been turned into sound yet.
    waiting: Vec<f32>,
    /// How many latents make the next piece. The first pieces are short, because the player is waiting.
    group: usize,
    made: usize,
    most: usize,
    /// Latents that still have to come after the network has said that the line is over.
    left: Option<usize>,
    after: usize,
    pauses: bool,
    has_spoken: bool,
    silent: usize,
    is_over: bool,
}

/// Whether the voice pauses inside the text, so that silence does not mean that it has finished.
pub(super) fn pauses(text: &str) -> bool {
    let inside = text.trim_end_matches(|sign: char| !sign.is_alphanumeric());
    inside.contains(|sign: char| !sign.is_alphanumeric() && !" '-".contains(sign))
}

/// The largest number of latents that are turned into sound at once.
const LARGEST_GROUP: usize = 4;

impl Progress {
    /// `pieces` is the length of the text in pieces, `pauses` whether the voice pauses inside it.
    pub(super) const fn new(pieces: usize, words: usize, pauses: bool) -> Self {
        Self {
            waiting: Vec::new(),
            group: 1,
            made: 0,
            // Three pieces a second is slower than any voice speaks. A line that goes on has got lost.
            most: (pieces * 25).div_ceil(6) + 25,
            left: None,
            after: if words <= 4 { 3 } else { 1 },
            pauses,
            has_spoken: false,
            silent: 0,
            is_over: false,
        }
    }

    /// Takes the next latent. Gives those that are to be turned into sound now, if any are.
    pub(super) fn add(&mut self, latent: &[f32], end: f32) -> Option<Vec<f32>> {
        self.waiting.extend_from_slice(latent);
        self.made += 1;
        if self.left.is_none() && end > SURE {
            self.left = Some(self.after);
        }
        self.is_over |= self.left == Some(0) || self.made >= self.most;
        self.left = self.left.map(|left| left.saturating_sub(1));
        let is_due = self.is_over || self.waiting.len() >= self.group * LATENT;
        is_due.then(|| {
            self.group = (self.group + 1).min(LARGEST_GROUP);
            std::mem::take(&mut self.waiting)
        })
    }

    /// Listens to what came out, and ends the line early if nothing more can come.
    pub(super) fn listen(&mut self, samples: &[f32]) {
        for frame in samples.chunks(FRAME) {
            let square = frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32;
            let loudness = square.sqrt();
            self.has_spoken |= loudness > VOICE;
            self.silent = if loudness < SILENCE { self.silent + 1 } else { 0 };
        }
        self.is_over |= !self.pauses && self.has_spoken && self.silent >= ENOUGH;
    }

    pub(super) const fn is_over(&self) -> bool {
        self.is_over
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOT_YET: f32 = -9.0;

    /// Makes latents until the line is over. The network says so with latent number `end`; from frame number
    /// `silent` on there is nothing to hear. Gives the sizes of the pieces.
    fn pieces(mut progress: Progress, end: usize, silent: usize) -> Vec<usize> {
        let (mut sizes, mut frames) = (Vec::new(), 0);
        for number in 1.. {
            let sure = if number >= end { 9.0 } else { NOT_YET };
            if let Some(latents) = progress.add(&[0.0; LATENT], sure) {
                let count = latents.len() / LATENT;
                sizes.push(count);
                for _ in 0..count {
                    frames += 1;
                    let loudness = if frames >= silent { 0.0 } else { 0.1 };
                    progress.listen(&[loudness; FRAME]);
                }
            }
            if progress.is_over() {
                break;
            }
        }
        sizes
    }

    #[test]
    fn only_signs_inside_make_a_pause() {
        assert!(pauses("Wait, what?") && pauses("No. No!"));
        assert!(!pauses("Don't touch that!") && !pauses("Fine..."));
    }

    #[test]
    fn the_first_pieces_are_short() {
        assert_eq!(pieces(Progress::new(20, 9, true), 12, 99), [1, 2, 3, 4, 3]);
    }

    #[test]
    fn a_short_text_gets_time_to_die_away() {
        let count = |words| pieces(Progress::new(20, words, true), 10, 99).iter().sum::<usize>();
        assert_eq!((count(3), count(9)), (13, 11));
    }

    #[test]
    fn silence_ends_a_clause_but_not_a_pause() {
        let count = |pauses| pieces(Progress::new(20, 9, pauses), 30, 9).iter().sum::<usize>();
        assert_eq!((count(false), count(true)), (10, 31));
    }

    #[test]
    fn a_line_that_gets_lost_is_ended() {
        assert_eq!(pieces(Progress::new(6, 3, true), usize::MAX, 9999).iter().sum::<usize>(), 50);
    }
}
