//! From cells to the screen and back. These are the only floats of the crate, and none of them is kept.

use crate::{Area, Pt};

/// A rectangle on the screen, from the top left of the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// From the left.
    pub x: f32,
    /// From the top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
}

/// How a grid lies on the screen: its columns share the width, its rows have their fixed height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geometry {
    /// The width of the board in points.
    pub width: f32,
    /// The columns shown.
    pub columns: u32,
    /// The height of a row with the gap under it.
    pub row: Pt,
    /// The gap between two blocks.
    pub gap: f32,
}

impl Geometry {
    /// From one column to the next.
    pub fn column(&self) -> f32 {
        (self.width + self.gap) / count(self.columns.max(1))
    }

    /// The place of `area`, without the gap after it.
    pub fn rect(&self, area: Area) -> Rect {
        let column = self.column();
        let row = self.row.get();
        Rect {
            x: count(area.x) * column,
            y: count(area.y) * row,
            w: (count(area.w) * column - self.gap).max(1.0),
            h: (count(area.h) * row - self.gap).max(1.0),
        }
    }

    /// The height of `rows` rows.
    pub fn height(&self, rows: u32) -> f32 {
        (count(rows) * self.row.get() - self.gap).max(0.0)
    }

    /// The column and the row at `x` and `y`; below 0 left of the board or above it.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a cast of a float stops at the ends of the range"
    )]
    pub fn cell_at(&self, x: f32, y: f32) -> (i32, i32) {
        (
            (x / self.column()).floor() as i32,
            (y / self.row.get()).floor() as i32,
        )
    }

    /// The nearest whole count of columns and rows in a way of `dx` and `dy`.
    pub fn cells_in(&self, dx: f32, dy: f32) -> (i32, i32) {
        (
            Pt::nearest(dx / self.column()).0,
            Pt::nearest(dy / self.row.get()).0,
        )
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a grid has far fewer cells than 2^24"
)]
fn count(n: u32) -> f32 {
    n as f32
}

/// The columns to show in a tile `width` points wide: all, half or a quarter of `columns`, the most whose cells are at
/// least `cell_min` wide.
pub fn shown_columns(columns: u32, width: f32, cell_min: f32) -> u32 {
    [columns, columns / 2, columns / 4]
        .into_iter()
        .map(|c| c.max(1))
        .find(|&c| width >= count(c) * cell_min)
        .unwrap_or((columns / 4).max(1))
}
