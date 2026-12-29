//! Widgets and the app's views as egui_tiles panes (WID-3, WID-12), each in its frame (FRM-7).

use egui::{Color32, Id, Rect, Response, Sense, Stroke, Ui, UiKind, WidgetText, vec2};
use egui_tiles::{
    Container, Linear, LinearDir, SimplificationOptions, TabState, Tile, TileId, Tiles, UiResponse,
};
use ve_basics::perf::Recorder;
use ve_frame::{FrameAction, Moves, Slot, SlotId, TileKey, ViewportSlot, WidgetFrame};
use ve_theme::{Tokens, UiExt};
use ve_widget::context::Context;
use ve_widget::{FrameSpec, Widget, WidgetInfo};

use crate::layout::Side;
use crate::nest;
use crate::owners::{self, Owners};
use crate::shown::{Fronts, Shown};
use crate::tab;

use crate::state::{Tree, Widgets};
use crate::views::{ViewTable, Views, can_leave_main_window};
use crate::widget_menu::Pick;

/// The tile settings that outlive a frame, and what was picked in an open-widget menu.
pub(crate) struct Behavior {
    pub(crate) cx: Context,
    /// Each widget's ui runs in a scope of it (WID-11); `None` in a frame that is not recorded.
    pub(crate) recorder: Option<Recorder>,
    pub(crate) simplification: SimplificationOptions,
    pub(crate) tab_bar_height: f32,
    pub(crate) gap_width: f32,
    pub(crate) widget_filter: fn(&WidgetInfo) -> bool,
    /// Draws over the widgets of each extra OS window (FRM-28).
    pub(crate) over_windows: Option<fn(&egui::Context)>,
    /// The app's views (WID-12).
    pub(crate) views: ViewTable,
    /// Picked in a menu this frame: open it in that OS window, in that tabs container or next to the others.
    pub(crate) open_request: Option<(Pick, Option<TileId>, ViewportSlot)>,
    /// The shell's scope (CHR-39), keeping its trees' ids apart from another shell's.
    pub(crate) scope: Option<String>,
    /// The owners of the open widgets and their bands (CHR-64), updated at the start of each frame.
    pub(crate) owners: Owners,
}

impl Behavior {
    pub(crate) fn new(
        cx: Context,
        widget_filter: fn(&WidgetInfo) -> bool,
        views: ViewTable,
        scope: Option<String>,
    ) -> Self {
        Self {
            cx,
            recorder: None,
            simplification: SimplificationOptions {
                prune_empty_tabs: true,
                prune_empty_containers: true,
                prune_single_child_tabs: false,
                prune_single_child_containers: true,
                all_panes_must_have_tabs: true,
                join_nested_linear_containers: false,
                ..Default::default()
            },
            tab_bar_height: ve_frame::HEADER_H,
            gap_width: 2.0,
            widget_filter,
            over_windows: None,
            views,
            open_request: None,
            scope,
            owners: Owners::default(),
        }
    }

    /// What the app draws over the widgets of the extra OS window `ui` is in.
    pub(crate) fn draw_over(&self, ui: &Ui) {
        if let Some(draw) = self.over_windows {
            draw(ui.ctx());
        }
    }

    /// Tab bar and simplification settings, for the Debug window.
    pub(crate) fn settings_ui(&mut self, ui: &mut Ui) {
        egui::Grid::new("ve_app_tiles_settings")
            .num_columns(2)
            .show(ui, |ui| {
                ui.label("All panes have tabs")
                    .on_hover_text("Every widget sits in a tab container, even when it is alone");
                ui.check(&mut self.simplification.all_panes_must_have_tabs, "");
                ui.end_row();

                ui.label("Join nested splits").on_hover_text(
                    "Merge a horizontal split inside a horizontal split (same for vertical)",
                );
                ui.check(&mut self.simplification.join_nested_linear_containers, "");
                ui.end_row();

                ui.label("Tab bar height")
                    .on_hover_text("Height of the bar with the tab titles, in points");
                ui.add(
                    egui::DragValue::new(&mut self.tab_bar_height)
                        .range(12.0..=64.0)
                        .suffix(" pt"),
                );
                ui.end_row();

                ui.label("Gap width")
                    .on_hover_text("Space between split tiles, in points");
                ui.add(
                    egui::DragValue::new(&mut self.gap_width)
                        .range(0.0..=20.0)
                        .suffix(" pt"),
                );
                ui.end_row();
            });
    }
}

/// The egui_tiles behavior of one frame for one OS window: draws the widgets and views in their frames, their
/// tab titles and the ➕ open-widget menu of each tab bar, and collects what the frames' menus picked.
pub(crate) struct Pass<'a> {
    pub(crate) behavior: &'a mut Behavior,
    pub(crate) views: &'a mut dyn Views,
    pub(crate) widgets: &'a mut Widgets,
    pub(crate) moves: &'a Moves,
    pub(crate) picked: &'a mut Vec<(SlotId, FrameAction)>,
    pub(crate) viewport: ViewportSlot,
    /// The desk ([`crate::state::Desk::serial`]).
    pub(crate) desk: u64,
    /// The tab bar's colours: the frame header's.
    pub(crate) bar: tab::BarLook,
    /// How many tabs the tab bar being drawn holds.
    pub(crate) bar_tabs: usize,
}

impl Pass<'_> {
    /// The owner band of `widget` in `ui`'s theme, with its tooltip (CHR-64).
    fn band(&self, ui: &Ui, widget: &dyn Widget) -> Option<(Color32, String)> {
        band(&self.behavior.owners, &*self.views, ui, widget)
    }

    /// The tab's tooltip: `says`, what the widget tells of itself, then what dragging does and whether it can close.
    fn tab_hover(
        &self,
        tiles: &Tiles<SlotId>,
        tile_id: TileId,
        response: Response,
        says: &[&str],
    ) -> Response {
        let drag = if self.busy(tiles, tile_id) {
            "Drag to move or split. Busy: can't be closed right now."
        } else {
            "Drag to move it or onto an edge to split the view. A middle click closes it"
        };
        tab::hover(response, says, drag)
    }

    fn busy(&self, tiles: &Tiles<SlotId>, tile_id: TileId) -> bool {
        match tiles.get(tile_id) {
            Some(Tile::Pane(id)) => self
                .widgets
                .get(*id)
                .is_some_and(|s| !s.widget.is_closeable()),
            _ => false,
        }
    }
}

impl egui_tiles::Behavior<SlotId> for Pass<'_> {
    fn pane_ui(&mut self, ui: &mut Ui, _tile_id: TileId, id: &mut SlotId) -> UiResponse {
        let scope = self.widgets.scope().to_owned();
        if let Some(slot) = self.widgets.get_mut(*id) {
            // Its own id wherever the tile goes: what the widget keeps by id, the keyboard focus too, moves with it.
            let own = egui::UiBuilder::new().scope_id(Id::unique(("ve_app_pane", id.0, &scope)));
            let shown = ui.scope_builder(own, |ui| {
                framed(
                    ui,
                    slot,
                    Drawn {
                        cx: &self.behavior.cx,
                        rec: self.behavior.recorder.as_ref(),
                        moves: self.moves,
                        views: &mut *self.views,
                        table: self.behavior.views,
                        scope: &scope,
                        desk: self.desk,
                        owners: &self.behavior.owners,
                    },
                    Seat::Tile,
                )
            });
            self.picked.extend(shown.inner.map(|a| (*id, a)));
        }
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, id: &SlotId) -> WidgetText {
        match self.widgets.get(*id) {
            Some(slot) => self.behavior.views.title(slot.widget.as_ref()),
            None => "closed".into(),
        }
    }

    fn on_tab_button(
        &mut self,
        tiles: &mut Tiles<SlotId>,
        tile_id: TileId,
        response: Response,
    ) -> Response {
        self.tab_hover(tiles, tile_id, response, &[])
    }

    fn is_tab_closable(&self, tiles: &Tiles<SlotId>, tile_id: TileId) -> bool {
        match tiles.get(tile_id) {
            Some(Tile::Pane(_)) => !self.busy(tiles, tile_id),
            Some(Tile::Container(_)) => false,
            None => true,
        }
    }

    fn on_tab_close(&mut self, tiles: &mut Tiles<SlotId>, tile_id: TileId) -> bool {
        // as its menu's Close, once the tiles are drawn: the widget may take the close over
        if let Some(Tile::Pane(id)) = tiles.get(tile_id) {
            self.picked.push((*id, FrameAction::Close));
        }
        false
    }

    fn tab_ui(
        &mut self,
        tiles: &mut Tiles<SlotId>,
        ui: &mut Ui,
        id: Id,
        tile_id: TileId,
        state: &TabState,
    ) -> Response {
        let widget = match tiles.get(tile_id) {
            Some(Tile::Pane(slot)) => self.widgets.get(*slot).map(|s| s.widget.as_ref()),
            _ => None,
        };
        let spec = widget.map(|w| match w.app_view() {
            Some(key) => self.views.frame_spec(key),
            None => w.frame_spec(),
        });
        let (led, icon) = spec.map_or((None, None), |spec| (spec.led, spec.icon));
        let band = widget.and_then(|w| self.band(ui, w));
        let title = self.tab_title_for_tile(tiles, tile_id).text().to_owned();
        let look = tab::Tab {
            title: &title,
            led: led.as_ref().map(|(s, why)| (*s, why.as_str())),
            icon: icon.as_ref(),
            band: band.as_ref().map(|(c, why)| (*c, why.as_str())),
            active: state.active,
            alone: self.bar_tabs <= 1,
            closable: state.closable,
            dragged: state.is_being_dragged,
            draggable: self.is_tile_draggable(tiles, tile_id),
        };
        let drawn = tab::show(ui, id, &look);
        if drawn.close && self.on_tab_close(tiles, tile_id) {
            tiles.remove(tile_id);
        }
        if drawn.on_part {
            return drawn.response;
        }
        let whole = drawn.is_cut.then_some(title.as_str());
        let state = led.as_ref().map(|(_, why)| why.as_str());
        let owner = band.as_ref().map(|(_, why)| why.as_str());
        let says: Vec<&str> = [whole, state, owner].into_iter().flatten().collect();
        self.tab_hover(tiles, tile_id, drawn.response, &says)
    }

    fn drag_ui(&mut self, tiles: &Tiles<SlotId>, ui: &mut Ui, tile_id: TileId) {
        let title = match tiles.get(tile_id) {
            Some(Tile::Pane(id)) => self.tab_title_for_pane(id),
            _ => "tiles".into(),
        };
        tab::drag_preview(ui, title.text());
    }

    /// The active widget's controls (its ⓘ, size switches, overflow warning and ☰, as its frame header
    /// would show them) and the ➕ open-widget menu, right to left.
    fn top_bar_right_ui(
        &mut self,
        tiles: &Tiles<SlotId>,
        ui: &mut Ui,
        tile_id: TileId,
        tabs: &egui_tiles::Tabs,
        _scroll_offset: &mut f32,
    ) {
        // Called before the bar's tabs are drawn: they read it.
        self.bar_tabs = tabs.children.len();
        let (filter, views) = (self.behavior.widget_filter, self.behavior.views);
        let active = tabs.active.and_then(|id| tiles.get(id));
        let alone = !matches!(active, Some(Tile::Pane(_)));
        // The controls and the ➕ are segments of one bar.
        let gap = std::mem::replace(&mut ui.spacing_mut().item_spacing.x, 0.0);
        tab::add_button(ui, alone, |ui| {
            if let Some(pick) = crate::widget_menu::ui(ui, filter, views, self.viewport) {
                self.behavior.open_request = Some((pick, Some(tile_id), self.viewport));
                ui.close_kind(UiKind::Menu);
            }
        });
        ui.spacing_mut().item_spacing.x = gap;
        let Some(Tile::Pane(slot_id)) = active else {
            return;
        };
        let scope = self.widgets.scope().to_owned();
        let Some(slot) = self.widgets.get_mut(*slot_id) else {
            return;
        };
        let spec = Spec::of(slot.widget.as_ref(), &*self.views, views, self.moves);
        let f = spec.frame(*slot_id, &scope);
        let width = f.controls_width(&slot.frame).min(ui.available_width());
        let (rect, _) = ui.allocate_exact_size(vec2(width, ui.available_height()), Sense::hover());
        let action = f.show_controls(ui, &mut slot.frame, rect);
        self.picked.extend(action.map(|a| (*slot_id, a)));
    }

    fn tab_bar_height(&self, _style: &egui::Style) -> f32 {
        self.behavior.tab_bar_height
    }

    fn tab_bar_color(&self, _visuals: &egui::Visuals) -> Color32 {
        self.bar.fill
    }

    fn tab_bar_hline_stroke(&self, _visuals: &egui::Visuals) -> Stroke {
        Stroke::new(1.0, self.bar.line)
    }

    fn gap_width(&self, _style: &egui::Style) -> f32 {
        self.behavior.gap_width
    }

    fn simplification_options(&self) -> SimplificationOptions {
        self.behavior.simplification
    }

    /// Ctrl+Tab is the app's own, and a terminal's while it has the keyboard.
    fn cycle_tabs_with_keyboard(&self) -> bool {
        false
    }
}

/// The owner band of `widget` (CHR-64) in `ui`'s theme, with its tooltip; `None` while the bands don't show.
fn band(
    owners: &Owners,
    views: &dyn Views,
    ui: &Ui,
    widget: &dyn Widget,
) -> Option<(Color32, String)> {
    let owner = owners::owner_of(widget, views)?;
    let color = owners.band(&owner, &Tokens::of_ui(ui).colors)?;
    Some((color, owners::why(&owner)))
}

/// What a frame needs to draw the widget or view in it, this frame.
pub(crate) struct Drawn<'a> {
    pub(crate) cx: &'a Context,
    pub(crate) rec: Option<&'a Recorder>,
    pub(crate) moves: &'a Moves,
    pub(crate) views: &'a mut dyn Views,
    pub(crate) table: ViewTable,
    /// The scope of the dock the widget is in: slots are numbered per dock, so an id needs both.
    pub(crate) scope: &'a str,
    /// The desk the widget is on ([`crate::state::Desk::serial`]).
    pub(crate) desk: u64,
    /// The owners of this frame's widgets ([`Behavior::owners`]).
    pub(crate) owners: &'a Owners,
}

/// Everything a widget's or view's frame shows around its body this frame: what [`Widget::frame_spec`] (or the
/// app's [`Views::frame_spec`]) gives, the title, and where its menu may move it.
pub(crate) struct Spec {
    view: Option<String>,
    title: String,
    base_title: &'static str,
    frame: FrameSpec,
    moves: Moves,
}

impl Spec {
    pub(crate) fn of(
        widget: &dyn Widget,
        views: &dyn Views,
        table: ViewTable,
        moves: &Moves,
    ) -> Self {
        let view = widget.app_view().map(str::to_owned);
        let frame = match &view {
            Some(key) => {
                let mut spec = views.frame_spec(key);
                if spec.about.is_empty() {
                    spec.about = table
                        .get(key)
                        .map_or_else(String::new, |v| v.about.to_owned());
                }
                spec
            }
            None => widget.frame_spec(),
        };
        let closeable = if widget.is_closeable() {
            Ok(())
        } else {
            Err("the widget is busy".to_owned())
        };
        Self {
            view,
            title: table.title(widget).text().to_owned(),
            base_title: table.base_title(widget),
            frame,
            moves: moves
                .clone()
                .close(closeable)
                .leave(can_leave_main_window(widget)),
        }
    }

    /// The frame of widget `id` in the dock scoped `scope`, without a body yet.
    pub(crate) fn frame(&self, id: SlotId, scope: &str) -> WidgetFrame<'_> {
        let spec = &self.frame;
        let mut f = WidgetFrame::new(&self.title)
            .id_salt(("ve_app", id.0, scope))
            .moves(&self.moves)
            .about(&spec.about)
            .scroll(spec.scroll)
            .flush(spec.flush);
        if let Some((status, why)) = &spec.led {
            f = f.led(*status, why);
        }
        if let Some(icon) = &spec.icon {
            f = f.icon(icon.clone());
        }
        if let Some(sizes) = spec.sizes {
            f = f.sizes(sizes);
        }
        if !spec.stats.is_empty() {
            let stats = &spec.stats;
            f = f.info(move |ui| {
                egui::Grid::new("ve_app_widget_stats")
                    .num_columns(2)
                    .show(ui, |ui| {
                        for (label, value) in stats {
                            ui.weak(label);
                            ui.label(value);
                            ui.end_row();
                        }
                    });
            });
        }
        f
    }
}

/// Where a frame is drawn, for [`framed`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Seat {
    /// A pane of a tile tree: the tab bar shows its LED, title and controls.
    Tile,
    /// A floating egui window, which the frame is.
    Floating,
    /// Alone in an OS window, filling it.
    Alone,
}

/// Draw a widget in its frame; an app view the same way, drawn by the app's [`Views`]. In a tile the frame
/// fills the pane without a border or a header of its own: the tab bar shows its LED, title and controls
/// ([`Pass::top_bar_right_ui`]). Floating, it is the whole window. Alone in an OS window, it fills that window
/// with its header.
pub(crate) fn framed(
    ui: &mut Ui,
    slot: &mut Slot<Box<dyn Widget>>,
    drawn: Drawn<'_>,
    seat: Seat,
) -> Option<FrameAction> {
    let Drawn {
        cx,
        rec,
        moves,
        views,
        table,
        scope,
        desk,
        owners,
    } = drawn;
    let spec = Spec::of(slot.widget.as_ref(), &*views, table, moves);
    let band = band(owners, &*views, ui, slot.widget.as_ref());
    let Slot {
        id, widget, frame, ..
    } = slot;
    let instance = id.0;
    let widget_id = Id::unique("ve_app_widget").with((id.0, scope));
    let placed = seat != Seat::Floating;
    let mut f = spec
        .frame(*id, scope)
        .fill(placed)
        .bare(placed)
        .header_shown(seat != Seat::Tile);
    if let Some((color, why)) = band {
        f = f.band(color, why);
    }
    let action = f
        .show_area(ui, frame, |ui, area| {
            // A part of a return's warming (CHR-32): the frame stays, the body may wait for a frame with room.
            ve_shell::resume::part(ui, widget_id, |ui| {
                let _g = rec.map(|r| r.scope_of(spec.base_title, instance));
                ve_frame::note_drawn(ui.ctx(), TileKey { desk, slot: *id });
                match &spec.view {
                    Some(key) => views.ui(key, ui),
                    None => widget.ui_sized(ui, cx, widget_id, area.size, area.height),
                }
            });
        })
        .action;
    if let Some(drawn) = frame.drawn_rect().filter(|_| !placed) {
        let header = Rect::from_min_size(drawn.min, vec2(drawn.width(), ve_frame::HEADER_H));
        ve_frame::note_header(ui, TileKey { desk, slot: *id }, header);
    }
    if let Some(mut other) = widget.replacement() {
        other.init(cx);
        if !frame.placement.viewport.is_main() {
            other.moved(ui.ctx());
        }
        *widget = other;
        ui.ctx().request_repaint();
    }
    action
}

/// Notes a click on a tab bar of `tree`, as drawn in `ui`, for the widget it shows: the bar is that widget's header.
fn note_headers(tree: &Tree, desk: u64, ui: &Ui) {
    for (id, tile) in tree.tiles.iter() {
        let Tile::Container(Container::Tabs(tabs)) = tile else {
            continue;
        };
        // a tab just brought to the front has a slot and no body laid out yet
        let slot = tabs.active.and_then(|pane| tree.tiles.get_pane(&pane));
        let (Some(slot), Some(whole)) = (slot, tree.tiles.rect(*id)) else {
            continue;
        };
        let bar = Rect::from_min_size(whole.min, vec2(whole.width(), ve_frame::HEADER_H));
        ve_frame::note_header(ui, TileKey { desk, slot: *slot }, bar);
    }
}

/// Draws `tree` in `ui`, its splits kept out of its tabs: those it came with before, one a drop made after. Where the
/// open tab is dragged out of its group, the one of `shown` before it opens.
pub(crate) fn show(tree: &mut Tree, shown: &Shown, pass: &mut Pass<'_>, ui: &mut Ui) {
    nest::flatten(tree, None);
    let dragged = tree.dragged_id(ui.ctx());
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let fronts = dragged.map(|_| Fronts::of(tree));
    tree.ui(pass, ui);
    note_headers(tree, pass.desk, ui);
    let drop = dragged
        .zip(pointer)
        .map(|(tile, at)| nest::Drop { tile, at });
    nest::flatten(tree, drop);
    if let Some(fronts) = fronts {
        fronts.mend(tree, shown);
    }
}

/// Make `tree` show exactly the widgets docked in `viewport`: tiles of widgets that left (popped out, sent
/// away, closed) go, widgets that arrived get a tab. `shown` is the desk's: where the open tab left, the last one shown
/// that is still there opens.
pub(crate) fn sync(tree: &mut Tree, shown: &mut Shown, widgets: &Widgets, viewport: ViewportSlot) {
    shown.note(tree);
    shown.retain(|id| widgets.get(id).is_some());
    let want = widgets.ids(viewport, false);
    let have: Vec<(TileId, SlotId)> = tree
        .tiles
        .iter()
        .filter_map(|(tile_id, tile)| match tile {
            Tile::Pane(id) => Some((*tile_id, *id)),
            Tile::Container(_) => None,
        })
        .collect();
    let gone: Vec<TileId> = have
        .iter()
        .filter(|(_, id)| !want.contains(id))
        .map(|(tile_id, _)| *tile_id)
        .collect();
    if !gone.is_empty() {
        let fronts = Fronts::of(tree);
        for tile_id in gone {
            tree.remove_recursively(tile_id);
        }
        fronts.mend(tree, shown);
    }
    for id in want {
        if !have.iter().any(|(_, h)| *h == id) {
            open(tree, id, None);
        }
    }
}

/// Insert `widget` as a tile of its own at `side` of everything `tree` shows, over `share` of the room: the tiles there
/// keep their tabs, splits and open tabs, and share the rest.
pub(crate) fn open_beside(tree: &mut Tree, widget: SlotId, side: Side, share: f32) {
    let Some(shown) = tree.root() else {
        return open(tree, widget, None);
    };
    let pane = tree.tiles.insert_pane(widget);
    let beside = tree.tiles.insert_tab_tile(vec![pane]);
    let (dir, children) = match side {
        Side::Left => (LinearDir::Horizontal, vec![beside, shown]),
        Side::Right => (LinearDir::Horizontal, vec![shown, beside]),
        Side::Top => (LinearDir::Vertical, vec![beside, shown]),
        Side::Bottom => (LinearDir::Vertical, vec![shown, beside]),
    };
    let mut split = Linear::new(dir, children);
    split.shares.set_share(beside, share);
    split.shares.set_share(shown, 1.0 - share);
    tree.root = Some(tree.tiles.insert_container(split));
}

/// Insert `widget` as a tab of `parent` (a tabs container) or next to the root's tabs, and activate it.
pub(crate) fn open(tree: &mut Tree, widget: SlotId, parent: Option<TileId>) {
    let pane = tree.tiles.insert_pane(widget);
    let target = parent.or(tree.root());
    match target.and_then(|id| tree.tiles.get_mut(id)) {
        Some(Tile::Container(egui_tiles::Container::Tabs(tabs))) => {
            tabs.add_child(pane);
            tabs.set_active(pane);
        }
        Some(Tile::Container(container)) => container.add_child(pane),
        // Empty tree (everything closed) or a lone pane as root: start a new tabs container.
        Some(Tile::Pane(_)) | None => {
            let mut children = vec![pane];
            if let Some(old_root) = tree.root() {
                children.insert(0, old_root);
            }
            let tabs = tree.tiles.insert_tab_tile(children);
            if let Some(Tile::Container(egui_tiles::Container::Tabs(t))) = tree.tiles.get_mut(tabs)
            {
                t.set_active(pane);
            }
            tree.root = Some(tabs);
        }
    }
}
