//! A calibration line: standards of known amount, the line through them, its detection limit, and unknowns read back.

use std::fmt;

use ve_chart::{
    Chart, Column, Dash, Error, Layer, Look, Mark, Pane, Role, Rule, Scale, Series, Unit, Xy,
};

use super::fit::{Fit, FitRead, Fitted, NoFit, Quality, residuals, told};
use super::input::{InputError, Quantity, check_length, check_values};
use super::model::Model;
use super::stats::{coverage, rough};
use crate::value::Value;

/// The factors of the detection limit and the limit of quantification: how often the scatter over the slope.
const DETECT: f64 = 3.3;
const QUANTIFY: f64 = 10.0;
/// Past this, `(t·s/b)²` of the slope b makes the error of an amount read back too small.
const SLOPE_DOUBT_MAX: f64 = 0.05;

/// A calibration to draw.
///
/// The line is fitted with every standard weighing alike, which holds where the scatter is as large for much as for
/// little.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Calibration {
    /// The amounts of the standards.
    pub amount: Quantity,
    /// Their responses.
    pub response: Quantity,
    /// Responses of blanks, if any: their scatter then sets the detection limit instead of that about the line.
    pub blanks: Vec<f64>,
    /// The samples to read back.
    pub unknowns: Vec<Unknown>,
}

/// A sample whose amount is wanted.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Unknown {
    /// What it is called.
    pub name: String,
    /// Its responses, one for each time it was measured.
    pub responses: Vec<f64>,
}

impl Unknown {
    /// The sample `name` with its `responses`.
    pub fn new(name: impl Into<String>, responses: impl Into<Vec<f64>>) -> Self {
        Self {
            name: name.into(),
            responses: responses.into(),
        }
    }
}

/// What was read from a calibration.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CalibrationRead {
    /// The line: `a` is its value at 0, `b` its slope.
    pub line: FitRead,
    /// The least amount that tells itself from none: 3.3 times the scatter over the slope.
    pub detection_limit: Result<f64, NoAmount>,
    /// The least amount that can be told as a number: 10 times the scatter over the slope.
    pub quantification_limit: Result<f64, NoAmount>,
    /// Each unknown, in the order given.
    pub unknowns: Vec<UnknownRead>,
}

/// An unknown read back.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct UnknownRead {
    /// What it is called.
    pub name: String,
    /// The mean of its responses.
    pub response: f64,
    /// Its amount with the standard error, or why there is none.
    pub amount: Result<Value, NoAmount>,
    /// How far the 95 % interval reaches to each side.
    pub reach: Option<f64>,
}

/// Why no amount can be read.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum NoAmount {
    /// There is no line.
    NoLine(NoFit),
    /// Two standards make a line, but tell no error.
    NoScatter,
    /// The slope is too close to 0 for its error.
    SlopeInDoubt,
    /// The response is higher than the line is known.
    AboveStandards,
    /// The response is lower than the line is known.
    BelowStandards,
    /// The amount is under the detection limit.
    BelowDetection,
}

impl fmt::Display for NoAmount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLine(why) => write!(f, "{why}"),
            Self::NoScatter => write!(f, "two standards tell no error"),
            Self::SlopeInDoubt => write!(f, "the slope is not sure enough"),
            Self::AboveStandards => write!(f, "above the standards"),
            Self::BelowStandards => write!(f, "below the standards"),
            Self::BelowDetection => write!(f, "below the detection limit"),
        }
    }
}

impl std::error::Error for NoAmount {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NoLine(why) => Some(why),
            _ => None,
        }
    }
}

/// A line that amounts can be read from.
struct Line<'a> {
    fitted: &'a Fitted,
    /// The standard deviation about the line.
    scatter: f64,
    slope: f64,
    detection: f64,
    /// The amounts of the lowest and the highest standard.
    ends: [f64; 2],
}

impl Line<'_> {
    fn amount(&self, responses: &[f64]) -> Result<Value, NoAmount> {
        let mean = mean(responses);
        let amount = (mean - self.fitted.parameters[0].value.value) / self.slope;
        let [low, high] = self.ends;
        if amount > high {
            return Err(NoAmount::AboveStandards);
        }
        if amount < low {
            return Err(NoAmount::BelowStandards);
        }
        if amount < self.detection {
            return Err(NoAmount::BelowDetection);
        }
        let of_line = self.fitted.at(amount).error.unwrap_or(0.0);
        let of_mean = self.scatter / (responses.len() as f64).sqrt();
        Ok(Value::new(
            amount,
            libm::hypot(of_line, of_mean) / self.slope.abs(),
        ))
    }
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

impl Calibration {
    /// The line through standards of `amount` with their `response`.
    pub fn new(amount: Quantity, response: Quantity) -> Self {
        Self {
            amount,
            response,
            blanks: Vec::new(),
            unknowns: Vec::new(),
        }
    }

    /// With the responses of blanks.
    #[must_use]
    pub fn blanks(mut self, blanks: impl Into<Vec<f64>>) -> Self {
        self.blanks = blanks.into();
        self
    }

    /// With samples to read back.
    #[must_use]
    pub fn unknowns(mut self, unknowns: impl IntoIterator<Item = Unknown>) -> Self {
        self.unknowns = unknowns.into_iter().collect();
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("amount", &self.amount.values, f64::is_finite)?;
        check_length("responses", self.amount.values.len(), &self.response.values)?;
        check_values("response", &self.response.values, f64::is_finite)?;
        if self.blanks.len() == 1 {
            return Err(InputError::Lengths {
                what: "blanks",
                want: 2,
                got: 1,
            });
        }
        if !self.blanks.is_empty() {
            check_values("blank", &self.blanks, f64::is_finite)?;
        }
        self.unknowns
            .iter()
            .try_for_each(|u| check_values("response of an unknown", &u.responses, f64::is_finite))
    }

    fn line<'a>(&self, read: &'a FitRead) -> Result<Line<'a>, NoAmount> {
        let fitted = read.fitted.as_ref().map_err(|why| NoAmount::NoLine(*why))?;
        let Quality::Scatter {
            about: Some(scatter),
            freedom,
            ..
        } = fitted.quality
        else {
            return Err(NoAmount::NoScatter);
        };
        let slope = fitted.parameters[1].value;
        let doubt = coverage(Some(freedom)) * slope.error.unwrap_or(f64::INFINITY) / slope.value;
        // not finite is doubt too: a slope of 0
        if doubt.is_nan() || doubt * doubt >= SLOPE_DOUBT_MAX {
            return Err(NoAmount::SlopeInDoubt);
        }
        let of_blanks = || {
            let middle = mean(&self.blanks);
            let sum: f64 = self
                .blanks
                .iter()
                .map(|b| (b - middle) * (b - middle))
                .sum();
            (sum / (self.blanks.len() - 1) as f64).sqrt()
        };
        let noise = if self.blanks.is_empty() {
            scatter
        } else {
            of_blanks()
        };
        let ends = self
            .amount
            .values
            .iter()
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                [a.min(*v), b.max(*v)]
            });
        Ok(Line {
            fitted,
            scatter,
            slope: slope.value,
            detection: DETECT * noise / slope.value.abs(),
            ends,
        })
    }

    fn read(&self, fit: FitRead) -> CalibrationRead {
        let line = self.line(&fit);
        let limit = |times: f64| {
            line.as_ref()
                .map(|l| l.detection / DETECT * times)
                .map_err(|why| *why)
        };
        let unknowns = self.unknowns.iter().map(|unknown| {
            let amount = match &line {
                Ok(line) => line.amount(&unknown.responses),
                Err(why) => Err(*why),
            };
            let reach = match (&amount, &line) {
                (Ok(amount), Ok(line)) => amount.error.map(|e| e * line.fitted.coverage()),
                _ => None,
            };
            UnknownRead {
                name: unknown.name.clone(),
                response: mean(&unknown.responses),
                amount,
                reach,
            }
        });
        CalibrationRead {
            detection_limit: limit(DETECT),
            quantification_limit: limit(QUANTIFY),
            unknowns: unknowns.collect(),
            line: fit,
        }
    }

    /// The chart and what was read from it.
    ///
    /// Above are the standards, the line with the band that holds it in 95 % of all cases, the detection limit and the
    /// way from the response of each unknown to its amount; below are the residuals of the standards.
    pub fn draw(&self) -> Result<(Chart, CalibrationRead), InputError> {
        self.check()?;
        let fit = Fit::new(self.amount.clone(), self.response.clone(), Model::Line);
        let (_, fit) = fit.draw()?;
        let read = self.read(fit);
        let standards = Series::new(self.amount.values.clone(), self.response.values.clone())?;
        let points: Vec<[f64; 2]> = (0..standards.len())
            .map(|row| standards.point(row))
            .collect();
        let least = |i: usize| points.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min);
        let corner = [least(0), least(1)];

        let mut layers = Vec::new();
        if let Ok(fitted) = &read.line.fitted {
            layers.extend(fitted.layers(&points, Scale::Linear)?);
        }
        if let Ok(limit) = read.detection_limit {
            let look = Look::role(Role::Outline).dash(Dash::Dotted);
            layers.push(Layer::new(
                "detection limit",
                Mark::Rule(Rule::X(limit)),
                look,
            ));
        }
        for (n, unknown) in read.unknowns.iter().enumerate() {
            layers.extend(self.way(n, unknown, corner)?);
        }
        layers.push(Layer::new(
            "standards",
            Mark::Points(standards.clone()),
            Look::series(0),
        ));
        if let Err(why) = &read.line.fitted {
            layers.push(told(points[0], why));
        } else if let Err(why) = &read.detection_limit {
            layers.push(told(
                points[points.len() / 2],
                &format!("no amounts: {why}"),
            ));
        }
        let above = Xy::new(self.amount.axis(), self.response.axis());
        let mut panes = vec![Pane::new(above, layers).share(3.0)];
        if let Ok(fitted) = &read.line.fitted {
            let left = points.iter().map(|[x, y]| y - fitted.at(*x).value);
            let x = points.iter().map(|p| p[0]).collect::<Column>();
            let axis = ve_chart::Axis::new("Residual", self.response.unit.clone());
            panes.push(residuals(axis, Series::new(x, left.collect::<Column>())?));
        }
        let notes = read.notes(&self.amount.unit, &self.response.unit);
        Ok((Chart::new(panes).notes(notes), read))
    }

    /// The way from the response of an unknown over the line to its amount, or its response and why it has none.
    fn way(
        &self,
        n: usize,
        unknown: &UnknownRead,
        corner: [f64; 2],
    ) -> Result<Vec<Layer>, InputError> {
        let y = unknown.response;
        let series = u8::try_from(n % 4).unwrap_or(0) + 2;
        let look = Look::series(series);
        match &unknown.amount {
            Ok(amount) => {
                let x = amount.value;
                let way = Series::new(vec![corner[0], x, x], vec![y, y, corner[1]])?;
                let point = Series::new(vec![x], vec![y])?;
                let reach = unknown.reach.map(Error::Same);
                let name = format!("{}: {}", unknown.name, amount.text(&self.amount.unit));
                Ok(vec![
                    Layer::new(
                        "",
                        Mark::Line(way),
                        Look::role(Role::Quiet)
                            .width(1.0)
                            .dash(Dash::Dashed)
                            .unnamed(),
                    ),
                    Layer::new(name, Mark::Points(point.with_errors([reach, None])?), look),
                ])
            }
            // what stops every unknown is told once
            Err(NoAmount::NoLine(_) | NoAmount::NoScatter | NoAmount::SlopeInDoubt) => {
                Ok(Vec::new())
            }
            Err(why) => {
                let rule = Mark::Rule(Rule::Y(y));
                let look = Look::role(Role::Warning).width(1.0).dash(Dash::Dashed);
                Ok(vec![Layer::new(
                    format!("{}: {why}", unknown.name),
                    rule,
                    look,
                )])
            }
        }
    }
}

impl CalibrationRead {
    /// What was read, a line each, for amounts and responses in these units.
    pub fn notes(&self, amount: &Unit, response: &Unit) -> Vec<String> {
        let mut out = self.line.notes(response);
        let limits = (&self.detection_limit, &self.quantification_limit);
        out.push(match limits {
            (Ok(detect), Ok(quantify)) => format!(
                "detection limit {} (3.3·s/b), quantification limit {} (10·s/b)",
                amount.text(rough(*detect)),
                amount.text(rough(*quantify))
            ),
            (Err(why), _) | (_, Err(why)) => format!("no detection limit: {why}"),
        });
        out.extend(self.unknowns.iter().map(|u| match (&u.amount, u.reach) {
            (Ok(value), Some(reach)) => format!(
                "{}: {}, 95 % within ± {}",
                u.name,
                value.text(amount),
                amount.text(rough(reach))
            ),
            (Ok(value), None) => format!("{}: {}", u.name, value.text(amount)),
            (Err(why), _) => format!("{}: {why}", u.name),
        }));
        out
    }
}
