//! Reads the text box while a game types.
//!
//! | File | Rule |
//! |---|---|
//! | `watch` | whether there is anything to do at all |
//! | `lessons` | how the letters look, and what else is in the box |
//! | `doubt` | when to look again because nothing legible comes |
//! | `wardrobe` | how the letters looked on earlier pages |
//! | `signs` | pages without a single letter, such as "..." |
//! | `places` | where a page begins, and whether a menu lies on the box |
//! | `plate` | who speaks |

mod doubt;
mod lessons;
mod places;
mod plate;
mod signs;
#[cfg(test)]
mod tests;
mod wardrobe;
mod watch;

use std::time::Duration;

use locutura_core::{Area, Look, Moment, Picture, PixelArea, SeenLine, SeenWord};
use locutura_onnx::Runtime;
use thiserror::Error;
use tracing::debug;

use self::doubt::Doubt;
use self::lessons::{Begun, Checked, Doubted, Lessons};
use self::places::Places;
use self::plate::Plate;
use self::signs::{Seen, Sign, Signs};
use self::wardrobe::{Wardrobe, Worn};
use self::watch::Watch;
use crate::SightError;
use crate::ink::{Finder, Style, Typing};
use crate::layout::{InBox, Kind, Row};
use crate::networks::{ModelPaths, Networks, Pair};
use crate::page::{Change, Found, Page};

/// Reads a text box, picture by picture, and says what is new.
///
/// Give it every new picture of the box, and the last one again at the moment that [`due`](Self::due)
/// names: only time can tell that no more letters are coming. How the letters of the game look it learns
/// by itself.
#[derive(Debug)]
pub struct BoxReader(Reader<Pair>);

/// Why a box says nothing although the game goes on. For the player, who can help.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Trouble {
    /// Nothing that looks like letters.
    #[error("There is no text in the text box. If the game shows some, mark the box again.")]
    NoText,
    /// There are letters, but they make no words.
    #[error(
        "The text in the box is hard to read. A larger or plainer font in the settings of the game helps."
    )]
    Illegible,
}

impl BoxReader {
    /// A reader for one game. It loads the network that reads lines at once and the one that finds text
    /// when it is needed.
    pub fn open(runtime: &Runtime, paths: &ModelPaths) -> Result<Self, SightError> {
        Ok(Self(Reader::new(Pair::open(runtime, paths)?)))
    }

    /// Looks at the text box and, if the game has one of its own, at the name plate. Returns nothing if
    /// there is nothing to say that has not been said by the look before.
    pub fn look(
        &mut self,
        text: &Picture,
        name: Option<&Picture>,
        at: Moment,
    ) -> Result<Option<Look>, SightError> {
        self.0.look(text, name, at)
    }

    /// When to look again if the picture stays as it is. Nothing if only a new picture can bring news.
    pub fn due(&self) -> Option<Moment> {
        self.0.due
    }

    /// The box to look at from now on, if the last complete page ran over the edges of the one that is
    /// looked at now. It may have to grow more than once. It grows neither over the name plate
    /// nor over buttons at the foot of the screen.
    pub fn wider(&self, now: Area) -> Option<Area> {
        self.0.wider(now)
    }

    /// What is wrong, if nothing can be read.
    pub fn trouble(&self) -> Option<Trouble> {
        self.0.trouble
    }
}

#[derive(Debug)]
struct Reader<N> {
    networks: N,
    watch: Watch,
    finder: Finder,
    lessons: Lessons,
    /// How the letters look, once that is known, and what stands where.
    known: Option<(Style, InBox)>,
    /// Whether a page could be read with it.
    proven: bool,
    /// Whether to believe it, and when to look again if not.
    doubt: Doubt,
    /// How they looked on earlier pages.
    wardrobe: Wardrobe,
    places: Places,
    signs: Signs,
    /// What the last look has shown of them.
    sign: Seen,
    /// Whether the page that begins goes on where a sign stood: "..." and then "...what?".
    goes_on: bool,
    /// Who was silent there.
    silent: Option<String>,
    /// Whether the page that is there has been announced without a word: "(" before the dots of "(...)".
    is_announced: bool,
    /// Whether the name stands on a plate of its own.
    has_plate: bool,
    /// The first thing that was seen, if it looks like the title of the game: the place and the length of its
    /// ink. As long as it stays as it is, it is not read.
    title: Title,
    page: Page,
    plate: Plate,
    /// Since when nothing but a name has stood in the box.
    alone: Option<Moment>,
    due: Option<Moment>,
    trouble: Option<Trouble>,
    /// Whether the complete page has been checked for text that was missed.
    checked: bool,
    /// Whether the next look has to say that a new page has begun.
    turned: bool,
    /// Since when the looks have been saying that the text rests.
    still: Option<Moment>,
    /// Whether the detector has confirmed how the letters look, although the page makes no sense.
    confirmed: bool,
    /// Whether it did so because of the blanks alone. In some fonts the recogniser loses many of them.
    loses_blanks: bool,
    /// Whether there is something new that was not said because it makes no sense.
    withheld: bool,
    /// Whether the last look had words, and whether they were those of an earlier page.
    said_words: bool,
    said_before: bool,
    /// Pages in a row that could hardly be read.
    illegible: u8,
    /// By which part of its size the box should grow at the left, the top, the right and the bottom.
    cramped: Option<[f32; 4]>,
}

/// So long after the text has come to rest the page is checked for text that was missed. By then the last
/// letters have faded in, and many a pause is over.
const SETTLED: Duration = Duration::from_millis(300);
/// So long a page may take until something of it is legible, and so long the box may be empty, before what
/// is known about the letters is doubted. Styles that were seen before are tried earlier.
const PAGE: Duration = Duration::from_millis(700);
const EMPTY: Duration = Duration::from_secs(1);
const RECALL: Duration = Duration::from_millis(400);
/// After this time without any text, or with text that nobody can read, the player should know.
const TOO_LONG: Duration = Duration::from_secs(20);
/// What is known about the title of the game.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Title {
    None,
    /// It stands on the picture from which the letters were learnt.
    Expected,
    /// The top of its first line, and the length of its ink in em.
    Stands(f32, f32),
}

impl Title {
    /// What becomes of it with the next look.
    fn seen(self, first: Option<&Row>, ink: f32) -> Self {
        match (self, first) {
            (Self::Expected, Some(first)) => Self::Stands(first.top, ink),
            (Self::Stands(top, length), Some(first))
                if (first.top - top).abs() < 3.0 && (ink - length).abs() < 1.0 =>
            {
                self
            }
            _ => Self::None,
        }
    }
}

/// So long a name may stand in the box without any text before it counts as text itself.
const ALONE: Duration = Duration::from_millis(600);

impl<N: Networks> Reader<N> {
    fn new(networks: N) -> Self {
        Self {
            networks,
            watch: Watch::default(),
            finder: Finder::default(),
            lessons: Lessons::default(),
            known: None,
            proven: false,
            doubt: Doubt::default(),
            wardrobe: Wardrobe::default(),
            places: Places::default(),
            signs: Signs::default(),
            sign: Seen::Nothing,
            goes_on: false,
            silent: None,
            is_announced: false,
            has_plate: false,
            title: Title::None,
            page: Page::default(),
            plate: Plate::default(),
            alone: None,
            due: None,
            trouble: None,
            checked: false,
            turned: false,
            still: None,
            confirmed: false,
            loses_blanks: false,
            withheld: false,
            said_words: false,
            said_before: false,
            illegible: 0,
            cramped: None,
        }
    }

    fn look(
        &mut self,
        text: &Picture,
        name: Option<&Picture>,
        at: Moment,
    ) -> Result<Option<Look>, SightError> {
        let em = self.known.as_ref().map(|(style, _)| style.em);
        let changed = self.watch.differs(text, em);
        if !changed && self.due.is_none_or(|due| at < due) {
            return Ok(None);
        }
        if changed {
            self.doubt.see_change(at);
        }
        self.has_plate = name.is_some();
        self.look_for_style(text, at)?;
        let change = self.see(text, at);
        let mut news = match change {
            Change::Doubt => {
                self.due = self.due_after(at);
                return Ok(None);
            }
            Change::None => false,
            Change::Grown => true,
            Change::Emptied | Change::Turned => {
                self.begin_page(change, at);
                true
            }
        };
        match std::mem::replace(&mut self.sign, Seen::Nothing) {
            Seen::New(sign) => return self.tell(sign, text, name, at).map(Some),
            Seen::Same => {
                if self.signs.may_be_of_another(at) {
                    self.plate.begin_page();
                    if self.see_name(text, name, true)? {
                        self.signs.begin_anew();
                    }
                }
                self.due = self.due_after(at);
                return Ok(None);
            }
            Seen::Gone => news = true,
            Seen::Nothing => {}
        }
        news |= self.read(text, at)?;
        if self.makes_sense() == Some(false) && !self.confirmed {
            return Ok(self.withhold(at));
        }
        news |= std::mem::take(&mut self.withheld);
        if self.is_well_read(at) {
            self.doubt.end();
        }
        // The page is complete and has been handed out. Now there is time to make sure of it.
        if !self.checked && self.page.rests(at) && self.still.is_some_and(|since| at >= since + SETTLED) {
            self.checked = true;
            news |= self.check(text, at)?;
        }
        let still = self.page.rests(at);
        // Before there are words nobody knows whether the plate has changed already.
        if !self.page.is_empty() && !self.page.seen().is_empty() {
            news |= self.see_name(text, name, still)?;
        }
        news |= still != self.still.is_some();
        self.still = still.then(|| self.still.unwrap_or(at));
        let check = self.still.filter(|_| !self.checked).map(|since| since + SETTLED);
        self.due = [check, self.due_after(at)].into_iter().flatten().min();
        if !news {
            return Ok(None);
        }
        let look = self.compose(at, still);
        if let Some(look) = &look {
            (self.said_words, self.said_before) = (!look.is_empty(), false);
            self.is_announced = look.is_empty() && (look.fresh_page || self.is_announced);
        }
        Ok(look)
    }

    /// Says that there is a page without a single letter. Nothing can be read there, and nothing has to be:
    /// it is complete.
    fn tell(
        &mut self,
        sign: Sign,
        text: &Picture,
        name: Option<&Picture>,
        at: Moment,
    ) -> Result<Look, SightError> {
        debug!(?sign, "a page without letters");
        self.plate.begin_page();
        self.see_name(text, name, true)?;
        self.signs.told(at);
        self.silent = self.plate.name().map(str::to_owned);
        self.doubt.end();
        self.page.forget();
        (self.turned, self.said_words, self.said_before) = (false, true, false);
        self.due = self.due_after(at);
        let word = SeenWord { text: sign.text, confidence: 1.0, whole: true, since: Some(at) };
        Ok(Look {
            at,
            lines: vec![SeenLine { words: vec![word] }],
            name: self.plate.name().map(str::to_owned),
            still: true,
            fresh_page: !std::mem::take(&mut self.is_announced),
        })
    }

    fn begin_page(&mut self, change: Change, at: Moment) {
        (self.checked, self.still, self.confirmed) = (false, None, false);
        self.turned = change == Change::Turned;
        self.said_before = true;
        self.is_announced &= self.signs.are_there();
        self.plate.begin_page();
        self.doubt.begin(
            at,
            match change {
                Change::Turned => PAGE,
                _ if self.wardrobe.is_empty() => EMPTY,
                _ => RECALL,
            },
        );
    }

    /// Says nothing of a page that makes no sense. With the wrong idea of the letters the reader sees half
    /// of them, and nonsense is worse than silence. If there were words before, they are gone now.
    fn withhold(&mut self, at: Moment) -> Option<Look> {
        self.withheld = true;
        self.doubt.hurry(at);
        self.due = self.due_after(at);
        if !(self.said_words && self.said_before) {
            return None;
        }
        self.said_words = false;
        Some(Look { at, lines: Vec::new(), name: None, still: false, fresh_page: false })
    }

    /// Whether the page is one that people could have written, and all of its ink is seen. Nothing if there
    /// is too little of it to tell.
    fn makes_sense(&self) -> Option<bool> {
        let words = self.page.makes_sense()?;
        Some(words && (self.loses_blanks || self.page.has_blanks_in_place()))
    }

    /// Whether there is no reason to doubt what is known about the letters.
    fn is_well_read(&self, at: Moment) -> bool {
        /// So sure the recogniser should be of a word or two, from 0 to 1.
        const SURE: f32 = 0.7;

        match self.makes_sense() {
            Some(sense) => sense,
            // A short line like "No." is complete before there is enough of it to tell.
            None => self.page.rests(at) && self.page.confidence().0 >= SURE,
        }
    }

    /// Learns how the letters look, or learns it again if nothing legible has come of it: it may have been
    /// learnt from the title of the game, or from a few letters that were still fading in, or the game has
    /// changed its looks.
    fn look_for_style(&mut self, picture: &Picture, at: Moment) -> Result<(), SightError> {
        if self.known.is_none() {
            self.doubt.begin(at, Duration::ZERO);
        }
        if !self.doubt.is_due(at) {
            if self.known.is_none() && self.doubt.lasts(at) >= TOO_LONG {
                self.trouble = Some(Trouble::NoText);
            }
            return Ok(());
        }
        let Some((style, layout)) = &mut self.known else {
            let learnt = self.lessons.begin(picture, &mut self.finder, &mut self.networks)?;
            self.doubt.note(at, learnt.is_some());
            if let Some(Begun { style, layout, is_title }) = learnt {
                self.title = if is_title { Title::Expected } else { Title::None };
                self.wear(Worn { style, layout, lessons: Lessons::default() });
            } else if self.doubt.lasts(at) >= TOO_LONG {
                self.trouble = Some(Trouble::NoText);
            }
            return Ok(());
        };
        let is_waiting = !self.page.is_empty() && self.page.makes_sense().is_none();
        if self.proven && is_waiting && !self.page.rests(at) {
            // The page has only just begun.
            self.doubt.wait_until(at + PAGE);
            return Ok(());
        }
        if let Some(worn) = self.wardrobe.fitting(picture, &mut self.finder, &mut self.networks)? {
            debug!(em = worn.style.em, "the letters look as they did before");
            self.wear(worn);
            return Ok(());
        }
        if self.page.is_empty() && self.doubt.lasts(at) < EMPTY {
            self.doubt.wait_until(at + EMPTY.saturating_sub(self.doubt.lasts(at)));
            return Ok(());
        }
        let seen = Lessons::doubt(picture, style, self.proven, &mut self.finder, &mut self.networks)?;
        self.doubt.note(at, !matches!(seen, Doubted::Nothing));
        let is_too_long = self.doubt.lasts(at) >= TOO_LONG;
        match seen {
            Doubted::Nothing if is_too_long => self.trouble = Some(Trouble::NoText),
            Doubted::Nothing => {}
            Doubted::Confirmed(now) => {
                if is_too_long {
                    self.trouble = Some(Trouble::Illegible);
                }
                if self.page.is_empty() {
                    // The text stands where a name or a menu was thought to be.
                    *layout = now.with_buttons_of(layout);
                }
                self.confirmed = true;
                self.loses_blanks |= self.page.makes_sense() == Some(true);
            }
            Doubted::Other(style, layout) => self.wear(Worn { style, layout, lessons: Lessons::default() }),
        }
        Ok(())
    }

    /// Looks at the letters with other eyes from now on. The page is read again.
    fn wear(&mut self, now: Worn) {
        let before = self.known.replace((now.style, now.layout));
        let lessons = std::mem::replace(&mut self.lessons, now.lessons);
        if let Some((style, layout)) = before.filter(|_| self.proven) {
            self.wardrobe.put(Worn { style, layout, lessons });
        }
        (self.proven, self.loses_blanks) = (false, false);
        self.page.read_again();
        (self.checked, self.still, self.confirmed) = (false, None, false);
        self.trouble = self.trouble.filter(|trouble| *trouble != Trouble::NoText);
    }

    /// What stands in the box if there is not a single letter in it.
    fn sign_on(&self, picture: &Picture, found: &[Found<'_>]) -> Option<Sign> {
        /// Signs take less room than this, in em.
        const LONGEST: f32 = 16.0;

        let (style, _) = self.known.as_ref().filter(|_| self.proven)?;
        let begins_at = |line: &Found<'_>, top: f32, em: f32| {
            let row = line.row();
            row.width() < LONGEST * em && row.top > top - 0.5 * em && row.bottom < top + 1.4 * em
        };
        self.signs.find(|top, em| match found {
            [] => self.finder.marks(picture, style, top, em),
            [line] if begins_at(line, top, em) => self.finder.marks(picture, style, top, em),
            _ => Vec::new(),
        })
    }

    /// Finds the ink and compares it with the page.
    fn see(&mut self, picture: &Picture, at: Moment) -> Change {
        let Some((style, layout)) = &self.known else { return Change::None };
        let typing = if self.page.rests(at) { Typing::Rests } else { Typing::Goes };
        self.finder.find(picture, style, typing);
        let (mut found, name) = sorted(&self.finder, style, layout);
        let first = found.first().map(Found::row);
        let ink = found.iter().map(|line| line.row().width()).sum::<f32>() / style.em;
        let age = (self.page.begun(), at);
        let mut is_covered = false;
        self.title = self.title.seen(first.as_ref(), ink);
        let is_title = self.title != Title::None;
        let is_typed = self.page.is_typed();
        if is_title || self.places.are_covered(first.as_ref(), style.em, age, ink, is_typed) {
            // A menu or something else lies on the box. That is no reason for doubts if the style has proven
            // itself. Otherwise nobody knows what is there: it may have been learnt from three dots.
            found.clear();
            is_covered = true;
        }
        let goes_on = self.signs.are_told() && first.as_ref().is_some_and(|first| self.signs.began(first));
        let sign = self.sign_on(picture, &found).filter(|_| !is_covered);
        self.sign = self.signs.see(sign, at);
        if self.signs.are_there() {
            found.clear();
        }
        // In some games the text takes the place of the name if nobody speaks. A name is soon followed by
        // text, so what stays alone is none.
        let name = name.filter(|_| found.is_empty() && !self.signs.are_there());
        let since = name.map(|_| self.alone.unwrap_or(at));
        if since.is_some_and(|since| at.since(since) >= ALONE) {
            found.extend(name);
        }
        self.alone = since;
        let mut change = self.page.see(&found, style, at);
        let is_new = change == Change::Turned;
        if is_new && self.places.are_covered(first.as_ref(), style.em, (None, at), ink, self.page.is_typed())
        {
            is_covered = true;
            self.page.clear(at);
            change = Change::Emptied;
        }
        if is_covered && self.proven {
            self.doubt.end();
        }
        if matches!(change, Change::Turned | Change::Emptied) {
            self.goes_on = goes_on && change == Change::Turned;
        }
        change
    }

    /// When to look again if the picture stays as it is now.
    fn due_after(&self, at: Moment) -> Option<Moment> {
        let alone = self.alone.map(|since| since + ALONE).filter(|&due| due > at);
        // Also if nothing changes the player should know that there is no text.
        let trouble = self.doubt.since().filter(|_| self.known.is_none() && self.trouble.is_none());
        let trouble = trouble.map(|since| since + TOO_LONG);
        [self.page.due(at), alone, self.signs.due(), self.doubt.due(), trouble].into_iter().flatten().min()
    }

    /// Reads what is complete. Returns whether there was anything.
    fn read(&mut self, picture: &Picture, at: Moment) -> Result<bool, SightError> {
        let Some((style, _)) = &self.known else { return Ok(false) };
        let networks = &mut self.networks;
        self.page.read(style, at, |area| networks.read(picture, inside(area, picture)))
    }

    /// Checks a complete page for text that was missed, and reads it if there is any.
    fn check(&mut self, picture: &Picture, at: Moment) -> Result<bool, SightError> {
        let sense = self.makes_sense();
        let is_well_read = self.is_well_read(at);
        let Some((style, layout)) = &mut self.known else { return Ok(false) };
        let (found, _) = sorted(&self.finder, style, layout);
        if let Some(first) = found.first().filter(|_| is_well_read) {
            self.signs.note(first.row(), style.em);
        }
        self.cramped = cramped(&found, picture, style.em);
        if let Some(first) = found.first().filter(|_| sense == Some(true) && self.page.was_typed()) {
            self.places.note(&first.row(), style.em);
        }
        let (finder, networks) = (&mut self.finder, &mut self.networks);
        let checked = self.lessons.check(picture, sense != Some(false), style, layout, finder, networks)?;
        self.illegible = if sense == Some(false) { self.illegible.saturating_add(1) } else { 0 };
        self.trouble = (self.illegible >= 3).then_some(Trouble::Illegible);
        self.proven |= sense == Some(true);
        if checked == Checked::Strange || self.illegible == 2 {
            let now = self.lessons.begin(picture, &mut self.finder, &mut self.networks)?;
            if let Some(Begun { style, layout, .. }) = now {
                self.known = Some((style, layout));
            }
        } else if checked == Checked::Fine {
            return Ok(false);
        }
        let Some((style, layout)) = &self.known else { return Ok(false) };
        self.finder.find(picture, style, Typing::Rests);
        let (found, _) = sorted(&self.finder, style, layout);
        self.page.see_again(&found, style, at);
        self.read(picture, at)
    }

    fn wider(&self, now: Area) -> Option<Area> {
        /// Below this, as a part of the height of the screen, are buttons.
        const FOOT: f32 = 0.965;

        let [left, top, right, bottom] = self.cramped?;
        let (width, height) = (now.width(), now.height());
        // Right above the text is the name plate.
        let top = if self.has_plate { 0.0 } else { top };
        let (left, top) = ((now.left() - left * width).max(0.0), (now.top() - top * height).max(0.0));
        let right = (now.left() + width + right * width).min(1.0);
        let foot = now.top() + height;
        let bottom = (foot + bottom * height).min(FOOT.max(foot));
        Area::new(left, top, right - left, bottom - top).ok().filter(|wider| *wider != now)
    }

    /// Reads the name from its plate, or from the box if it stands there.
    fn see_name(
        &mut self,
        text: &Picture,
        name: Option<&Picture>,
        complete: bool,
    ) -> Result<bool, SightError> {
        if let Some(name) = name {
            return self.plate.see(name, complete, &mut self.networks);
        }
        let Some((style, InBox { name: Some(line), .. })) = &self.known else { return Ok(false) };
        if self.alone.is_some() {
            return Ok(self.plate.is_missing());
        }
        let room = Row { right: line.right.max(line.left + 14.0 * style.em), ..*line };
        let Some(area) = room.area(text) else { return Ok(false) };
        self.plate.see(&text.part(area), complete, &mut self.networks)
    }

    /// Everything that is known about the page.
    fn compose(&mut self, at: Moment, still: bool) -> Option<Look> {
        let mut fresh_page = false;
        if self.turned {
            if self.goes_on && self.page.seen().is_empty() {
                // The words will show whether they go on after the dots.
                return None;
            }
            // Without words nobody can say yet whether the old page has come back.
            fresh_page = self.page.is_another()?;
            self.turned = false;
        }
        let lines = self.page.seen();
        if self.goes_on && fresh_page {
            let first = lines.first().and_then(|line| line.words.first());
            let is_same = self.plate.name() == self.silent.as_deref();
            let begins_alike = |text: &str| text.starts_with(['.', '…', '—', '-', '·']);
            fresh_page = !(is_same && first.is_some_and(|word| begins_alike(&word.text)));
            self.goes_on = false;
        }
        Some(Look { at, lines, name: self.plate.name().map(str::to_owned), still, fresh_page })
    }
}

/// The lines of text that the finder has seen, and the one with the name. Menus and markers are left out.
fn sorted<'a>(finder: &'a Finder, style: &Style, layout: &InBox) -> (Vec<Found<'a>>, Option<Found<'a>>) {
    let (mut lines, mut name) = (Vec::with_capacity(finder.bands().len()), None);
    for band in finder.bands() {
        let line = Found { top: band.top, bottom: band.bottom, stretches: finder.stretches(band) };
        let line = without_strays(line, style.em);
        match layout.kind(&line.row(), style.em) {
            Kind::Text => lines.push(line),
            Kind::Name => name = Some(line),
            Kind::Other => {}
        }
    }
    (lines, name)
}

/// By which part of its size a box should grow on each side because letters touch its edge there.
fn cramped(lines: &[Found<'_>], picture: &Picture, em: f32) -> Option<[f32; 4]> {
    /// Lines that end this close to the edge, in em, go on behind it or soon will.
    const BESIDE: f32 = 0.4;
    /// Letters that begin or end this close to it are cut off.
    const ABOVE: f32 = 0.08;
    /// By how much to go on, in em: by a word, or by a line.
    const WORD: f32 = 3.0;
    const LINE: f32 = 1.4;

    let (width, height) = (picture.width() as f32, picture.height() as f32);
    let beside = |distance: f32| if distance <= BESIDE * em { WORD * em / width } else { 0.0 };
    let above = |distance: f32| if distance <= ABOVE * em { LINE * em / height } else { 0.0 };
    let ends =
        lines.iter().filter_map(|line| Some((line.stretches.first()?.left, line.stretches.last()?.right)));
    let (left, right) = ends.fold((f32::MAX, 0.0_f32), |(left, right), (begin, end)| {
        (left.min(begin as f32), right.max(end as f32))
    });
    let (top, bottom) = (lines.first()?.top as f32, lines.last()?.bottom as f32);
    let more = [beside(left), above(top), beside(width - right), above(height - bottom)];
    more.iter().any(|&more| more > 0.0).then_some(more)
}

/// Leaves out ink that stands far away from the text of its line: a marker in the corner of the box, or
/// something in the picture behind it.
fn without_strays(line: Found<'_>, em: f32) -> Found<'_> {
    /// No gap between two words is so wide, in em. A word in a colour that is not known yet may be.
    const FAR: f32 = 2.2;
    /// What is longer than this, in em, is text wherever it stands.
    const TEXT: f32 = 3.0;

    let is_far = |two: &[crate::ink::Stretch]| (two[1].left - two[0].right) as f32 > FAR * em;
    let mut kept = 0..0;
    let mut longest = 0;
    let mut begin = 0;
    for end in 1..=line.stretches.len() {
        if end < line.stretches.len() && !is_far(&line.stretches[end - 1..=end]) {
            continue;
        }
        let length = line.stretches[end - 1].right - line.stretches[begin].left;
        let is_text = length as f32 > TEXT * em;
        if is_text && longest as f32 > TEXT * em {
            kept.end = end;
        } else if length > longest {
            kept = begin..end;
        }
        longest = longest.max(length);
        begin = end;
    }
    Found { stretches: &line.stretches[kept], ..line }
}

/// Cuts an area at the edges of the picture.
fn inside(area: PixelArea, picture: &Picture) -> PixelArea {
    let left = area.left.min(picture.width() - 1);
    let top = area.top.min(picture.height() - 1);
    PixelArea {
        left,
        top,
        width: area.width.min(picture.width() - left),
        height: area.height.min(picture.height() - top),
    }
}
