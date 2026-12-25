//! The colours of the window, for the day and for the evening.
//!
//! The idea is a theatre with its footlights on: petrol like an old safety curtain, and one warm lamp. The
//! lamp's yellow means "this is where the voice is", and besides that only the main button of a page may
//! wear it. Every pair that is written or drawn on one another is listed in the tests, with the contrast that
//! it needs.

use locutura_core::Theme;
use serde::Serialize;

/// A colour as QML reads it.
pub type Colour = &'static str;

/// All of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Palette {
    /// Whether this is the evening.
    pub dark: bool,
    /// Behind everything.
    pub ground: Colour,
    /// What things are written on.
    pub sheet: Colour,
    /// Fields, and what lies a little deeper.
    pub well: Colour,
    /// Words.
    pub ink: Colour,
    /// Words that matter less.
    pub soft: Colour,
    /// Around things that can be used.
    pub edge: Colour,
    /// Between things.
    pub hair: Colour,
    /// Under the mouse.
    pub hover: Colour,
    /// The column on the left, and the boards the footlights stand on: dark by day as well.
    pub curtain: Colour,
    /// What is open or under the mouse there.
    pub curtain_open: Colour,
    /// Words on it.
    pub curtain_ink: Colour,
    /// Words that matter less on it.
    pub curtain_soft: Colour,
    /// A footlight that is out.
    pub lamp_out: Colour,
    /// The lamp.
    pub lamp: Colour,
    /// The lamp under the mouse.
    pub lamp_hover: Colour,
    /// Words on the lamp.
    pub lamp_ink: Colour,
    /// The main button of a page.
    pub solid: Colour,
    /// The same under the mouse.
    pub solid_hover: Colour,
    /// Words on it.
    pub solid_ink: Colour,
    /// Around whatever has the keyboard.
    pub focus: Colour,
    /// Done, here, all well.
    pub good: Colour,
    /// Something went wrong.
    pub trouble: Colour,
    /// Behind a sentence on what went wrong.
    pub trouble_tint: Colour,
    /// Behind a sentence on what has to be done.
    pub hint_tint: Colour,
    /// The name plates.
    pub plates: [Plate; 10],
    /// The narrator's name plate.
    pub narrator: Plate,
}

/// The colours of somebody's name plate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Plate {
    /// The plate.
    pub ground: Colour,
    /// The name on it.
    pub ink: Colour,
}

const fn plate(ground: Colour, ink: Colour) -> Plate {
    Plate { ground, ink }
}

const DAY: Palette = Palette {
    dark: false,
    ground: "#d8e3e0",
    sheet: "#ffffff",
    well: "#edf3f1",
    ink: "#0e2b2e",
    soft: "#415c5b",
    edge: "#5d7875",
    hair: "#c1d0cc",
    hover: "#e6eeec",
    curtain: "#123a3f",
    curtain_open: "#1f5057",
    curtain_ink: "#f4f6ef",
    curtain_soft: "#b3cdca",
    lamp_out: "#3f6c71",
    lamp: "#ffc93c",
    lamp_hover: "#ffd76b",
    lamp_ink: "#1a2b2c",
    solid: "#123a3f",
    solid_hover: "#1f5057",
    solid_ink: "#ffffff",
    focus: "#b0420f",
    good: "#1c6a47",
    trouble: "#a12a22",
    trouble_tint: "#fbe6e2",
    hint_tint: "#fff0c2",
    plates: [
        plate("#9b2f55", WHITE),
        plate("#1f5f99", WHITE),
        plate("#2c6b3c", WHITE),
        plate("#9a4416", WHITE),
        plate("#6d3f9c", WHITE),
        plate("#5c5a14", WHITE),
        plate("#a02a86", WHITE),
        plate("#454aa8", WHITE),
        plate("#7a4b2a", WHITE),
        plate("#4b5a6b", WHITE),
    ],
    narrator: plate("#0e2b2e", WHITE),
};

const EVENING: Palette = Palette {
    dark: true,
    ground: "#0b2124",
    sheet: "#143539",
    well: "#0e292d",
    ink: "#f1f5ed",
    soft: "#abc4c1",
    edge: "#759694",
    hair: "#2a4c50",
    hover: "#1b4045",
    curtain: "#071719",
    curtain_open: "#143539",
    curtain_ink: "#f4f6ef",
    curtain_soft: "#a0bab7",
    lamp_out: "#35585c",
    lamp: "#ffcf5c",
    lamp_hover: "#ffdc88",
    lamp_ink: "#1a2b2c",
    solid: "#ffcf5c",
    solid_hover: "#ffdc88",
    solid_ink: "#1a2b2c",
    focus: "#ffcf5c",
    good: "#93d9b1",
    trouble: "#ffb0a5",
    trouble_tint: "#4a2423",
    hint_tint: "#3d3a1f",
    plates: [
        plate("#f5a9bf", NIGHT),
        plate("#9ccbf5", NIGHT),
        plate("#a3ddac", NIGHT),
        plate("#f9b48c", NIGHT),
        plate("#d3b5f5", NIGHT),
        plate("#cdd68a", NIGHT),
        plate("#f3a4dc", NIGHT),
        plate("#b9bdfb", NIGHT),
        plate("#e3c4a4", NIGHT),
        plate("#c3cfdb", NIGHT),
    ],
    narrator: plate("#f1f5ed", NIGHT),
};

const WHITE: Colour = "#ffffff";
const NIGHT: Colour = "#14191f";

/// The colours for what the player has chosen, `system_dark` being what the desktop wants.
pub const fn palette(theme: Theme, system_dark: bool) -> &'static Palette {
    let dark = match theme {
        Theme::Light => false,
        Theme::Dark => true,
        Theme::System => system_dark,
    };
    if dark { &EVENING } else { &DAY }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(colour: Colour) -> f64 {
        let part = |place: usize| {
            let value = f64::from(u8::from_str_radix(&colour[place..place + 2], 16).unwrap()) / 255.0;
            if value <= 0.040_45 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
    }

    fn contrast(one: Colour, other: Colour) -> f64 {
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    fn check(palette: &Palette, least: f64, pairs: &[(&str, Colour, Colour)]) {
        for (what, one, other) in pairs {
            let found = contrast(one, other);
            assert!(found >= least, "{what}, dark: {}: {found:.2} instead of {least}", palette.dark);
        }
    }

    #[test]
    fn words_can_be_read_by_day_and_in_the_evening() {
        for p in [&DAY, &EVENING] {
            check(
                p,
                7.0,
                &[
                    ("ink on the sheet", p.ink, p.sheet),
                    ("ink on the ground", p.ink, p.ground),
                    ("ink under the mouse", p.ink, p.hover),
                    ("ink in a field", p.ink, p.well),
                    ("ink on trouble", p.ink, p.trouble_tint),
                    ("ink on a hint", p.ink, p.hint_tint),
                    ("words on the curtain", p.curtain_ink, p.curtain),
                    ("words on what is open there", p.curtain_ink, p.curtain_open),
                    ("words on the lamp", p.lamp_ink, p.lamp),
                    ("words on the main button", p.solid_ink, p.solid),
                ],
            );
            check(
                p,
                4.5,
                &[
                    ("soft on the sheet", p.soft, p.sheet),
                    ("soft on the ground", p.soft, p.ground),
                    ("soft under the mouse", p.soft, p.hover),
                    ("soft in a field", p.soft, p.well),
                    ("soft on the curtain", p.curtain_soft, p.curtain),
                    ("soft on what is open there", p.curtain_soft, p.curtain_open),
                    ("good on the sheet", p.good, p.sheet),
                    ("trouble on the sheet", p.trouble, p.sheet),
                    ("trouble on its tint", p.trouble, p.trouble_tint),
                ],
            );
            for plate in p.plates.iter().chain([&p.narrator]) {
                check(p, 4.5, &[(plate.ground, plate.ink, plate.ground)]);
            }
        }
    }

    #[test]
    fn shapes_can_be_told_from_what_is_behind_them() {
        for p in [&DAY, &EVENING] {
            check(
                p,
                3.0,
                &[
                    ("edge on the sheet", p.edge, p.sheet),
                    ("edge on the ground", p.edge, p.ground),
                    ("edge of a field", p.edge, p.well),
                    ("focus on the sheet", p.focus, p.sheet),
                    ("focus on the ground", p.focus, p.ground),
                    ("the main button on the sheet", p.solid, p.sheet),
                    ("the main button on the ground", p.solid, p.ground),
                    ("lamp on the boards", p.lamp, p.curtain),
                    ("lamp beside one that is out", p.lamp, p.lamp_out),
                ],
            );
            for plate in p.plates {
                check(
                    p,
                    3.0,
                    &[(plate.ground, plate.ground, p.sheet), (plate.ground, plate.ground, p.ground)],
                );
            }
        }
    }

    #[test]
    fn the_player_overrules_the_system() {
        assert!(!palette(Theme::Light, true).dark);
        assert!(palette(Theme::Dark, false).dark);
        assert!(palette(Theme::System, true).dark);
    }
}
