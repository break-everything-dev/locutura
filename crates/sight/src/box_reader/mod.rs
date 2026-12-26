//! Reads the text box while a game types.
//!
//! | File | Rule |
//! |---|---|
//! | `watch` | whether there is anything to do at all |
//! | `lessons` | how the letters look, and what else is in the box |
//! | `plate` | who speaks |

mod lessons;
mod plate;
#[cfg(test)]
mod tests;
mod watch;

use std::time::Duration;

use locutura_core::{Area, Look, Moment, Picture, PixelArea};
use locutura_onnx::Runtime;
use thiserror::Error;

use self::lessons::{Checked, Lessons};
use self::plate::Plate;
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
    /// looked at now. It may have to grow more than once.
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
    /// When to doubt it if there is no legible page before.
    doubt: Option<Moment>,
    page: Page,
    plate: Plate,
    /// Since when nothing but a name has stood in the box.
    alone: Option<Moment>,
    due: Option<Moment>,
    trouble: Option<Trouble>,
    /// When the search for text began, if nothing has been found since.
    searching: Option<Moment>,
    /// How often the detector has learnt nothing from the picture as it is now.
    tries: u8,
    /// Whether the complete page has been checked for text that was missed.
    checked: bool,
    /// Whether the next look has to say that a new page has begun.
    turned: bool,
    /// Since when the looks have been saying that the text rests.
    still: Option<Moment>,
    /// Pages in a row that could hardly be read.
    illegible: u8,
    /// By which part of its size the box should grow at the left, the top, the right and the bottom.
    cramped: Option<[f32; 4]>,
}

/// So long after the text has come to rest the page is checked for text that was missed. By then the last
/// letters have faded in, and many a pause is over.
const SETTLED: Duration = Duration::from_millis(300);
/// So long a page may take to become legible: with a style that has not proven itself, and with one that
/// has. And so long the box may be empty before that is doubted.
const SHORT: Duration = Duration::from_millis(700);
const LONG: Duration = Duration::from_secs(6);
const EMPTY: Duration = Duration::from_secs(1);
/// So often the detector looks at the same picture. A third time it would see the same again, and it is slow.
const TRIES: u8 = 2;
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
            doubt: None,
            page: Page::default(),
            plate: Plate::default(),
            alone: None,
            due: None,
            trouble: None,
            searching: None,
            tries: 0,
            checked: false,
            turned: false,
            still: None,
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
        self.due = None;
        if changed {
            self.tries = 0;
        }
        if self.known.is_none() && !self.begin(text, at)? {
            return Ok(None);
        }
        self.doubt_style(text, at)?;
        let change = self.see(text, at);
        let mut news = match change {
            Change::Doubt => {
                self.due = self.due_after(at);
                return Ok(None);
            }
            Change::None => false,
            Change::Grown => true,
            Change::Emptied | Change::Turned => {
                (self.checked, self.still) = (false, None);
                self.turned = change == Change::Turned;
                let patience = if change == Change::Emptied { EMPTY } else { LONG };
                // Until a style has proven itself, new pages may be nothing but its mistakes.
                self.doubt = if self.proven { Some(at + patience) } else { self.doubt };
                self.plate.begin_page();
                true
            }
        };
        news |= self.read(text, at)?;
        // The page is complete and has been handed out. Now there is time to make sure of it.
        if !self.checked && self.page.rests(at) && self.still.is_some_and(|since| at >= since + SETTLED) {
            self.checked = true;
            news |= self.check(text, at)?;
        }
        news |= self.see_name(text, name, at)?;
        let still = self.page.rests(at);
        news |= still != self.still.is_some();
        self.still = still.then(|| self.still.unwrap_or(at));
        let check = self.still.filter(|_| !self.checked).map(|since| since + SETTLED);
        self.due = [check, self.due_after(at)].into_iter().flatten().min();
        if !news {
            return Ok(None);
        }
        Ok(self.compose(at, still))
    }

    /// Learns how the letters look. Returns whether that is known now.
    fn begin(&mut self, picture: &Picture, at: Moment) -> Result<bool, SightError> {
        /// After this time without any text the player should know.
        const TOO_LONG: Duration = Duration::from_secs(20);

        if self.tries < TRIES && at >= self.lessons.next() {
            self.tries += 1;
            self.known = self.lessons.begin(picture, at, &mut self.finder, &mut self.networks)?;
        }
        if self.known.is_none() {
            let since = *self.searching.get_or_insert(at);
            if at.since(since) >= TOO_LONG {
                self.trouble = Some(Trouble::NoText);
            }
            self.due = if self.tries < TRIES {
                Some(self.lessons.next())
            } else {
                // Only another picture can help, or the player, who has to know.
                self.trouble.is_none().then(|| since + TOO_LONG)
            };
            return Ok(false);
        }
        (self.searching, self.trouble) = (None, None);
        (self.proven, self.doubt) = (false, Some(at + SHORT));
        Ok(true)
    }

    /// Whether the recogniser is sure of the page, if there is enough of it to tell.
    fn is_legible(&self) -> Option<bool> {
        /// From 0 to 1.
        const LEGIBLE: f32 = 0.7;
        const TELLING: usize = 8;

        let (confidence, letters) = self.page.confidence();
        (letters >= TELLING).then_some(confidence >= LEGIBLE)
    }

    /// Learns again how the letters look if no page has come of it. It may have been learnt from a few
    /// letters that were still fading in, or the game has changed its looks.
    fn doubt_style(&mut self, picture: &Picture, at: Moment) -> Result<(), SightError> {
        let Some((style, _)) = &self.known else { return Ok(()) };
        if self.doubt.is_none_or(|doubt| at < doubt) {
            return Ok(());
        }
        self.doubt = (!self.proven).then(|| at + SHORT * 2);
        if self.is_legible() == Some(true) {
            // Only a long page.
            return Ok(());
        }
        if self.tries >= TRIES {
            return Ok(());
        }
        self.tries += 1;
        if let Some(now) = self.lessons.doubt(picture, style, &mut self.finder, &mut self.networks)? {
            (self.known, self.page, self.proven) = (Some(now), Page::default(), false);
            (self.checked, self.still) = (false, None);
        }
        Ok(())
    }

    /// Finds the ink and compares it with the page.
    fn see(&mut self, picture: &Picture, at: Moment) -> Change {
        let Some((style, layout)) = &self.known else { return Change::None };
        let typing = if self.page.rests(at) { Typing::Rests } else { Typing::Goes };
        self.finder.find(picture, style, typing);
        let (mut found, name) = sorted(&self.finder, style, layout);
        // In some games the text takes the place of the name if nobody speaks. A name is soon followed by
        // text, so what stays alone is none.
        let name = name.filter(|_| found.is_empty());
        let since = name.map(|_| self.alone.unwrap_or(at));
        if since.is_some_and(|since| at.since(since) >= ALONE) {
            found.extend(name);
        }
        self.alone = since;
        self.page.see(&found, style, at)
    }

    /// When to look again if the picture stays as it is now.
    fn due_after(&self, at: Moment) -> Option<Moment> {
        let alone = self.alone.map(|since| since + ALONE).filter(|&due| due > at);
        let is_doubtful = (!self.proven || self.page.is_empty()) && self.tries < TRIES;
        let doubt = self.doubt.filter(|_| is_doubtful);
        [self.page.due(at), alone, doubt].into_iter().flatten().min()
    }

    /// Reads what is complete. Returns whether there was anything.
    fn read(&mut self, picture: &Picture, at: Moment) -> Result<bool, SightError> {
        let Some((style, _)) = &self.known else { return Ok(false) };
        let networks = &mut self.networks;
        self.page.read(style, at, |area| networks.read(picture, inside(area, picture)))
    }

    /// Checks a complete page for text that was missed, and reads it if there is any.
    fn check(&mut self, picture: &Picture, at: Moment) -> Result<bool, SightError> {
        let Some((style, layout)) = &mut self.known else { return Ok(false) };
        let (found, _) = sorted(&self.finder, style, layout);
        self.cramped = cramped(&found, picture, style.em);
        let checked = self.lessons.check(picture, style, layout, &mut self.finder, &mut self.networks)?;
        let is_legible = self.is_legible();
        self.illegible = if is_legible == Some(false) { self.illegible.saturating_add(1) } else { 0 };
        self.trouble = (self.illegible >= 3).then_some(Trouble::Illegible);
        if is_legible == Some(true) {
            (self.proven, self.doubt) = (true, None);
        }
        if checked == Checked::Strange || self.illegible == 2 {
            self.known = self.lessons.begin(picture, at, &mut self.finder, &mut self.networks)?;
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
        let [left, top, right, bottom] = self.cramped?;
        let (width, height) = (now.width(), now.height());
        let (left, top) = ((now.left() - left * width).max(0.0), (now.top() - top * height).max(0.0));
        let right = (now.left() + width + right * width).min(1.0);
        let bottom = (now.top() + height + bottom * height).min(1.0);
        Area::new(left, top, right - left, bottom - top).ok().filter(|wider| *wider != now)
    }

    /// Reads the name from its plate, or from the box if it stands there.
    fn see_name(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<bool, SightError> {
        // Before there are words nobody knows whether the plate has changed already.
        if self.page.is_empty() || self.page.seen().is_empty() {
            return Ok(false);
        }
        let complete = self.page.rests(at);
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
            // Without words nobody can say yet whether the old page has come back.
            fresh_page = self.page.is_another()?;
            self.turned = false;
        }
        let lines = self.page.seen();
        Some(Look { at, lines, name: self.plate.name().map(str::to_owned), still, fresh_page })
    }
}

/// The lines of text that the finder has seen, and the one with the name. Menus and markers are left out.
fn sorted<'a>(finder: &'a Finder, style: &Style, layout: &InBox) -> (Vec<Found<'a>>, Option<Found<'a>>) {
    let (mut lines, mut name) = (Vec::with_capacity(finder.bands().len()), None);
    for band in finder.bands() {
        let line = Found { top: band.top, bottom: band.bottom, stretches: finder.stretches(band) };
        let line = without_strays(line, style.em);
        let row = Row {
            left: line.stretches[0].left as f32,
            top: line.top as f32,
            right: line.stretches[line.stretches.len() - 1].right as f32,
            bottom: line.bottom as f32,
        };
        match layout.kind(&row, style.em) {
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
