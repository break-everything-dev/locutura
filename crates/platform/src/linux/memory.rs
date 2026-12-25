//! Memory that the X server writes pictures into and we read them from, without a trip through a socket.

use std::fs::File;

use memmap2::Mmap;
use x11rb::{
    connection::{Connection, RequestConnection},
    protocol::shm::{self, ConnectionExt as _, Seg},
    rust_connection::{ReplyOrIdError, RustConnection},
};

/// A piece of memory that belongs to the server and to us.
pub struct SharedMemory {
    segment: Seg,
    pixels: Mmap,
}

impl SharedMemory {
    /// Whether the server can share memory: it has to run on this computer.
    pub fn is_supported(link: &RustConnection) -> bool {
        let known = link.extension_information(shm::X11_EXTENSION_NAME).ok().flatten().is_some();
        let version = known.then(|| link.shm_query_version().ok()?.reply().ok()).flatten();
        version.is_some_and(|version| (version.major_version, version.minor_version) >= (1, 2))
    }

    /// Asks the server for that many bytes.
    pub fn new(link: &RustConnection, bytes: u32) -> Result<Self, ReplyOrIdError> {
        let segment = link.generate_id()?;
        let file = File::from(link.shm_create_segment(segment, bytes, false)?.reply()?.shm_fd);
        // SAFETY: the file has no name, so only the server and we can open it. The server writes to it only
        // while it answers `get_image`, and `bytes` is only read after such an answer has come.
        let pixels =
            unsafe { Mmap::map(&file) }.map_err(|why| ReplyOrIdError::ConnectionError(why.into()))?;
        Ok(Self { segment, pixels })
    }

    /// What the server calls it.
    pub fn segment(&self) -> Seg {
        self.segment
    }

    /// What the server has written.
    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// Gives it back to the server.
    pub fn free(self, link: &RustConnection) {
        // If the connection is gone, the server has freed it already.
        let _ = link.shm_detach(self.segment);
    }
}
