//! A floating window with a compact header (THM-22): the band of a widget frame's header, not egui's title bar,
//! which is a heading's height plus the window margin above and below it.
//!
//! The header holds the fold caret, the title and the close button; a drag on it moves the window and a double
//! click folds it. Folded, only the header shows, as wide as the window was.

use egui::{
    Area, Color32, CornerRadius, CursorIcon, Frame, Id, InnerResponse, Order, Pos2, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, WidgetType, pos2, vec2,
};

use crate::Tokens;

/// The header's height, points: the widget frame's header.
pub const WINDOW_HEADER_H: f32 = 26.0;
/// The size of the title in the header, points: the widget frame's.
const TITLE_SIZE: f32 = 12.5;
/// The close button's box and the fold caret's, points.
const BUTTON: f32 = 16.0;
/// The width a folded window takes when it never showed unfolded, points.
const FOLDED_W_DEFAULT: f32 = 200.0;

/// The fill of the header band: a step from the surface towards the line colour, as a frame's header.
pub fn header_fill(t: &Tokens) -> Color32 {
    t.colors.surface.lerp_to_gamma(t.colors.line, 0.6)
}

/// A floating window with the compact header. Build it, then [`Window::show`] it each frame.
#[must_use = "a window shows only when show() is called"]
pub struct Window<'open> {
    title: String,
    id: Id,
    open: Option<&'open mut bool>,
    collapsible: bool,
    resizable: bool,
    scroll: [bool; 2],
    default_pos: Option<Pos2>,
    default_size: Option<Vec2>,
    default_width: Option<f32>,
    fill: Option<Color32>,
}

impl<'open> Window<'open> {
    /// A window titled `title`, which is also its id unless [`Window::id`] gives another.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            id: Id::new(&title),
            title,
            open: None,
            collapsible: true,
            resizable: true,
            scroll: [false; 2],
            default_pos: None,
            default_size: None,
            default_width: None,
            fill: None,
        }
    }

    /// The id its place, size and fold are kept under.
    pub fn id(mut self, id: Id) -> Self {
        self.id = id;
        self
    }

    /// Give the header a close button that sets `open` to false; the window shows only while it is true.
    pub fn open(mut self, open: &'open mut bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether the header has a fold caret and folds on a double click. On by default.
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Whether its edges resize it. On by default; off, it takes its content's size.
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Scroll the body horizontally and vertically.
    pub fn scroll(mut self, scroll: impl Into<egui::Vec2b>) -> Self {
        let scroll = scroll.into();
        self.scroll = [scroll.x, scroll.y];
        self
    }

    /// Where it first shows, the left top corner.
    pub fn default_pos(mut self, pos: impl Into<Pos2>) -> Self {
        self.default_pos = Some(pos.into());
        self
    }

    /// The size it first shows at.
    pub fn default_size(mut self, size: impl Into<Vec2>) -> Self {
        self.default_size = Some(size.into());
        self
    }

    /// The width it first shows at.
    pub fn default_width(mut self, width: f32) -> Self {
        self.default_width = Some(width);
        self
    }

    /// The body's fill in place of the window fill (a see-through glass, for one).
    pub fn fill(mut self, fill: Color32) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Show it, when open, with `add` as the body. The response is the whole window's; the inner value is
    /// `None` while it is folded.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<InnerResponse<Option<R>>> {
        if self.open.as_deref() == Some(&false) {
            return None;
        }
        let style = ctx.global_style();
        let mut frame = Frame::window(&style).inner_margin(0);
        if let Some(fill) = self.fill {
            frame = frame.fill(fill);
        }
        let folded_id = self.id.with("folded");
        let width_id = self.id.with("width");
        let folded = self.collapsible
            && ctx.data_mut(|d| *d.get_persisted_mut_or_default::<bool>(folded_id));
        // moved before egui places the area, so a drag on the header has no frame of lag
        let moved = dragged_to(ctx, self.id);
        let mut header = Header {
            title: &self.title,
            id: self.id,
            collapsible: self.collapsible,
            closable: self.open.is_some(),
            folded,
            radius: frame.corner_radius,
        };
        let shown = if folded {
            let width = ctx
                .data(|d| d.get_temp::<f32>(width_id))
                .unwrap_or(FOLDED_W_DEFAULT);
            let mut area = Area::new(self.id).order(Order::Middle).movable(false);
            if let Some(pos) = moved.or(self.default_pos) {
                area = if moved.is_some() {
                    area.current_pos(pos)
                } else {
                    area.default_pos(pos)
                };
            }
            let shown = area.show(ctx, |ui| {
                frame
                    .show(ui, |ui| {
                        ui.set_width(width);
                        let rect = ui.allocate_space(vec2(width, WINDOW_HEADER_H)).1;
                        header.draw(ui, rect)
                    })
                    .inner
            });
            InnerResponse::new((shown.inner, None), shown.response)
        } else {
            let mut window = egui::Window::new(&self.title)
                .id(self.id)
                .title_bar(false)
                .movable(false)
                .resizable(self.resizable)
                .frame(frame);
            if let Some(size) = self.default_size {
                window = window.default_size(size);
            }
            if let Some(width) = self.default_width {
                window = window.default_width(width);
            }
            if let Some(pos) = moved {
                window = window.current_pos(pos);
            } else if let Some(pos) = self.default_pos {
                window = window.default_pos(pos);
            }
            let margin = style.spacing.window_margin;
            let scroll = self.scroll;
            let resizable = self.resizable;
            let shown = window.show(ctx, |ui| {
                let top = ui.cursor().top();
                ui.add_space(WINDOW_HEADER_H);
                let inner = Frame::NONE
                    .inner_margin(margin)
                    .show(ui, |ui| body(ui, scroll, resizable, add))
                    .inner;
                // a resizable window is as wide as its edges; one that is not, as its content
                let width = if resizable {
                    ui.max_rect().width()
                } else {
                    ui.min_rect().width()
                };
                let rect = Rect::from_min_size(
                    pos2(ui.min_rect().left(), top),
                    vec2(width, WINDOW_HEADER_H),
                );
                ui.ctx().data_mut(|d| d.insert_temp(width_id, width));
                (header.draw(ui, rect), Some(inner))
            })?;
            let inner = shown.inner.unwrap_or((Action::None, None));
            InnerResponse::new(inner, shown.response)
        };
        let (action, inner) = shown.inner;
        match action {
            Action::None => {}
            Action::Fold => {
                ctx.data_mut(|d| d.insert_persisted(folded_id, !folded));
            }
            Action::Close => {
                if let Some(open) = self.open {
                    *open = false;
                }
            }
        }
        Some(InnerResponse::new(inner, shown.response))
    }
}

/// The body under the header: scrolled when asked, filling a resizable window.
fn body<R>(ui: &mut Ui, scroll: [bool; 2], resizable: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    if scroll.contains(&true) {
        ScrollArea::new(scroll)
            .auto_shrink(!resizable)
            .show(ui, add)
            .inner
    } else {
        add(ui)
    }
}

/// Where the window goes this frame while its header is dragged: where it was when the drag began, moved as
/// far as the pointer has moved since the press.
fn dragged_to(ctx: &egui::Context, id: Id) -> Option<Pos2> {
    if ctx.dragged_id() != Some(header_id(id)) {
        return None;
    }
    let grab = ctx.data(|d| d.get_temp::<Grab>(grab_id(id)))?;
    let pointer = ctx.input(|i| i.pointer.latest_pos())?;
    Some(grab.window + (pointer - grab.origin))
}

/// Where the window and the press were when a drag on the header began.
#[derive(Clone, Copy)]
struct Grab {
    window: Pos2,
    origin: Pos2,
}

fn grab_id(id: Id) -> Id {
    header_id(id).with("grab")
}

/// Whether the window `id` is being moved by its header now.
pub fn is_moving(ctx: &egui::Context, id: Id) -> bool {
    ctx.dragged_id() == Some(header_id(id))
}

fn header_id(id: Id) -> Id {
    id.with("header")
}

/// What a click in the header asked for.
#[derive(Clone, Copy)]
enum Action {
    None,
    Fold,
    Close,
}

/// The header band as drawn this frame.
struct Header<'a> {
    title: &'a str,
    id: Id,
    collapsible: bool,
    closable: bool,
    folded: bool,
    radius: CornerRadius,
}

impl Header<'_> {
    /// Paint the band in `rect` and take its clicks and drags.
    fn draw(&mut self, ui: &mut Ui, rect: Rect) -> Action {
        let t = Tokens::of_ui(ui);
        let radius = if self.folded {
            self.radius
        } else {
            CornerRadius {
                sw: 0,
                se: 0,
                ..self.radius
            }
        };
        ui.painter().rect_filled(rect, radius, header_fill(&t));
        if !self.folded {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom(),
                Stroke::new(t.stroke.thin, t.colors.line),
            );
        }
        let band = ui
            .interact(rect, header_id(self.id), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::Grab);
        if band.drag_started() {
            let ctx = ui.ctx();
            let window = ctx.memory(|m| m.area_rect(self.id)).map(|r| r.min);
            let origin = ctx.input(|i| i.pointer.press_origin());
            if let (Some(window), Some(origin)) = (window, origin) {
                ctx.data_mut(|d| d.insert_temp(grab_id(self.id), Grab { window, origin }));
            }
        }
        if band.drag_stopped() {
            ui.ctx().data_mut(|d| d.remove::<Grab>(grab_id(self.id)));
        }
        let mut action = Action::None;
        if self.collapsible && band.double_clicked() {
            action = Action::Fold;
        }
        let pad = t.space.s;
        let mut left = rect.left() + pad;
        if self.collapsible {
            let at = Rect::from_center_size(
                pos2(left + BUTTON * 0.5, rect.center().y),
                Vec2::splat(BUTTON),
            );
            let caret = button(
                ui,
                at,
                self.id.with("fold"),
                if self.folded { "Unfold" } else { "Fold" },
            );
            let openness = if self.folded { 0.0 } else { 1.0 };
            let mut child = ui.new_child(UiBuilder::new().max_rect(at));
            egui::collapsing_header::paint_default_icon(&mut child, openness, &caret);
            if caret.clicked() {
                action = Action::Fold;
            }
            left += BUTTON + t.space.xs;
        }
        let mut right = rect.right() - pad;
        if self.closable {
            let at = Rect::from_center_size(
                pos2(right - BUTTON * 0.5, rect.center().y),
                Vec2::splat(BUTTON),
            );
            let close = button(ui, at, self.id.with("close"), "Close");
            let ink = if close.hovered() {
                t.colors.text
            } else {
                t.colors.text_muted
            };
            let x = at.shrink(4.5);
            let stroke = Stroke::new(1.25, ink);
            ui.painter()
                .line_segment([x.left_top(), x.right_bottom()], stroke);
            ui.painter()
                .line_segment([x.right_top(), x.left_bottom()], stroke);
            if close.clicked() {
                action = Action::Close;
            }
            right -= BUTTON + t.space.xs;
        }
        let room = Rect::from_x_y_ranges(left..=right.max(left), rect.y_range());
        let title = RichText::new(self.title)
            .size(TITLE_SIZE)
            .color(t.colors.title);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(room)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.set_clip_rect(room.intersect(ui.clip_rect()));
        child.add(
            egui::Label::new(title)
                .truncate()
                .selectable(false)
                .sense(Sense::hover()),
        );
        action
    }
}

/// A small header button at `at`: its hover fill, a hand cursor and `name` as its tooltip and accessible name.
fn button(ui: &Ui, at: Rect, id: Id, name: &str) -> Response {
    let t = Tokens::of_ui(ui);
    let r = ui
        .interact(at, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let r = crate::Tip::new(name).show(r);
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    if r.hovered() {
        ui.painter().rect_filled(at, t.radius.s, t.colors.hover);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;

    fn app(open: bool) -> Harness<'static, bool> {
        let h = Harness::builder()
            .with_size(vec2(600.0, 400.0))
            .build_ui_state(
                |ui, open: &mut bool| {
                    Window::new("Notes")
                        .open(open)
                        .default_pos([40.0, 40.0])
                        .default_size([240.0, 120.0])
                        .show(ui.ctx(), |ui| ui.label("Body text"));
                },
                open,
            );
        crate::setup(&h.ctx);
        h
    }

    /// Press and release the pointer on the widget named `name`.
    fn click(h: &mut Harness<'static, bool>, name: &str) {
        let at = h.get_by_label(name).rect().center();
        h.drag_at(at);
        h.run();
        h.drop_at(at);
        h.run();
    }

    #[test]
    fn the_header_is_one_frame_header_tall() {
        let mut h = app(true);
        h.run();
        let title = h.get_by_role_and_label(Role::Label, "Notes").rect();
        let body = h.get_by_label("Body text").rect();
        let margin = f32::from(h.ctx.global_style().spacing.window_margin.top);
        assert!(
            body.top() - title.top() <= WINDOW_HEADER_H + margin,
            "the body starts right under a {WINDOW_HEADER_H} pt header: title {title:?}, body {body:?}"
        );
    }

    #[test]
    fn close_folds_and_drag_move() {
        let mut h = app(true);
        h.run();
        click(&mut h, "Fold");
        h.run();
        assert!(
            h.query_by_label("Body text").is_none(),
            "folded, only the header shows"
        );
        click(&mut h, "Unfold");
        h.run();
        assert!(
            h.query_by_label("Body text").is_some(),
            "unfolded, the body is back"
        );

        let before = h.get_by_role_and_label(Role::Label, "Notes").rect().min;
        let from = h
            .get_by_role_and_label(Role::Label, "Notes")
            .rect()
            .center()
            + vec2(60.0, 0.0);
        h.drag_at(from);
        h.run();
        h.hover_at(from + vec2(30.0, 20.0));
        h.run();
        h.drop_at(from + vec2(30.0, 20.0));
        h.run();
        let after = h.get_by_role_and_label(Role::Label, "Notes").rect().min;
        assert!(
            (after - before - vec2(30.0, 20.0)).length() < 1.5,
            "moved with the pointer: {before:?} to {after:?}"
        );

        click(&mut h, "Close");
        h.run();
        assert!(!*h.state(), "the close button cleared `open`");
        assert!(
            h.query_by_role_and_label(Role::Label, "Notes").is_none(),
            "closed, it is gone"
        );
    }

    #[test]
    fn a_dragged_body_does_not_move_it() {
        let mut h = app(true);
        h.run();
        let before = h.get_by_role_and_label(Role::Label, "Notes").rect().min;
        let from = h.get_by_label("Body text").rect().right_center() + vec2(40.0, 0.0);
        h.drag_at(from);
        h.run();
        h.drop_at(from + vec2(30.0, 20.0));
        h.run();
        assert_eq!(
            h.get_by_role_and_label(Role::Label, "Notes").rect().min,
            before,
            "only the header moves the window"
        );
    }
}
