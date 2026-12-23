//! [`ColorMapRow`]: one colour map out of a few; [`LevelBar`]: how far down the map reaches.

use egui::{
    Align2, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, WidgetType,
    pos2, vec2,
};

use super::look::Look;
use super::say::{Say, says};
use super::steps::{arrow_steps, drag_handle, step_index};
use crate::paint::{self, ColorRamp as _, Gradient};

const ROW_HEIGHT: f32 = 20.0;
const STRIP_HEIGHT: f32 = 14.0;
const STRIP_GAP: f32 = 3.0;
/// The outline of the chosen map stands this far off it, points.
const OUTLINE_GAP: f32 = 1.0;
/// Room for that outline at the ends of the row, points.
const OUTLINE_ROOM: f32 = 3.0;

const LEVEL_HEIGHT: f32 = 26.0;
/// The scale's strip, its top and height, points.
const SCALE_TOP: f32 = 3.0;
const SCALE_HEIGHT: f32 = 9.0;
/// The names under the scale start here, points.
const NAME_TOP: f32 = 13.0;
const HANDLE: egui::Vec2 = vec2(5.0, 15.0);
/// How far beside the thin handle a press still takes it, points.
const HANDLE_REACH: f32 = 3.0;
/// The nearest a name's middle comes to the scale's left end, points.
const NAME_INSET: f32 = 8.0;

/// A colour map.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorMap {
    /// Its colours from low to high.
    pub gradient: Gradient,
    /// Its name, for assistive tools.
    pub name: String,
    /// What it is, on hover: its name, that it is the default.
    pub tooltip: String,
}

impl ColorMap {
    /// `gradient`, its name also its tooltip.
    pub fn new(name: impl Into<String>, gradient: Gradient) -> Self {
        let name = name.into();
        Self {
            gradient,
            tooltip: name.clone(),
            name,
        }
    }
}

/// Colour maps side by side over the width on offer, the chosen one outlined.
#[must_use = "call .show()"]
pub struct ColorMapRow<'a> {
    pick: &'a mut usize,
    maps: &'a [ColorMap],
    say: Say,
}

impl<'a> ColorMapRow<'a> {
    /// `pick`, an index into `maps`.
    pub fn new(pick: &'a mut usize, maps: &'a [ColorMap]) -> Self {
        Self {
            pick,
            maps,
            say: Say::default(),
        }
    }

    says!();

    /// Draws the row; `changed()` when another map was picked.
    pub fn show(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), ROW_HEIGHT));
        // Under the strips; off, it is their one response and says why.
        let line = self.say.place(ui, rect, id, Sense::hover());
        let mut r = self.say.on(line.r, "");
        let before = *self.pick;
        let inside = rect.shrink2(vec2(OUTLINE_ROOM, 0.0));
        let count = self.maps.len().max(1) as f32;
        let width = (inside.width() - STRIP_GAP * (count - 1.0)) / count;
        for (i, map) in self.maps.iter().enumerate() {
            let at = Rect::from_center_size(
                pos2(
                    inside.left() + i as f32 * (width + STRIP_GAP) + width * 0.5,
                    rect.center().y,
                ),
                vec2(width, STRIP_HEIGHT),
            );
            let radius = look.tokens.radius.s;
            let ramp = paint::linear(|t| map.gradient.at(t), at.left_center(), at.right_center());
            paint::fill(&line.painter, at, f32::from(radius), ramp);
            let dot = line.on.then(|| ui.interact(at, id.with(i), Sense::click()));
            if dot.as_ref().is_some_and(Response::clicked) {
                *self.pick = i;
            }
            let chosen = *self.pick == i;
            let stroke = if dot.as_ref().is_some_and(crate::shows_focus) {
                Some(Stroke::new(look.edge_width(), look.tokens.colors.focus))
            } else if chosen {
                Some(Stroke::new(look.edge_width(), look.primary))
            } else {
                None
            };
            if let Some(stroke) = stroke {
                line.painter.rect_stroke(
                    at.expand(OUTLINE_GAP),
                    radius,
                    stroke,
                    StrokeKind::Outside,
                );
            }
            if let Some(dot) = dot {
                dot.widget_info(|| {
                    WidgetInfo::selected(WidgetType::RadioButton, true, chosen, &map.name)
                });
                dot.on_hover_text(&map.tooltip);
            }
        }
        if *self.pick != before {
            r.mark_changed();
        }
        r
    }
}

/// A stop of a [`LevelBar`].
#[derive(Clone, Debug, PartialEq)]
pub struct Level {
    /// Its name under the scale: "90".
    pub name: String,
    /// Where it stands on the scale, 0 at the left end to 1 at the right.
    pub at: f32,
}

impl Level {
    /// The stop `name` at `at`, 0 to 1.
    pub fn new(name: impl Into<String>, at: f32) -> Self {
        Self {
            name: name.into(),
            at: at.clamp(0.0, 1.0),
        }
    }
}

/// Where a colour map starts on a scale of levels: left of the handle everything has the map's first colour, right of
/// it the map runs to its last. Drag the handle, click a stop's name, or use the arrow keys; a press on the scale moves
/// nothing.
#[must_use = "pass it to ui.add()"]
pub struct LevelBar<'a> {
    name: String,
    pick: &'a mut usize,
    levels: &'a [Level],
    map: &'a Gradient,
    caption: String,
    say: Say,
}

impl<'a> LevelBar<'a> {
    /// `pick`, an index into `levels`, on a scale in the colours of `map`, called `name` by assistive tools.
    pub fn new(
        name: impl Into<String>,
        pick: &'a mut usize,
        levels: &'a [Level],
        map: &'a Gradient,
    ) -> Self {
        Self {
            name: name.into(),
            pick,
            levels,
            map,
            caption: String::new(),
            say: Say::default(),
        }
    }

    /// The scale's unit, under its right end: "dB below top".
    pub fn caption(mut self, text: impl Into<String>) -> Self {
        self.caption = text.into();
        self
    }

    says!();

    /// The levels from left to right, each its index: the order the arrow keys step in.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.levels.len()).collect();
        order.sort_by(|&a, &b| self.levels[a].at.total_cmp(&self.levels[b].at));
        order
    }

    /// The level nearest to `at` on the scale.
    fn nearest(&self, at: f32) -> Option<usize> {
        let far = |i: &usize| (self.levels[*i].at - at).abs();
        (0..self.levels.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Where the picked level stands on the scale.
    fn low(&self) -> f32 {
        self.levels.get(*self.pick).map_or(0.0, |l| l.at)
    }

    /// The level whose name under the scale was clicked. The arrow keys reach them all, so none is a stop of Tab.
    fn name_clicked(&self, ui: &Ui, rect: Rect, id: Id) -> Option<usize> {
        let mut clicked = None;
        for (i, level) in self.levels.iter().enumerate() {
            let top = name_at(rect, level.at);
            let height = rect.bottom() - top.y;
            let at = Rect::from_min_size(
                pos2(top.x - NAME_INSET, top.y),
                vec2(2.0 * NAME_INSET, height),
            );
            let r = ui.interact(at, id.with(("level", i)), Sense::CLICK);
            if r.clicked() {
                clicked = Some(i);
            }
            r.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, true, i == *self.pick, &level.name)
            });
        }
        clicked
    }

    fn paint(&self, look: &Look, p: &egui::Painter, rect: Rect, on: bool) {
        let scale = Rect::from_min_size(
            pos2(rect.left(), rect.top() + SCALE_TOP),
            vec2(rect.width(), SCALE_HEIGHT),
        );
        let x_of = |at: f32| scale.left() + scale.width() * at;
        let low = self.low();
        let radius = look.tokens.radius.s;
        // The low part first and whole, the map over it from the handle on.
        p.rect_filled(scale, radius, self.map.at(0.0));
        let ramp = Rect::from_min_max(pos2(x_of(low), scale.top()), scale.max);
        let colors = paint::linear(|t| self.map.at(t), ramp.left_center(), ramp.right_center());
        paint::fill(p, ramp, 0.0, colors);
        p.rect_stroke(scale, radius, look.thin(look.line), StrokeKind::Outside);
        let font = look.mono_font(look.tokens.type_scale.small.size);
        for (i, level) in self.levels.iter().enumerate() {
            let ink = if i == *self.pick {
                look.ink
            } else {
                look.muted
            };
            let at = name_at(rect, level.at);
            p.text(at, Align2::CENTER_TOP, &level.name, font.clone(), ink);
        }
        p.text(
            pos2(rect.right(), rect.top() + NAME_TOP),
            Align2::RIGHT_TOP,
            &self.caption,
            font,
            look.muted,
        );
        p.rect(
            handle_rect(rect, low),
            radius,
            if on { look.ink } else { look.muted },
            look.thin(look.tokens.colors.surface),
            StrokeKind::Outside,
        );
    }
}

/// The handle of a [`LevelBar`] at `rect`, for a level at `at` on its scale.
fn handle_rect(rect: Rect, at: f32) -> Rect {
    let x = rect.left() + rect.width() * at;
    Rect::from_min_size(pos2(x - HANDLE.x * 0.5, rect.top()), HANDLE)
}

/// The top middle of the name of a level at `at` on the scale.
fn name_at(rect: Rect, at: f32) -> egui::Pos2 {
    let x = rect.left() + rect.width() * at;
    pos2(x.max(rect.left() + NAME_INSET), rect.top() + NAME_TOP)
}

impl Widget for LevelBar<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let look = Look::of(ui);
        let (id, rect) = ui.allocate_space(vec2(ui.available_width(), LEVEL_HEIGHT));
        let sense = Sense::focusable_noninteractive();
        let mut part = self.say.place(ui, rect, id, sense);
        let before = *self.pick;
        if part.on {
            let handle = handle_rect(rect, self.low()).expand2(vec2(HANDLE_REACH, 0.0));
            if let Some(x) = drag_handle(ui, &mut part.r, handle) {
                let at = (x - rect.left()) / rect.width().max(1.0);
                *self.pick = self.nearest(at).unwrap_or(before);
            }
            if let Some(i) = self.name_clicked(ui, rect, id) {
                part.r.request_focus();
                *self.pick = i;
            }
            let steps = arrow_steps(ui, &part.r);
            let order = self.order();
            if steps != 0
                && let Some(place) = order.iter().position(|i| i == self.pick)
            {
                *self.pick = order[step_index(place, steps, order.len())];
            }
        }
        if *self.pick != before {
            part.r.mark_changed();
        }
        self.paint(&look, &part.painter, rect, part.on);
        look.focus_ring(&part.painter, rect, look.tokens.radius.s, &part.r);
        part.r.widget_info(|| {
            let mut info = WidgetInfo::slider(part.on, *self.pick as f64, &self.name);
            info.current_text_value = self.levels.get(*self.pick).map(|l| l.name.clone());
            info
        });
        self.say.on(part.r, &self.name)
    }
}
