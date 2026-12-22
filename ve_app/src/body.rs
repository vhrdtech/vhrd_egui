//! The widgets as the chrome's body (`ve_shell::Body`): a desk of tiles per page (WID-15), the page shown in the
//! centre, the OS windows of every page, the frames' menu picks, the Debug window's tile sections, the widget
//! actions.

use std::collections::BTreeMap;

use egui::Ui;
use egui_tiles::TileId;
use ve_basics::perf::Recorder;
use ve_basics::trim::{PartBytes, PartTrim, TrimLevel, TrimReport};
use ve_dash::{Message, Messages};
use ve_frame::{Applied, FrameAction, FrameState, Moves, Remote, SlotId, ViewportSlot};
use ve_shell::Body;
use ve_theme::Tone;
use ve_widget::context::Context;

use crate::owners::owner_of;
use crate::state::{Desk, Layouts, State, Tree};
use crate::tiles::{self, Behavior, Drawn, Pass, Seat};
use crate::views::{View, Views};
use crate::widget_menu::Pick;
use crate::{LOGIC_SCOPE, RESET_LAYOUT, actions, debug};

/// The page the centre shows: its place id (`""` in an app without pages) and title.
#[derive(Clone, Default)]
pub(crate) struct Page {
    pub(crate) id: String,
    pub(crate) title: String,
}

/// A menu pick of this frame, with the page whose desk it belongs to.
struct Picked {
    page: String,
    id: SlotId,
    action: FrameAction,
}

/// An open-widget menu pick of this frame: what, on which page, in which tabs container and OS window.
struct Opened {
    page: String,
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
    /// The page shown; the place hook moves it.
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
    desks: &'s mut BTreeMap<String, Desk>,
    layouts: &Layouts,
    cx: &Context,
    page: &Page,
) -> &'s mut Desk {
    let desk = desks.entry(page.id.clone()).or_insert_with(|| {
        let mut desk = Desk::new(&page.id, &page.title, layouts);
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
        for desk in self.state.desks.values_mut() {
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
            .values()
            .flat_map(|d| d.widgets.iter())
            .filter_map(|s| owner_of(s.widget.as_ref(), views))
            .collect();
        self.behavior.owners.update(&seen);
    }

    fn place(&mut self, place: Option<(&str, &str)>) {
        let (id, title) = place.unwrap_or_default();
        if self.page.id != id || self.page.title != title {
            *self.page = Page {
                id: id.to_owned(),
                title: title.to_owned(),
            };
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
        let floating = desk
            .widgets
            .show_windows(ui, ViewportSlot::MAIN, |ui, slot| {
                let drawn = Drawn {
                    cx: self.cx,
                    rec,
                    moves: &moves,
                    views: &mut *views,
                    table,
                    scope: self.behavior.scope.as_deref(),
                    owners: &self.behavior.owners,
                };
                tiles::framed(ui, slot, drawn, Seat::Floating)
            });
        picked.extend(floating);
        self.collect(&page.id, picked);
    }

    fn end(&mut self, ui: &mut Ui, rec: Option<&Recorder>) {
        // The other OS windows of every page: each has tiles of its own or a widget alone, and lives while a
        // widget is in it.
        let pages: Vec<String> = self.state.desks.keys().cloned().collect();
        for page in pages {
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
            self.apply(&page, id, action);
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
        let page = self.page.id.clone();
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
            .values()
            .flat_map(|d| d.widgets.iter())
            .filter(|s| !s.widget.is_closeable())
            .map(|s| views.title(s.widget.as_ref()).text().to_owned())
            .collect()
    }

    /// Every page's widgets closed; the page shown opens its fresh layout again.
    fn reset(&mut self) {
        self.state.desks.clear();
        desk(&mut self.state.desks, self.layouts, self.cx, self.page);
    }

    fn memory(&self, parts: &mut Vec<PartBytes>) {
        for slot in self.state.desks.values().flat_map(|d| d.widgets.iter()) {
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
            .values_mut()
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

/// The extra OS windows of one page's desk: a tile grid each, or the widget alone in it.
fn os_windows(
    ui: &Ui,
    page: &str,
    desk: &mut Desk,
    title: &str,
    shared: &mut Shared<'_>,
    picked: &mut Vec<(SlotId, FrameAction)>,
    opened: &mut Vec<Opened>,
) {
    let Desk { widgets, extra, .. } = desk;
    let open = widgets.viewports();
    extra.retain(|n, _| open.contains(&ViewportSlot(*n)));
    let scope = shared.behavior.scope.clone();
    let scope = scope.as_deref();
    widgets.show_viewports(ui.ctx(), title, |widgets, ui, viewport| {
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
            return;
        }
        let tree = extra
            .entry(viewport.0)
            .or_insert_with(|| Tree::empty(Desk::tree_id(scope, page, Some(viewport.0))));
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
                page: page.to_owned(),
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
    });
}

impl Tiles<'_> {
    /// Keep this frame's menu picks of `page`, and an open-widget pick its tab bars made.
    fn collect(&mut self, page: &str, picked: Vec<(SlotId, FrameAction)>) {
        self.picked
            .extend(picked.into_iter().map(|(id, action)| Picked {
                page: page.to_owned(),
                id,
                action,
            }));
        if let Some((pick, parent, viewport)) = self.behavior.open_request.take() {
            self.opened.push(Opened {
                page: page.to_owned(),
                pick,
                parent,
                viewport,
            });
        }
    }

    /// The page shown back to its fresh layout: its widgets closed, the default ones opened again.
    fn reset_page(&mut self) {
        self.state.desks.remove(&self.page.id);
        desk(&mut self.state.desks, self.layouts, self.cx, self.page);
    }

    /// The desk of `page`, made when it is new.
    fn desk_of(&mut self, page: &str) -> &mut Desk {
        let page = match page == self.page.id {
            true => self.page.clone(),
            false => Page {
                id: page.to_owned(),
                title: String::new(),
            },
        };
        desk(&mut self.state.desks, self.layouts, self.cx, &page)
    }

    /// Open a registered widget on `page` in `viewport`, in the tabs container `parent` or next to the others.
    fn open_registered(
        &mut self,
        page: &str,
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
    fn open_view(&mut self, page: &str, key: &str, parent: Option<TileId>, viewport: ViewportSlot) {
        let desk = self.desk_of(page);
        open_view_in(desk, key, parent, viewport);
    }

    /// Carry out what a widget's menu on `page` picked.
    fn apply(&mut self, page: &str, id: SlotId, action: FrameAction) {
        let Some(desk) = self.state.desks.get_mut(page) else {
            return;
        };
        match desk.widgets.apply(id, action) {
            Applied::Moved | Applied::Gone | Applied::Tidy(_) => {}
            Applied::Close => {
                let closeable = desk.widgets.get(id).map(|s| s.widget.is_closeable());
                if closeable == Some(true) {
                    desk.widgets.remove(id);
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

/// Open the app's view `key` in `desk`, or bring it forward where it is.
pub(crate) fn open_view_in(
    desk: &mut Desk,
    key: &str,
    parent: Option<TileId>,
    viewport: ViewportSlot,
) {
    let open = desk
        .widgets
        .iter()
        .find(|s| s.widget.app_view() == Some(key))
        .map(|s| (s.id, s.frame.placement));
    let Some((id, placement)) = open else {
        open_in(desk, View::boxed(key), parent, viewport);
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
fn tree_of(desk: &mut Desk, viewport: ViewportSlot) -> Option<&mut Tree> {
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
