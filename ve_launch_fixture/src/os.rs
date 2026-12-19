//! The system calls the fake release's crash and wait modes need, which std does not wrap.

#[cfg(unix)]
pub use unix::{abort_without_core, kill_self, wait_until_closed};
#[cfg(windows)]
pub use windows::{abort_without_core, kill_self, wait_until_closed};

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
    use std::io;
    use std::process::Command;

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
