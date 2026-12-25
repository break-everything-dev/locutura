//! The window of Locutura: a panel over the game, and the pages with the cast, the voices and the settings.
//!
//! It does no work itself. Everything comes from the reader, over the socket that `locutura-protocol`
//! describes. `docs/window.md` says how the parts belong together.

// CXX-Qt writes the unsafe code between Rust and Qt for us; the bridges themselves have next to none. And what
// QML calls is a method of an object, whether it needs the object or not.
#[allow(unsafe_code, clippy::unused_self, clippy::unnecessary_box_returns)]
mod bridge;
mod client;
mod desktop;
mod hub;
pub mod model;
mod remembered;
mod single;
mod start;
#[cfg(feature = "testing")]
pub mod testing;

use std::env;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

/// Opens the window and stays until it is closed for good. Returns the exit code.
pub fn run() -> i32 {
    if single::call_the_first() {
        return 0;
    }
    draw_with_the_processor();
    if let Some(platform) = desktop::platform() {
        tell_qt(desktop::PLATFORM, platform);
    }
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    let (Some(mut app), Some(mut engine)) = (app.as_mut(), engine.as_mut()) else { return 1 };
    app.as_mut().set_application_name(&QString::from("locutura-window"));
    app.as_mut().set_application_display_name(&QString::from("Locutura"));
    app.as_mut().set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
    bridge::application::prepare();
    use_our_module();
    engine.as_mut().load(&QUrl::from("qrc:/qt/qml/Locutura/qml/Main.qml"));
    app.exec()
}

/// Has Qt draw with the processor instead of the graphics card, unless somebody wants it otherwise.
///
/// The card belongs to the game. What we show is small and stands still nearly all the time, so nobody
/// notices the difference, and a driver that crashes under a game does not take the panel with it.
///
/// To be called at the very start, while there is only one thread.
pub fn draw_with_the_processor() {
    const BACKEND: &str = "QT_QUICK_BACKEND";
    if env::var_os(BACKEND).is_none() {
        tell_qt(BACKEND, "software");
    }
}

/// Sets a variable that Qt reads when it starts.
fn tell_qt(variable: &str, value: &str) {
    // SAFETY: only called from `run` and `draw_with_the_processor`, before any other thread exists.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var(variable, value);
    }
}

/// Keeps the linker from leaving out what only QML refers to.
#[allow(unsafe_code)] // Both macros call a function that CXX-Qt has written, and that only registers things.
pub fn use_our_module() {
    cxx_qt::init_crate!(locutura_window);
    cxx_qt::init_qml_module!("Locutura");
}
