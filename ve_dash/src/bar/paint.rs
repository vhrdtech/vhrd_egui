//! Painting the bar's parts: cells, lights, bars and the progress strip, all on the pixel grid.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, pos2, vec2};
use ve_theme::{LightStyle, PerforatedLight};

use super::cells::{Cell, Glyph, Metrics, Seg};
use super::draw::Px;
use super::{BarStyle, ProgressStrip};

/// A glyph's shape as a fraction of its square: the error disc's diameter, and the inset of the triangle and
/// the chevron.
const ERROR_DISC: f32 = 0.8;
const GLYPH_INSET: f32 = 0.1;

pub(super) fn ground(painter: &Painter, m: &Metrics, rect: Rect) {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    px.rect(rect, c.surface);
    let top = Rect::from_min_size(rect.min, vec2(rect.width(), m.tokens.stroke.thin));
    px.rect(top, c.line);
    painter.add(Shape::mesh(px.mesh));
}

/// The ground of an item (`selection` for a toggle that is on, else `hover` while hovered) and its focus ring.
pub(super) fn item_highlight(
    painter: &Painter,
    m: &Metrics,
    rect: Rect,
    (selected, fill, ring): (bool, bool, bool),
) {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    let radius = px.px(f32::from(m.tokens.radius.m));
    if selected {
        px.rounded(rect, radius, c.selection);
    } else if fill {
        px.rounded(rect, radius, c.hover);
    }
    if ring {
        let thick = px.px(m.tokens.stroke.thin);
        px.ring(rect, radius + thick, thick, c.focus);
    }
    painter.add(Shape::mesh(px.mesh));
}

/// A divider between two neighbours at `x`.
pub(super) fn divider(painter: &Painter, m: &Metrics, item: Rect) {
    let mut px = Px::new(m.ppp);
    let inset = m.tokens.space.xs;
    let thick = px.px(m.tokens.stroke.thin);
    px.vline(
        m.snap(item.right()),
        item.top() + inset,
        item.bottom() - inset,
        thick,
        m.tokens.colors.line,
    );
    painter.add(Shape::mesh(px.mesh));
}

pub(super) fn cell(painter: &Painter, m: &Metrics, cell: &Cell, rect: Rect) {
    let c = &m.tokens.colors;
    let cy = rect.center().y;
    let mut x = rect.left() + m.pad();
    let mut px = Px::new(m.ppp);
    for seg in &cell.segs {
        let w = m.seg_width(seg);
        let centre = pos2(x + w / 2.0, cy);
        match seg {
            Seg::Text { galley, right, .. } => {
                let gx = if *right { x + w - galley.size().x } else { x };
                painter.galley(
                    pos2(m.snap(gx), m.snap(cy - galley.size().y / 2.0)),
                    galley.clone(),
                    c.text,
                );
            }
            Seg::Light(tone) => m
                .tokens
                .chrome
                .lights
                .paint(painter, &m.tokens, *tone, centre),
            Seg::Recording { paused: true } => {
                let (bw, bh) = (m.tokens.space.xs, m.tokens.space.m);
                for dx in [0.0, m.tokens.space.s] {
                    px.rect(
                        Rect::from_min_size(pos2(x + dx, cy - bh / 2.0), vec2(bw, bh)),
                        c.text_muted,
                    );
                }
            }
            Seg::Recording { paused: false } => recording(painter, m, centre),
            Seg::Gap => {}
            Seg::Glyph(g, color) => glyph(
                &mut px,
                m,
                g,
                *color,
                Rect::from_center_size(centre, vec2(w, w)),
            ),
            Seg::Bar { fraction } => {
                let track = Rect::from_min_size(
                    pos2(x, cy - m.tokens.space.s / 2.0),
                    vec2(w, m.tokens.space.s),
                );
                bar(&mut px, m, track, *fraction);
            }
        }
        x += w;
    }
    painter.add(Shape::mesh(px.mesh));
}

/// A progress bar: a `line_strong` track and a `primary` fill.
pub(super) fn bar(px: &mut Px, m: &Metrics, track: Rect, fraction: Option<f32>) {
    let c = &m.tokens.colors;
    px.rect(track, c.line_strong);
    if let Some(f) = fraction {
        px.rect(
            Rect::from_min_size(track.min, vec2(track.width() * f, track.height())),
            c.primary,
        );
    }
}

/// The recording light: lit `primary`, in the app's light style (a dot, or a perforated light with its own holes).
fn recording(painter: &Painter, m: &Metrics, centre: Pos2) {
    let primary = m.tokens.colors.primary;
    match m.tokens.chrome.lights {
        LightStyle::Perforated => {
            let l = PerforatedLight::new(primary)
                .lit(true)
                .holes(m.style.recording_holes);
            let side = l.side_px(&m.tokens.perforation, m.ppp) / m.ppp;
            l.paint(painter, &m.tokens, centre - vec2(side / 2.0, side / 2.0));
        }
        LightStyle::Dot => {
            let side = LightStyle::Dot.side(&m.tokens, m.ppp);
            painter.circle_filled(centre, side / 2.0, primary);
        }
    }
}

fn glyph(px: &mut Px, m: &Metrics, g: &Glyph, color: Color32, r: Rect) {
    match g {
        Glyph::Error => px.disc(r.center(), r.width() * ERROR_DISC, color),
        Glyph::Warn => px.triangle(r.shrink2(vec2(0.0, r.height() * GLYPH_INSET)), color),
        Glyph::Chevron => {
            let thick = px.px(m.tokens.stroke.medium);
            px.chevron(r.shrink(r.width() * GLYPH_INSET), thick, color);
        }
    }
}

/// The progress strip on the bar's top edge, on top of the divider.
pub(super) fn strip(m: &Metrics, bar: Rect, fraction: f32, mode: ProgressStrip) -> Mesh {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    let one = px.px(m.tokens.stroke.thin) / m.ppp;
    let (x0, w) = (bar.left(), bar.width());
    let y = bar.top();
    let done_x = px.snap(x0 + w * fraction);
    match mode {
        ProgressStrip::Off => {}
        ProgressStrip::Plain => {
            px.rect(
                Rect::from_min_max(pos2(x0, y), pos2(done_x, y + m.tokens.stroke.thick)),
                c.primary,
            );
        }
        ProgressStrip::Vernier => vernier(&mut px, m, bar, done_x, one),
    }
    px.mesh
}

/// The main scale along the edge and, at the progress point, the vernier.
fn vernier(px: &mut Px, m: &Metrics, bar: Rect, done_x: f32, one: f32) {
    let c = &m.tokens.colors;
    let BarStyle {
        long_tick_every,
        vernier_span,
        vernier_divisions,
        ..
    } = m.style;
    let (x0, y, right) = (bar.left(), bar.top(), bar.right());
    let (long, short) = (m.tokens.space.s, m.tokens.space.xs);
    let pitch = m.tokens.space.m;
    px.rect(
        Rect::from_min_max(pos2(x0, y), pos2(done_x, y + one)),
        c.primary,
    );
    let mut main_xs = Vec::new();
    let mut k = 0u32;
    loop {
        let tx = px.snap(x0 + k as f32 * pitch);
        if tx >= right {
            break;
        }
        let h = if k.is_multiple_of(long_tick_every) {
            long
        } else {
            short
        };
        let color = if tx < done_x {
            c.primary
        } else {
            c.line_strong
        };
        px.rect(Rect::from_min_size(pos2(tx, y + one), vec2(one, h)), color);
        main_xs.push(tx);
        k += 1;
    }
    // `divisions` over `span` main pitches: each division is a tenth of a pitch shorter than a main one, and
    // the tick that meets a main tick reads the tenth.
    let step = pitch * vernier_span as f32 / vernier_divisions as f32;
    let top = y + one + long;
    for i in 0..=vernier_divisions {
        let vx = px.snap(done_x + i as f32 * step);
        if vx >= right {
            break;
        }
        let meets = main_xs.iter().any(|&t| (t - vx).abs() < one * 0.5);
        let h = if i == 0 { long } else { short };
        let color = if i == 0 || meets {
            c.primary
        } else {
            c.text_muted
        };
        px.rect(Rect::from_min_size(pos2(vx, top), vec2(one, h)), color);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ve_theme::{Chrome, Density, Tokens};

    use super::*;

    fn metrics(ppp: f32, density: Density) -> Metrics {
        let mut t = Tokens::dark();
        t.chrome = Chrome::for_density(density);
        Metrics::new(Arc::new(t), ppp, BarStyle::default())
    }

    /// Every vertex of the strip sits on a whole pixel, at any scale and progress, from a fractional origin.
    #[test]
    fn strip_vertices_are_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let m = metrics(ppp, Density::Comfortable);
            for mode in [ProgressStrip::Vernier, ProgressStrip::Plain] {
                for f in [0.0, 0.042, 0.42, 0.777, 1.0] {
                    let bar = Rect::from_min_size(pos2(0.3, 100.7), vec2(900.0, 28.0));
                    let mesh = strip(&m, bar, f, mode);
                    assert!(f == 0.0 && mode == ProgressStrip::Plain || !mesh.vertices.is_empty());
                    for v in &mesh.vertices {
                        for a in [v.pos.x, v.pos.y] {
                            let px = a * ppp;
                            assert!(
                                (px - px.round()).abs() < 1e-3,
                                "{mode:?} f={f}: {a} pt is {px} px at {ppp}x"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn off_strip_draws_nothing() {
        let m = metrics(1.0, Density::Comfortable);
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 28.0));
        assert!(strip(&m, bar, 0.5, ProgressStrip::Off).vertices.is_empty());
    }

    /// The vernier's first tick and the one that meets the scale are lit in `primary`.
    #[test]
    fn vernier_lights_the_tick_that_meets_the_scale() {
        let m = metrics(1.0, Density::Comfortable);
        let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 28.0));
        let mesh = strip(&m, bar, 0.42, ProgressStrip::Vernier);
        let low = 1.0 + m.tokens.space.s - 0.5;
        let lit = mesh
            .vertices
            .chunks(4)
            .filter(|q| q[0].pos.y >= low && q[0].color == m.tokens.colors.primary)
            .count();
        assert!(
            lit >= 2,
            "the first tick and at least one meeting tick are primary, got {lit}"
        );
    }
}
