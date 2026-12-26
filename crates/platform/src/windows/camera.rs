//! A camera on a window: a [`Capture`] that is started again when it ends before the window does.

use locutura_core::{Area, Picture};

use super::{capture::Capture, failed, window::Window};
use crate::{Camera, PlatformError, Shot, Target};

/// Takes pictures of a window.
pub struct WindowCamera {
    window: Window,
    process: u32,
    /// Nothing after the graphics card was lost, until it is back.
    capture: Option<Capture>,
}

impl WindowCamera {
    pub fn open(target: &Target) -> Result<Self, PlatformError> {
        if !Capture::is_supported() {
            return Err(PlatformError::NotHere(
                "Reading a window needs Windows 10, version 1903 or newer. Install the updates of Windows and try \
                 again."
                    .to_owned(),
            ));
        }
        let window = Window::of(target);
        let process = window.process().filter(|&process| process == target.process);
        let mut camera = Self { window, process: process.ok_or(PlatformError::Closed)?, capture: None };
        let capture = camera.start()?;
        if !window.is_minimised() {
            capture.wait_for_first();
        }
        camera.capture = Some(capture);
        Ok(camera)
    }

    fn start(&self) -> Result<Capture, PlatformError> {
        Capture::start(self.window).map_err(|why| {
            if self.is_closed() {
                PlatformError::Closed
            } else {
                failed("Taking pictures of the window")(why)
            }
        })
    }

    /// Windows uses the handles of closed windows again, so the process has to be the same one as well.
    fn is_closed(&self) -> bool {
        self.window.process() != Some(self.process)
    }
}

impl Camera for WindowCamera {
    fn forget(&mut self) {
        if let Some(capture) = &mut self.capture {
            capture.forget();
        }
    }

    fn size(&self) -> (u32, u32) {
        self.window.inside().map_or((0, 0), |inside| (inside.width, inside.height))
    }

    fn shoot(&mut self, area: Area, into: &mut Picture) -> Result<Shot, PlatformError> {
        if self.is_closed() {
            self.capture = None;
            return Err(PlatformError::Closed);
        }
        if self.window.is_minimised() || !self.window.is_visible() {
            return Ok(Shot::Hidden);
        }
        if self.capture.as_ref().is_none_or(Capture::has_ended) {
            self.capture = None;
            self.capture = Some(self.start()?);
        }
        let Some(capture) = &mut self.capture else { return Ok(Shot::Hidden) };
        match capture.shoot(area, into) {
            // The next call starts again, with whatever card there is then.
            Err(_) if capture.has_ended() => Ok(Shot::Hidden),
            result => result.map_err(failed("Taking a picture of the window")),
        }
    }
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
        },
        core::w,
    };

    use super::*;

    #[test]
    #[ignore = "needs a screen"]
    fn a_capture_that_has_ended_is_started_again() {
        let look = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        // SAFETY: makes a window of a kind that Windows brings along; there are no pointers to memory of ours.
        let handle = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("A window"),
                look,
                90,
                90,
                400,
                300,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        let (id, process) = (handle.0 as usize as u64, std::process::id());
        let target = Target { id, title: String::new(), program: String::new(), process };
        let mut camera = WindowCamera::open(&target).unwrap();
        let mut picture = Picture::default();
        assert_eq!(camera.shoot(Area::WHOLE, &mut picture).unwrap(), Shot::New);
        assert_eq!(camera.shoot(Area::WHOLE, &mut picture).unwrap(), Shot::Same);

        camera.capture.as_ref().unwrap().end();
        let mut looks = (0..200).map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(10));
            camera.shoot(Area::WHOLE, &mut picture).unwrap()
        });
        assert!(looks.any(|shot| shot == Shot::New));
        // SAFETY: the window was made by this thread and nobody uses it after this.
        unsafe { DestroyWindow(handle) }.unwrap();
        assert!(matches!(camera.shoot(Area::WHOLE, &mut picture), Err(PlatformError::Closed)));
    }
}
