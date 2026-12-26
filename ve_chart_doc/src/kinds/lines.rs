//! The plain chart: values over another.

use ve_chart::{Axis, Chart, Error, Layer, Look, Mark, Pane, Scale, Series, Unit, Xy};

use super::{Input, Made, same_length, wrong};
use crate::error::{DocError, Why};
use crate::read::Read;
use crate::take::{At, BesideColumn, Measured, Text, choices, inputs};
use crate::units;

/// How the points of a curve are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum As {
    Line,
    Points,
    Both,
    Sticks,
    Area,
}

choices! {
    As {
        "line" => Self::Line, "a line through the points, broken where one is missing";
        "points" => Self::Points, "a symbol at each point";
        "both" => Self::Both, "a line and symbols";
        "sticks" => Self::Sticks, "a thin stick from 0 to each point";
        "area" => Self::Area, "the area down to 0";
    }
    Scale {
        "linear" => Scale::Linear, "even steps";
        "log" => Scale::Log, "even decades, for values above 0";
        "square root" => Scale::SquareRoot, "for counts from 0: their noise is as high everywhere";
        "reciprocal" => Scale::Reciprocal, "for values above 0, as in an Arrhenius plot";
    }
}

inputs! {
    /// Curves over one axis.
    struct Lines {
        /// What the values run over.
        x: Measured;
        /// The curves.
        curves: Option<Vec<Curve>>, else "every other column of the data is a curve";
        /// What the values up count; the titles of the curves if left out.
        title: Option<Text>;
        /// Their unit.
        unit: Option<Text>;
        /// What the axis at the right counts, for curves of `right`.
        right_title: Option<Text>;
        /// Its unit.
        right_unit: Option<Text>;
    }

    /// A curve.
    struct Curve {
        /// Its name, which stands at it.
        name: Option<Text>;
        /// Its values, one for each of `x`.
        y: Measured;
        /// How it is drawn.
        draw: As = As::Line;
        /// The error of each value.
        errors: Option<BesideColumn> ["*"];
        /// Whether it counts on the axis at the right.
        right: bool = false;
    }
}

/// The curves of all columns of the data but the one of `x`.
fn every_column(x: &Measured, at: &At<'_>) -> Result<Vec<Curve>, DocError> {
    let data = at.around.data.as_ref();
    let Some(table) = data else {
        return Err(at.field("curves", "").fail(Why::Missing {
            columns: Vec::new(),
        }));
    };
    let is_x = |i: usize| {
        let column = &table.columns[i];
        let alike = column
            .values
            .iter()
            .zip(&x.values)
            .all(|(a, b)| a == b || a.is_nan());
        column.named().0 == x.title || (!table.has_header && alike)
    };
    let of = |i: usize| {
        let name = crate::tree::Tree::Number((i + 1) as f64);
        let column = crate::tree::Tree::Object(vec![("column".to_owned(), name)]);
        let y = <Measured as crate::take::Take>::take(&column, &at.field("curves", ""))?;
        Ok(Curve {
            name: table.has_header.then(|| Text(y.title.clone())),
            y,
            draw: As::Line,
            errors: None,
            right: false,
        })
    };
    (0..table.columns.len())
        .filter(|i| !is_x(*i))
        .map(of)
        .collect()
}

impl Input for Lines {
    fn make(self, at: &At<'_>) -> Made {
        let curves = match self.curves {
            Some(curves) => curves,
            None => every_column(&self.x, at)?,
        };
        if curves.is_empty() {
            return Err(at.field("curves", "").fail(Why::Value("no curve")));
        }
        let of = |right: bool, title: Option<Text>, unit: Option<Text>| {
            let mut titles: Vec<&str> = Vec::new();
            for curve in curves.iter().filter(|c| c.right == right) {
                let title = curve.y.title.as_str();
                // a list of numbers alone has no title but the name of its field
                if title != "Y" && !titles.contains(&title) {
                    titles.push(title);
                }
            }
            let title = title.map_or_else(|| titles.join(", "), |t| t.0);
            // the unit of the first curve of an axis is that of the axis
            let first = curves.iter().find(|c| c.right == right);
            let unit = unit.map(|t| units::bare(&t.0).0);
            let unit = unit.or_else(|| first.map(|c| c.y.unit.clone()));
            Axis::new(title, Unit::new(unit.unwrap_or_default()))
        };
        let left = of(false, self.title, self.unit);
        let right = curves
            .iter()
            .any(|c| c.right)
            .then(|| of(true, self.right_title, self.right_unit));
        let mut read = Read::default();
        let mut layers = Vec::new();
        let list = at.field("curves", "");
        for (i, curve) in curves.into_iter().enumerate() {
            let at = list.entry(i);
            same_length(&at, self.x.values.len(), &[("y", curve.y.values.len())])?;
            let axis = if curve.right {
                right.as_ref()
            } else {
                Some(&left)
            };
            let unit = axis.map(|a| a.unit.symbol()).unwrap_or_default();
            let mut y = curve.y.values;
            let errors = curve
                .errors
                .map(|e| e.turned(&curve.y.units, &at.field("errors", "")));
            let mut errors = errors.transpose()?;
            if curve.y.unit != unit && !(curve.y.unit.is_empty() || unit.is_empty()) {
                let k = units::factor(&curve.y.unit, unit).ok_or_else(|| {
                    let (got, want) = (curve.y.unit.clone(), unit.to_owned());
                    at.field("y", "").fail(Why::Unit { got, want })
                })?;
                let all = y.iter_mut().chain(errors.iter_mut().flatten());
                all.for_each(|v| *v = units::scaled(*v, k));
            }
            let name = curve.name.map_or_else(String::new, |t| t.0);
            say(&mut read, &name, i, (&self.x, &y), unit);
            let series = Series::new(self.x.values.clone(), y);
            let series = series.and_then(|s| match errors {
                Some(errors) => s.measured(Error::Each(errors.into())),
                None => Ok(s),
            });
            let series = series.map_err(|e| wrong(&at, "errors", e))?;
            let look = Look::series(u8::try_from(i % 250).unwrap_or_default());
            let marks = match curve.draw {
                As::Line => vec![Mark::Line(series)],
                As::Points => vec![Mark::Points(series)],
                As::Both => vec![Mark::Line(series.clone()), Mark::Points(series)],
                As::Sticks => vec![Mark::Sticks(series)],
                As::Area => vec![Mark::Area(series.clone()), Mark::Line(series)],
            };
            for (n, mark) in marks.into_iter().enumerate() {
                let look = if n == 0 && !name.is_empty() {
                    look
                } else {
                    look.unnamed()
                };
                let layer = Layer::new(name.clone(), mark, look);
                layers.push(if curve.right { layer.right() } else { layer });
            }
        }
        let across = Axis::new(self.x.title, Unit::new(self.x.unit));
        let mut plane = Xy::new(across, left);
        if let Some(right) = right {
            plane = plane.right(right);
        }
        Ok((Chart::new([Pane::new(plane, layers)]), read))
    }
}

/// Adds the least and the largest value of a curve.
fn say(read: &mut Read, name: &str, at: usize, (x, y): (&Measured, &[f64]), unit: &str) {
    let name = if name.is_empty() {
        format!("curve {}", at + 1)
    } else {
        name.to_owned()
    };
    let known = || y.iter().enumerate().filter(|(_, v)| v.is_finite());
    let least = known().min_by(|a, b| a.1.total_cmp(b.1));
    let most = known().max_by(|a, b| a.1.total_cmp(b.1));
    let (Some(least), Some(most)) = (least, most) else {
        read.words(&name, "no value");
        return;
    };
    let unit = Unit::new(unit);
    let across = Unit::new(x.unit.as_str());
    let text = |(row, value): (usize, &f64)| {
        format!("{} at {}", unit.text(*value), across.text(x.values[row]))
    };
    read.words(
        &name,
        format_args!("lowest {}, highest {}", text(least), text(most)),
    );
}
