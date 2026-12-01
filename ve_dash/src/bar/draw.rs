//! Drawing on the pixel grid. Every shape is built from axis-aligned quads whose edges sit on whole pixels, in
//! one untextured mesh, so nothing is feathered by the renderer.

use egui::{Color32, Mesh, Pos2, Rect, pos2, vec2};

/// A mesh being built in pixel units: callers give points, edges round to whole pixels.
pub(super) struct Px {
    pub mesh: Mesh,
    ppp: f32,
}

impl Px {
    pub(super) fn new(ppp: f32) -> Self {
        Self {
            mesh: Mesh::default(),
            ppp,
        }
    }

    pub(super) fn snap(&self, v: f32) -> f32 {
        (v * self.ppp).round() / self.ppp
    }

    /// Whole pixels in `points`, at least one for anything above zero.
    pub(super) fn px(&self, points: f32) -> f32 {
        let p = (points * self.ppp).round();
        if points > 0.0 { p.max(1.0) } else { 0.0 }
    }

    fn to_px(&self, r: Rect) -> (f32, f32, f32, f32) {
        (
            (r.min.x * self.ppp).round(),
            (r.min.y * self.ppp).round(),
            (r.max.x * self.ppp).round(),
            (r.max.y * self.ppp).round(),
        )
    }

    /// One pixel row `y`, from pixel `x0` to `x1`.
    fn row(&mut self, y: f32, x0: f32, x1: f32, color: Color32) {
        if x1 > x0 {
            let r = Rect::from_min_max(
                pos2(x0 / self.ppp, y / self.ppp),
                pos2(x1 / self.ppp, (y + 1.0) / self.ppp),
            );
            self.mesh.add_colored_rect(r, color);
        }
    }

    /// A filled rectangle, edges rounded to pixels.
    pub(super) fn rect(&mut self, r: Rect, color: Color32) {
        let (x0, y0, x1, y1) = self.to_px(r);
        if x1 > x0 && y1 > y0 {
            let r = Rect::from_min_max(
                pos2(x0 / self.ppp, y0 / self.ppp),
                pos2(x1 / self.ppp, y1 / self.ppp),
            );
            self.mesh.add_colored_rect(r, color);
        }
    }

    /// A rectangle with corners of `radius` pixels, stepped on the grid.
    pub(super) fn rounded(&mut self, r: Rect, radius: f32, color: Color32) {
        let (x0, y0, x1, y1) = self.to_px(r);
        let h = y1 - y0;
        let radius = radius.min(h / 2.0).min((x1 - x0) / 2.0).max(0.0);
        let mut y = y0;
        while y < y1 {
            let i = y - y0;
            let from_edge = i.min(h - 1.0 - i);
            let inset = corner_inset(radius, from_edge);
            self.row(y, x0 + inset, x1 - inset, color);
            y += 1.0;
        }
    }

    /// A ring `thick` pixels wide just inside `r`, corners of `radius` pixels.
    pub(super) fn ring(&mut self, r: Rect, radius: f32, thick: f32, color: Color32) {
        let (x0, y0, x1, y1) = self.to_px(r);
        let h = y1 - y0;
        let radius = radius.min(h / 2.0).min((x1 - x0) / 2.0).max(0.0);
        let inner_radius = (radius - thick).max(0.0);
        let inner_h = h - 2.0 * thick;
        let mut y = y0;
        while y < y1 {
            let i = y - y0;
            let o = corner_inset(radius, i.min(h - 1.0 - i));
            if i < thick || i >= h - thick {
                self.row(y, x0 + o, x1 - o, color);
            } else {
                let j = i - thick;
                let ii = thick + corner_inset(inner_radius, j.min(inner_h - 1.0 - j));
                let ii = ii.max(o + thick);
                self.row(y, x0 + o, x0 + ii, color);
                self.row(y, x1 - ii, x1 - o, color);
            }
            y += 1.0;
        }
    }

    /// A disc of `diameter` points centred on `c`.
    pub(super) fn disc(&mut self, c: Pos2, diameter: f32, color: Color32) {
        let d = self.px(diameter);
        let left = (c.x * self.ppp - d / 2.0).round();
        let top = (c.y * self.ppp - d / 2.0).round();
        for i in 0..d as u32 {
            let dy = i as f32 + 0.5 - d / 2.0;
            let half = ((d / 2.0).powi(2) - dy * dy).max(0.0).sqrt();
            self.row(
                top + i as f32,
                left + (d / 2.0 - half).round(),
                left + (d / 2.0 + half).round(),
                color,
            );
        }
    }

    /// A triangle pointing up that fills `r`.
    pub(super) fn triangle(&mut self, r: Rect, color: Color32) {
        let (x0, y0, x1, y1) = self.to_px(r);
        let (w, h) = (x1 - x0, y1 - y0);
        for i in 0..h as u32 {
            let half = (i as f32 + 0.5) / h * w / 2.0;
            let c = x0 + w / 2.0;
            self.row(
                y0 + i as f32,
                (c - half).round(),
                (c + half).round().max((c - half).round() + 1.0),
                color,
            );
        }
    }

    /// A chevron pointing up in `r`, arms `thick` pixels wide.
    pub(super) fn chevron(&mut self, r: Rect, thick: f32, color: Color32) {
        let (x0, y0, x1, y1) = self.to_px(r);
        let arm = ((x1 - x0) / 2.0).min(y1 - y0).floor();
        let c = ((x0 + x1) / 2.0).round();
        for k in 0..arm as u32 {
            let k = k as f32;
            self.row(y0 + k, c - k - 1.0, c - k - 1.0 + thick, color);
            self.row(y0 + k, c + k - thick + 1.0, c + k + 1.0, color);
        }
    }

    /// A vertical hairline of `thick` pixels at `x`, from `y0` to `y1`.
    pub(super) fn vline(&mut self, x: f32, y0: f32, y1: f32, thick_px: f32, color: Color32) {
        let w = thick_px / self.ppp;
        self.rect(Rect::from_min_size(pos2(x, y0), vec2(w, y1 - y0)), color);
    }
}

/// How far a row `from_edge` pixels below the top (or above the bottom) is cut in by a corner of `radius`.
fn corner_inset(radius: f32, from_edge: f32) -> f32 {
    if from_edge >= radius {
        return 0.0;
    }
    let dy = radius - from_edge - 0.5;
    radius - (radius * radius - dy * dy).max(0.0).sqrt().round()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_grid(mesh: &Mesh, ppp: f32) {
        for v in &mesh.vertices {
            for a in [v.pos.x, v.pos.y] {
                let p = a * ppp;
                assert!((p - p.round()).abs() < 1e-3, "{a} pt is {p} px at {ppp}x");
            }
        }
    }

    /// Every shape, from a rectangle at a fractional position, lands on whole pixels at any scale.
    #[test]
    fn every_shape_is_on_whole_pixels() {
        for ppp in [1.0, 1.25, 1.5, 2.0] {
            let mut px = Px::new(ppp);
            let r = Rect::from_min_size(pos2(10.3, 4.7), vec2(37.4, 22.2));
            px.rect(r, Color32::RED);
            px.rounded(r, 4.0, Color32::RED);
            px.ring(r, 4.0, 1.0, Color32::RED);
            px.disc(pos2(20.3, 9.9), 8.0, Color32::RED);
            px.triangle(r, Color32::RED);
            px.chevron(r, 2.0, Color32::RED);
            px.vline(3.3, 1.2, 25.0, 1.0, Color32::RED);
            assert!(!px.mesh.vertices.is_empty());
            on_grid(&px.mesh, ppp);
        }
    }

    #[test]
    fn a_rounded_rect_is_cut_at_its_corners_only() {
        let mut px = Px::new(1.0);
        px.rounded(
            Rect::from_min_size(pos2(0.0, 0.0), vec2(20.0, 20.0)),
            4.0,
            Color32::RED,
        );
        let top = px.mesh.vertices[0].pos;
        assert!(top.x > 0.0, "the first row starts inside the corner");
        let widest = px
            .mesh
            .vertices
            .iter()
            .map(|v| v.pos.x)
            .fold(f32::MAX, f32::min);
        assert_eq!(widest, 0.0, "the middle rows reach the edge");
    }
}
