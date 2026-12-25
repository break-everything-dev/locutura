//! One window for each home: whoever starts a second one means the first.

use std::path::PathBuf;
use std::{io, thread};

use interprocess::local_socket::traits::{ListenerExt as _, Stream as _};
use interprocess::local_socket::{GenericFilePath, ListenerOptions, Stream, ToFsName as _};

fn address() -> PathBuf {
    let mut name = locutura_protocol::address().into_os_string();
    name.push("-window");
    name.into()
}

/// Brings the window that is already there to the front, and says whether there is one.
pub fn call_the_first() -> bool {
    address().to_fs_name::<GenericFilePath>().is_ok_and(|name| Stream::connect(name).is_ok())
}

/// Calls the function whenever somebody starts a second window. The thread sleeps in between.
pub fn wait_for_others(come: impl Fn() + Send + 'static) -> io::Result<()> {
    let name = address();
    if let Some(folder) = name.parent().filter(|_| cfg!(unix)) {
        std::fs::create_dir_all(folder)?;
    }
    let name = name.to_fs_name::<GenericFilePath>()?;
    // Nobody has answered there, so what is left lying about belongs to a window that has crashed.
    let door = ListenerOptions::new().name(name).try_overwrite(true).create_sync()?;
    thread::spawn(move || {
        for _ in door.incoming().flatten() {
            come();
        }
    });
    Ok(())
}
