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

/// How an item is marked: a `hover` ground while the pointer or the focus is on an item that can be clicked, a
/// short `primary` line under a toggle that is on or an item whose popover is open, a focus ring.
#[derive(Clone, Copy)]
pub(super) struct Highlight {
    pub fill: bool,
    pub line: bool,
    pub ring: bool,
}

/// The item's [`Highlight`]. A value item never gets the ground: it shows a value, it is not a button.
pub(super) fn item_highlight(painter: &Painter, m: &Metrics, rect: Rect, h: Highlight) {
    let c = &m.tokens.colors;
    let mut px = Px::new(m.ppp);
    let radius = px.px(f32::from(m.tokens.radius.m));
    if h.fill {
        px.rounded(rect, radius, c.hover);
    }
    if h.line {
        px.rect(toggle_line(m, rect), c.primary);
    }
    if h.ring {
        let thick = px.px(m.tokens.stroke.thin);
        px.ring(rect, radius + thick, thick, c.focus);
    }
    painter.add(Shape::mesh(px.mesh));
}

/// The line under an item that is on or open: `toggle_line_pitches` wide (at most the item), `stroke.thick` high,
/// centred on the item's bottom edge.
pub(super) fn toggle_line(m: &Metrics, item: Rect) -> Rect {
    let width = (m.style.toggle_line_pitches as f32 * m.tokens.space.m).min(item.width());
    let height = m.tokens.stroke.thick;
    Rect::from_min_size(
        pos2(
            m.snap(item.center().x - width / 2.0),
            m.snap(item.bottom() - height),
        ),
        vec2(width, height),
    )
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

/// The vernier strip's height: the fill as thick as the plain line, the main scale's long ticks under it, and
/// the vernier's ticks under those.
pub(super) fn vernier_height(t: &Tokens) -> f32 {
    t.stroke.thick + 2.0 * t.space.s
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
                c.primary,
            );
        }
        ProgressStrip::Vernier => vernier(&mut px, m, bar, done_x),
    }
    px.mesh
}

/// One progress bar with a scale: the fill, the main scale hanging from it (fixed to the bar, lit where done),
/// and the vernier riding the fill's end inside the done part, on a plate closed onto the fill. The vernier tick
/// that meets a main tick runs the strip's full height on it and reads the tenth of a pitch. Ahead of the fill
/// only the unlit main scale shows, so nothing there moves.
fn vernier(px: &mut Px, m: &Metrics, bar: Rect, done_x: f32) {
    let t = &m.tokens;
    let c = &t.colors;
    let BarStyle {
        long_tick_every,
        vernier_span,
        vernier_divisions,
        ..
    } = m.style;
    let one = px.px(t.stroke.thin) / m.ppp;
    let (x0, y, right) = (bar.left(), bar.top(), bar.right());
    let band = y + px.px(t.stroke.thick) / m.ppp;
    let bottom = px.snap(y + vernier_height(t));
    let (long, short) = (t.space.s, t.space.xs);
    let pitch = t.space.m;
    px.rect(
        Rect::from_min_max(pos2(x0, y), pos2(done_x, band)),
        c.primary,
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
            c.primary
        } else {
            c.line_strong
        };
        px.rect(Rect::from_min_size(pos2(tx, band), vec2(one, h)), color);
        k += 1;
    }
    // `divisions` over `span` main pitches, laid back from the fill's end. Tick i sits at i * span / divisions
    // pitches behind it and meets a main tick when that offset matches the fill's fraction of a pitch; with
    // 10 over 11 the meeting tick's index is the tenth. Only the meeting tick is decided here, so exactly one
    // reads, at the main tick's own pixel.
    let along = (done_x - x0) / pitch;
    let ratio = vernier_span as f32 / vernier_divisions as f32;
    let off = |i: u32| {
        let d = along - i as f32 * ratio;
        (d - d.round()).abs()
    };
    let reading = (0..vernier_divisions)
        .min_by(|&a, &b| off(a).total_cmp(&off(b)))
        .unwrap_or(0);
    // The vernier's plate: a base line under its ticks, closed onto the fill by the zero tick, so the fill
    // and its vernier read as one head; the reading tick crosses from the main tick to the base.
    if done_x - one < x0 - 0.01 {
        return; // no progress yet: no fill to ride
    }
    let mut far = done_x;
    for i in 0..=vernier_divisions {
        let at = along - i as f32 * ratio;
        if at < 0.0 {
            break;
        }
        let (vx, top) = if i == 0 {
            (done_x - one, band)
        } else if i == reading {
            (main_x(at.round()), band)
        } else {
            (px.snap(x0 + at * pitch), bottom - short)
        };
        px.rect(
            Rect::from_min_max(pos2(vx, top), pos2(vx + one, bottom)),
            c.primary,
        );
        far = vx;
    }
    px.rect(
        Rect::from_min_max(pos2(far, bottom - one), pos2(done_x, bottom)),
        c.primary,
    );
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

    /// Besides the zero tick closing the plate at the fill's end, at most one vernier tick runs the strip's full
    /// height, on the main tick it meets; its index is the tenth of the main pitch the fill has reached. Without
    /// one the zero tick reads.
    #[test]
    fn one_full_tick_reads_the_tenth() {
        for ppp in [1.0, 1.25, 2.0] {
            let m = metrics(ppp, Density::Comfortable);
            let t = &m.tokens;
            let pitch = t.space.m;
            let step = pitch * m.style.vernier_span as f32 / m.style.vernier_divisions as f32;
            let band = Px::new(ppp).px(t.stroke.thick) / ppp;
            let bottom = Px::new(ppp).snap(vernier_height(t));
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(600.0, 28.0));
            for k in 200..=1000 {
                let f = k as f32 / 1000.0;
                let done_x = (600.0 * f * ppp).round() / ppp;
                let full: Vec<_> = quads(&strip(&m, bar, f, ProgressStrip::Vernier))
                    .into_iter()
                    .filter(|(r, _)| r.top() <= band + 0.01 && r.bottom() >= bottom - 0.01)
                    .filter(|(r, _)| r.width() < pitch)
                    .collect();
                assert!(
                    full.iter().any(|(r, _)| (r.right() - done_x).abs() < 0.01),
                    "f={f} at {ppp}x: the zero tick closes the plate on the fill's last pixel"
                );
                let reading: Vec<_> = full
                    .iter()
                    .filter(|(r, _)| r.right() < done_x - 0.01)
                    .collect();
                assert!(
                    reading.len() <= 1,
                    "f={f} at {ppp}x: one reading tick, got {full:?}"
                );
                let i = match reading.first() {
                    Some((r, _)) => {
                        let x = r.left();
                        let on_scale = (x / pitch - (x / pitch).round()).abs() * pitch * ppp;
                        assert!(
                            on_scale < 0.51,
                            "f={f}: the reading tick {x} is on a main tick"
                        );
                        ((done_x - x) / step).round()
                    }
                    None => 0.0,
                };
                let tenths = (done_x / pitch).fract() * 10.0;
                let miss = (tenths - i).rem_euclid(10.0);
                assert!(
                    miss.min(10.0 - miss) <= 0.5 + 1e-3,
                    "f={f} at {ppp}x: tick {i} reads {tenths} tenths"
                );
            }
        }
    }
}
