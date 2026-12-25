//! What Windows shows of a window, kept up to date by Windows itself.

use std::{
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use locutura_core::{Area, Picture, PixelArea};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Graphics::{
        Capture::{
            Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureAccess,
            GraphicsCaptureAccessKind, GraphicsCaptureItem, GraphicsCaptureSession,
        },
        DirectX::DirectXPixelFormat,
        SizeInt32,
    },
    Win32::{
        Graphics::Direct3D11::ID3D11Texture2D,
        System::WinRT::{
            Direct3D11::IDirect3DDxgiInterfaceAccess, Graphics::Capture::IGraphicsCaptureItemInterop,
        },
    },
    core::{Interface, Ref, Result, factory},
};

use super::{graphics::Graphics, window::Window};
use crate::{Shot, delivered::Delivered};

/// One frame that we keep, and one that Windows can write to meanwhile. With fewer, Windows could not note
/// that the game has gone on.
const BUFFERS: i32 = 2;
/// Windows may leave out pictures that follow each other more closely than this. Three times faster than
/// we look, so that what we see is never old, and still only a part of what a game draws.
const AT_MOST_EVERY: TimeSpan = TimeSpan::from_millis(25);
/// How long to wait for the first picture.
const FIRST_FRAME: Duration = Duration::from_millis(500);
const FORMAT: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;

/// Pictures of a window, as long as Windows takes them.
pub struct Capture {
    window: Window,
    graphics: Graphics,
    stream: Stream,
    delivered: Delivered,
}

/// Windows takes pictures of a window whenever it has changed, on the graphics card and without the game
/// knowing. We keep the newest.
struct Stream {
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    /// Kept because Windows only tells us of its end while it exists.
    _item: GraphicsCaptureItem,
    /// The size of the frames in the pool: that of the whole window with its frame.
    size: SizeInt32,
    newest: Arc<Newest>,
}

/// The newest frame. Written by a thread of Windows, read by ours.
#[derive(Default)]
struct Newest {
    now: Mutex<Frame>,
    arrived: Condvar,
}

#[derive(Default)]
struct Frame {
    picture: Option<Direct3D11CaptureFrame>,
    /// Counts the frames, so that we can tell whether there was a new one.
    number: u64,
    /// Windows takes no more pictures: the window has been closed, or the desktop had to start again.
    ended: bool,
}

impl Newest {
    fn lock(&self) -> MutexGuard<'_, Frame> {
        // Nothing in here can be half done, so a panic elsewhere does not matter.
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fetch_from(&self, pool: &Direct3D11CaptureFramePool) {
        // Locked before the frame is fetched, not after: `shoot` may be about to give the pool another size,
        // and a frame from before that must not turn up after it.
        let mut now = self.lock();
        // Several calls may stand for one frame, so there may be none left.
        let Ok(picture) = pool.TryGetNextFrame() else { return };
        now.number += 1;
        // Gives the old one's place back to Windows.
        close(now.picture.replace(picture).as_ref());
        self.arrived.notify_one();
    }
}

impl Stream {
    fn start(window: Window, graphics: &Graphics) -> Result<Self> {
        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        // SAFETY: the handle may be invalid, then this is an error and nothing else.
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(window.handle()) }?;
        let size = item.Size()?;
        let device = graphics.for_capture()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, FORMAT, BUFFERS, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        be_discreet(&session);

        let newest = Arc::new(Newest::default());
        let keep = Arc::clone(&newest);
        pool.FrameArrived(&TypedEventHandler::new(move |pool: Ref<Direct3D11CaptureFramePool>, _| {
            if let Some(pool) = pool.as_ref() {
                keep.fetch_from(pool);
            }
            Ok(())
        }))?;
        let note = Arc::clone(&newest);
        item.Closed(&TypedEventHandler::new(move |_, _| {
            note.lock().ended = true;
            Ok(())
        }))?;
        session.StartCapture()?;
        if std::env::var_os("LAB_AFTER").is_some() {
            std::thread::sleep(std::time::Duration::from_millis(300));
            eprintln!("LAB after start {:?} {:?} {:?}", session.IsBorderRequired(), session.SetIsBorderRequired(true), session.SetIsBorderRequired(false));
        }
        Ok(Self { pool, session, _item: item, size, newest })
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // Ends at once and not whenever the last reference goes. If it has ended already, all the better.
        let _ = self.session.Close();
        let _ = self.pool.Close();
        close(self.newest.lock().picture.take().as_ref());
    }
}

impl Capture {
    /// Whether this version of Windows can do it at all.
    pub fn is_supported() -> bool {
        GraphicsCaptureSession::IsSupported().unwrap_or(false)
            && factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().is_ok()
    }

    /// Starts taking pictures.
    pub fn start(window: Window) -> Result<Self> {
        let graphics = Graphics::for_screen(window.monitor())?;
        let stream = Stream::start(window, &graphics)?;
        Ok(Self { window, graphics, stream, delivered: Delivered::default() })
    }

    /// Waits a moment for the first picture. If there is none by then, `shoot` will say so.
    pub fn wait_for_first(&self) {
        let newest = &self.stream.newest;
        let waiting = |now: &mut Frame| now.number == 0 && !now.ended;
        drop(newest.arrived.wait_timeout_while(newest.lock(), FIRST_FRAME, waiting));
    }

    /// Whether no more pictures will come and a new start is needed.
    pub fn has_ended(&self) -> bool {
        self.stream.newest.lock().ended || self.graphics.is_lost()
    }

    /// Pretends that Windows has given up. Nobody can crash a driver for a test.
    #[cfg(test)]
    pub fn end(&self) {
        self.stream.newest.lock().ended = true;
    }

    /// Takes a picture of an area, unless it has been handed out as it is.
    pub fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot> {
        // While we hold this, Windows cannot replace the frame that is being copied. That takes less than a
        // millisecond, and Windows has a second buffer meanwhile.
        let now = self.stream.newest.lock();
        if self.delivered.has(area, now.number) {
            return Ok(Shot::Same);
        }
        let Some(frame) = &now.picture else { return Ok(Shot::Hidden) };
        let size = frame.ContentSize()?;
        if size != self.stream.size {
            // The window has another size than the frames of the pool, so this one is cut off or has an empty
            // edge. The pool could be given another size, but then the next frame would only come when the
            // game draws again, which may be a long time. A new stream begins with a frame.
            drop(now);
            self.stream = Stream::start(self.window, &self.graphics)?;
            self.delivered.clear();
            return Ok(Shot::Hidden);
        }
        let Some(inside) = self.window.inside() else { return Ok(Shot::Hidden) };
        let part = area.in_pixels(inside.width, inside.height);
        let part = PixelArea { left: part.left + inside.left, top: part.top + inside.top, ..part };
        // SAFETY: the surface of a frame is a texture of Direct3D 11.
        let texture: ID3D11Texture2D =
            unsafe { frame.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface() }?;
        // The window has perhaps just grown, and the frame is from before. Reading beyond a texture would end
        // the program.
        if !Graphics::has_part(&texture, part) {
            return Ok(Shot::Hidden);
        }
        self.graphics.copy(&texture, part, into)?;
        self.delivered.note(area, now.number);
        Ok(Shot::New)
    }
}

fn close(frame: Option<&Direct3D11CaptureFrame>) {
    if let Some(frame) = frame {
        // Fails only if the pool is gone, and the frame with it.
        let _ = frame.Close();
    }
}

/// Asks for pictures without mouse pointer and coloured border, and not for more than we need. Older
/// versions of Windows 10 cannot do some of this. Then the pictures are as good as they get.
fn be_discreet(session: &GraphicsCaptureSession) {
    let wishes = [
        ("without the mouse pointer", session.SetIsCursorCaptureEnabled(false)),
        ("without a border", without_border(session)),
        ("not too often", session.SetMinUpdateInterval(AT_MOST_EVERY)),
    ];
    for (wish, granted) in wishes {
        if let Err(why) = granted {
            tracing::debug!("Windows does not take pictures {wish}: {}", why.message());
        }
    }
}

fn without_border(session: &GraphicsCaptureSession) -> Result<()> {
    // Programs that are not from the store are always allowed to, but they have to ask.
    if std::env::var_os("LAB_ASK").is_some() {
        let status = GraphicsCaptureAccess::RequestAccessAsync(GraphicsCaptureAccessKind::Borderless)?.join()?;
        eprintln!("LAB access {status:?}");
    }
    let result = session.SetIsBorderRequired(false);
    eprintln!("LAB set {result:?} now {:?}", session.IsBorderRequired());
    result
}
