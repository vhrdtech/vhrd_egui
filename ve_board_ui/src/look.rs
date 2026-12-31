//! Sizes and distances of a board.

use std::time::Duration;

/// How a board looks and feels; distances in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// Between two blocks of a grid.
    pub gap: f32,
    /// The least width of a cell. A tile too narrow for it shows half the columns, then a quarter.
    pub cell_min: f32,
    /// Each block stands on a card of the theme. Off for blocks that draw a frame of their own.
    pub card: bool,
    /// Between the edge of a card and what is in it.
    pub padding: f32,
    /// Free rows under the last block while editing, to put blocks into.
    pub spare_rows: u32,
    /// How near an edge or a centre pulls a block on a free page.
    pub reach: i32,
    /// How far inside a side still takes hold of it.
    pub grip: f32,
    /// How near the edge of the view a drag scrolls it.
    pub scroll_edge: f32,
    /// How fast it scrolls there at most, in points a second.
    pub scroll_speed: f32,
    /// How long a reason stays on screen.
    pub say: Duration,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            gap: 8.0,
            cell_min: 30.0,
            card: true,
            padding: 8.0,
            spare_rows: 4,
            reach: 6,
            grip: 8.0,
            scroll_edge: 28.0,
            scroll_speed: 900.0,
            say: Duration::from_secs(4),
        }
    }
}
