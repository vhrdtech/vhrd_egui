//! The board on the screen.

use std::collections::BTreeMap;

use egui::accesskit::Role;
use egui::containers::scroll_area::{DragScroll, ScrollSource};
use egui::style::ScrollAnimation;
use egui::{
    CursorIcon, EventFilter, FocusDirection, Id, Key, Modifiers, Popup, Pos2, Rect, Response,
    ScrollArea, Sense, SetOpenCommand, Ui, UiBuilder, Vec2, WidgetInfo, vec2,
};
use ve_board::{
    Area, BlockId, BlockRef, Board, Cell, Change, Direction, Editor, Event, Geometry, KindId,
    Place, Point, Pt, Refusal, Spot, Where, shown_columns,
};
use ve_i18n::t;
use ve_theme::motion::{self, Glide, Motion};
use ve_theme::{Tip, Tokens, UiExt as _};

use crate::hand::{Drag, cursor, sides_at};
use crate::tools::{Act, Held, kinds_menu};
use crate::{Style, paint, words};

/// A block as the app draws it.
#[derive(Debug)]
pub struct Shown<'a, D> {
    /// Its id.
    pub id: &'a BlockId,
    /// The name of its kind, one the app knows.
    pub kind: &'a KindId,
    /// What the app keeps in it.
    pub data: &'a D,
    /// The place for what is in it. Its size changes once, when a drag has ended and the block has come to rest.
    pub rect: Rect,
    /// The board is being edited: nothing in the block takes a click.
    pub is_editing: bool,
}

/// What happened on a board this frame.
#[derive(Clone, Debug)]
pub struct BoardResponse {
    /// The board's own.
    pub response: Response,
    /// What is different on the board.
    pub events: Vec<Event>,
    /// The block whose settings were asked for. The app asks the person and does [`Change::SetData`].
    pub settings: Option<BlockId>,
    /// Why something was not done; the board has said it to the person too.
    pub refused: Option<Refusal>,
}

/// A sentence that stays for a while.
#[derive(Clone, Debug)]
struct Said {
    text: String,
    /// egui's input time when it goes.
    until: f64,
}

/// The layout of a narrow tile.
#[derive(Clone, Debug)]
struct Packed {
    revision: u64,
    columns: u32,
    areas: Vec<Area>,
}

/// The view of one board: its mode, the picked block and the block in the hand. Keep one with the app's state for each
/// board on the screen; the board itself is the [`Editor`]'s.
#[derive(Clone, Debug)]
pub struct BoardView {
    id: Id,
    style: Style,
    title: Option<String>,
    is_editing: bool,
    selected: Option<BlockId>,
    drag: Option<Drag>,
    said: Option<Said>,
    /// The size given to what is in each block.
    given: BTreeMap<BlockId, Vec2>,
    packed: Option<Packed>,
    /// The width and columns of the frame before: another width is no motion of the blocks.
    shape: Option<(f32, u32)>,
    /// A block to scroll to and to pick in the next frame.
    reveal: Option<BlockId>,
    /// Where the menu of a new block was opened.
    adding: Option<Spot>,
}

/// What the parts of one frame share.
struct Frame<'a> {
    tokens: &'a Tokens,
    /// The top left of the board on the screen.
    origin: Pos2,
    geometry: Geometry,
    /// Blocks jump to their places: the tile has another width.
    is_new_shape: bool,
    /// Why nothing can be moved or stretched now.
    fixed: Option<String>,
}

impl Frame<'_> {
    fn rect(&self, at: Place) -> Rect {
        match at {
            Place::Cells(area) => {
                let r = self.geometry.rect(area);
                Rect::from_min_size(self.origin + vec2(r.x, r.y), vec2(r.w, r.h))
            }
            Place::Points(f) => Rect::from_min_size(
                self.origin + vec2(f.x.get(), f.y.get()),
                vec2(f.w.get(), f.h.get()),
            ),
        }
    }
}

/// What the blocks of one frame asked for.
struct Asked<D> {
    acts: Vec<Act<D>>,
    step: Option<(BlockId, Direction, bool)>,
    undo: Option<bool>,
    /// Tab, or with Shift `false`, was pressed on this block.
    tab: Option<(BlockId, bool)>,
    /// The keyboard asked for the menu of this block.
    menu: Option<BlockId>,
    said: Option<String>,
}

impl BoardView {
    /// A view in use. Two boards on the screen need two salts.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id: Id::unique("ve_board_ui").with(id_salt),
            style: Style::default(),
            title: None,
            is_editing: false,
            selected: None,
            drag: None,
            said: None,
            given: BTreeMap::new(),
            packed: None,
            shape: None,
            reveal: None,
            adding: None,
        }
    }

    /// Other sizes and distances.
    #[must_use]
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// What the board shows, for a screen reader.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Whether the board is being edited.
    pub fn is_editing(&self) -> bool {
        self.is_editing
    }

    /// Begins or ends editing. Beginning remembers the board for [`Editor::revert`].
    pub fn set_editing<D: Clone + PartialEq>(&mut self, editor: &mut Editor<D>, on: bool) {
        if on && !self.is_editing {
            editor.begin();
        }
        self.is_editing = on;
        self.drag = None;
        self.said = None;
        if !on {
            self.selected = None;
        }
    }

    /// The block picked last while editing.
    pub fn selected(&self) -> Option<&BlockId> {
        self.selected.as_ref()
    }

    /// Whether a block is in the hand.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// The widget of block `id` while editing, to ask egui about its focus.
    pub fn block_id(&self, id: &BlockId) -> Id {
        self.id.with(("block", id.as_str()))
    }

    /// Does `change` as the hand would: a new block is picked and scrolled to, and a reason is said on the board.
    pub fn change<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        change: &Change<D>,
    ) -> Vec<Event> {
        self.try_change(ui, editor, change).unwrap_or_default()
    }

    fn try_change<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        change: &Change<D>,
    ) -> Result<Vec<Event>, Refusal> {
        ui.ctx().request_repaint();
        match editor.change(change) {
            Ok(done) => {
                if let Some(text) = words::notes(editor, &done.notes) {
                    self.say(ui, text);
                }
                if let Some(id) = done.added() {
                    self.reveal = Some(id.clone());
                }
                Ok(done.events)
            }
            Err(refused) => {
                self.say(ui, words::refusal(editor, &refused));
                Err(refused)
            }
        }
    }

    /// Takes the last step back and shows what came back.
    pub fn undo<D: Clone + PartialEq>(&mut self, editor: &mut Editor<D>) -> Vec<Event> {
        let events = editor.undo().unwrap_or_default();
        self.reveal_first(&events);
        events
    }

    /// Does the step again that was taken back last, and shows it.
    pub fn redo<D: Clone + PartialEq>(&mut self, editor: &mut Editor<D>) -> Vec<Event> {
        let events = editor.redo().unwrap_or_default();
        self.reveal_first(&events);
        events
    }

    fn reveal_first(&mut self, events: &[Event]) {
        self.reveal = events.iter().find_map(|e| match e {
            Event::Added { id, .. }
            | Event::Placed { id, .. }
            | Event::DataSet { id }
            | Event::Locked { id, .. } => Some(id.clone()),
            Event::Removed { .. } | Event::Reordered { .. } | Event::PageSet { .. } => None,
        });
    }

    fn say(&mut self, ui: &Ui, text: String) {
        let until = ui.input(|i| i.time) + f64::from(self.style.say_secs);
        self.said = Some(Said { text, until });
    }

    /// Draws the board into the space that is left and takes the input. `content` draws what is in each block that is in
    /// sight, in a `Ui` of the block's own; a block of a kind the app does not know says so instead.
    pub fn show<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        editor: &mut Editor<D>,
        mut content: impl FnMut(&mut Ui, Shown<'_, D>),
    ) -> BoardResponse {
        let outer = ui.available_rect_before_wrap();
        let mut answer = BoardResponse {
            response: ui.interact(outer, self.id, Sense::hover()),
            events: Vec::new(),
            settings: None,
            refused: None,
        };
        let title = self.title.clone().unwrap_or_else(|| t!("board"));
        answer
            .response
            .widget_info(|| WidgetInfo::labeled(Role::Group, true, &title));
        if !ui.is_rect_visible(outer) {
            // Out of sight: nothing is drawn, nothing moves, and what was in the hand goes back.
            self.drag = None;
            ui.allocate_rect(outer, Sense::hover());
            return answer;
        }
        let is_free = matches!(editor.board(), Board::Free(_));
        let mut source = ScrollSource::default();
        if self.is_editing {
            source.drag = DragScroll::Never;
        }
        ScrollArea::new([is_free, true])
            .id_salt(self.id)
            .auto_shrink(false)
            .content_margin(0.0)
            .scroll_source(source)
            .show_viewport(ui, |ui, viewport| {
                self.board(ui, viewport, editor, &mut content, &mut answer)
            });
        self.speak(ui, editor, outer);
        answer
    }

    /// Says what the block in the hand does, or what was said last.
    fn speak<D: Clone + PartialEq>(&mut self, ui: &mut Ui, editor: &Editor<D>, outer: Rect) {
        let preview = self.drag.as_ref().and_then(|d| d.preview.as_ref());
        let live = preview.and_then(|p| match &p.refused {
            Some(refused) => Some(words::refusal(editor, refused)),
            None => words::notes(editor, &p.notes),
        });
        let now = ui.input(|i| i.time);
        self.said.take_if(|s| s.until <= now);
        let text = live.or_else(|| {
            let said = self.said.as_ref()?;
            ui.ctx().request_repaint_after(
                std::time::Duration::try_from_secs_f64(said.until - now).ok()?,
            );
            Some(said.text.clone())
        });
        if let Some(text) = text {
            let tokens = Tokens::of_ui(ui);
            paint::say(ui, &tokens, outer, &text);
        }
    }

    /// The board inside its scroll area.
    fn board<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        viewport: Rect,
        editor: &mut Editor<D>,
        content: &mut impl FnMut(&mut Ui, Shown<'_, D>),
        answer: &mut BoardResponse,
    ) {
        let tokens = Tokens::of_ui(ui);
        let frame = self.frame(ui, editor, &tokens);
        self.follow(ui, editor, &frame, viewport, answer);

        let places = self.places(editor, frame.geometry.columns);
        let rows = places.iter().filter_map(|p| {
            if let Place::Cells(a) = p {
                Some(a.bottom())
            } else {
                None
            }
        });
        let spare = if self.is_editing {
            self.style.spare_rows
        } else {
            0
        };
        let rows = rows.max().unwrap_or(0) + spare;
        let size = match editor.board() {
            Board::Grid(_) => vec2(frame.geometry.width, frame.geometry.height(rows)),
            Board::Free(f) => vec2(f.size.w.get(), f.size.h.get()),
        };
        // The ground takes the rest of the tile, so a click under the last block adds one there too.
        ui.expand_to_include_rect(Rect::from_min_size(frame.origin, size));
        let ground = Rect::from_min_size(frame.origin, size.max(viewport.size()));

        let mut asked = Asked {
            acts: Vec::new(),
            step: None,
            undo: None,
            tab: None,
            menu: None,
            said: None,
        };
        if self.is_editing {
            self.ground(
                ui,
                editor,
                &frame,
                (ground, size, rows),
                &places,
                &mut asked,
            );
        }
        if editor.board().is_empty() {
            self.say_empty(ui, viewport.translate(frame.origin.to_vec2()));
        }
        self.blocks(ui, editor, &frame, &places, content, &mut asked);
        if let Some(preview) = self.drag.as_ref().and_then(|d| d.preview.as_ref()) {
            paint::guides(ui.painter(), &tokens, frame.origin, &preview.guides);
        }
        if self.is_editing {
            self.undo_keys(ui, editor, ground, &mut asked);
        }
        self.do_asked(ui, editor, asked, answer);
    }

    /// How the board lies in this tile.
    fn frame<'a, D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &Editor<D>,
        tokens: &'a Tokens,
    ) -> Frame<'a> {
        let width = ui.available_width();
        let (of, row) = match editor.board() {
            Board::Grid(g) => (g.columns, g.row),
            Board::Free(_) => (1, Pt(1)),
        };
        let columns = shown_columns(of, width, self.style.cell_min);
        let is_new_shape = self.shape.replace((width, columns)) != Some((width, columns));
        let is_packed = columns != of;
        if is_packed {
            self.drag = None;
        }
        Frame {
            tokens,
            origin: ui.max_rect().min,
            geometry: Geometry {
                width,
                columns,
                row,
                gap: self.style.gap,
            },
            is_new_shape,
            fixed: is_packed.then(|| t!("packed", columns = of)),
        }
    }

    /// Where every block stands now: as letting go would leave them while one is in the hand.
    fn places<D: Clone + PartialEq>(&mut self, editor: &Editor<D>, columns: u32) -> Vec<Place> {
        if let Some(preview) = self.drag.as_ref().and_then(|d| d.preview.as_ref()) {
            return preview.places.clone();
        }
        let is_packed = matches!(editor.board(), Board::Grid(g) if g.columns != columns);
        if !is_packed {
            self.packed = None;
            return editor.board().blocks().map(|b| b.at).collect();
        }
        let revision = editor.revision();
        let packed = self
            .packed
            .take()
            .filter(|p| p.revision == revision && p.columns == columns)
            .unwrap_or_else(|| {
                let areas = editor.packed(columns).unwrap_or_default();
                Packed {
                    revision,
                    columns,
                    areas,
                }
            });
        let places = packed.areas.iter().map(|&a| a.into()).collect();
        self.packed = Some(packed);
        places
    }

    /// The block in the hand goes with the pointer, is let go, or goes back on Esc.
    fn follow<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        frame: &Frame<'_>,
        viewport: Rect,
        answer: &mut BoardResponse,
    ) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        let ctx = ui.ctx().clone();
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            || !drag.is_on(editor.revision())
        {
            return;
        }
        let widget = self.block_id(&drag.id);
        let (at, is_free_hand) = ui.input(|i| (i.pointer.latest_pos(), i.modifiers.alt));
        if let Some(at) = at {
            let reach = (!is_free_hand).then_some(Pt(self.style.reach));
            drag.follow(editor, &frame.geometry, at - frame.origin, reach);
        }
        if ctx.drag_stopped_id() == Some(widget) {
            if let Some(change) = drag.change() {
                match editor.change(&change) {
                    Ok(done) => answer.events.extend(done.events),
                    Err(refused) => {
                        self.say(ui, words::refusal(editor, &refused));
                        answer.refused = Some(refused);
                    }
                }
            }
        } else if ctx.is_being_dragged(widget) {
            ctx.set_cursor_icon(if drag.sides.is_some() {
                cursor(drag.sides)
            } else {
                CursorIcon::Grabbing
            });
            if let Some(at) = at {
                self.scroll_at_edge(ui, viewport.translate(frame.origin.to_vec2()), at);
            }
            self.drag = Some(drag);
        }
    }

    /// Scrolls while a block is held near the edge of the view, faster the nearer it is.
    fn scroll_at_edge(&self, ui: &Ui, seen: Rect, at: Pos2) {
        let edge = self.style.scroll_edge.max(1.0);
        let push = |at: f32, low: f32, high: f32| {
            let into = (low + edge - at).max(0.0) - (at - (high - edge)).max(0.0);
            (into / edge).clamp(-1.0, 1.0)
        };
        let push = vec2(
            push(at.x, seen.left(), seen.right()),
            push(at.y, seen.top(), seen.bottom()),
        );
        if push != Vec2::ZERO {
            let dt = ui.input(|i| i.stable_dt).min(0.1);
            ui.scroll_with_delta_animation(
                push * self.style.scroll_speed * dt,
                ScrollAnimation::none(),
            );
            ui.ctx().request_repaint();
        }
    }

    /// The empty part of the board while editing: marks, and a plus where a click puts a new block.
    fn ground<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        editor: &Editor<D>,
        frame: &Frame<'_>,
        (ground, size, rows): (Rect, Vec2, u32),
        places: &[Place],
        asked: &mut Asked<D>,
    ) {
        let t = frame.tokens;
        let response = ui.interact(ground, self.id.with("ground"), Sense::CLICK);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, t!("add-here")));
        match editor.board() {
            Board::Grid(_) => paint::cells(ui.painter(), t, frame.origin, &frame.geometry, rows),
            Board::Free(f) => paint::page(
                ui.painter(),
                t,
                Rect::from_min_size(frame.origin, size),
                f.step.get(),
            ),
        }
        if let Some(why) = &frame.fixed {
            if response.clicked() {
                asked.said = Some(why.clone());
            }
            return;
        }
        let is_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
        if !is_open || response.clicked() {
            // While the menu is open the plus stays where it was opened.
            let at = response.hover_pos().filter(|_| self.drag.is_none());
            self.adding = at.and_then(|at| spot_at(editor.board(), frame, at, places));
            if self.adding.is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        }
        let Some(spot) = self.adding else { return };
        let mark = match spot {
            Spot::Cell(c) => frame.rect(Area::new(c.x, c.y, 1, 1).into()),
            Spot::Point(p) => {
                Rect::from_min_size(frame.origin + vec2(p.x.get(), p.y.get()), Vec2::splat(24.0))
            }
        };
        paint::plus(ui, t, mark);
        let menu = Popup::menu(&response)
            .open_memory(response.clicked().then_some(SetOpenCommand::Bool(true)))
            .at_pointer_fixed()
            .show(|ui| kinds_menu(ui, editor));
        if let Some(kind) = menu.and_then(|r| r.inner) {
            self.adding = None;
            asked
                .acts
                .push(Act::Do(Change::add(kind, Where::Spot(spot))));
        }
    }

    fn say_empty(&self, ui: &mut Ui, seen: Rect) {
        let hint = if self.is_editing {
            t!("empty-edit")
        } else {
            t!("empty-use")
        };
        let middle = Rect::from_center_size(seen.center(), vec2(seen.width(), 40.0));
        ui.scope_builder(UiBuilder::new().max_rect(middle).id_salt("empty"), |ui| {
            ui.vertical_centered(|ui| {
                ui.label(t!("empty"));
                ui.muted_label(hint);
            });
        });
    }

    fn blocks<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        editor: &Editor<D>,
        frame: &Frame<'_>,
        places: &[Place],
        content: &mut impl FnMut(&mut Ui, Shown<'_, D>),
        asked: &mut Asked<D>,
    ) {
        let board = editor.board();
        if self.given.len() > board.len() {
            self.given.retain(|id, _| board.block(id).is_some());
        }
        let mut order: Vec<usize> = (0..board.len()).collect();
        if matches!(board, Board::Grid(_)) {
            // In reading order, which is that of Tab; the one in the hand over all others.
            order.sort_by_key(|&i| match places.get(i) {
                Some(Place::Cells(a)) => (a.y, a.x),
                _ => (0, 0),
            });
            if let Some(held) = self
                .drag
                .as_ref()
                .and_then(|d| order.iter().position(|&i| is_block(board, i, &d.id)))
            {
                let held = order.remove(held);
                order.push(held);
            }
        }
        for i in order {
            if let (Some(block), Some(&at)) = (board.get(i), places.get(i)) {
                self.block(ui, editor, frame, &block, at, content, asked);
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one call, from the loop over the blocks"
    )]
    fn block<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        editor: &Editor<D>,
        frame: &Frame<'_>,
        block: &BlockRef<'_, D>,
        at: Place,
        content: &mut impl FnMut(&mut Ui, Shown<'_, D>),
        asked: &mut Asked<D>,
    ) {
        let held = self.drag.as_ref().filter(|d| d.id == *block.id);
        let is_held = held.is_some();
        let target = frame.rect(at);
        // A block that moves on a grid hangs at the pointer, over the ghost of where it will stand.
        let in_hand = held
            .filter(|d| d.sides.is_none() && matches!(at, Place::Cells(_)))
            .map(|d| d.by);
        let glide = Glide::new(self.id.with(("glide", block.id.as_str())))
            .within(frame.origin)
            .secs(Motion::of_ui(ui).panel_secs / motion::slow_factor(ui.ctx()));
        let rect = match in_hand {
            Some(by) => {
                paint::ghost(ui.painter(), frame.tokens, target);
                glide
                    .jump(true)
                    .rect(ui, frame.rect(block.at).translate(by))
            }
            None => {
                let is_free = matches!(at, Place::Points(_));
                glide
                    .jump(frame.is_new_shape || (is_held && is_free))
                    .rect(ui, target)
            }
        };
        let room = match (
            self.given.get(block.id),
            self.drag.is_some() || glide.is_moving(ui),
        ) {
            (Some(&given), true) if !frame.is_new_shape => given,
            _ => {
                self.given.insert(block.id.clone(), target.size());
                target.size()
            }
        };
        let name = words::kind_name(editor, block.kind);
        if ui.is_rect_visible(rect) {
            self.content(
                ui,
                editor,
                frame,
                block,
                (rect, room, is_held),
                &name,
                content,
            );
        }
        if self.is_editing {
            let held = Held {
                editor,
                block,
                name: &name,
                fixed: frame.fixed.as_deref(),
            };
            self.edit_block(ui, &held, rect, at, asked);
        }
    }

    /// The card and what is in it, in the size it was given last and cut at the edge of the block.
    #[expect(clippy::too_many_arguments, reason = "one call, split from `block`")]
    fn content<D: Clone + PartialEq>(
        &self,
        ui: &mut Ui,
        editor: &Editor<D>,
        frame: &Frame<'_>,
        block: &BlockRef<'_, D>,
        (rect, room, is_held): (Rect, Vec2, bool),
        name: &str,
        content: &mut impl FnMut(&mut Ui, Shown<'_, D>),
    ) {
        let is_known = editor.kinds().get(block.kind).is_some();
        let has_card = self.style.card || !is_known;
        if has_card {
            paint::card(ui.painter(), frame.tokens, rect, is_held);
        }
        let padding = if has_card { self.style.padding } else { 0.0 };
        let inner = Rect::from_min_size(rect.min, room).shrink(padding);
        let inner = Rect::from_min_size(inner.min, inner.size().max(Vec2::splat(1.0)));
        let builder = UiBuilder::new()
            .max_rect(inner)
            .scope_id(self.id.with(("content", block.id.as_str())));
        let mut child = ui.new_child(builder);
        child.shrink_clip_rect(rect);
        if self.is_editing {
            // What is in the block keeps its look and takes neither clicks nor the keyboard.
            child.visuals_mut().disabled_alpha = 1.0;
            child.disable();
        }
        if is_known {
            let shown = Shown {
                id: block.id,
                kind: block.kind,
                data: block.data,
                rect: inner,
                is_editing: self.is_editing,
            };
            content(&mut child, shown);
        } else {
            child.strong(t!("unknown-title", kind = name));
            child.muted_label(t!("unknown"));
        }
    }

    /// The hand on one block: press, drag, keys, tools.
    fn edit_block<D: Clone + PartialEq>(
        &mut self,
        ui: &mut Ui,
        held: &Held<'_, D>,
        rect: Rect,
        at: Place,
        asked: &mut Asked<D>,
    ) {
        let block = held.block;
        let id = block.id;
        let t = Tokens::of_ui(ui);
        let mut r = ui.interact(rect, self.block_id(id), Sense::click_and_drag());
        r.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                words::block(held.name, at, block.locked),
            )
        });
        let is_in_hand = self.drag.as_ref().is_some_and(|d| d.id == *id);
        if self.reveal.as_ref() == Some(id) {
            self.reveal = None;
            ui.scroll_to_rect(rect, None);
            r.request_focus();
            self.selected = Some(id.clone());
        }
        if r.clicked() || r.drag_started() {
            r.request_focus();
        }
        if r.gained_focus() {
            self.selected = Some(id.clone());
            if !is_in_hand && !r.is_pointer_button_down_on() {
                ui.scroll_to_rect(rect, None);
            }
        }
        if self.drag.is_none() {
            let sides = r
                .hover_pos()
                .and_then(|p| sides_at(rect, p, self.style.grip));
            if r.hovered() {
                let icon = if block.locked || held.fixed.is_some() {
                    CursorIcon::NotAllowed
                } else {
                    cursor(sides)
                };
                ui.ctx().set_cursor_icon(icon);
            }
            if r.drag_started() {
                self.take(ui, held, rect, asked);
            } else {
                r = Tip::new(held.name)
                    .text(t!("block-tip"))
                    .foot(Some(t!("block-tip.keys")))
                    .show(r);
            }
        }
        let is_picked = self.selected.as_ref() == Some(id);
        paint::edge(ui.painter(), &t, rect, is_picked || is_in_hand, r.hovered());
        // Also in a drag: Esc gives up the drag alone, not the picked block.
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            tab: true,
            escape: true,
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, filter));
        if r.has_focus() && self.drag.is_none() {
            keys(ui, &r, id, asked);
        }
        let is_menu_asked = asked.menu.take_if(|m| m == id).is_some();
        Popup::context_menu(&r).show(|ui| held.menu(ui, &mut asked.acts));
        if ui.is_rect_visible(rect) && !is_in_hand {
            ui.push_id(("tools", id.as_str()), |ui| {
                held.tools(ui, rect, is_menu_asked, &mut asked.acts)
            });
        }
        if block.locked {
            paint::lock(ui, &t, rect);
        }
    }

    /// Takes a block into the hand, or says why not.
    fn take<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        held: &Held<'_, D>,
        rect: Rect,
        asked: &mut Asked<D>,
    ) {
        let block = held.block;
        let Some(press) = ui.input(|i| i.pointer.press_origin()) else {
            return;
        };
        let sides = sides_at(rect, press, self.style.grip);
        let is_known = held.editor.kinds().get(block.kind).is_some();
        asked.said = if let Some(why) = held.fixed {
            Some(why.to_owned())
        } else if block.locked {
            Some(words::refusal(
                held.editor,
                &Refusal::Locked(block.id.clone()),
            ))
        } else if sides.is_some() && !is_known {
            Some(words::refusal(
                held.editor,
                &Refusal::UnknownKind(block.kind.clone()),
            ))
        } else {
            None
        };
        if asked.said.is_none() {
            let from = press - ui.max_rect().min;
            self.said = None;
            self.drag = Some(Drag::new(
                block.id.clone(),
                sides,
                from,
                block.at,
                held.editor.revision(),
            ));
            ui.ctx().request_repaint();
        }
    }

    /// Undo and redo by key, for the board the keyboard or the pointer is on.
    fn undo_keys<D: Clone + PartialEq>(
        &self,
        ui: &Ui,
        editor: &Editor<D>,
        ground: Rect,
        asked: &mut Asked<D>,
    ) {
        if self.drag.is_some() {
            return;
        }
        let focused = ui.memory(|m| m.focused());
        let is_ours = match focused {
            Some(focused) => editor
                .board()
                .blocks()
                .any(|b| self.block_id(b.id) == focused),
            None => ui.rect_contains_pointer(ground),
        };
        if !is_ours {
            return;
        }
        let redo = Modifiers::COMMAND | Modifiers::SHIFT;
        ui.input_mut(|i| {
            // The one with Shift first: the other would take it too.
            if i.consume_key(redo, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y) {
                asked.undo = Some(false);
            } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                asked.undo = Some(true);
            }
        });
    }

    fn do_asked<D: Clone + PartialEq>(
        &mut self,
        ui: &Ui,
        editor: &mut Editor<D>,
        asked: Asked<D>,
        answer: &mut BoardResponse,
    ) {
        if let Some(text) = asked.said {
            self.say(ui, text);
        }
        let mut changes = Vec::new();
        for act in asked.acts {
            match act {
                Act::Settings(id) => {
                    let kind = editor
                        .board()
                        .block(&id)
                        .and_then(|b| editor.kinds().get(b.kind));
                    if kind.is_some_and(|k| k.has_settings()) {
                        answer.settings = Some(id);
                    } else {
                        let name = words::block_name(editor, &id);
                        self.say(ui, t!("settings-entry.none", name = name));
                    }
                }
                Act::Do(change) => changes.push(change),
            }
        }
        if let Some((id, way, is_size)) = asked.step {
            let is_packed = matches!(editor.board(), Board::Grid(g) if self.shape.is_some_and(|(_, c)| c != g.columns));
            let by = match editor.board() {
                Board::Free(f) if !ui.input(|i| i.modifiers.command) => Pt(f.step.0.max(1)),
                _ => Pt(1),
            };
            let change = if is_size {
                editor.board().step_size(&id, way, by)
            } else {
                editor.board().step(editor.kinds(), &id, way, by)
            };
            match change {
                _ if is_packed => {
                    if let Board::Grid(g) = editor.board() {
                        let columns = g.columns;
                        self.say(ui, t!("packed", columns = columns));
                    }
                }
                Ok(change) => {
                    changes.push(change);
                    self.reveal = Some(id);
                }
                Err(refused) => {
                    self.say(ui, words::refusal(editor, &refused));
                    answer.refused = Some(refused);
                }
            }
        }
        if let Some((id, forward)) = asked.tab {
            match next_block(editor, &id, forward) {
                Some(next) => self.reveal = Some(next),
                None => {
                    let way = if forward {
                        FocusDirection::Next
                    } else {
                        FocusDirection::Previous
                    };
                    ui.memory_mut(|m| m.move_focus(way));
                }
            }
            ui.ctx().request_repaint();
        }
        for change in changes {
            let next = match &change {
                Change::Remove { id } => {
                    next_block(editor, id, true).or_else(|| next_block(editor, id, false))
                }
                Change::SetLocked { id, .. }
                | Change::SetLayer { id, .. }
                | Change::Stretch { id, .. } => Some(id.clone()),
                _ => None,
            };
            match self.try_change(ui, editor, &change) {
                Ok(events) => {
                    if next.is_some() {
                        self.reveal = next;
                    }
                    answer.events.extend(events);
                }
                Err(refused) => answer.refused = Some(refused),
            }
        }
        match asked.undo {
            Some(true) => answer.events.extend(self.undo(editor)),
            Some(false) => answer.events.extend(self.redo(editor)),
            None => return,
        }
        ui.ctx().request_repaint();
    }
}

/// The block after `id` in the order of Tab, or the one before.
fn next_block<D: Clone + PartialEq>(
    editor: &Editor<D>,
    id: &BlockId,
    forward: bool,
) -> Option<BlockId> {
    let mut order: Vec<_> = editor.board().blocks().collect();
    order.sort_by_key(|b| match b.at {
        Place::Cells(a) => (a.y, a.x),
        Place::Points(_) => (0, 0),
    });
    let at = order.iter().position(|b| b.id == id)?;
    let next = if forward { at + 1 } else { at.checked_sub(1)? };
    order.get(next).map(|b| b.id.clone())
}

fn is_block<D>(board: &Board<D>, index: usize, id: &BlockId) -> bool {
    board.get(index).is_some_and(|b| b.id == id)
}

/// Where a click at `at` puts a new block: the empty cell or the place on the page. `None` over a block or outside.
fn spot_at<D>(board: &Board<D>, frame: &Frame<'_>, at: Pos2, places: &[Place]) -> Option<Spot> {
    let from = at - frame.origin;
    match board {
        Board::Grid(_) => {
            let (x, y) = frame.geometry.cell_at(from.x, from.y);
            let cell = Cell::new(u32::try_from(x).ok()?, u32::try_from(y).ok()?);
            let is_taken = places
                .iter()
                .any(|p| matches!(p, Place::Cells(a) if a.contains(cell)));
            (cell.x < frame.geometry.columns && !is_taken).then_some(Spot::Cell(cell))
        }
        Board::Free(f) => {
            let page = Rect::from_min_size(Pos2::ZERO, vec2(f.size.w.get(), f.size.h.get()));
            let step = f.step.get().max(1.0);
            let on = |v: f32| Pt::nearest((v / step).floor() * step);
            page.contains(from.to_pos2()).then(|| {
                Spot::Point(Point {
                    x: on(from.x),
                    y: on(from.y),
                })
            })
        }
    }
}

/// The keys of the block that has the keyboard.
fn keys<D>(ui: &Ui, r: &Response, id: &BlockId, asked: &mut Asked<D>) {
    let ways = [
        (Key::ArrowLeft, Direction::Left),
        (Key::ArrowRight, Direction::Right),
        (Key::ArrowUp, Direction::Up),
        (Key::ArrowDown, Direction::Down),
    ];
    ui.input_mut(|i| {
        let with = if i.modifiers.command {
            Modifiers::COMMAND
        } else {
            Modifiers::NONE
        };
        for (key, way) in ways {
            if i.consume_key(with | Modifiers::SHIFT, key) {
                asked.step = Some((id.clone(), way, true));
            } else if i.consume_key(with, key) {
                asked.step = Some((id.clone(), way, false));
            }
        }
        if i.consume_key(Modifiers::NONE, Key::Delete)
            || i.consume_key(Modifiers::NONE, Key::Backspace)
        {
            asked.acts.push(Act::Do(Change::Remove { id: id.clone() }));
        }
        if i.consume_key(Modifiers::SHIFT, Key::Tab) {
            asked.tab = Some((id.clone(), false));
        } else if i.consume_key(Modifiers::NONE, Key::Tab) {
            asked.tab = Some((id.clone(), true));
        }
        if i.consume_key(Modifiers::SHIFT, Key::F10) {
            asked.menu = Some(id.clone());
        }
        if i.consume_key(Modifiers::NONE, Key::Enter) {
            asked.acts.push(Act::Settings(id.clone()));
        }
    });
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ui.memory_mut(|m| m.surrender_focus(r.id));
    }
}
