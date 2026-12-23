//! The widgets as the chrome's body (`ve_shell::Body`): a desk of tiles per owner and page (WID-15,
//! WID-20), the page shown in the centre, the OS windows of every desk, the frames' menu picks, the Debug window's
//! tile sections, the widget actions.

use egui::{Context as EguiContext, Ui};
use egui_tiles::TileId;
use ve_basics::perf::Recorder;
use ve_basics::trim::{PartBytes, PartTrim, TrimLevel, TrimReport};
use ve_dash::{Message, Messages};
use ve_frame::{Applied, FrameAction, FrameState, Moves, Remote, SlotId, ViewportSlot};
use ve_shell::Body;
use ve_theme::Tone;
use ve_widget::context::Context;

use crate::ViewTable;
use crate::layout::Side;
use crate::owners::owner_of;
use crate::state::{Desk, Desks, Layouts, Page, State, Tree};
use crate::tiles::{self, Behavior, Drawn, Pass, Seat};
use crate::views::{View, Views};
use crate::widget_menu::Pick;
use crate::{LOGIC_SCOPE, RESET_LAYOUT, actions, debug};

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
    /// The desk shown: the owner in front, which the app sets, and the page, which the place hook moves.
    pub(crate) page: &'a mut Page,
    picked: Vec<Picked>,
    opened: Vec<Opened>,
}

/// What a desk's OS windows are drawn with: the frame's shared parts.
struct Shared<'p> {
    cx: &'p Context,
    rec: Option<&'p Recorder>,
    behavior: &'p mut Behavior,
    views: &'p mut dyn Views,
    moves: &'p Moves,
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
            .flat_map(|d| d.widgets.iter())
            .filter_map(|s| owner_of(s.widget.as_ref(), views))
            .collect();
        self.behavior.owners.update(&seen);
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
        tiles::sync(&mut desk.tree, &desk.widgets, ViewportSlot::MAIN);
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
                    bar: crate::tab::BarLook::of(ui),
                    bar_tabs: 0,
                };
                tiles::show(&mut desk.tree, &mut pass, ui);
            }
        }
        let views = &mut *self.views;
        let table = self.behavior.views;
        let scope = desk.widgets.scope().to_owned();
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
            let title = match desk.title.as_str() {
                "" => self.app_name.to_owned(),
                t => format!("{} · {t}", self.app_name),
            };
            let mut shared = Shared {
                cx: self.cx,
                rec,
                behavior: &mut *self.behavior,
                views: &mut *self.views,
                moves: &moves,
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

    fn action(&mut self, id: &str) -> bool {
        let page = self.page.clone();
        if id == RESET_LAYOUT {
            self.reset_page();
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
        self.state
            .desks
            .iter()
            .flat_map(|d| d.widgets.iter())
            .filter(|s| !s.widget.is_closeable())
            .map(|s| views.title(s.widget.as_ref()).text().to_owned())
            .collect()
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

    fn trim(&mut self, level: TrimLevel, report: &mut TrimReport) {
        for slot in self
            .state
            .desks
            .iter_mut()
            .flat_map(|d| d.widgets.iter_mut())
        {
            let before = slot.widget.trim_bytes();
            let freed = slot.widget.trim(level);
            if before > 0 || freed > 0 {
                report.add(PartTrim {
                    name: slot.widget.base_title().to_owned(),
                    before,
                    freed,
                    after: slot.widget.trim_bytes(),
                });
            }
        }
    }
}

/// The extra OS windows of one desk: a tile grid each, or the widget alone in it.
fn os_windows(
    ui: &Ui,
    page: &Page,
    desk: &mut Desk,
    title: &str,
    shared: &mut Shared<'_>,
    picked: &mut Vec<(SlotId, FrameAction)>,
    opened: &mut Vec<Opened>,
) {
    let Desk { widgets, extra, .. } = desk;
    let open = widgets.viewports();
    extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
    let shell_scope = shared.behavior.scope.clone();
    let scope = widgets.scope().to_owned();
    let scope = scope.as_str();
    let closed = widgets.show_viewports(ui.ctx(), title, |widgets, ui, viewport| {
        if let Some(id) = widgets.alone_in(viewport) {
            if let Some(slot) = widgets.get_mut(id) {
                let drawn = Drawn {
                    cx: shared.cx,
                    rec: shared.rec,
                    moves: shared.moves,
                    views: &mut *shared.views,
                    table: shared.behavior.views,
                    scope,
                    owners: &shared.behavior.owners,
                };
                picked.extend(tiles::framed(ui, slot, drawn, Seat::Alone).map(|a| (id, a)));
            }
            shared.behavior.draw_over(ui);
            return;
        }
        let tree = extra.entry(viewport.0).or_insert_with(|| {
            let scope = shell_scope.as_deref();
            Tree::empty(Desk::tree_id(scope, &page.desk_name(), Some(viewport.0)))
        });
        tiles::sync(tree, widgets, viewport);
        if !tree.is_empty() {
            let mut pass = Pass {
                behavior: &mut *shared.behavior,
                views: &mut *shared.views,
                widgets: &mut *widgets,
                moves: shared.moves,
                picked: &mut *picked,
                viewport,
                bar: crate::tab::BarLook::of(ui),
                bar_tabs: 0,
            };
            tiles::show(tree, &mut pass, ui);
        }
        if let Some((pick, parent, viewport)) = shared.behavior.open_request.take() {
            opened.push(Opened {
                page: page.clone(),
                pick,
                parent,
                viewport,
            });
        }
        let table = shared.behavior.views;
        let floating = widgets.show_windows(ui, viewport, |ui, slot| {
            let drawn = Drawn {
                cx: shared.cx,
                rec: shared.rec,
                moves: shared.moves,
                views: &mut *shared.views,
                table,
                scope,
                owners: &shared.behavior.owners,
            };
            tiles::framed(ui, slot, drawn, Seat::Floating)
        });
        picked.extend(floating);
        shared.behavior.draw_over(ui);
    });
    picked.extend(closed);
}

impl Tiles<'_> {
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

    /// The page shown back to its fresh layout: its widgets closed, the default ones opened again.
    fn reset_page(&mut self) {
        self.state.desks.remove(self.page);
        desk(&mut self.state.desks, self.layouts, self.cx, self.page);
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
            Applied::Close => {
                if let Err(why) = close(desk, id, self.behavior.views, ctx) {
                    self.messages.push(Message::new(Tone::Warn, why));
                }
            }
            Applied::Send(machine) => {
                let Some(remote) = self.remote.as_deref_mut() else {
                    return;
                };
                let sent = desk.widgets.send(id, &machine, remote, |w| {
                    let json = serde_json::to_string(w).map_err(|e| e.to_string())?;
                    Ok((w.widget_text().text().to_owned(), json))
                });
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

/// Closes the widget `id`, unless it takes that over ([`ve_widget::Widget::close_asked`]): then it comes to the front
/// to ask. `Err` says why a busy one stays, which its window's close button can't tell.
pub(crate) fn close(
    desk: &mut Desk,
    id: SlotId,
    views: ViewTable,
    ctx: &EguiContext,
) -> Result<(), String> {
    let Some(slot) = desk.widgets.get_mut(id) else {
        return Ok(());
    };
    if !slot.widget.is_closeable() {
        let title = views.title(slot.widget.as_ref());
        return Err(format!("{} stays open: the widget is busy", title.text()));
    }
    if slot.widget.close_asked(ctx) {
        bring_forward(desk, id);
        ctx.request_repaint();
    } else {
        desk.widgets.remove(id);
    }
    Ok(())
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
/// alone in its OS window stays as it is. Whether there is such a widget.
pub(crate) fn reveal_in(desk: &mut Desk, matches: impl Fn(&dyn ve_widget::Widget) -> bool) -> bool {
    let found = desk.widgets.iter().find(|s| matches(s.widget.as_ref()));
    let Some(id) = found.map(|s| s.id) else {
        return false;
    };
    bring_forward(desk, id);
    true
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
