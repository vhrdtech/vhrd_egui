//! A spectrum against its mask: the margin, and every part over the limit.

use std::fmt;

use ve_chart::{
    Axis, Band, Chart, Column, Dash, DataError, DecibelOf, Layer, Look, Mark, Name, Pane, Role,
    Scale, Series, Symbol, Unit, Xy,
};

use super::plane::is_rising;

/// What the levels of a mask count from.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Level {
    /// The unit of the spectrum itself: dBm for dBm.
    Absolute,
    /// The highest level of the spectrum where the mask covers it.
    ///
    /// Where the limit is that level itself nothing can be over it, so the least margin is looked for elsewhere.
    Highest,
    /// This level of the spectrum.
    Of(f64),
}

/// A spectrum and its mask. Levels are decibels, and straight lines go from point to point of both.
///
/// The bandwidth that a rule measures with is part of the spectrum given: it is not corrected here.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectralMask {
    /// The frequencies of the spectrum in hertz, rising.
    pub frequency: Vec<f64>,
    /// The level at each; one that is not finite counts as not measured.
    pub level: Vec<f64>,
    /// The unit of the levels, such as `dBm`.
    pub unit: String,
    /// The mask from its lowest frequency to its highest: hertz from `center`, and the highest level allowed. The same
    /// frequency twice is a step.
    pub mask: Vec<[f64; 2]>,
    /// Where the frequencies of the mask count from, in hertz.
    pub center: f64,
    /// Where the levels of the mask count from.
    pub reference: Level,
}

impl SpectralMask {
    /// `level` in `unit` at each `frequency` in hertz, against a `mask` in the same units.
    pub fn new(
        frequency: Vec<f64>,
        level: Vec<f64>,
        unit: impl Into<String>,
        mask: Vec<[f64; 2]>,
    ) -> Self {
        Self {
            frequency,
            level,
            unit: unit.into(),
            mask,
            center: 0.0,
            reference: Level::Absolute,
        }
    }

    /// With a mask about `center` in hertz.
    #[must_use]
    pub fn about(mut self, center: f64) -> Self {
        self.center = center;
        self
    }

    /// With a mask whose levels count from `reference`.
    #[must_use]
    pub fn from_level(mut self, reference: Level) -> Self {
        self.reference = reference;
        self
    }

    /// With a mask given for the frequencies above its center, the same below it.
    #[must_use]
    pub fn mirrored(mut self) -> Self {
        let below = self.mask.iter().rev().map(|[f, limit]| [-f, *limit]);
        let mut all: Vec<[f64; 2]> = below.collect();
        // a point at the center itself is there once
        let is_middle = |p: &[f64; 2]| p[0] == 0.0;
        let skip = usize::from(self.mask.first().is_some_and(is_middle));
        all.extend(&self.mask[skip..]);
        self.mask = all;
        self
    }
}

/// The place with the least margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worst {
    /// In hertz.
    pub frequency: f64,
    /// The level of the spectrum.
    pub level: f64,
    /// The highest level allowed.
    pub limit: f64,
    /// How far the level is under the limit, in decibels; below 0 over it.
    pub margin: f64,
}

/// A part of the spectrum over its limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Over {
    /// From where to where, in hertz.
    pub span: [f64; 2],
    /// The place in it with the least margin.
    pub worst: Worst,
}

/// Whether a spectrum keeps to its mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// All of the mask was measured, and nothing is over it.
    Passes,
    /// Something is over it.
    Fails,
    /// Nothing is over it, but the spectrum does not reach over all of the mask or has gaps.
    NotAllMeasured,
}

/// What a spectrum against its mask tells.
#[derive(Clone, Debug, PartialEq)]
pub struct MaskReading {
    /// Whether it keeps to the mask.
    pub verdict: Verdict,
    /// The place with the least margin.
    pub worst: Worst,
    /// Every part over the limit, by frequency.
    pub over: Vec<Over>,
    /// The level that the mask counts from.
    pub reference: f64,
}

/// Why there is no margin.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum MaskError {
    /// The frequencies do not rise, are fewer than two, or are not as many as the levels.
    Spectrum,
    /// The mask has fewer than two points, goes back, or has a value that is not finite.
    Mask,
    /// The spectrum and the mask have no frequency together.
    Apart,
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for MaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spectrum => write!(f, "the spectrum has no rising frequency for each level"),
            Self::Mask => write!(f, "the mask needs two points or more, by rising frequency"),
            Self::Apart => write!(f, "the spectrum has no level where the mask is"),
            Self::Data(_) => write!(f, "the points cannot be drawn"),
        }
    }
}

impl std::error::Error for MaskError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for MaskError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

/// A place where the spectrum or the mask bends, or the two cross.
#[derive(Clone, Copy, Debug)]
struct Knot {
    frequency: f64,
    /// NaN where nothing was measured.
    level: f64,
    limit: f64,
}

impl Knot {
    fn margin(&self) -> f64 {
        self.limit - self.level
    }

    fn worst(&self) -> Worst {
        Worst {
            frequency: self.frequency,
            level: self.level,
            limit: self.limit,
            margin: self.margin(),
        }
    }
}

/// The value at `x` of a line from `a` to `b`.
fn on_line(a: [f64; 2], b: [f64; 2], x: f64) -> f64 {
    if x == a[0] {
        a[1]
    } else if x == b[0] {
        b[1]
    } else {
        a[1] + (b[1] - a[1]) * ((x - a[0]) / (b[0] - a[0]))
    }
}

impl SpectralMask {
    /// The spectrum with its mask, the parts over it marked, and the margin.
    pub fn draw(&self) -> Result<(Chart, MaskReading), MaskError> {
        let (mask, reference) = self.placed()?;
        let knots = self.knots(&mask);
        let trivial = match self.reference {
            Level::Highest => reference,
            Level::Absolute | Level::Of(_) => f64::INFINITY,
        };
        let reading = read(&knots, reference, trivial)?;
        let chart = self.chart(&mask, &knots, &reading)?;
        Ok((chart, reading))
    }

    /// The mask in the units of the spectrum, and the level it counts from.
    fn placed(&self) -> Result<(Vec<[f64; 2]>, f64), MaskError> {
        let is_spectrum = self.frequency.len() == self.level.len() && self.frequency.len() > 1;
        if !is_spectrum || !is_rising(&self.frequency) {
            return Err(MaskError::Spectrum);
        }
        let places = self.mask.iter().map(|[f, limit]| [f + self.center, *limit]);
        let mut mask: Vec<[f64; 2]> = places.collect();
        let is_finite = mask.iter().flatten().all(|v| v.is_finite());
        let is_ordered = mask.windows(2).all(|w| w[0][0] <= w[1][0]);
        let ends = (mask.first().map(|p| p[0]), mask.last().map(|p| p[0]));
        let (Some(low), Some(high)) = ends else {
            return Err(MaskError::Mask);
        };
        if !is_finite || !is_ordered || low >= high {
            return Err(MaskError::Mask);
        }
        let reference = match self.reference {
            Level::Absolute => 0.0,
            Level::Of(level) => level,
            Level::Highest => {
                let all = self.frequency.iter().zip(&self.level);
                let inside = all.filter(|(f, l)| (low..=high).contains(*f) && l.is_finite());
                inside.fold(f64::NEG_INFINITY, |most, (_, l)| most.max(*l))
            }
        };
        if !reference.is_finite() {
            return Err(MaskError::Apart);
        }
        mask.iter_mut().for_each(|p| p[1] += reference);
        Ok((mask, reference))
    }

    /// Every bend of the two lines and every crossing, by frequency. At a step of the mask both limits are there.
    fn knots(&self, mask: &[[f64; 2]]) -> Vec<Knot> {
        let mut knots: Vec<Knot> = Vec::new();
        let mut row = 0;
        let mut add = |knot: Knot| {
            if let Some(last) = knots.last() {
                let (a, b) = (last.margin(), knot.margin());
                if a * b < 0.0 && last.frequency < knot.frequency {
                    let share = a / (a - b);
                    let limit = last.limit + (knot.limit - last.limit) * share;
                    knots.push(Knot {
                        frequency: last.frequency + (knot.frequency - last.frequency) * share,
                        level: limit,
                        limit,
                    });
                }
            }
            knots.push(knot);
        };
        for (at, side) in mask.windows(2).enumerate() {
            let [from, to] = [side[0], side[1]];
            if from[0] == to[0] {
                continue;
            }
            // the start, where the side before did not end at the same limit
            let is_new = at == 0 || mask[at - 1][0] == from[0];
            if is_new {
                add(self.knot(from[0], from[1]));
            }
            while self.frequency.get(row).is_some_and(|f| *f <= from[0]) {
                row += 1;
            }
            while let Some(f) = self.frequency.get(row).filter(|f| **f < to[0]) {
                add(self.knot(*f, on_line(from, to, *f)));
                row += 1;
            }
            add(self.knot(to[0], to[1]));
        }
        knots
    }

    /// The spectrum at a point of the mask.
    fn knot(&self, frequency: f64, limit: f64) -> Knot {
        let high = self.frequency.partition_point(|f| *f < frequency);
        let at = |row: usize| Some([*self.frequency.get(row)?, self.level[row]]);
        let before = high.checked_sub(1).and_then(at);
        let level = match (before, at(high)) {
            (_, Some([f, level])) if f == frequency => level,
            (Some(a), Some(b)) => on_line(a, b, frequency),
            _ => f64::NAN,
        };
        Knot {
            frequency,
            level: if level.is_finite() { level } else { f64::NAN },
            limit,
        }
    }

    fn chart(
        &self,
        mask: &[[f64; 2]],
        knots: &[Knot],
        reading: &MaskReading,
    ) -> Result<Chart, DataError> {
        let frequency: Column = self.frequency.clone().into();
        let level: Column = self.level.clone().into();
        let limits = Series::new(
            mask.iter().map(|p| p[0]).collect::<Column>(),
            mask.iter().map(|p| p[1]).collect::<Column>(),
        )?;
        let mut layers = vec![
            Layer::new(
                "spectrum",
                Mark::Line(Series::new(frequency, level)?),
                Look::series(0).unnamed(),
            ),
            Layer::new(
                "mask",
                Mark::Line(limits),
                Look::role(Role::Outline).dash(Dash::Dashed),
            ),
        ];
        if !reading.over.is_empty() {
            let band = |of: fn(&Knot) -> f64| {
                let over = |k: &Knot| if k.margin() <= 0.0 { of(k) } else { f64::NAN };
                knots.iter().map(over).collect::<Column>()
            };
            let x = knots.iter().map(|k| k.frequency).collect::<Column>();
            let band = Band::new(x, band(|k| k.limit), band(|k| k.level))?;
            layers.push(Layer::new(
                "over the mask",
                Mark::Band(band),
                Look::role(Role::Fault).unnamed(),
            ));
        }
        let worst = reading.worst;
        let role = if worst.margin < 0.0 {
            Role::Fault
        } else {
            Role::Outline
        };
        let text = Unit::new("dB").text((worst.margin * 100.0).round() / 100.0);
        let at = [worst.frequency, worst.level];
        let point = Series::new(vec![at[0]], vec![at[1]])?;
        layers.push(Layer::new(
            "least margin",
            Mark::Points(point),
            Look::role(role).symbol(Symbol::Ring).size(7.0).unnamed(),
        ));
        let name = Name::new(at, format!("margin {text}"));
        layers.push(Layer::new("", Mark::Names(vec![name]), Look::role(role)));
        let y = Axis::new("Level", self.unit.as_str()).scale(Scale::Decibel(DecibelOf::Level));
        let plane = Xy::new(Axis::new("Frequency", "Hz"), y);
        Ok(Chart::new([Pane::new(plane, layers)]))
    }
}

/// `trivial` is the limit from which on nothing can be over the mask.
fn read(knots: &[Knot], reference: f64, trivial: f64) -> Result<MaskReading, MaskError> {
    let measured = || knots.iter().filter(|k| k.level.is_finite());
    let least = |a: &&Knot, b: &&Knot| a.margin().total_cmp(&b.margin());
    let worst = measured()
        .filter(|k| k.limit < trivial)
        .min_by(least)
        .or_else(|| measured().min_by(least))
        .ok_or(MaskError::Apart)?
        .worst();
    let mut over: Vec<Over> = Vec::new();
    let mut open: Option<Over> = None;
    for knot in knots {
        // a crossing has a margin of 0: it starts and ends a part, but is none
        if knot.margin() < 0.0 {
            let part = open.get_or_insert(Over {
                span: [knot.frequency; 2],
                worst: knot.worst(),
            });
            part.span[1] = knot.frequency;
            if knot.margin() < part.worst.margin {
                part.worst = knot.worst();
            }
        } else if let Some(mut part) = open.take() {
            if knot.margin() == 0.0 {
                part.span[1] = knot.frequency;
            }
            over.push(part);
        }
    }
    over.extend(open);
    // where a part starts, the crossing before it
    for part in &mut over {
        let first = knots.partition_point(|k| k.frequency < part.span[0]);
        let before = first.checked_sub(1).map(|k| knots[k]);
        if let Some(knot) = before.filter(|k| k.margin() == 0.0) {
            part.span[0] = knot.frequency;
        }
    }
    let is_whole = knots.iter().all(|k| k.level.is_finite());
    let verdict = match (over.is_empty(), is_whole) {
        (false, _) => Verdict::Fails,
        (true, true) => Verdict::Passes,
        (true, false) => Verdict::NotAllMeasured,
    };
    Ok(MaskReading {
        verdict,
        worst,
        over,
        reference,
    })
}
