//! Every size and distance of the picture, in points at 100 % zoom.

use ve_theme::typography::TypeScale;

/// The sizes and distances of a diagram. Whole numbers keep the lines sharp at 100 %.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    /// The size of a title's text.
    pub title_text: f32,
    /// The size of the text of rows, ports and frames.
    pub text: f32,
    /// The widest a text may get; a longer one is cut with an ellipsis, whole in the tooltip.
    pub text_max: f32,
    /// The height of a node's header.
    pub header: f32,
    /// The height of a row or a port's line.
    pub line: f32,
    /// Between a node's edge and its text, and above and below its lines.
    pub pad: f32,
    /// Between the two texts of a line.
    pub text_gap: f32,
    /// Node widths grow in steps of this, so a longer number seldom moves anything.
    pub width_step: f32,
    /// Between two nodes above each other.
    pub node_gap: f32,
    /// Between two edges side by side.
    pub edge_gap: f32,
    /// The least straight piece at an edge's end: room for its arrow head and the sign of its state.
    pub edge_end: f32,
    /// The length of a switch in an edge; the edge's end grows by it.
    pub switch: f32,
    /// The size of the mark of a state: before a node's title, on an edge.
    pub mark: f32,
    /// Between an edge and a node above or below it.
    pub edge_node_gap: f32,
    /// The least room between two columns.
    pub column_gap: f32,
    /// Between a frame's line and what is in it.
    pub frame_pad: f32,
    /// The height of a frame's title.
    pub frame_title: f32,
    /// The corner radius of a node; a frame's is twice that.
    pub corner: f32,
    /// The width of an edge.
    pub edge_width: f32,
    /// How much wider an edge is drawn while it is selected or lit.
    pub edge_lit: f32,
    /// The width of the lines of nodes and frames.
    pub line_width: f32,
    /// The length of an arrow head.
    pub arrow: f32,
    /// The radius of a port, of the dot where edges part, and half the side of a frame's pin.
    pub dot: f32,
    /// A dash of a dashed edge, and the gap after it.
    pub dash: f32,
    /// How far a dimmed item fades to the ground, 0 to 1.
    pub dim: f32,
}

impl Style {
    /// How far before an edge's end its arrow head reaches: a switch or a sign stands clear of it.
    pub(crate) fn arrow_room(&self) -> f32 {
        self.arrow + 5.0
    }
}

impl Default for Style {
    fn default() -> Self {
        let steps = TypeScale::new();
        Self {
            title_text: steps.body.size,
            text: steps.caption.size,
            text_max: 240.0,
            header: 24.0,
            line: 18.0,
            pad: 8.0,
            text_gap: 16.0,
            width_step: 8.0,
            node_gap: 24.0,
            edge_gap: 10.0,
            edge_end: 26.0,
            switch: 26.0,
            mark: 11.0,
            edge_node_gap: 14.0,
            column_gap: 44.0,
            frame_pad: 20.0,
            frame_title: 24.0,
            corner: 5.0,
            edge_width: 1.5,
            edge_lit: 1.0,
            line_width: 1.0,
            arrow: 8.0,
            dot: 3.0,
            dash: 5.0,
            dim: 0.72,
        }
    }
}
