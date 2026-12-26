//! The door between the programs: opening it for the current user alone, and knocking at it.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use interprocess::local_socket::traits::Stream as _;
use interprocess::local_socket::{GenericFilePath, Listener, ListenerOptions, Stream, ToFsName as _};

use crate::place::address;

/// What a window that is asked to leave is told.
const LEAVE: &str = "leave";
/// How long it may take to do so, and how often we look whether it has.
const LEAVES: Duration = Duration::from_secs(5);
const LOOK: Duration = Duration::from_millis(50);

/// Opens a door at that address. Only the current user can come in, and [`knock`] can see that it is theirs.
///
/// Whatever is there already is replaced, so whoever opens has to be sure that it was left by a program that
/// crashed.
pub fn open(address: &Path) -> io::Result<Listener> {
    if let Some(folder) = address.parent().filter(|_| cfg!(unix)) {
        std::fs::create_dir_all(folder)?;
    }
    let options = ListenerOptions::new().name(address.to_fs_name::<GenericFilePath>()?).try_overwrite(true);
    for_this_user(options)?.create_sync()
}

/// Knocks at the door with that address, and makes sure that it is one of ours before a word is said.
///
/// If it belongs to another user of this computer, the error is [`io::ErrorKind::PermissionDenied`], with a
/// sentence for people.
pub fn knock(address: &Path) -> io::Result<Stream> {
    let stream = Stream::connect(address.to_fs_name::<GenericFilePath>()?).map_err(|error| {
        // A door of ours lets us in, whatever else may be wrong with it.
        if error.kind() == io::ErrorKind::PermissionDenied { strangers() } else { error }
    })?;
    if is_ours(&stream)? { Ok(stream) } else { Err(strangers()) }
}

fn strangers() -> io::Error {
    let why = "Another user of this computer has taken the place where the parts of Locutura meet, so nothing \
               has been said there. Set LOCUTURA_HOME to a folder of your own to meet somewhere else, and tell \
               whoever looks after this computer.";
    io::Error::new(io::ErrorKind::PermissionDenied, why)
}

/// Where the window can be called, to bring it to the front or to ask it to leave.
pub fn window_address() -> PathBuf {
    let mut name = address().into_os_string();
    name.push("-window");
    name.into()
}

/// Whether what somebody has said at the door of the window means that it should leave.
pub fn asks_to_leave(said: &str) -> bool {
    said.trim_end() == LEAVE
}

/// Asks the window to leave, and waits until it has. Returns whether there is none any more.
pub fn dismiss_window() -> bool {
    let address = window_address();
    let Ok(mut stream) = knock(&address) else { return true };
    let asked = writeln!(stream, "{LEAVE}");
    drop(stream);
    let begun = Instant::now();
    while asked.is_ok() && begun.elapsed() < LEAVES {
        // An older window takes every knock as a wish to see it, so do not knock more often than needed.
        thread::sleep(LOOK);
        if knock(&address).is_err() {
            return true;
        }
    }
    false
}

#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "on Windows this can fail")]
fn for_this_user(options: ListenerOptions<'_>) -> io::Result<ListenerOptions<'_>> {
    use interprocess::os::unix::local_socket::ListenerOptionsExt as _;
    Ok(options.mode(0o600))
}

#[cfg(windows)]
fn for_this_user(options: ListenerOptions<'_>) -> io::Result<ListenerOptions<'_>> {
    let rights = locutura_platform::only_this_user().map_err(io::Error::other)?;
    with_rights(options, &rights)
}

#[cfg(windows)]
fn with_rights<'a>(options: ListenerOptions<'a>, rights: &str) -> io::Result<ListenerOptions<'a>> {
    use interprocess::os::windows::{
        local_socket::ListenerOptionsExt as _, security_descriptor::SecurityDescriptor,
    };
    let rights = widestring::U16CString::from_str(rights).map_err(io::Error::other)?;
    Ok(options.security_descriptor(SecurityDescriptor::deserialize(&rights)?))
}

/// Everybody can make a pipe with any name, so its name says nothing about whose it is.
#[cfg(windows)]
fn is_ours(stream: &Stream) -> io::Result<bool> {
    use std::os::windows::io::AsHandle as _;
    let Stream::NamedPipe(pipe) = stream;
    locutura_platform::belongs_to_this_user(pipe.as_handle()).map_err(io::Error::other)
}

/// The socket lies in a folder that nobody else can write to.
#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "on Windows this can fail")]
fn is_ours(_: &Stream) -> io::Result<bool> {
    Ok(true)
}

#[cfg(all(test, windows))]
mod tests {
    use interprocess::local_socket::traits::Listener as _;

    use super::*;

    #[test]
    fn our_own_door_is_known() {
        let address = PathBuf::from(format!(r"\\.\pipe\locutura-test-{}-own", std::process::id()));
        let door = open(&address).unwrap();
        thread::spawn(move || door.accept());
        knock(&address).unwrap();
    }

    /// Whoever may administer the computer can make things that belong to all administrators. That is as good
    /// as another user, and needs none.
    #[test]
    fn nothing_is_said_at_the_door_of_somebody_else() {
        let address = PathBuf::from(format!(r"\\.\pipe\locutura-test-{}-other", std::process::id()));
        let name = address.as_path().to_fs_name::<GenericFilePath>().unwrap();
        let options = with_rights(ListenerOptions::new().name(name), "O:BAD:(A;;GA;;;WD)").unwrap();
        let Ok(door) = options.create_sync() else {
            assert!(std::env::var_os("CI").is_none(), "this test needs an administrator");
            return;
        };
        thread::spawn(move || door.accept());
        let error = knock(&address).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied, "{error}");
    }
}
