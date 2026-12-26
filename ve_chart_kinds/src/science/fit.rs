//! A fit with its residuals: measured points, the curve closest to them with its band, and what is left over below.

use std::fmt;

use ve_chart::{
    AxisOf, Band, Chart, Column, Error, Layer, Look, Mark, Name, Pane, Role, Scale, Series, Span,
    Unit, Xy,
};

use super::input::{InputError, Quantity, check_length, check_values, is_count, is_positive};
use super::least::{Curve, PARAMETERS_MAX, Solved, Unsolved, solve};
use super::model::Model;
use super::stats::{chi_square_above, coverage};
use crate::value::Value;

/// The points of a drawn curve.
const CURVE_POINTS: usize = 256;
/// Under this probability the curve does not describe the points.
pub(crate) const POOR: f64 = 0.001;

/// The errors of the measured values.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Errors {
    /// Nobody knows them. They are taken as alike and read from the scatter about the curve, so the fit cannot be
    /// judged.
    Unknown,
    /// One standard error for all.
    Same(f64),
    /// One standard error for each value.
    Each(Vec<f64>),
    /// The values are counts, whose variance is what the curve expects.
    Counts,
}

/// A fit to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Fit {
    /// What was set.
    pub x: Quantity,
    /// What was measured.
    pub y: Quantity,
    /// Its errors.
    pub errors: Errors,
    /// The curve.
    pub model: Model,
    /// The x that take part in the fit; the others are drawn, but quiet.
    pub over: Option<Span>,
    /// The scales of x and y.
    pub scales: [Scale; 2],
}

/// What was read from a fit.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FitRead {
    /// The curve, or why there is none.
    pub fitted: Result<Fitted, NoFit>,
    /// How many points took part.
    pub used: usize,
    /// How many points lie outside of [`Fit::over`].
    pub left_out: usize,
    /// How many points miss a value.
    pub missing: usize,
}

/// The curve closest to its points.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Fitted {
    /// The curve as it is written.
    pub equation: String,
    /// Its parameters.
    pub parameters: Vec<Parameter>,
    /// How well it describes the points.
    pub quality: Quality,
    model: Model,
    solved: Solved,
    has_errors: bool,
    coverage: f64,
}

/// A parameter of a curve.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Parameter {
    /// Its name in the equation.
    pub name: &'static str,
    /// Its unit.
    pub unit: Unit,
    /// Its value with the standard error.
    pub value: Value,
}

/// How well a curve describes its points.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Quality {
    /// Judged by the errors of the points.
    Judged {
        /// The squares left over, each by the variance of its point.
        chi_square: f64,
        /// Points less parameters.
        freedom: usize,
        /// How often chance alone leaves more over. Under 0.001 the curve does not describe the points, or their errors
        /// are too small.
        probability: f64,
    },
    /// The errors are unknown, so only the scatter can be told.
    Scatter {
        /// The standard deviation about the curve, in the unit of y. `None` with as many parameters as points.
        about: Option<f64>,
        /// The part of the variance of y that the curve tells, 1 for all of it. `None` where y never changes.
        r_square: Option<f64>,
        /// Points less parameters.
        freedom: usize,
    },
}

/// Why points have no curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoFit {
    /// Fewer points than parameters.
    TooFew {
        /// How many there are.
        have: usize,
        /// How many it takes.
        need: usize,
    },
    /// A power needs every x above 0.
    NotPositive,
    /// The points say nothing about a parameter.
    Undetermined {
        /// Its name in the equation.
        parameter: &'static str,
    },
    /// No curve of this kind comes near the points.
    NoRest,
}

impl fmt::Display for NoFit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew { have, need } => {
                write!(f, "no fit: too few points, {have} of {need}")
            }
            Self::NotPositive => write!(f, "no fit: a power needs every x above 0"),
            Self::Undetermined { parameter } => {
                write!(f, "no fit: the points do not determine {parameter}")
            }
            Self::NoRest => write!(f, "no fit: no such curve comes near the points"),
        }
    }
}

impl std::error::Error for NoFit {}

/// The points that take part.
struct Points<'a> {
    model: Model,
    points: &'a [[f64; 2]],
    errors: &'a PointErrors,
}

/// The errors of the points that take part.
enum PointErrors {
    Alike(f64),
    Each(Vec<f64>),
    Counts,
}

impl Curve for Points<'_> {
    fn parameters(&self) -> usize {
        self.model.parameters()
    }

    fn rows(&self) -> usize {
        self.points.len()
    }

    fn measured(&self, row: usize) -> f64 {
        self.points[row][1]
    }

    fn at(&self, row: usize, p: &[f64], slopes: &mut [f64]) -> f64 {
        self.model.at(self.points[row][0], p, slopes)
    }

    fn variance(&self, row: usize, value: f64) -> f64 {
        match self.errors {
            PointErrors::Alike(e) => e * e,
            PointErrors::Each(list) => list[row] * list[row],
            PointErrors::Counts => value,
        }
    }
}

impl Fit {
    /// A fit of `model` to `y` over `x`, whose errors nobody knows.
    pub fn new(x: Quantity, y: Quantity, model: Model) -> Self {
        Self {
            x,
            y,
            errors: Errors::Unknown,
            model,
            over: None,
            scales: [Scale::Linear; 2],
        }
    }

    /// With the errors of y.
    #[must_use]
    pub fn errors(mut self, errors: Errors) -> Self {
        self.errors = errors;
        self
    }

    /// Fitted only to the points whose x lies in `span`.
    #[must_use]
    pub fn over(mut self, span: Span) -> Self {
        self.over = Some(span);
        self
    }

    /// On these scales of x and y.
    #[must_use]
    pub fn scales(mut self, scales: [Scale; 2]) -> Self {
        self.scales = scales;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("x", &self.x.values, |_| true)?;
        check_length("y", self.x.values.len(), &self.y.values)?;
        match &self.errors {
            Errors::Unknown => {}
            Errors::Same(e) => check_values("error", &[*e], is_positive)?,
            Errors::Each(list) => {
                check_length("errors", self.x.values.len(), list)?;
                check_values("error", list, is_positive)?;
            }
            Errors::Counts => {
                check_values("count", &self.y.values, |v| !v.is_finite() || is_count(v))?;
            }
        }
        let is_whole = |[x, y]: [f64; 2]| x.is_finite() && y.is_finite();
        let some = (0..self.x.values.len()).any(|row| is_whole(self.point(row)));
        some.then_some(())
            .ok_or(InputError::Empty { what: "points" })
    }

    fn point(&self, row: usize) -> [f64; 2] {
        [self.x.values[row], self.y.values[row]]
    }

    /// The rows that take part, those outside and how many miss a value.
    fn sort(&self) -> (Vec<usize>, Vec<usize>, usize) {
        let whole = |row: &usize| self.point(*row).iter().all(|v| v.is_finite());
        let rows: Vec<usize> = (0..self.x.values.len()).filter(whole).collect();
        let missing = self.x.values.len() - rows.len();
        let is_in = |row: &usize| self.over.is_none_or(|over| over.holds(self.x.values[*row]));
        let (used, out) = rows.into_iter().partition(is_in);
        (used, out, missing)
    }

    fn solve(&self, points: &[[f64; 2]], errors: &PointErrors) -> Result<Fitted, NoFit> {
        let model = self.model;
        let (have, need) = (points.len(), model.parameters());
        if have < need {
            return Err(NoFit::TooFew { have, need });
        }
        if model == Model::Power && points.iter().any(|p| p[0] <= 0.0) {
            return Err(NoFit::NotPositive);
        }
        let start = model.start(points).ok_or(NoFit::NoRest)?;
        let curve = Points {
            model,
            points,
            errors,
        };
        let solved = solve(&curve, &start).map_err(|why| match why {
            Unsolved::TooFew => NoFit::TooFew { have, need },
            Unsolved::NoRest => NoFit::NoRest,
            Unsolved::Undetermined(k) => NoFit::Undetermined {
                parameter: model.parameter(k, &self.x.unit, &self.y.unit).0,
            },
        })?;
        Ok(self.fitted(points, solved))
    }

    fn fitted(&self, points: &[[f64; 2]], solved: Solved) -> Fitted {
        let (chi_square, freedom) = (solved.chi_square, solved.freedom);
        let is_known = self.errors != Errors::Unknown;
        let quality = if is_known {
            let probability = chi_square_above(chi_square, freedom.max(1));
            Quality::Judged {
                chi_square,
                freedom,
                probability: if freedom == 0 { 1.0 } else { probability },
            }
        } else {
            let mean = points.iter().map(|p| p[1]).sum::<f64>() / points.len() as f64;
            let all: f64 = points.iter().map(|p| (p[1] - mean) * (p[1] - mean)).sum();
            Quality::Scatter {
                about: (freedom > 0).then(|| (chi_square / freedom as f64).sqrt()),
                r_square: (all > 0.0).then(|| 1.0 - chi_square / all),
                freedom,
            }
        };
        let by_scatter = if is_known {
            None
        } else {
            solved.clone().by_scatter()
        };
        let has_errors = is_known || by_scatter.is_some();
        let solved = by_scatter.unwrap_or(solved);
        let parameters = (0..solved.p.len()).map(|k| {
            let (name, unit) = self.model.parameter(k, &self.x.unit, &self.y.unit);
            let is_width = name == "w";
            let p = if is_width {
                solved.p[k].abs()
            } else {
                solved.p[k]
            };
            let value = if has_errors {
                Value::new(p, solved.error(k))
            } else {
                Value::exact(p)
            };
            Parameter { name, unit, value }
        });
        Fitted {
            equation: self.model.equation(),
            parameters: parameters.collect(),
            quality,
            model: self.model,
            has_errors,
            coverage: coverage((!is_known).then_some(freedom.max(1))),
            solved,
        }
    }

    /// The chart and what was read from it.
    ///
    /// Above are the points, the curve with the band that holds it in 95 % of all cases, and below what is left over: by
    /// the error of each point where errors are known, else in the unit of y.
    pub fn draw(&self) -> Result<(Chart, FitRead), InputError> {
        self.check()?;
        let (used, out, missing) = self.sort();
        let points: Vec<_> = used.iter().map(|row| self.point(*row)).collect();
        let errors = match &self.errors {
            Errors::Unknown => PointErrors::Alike(1.0),
            Errors::Same(e) => PointErrors::Alike(*e),
            Errors::Each(list) => PointErrors::Each(used.iter().map(|row| list[*row]).collect()),
            Errors::Counts => PointErrors::Counts,
        };
        let fitted = self.solve(&points, &errors);
        let mut layers = Vec::new();
        if let Ok(fitted) = &fitted {
            layers.extend(fitted.layers(&points, self.scales[0])?);
        }
        if !out.is_empty() {
            let look = Look::role(Role::Quiet).symbol(ve_chart::Symbol::Ring);
            layers.push(Layer::new(
                "left out",
                Mark::Points(self.series(&out)?),
                look,
            ));
        }
        if !points.is_empty() {
            let measured = Mark::Points(self.series(&used)?);
            layers.push(Layer::new("measured", measured, Look::series(0)));
        }
        if let Err(why) = &fitted {
            let at = middle(
                points.first().map_or_else(|| self.point(out[0]), |p| *p),
                &points,
            );
            layers.push(told(at, why));
        }
        let [x, y] = [(&self.x, self.scales[0]), (&self.y, self.scales[1])]
            .map(|(of, scale)| of.axis().scale(scale));
        let mut panes = vec![Pane::new(Xy::new(x, y), layers).share(3.0)];
        if let Ok(fitted) = &fitted {
            panes.push(self.left_over(fitted, &points, &errors)?);
        }
        let read = FitRead {
            fitted,
            used: used.len(),
            left_out: out.len(),
            missing,
        };
        Ok((Chart::new(panes).notes(read.notes(&self.y.unit)), read))
    }

    /// The points of `rows` with their errors.
    fn series(&self, rows: &[usize]) -> Result<Series, InputError> {
        let column = |i: usize| {
            rows.iter()
                .map(|row| self.point(*row)[i])
                .collect::<Column>()
        };
        let series = Series::new(column(0), column(1))?;
        let error = match &self.errors {
            Errors::Unknown => return Ok(series),
            Errors::Same(e) => Error::Same(*e),
            Errors::Each(list) => Error::Each(rows.iter().map(|row| list[*row]).collect()),
            Errors::Counts => Error::Count,
        };
        Ok(series.measured(error)?)
    }

    fn left_over(
        &self,
        fitted: &Fitted,
        points: &[[f64; 2]],
        errors: &PointErrors,
    ) -> Result<Pane, InputError> {
        let is_known = self.errors != Errors::Unknown;
        let curve = Points {
            model: self.model,
            points,
            errors,
        };
        let left = points.iter().enumerate().map(|(row, [x, y])| {
            let value = fitted.value(*x);
            let by = if is_known {
                curve.variance(row, value).sqrt()
            } else {
                1.0
            };
            (y - value) / by
        });
        let x = points.iter().map(|p| p[0]).collect::<Column>();
        let left = Series::new(x, left.collect::<Column>())?;
        let axis = if is_known {
            ve_chart::Axis::new("Residual", "σ")
        } else {
            ve_chart::Axis::new("Residual", self.y.unit.clone())
        };
        Ok(residuals(axis, left))
    }
}

/// A pane of residuals under another, on its axis across.
pub(crate) fn residuals(axis: ve_chart::Axis, left: Series) -> Pane {
    let layer = Layer::new("residuals", Mark::Points(left), Look::series(0).unnamed());
    let zero = Mark::Rule(ve_chart::Rule::Y(0.0));
    let zero = Layer::new("", zero, Look::role(Role::Outline).width(1.0).unnamed());
    Pane::new(Xy::new(AxisOf::Before, axis), [zero, layer])
}

/// A layer that says why something is not there, at the point `at`.
pub(crate) fn told(at: [f64; 2], why: &impl fmt::Display) -> Layer {
    let name = Mark::Names(vec![Name::new(at, why.to_string())]);
    Layer::new("", name, Look::role(Role::Warning))
}

/// The point of `points` in the middle; `or` where there is none.
fn middle(or: [f64; 2], points: &[[f64; 2]]) -> [f64; 2] {
    points.get(points.len() / 2).copied().unwrap_or(or)
}

impl Fitted {
    /// The value of the curve at `x`.
    fn value(&self, x: f64) -> f64 {
        self.model.at(x, &self.solved.p, &mut [0.0; PARAMETERS_MAX])
    }

    /// The value of the curve at `x` with its standard error: that of the curve, not of a new point.
    pub fn at(&self, x: f64) -> Value {
        let mut slopes = [0.0; PARAMETERS_MAX];
        let value = self.model.at(x, &self.solved.p, &mut slopes);
        if self.has_errors {
            Value::new(value, self.solved.error_of(&slopes))
        } else {
            Value::exact(value)
        }
    }

    /// How many standard errors hold 95 % of all cases.
    pub fn coverage(&self) -> f64 {
        self.coverage
    }

    /// Whether the errors are known and the curve still does not describe the points.
    pub fn is_poor(&self) -> bool {
        matches!(self.quality, Quality::Judged { probability, .. } if probability < POOR)
    }

    /// The band of the curve, then the curve, over the points of the fit.
    pub(crate) fn layers(
        &self,
        points: &[[f64; 2]],
        scale: Scale,
    ) -> Result<Vec<Layer>, InputError> {
        let xs = self.places(points, scale);
        let (mut low, mut high, mut middle) = (Vec::new(), Vec::new(), Vec::new());
        let mut slopes = [0.0; PARAMETERS_MAX];
        for x in &xs {
            let value = self.model.at(*x, &self.solved.p, &mut slopes);
            let off = self.coverage * self.solved.error_of(&slopes);
            middle.push(value);
            low.push(value - off);
            high.push(value + off);
        }
        let mut layers = Vec::new();
        if self.has_errors {
            let band = Mark::Band(Band::new(xs.clone(), low, high)?);
            layers.push(Layer::new("95 % band", band, Look::series(1).unnamed()));
        }
        let line = Mark::Line(Series::new(xs, middle)?);
        layers.push(Layer::new(self.equation.clone(), line, Look::series(1)));
        Ok(layers)
    }

    /// Where the curve is drawn: evenly on its scale, and close about a peak.
    fn places(&self, points: &[[f64; 2]], scale: Scale) -> Vec<f64> {
        let xs = || points.iter().map(|p| p[0]);
        let (from, to) = (
            xs().fold(f64::INFINITY, f64::min),
            xs().fold(f64::NEG_INFINITY, f64::max),
        );
        let is_log = scale == Scale::Log && from > 0.0;
        let mut out: Vec<f64> = (0..=CURVE_POINTS)
            .map(|k| {
                let part = k as f64 / CURVE_POINTS as f64;
                if is_log {
                    from * libm::pow(to / from, part)
                } else {
                    from + (to - from) * part
                }
            })
            .collect();
        if let Model::Gaussian { .. } | Model::Lorentzian { .. } = self.model {
            let n = self.solved.p.len();
            let (m, w) = (self.solved.p[n - 2], self.solved.p[n - 1].abs());
            let near = (-40..=40).map(|k| m + w * f64::from(k) / 16.0);
            out.extend(near.filter(|x| (from..=to).contains(x)));
        }
        out.sort_by(f64::total_cmp);
        out.dedup();
        out
    }
}

impl FitRead {
    /// What was read, a line each.
    pub fn notes(&self, y: &Unit) -> Vec<String> {
        let mut out = Vec::new();
        match &self.fitted {
            Err(why) => out.push(why.to_string()),
            Ok(fitted) => {
                let parameters = fitted
                    .parameters
                    .iter()
                    .map(|p| format!("{} = {}", p.name, p.value.text(&p.unit)));
                let parameters = parameters.collect::<Vec<_>>().join(", ");
                out.push(format!("{}: {parameters}", fitted.equation));
                out.push(fitted.quality.text(y));
            }
        }
        if self.left_out + self.missing > 0 {
            out.push(format!(
                "{} points used, {} left out, {} without a value",
                self.used, self.left_out, self.missing
            ));
        }
        out
    }
}

impl Quality {
    /// It in words, `y` being the unit of the values.
    pub fn text(&self, y: &Unit) -> String {
        match self {
            Self::Judged { freedom: 0, .. } => {
                "as many parameters as points: nothing judges the fit".into()
            }
            Self::Judged {
                chi_square,
                freedom,
                probability,
            } => {
                let told = if *probability < POOR {
                    "p < 0.001: the curve does not describe the points, or their errors are too small".into()
                } else {
                    format!("p = {probability:.3}")
                };
                format!("χ² = {chi_square:.1} for {freedom} degrees of freedom, {told}")
            }
            Self::Scatter {
                about, r_square, ..
            } => {
                let about =
                    about.map(|s| format!("standard deviation about the curve {}", y.text(s)));
                let r = r_square.map(|r| format!("R² = {r:.5}"));
                let told: Vec<_> = about.into_iter().chain(r).collect();
                format!("{}; errors taken from the scatter", told.join(", "))
            }
        }
    }
}
