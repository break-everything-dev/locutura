//! What Windows knows about windows.

use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE, DwmGetWindowAttribute},
            Gdi::{
                ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromWindow,
            },
        },
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GWL_EXSTYLE, GetClassNameW, GetClientRect, GetForegroundWindow,
            GetShellWindow, GetWindow, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
            IsWindowVisible, WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        },
    },
    core::{BOOL, PWSTR, Result},
};

use crate::{OnScreen, Target, ranking::Candidate};

/// Nobody plays a game in a window that is smaller than this.
const SMALLEST: (u32, u32) = (200, 150);

/// A window of some program. It may be closed at any time; then all questions about it have the answer
/// "nothing".
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Window(HWND);

// SAFETY: the handle of a window is a number that every thread of every program may use.
unsafe impl Send for Window {}

/// Where the part of a window that the game draws lies within what is seen of the window, frame and title
/// bar included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Inside {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// All windows from front to back.
pub fn all() -> Result<Vec<Window>> {
    /// Called by Windows for each window.
    ///
    /// # Safety
    /// `list` has to be a pointer to a `Vec<Window>` that nobody else uses meanwhile.
    unsafe extern "system" fn note(handle: HWND, list: LPARAM) -> BOOL {
        // SAFETY: see above; `all` keeps to it.
        let windows = unsafe { &mut *(list.0 as *mut Vec<Window>) };
        windows.push(Window(handle));
        true.into()
    }
    let mut windows: Vec<Window> = Vec::with_capacity(256);
    let list = LPARAM(&raw mut windows as isize);
    // SAFETY: `EnumWindows` calls `note` on this thread and returns when it has done so for the last time,
    // so the list outlives all calls and nobody else touches it.
    unsafe { EnumWindows(Some(note), list) }?;
    Ok(windows)
}

impl Window {
    /// The window that a target means.
    pub fn of(target: &Target) -> Self {
        Self(HWND(target.id as usize as *mut _))
    }

    /// The window that has the keyboard.
    pub fn in_front() -> Option<Self> {
        // SAFETY: asks for a number and has no conditions.
        let handle = unsafe { GetForegroundWindow() };
        (!handle.is_invalid()).then_some(Self(handle))
    }

    /// What Windows calls it.
    pub fn handle(self) -> HWND {
        self.0
    }

    /// The number of its process, or nothing if the window is gone.
    pub fn process(self) -> Option<u32> {
        let mut process = 0;
        // SAFETY: the pointer is to a local variable. A handle that has become invalid is no danger, the
        // function returns 0 for it. The same holds for all questions in this file.
        let thread = unsafe { GetWindowThreadProcessId(self.0, Some(&raw mut process)) };
        (thread != 0).then_some(process)
    }

    /// Whether it has been put away into the task bar.
    pub fn is_minimised(self) -> bool {
        // SAFETY: as in `process`.
        unsafe { IsIconic(self.0) }.as_bool()
    }

    /// Whether it is meant to be seen. A minimised window is.
    pub fn is_visible(self) -> bool {
        // SAFETY: as in `process`.
        unsafe { IsWindowVisible(self.0) }.as_bool()
    }

    /// The screen on which most of it is.
    pub fn monitor(self) -> HMONITOR {
        // SAFETY: as in `process`.
        unsafe { MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST) }
    }

    /// Where the picture of the game lies in what is seen of the window. Nothing if there is no picture.
    ///
    /// All numbers are real pixels, because `set_up_process` has asked for them.
    pub fn inside(self) -> Option<Inside> {
        let bounds: RECT = self.attribute(DWMWA_EXTENDED_FRAME_BOUNDS)?;
        let OnScreen { left, top, width, height } = self.on_screen()?;
        let from = |edge: i32, frame: i32| (edge - frame).max(0) as u32;
        Some(Inside { left: from(left, bounds.left), top: from(top, bounds.top), width, height })
    }

    /// The same as a place on the screen.
    pub fn on_screen(self) -> Option<OnScreen> {
        let (mut inner, mut corner) = (RECT::default(), POINT::default());
        // SAFETY: as in `process`; both pointers are to local variables.
        let known = unsafe {
            GetClientRect(self.0, &raw mut inner).is_ok() && ClientToScreen(self.0, &raw mut corner).as_bool()
        };
        // A minimised window has an inside without size.
        (known && inner.right > 0 && inner.bottom > 0).then_some(OnScreen {
            left: corner.x,
            top: corner.y,
            width: inner.right as u32,
            height: inner.bottom as u32,
        })
    }

    /// What the list of targets has to know, or nothing if this is not a window that people would call one.
    pub fn as_candidate(self) -> Option<Candidate> {
        // SAFETY: asks for a number and has no conditions.
        let desktop = unsafe { GetShellWindow() };
        if self.0 == desktop || !self.is_visible() || !self.stands_alone() || self.is_cloaked() {
            return None;
        }
        // SAFETY: as in `process`; the function writes no more than the length of the slice.
        let title = text(|buffer| unsafe { GetWindowTextW(self.0, buffer) })?;
        // SAFETY: likewise.
        let class = text(|buffer| unsafe { GetClassNameW(self.0, buffer) }).unwrap_or_default();
        let inside = self.inside();
        let size = inside.map_or((0, 0), |inside| (inside.width, inside.height));
        if !self.is_minimised() && (size.0 < SMALLEST.0 || size.1 < SMALLEST.1) {
            return None;
        }
        let process = self.process()?;
        let path = path_of(process).unwrap_or_default();
        let program = path.rsplit('\\').next().unwrap_or_default().to_owned();
        let target = Target { id: self.0.0 as usize as u64, title, program, process };
        Some(Candidate { target, class, path, size, fills_screen: self.fills_screen(size) })
    }

    /// What somebody in front of the screen sees of it, or nothing if they do not.
    #[cfg(any(test, feature = "testing"))]
    pub fn as_seen(self, has_keyboard: bool) -> Option<crate::Seen> {
        if !self.is_visible() || self.is_minimised() || self.is_cloaked() {
            return None;
        }
        // SAFETY: as in `as_candidate`.
        let title = text(|buffer| unsafe { GetWindowTextW(self.0, buffer) }).unwrap_or_default();
        Some(crate::Seen { process: self.process()?, title, place: self.on_screen()?, has_keyboard })
    }

    /// Neither a tool palette nor the dialogue of another window.
    fn stands_alone(self) -> bool {
        // SAFETY: as in `process`.
        let (style, owner) = unsafe { (GetWindowLongPtrW(self.0, GWL_EXSTYLE), GetWindow(self.0, GW_OWNER)) };
        let style = WINDOW_EX_STYLE(style as u32);
        style.contains(WS_EX_APPWINDOW)
            || (!style.contains(WS_EX_TOOLWINDOW) && owner.is_ok_and(|owner| owner.is_invalid()))
    }

    /// Whether Windows hides it although it counts as visible: apps that sleep, other virtual desktops.
    fn is_cloaked(self) -> bool {
        self.attribute::<u32>(DWMWA_CLOAKED).is_some_and(|reason| reason != 0)
    }

    fn fills_screen(self, size: (u32, u32)) -> bool {
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        // SAFETY: the structure is local and says how large it is.
        let known = unsafe { GetMonitorInfoW(self.monitor(), &raw mut screen) }.as_bool();
        let RECT { left, top, right, bottom } = screen.rcMonitor;
        known && size == ((right - left) as u32, (bottom - top) as u32)
    }

    /// Asks the window manager. `T` has to be the type that its documentation names for the attribute.
    fn attribute<T: Default + Copy>(self, which: DWMWINDOWATTRIBUTE) -> Option<T> {
        let mut value = T::default();
        // SAFETY: as in `process`; the function writes no more than the size that it is told.
        unsafe { DwmGetWindowAttribute(self.0, which, (&raw mut value).cast(), size_of::<T>() as u32) }
            .ok()?;
        Some(value)
    }
}

/// Has a text written into a buffer. Nothing if there is none.
fn text(write: impl FnOnce(&mut [u16]) -> i32) -> Option<String> {
    let mut buffer = [0; 512];
    let length = write(&mut buffer);
    (length > 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

/// The file of a program. Nothing if Windows does not want to tell.
fn path_of(process: u32) -> Option<String> {
    let mut buffer = [0; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: the buffer is as long as `length` says, and the process is closed after its last use.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let name = PWSTR(buffer.as_mut_ptr());
        let answer = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, name, &raw mut length);
        // Closing cannot fail for a process that has just been opened.
        let _ = CloseHandle(process);
        answer.ok()?;
    }
    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}
