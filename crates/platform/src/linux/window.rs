//! What the X server and the window manager know about windows.

use x11rb::{
    errors::ReplyError,
    protocol::xproto::{Atom, AtomEnum, ConnectionExt as _, MapState, Window, WindowClass},
    rust_connection::RustConnection,
};

use super::Desk;
use crate::{OnScreen, PlatformError, Target, ranking::Candidate};

/// Nobody plays a game in a window that is smaller than this.
const SMALLEST: (u16, u16) = (200, 150);

x11rb::atom_manager! {
    /// The names under which window managers and programs leave notes for each other.
    pub Notes: NotesCookie {
        UTF8_STRING,
        WM_STATE,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_SPLASH,
        _NET_WM_WINDOW_TYPE_TOOLBAR,
        _NET_WM_WINDOW_TYPE_UTILITY,
    }
}

/// The windows of the desktop.
pub struct Desktop {
    desk: Desk,
    notes: Notes,
}

impl Desktop {
    pub fn connect() -> Result<Self, PlatformError> {
        let desk = Desk::connect()?;
        let notes = Notes::new(&desk.link)
            .map_err(ReplyError::from)
            .and_then(NotesCookie::reply)
            .map_err(super::failed("Talking to the X server"))?;
        Ok(Self { desk, notes })
    }

    /// The connection and the window that contains all others.
    pub fn into_desk(self) -> Desk {
        self.desk
    }

    /// All windows that people would call one, from front to back.
    pub fn candidates(&self) -> Result<Vec<Candidate>, ReplyError> {
        let mut windows = self.windows(self.desk.root, self.notes._NET_CLIENT_LIST_STACKING)?;
        if windows.is_empty() {
            // There is no window manager, or one that keeps no list, such as the one of game consoles.
            windows = self.link().query_tree(self.desk.root)?.reply()?.children;
        }
        let mut candidates = Vec::new();
        for &window in windows.iter().rev() {
            match self.candidate(window) {
                Ok(candidate) => candidates.extend(candidate),
                // It has been closed while we were asking.
                Err(error) if super::is_gone(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(candidates)
    }

    /// The window that has the keyboard.
    pub fn foreground(&self) -> Result<Option<Candidate>, ReplyError> {
        let Some(window) = self.in_front()? else { return Ok(None) };
        self.candidate(window)
    }

    /// The window that has the keyboard, whatever kind of window it is.
    pub fn in_front(&self) -> Result<Option<Window>, ReplyError> {
        if let [window, ..] = self.windows(self.desk.root, self.notes._NET_ACTIVE_WINDOW)?[..] {
            return Ok((window != x11rb::NONE).then_some(window));
        }
        // Without a window manager only the server knows. It may name a part of a window.
        let mut window = self.link().get_input_focus()?.reply()?.focus;
        if window <= u32::from(x11rb::protocol::xproto::InputFocus::POINTER_ROOT) {
            return Ok(None);
        }
        loop {
            let parent = self.link().query_tree(window)?.reply()?.parent;
            if parent == self.desk.root || parent == x11rb::NONE {
                return Ok(Some(window));
            }
            window = parent;
        }
    }

    /// Where on the screen a window is, or nothing if it cannot be seen.
    pub fn place(&self, window: Window) -> Result<Option<OnScreen>, ReplyError> {
        let about = self.link().get_window_attributes(window)?;
        let shape = self.link().get_geometry(window)?;
        let corner = self.link().translate_coordinates(window, self.desk.root, 0, 0)?;
        let (about, shape, corner) = (about.reply()?, shape.reply()?, corner.reply()?);
        Ok((about.map_state == MapState::VIEWABLE).then(|| OnScreen {
            left: corner.dst_x.into(),
            top: corner.dst_y.into(),
            width: shape.width.into(),
            height: shape.height.into(),
        }))
    }

    /// All windows that are on the screen, from front to back.
    #[cfg(any(test, feature = "testing"))]
    pub fn on_show(&self) -> Result<Vec<crate::Seen>, ReplyError> {
        let front = self.in_front()?;
        let mut seen = Vec::new();
        for frame in self.link().query_tree(self.desk.root)?.reply()?.children.into_iter().rev() {
            match self.seen(frame, front) {
                Ok(window) => seen.extend(window),
                Err(error) if super::is_gone(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(seen)
    }

    /// What somebody in front of the screen sees of a window, or of the one that the window manager has put
    /// into this frame.
    #[cfg(any(test, feature = "testing"))]
    fn seen(&self, frame: Window, front: Option<Window>) -> Result<Option<crate::Seen>, ReplyError> {
        let mut inside = self.link().query_tree(frame)?.reply()?.children;
        inside.push(frame);
        for window in inside.into_iter().rev() {
            let process = self.numbers(window, self.notes._NET_WM_PID, AtomEnum::CARDINAL)?;
            if let ([process], Some(place)) = (&process[..], self.place(window)?) {
                let title = self.text(window, self.notes._NET_WM_NAME, self.notes.UTF8_STRING)?;
                let has_keyboard = front == Some(window);
                return Ok(Some(crate::Seen { process: *process, title, place, has_keyboard }));
            }
        }
        Ok(None)
    }

    fn link(&self) -> &RustConnection {
        &self.desk.link
    }

    /// What the list of targets has to know, or nothing if this is not a window that people would call one.
    fn candidate(&self, window: Window) -> Result<Option<Candidate>, ReplyError> {
        let about = self.link().get_window_attributes(window)?;
        let shape = self.link().get_geometry(window)?;
        let screen = self.link().get_geometry(self.desk.root)?;
        let (about, shape, screen) = (about.reply()?, shape.reply()?, screen.reply()?);
        let managed = !about.override_redirect && about.class == WindowClass::INPUT_OUTPUT;
        // A minimised window is not mapped, so it only counts if the window manager knows it, and then it has
        // been given a state.
        let there = about.map_state == MapState::VIEWABLE || self.has_state(window)?;
        if !managed
            || !there
            || shape.width < SMALLEST.0
            || shape.height < SMALLEST.1
            || self.is_furniture(window)?
        {
            return Ok(None);
        }
        let title = match self.text(window, self.notes._NET_WM_NAME, self.notes.UTF8_STRING)? {
            title if title.is_empty() => self.text(window, AtomEnum::WM_NAME.into(), AtomEnum::ANY.into())?,
            title => title,
        };
        // Two names one after the other, each ended by a zero. The second one is that of the program.
        let class = self.text(window, AtomEnum::WM_CLASS.into(), AtomEnum::STRING.into())?;
        let class = class.split_terminator('\0').next_back().unwrap_or_default().to_owned();
        if title.is_empty() {
            return Ok(None);
        }
        let process = self.numbers(window, self.notes._NET_WM_PID, AtomEnum::CARDINAL)?.first().copied();
        let path = process.and_then(program_of).unwrap_or_default();
        let program =
            path.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()).unwrap_or(&class).to_owned();
        let target = Target { id: window.into(), title, program, process: process.unwrap_or(0) };
        let fills_screen = (shape.width, shape.height) == (screen.width, screen.height);
        let size = (shape.width.into(), shape.height.into());
        Ok(Some(Candidate { target, class, path, size, fills_screen }))
    }

    /// Whether the window manager has given it a state, as it does with every window that it looks after.
    fn has_state(&self, window: Window) -> Result<bool, ReplyError> {
        Ok(!self.numbers(window, self.notes.WM_STATE, AtomEnum::ANY)?.is_empty())
    }

    /// Whether it belongs to the desktop or to another window: panels, tool palettes, splash screens.
    fn is_furniture(&self, window: Window) -> Result<bool, ReplyError> {
        let notes = &self.notes;
        let furniture = [
            notes._NET_WM_WINDOW_TYPE_DESKTOP,
            notes._NET_WM_WINDOW_TYPE_DOCK,
            notes._NET_WM_WINDOW_TYPE_SPLASH,
            notes._NET_WM_WINDOW_TYPE_TOOLBAR,
            notes._NET_WM_WINDOW_TYPE_UTILITY,
        ];
        let kinds = self.numbers(window, notes._NET_WM_WINDOW_TYPE, AtomEnum::ATOM)?;
        Ok(kinds.iter().any(|kind| furniture.contains(kind)))
    }

    fn windows(&self, of: Window, note: Atom) -> Result<Vec<Window>, ReplyError> {
        self.numbers(of, note, AtomEnum::WINDOW)
    }

    fn numbers(&self, window: Window, note: Atom, kind: AtomEnum) -> Result<Vec<u32>, ReplyError> {
        let reply = self.link().get_property(false, window, note, kind, 0, 4096)?.reply()?;
        Ok(reply.value32().map(Iterator::collect).unwrap_or_default())
    }

    fn text(&self, window: Window, note: Atom, kind: Atom) -> Result<String, ReplyError> {
        let reply = self.link().get_property(false, window, note, kind, 0, 256)?.reply()?;
        Ok(String::from_utf8_lossy(&reply.value).into_owned())
    }
}

/// The file of the program that a process runs.
fn program_of(process: u32) -> Option<String> {
    let link = std::fs::read_link(format!("/proc/{process}/exe")).ok()?;
    let path = link.to_string_lossy().into_owned();
    let is_wine = path.rsplit('/').next().is_some_and(|name| name.starts_with("wine"));
    if !is_wine {
        return Some(path);
    }
    // Wine is only the stage. The first word of the command is the program that plays on it.
    let command = std::fs::read(format!("/proc/{process}/cmdline")).ok()?;
    let first = command.split(|&byte| byte == 0).next()?;
    Some(String::from_utf8_lossy(first).into_owned())
}
