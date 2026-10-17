//! The local API's named pipe on Windows (D96, threat T10).
//!
//! - **Its access list names only the current user** (`D:P(A;;GA;;;<user SID>)`, protected, so
//!   nothing is inherited).
//! - **Remote clients are refused** (`PIPE_REJECT_REMOTE_CLIENTS`).
//! - **The first instance claims the name** (`FILE_FLAG_FIRST_PIPE_INSTANCE`), so another program
//!   can't create the pipe first and pose as the service.
//! - **Each client process is checked:** its token's user must be the current user.
//!
//! The handles are synchronous. A synchronous handle runs one read or write at a time, so a
//! connection must answer each request before reading the next (the server does).

use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
    TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// SDDL's revision number.
const SDDL_REVISION_1: u32 = 1;
/// Bytes buffered each way.
const BUFFER: u32 = 64 * 1024;

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain([0]).collect()
}

/// A handle that is closed when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            // SAFETY: this value owns the handle, it is open, and nothing else closes it.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// The user SID of a process's token, as a string such as `S-1-5-21-…`.
fn user_sid(process: HANDLE) -> io::Result<String> {
    let mut token: HANDLE = null_mut();
    // SAFETY: `process` is a valid process handle (or the current-process pseudo-handle), and
    // `token` is a valid place for the new handle.
    if unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = Handle(token);
    let mut len = 0u32;
    // SAFETY: a null buffer of length 0 only asks for the size needed; it writes `len` alone.
    unsafe { GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut len) };
    // u64s, so the TOKEN_USER at its start is aligned for its pointer field.
    let mut buf = vec![0u64; (len as usize).div_ceil(8)];
    // SAFETY: `buf` is writable, 8-byte aligned and at least `len` bytes long.
    let ok =
        unsafe { GetTokenInformation(token.0, TokenUser, buf.as_mut_ptr().cast(), len, &mut len) };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the call succeeded, so `buf` starts with a TOKEN_USER, and `buf` outlives `user`.
    let user = unsafe { &*buf.as_ptr().cast::<TOKEN_USER>() };
    let mut text: *mut u16 = null_mut();
    // SAFETY: `user.User.Sid` points into `buf`, which is alive; `text` receives a string the
    // system allocates, freed below.
    if unsafe { ConvertSidToStringSidW(user.User.Sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut n = 0;
    // SAFETY: `text` is a NUL-terminated string, so every index up to its NUL is in bounds.
    while unsafe { *text.add(n) } != 0 {
        n += 1;
    }
    // SAFETY: `text` holds `n` valid u16s before its NUL.
    let sid = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, n) });
    // SAFETY: `text` came from ConvertSidToStringSidW, which allocates it with LocalAlloc.
    unsafe { LocalFree(text.cast()) };
    Ok(sid)
}

/// The current user's SID, such as `S-1-5-21-…`.
pub fn current_user() -> io::Result<String> {
    // SAFETY: GetCurrentProcess returns a pseudo-handle; it can't fail and needs no closing.
    user_sid(unsafe { GetCurrentProcess() })
}

/// Creates a pipe instance, waiting for a client. `first` claims the name: it fails if the pipe
/// already exists, so nothing else can pose as the service.
pub fn create(name: &str, first: bool) -> io::Result<File> {
    let sddl = wide(&format!("D:P(A;;GA;;;{})", current_user()?));
    let mut sd: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: `sddl` is NUL-terminated, and `sd` receives a descriptor the system allocates,
    // freed below once the pipe has copied it.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut sd,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: sd,
        bInheritHandle: 0,
    };
    let open_mode = PIPE_ACCESS_DUPLEX
        | if first {
            FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            0
        };
    let pipe_mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    let name = wide(name);
    // SAFETY: `name` is NUL-terminated and `attributes` points at a valid descriptor; the handle
    // is synchronous (no overlapped flag).
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            open_mode,
            pipe_mode,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            &attributes,
        )
    };
    let error = io::Error::last_os_error();
    // SAFETY: `sd` came from ConvertStringSecurityDescriptorToSecurityDescriptorW (LocalAlloc), and
    // CreateNamedPipeW has copied it.
    unsafe { LocalFree(sd) };
    if handle == INVALID_HANDLE_VALUE {
        return Err(error);
    }
    // SAFETY: `handle` is a new, valid handle that nothing else owns.
    Ok(File::from(unsafe { OwnedHandle::from_raw_handle(handle) }))
}

/// Waits for a client on a pipe instance, then checks it: true when the client process runs as
/// the current user. A false answer means the caller should close the instance.
pub fn accept(pipe: &File) -> io::Result<bool> {
    let handle: HANDLE = pipe.as_raw_handle();
    // SAFETY: `handle` is the pipe's open handle, owned by `pipe`; synchronous, so no OVERLAPPED.
    if unsafe { ConnectNamedPipe(handle, null_mut()) } == 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32) {
            return Err(e);
        }
    }
    let mut pid = 0u32;
    // SAFETY: `handle` is a connected pipe instance, and `pid` is a valid place for the answer.
    if unsafe { GetNamedPipeClientProcessId(handle, &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: OpenProcess only reads `pid`; the handle it returns is owned by `Handle`.
    let process = Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) });
    if process.0.is_null() {
        return Ok(false);
    }
    Ok(user_sid(process.0)? == current_user()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_user_has_a_sid() {
        let sid = current_user().unwrap();
        assert!(sid.starts_with("S-1-"), "{sid}");
    }

    #[test]
    fn the_first_instance_claims_the_name() {
        let name = format!(r"\\.\pipe\sy-os-test-{}", std::process::id());
        let _first = create(&name, true).unwrap();
        assert!(
            create(&name, true).is_err(),
            "a second first instance is refused"
        );
        assert!(
            create(&name, false).is_ok(),
            "more instances of our own are fine"
        );
    }
}
