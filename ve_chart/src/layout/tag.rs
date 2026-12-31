//! The tag on an axis at the pointer: the exact value there, over the numbers of the axis.

use ve_ruler::tag::beside;

use super::range::owner;
use super::{
    ABOVE, ACROSS, AxisPart, AxisPlace, Canvas, FAR_SIDE, Layout, RIGHT, State, UP, X, Y, axis_of,
    row,
};
use crate::axis_text::write_even;
use crate::chart::Chart;
use crate::place::{Place, Rect};
use crate::scale::Placed;
use crate::view::AxisSide;

/// The room between the text of a tag and its ends, in points.
const PAD: f32 = 5.0;

impl Layout {
    /// The tag of an axis for the pointer at `at`: writes the value there into `out` and gives where the tag stands,
    /// held to the axis and beside its name. `None` where the pointer is in no pane that has this axis, and for the
    /// colours, which have no place under it.
    pub fn tag(
        &self,
        (chart, canvas): (&Chart, &Canvas<'_>),
        axis: &AxisPlace,
        at: [f32; 2],
        out: &mut String,
    ) -> Option<Rect> {
        out.clear();
        let (AxisPart::Axis(side) | AxisPart::Second(side)) = axis.of else {
            return None;
        };
        if axis.is_free {
            return None;
        }
        let panes = self.scene.panes();
        let pointed = panes.iter().position(|p| p.rect.holds(at))?;
        let i = side.index();
        let is_shared =
            i != RIGHT && owner(chart, pointed, i).ok() == owner(chart, axis.pane, i).ok();
        if pointed != axis.pane && !is_shared {
            return None;
        }
        let Place::Xy { x, y, right } = &panes[axis.pane].place else {
            return None;
        };
        let placed = match side {
            AxisSide::Across => x,
            AxisSide::Up => y,
            AxisSide::Right => right.as_ref()?,
        };
        let px = at[usize::from(i != ACROSS)];
        let state = &self.states[axis.pane];
        write(out, (chart, canvas), (axis, i), (placed, px), state)?;
        if out.is_empty() {
            return None;
        }
        let long = canvas.measure.width(out, canvas.font) + 2.0 * PAD;
        let high = row(canvas);
        let rect = panes[axis.pane].rect;
        if i == ACROSS {
            let ends = [0.0, canvas.size[0]];
            let first = axis.numbers.min[1];
            let is_beside = |n: &&Rect| n.min[1] < first + high && first < n.max[1];
            let name = axis.name.as_ref().filter(is_beside);
            let taken = name.map(|n| [n.min[0], n.max[0]]);
            let [from, to] = stand(px, long, ends, taken);
            return Some(Rect {
                min: [from, first],
                max: [to, first + high],
            });
        }
        let [top, low] = stand(px, high, [rect.min[1], rect.max[1]], None);
        let is_left = axis.of == AxisPart::Axis(AxisSide::Up);
        let from = if is_left {
            (rect.min[0] - long - 1.0).max(0.0)
        } else {
            (rect.max[0] + 1.0).min(canvas.size[0] - long)
        };
        Some(Rect {
            min: [from, top],
            max: [from + long, low],
        })
    }
}

/// Where a tag `long` about `at` stands between `ends`, beside what is `taken`.
fn stand(at: f32, long: f32, ends: [f32; 2], taken: Option<[f32; 2]>) -> [f32; 2] {
    let [from, to] = ends.map(f64::from);
    let of = |v: f32| f64::from(v) - from;
    let taken = taken.map(|[a, b]| (of(a), of(b)));
    let (a, b) = beside((of(at), f64::from(long) / 2.0), to - from, taken);
    [(a + from) as f32, (b + from) as f32]
}

/// Writes the value of an axis at `px`, as exact as a point there.
fn write(
    out: &mut String,
    (chart, canvas): (&Chart, &Canvas<'_>),
    (axis, i): (&AxisPlace, usize),
    (placed, px): (&Placed, f32),
    state: &State,
) -> Option<()> {
    let own = axis_of(chart, axis.pane, i)?;
    let px = f64::from(px);
    let (value, beside) = (placed.value(px), placed.value(px + 1.0));
    if !value.is_finite() || !beside.is_finite() {
        return None;
    }
    let slot = |of: AxisPart| match of {
        AxisPart::Second(AxisSide::Across) => ABOVE,
        AxisPart::Second(_) | AxisPart::Axis(AxisSide::Right) => FAR_SIDE,
        AxisPart::Axis(AxisSide::Across) => X,
        _ => Y,
    };
    debug_assert!(
        i == ACROSS || i == UP || i == RIGHT,
        "an axis of a plane at a right angle"
    );
    let numbers = state.ticks[slot(axis.of)].numbers();
    if !matches!(axis.of, AxisPart::Second(_)) {
        let point = (value, (beside - value).abs());
        own.write_at(out, point, (numbers, placed.span()), canvas.words);
        return Some(());
    }
    let second = own.second.as_ref()?;
    let of = |v: f64| second.relation.of(v);
    let span = placed.span();
    let ends = (of(span.lo()), of(span.hi()));
    let (value, beside) = (of(value), of(beside));
    if ![value, beside, ends.0, ends.1]
        .iter()
        .all(|v| v.is_finite())
    {
        return None;
    }
    let point = (value, (beside - value).abs());
    write_even(out, point, (numbers, ends), &second.unit);
    Some(())
}
