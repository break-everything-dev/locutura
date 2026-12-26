//! Pipes: who may open ours, and how a line is closed.

use std::os::windows::io::{AsRawHandle as _, BorrowedHandle};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree},
        Security::{
            Authorization::{ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT},
            GetTokenInformation, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID, TOKEN_QUERY,
            TOKEN_USER, TokenUser,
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
    // It belongs to this user also if an administrator starts us. Protected from what a parent would add, and one
    // entry: this user may do everything.
    Ok(format!("O:{user}D:P(A;;GA;;;{user})"))
}

/// Whether a pipe was made by the current user. Its name does not say so, because everybody can take any name, but
/// nobody except an administrator can make something that belongs to somebody else.
pub fn belongs_to_this_user(pipe: BorrowedHandle<'_>) -> std::result::Result<bool, PlatformError> {
    let asked = "Asking whom a pipe belongs to";
    let owner = owner_of(HANDLE(pipe.as_raw_handle())).map_err(failed(asked))?;
    Ok(owner == user_id().map_err(failed(asked))?)
}

fn owner_of(pipe: HANDLE) -> Result<String> {
    let mut owner = PSID::default();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the handle is borrowed by the caller, so it is open. The owner points into the descriptor, which
    // Windows has made for us and which is given back only after the number has been copied.
    unsafe {
        GetSecurityInfo(
            pipe,
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            Some(&raw mut owner),
            None,
            None,
            None,
            Some(&raw mut descriptor),
        )
        .ok()?;
        let id = written(owner);
        LocalFree(Some(HLOCAL(descriptor.0)));
        id
    }
}

/// A number such as `S-1-5-21-…` as a text.
///
/// # Safety
///
/// `id` has to point to a valid number.
unsafe fn written(id: PSID) -> Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the caller answers for the number. Windows frees the text only when we ask for it, after it was
    // copied.
    unsafe {
        ConvertSidToStringSidW(id, &raw mut text)?;
        let copy = text.to_string();
        LocalFree(Some(HLOCAL(text.as_ptr().cast())));
        Ok(copy?)
    }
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
    // SAFETY: the handle of the calling process is always valid. The token is closed after its last use, and the
    // buffer is as long as is said.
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
        written(user.User.Sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rights_name_one_user() {
        let rights = only_this_user().unwrap();
        assert!(rights.starts_with("O:S-1-5-") && rights.contains("D:P(A;;GA;;;S-1-5-"), "{rights}");
        assert_eq!(rights.matches('(').count(), 1);
    }
}
