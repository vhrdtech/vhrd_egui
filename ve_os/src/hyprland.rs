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
//! both, for every egui context of the process ([`for_context`], feature `egui`). [`Hyprland`] is a cheap handle
//! that wakes its context only for a change of what was read through it, so a window that is dragged or changes its
//! title leaves the others alone (PLT-25).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
#[cfg(feature = "egui")]
use std::sync::Weak;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::presence::DesktopFacts;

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

impl Window {
    /// Whether the two are the same but for the title, which says nothing of the window's place.
    fn is_alike(&self, other: &Self) -> bool {
        self.is_placed_like(other)
            && self.address == other.address
            && self.floating == other.floating
            && self.focused == other.focused
    }

    /// Whether the two are at one place, in one size, on one monitor, both shown or both not.
    fn is_placed_like(&self, other: &Self) -> bool {
        self.at == other.at
            && self.size == other.size
            && self.monitor == other.monitor
            && self.output == other.output
            && self.shown == other.shown
    }
}

/// What Hyprland said last of the process's windows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Answer {
    /// Those it told the place of.
    windows: Arc<[Window]>,
    /// What all of them are together, `None` while that is not known.
    desktop: Option<DesktopFacts>,
}

impl Answer {
    /// `is_whole`: the process has no window besides `windows`. One that is missing may be shown, so without it
    /// they are together shown or unknown, never hidden.
    fn new(windows: Vec<Window>, is_whole: bool) -> Self {
        let desktop = DesktopFacts {
            shown: windows.iter().any(|w| w.shown),
            focused: windows.iter().any(|w| w.focused),
        };
        let is_known = desktop.shown || (is_whole && !windows.is_empty());
        Self {
            windows: windows.into(),
            desktop: is_known.then_some(desktop),
        }
    }
}

/// What runs on the listener thread: a wake, or the work for an app that comes back into view.
type Call = Arc<dyn Fn() + Send + Sync>;

/// Which window an [`OwnWindow`] looks for.
#[derive(Debug, Default)]
struct Search {
    title: Option<String>,
    /// Of the window found last.
    address: Option<String>,
}

impl Search {
    /// The window among `windows` (focused last first) with the title; of several the one focused last. A title
    /// Hyprland does not have yet leaves it at the window found before.
    fn find<'a>(&self, windows: &'a [Window]) -> Option<&'a Window> {
        let titled = match &self.title {
            Some(title) => windows.iter().find(|w| w.title == *title),
            // an integration that tells no title: the one focused last
            None => windows.first(),
        };
        let known = self.address.as_deref();
        titled.or_else(|| windows.iter().find(|w| Some(&*w.address) == known))
    }
}

/// Who holds a [`Hyprland`], and what it read: only a change of that wakes it.
struct Subscriber {
    wake: Call,
    on_shown: Option<Call>,
    reads_windows: bool,
    reads_desktop: bool,
    /// The windows its [`OwnWindow`]s look for, by their ids.
    searches: BTreeMap<u64, Search>,
}

impl Subscriber {
    /// Whether what it reads differs between the two answers.
    fn sees(&self, before: &Answer, after: &Answer) -> bool {
        let is_placed_alike =
            |search: &Search| match (search.find(&before.windows), search.find(&after.windows)) {
                (Some(a), Some(b)) => a.is_placed_like(b),
                (None, None) => true,
                _ => false,
            };
        let is_listed_alike = || {
            let (a, b) = (&before.windows, &after.windows);
            a.len() == b.len() && a.iter().zip(b.iter()).all(|(a, b)| a.is_alike(b))
        };
        (self.reads_desktop && before.desktop != after.desktop)
            || (self.reads_windows && !is_listed_alike())
            || !self.searches.values().all(is_placed_alike)
    }
}

#[derive(Default)]
struct State {
    answer: Answer,
    /// No window was shown when that was known last.
    was_hidden: bool,
    subscribers: BTreeMap<u64, Subscriber>,
    /// The id of the next subscriber or [`OwnWindow`].
    next_id: u64,
}

impl State {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

#[derive(Default)]
struct Shared {
    /// Never held while a wake or a hook runs.
    state: Mutex<State>,
    stop: AtomicBool,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        // Nothing between two changes of it can panic, so a poisoned state is still whole.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `reads_all`: it is woken for every change from the start, not only for what it has read.
    fn subscribe(&self, wake: Call, reads_all: bool) -> u64 {
        let mut state = self.state();
        let id = state.new_id();
        let subscriber = Subscriber {
            wake,
            on_shown: None,
            reads_windows: reads_all,
            reads_desktop: reads_all,
            searches: BTreeMap::new(),
        };
        state.subscribers.insert(id, subscriber);
        id
    }

    /// Stores a new answer, then runs the [`Hyprland::on_shown`] hooks when a window is shown and none was, and
    /// wakes those who read something that changed.
    fn set(&self, answer: Answer) {
        let mut calls = Vec::new();
        {
            let mut state = self.state();
            if state.answer == answer {
                return;
            }
            let before = std::mem::replace(&mut state.answer, answer);
            if let Some(desktop) = state.answer.desktop {
                let was_hidden = std::mem::replace(&mut state.was_hidden, !desktop.shown);
                if was_hidden && desktop.shown {
                    calls.extend(
                        state
                            .subscribers
                            .values()
                            .filter_map(|s| s.on_shown.clone()),
                    );
                }
            }
            let woken = state.subscribers.values();
            let woken = woken.filter(|s| s.sees(&before, &state.answer));
            calls.extend(woken.map(|s| Arc::clone(&s.wake)));
        }
        for call in calls {
            call();
        }
    }
}

/// The thread that listens to Hyprland. The drop tells it to end and does not wait: a UI thread may drop the last
/// one while the thread waits for an answer. It keeps no egui context (BAS-20), so it may end later.
struct Listener {
    shared: Arc<Shared>,
    /// The event socket the thread reads: shut down, it ends the thread's wait at once.
    events: UnixStream,
}

impl Listener {
    /// Connects to the sockets and starts the thread. `None` when nobody listens there.
    fn start(shared: Arc<Shared>, request: PathBuf, events: &Path, pid: u32) -> Option<Self> {
        let events = UnixStream::connect(events).ok()?;
        let read = events.try_clone().ok()?;
        let thread_shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("ve_os hyprland".to_owned())
            .spawn(move || listen(&thread_shared, &request, read, pid))
            .ok()?;
        Some(Self { shared, events })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        // It fails when Hyprland is gone; then the thread has ended or is about to.
        drop(self.events.shutdown(std::net::Shutdown::Both));
    }
}

/// One subscriber's hold on the listener.
struct Owner {
    listener: Arc<Listener>,
    id: u64,
    /// The context the thread wakes, for [`for_context`].
    #[cfg(feature = "egui")]
    _repaint: Option<ve_basics::RepaintOwner>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        let subscriber = self.listener.shared.state().subscribers.remove(&self.id);
        // Outside the lock: its hook may own anything.
        drop(subscriber);
    }
}

/// The process's windows on a Hyprland desktop, kept up to date by a listener thread. Clones share the thread;
/// it ends after the last one is dropped.
#[derive(Clone)]
pub struct Hyprland {
    owner: Arc<Owner>,
}

impl Hyprland {
    /// Connect to the Hyprland this process runs under (`HYPRLAND_INSTANCE_SIGNATURE`,
    /// `XDG_RUNTIME_DIR`). `wake` is called from the listener thread whenever something but a title changed
    /// (a `ve_basics::Repainter`, never an egui context: BAS-20). `None` when this is not Hyprland or its sockets do not answer.
    pub fn connect(wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let [request, events] = sockets()?;
        Self::with_sockets(request, &events, std::process::id(), wake)
    }

    /// Like [`Hyprland::connect`] with the request socket, the event socket and the windows' process id
    /// given (tests, the windows of another process).
    pub fn with_sockets(
        request: PathBuf,
        events: &Path,
        pid: u32,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Option<Self> {
        let shared = Arc::new(Shared::default());
        let id = shared.subscribe(Arc::new(wake), true);
        let listener = Arc::new(Listener::start(shared, request, events, pid)?);
        Some(Self {
            owner: Arc::new(Owner {
                listener,
                id,
                #[cfg(feature = "egui")]
                _repaint: None,
            }),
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
    /// Reads the last answer, and with `mark` notes at the same moment what is read, so no change after it is missed.
    fn read<R>(&self, mark: impl FnOnce(&mut Subscriber), read: impl FnOnce(&Answer) -> R) -> R {
        let mut state = self.owner.listener.shared.state();
        if let Some(subscriber) = state.subscribers.get_mut(&self.owner.id) {
            mark(subscriber);
        }
        read(&state.answer)
    }

    /// Every mapped window of the process as last answered: focused last first, the hidden tabs of groups at the
    /// end. Empty while they are not known (none found, Hyprland gone). From the first call on, a change of any of
    /// them wakes, one of a title alone never.
    pub fn windows(&self) -> Arc<[Window]> {
        self.read(|s| s.reads_windows = true, |a| Arc::clone(&a.windows))
    }

    /// The first of [`Hyprland::windows`]: with several windows the one focused last, not the caller's own.
    pub fn window(&self) -> Option<Window> {
        self.windows().first().cloned()
    }

    /// For the place of one window among several, the caller's own.
    pub fn own_window(&self) -> OwnWindow {
        let id = self.owner.listener.shared.state().new_id();
        OwnWindow {
            hyprland: self.clone(),
            id,
        }
    }

    /// Run `hook` on the listener thread each time a window comes back into view after none was shown, before the
    /// wake: work that should not wait for the first frame starts there (a prefetch of swapped memory). It
    /// replaces the hook set before; clones share it.
    pub fn on_shown(&self, hook: impl Fn() + Send + Sync + 'static) {
        let hook: Call = Arc::new(hook);
        let before = {
            let mut state = self.owner.listener.shared.state();
            let subscriber = state.subscribers.get_mut(&self.owner.id);
            subscriber.and_then(|s| s.on_shown.replace(hook))
        };
        // Outside the lock: it may own anything.
        drop(before);
    }

    /// Whether any window of the process is shown, and any focused, as last answered: for every frame. `None` while
    /// that is not known, also when none of the known ones is shown and Hyprland does not tell the place of another.
    /// From the first call on a change of it wakes.
    pub fn desktop(&self) -> Option<DesktopFacts> {
        self.read(|s| s.reads_desktop = true, |a| a.desktop)
    }
}

/// Follows one window of the process, [`Hyprland::own_window`]: only a change of its place, size or monitor, or of
/// whether it is shown, wakes for it.
pub struct OwnWindow {
    hyprland: Hyprland,
    id: u64,
}

impl OwnWindow {
    /// The window titled `title` as last answered; of several with that title the one focused last. A title Hyprland
    /// does not have yet leaves it at the window found before; `None` when there was none. Without a title it is the
    /// one focused last.
    pub fn find(&self, title: Option<&str>) -> Option<Window> {
        let owner = &self.hyprland.owner;
        let mut state = owner.listener.shared.state();
        let State {
            answer,
            subscribers,
            ..
        } = &mut *state;
        let searches = &mut subscribers.get_mut(&owner.id)?.searches;
        let search = searches.entry(self.id).or_default();
        if search.title.as_deref() != title {
            search.title = title.map(str::to_owned);
        }
        let own = search.find(&answer.windows)?;
        if search.address.as_ref() != Some(&own.address) {
            search.address = Some(own.address.clone());
        }
        Some(own.clone())
    }
}

impl Drop for OwnWindow {
    fn drop(&mut self) {
        let owner = &self.hyprland.owner;
        let mut state = owner.listener.shared.state();
        if let Some(subscriber) = state.subscribers.get_mut(&owner.id) {
            subscriber.searches.remove(&self.id);
        }
    }
}

/// The listener that all egui contexts of the process share: they ask one Hyprland for the same windows.
#[cfg(feature = "egui")]
static PROCESS: Mutex<Weak<Listener>> = Mutex::new(Weak::new());

/// The Hyprland of the egui context `ctx`, connected on the first call; `None`, also on every later call, when this
/// is not Hyprland. It wakes `ctx` only for a change of what was read through it. Everything that asks Hyprland in
/// one process (presence, `ve_backdrop`'s glass, every window's) shares one thread, which ends after the last
/// handle: the context keeps none. Drop the handles on the UI thread, before or with the app.
#[cfg(feature = "egui")]
pub fn for_context(ctx: &egui::Context) -> Option<Hyprland> {
    for_context_on(ctx, &PROCESS, sockets)
}

/// What a context knows of its Hyprland.
#[cfg(feature = "egui")]
#[derive(Clone)]
enum Known {
    /// This is not Hyprland.
    Absent,
    /// The context's hold on the listener, while someone holds a handle.
    Subscribed(Weak<Owner>),
}

/// [`for_context`] with the listener in `slot`, or a new one on the request and event socket `sockets` gives.
#[cfg(feature = "egui")]
fn for_context_on(
    ctx: &egui::Context,
    slot: &Mutex<Weak<Listener>>,
    sockets: impl FnOnce() -> Option<[PathBuf; 2]>,
) -> Option<Hyprland> {
    let id = egui::Id::unique("ve_os::hyprland");
    match ctx.data(|d| d.get_temp::<Known>(id)) {
        Some(Known::Absent) => return None,
        Some(Known::Subscribed(owner)) => {
            if let Some(owner) = owner.upgrade() {
                return Some(Hyprland { owner });
            }
        }
        None => {}
    }
    let owner = shared_listener(slot, sockets).map(|listener| {
        let repaint = ve_basics::RepaintOwner::new(ctx);
        let repainter = repaint.repainter();
        let id = listener
            .shared
            .subscribe(Arc::new(move || repainter.repaint()), false);
        Arc::new(Owner {
            listener,
            id,
            _repaint: Some(repaint),
        })
    });
    let known = owner
        .as_ref()
        .map_or(Known::Absent, |o| Known::Subscribed(Arc::downgrade(o)));
    ctx.data_mut(|d| d.insert_temp(id, known));
    owner.map(|owner| Hyprland { owner })
}

/// The listener in `slot`, or a new one put there.
#[cfg(feature = "egui")]
fn shared_listener(
    slot: &Mutex<Weak<Listener>>,
    sockets: impl FnOnce() -> Option<[PathBuf; 2]>,
) -> Option<Arc<Listener>> {
    // Each change is one assignment, so a poisoned slot is still whole.
    let lock = || slot.lock().unwrap_or_else(PoisonError::into_inner);
    let running = lock().upgrade();
    if running.is_some() {
        return running;
    }
    let [request, events] = sockets()?;
    // Connected without the lock, so no window waits for another's connection.
    let new = Listener::start(Arc::default(), request, &events, std::process::id())?;
    let new = Arc::new(new);
    let mut current = lock();
    let kept = current.upgrade().unwrap_or_else(|| {
        *current = Arc::downgrade(&new);
        Arc::clone(&new)
    });
    drop(current);
    // When another window was first, `new` ends here.
    Some(kept)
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

fn query(socket: &Path, pid: u32) -> Answer {
    let answers =
        request(socket, "j/clients").and_then(|c| Ok((c, request(socket, "j/monitors")?)));
    answers.map_or_else(|_| Answer::default(), |(c, m)| answer_from(&c, &m, pid))
}

/// The listener thread: ask, wait for an event (or the refresh time), ask again; ends when the last handle is
/// dropped or Hyprland goes away.
fn listen(shared: &Shared, request_socket: &Path, events: UnixStream, pid: u32) {
    let mut reader = BufReader::new(events);
    let mut line = Vec::new();
    loop {
        let answer = query(request_socket, pid);
        let floating = answer.windows.iter().any(|w| w.floating);
        shared.set(answer);
        let wait = if floating { REFRESH_FLOATING } else { REFRESH };
        let alive = wait_for_event(&mut reader, &mut line, wait)
            // Let the rest of a burst of events arrive, then ask once.
            && wait_for_quiet(&mut reader, &mut line);
        if !alive || shared.stop.load(Ordering::Relaxed) {
            break;
        }
    }
    shared.set(Answer::default());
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
fn answer_from(clients: &str, monitors: &str, pid: u32) -> Answer {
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
    let windows: Vec<Window> = ours
        .iter()
        .filter_map(|client| window_of(client, &monitors))
        .collect();
    let is_whole = windows.len() == ours.len();
    Answer::new(windows, is_whole)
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

    fn windows_from(clients: &str, monitors: &str, pid: u32) -> Arc<[Window]> {
        answer_from(clients, monitors, pid).windows
    }

    fn window_from(clients: &str, monitors: &str, pid: u32) -> Option<Window> {
        windows_from(clients, monitors, pid).first().cloned()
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
            let d = answer_from(clients, &monitor(active, 0, true), 42).desktop;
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

    /// OS-5: a hidden window beside one whose monitor is missing says nothing of the app.
    #[test]
    fn a_window_without_a_known_monitor_leaves_the_app_unknown() {
        let clients = main_and_child(1, 1).replacen(r#""monitor": 0"#, r#""monitor": 9"#, 1);
        let at = |active| answer_from(&clients, &monitor(active, 0, true), 42);
        assert_eq!(
            at(1).windows.len(),
            1,
            "the main window's place is not told"
        );
        assert_eq!(at(2).desktop, None, "the main window may be shown");
        let shown = at(1).desktop.map(|d| d.shown);
        assert_eq!(shown, Some(true), "one shown window is enough");
    }

    /// A listener without a thread: the test gives the answers.
    fn quiet_listener() -> Arc<Listener> {
        let (events, _) = UnixStream::pair().expect("a socket pair");
        Arc::new(Listener {
            shared: Arc::default(),
            events,
        })
    }

    /// A handle on `listener` as a context has one, and how often it was woken.
    fn handle(listener: &Arc<Listener>) -> (Hyprland, Arc<AtomicI32>) {
        let woken = Arc::new(AtomicI32::new(0));
        let count = Arc::clone(&woken);
        let wake = Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        let owner = Owner {
            listener: Arc::clone(listener),
            id: listener.shared.subscribe(wake, false),
            #[cfg(feature = "egui")]
            _repaint: None,
        };
        let owner = Arc::new(owner);
        (Hyprland { owner }, woken)
    }

    /// PLT-25: a window repaints only for something new to it.
    #[test]
    fn a_context_wakes_only_for_what_it_reads() {
        let listener = quiet_listener();
        let set = |clients: &str, active| {
            let answer = answer_from(clients, &monitor(active, 0, true), 42);
            listener.shared.set(answer);
        };
        let both = main_and_child(1, 1);
        set(&both, 1);
        let handles = [(); 5].map(|()| handle(&listener));
        let [presence, main, child, list, idle] = &handles;
        assert!(presence.0.desktop().is_some());
        let (main_window, child_window) = (main.0.own_window(), child.0.own_window());
        assert!(main_window.find(Some("App")).is_some());
        assert!(child_window.find(Some("App · Window 2")).is_some());
        assert_eq!(list.0.windows().len(), 2);

        let woken =
            || [presence, main, child, list, idle].map(|(_, n)| n.swap(0, Ordering::Relaxed));
        assert_eq!(woken(), [0; 5], "reading wakes nobody");
        let dragged = both.replace("[900, 40]", "[950, 40]");
        set(&dragged, 1);
        assert_eq!(woken(), [0, 0, 1, 1, 0], "the child was dragged");
        let retitled = dragged.replace("App · Window 2", "App · 60 fps");
        set(&retitled, 1);
        assert_eq!(woken(), [0; 5], "a title alone");
        assert_eq!(
            child_window.find(Some("App · 60 fps")).map(|w| w.at),
            Some([950.0, 40.0]),
            "the title is known all the same"
        );
        set(&retitled, 3);
        assert_eq!(woken(), [1, 1, 1, 1, 0], "all went out of view");

        drop(main_window);
        set(&retitled, 1);
        assert_eq!(
            woken(),
            [1, 0, 1, 1, 0],
            "nobody follows the main window now"
        );
        drop(handles);
        let left = listener.shared.state().subscribers.len();
        assert_eq!(left, 1, "the child's glass");
        drop(child_window);
        assert!(listener.shared.state().subscribers.is_empty());
    }

    /// PLT-25: with several windows each finds its own place.
    #[test]
    fn a_window_is_found_by_its_title() {
        let listener = quiet_listener();
        let set = |clients: &str| {
            let answer = answer_from(clients, &monitor(1, 0, true), 42);
            listener.shared.set(answer);
        };
        let (hyprland, woken) = handle(&listener);
        let own = hyprland.own_window();
        let x = |title| own.find(title).map(|w| w.at[0]);
        assert_eq!(x(Some("App")), None, "no answer yet");
        let both = main_and_child(1, 1);
        set(&both);
        assert_eq!(woken.load(Ordering::Relaxed), 1, "it turned up");
        assert_eq!(x(Some("App")), Some(0.0), "not the one focused last");
        assert_eq!(x(Some("App · Bits")), Some(0.0), "not known yet: as before");
        let fresh = hyprland.own_window();
        assert!(fresh.find(Some("App · Bits")).is_none(), "no other's place");
        let focused_last = fresh.find(None).map(|w| w.at[0]);
        assert_eq!(focused_last, Some(900.0), "no title known");

        set(&both.replace("App · Window 2", "App"));
        assert_eq!(x(Some("App")), Some(900.0), "of two the one focused last");
        set("[]");
        assert_eq!(x(Some("App")), None, "it closed");
    }

    /// OS-5: a second window shown beside one in view is no return.
    #[test]
    fn the_hook_runs_when_the_first_window_comes_back() {
        let listener = quiet_listener();
        let (hyprland, _) = handle(&listener);
        let runs = Arc::new(AtomicI32::new(0));
        let count = Arc::clone(&runs);
        hyprland.on_shown(move || {
            count.fetch_add(1, Ordering::Relaxed);
        });
        for (active, main, child, expected) in [
            (3, 1, 2, 0),
            (1, 1, 2, 1),
            (1, 1, 1, 1),
            (1, 2, 1, 1),
            (3, 2, 1, 1),
            (1, 2, 1, 2),
        ] {
            let clients = main_and_child(main, child);
            let answer = answer_from(&clients, &monitor(active, 0, true), 42);
            listener.shared.set(answer);
            assert_eq!(
                runs.load(Ordering::Relaxed),
                expected,
                "workspace {active} shown, windows on {main} and {child}"
            );
        }
        let hidden = answer_from(&main_and_child(1, 1), &monitor(3, 0, true), 42);
        let shown = answer_from(&main_and_child(1, 1), &monitor(1, 0, true), 42);
        for answer in [hidden, Answer::default(), shown] {
            listener.shared.set(answer);
        }
        assert_eq!(
            runs.load(Ordering::Relaxed),
            3,
            "back after an unknown while"
        );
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

    /// A Hyprland on sockets in a folder of its own: it answers requests, the test writes the events.
    struct Fake {
        dir: PathBuf,
        sockets: [PathBuf; 2],
        events: UnixListener,
    }

    impl Fake {
        fn start(name: &str, answer: impl Fn(&str) -> String + Send + 'static) -> Self {
            let dir = format!("ve_os_hypr_{name}_{}", std::process::id());
            let dir = std::env::temp_dir().join(dir);
            // one left by a run that was killed
            drop(std::fs::remove_dir_all(&dir));
            std::fs::create_dir_all(&dir).expect("temp dir");
            let sockets = [dir.join("requests"), dir.join("events")];
            let requests = UnixListener::bind(&sockets[0]).expect("request socket");
            let events = UnixListener::bind(&sockets[1]).expect("event socket");
            std::thread::spawn(move || {
                for stream in requests.incoming() {
                    let Ok(mut stream) = stream else { break };
                    let mut command = [0u8; 64];
                    let n = stream.read(&mut command).unwrap_or(0);
                    let command = String::from_utf8_lossy(&command[..n]);
                    // the listener may have hung up
                    drop(stream.write_all(answer(&command).as_bytes()));
                }
            });
            Self {
                dir,
                sockets,
                events,
            }
        }

        fn request(&self) -> PathBuf {
            self.sockets[0].clone()
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            // a folder left behind harms nothing
            drop(std::fs::remove_dir_all(&self.dir));
        }
    }

    /// Whoever drops the last handle, a UI thread too, does not wait for the listener.
    #[test]
    fn dropping_the_last_handle_does_not_wait_for_the_thread() {
        let fake = Fake::start("drop", |command| match command {
            "j/clients" => clients(200, false),
            _ => MONITORS.to_owned(),
        });
        let (woken, in_wake) = std::sync::mpsc::sync_channel(1);
        let (release, held) = std::sync::mpsc::sync_channel::<()>(1);
        let held = Mutex::new(held);
        let provider = Hyprland::with_sockets(fake.request(), &fake.sockets[1], 42, move || {
            woken.try_send(()).ok();
            // until the test lets go of it
            held.lock().expect("one thread").recv().ok();
        });
        let long = Duration::from_secs(5);
        in_wake.recv_timeout(long).expect("the first answer wakes");
        let (dropped, is_dropped) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            drop(provider);
            dropped.send(()).expect("the test waits");
        });
        let result = is_dropped.recv_timeout(long);
        drop(release);
        assert_eq!(result, Ok(()), "dropped while the thread is busy");
    }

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

    /// The provider follows an event, and forgets the place when Hyprland goes away.
    #[test]
    fn follows_events_from_a_fake_hyprland() {
        let x = Arc::new(AtomicI32::new(200));
        let active = Arc::new(AtomicI32::new(1));
        let server_x = Arc::clone(&x);
        let server_active = Arc::clone(&active);
        let fake = Fake::start("events", move |command| match command {
            "j/clients" => clients(server_x.load(Ordering::Relaxed), false),
            "j/monitors" => MONITORS.replace(
                r#""activeWorkspace": {"id": 1}"#,
                &format!(
                    r#""activeWorkspace": {{"id": {}}}"#,
                    server_active.load(Ordering::Relaxed)
                ),
            ),
            _ => "unknown request".to_owned(),
        });

        let woken = Arc::new(AtomicI32::new(0));
        let wake_count = woken.clone();
        let provider = Hyprland::with_sockets(fake.request(), &fake.sockets[1], 42, move || {
            wake_count.fetch_add(1, Ordering::Relaxed);
        })
        .expect("connects to the fake");
        let shown_again = Arc::new(AtomicI32::new(0));
        let shown_count = shown_again.clone();
        provider.on_shown(move || {
            shown_count.fetch_add(1, Ordering::Relaxed);
        });
        let (mut event_stream, _) = fake.events.accept().expect("the provider listens");

        wait_until("the first answer", || provider.window().is_some());
        assert_eq!(provider.window().expect("placed").at, [200.0, 123.0]);
        // the wake follows the answer; one too many shows in the next count
        let wakes = |n| wait_until("the wake", || woken.load(Ordering::Relaxed) == n);
        wakes(1);

        x.store(520, Ordering::Relaxed);
        event_stream
            .write_all(b"activewindow>>kitty,term\nmovewindowv2>>abc,2,two\n")
            .expect("send events");
        wait_until("the move is seen", || {
            provider.window().is_some_and(|w| w.at[0] == 520.0)
        });
        wakes(2);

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
            Some(DesktopFacts {
                shown: false,
                focused: false
            })
        );
        wakes(3);
        active.store(1, Ordering::Relaxed);
        event_stream
            .write_all(b"workspacev2>>1,1\n")
            .expect("send the switch back");
        wait_until("shown after the switch back", || {
            provider.window().is_some_and(|w| w.shown)
        });
        wakes(4);
        assert_eq!(
            shown_again.load(Ordering::Relaxed),
            1,
            "the hook ran for the switch back alone, not for the first answer or a move"
        );

        drop(event_stream);
        wait_until("Hyprland gone: no place", || provider.window().is_none());
    }

    /// BAS-20: neither the listener nor the context's own memory of it keeps the context.
    #[cfg(feature = "egui")]
    #[test]
    fn the_listener_of_a_context_ends_after_its_last_handle() {
        // no answer makes sense: the window stays unknown, the thread waits on the event socket
        let fake = Fake::start("context", |_| String::new());
        let slot = Mutex::new(Weak::new());
        let ctx = egui::Context::default();
        let kept = Arc::new(());
        let context = Arc::downgrade(&kept);
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, kept));
        let first = for_context_on(&ctx, &slot, || Some(fake.sockets.clone())).expect("connects");
        let second = for_context_on(&ctx, &slot, || panic!("connected already")).expect("known");
        assert!(Arc::ptr_eq(&first.owner, &second.owner));
        let (mut stream, _) = fake.events.accept().expect("the listener connects");

        let state = Arc::downgrade(&first.owner.listener.shared);
        drop((ctx, first));
        assert!(context.upgrade().is_some(), "the second handle wakes it");
        drop(second);
        assert!(context.upgrade().is_none());
        assert_eq!(stream.read(&mut [0]).expect("reads"), 0, "hung up");
        wait_until("the thread ends", || state.upgrade().is_none());
    }

    /// PLT-25: one thread asks Hyprland for all windows of the process.
    #[cfg(feature = "egui")]
    #[test]
    fn the_contexts_of_a_process_share_a_listener() {
        let fake = Fake::start("share", |_| String::new());
        let slot = Mutex::new(Weak::new());
        let (a, b) = (egui::Context::default(), egui::Context::default());
        let first = for_context_on(&a, &slot, || Some(fake.sockets.clone())).expect("connects");
        let second = for_context_on(&b, &slot, || panic!("connected already")).expect("shared");
        assert!(Arc::ptr_eq(&first.owner.listener, &second.owner.listener));
        assert!(
            !Arc::ptr_eq(&first.owner, &second.owner),
            "each has its wake"
        );
        drop((first, second));
        let again = for_context_on(&a, &slot, || Some(fake.sockets.clone()));
        assert!(again.is_some(), "a new one after the last handle went");
    }

    #[cfg(feature = "egui")]
    #[test]
    fn a_context_without_hyprland_is_asked_once() {
        let slot = Mutex::new(Weak::new());
        let ctx = egui::Context::default();
        assert!(for_context_on(&ctx, &slot, || None).is_none());
        assert!(for_context_on(&ctx, &slot, || panic!("known to be absent")).is_none());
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
