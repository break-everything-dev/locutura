//! What Linux desktops need before Qt starts.
//!
//! A program that runs on Wayland cannot put a window above everything else, and the panel is of no use
//! below the game. The games that can be read there are X11 programs, native or through `XWayland`. So we are
//! one as well wherever there is an X server, and `Panel.qml` asks for a window that no window manager
//! touches. Whoever sets `QT_QPA_PLATFORM` decides for themselves.

use std::env;

/// The variable by which Qt is told how to talk to the desktop.
pub const PLATFORM: &str = "QT_QPA_PLATFORM";

/// First through the X server; if that fails, a panel that may lie below the game is better than none.
const X_FIRST: &str = "xcb;wayland";

/// What [`PLATFORM`] has to be on this desktop. Nothing if Qt finds the right way by itself.
pub fn platform() -> Option<&'static str> {
    let is_set = |name: &str| env::var_os(name).is_some_and(|value| !value.is_empty());
    (cfg!(target_os = "linux") && wants_x_first(is_set)).then_some(X_FIRST)
}

fn wants_x_first(is_set: impl Fn(&str) -> bool) -> bool {
    !is_set(PLATFORM) && is_set("WAYLAND_DISPLAY") && is_set("DISPLAY")
}

/// What to say if we wanted the X server and `plugin`, the way that Qt has found, is another one.
pub fn trouble(plugin: &str) -> &'static str {
    let wanted = env::var(PLATFORM).is_ok_and(|value| value == X_FIRST);
    if wanted && plugin != "xcb" { MISSING } else { "" }
}

const MISSING: &str = "On this desktop the panel cannot lie above a game in full screen. Install the package \
                       libxcb-cursor0 (Debian, Ubuntu) or xcb-util-cursor (Fedora, Arch, openSUSE), and start \
                       Locutura again.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn on_wayland_we_go_through_the_x_server_if_there_is_one() {
        let desktop = |variables: &'static [&str]| wants_x_first(|name| variables.contains(&name));
        assert!(desktop(&["WAYLAND_DISPLAY", "DISPLAY"]));
        assert!(!desktop(&["WAYLAND_DISPLAY"]), "without an X server there is no such way");
        assert!(!desktop(&["DISPLAY"]), "Qt takes the X server by itself");
        assert!(!desktop(&["WAYLAND_DISPLAY", "DISPLAY", PLATFORM]), "the user has decided");
    }
}
