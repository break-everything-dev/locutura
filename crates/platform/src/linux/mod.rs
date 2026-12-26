//! Linux with X11, which includes games that run through `XWayland`, as those of Proton do.
//!
//! A window that is a client of Wayland itself cannot be read this way: Wayland does not let programs see
//! each other.

mod camera;
mod keys;
mod memory;
mod shortcuts;
mod threads;
mod window;

use x11rb::{
    connection::Connection,
    errors::ConnectError,
    protocol::xproto::Window,
    rust_connection::{ReplyError, ReplyOrIdError, RustConnection},
};

use crate::{Camera, OnScreen, PlatformError, Target, ranking::Candidate};

#[cfg(any(test, feature = "testing"))]
pub use keys::click;
pub use keys::press_next;
#[cfg(any(test, feature = "testing"))]
pub use shortcuts::press;
pub use shortcuts::{Listening, listen};
pub use threads::{environment_is_ours, memory_in_use, processor_time, set_up_process, step_back};

/// Turns what the X server says into one of our errors.
fn failed<E: Into<ReplyOrIdError>>(what: &'static str) -> impl Fn(E) -> PlatformError {
    move |error| {
        let why = match error.into() {
            // The whole error is a page of numbers.
            ReplyOrIdError::X11Error(error) => {
                let request = error.request_name.unwrap_or("a request");
                format!("the X server answered {request} with {:?}", error.error_kind)
            }
            other => other.to_string(),
        };
        PlatformError::System { what, why }
    }
}

/// Whether an answer says that there is no such window.
fn is_gone(error: &ReplyError) -> bool {
    use x11rb::protocol::ErrorKind::{Drawable, Window};
    matches!(error, ReplyError::X11Error(error) if matches!(error.error_kind, Window | Drawable))
}

/// A connection to the X server, and the window that contains all others.
struct Desk {
    link: RustConnection,
    root: Window,
}

impl Desk {
    fn connect() -> Result<Self, PlatformError> {
        let (link, screen) = x11rb::connect(None).map_err(|why| {
            let why = match why {
                ConnectError::DisplayParsingError(_) => "the variable DISPLAY is not set".to_owned(),
                other => other.to_string(),
            };
            PlatformError::NotHere(format!(
                "There is no X server here ({why}). Locutura reads games through X11. On a desktop with Wayland \
                 it can read those that run through XWayland, as games of Proton do; start it from inside that \
                 desktop."
            ))
        })?;
        let root = link.setup().roots[screen].root;
        Ok(Self { link, root })
    }
}

/// All windows that could be read, the one in front first.
pub fn candidates() -> Result<Vec<Candidate>, PlatformError> {
    window::Desktop::connect()?.candidates().map_err(failed("Looking for windows"))
}

/// The window that has the keyboard.
pub fn foreground() -> Result<Option<Candidate>, PlatformError> {
    window::Desktop::connect()?.foreground().map_err(failed("Looking for the window in front"))
}

/// All windows that are on the screen, from front to back.
#[cfg(any(test, feature = "testing"))]
pub fn on_show() -> Result<Vec<crate::Seen>, PlatformError> {
    window::Desktop::connect()?.on_show().map_err(failed("Looking for windows"))
}

/// Opens a camera on a window.
pub fn open(target: &Target) -> Result<Box<dyn Camera>, PlatformError> {
    Ok(Box::new(camera::WindowCamera::open(target)?))
}

/// Where on the screen the picture of a window is.
pub fn place(target: &Target) -> Result<OnScreen, PlatformError> {
    let place = window::Desktop::connect()?.place(target.id as Window);
    match place {
        Ok(place) => place.ok_or_else(super::hidden),
        Err(error) if is_gone(&error) => Err(PlatformError::Closed),
        Err(error) => Err(failed("Looking for the window")(error)),
    }
}
