//! [`ColorRow`]: one colour out of a palette on one line, or a colour of one's own.

use egui::color_picker::{Alpha, color_picker_color32};
use egui::{
    Color32, Id, Popup, PopupCloseBehavior, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetInfo, WidgetType, pos2, vec2,
};

use super::flyout::link_popup;
use super::look::Look;
use super::say::{Say, says};
use crate::paint::{self, HueRamp};

const HEIGHT: f32 = 20.0;
const DOT: f32 = 13.0;
/// The outline of the chosen colour stands this far off it, points.
const OUTLINE_GAP: f32 = 1.0;

/// A colour of the palette.
#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    /// The colour.
    pub color: Color32,
    /// Its name, for assistive tools.
    pub name: String,
    /// What it is, on hover: its name, that it is the default.
    pub tooltip: String,
}

impl Swatch {
    /// `color`, its name also its tooltip.
    pub fn new(name: impl Into<String>, color: Color32) -> Self {
        let name = name.into();
        Self {
            color,
            tooltip: name.clone(),
            name,
        }
    }
}

/// The colour a [`ColorRow`] holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorPick {
    /// The palette's colour at this index.
    Listed(usize),
    /// A colour of one's own.
    Own(Color32),
}

impl ColorPick {
    /// The colour, given the palette it was picked from; `None` for an index past its end.
    pub fn color(self, palette: &[Swatch]) -> Option<Color32> {
        match self {
            Self::Listed(i) => palette.get(i).map(|s| s.color),
            Self::Own(color) => Some(color),
        }
    }
}

/// A palette as one line of dots spread over the width on offer, and at its end a wheel that opens a colour picker.
#[must_use = "call .show()"]
pub struct ColorRow<'a> {
    pick: &'a mut ColorPick,
    palette: &'a [Swatch],
    divided: Option<usize>,
    own: Option<String>,
    say: Say,
}

impl<'a> ColorRow<'a> {
    /// `pick` out of `palette`.
    pub fn new(pick: &'a mut ColorPick, palette: &'a [Swatch]) -> Self {
        Self {
            pick,
            palette,
            divided: None,
            own: None,
            say: Say::default(),
        }
    }

    /// A line before the colour at `index`, where the palette changes its meaning: the colours of faults.
    pub fn divide_before(mut self, index: usize) -> Self {
        self.divided = Some(index);
        self
    }

    /// Offers a colour of one's own, `tooltip` on its wheel.
    pub fn own(mut self, tooltip: impl Into<String>) -> Self {
        self.own = Some(tooltip.into());
        self
    }

    says!();

    /// Draws the line; `changed()` when another colour was picked.
    pub fn show(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), HEIGHT));
        // Under the dots; off, it is their one response and says why.
        let line = self.say.place(ui, rect, id, Sense::hover());
        let mut r = self.say.on(line.r, "");
        let before = *self.pick;
        let bars = usize::from(self.divided.is_some()) + usize::from(self.own.is_some());
        let dots = self.palette.len() + usize::from(self.own.is_some());
        let taken = dots as f32 * DOT + bars as f32 * look.tokens.stroke.thin;
        // Half a gap at the ends keeps the outline of the first and the last inside the line.
        let gap = (rect.width() - taken - 2.0 * OUTLINE_ROOM)
            / (dots + bars).max(2).saturating_sub(1) as f32;
        let mut x = rect.left() + OUTLINE_ROOM;
        let place = |x: &mut f32| {
            let at =
                Rect::from_center_size(pos2(*x + DOT * 0.5, rect.center().y), Vec2::splat(DOT));
            *x += DOT + gap;
            at
        };
        let bar = |x: &mut f32| {
            let y = rect.center().y;
            line.painter
                .vline(*x, y - DOT * 0.5..=y + DOT * 0.5, look.thin(look.line));
            *x += look.tokens.stroke.thin + gap;
        };
        for (i, swatch) in self.palette.iter().enumerate() {
            if self.divided == Some(i) {
                bar(&mut x);
            }
            let at = place(&mut x);
            let radius = look.tokens.radius.s;
            line.painter.rect_filled(at, radius, swatch.color);
            if !line.on {
                outline(
                    &line.painter,
                    &look,
                    at,
                    *self.pick == ColorPick::Listed(i),
                    None,
                );
                continue;
            }
            let dot = ui.interact(at.expand(OUTLINE_GAP), id.with(i), Sense::click());
            if dot.clicked() {
                *self.pick = ColorPick::Listed(i);
            }
            let chosen = *self.pick == ColorPick::Listed(i);
            outline(&line.painter, &look, at, chosen, Some(&dot));
            dot.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, line.on, chosen, &swatch.name)
            });
            dot.on_hover_text(&swatch.tooltip);
        }
        if let Some(tooltip) = &self.own {
            bar(&mut x);
            let at = place(&mut x);
            let wheel = paint::conic(HueRamp::turn_like(look.primary, 0.0), at.center(), 0.0);
            paint::fill(&line.painter, at, DOT * 0.5, wheel);
            let chosen = matches!(self.pick, ColorPick::Own(_));
            if line.on {
                let dot = ui.interact(at.expand(OUTLINE_GAP), id.with("own"), Sense::click());
                outline(&line.painter, &look, at, chosen, Some(&dot));
                dot.widget_info(|| {
                    WidgetInfo::selected(WidgetType::RadioButton, line.on, chosen, tooltip)
                });
                pick_own(ui, &dot, self.pick, self.palette);
                dot.on_hover_text(tooltip);
            } else {
                outline(&line.painter, &look, at, chosen, None);
            }
        }
        if *self.pick != before {
            r.mark_changed();
        }
        r
    }
}

/// What the outline of a dot at the end of the line needs beside it, points.
const OUTLINE_ROOM: f32 = 3.0;

/// The outline of a dot: chosen, under the pointer, or with the keyboard.
fn outline(p: &egui::Painter, look: &Look, dot: Rect, chosen: bool, r: Option<&Response>) {
    let hot = r.is_some_and(Response::hovered);
    let stroke = if r.is_some_and(Response::has_focus) {
        Stroke::new(look.edge_width(), look.tokens.colors.focus)
    } else if chosen {
        Stroke::new(look.edge_width(), look.primary)
    } else if hot {
        look.thin(look.muted)
    } else {
        return;
    };
    p.rect_stroke(
        dot.expand(OUTLINE_GAP),
        look.tokens.radius.s,
        stroke,
        StrokeKind::Outside,
    );
}

/// The colour picker under the wheel `dot`: a click takes the colour in use as one's own and opens it.
fn pick_own(ui: &Ui, dot: &Response, pick: &mut ColorPick, palette: &[Swatch]) {
    let open_id: Id = dot.id.with("open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let mut color = pick.color(palette).unwrap_or(Color32::GRAY);
    if dot.clicked() {
        open = !open;
        *pick = ColorPick::Own(color);
    }
    let popup_id = dot.id.with("picker");
    let was_open = open;
    let shown = Popup::from_response(dot)
        .id(popup_id)
        .open_bool(&mut open)
        .sense(Sense::hover()) // its ground is no stop for Tab
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            if color_picker_color32(ui, &mut color, Alpha::Opaque) {
                *pick = ColorPick::Own(color);
            }
        });
    if shown.is_some() {
        link_popup(ui, popup_id);
    }
    if was_open && !open {
        // Escape closed the picker: the panel under it stays.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    }
    ui.data_mut(|d| d.insert_temp(open_id, open));
}
