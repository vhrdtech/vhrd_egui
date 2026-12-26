//! A mass spectrum: sticks relative to the highest one, and the isotope pattern of an ion beside the measured one.

use std::fmt;

use ve_chart::{
    Axis, Chart, Column, Layer, Look, Mark, Name, Pane, Role, Series, Span, Symbol, Xy,
};

use super::fit::told;
use super::formula::{Ion, IsotopePeak};
use super::input::{InputError, check_length, check_values, is_positive};

/// The most sticks named, the highest ones.
const NAMED_MAX: usize = 12;
/// Sticks under this part of the highest are not named.
const NAMED_PART: f64 = 0.05;
/// Peaks of a pattern under this part of its highest are not looked for.
const SOUGHT_PART: f64 = 0.01;

/// A mass spectrum to draw: one stick for each peak, as a peak finder gives them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MassSpectrum {
    /// The mass over the charge of each peak.
    pub mz: Vec<f64>,
    /// How high each is, from 0.
    pub intensity: Vec<f64>,
    /// An ion to compare with.
    pub ion: Option<Ion>,
    /// How far a measured peak may lie from an expected one, in mass over charge.
    pub tolerance: f64,
}

/// What was read from a mass spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MassRead {
    /// The mass over the charge of the highest peak, the base peak.
    pub base: f64,
    /// Its intensity, which is 100 %.
    pub base_intensity: f64,
    /// The pattern of the ion against the measured one; `None` where no ion was given.
    pub pattern: Option<Result<PatternRead, NoPattern>>,
    /// The ion.
    pub ion: Option<Ion>,
}

/// An isotope pattern against the measured one.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PatternRead {
    /// Its peaks, from light to heavy.
    pub peaks: Vec<PatternPeak>,
    /// How alike the two are, from 0 to 1: the cosine between them.
    pub likeness: f64,
}

/// A peak of a pattern.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PatternPeak {
    /// Its computed place.
    pub mz: f64,
    /// Its computed height, of the highest of the pattern.
    pub expected: f64,
    /// Its measured place; `None` where no peak lies there.
    pub measured_mz: Option<f64>,
    /// Its measured height, on the scale that brings both patterns closest together.
    pub measured: f64,
}

/// Why no pattern can be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoPattern {
    /// No peak lies at the highest of the pattern.
    Absent,
}

impl fmt::Display for NoPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Absent => write!(f, "no peak where its highest belongs"),
        }
    }
}

impl std::error::Error for NoPattern {}

impl PatternPeak {
    /// How far the measured place is off, in millionths of the computed one.
    pub fn off(&self) -> Option<f64> {
        self.measured_mz.map(|mz| 1e6 * (mz - self.mz) / self.mz)
    }
}

impl MassSpectrum {
    /// The peaks at `mz` with `intensity`.
    pub fn new(mz: impl Into<Vec<f64>>, intensity: impl Into<Vec<f64>>) -> Self {
        Self {
            mz: mz.into(),
            intensity: intensity.into(),
            ion: None,
            tolerance: 0.3,
        }
    }

    /// Compared with `ion`. A measured peak belongs to an expected one within `tolerance` in mass over charge.
    #[must_use]
    pub fn ion(mut self, ion: Ion, tolerance: f64) -> Self {
        self.ion = Some(ion);
        self.tolerance = tolerance;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("mass over charge", &self.mz, is_positive)?;
        check_length("intensity", self.mz.len(), &self.intensity)?;
        let is_height = |v: f64| v.is_finite() && v >= 0.0;
        check_values("intensity", &self.intensity, is_height)?;
        check_values("tolerance", &[self.tolerance], is_positive)?;
        if self.intensity.iter().all(|v| *v == 0.0) {
            return Err(InputError::Empty { what: "peaks" });
        }
        Ok(())
    }

    /// The highest measured peak near `mz`.
    fn near(&self, mz: f64) -> Option<usize> {
        (0..self.mz.len())
            .filter(|r| (self.mz[*r] - mz).abs() <= self.tolerance && self.intensity[*r] > 0.0)
            .max_by(|a, b| self.intensity[*a].total_cmp(&self.intensity[*b]))
    }

    fn compare(&self, pattern: &[IsotopePeak]) -> Result<PatternRead, NoPattern> {
        let highest = pattern.iter().map(|p| p.share).fold(0.0, f64::max);
        let sought = pattern.iter().filter(|p| p.share >= SOUGHT_PART * highest);
        let pairs: Vec<_> = sought.map(|p| (p, self.near(p.mz))).collect();
        let is_top = |(p, row): &(&IsotopePeak, Option<usize>)| p.share == highest && row.is_some();
        if !pairs.iter().any(is_top) {
            return Err(NoPattern::Absent);
        }
        let height = |row: Option<usize>| row.map_or(0.0, |r| self.intensity[r]);
        let sum = |of: &dyn Fn(f64, f64) -> f64| -> f64 {
            pairs.iter().map(|(p, r)| of(p.share, height(*r))).sum()
        };
        let (both, own, seen) = (sum(&|a, b| a * b), sum(&|a, _| a * a), sum(&|_, b| b * b));
        let scale = both / seen / highest;
        let peaks = pairs.iter().map(|(p, row)| PatternPeak {
            mz: p.mz,
            expected: p.share / highest,
            measured_mz: row.map(|r| self.mz[r]),
            measured: height(*row) * scale,
        });
        Ok(PatternRead {
            peaks: peaks.collect(),
            likeness: both / (own * seen).sqrt(),
        })
    }

    /// The chart and what was read from it.
    ///
    /// The sticks are percent of the highest one. With an ion, a second pane shows its isotope pattern: the measured
    /// sticks, and a ring where the top of each belongs.
    pub fn draw(&self) -> Result<(Chart, MassRead), InputError> {
        self.check()?;
        let highest = self.intensity.iter().copied().fold(0.0, f64::max);
        let base = self.intensity.iter().position(|v| *v == highest);
        let base = self.mz[base.unwrap_or(0)];
        let mut rows: Vec<usize> = (0..self.mz.len()).collect();
        rows.sort_by(|a, b| self.mz[*a].total_cmp(&self.mz[*b]));
        let point = |row: &usize| [self.mz[*row], 100.0 * self.intensity[*row] / highest];
        let points: Vec<_> = rows.iter().map(point).collect();
        let look = Look::series(0).width(1.5).unnamed();
        let mut layers = vec![Layer::new("measured", sticks(&points)?, look)];
        layers.extend(names(&points));
        let top = Span::new(0.0, 112.0);
        let plane = Xy::new(across(&points, 0.03), percent("Relative intensity", top));
        let mut panes = vec![Pane::new(plane, layers).share(1.5)];
        let mut read = MassRead {
            base,
            base_intensity: highest,
            pattern: None,
            ion: self.ion.clone(),
        };
        if let Some(ion) = &self.ion {
            let pattern = ion.pattern()?;
            let compared = self.compare(&pattern);
            panes.push(self.beside(ion, &pattern, &compared)?);
            read.pattern = Some(compared);
        }
        Ok((Chart::new(panes).notes(read.notes()), read))
    }

    /// The pane of the pattern.
    fn beside(
        &self,
        ion: &Ion,
        pattern: &[IsotopePeak],
        compared: &Result<PatternRead, NoPattern>,
    ) -> Result<Pane, InputError> {
        let highest = pattern.iter().map(|p| p.share).fold(0.0, f64::max);
        let expected: Vec<[f64; 2]> = pattern
            .iter()
            .filter(|p| p.share >= SOUGHT_PART * highest)
            .map(|p| [p.mz, 100.0 * p.share / highest])
            .collect();
        let mut layers = Vec::new();
        let mut top = 100.0f64;
        match compared {
            Ok(read) => {
                let seen = read.peaks.iter().filter_map(|p| {
                    let mz = p.measured_mz?;
                    Some([mz, 100.0 * p.measured])
                });
                let seen: Vec<_> = seen.collect();
                top = seen.iter().map(|p| p[1]).fold(top, f64::max);
                layers.push(Layer::new("measured", sticks(&seen)?, Look::series(0)));
            }
            Err(why) => {
                let highest = expected.iter().find(|p| p[1] == 100.0);
                let at = highest.copied().unwrap_or([0.0, 100.0]);
                layers.push(told(at, &format!("{}: {why}", ion.formula)));
            }
        }
        let rings = Series::new(column(&expected, 0), column(&expected, 1))?;
        let look = Look::series(1).symbol(Symbol::Ring).size(8.0);
        let name = format!("{} computed", ion.formula);
        layers.push(Layer::new(name, Mark::Points(rings), look));
        let up = percent("Of the highest", Span::new(0.0, 1.12 * top));
        Ok(Pane::new(Xy::new(across(&expected, 0.25), up), layers))
    }
}

fn column(points: &[[f64; 2]], i: usize) -> Column {
    points.iter().map(|p| p[i]).collect()
}

fn sticks(points: &[[f64; 2]]) -> Result<Mark, InputError> {
    Ok(Mark::Sticks(Series::new(
        column(points, 0),
        column(points, 1),
    )?))
}

/// The axis across over `points`, with a `part` more at each side: a stick at the frame would be hard to see.
fn across(points: &[[f64; 2]], part: f64) -> Axis {
    let (low, high) = super::groups::ends(points.iter().map(|p| p[0]));
    let more = (part * (high - low)).max(0.5);
    let axis = Axis::new("m/z", "");
    match Span::new(low - more, high + more) {
        Some(span) => axis.over(span),
        None => axis,
    }
}

fn percent(title: &str, span: Option<Span>) -> Axis {
    let axis = Axis::new(title, "%");
    match span {
        Some(span) => axis.over(span),
        None => axis,
    }
}

/// The places of the highest peaks, written at them.
fn names(points: &[[f64; 2]]) -> Option<Layer> {
    let mut high: Vec<_> = points
        .iter()
        .filter(|p| p[1] >= 100.0 * NAMED_PART)
        .collect();
    high.sort_by(|a, b| b[1].total_cmp(&a[1]));
    high.truncate(NAMED_MAX);
    let names: Vec<_> = high
        .iter()
        .map(|p| Name::new(**p, format!("{:.1}", p[0])))
        .collect();
    (!names.is_empty()).then(|| Layer::new("", Mark::Names(names), Look::role(Role::Outline)))
}

impl MassRead {
    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let mut out = vec![format!("base peak at m/z {:.4}", self.base)];
        let Some((ion, pattern)) = self.ion.as_ref().zip(self.pattern.as_ref()) else {
            return out;
        };
        let sign = if ion.charge > 0 { '+' } else { '\u{2212}' };
        let head = format!(
            "{}, charge {}{sign}",
            ion.formula,
            ion.charge.unsigned_abs()
        );
        match pattern {
            Err(why) => out.push(format!("{head}: {why}")),
            Ok(read) => {
                let of = |p: &PatternPeak| {
                    let seen = p.off().map_or_else(
                        || "not seen".to_owned(),
                        |off| {
                            let off = format!("{off:+.0}").replace('-', "−");
                            format!("{:.1} % seen, {off} ppm", 100.0 * p.measured)
                        },
                    );
                    format!("{:.4} {:.1} % ({seen})", p.mz, 100.0 * p.expected)
                };
                let peaks: Vec<_> = read.peaks.iter().map(of).collect();
                out.push(format!(
                    "{head}, computed: {}; likeness {:.3}",
                    peaks.join(", "),
                    read.likeness
                ));
            }
        }
        out
    }
}
