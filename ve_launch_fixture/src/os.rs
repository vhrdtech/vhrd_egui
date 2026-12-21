//! The system calls the fake release's crash and wait modes need, which std does not wrap.

#[cfg(unix)]
pub use unix::{abort_without_core, kill_self, wait_until_closed};
#[cfg(windows)]
pub use windows::{
    CTRL_BREAK_ENV, STDIO_ENV, abort_without_core, ctrl_break_helper, kill_self, stdio_helper,
    wait_until_closed,
};

#[cfg(unix)]
mod unix {
    use std::ffi::c_int;
    use std::io;

    /// `RLIMIT_CORE` on Linux and macOS.
    const RLIMIT_CORE: c_int = 4;
    /// `PR_SET_DUMPABLE` (Linux).
    #[cfg(target_os = "linux")]
    const PR_SET_DUMPABLE: c_int = 4;
    /// `SIGKILL`.
    const SIGKILL: c_int = 9;

    #[repr(C)]
    struct Rlimit {
        current: u64,
        max: u64,
    }

    // SAFETY: the signatures as POSIX and Linux declare them.
    #[expect(unsafe_code, reason = "POSIX calls std does not wrap")]
    unsafe extern "C" {
        fn setrlimit(resource: c_int, limit: *const Rlimit) -> c_int;
        safe fn kill(pid: i32, signal: c_int) -> c_int;
        #[cfg(target_os = "linux")]
        safe fn prctl(option: c_int, arg: std::ffi::c_ulong, ...) -> c_int;
    }

    /// Aborts with no core dump left: core size limit 0, and on Linux not dumpable, which also stops a core
    /// handler such as systemd-coredump.
    pub fn abort_without_core() -> ! {
        let none = Rlimit { current: 0, max: 0 };
        #[expect(unsafe_code, reason = "a POSIX call std does not wrap")]
        // SAFETY: `none` is a valid rlimit that outlives the call.
        unsafe {
            setrlimit(RLIMIT_CORE, &raw const none);
        }
        #[cfg(target_os = "linux")]
        prctl(PR_SET_DUMPABLE, 0);
        std::process::abort()
    }

    /// Ends this process by `SIGKILL`, which leaves no core dump.
    pub fn kill_self() -> ! {
        let pid = i32::try_from(std::process::id()).expect("a pid fits an i32");
        kill(pid, SIGKILL);
        unreachable!("SIGKILL cannot be caught")
    }

    /// Calls `ready`, then waits until a signal ends this process.
    pub fn wait_until_closed(ready: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        ready()?;
        loop {
            std::thread::park();
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::io::{self, IsTerminal as _};
    use std::os::windows::process::CommandExt as _;
    use std::path::PathBuf;
    use std::process::{Command, ExitCode};
    use std::time::{Duration, Instant};

    /// Set to a file's path, the binary is a helper that owns a console: it starts itself as the launcher on that
    /// console, waits for the file, sends Ctrl+Break to the launcher's group and exits with the launcher's code.
    /// A test starts it with a console of its own, as CI runs tests without one.
    pub const CTRL_BREAK_ENV: &str = "VE_LAUNCH_FIXTURE_CTRL_BREAK";
    /// How long the helper waits for the file.
    const READY_WAIT_MAX: Duration = Duration::from_secs(60);
    /// The standard handles a launcher is started with, which a test's `Command` cannot give it. A test sets
    /// `console` or `dead`: the binary is then a helper that starts itself as such a launcher (`in-console`,
    /// `in-dead`) and exits with its code, or ends it after [`LAUNCHER_WAIT_MAX`], as a launcher whose release did
    /// not start waits in a message box.
    pub const STDIO_ENV: &str = "VE_LAUNCH_FIXTURE_STDIO";
    /// How long the helper of [`STDIO_ENV`] lets the launcher run.
    const LAUNCHER_WAIT_MAX: Duration = Duration::from_secs(30);
    /// `CREATE_NO_WINDOW`: a console of its own, without a window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    /// `STD_INPUT_HANDLE`, `STD_OUTPUT_HANDLE`, `STD_ERROR_HANDLE`.
    const STD_HANDLES: [u32; 3] = [0xFFFF_FFF6, 0xFFFF_FFF5, 0xFFFF_FFF4];
    /// A handle's number far above those a small process gets: it names nothing.
    const DEAD_HANDLE: usize = 0x7FFF_FFFC;
    /// `CREATE_NEW_PROCESS_GROUP`: the launcher's group gets the Ctrl+Break, the helper does not.
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    /// `CTRL_BREAK_EVENT`.
    const CTRL_BREAK_EVENT: u32 = 1;

    // SAFETY: as declared in the Windows SDK.
    #[expect(unsafe_code, reason = "Windows calls std does not wrap")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        safe fn GetStdHandle(which: u32) -> *mut c_void;
        safe fn SetStdHandle(which: u32, handle: *mut c_void) -> i32;
    }

    /// The step `case` of [`STDIO_ENV`]: the helper's exit code, or `None` in the launcher, its handles set up.
    pub fn stdio_helper(case: &str) -> io::Result<Option<ExitCode>> {
        match case {
            // As from the Start menu: Windows opens a console for the launcher alone, and its handles on it.
            "console" => run_launcher("in-console", CREATE_NO_WINDOW).map(Some),
            // The console, if any, is shared with the helper: the launcher keeps it, and its handles.
            "dead" => run_launcher("in-dead", 0).map(Some),
            "in-console" if io::stdout().is_terminal() => Ok(None),
            "in-console" => Err(io::Error::other("the launcher's stdout is no console")),
            "in-dead" => {
                for which in STD_HANDLES {
                    SetStdHandle(which, std::ptr::without_provenance_mut(DEAD_HANDLE));
                }
                Ok(None)
            }
            other => Err(io::Error::other(format!("unknown {STDIO_ENV} {other:?}"))),
        }
    }

    /// Starts this binary as the launcher `case` with this process's arguments, `flags` and no standard handles
    /// passed, and waits for it to end.
    fn run_launcher(case: &str, flags: u32) -> io::Result<ExitCode> {
        let own = STD_HANDLES.map(|which| GetStdHandle(which));
        // std passes on the handles this process has: with none, Windows gives the launcher those of its console.
        for which in STD_HANDLES {
            SetStdHandle(which, std::ptr::null_mut());
        }
        let launcher = Command::new(std::env::current_exe()?)
            .args(std::env::args_os().skip(1))
            .env(STDIO_ENV, case)
            .creation_flags(flags)
            .spawn();
        for (which, handle) in STD_HANDLES.into_iter().zip(own) {
            SetStdHandle(which, handle);
        }
        let mut launcher = launcher?;
        let start = Instant::now();
        loop {
            if let Some(status) = launcher.try_wait()? {
                let code = status.code().and_then(|c| u8::try_from(c).ok());
                return Ok(ExitCode::from(code.unwrap_or(1)));
            }
            if start.elapsed() > LAUNCHER_WAIT_MAX {
                launcher.kill()?;
                return Err(io::Error::other("the launcher did not end"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The helper of [`CTRL_BREAK_ENV`], waiting for `ready`.
    pub fn ctrl_break_helper(ready: PathBuf) -> io::Result<ExitCode> {
        let mut launcher = Command::new(std::env::current_exe()?)
            .args(std::env::args_os().skip(1))
            .env_remove(CTRL_BREAK_ENV)
            .creation_flags(CREATE_NEW_PROCESS_GROUP)
            .spawn()?;
        let start = Instant::now();
        while !ready.exists() {
            if start.elapsed() > READY_WAIT_MAX || launcher.try_wait()?.is_some() {
                // The launcher stops with the helper's console, or has already ended.
                let _ = launcher.kill();
                return Err(io::Error::other(format!("no {}", ready.display())));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, launcher.id()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let code = launcher.wait()?.code().unwrap_or(1);
        Ok(ExitCode::from(u8::try_from(code).unwrap_or(1)))
    }

    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const SW_SHOWMINNOACTIVE: i32 = 7;

    type WndProc = unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize;

    #[repr(C)]
    struct WndClassW {
        style: u32,
        proc: Option<WndProc>,
        cls_extra: i32,
        wnd_extra: i32,
        instance: *mut c_void,
        icon: *mut c_void,
        cursor: *mut c_void,
        background: *mut c_void,
        menu_name: *const u16,
        class_name: *const u16,
    }

    #[repr(C)]
    struct Msg {
        window: *mut c_void,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: [i32; 2],
        private: u32,
    }

    // SAFETY: as declared in the Windows SDK.
    #[expect(unsafe_code, reason = "Windows calls std does not wrap")]
    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: *mut c_void,
            menu: *mut c_void,
            instance: *mut c_void,
            param: *mut c_void,
        ) -> *mut c_void;
        fn ShowWindow(window: *mut c_void, cmd: i32) -> i32;
        fn GetMessageW(msg: *mut Msg, window: *mut c_void, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn DefWindowProcW(window: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn DestroyWindow(window: *mut c_void) -> i32;
        safe fn PostQuitMessage(code: i32);
    }

    // SAFETY: as declared in the Windows SDK.
    #[expect(unsafe_code, reason = "a Windows call std does not wrap")]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// Aborts: Rust's abort on Windows is a fast fail, exit code `0xC0000409`, with no dump of ours.
    pub fn abort_without_core() -> ! {
        std::process::abort()
    }

    /// Ends this process as `taskkill /F` does: exit code 1.
    pub fn kill_self() -> ! {
        let pid = std::process::id().to_string();
        let _ran = Command::new("taskkill").args(["/F", "/PID", &pid]).status();
        loop {
            std::thread::park();
        }
    }

    #[expect(unsafe_code, reason = "a window procedure Windows calls")]
    unsafe extern "system" fn proc(
        window: *mut c_void,
        msg: u32,
        wparam: usize,
        lparam: isize,
    ) -> isize {
        match msg {
            WM_CLOSE => {
                // SAFETY: `window` is the live window this procedure serves.
                unsafe { DestroyWindow(window) };
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            // SAFETY: the arguments as Windows passed them.
            _ => unsafe { DefWindowProcW(window, msg, wparam, lparam) },
        }
    }

    /// Shows a minimized window, calls `ready`, and runs the window's message loop until `WM_CLOSE` closes it.
    pub fn wait_until_closed(ready: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        let class_name = wide("ve_launch_fixture");
        let title = wide("ve_launch fixture");
        #[expect(unsafe_code, reason = "Windows calls std does not wrap")]
        // SAFETY: every pointer passed is valid for its call: the strings are NUL-terminated and outlive the
        // window, `class` and `msg` are initialized structs.
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WndClassW {
                style: 0,
                proc: Some(proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: std::ptr::null_mut(),
                cursor: std::ptr::null_mut(),
                background: std::ptr::null_mut(),
                menu_name: std::ptr::null(),
                class_name: class_name.as_ptr(),
            };
            if RegisterClassW(&raw const class) == 0 {
                return Err(io::Error::last_os_error());
            }
            let window = CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                200,
                100,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null_mut(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error());
            }
            ShowWindow(window, SW_SHOWMINNOACTIVE);
            ready()?;
            let mut msg = Msg {
                window: std::ptr::null_mut(),
                message: 0,
                wparam: 0,
                lparam: 0,
                time: 0,
                pt: [0, 0],
                private: 0,
            };
            while GetMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&raw const msg);
                DispatchMessageW(&raw const msg);
            }
        }
        Ok(())
    }
}
