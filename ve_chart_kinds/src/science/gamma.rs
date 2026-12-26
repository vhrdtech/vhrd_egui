//! A gamma spectrum: counts over energy on a root or log axis, lines named, the net area of each with its background.

use std::fmt;

use libm::{erf, exp};
use ve_chart::{
    Axis, Band, Chart, Layer, Look, Mark, Name, Pane, Relation, Role, Scale, Second, Series, Span,
    Unit, Xy,
};

use super::fit::{Fit, NoFit, POOR};
use super::input::{InputError, Quantity, check_length, check_values, is_count, is_positive};
use super::least::{Curve, solve};
use super::model::Model;
use super::stats::chi_square_above;
use crate::value::Value;

/// How sure a decision to one side is: 95 %.
const ONE_SIDED: f64 = 1.644_853_627;
/// The standard deviation of a bell curve, in widths at half height.
const SIGMA: f64 = 0.424_660_900_144_009_5;
/// How far the region of a peak reaches to each side, in widths at half height: 99.96 % of a bell curve.
const REACH: f64 = 1.5;
/// How wide the background is taken on each side, in widths at half height.
const BESIDE: f64 = 1.0;
/// How far a peak may lie from its line, in widths at half height. Past it the region cuts the peak.
const OFF_MAX: f64 = 0.5;

/// A gamma spectrum to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Gamma {
    /// The counts of each channel, from channel 0.
    pub counts: Vec<f64>,
    /// The energy of a channel.
    pub energy: EnergyScale,
    /// How wide a peak is.
    pub resolution: Resolution,
    /// The lines to look for.
    pub lines: Vec<GammaLine>,
    /// How long the detector listened and how long the clock ran, in seconds.
    pub times: Option<[f64; 2]>,
    /// The axis of the counts.
    pub scale: CountScale,
    /// The energies shown, in keV; `None` for all.
    pub shown: Option<Span>,
}

/// The axis of counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CountScale {
    /// Even steps.
    Even,
    /// The square root: the noise of a count is as high everywhere, and 0 has its place.
    #[default]
    Root,
    /// Even decades. A channel without counts has no place there and leaves a gap.
    Log,
}

impl CountScale {
    pub(crate) fn scale(self) -> Scale {
        match self {
            Self::Even => Scale::Linear,
            Self::Root => Scale::SquareRoot,
            Self::Log => Scale::Log,
        }
    }
}

/// The energy at the middle of a channel, in keV: `offset + gain · channel`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct EnergyScale {
    /// The energy of channel 0, in keV.
    pub offset: f64,
    /// From one channel to the next, in keV.
    pub gain: f64,
}

impl EnergyScale {
    /// `offset + gain · channel`, in keV.
    pub fn new(offset: f64, gain: f64) -> Self {
        Self { offset, gain }
    }

    /// The scale closest to peaks at known energies: each a channel and its energy in keV.
    pub fn through(peaks: &[[f64; 2]]) -> Result<Self, NoFit> {
        let of = |i: usize| peaks.iter().map(|p| p[i]).collect::<Vec<_>>();
        let fit = Fit::new(
            Quantity::new("Channel", "", of(0)),
            Quantity::new("Energy", "keV", of(1)),
            Model::Line,
        );
        // the only input that is refused is one without points
        let too_few = NoFit::TooFew {
            have: peaks.len(),
            need: 2,
        };
        let fitted = fit.draw().map_or(Err(too_few), |(_, read)| read.fitted)?;
        let [offset, gain] = [0, 1].map(|k| fitted.parameters[k].value.value);
        Ok(Self { offset, gain })
    }

    /// The energy at `channel`, whose middle is the whole number.
    pub fn energy(self, channel: f64) -> f64 {
        self.offset + self.gain * channel
    }

    /// The channel at `energy`.
    pub fn channel(self, energy: f64) -> f64 {
        (energy - self.offset) / self.gain
    }
}

/// How wide a peak is at half its height. Its square grows evenly with the energy, from the noise of the electronics.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Resolution {
    /// The width in keV at the energy `at`.
    pub width: f64,
    /// The energy of that width, in keV.
    pub at: f64,
    /// The width at the energy 0, in keV.
    pub noise: f64,
}

impl Resolution {
    /// `width` keV at `at` keV, with `noise` keV from the electronics alone.
    pub fn new(width: f64, at: f64, noise: f64) -> Self {
        Self { width, at, noise }
    }

    /// Of a usual germanium detector: 1.9 keV at the 1332.5 keV of Co-60.
    pub fn germanium() -> Self {
        Self::new(1.9, 1_332.5, 0.9)
    }

    /// Of a usual sodium iodide crystal: 7 % at the 661.7 keV of Cs-137.
    pub fn sodium_iodide() -> Self {
        Self::new(46.3, 661.7, 0.0)
    }

    /// The width at half height at `energy`, all in keV.
    pub fn width_at(self, energy: f64) -> f64 {
        let noise = self.noise * self.noise;
        (noise + (self.width * self.width - noise) * energy / self.at)
            .max(0.0)
            .sqrt()
    }
}

/// A line to look for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GammaLine {
    /// Its nuclide, or another name.
    pub name: String,
    /// Its energy in keV.
    pub energy: f64,
}

impl GammaLine {
    /// The line `name` at `energy` keV.
    pub fn new(name: impl Into<String>, energy: f64) -> Self {
        Self {
            name: name.into(),
            energy,
        }
    }
}

/// What was read from a gamma spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct GammaRead {
    /// Each line, in the order given.
    pub lines: Vec<LineRead>,
    /// All counts.
    pub total: f64,
    /// The part of the time that the detector was dead, where the times are known.
    pub dead_part: Option<f64>,
}

/// A line of a spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LineRead {
    /// Its name.
    pub name: String,
    /// Its energy, as given, in keV.
    pub energy: f64,
    /// The counts of the line itself, without the background under it, with their standard error; or why there are
    /// none.
    pub area: Result<Value, NoPeak>,
    /// The counts under the peak that are not its own.
    pub background: Option<Value>,
    /// The bell curve through the peak. `None` where there is no peak or no such curve.
    pub shape: Option<Shape>,
}

/// The bell curve through a peak, on a straight background.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Shape {
    /// Its middle, in keV.
    pub energy: Value,
    /// Its width at half height, in keV.
    pub width: Value,
    /// Its area in counts, which agrees with the net area where the peak is a bell curve.
    pub area: Value,
    /// How often chance alone fits worse.
    pub probability: f64,
}

/// Why a line has no net area.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum NoPeak {
    /// It or the background beside it lies outside of the spectrum.
    Outside,
    /// Another line lies too near for a sum of channels.
    Overlaps {
        /// Its name.
        with: String,
    },
    /// Not more counts than the background makes by chance.
    NotSeen {
        /// A line of this many counts would be seen in 95 % of all cases.
        detectable: f64,
    },
    /// A peak is there, but beside the energy of the line.
    OffPlace {
        /// How far, in keV.
        by: f64,
    },
}

impl fmt::Display for NoPeak {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Outside => write!(f, "not inside the spectrum"),
            Self::Overlaps { with } => write!(f, "no area, overlaps {with}"),
            Self::NotSeen { detectable } => write!(f, "not seen, under {detectable:.0} counts"),
            Self::OffPlace { by } => write!(f, "peak off by {by:.1} keV"),
        }
    }
}

impl std::error::Error for NoPeak {}

/// The channels of a peak and of the background on its two sides.
#[derive(Clone, Copy)]
struct Region {
    /// The first channel of the background under the peak, of the peak, of the background above, and the end.
    cuts: [usize; 4],
}

/// What the sums over a region give.
struct Sums {
    net: f64,
    background: f64,
    background_variance: f64,
    /// The mean of a channel in the background at each side.
    sides: [f64; 2],
}

impl Region {
    fn sums(&self, counts: &[f64]) -> Sums {
        let [a, b, c, d] = self.cuts;
        let sum = |from: usize, to: usize| counts[from..to].iter().sum::<f64>();
        let wide = (c - b) as f64;
        let beside = [(sum(a, b), (b - a) as f64), (sum(c, d), (d - c) as f64)];
        // a straight line through the means of the two sides, which lie as far from the peak
        let background = 0.5 * wide * beside.iter().map(|(s, n)| s / n).sum::<f64>();
        let background_variance =
            0.25 * wide * wide * beside.iter().map(|(s, n)| s / (n * n)).sum::<f64>();
        Sums {
            net: sum(b, c) - background,
            background,
            background_variance,
            sides: beside.map(|(s, n)| s / n),
        }
    }
}

/// A bell curve on a straight background, summed over each channel.
struct Bell<'a> {
    counts: &'a [f64],
    /// The channel of the first count, less the middle of the region.
    from: f64,
}

impl Curve for Bell<'_> {
    fn parameters(&self) -> usize {
        5
    }

    fn rows(&self) -> usize {
        self.counts.len()
    }

    fn measured(&self, row: usize) -> f64 {
        self.counts[row]
    }

    fn at(&self, row: usize, p: &[f64], slopes: &mut [f64]) -> f64 {
        let x = self.from + row as f64;
        let (area, middle, sigma) = (p[0], p[1], p[2]);
        let ends = [x - 0.5, x + 0.5].map(|e| (e - middle) / sigma);
        let part = ends.map(|z| 0.5 * erf(z * std::f64::consts::FRAC_1_SQRT_2));
        let high = ends.map(|z| exp(-0.5 * z * z) / (2.0 * std::f64::consts::PI).sqrt());
        slopes[0] = part[1] - part[0];
        slopes[1] = area * (high[0] - high[1]) / sigma;
        slopes[2] = area * (high[0] * ends[0] - high[1] * ends[1]) / sigma;
        slopes[3] = 1.0;
        slopes[4] = x;
        area * slopes[0] + p[3] + p[4] * x
    }

    fn variance(&self, _row: usize, value: f64) -> f64 {
        value
    }
}

impl Gamma {
    /// The spectrum of `counts`, one for each channel from 0, on `energy`, of a detector with `resolution`.
    pub fn new(counts: impl Into<Vec<f64>>, energy: EnergyScale, resolution: Resolution) -> Self {
        Self {
            counts: counts.into(),
            energy,
            resolution,
            lines: Vec::new(),
            times: None,
            scale: CountScale::Root,
            shown: None,
        }
    }

    /// With lines to look for.
    #[must_use]
    pub fn lines(mut self, lines: impl IntoIterator<Item = GammaLine>) -> Self {
        self.lines = lines.into_iter().collect();
        self
    }

    /// With the seconds that the detector listened, `live`, of the seconds of the clock, `real`.
    #[must_use]
    pub fn times(mut self, live: f64, real: f64) -> Self {
        self.times = Some([live, real]);
        self
    }

    /// With the counts on `scale`.
    #[must_use]
    pub fn scale(mut self, scale: CountScale) -> Self {
        self.scale = scale;
        self
    }

    /// Showing only the energies of `span`, in keV. What is read stays the same.
    #[must_use]
    pub fn shown(mut self, span: Span) -> Self {
        self.shown = Some(span);
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("count of channel", &self.counts, is_count)?;
        check_values("offset", &[self.energy.offset], f64::is_finite)?;
        check_values("gain", &[self.energy.gain], is_positive)?;
        check_values(
            "resolution",
            &[self.resolution.width, self.resolution.at],
            is_positive,
        )?;
        let is_noise = |v: f64| v >= 0.0 && v <= self.resolution.width;
        check_values("noise", &[self.resolution.noise], is_noise)?;
        if !self.lines.is_empty() {
            let energies: Vec<f64> = self.lines.iter().map(|l| l.energy).collect();
            check_values("energy of line", &energies, is_positive)?;
        }
        if let Some([live, real]) = self.times {
            check_length("times", 2, &[live, real])?;
            check_values("time", &[live, real], is_positive)?;
            check_values("live time", &[live], |live| live <= real)?;
        }
        Ok(())
    }

    /// The width of a peak at `energy`, in channels.
    fn width(&self, energy: f64) -> f64 {
        self.resolution.width_at(energy) / self.energy.gain
    }

    fn region(&self, energy: f64) -> Option<Region> {
        let (at, width) = (self.energy.channel(energy), self.width(energy));
        let beside = (BESIDE * width).round().max(2.0);
        let from = (at - (REACH * width).max(1.0)).round();
        let to = (at + (REACH * width).max(1.0)).round() + 1.0;
        let is_in = from - beside >= 0.0 && to + beside <= self.counts.len() as f64;
        is_in.then(|| Region {
            cuts: [from - beside, from, to, to + beside].map(|c| c as usize),
        })
    }

    fn read(&self, at: usize) -> (LineRead, Option<Region>) {
        let line = &self.lines[at];
        let empty = |why| LineRead {
            name: line.name.clone(),
            energy: line.energy,
            area: Err(why),
            background: None,
            shape: None,
        };
        let Some(region) = self.region(line.energy) else {
            return (empty(NoPeak::Outside), None);
        };
        // its region and background must be free of the peak of any other line
        let near = 2.0 * REACH + BESIDE;
        let other = self.lines.iter().enumerate().find(|(n, other)| {
            let wide = self.resolution.width_at(line.energy.max(other.energy));
            *n != at && (other.energy - line.energy).abs() < near * wide
        });
        if let Some((_, other)) = other {
            let with = other.name.clone();
            return (empty(NoPeak::Overlaps { with }), None);
        }
        let sums = region.sums(&self.counts);
        // Currie: the most that chance makes of the background alone, and what lies above that in 95 % of all cases
        let chance = ONE_SIDED * (sums.background + sums.background_variance).sqrt();
        if sums.net <= chance {
            let detectable = ONE_SIDED * ONE_SIDED + 2.0 * chance;
            return (empty(NoPeak::NotSeen { detectable }), None);
        }
        let shape = self.shape(&region, &sums, line.energy);
        if let Some(shape) = &shape {
            let by = shape.energy.value - line.energy;
            let is_sure = by.abs() > 3.0 * shape.energy.error.unwrap_or(0.0);
            if is_sure && by.abs() > OFF_MAX * self.resolution.width_at(line.energy) {
                return (empty(NoPeak::OffPlace { by }), None);
            }
        }
        let variance = sums.net + sums.background + sums.background_variance;
        let read = LineRead {
            area: Ok(Value::new(sums.net, variance.sqrt())),
            background: Some(Value::new(sums.background, sums.background_variance.sqrt())),
            shape,
            ..empty(NoPeak::Outside)
        };
        (read, Some(region))
    }

    /// The bell curve through the region of a peak; `None` where it comes to no rest or is none of this detector.
    fn shape(&self, region: &Region, sums: &Sums, energy: f64) -> Option<Shape> {
        let [from, .., to] = region.cuts;
        let middle = self.energy.channel(energy);
        let bell = Bell {
            counts: &self.counts[from..to],
            from: from as f64 - middle,
        };
        let sigma = SIGMA * self.width(energy);
        let level = 0.5 * (sums.sides[0] + sums.sides[1]);
        let start = [sums.net, 0.0, sigma, level.max(0.1), 0.0];
        let solved = solve(&bell, &start).ok()?;
        let (wide, gain) = (solved.p[2].abs() / sigma, self.energy.gain);
        let is_peak = (0.3..3.0).contains(&wide)
            && solved.p[0] > 2.0 * solved.error(0)
            && solved.p[1].abs() < (to - from) as f64 / 2.0;
        is_peak.then(|| Shape {
            energy: Value::new(energy + gain * solved.p[1], gain * solved.error(1)),
            width: Value::new(
                gain * solved.p[2].abs() / SIGMA,
                gain * solved.error(2) / SIGMA,
            ),
            area: Value::new(solved.p[0], solved.error(0)),
            probability: chi_square_above(solved.chi_square, solved.freedom.max(1)),
        })
    }

    /// The chart and what was read from it.
    ///
    /// The counts are steps as wide as their channel. The net area of each line is filled down to its background, which
    /// is a straight line between the channels beside the peak.
    pub fn draw(&self) -> Result<(Chart, GammaRead), InputError> {
        self.check()?;
        let (steps, tops) = self.steps(0, self.counts.len());
        let mut layers = Vec::new();
        let (mut lines, mut names) = (Vec::new(), Vec::new());
        for at in 0..self.lines.len() {
            let (read, region) = self.read(at);
            if let Some(region) = region {
                layers.push(self.filled(&region, &read)?);
            }
            names.extend(self.name(&read));
            lines.push(read);
        }
        layers.push(Layer::new(
            "counts",
            Mark::Line(Series::new(steps, tops)?),
            Look::series(0).width(1.0).unnamed(),
        ));
        let (told, seen): (Vec<_>, Vec<_>) =
            names.into_iter().partition(|(_, is_trouble)| *is_trouble);
        for (list, role) in [(seen, Role::Outline), (told, Role::Warning)] {
            if !list.is_empty() {
                let list = list.into_iter().map(|(name, _)| name).collect();
                layers.push(Layer::new("", Mark::Names(list), Look::role(role)));
            }
        }
        let channel = Relation::Linear {
            factor: 1.0 / self.energy.gain,
            plus: -self.energy.offset / self.energy.gain,
        };
        let mut energy = Axis::new("Energy", "keV").second(Second::new("Channel", "", channel));
        if let Some(span) = self.shown {
            energy = energy.over(span);
        }
        let counts = Axis::new("Counts per channel", "").scale(self.scale.scale());
        let read = GammaRead {
            lines,
            total: self.counts.iter().sum(),
            dead_part: self.times.map(|[live, real]| 1.0 - live / real),
        };
        Ok((
            Chart::new([Pane::new(Xy::new(energy, counts), layers)]).notes(read.notes()),
            read,
        ))
    }

    /// The outline of the channels from `from` to `to`: two points each, at its edges.
    fn steps(&self, from: usize, to: usize) -> (Vec<f64>, Vec<f64>) {
        let edges = |c: usize| [c as f64 - 0.5, c as f64 + 0.5].map(|e| self.energy.energy(e));
        let x = (from..to).flat_map(edges).collect();
        let y = (from..to).flat_map(|c| [self.counts[c]; 2]).collect();
        (x, y)
    }

    /// The net area of a peak.
    fn filled(&self, region: &Region, read: &LineRead) -> Result<Layer, InputError> {
        let [a, b, c, d] = region.cuts;
        let [low, high] = region.sums(&self.counts).sides;
        let (x, y) = self.steps(b, c);
        // the means of the sides lie in their middles
        let ends =
            [(a + b) as f64 / 2.0 - 0.5, (c + d) as f64 / 2.0 - 0.5].map(|e| self.energy.energy(e));
        let base = |x: f64| low + (high - low) * (x - ends[0]) / (ends[1] - ends[0]);
        let under: Vec<f64> = x.iter().map(|x| base(*x)).collect();
        let over = y
            .iter()
            .zip(&under)
            .map(|(y, b)| y.max(*b))
            .collect::<Vec<_>>();
        let band = Mark::Band(Band::new(x, under, over)?);
        let name = format!("net area of {}", read.name);
        Ok(Layer::new(name, band, Look::series(1).unnamed()))
    }

    /// The name of a line at its peak, and whether it tells why there is no area.
    fn name(&self, read: &LineRead) -> Option<(Name, bool)> {
        let at = self.energy.channel(read.energy).round();
        if !(0.0..self.counts.len() as f64).contains(&at) {
            return None;
        }
        let (at, reach) = (at as usize, self.width(read.energy).round() as usize);
        let near = &self.counts[at.saturating_sub(reach)..(at + reach + 1).min(self.counts.len())];
        let top = near.iter().copied().fold(1.0, f64::max);
        let text = match &read.area {
            Ok(_) => format!("{} {:.1} keV", read.name, read.energy),
            Err(why) => format!("{}: {why}", read.name),
        };
        Some((Name::new([read.energy, top], text), read.area.is_err()))
    }
}

impl GammaRead {
    /// What was read and what was taken for granted, a line each.
    pub fn notes(&self) -> Vec<String> {
        let (kev, none) = (Unit::new("keV"), Unit::none());
        let of = |line: &LineRead| {
            let head = format!("{} {:.1} keV", line.name, line.energy);
            let area = match (&line.area, &line.background) {
                (Err(why), _) => return format!("{head}: {why}"),
                (Ok(area), Some(background)) => format!(
                    "{} counts over a background of {}",
                    area.text(&none),
                    background.text(&none)
                ),
                (Ok(area), None) => format!("{} counts", area.text(&none)),
            };
            let shape = line.shape.as_ref().map_or_else(
                || "no bell curve fits".to_owned(),
                |shape| {
                    let poor = if shape.probability < POOR {
                        ", not quite a bell curve"
                    } else {
                        ""
                    };
                    format!(
                        "at {}, {} wide at half height{poor}",
                        shape.energy.text(&kev),
                        shape.width.text(&kev)
                    )
                },
            );
            format!("{head}: {area}; {shape}")
        };
        let mut out: Vec<String> = self.lines.iter().map(of).collect();
        if let Some(dead) = self.dead_part {
            out.push(format!(
                "the detector was dead for {:.2} % of the time",
                100.0 * dead
            ));
        }
        out
    }
}
