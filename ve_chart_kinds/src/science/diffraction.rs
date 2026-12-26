//! Diffraction of a powder: measured and computed counts, the lines of each phase below, and the difference.

use libm::sin;
use ve_chart::{
    Axis, AxisOf, Chart, Column, Layer, Look, Mark, Name, Pane, Role, Rule, Series, Symbol, Unit,
    Xy,
};

use super::crystal::{Reflection, UnitCell};
use super::gamma::CountScale;
use super::input::{InputError, check_curve, check_length, check_values, is_positive};
use super::peaks::find;

/// The wavelength of the Kα1 line of copper in ångström, as NIST uses it.
pub const COPPER_K_ALPHA_1: f64 = 1.540_592_9;

/// A peak stands out by this part of the highest, or more.
const PART: f64 = 0.02;
/// A peak stands out by this many times the noise of its counts, or more.
const OVER_NOISE: f64 = 8.0;
/// The most peaks named, the most prominent ones.
const NAMED_MAX: usize = 14;
/// Half the height of the lines of a phase, of the step from phase to phase.
const HALF: f64 = 0.36;

/// A powder pattern to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Diffraction {
    /// The angles 2θ in degrees, rising.
    pub two_theta: Vec<f64>,
    /// The counts at each.
    pub counts: Vec<f64>,
    /// The wavelength in ångström.
    pub wavelength: f64,
    /// The counts that a model gives at each angle.
    pub computed: Option<Computed>,
    /// The phases that may be in the powder.
    pub phases: Vec<Phase>,
    /// How far a peak may lie from a line of a phase, in degrees.
    pub tolerance: f64,
    /// The axis of the counts.
    pub scale: CountScale,
}

/// The counts of a model, such as a refined structure.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Computed {
    /// The counts at each angle, with the background.
    pub counts: Vec<f64>,
    /// How many parameters were refined.
    pub parameters: usize,
}

/// A phase and its lines.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Phase {
    /// Its name.
    pub name: String,
    /// Its unit cell.
    pub cell: UnitCell,
}

/// What was read from a powder pattern.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DiffractionRead {
    /// Its peaks by rising angle.
    pub peaks: Vec<DiffractionPeak>,
    /// The lines of each phase within the angles, in the order of the phases.
    pub lines: Vec<(String, Vec<Reflection>)>,
    /// How well the model agrees; `None` without one.
    pub agreement: Option<Agreement>,
    /// The wavelength in ångström.
    pub wavelength: f64,
}

/// A measured peak.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DiffractionPeak {
    /// Its angle 2θ in degrees.
    pub two_theta: f64,
    /// How far the planes are apart that reflect there, in ångström.
    pub spacing: f64,
    /// How far it stands out, in counts.
    pub prominence: f64,
    /// The nearest line of each phase within the tolerance: which phase and which planes.
    pub lines: Vec<(String, [i32; 3])>,
}

/// How well computed counts agree with the measured ones. Each point weighs by one over its count.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Agreement {
    /// The weighted residual, from 0 to 1.
    pub weighted: f64,
    /// What it would be if only chance were left.
    pub expected: f64,
    /// The square of one over the other: 1 where only chance is left.
    pub chi_square: f64,
}

impl Computed {
    /// A model of `parameters` that gives `counts`.
    pub fn new(counts: impl Into<Vec<f64>>, parameters: usize) -> Self {
        Self {
            counts: counts.into(),
            parameters,
        }
    }
}

impl Phase {
    /// The phase `name` with the unit cell `cell`.
    pub fn new(name: impl Into<String>, cell: UnitCell) -> Self {
        Self {
            name: name.into(),
            cell,
        }
    }
}

impl Diffraction {
    /// The `counts` at the angles `two_theta` in degrees, with light of `wavelength` in ångström.
    pub fn new(
        two_theta: impl Into<Vec<f64>>,
        counts: impl Into<Vec<f64>>,
        wavelength: f64,
    ) -> Self {
        Self {
            two_theta: two_theta.into(),
            counts: counts.into(),
            wavelength,
            computed: None,
            phases: Vec::new(),
            tolerance: 0.2,
            scale: CountScale::Even,
        }
    }

    /// With the counts of a model.
    #[must_use]
    pub fn computed(mut self, computed: Computed) -> Self {
        self.computed = Some(computed);
        self
    }

    /// With `phase`.
    #[must_use]
    pub fn phase(mut self, phase: Phase) -> Self {
        self.phases.push(phase);
        self
    }

    /// With peaks that may lie `tolerance` degrees from a line.
    #[must_use]
    pub fn tolerance(mut self, tolerance: f64) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// With the counts on `scale`.
    #[must_use]
    pub fn scale(mut self, scale: CountScale) -> Self {
        self.scale = scale;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_curve(["angle", "count"], &self.two_theta, &self.counts)?;
        if self.two_theta.len() > 1 && self.two_theta[1] < self.two_theta[0] {
            return Err(InputError::Order {
                what: "angle",
                at: 1,
            });
        }
        check_values("angle", &self.two_theta, |v| v > 0.0 && v < 180.0)?;
        // rates and sums of several runs are no whole numbers
        check_values("count", &self.counts, |v| v >= 0.0)?;
        check_values("wavelength", &[self.wavelength], is_positive)?;
        check_values("tolerance", &[self.tolerance], is_positive)?;
        if let Some(computed) = &self.computed {
            check_length("computed counts", self.counts.len(), &computed.counts)?;
            check_values("computed count", &computed.counts, |v| v.is_finite())?;
        }
        Ok(())
    }

    fn peaks(&self, lines: &[(String, Vec<Reflection>)]) -> Vec<DiffractionPeak> {
        let highest = self.counts.iter().copied().fold(0.0, f64::max);
        let found = find(&self.two_theta, &self.counts, PART * highest);
        let is_clear =
            |row: usize, prominence: f64| prominence >= OVER_NOISE * self.counts[row].sqrt();
        let nearest = |at: f64, all: &[Reflection]| {
            let off = |r: &&Reflection| (r.two_theta - at).abs();
            let near = all.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
            (off(&near) <= self.tolerance).then_some(near.planes)
        };
        found
            .into_iter()
            .filter(|p| is_clear(p.row, p.prominence))
            .map(|p| DiffractionPeak {
                two_theta: p.at,
                spacing: 0.5 * self.wavelength / sin(0.5 * p.at.to_radians()),
                prominence: p.prominence,
                lines: lines
                    .iter()
                    .filter_map(|(name, all)| Some((name.clone(), nearest(p.at, all)?)))
                    .collect(),
            })
            .collect()
    }

    fn agreement(&self, computed: &Computed) -> Agreement {
        let weight = |count: f64| 1.0 / count.max(1.0);
        let all: f64 = self.counts.iter().map(|c| weight(*c) * c * c).sum();
        let left = self.counts.iter().zip(&computed.counts);
        let left: f64 = left.map(|(c, m)| weight(*c) * (c - m) * (c - m)).sum();
        let freedom = self.counts.len().saturating_sub(computed.parameters);
        Agreement {
            weighted: (left / all).sqrt(),
            expected: (freedom as f64 / all).sqrt(),
            chi_square: left / freedom as f64,
        }
    }

    /// The chart and what was read from it.
    ///
    /// Above are the measured counts and the line of the model, in the middle a row of ticks for each phase, below what
    /// the model leaves over, in counts.
    pub fn draw(&self) -> Result<(Chart, DiffractionRead), InputError> {
        self.check()?;
        let ends = [self.two_theta[0], self.two_theta[self.two_theta.len() - 1]];
        let mut lines = Vec::new();
        for phase in &self.phases {
            let mut all = phase.cell.reflections(self.wavelength, ends[1])?;
            all.retain(|r| r.two_theta >= ends[0]);
            lines.push((phase.name.clone(), all));
        }
        let read = DiffractionRead {
            peaks: self.peaks(&lines),
            lines,
            agreement: self.computed.as_ref().map(|c| self.agreement(c)),
            wavelength: self.wavelength,
        };
        let x = Column::from(self.two_theta.clone());
        let measured = Series::new(x.clone(), self.counts.clone())?;
        let mut layers = Vec::new();
        if let Some(computed) = &self.computed {
            // the points are measured, the line is the model, as the field draws it
            let look = Look::series(0).symbol(Symbol::Plus).size(4.0);
            layers.push(Layer::new("measured", Mark::Points(measured), look));
            let line = Mark::Line(Series::new(x.clone(), computed.counts.clone())?);
            layers.push(Layer::new("computed", line, Look::series(1).width(1.25)));
        } else {
            let look = Look::series(0).width(1.0).unnamed();
            layers.push(Layer::new("measured", Mark::Line(measured), look));
        }
        layers.extend(self.names(&read.peaks));
        let angle = Axis::new("2θ", "°");
        let counts = Axis::new("Counts", "").scale(self.scale.scale());
        let mut panes = vec![Pane::new(Xy::new(angle, counts), layers).share(4.0)];
        if !read.lines.is_empty() {
            panes.push(ticks(&read.lines)?);
        }
        if let Some(computed) = &self.computed {
            let left = self.counts.iter().zip(&computed.counts);
            let left: Column = left.map(|(c, m)| c - m).collect();
            let zero = Look::role(Role::Outline).width(1.0).unnamed();
            let line = Mark::Line(Series::new(x, left)?);
            let layers = [
                Layer::new("", Mark::Rule(Rule::Y(0.0)), zero),
                Layer::new("difference", line, Look::series(0).width(1.0).unnamed()),
            ];
            panes.push(Pane::new(
                Xy::new(AxisOf::Before, Axis::new("Difference", "")),
                layers,
            ));
        }
        Ok((Chart::new(panes).notes(read.notes()), read))
    }

    /// The planes or the angles of the most prominent peaks, written at them.
    fn names(&self, peaks: &[DiffractionPeak]) -> Vec<Layer> {
        let mut strong: Vec<_> = peaks.iter().collect();
        strong.sort_by(|a, b| b.prominence.total_cmp(&a.prominence));
        strong.truncate(NAMED_MAX);
        let is_one = self.phases.len() == 1;
        let name = |p: &&DiffractionPeak| {
            let row = self.two_theta.partition_point(|v| *v < p.two_theta);
            let near = row.saturating_sub(2)..(row + 2).min(self.counts.len());
            let top = self.counts[near].iter().copied().fold(0.0, f64::max);
            let text = match &p.lines[..] {
                [] => format!("{:.2}°", p.two_theta),
                [(_, planes)] if is_one => miller(*planes),
                all => {
                    let of =
                        |(name, planes): &(String, [i32; 3])| format!("{name} {}", miller(*planes));
                    all.iter().map(of).collect::<Vec<_>>().join(" / ")
                }
            };
            Name::new([p.two_theta, top], text)
        };
        let of = |is_known: bool| -> Vec<Name> {
            let list = strong.iter().filter(|p| p.lines.is_empty() != is_known);
            list.map(name).collect()
        };
        // without phases an angle is no riddle
        let strange = if self.phases.is_empty() {
            Role::Outline
        } else {
            Role::Warning
        };
        [(of(true), Role::Outline), (of(false), strange)]
            .into_iter()
            .filter(|(list, _)| !list.is_empty())
            .map(|(list, role)| Layer::new("", Mark::Names(list), Look::role(role)))
            .collect()
    }
}

/// Miller indices as they are written: `111`, a minus over its digit, spaces where one has two digits.
fn miller(planes: [i32; 3]) -> String {
    let is_long = planes.iter().any(|v| v.abs() > 9);
    let one = |v: &i32| {
        let digits = v.abs().to_string();
        if *v < 0 {
            // a line over each digit
            digits.chars().flat_map(|c| [c, '\u{305}']).collect()
        } else {
            digits
        }
    };
    planes
        .iter()
        .map(one)
        .collect::<Vec<String>>()
        .join(if is_long { " " } else { "" })
}

/// A row of ticks for each phase, the first at the top.
fn ticks(lines: &[(String, Vec<Reflection>)]) -> Result<Pane, InputError> {
    let rows = || lines.iter().enumerate();
    let x = rows().flat_map(|(_, (_, all))| {
        all.iter()
            .flat_map(|r| [r.two_theta, r.two_theta, f64::NAN])
    });
    let y = rows().flat_map(|(n, (_, all))| {
        let at = n as f64;
        all.iter()
            .flat_map(move |_| [at - HALF, at + HALF, f64::NAN])
    });
    // the axis names the phases, so one look is enough for all
    let line = Mark::Line(Series::new(x.collect::<Column>(), y.collect::<Column>())?);
    let look = Look::role(Role::Outline).width(1.0).unnamed();
    let layers = [Layer::new("lines of the phases", line, look)];
    let names = lines.iter().map(|(name, _)| name.clone());
    let up = Axis::of_names("", names).reversed();
    let share = 0.4 + 0.3 * lines.len() as f32;
    Ok(Pane::new(Xy::new(AxisOf::Before, up), layers).share(share))
}

impl DiffractionRead {
    /// Peaks at which no phase has a line.
    pub fn strange(&self) -> impl Iterator<Item = &DiffractionPeak> {
        self.peaks.iter().filter(|p| p.lines.is_empty())
    }

    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(a) = &self.agreement {
            out.push(format!(
                "Rwp = {:.2} %, Rexp = {:.2} %, χ² = {:.2}; a small value alone does not prove a structure",
                100.0 * a.weighted,
                100.0 * a.expected,
                a.chi_square
            ));
        }
        let of = |p: &DiffractionPeak| {
            let lines: Vec<_> = p
                .lines
                .iter()
                .map(|(name, planes)| format!(", {name} {}", miller(*planes)))
                .collect();
            format!("{:.3}° ({:.4} Å{})", p.two_theta, p.spacing, lines.concat())
        };
        let peaks: Vec<_> = self.peaks.iter().map(of).collect();
        out.push(if peaks.is_empty() {
            "no peak stands out from the counts about it".into()
        } else {
            format!("peaks at 2θ (spacing of the planes): {}", peaks.join(", "))
        });
        let strange = self.strange().count();
        if !self.lines.is_empty() && strange > 0 {
            out.push(format!(
                "{strange} {} of the phases",
                if strange == 1 {
                    "peak belongs to none"
                } else {
                    "peaks belong to none"
                }
            ));
        }
        out.push(format!(
            "wavelength {} Å",
            Unit::none().text(self.wavelength)
        ));
        out
    }
}
