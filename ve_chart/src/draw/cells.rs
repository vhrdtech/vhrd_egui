//! Values as colours.

use super::Pen;
use crate::data::{Cells, Column, GapWhy, Grid};
use crate::place::{Place, Rect};
use crate::scale::Placed;
use crate::scene::{Form, Ink, Part, Text};
use crate::unit::{Unit, write_alone};

/// Up to this many cells are rectangles of their own, more are one raster.
const RECTS_MAX: usize = 2_048;
/// The most columns or rows of a raster: what every GPU takes.
const RASTER_SIDE_MAX: f64 = 2_048.0;
/// The most pixels of a raster; a larger pane shows each of them larger.
const RASTER_MAX: f64 = 524_288.0;

/// The cells between two edges on screen, and how large one is.
struct Seen {
    from: usize,
    to: usize,
    each: f64,
}

impl Pen<'_> {
    /// Cells as rectangles where they are few, else as a raster of about a pixel each, where every pixel has the
    /// highest value under it, or the lowest.
    pub(super) fn cells(&mut self, cells: &Cells, is_written: bool) {
        let Place::Xy { x, y, .. } = self.place.clone() else {
            return;
        };
        let across = [self.rect.min[0], self.rect.max[0]].map(f64::from);
        let up = [self.rect.min[1], self.rect.max[1]].map(f64::from);
        let size = self.raster_size();
        // pixels of the raster a point, both ways
        let fine = [0, 1].map(|i| f64::from(size[i]) / f64::from(self.rect.size()[i]).max(1.0));
        // the first copy of which the raster shows every cell
        let sizes = cells.sizes();
        let mut found = None;
        for grid in sizes {
            let (Some(sx), Some(sy)) = (seen(&grid.x, &x, across), seen(&grid.y, &y, up)) else {
                return;
            };
            let is_large = (sx.each * fine[0]).min(sy.each * fine[1]) >= 1.0
                || grid.columns().min(grid.rows()) == 1;
            found = Some((grid, sx, sy));
            if is_large {
                break;
            }
        }
        let Some((grid, sx, sy)) = found else { return };
        let count = (sx.to - sx.from) * (sy.to - sy.from);
        if count > RECTS_MAX {
            if cells.is_hatched() {
                self.hatch_under(cells, (&x, &y));
            }
            self.raster((&x, &y), grid, size);
            return;
        }
        for row in sy.from..sy.to {
            for column in sx.from..sx.to {
                let strength = grid.strength(column, row);
                let is_missing = strength == 0
                    && std::ptr::eq(grid, cells.full())
                    && !cells.value(column, row).is_finite();
                let (Some(a), Some(b)) = (side(&grid.x, column, &x), side(&grid.y, row, &y)) else {
                    continue;
                };
                let rect = Rect {
                    min: [0, 1].map(|i| ([a, b][i][0] as f32).max(self.rect.min[i])),
                    max: [0, 1].map(|i| ([a, b][i][1] as f32).min(self.rect.max[i])),
                };
                if is_missing {
                    let why = GapWhy::NotRecorded;
                    self.scene
                        .add(self.pane, Part::Gap(self.layer), Form::Hatch { rect, why });
                }
                if strength == 0 {
                    continue;
                }
                let points = self.scene.add_points([rect.min, rect.max]);
                self.add(Form::Rects {
                    points,
                    ink: Ink::Heat(strength),
                    strength: 1.0,
                });
                if is_written && std::ptr::eq(grid, cells.full()) {
                    self.written(&rect, cells.value(column, row));
                }
            }
        }
        self.line.from = self.scene.points.len();
    }

    /// A hatch under all of `cells`, which shows where a raster has no colour.
    fn hatch_under(&mut self, cells: &Cells, (x, y): (&Placed, &Placed)) {
        let [across, up] = cells.edges();
        let ends = |edges: &Column, axis: &Placed| {
            let [a, b] = [edges.at(0), edges.at(edges.len() - 1)];
            let (a, b) = (axis.px(a).unwrap_or(axis.ends()[0]), axis.px(b)?);
            Some([a.min(b) as f32, a.max(b) as f32])
        };
        let (Some(a), Some(b)) = (ends(across, x), ends(up, y)) else {
            return;
        };
        let rect = Rect {
            min: [0, 1].map(|i| [a, b][i][0].max(self.rect.min[i])),
            max: [0, 1].map(|i| [a, b][i][1].min(self.rect.max[i])),
        };
        let why = GapWhy::NotRecorded;
        self.scene
            .add(self.pane, Part::Gap(self.layer), Form::Hatch { rect, why });
    }

    /// The value of a cell in it, where it has room.
    fn written(&mut self, rect: &Rect, value: f64) {
        let from = self.scene.texts.len();
        write_alone(&mut self.scene.texts, value, &Unit::none(), false);
        let size = self.font * 0.85;
        let width = self.measure.width(&self.scene.texts[from..], size);
        let run = crate::scene::Run {
            from: from as u32,
            to: self.scene.texts.len() as u32,
        };
        let text = Text {
            at: rect.middle(),
            run,
            size,
            width,
            ink: Ink::Text,
            halo: true,
        };
        if rect.holds_all(&text.rect().grown(2.0)) && self.rect.holds_all(&text.rect()) {
            self.scene
                .add(self.pane, Part::Name(self.layer), Form::Text(text));
            self.taken.text(text.rect());
        } else {
            self.scene.texts.truncate(from);
        }
    }

    /// The columns and rows of a raster over the pane: one a pixel, as far as the limits go.
    fn raster_size(&self) -> [u32; 2] {
        let full = self
            .rect
            .size()
            .map(|s| (f64::from(s) * self.pixels).max(1.0));
        let less = (RASTER_MAX / (full[0] * full[1])).min(1.0).sqrt();
        full.map(|s| (s * less).floor().clamp(1.0, RASTER_SIDE_MAX) as u32)
    }

    fn raster(&mut self, (x, y): (&Placed, &Placed), grid: &Grid, size: [u32; 2]) {
        const NONE: u32 = u32::MAX;
        let from = self.scene.bytes.len();
        self.scratch.clear();
        // which column of cells each column of the raster shows, then the same for the rows
        for (axis, edges, i) in [(x, &grid.x, 0), (y, &grid.y, 1)] {
            let step = f64::from(self.rect.size()[i]) / f64::from(size[i]);
            for k in 0..size[i] {
                let v = axis.value(f64::from(self.rect.min[i]) + (f64::from(k) + 0.5) * step);
                let at = cell_of(edges, v).map_or(NONE, |at| at as u32);
                self.scratch.push(at);
            }
        }
        let (columns, rows) = self.scratch.split_at(size[0] as usize);
        let mut before = NONE;
        let width = columns.len();
        for row in rows {
            if *row == NONE {
                self.scene.bytes.extend(std::iter::repeat_n(0, width));
            } else if *row == before {
                // the same cells as the row above
                let last = self.scene.bytes.len() - width;
                self.scene.bytes.extend_from_within(last..);
            } else {
                let cells = grid.row(*row as usize);
                // a column without a cell is past the end of the row
                let strength = |c: &u32| cells.get(*c as usize).copied().unwrap_or(0);
                self.scene.bytes.extend(columns.iter().map(strength));
            }
            before = *row;
        }
        let bytes = crate::scene::Run {
            from: from as u32,
            to: self.scene.bytes.len() as u32,
        };
        let rect = self.rect;
        self.add(Form::Raster { rect, size, bytes });
    }
}

/// The cell of a value between rising edges.
pub(crate) fn cell_of(edges: &Column, v: f64) -> Option<usize> {
    let cells = edges.len() - 1;
    if !(v >= edges.at(0) && v < edges.at(cells)) {
        return None;
    }
    let at = match edges {
        Column::Even { start, step, .. } => ((v - start) / step).floor() as usize,
        Column::Values(all) => all.partition_point(|e| *e <= v) - 1,
    };
    Some(at.min(cells - 1))
}

/// Which cells an axis shows between `ends`; `None` where it shows none.
fn seen(edges: &Column, axis: &Placed, ends: [f64; 2]) -> Option<Seen> {
    let (a, b) = (axis.value(ends[0]), axis.value(ends[1]));
    let (lo, hi) = (a.min(b), a.max(b));
    let last = edges.len() - 1;
    if hi < edges.at(0) || lo > edges.at(last) {
        return None;
    }
    let from = cell_of(edges, lo).unwrap_or(0);
    let to = cell_of(edges, hi).map_or(last, |at| at + 1);
    let length = |v: f64| axis.px(v).unwrap_or(axis.ends()[0]);
    let all = (length(edges.at(to).min(hi)) - length(edges.at(from).max(lo))).abs();
    Some(Seen {
        from,
        to,
        each: all / (to - from) as f64,
    })
}

/// Where the two sides of a cell are, in order.
fn side(edges: &Column, at: usize, axis: &Placed) -> Option<[f64; 2]> {
    let a = axis.px(edges.at(at)).unwrap_or(axis.ends()[0]);
    let b = axis.px(edges.at(at + 1))?;
    Some([a.min(b), a.max(b)])
}
