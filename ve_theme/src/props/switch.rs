//! [`Switch`] and [`Checkbox`]: the animated two-state controls of the property panel (THM-25, THM-26).
//!
//! Both take their times and easing from [`crate::motion`] and their colours from the tokens, so slow motion
//! and reduced motion apply to them like to every animated piece. The state shows in more than colour: the knob
//! side and a mark in the knob (switch), the mark in the box (checkbox).

use egui::{
    Color32, CornerRadius, Id, Pos2, Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, Ui,
    Vec2, Widget, WidgetInfo, WidgetText, pos2, vec2,
};

use super::row_name::name_by_row;
use super::{input_fill, theme_of};
use crate::Tokens;
use crate::motion::{self, Easing};

/// Track size of a [`Switch`], points (vhrd scale).
pub const SWITCH_TRACK: Vec2 = vec2(28.0, 16.0);
/// Knob diameter of a [`Switch`], points.
pub const SWITCH_KNOB: f32 = 12.0;
/// How far a pressed knob stretches toward the middle of the track, points.
const SWITCH_STRETCH: f32 = 3.0;
/// Edge of a [`Checkbox`] box, points.
pub const CHECKBOX_BOX: f32 = 14.0;
/// Edge of the check box in a [`ToggleChip`](super::ToggleChip), points: the pill is lower than a row.
pub(super) const CHIP_BOX: f32 = 12.0;
/// The smallest a checkbox box gets before it bounces up on checking, as a fraction of its size.
const BOUNCE_FROM: f32 = 0.8;
/// How much a pressed check box squashes: wider and lower by this fraction of its size each, as the
/// switch's knob stretches by [`SWITCH_STRETCH`].
const CHECKBOX_SQUASH: f32 = 0.15;

/// How far the pointer pressing the control has pushed it in, 0..=1, over the hover time: the press feel
/// the switch and the check box share.
pub(super) fn press(ui: &Ui, r: &Response, enabled: bool) -> f32 {
    motion::fade(
        ui,
        r.id.with("press"),
        enabled && r.is_pointer_button_down_on(),
    )
}

/// The part of a polyline drawn when it has been traced `progress` (0..=1) of its length: the points up to the
/// cut and the cut itself, so a mark draws itself stroke by stroke.
pub fn trace(points: &[Pos2], progress: f32) -> Vec<Pos2> {
    let Some(first) = points.first() else {
        return Vec::new();
    };
    let progress = progress.clamp(0.0, 1.0);
    let total: f32 = points.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * progress;
    let mut out = vec![*first];
    if progress <= 0.0 {
        return out;
    }
    for w in points.windows(2) {
        let len = w[0].distance(w[1]);
        if left >= len {
            out.push(w[1]);
            left -= len;
        } else {
            if len > 0.0 {
                out.push(w[0].lerp(w[1], left / len));
            }
            break;
        }
    }
    out
}

/// What both controls share: the label, tooltip and reason for being off.
struct Common {
    label: WidgetText,
    tooltip: Option<WidgetText>,
    disabled_because: Option<String>,
}

impl Common {
    fn new(label: impl Into<WidgetText>) -> Self {
        Self {
            label: label.into(),
            tooltip: None,
            disabled_because: None,
        }
    }

    fn enabled(&self, ui: &Ui) -> bool {
        ui.is_enabled() && self.disabled_because.is_none()
    }

    /// Hover text: why it is off, else the tooltip. A control without a label takes its row's name first.
    fn finish(self, ui: &Ui, r: Response) -> Response {
        let r = if self.label.text().is_empty() {
            name_by_row(ui, r)
        } else {
            r
        };
        match (self.disabled_because, self.tooltip) {
            (Some(why), _) => r.on_disabled_hover_text(why.clone()).on_hover_text(why),
            (None, Some(tip)) => r.on_hover_text(tip),
            (None, None) => r,
        }
    }
}

/// Lay out the control's `size` and its label side by side; the whole row is the click target.
fn allocate(ui: &mut Ui, t: &Tokens, size: Vec2, c: &Common, sense: Sense) -> (Rect, Response) {
    let g = c.label.clone().into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        t.type_scale.body.font_id(),
    );
    let gap = if g.size().x > 0.0 { t.space.s } else { 0.0 };
    let h = size.y.max(g.size().y);
    let (row, r) = ui.allocate_exact_size(vec2(size.x + gap + g.size().x, h), sense);
    let ctrl = Rect::from_min_size(pos2(row.left(), row.center().y - size.y * 0.5), size);
    let ink = if c.enabled(ui) {
        t.colors.text
    } else {
        t.colors.text_muted.gamma_multiply(0.7)
    };
    ui.painter().galley(
        pos2(ctrl.right() + gap, row.center().y - g.size().y * 0.5),
        g,
        ink,
    );
    (ctrl, r)
}

/// An on/off switch: a 28 × 16 pt track, a 12 pt knob that slides over the toggle time and carries a check
/// mark once on, a ring on hover, a knob that stretches while pressed (THM-25).
///
/// ```ignore
/// ui.add(Switch::new(&mut live, "Live preview").tooltip("Redraw while typing"));
/// ```
pub struct Switch<'a> {
    on: &'a mut bool,
    common: Common,
}

impl<'a> Switch<'a> {
    /// A switch on `on` with `label` (empty: the switch alone).
    pub fn new(on: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            on,
            common: Common::new(label),
        }
    }

    /// What turning it on does.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.common.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`; the reason shows on hover.
    #[must_use]
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.common.disabled_because = why.map(Into::into);
        self
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let theme = theme_of(ui);
        let enabled = self.common.enabled(ui);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (track, mut r) = allocate(ui, &t, SWITCH_TRACK, &self.common, sense);
        if r.clicked() && enabled {
            *self.on = !*self.on;
            r.mark_changed();
        }
        let on = *self.on;
        let id = r.id;
        let k = motion::toggle(ui, id.with("on"), on);
        let hover = motion::fade(ui, id.with("hover"), enabled && r.hovered());
        let press = press(ui, &r, enabled);
        let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
        let p = ui.painter();

        let radius = (SWITCH_TRACK.y * 0.5) as u8;
        p.rect(
            track,
            CornerRadius::same(radius),
            dim(input_fill(&t, theme).lerp_to_gamma(t.colors.good, k)),
            Stroke::new(
                t.stroke.thin,
                dim(t.colors.line_strong.lerp_to_gamma(t.colors.good, k)),
            ),
            StrokeKind::Inside,
        );
        if enabled && crate::shows_focus(&r) {
            p.rect_stroke(
                track.expand(t.stroke.thick),
                CornerRadius::same(radius + t.stroke.thick as u8),
                Stroke::new(t.stroke.thick, t.colors.focus),
                StrokeKind::Inside,
            );
        }

        // The knob slides; the edge toward the middle of the track runs ahead while pressed.
        let inset = (SWITCH_TRACK.y - SWITCH_KNOB) * 0.5;
        let travel = SWITCH_TRACK.x - SWITCH_KNOB - 2.0 * inset;
        let left = track.left() + inset + travel * k;
        let stretch = SWITCH_STRETCH * press;
        let (x0, x1) = if on {
            (left - stretch, left + SWITCH_KNOB)
        } else {
            (left, left + SWITCH_KNOB + stretch)
        };
        let knob = Rect::from_min_max(
            pos2(x0, track.center().y - SWITCH_KNOB * 0.5),
            pos2(x1, track.center().y + SWITCH_KNOB * 0.5),
        );
        let knob_radius = CornerRadius::same((SWITCH_KNOB * 0.5) as u8);
        if hover > 0.0 {
            p.rect_stroke(
                knob.expand(t.stroke.medium + 1.0),
                CornerRadius::same(knob_radius.nw + 2),
                Stroke::new(t.stroke.medium, t.colors.focus.gamma_multiply(0.7 * hover)),
                StrokeKind::Inside,
            );
        }
        let knob_fill = t.colors.text_muted.lerp_to_gamma(t.colors.text, k);
        p.rect_filled(knob, knob_radius, dim(knob_fill));
        if k > 0.0 {
            let mark = Rect::from_center_size(knob.center(), Vec2::splat(SWITCH_KNOB * 0.8));
            p.add(Shape::line(
                trace(&check_points(mark), k),
                Stroke::new(t.stroke.medium, dim(knob_mark(&t, knob_fill))),
            ));
        }

        let label = self.common.label.text().to_owned();
        r.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, &label));
        self.common.finish(ui, r)
    }
}

/// The colour of the check mark on a knob filled `knob`: `good`, moved toward the colour that stands out
/// most on the knob until it reaches [`MARK_CONTRAST_MIN`].
fn knob_mark(t: &Tokens, knob: Color32) -> Color32 {
    crate::contrast::ensure_contrast(t.colors.good, knob, t.on(knob), MARK_CONTRAST_MIN)
}

/// The contrast a mark (a graphic, not text) keeps against what it is drawn on (WCAG 1.4.11).
const MARK_CONTRAST_MIN: f32 = 3.0;

/// The check mark's three points inside a box.
pub(super) fn check_points(b: Rect) -> [Pos2; 3] {
    [
        b.min + vec2(b.width() * 0.22, b.height() * 0.52),
        b.min + vec2(b.width() * 0.43, b.height() * 0.72),
        b.min + vec2(b.width() * 0.78, b.height() * 0.30),
    ]
}

/// A check box: a 14 pt box whose mark draws itself over the toggle time, the box bouncing once on checking,
/// and a third, indeterminate state shown as a bar (THM-26).
///
/// ```ignore
/// ui.add(Checkbox::new(&mut all, "All layers").indeterminate(some_but_not_all));
/// ```
///
/// `indeterminate` is a look only: a click still flips `on`, and the caller decides what the bar means.
pub struct Checkbox<'a> {
    on: &'a mut bool,
    common: Common,
    indeterminate: bool,
}

impl<'a> Checkbox<'a> {
    /// A check box on `on` with `label`.
    pub fn new(on: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self {
            on,
            common: Common::new(label),
            indeterminate: false,
        }
    }

    /// Show the bar of "some, not all" instead of the check or the empty box.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// What ticking it does.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<WidgetText>) -> Self {
        self.common.tooltip = Some(tooltip.into());
        self
    }

    /// Off when `why` is `Some`; the reason shows on hover.
    #[must_use]
    pub fn disabled_because(mut self, why: Option<impl Into<String>>) -> Self {
        self.common.disabled_because = why.map(Into::into);
        self
    }
}

impl Widget for Checkbox<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let t = Tokens::of_ui(ui);
        let theme = theme_of(ui);
        let enabled = self.common.enabled(ui);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (cell, mut r) = allocate(ui, &t, Vec2::splat(CHECKBOX_BOX), &self.common, sense);
        if r.clicked() && enabled {
            *self.on = !*self.on;
            r.mark_changed();
        }
        let on = *self.on;
        let look = CheckLook {
            checked: on && !self.indeterminate,
            indeterminate: self.indeterminate,
            enabled,
            focused: crate::shows_focus(&r),
            hover: motion::fade(ui, r.id.with("hover"), enabled && r.hovered()),
            press: press(ui, &r, enabled),
        };
        paint_check_box(ui, &t, theme, cell, r.id, look);

        let label = self.common.label.text().to_owned();
        r.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, on, &label));
        self.common.finish(ui, r)
    }
}

/// What a check box shows, for [`paint_check_box`].
#[derive(Clone, Copy)]
pub(super) struct CheckLook {
    /// Ticked: the mark draws itself.
    pub checked: bool,
    /// The bar of "some, not all".
    pub indeterminate: bool,
    /// Off: dimmed.
    pub enabled: bool,
    /// Keyboard focus: the focus ring.
    pub focused: bool,
    /// The hover fade, 0..=1.
    pub hover: f32,
    /// The press fade, 0..=1: the box squashes.
    pub press: f32,
}

/// Paint a check box in `cell`: the box fills and its mark draws itself over the toggle time, it bounces once
/// on checking and squashes while pressed. Its animations are keyed by `id`. A [`Checkbox`] and the box of a
/// [`ToggleChip`](super::ToggleChip) are drawn by it.
pub(super) fn paint_check_box(
    ui: &Ui,
    t: &Tokens,
    theme: egui::Theme,
    cell: Rect,
    id: Id,
    look: CheckLook,
) {
    let k_on = motion::toggle(ui, id.with("on"), look.checked);
    let k_bar = motion::toggle(ui, id.with("bar"), look.indeterminate);
    let filled = k_on.max(k_bar);
    // Bounce: the box starts small and springs past its size while the mark draws.
    let scale = if look.checked {
        BOUNCE_FROM + (1.0 - BOUNCE_FROM) * Easing::BackOut.apply(k_on)
    } else {
        1.0
    };
    let squash = CHECKBOX_SQUASH * look.press;
    let size = cell.size() * scale * vec2(1.0 + squash, 1.0 - squash);
    let b = Rect::from_center_size(cell.center(), size);
    let enabled = look.enabled;
    let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.45) };
    let p = ui.painter();
    let radius = CornerRadius::same(t.radius.s);
    let outline = t
        .colors
        .line_strong
        .lerp_to_gamma(t.colors.text_muted, look.hover)
        .lerp_to_gamma(t.colors.good, filled);
    p.rect(
        b,
        radius,
        dim(input_fill(t, theme).lerp_to_gamma(t.colors.good, filled)),
        Stroke::new(t.stroke.thin, dim(outline)),
        StrokeKind::Inside,
    );
    if look.focused && enabled {
        p.rect_stroke(
            b.expand(t.stroke.thick),
            CornerRadius::same(t.radius.s + t.stroke.thick as u8),
            Stroke::new(t.stroke.thick, t.colors.focus),
            StrokeKind::Inside,
        );
    }
    let ink = dim(t.legible(t.colors.text, t.colors.good));
    let width = (t.stroke.medium + 0.5).min(b.height() * 0.15);
    if k_on > 0.0 {
        p.add(Shape::line(
            trace(&check_points(b), k_on),
            Stroke::new(width, ink),
        ));
    }
    if k_bar > 0.0 {
        let half = b.width() * 0.25 * k_bar;
        p.line_segment(
            [
                pos2(b.center().x - half, b.center().y),
                pos2(b.center().x + half, b.center().y),
            ],
            Stroke::new(width, ink),
        );
    }
}

/// The gallery's sub-pane: switches and check boxes in their states (state kept in egui memory).
pub(crate) fn gallery(ui: &mut Ui) {
    #[derive(Clone)]
    struct State {
        switches: [bool; 2],
        checks: [bool; 2],
    }
    let id = Id::unique("ve_theme::props::switch::gallery");
    let mut s = ui.data(|d| d.get_temp::<State>(id)).unwrap_or(State {
        switches: [true, false],
        checks: [true, false],
    });
    super::SubPane::new("Switches")
        .summary("switch and check box")
        .tooltip("Switch and check box: animated two-state controls")
        .show(ui, |ui| {
            super::PropertyRow::new("Switch").show(ui, |ui| {
                ui.add(Switch::new(&mut s.switches[0], "Live").tooltip("Redraw while you type"));
                ui.add(Switch::new(&mut s.switches[1], "Snap"));
            });
            super::PropertyRow::new("Locked").show(ui, |ui| {
                let mut on = true;
                ui.add(
                    Switch::new(&mut on, "Read-only")
                        .disabled_because(Some("not changeable: the file is read-only")),
                );
            });
            super::PropertyRow::new("Check box").show(ui, |ui| {
                ui.add(Checkbox::new(&mut s.checks[0], "Pads"));
                ui.add(Checkbox::new(&mut s.checks[1], "Silk"));
            });
            super::PropertyRow::new("Some").show(ui, |ui| {
                let some = s.checks[0] != s.checks[1];
                let mut all = s.checks[0] && s.checks[1];
                let r = ui.add(
                    Checkbox::new(&mut all, "All layers")
                        .indeterminate(some)
                        .tooltip("Ticks every layer"),
                );
                if r.changed() {
                    s.checks = [all; 2];
                }
            });
            super::PropertyRow::new("Frozen").show(ui, |ui| {
                let mut off = false;
                ui.add(
                    Checkbox::new(&mut off, "Frozen")
                        .disabled_because(Some("not changeable: the layer is frozen")),
                );
            });
        });
    ui.data_mut(|d| d.insert_temp(id, s));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> [Pos2; 3] {
        [pos2(0.0, 0.0), pos2(3.0, 0.0), pos2(3.0, 4.0)]
    }

    /// The on knob is `text`; its mark must stand out from it in both themes
    #[test]
    fn the_knob_mark_stands_out_from_the_knob() {
        for t in [Tokens::dark(), Tokens::light()] {
            let knob = t.colors.text;
            let k = crate::contrast::contrast(knob_mark(&t, knob), knob);
            assert!(k >= MARK_CONTRAST_MIN, "mark on knob {knob:?}: {k:.2}");
        }
    }

    #[test]
    fn a_trace_at_0_is_the_start_and_at_1_the_whole_path() {
        assert_eq!(trace(&path(), 0.0), [pos2(0.0, 0.0)]);
        assert_eq!(trace(&path(), 1.0), path());
        assert!(trace(&[], 0.5).is_empty());
    }

    #[test]
    fn a_trace_cuts_inside_the_stroke_it_reaches() {
        // length 7: 3/7 ends the first stroke, 5/7 is 2 pt into the second.
        let half = trace(&path(), 0.5);
        assert_eq!(half.len(), 3);
        assert!((half[2].x - 3.0).abs() < 1e-5 && (half[2].y - 0.5).abs() < 1e-5);
        let first = trace(&path(), 0.25);
        assert_eq!(first.len(), 2);
        assert!((first[1].x - 1.75).abs() < 1e-5);
    }
}
