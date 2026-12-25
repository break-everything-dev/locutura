//! The objects that QML uses. They carry what `model` says to a page, and what a person does to the hub;
//! they decide nothing.
//!
//! Every page has one object with a property `view`, which is a structure of `model` as QML sees it, and
//! with functions that are named after what a person wants. All of them listen to the hub.

pub mod application;
pub mod cast;
pub mod look;
pub mod marking;
pub mod now;
pub mod play;
pub mod preferences;
pub mod research;
pub mod rows;
pub mod shell;
#[cfg(feature = "testing")]
pub mod testing;
mod value;
pub mod voices;
pub mod welcome;

/// Has an object show its view as soon as it exists, and again whenever something has changed.
///
/// The object needs a property `view`, a field `shown` with the last view, and a method `current` that works
/// out what it should show now.
macro_rules! shows_a_view {
    ($object:ty) => {
        impl cxx_qt::Initialize for $object {
            fn initialize(self: core::pin::Pin<&mut Self>) {
                use cxx_qt::Threading as _;
                let thread = self.qt_thread();
                crate::hub::hub().listen(move |happening| {
                    let changed = *happening == crate::hub::Happening::Changed;
                    if changed { thread.queue(Self::renew).is_ok() } else { !thread.is_destroyed() }
                });
                self.renew();
            }
        }

        impl $object {
            /// Shows what has changed, and leaves the page alone if nothing has.
            fn renew(mut self: core::pin::Pin<&mut Self>) {
                use cxx_qt::CxxQtType as _;
                let view = self.current();
                if self.shown.as_ref() == Some(&view) {
                    return;
                }
                let mut fields = self.as_mut().rust_mut();
                fields.view = crate::bridge::value::to_qml(&view);
                fields.shown = Some(view);
                self.view_changed();
            }
        }
    };
}
use shows_a_view;
