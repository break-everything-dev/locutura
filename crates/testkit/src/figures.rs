//! Those who speak, as simple as paper dolls. They have no models in any game.

use tiny_skia::{Color, PathBuilder};

use crate::paint::{Canvas, HEIGHT, circle, colour, oval, polygon, rounded, smooth};

/// What makes one figure different from another.
struct Look {
    hair: u32,
    shine: u32,
    skin: u32,
    coat: u32,
    lining: u32,
    cut: Cut,
}

/// The shape of the hair.
#[derive(Clone, Copy)]
enum Cut {
    Bob,
    Long,
    Beard,
    Swept,
}

const LOOKS: [Look; 4] = [
    Look {
        hair: 0xB5_5A_3C,
        shine: 0xD8_7F_55,
        skin: 0xF7_D3_BC,
        coat: 0x3F_7C_7A,
        lining: 0xF2_C4_6D,
        cut: Cut::Bob,
    },
    Look {
        hair: 0xC9_C6_CC,
        shine: 0xE8_E6_EA,
        skin: 0xE9_BC_A0,
        coat: 0x5C_4A_57,
        lining: 0xB9_8A_5E,
        cut: Cut::Beard,
    },
    Look {
        hair: 0x2E_33_58,
        shine: 0x4B_54_8A,
        skin: 0xF3_CD_B8,
        coat: 0x8C_4F_6B,
        lining: 0xF3_E3_D8,
        cut: Cut::Long,
    },
    Look {
        hair: 0x3A_2F_35,
        shine: 0x5D_4B_52,
        skin: 0xEB_C9_B6,
        coat: 0x2C_30_4A,
        lining: 0xA9_3F_4A,
        cut: Cut::Swept,
    },
];

/// The colour of somebody's name plate.
pub fn accent(number: usize) -> u32 {
    let look = &LOOKS[number % LOOKS.len()];
    match look.cut {
        Cut::Bob => 0x2F_8F_8A,
        Cut::Beard => 0x9A_6B_45,
        Cut::Long => 0xA6_58_7C,
        Cut::Swept => 0x9C_40_4E,
    }
}

/// Paints the member of the cast with that number, in the middle of `x`. Whoever hides their name can
/// only be seen as a shadow.
pub fn paint(canvas: &mut Canvas<'_>, number: usize, x: f32, hidden: bool) {
    let look = &LOOKS[number % LOOKS.len()];
    let tint = |rgb: u32| if hidden { colour(0x15_18_30, 1.0) } else { colour(rgb, 1.0) };
    let y = 262.0;
    hair_behind(canvas, look, x, y, &tint);
    canvas.fill(rounded(x - 21.0, y + 48.0, 42.0, 70.0, 14.0).as_ref(), tint(look.skin));
    if !hidden {
        canvas.fill(oval(x, y + 72.0, 24.0, 12.0).as_ref(), colour(0x5A_2F_3A, 0.16));
    }
    body(canvas, look, x, y, &tint);
    canvas.fill(oval(x, y, 60.0, 72.0).as_ref(), tint(look.skin));
    if !hidden {
        face(canvas, look, x, y);
    }
    hair_before(canvas, look, x, y, &tint);
}

fn body(canvas: &mut Canvas<'_>, look: &Look, x: f32, y: f32, tint: &impl Fn(u32) -> Color) {
    let shoulders = [
        (x - 178.0, HEIGHT + 260.0),
        (x - 158.0, y + 170.0),
        (x - 118.0, y + 118.0),
        (x - 34.0, y + 92.0),
        (x + 34.0, y + 92.0),
        (x + 118.0, y + 118.0),
        (x + 158.0, y + 170.0),
        (x + 178.0, HEIGHT + 260.0),
    ];
    canvas.fill(smooth(&shoulders).as_ref(), tint(look.coat));
    let opening = [(x - 30.0, y + 92.0), (x + 30.0, y + 92.0), (x, y + 190.0)];
    canvas.fill(polygon(&opening).as_ref(), tint(look.lining));
    let neck = [(x - 20.0, y + 88.0), (x + 20.0, y + 88.0), (x, y + 122.0)];
    canvas.fill(polygon(&neck).as_ref(), tint(look.skin));
    for side in [-1.0, 1.0] {
        let collar = [
            (x + side * 26.0, y + 82.0),
            (x + side * 62.0, y + 104.0),
            (x + side * 44.0, y + 150.0),
            (x + side * 2.0, y + 196.0),
        ];
        canvas.fill(polygon(&collar).as_ref(), tint(look.coat));
        canvas.stroke(polygon(&collar).as_ref(), colour(0x10_10_20, 0.18), 2.0);
    }
    for button in 0..3 {
        let place = circle(x, y + 216.0 + 34.0 * button as f32, 4.5);
        canvas.fill(place.as_ref(), tint(look.lining));
    }
}

fn face(canvas: &mut Canvas<'_>, look: &Look, x: f32, y: f32) {
    let line = colour(0x4A_2C_38, 0.9);
    for side in [-1.0, 1.0] {
        let eye = x + side * 25.0;
        canvas.fill(oval(eye, y + 14.0, 7.0, 10.0).as_ref(), line);
        canvas.fill(circle(eye + 2.4, y + 10.0, 2.6).as_ref(), colour(0xFF_FF_FF, 0.95));
        canvas.stroke(bow(eye - 11.0, y - 9.0, 22.0, -5.0).as_ref(), colour(look.hair, 0.9), 3.4);
        canvas.fill(oval(x + side * 37.0, y + 32.0, 11.0, 6.0).as_ref(), colour(0xE9_7F_7F, 0.32));
    }
    canvas.stroke(bow(x - 9.0, y + 42.0, 18.0, 5.0).as_ref(), line, 2.6);
}

/// A line that hangs or rises in the middle.
fn bow(left: f32, y: f32, across: f32, sag: f32) -> Option<tiny_skia::Path> {
    let mut path = PathBuilder::new();
    path.move_to(left, y);
    path.quad_to(left + across / 2.0, y + sag * 2.0, left + across, y);
    path.finish()
}

fn hair_behind(canvas: &mut Canvas<'_>, look: &Look, x: f32, y: f32, tint: &impl Fn(u32) -> Color) {
    let (down, wide) = match look.cut {
        Cut::Bob => (66.0, 84.0),
        Cut::Long => (214.0, 96.0),
        Cut::Beard | Cut::Swept => (10.0, 68.0),
    };
    let behind = [
        (x - 40.0, y - 96.0),
        (x + 40.0, y - 96.0),
        (x + wide, y - 50.0),
        (x + wide + 2.0, y + down),
        (x + wide - 34.0, y + down + 22.0),
        (x - wide + 34.0, y + down + 22.0),
        (x - wide - 2.0, y + down),
        (x - wide, y - 50.0),
    ];
    canvas.fill(smooth(&behind).as_ref(), tint(look.hair));
}

fn hair_before(canvas: &mut Canvas<'_>, look: &Look, x: f32, y: f32, tint: &impl Fn(u32) -> Color) {
    let fringe: &[(f32, f32)] = match look.cut {
        Cut::Bob => &[
            (-72.0, 30.0),
            (-74.0, -60.0),
            (-30.0, -102.0),
            (36.0, -102.0),
            (76.0, -58.0),
            (72.0, 30.0),
            (56.0, -22.0),
            (34.0, -42.0),
            (14.0, -16.0),
            (-14.0, -44.0),
            (-34.0, -14.0),
            (-56.0, -26.0),
        ],
        Cut::Long => &[
            (-76.0, 60.0),
            (-74.0, -62.0),
            (-28.0, -104.0),
            (32.0, -102.0),
            (76.0, -60.0),
            (76.0, 60.0),
            (58.0, 0.0),
            (44.0, -44.0),
            (-6.0, -54.0),
            (-44.0, -30.0),
            (-60.0, 6.0),
        ],
        Cut::Beard => &[
            (-66.0, -2.0),
            (-70.0, -52.0),
            (-34.0, -92.0),
            (34.0, -92.0),
            (70.0, -52.0),
            (66.0, -2.0),
            (52.0, -46.0),
            (0.0, -64.0),
            (-52.0, -46.0),
        ],
        Cut::Swept => &[
            (-68.0, 8.0),
            (-76.0, -58.0),
            (-40.0, -104.0),
            (40.0, -112.0),
            (88.0, -74.0),
            (68.0, -6.0),
            (54.0, -40.0),
            (10.0, -34.0),
            (-34.0, -58.0),
            (-54.0, -28.0),
        ],
    };
    let there: Vec<_> = fringe.iter().map(|&(across, down)| (x + across, y + down)).collect();
    canvas.fill(smooth(&there).as_ref(), tint(look.hair));
    if matches!(look.cut, Cut::Beard) {
        let beard = [
            (-60.0, 14.0),
            (-44.0, 30.0),
            (-16.0, 28.0),
            (0.0, 34.0),
            (16.0, 28.0),
            (44.0, 30.0),
            (60.0, 14.0),
            (56.0, 72.0),
            (18.0, 112.0),
            (-18.0, 112.0),
            (-56.0, 72.0),
        ]
        .map(|(across, down)| (x + across, y + down));
        canvas.fill(smooth(&beard).as_ref(), tint(look.hair));
    }
    let shine = [(-44.0, -66.0), (-14.0, -84.0), (22.0, -84.0), (-10.0, -76.0)]
        .map(|(across, down)| (x + across, y + down));
    canvas.fill(smooth(&shine).as_ref(), tint(look.shine));
}
