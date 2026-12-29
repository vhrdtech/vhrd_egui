//! [`FlyoutMenu`] (THM-56): a short menu whose rows open their controls beside them.

use egui::containers::menu::{MenuState, is_in_menu};
use egui::{
    Align2, Frame, Id, InnerResponse, Key, Margin, Modifiers, Popup, PopupCloseBehavior, Rect,
    RectAlign, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2,
};

use super::look::Look;
use super::panel::boxed;
use super::picture::Picture;
use super::say::{Placed, Say, says};
use super::steps::arrow_steps;

/// Width of the menu, points.
pub const MENU_WIDTH: f32 = 264.0;
/// Width of the panel a row opens, points.
pub const FLYOUT_WIDTH: f32 = 316.0;
const ROW_HEIGHT: f32 = 25.0;
/// Around the rows, points.
const MENU_PAD: i8 = 4;
/// Inside a row, at its ends, points.
const ROW_PAD: f32 = 6.0;
/// Room for a row's picture, points.
const PICTURE_SLOT: f32 = 22.0;
/// Between a row's picture, name, value and chevron, points.
const ROW_GAP: f32 = 7.0;
const CHEVRON: f32 = 7.0;
/// Height of a separator with the room around it, points.
const SEPARATOR: f32 = 9.0;
/// Around the controls in a flyout, points.
const FLYOUT_PAD: Margin = Margin {
    left: 10,
    right: 10,
    top: 6,
    bottom: 8,
};
/// Between the menu and the flyout, points.
const FLYOUT_GAP: f32 = 3.0;
/// The flyout's top stands this far over its row, so that its first line is beside the row, points.
const FLYOUT_RISE: f32 = 8.0;

/// What holds now, at the right of a row.
enum Value {
    Text(String),
    Picture(Picture),
}

/// A row of a [`FlyoutMenu`]: a picture, a name and what holds now.
#[must_use = "pass it to FlyoutRows::row"]
pub struct FlyoutRow {
    name: String,
    picture: Picture,
    value: Option<Value>,
    say: Say,
}

impl FlyoutRow {
    /// A row called `name`.
    pub fn new(picture: Picture, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            picture,
            value: None,
            say: Say::default(),
        }
    }

    /// What holds now, in words: "auto", "3 digits".
    pub fn value(mut self, text: impl Into<String>) -> Self {
        self.value = Some(Value::Text(text.into()));
        self
    }

    /// What holds now, as a picture: the colour.
    pub fn value_picture(mut self, picture: Picture) -> Self {
        self.value = Some(Value::Picture(picture));
        self
    }

    says!();
}

/// What the menu keeps between passes; dropped when it was not shown for one.
#[derive(Clone, Copy, Default)]
struct State {
    /// The row whose flyout is open.
    open: Option<Id>,
    /// The row the pointer is over on its way to the flyout: it opens when the pointer rests there.
    passing: Option<Id>,
    /// The row that had the keyboard last: egui reports no gained focus where an arrow key moved it.
    focused: Option<Id>,
    /// Give the keyboard to the flyout's first part once it is drawn.
    enter: bool,
    /// The keyboard was in the open row or its flyout in the last pass. Escape has taken it away before the menu runs.
    keyboard: bool,
    flyout: Option<Rect>,
    last_pass: u64,
}

/// A menu that stays short however much it sets: each row says what holds now and opens its controls beside it, on
/// hover, on a click or with Enter or the Right key. The flyout stands on the other side where the window ends. Escape
/// closes the flyout first and gives the keyboard back to its row. A row that does not apply keeps its place, off.
///
/// ```ignore
/// FlyoutMenu::new("lane").show(ui, |rows| {
///     rows.row(FlyoutRow::new(axis, "Axis").value("auto"), |ui| axis_controls(ui, &mut lane));
///     rows.separator();
///     rows.row(FlyoutRow::new(rows_icon, "Rows").disabled_because(Some("A series has no rows")), |_| {});
/// });
/// ```
#[must_use = "call .show()"]
pub struct FlyoutMenu {
    id_salt: Id,
    width: f32,
}

impl FlyoutMenu {
    /// A menu; `id_salt` tells it from others in the same `Ui`.
    pub fn new(id_salt: impl egui::AsIdSalt) -> Self {
        Self {
            id_salt: Id::unique(id_salt),
            width: MENU_WIDTH,
        }
    }

    /// The menu's width in points.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Draws the menu's box with the rows `add` gives it. In a popup give the popup no frame of its own:
    /// `Popup::menu(&r).frame(Frame::NONE)`; a click outside the menu and its flyout closes that popup.
    pub fn show<R>(
        self,
        ui: &mut Ui,
        add: impl FnOnce(&mut FlyoutRows<'_>) -> R,
    ) -> InnerResponse<R> {
        let id = ui.scope_id().with(self.id_salt);
        let pass = ui.ctx().cumulative_pass_nr();
        let mut state = ui
            .data(|d| d.get_temp::<State>(id))
            .filter(|s| s.last_pass + 1 >= pass)
            .unwrap_or_default();
        state.last_pass = pass;
        let mut flyout = None;
        let shown = boxed(ui, self.width, Margin::same(MENU_PAD), |ui| {
            let mut rows = FlyoutRows {
                id,
                next: 0,
                state: &mut state,
                flyout: &mut flyout,
                ui,
            };
            add(&mut rows)
        });
        match &flyout {
            Some(flyout) => close_outside(ui, flyout, shown.response.rect, &mut state),
            None => {
                state.flyout = None;
                state.keyboard = false;
            }
        }
        ui.data_mut(|d| d.insert_temp(id, state));
        shown
    }
}

/// A click outside both boxes closes the flyout, and the popup the menu stands in: that one leaves clicks to the
/// flyout while it is open.
fn close_outside(ui: &Ui, flyout: &Response, menu: Rect, state: &mut State) {
    let away = flyout.clicked_elsewhere()
        && ui
            .input(|i| i.pointer.interact_pos())
            .is_some_and(|pos| !menu.contains(pos));
    // A popup opened from the flyout, a colour picker, takes that click for itself.
    if away && MenuState::is_deepest_open_sub_menu(ui.ctx(), flyout.id) {
        state.open = None;
        if is_in_menu(ui) {
            ui.close();
        }
    }
}

/// Tells the popup that `ui` stands in that `popup` is open from it, so that a click in `popup` does not close it.
pub(super) fn link_popup(ui: &Ui, popup: Id) {
    MenuState::from_ui(ui, |state, _| state.open_item = Some(popup));
}

/// Takes the rows of a [`FlyoutMenu`].
pub struct FlyoutRows<'a> {
    ui: &'a mut Ui,
    id: Id,
    next: usize,
    state: &'a mut State,
    flyout: &'a mut Option<Response>,
}

impl FlyoutRows<'_> {
    /// Adds `row`; `add` draws its controls while it is open. The result of `add`, or `None` while it is closed.
    pub fn row<R>(&mut self, row: FlyoutRow, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let id = self.id.with(self.next);
        self.next += 1;
        // The flyout is drawn right after its row, so its first part is the next to take the keyboard. Its first pass
        // only measures it.
        if self.state.enter && self.state.open == Some(id) && self.state.flyout.is_some() {
            self.state.enter = false;
            self.ui
                .memory_mut(|m| m.move_focus(egui::FocusDirection::Next));
        }
        let size = vec2(self.ui.available_width(), ROW_HEIGHT);
        let (_, rect) = self.ui.allocate_space(size);
        let part = row.say.place(self.ui, rect, id, Sense::click());
        self.choose(&part);
        let open = self.state.open == Some(id);
        paint_row(self.ui, &part, &row, open);
        part.r.widget_info(|| {
            let name = match &row.value {
                Some(Value::Text(value)) => format!("{}: {value}", row.name),
                _ => row.name.clone(),
            };
            WidgetInfo::selected(Role::DisclosureTriangle, part.on, open, name)
        });
        let r = row.say.on(part.r, &row.name);
        if open {
            self.show_flyout(&r, add)
        } else {
            None
        }
    }

    /// A line between two kinds of rows.
    pub fn separator(&mut self) {
        let look = Look::of(self.ui);
        let size = vec2(self.ui.available_width(), SEPARATOR);
        let (_, rect) = self.ui.allocate_space(size);
        self.ui.painter().hline(
            rect.shrink2(vec2(ROW_PAD, 0.0)).x_range(),
            rect.center().y,
            look.thin(look.line),
        );
    }

    /// Opens the row the pointer or the keyboard is on, closes the flyout when that row is off.
    fn choose(&mut self, part: &Placed) {
        let id = part.r.id;
        let target = part.on.then_some(id);
        self.follow_pointer(&part.r, target);
        // Up and Down take an open flyout along.
        if !part.r.has_focus() {
            if self.state.focused == Some(id) {
                self.state.focused = None;
            }
        } else if self.state.focused.replace(id) != Some(id) && self.state.open.is_some() {
            self.open(target);
        }
        if !part.on {
            return;
        }
        if part.r.clicked() {
            self.open(target);
            self.state.enter = !self.ui.input(|i| i.pointer.any_click());
        }
        if arrow_steps(self.ui, &part.r) > 0 {
            self.open(target);
            self.state.enter = true;
        }
    }

    /// Opens `target` when the pointer came to rest on the row `r` or moves over it, not on its way to the flyout.
    fn follow_pointer(&mut self, r: &Response, target: Option<Id>) {
        let id = r.id;
        if r.hovered() {
            // Only a moving pointer chooses: one that rests must not take the menu from the keyboard.
            let (moved, still, toward) = self.ui.input(|i| {
                let p = &i.pointer;
                let toward = self
                    .state
                    .flyout
                    .is_some_and(|rect| p.is_moving_towards_rect(&rect));
                (
                    p.delta() != egui::Vec2::ZERO,
                    p.velocity() == egui::Vec2::ZERO,
                    toward,
                )
            });
            if moved && toward {
                self.state.passing = Some(id);
            } else if moved || (still && self.state.passing == Some(id)) {
                self.open(target);
            }
            if self.state.passing == Some(id) {
                self.ui.request_repaint();
            }
        } else if self.state.passing == Some(id) {
            self.state.passing = None;
        }
    }

    fn open(&mut self, row: Option<Id>) {
        self.state.passing = None;
        if self.state.open != row {
            self.state.open = row;
            self.state.flyout = None;
            self.state.enter = false;
        }
    }

    fn show_flyout<R>(&mut self, row: &Response, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let popup = row.id.with("flyout");
        let menu = self.ui.max_rect().expand(f32::from(MENU_PAD));
        let beside = Rect::from_x_y_ranges(
            menu.x_range(),
            row.rect.top() - FLYOUT_RISE..=row.rect.bottom() + FLYOUT_RISE,
        );
        let shown = Popup::from_response(row)
            .id(popup)
            .open(true)
            .anchor(beside)
            .align(RectAlign::RIGHT_START)
            .align_alternatives(&[
                RectAlign::LEFT_START,
                RectAlign::RIGHT_END,
                RectAlign::LEFT_END,
            ])
            .gap(FLYOUT_GAP)
            .width(FLYOUT_WIDTH)
            .frame(Frame::NONE)
            .sense(Sense::hover()) // its ground is no stop for Tab
            .close_behavior(PopupCloseBehavior::IgnoreClicks)
            .show(|ui| boxed(ui, FLYOUT_WIDTH, FLYOUT_PAD, add).inner)?;
        link_popup(self.ui, popup);
        let focused = self.ui.memory(egui::Memory::focused);
        let inside = focused
            .and_then(|id| self.ui.ctx().read_response(id))
            .is_some_and(|r| r.layer_id == shown.response.layer_id);
        let escape = self.state.keyboard
            && self
                .ui
                .input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escape {
            self.open(None);
            row.request_focus();
        } else {
            self.state.keyboard = inside || focused == Some(row.id);
            self.state.flyout = Some(shown.response.rect);
        }
        *self.flyout = Some(shown.response);
        Some(shown.inner)
    }
}

fn paint_row(ui: &Ui, part: &Placed, row: &FlyoutRow, open: bool) {
    let look = Look::of(ui);
    let (p, rect) = (&part.painter, part.r.rect);
    let radius = look.tokens.radius.m;
    let lit = open || part.hot();
    if lit {
        p.rect_filled(rect, radius, look.raised);
    }
    let y = rect.center().y;
    let left = rect.left() + ROW_PAD;
    let slot = Rect::from_center_size(
        pos2(left + PICTURE_SLOT * 0.5, y),
        vec2(PICTURE_SLOT, ROW_HEIGHT),
    );
    let ink = if lit { look.ink } else { look.label };
    row.picture.paint(p, &look.tokens, slot, ink);
    p.text(
        pos2(slot.right() + ROW_GAP, y),
        Align2::LEFT_CENTER,
        &row.name,
        look.label_font(),
        look.ink,
    );
    let chevron = pos2(rect.right() - ROW_PAD - CHEVRON * 0.5, y);
    crate::props::chevron(p, chevron, CHEVRON, 0.0, look.muted);
    let right = chevron.x - CHEVRON * 0.5 - ROW_GAP;
    match &row.value {
        Some(Value::Text(text)) => {
            p.text(
                pos2(right, y),
                Align2::RIGHT_CENTER,
                text,
                look.caption_font(),
                look.muted,
            );
        }
        Some(Value::Picture(picture)) => {
            let at =
                Rect::from_center_size(pos2(right - picture.size().x * 0.5, y), picture.size());
            picture.paint(p, &look.tokens, at, look.muted);
        }
        None => {}
    }
    look.focus_ring(p, rect, radius, &part.r);
}
