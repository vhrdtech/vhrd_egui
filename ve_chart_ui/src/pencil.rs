//! Shapes of a scene as triangles, into a mesh that is used again.

use egui::epaint::{PathStroke, tessellator::Path};
use egui::{Color32, Mesh, Pos2, Rect, Vec2, pos2, vec2};
use ve_chart::{GapWhy, Symbol};

/// More dashes than this on one line cannot be told apart, and it is drawn whole.
const DASHES_MAX: f32 = 4_096.0;
/// The step of the pattern of a gap, in points.
const HATCH: f32 = 6.0;
/// The width of the lines of an open symbol, in points.
const SYMBOL_LINE: f32 = 1.3;

/// What shapes are made with, kept so that a warm frame allocates nothing.
#[derive(Clone, Default)]
pub(crate) struct Tools {
    path: Path,
    line: Vec<Pos2>,
    dash: Vec<Pos2>,
    stamp: Mesh,
    edges: Vec<[Pos2; 2]>,
    crossings: Vec<[f32; 2]>,
}

/// Takes everything out of `mesh` and keeps its memory, which `Mesh::clear` gives back.
pub(crate) fn empty(mesh: &mut Mesh) {
    mesh.indices.clear();
    mesh.vertices.clear();
}

/// Draws into one mesh.
pub(crate) struct Pencil<'a> {
    pub(crate) mesh: &'a mut Mesh,
    pub(crate) tools: &'a mut Tools,
    /// Where the scene's corner is.
    pub(crate) origin: Vec2,
    /// A device pixel in points.
    pub(crate) pixel: f32,
}

impl Pencil<'_> {
    pub(crate) fn at(&self, [x, y]: [f32; 2]) -> Pos2 {
        pos2(x, y) + self.origin
    }

    /// A rectangle, a pixel wide and high at least.
    pub(crate) fn rect(&mut self, a: Pos2, b: Pos2, colour: Color32) {
        let mut rect = Rect::from_two_pos(a, b);
        for i in 0..2 {
            if rect.max[i] - rect.min[i] < self.pixel {
                rect.min[i] = (rect.center()[i] / self.pixel).floor() * self.pixel;
                rect.max[i] = rect.min[i] + self.pixel;
            }
        }
        self.mesh.add_colored_rect(rect, colour);
    }

    /// A straight line along the pixels, on whole ones.
    fn ruled(&mut self, a: Pos2, b: Pos2, width: f32, colour: Color32) {
        let across = usize::from(a.x != b.x);
        let wide = (width / self.pixel).round().max(1.0) * self.pixel;
        let mut rect = Rect::from_two_pos(a, b);
        rect.min[across] = ((a[across] - wide / 2.0) / self.pixel).round() * self.pixel;
        rect.max[across] = rect.min[across] + wide;
        self.mesh.add_colored_rect(rect, colour);
    }

    /// A line through `points`. `dashes` are the lengths drawn and left out in turn. Along the pixels it is as sharp as
    /// they are where `is_ruled`.
    pub(crate) fn line(
        &mut self,
        points: impl Iterator<Item = [f32; 2]>,
        (width, colour): (f32, Color32),
        dashes: (&[f32], bool),
    ) {
        let (dashes, is_ruled) = dashes;
        let mut line = std::mem::take(&mut self.tools.line);
        line.clear();
        for p in points {
            let p = self.at(p);
            if line.last() != Some(&p) {
                line.push(p);
            }
        }
        let is_level = |w: &[Pos2]| w[0].x == w[1].x || w[0].y == w[1].y;
        if is_ruled && dashes.is_empty() && line.windows(2).all(is_level) {
            for w in line.windows(2) {
                self.ruled(w[0], w[1], width, colour);
            }
        } else if dashes.is_empty() {
            self.stroke(&line, width, colour);
        } else {
            self.dashed(&line, (width, colour), dashes);
        }
        self.tools.line = line;
    }

    fn stroke(&mut self, line: &[Pos2], width: f32, colour: Color32) {
        if line.len() < 2 {
            return;
        }
        let path = &mut self.tools.path;
        path.clear();
        path.add_open_points(line);
        path.stroke_open(self.pixel, &PathStroke::new(width, colour), self.mesh);
    }

    fn dashed(&mut self, line: &[Pos2], (width, colour): (f32, Color32), dashes: &[f32]) {
        let long: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        let period: f32 = dashes.iter().sum::<f32>() * width;
        if period <= 0.0 || long / period > DASHES_MAX {
            return self.stroke(line, width, colour);
        }
        let mut dash = std::mem::take(&mut self.tools.dash);
        dash.clear();
        let mut which = 0;
        let mut left = dashes[0] * width;
        dash.extend(line.first());
        for w in line.windows(2) {
            let length = w[0].distance(w[1]);
            let mut gone = 0.0;
            while length - gone > left {
                gone += left;
                let p = w[0].lerp(w[1], gone / length);
                if which % 2 == 0 {
                    dash.push(p);
                    self.stroke(&dash, width, colour);
                }
                dash.clear();
                which = (which + 1) % dashes.len();
                left = dashes[which] * width;
                if which % 2 == 0 {
                    dash.push(p);
                }
            }
            left -= length - gone;
            if which % 2 == 0 && dash.last() != Some(&w[1]) {
                dash.push(w[1]);
            }
        }
        self.stroke(&dash, width, colour);
        self.tools.dash = dash;
    }

    /// The area between two lines, whose points come in pairs. It is a pixel wide at least.
    pub(crate) fn strip(&mut self, pairs: &[[f32; 2]], colour: Color32) {
        let first = self.mesh.vertices.len() as u32;
        let pairs = pairs.as_chunks::<2>().0;
        for pair in pairs {
            let [mut a, mut b] = pair.map(|p| self.at(p));
            let apart = b - a;
            if apart.length() < self.pixel {
                let way = if apart.x.abs() > apart.y.abs() {
                    vec2(1.0, 0.0)
                } else {
                    vec2(0.0, 1.0)
                };
                let middle = a.lerp(b, 0.5);
                (a, b) = (
                    middle - way * self.pixel / 2.0,
                    middle + way * self.pixel / 2.0,
                );
            }
            self.mesh.colored_vertex(a, colour);
            self.mesh.colored_vertex(b, colour);
        }
        for i in 0..pairs.len().saturating_sub(1) as u32 {
            let k = first + 2 * i;
            self.mesh.add_triangle(k, k + 1, k + 2);
            self.mesh.add_triangle(k + 1, k + 2, k + 3);
        }
    }

    /// The area in a closed line, hollow where the line goes about it twice.
    pub(crate) fn fill(&mut self, points: &[[f32; 2]], colour: Color32) {
        let mut line = std::mem::take(&mut self.tools.line);
        line.clear();
        for &p in points {
            let p = self.at(p);
            if line.last() != Some(&p) {
                line.push(p);
            }
        }
        while line.len() > 1 && line.first() == line.last() {
            line.pop();
        }
        if line.len() > 2 {
            if is_convex(&line) {
                let path = &mut self.tools.path;
                path.clear();
                path.add_line_loop(&line);
                path.fill(self.pixel, colour, self.mesh);
            } else {
                self.fill_rows(&line, colour);
            }
        }
        self.tools.line = line;
    }

    /// Fills row by row of pixels, each stretch with soft ends as wide as its edge takes to cross the row.
    fn fill_rows(&mut self, line: &[Pos2], colour: Color32) {
        let mut edges = std::mem::take(&mut self.tools.edges);
        let mut crossings = std::mem::take(&mut self.tools.crossings);
        edges.clear();
        let next = line.iter().cycle().skip(1);
        edges.extend(
            line.iter()
                .zip(next)
                .filter(|(a, b)| a.y != b.y)
                .map(|(a, b)| if a.y < b.y { [*a, *b] } else { [*b, *a] }),
        );
        edges.sort_unstable_by(|a, b| a[0].y.total_cmp(&b[0].y));
        let low = edges.iter().map(|e| e[1].y).fold(f32::MIN, f32::max);
        let top = edges.first().map_or(low, |e| e[0].y);
        let first = (top / self.pixel).floor() as i64;
        let last = (low / self.pixel).ceil() as i64;
        for row in first..last {
            let from = row as f32 * self.pixel;
            let y = from + self.pixel / 2.0;
            let started = edges.partition_point(|e| e[0].y <= y);
            crossings.clear();
            crossings.extend(
                edges[..started]
                    .iter()
                    .filter(|e| e[1].y > y)
                    .map(|[a, b]| {
                        let slope = (b.x - a.x) / (b.y - a.y);
                        let soft = slope.abs().clamp(1.0, 64.0) * self.pixel / 2.0;
                        [a.x + (y - a.y) * slope, soft]
                    }),
            );
            crossings.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
            for [a, b] in crossings.as_chunks::<2>().0 {
                let half = (b[0] - a[0]) / 2.0;
                let (left, right) = (a[1].min(half), b[1].min(half));
                let across = [a[0] - left, a[0] + left, b[0] - right, b[0] + right];
                let k = self.mesh.vertices.len() as u32;
                for (i, x) in across.into_iter().enumerate() {
                    let c = if i % 3 == 0 {
                        Color32::TRANSPARENT
                    } else {
                        colour
                    };
                    self.mesh.colored_vertex(pos2(x, from), c);
                    self.mesh.colored_vertex(pos2(x, from + self.pixel), c);
                }
                for i in [k, k + 2, k + 4] {
                    self.mesh.add_triangle(i, i + 1, i + 2);
                    self.mesh.add_triangle(i + 1, i + 2, i + 3);
                }
            }
        }
        self.tools.edges = edges;
        self.tools.crossings = crossings;
    }

    /// `symbol` at each point, the same shapes as in an SVG.
    pub(crate) fn symbols(
        &mut self,
        points: &[[f32; 2]],
        (symbol, size): (Symbol, f32),
        colour: Color32,
    ) {
        let mut stamp = std::mem::take(&mut self.tools.stamp);
        empty(&mut stamp);
        Pencil {
            mesh: &mut stamp,
            tools: self.tools,
            origin: Vec2::ZERO,
            pixel: self.pixel,
        }
        .symbol(symbol, size / 2.0, colour);
        self.mesh
            .reserve_vertices(points.len() * stamp.vertices.len());
        self.mesh
            .reserve_triangles(points.len() * stamp.indices.len() / 3);
        for &p in points {
            let to = self.at(p).to_vec2();
            let first = self.mesh.vertices.len() as u32;
            self.mesh
                .indices
                .extend(stamp.indices.iter().map(|i| i + first));
            self.mesh.vertices.extend(stamp.vertices.iter().map(|v| {
                let mut v = *v;
                v.pos += to;
                v
            }));
        }
        self.tools.stamp = stamp;
    }

    /// One symbol about the origin, `r` from its middle to its side.
    fn symbol(&mut self, symbol: Symbol, r: f32, colour: Color32) {
        let open = (SYMBOL_LINE, colour);
        match symbol {
            Symbol::Dot | Symbol::Ring => {
                let path = &mut self.tools.path;
                path.clear();
                path.add_circle(Pos2::ZERO, r);
                if symbol == Symbol::Dot {
                    path.fill(self.pixel, colour, self.mesh);
                } else {
                    path.stroke_closed(self.pixel, &PathStroke::new(open.0, open.1), self.mesh);
                }
            }
            Symbol::Square => {
                let s = 0.9 * r;
                self.fill(&[[-s, -s], [s, -s], [s, s], [-s, s]], colour);
            }
            Symbol::Triangle => {
                self.fill(
                    &[[0.0, -1.1 * r], [1.1 * r, 0.9 * r], [-1.1 * r, 0.9 * r]],
                    colour,
                );
            }
            Symbol::Diamond => {
                let s = 1.2 * r;
                self.fill(&[[0.0, -s], [s, 0.0], [0.0, s], [-s, 0.0]], colour);
            }
            Symbol::Plus | Symbol::Cross => {
                let lines = if symbol == Symbol::Plus {
                    let s = 1.1 * r;
                    [[[-s, 0.0], [s, 0.0]], [[0.0, -s], [0.0, s]]]
                } else {
                    let s = 0.9 * r;
                    [[[-s, -s], [s, s]], [[-s, s], [s, -s]]]
                };
                for line in lines {
                    self.line(line.into_iter(), open, (&[], false));
                }
            }
        }
    }

    /// The pattern of a gap over `rect`: strokes, crossed strokes or dots by its reason.
    pub(crate) fn hatch(&mut self, rect: &ve_chart::Rect, why: GapWhy, colour: Color32) {
        let ([x0, y0], [x1, y1]) = (rect.min, rect.max);
        let steps = |from: f32, to: f32| (from / HATCH).floor() as i32..=(to / HATCH).ceil() as i32;
        if why == GapWhy::LeftOut {
            for row in steps(y0, y1) {
                for column in steps(x0, x1) {
                    let at = [column as f32 * HATCH + 1.0, row as f32 * HATCH + 2.5];
                    let is_in =
                        at[0] >= x0 && at[0] + 1.0 <= x1 && at[1] >= y0 && at[1] + 1.0 <= y1;
                    if is_in {
                        let (a, b) = (self.at(at), self.at([at[0] + 1.0, at[1] + 1.0]));
                        self.rect(a, b, colour);
                    }
                }
            }
            return;
        }
        // from the lower left to the upper right: x + y is the same all along
        for sum in steps(x0 + y0, x1 + y1).map(|k| k as f32 * HATCH) {
            let (from, to) = (x0.max(sum - y1), x1.min(sum - y0));
            if from < to {
                let line = [[from, sum - from], [to, sum - to]];
                self.line(line.into_iter(), (1.0, colour), (&[], false));
            }
        }
        if why == GapWhy::NotTrusted {
            for apart in steps(x0 - y1, x1 - y0).map(|k| k as f32 * HATCH) {
                let (from, to) = (x0.max(y0 + apart), x1.min(y1 + apart));
                if from < to {
                    let line = [[from, from - apart], [to, to - apart]];
                    self.line(line.into_iter(), (1.0, colour), (&[], false));
                }
            }
        }
    }
}

/// Whether a closed line turns one way all about, once.
fn is_convex(line: &[Pos2]) -> bool {
    let n = line.len();
    let way = |i: usize| line[(i + 1) % n] - line[i % n];
    let (mut left, mut right, mut turns) = (false, false, 0);
    for i in 0..n {
        let (a, b) = (way(i), way(i + 1));
        let cross = a.x * b.y - a.y * b.x;
        left |= cross < 0.0;
        right |= cross > 0.0;
        turns += usize::from((a.x < 0.0) != (b.x < 0.0));
    }
    !(left && right) && turns <= 2
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(what: impl FnOnce(&mut Pencil<'_>)) -> Mesh {
        let mut mesh = Mesh::default();
        what(&mut Pencil {
            mesh: &mut mesh,
            tools: &mut Tools::default(),
            origin: Vec2::ZERO,
            pixel: 1.0,
        });
        assert!(mesh.is_valid());
        assert!(mesh.vertices.iter().all(|v| v.pos.is_finite()));
        mesh
    }

    /// The area of a mesh, each part as much as it covers.
    fn area(mesh: &Mesh) -> f32 {
        let part = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let (p, q) = (b.pos - a.pos, c.pos - a.pos);
            let strong = [a, b, c].map(|v| f32::from(v.color.a()) / 255.0);
            (p.x * q.y - p.y * q.x).abs() / 2.0 * strong.iter().sum::<f32>() / 3.0
        };
        mesh.indices.as_chunks::<3>().0.iter().map(part).sum()
    }

    #[test]
    fn a_hollow_area_stays_hollow() {
        let outer = [
            [0.0, 0.0],
            [40.0, 0.0],
            [40.0, 40.0],
            [0.0, 40.0],
            [0.0, 0.0],
        ];
        let inner = [
            [10.0, 10.0],
            [30.0, 10.0],
            [30.0, 30.0],
            [10.0, 30.0],
            [10.0, 10.0],
        ];
        let ring: Vec<_> = outer.into_iter().chain(inner).chain([[0.0, 0.0]]).collect();
        let mesh = draw(|p| p.fill(&ring, Color32::WHITE));
        assert!((area(&mesh) - 1_200.0).abs() < 25.0, "{}", area(&mesh));
    }

    #[test]
    fn dashes_cover_their_share() {
        let line = [[0.0, 5.5], [160.0, 5.5]];
        let mesh = draw(|p| {
            p.line(
                line.into_iter(),
                (2.0, Color32::WHITE),
                (&[5.0, 3.0], false),
            )
        });
        // ten dashes of 10 by 2, each with a soft end
        assert!((200.0..225.0).contains(&area(&mesh)), "{}", area(&mesh));
    }

    #[test]
    fn a_point_told_twice_or_three_times_draws_nothing_wild() {
        let line = [[1.0, 1.0], [1.0, 1.0], [1.0, 1.0], [9.0, 4.0], [9.0, 4.0]];
        draw(|p| p.line(line.into_iter(), (1.5, Color32::WHITE), (&[], false)));
        draw(|p| {
            p.line(
                [[1.0, 1.0]; 3].into_iter(),
                (1.5, Color32::WHITE),
                (&[5.0, 3.0], false),
            )
        });
        draw(|p| p.fill(&[[1.0, 1.0]; 4], Color32::WHITE));
    }

    #[test]
    fn a_thin_rectangle_covers_a_pixel() {
        let mesh = draw(|p| p.rect(pos2(3.4, 2.0), pos2(3.5, 8.0), Color32::WHITE));
        assert_eq!(area(&mesh), 6.0);
    }
}
