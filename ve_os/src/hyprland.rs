//! The places of the process's windows and whether they are shown, from Hyprland over its IPC sockets (no `hyprctl` process).
//!
//! A thread listens on the event socket (`.socket2.sock`) and, whenever anything happens on the desktop,
//! asks the request socket (`.socket.sock`) for `j/clients` (the windows by pid: title, `at`, `size`, monitor,
//! workspace, focus) and `j/monitors` (each monitor's position, size, scale, rotation, name, active workspaces
//! and power). The UI thread only reads the last answer. Hyprland sends no event while a floating window is
//! dragged, so while one of them floats the thread also asks a few times per second.
//!
//! Hyprland is the one source on Wayland that knows for sure whether a window's workspace is shown:
//! [`Window::shown`] feeds [`crate::presence`] (OS-5), the place feeds `ve_backdrop`'s glass. One listener serves
//! both: [`Hyprland`] is a cheap handle, and with the feature `egui` [`for_context`] keeps one per egui context.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::Value;

/// Ask again this often even without an event (a missed one, an animation that ended).
const REFRESH: Duration = Duration::from_secs(1);
/// Ask this often while a window floats: dragging it sends no event.
const REFRESH_FLOATING: Duration = Duration::from_millis(50);
/// After an event, wait this long for the burst to end before asking.
const SETTLE: Duration = Duration::from_millis(15);
/// A request that takes longer than this is given up.
const REQUEST_TIMEOUT: Duration = Duration::from_millis(500);
/// The longest answer read (`j/clients` with every window); a longer one fails the request.
const ANSWER_BYTES_MAX: u64 = 8 << 20;
/// The most kept of one event line; only its end matters, so a longer one is dropped in pieces.
const EVENT_LINE_BYTES_MAX: u64 = 64 << 10;

/// Where Hyprland shows one window of the process.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// Hyprland's name for it, the same for as long as it is open.
    pub address: String,
    /// Its title. egui knows the title of its own window too, so this tells which of several is which.
    pub title: String,
    /// Its top-left corner relative to its monitor's, in Hyprland's logical pixels.
    pub at: [f32; 2],
    /// Its size, in the same unit.
    pub size: [f32; 2],
    /// Its monitor's size, in the same unit; a quarter turn swaps the sides.
    pub monitor: [f32; 2],
    /// Name of the monitor (`DP-1`, `eDP-1`).
    pub output: Option<String>,
    /// It floats: dragging it sends no event.
    pub floating: bool,
    /// Its workspace is the one shown on its monitor (or the special workspace open there), the monitor is
    /// powered and the window is not a hidden tab of a group.
    pub shown: bool,
    /// It is shown and has the keyboard focus.
    pub focused: bool,
}

/// What the windows of a process are together: shown while any of them is, focused while any is. `None`: none known.
fn desktop_of(windows: &[Window]) -> Option<crate::presence::DesktopFacts> {
    (!windows.is_empty()).then(|| crate::presence::DesktopFacts {
        shown: windows.iter().any(|w| w.shown),
        focused: windows.iter().any(|w| w.focused),
    })
}

/// What runs on the listener thread when the app comes back into view.
type OnShown = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Shared {
    windows: Mutex<Arc<[Window]>>,
    on_shown: Mutex<Option<OnShown>>,
    stop: AtomicBool,
}

impl Shared {
    fn get(&self) -> Arc<[Window]> {
        // Each change is one assignment, so a poisoned list is still whole.
        let windows = self.windows.lock();
        Arc::clone(&windows.unwrap_or_else(PoisonError::into_inner))
    }

    /// Store a new answer; returns whether it differs from the last one. Runs the [`Hyprland::on_shown`] hook
    /// when windows were known and none was shown, and one is shown now.
    fn set(&self, windows: Vec<Window>) -> bool {
        let shown_again = {
            let current = self.windows.lock();
            let mut current = current.unwrap_or_else(PoisonError::into_inner);
            if **current == *windows {
                return false;
            }
            let was_hidden = desktop_of(&current).is_some_and(|d| !d.shown);
            let is_shown = desktop_of(&windows).is_some_and(|d| d.shown);
            *current = windows.into();
            was_hidden && is_shown
        };
        if shown_again {
            let hook = self.on_shown.lock().ok().and_then(|h| h.clone());
            if let Some(hook) = hook {
                hook();
            }
        }
        true
    }
}

/// Stops the listener thread and joins it when the last handle goes.
struct Owner {
    shared: Arc<Shared>,
    /// The event socket the thread reads: shut down, it ends the thread's wait at once.
    events: UnixStream,
    thread: Option<JoinHandle<()>>,
    /// The context the thread wakes, for [`for_context`].
    #[cfg(feature = "egui")]
    repaint: Option<ve_basics::RepaintOwner>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // It fails when Hyprland is gone; then the thread has ended or is about to.
        let shut = self.events.shutdown(std::net::Shutdown::Both);
        if let Some(thread) = self.thread.take()
            && (shut.is_ok() || thread.is_finished())
            && thread.thread().id() != std::thread::current().id()
        {
            // At most a request's timeout away; a panic of the thread was printed where it happened.
            drop(thread.join());
        }
    }
}

/// The process's windows on a Hyprland desktop, kept up to date by a listener thread. Clones share the thread;
/// dropping the last one stops and joins it.
#[derive(Clone)]
pub struct Hyprland {
    owner: Arc<Owner>,
}

impl Hyprland {
    /// Connect to the Hyprland this process runs under (`HYPRLAND_INSTANCE_SIGNATURE`,
    /// `XDG_RUNTIME_DIR`). `wake` is called from the listener thread whenever a window's place changed
    /// (a `ve_basics::Repainter`, never an egui context: BAS-20). `None` when this is not Hyprland or its sockets do not answer.
    pub fn connect(wake: impl Fn() + Send + 'static) -> Option<Self> {
        let [request, events] = sockets()?;
        Self::with_sockets(request, &events, std::process::id(), wake)
    }

    /// Like [`Hyprland::connect`] with the request socket, the event socket and the windows' process id
    /// given (tests, the windows of another process).
    pub fn with_sockets(
        request: PathBuf,
        events: &Path,
        pid: u32,
        wake: impl Fn() + Send + 'static,
    ) -> Option<Self> {
        let owner = Self::listener(request, events, pid, wake)?;
        Some(Self {
            owner: Arc::new(owner),
        })
    }

    /// The running listener, still without a context.
    fn listener(
        request: PathBuf,
        events: &Path,
        pid: u32,
        wake: impl Fn() + Send + 'static,
    ) -> Option<Owner> {
        let events = UnixStream::connect(events).ok()?;
        let read = events.try_clone().ok()?;
        let shared = Arc::new(Shared::default());
        let thread_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name("ve_os hyprland".to_owned())
            .spawn(move || listen(&thread_shared, &request, read, pid, &wake))
            .ok()?;
        Some(Owner {
            shared,
            events,
            thread: Some(thread),
            #[cfg(feature = "egui")]
            repaint: None,
        })
    }
}

/// The request and the event socket of the Hyprland this process runs under.
fn sockets() -> Option<[PathBuf; 2]> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?)
        .join("hypr")
        .join(signature);
    Some([dir.join(".socket.sock"), dir.join(".socket2.sock")])
}

impl Hyprland {
    /// Every mapped window of the process as last answered: focused last first, the hidden tabs of groups at the
    /// end. Empty while they are not known (none found, Hyprland gone).
    pub fn windows(&self) -> Arc<[Window]> {
        self.owner.shared.get()
    }

    /// The first of [`Hyprland::windows`]: with several windows the one focused last, not the caller's own.
    pub fn window(&self) -> Option<Window> {
        self.windows().first().cloned()
    }

    /// Run `hook` on the listener thread each time a window comes back into view after none was shown, before the
    /// wake: work that should not wait for the first frame starts there (a prefetch of swapped memory). It
    /// replaces the hook set before; clones share it.
    pub fn on_shown(&self, hook: impl Fn() + Send + Sync + 'static) {
        if let Ok(mut slot) = self.owner.shared.on_shown.lock() {
            *slot = Some(Arc::new(hook));
        }
    }

    /// Whether any window of the process is shown, and any focused, as last answered: for every frame.
    pub fn desktop(&self) -> Option<crate::presence::DesktopFacts> {
        desktop_of(&self.windows())
    }
}

/// The listener of the egui context `ctx`, connected on the first call ([`Hyprland::connect`], waking `ctx`
/// on every change); `None`, also on every later call, when this is not Hyprland. Everything that asks
/// Hyprland in one app (presence, `ve_backdrop`'s glass) shares its thread, which ends with the last handle: the
/// context keeps none. Drop the handles on the UI thread, before or with the app.
#[cfg(feature = "egui")]
pub fn for_context(ctx: &egui::Context) -> Option<Hyprland> {
    for_context_on(ctx, sockets)
}

/// What a context knows of its listener.
#[cfg(feature = "egui")]
#[derive(Clone)]
enum Known {
    /// This is not Hyprland.
    Absent,
    /// The listener, while someone holds a handle.
    Listener(std::sync::Weak<Owner>),
}

/// [`for_context`] on the request and event socket `sockets` gives.
#[cfg(feature = "egui")]
fn for_context_on(
    ctx: &egui::Context,
    sockets: impl FnOnce() -> Option<[PathBuf; 2]>,
) -> Option<Hyprland> {
    let id = egui::Id::new("ve_os::hyprland");
    match ctx.data(|d| d.get_temp::<Known>(id)) {
        Some(Known::Absent) => return None,
        Some(Known::Listener(owner)) => {
            if let Some(owner) = owner.upgrade() {
                return Some(Hyprland { owner });
            }
        }
        None => {}
    }
    let repaint = ve_basics::RepaintOwner::new(ctx);
    let repainter = repaint.repainter();
    let owner = sockets()
        .and_then(|[request, events]| {
            Hyprland::listener(request, &events, std::process::id(), move || {
                repainter.repaint();
            })
        })
        .map(|mut owner| {
            owner.repaint = Some(repaint);
            Arc::new(owner)
        });
    let known = owner
        .as_ref()
        .map_or(Known::Absent, |o| Known::Listener(Arc::downgrade(o)));
    ctx.data_mut(|d| d.insert_temp(id, known));
    owner.map(|owner| Hyprland { owner })
}

/// One request on Hyprland's request socket: a connection per command, the answer is everything sent back.
fn request(socket: &Path, command: &str) -> std::io::Result<String> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(REQUEST_TIMEOUT))?;
    stream.set_write_timeout(Some(REQUEST_TIMEOUT))?;
    stream.write_all(command.as_bytes())?;
    read_answer(stream, ANSWER_BYTES_MAX)
}

/// Everything `reader` sends, at most `max_bytes`; more is an error.
fn read_answer(reader: impl Read, max_bytes: u64) -> std::io::Result<String> {
    let mut answer = String::new();
    reader.take(max_bytes + 1).read_to_string(&mut answer)?;
    if answer.len() as u64 > max_bytes {
        return Err(std::io::Error::new(
            ErrorKind::InvalidData,
            format!("Hyprland's answer is longer than {max_bytes} bytes"),
        ));
    }
    Ok(answer)
}

/// Read up to the end of one event line into `line`, at most `max_bytes` of it; a complete line, or one that
/// long, is dropped from `line` once read.
fn read_event(
    reader: &mut impl BufRead,
    line: &mut Vec<u8>,
    max_bytes: u64,
) -> std::io::Result<usize> {
    let room = max_bytes.saturating_sub(line.len() as u64).max(1);
    let read = reader.take(room).read_until(b'\n', line)?;
    if line.ends_with(b"\n") || line.len() as u64 >= max_bytes {
        line.clear();
    }
    Ok(read)
}

fn query(socket: &Path, pid: u32) -> Vec<Window> {
    let answers =
        request(socket, "j/clients").and_then(|c| Ok((c, request(socket, "j/monitors")?)));
    answers.map_or_else(|_| Vec::new(), |(c, m)| windows_from(&c, &m, pid))
}

/// The listener thread: ask, wait for an event (or the refresh time), ask again; ends when the provider is
/// dropped or Hyprland goes away.
fn listen(shared: &Shared, request_socket: &Path, events: UnixStream, pid: u32, wake: &dyn Fn()) {
    let mut reader = BufReader::new(events);
    let mut line = Vec::new();
    loop {
        let answer = query(request_socket, pid);
        let floating = answer.iter().any(|w| w.floating);
        if shared.set(answer) {
            wake();
        }
        let wait = if floating { REFRESH_FLOATING } else { REFRESH };
        let alive = wait_for_event(&mut reader, &mut line, wait)
            // Let the rest of a burst of events arrive, then ask once.
            && wait_for_quiet(&mut reader, &mut line);
        if !alive || shared.stop.load(Ordering::Relaxed) {
            break;
        }
    }
    if shared.set(Vec::new()) {
        wake();
    }
}

/// Read up to one event line or until `timeout`. `false` when the socket is closed or broken.
fn wait_for_event(
    reader: &mut BufReader<UnixStream>,
    line: &mut Vec<u8>,
    timeout: Duration,
) -> bool {
    if reader.get_ref().set_read_timeout(Some(timeout)).is_err() {
        return false;
    }
    // What the event says does not matter: anything may have moved a window.
    match read_event(reader, line, EVENT_LINE_BYTES_MAX) {
        Ok(0) => false,
        Ok(_) => true,
        // A timeout keeps what was read of a half-arrived line in `line`.
        Err(e) => matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
    }
}

/// Swallow events until none arrives for [`SETTLE`]. `false` when the socket is closed or broken.
fn wait_for_quiet(reader: &mut BufReader<UnixStream>, line: &mut Vec<u8>) -> bool {
    if reader.get_ref().set_read_timeout(Some(SETTLE)).is_err() {
        return false;
    }
    loop {
        match read_event(reader, line, EVENT_LINE_BYTES_MAX) {
            Ok(0) => return false,
            Ok(_) => {}
            Err(e) => return matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
        }
    }
}

fn number(value: &Value, key: &str) -> Option<f32> {
    value.get(key)?.as_f64().map(|v| v as f32)
}

fn pair(value: &Value, key: &str) -> Option<[f32; 2]> {
    let pair = value.get(key)?.as_array()?;
    Some([
        pair.first()?.as_f64()? as f32,
        pair.get(1)?.as_f64()? as f32,
    ])
}

fn workspace_id(value: &Value, key: &str) -> Option<i64> {
    value.get(key)?.get("id")?.as_i64()
}

fn flag(value: &Value, key: &str) -> Option<bool> {
    value.get(key).and_then(Value::as_bool)
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The mapped windows of process `pid` from the answers to `j/clients` and `j/monitors`: focused last first, the
/// hidden tabs of groups at the end. Empty when an answer makes no sense.
pub(crate) fn windows_from(clients: &str, monitors: &str, pid: u32) -> Vec<Window> {
    let parse = |answer: &str| match serde_json::from_str(answer) {
        Ok(Value::Array(list)) => list,
        _ => Vec::new(),
    };
    let (clients, monitors) = (parse(clients), parse(monitors));
    let mut ours: Vec<&Value> = clients
        .iter()
        .filter(|c| c.get("pid").and_then(Value::as_u64) == Some(u64::from(pid)))
        .filter(|c| flag(c, "mapped") != Some(false))
        .collect();
    ours.sort_by_key(|c| {
        let focus = c.get("focusHistoryID").and_then(Value::as_i64);
        (flag(c, "hidden") == Some(true), focus.unwrap_or(i64::MAX))
    });
    ours.iter()
        .filter_map(|client| window_of(client, &monitors))
        .collect()
}

/// The window `client` tells of, on its monitor among `monitors`.
fn window_of(client: &Value, monitors: &[Value]) -> Option<Window> {
    let at = pair(client, "at")?;
    let size = pair(client, "size")?;
    let monitor_id = client.get("monitor")?.as_i64()?;
    let monitor = monitors
        .iter()
        .find(|m| m.get("id").and_then(Value::as_i64) == Some(monitor_id))?;
    let origin = [number(monitor, "x")?, number(monitor, "y")?];
    let scale = number(monitor, "scale").filter(|s| *s > 0.0).unwrap_or(1.0);
    let mut logical = [
        number(monitor, "width")? / scale,
        number(monitor, "height")? / scale,
    ];
    // Transforms 1, 3, 5 and 7 are the quarter turns: width and height swap.
    if monitor
        .get("transform")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        % 2
        == 1
    {
        logical = [logical[1], logical[0]];
    }
    if size[0] <= 0.0 || size[1] <= 0.0 || logical[0] <= 0.0 || logical[1] <= 0.0 {
        return None;
    }
    let workspace = workspace_id(client, "workspace");
    let on_monitor = workspace.is_some()
        && (workspace == workspace_id(monitor, "activeWorkspace")
            || workspace == workspace_id(monitor, "specialWorkspace"));
    let shown = on_monitor
        && flag(client, "hidden") != Some(true)
        && flag(monitor, "dpmsStatus") != Some(false)
        && flag(monitor, "disabled") != Some(true);
    let focused = shown && client.get("focusHistoryID").and_then(Value::as_i64) == Some(0);
    Some(Window {
        address: text(client, "address").unwrap_or_default(),
        title: text(client, "title").unwrap_or_default(),
        at: [at[0] - origin[0], at[1] - origin[1]],
        size,
        monitor: logical,
        output: text(monitor, "name"),
        floating: flag(client, "floating") == Some(true),
        shown,
        focused,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::AtomicI32;
    use std::time::Instant;

    const MONITORS: &str = r#"[
        {"id": 0, "name": "eDP-1", "width": 2560, "height": 1600, "x": 0, "y": 0, "scale": 2.0, "transform": 0,
         "activeWorkspace": {"id": 1}, "specialWorkspace": {"id": 0}, "dpmsStatus": true},
        {"id": 1, "name": "DP-1", "width": 1920, "height": 1080, "x": 1280, "y": 0, "scale": 1.0, "transform": 1,
         "activeWorkspace": {"id": 2}, "specialWorkspace": {"id": 0}, "dpmsStatus": true}
    ]"#;

    /// One monitor showing workspace `active` (and the special workspace `special`, 0 for none).
    fn monitor(active: i64, special: i64, dpms: bool) -> String {
        format!(
            r#"[{{"id": 0, "name": "eDP-1", "width": 1920, "height": 1080, "x": 0, "y": 0, "scale": 1.0,
              "activeWorkspace": {{"id": {active}}}, "specialWorkspace": {{"id": {special}}},
              "dpmsStatus": {dpms}}}]"#
        )
    }

    /// Our window on workspace `workspace` of monitor 0.
    fn ours(workspace: i64, hidden: bool, focus: i64) -> String {
        format!(
            r#"[{{"pid": 42, "at": [10, 10], "size": [400, 300], "monitor": 0, "mapped": true,
              "hidden": {hidden}, "floating": false, "focusHistoryID": {focus},
              "workspace": {{"id": {workspace}}}}}]"#
        )
    }

    fn clients(x: i32, floating: bool) -> String {
        format!(
            r#"[
            {{"pid": 7, "at": [0, 0], "size": [10, 10], "monitor": 0, "mapped": true, "hidden": false,
              "floating": false, "focusHistoryID": 0}},
            {{"pid": 42, "at": [5, 5], "size": [50, 50], "monitor": 0, "mapped": true, "hidden": true,
              "floating": false, "focusHistoryID": 0}},
            {{"pid": 42, "at": [900, 40], "size": [300, 200], "monitor": 0, "mapped": true, "hidden": false,
              "floating": false, "focusHistoryID": 5, "workspace": {{"id": 1}}}},
            {{"pid": 42, "at": [{x}, 123], "size": [640, 400], "monitor": 0, "mapped": true, "hidden": false,
              "floating": {floating}, "focusHistoryID": 1, "workspace": {{"id": 1}}}}
            ]"#
        )
    }

    fn window_from(clients: &str, monitors: &str, pid: u32) -> Option<Window> {
        windows_from(clients, monitors, pid).into_iter().next()
    }

    /// Two windows of process 42, each on its workspace; the child had the focus last.
    fn main_and_child(main_workspace: i64, child_workspace: i64) -> String {
        format!(
            r#"[
            {{"address": "0xa", "title": "App", "pid": 42, "at": [0, 0], "size": [800, 600], "monitor": 0,
              "mapped": true, "hidden": false, "floating": false, "focusHistoryID": 1,
              "workspace": {{"id": {main_workspace}}}}},
            {{"address": "0xb", "title": "App · Window 2", "pid": 42, "at": [900, 40], "size": [300, 200],
              "monitor": 0, "mapped": true, "hidden": false, "floating": true, "focusHistoryID": 0,
              "workspace": {{"id": {child_workspace}}}}}
            ]"#
        )
    }

    #[test]
    fn every_window_of_the_process_is_listed_focused_last_first() {
        let list = windows_from(&main_and_child(1, 1), &monitor(1, 0, true), 42);
        let names: Vec<_> = list.iter().map(|w| (&*w.address, &*w.title)).collect();
        assert_eq!(names, [("0xb", "App · Window 2"), ("0xa", "App")]);
        assert_eq!(list[0].at, [900.0, 40.0]);
        assert_eq!(list[1].at, [0.0, 0.0]);

        let places: Vec<_> = windows_from(&clients(200, false), MONITORS, 42)
            .iter()
            .map(|w| w.at[0])
            .collect();
        assert_eq!(places, [200.0, 900.0, 5.0], "the hidden tab comes last");
    }

    /// OS-5: the app is shown while any of its windows is, whichever had the focus last.
    #[test]
    fn the_app_is_shown_while_any_window_is() {
        let desktop = |clients: &str, active| {
            let d = desktop_of(&windows_from(clients, &monitor(active, 0, true), 42));
            d.map(|d| (d.shown, d.focused))
        };
        assert_eq!(
            desktop(&main_and_child(1, 2), 1),
            Some((true, false)),
            "the child focused last is hidden, the main window is not"
        );
        assert_eq!(
            desktop(&main_and_child(1, 2), 2),
            Some((true, true)),
            "the main window is hidden, the child is not"
        );
        assert_eq!(desktop(&main_and_child(1, 2), 3), Some((false, false)));
        assert_eq!(desktop("[]", 1), None, "no window: unknown, not hidden");
    }

    /// OS-5: a second window shown beside one in view is no return.
    #[test]
    fn the_hook_runs_when_the_first_window_comes_back() {
        let shared = Shared::default();
        let runs = Arc::new(AtomicI32::new(0));
        let count = Arc::clone(&runs);
        let hook: OnShown = Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        *shared.on_shown.lock().expect("free") = Some(hook);
        for (active, main, child, expected) in [
            (3, 1, 2, 0),
            (1, 1, 2, 1),
            (1, 1, 1, 1),
            (1, 2, 1, 1),
            (3, 2, 1, 1),
            (1, 2, 1, 2),
        ] {
            let list = windows_from(&main_and_child(main, child), &monitor(active, 0, true), 42);
            assert!(shared.set(list), "each step changes something");
            assert_eq!(
                runs.load(Ordering::Relaxed),
                expected,
                "workspace {active} shown, windows on {main} and {child}"
            );
        }
    }

    #[test]
    fn our_window_on_its_monitor() {
        let w = window_from(&clients(200, false), MONITORS, 42).expect("found");
        assert_eq!(w.at, [200.0, 123.0]);
        assert_eq!(w.size, [640.0, 400.0]);
        assert_eq!(w.monitor, [1280.0, 800.0], "physical size over the scale");
        assert_eq!(w.output.as_deref(), Some("eDP-1"));
        assert!(!w.floating);
        assert!(w.shown, "on the monitor's active workspace");
        assert!(!w.focused, "another window was focused after it");
        assert!(
            window_from(&clients(200, true), MONITORS, 42)
                .expect("found")
                .floating
        );
    }

    #[test]
    fn a_second_rotated_monitor() {
        let clients = r#"[{"pid": 42, "at": [1380, 60], "size": [400, 300], "monitor": 1}]"#;
        let w = window_from(clients, MONITORS, 42).expect("found");
        assert_eq!(w.at, [100.0, 60.0], "relative to the monitor");
        assert_eq!(
            w.monitor,
            [1080.0, 1920.0],
            "a quarter turn swaps the sides"
        );
        assert_eq!(w.output.as_deref(), Some("DP-1"));
    }

    /// OS-5: shown only on the monitor's active or open special workspace, on a powered monitor, as the
    /// group's shown tab; focused only while shown.
    #[test]
    fn shown_follows_the_workspace_power_and_group() {
        let at = |clients: &str, monitors: &str| {
            let w = window_from(clients, monitors, 42).expect("found");
            (w.shown, w.focused)
        };
        assert_eq!(at(&ours(3, false, 0), &monitor(3, 0, true)), (true, true));
        assert_eq!(
            at(&ours(3, false, 0), &monitor(2, 0, true)),
            (false, false),
            "another workspace shown: not focused either, whatever the history says"
        );
        assert_eq!(
            at(&ours(-98, false, 0), &monitor(2, -98, true)),
            (true, true),
            "the special workspace open over the active one"
        );
        assert_eq!(
            at(&ours(3, false, 0), &monitor(3, 0, false)),
            (false, false),
            "screen off"
        );
        assert_eq!(
            at(&ours(3, true, 0), &monitor(3, 0, true)),
            (false, false),
            "a hidden tab"
        );
        assert_eq!(at(&ours(3, false, 2), &monitor(3, 0, true)), (true, false));
        let no_workspace = r#"[{"pid": 42, "at": [0, 0], "size": [9, 9], "monitor": 0}]"#;
        assert_eq!(at(no_workspace, &monitor(3, 0, true)), (false, false));
    }

    #[test]
    fn nonsense_is_no_answer() {
        assert!(window_from("", MONITORS, 42).is_none());
        assert!(window_from("{}", "[]", 42).is_none());
        assert!(window_from(&clients(0, false), "[]", 42).is_none());
        assert!(window_from(&clients(0, false), MONITORS, 43).is_none());
        let empty = r#"[{"pid": 42, "at": [0, 0], "size": [0, 0], "monitor": 0}]"#;
        assert!(window_from(empty, MONITORS, 42).is_none());
    }

    fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "timed out: {what}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A fake Hyprland: a request socket that answers `j/clients` and `j/monitors`, an event socket the
    /// test writes events to. The provider follows an event, and forgets the place when Hyprland goes away.
    #[test]
    fn a_long_answer_fails_the_request() {
        assert_eq!(read_answer(&b"[1,2]"[..], 5).expect("fits"), "[1,2]");
        let e = read_answer(&b"[1,2,3]"[..], 5).expect_err("too long");
        assert_eq!(e.kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn an_event_line_without_end_is_kept_short() {
        let endless = vec![b'x'; 1000];
        let mut reader = std::io::BufReader::with_capacity(64, &endless[..]);
        let mut line = Vec::new();
        let mut longest = 0;
        while read_event(&mut reader, &mut line, 100).expect("reads") > 0 {
            longest = longest.max(line.len());
        }
        assert!(longest < 100, "{longest}");
        let mut reader = &b"workspacev2>>2,2\nactivewindow>>a"[..];
        read_event(&mut reader, &mut line, 100).expect("reads");
        assert!(line.is_empty(), "a complete line is dropped");
        read_event(&mut reader, &mut line, 100).expect("reads");
        assert_eq!(line, b"activewindow>>a", "half a line waits for its end");
    }

    #[test]
    fn follows_events_from_a_fake_hyprland() {
        let dir = std::env::temp_dir().join(format!("ve_os_hypr_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let request_path = dir.join(".socket.sock");
        let events_path = dir.join(".socket2.sock");
        let _ = std::fs::remove_file(&request_path);
        let _ = std::fs::remove_file(&events_path);

        let x = Arc::new(AtomicI32::new(200));
        let active = Arc::new(AtomicI32::new(1));
        let requests = UnixListener::bind(&request_path).expect("request socket");
        let server_x = x.clone();
        let server_active = active.clone();
        std::thread::spawn(move || {
            for stream in requests.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut command = [0u8; 64];
                let n = stream.read(&mut command).unwrap_or(0);
                let answer = match &command[..n] {
                    b"j/clients" => clients(server_x.load(Ordering::Relaxed), false),
                    b"j/monitors" => MONITORS.replace(
                        r#""activeWorkspace": {"id": 1}"#,
                        &format!(
                            r#""activeWorkspace": {{"id": {}}}"#,
                            server_active.load(Ordering::Relaxed)
                        ),
                    ),
                    _ => "unknown request".to_owned(),
                };
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        let events = UnixListener::bind(&events_path).expect("event socket");

        let woken = Arc::new(AtomicI32::new(0));
        let wake_count = woken.clone();
        let provider = Hyprland::with_sockets(request_path, &events_path, 42, move || {
            wake_count.fetch_add(1, Ordering::Relaxed);
        })
        .expect("connects to the fake");
        let shown_again = Arc::new(AtomicI32::new(0));
        let shown_count = shown_again.clone();
        provider.on_shown(move || {
            shown_count.fetch_add(1, Ordering::Relaxed);
        });
        let (mut event_stream, _) = events.accept().expect("the provider listens");

        wait_until("the first answer", || provider.window().is_some());
        assert_eq!(provider.window().expect("placed").at, [200.0, 123.0]);
        assert_eq!(woken.load(Ordering::Relaxed), 1);

        x.store(520, Ordering::Relaxed);
        event_stream
            .write_all(b"activewindow>>kitty,term\nmovewindowv2>>abc,2,two\n")
            .expect("send events");
        wait_until("the move is seen", || {
            provider.window().is_some_and(|w| w.at[0] == 520.0)
        });
        assert_eq!(woken.load(Ordering::Relaxed), 2, "one wake for the burst");

        // OS-5: a workspace switch is seen within one event.
        active.store(2, Ordering::Relaxed);
        event_stream
            .write_all(b"workspacev2>>2,2\n")
            .expect("send the switch");
        wait_until("hidden after the switch", || {
            provider.window().is_some_and(|w| !w.shown)
        });
        assert_eq!(
            provider.desktop(),
            Some(crate::presence::DesktopFacts {
                shown: false,
                focused: false
            })
        );
        assert_eq!(woken.load(Ordering::Relaxed), 3, "one wake for the switch");
        active.store(1, Ordering::Relaxed);
        event_stream
            .write_all(b"workspacev2>>1,1\n")
            .expect("send the switch back");
        wait_until("shown after the switch back", || {
            provider.window().is_some_and(|w| w.shown)
        });
        assert_eq!(
            woken.load(Ordering::Relaxed),
            4,
            "one wake for the switch back"
        );
        assert_eq!(
            shown_again.load(Ordering::Relaxed),
            1,
            "the hook ran for the switch back alone, not for the first answer or a move"
        );

        drop(event_stream);
        wait_until("Hyprland gone: no place", || provider.window().is_none());

        drop(provider);
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// BAS-20: neither the listener nor the context's own memory of it keeps the context.
    #[cfg(feature = "egui")]
    #[test]
    fn the_listener_of_a_context_ends_with_its_last_handle() {
        let dir = std::env::temp_dir().join(format!("ve_os_hypr_ctx_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        // Nothing answers requests: the window stays unknown, the thread waits on the event socket.
        let sockets = [dir.join("requests"), dir.join("events")];
        let events = UnixListener::bind(&sockets[1]).expect("event socket");

        let ctx = egui::Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let first = for_context_on(&ctx, || Some(sockets.clone())).expect("connects");
        let second = for_context_on(&ctx, || panic!("connected already")).expect("known");
        assert!(Arc::ptr_eq(&first.owner, &second.owner));
        let (mut stream, _) = events.accept().expect("the listener connects");

        let state = Arc::downgrade(&first.owner.shared);
        drop((ctx, first));
        assert!(context.upgrade().is_some(), "the second handle wakes it");
        drop(second);
        assert!(context.upgrade().is_none());
        assert!(state.upgrade().is_none(), "the thread was joined");
        assert_eq!(stream.read(&mut [0]).expect("reads"), 0, "hung up");
        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    #[cfg(feature = "egui")]
    #[test]
    fn a_context_without_hyprland_is_asked_once() {
        let ctx = egui::Context::default();
        assert!(for_context_on(&ctx, || None).is_none());
        assert!(for_context_on(&ctx, || panic!("known to be absent")).is_none());
    }

    #[test]
    fn no_socket_no_provider() {
        let missing = std::env::temp_dir().join("ve_os_no_such_socket");
        assert!(Hyprland::with_sockets(missing.clone(), &missing, 1, || {}).is_none());
    }
}

#[cfg(test)]
mod real {
    use super::*;

    /// Against the Hyprland this runs under, for the window of process `VE_TEST_PID`:
    /// `VE_TEST_PID=$(hyprctl activewindow -j | jq .pid) cargo test -p ve_os real_hyprland -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a running Hyprland and VE_TEST_PID"]
    fn real_hyprland() {
        let pid = std::env::var("VE_TEST_PID")
            .ok()
            .and_then(|p| p.parse().ok())
            .expect("VE_TEST_PID names a process with a window");
        let dir = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR"))
            .join("hypr")
            .join(std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").expect("under Hyprland"));
        let provider = Hyprland::with_sockets(
            dir.join(".socket.sock"),
            &dir.join(".socket2.sock"),
            pid,
            || {},
        )
        .expect("Hyprland's sockets answer");
        let start = std::time::Instant::now();
        while provider.window().is_none() && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(10));
        }
        let window = provider.window().expect("the window is found");
        println!("{window:?} after {:?}", start.elapsed());
        assert!(window.monitor[0] > 0.0, "a monitor with a width");
        assert!(window.size[0] > 0.0, "a window with a width");
    }
}
