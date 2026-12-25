use std::time::Duration;

/// How the made-up game looks and behaves. The default is a usual one; the rest is there to make life
/// hard for whoever has to read it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// How fast the text is typed. 0 shows the whole line at once.
    pub letters_per_second: f32,
    /// How long a letter takes to fade in. Usually nothing: it is simply there.
    pub letter_fade: Duration,
    /// The colours of the text box.
    pub text_box: BoxLook,
    /// How much of the picture behind the box it covers, from 0 to 1.
    pub opacity: f32,
    /// The font of the text.
    pub typeface: Typeface,
    /// The size of the letters, 1 being usual.
    pub text_size: f32,
    /// The picture behind the box moves all the time.
    pub moving: bool,
    /// A mark blinks after a complete line.
    pub marker: bool,
    /// Whoever speaks can be seen.
    pub figures: bool,
    /// The game draws its picture that many times smaller and stretches it to the window, as old games
    /// do on new screens.
    pub stretched: f32,
}

/// The colours of the text box.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BoxLook {
    /// Light letters on dark blue.
    #[default]
    Night,
    /// Dark letters on cream.
    Paper,
}

/// The font of the text.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Typeface {
    /// Without serifs, round, as in most games of this kind.
    #[default]
    Round,
    /// With serifs, as in a book.
    Book,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            letters_per_second: 40.0,
            letter_fade: Duration::ZERO,
            text_box: BoxLook::Night,
            opacity: 0.82,
            typeface: Typeface::Round,
            text_size: 1.0,
            moving: false,
            marker: true,
            figures: true,
            stretched: 1.0,
        }
    }
}
