//! The Windows calls std does not wrap: the console and its stop events, closing the release's windows, a message
//! box, the AppUserModelID. And the launcher's standard handles, which the release inherits.

use std::ffi::{OsStr, c_void};
use std::fs::OpenOptions;
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{BorrowedHandle, IntoRawHandle as _};
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command, ExitStatus};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// `DETACHED_PROCESS`: the release gets no console of its own and does not share the launcher's.
const DETACHED_PROCESS: u32 = 0x0000_0008;
/// `CREATE_NEW_PROCESS_GROUP`: a Ctrl+C on the launcher's console does not reach the release.
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
/// Console processes asked for: two tell "alone" from "shared".
const PIDS_ASKED: u32 = 2;
/// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE`, `STD_ERROR_HANDLE`: -10, -11, -12.
const STD_HANDLES: [u32; 3] = [0xFFFF_FFF6, 0xFFFF_FFF5, 0xFFFF_FFF4];
/// `MB_OK | MB_ICONERROR`.
const MB_ICON_ERROR: u32 = 0x0000_0010;

// SAFETY: the signatures as the Windows SDK declares them; each call site states what it upholds.
#[expect(unsafe_code, reason = "Windows calls std does not wrap")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
    safe fn FreeConsole() -> i32;
    safe fn GetStdHandle(which: u32) -> *mut c_void;
    fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
    fn GetConsoleMode(handle: *mut c_void, mode: *mut u32) -> i32;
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

/// True when no other process shares the launcher's console: Windows opened it for the launcher alone.
fn alone_on_console() -> bool {
    let mut pids = [0u32; PIDS_ASKED as usize];
    let len = PIDS_ASKED;
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `pids` holds `len` u32s, and the call writes at most `len` of them.
    let count = unsafe { GetConsoleProcessList(pids.as_mut_ptr(), len) };
    count == 1
}

/// True when `handle` names something a child can inherit: a parent may pass numbers that name nothing here.
fn is_open(handle: *mut c_void) -> bool {
    // INVALID_HANDLE_VALUE is also the pseudo handle of this process, which would duplicate.
    if handle.is_null() || handle.addr() == usize::MAX {
        return false;
    }
    #[expect(unsafe_code, reason = "a standard handle as std borrows it")]
    // SAFETY: neither null nor INVALID_HANDLE_VALUE; the borrow only asks Windows to duplicate it, which refuses a
    // number that names no handle.
    let handle = unsafe { BorrowedHandle::borrow_raw(handle) };
    handle.try_clone_to_owned().is_ok()
}

/// True when `handle` is a console's input or output.
fn is_console(handle: *mut c_void) -> bool {
    let mut mode = 0u32;
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `mode` is writable; the call refuses a handle that is no console's.
    let answered = unsafe { GetConsoleMode(handle, &raw mut mode) };
    answered != 0
}

/// Opens `NUL` in place of the standard handle `which`, for the rest of the process.
fn to_nul(which: u32) {
    let nul = OpenOptions::new().read(true).write(true).open(r"\\.\NUL");
    // Without NUL the handle is null, which a child inherits as "none".
    let handle = nul.map_or(std::ptr::null_mut(), |file| file.into_raw_handle());
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `handle` is null or an open file nothing else owns or closes.
    unsafe {
        SetStdHandle(which, handle);
    }
}

/// Puts `NUL` in place of each standard handle that is missing or names nothing, as std does on Unix for closed
/// descriptors: a child inheriting such a handle does not start (`ERROR_INVALID_HANDLE`).
///
/// The launcher calls it first thing, before a file it opens gets the number of a dead handle.
pub(super) fn repair_std_handles() {
    for which in STD_HANDLES {
        if !is_open(GetStdHandle(which)) {
            to_nul(which);
        }
    }
}

/// Lets go of the console. Windows closes its standard handles with it but leaves their numbers in place, so `NUL`
/// takes their place: the release a restart starts would inherit them and not start.
fn free_console() {
    let of_console = STD_HANDLES.map(|which| is_console(GetStdHandle(which)));
    // Fails only without a console, which is what it asks for.
    FreeConsole();
    for (which, of_console) in STD_HANDLES.into_iter().zip(of_console) {
        if of_console {
            to_nul(which);
        }
    }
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

/// `CTRL_C_EVENT` .. `CTRL_SHUTDOWN_EVENT`: the console events that ask the launcher to stop.
const STOP_EVENTS: [u32; 5] = [0, 1, 2, 5, 6];
/// `WM_CLOSE`.
const WM_CLOSE: u32 = 0x0010;
/// `GW_OWNER`.
const GW_OWNER: u32 = 4;
/// The exit code of a launcher stopped before the release started: as a Ctrl+C ends a program in a shell.
const STOPPED_CODE: u8 = 130;

// SAFETY: as declared in the Windows SDK.
#[expect(unsafe_code, reason = "Windows calls std does not wrap")]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetConsoleCtrlHandler(
        handler: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}

// SAFETY: as declared in the Windows SDK.
#[expect(unsafe_code, reason = "Windows calls std does not wrap")]
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumWindows(
        callback: unsafe extern "system" fn(*mut c_void, isize) -> i32,
        param: isize,
    ) -> i32;
    fn GetWindowThreadProcessId(window: *mut c_void, pid: *mut u32) -> u32;
    fn IsWindowVisible(window: *mut c_void) -> i32;
    fn GetWindow(window: *mut c_void, cmd: u32) -> *mut c_void;
    fn PostMessageW(window: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
}

/// The running release's pid, 0 between releases. A static because the console's handler takes no context; only
/// [`Stop`] writes it.
static CHILD: AtomicU32 = AtomicU32::new(0);
/// Set once a stop event came. Written by the console's handler only.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The console's handler: a stop event closes the release's windows, as `taskkill` without `/F` does, and the
/// launcher keeps waiting for the release to end.
#[expect(unsafe_code, reason = "a handler Windows calls")]
unsafe extern "system" fn on_console_event(event: u32) -> i32 {
    if !STOP_EVENTS.contains(&event) {
        return 0;
    }
    STOPPED.store(true, Ordering::SeqCst);
    close_windows(CHILD.load(Ordering::SeqCst));
    1
}

/// Posts `WM_CLOSE` to the visible top-level windows of process `pid` that no other window owns.
fn close_windows(pid: u32) {
    if pid == 0 {
        return;
    }
    #[expect(unsafe_code, reason = "a callback Windows calls")]
    unsafe extern "system" fn each(window: *mut c_void, pid: isize) -> i32 {
        let mut owner_pid = 0u32;
        // SAFETY: `window` is the live handle EnumWindows passes; `owner_pid` is writable.
        unsafe {
            GetWindowThreadProcessId(window, &raw mut owner_pid);
            if isize::try_from(owner_pid).is_ok_and(|p| p == pid)
                && IsWindowVisible(window) != 0
                && GetWindow(window, GW_OWNER).is_null()
            {
                PostMessageW(window, WM_CLOSE, 0, 0);
            }
        }
        1
    }
    let Ok(pid) = isize::try_from(pid) else {
        return;
    };
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    // SAFETY: `each` matches EnumWindows' callback and reads only its arguments.
    unsafe {
        EnumWindows(each, pid);
    }
}

/// The stop requests of a watching launcher: Ctrl+C, Ctrl+Break, the console closed, log-off, shut-down.
pub(crate) struct Stop;

impl Stop {
    /// Installs the console's handler. Without a console (a graphical start from the Start menu) no event comes.
    pub(crate) fn start() -> io::Result<Self> {
        #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
        // SAFETY: the handler is a plain function that lives as long as the process.
        let added = unsafe { SetConsoleCtrlHandler(Some(on_console_event), 1) };
        // Fails without a console, where no event can come.
        let _ = added;
        Ok(Self)
    }

    /// The exit code for a stop asked for; `None` without a stop.
    pub(crate) fn stopped(&self) -> Option<u8> {
        STOPPED.load(Ordering::SeqCst).then_some(STOPPED_CODE)
    }

    /// Waits for `child` to end, closing its windows on a stop meanwhile.
    pub(crate) fn wait(&self, mut child: Child) -> io::Result<ExitStatus> {
        CHILD.store(child.id(), Ordering::SeqCst);
        let status = child.wait();
        CHILD.store(0, Ordering::SeqCst);
        status
    }
}

/// Sets up the release's command for a graphical start: detached from the launcher's console, which the launcher
/// lets go of when it is alone on it (started from the Start menu), so no console window shows while it waits. Each
/// restart comes here again, when the console may be gone already.
pub(crate) fn watched_command(cmd: &mut Command) -> io::Result<()> {
    cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    if alone_on_console() {
        free_console();
    }
    Ok(())
}
