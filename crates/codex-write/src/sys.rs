//! The narrow platform wrappers rustix does not expose directly.
//!
//! Two functions, both on macOS only, with a `// SAFETY:` comment each:
//!
//! * [`fcntl_barrier_sync`] / [`fcntl_full_sync`] — `fcntl(fd, F_BARRIERFSYNC)` on the temp fd
//!   (§24.5.5 ordering barrier) and `fcntl(fd, F_FULLFSYNC)` on the parent directory fd (§24.5.7).
//!   rustix has no `fcntl` command surface for these two Apple constants.
//! * [`copyfile_stat_acl`] — `fcopyfile(from, to, NULL, COPYFILE_STAT | COPYFILE_ACL)` for the
//!   metadata copy of §24.5.4 (owner, mode, flags, ACLs, times). rustix has no `fcopyfile`.
//!
//! Everything else in the commit path is safe: `rustix` for `openat`/`flock`/`fstat`/`fchmod`/
//! `fchown`/`renameat`/`unlinkat`/`fsync`/`fdatasync`, the `xattr` crate for extended attributes.

#[cfg(target_os = "macos")]
mod macos {
    use std::io;
    use std::os::fd::RawFd;

    /// `F_BARRIERFSYNC` (macOS `<sys/fcntl.h>`): an ordering barrier flush of the file's data.
    const F_BARRIERFSYNC: i32 = 85;
    /// `F_FULLFSYNC` (macOS `<sys/fcntl.h>`): a full drive-cache flush.
    const F_FULLFSYNC: i32 = 51;
    /// `COPYFILE_ACL` (macOS `<copyfile.h>`).
    const COPYFILE_ACL: u32 = 1 << 0;
    /// `COPYFILE_STAT` (macOS `<copyfile.h>`): mode, owner, group, flags, times.
    const COPYFILE_STAT: u32 = 1 << 1;

    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        fn fcopyfile(from: i32, to: i32, state: *mut core::ffi::c_void, flags: u32) -> i32;
    }

    /// `fcntl(fd, F_BARRIERFSYNC)` — the temp file's data-ordering barrier (§24.5.5).
    #[allow(unsafe_code)]
    pub(crate) fn fcntl_barrier_sync(fd: RawFd) -> io::Result<()> {
        // SAFETY: `fcntl` is variadic; F_BARRIERFSYNC takes no third argument and `fd` is an
        // open descriptor owned by the caller for the duration of the call.
        let rc = unsafe { fcntl(fd, F_BARRIERFSYNC) };
        if rc == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// `fcntl(fd, F_FULLFSYNC)` — the parent directory's full flush after the rename (§24.5.7).
    #[allow(unsafe_code)]
    pub(crate) fn fcntl_full_sync(fd: RawFd) -> io::Result<()> {
        // SAFETY: as above; F_FULLFSYNC takes no third argument and `fd` is an open directory
        // descriptor owned by the caller for the duration of the call.
        let rc = unsafe { fcntl(fd, F_FULLFSYNC) };
        if rc == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// `fcopyfile(from, to, NULL, COPYFILE_STAT | COPYFILE_ACL)` (§24.5.4).
    #[allow(unsafe_code)]
    pub(crate) fn copyfile_stat_acl(from: RawFd, to: RawFd) -> io::Result<()> {
        // SAFETY: `fcopyfile` with a null state pointer is the documented form; both fds are
        // open regular-file descriptors owned by the caller; the flags are a valid u32 mask.
        let rc = unsafe { fcopyfile(from, to, std::ptr::null_mut(), COPYFILE_STAT | COPYFILE_ACL) };
        if rc == -1 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// macOS file flags that make the target un-replaceable (§24.5.4): `UF_IMMUTABLE` (0x2) and
    /// `SF_IMMUTABLE` (0x20000).
    pub(crate) const IMMUTABLE_MASK: u32 = 0x0000_0002 | 0x0002_0000;
}

#[cfg(target_os = "macos")]
pub(crate) use macos::{IMMUTABLE_MASK, copyfile_stat_acl, fcntl_barrier_sync, fcntl_full_sync};
