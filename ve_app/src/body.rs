//! The widgets as the chrome's body (`ve_shell::Body`): a desk of tiles per owner and page (WID-15,
//! WID-20), the page shown in the centre, the OS windows of every desk, the frames' menu picks, the Debug window's
//! tile sections, the widget actions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::{Context as EguiContext, Ui};
use egui_tiles::TileId;
use ve_basics::perf::Recorder;
use ve_basics::trim::{PartBytes, PartTrim, TrimLevel, TrimReport};
use ve_dash::{Message, Messages};
use ve_frame::{Applied, FrameAction, FrameState, Moves, Remote, SlotId, ViewportSlot};
use ve_shell::Body;
use ve_theme::Tone;
use ve_widget::context::Context;

use crate::layout::Side;
use crate::owners::owner_of;
use crate::shown::Shown;
use crate::state::{self, Desk, Desks, Layouts, Page, State, Tree, Widgets};
use crate::tiles::{self, Behavior, Drawn, Pass, Seat};
use crate::views::{View, ViewTable, Views};
use crate::widget_menu::Pick;
use crate::windows::{Common, MainShare};
use crate::{LOGIC_SCOPE, RESET_LAYOUT, actions, arrange, debug};

/// A menu pick of this frame, with the desk it belongs to.
struct Picked {
    page: Page,
    id: SlotId,
    action: FrameAction,
}

/// An open-widget menu pick of this frame: what, on which desk, in which tabs container and OS window.
struct Opened {
    page: Page,
    pick: Pick,
    parent: Option<TileId>,
    viewport: ViewportSlot,
}

/// The widgets as the chrome's body for one frame.
pub(crate) struct Tiles<'a> {
    pub(crate) cx: &'a Context,
    pub(crate) state: &'a mut State,
    pub(crate) behavior: &'a mut Behavior,
    pub(crate) layouts: &'a Layouts,
    pub(crate) views: &'a mut dyn Views,
    pub(crate) remote: Option<&'a mut (dyn Remote + 'static)>,
    pub(crate) messages: Messages,
    pub(crate) app_name: &'a str,
    /// Set when the other OS windows run by themselves.
    pub(crate) windows: Option<&'a Arc<Common>>,
    /// The desk shown: the owner in front, which the app sets, and the page, which the place hook moves.
    pub(crate) page: &'a mut Page,
    picked: Vec<Picked>,
    opened: Vec<Opened>,
}

/// What a desk's OS windows are drawn with: the frame's shared parts.
pub(crate) struct Shared<'p> {
    pub(crate) cx: &'p Context,
    pub(crate) rec: Option<&'p Recorder>,
    pub(crate) behavior: &'p mut Behavior,
    pub(crate) views: &'p mut dyn Views,
    pub(crate) moves: &'p Moves,
    /// The desk ([`Desk::serial`]).
    pub(crate) desk: u64,
}

impl Shared<'_> {
    /// What the frame of a widget in the dock scoped `scope` is drawn with.
    fn drawn<'d>(&'d mut self, scope: &'d str) -> Drawn<'d> {
        Drawn {
            cx: self.cx,
            rec: self.rec,
            moves: self.moves,
            views: &mut *self.views,
            table: self.behavior.views,
            scope,
            desk: self.desk,
            owners: &self.behavior.owners,
        }
    }
}

impl<'a> Tiles<'a> {
    #[expect(
        clippy::too_many_arguments,
        reason = "the shell's split borrows, gathered in one place"
    )]
    pub(crate) fn new(
        cx: &'a Context,
        state: &'a mut State,
        behavior: &'a mut Behavior,
        layouts: &'a Layouts,
        views: &'a mut dyn Views,
        remote: Option<&'a mut (dyn Remote + 'static)>,
        messages: Messages,
        app_name: &'a str,
        windows: Option<&'a Arc<Common>>,
        page: &'a mut Page,
    ) -> Self {
        Self {
            cx,
            state,
            behavior,
            layouts,
            views,
            remote,
            messages,
            app_name,
            windows,
            page,
            picked: Vec::new(),
            opened: Vec::new(),
        }
    }
}

/// The desk of `page`, made from its fresh layout the first time the page is seen, its widgets initialised.
pub(crate) fn desk<'s>(
    desks: &'s mut Desks,
    layouts: &Layouts,
    cx: &Context,
    page: &Page,
) -> &'s mut Desk {
    let pages = desks.0.entry(page.owner.clone()).or_default();
    let desk = pages.entry(page.id.clone()).or_insert_with(|| {
        let mut desk = Desk::new(page, layouts);
        for slot in desk.widgets.iter_mut() {
            slot.widget.init(cx);
        }
        desk
    });
    if desk.title != page.title && !page.title.is_empty() {
        desk.title.clone_from(&page.title);
    }
    desk
}

impl Body for Tiles<'_> {
    fn logic(&mut self, rec: Option<&Recorder>) {
        let _g = rec.map(|r| r.scope(LOGIC_SCOPE));
        self.meet_windows();
        for desk in self.state.desks.iter_mut() {
            for slot in desk.widgets.iter_mut() {
                slot.widget.logic(self.cx);
            }
        }
    }

    fn begin(&mut self, rec: Option<&Recorder>) {
        self.behavior.recorder = rec.cloned();
        let views = &*self.views;
        let seen: Vec<_> = self
            .state
            .desks
            .iter()
            .flat_map(Desk::slots)
            .filter_map(|s| owner_of(s.widget.as_ref(), views))
            .collect();
        self.behavior.owners.update(&seen);
        if self
            .windows
            .is_some_and(|w| w.set_owners(&self.behavior.owners))
        {
            for share in self.state.desks.iter().filter_map(|d| d.share.as_ref()) {
                share.wake_all();
            }
        }
    }

    fn place(&mut self, place: Option<(&str, &str)>) {
        let (id, title) = place.unwrap_or_default();
        if self.page.id != id || self.page.title != title {
            id.clone_into(&mut self.page.id);
            title.clone_into(&mut self.page.title);
        }
    }

    fn centre(&mut self, ui: &mut Ui, rec: Option<&Recorder>, free: bool) {
        let page = self.page.clone();
        let desk = desk(&mut self.state.desks, self.layouts, self.cx, &page);
        let moves = desk.widgets.moves(self.remote.as_deref());
        tiles::sync(
            &mut desk.tree,
            &mut desk.shown,
            &desk.widgets,
            ViewportSlot::MAIN,
        );
        let mut picked = Vec::new();
        if free {
            if desk.tree.is_empty() {
                empty_hint(ui);
            } else {
                let mut pass = Pass {
                    behavior: &mut *self.behavior,
                    views: &mut *self.views,
                    widgets: &mut desk.widgets,
                    moves: &moves,
                    picked: &mut picked,
                    viewport: ViewportSlot::MAIN,
                    desk: desk.serial,
                    bar: crate::tab::BarLook::of(ui),
                    bar_tabs: 0,
                };
                tiles::show(&mut desk.tree, &desk.shown, &mut pass, ui);
            }
        }
        let views = &mut *self.views;
        let table = self.behavior.views;
        let scope = desk.widgets.scope().to_owned();
        let serial = desk.serial;
        let floating = desk
            .widgets
            .show_windows(ui, ViewportSlot::MAIN, |ui, slot| {
                let drawn = Drawn {
                    cx: self.cx,
                    rec,
                    moves: &moves,
                    views: &mut *views,
                    table,
                    scope: &scope,
                    desk: serial,
                    owners: &self.behavior.owners,
                };
                tiles::framed(ui, slot, drawn, Seat::Floating)
            });
        picked.extend(floating);
        self.collect(&page, picked);
    }

    fn end(&mut self, ui: &mut Ui, rec: Option<&Recorder>) {
        // The other OS windows of every desk: each has tiles of its own or a widget alone, and lives while a
        // widget is in it.
        for page in self.state.desks.pages() {
            let Some(desk) = self.state.desks.get_mut(&page) else {
                continue;
            };
            let moves = desk.widgets.moves(self.remote.as_deref());
            let title = state::window_title(self.app_name, &desk.title);
            let mut shared = Shared {
                cx: self.cx,
                rec,
                behavior: &mut *self.behavior,
                views: &mut *self.views,
                moves: &moves,
                desk: desk.serial,
            };
            let mut picked = Vec::new();
            let mut opened = Vec::new();
            os_windows(
                ui,
                &page,
                desk,
                &title,
                &mut shared,
                &mut picked,
                &mut opened,
            );
            self.collect(&page, picked);
            self.opened.extend(opened);
        }

        for Picked { page, id, action } in std::mem::take(&mut self.picked) {
            self.apply(ui.ctx(), &page, id, action);
            if let Some(desk) = self.state.desks.get_mut(&page) {
                desk.refresh();
            }
        }
        for Opened {
            page,
            pick,
            parent,
            viewport,
        } in std::mem::take(&mut self.opened)
        {
            match pick {
                Pick::Widget(info) => self.open_registered(&page, info, parent, viewport),
                Pick::View(view) => self.open_view(&page, view.key, parent, viewport),
            }
        }
    }

    fn debug(&mut self, ui: &mut Ui) {
        let page = self.page.clone();
        let desk = desk(&mut self.state.desks, self.layouts, self.cx, &page);
        debug::debug(ui, &mut desk.tree, &mut desk.widgets, self.behavior);
    }

    fn action(&mut self, ctx: &EguiContext, id: &str) -> bool {
        let page = self.page.clone();
        if id == RESET_LAYOUT {
            self.reset_page(ctx);
            return true;
        }
        if let Some(key) = actions::opened_view(id) {
            self.open_view(&page, key, None, ViewportSlot::MAIN);
            return true;
        }
        match actions::open_widget_actions().iter().find(|w| w.id == id) {
            Some(w) => {
                self.open_registered(&page, w.info, None, ViewportSlot::MAIN);
                true
            }
            None => false,
        }
    }

    fn busy(&self) -> Vec<String> {
        let views = self.behavior.views;
        let mut busy: Vec<String> = self
            .state
            .desks
            .iter()
            .flat_map(|d| d.widgets.iter())
            .filter(|s| !s.widget.is_closeable())
            .map(|s| views.title(s.widget.as_ref()).text().to_owned())
            .collect();
        for share in self.state.desks.iter().filter_map(|d| d.share.as_ref()) {
            let others = share.docks().elsewhere(ViewportSlot::MAIN);
            busy.extend(
                others
                    .into_iter()
                    .filter(|r| !r.is_closeable)
                    .map(|r| r.title),
            );
        }
        busy
    }

    /// Every desk's widgets closed; the page shown opens its fresh layout again.
    fn reset(&mut self) {
        self.state.desks = Desks::default();
        desk(&mut self.state.desks, self.layouts, self.cx, self.page);
    }

    fn memory(&self, parts: &mut Vec<PartBytes>) {
        for slot in self.state.desks.iter().flat_map(|d| d.widgets.iter()) {
            let bytes = slot.widget.trim_bytes();
            if bytes > 0 {
                parts.push(PartBytes {
                    name: slot.widget.base_title().to_owned(),
                    bytes,
                });
            }
        }
    }

    /// The other OS windows trim too, after this returned: [`Self::trimmed_late`] adds what they gave back.
    fn trim(&mut self, level: TrimLevel, report: &mut TrimReport) {
        let serial = self.windows.map_or(0, |common| common.trims.start());
        for share in self.state.desks.iter().filter_map(|d| d.share.as_ref()) {
            share.trim(level, serial);
        }
        for slot in self
            .state
            .desks
            .iter_mut()
            .flat_map(|d| d.widgets.iter_mut())
        {
            trim_widget(slot.widget.as_mut(), report);
        }
    }

    fn trimmed_late(&mut self, report: &mut TrimReport) {
        if let Some(common) = self.windows {
            common.trims.take_into(report);
        }
    }
}

/// Trims `widget` at the report's level; it is in the report when it has something to drop.
pub(crate) fn trim_widget(widget: &mut dyn ve_widget::Widget, report: &mut TrimReport) {
    let before = widget.trim_bytes();
    let freed = widget.trim(report.level);
    if before > 0 || freed > 0 {
        report.add(PartTrim {
            name: widget.base_title().to_owned(),
            before,
            freed,
            after: widget.trim_bytes(),
        });
    }
}

/// The extra OS windows of a desk whose windows do not run by themselves: a tile grid each, or the widget alone in it.
fn os_windows(
    ui: &Ui,
    page: &Page,
    desk: &mut Desk,
    title: &str,
    shared: &mut Shared<'_>,
    picked: &mut Vec<(SlotId, FrameAction)>,
    opened: &mut Vec<Opened>,
) {
    let Desk {
        widgets,
        extra,
        shown,
        ..
    } = desk;
    let open = widgets.viewports();
    extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
    let closed = widgets.show_viewports(ui.ctx(), title, |widgets, ui, viewport| {
        let trees = Trees {
            extra: &mut *extra,
            shown: &mut *shown,
        };
        window_content(ui, page, widgets, trees, viewport, shared, picked);
        if let Some((pick, parent, viewport)) = shared.behavior.open_request.take() {
            opened.push(Opened {
                page: page.clone(),
                pick,
                parent,
                viewport,
            });
        }
    });
    picked.extend(closed);
}

/// The tiles of the extra OS window `viewport`, empty at first.
pub(crate) fn tree_in<'t>(
    extra: &'t mut BTreeMap<u32, Tree>,
    page: &Page,
    shell_scope: Option<&str>,
    viewport: ViewportSlot,
) -> &'t mut Tree {
    let id = || Desk::tree_id(shell_scope, &page.desk_name(), Some(viewport.0));
    let tree = extra.entry(viewport.0);
    tree.or_insert_with(|| Tree::empty(id()))
}

/// The tiles of a desk's extra OS windows, and the order the desk's tabs were shown in.
pub(crate) struct Trees<'t> {
    pub(crate) extra: &'t mut BTreeMap<u32, Tree>,
    pub(crate) shown: &'t mut Shown,
}

/// What fills one extra OS window: the widget alone in it, or its tiles and the widgets floating over them.
pub(crate) fn window_content(
    ui: &mut Ui,
    page: &Page,
    widgets: &mut Widgets,
    trees: Trees<'_>,
    viewport: ViewportSlot,
    shared: &mut Shared<'_>,
    picked: &mut Vec<(SlotId, FrameAction)>,
) {
    let scope = widgets.scope().to_owned();
    let scope = scope.as_str();
    if let Some(id) = widgets.alone_in(viewport) {
        if let Some(slot) = widgets.get_mut(id) {
            let drawn = shared.drawn(scope);
            picked.extend(tiles::framed(ui, slot, drawn, Seat::Alone).map(|a| (id, a)));
        }
        shared.behavior.draw_over(ui);
        return;
    }
    let Trees { extra, shown } = trees;
    let tree = tree_in(extra, page, shared.behavior.scope.as_deref(), viewport);
    tiles::sync(tree, shown, widgets, viewport);
    if !tree.is_empty() {
        let mut pass = Pass {
            behavior: &mut *shared.behavior,
            views: &mut *shared.views,
            widgets: &mut *widgets,
            moves: shared.moves,
            picked: &mut *picked,
            viewport,
            desk: shared.desk,
            bar: crate::tab::BarLook::of(ui),
            bar_tabs: 0,
        };
        tiles::show(tree, shown, &mut pass, ui);
    }
    let floating = widgets.show_windows(ui, viewport, |ui, slot| {
        tiles::framed(ui, slot, shared.drawn(scope), Seat::Floating)
    });
    picked.extend(floating);
    shared.behavior.draw_over(ui);
}

impl Tiles<'_> {
    /// What passes between the main window and those that run by themselves, once per frame.
    fn meet_windows(&mut self) {
        let Some(common) = self.windows else {
            return;
        };
        // A window takes its fonts from the main one, which has them once it drew.
        if common.main.cumulative_pass_nr() == 0 {
            return;
        }
        let is_new_look = common.see_look();
        for page in self.state.desks.pages() {
            let Some(desk) = self.state.desks.get_mut(&page) else {
                continue;
            };
            MainShare::spread(desk, &page, common);
            MainShare::receive(desk);
            if let Some(wanted) = desk.wanted.take() {
                desk.wanted = wanted.settle(desk, ViewportSlot::MAIN);
            }
            let Some(share) = &desk.share else {
                continue;
            };
            if is_new_look {
                share.wake_all();
            }
            share.set_title(&desk.title);
            if !desk.copies.is_empty() {
                share.docks().serve_remote(self.remote.as_deref_mut());
            }
            desk.refresh();
        }
    }

    /// Keep this frame's menu picks of `page`, and an open-widget pick its tab bars made.
    fn collect(&mut self, page: &Page, picked: Vec<(SlotId, FrameAction)>) {
        self.picked
            .extend(picked.into_iter().map(|(id, action)| Picked {
                page: page.clone(),
                id,
                action,
            }));
        if let Some((pick, parent, viewport)) = self.behavior.open_request.take() {
            self.opened.push(Opened {
                page: page.clone(),
                pick,
                parent,
                viewport,
            });
        }
    }

    /// The page shown back to its fresh layout: its widgets closed, each as from its own menu, the default ones opened
    /// again. Those that stay, busy or to ask first, keep their places; the default ones come beside them.
    fn reset_page(&mut self, ctx: &EguiContext) {
        let views = self.behavior.views;
        let desk = desk(&mut self.state.desks, self.layouts, self.cx, self.page);
        let mut stay = BTreeSet::new();
        for slot in desk.widgets.iter_mut() {
            match may_go(slot.widget.as_mut(), views, ctx) {
                Ok(true) => {}
                Ok(false) => {
                    stay.insert(slot.id);
                }
                Err(why) => {
                    stay.insert(slot.id);
                    self.messages.push(Message::new(Tone::Warn, why));
                }
            }
        }
        let others = desk.share.as_ref().filter(|_| !desk.copies.is_empty());
        if let Some(share) = others {
            share.close_widgets();
        } else if stay.is_empty() {
            self.state.desks.remove(self.page);
            self.desk_of(&self.page.clone());
            return;
        }
        arrange::cut(desk, &stay);
        let fresh = Desk::new(self.page, self.layouts);
        let scope = self.layouts.scope.as_deref();
        let name = self.page.desk_name();
        arrange::add_beside(desk, fresh, scope, &name, |w| w.init(self.cx));
        for id in stay {
            bring_forward(desk, id);
        }
        ctx.request_repaint();
    }

    /// The desk of `page`, made when it is new.
    fn desk_of(&mut self, page: &Page) -> &mut Desk {
        desk(&mut self.state.desks, self.layouts, self.cx, page)
    }

    /// Open a registered widget on `page` in `viewport`, in the tabs container `parent` or next to the others.
    fn open_registered(
        &mut self,
        page: &Page,
        info: &'static ve_widget::WidgetInfo,
        parent: Option<TileId>,
        viewport: ViewportSlot,
    ) {
        let mut widget = (info.spawn_fn)();
        widget.init(self.cx);
        open_in(self.desk_of(page), widget, parent, viewport);
    }

    /// Open the app's view `key` on `page` in `viewport`, in the tabs container `parent` or next to the others;
    /// when it is open on that page already, bring it forward where it is.
    fn open_view(
        &mut self,
        page: &Page,
        key: &str,
        parent: Option<TileId>,
        viewport: ViewportSlot,
    ) {
        let desk = self.desk_of(page);
        open_view_in(desk, key, parent, viewport);
    }

    /// Carry out what a widget's menu on `page` picked.
    fn apply(&mut self, ctx: &EguiContext, page: &Page, id: SlotId, action: FrameAction) {
        let Some(desk) = self.state.desks.get_mut(page) else {
            return;
        };
        match desk.widgets.apply(id, action) {
            Applied::Moved | Applied::Gone | Applied::Tidy(_) => {}
            Applied::Opened(viewport) => {
                if let Some(share) = &desk.share {
                    share.open(viewport);
                }
            }
            Applied::Close => {
                if let Err(why) = close(desk, id, self.behavior.views, ctx) {
                    self.messages.push(Message::new(Tone::Warn, why));
                }
            }
            Applied::Send(machine) => {
                let Some(remote) = self.remote.as_deref_mut() else {
                    return;
                };
                match leaves(desk, id, self.behavior.views, ctx) {
                    Ok(true) => {}
                    Ok(false) => return,
                    Err(why) => {
                        self.messages.push(Message::new(Tone::Warn, why));
                        return;
                    }
                }
                let sent = desk.widgets.send(id, &machine, remote, pack);
                self.messages.push(match sent {
                    Ok(()) => Message::new(Tone::Good, format!("Widget sent to {machine}")),
                    Err(e) => {
                        Message::new(Tone::Crit, format!("Widget not sent to {machine}: {e}"))
                    }
                });
            }
        }
    }
}

/// Whether the person may take `widget` away now: not one that takes that over ([`ve_widget::Widget::close_asked`]).
/// `Err` says why a busy one stays.
fn may_go(
    widget: &mut dyn ve_widget::Widget,
    views: ViewTable,
    ctx: &EguiContext,
) -> Result<bool, String> {
    if !widget.is_closeable() {
        let title = views.title(widget);
        return Err(format!("{} stays open: the widget is busy", title.text()));
    }
    Ok(!widget.close_asked(ctx))
}

/// [`may_go`] of the widget `id`; one that asks first comes to the front to do so.
pub(crate) fn leaves(
    desk: &mut Desk,
    id: SlotId,
    views: ViewTable,
    ctx: &EguiContext,
) -> Result<bool, String> {
    let Some(slot) = desk.widgets.get_mut(id) else {
        return Ok(false);
    };
    let is_going = may_go(slot.widget.as_mut(), views, ctx)?;
    if !is_going {
        bring_forward(desk, id);
        ctx.request_repaint();
    }
    Ok(is_going)
}

/// Closes the widget `id`, unless it asks first. `Err` says why a busy one stays, which its window's close button
/// can't tell.
pub(crate) fn close(
    desk: &mut Desk,
    id: SlotId,
    views: ViewTable,
    ctx: &EguiContext,
) -> Result<(), String> {
    if leaves(desk, id, views, ctx)? {
        desk.widgets.remove(id);
    }
    Ok(())
}

/// The title of `widget` and what is saved of it, for another machine.
#[expect(
    clippy::borrowed_box,
    reason = "the dock hands out the widget as it holds it"
)]
pub(crate) fn pack(widget: &Box<dyn ve_widget::Widget>) -> Result<(String, String), String> {
    if crate::restore::is_unread(widget.as_ref()) {
        return Err(ve_i18n::t!("unread-stays"));
    }
    let json = serde_json::to_string(widget).map_err(|e| e.to_string())?;
    Ok((widget.widget_text().text().to_owned(), json))
}

/// Add `widget` (initialised) to `desk` in `viewport`, in the tabs container `parent` or next to the others.
pub(crate) fn open_in(
    desk: &mut Desk,
    widget: Box<dyn ve_widget::Widget>,
    parent: Option<TileId>,
    viewport: ViewportSlot,
) {
    let mut frame = FrameState::default();
    frame.placement.viewport = viewport;
    let id = desk.widgets.add_with(widget, frame);
    if let Some(tree) = tree_of(desk, viewport) {
        tiles::open(tree, id, parent);
    }
}

/// Open `widget` (initialised) in `desk`'s main window as a tile of its own at `side` of the others, over `share` of the
/// room; brought forward where one of its type, or the same app view, is open.
pub(crate) fn open_beside_in(
    desk: &mut Desk,
    widget: Box<dyn ve_widget::Widget>,
    side: Side,
    share: f32,
) {
    let same = |w: &dyn ve_widget::Widget| {
        w.typetag_name() == widget.typetag_name() && w.app_view() == widget.app_view()
    };
    if !reveal_in(desk, same) {
        let id = desk.widgets.add_with(widget, FrameState::default());
        tiles::open_beside(&mut desk.tree, id, side, share);
    }
}

/// Open the app's view `key` in `desk`, or bring it forward where it is.
pub(crate) fn open_view_in(
    desk: &mut Desk,
    key: &str,
    parent: Option<TileId>,
    viewport: ViewportSlot,
) {
    if !reveal_in(desk, |w| w.app_view() == Some(key)) {
        open_in(desk, View::boxed(key), parent, viewport);
    }
}

/// Makes the tab of the first widget of `desk` that `matches` the active one of its tile; one that floats or is
/// alone in its OS window stays as it is. A window that runs by itself does it on its next frame, and comes to the front.
/// Whether there is such a widget.
pub(crate) fn reveal_in(desk: &mut Desk, matches: impl Fn(&dyn ve_widget::Widget) -> bool) -> bool {
    let found = desk.widgets.iter().find(|s| matches(s.widget.as_ref()));
    if let Some(id) = found.map(|s| s.id) {
        bring_forward(desk, id);
        return true;
    }
    let mut copies = desk.copies.values().flat_map(|c| c.desk.widgets.iter());
    let elsewhere = copies.find(|s| matches(s.widget.as_ref()));
    elsewhere
        .zip(desk.share.as_ref())
        .is_some_and(|(slot, share)| share.docks().bring_to_front(slot.id).is_some())
}

/// Makes the tab of the widget `id` the active one of its tile, when it is in one.
pub(crate) fn bring_forward(desk: &mut Desk, id: SlotId) {
    let Some(placement) = desk.widgets.get(id).map(|s| s.frame.placement) else {
        return;
    };
    if placement.floating || placement.alone {
        return;
    }
    if let Some(tree) = tree_of(desk, placement.viewport) {
        tree.make_active(|_, tile| matches!(tile, egui_tiles::Tile::Pane(p) if *p == id));
    }
}

/// The tile tree of an OS window of `desk`, while it has one.
pub(crate) fn tree_of(desk: &mut Desk, viewport: ViewportSlot) -> Option<&mut Tree> {
    match viewport.is_main() {
        true => Some(&mut desk.tree),
        false => desk.extra.get_mut(&viewport.0),
    }
}

fn empty_hint(ui: &mut Ui) {
    ui.centered_and_justified(|ui| {
        ui.weak("No widgets open. View → Open widget adds one.");
    });
}
