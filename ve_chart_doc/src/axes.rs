//! What a document says of the axes, over what the kind chose.

use ve_chart::{Axis, AxisOf, Chart, LineAtZero, Plane, Range, Scale, Span};

use crate::error::{DocError, Why};
use crate::take::{At, Text, inputs};

inputs! {
    /// The axes of a pane.
    struct PaneAxes {
        /// Which pane, counted from 0 in the order they are drawn; the first if left out.
        pane: Option<u32>;
        /// The axis across.
        x: Option<AxisSet>;
        /// The axis up.
        y: Option<AxisSet>;
        /// The axis at the right.
        right: Option<AxisSet>;
    }

    /// An axis.
    struct AxisSet {
        /// Its title, without the unit.
        title: Option<Text>;
        /// Its two ends, in its unit without a prefix.
        over: Option<[f64; 2]>;
        /// Its scale.
        scale: Option<Scale>;
        /// Whether the line of the other axis stands at 0 of this one, when 0 is shown. If left out it does where the values of
        /// an axis up go both ways by a similar amount.
        line_at_zero: Option<bool>;
    }
}

impl PaneAxes {
    pub(crate) fn apply(self, chart: &mut Chart, at: &At<'_>) -> Result<(), DocError> {
        let pane = self.pane.unwrap_or_default() as usize;
        let count = chart.panes.len();
        let Some(pane) = chart.panes.get_mut(pane) else {
            return Err(at.field("pane", "").fail(Why::TooMuch {
                what: "panes in this chart, counted from 0",
                most: count,
            }));
        };
        let none = |name: &str| {
            at.field(name, "")
                .fail(Why::Value("this pane has no such axis"))
        };
        let Plane::Xy(plane) = &mut pane.plane else {
            return match [("x", &self.x), ("y", &self.y), ("right", &self.right)]
                .iter()
                .find(|(_, set)| set.is_some())
            {
                Some((name, _)) => Err(none(name)),
                None => Ok(()),
            };
        };
        for (name, set, axis) in [("x", self.x, &mut plane.x), ("y", self.y, &mut plane.y)] {
            let Some(set) = set else { continue };
            let at = at.field(name, "");
            match axis {
                AxisOf::Own(axis) => set.apply(axis, &at)?,
                AxisOf::Before => {
                    return Err(at.fail(Why::Value(
                        "this pane shares the axis of the pane before it; change it there",
                    )));
                }
            }
        }
        match (self.right, &mut plane.right) {
            (Some(set), Some(axis)) => set.apply(axis, &at.field("right", "")),
            (Some(_), None) => Err(none("right")),
            (None, _) => Ok(()),
        }
    }
}

impl AxisSet {
    fn apply(self, axis: &mut Axis, at: &At<'_>) -> Result<(), DocError> {
        if let Some(Text(title)) = self.title {
            axis.title = title;
        }
        if let Some(scale) = self.scale {
            let is_plain = |s: Scale| {
                matches!(
                    s,
                    Scale::Linear | Scale::Log | Scale::SquareRoot | Scale::Reciprocal
                )
            };
            if !is_plain(axis.scale) {
                let why = "the scale of this axis belongs to the kind and stays";
                return Err(at.field("scale", "").fail(Why::Value(why)));
            }
            axis.scale = scale;
        }
        if let Some([a, b]) = self.over {
            let span =
                Span::new(a.min(b), a.max(b)).filter(|s| axis.scale != Scale::Log || s.lo() > 0.0);
            let span = span.ok_or_else(|| {
                at.field("over", "").fail(Why::Value(
                    "two different ends belong here, above 0 on a log scale",
                ))
            })?;
            axis.range = Range::Fixed(span);
        }
        if let Some(is_on) = self.line_at_zero {
            axis.line_at_zero = if is_on {
                LineAtZero::On
            } else {
                LineAtZero::Off
            };
        }
        Ok(())
    }
}
