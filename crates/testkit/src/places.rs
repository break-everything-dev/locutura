//! Where the story happens: three backdrops from simple shapes.

use crate::paint::{
    Canvas, HEIGHT, block, circle, colour, hills, oval, polygon, rounded, scatter, smooth, wave,
};

/// Where a part of the story happens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Place {
    /// The sea in the evening, with a lighthouse. Light and soft.
    #[default]
    Harbour,
    /// Old houses at night, in the rain. Dark, with fine lines.
    Street,
    /// A room full of lamps. Warm, with many small things in it.
    Workshop,
}

impl Place {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Harbour, Self::Street, Self::Workshop];

    /// The name that stories use.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Harbour => "harbour",
            Self::Street => "street",
            Self::Workshop => "workshop",
        }
    }

    /// The place with that name.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|place| place.name() == name)
    }

    /// Paints what never moves.
    pub(crate) fn paint_still(self, canvas: &mut Canvas<'_>) {
        match self {
            Self::Harbour => harbour(canvas),
            Self::Street => street(canvas),
            Self::Workshop => workshop(canvas),
        }
    }

    /// Paints what moves, as it is after so many seconds.
    pub(crate) fn paint_moving(self, canvas: &mut Canvas<'_>, seconds: f32) {
        match self {
            Self::Harbour => glitter(canvas, seconds),
            Self::Street => rain(canvas, seconds),
            Self::Workshop => lamplight(canvas, seconds),
        }
    }
}

/// Where the sea meets the sky.
const HORIZON: f32 = 432.0;

fn harbour(canvas: &mut Canvas<'_>) {
    let width = canvas.width();
    let sky = block(0.0, 0.0, width, HORIZON);
    canvas.fill_down(
        sky.as_ref(),
        &[
            (0.0, colour(0x3A_35_66, 1.0)),
            (0.42, colour(0x8A_62_8F, 1.0)),
            (0.78, colour(0xE5_9A_8F, 1.0)),
            (1.0, colour(0xF9_D3_A6, 1.0)),
        ],
    );
    for star in 0..40 {
        let (x, y) = (scatter(star) * width, scatter(star + 900) * 170.0);
        canvas.fill(circle(x, y, 0.6 + scatter(star + 77)).as_ref(), colour(0xFF_F4_E0, 0.55 - y / 400.0));
    }
    let sun = width * 0.27;
    canvas.glow(sun, HORIZON - 26.0, 430.0, colour(0xFF_E0_A8, 0.75));
    canvas.fill(circle(sun, HORIZON - 26.0, 44.0).as_ref(), colour(0xFF_F2_D2, 1.0));
    for (x, y, across, light) in [
        (0.10, 226.0, 190.0, 0.30),
        (0.36, 268.0, 240.0, 0.34),
        (0.58, 206.0, 170.0, 0.22),
        (0.80, 252.0, 250.0, 0.30),
        (0.95, 176.0, 160.0, 0.18),
    ] {
        for (shift, down, part) in [(-0.35, 6.0, 0.62), (0.3, 9.0, 0.7), (0.0, 0.0, 1.0)] {
            let cloud = oval(x * width + shift * across, y + down, across * part, 11.0 * part + 3.0);
            canvas.fill(cloud.as_ref(), colour(0xFF_D9_C2, light * 0.6));
        }
    }
    canvas.fill(hills(width, HORIZON - 26.0, 24.0, 520.0, 0.35).as_ref(), colour(0xB5_7F_95, 1.0));
    canvas.fill(hills(width, HORIZON - 6.0, 18.0, 340.0, 0.1).as_ref(), colour(0x86_5F_88, 1.0));
    canvas.fill_down(
        block(0.0, HORIZON, width, HEIGHT - HORIZON).as_ref(),
        &[
            (0.0, colour(0xEF_B9_9C, 1.0)),
            (0.22, colour(0xA8_78_94, 1.0)),
            (0.6, colour(0x5A_4A_7A, 1.0)),
            (1.0, colour(0x2B_28_50, 1.0)),
        ],
    );
    lighthouse(canvas, width * 0.86);
    boat(canvas, width * 0.6);
}

fn lighthouse(canvas: &mut Canvas<'_>, x: f32) {
    let rock = [
        (x - 230.0, HORIZON + 26.0),
        (x - 130.0, HORIZON + 4.0),
        (x - 70.0, HORIZON - 40.0),
        (x + 50.0, HORIZON - 52.0),
        (x + 120.0, HORIZON - 20.0),
        (x + 320.0, HORIZON - 30.0),
        (x + 320.0, HORIZON + 34.0),
        (x, HORIZON + 34.0),
    ];
    canvas
        .fill_down(smooth(&rock).as_ref(), &[(0.0, colour(0x57_40_66, 1.0)), (1.0, colour(0x3B_2F_55, 1.0))]);
    let (foot, top) = (HORIZON - 34.0, HORIZON - 214.0);
    let half = |y: f32| 15.0 + (y - top) / (foot - top) * 11.0;
    let tower = |from: f32, to: f32| {
        polygon(&[(x - half(from), from), (x + half(from), from), (x + half(to), to), (x - half(to), to)])
    };
    canvas.fill(tower(top, foot).as_ref(), colour(0xF1_DD_CF, 1.0));
    for (from, to) in [(0.18, 0.4), (0.6, 0.82)] {
        let along = |part: f32| top + (foot - top) * part;
        canvas.fill(tower(along(from), along(to)).as_ref(), colour(0xC0_62_6B, 1.0));
    }
    let shade = polygon(&[(x + 4.0, top), (x + half(top), top), (x + half(foot), foot), (x + 8.0, foot)]);
    canvas.fill(shade.as_ref(), colour(0x3B_2F_55, 0.28));
    canvas.fill(rounded(x - 21.0, top - 6.0, 42.0, 8.0, 3.0).as_ref(), colour(0x3B_2F_55, 1.0));
    canvas.fill(block(x - 11.0, top - 28.0, 22.0, 22.0).as_ref(), colour(0xF7_D9_A9, 1.0));
    canvas.fill(block(x - 1.0, top - 28.0, 2.0, 22.0).as_ref(), colour(0x3B_2F_55, 1.0));
    let roof = polygon(&[(x - 16.0, top - 27.0), (x, top - 46.0), (x + 16.0, top - 27.0)]);
    canvas.fill(roof.as_ref(), colour(0x3B_2F_55, 1.0));
}

fn boat(canvas: &mut Canvas<'_>, x: f32) {
    let water = HORIZON + 22.0;
    canvas.fill(oval(x + 4.0, water + 7.0, 74.0, 5.0).as_ref(), colour(0x3B_2F_55, 0.35));
    let hull = [
        (x - 62.0, water - 12.0),
        (x + 72.0, water - 15.0),
        (x + 50.0, water + 6.0),
        (x - 46.0, water + 6.0),
    ];
    canvas.fill(polygon(&hull).as_ref(), colour(0x43_33_5A, 1.0));
    canvas.fill(block(x - 2.0, water - 112.0, 3.0, 102.0).as_ref(), colour(0x43_33_5A, 1.0));
    let sail = polygon(&[(x + 4.0, water - 108.0), (x + 4.0, water - 22.0), (x + 60.0, water - 22.0)]);
    canvas.fill(sail.as_ref(), colour(0xFB_E6_D3, 0.95));
    let jib = polygon(&[(x - 5.0, water - 98.0), (x - 5.0, water - 22.0), (x - 44.0, water - 22.0)]);
    canvas.fill(jib.as_ref(), colour(0xE9_BF_B4, 0.95));
}

/// The sun on the water.
fn glitter(canvas: &mut Canvas<'_>, seconds: f32) {
    let sun = canvas.width() * 0.27;
    for number in 0..64 {
        let depth = scatter(number);
        let sway = wave(seconds * (0.12 + 0.1 * scatter(number + 300)) + scatter(number + 200));
        let x = sun + (scatter(number + 100) - 0.5) * (70.0 + depth * 330.0) + sway * 9.0;
        let across = (12.0 + 34.0 * scatter(number + 400)) * (0.5 + depth);
        let shimmer = 0.32 + 0.2 * wave(seconds * 0.31 + scatter(number + 500));
        let strip = oval(x, HORIZON + 5.0 + depth * 150.0, across, 1.0 + depth * 1.6);
        canvas.fill(strip.as_ref(), colour(0xFF_E3_B8, shimmer * (1.0 - depth * 0.6)));
    }
}

fn street(canvas: &mut Canvas<'_>) {
    let width = canvas.width();
    canvas.fill_down(
        block(0.0, 0.0, width, HEIGHT).as_ref(),
        &[(0.0, colour(0x12_18_34, 1.0)), (0.45, colour(0x2B_35_62, 1.0)), (0.8, colour(0x5A_5C_88, 1.0))],
    );
    canvas.glow(width * 0.78, 118.0, 260.0, colour(0xC9_D6_FF, 0.42));
    canvas.fill(circle(width * 0.78, 118.0, 40.0).as_ref(), colour(0xEE_F1_FF, 1.0));
    for (across, down, radius) in [(-14.0, -10.0, 9.0), (12.0, 8.0, 12.0), (-8.0, 18.0, 5.0)] {
        let sea = circle(width * 0.78 + across, 118.0 + down, radius);
        canvas.fill(sea.as_ref(), colour(0xC4_CC_EE, 0.55));
    }
    houses(canvas, 40, 250.0, 118.0, 0x2A_33_5E, 0.0);
    houses(canvas, 80, 330.0, 176.0, 0x1C_23_47, 0.16);
    let road = [(0.0, 520.0), (width, 520.0), (width, HEIGHT), (0.0, HEIGHT)];
    canvas.fill_down(
        polygon(&road).as_ref(),
        &[(0.0, colour(0x3A_40_6C, 1.0)), (0.5, colour(0x20_26_4A, 1.0)), (1.0, colour(0x12_16_30, 1.0))],
    );
    for stone in 0..220 {
        let depth = scatter(stone + 50);
        let place =
            oval(scatter(stone) * width, 528.0 + depth * 190.0, 9.0 + depth * 22.0, 2.0 + depth * 5.0);
        canvas.fill(place.as_ref(), colour(0x7E_88_B8, 0.07 + 0.05 * scatter(stone + 9)));
    }
    for (x, size) in [(0.12, 1.0), (0.9, 0.82)] {
        lamp_post(canvas, x * width, size);
    }
}

/// A row of gables. In a few windows somebody is still awake.
fn houses(canvas: &mut Canvas<'_>, seed: u32, top: f32, wide: f32, wall: u32, awake: f32) {
    let width = canvas.width();
    let mut x = -30.0;
    let mut number = seed;
    while x < width {
        let across = wide * (0.8 + 0.5 * scatter(number));
        let eaves = top + 70.0 * scatter(number + 1000);
        let ridge = eaves - across * (0.42 + 0.2 * scatter(number + 2000));
        let front =
            [(x, HEIGHT), (x, eaves), (x + across / 2.0, ridge), (x + across, eaves), (x + across, HEIGHT)];
        canvas.fill(polygon(&front).as_ref(), colour(wall, 1.0));
        let chimney = block(x + across * 0.68, ridge + across * 0.02, across * 0.1, across * 0.3);
        canvas.fill(chimney.as_ref(), colour(wall, 1.0));
        for (column, row) in (0..2).flat_map(|column| (0..3).map(move |row| (column, row))) {
            let window = number * 31 + column * 7 + row;
            let lit = scatter(window) < awake;
            let (left, upper) = (x + across * (0.2 + 0.36 * column as f32), eaves + 22.0 + 62.0 * row as f32);
            let pane = rounded(left, upper, across * 0.22, 36.0, 4.0);
            if lit {
                canvas.glow(left + across * 0.11, upper + 18.0, 70.0, colour(0xFF_C8_70, 0.35));
                canvas.fill(pane.as_ref(), colour(0xFF_D7_8E, 1.0));
                let bar = block(left + across * 0.105, upper, 2.0, 36.0);
                canvas.fill(bar.as_ref(), colour(wall, 1.0));
            } else {
                canvas.fill(pane.as_ref(), colour(0x3A_46_78, 0.45));
            }
        }
        x += across + 2.0;
        number += 1;
    }
}

fn lamp_post(canvas: &mut Canvas<'_>, x: f32, size: f32) {
    let iron = colour(0x0C_10_24, 1.0);
    let foot = 545.0 + 30.0 * size;
    let top = foot - 330.0 * size;
    canvas.fill(rounded(x - 4.0 * size, top, 8.0 * size, foot - top, 3.0).as_ref(), iron);
    canvas.fill(rounded(x - 13.0 * size, foot - 26.0 * size, 26.0 * size, 30.0 * size, 5.0).as_ref(), iron);
    canvas.fill(rounded(x - 22.0 * size, top + 8.0 * size, 44.0 * size, 5.0 * size, 2.0).as_ref(), iron);
    let glass = [
        (x - 13.0 * size, top),
        (x - 20.0 * size, top - 46.0 * size),
        (x + 20.0 * size, top - 46.0 * size),
        (x + 13.0 * size, top),
    ];
    canvas.fill(polygon(&glass).as_ref(), colour(0x55_61_94, 0.9));
    canvas.stroke(polygon(&glass).as_ref(), iron, 3.0 * size);
    let hat =
        [(x - 25.0 * size, top - 45.0 * size), (x, top - 70.0 * size), (x + 25.0 * size, top - 45.0 * size)];
    canvas.fill(polygon(&hat).as_ref(), iron);
}

fn rain(canvas: &mut Canvas<'_>, seconds: f32) {
    let width = canvas.width();
    for drop in 0..130 {
        let near = scatter(drop + 600);
        let fallen = scatter(drop) + seconds * (0.9 + near * 0.8);
        let y = (fallen - fallen.floor()) * (HEIGHT + 80.0) - 40.0;
        let x = scatter(drop + 60) * (width + 120.0) - y * 0.12;
        let long = 16.0 + near * 26.0;
        let streak = polygon(&[(x, y), (x + 1.2 + near, y), (x + 1.0 - long * 0.12, y + long)]);
        canvas.fill(streak.as_ref(), colour(0xC6_D2_F5, 0.16 + near * 0.2));
    }
}

fn workshop(canvas: &mut Canvas<'_>) {
    let width = canvas.width();
    canvas.fill_down(
        block(0.0, 0.0, width, HEIGHT).as_ref(),
        &[(0.0, colour(0x3B_2A_38, 1.0)), (0.6, colour(0x6A_47_45, 1.0)), (1.0, colour(0x3A_27_30, 1.0))],
    );
    for plank in 0..30 {
        let x = plank as f32 * 92.0;
        canvas.fill(block(x, 0.0, 2.0, HEIGHT).as_ref(), colour(0x2A_1C_28, 0.35));
    }
    let (left, top, across, down) = (width * 0.36, 84.0, width * 0.28, 300.0);
    canvas.fill(
        rounded(left - 14.0, top - 14.0, across + 28.0, down + 28.0, 10.0).as_ref(),
        colour(0x2C_1D_26, 1.0),
    );
    canvas.fill_down(
        block(left, top, across, down).as_ref(),
        &[(0.0, colour(0x1B_24_4C, 1.0)), (1.0, colour(0x4C_5A_8C, 1.0))],
    );
    for star in 0..26 {
        let (x, y) =
            (left + 6.0 + scatter(star + 5) * (across - 12.0), top + 6.0 + scatter(star + 25) * 200.0);
        canvas.fill(circle(x, y, 0.8 + scatter(star + 45)).as_ref(), colour(0xE8_EC_FF, 0.7));
    }
    canvas.fill(block(left + across / 2.0 - 4.0, top, 8.0, down).as_ref(), colour(0x2C_1D_26, 1.0));
    for bar in [0.33, 0.66] {
        canvas.fill(block(left, top + down * bar - 3.0, across, 6.0).as_ref(), colour(0x2C_1D_26, 1.0));
    }
    for (from, to) in [(0.03, 0.3), (0.7, 0.97)] {
        for (row, y) in [190.0_f32, 340.0].into_iter().enumerate() {
            shelf(canvas, from * width, to * width, y, row as u32 * 10 + (from * 100.0) as u32);
        }
    }
    canvas.fill_down(
        block(0.0, 500.0, width, 220.0).as_ref(),
        &[(0.0, colour(0x7A_4E_40, 1.0)), (0.08, colour(0x54_35_34, 1.0)), (1.0, colour(0x2A_1B_24, 1.0))],
    );
}

/// The lamps on a shelf: where they stand, how large they are, and the colour of their light.
fn lamps(from: f32, to: f32, seed: u32) -> impl Iterator<Item = (f32, f32, u32)> {
    let places = ((to - from) / 74.0) as u32;
    (0..places).map(move |number| {
        let x = from + 40.0 + number as f32 * 74.0;
        let light = [0xFF_CF_7A, 0xFF_B0_70, 0xFF_E3_A6][(scatter(seed + number + 40) * 3.0) as usize % 3];
        (x, 0.8 + 0.35 * scatter(seed + number), light)
    })
}

fn shelf(canvas: &mut Canvas<'_>, from: f32, to: f32, y: f32, seed: u32) {
    let brass = colour(0x2A_1C_24, 1.0);
    for (x, size, light) in lamps(from, to, seed) {
        canvas.glow(x, y - 34.0 * size, 74.0, colour(light, 0.34));
        canvas.fill(rounded(x - 14.0 * size, y - 12.0 * size, 28.0 * size, 12.0 * size, 3.0).as_ref(), brass);
        canvas.fill(oval(x, y - 34.0 * size, 15.0 * size, 23.0 * size).as_ref(), colour(light, 0.62));
        canvas.fill(oval(x, y - 28.0 * size, 5.0 * size, 11.0 * size).as_ref(), colour(0xFF_F7_DF, 0.95));
        canvas.fill(rounded(x - 8.0 * size, y - 64.0 * size, 16.0 * size, 9.0 * size, 3.0).as_ref(), brass);
    }
    canvas.fill(rounded(from, y, to - from, 11.0, 3.0).as_ref(), colour(0x86_58_48, 1.0));
    canvas.fill(block(from + 4.0, y + 11.0, to - from - 8.0, 7.0).as_ref(), colour(0x24_17_20, 0.45));
}

/// The light in the workshop breathes, and dust hangs in it.
fn lamplight(canvas: &mut Canvas<'_>, seconds: f32) {
    let width = canvas.width();
    for (number, (x, y)) in [(0.16, 200.0), (0.84, 200.0), (0.5, 470.0)].into_iter().enumerate() {
        let breath = 0.13 + 0.05 * wave(seconds * 0.23 + number as f32 * 0.3);
        canvas.glow(x * width, y, 380.0, colour(0xFF_BE_74, breath));
    }
    for mote in 0..36 {
        let x = scatter(mote) * width + 30.0 * wave(seconds * 0.05 + scatter(mote + 80));
        let risen = scatter(mote + 160) + seconds * (0.01 + 0.02 * scatter(mote + 240));
        let y = 520.0 * (1.0 - (risen - risen.floor()));
        canvas.fill(circle(x, y, 1.0 + 1.3 * scatter(mote + 320)).as_ref(), colour(0xFF_E6_B8, 0.4));
    }
}
