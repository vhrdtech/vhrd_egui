//! The Windows calls std does not wrap: the console, a message box, the AppUserModelID.

use std::ffi::{OsStr, c_void};
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::process::CommandExt as _;
use std::process::Command;

/// `DETACHED_PROCESS`: the release gets no console of its own and does not share the launcher's.
const DETACHED_PROCESS: u32 = 0x0000_0008;
/// `CREATE_NEW_PROCESS_GROUP`: a Ctrl+C on the launcher's console does not reach the release.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
/// Console processes asked for: two tell "alone" from "shared".
const PIDS_ASKED: u32 = 2;
/// `MB_OK | MB_ICONERROR`.
const MB_ICON_ERROR: u32 = 0x0000_0010;

// SAFETY: the signatures as the Windows SDK declares them; each call site states what it upholds.
#[expect(unsafe_code, reason = "Windows calls std does not wrap")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    safe fn FreeConsole() -> i32;
}

// SAFETY: as declared in the Windows SDK.
#[expect(unsafe_code, reason = "a Windows call std does not wrap")]
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(window: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

// SAFETY: as declared in the Windows SDK.
#[expect(unsafe_code, reason = "a Windows call std does not wrap")]
#[link(name = "shell32")]
unsafe extern "system" {
    fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
}

/// `s` as a NUL-terminated UTF-16 string.
fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain([0]).collect()
}

/// Sets up `cmd` for a graphical start: detached from the launcher's console, which the launcher lets go of when
/// it is alone on it, so a console window opened for it from the Start menu closes at once.
pub(super) fn detach(cmd: &mut Command) {
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    if alone_on_console() {
        // Fails only without a console, which is what it asks for.
        FreeConsole();
    }
}

/// True when no other process shares the launcher's console: Windows opened it for the launcher alone.
fn alone_on_console() -> bool {
    let mut pids = [0u32; PIDS_ASKED as usize];
    let len = PIDS_ASKED;
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `pids` holds `len` u32s, and the call writes at most `len` of them.
    let count = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), len) };
    count == 1
}

/// Shows `text` in an error message box titled `title`, and waits until the person closes it.
pub(super) fn message_box(title: &str, text: &str) {
    let (title, text) = (wide(title), wide(text));
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: both strings are NUL-terminated and outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_ICON_ERROR,
        );
    }
}

/// Sets this process's AppUserModelID.
pub(super) fn set_app_id(id: &str) -> io::Result<()> {
    let id = wide(id);
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `id` is NUL-terminated and outlives the call, which copies it.
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    if result < 0 {
        return Err(io::Error::other(format!(
            "SetCurrentProcessExplicitAppUserModelID returned {result:#x}"
        )));
    }
    Ok(())
}
