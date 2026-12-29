//! The panel and what divides it: [`menu_panel`], [`Header`], [`Group`], [`Row`], [`footer`].

use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, FontId, Frame, Id, InnerResponse, Layout, Margin, Rect, Response, Role,
    Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use super::look::{Look, OFF_OPACITY};
use super::say::{Say, says};
use super::state_mark::{MARK_SIZE, StateMark};
use crate::paint::{self, Gradient};

/// Width of a panel that holds everything, points: a control beside its label has room for three pictures with names.
pub const PANEL_WIDTH: f32 = 332.0;
const HEADER_HEIGHT: f32 = 40.0;
const FOOTER_HEIGHT: f32 = 32.0;
/// The colour mark at the header's left, points.
const COLOR_MARK: egui::Vec2 = vec2(4.0, 22.0);
/// From the panel's edge to its content, points.
pub(super) const SIDE: f32 = 10.0;
/// Around the buttons of a header and a footer, points: their own padding does the rest.
const TOOL_SIDE: f32 = 6.0;
/// Between a header's mark, state and name, points.
const HEADER_GAP: f32 = 8.0;
const TITLE_HEIGHT: f32 = 16.0;
const ROW_HEIGHT: f32 = 26.0;
/// Width of a row's label, points.
const LABEL_WIDTH: f32 = 74.0;
/// Between the parts of a row's control, points.
const CONTROL_GAP: f32 = 6.0;
/// Room above and below a group's rows, points.
const GROUP_TOP: i8 = 5;
const GROUP_BOTTOM: i8 = 7;
/// Side of the fold's chevron, points.
const CHEVRON: f32 = 6.0;

/// The panel's box, `width` points wide: `add` draws a [`Header`], [`Group`]s and a [`footer`] from edge to edge, with
/// no space between them. In a popup give the popup no frame of its own: `Popup::menu(&r).frame(Frame::NONE)`.
pub fn menu_panel<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    boxed(ui, width, Margin::ZERO, add)
}

/// The box of a panel and of a flyout.
pub(super) fn boxed<R>(
    ui: &mut Ui,
    width: f32,
    margin: Margin,
    add: impl FnOnce(&mut Ui) -> R,
) -> InnerResponse<R> {
    let look = Look::of(ui);
    Frame::new()
        .fill(look.tokens.colors.surface)
        .stroke(look.thin(look.line))
        .corner_radius(look.tokens.radius.l)
        .shadow(look.tokens.shadow.popup)
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.set_width(width - margin.sum().x - 2.0 * look.tokens.stroke.thin);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.vertical(add).inner
        })
}

/// The line between two parts of a panel, under what was drawn last.
fn divide(ui: &Ui, bottom: f32) {
    let look = Look::of(ui);
    let y = bottom - look.tokens.stroke.thin * 0.5;
    ui.painter()
        .hline(ui.max_rect().x_range(), y, look.thin(look.line));
}

/// What stands for the thing at the header's left.
enum Mark {
    Color(Color32),
    Map(Gradient),
}

/// The top of the panel: the thing's colour, its state, its name with a line about it, and its tools at the right.
#[must_use = "call .show()"]
pub struct Header {
    name: String,
    sub: String,
    mark: Option<Mark>,
    state: Option<(StateMark, String)>,
}

impl Header {
    /// The header of the thing called `name`.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            sub: String::new(),
            mark: None,
            state: None,
        }
    }

    /// The quiet line under the name: its kind, its unit.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.sub = text.into();
        self
    }

    /// The thing's colour, as a bar at the left.
    pub fn color(mut self, color: Color32) -> Self {
        self.mark = Some(Mark::Color(color));
        self
    }

    /// The thing's colour map, its low end at the bottom of the bar.
    pub fn color_map(mut self, map: Gradient) -> Self {
        self.mark = Some(Mark::Map(map));
        self
    }

    /// Its state before the name, said by `text` on hover.
    pub fn state(mut self, state: StateMark, text: impl Into<String>) -> Self {
        self.state = Some((state, text.into()));
        self
    }

    /// Draws it over the width on offer; `tools` adds [`IconButton`](super::IconButton)s from the right edge inwards. A
    /// name or line cut short is whole on hover.
    pub fn show<R>(self, ui: &mut Ui, tools: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let look = Look::of(ui);
        let size = vec2(ui.available_width(), HEADER_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut right = ui.new_child(
            UiBuilder::new()
                .id_salt("tools")
                .max_rect(rect.shrink2(vec2(TOOL_SIDE, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        let inner = tools(&mut right);
        let mut left = rect.left() + SIDE;
        let mark =
            Rect::from_min_size(pos2(left, rect.center().y - COLOR_MARK.y * 0.5), COLOR_MARK);
        let radius = look.tokens.radius.s;
        match self.mark {
            None => {}
            Some(Mark::Color(color)) => {
                ui.painter().rect_filled(mark, radius, color);
                left = mark.right() + HEADER_GAP;
            }
            Some(Mark::Map(map)) => {
                let up = paint::linear(map, mark.center_bottom(), mark.center_top());
                paint::fill(ui.painter(), mark, f32::from(radius), up);
                left = mark.right() + HEADER_GAP;
            }
        }
        if let Some((state, text)) = self.state {
            let at = Rect::from_center_size(
                pos2(left + MARK_SIZE * 0.5, rect.center().y),
                egui::Vec2::splat(MARK_SIZE),
            );
            let mut child = ui.new_child(UiBuilder::new().id_salt("state").max_rect(at));
            state.show(&mut child, &text);
            left = at.right() + HEADER_GAP;
        }
        let edge = right.min_rect().left().min(rect.right() - SIDE);
        let names = Rect::from_min_max(
            pos2(left, rect.top()),
            pos2(edge - TOOL_SIDE, rect.bottom()),
        );
        let r = names_text(ui, &look, names, &self.name, &self.sub);
        divide(ui, rect.bottom());
        InnerResponse::new(inner, r)
    }
}

/// The header's two lines in `rect`, each cut with "…" where it does not fit.
fn names_text(ui: &Ui, look: &Look, rect: Rect, name: &str, sub: &str) -> Response {
    let line = |text: &str, font: FontId, color: Color32| {
        let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width().max(0.0));
        ui.painter().layout_job(job)
    };
    let caption = look.tokens.type_scale.caption;
    let name_line = line(name, look.mono_font(look.label_font().size), look.ink);
    let mut lines = vec![name_line];
    if !sub.is_empty() {
        lines.push(line(sub, caption.font_id(), look.muted));
    }
    let cut = lines.iter().any(|g| g.elided);
    let mut y = rect.center().y - lines.iter().map(|g| g.size().y).sum::<f32>() * 0.5;
    for galley in lines {
        let height = galley.size().y;
        ui.painter().galley(pos2(rect.left(), y), galley, look.ink);
        y += height;
    }
    let r = ui.interact(rect, ui.scope_id().with("header"), Sense::hover());
    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{name}, {sub}")));
    if cut {
        r.on_hover_text(format!("{name}\n{sub}"))
    } else {
        r
    }
}

/// A part of the panel under a small title, a line below it: "Look", "Numbers".
#[must_use = "call .show()"]
pub struct Group<'a> {
    title: String,
    state: Option<(StateMark, String)>,
    note: String,
    fold: Option<(String, &'a mut bool)>,
    say: Say,
}

impl<'a> Group<'a> {
    /// A group titled `title`; an empty title takes no line.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            state: None,
            note: String::new(),
            fold: None,
            say: Say::default(),
        }
    }

    /// Its state before the title, said by `text` on hover.
    pub fn state(mut self, state: StateMark, text: impl Into<String>) -> Self {
        self.state = Some((state, text.into()));
        self
    }

    /// Quiet words after the title: "computing: 38 %".
    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.note = text.into();
        self
    }

    /// A switch at the title's right for what the group leaves out, named `text`: the group draws the rest while
    /// `open`.
    pub fn more(mut self, text: impl Into<String>, open: &'a mut bool) -> Self {
        self.fold = Some((text.into(), open));
        self
    }

    says!();

    /// Draws the title and, under it, what `add` draws. Off, all of it is dimmed.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let margin = Margin {
            left: SIDE as i8,
            right: SIDE as i8,
            top: GROUP_TOP,
            bottom: GROUP_BOTTOM,
        };
        let say = self.say.clone();
        let title = self.title.clone();
        let off = say.off.is_some();
        let over = ui.next_auto_id().with("off");
        if off {
            say.before_its_parts(ui, over, &title);
        }
        let shown = Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if off {
                turn_off(ui);
            }
            if !self.title.is_empty() {
                self.title_line(ui);
            }
            add(ui)
        });
        divide(ui, shown.response.rect.bottom());
        let mut response = shown.response;
        if off {
            // Over the parts, which are off with it: the reason shows wherever the pointer is.
            response = ui.interact(response.rect, over, Sense::focusable_noninteractive());
        }
        InnerResponse::new(shown.inner, response)
    }

    fn title_line(self, ui: &mut Ui) {
        let look = Look::of(ui);
        let size = vec2(ui.available_width(), TITLE_HEIGHT);
        let (rect, title) = ui.allocate_exact_size(size, Sense::hover());
        title.widget_info(|| WidgetInfo::labeled(Role::Label, true, &self.title));
        let mut left = rect.left();
        if let Some((state, text)) = self.state {
            let at = Rect::from_min_size(
                pos2(left, rect.center().y - MARK_SIZE * 0.5),
                egui::Vec2::splat(MARK_SIZE),
            );
            let mut child = ui.new_child(UiBuilder::new().id_salt("state").max_rect(at));
            state.show(&mut child, &text);
            left = at.right() + CONTROL_GAP;
        }
        if let (Some(tip), None) = (&self.say.tooltip, &self.say.off) {
            title.on_hover_text(tip.clone());
        }
        let painter = ui.painter();
        let at = |x: f32| pos2(x, rect.center().y);
        let title = painter.text(
            at(left),
            Align2::LEFT_CENTER,
            &self.title,
            title_font(ui, &look),
            look.label,
        );
        painter.text(
            at(title.right() + CONTROL_GAP),
            Align2::LEFT_CENTER,
            &self.note,
            look.caption_font(),
            look.muted,
        );
        if let Some((text, open)) = self.fold {
            fold_switch(ui, &look, rect, &text, open);
        }
    }
}

/// Bold where the brand fonts are there to give it.
#[cfg_attr(
    not(feature = "fonts"),
    expect(unused_variables, reason = "only the brand font asks the context")
)]
fn title_font(ui: &Ui, look: &Look) -> FontId {
    #[cfg(feature = "fonts")]
    return crate::brand_font(ui.ctx(), look.caption_font().size);
    #[cfg(not(feature = "fonts"))]
    look.caption_font()
}

/// The "for events ▸" at the right of a group's title line.
fn fold_switch(ui: &Ui, look: &Look, line: Rect, text: &str, open: &mut bool) {
    let galley =
        ui.painter()
            .layout_no_wrap(text.to_owned(), look.caption_font(), Color32::PLACEHOLDER);
    let width = galley.size().x + CONTROL_GAP + CHEVRON;
    let rect = Rect::from_min_max(pos2(line.right() - width, line.top()), line.max);
    let r = ui.interact(rect, ui.scope_id().with(("more", text)), Sense::click());
    if r.clicked() {
        *open = !*open;
    }
    let ink = if r.hovered() { look.ink } else { look.muted };
    let y = rect.center().y - galley.size().y * 0.5;
    ui.painter().galley(pos2(rect.left(), y), galley, ink);
    let openness = if *open { 1.0 } else { 0.0 };
    let at = pos2(rect.right() - CHEVRON * 0.5, rect.center().y);
    crate::props::chevron(ui.painter(), at, CHEVRON, openness, ink);
    look.focus_ring(ui.painter(), rect, look.tokens.radius.s, &r);
    r.widget_info(|| WidgetInfo::selected(Role::DisclosureTriangle, ui.is_enabled(), *open, text));
}

/// Dims what follows in `ui` and takes it out of reach.
fn turn_off(ui: &mut Ui) {
    ui.visuals_mut().disabled_alpha = OFF_OPACITY;
    // spirit-level: allow(ui-disabled-without-reason) the row or group that calls this shows its reason over all of it
    ui.disable();
}

/// A label and its control on one line.
#[must_use = "call .show()"]
pub struct Row {
    label: String,
    label_width: f32,
    say: Say,
}

impl Row {
    /// A row labelled `label`.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            label_width: LABEL_WIDTH,
            say: Say::default(),
        }
    }

    /// The label's width in points, the same for every row of a panel; for a panel with less room or longer labels.
    pub fn label_width(mut self, width: f32) -> Self {
        self.label_width = width;
        self
    }

    says!();

    /// Draws the label and lets `add` draw the control in the rest of the line. Off, both are dimmed and the reason
    /// shows wherever the pointer is on the line, in place of a control's own tooltip. On, a control's own tooltip goes
    /// before the row's.
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
        let look = Look::of(ui);
        let size = vec2(ui.available_width(), ROW_HEIGHT);
        let (auto_id, rect) = ui.allocate_space(size);
        let id: Id = auto_id.with("row");
        let off = self.say.off.is_some();
        // An off row lies over its control, an on one under it.
        let under = (!off).then(|| ui.interact(rect, id, Sense::hover()));
        let mut control = rect;
        control.min.x += self.label_width;
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(id)
                .max_rect(control)
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = CONTROL_GAP;
        if off {
            self.say.before_its_parts(ui, id, &self.label);
            turn_off(&mut child);
        }
        child.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            &self.label,
            look.label_font(),
            look.label,
        );
        let inner = add(&mut child);
        let r = match under {
            Some(under) => self.say.on(under, &self.label),
            None => ui.interact(rect, id, Sense::focusable_noninteractive()),
        };
        look.focus_ring(ui.painter(), rect, look.tokens.radius.s, &r);
        r.widget_info(|| WidgetInfo::labeled(Role::Label, !off, &self.label));
        InnerResponse::new(inner, r)
    }
}

/// The panel's bottom line of tools: `left` adds [`LinkButton`](super::LinkButton)s from the left, `right` from the
/// right edge inwards.
pub fn footer(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) -> Response {
    let look = Look::of(ui);
    let size = vec2(ui.available_width(), FOOTER_HEIGHT);
    let (rect, r) = ui.allocate_exact_size(size, Sense::hover());
    let inside = rect.shrink2(vec2(TOOL_SIDE, 0.0));
    let sides = [
        ("left", Layout::left_to_right(Align::Center)),
        ("right", Layout::right_to_left(Align::Center)),
    ];
    let [mut at_left, mut at_right] = sides.map(|(salt, layout)| {
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(salt)
                .max_rect(inside)
                .layout(layout),
        );
        child.spacing_mut().item_spacing.x = look.tokens.space.xs;
        child
    });
    left(&mut at_left);
    right(&mut at_right);
    r
}
