//! Painting the bar's parts: cells, lights, bars and the progress strip, all on the pixel grid.

use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, pos2, vec2};
use ve_theme::{LightStyle, PerforatedLight, Tokens};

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

/// The ground of an item that is on, or whose popover is open.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Held {
    No,
    /// Its popover is open: a stronger neutral ground.
    Open,
    /// A toggle that is on: turned round, as every button that is on (THM-58).
    On,
    /// A toggle that is on and cannot be used now.
    OnOff,
}

/// How an item is marked: a `hover` ground while the pointer or the focus is on an item that can be clicked, the
/// ground of what is on or open, a focus ring.
#[derive(Clone, Copy)]
pub(super) struct Highlight {
    pub fill: bool,
    pub held: Held,
    pub ring: bool,
}

/// How much of the item's height stays free around the ground of what is on or open.
const HELD_INSET: f32 = 0.1;

/// The item's [`Highlight`]. A value item never gets the ground: it shows a value, it is not a button.
pub(super) fn item_highlight(painter: &Painter, m: &Metrics, rect: Rect, h: Highlight) {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    let radius = px.px(f32::from(m.tokens.radius.m));
    if h.fill {
        px.rounded(rect, radius, c.hover);
    }
    let held = match h.held {
        Held::No => None,
        Held::Open | Held::OnOff => Some(c.line_strong),
        Held::On => Some(m.tokens.turned().0),
    };
    if let Some(ground) = held {
        let inset = (rect.height() * HELD_INSET).round();
        px.rounded(rect.shrink(inset), radius, ground);
    }
    if h.ring {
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

/// The content of `cell` at `rect`; the texts of one that is on have the ink of its ground.
pub(super) fn cell(painter: &Painter, m: &Metrics, cell: &Cell, rect: Rect, held: Held) {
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
                let at = pos2(m.snap(gx), m.snap(cy - galley.size().y / 2.0));
                if held == Held::On {
                    let ink = m.tokens.turned().1;
                    painter.galley_with_override_text_color(at, galley.clone(), ink);
                } else {
                    painter.galley(at, galley.clone(), c.text);
                }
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
            Seg::Gap | Seg::Room(_) => {}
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

/// A progress bar: a `line_strong` track and a blue fill: work under way.
pub(super) fn bar(px: &mut Px, m: &Metrics, track: Rect, fraction: Option<f32>) {
    let c = &m.tokens.colors;
    px.rect(track, c.line_strong);
    if let Some(f) = fraction {
        px.rect(
            Rect::from_min_size(track.min, vec2(track.width() * f, track.height())),
            c.status.info.solid,
        );
    }
}

/// The recording light: lit green, in the app's light style (a dot, or a perforated light with its own holes).
fn recording(painter: &Painter, m: &Metrics, centre: Pos2) {
    let live = m.tokens.colors.good;
    match m.tokens.chrome.lights {
        LightStyle::Perforated => {
            let l = PerforatedLight::new(live)
                .lit(true)
                .holes(m.style.recording_holes);
            let side = l.side_px(&m.tokens.perforation, m.ppp) / m.ppp;
            l.paint(painter, &m.tokens, centre - vec2(side / 2.0, side / 2.0));
        }
        LightStyle::Dot => {
            let side = LightStyle::Dot.side(&m.tokens, m.ppp);
            painter.circle_filled(centre, side / 2.0, live);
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

/// The vernier strip's height: the fill as thick as the plain line, the main scale's long ticks under it.
pub(super) fn vernier_height(t: &Tokens) -> f32 {
    t.stroke.thick + t.space.s
}

/// The progress strip on the bar's top edge, on top of the divider.
pub(super) fn strip(m: &Metrics, bar: Rect, fraction: f32, mode: ProgressStrip) -> Mesh {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    let (x0, w) = (bar.left(), bar.width());
    let y = bar.top();
    let done_x = px.snap(x0 + w * fraction);
    match mode {
        ProgressStrip::Off => {}
        ProgressStrip::Plain => {
            px.rect(
                Rect::from_min_max(pos2(x0, y), pos2(done_x, y + m.tokens.stroke.thick)),
                c.status.info.solid,
            );
        }
        ProgressStrip::Vernier => ruler(&mut px, m, bar, done_x),
    }
    px.mesh
}

/// One progress bar with a scale: the fill, and the main scale hanging from it (fixed to the bar, every
/// `space.m`, a long tick every `long_tick_every`, lit where done). Ahead of the fill only the unlit scale
/// shows, so nothing there moves. The exact percent is on the strip's hover, not read off the scale.
fn ruler(px: &mut Px, m: &Metrics, bar: Rect, done_x: f32) {
    let t = &m.tokens;
    let c = &t.colors;
    let BarStyle {
        long_tick_every, ..
    } = m.style;
    let one = px.px(t.stroke.thin) / m.ppp;
    let (x0, y, right) = (bar.left(), bar.top(), bar.right());
    let band = y + px.px(t.stroke.thick) / m.ppp;
    let (long, short) = (t.space.s, t.space.xs);
    let pitch = t.space.m;
    px.rect(
        Rect::from_min_max(pos2(x0, y), pos2(done_x, band)),
        c.status.info.solid,
    );
    let ppp = m.ppp;
    let main_x = |k: f32| (((x0 + k * pitch) * ppp).round()) / ppp;
    let mut k = 0u32;
    loop {
        let tx = main_x(k as f32);
        if tx >= right {
            break;
        }
        let h = if k.is_multiple_of(long_tick_every) {
            long
        } else {
            short
        };
        let color = if tx < done_x {
            c.status.info.solid
        } else {
            c.line_strong
        };
        px.rect(Rect::from_min_size(pos2(tx, band), vec2(one, h)), color);
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ve_theme::{Chrome, Density};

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

    fn quads(mesh: &Mesh) -> Vec<(Rect, Color32)> {
        mesh.vertices
            .chunks(4)
            .map(|q| {
                let r = Rect::from_points(&q.iter().map(|v| v.pos).collect::<Vec<_>>());
                (r, q[0].color)
            })
            .collect()
    }

    /// The vernier stays inside the bar and under its top edge, from the first pixel of progress to the last.
    #[test]
    fn vernier_stays_inside_the_bar() {
        for ppp in [1.0, 1.5, 2.0] {
            let m = metrics(ppp, Density::Comfortable);
            let bar = Rect::from_min_size(pos2(10.0, 20.0), vec2(300.0, 28.0));
            let height = vernier_height(&m.tokens);
            for f in [0.0, 0.004, 0.03, 0.5, 0.996, 1.0] {
                for (r, _) in quads(&strip(&m, bar, f, ProgressStrip::Vernier)) {
                    assert!(
                        r.left() >= bar.left() - 0.01 && r.right() <= bar.right() + 0.01,
                        "f={f} at {ppp}x: {r:?} leaves the bar"
                    );
                    assert!(
                        r.top() >= bar.top() - 0.01 && r.bottom() <= bar.top() + height + 0.51,
                        "f={f} at {ppp}x: {r:?} leaves the strip"
                    );
                }
            }
        }
    }

    /// Ahead of the progress point only the unlit main scale shows, the same at every fraction: nothing there
    /// slides with the fill.
    #[test]
    fn nothing_slides_ahead_of_the_fill() {
        for ppp in [1.0, 2.0] {
            let m = metrics(ppp, Density::Comfortable);
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 28.0));
            let empty = quads(&strip(&m, bar, 0.0, ProgressStrip::Vernier));
            for f in [0.1, 0.3, 0.42, 0.6, 0.777] {
                let done_x = (600.0 * f * ppp).round() / ppp;
                let ahead = |q: &&(Rect, Color32)| q.0.left() >= done_x + 0.01;
                let got: Vec<_> = quads(&strip(&m, bar, f, ProgressStrip::Vernier))
                    .into_iter()
                    .filter(|q| ahead(&q))
                    .collect();
                let want: Vec<_> = empty.iter().filter(ahead).copied().collect();
                assert_eq!(got, want, "f={f} at {ppp}x: only the empty scale ahead");
                assert!(
                    got.iter().all(|q| q.1 == m.tokens.colors.line_strong),
                    "f={f}: the scale ahead is unlit"
                );
            }
        }
    }

    /// Every quad is either the fill (anchored to the bar's left edge) or a tick (`one` stroke wide): nothing
    /// else rides the fill's end now that the vernier is gone.
    #[test]
    fn every_quad_is_the_fill_or_a_tick() {
        for ppp in [1.0, 1.25, 2.0] {
            let m = metrics(ppp, Density::Comfortable);
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 28.0));
            let one = Px::new(ppp).px(m.tokens.stroke.thin) / ppp;
            for k in 0..=1000 {
                let f = k as f32 / 1000.0;
                for (r, _) in quads(&strip(&m, bar, f, ProgressStrip::Vernier)) {
                    assert!(
                        r.left() <= bar.left() + 0.01 || (r.width() - one).abs() < 0.01,
                        "f={f} at {ppp}x: {r:?} is neither the fill nor a tick"
                    );
                }
            }
        }
    }
}
