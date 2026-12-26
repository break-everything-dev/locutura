//! Windows 10, version 1903 and newer.

mod camera;
mod capture;
mod graphics;
mod keys;
mod pipes;
mod shortcuts;
mod threads;
mod window;

use window::Window;

use crate::{Camera, OnScreen, PlatformError, Target, ranking::Candidate};

#[cfg(any(test, feature = "testing"))]
pub use keys::click;
pub use keys::press_next;
pub use pipes::{belongs_to_this_user, hang_up, only_this_user};
#[cfg(any(test, feature = "testing"))]
pub use shortcuts::press;
pub use shortcuts::{Listening, listen};
pub use threads::{environment_is_ours, memory_in_use, processor_time, set_up_process, step_back};

/// Turns what Windows says into one of our errors.
fn failed(what: &'static str) -> impl Fn(windows::core::Error) -> PlatformError {
    move |error| PlatformError::System { what, why: error.message() }
}

/// All windows that could be read, the one in front first.
pub fn candidates() -> Result<Vec<Candidate>, PlatformError> {
    let windows = window::all().map_err(failed("Looking for windows"))?;
    Ok(windows.into_iter().filter_map(Window::as_candidate).collect())
}

/// The window that has the keyboard.
#[expect(clippy::unnecessary_wraps, reason = "every system has the same functions, and others can fail")]
pub fn foreground() -> Result<Option<Candidate>, PlatformError> {
    Ok(Window::in_front().and_then(Window::as_candidate))
}

/// All windows that are on the screen, from front to back.
#[cfg(any(test, feature = "testing"))]
pub fn on_show() -> Result<Vec<crate::Seen>, PlatformError> {
    let front = Window::in_front();
    let windows = window::all().map_err(failed("Looking for windows"))?;
    Ok(windows.into_iter().filter_map(|window| window.as_seen(front == Some(window))).collect())
}

/// Opens a camera on a window.
pub fn open(target: &Target) -> Result<Box<dyn Camera>, PlatformError> {
    Ok(Box::new(camera::WindowCamera::open(target)?))
}

/// Where on the screen the picture of a window is.
pub fn place(target: &Target) -> Result<OnScreen, PlatformError> {
    let window = Window::of(target);
    if window.process().is_none() {
        return Err(PlatformError::Closed);
    }
    window.on_screen().ok_or_else(super::hidden)
}
