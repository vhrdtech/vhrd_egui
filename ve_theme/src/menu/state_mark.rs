//! [`StateMark`]: what a computed thing is doing, as a small mark.
//!
//! Live is green and computing is blue. The marks also read apart without colour: a filled dot for live, a ring
//! filling clockwise for computing
//! (a sector turning in it while the share done is not known), a cross for
//! failed, an open ring for stale, a dashed ring for unsaved and a tick for done.

use std::f32::consts::TAU;

use egui::{
    Color32, Painter, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, WidgetInfo, WidgetType, vec2,
};

use crate::Tokens;
use crate::paint::{arc_points, pie, turning_pie};

/// The mark's box, points.
pub const MARK_SIZE: f32 = 10.0;
/// Width of the mark's rings and strokes, points.
const RING: f32 = 1.5;
/// The dashes of an unsaved mark's ring.
const DASHES: usize = 6;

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
                match share {
                    None => turning_pie(painter, centre, disc, c.status.info.solid),
                    Some(share) if share > 0.0 => {
                        painter.add(pie(centre, disc, share, c.status.info.solid));
                    }
                    Some(_) => {}
                }
            }
            Self::Live => {
                painter.circle_filled(centre, disc, c.good);
            }
            Self::Stale => {
                painter.circle_stroke(centre, radius, ring(c.warn));
            }
            Self::Unsaved => {
                let step = TAU / DASHES as f32;
                for k in 0..DASHES {
                    let a = k as f32 * step;
                    let dash = arc_points(centre, radius, a, a + step / 2.0);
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
