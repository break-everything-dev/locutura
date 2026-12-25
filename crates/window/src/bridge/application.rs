//! What a Qt program sets at its start.

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("locutura-window/application.h");
        #[rust_name = "prepare_application"]
        fn prepareApplication();
    }
}

/// Has the program go on without a window, and gives its windows their icon.
pub fn prepare() {
    ffi::prepare_application();
}
