//! [`ColorRow`]: one colour out of a palette on one line, or a colour of one's own.

use egui::color_picker::{Alpha, color_picker_color32};
use egui::{
    Color32, PopupCloseBehavior, Rect, Response, Sense, StrokeKind, Ui, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::drop_down::drop_down;
use super::look::Look;
use super::say::{Say, says};
use crate::paint::{self, HueRamp};

const HEIGHT: f32 = 20.0;
const DOT: f32 = 12.0;
/// Room for the outline of a dot at the ends of the line, points.
const OUTLINE_ROOM: f32 = 1.0;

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
        // Whole pixels for the dots, the lines and one gap for all of them, or the gaps differ by a pixel.
        let ppp = ui.pixels_per_point();
        let whole = |points: f32| (points * ppp).round() / ppp;
        let (dot_px, bar_px) = (whole(DOT), whole(look.tokens.stroke.thin).max(1.0 / ppp));
        let taken = dots as f32 * dot_px + bars as f32 * bar_px + 2.0 * OUTLINE_ROOM;
        let gaps = (dots + bars).max(2).saturating_sub(1) as f32;
        let gap = ((rect.width() - taken) / gaps * ppp).floor().max(0.0) / ppp;
        let mut x = whole(rect.left() + OUTLINE_ROOM);
        let mut take = |width: f32, height: f32| {
            let top = whole(rect.center().y - height * 0.5);
            let at = Rect::from_min_size(pos2(x, top), vec2(width, height));
            x += width + gap;
            at
        };
        let p = &line.painter;
        let radius = f32::from(look.tokens.radius.s);
        for (i, swatch) in self.palette.iter().enumerate() {
            if self.divided == Some(i) {
                p.rect_filled(take(bar_px, dot_px), 0.0, look.line);
            }
            let at = take(dot_px, dot_px);
            let dot = line
                .on
                .then(|| ui.interact(at.expand(gap * 0.5), id.with(i), Sense::click()));
            if dot.as_ref().is_some_and(Response::clicked) {
                *self.pick = ColorPick::Listed(i);
            }
            let chosen = *self.pick == ColorPick::Listed(i);
            let (inside, mark) = look.swatch(at, gap, chosen, dot.as_ref());
            p.rect_filled(inside, radius, swatch.color);
            if let Some((around, stroke)) = mark {
                p.rect_stroke(around, radius, stroke, StrokeKind::Inside);
            }
            if let Some(dot) = dot {
                dot.widget_info(|| {
                    WidgetInfo::selected(WidgetType::RadioButton, true, chosen, &swatch.name)
                });
                dot.on_hover_text(&swatch.tooltip);
            }
        }
        if let Some(tooltip) = &self.own {
            p.rect_filled(take(bar_px, dot_px), 0.0, look.line);
            let at = take(dot_px, dot_px);
            let dot = line
                .on
                .then(|| ui.interact(at.expand(gap * 0.5), id.with("own"), Sense::click()));
            let chosen = matches!(self.pick, ColorPick::Own(_));
            let (inside, mark) = look.swatch(at, gap, chosen, dot.as_ref());
            let wheel = paint::conic(HueRamp::turn_like(look.primary, 0.0), at.center(), 0.0);
            paint::fill(p, inside, inside.width() * 0.5, wheel);
            if let Some((around, stroke)) = mark {
                p.rect_stroke(around, around.width() * 0.5, stroke, StrokeKind::Inside);
            }
            if let Some(dot) = dot {
                dot.widget_info(|| {
                    WidgetInfo::selected(WidgetType::RadioButton, true, chosen, tooltip)
                });
                pick_own(ui, &dot, self.pick, self.palette);
                dot.on_hover_text(tooltip);
            }
        }
        if *self.pick != before {
            r.mark_changed();
        }
        r
    }
}

/// The colour picker under the wheel `dot`: a click takes the colour in use as one's own and opens it.
fn pick_own(ui: &Ui, dot: &Response, pick: &mut ColorPick, palette: &[Swatch]) {
    let mut color = pick.color(palette).unwrap_or(Color32::GRAY);
    if dot.clicked() {
        *pick = ColorPick::Own(color);
    }
    drop_down(ui, dot, PopupCloseBehavior::CloseOnClickOutside, |ui| {
        if color_picker_color32(ui, &mut color, Alpha::Opaque) {
            *pick = ColorPick::Own(color);
        }
    });
}
