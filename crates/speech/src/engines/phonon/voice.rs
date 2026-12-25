//! The file of a voice: how somebody sounds for ten seconds, in the numbers of the network.

use std::path::Path;

/// Numbers for each moment.
pub(super) const WIDTH: usize = 512;
/// More moments than any voice has. Whatever claims more is no voice.
const LONGEST: usize = 1000;

/// The numbers, moment after moment for the first of them, then for the second.
pub(super) fn open(path: &Path) -> Result<Vec<f32>, String> {
    parse(&std::fs::read(path).map_err(|error| error.to_string())?)
}

/// The format is safetensors: the length of a header, the header, and the numbers. There is only one tensor in
/// it, so what the header says about its place is not needed.
fn parse(file: &[u8]) -> Result<Vec<f32>, String> {
    let (length, rest) = file.split_first_chunk().ok_or("The file is too short.")?;
    let length = usize::try_from(u64::from_le_bytes(*length)).map_err(|error| error.to_string())?;
    let numbers = rest.get(length..).ok_or("The file is cut off.")?;
    let (numbers, left) = numbers.as_chunks::<4>();
    let moments = numbers.len() / WIDTH;
    if !left.is_empty() || moments * WIDTH != numbers.len() || !(1..LONGEST).contains(&moments) {
        return Err("The file is not a voice of Phonon.".to_owned());
    }
    Ok(numbers.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(numbers: usize) -> Vec<u8> {
        let mut file = 2_u64.to_le_bytes().to_vec();
        file.extend(b"{}");
        file.extend((0..numbers).flat_map(|number| (number as f32).to_le_bytes()));
        file
    }

    #[test]
    fn the_numbers_follow_the_header() {
        let voice = parse(&file(2 * WIDTH)).unwrap();
        assert_eq!((voice.len(), voice[3]), (1024, 3.0));
    }

    #[test]
    fn whatever_is_no_voice_is_refused() {
        for file in [Vec::new(), file(0), file(WIDTH + 1), vec![255; 40], file(WIDTH)[..100].to_vec()] {
            assert!(parse(&file).is_err());
        }
    }
}
