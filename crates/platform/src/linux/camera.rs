//! Pictures of a window from the X server.

use locutura_core::{Area, PIXEL, Picture, PixelArea};
use x11rb::{
    NONE,
    connection::{Connection, RequestConnection},
    protocol::{
        Event,
        composite::{self, ConnectionExt as _, Redirect},
        damage::{self, ConnectionExt as _, Damage, ReportLevel},
        shm::ConnectionExt as _,
        xproto::{
            ChangeWindowAttributesAux, ConnectionExt as _, EventMask, ImageFormat, ImageOrder, MapState,
            Pixmap, Window,
        },
    },
    rust_connection::{ReplyOrIdError, RustConnection},
};

use super::{Desk, failed, is_gone, memory::SharedMemory};
use crate::{Camera, PlatformError, Shot, Target, delivered::Delivered};

/// Takes pictures of a window.
///
/// The server tells us when something is drawn, so as long as nothing is, a look costs no more than finding
/// out that there is no news.
pub struct WindowCamera {
    link: RustConnection,
    window: Window,
    size: (u16, u16),
    /// What the window shows, complete even where others cover it. Nothing while the window is not there.
    picture: Option<Pixmap>,
    is_there: bool,
    is_closed: bool,
    damage: Damage,
    /// Counts how often something has been drawn since we looked.
    drawn: u64,
    /// The server has said that something was drawn. It says nothing more until we answer.
    has_news: bool,
    memory: Option<SharedMemory>,
    delivered: Delivered,
}

impl WindowCamera {
    pub fn open(target: &Target) -> Result<Self, PlatformError> {
        let Desk { link, .. } = Desk::connect()?;
        let has = |name| link.extension_information(name).ok().flatten().is_some();
        if !(has(composite::X11_EXTENSION_NAME)
            && has(damage::X11_EXTENSION_NAME)
            && SharedMemory::is_supported(&link))
        {
            return Err(PlatformError::NotHere(
                "This X server lacks the extensions Composite, Damage or MIT-SHM 1.2, without which windows \
                 cannot be read. Every current one on this computer has them; one on another computer does not."
                    .to_owned(),
            ));
        }
        let window = target.id as Window;
        Self::watch(link, window).map_err(|error| match error {
            ReplyOrIdError::X11Error(error) if is_gone(&error.clone().into()) => PlatformError::Closed,
            other => failed("Taking pictures of the window")(other),
        })
    }

    fn watch(link: RustConnection, window: Window) -> Result<Self, ReplyOrIdError> {
        link.composite_query_version(0, 4)?.reply()?;
        link.damage_query_version(1, 1)?.reply()?;
        let events = ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY);
        link.change_window_attributes(window, &events)?.check()?;
        let shape = link.get_geometry(window)?.reply()?;
        if !has_usual_pixels(&link, shape.depth) {
            let why = std::io::Error::other(format!(
                "pictures with {} bits per pixel are not supported",
                shape.depth
            ));
            return Err(ReplyOrIdError::ConnectionError(why.into()));
        }
        // From now on the server draws the window into memory of its own first, so that nothing covers it.
        link.composite_redirect_window(window, Redirect::AUTOMATIC)?.check()?;
        let damage = link.generate_id()?;
        link.damage_create(damage, window, ReportLevel::NON_EMPTY)?.check()?;
        let is_there = link.get_window_attributes(window)?.reply()?.map_state == MapState::VIEWABLE;
        Ok(Self {
            link,
            window,
            size: (shape.width, shape.height),
            picture: None,
            is_there,
            is_closed: false,
            damage,
            drawn: 1,
            has_news: true,
            memory: None,
            delivered: Delivered::default(),
        })
    }

    /// Reads what the server has told us since the last time.
    fn catch_up(&mut self) -> Result<(), ReplyOrIdError> {
        while let Some(event) = self.link.poll_for_event()? {
            match event {
                Event::DamageNotify(_) => {
                    self.has_news = true;
                    self.drawn += 1;
                }
                Event::ConfigureNotify(shape) if (shape.width, shape.height) != self.size => {
                    self.size = (shape.width, shape.height);
                    self.forget_picture()?;
                }
                Event::MapNotify(_) => {
                    self.is_there = true;
                    self.forget_picture()?;
                }
                Event::UnmapNotify(_) => self.is_there = false,
                Event::DestroyNotify(_) => self.is_closed = true,
                _ => {}
            }
        }
        Ok(())
    }

    /// The server gives the window new memory when its size changes and when it appears.
    fn forget_picture(&mut self) -> Result<(), ReplyOrIdError> {
        if let Some(picture) = self.picture.take() {
            self.link.free_pixmap(picture)?;
        }
        self.delivered.clear();
        Ok(())
    }

    fn copy(&mut self, part: PixelArea, into: &mut Picture) -> Result<(), ReplyOrIdError> {
        let picture = if let Some(picture) = self.picture {
            picture
        } else {
            let picture = self.link.generate_id()?;
            self.link.composite_name_window_pixmap(self.window, picture)?.check()?;
            *self.picture.insert(picture)
        };
        let bytes = part.width as usize * part.height as usize * PIXEL;
        if let Some(small) = self.memory.take_if(|memory| memory.bytes().len() < bytes) {
            small.free(&self.link);
        }
        let memory = match &mut self.memory {
            Some(memory) => memory,
            none => none.insert(SharedMemory::new(&self.link, bytes as u32)?),
        };
        if self.has_news {
            // Said before the picture is taken: what is drawn from here on is news again.
            self.link.damage_subtract(self.damage, NONE, NONE)?;
            self.has_news = false;
        }
        self.link
            .shm_get_image(
                picture,
                part.left as i16,
                part.top as i16,
                part.width as u16,
                part.height as u16,
                !0,
                ImageFormat::Z_PIXMAP.into(),
                memory.segment(),
                0,
            )?
            .reply()?;
        into.reset(part.width, part.height).copy_from_slice(&memory.bytes()[..bytes]);
        Ok(())
    }

    fn look(&mut self, area: Area, into: &mut Picture) -> Result<Shot, ReplyOrIdError> {
        self.catch_up()?;
        if self.is_closed || !self.is_there {
            return Ok(Shot::Hidden);
        }
        if self.delivered.has(area, self.drawn) {
            return Ok(Shot::Same);
        }
        let state = self.drawn;
        self.copy(area.in_pixels(self.size.0.into(), self.size.1.into()), into)?;
        self.delivered.note(area, state);
        Ok(Shot::New)
    }
}

impl Camera for WindowCamera {
    fn forget(&mut self) {
        self.delivered.clear();
    }

    fn size(&self) -> (u32, u32) {
        (self.size.0.into(), self.size.1.into())
    }

    fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot, PlatformError> {
        let result = self.look(area, into);
        if result.is_err() {
            // The window has perhaps been closed, or changed its size, between the news and the picture. The
            // news about that has arrived together with the error.
            let news = self.catch_up().and_then(|()| self.forget_picture());
            if news.is_ok() && !self.is_closed && matches!(result, Err(ReplyOrIdError::X11Error(_))) {
                return Ok(Shot::Hidden);
            }
        }
        if self.is_closed {
            Err(PlatformError::Closed)
        } else {
            result.map_err(failed("Taking a picture of the window"))
        }
    }
}

/// Whether the server stores pixels like a [`Picture`]: four bytes, blue first.
fn has_usual_pixels(link: &RustConnection, depth: u8) -> bool {
    let setup = link.setup();
    setup.image_byte_order == ImageOrder::LSB_FIRST
        && matches!(depth, 24 | 32)
        && setup.pixmap_formats.iter().any(|format| format.depth == depth && format.bits_per_pixel == 32)
}
