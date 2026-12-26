//! Lines of equal value over a grid, by marching squares between the middles of its cells.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Cells, Column, Series};

/// The lines of one value.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    /// The value.
    pub level: f64,
    /// Its lines, the longest first.
    pub lines: Vec<Series>,
}

/// The contours of a grid, made once.
#[derive(Clone, Debug, PartialEq)]
pub struct Contours(Arc<Vec<Contour>>);

/// An edge between two neighbouring middles: the lower one, and whether it goes up.
type Edge = (usize, usize, bool);

impl Contours {
    /// The lines of `cells` at `levels`. None passes a missing cell.
    pub fn new(cells: &Cells, levels: &[f64]) -> Self {
        let at = |level: &f64| Contour {
            level: *level,
            lines: lines(cells, *level),
        };
        Self(Arc::new(
            levels.iter().filter(|l| l.is_finite()).map(at).collect(),
        ))
    }

    /// The contours, by level as they were asked for.
    pub fn list(&self) -> &[Contour] {
        &self.0
    }
}

fn lines(cells: &Cells, level: f64) -> Vec<Series> {
    let mut next = steps(cells, level);
    let mut lines = Vec::new();
    // open lines from their start, then the rings
    let mut reached: Vec<Edge> = next.values().copied().collect();
    reached.sort_unstable();
    let starts: Vec<Edge> = next
        .keys()
        .copied()
        .filter(|e| reached.binary_search(e).is_err())
        .collect();
    for start in starts {
        lines.extend(follow(cells, level, &mut next, start));
    }
    while let Some(start) = next.keys().next().copied() {
        lines.extend(follow(cells, level, &mut next, start));
    }
    lines.sort_by_key(|l| std::cmp::Reverse(l.len()));
    lines
}

/// The step through each square, from the edge it comes in by to the one it leaves by, the higher side on its right: so
/// each edge has at most one step in and one out.
fn steps(cells: &Cells, level: f64) -> BTreeMap<Edge, Edge> {
    let [columns, rows] = cells.size();
    let mut next = BTreeMap::new();
    for r in 0..rows.saturating_sub(1) {
        for c in 0..columns.saturating_sub(1) {
            let corners =
                [(c, r), (c + 1, r), (c + 1, r + 1), (c, r + 1)].map(|(c, r)| cells.value(c, r));
            if corners.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let [bottom, right, top, left] = [
                (c, r, false),
                (c + 1, r, true),
                (c, r + 1, false),
                (c, r, true),
            ];
            let edges = [bottom, right, top, left];
            let is_over = corners.map(|v| v >= level);
            // an edge is entered where the line has the higher corner on its right
            let crossed =
                |i: usize, out: bool| is_over[i] != is_over[(i + 1) % 4] && is_over[i] == out;
            let ins: Vec<usize> = (0..4).filter(|i| crossed(*i, false)).collect();
            let outs: Vec<usize> = (0..4).filter(|i| crossed(*i, true)).collect();
            // a saddle: the middle says which corners belong together
            let middle_is_over = corners.iter().sum::<f64>() / 4.0 >= level;
            for i in &ins {
                let out = match outs.as_slice() {
                    [one] => *one,
                    _ if middle_is_over => (i + 3) % 4,
                    _ => (i + 1) % 4,
                };
                next.insert(edges[*i], edges[out]);
            }
        }
    }
    next
}

fn follow(
    cells: &Cells,
    level: f64,
    next: &mut BTreeMap<Edge, Edge>,
    start: Edge,
) -> Option<Series> {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    let mut put = |edge| {
        let [a, b] = crossing(cells, level, edge);
        x.push(a);
        y.push(b);
    };
    put(start);
    let mut at = start;
    while let Some(to) = next.remove(&at) {
        put(to);
        at = to;
    }
    Series::new(Column::from(x), Column::from(y))
        .ok()
        .filter(|s| s.len() > 1)
}

/// Where the level crosses an edge.
fn crossing(cells: &Cells, level: f64, (c, r, up): Edge) -> [f64; 2] {
    let [x, y] = cells.edges();
    let middle = |column: &Column, i: usize| column.at(i).midpoint(column.at(i + 1));
    let (c1, r1) = if up { (c, r + 1) } else { (c + 1, r) };
    let (a, b) = (cells.value(c, r), cells.value(c1, r1));
    let share = if a == b { 0.5 } else { (level - a) / (b - a) };
    let between = |a: f64, b: f64| a + (b - a) * share;
    [
        between(middle(x, c), middle(x, c1)),
        between(middle(y, r), middle(y, r1)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::Axis;

    #[test]
    fn a_hill_has_one_ring_at_its_radius() {
        let edges = Column::Even {
            start: -10.25,
            step: 0.5,
            len: 42,
        };
        let at = |i: usize| -10.0 + 0.5 * i as f64;
        let values = (0..41 * 41)
            .map(|i| 100.0 - at(i % 41) * at(i % 41) - at(i / 41) * at(i / 41))
            .collect();
        let cells = Cells::new(edges.clone(), edges, values, Axis::default()).unwrap();
        let contours = Contours::new(&cells, &[64.0]);
        let [ring] = contours.list()[0].lines.as_slice() else {
            panic!("one ring: {:?}", contours.list()[0].lines.len());
        };
        assert_eq!(ring.point(0), ring.point(ring.len() - 1), "closed");
        for row in 0..ring.len() {
            let [x, y] = ring.point(row);
            assert!((x * x + y * y).sqrt() - 6.0 < 0.05, "{x} {y}");
        }
    }

    #[test]
    fn a_saddle_and_a_hole_break_no_line_in_two_ways() {
        let edges = Column::Even {
            start: 0.0,
            step: 1.0,
            len: 4,
        };
        let values = vec![1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0, f64::NAN];
        let cells = Cells::new(edges.clone(), edges, values, Axis::default()).unwrap();
        let contours = Contours::new(&cells, &[0.5]);
        let lines = &contours.list()[0].lines;
        let points: usize = lines.iter().map(Series::len).sum();
        // three squares, each a saddle with two steps
        assert_eq!(points - lines.len(), 6);
    }
}
