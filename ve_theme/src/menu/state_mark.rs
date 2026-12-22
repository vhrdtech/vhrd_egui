//! [`StateMark`]: what a computed thing is doing, as a small mark.
//!
//! The marks read apart without colour: a filled dot for live, a ring filling clockwise for computing, a cross for
//! failed, an open ring for stale, a dashed ring for unsaved and a tick for done.

use std::f32::consts::{PI, TAU};

use egui::epaint::PathShape;
use egui::{
    Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType,
    vec2,
};

use crate::Tokens;

/// The mark's box, points.
pub const MARK_SIZE: f32 = 10.0;
/// Width of the mark's rings and strokes, points.
const RING: f32 = 1.5;
/// The dashes of an unsaved mark's ring.
const DASHES: usize = 6;
/// Points on a whole turn of an arc.
const ARC_POINTS: usize = 32;
/// The share drawn while how far it has come is not known: a quarter, to say it is busy.
const UNKNOWN_SHARE: f32 = 0.25;

/// The state of something computed, recorded or saved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StateMark {
    /// It is being written now.
    Live,
    /// It is being computed: the share done, 0 to 1, or `None` when that is not known.
    Computing(Option<f32>),
    /// It is complete.
    Done,
    /// What it was made from has changed since.
    Stale,
    /// It is not saved.
    Unsaved,
    /// It could not be made.
    Failed,
}

impl StateMark {
    /// Computing at `share`, done from 1 on.
    pub fn at(share: f32) -> Self {
        if share >= 1.0 {
            Self::Done
        } else {
            Self::Computing(Some(share))
        }
    }

    /// Paints the mark in `rect`, [`MARK_SIZE`] square.
    pub fn paint(self, painter: &Painter, tokens: &Tokens, rect: Rect) {
        let c = &tokens.colors;
        let (centre, radius) = (rect.center(), rect.width() / 2.0 - RING / 2.0);
        let disc = radius + RING / 2.0;
        let ring = |color: Color32| Stroke::new(RING, color);
        match self {
            Self::Failed => {
                painter.circle_filled(centre, disc, c.crit);
                let d = radius * 0.5;
                let s = ring(tokens.on(c.crit));
                painter.line_segment([centre + vec2(-d, -d), centre + vec2(d, d)], s);
                painter.line_segment([centre + vec2(-d, d), centre + vec2(d, -d)], s);
            }
            Self::Computing(share) => {
                painter.circle_stroke(centre, radius, ring(c.line_strong));
                let share = share.unwrap_or(UNKNOWN_SHARE);
                if share > 0.0 {
                    painter.add(pie(centre, disc, share, c.primary));
                }
            }
            Self::Live => {
                painter.circle_filled(centre, disc, c.primary);
            }
            Self::Stale => {
                painter.circle_stroke(centre, radius, ring(c.warn));
            }
            Self::Unsaved => {
                let step = TAU / DASHES as f32;
                for k in 0..DASHES {
                    let a = k as f32 * step;
                    let dash = arc_points(centre, radius, (a, a + step / 2.0));
                    painter.add(Shape::line(dash, ring(c.warn)));
                }
            }
            Self::Done => {
                let d = radius * 0.7;
                let tick = [vec2(-d, 0.0), vec2(-d * 0.3, d * 0.7), vec2(d, -d * 0.7)];
                painter.add(Shape::line(
                    tick.map(|v| centre + v).to_vec(),
                    ring(c.text_muted),
                ));
            }
        }
    }

    /// The mark in the layout, named `name` for assistive tools and in its tooltip ("computing: 38 %").
    pub fn show(self, ui: &mut Ui, name: &str) -> Response {
        let (rect, r) = ui.allocate_exact_size(Vec2::splat(MARK_SIZE), Sense::hover());
        self.paint(ui.painter(), &Tokens::of_ui(ui), rect);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, name));
        r.on_hover_text(name)
    }
}

/// The points of the arc round `centre` from angle `a0` to `a1`, clockwise from the top.
fn arc_points(centre: Pos2, radius: f32, (a0, a1): (f32, f32)) -> Vec<Pos2> {
    let n = ((a1 - a0) / TAU * ARC_POINTS as f32).ceil().max(1.0) as usize;
    (0..=n)
        .map(|k| {
            let angle = a0 + (a1 - a0) * k as f32 / n as f32;
            centre + radius * vec2(angle.sin(), -angle.cos())
        })
        .collect()
}

/// The share `f` of the disc round `centre`, filled clockwise from the top.
fn pie(centre: Pos2, radius: f32, f: f32, fill: Color32) -> Shape {
    if f >= 1.0 {
        return Shape::circle_filled(centre, radius, fill);
    }
    let slice = |from: f32, to: f32| {
        let points = std::iter::once(centre).chain(arc_points(centre, radius, (from, to)));
        Shape::Path(PathShape::convex_polygon(
            points.collect(),
            fill,
            Stroke::NONE,
        ))
    };
    // A share past half is not convex: two slices.
    if f > 0.5 {
        Shape::Vec(vec![slice(0.0, PI), slice(PI, f * TAU)])
    } else {
        slice(0.0, f * TAU)
    }
}
