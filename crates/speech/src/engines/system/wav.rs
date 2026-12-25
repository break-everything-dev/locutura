//! Reads the WAV files in which Windows hands over what it has said.

/// The samples of the first channel, at `rate` a second. Nothing if it is no file of 16-bit samples.
pub(super) fn samples(file: &[u8], rate: u32) -> Option<Vec<f32>> {
    let mut rest = file.strip_prefix(b"RIFF")?.get(4..)?.strip_prefix(b"WAVE")?;
    let mut format = None;
    loop {
        let (name, after) = rest.split_first_chunk::<4>()?;
        let (size, after) = after.split_first_chunk::<4>()?;
        // The size of what is being written while it is read may be too large.
        let size = (u32::from_le_bytes(*size) as usize).min(after.len());
        let (body, after) = after.split_at(size);
        match name {
            b"fmt " => {
                let number = |at: usize| Some(u16::from_le_bytes(*body.get(at..)?.first_chunk()?));
                let from = u32::from_le_bytes(*body.get(4..)?.first_chunk()?);
                format = Some((usize::from(number(2)?), from, number(14)?));
            }
            b"data" => {
                let (channels, from, bits) = format?;
                if bits != 16 || channels == 0 || from == 0 {
                    return None;
                }
                let first = body.as_chunks::<2>().0.iter().step_by(channels);
                let samples = first.map(|&bytes| f32::from(i16::from_le_bytes(bytes)) / 32768.0).collect();
                return Some(brought_to(samples, from, rate));
            }
            _ => {}
        }
        // Blocks begin at even places.
        rest = after.get(size % 2..)?;
    }
}

/// Lines between the samples are good enough for speech that was made for a telephone.
fn brought_to(samples: Vec<f32>, from: u32, to: u32) -> Vec<f32> {
    if from == to || samples.is_empty() {
        return samples;
    }
    let count = samples.len() as u64 * u64::from(to) / u64::from(from);
    let at = |place: usize| samples[place.min(samples.len() - 1)];
    let between = |index: u64| {
        let place = index as f64 * f64::from(from) / f64::from(to);
        let share = place.fract() as f32;
        at(place as usize) * (1.0 - share) + at(place as usize + 1) * share
    };
    (0..count).map(between).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let mut file = b"RIFF\0\0\0\0WAVELIST\x03\0\0\0abc\0fmt \x10\0\0\0\x01\0".to_vec();
        file.extend(channels.to_le_bytes());
        file.extend(rate.to_le_bytes());
        file.extend([0, 0, 0, 0, 2, 0, 16, 0]);
        file.extend(b"data");
        file.extend((samples.len() as u32 * 2).to_le_bytes());
        file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        file
    }

    #[test]
    fn samples_are_found_behind_whatever_else_is_in_the_file() {
        assert_eq!(samples(&file(16_000, 1, &[0, 16_384, -16_384]), 16_000), Some(vec![0.0, 0.5, -0.5]));
        assert_eq!(samples(&file(16_000, 2, &[16_384, 1, -16_384, 1]), 16_000), Some(vec![0.5, -0.5]));
    }

    #[test]
    fn another_rate_is_brought_to_ours() {
        assert_eq!(samples(&file(8_000, 1, &[0, 16_384]), 16_000), Some(vec![0.0, 0.25, 0.5, 0.5]));
    }

    #[test]
    fn what_is_no_sound_is_refused() {
        for file in [Vec::new(), b"RIFF".to_vec(), file(0, 1, &[1]), file(16_000, 1, &[1, 2])[..40].to_vec()]
        {
            assert_eq!(samples(&file, 16_000), None);
        }
    }
}
