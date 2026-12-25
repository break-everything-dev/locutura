//! Pipes: who may open ours, and how a line is closed.

use std::os::windows::io::{AsRawHandle as _, BorrowedHandle};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertSidToStringSidW, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
        },
        System::{
            Pipes::DisconnectNamedPipe,
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
    },
    core::{PWSTR, Result},
};

use super::failed;
use crate::PlatformError;

/// The rights to something that nobody but the current user may open, in the language of Windows (SDDL).
pub fn only_this_user() -> std::result::Result<String, PlatformError> {
    let user = user_id().map_err(failed("Asking who uses this computer"))?;
    // Protected from what a parent would add, and one entry: this user may do everything.
    Ok(format!("D:P(A;;GA;;;{user})"))
}

/// Closes the line to a client for both sides, also for a thread of ours that is waiting for its next words.
/// What the client has not taken out by now is lost to it.
pub fn hang_up(pipe: BorrowedHandle<'_>) -> std::result::Result<(), PlatformError> {
    // SAFETY: the handle is borrowed, so it is open. If it is no pipe, or the client has gone, the call fails.
    unsafe { DisconnectNamedPipe(HANDLE(pipe.as_raw_handle())) }
        .map_err(failed("Closing the line to a client"))
}

/// The number that Windows has given to the current user, such as `S-1-5-21-…`.
fn user_id() -> Result<String> {
    let mut token = HANDLE::default();
    // Aligned like the structure that is written into it. The longest number needs 68 bytes behind that.
    let mut about = [0_u64; 16];
    let mut length = 0;
    // SAFETY: the handle of the calling process is always valid. The token is closed after its last use, the
    // buffer is as long as is said, and Windows frees the text only when we ask for it, after it was copied.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token)?;
        let known = GetTokenInformation(
            token,
            TokenUser,
            Some(about.as_mut_ptr().cast()),
            size_of_val(&about) as u32,
            &raw mut length,
        );
        CloseHandle(token)?;
        known?;
        let user = &*about.as_ptr().cast::<TOKEN_USER>();
        let mut text = PWSTR::null();
        ConvertSidToStringSidW(user.User.Sid, &raw mut text)?;
        let id = text.to_string();
        LocalFree(Some(HLOCAL(text.as_ptr().cast())));
        Ok(id?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rights_name_one_user() {
        let rights = only_this_user().unwrap();
        assert!(rights.starts_with("D:P(A;;GA;;;S-1-5-"), "{rights}");
        assert_eq!(rights.matches('(').count(), 1);
    }
}
