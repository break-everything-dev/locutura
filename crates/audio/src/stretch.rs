//! Changes the pace of speech without changing its pitch.

/// Blocks of this many seconds are laid over each other.
const OVERLAP: f32 = 0.012;
/// A block may be taken from this many seconds earlier or later than its place, wherever it fits best.
/// Both directions together have to cover one swing of the lowest voice, about 65 a second.
const REACH: f32 = 0.008;
/// The search looks at every so many-th sample at 48 kHz, then at every one around the best.
const COARSE: usize = 8;

/// The fastest pace that can be asked for: what is set, times what catching up adds.
pub(crate) const FASTEST: f32 = 5.0;
/// The slowest.
pub(crate) const SLOWEST: f32 = 0.4;

/// Speech is cut into short blocks, which are put closer together or further apart (WSOLA). Each one is
/// shifted a little so that its waves continue those of the block before. At a pace of 1 every sample
/// comes out as it went in.
pub(crate) struct Stretch {
    overlap: usize,
    reach: usize,
    /// Rises from 0 to 1 over the overlap.
    rise: Vec<f32>,
    /// Input that may still be needed. Filled from the front; never grows.
    held: Vec<f32>,
    filled: usize,
    /// Where in `held` the last block would go on, if it did.
    going_on: usize,
    /// Where in `held` the next block should start according to the pace.
    due: f64,
    /// Nothing is sounding, so the next block fades in.
    silent: bool,
}

impl Stretch {
    pub fn new(rate: u32) -> Self {
        let overlap = (rate as f32 * OVERLAP) as usize;
        let reach = (rate as f32 * REACH) as usize;
        let rise = (0..overlap)
            .map(|n| 0.5 - 0.5 * (std::f32::consts::PI * (n as f32 + 0.5) / overlap as f32).cos())
            .collect();
        let furthest = (overlap as f32 * FASTEST) as usize + overlap + 2 * reach;
        Self {
            overlap,
            reach,
            rise,
            held: vec![0.0; furthest + 2 * overlap + reach],
            filled: 0,
            going_on: 0,
            due: 0.0,
            silent: true,
        }
    }

    /// Samples in each block that comes out.
    pub fn block(&self) -> usize {
        self.overlap
    }

    /// Input that was taken in but has not been played.
    pub fn waiting(&self) -> usize {
        self.filled - self.going_on.min(self.filled)
    }

    /// How much more input is needed for the next block.
    pub fn missing(&self) -> usize {
        let needed = (self.due as usize + self.reach).max(self.going_on) + self.overlap;
        needed.saturating_sub(self.filled)
    }

    /// Forgets the last samples that it was given, as if it had never had them.
    pub fn give_back(&mut self, samples: usize) {
        self.filled -= samples.min(self.waiting());
    }

    /// Forgets everything. The next block fades in.
    pub fn clear(&mut self) {
        (self.filled, self.going_on, self.due, self.silent) = (0, 0, 0.0, true);
    }

    /// Makes the next block of [`block`](Self::block) samples. `more` fills a buffer with input and
    /// returns how much there was. Returns whether anything is sounding.
    pub fn next(&mut self, pace: f32, mut more: impl FnMut(&mut [f32]) -> usize, out: &mut [f32]) -> bool {
        let pace = f64::from(pace.clamp(SLOWEST, FASTEST));
        self.forget_what_is_past();
        if self.missing() > 0 {
            let room = &mut self.held[self.filled..];
            self.filled += more(room);
        }
        if self.missing() > 0 {
            return self.run_dry(out);
        }

        let usual = (pace - 1.0).abs() < 1e-3;
        let start = match (self.silent, usual) {
            (true, _) => self.due as usize,
            (false, true) => self.going_on,
            (false, false) => self.best_start(),
        };
        for (n, sample) in out[..self.overlap].iter_mut().enumerate() {
            let before = if self.silent { 0.0 } else { self.held[self.going_on + n] };
            *sample = before + (self.held[start + n] - before) * self.rise[n];
        }
        // At the usual pace the blocks simply go on, so the plan follows them and not the other way round.
        let from = if usual { start as f64 } else { self.due };
        self.due = from + self.overlap as f64 * pace;
        self.going_on = start + self.overlap;
        self.silent = false;
        true
    }

    /// There is not enough input. What is sounding fades out instead of breaking off.
    fn run_dry(&mut self, out: &mut [f32]) -> bool {
        let out = &mut out[..self.overlap];
        out.fill(0.0);
        if self.silent {
            return false;
        }
        let rest = self.filled.saturating_sub(self.going_on).min(self.overlap);
        for n in 0..rest {
            out[n] = self.held[self.going_on + n] * (1.0 - self.rise[n]);
        }
        self.due = (self.going_on + rest) as f64;
        self.going_on += rest;
        self.silent = true;
        true
    }

    fn forget_what_is_past(&mut self) {
        let past = self.going_on.min((self.due as usize).saturating_sub(self.reach)).min(self.filled);
        self.held.copy_within(past..self.filled, 0);
        self.filled -= past;
        self.going_on -= past;
        self.due -= past as f64;
    }

    /// The place around the due one whose waves are most like those that would have come.
    fn best_start(&self) -> usize {
        let wanted = &self.held[self.going_on..][..self.overlap];
        let first = (self.due as usize).saturating_sub(self.reach);
        let last = self.due as usize + self.reach;
        let coarse = (first..=last)
            .step_by(COARSE)
            .max_by(|&a, &b| self.likeness(wanted, a, 4).total_cmp(&self.likeness(wanted, b, 4)))
            .unwrap_or(first);
        (coarse.saturating_sub(COARSE - 1).max(first)..=(coarse + COARSE - 1).min(last))
            .max_by(|&a, &b| self.likeness(wanted, a, 2).total_cmp(&self.likeness(wanted, b, 2)))
            .unwrap_or(coarse)
    }

    /// How alike two stretches are, whatever their loudness: 1 is the same, 0 has nothing in common.
    fn likeness(&self, wanted: &[f32], start: usize, step: usize) -> f32 {
        let (mut product, mut energy) = (0.0_f32, 1e-9_f32);
        for (a, b) in wanted.iter().step_by(step).zip(self.held[start..].iter().step_by(step)) {
            product += a * b;
            energy += b * b;
        }
        product / energy.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Something like a vowel: a pitch of 120 Hz with overtones that fade.
    fn vowel(seconds: f32) -> Vec<f32> {
        (0..(seconds * RATE as f32) as usize)
            .map(|n| {
                let turn = std::f32::consts::TAU * 120.0 * n as f32 / RATE as f32;
                (1..12).map(|k| (turn * k as f32).sin() / (k * k) as f32).sum::<f32>() * 0.4
            })
            .collect()
    }

    fn stretched(sound: &[f32], pace: f32) -> Vec<f32> {
        let mut stretch = Stretch::new(RATE);
        let (mut rest, mut out, mut block) = (sound, Vec::new(), vec![0.0; stretch.block()]);
        while stretch.next(
            pace,
            |room| {
                let length = room.len().min(rest.len());
                room[..length].copy_from_slice(&rest[..length]);
                rest = &rest[length..];
                length
            },
            &mut block,
        ) {
            out.extend_from_slice(&block);
        }
        out
    }

    /// The pitch, from the distance at which the sound is most like itself.
    fn pitch(sound: &[f32]) -> f32 {
        let sound = &sound[sound.len() / 2..][..4_800];
        let like = |lag: usize| sound[lag..].iter().zip(sound).map(|(a, b)| a * b).sum::<f32>();
        let lag = (200..700).max_by(|&a, &b| like(a).total_cmp(&like(b))).unwrap();
        RATE as f32 / lag as f32
    }

    #[test]
    fn at_the_usual_pace_nothing_is_changed() {
        let sound = vowel(0.5);
        let out = stretched(&sound, 1.0);
        let start = Stretch::new(RATE).block();
        let same = out.len() - 2 * start;
        assert_eq!(out[start..same], sound[start..same]);
    }

    #[test]
    fn the_pace_changes_the_length_and_not_the_pitch() {
        let sound = vowel(1.5);
        for pace in [0.5, 0.8, 1.25, 1.6, 2.0, 3.0] {
            let out = stretched(&sound, pace);
            let length = out.len() as f32 / RATE as f32;
            assert!((length - 1.5 / pace).abs() < 0.06, "pace {pace}: {length} s");
            assert!((pitch(&out) - 120.0).abs() < 1.5, "pace {pace}: {} Hz", pitch(&out));
        }
    }

    #[test]
    fn there_are_no_clicks() {
        let sound = vowel(1.0);
        let steepest = |sound: &[f32]| sound.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        for pace in [0.6, 1.3, 2.4] {
            assert!(steepest(&stretched(&sound, pace)) < 1.5 * steepest(&sound), "pace {pace}");
        }
    }

    #[test]
    fn a_pause_in_the_input_fades_out_and_in() {
        let sound = vowel(0.2);
        let mut stretch = Stretch::new(RATE);
        let mut block = vec![0.0; stretch.block()];
        let mut supply = sound.iter().copied();
        let mut out = Vec::new();
        for turn in 0..60 {
            let open = !(20..30).contains(&turn);
            stretch.next(
                1.0,
                |room| {
                    let length = if open { room.len().min(700).min(supply.len()) } else { 0 };
                    room[..length].iter_mut().for_each(|sample| *sample = supply.next().unwrap());
                    length
                },
                &mut block,
            );
            out.extend_from_slice(&block);
        }
        let steepest = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(steepest < 0.08, "a jump of {steepest}");
    }
}
