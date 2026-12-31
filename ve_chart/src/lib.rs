#![doc = include_str!("../README.md")]

mod axis_text;
mod chart;
mod check;
mod data;
mod draw;
mod fold;
mod hit;
mod labels;
mod layout;
mod math;
mod palette;
mod place;
mod scale;
mod scene;
mod svg;
mod text;
mod ticks;
mod unit;
mod view;
mod walk;
mod wheel;

pub use chart::{
    Axis, AxisOf, Chart, ChartError, Circle, Dash, Flow, Grow, Layer, LineAtZero, Look, Mark, Name,
    Pane, Plane, Polar, Range, Role, Rule, Second, Side, Smith, Symbol, Triangle, Xy, Zero,
};
pub use check::{Fault, check, check_palette, check_still};
pub use data::{
    Band, Bins, Boxes, Cells, Column, Contour, Contours, DataError, Error, Extent, GAPS_MAX, Gap,
    GapWhy, Kept, Series, Shades,
};
pub use fold::Folds;
pub use hit::{Hit, Reading, describe, hit, read, rows_between};
pub use layout::{AxisPart, AxisPlace, Canvas, Layout, NameFit, NameRoom};
pub use palette::{Palette, Rgb, contrast, is_alarming};
pub use place::{Place, Rect};
pub use scale::{AngleUnit, DecibelOf, Distribution, Placed, Scale, Span, TimeOrigin};
pub use scene::{Edge, Form, Ink, LeftOut, PaneArea, Part, Run, Scene, Shape, Stroke, Text};
pub use svg::{Svg, svg};
pub use text::{Measure, PlainFont, Words};
pub use ticks::{Along, Group, Notch, Relation, Room, Tick, Ticks, Weight};
pub use unit::Unit;
pub use view::{AxisSide, View};
pub use walk::{Way, mark_at, next_fault, next_peak, peaks, start, step};
pub use wheel::{
    FAST_WHEEL, GestureKey, GestureKeys, GestureKeysError, StripAction, StripKeys, StripKeysError,
    StripWheel, WheelGesture, WheelKey, WheelKeys, WheelKeysError, WheelPreset, strip_wheel,
};
