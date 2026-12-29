//! A desk's other OS windows when each runs by itself (WID-24): on Wayland on a thread of its own, elsewhere through
//! eframe, drawn by the same [`DeskWindow`].
//!
//! Each window owns its widgets and tile tree. A widget moves through `ve_frame`'s [`DockWindows`]; the rest a desk's
//! windows share is in [`DeskShare`]: what each window last told of its widgets, for the main one's saves and searches,
//! and what the main one asks of it. Nobody waits for another window.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use egui::{Align2, Context as EguiContext, Ui, ViewportCommand, ViewportId};
use serde_json::Value;
use ve_basics::RepaintOwner;
use ve_basics::trim::{self, PartTrim, TrimLevel, TrimReport};
use ve_dash::{Message, Messages};
use ve_frame::{Applied, DockWindows, FrameAction, Placement, Slot, SlotId, ViewportSlot};
use ve_native::{
    ImeEchoFilter, WindowApp, WindowCx, WindowFrame, WindowHandle, WindowKey, Windows,
};
use ve_pinch::Pinch;
use ve_shell::{Shortcuts, WindowFrames, WindowRecorder, WindowShortcuts};
use ve_theme::Tone;
use ve_widget::context::Context;
use ve_widget::{Widget, WidgetInfo};

use crate::arrange;
use crate::at::{self, Ask};
use crate::body::{self, Shared};
use crate::grid::{self, Grid, Hands, Wanted};
use crate::owners::Owners;
use crate::shown::Shown;
use crate::state::{self, Desk, Page, Tree};
use crate::tiles::Behavior;
use crate::views::{NoViews, ViewTable};
use crate::widget_menu::Pick;

/// How often a window that draws tells what its widgets would save, in seconds.
const TELL_SECS: f64 = 1.0;
/// How many [`crate::Shell::retain`]s wait for a window; more only when it hangs.
const RULES_MAX: usize = 64;
/// How long a window shows why a widget did not close or was not sent, in seconds.
const SAY_SECS: f64 = 6.0;

/// [`arrange::Keep`] for every window's thread.
pub(crate) type Rule = Arc<dyn Fn(&dyn Widget, &[&dyn Widget]) -> bool + Send + Sync>;

/// What the main window looks like, to notice a change. Holding the styles keeps their addresses from being reused.
struct Look {
    styles: [Arc<egui::Style>; 2],
    theme: egui::ThemePreference,
    zoom: f32,
}

impl Look {
    fn of(ctx: &EguiContext) -> Self {
        Self {
            styles: [egui::Theme::Dark, egui::Theme::Light].map(|t| ctx.style_of(t)),
            theme: ctx.options(|o| o.theme_preference),
            zoom: ctx.zoom_factor(),
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        let mut styles = self.styles.iter().zip(&other.styles);
        styles.all(|(a, b)| Arc::ptr_eq(a, b))
            && self.theme == other.theme
            && self.zoom == other.zoom
    }
}

/// The trackpad pinches over `window` (PLT-21); none for a window eframe draws for another one.
pub(crate) fn pinch(window: &WindowCx<'_>) -> Pinch {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(os) = window.winit_window() {
        return Pinch::start(&window.egui_ctx, &**os);
    }
    let _ = window;
    Pinch::default()
}

/// The trackpad pinches over the window eframe runs (PLT-21); none on the web, where it has no handles.
pub(crate) fn eframe_pinch(cc: &eframe::CreationContext<'_>) -> Pinch {
    #[cfg(not(target_arch = "wasm32"))]
    return Pinch::start(&cc.egui_ctx, cc);
    #[cfg(target_arch = "wasm32")]
    {
        let _ = cc;
        Pinch::default()
    }
}

/// What one shell's windows have in common.
pub(crate) struct Common {
    /// The main window's: its theme, fonts and zoom are every window's.
    pub(crate) main: EguiContext,
    pub(crate) windows: Windows,
    pub(crate) cx: Context,
    pub(crate) widget_filter: fn(&WidgetInfo) -> bool,
    /// What the app draws over each window (FRM-28).
    over_windows: Option<fn(&EguiContext)>,
    pub(crate) views: ViewTable,
    pub(crate) scope: Option<String>,
    pub(crate) app_name: String,
    pub(crate) is_persisted: bool,
    pub(crate) messages: Messages,
    shortcuts: Shortcuts,
    frames: WindowFrames,
    pub(crate) trims: Trims,
    /// The main window's look, and how often it changed.
    seen: Mutex<Look>,
    look: AtomicU64,
    owners: Mutex<Owners>,
    /// The shell is gone: its windows save and close, and their widgets come back with it.
    is_over: AtomicBool,
    /// Held over a read and write of the saved layout.
    saving: Mutex<()>,
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic under one of these locks leaves whole data: each change is one assignment.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What [`Common::new`] takes over from the shell.
pub(crate) struct Parts<'a> {
    pub(crate) main: &'a EguiContext,
    pub(crate) windows: &'a Windows,
    pub(crate) behavior: &'a Behavior,
    pub(crate) app_name: &'a str,
    pub(crate) is_persisted: bool,
    pub(crate) messages: &'a Messages,
    pub(crate) shortcuts: Shortcuts,
    pub(crate) frames: WindowFrames,
}

impl Common {
    pub(crate) fn new(parts: Parts<'_>) -> Self {
        Self {
            main: parts.main.clone(),
            windows: parts.windows.clone(),
            cx: parts.behavior.cx.clone(),
            widget_filter: parts.behavior.widget_filter,
            over_windows: parts.behavior.over_windows,
            views: parts.behavior.views,
            scope: parts.behavior.scope.clone(),
            app_name: parts.app_name.to_owned(),
            is_persisted: parts.is_persisted,
            messages: parts.messages.clone(),
            shortcuts: parts.shortcuts,
            frames: parts.frames,
            trims: Trims::default(),
            seen: Mutex::new(Look::of(parts.main)),
            look: AtomicU64::new(0),
            owners: Mutex::default(),
            is_over: AtomicBool::new(false),
            saving: Mutex::new(()),
        }
    }

    pub(crate) fn saving(&self) -> MutexGuard<'_, ()> {
        lock(&self.saving)
    }

    pub(crate) fn end(&self) {
        self.is_over.store(true, Ordering::Release);
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Acquire)
    }

    /// Notices a change of the main window's styles, theme or zoom; `true` when there was one. An app sets its fonts
    /// before its first frame.
    pub(crate) fn see_look(&self) -> bool {
        let now = Look::of(&self.main);
        let mut seen = lock(&self.seen);
        let is_news = !seen.is_same(&now);
        if is_news {
            *seen = now;
            self.look.fetch_add(1, Ordering::AcqRel);
        }
        is_news
    }

    /// Takes the owners' colours; `true` when they changed.
    pub(crate) fn set_owners(&self, owners: &Owners) -> bool {
        let mut shared = lock(&self.owners);
        let is_news = *shared != *owners;
        if is_news {
            shared.clone_from(owners);
        }
        is_news
    }
}

/// What a window's widgets would save, and their tiles.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Part {
    slots: Vec<Value>,
    tree: Option<Value>,
    /// The order its tabs were shown in.
    shown: Shown,
    /// How large its tiles are drawn, which nothing saves.
    sizes: BTreeMap<SlotId, egui::Vec2>,
}

/// One window as the others see it.
#[derive(Default)]
struct Room {
    handle: Option<WindowHandle>,
    /// The tiles the window starts with, and the order the desk's tabs were shown in.
    tiles: Option<(Tree, Shown)>,
    /// What it told last, and how often it did.
    part: Part,
    told: u64,
    /// What the main window asks of it, for its next pass.
    rules: Vec<Rule>,
    /// Every widget is to close, as from its own menu.
    is_reset: bool,
    /// The level, and the number of the trim ([`Trims`]).
    trim: Option<(TrimLevel, u64)>,
}

struct Rooms {
    /// The desk's page title.
    title: String,
    by_number: BTreeMap<u32, Room>,
    /// Where new widgets go that wait for a window, not readied yet.
    asks: BTreeMap<SlotId, Ask>,
    /// Where widgets are to go: each window sends those it has ([`MainShare::set`]).
    places: BTreeMap<SlotId, Placement>,
    /// The tiles windows are to have, by number.
    wanted: BTreeMap<u32, Wanted>,
    /// What the person does in each window.
    hands: BTreeMap<u32, Hands>,
}

struct Inner {
    common: Arc<Common>,
    page: Page,
    /// The desk's ([`Desk::serial`]).
    serial: u64,
    docks: DockWindows<Box<dyn Widget>>,
    rooms: Mutex<Rooms>,
}

/// What the other windows gave back for the last trim, until the main window adds it to that trim's report.
#[derive(Default)]
pub(crate) struct Trims(Mutex<LateTrims>);

#[derive(Default)]
struct LateTrims {
    /// The number of the last trim.
    serial: u64,
    parts: Vec<PartTrim>,
    /// The process's resident memory after the last answer.
    rss: Option<u64>,
}

impl Trims {
    /// Starts a trim: answers to an older one no longer count. Its number.
    pub(crate) fn start(&self) -> u64 {
        let mut late = lock(&self.0);
        *late = LateTrims {
            serial: late.serial + 1,
            ..LateTrims::default()
        };
        late.serial
    }

    fn answer(&self, serial: u64, report: TrimReport) {
        let mut late = lock(&self.0);
        if late.serial == serial {
            late.parts.extend(report.parts);
            late.rss = report.rss_after;
        }
    }

    /// Adds the answers since the last call to `report`, the last trim's.
    pub(crate) fn take_into(&self, report: &mut TrimReport) {
        let mut late = lock(&self.0);
        report.parts.append(&mut late.parts);
        if let Some(rss) = late.rss.take() {
            report.rss_after = Some(rss);
        }
    }
}

/// What the windows of one desk share.
#[derive(Clone)]
pub(crate) struct DeskShare(Arc<Inner>);

/// The main window's end of it. A desk given up closes its windows; those of a shell that ended save first.
pub(crate) struct MainShare(DeskShare);

impl Drop for MainShare {
    fn drop(&mut self) {
        if self.0.0.common.is_over() {
            self.0.wake_all();
        } else {
            self.0.0.docks.close();
        }
    }
}

/// The main window's copy of the widgets another window told of, and of those on their way to it.
pub(crate) struct Copy {
    told: u64,
    transit: Vec<Value>,
    pub(crate) desk: Desk,
    pub(crate) sizes: BTreeMap<SlotId, egui::Vec2>,
}

impl MainShare {
    /// Opens a window for each widget of `desk` that belongs in another one: all of a desk just loaded, those of an
    /// arrangement added beside.
    pub(crate) fn spread(desk: &mut Desk, page: &Page, common: &Arc<Common>) {
        if desk.share.is_some()
            && desk
                .widgets
                .iter()
                .all(|s| s.frame.placement.viewport.is_main())
        {
            return;
        }
        let open = desk.widgets.share();
        let Some(docks) = desk.widgets.windows() else {
            return;
        };
        let share = desk.share.get_or_insert_with(|| {
            let main = common.main.clone();
            docks.set_wake(ViewportSlot::MAIN, move || main.request_repaint());
            Self(DeskShare(Arc::new(Inner {
                common: common.clone(),
                page: page.clone(),
                serial: desk.serial,
                docks: docks.clone(),
                rooms: Mutex::new(Rooms {
                    title: desk.title.clone(),
                    by_number: BTreeMap::new(),
                    asks: BTreeMap::new(),
                    places: BTreeMap::new(),
                    wanted: BTreeMap::new(),
                    hands: BTreeMap::new(),
                }),
            })))
        });
        for viewport in open {
            let tree = desk.extra.remove(&viewport.0);
            share
                .0
                .open(viewport, tree.map(|tree| (tree, desk.shown.clone())));
        }
        desk.extra.clear();
    }

    pub(crate) fn open(&self, viewport: ViewportSlot) {
        self.0.open(viewport, None);
    }

    /// Leaves `widget` for the window of the widget `ask` names; gives it back when that is in no other window's grid.
    pub(crate) fn open_at(&self, widget: Box<dyn Widget>, ask: Ask) -> Result<(), Box<dyn Widget>> {
        // One lock over both: the window finds the widget with its ask.
        let mut rooms = lock(&self.0.0.rooms);
        let id = self.docks().add_beside(ask.beside, widget)?;
        rooms.asks.insert(id, ask);
        Ok(())
    }

    /// Has every window take the tiles of `grids`, `desk`'s main one now, each other one in its next pass.
    pub(crate) fn set(desk: &mut Desk, grids: Vec<Grid>) {
        let mut places = grid::places(&grids);
        let mut wanted = Wanted::of(grids);
        let main = wanted.remove(&ViewportSlot::MAIN.0);
        if let Some(share) = desk.share.as_ref().map(|s| s.0.clone()) {
            {
                let mut rooms = lock(&share.0.rooms);
                rooms.places = places;
                rooms.wanted = wanted;
            }
            share.follow(&mut desk.widgets);
            share.wake_all();
        } else {
            grid::follow(&mut desk.widgets, &mut places);
            for (n, wanted) in wanted {
                wanted.settle(desk, ViewportSlot(n));
            }
        }
        desk.wanted = main.and_then(|wanted| wanted.settle(desk, ViewportSlot::MAIN));
    }

    /// What the person does in the other windows.
    pub(crate) fn hands(&self) -> Hands {
        let rooms = lock(&self.0.0.rooms);
        let all = rooms.hands.values().copied();
        all.fold(Hands::default(), Hands::or)
    }

    pub(crate) fn docks(&self) -> &DockWindows<Box<dyn Widget>> {
        &self.0.0.docks
    }

    pub(crate) fn wake_all(&self) {
        self.0.wake_all();
    }

    /// Takes in what the other windows left for the main one.
    pub(crate) fn receive(desk: &mut Desk) {
        if let Some(share) = desk.share.as_ref().map(|s| s.0.clone()) {
            let main = share.0.common.main.clone();
            share.receive(desk, ViewportSlot::MAIN, &main, None);
        }
    }

    pub(crate) fn set_title(&self, title: &str) {
        let mut rooms = lock(&self.0.0.rooms);
        if rooms.title == title {
            return;
        }
        title.clone_into(&mut rooms.title);
        let app = state::window_title(&self.0.0.common.app_name, title);
        for (n, room) in &rooms.by_number {
            if let Some(handle) = &room.handle {
                let title = ve_frame::window_title(ViewportSlot(*n), &app);
                handle.command(ViewportCommand::Title(title));
            }
        }
    }

    /// Asks every other window to close the widgets `rule` does not keep.
    pub(crate) fn retain(&self, rule: &Rule) {
        for room in lock(&self.0.0.rooms).by_number.values_mut() {
            if room.rules.len() == RULES_MAX {
                log::warn!("ve_app: a window hangs, a retain is lost on it");
            } else {
                room.rules.push(rule.clone());
            }
        }
        self.wake_all();
    }

    /// Asks every other window to close its widgets, each as from its own menu.
    pub(crate) fn close_widgets(&self) {
        for room in lock(&self.0.0.rooms).by_number.values_mut() {
            room.is_reset = true;
        }
        self.wake_all();
    }

    /// Asks every other window to trim, for the trim numbered `serial`.
    pub(crate) fn trim(&self, level: TrimLevel, serial: u64) {
        for room in lock(&self.0.0.rooms).by_number.values_mut() {
            room.trim = Some((level, serial));
        }
        self.wake_all();
    }

    /// Takes the news of the other windows into `copies`, and back what was left for a window that crashed.
    pub(crate) fn refresh(&self, copies: &mut BTreeMap<u32, Copy>) {
        let mut rooms = lock(&self.0.0.rooms);
        rooms.by_number.retain(|n, room| {
            let is_open = room.handle.as_ref().is_none_or(WindowHandle::is_open);
            if !is_open {
                self.docks().reclaim(ViewportSlot(*n));
            }
            is_open
        });
        let mut on_way: BTreeMap<u32, Vec<Value>> = BTreeMap::new();
        let read = |s: &Slot<_>| (s.frame.placement.viewport.0, serde_json::to_value(s));
        for (n, slot) in self.docks().in_transit(read) {
            match slot {
                Ok(slot) => on_way.entry(n).or_default().push(slot),
                Err(e) => log::warn!("ve_app: a widget on its way is not readable: {e}"),
            }
        }
        let known: BTreeSet<u32> = rooms
            .by_number
            .keys()
            .chain(on_way.keys())
            .copied()
            .collect();
        copies.retain(|n, _| known.contains(n));
        for n in &known {
            let room = rooms.by_number.get(n);
            let told = room.map_or(0, |r| r.told);
            let transit = on_way.remove(n).unwrap_or_default();
            if copies
                .get(n)
                .is_some_and(|c| c.told == told && c.transit == transit)
            {
                continue;
            }
            let mut part = room.map(|r| r.part.clone()).unwrap_or_default();
            add_slots(&mut part.slots, transit.clone());
            match part.desk(*n) {
                Ok(desk) => {
                    let copy = Copy {
                        told,
                        transit,
                        desk,
                        sizes: part.sizes,
                    };
                    copies.insert(*n, copy);
                }
                Err(e) => log::warn!("ve_app: the widgets of window {n} are not readable: {e}"),
            }
        }
    }

    /// Adds the other windows' widgets, and those on their way, to the saved form of the desk.
    pub(crate) fn complete(&self, desk: &mut Value) -> Result<(), serde_json::Error> {
        let rooms = lock(&self.0.0.rooms);
        let transit = self.docks().in_transit(|s| serde_json::to_value(s));
        let transit: Vec<Value> = transit.into_iter().collect::<Result<_, _>>()?;
        let mut slots = take_slots(desk);
        add_slots(&mut slots, transit);
        for (n, room) in &rooms.by_number {
            add_slots(&mut slots, room.part.slots.clone());
            if let Some(tree) = &room.part.tree {
                desk["extra"][n.to_string()] = tree.clone();
            }
            room.part.shown.add_to(desk)?;
        }
        slots.sort_by_key(|s| s["id"].as_u64());
        desk["widgets"]["slots"] = Value::Array(slots);
        Ok(())
    }
}

fn take_slots(desk: &mut Value) -> Vec<Value> {
    match desk["widgets"]["slots"].take() {
        Value::Array(slots) => slots,
        _ => Vec::new(),
    }
}

/// Adds those of `more` that `slots` has not: a widget that moved is in the last word of two windows for a moment.
fn add_slots(slots: &mut Vec<Value>, more: Vec<Value>) {
    for slot in more {
        if slots.iter().all(|s| s["id"] != slot["id"]) {
            slots.push(slot);
        }
    }
}

impl Part {
    fn of(desk: &Desk, viewport: ViewportSlot) -> Result<Self, serde_json::Error> {
        let slots = desk.widgets.iter().map(serde_json::to_value);
        let tree = desk.extra.get(&viewport.0).map(serde_json::to_value);
        let mut shown = desk.shown.clone();
        // Before its first pass it still has the whole desk's.
        shown.retain(|id| desk.widgets.get(id).is_some());
        Ok(Self {
            slots: slots.collect::<Result<_, _>>()?,
            tree: tree.transpose()?,
            shown,
            sizes: grid::sizes(&desk.widgets, desk.extra.get(&viewport.0), viewport),
        })
    }

    /// The widgets as a desk of their own, not initialised.
    fn desk(&self, n: u32) -> Result<Desk, serde_json::Error> {
        let mut desk = serde_json::to_value(Desk::empty())?;
        desk["widgets"]["slots"] = Value::Array(self.slots.clone());
        if let Some(tree) = &self.tree {
            desk["extra"][n.to_string()] = tree.clone();
        }
        self.shown.add_to(&mut desk)?;
        serde_json::from_value(desk)
    }
}

impl DeskShare {
    fn wake_all(&self) {
        let rooms = lock(&self.0.rooms);
        for handle in rooms.by_number.values().filter_map(|r| r.handle.as_ref()) {
            handle.wake();
        }
    }

    /// Takes in what the other windows left for `desk`, the window `here`'s, readied for `ctx`. What the window told of
    /// itself (`told`) changes under the same lock, so a widget is always on its way or in some window's word.
    fn receive(
        &self,
        desk: &mut Desk,
        here: ViewportSlot,
        ctx: &EguiContext,
        told: Option<&mut Part>,
    ) {
        let arrived: Vec<(SlotId, Option<Ask>)> = {
            let mut rooms = lock(&self.0.rooms);
            let ids = desk.widgets.receive();
            if ids.is_empty() {
                return;
            }
            if let Some((told, room)) = told.zip(rooms.by_number.get_mut(&here.0)) {
                match Part::of(desk, here) {
                    Ok(part) => {
                        told.clone_from(&part);
                        room.part = part;
                        room.told += 1;
                    }
                    Err(e) => log::warn!("ve_app: the widgets of a window are not saved: {e}"),
                }
            }
            let asks = &mut rooms.asks;
            ids.into_iter().map(|id| (id, asks.remove(&id))).collect()
        };
        for (id, ask) in arrived {
            if let Some(slot) = desk.widgets.get_mut(id) {
                if ask.is_some() {
                    slot.widget.init(&self.0.common.cx);
                }
                slot.widget.moved(ctx);
            }
            if let Some(ask) = ask {
                at::place(desk, here, id, ask);
            }
        }
    }

    /// Sends the `widgets` of a window where [`MainShare::set`] wants them.
    fn follow(&self, widgets: &mut state::Widgets) {
        let mut places = {
            let mut rooms = lock(&self.0.rooms);
            let here: Vec<SlotId> = widgets.iter().map(|s| s.id).collect();
            let taken = here
                .into_iter()
                .filter_map(|id| Some((id, rooms.places.remove(&id)?)));
            taken.collect::<BTreeMap<_, _>>()
        };
        for viewport in grid::follow(widgets, &mut places) {
            self.open(viewport, None);
        }
    }

    /// Opens the window `viewport`, with the tiles it had.
    fn open(&self, viewport: ViewportSlot, tiles: Option<(Tree, Shown)>) {
        /// Each opening has a key of its own: a number is used again while its last window still closes.
        static OPENED: AtomicU64 = AtomicU64::new(0);
        let key = WindowKey::new(("ve_app::desk", OPENED.fetch_add(1, Ordering::Relaxed)));
        let title = {
            let mut rooms = lock(&self.0.rooms);
            let room = Room {
                tiles,
                ..Room::default()
            };
            rooms.by_number.insert(viewport.0, room);
            state::window_title(&self.0.common.app_name, &rooms.title)
        };
        let builder = self.0.docks.dock(viewport).window_builder(viewport, &title);
        let share = self.clone();
        let handle = self.0.common.windows.open(key, builder, move |cx| {
            Box::new(DeskWindow::new(share, viewport, cx))
        });
        let waker = handle.clone();
        self.0.docks.set_wake(viewport, move || waker.wake());
        // For what was left since the window's first pass.
        handle.wake();
        // The window can have left again by now.
        if let Some(room) = lock(&self.0.rooms).by_number.get_mut(&viewport.0) {
            room.handle = Some(handle);
        }
    }
}

/// One other window of a desk: its widgets as tiles, or one alone, without the shell's chrome.
struct DeskWindow {
    share: DeskShare,
    here: ViewportSlot,
    /// Its tiles are in [`Desk::extra`], as in the saved form.
    desk: Desk,
    behavior: Behavior,
    /// The look this window has ([`Common::look`]).
    look: u64,
    told: Part,
    told_at: f64,
    /// When its logic last ran, by egui's clock.
    logic_at: f64,
    /// It follows what the main window set, and tells its tiles at once.
    is_set: bool,
    /// Why something did not happen, and until when it shows.
    said: Option<(String, f64)>,
    ime: ImeEchoFilter,
    pinch: Pinch,
    shortcuts: WindowShortcuts,
    recorder: WindowRecorder,
    /// Nothing is here any more, or all is saved: the window closes.
    is_done: bool,
    /// Owns the context for what wakes this window: the [`ve_basics::Repainter`]s of its widgets, the hover links. Last,
    /// so it goes after the widgets.
    _repaint: RepaintOwner,
}

impl DeskWindow {
    fn new(share: DeskShare, here: ViewportSlot, cx: &WindowCx<'_>) -> Self {
        let ctx = &cx.egui_ctx;
        let common = &share.0.common;
        let look = common.look.load(Ordering::Acquire);
        ve_theme::copy_look(&common.main, ctx);
        let repaint = RepaintOwner::new(ctx);
        ve_basics::share_hover_links(ctx, &common.main);
        let shortcuts = WindowShortcuts::new(common.shortcuts.clone(), ctx);
        let recorder = WindowRecorder::new(common.frames.clone());
        let behavior = Behavior {
            over_windows: common.over_windows,
            ..Behavior::new(
                common.cx.clone(),
                common.widget_filter,
                common.views,
                common.scope.clone(),
            )
        };
        let mut desk = Desk::empty();
        desk.widgets = share.0.docks.dock(here);
        desk.serial = share.0.serial;
        let tiles = lock(&share.0.rooms)
            .by_number
            .get_mut(&here.0)
            .and_then(|r| r.tiles.take());
        if let Some((tree, shown)) = tiles {
            desk.extra.insert(here.0, tree);
            desk.shown = shown;
        }
        Self {
            share,
            here,
            desk,
            behavior,
            look,
            told: Part::default(),
            told_at: f64::NEG_INFINITY,
            logic_at: f64::NEG_INFINITY,
            is_set: false,
            said: None,
            ime: ImeEchoFilter::new(),
            pinch: pinch(cx),
            shortcuts,
            recorder,
            is_done: false,
            _repaint: repaint,
        }
    }

    fn common(&self) -> &Arc<Common> {
        &self.share.0.common
    }

    fn title(&self) -> String {
        let common = self.common();
        let app = state::window_title(&common.app_name, &lock(&self.share.0.rooms).title);
        ve_frame::window_title(self.here, &app)
    }

    fn close(&mut self, window: &WindowFrame<'_>) {
        self.is_done = true;
        window.windows().handle(window.key()).close();
    }

    /// Gives the window up when nothing is left in it.
    fn leave(&mut self) -> bool {
        let is_left = self.desk.widgets.leave();
        if is_left {
            let mut rooms = lock(&self.share.0.rooms);
            rooms.by_number.remove(&self.here.0);
            rooms.hands.remove(&self.here.0);
            drop(rooms);
            self.common().main.request_repaint();
        }
        is_left
    }

    /// Takes what the other windows left here since the last pass.
    fn take_in(&mut self, ctx: &EguiContext, window: &WindowFrame<'_>) {
        // Its tiles, for a widget that opens beside another before the window first drew.
        body::tree_in(
            &mut self.desk.extra,
            &self.share.0.page,
            self.behavior.scope.as_deref(),
            self.here,
        );
        self.share
            .receive(&mut self.desk, self.here, ctx, Some(&mut self.told));
        self.obey(ctx);
        self.rearrange();
        if let Some(id) = self.desk.widgets.take_front() {
            body::bring_forward(&mut self.desk, id);
            window.windows().handle(window.key()).raise();
        }
        for (id, sent) in self.desk.widgets.take_answers() {
            match sent {
                Ok(()) => {
                    self.desk.widgets.remove(id);
                    let text = "Widget sent".to_owned();
                    self.common().messages.push(Message::new(Tone::Good, text));
                }
                Err(e) => self.say(ctx, Tone::Crit, format!("Widget not sent: {e}")),
            }
        }
    }

    /// Takes the tiles the main window set, and sends widgets to where it wants them.
    fn rearrange(&mut self) {
        self.share.follow(&mut self.desk.widgets);
        let wanted = lock(&self.share.0.rooms).wanted.remove(&self.here.0);
        let Some(wanted) = wanted else {
            return;
        };
        self.is_set = true;
        if let Some(waits) = wanted.settle(&mut self.desk, self.here) {
            let mut rooms = lock(&self.share.0.rooms);
            rooms.wanted.entry(self.here.0).or_insert(waits);
        }
    }

    /// Tells what the person does here.
    fn tell_hands(&self, ctx: &EguiContext) {
        let hands = Hands::of(ctx, &self.desk.widgets);
        let old = lock(&self.share.0.rooms).hands.insert(self.here.0, hands);
        if old.unwrap_or_default() != hands {
            self.common().main.request_repaint();
        }
    }

    /// Does what the main window asked of all windows.
    fn obey(&mut self, ctx: &EguiContext) {
        let (rules, is_reset, trim) = {
            let mut rooms = lock(&self.share.0.rooms);
            match rooms.by_number.get_mut(&self.here.0) {
                Some(room) => (
                    std::mem::take(&mut room.rules),
                    std::mem::take(&mut room.is_reset),
                    room.trim.take(),
                ),
                None => return,
            }
        };
        for rule in rules {
            let kept = arrange::kept(&self.desk, &*rule);
            arrange::cut(&mut self.desk, &kept);
        }
        if is_reset {
            for id in self.desk.widgets.iter().map(|s| s.id).collect::<Vec<_>>() {
                self.close_widget(ctx, id);
            }
        }
        if let Some((level, serial)) = trim {
            self.trim(ctx, level, serial);
        }
    }

    /// Trims this window's widgets, and its context when it has one of its own; the main window hears what that gave.
    fn trim(&mut self, ctx: &EguiContext, level: TrimLevel, serial: u64) {
        let mut report = if *ctx == self.common().main {
            TrimReport::new(level)
        } else {
            trim::trim_parts(ctx, level)
        };
        for slot in self.desk.widgets.iter_mut() {
            body::trim_widget(slot.widget.as_mut(), &mut report);
        }
        report.finish();
        for part in &mut report.parts {
            part.name = format!("{} ({})", part.name, self.here.label());
        }
        self.common().trims.answer(serial, report);
        self.common().main.request_repaint_of(ViewportId::ROOT);
    }

    fn follow_look(&mut self, ctx: &EguiContext) {
        let look = self.common().look.load(Ordering::Acquire);
        if look != self.look {
            self.look = look;
            ve_theme::copy_look(&self.common().main, ctx);
        }
        let owners = lock(&self.common().owners).clone();
        self.behavior.owners = owners;
    }

    fn say(&mut self, ctx: &EguiContext, tone: Tone, text: String) {
        self.said = Some((text.clone(), ctx.input(|i| i.time) + SAY_SECS));
        self.common().messages.push(Message::new(tone, text));
        ctx.request_repaint();
    }

    fn close_widget(&mut self, ctx: &EguiContext, id: SlotId) {
        if let Err(why) = body::close(&mut self.desk, id, self.behavior.views, ctx) {
            self.say(ctx, Tone::Warn, why);
        }
    }

    /// Leaves the widget `id` for `machine`, unless it is busy or asks first; the main window sends it.
    fn send(&mut self, ctx: &EguiContext, id: SlotId, machine: String) {
        match body::leaves(&mut self.desk, id, self.behavior.views, ctx) {
            Ok(true) => {}
            Ok(false) => return,
            Err(why) => return self.say(ctx, Tone::Warn, why),
        }
        match self.desk.widgets.parcel(id, body::pack) {
            Ok(parcel) => self.share.0.docks.dispatch(id, machine, parcel),
            Err(e) => {
                let text = format!("Widget not sent to {machine}: {e}");
                self.say(ctx, Tone::Crit, text);
            }
        }
    }

    /// Carries out a pick of a widget's menu, or of this window's close button.
    fn apply(&mut self, ctx: &EguiContext, id: SlotId, action: FrameAction) {
        // What the main window asked goes first: a widget to be closed does not escape to another window.
        self.obey(ctx);
        match self.desk.widgets.apply(id, action) {
            Applied::Moved | Applied::Gone | Applied::Tidy(_) => {}
            Applied::Opened(viewport) => self.share.open(viewport, None),
            Applied::Close => self.close_widget(ctx, id),
            Applied::Send(machine) => self.send(ctx, id, machine),
        }
    }

    /// Opens what was picked in a tab bar's menu. It has no views: those stay in the main window.
    fn open_picked(&mut self) {
        let Some((Pick::Widget(info), parent, _)) = self.behavior.open_request.take() else {
            return;
        };
        let mut widget = (info.spawn_fn)();
        widget.init(&self.common().cx);
        body::open_in(&mut self.desk, widget, parent, self.here);
    }

    /// Tells the other windows what is here, before the ui. A hidden window has no ui and its clock stands: it tells
    /// each time it runs, at most ten times a second.
    fn tell_in_logic(&mut self, ctx: &EguiContext) {
        let now = ctx.input(|i| i.time);
        if now <= self.logic_at {
            self.told_at = now;
        }
        self.logic_at = now;
        self.tell(ctx);
    }

    /// Tells the other windows what is here: at once when a widget came, went or changed its title, else at most once
    /// in [`TELL_SECS`]. What waits for its turn wakes the window once more; after that it rests.
    fn tell(&mut self, ctx: &EguiContext) {
        let views = self.behavior.views;
        let is_news = self.desk.widgets.publish(|w| {
            let title = views.title(w.as_ref()).text().to_owned();
            (title, w.is_closeable())
        });
        let is_news = is_news || std::mem::take(&mut self.is_set);
        let now = ctx.input(|i| i.time);
        let since = now - self.told_at;
        // At the same time again it is the ui after its logic: what that drew counts too.
        if !is_news && since > 0.0 && since < TELL_SECS {
            ctx.request_repaint_after_secs((TELL_SECS - since) as f32);
            return;
        }
        self.told_at = now;
        self.write_part();
        if is_news {
            self.common().main.request_repaint();
        }
    }

    /// Leaves what the widgets would save for the main window.
    fn write_part(&mut self) {
        let part = match Part::of(&self.desk, self.here) {
            Ok(part) => part,
            Err(e) => {
                log::warn!("ve_app: the widgets of a window are not saved: {e}");
                return;
            }
        };
        if part == self.told {
            return;
        }
        self.told.clone_from(&part);
        if let Some(room) = lock(&self.share.0.rooms).by_number.get_mut(&self.here.0) {
            room.part = part;
            room.told += 1;
        }
    }

    /// Puts this window's widgets into the saved layout. The main window saves them too, as they were told; at the app's
    /// end it does so first, and this window has the last word on its own.
    fn save_part(&mut self, storage: &mut dyn eframe::Storage) {
        self.write_part();
        let common = self.common();
        if !common.is_persisted {
            return;
        }
        let _saving = common.saving();
        let page = &self.share.0.page;
        let key = state::saved_key(common.scope.as_deref());
        let Some(json) = storage.get_string(&key) else {
            return;
        };
        let patched = serde_json::from_str::<Value>(&json).and_then(|mut saved| {
            let desk = saved["desks"]
                .get_mut(&page.owner)
                .and_then(|pages| pages.get_mut(&page.id));
            if let Some(desk) = desk {
                self.patch(desk);
            }
            serde_json::to_string(&saved)
        });
        match patched {
            Ok(json) => storage.set_string(&key, json),
            Err(e) => log::warn!("ve_app: the widgets of a window are not saved: {e}"),
        }
    }

    fn patch(&self, desk: &mut Value) {
        let here = |slot: &Value| {
            slot["frame"]["placement"]["viewport"].as_u64() == Some(u64::from(self.here.0))
        };
        let mut slots = self.told.slots.clone();
        let mut others = take_slots(desk);
        others.retain(|s| !here(s));
        add_slots(&mut slots, others);
        // Those left for this window are nobody's yet.
        let transit = self.share.0.docks.in_transit(|s| serde_json::to_value(s));
        for slot in transit {
            match slot {
                Ok(slot) if here(&slot) => add_slots(&mut slots, vec![slot]),
                Ok(_) => {}
                Err(e) => log::warn!("ve_app: a widget on its way is not saved: {e}"),
            }
        }
        slots.sort_by_key(|s| s["id"].as_u64());
        desk["widgets"]["slots"] = Value::Array(slots);
        if let Some(tree) = &self.told.tree {
            desk["extra"][self.here.0.to_string()] = tree.clone();
        }
        if let Err(e) = self.told.shown.add_to(desk) {
            log::warn!("ve_app: the order of a window's tabs is not saved: {e}");
        }
    }

    fn draw(&mut self, ui: &mut Ui) -> Vec<(SlotId, FrameAction)> {
        let mut picked = Vec::new();
        let moves = self.desk.widgets.moves(None);
        let cx = self.common().cx.clone();
        let rec = self.recorder.recorder();
        self.behavior.recorder = rec.cloned();
        let mut shared = Shared {
            cx: &cx,
            rec,
            behavior: &mut self.behavior,
            views: &mut NoViews,
            moves: &moves,
            desk: self.desk.serial,
        };
        let page = &self.share.0.page;
        let Desk {
            widgets,
            extra,
            shown,
            ..
        } = &mut self.desk;
        body::window_content(
            ui,
            page,
            widgets,
            body::Trees { extra, shown },
            self.here,
            &mut shared,
            &mut picked,
        );
        picked
    }

    fn draw_said(&mut self, ui: &Ui) {
        let now = ui.input(|i| i.time);
        self.said.take_if(|(_, until)| *until <= now);
        let Some((text, until)) = &self.said else {
            return;
        };
        egui::Area::new(egui::Id::unique(("ve_app::said", self.here.0)))
            .anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -8.0))
            .interactable(false)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| ui.label(text));
            });
        ui.ctx().request_repaint_after_secs((until - now) as f32);
    }

    /// One pass of its ui.
    fn pass(&mut self, ui: &mut Ui, window: &mut WindowFrame<'_>) {
        self.tell_hands(ui.ctx());
        // Only the first pass of a frame sees the request, a discarded one too.
        let is_asked = ui.input(|i| i.viewport().close_requested());
        if let Some(note) = self.shortcuts.take(ui.ctx()) {
            self.said = Some((note, ui.input(|i| i.time) + SAY_SECS));
        }
        let panel = egui::Frame::central_panel(ui.style()).inner_margin(0.0);
        let mut picked = egui::CentralPanel::default()
            .frame(panel)
            .show(ui, |ui| self.draw(ui))
            .inner;
        self.draw_said(ui);
        if let Some(id) = self.desk.widgets.alone_in(self.here) {
            self.desk.widgets.keep_window(ui.ctx(), id);
        }
        if is_asked {
            // Each closes as from its own menu, with the same question.
            let held = self.desk.widgets.iter();
            picked.extend(held.map(|s| (s.id, FrameAction::Close)));
        }
        for (id, action) in picked {
            self.apply(ui.ctx(), id, action);
        }
        self.open_picked();
        if self.leave() {
            self.is_done = true;
            if !is_asked {
                self.close(window);
            }
            return;
        }
        if is_asked {
            window.keep_open();
        }
        self.tell(ui.ctx());
    }
}

impl WindowApp for DeskWindow {
    fn logic(&mut self, ctx: &EguiContext, window: &mut WindowFrame<'_>) {
        if self.is_done {
            return;
        }
        if self.common().is_over() {
            if let Some(storage) = window.storage_mut() {
                self.save_part(storage);
            }
            self.close(window);
            return;
        }
        if self.share.0.docks.is_closed() {
            for id in self.desk.widgets.iter().map(|s| s.id).collect::<Vec<_>>() {
                self.desk.widgets.remove(id);
            }
            self.close(window);
            return;
        }
        if window.is_hidden(ctx) {
            self.recorder.hidden();
            ve_basics::hide_hover_links(ctx, window.viewport());
        }
        self.follow_look(ctx);
        self.take_in(ctx, window);
        let cx = self.common().cx.clone();
        for slot in self.desk.widgets.iter_mut() {
            slot.widget.logic(&cx);
        }
        if self.leave() {
            self.close(window);
        } else {
            self.tell_in_logic(ctx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, window: &mut WindowFrame<'_>) {
        if self.is_done {
            return;
        }
        let ctx = ui.ctx().clone();
        self.recorder.begin(
            &ctx,
            &self.title(),
            window.cpu_usage().map(Duration::from_secs_f32),
            Some(&|| window.refresh_hz()),
        );
        self.pass(ui, window);
        self.recorder.end(&ctx);
    }

    fn raw_input(&mut self, _ctx: &EguiContext, input: &mut egui::RawInput) {
        self.ime.filter(input);
        self.pinch.feed(input);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // A window that is done said its last word, or its widgets are in others.
        if !self.is_done {
            self.save_part(storage);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(name: &str, rss: u64) -> TrimReport {
        let part = PartTrim {
            name: name.to_owned(),
            before: 10,
            freed: 10,
            after: 0,
        };
        TrimReport {
            level: TrimLevel::Hidden,
            parts: vec![part],
            heap: None,
            rss_before: None,
            rss_after: Some(rss),
        }
    }

    #[test]
    fn only_answers_to_the_last_trim_count() {
        let trims = Trims::default();
        let old = trims.start();
        trims.answer(old, answer("old", 3));
        let new = trims.start();
        trims.answer(old, answer("late", 2));
        trims.answer(new, answer("new", 1));
        let mut report = TrimReport::new(TrimLevel::Hidden);
        trims.take_into(&mut report);
        let names: Vec<_> = report.parts.iter().map(|p| &*p.name).collect();
        assert_eq!(names, ["new"]);
        assert_eq!((report.freed(), report.rss_after), (10, Some(1)));

        trims.take_into(&mut report);
        assert_eq!(report.parts.len(), 1, "once");
        assert_eq!(report.rss_after, Some(1));
    }
}
