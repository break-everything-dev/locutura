use locutura_core::{PIXEL, Picture, PixelArea};

/// Blue, green, red.
pub(super) type Colour = [u8; 3];

/// Colours that are closer than this to one that is more frequent are taken for the same.
const APART: u8 = 36;
/// How far a pixel may be from a colour to count as that colour.
pub(super) const SAME: u8 = 40;

/// Colours that are frequent in some places of a picture, the most frequent first.
///
/// Letters are filled with one even colour, so it stands out among the pixels of a line even if they
/// cover little of it.
pub(super) fn frequent(picture: &Picture, places: &[PixelArea]) -> Vec<Colour> {
    /// How many are worth a closer look.
    const LOOKED_AT: usize = 24;
    const KEPT: usize = 8;

    // Four bits of each part of a colour are enough to tell them apart.
    let mut bins = vec![Bin::default(); 1 << 12];
    let mut all = 0;
    for row in rows(picture, places) {
        all += row.len();
        for pixel in row {
            let bin = pixel[..3].iter().fold(0, |bin, part| bin << 4 | usize::from(part >> 4));
            bins[bin].add(*pixel);
        }
    }
    bins.sort_unstable_by_key(|bin| std::cmp::Reverse(bin.count));
    let mut colours: Vec<Colour> = Vec::new();
    for bin in bins.iter().take(LOOKED_AT).take_while(|bin| bin.count * 250 > all) {
        let colour = bin.average();
        if colours.len() < KEPT && colours.iter().all(|other| distance(colour, *other) > APART) {
            colours.push(colour);
        }
    }
    colours
}

/// The largest difference in one of the three parts.
pub(super) fn distance(one: Colour, other: Colour) -> u8 {
    (0..3).map(|part| one[part].abs_diff(other[part])).max().unwrap_or(0)
}

pub(super) fn of(pixel: [u8; PIXEL]) -> Colour {
    [pixel[0], pixel[1], pixel[2]]
}

/// The rows of pixels of some places, one place after the other.
pub(super) fn rows<'a>(
    picture: &'a Picture,
    places: &'a [PixelArea],
) -> impl Iterator<Item = &'a [[u8; PIXEL]]> {
    places.iter().flat_map(move |place| {
        (place.top..place.top + place.height).map(move |row| {
            &picture.row(row).as_chunks::<PIXEL>().0[place.left as usize..][..place.width as usize]
        })
    })
}

/// Adds up pixels of about the same colour.
#[derive(Debug, Clone, Default)]
pub(super) struct Bin {
    pub(super) count: usize,
    sum: [usize; 3],
}

impl Bin {
    pub(super) fn add(&mut self, pixel: [u8; PIXEL]) {
        self.count += 1;
        for (sum, part) in self.sum.iter_mut().zip(pixel) {
            *sum += usize::from(part);
        }
    }

    pub(super) fn average(&self) -> Colour {
        self.sum.map(|sum| (sum / self.count.max(1)) as u8)
    }
}
