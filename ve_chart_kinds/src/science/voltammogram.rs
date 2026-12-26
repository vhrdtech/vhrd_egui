//! A cyclic voltammogram: current over potential, with the way of the sweep, both peaks and what lies between them.

use std::fmt;

use ve_chart::{Axis, Chart, Column, Dash, Layer, Look, Mark, Name, Pane, Role, Series, Unit, Xy};

use super::fit::told;
use super::input::{InputError, check_length, check_values, is_positive};
use super::least::{PARAMETERS_MAX, linear};
use super::peaks::{find, noise};
use super::stats::rough;

/// A sweep turns where the potential goes back by this part of its range.
const TURN: f64 = 0.02;
/// A peak stands out by this part of the current of its sweep, or more.
const PART: f64 = 0.05;
/// A peak stands out by this many times the noise, or more.
const OVER_NOISE: f64 = 8.0;
/// How far before its peak a sweep has no current from it, in volts times the number of electrons.
const BEFORE: f64 = 0.2;
/// The shortest stretch that tells a base line, in volts.
const BASE_MIN: f64 = 0.04;
/// The part of that stretch, at the start of the sweep, where the current still settles.
const SETTLING: f64 = 0.15;
/// The separation of the peaks of a fast exchange of one electron, in units of RT/F.
const FAST: f64 = 2.218;
/// RT/F over T, in volts per kelvin.
const PER_KELVIN: f64 = 8.617_333_262e-5;

/// A cyclic voltammogram to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Voltammogram {
    /// The potential of the working electrode in volts, in the order of the sweep.
    pub potential: Vec<f64>,
    /// The current in amperes, above 0 where the sample is oxidized.
    pub current: Vec<f64>,
    /// How fast the potential changes, in volts per second.
    pub rate: f64,
    /// What the potential is measured against, such as `Ag/AgCl`.
    pub reference: String,
    /// How many electrons a molecule gives or takes.
    pub electrons: u8,
    /// The temperature in kelvin.
    pub temperature: f64,
    /// Which cycle is read, counted from 0. The others are drawn quiet.
    pub cycle: usize,
    /// Which way the axes run.
    pub convention: Convention,
}

/// Which way the axes of a voltammogram run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Convention {
    /// After the IUPAC: the potential rises to the right, oxidation points up.
    #[default]
    Iupac,
    /// The older one of the United States: the potential falls to the right, reduction points up.
    Us,
}

/// What was read from a cyclic voltammogram.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VoltammogramRead {
    /// How many times the potential went one way.
    pub sweeps: usize,
    /// The peak of the first sweep of the cycle, or why there is none.
    pub forward: Result<Wave, NoWave>,
    /// The peak of the sweep back.
    pub back: Result<Wave, NoWave>,
    /// How high the forward peak is over its base line in amperes, above 0 for a reduction too, or why nobody knows.
    pub height: Result<f64, NoWave>,
    /// From peak to peak in volts, where both are there.
    pub separation: Option<f64>,
    /// Half way between the peaks in volts, where both are there.
    pub half_wave: Option<f64>,
    /// The peak back over the forward one, after Nicholson: 1 where nothing of the product is lost.
    pub ratio: Option<f64>,
    /// The separation of a fast exchange of these electrons at this temperature, in volts.
    pub fast: f64,
    /// The sweep rate in volts per second.
    pub rate: f64,
    /// Whether the first sweep went up.
    pub is_up: bool,
}

/// A peak of a sweep.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Wave {
    /// Its potential in volts.
    pub potential: f64,
    /// Its current in amperes, from 0.
    pub current: f64,
}

/// Why something of a voltammogram cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoWave {
    /// The potential does not go there and back in this cycle.
    NoSweep,
    /// No peak stands out.
    NoPeak,
    /// The sweep begins too near to its peak to tell the current without it.
    NoBase,
}

impl fmt::Display for NoWave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSweep => write!(f, "no such sweep"),
            Self::NoPeak => write!(f, "no peak stands out"),
            Self::NoBase => write!(f, "no peak current, the sweep starts too near to the peak"),
        }
    }
}

impl std::error::Error for NoWave {}

/// A sweep, turned so that potential and current rise along it.
struct Sweep {
    /// 1 for up, −1 for down.
    sign: f64,
    x: Vec<f64>,
    y: Vec<f64>,
}

impl Voltammogram {
    /// The `current` in amperes at `potential` in volts, swept with `rate` in volts per second. The potential is against
    /// `reference`.
    pub fn new(
        potential: impl Into<Vec<f64>>,
        current: impl Into<Vec<f64>>,
        rate: f64,
        reference: impl Into<String>,
    ) -> Self {
        Self {
            potential: potential.into(),
            current: current.into(),
            rate,
            reference: reference.into(),
            electrons: 1,
            temperature: 298.15,
            cycle: 0,
            convention: Convention::Iupac,
        }
    }

    /// With `electrons` for each molecule.
    #[must_use]
    pub fn electrons(mut self, electrons: u8) -> Self {
        self.electrons = electrons;
        self
    }

    /// At `temperature` in kelvin.
    #[must_use]
    pub fn temperature(mut self, temperature: f64) -> Self {
        self.temperature = temperature;
        self
    }

    /// Reading `cycle`, counted from 0.
    #[must_use]
    pub fn cycle(mut self, cycle: usize) -> Self {
        self.cycle = cycle;
        self
    }

    /// With the axes after `convention`.
    #[must_use]
    pub fn convention(mut self, convention: Convention) -> Self {
        self.convention = convention;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("potential", &self.potential, f64::is_finite)?;
        check_length("current", self.potential.len(), &self.current)?;
        check_values("current", &self.current, f64::is_finite)?;
        check_values("sweep rate", &[self.rate], is_positive)?;
        check_values("temperature", &[self.temperature], is_positive)?;
        check_values("electrons", &[f64::from(self.electrons)], is_positive)?;
        Ok(())
    }

    /// The rows at which the potential turns, with the first and the last.
    fn turns(&self) -> Vec<usize> {
        let (low, high) = super::groups::ends(self.potential.iter().copied());
        let back = TURN * (high - low);
        let mut out = vec![0];
        // the furthest row of this sweep, and its way once it is known
        let (mut far, mut way) = (0, 0.0);
        for (row, v) in self.potential.iter().enumerate() {
            let gone = v - self.potential[far];
            if way == 0.0 {
                if gone.abs() > back {
                    (far, way) = (row, gone.signum());
                }
            } else if gone * way >= 0.0 {
                far = row;
            } else if gone.abs() > back {
                out.push(far);
                (far, way) = (row, -way);
            }
        }
        // what is left after the last turn is a sweep of its own
        out.push(self.potential.len() - 1);
        out
    }

    fn sweep(&self, turns: &[usize], n: usize) -> Option<Sweep> {
        let (from, to) = (*turns.get(n)?, *turns.get(n + 1)?);
        let sign = (self.potential[to] - self.potential[from]).signum();
        let (mut x, mut y) = (Vec::new(), Vec::new());
        for row in from..=to {
            let v = sign * self.potential[row];
            // a staircase stands still between its steps; its last value counts
            if x.last().is_some_and(|last| v <= *last) {
                continue;
            }
            x.push(v);
            y.push(sign * self.current[row]);
        }
        (x.len() > 3).then_some(Sweep { sign, x, y })
    }

    /// The base line of the forward peak: its value at 0 and its slope, for the turned sweep.
    fn base(&self, sweep: &Sweep, peak: f64) -> Result<[f64; 2], NoWave> {
        let from = sweep.x[0];
        let to = peak - BEFORE / f64::from(self.electrons);
        if to - from < BASE_MIN {
            return Err(NoWave::NoBase);
        }
        let start = from + SETTLING * (to - from);
        let rows = (0..sweep.x.len()).filter(|r| sweep.x[*r] >= start && sweep.x[*r] <= to);
        let rows = rows.map(|r| {
            let mut row = [0.0; PARAMETERS_MAX];
            row[..2].copy_from_slice(&[1.0, sweep.x[r]]);
            (row, sweep.y[r])
        });
        let ([a, b, ..], _) = linear(2, rows).ok_or(NoWave::NoBase)?;
        Ok([a, b])
    }

    /// The chart and what was read from it.
    ///
    /// The cycle that is read is drawn in full with arrows along its way, the others quiet. A dashed line is the base of
    /// the forward peak, an upright one its height.
    pub fn draw(&self) -> Result<(Chart, VoltammogramRead), InputError> {
        self.check()?;
        let turns = self.turns();
        let pair = [0, 1].map(|k| self.sweep(&turns, self.cycle.saturating_mul(2) + k));
        let [forward, back] = [&pair[0], &pair[1]].map(|sweep| match sweep {
            None => Err(NoWave::NoSweep),
            Some(sweep) => sweep.peak(),
        });
        let mut layers = self.curves(&turns)?;
        let mut height = Err(NoWave::NoPeak);
        let mut ratio = None;
        if let (Some(sweep), Ok(wave)) = (&pair[0], &forward) {
            let at = sweep.sign * wave.potential;
            let base = self.base(sweep, at);
            height = base.map(|[a, b]| sweep.sign * wave.current - a - b * at);
            if let Ok([a, b]) = base {
                let place = |x: f64| [sweep.sign * x, sweep.sign * (a + b * x)];
                let line = [place(sweep.x[0]), place(at)];
                let look = Look::role(Role::Outline).width(1.0).unnamed();
                let base = Mark::Line(series(&line)?);
                layers.push(Layer::new("base line", base, look.dash(Dash::Dashed)));
                let up = Mark::Line(series(&[line[1], [wave.potential, wave.current]])?);
                layers.push(Layer::new("peak current", up, look));
            }
            if let (Ok(height), Ok(back), Some(sweep)) = (height, &back, &pair[1]) {
                // Nicholson 1966: from currents over 0, with the one at the turn
                let turn = sweep.y[0].abs();
                let parts = [sweep.sign * back.current, 0.485 * turn];
                ratio = (height > 0.0).then(|| (parts[0] + parts[1]) / height + 0.086);
            }
        }
        let both = forward.ok().zip(back.ok());
        let read = VoltammogramRead {
            sweeps: turns.len() - 1,
            forward,
            back,
            height,
            separation: both.map(|(a, b)| (a.potential - b.potential).abs()),
            half_wave: both.map(|(a, b)| 0.5 * (a.potential + b.potential)),
            ratio,
            fast: FAST * PER_KELVIN * self.temperature / f64::from(self.electrons),
            rate: self.rate,
            is_up: pair[0].as_ref().is_some_and(|s| s.sign > 0.0),
        };
        layers.extend(self.names(&read, &turns));
        let title = format!("Potential against {}", self.reference);
        let [mut x, mut y] = [Axis::new(title, "V"), Axis::new("Current", "A")];
        if self.convention == Convention::Us {
            (x, y) = (x.reversed(), y.reversed());
        }
        let chart = Chart::new([Pane::new(Xy::new(x, y), layers)]).notes(read.notes());
        Ok((chart, read))
    }

    /// The curve of the cycle that is read with its arrows, before it the others.
    fn curves(&self, turns: &[usize]) -> Result<Vec<Layer>, InputError> {
        let points = |from: usize, to: usize| -> Vec<[f64; 2]> {
            (from..=to)
                .map(|r| [self.potential[r], self.current[r]])
                .collect()
        };
        let last = turns.len() - 1;
        let from = self.cycle.saturating_mul(2).min(last);
        let to = (from + 2).min(last);
        let mut out = Vec::new();
        for [a, b] in [[0, from], [to, last]] {
            if a < b {
                let line = Mark::Line(series(&points(turns[a], turns[b]))?);
                let look = Look::role(Role::Quiet).width(1.0).unnamed();
                out.push(Layer::new("other cycles", line, look));
            }
        }
        if from == to {
            return Ok(out);
        }
        let line = Mark::Line(series(&points(turns[from], turns[to]))?);
        out.push(Layer::new("cycle", line, Look::series(0).unnamed()));
        let arrow = |n: usize| {
            let (a, b) = (turns[n], turns[n + 1]);
            self.straightest(a, b)
        };
        let arrows = Mark::Arrows((from..to).map(arrow).collect());
        out.push(Layer::new("way", arrows, Look::series(0).unnamed()));
        Ok(out)
    }

    /// The ends of a short piece between two rows where the curve is straightest, so that an arrow there lies on it.
    fn straightest(&self, a: usize, b: usize) -> [[f64; 2]; 2] {
        const PIECES: usize = 16;
        let at = |k: usize| {
            let row = a + (b - a) * k / (2 * PIECES);
            [self.potential[row], self.current[row]]
        };
        let bend = |k: usize| {
            let [p, q, r] = [k, k + 1, k + 2].map(|k| at(k)[1]);
            (p - 2.0 * q + r).abs()
        };
        // not at the ends, where the sweeps meet
        let best = (4..2 * PIECES - 5).min_by(|k, l| bend(*k).total_cmp(&bend(*l)));
        let k = best.unwrap_or(4);
        [at(k), at(k + 2)]
    }

    /// The names of the peaks, and why one is not there.
    fn names(&self, read: &VoltammogramRead, turns: &[usize]) -> Vec<Layer> {
        let volt = Unit::new("V");
        let seen = [&read.forward, &read.back].into_iter().flatten();
        let short = |v: f64| volt.text((v * 1e3).round() / 1e3);
        let names: Vec<_> = seen
            .map(|w| Name::new([w.potential, w.current], short(w.potential)))
            .collect();
        let mut out = Vec::new();
        if !names.is_empty() {
            out.push(Layer::new(
                "",
                Mark::Names(names),
                Look::role(Role::Outline),
            ));
        }
        let why = [read.forward.err(), read.back.err(), read.height.err()];
        if let Some(why) = why.into_iter().flatten().next() {
            let turn = turns.get(self.cycle.saturating_mul(2) + 1);
            let row = turn.copied().unwrap_or(0);
            let at = read
                .forward
                .map_or([self.potential[row], self.current[row]], |w| {
                    [w.potential, w.current]
                });
            out.push(told(at, &why));
        }
        out
    }
}

impl Sweep {
    fn peak(&self) -> Result<Wave, NoWave> {
        let (low, high) = super::groups::ends(self.y.iter().copied());
        let least = (PART * (high - low)).max(OVER_NOISE * noise(&self.y));
        let found = find(&self.x, &self.y, least);
        let most = found
            .iter()
            .max_by(|a, b| a.prominence.total_cmp(&b.prominence));
        let peak = most.ok_or(NoWave::NoPeak)?;
        Ok(Wave {
            potential: self.sign * peak.at,
            current: self.sign * peak.height,
        })
    }
}

fn series(points: &[[f64; 2]]) -> Result<Series, InputError> {
    let column = |i: usize| points.iter().map(|p| p[i]).collect::<Column>();
    Ok(Series::new(column(0), column(1))?)
}

impl VoltammogramRead {
    /// What was read and what was taken for granted, a line each.
    pub fn notes(&self) -> Vec<String> {
        let (volt, ampere) = (Unit::new("V"), Unit::new("A"));
        let way = if self.is_up { "to higher" } else { "to lower" };
        let mut out = vec![format!(
            "{}, first {way} potential, {} sweeps",
            Unit::new("V/s").text(self.rate),
            self.sweeps
        )];
        for (name, wave) in [("forward", &self.forward), ("back", &self.back)] {
            out.push(match wave {
                Ok(w) => format!(
                    "{name}: peak at {}, {} from 0",
                    volt.text(rough(w.potential * 1e3) / 1e3),
                    ampere.text(rough(w.current))
                ),
                Err(why) => format!("{name}: {why}"),
            });
        }
        match self.height {
            Ok(height) => out.push(format!(
                "forward peak current {} over the base line, which goes on straight from the start of the sweep",
                ampere.text(rough(height.abs()))
            )),
            Err(why) if self.forward.is_ok() => out.push(why.to_string()),
            Err(_) => {}
        }
        if let Some((apart, half)) = self.separation.zip(self.half_wave) {
            out.push(format!(
                "half-wave potential {}, peaks {:.0} mV apart; a fast exchange gives {:.0} mV",
                volt.text((half * 1e4).round() / 1e4),
                1e3 * apart,
                1e3 * self.fast
            ));
        }
        if let Some(ratio) = self.ratio {
            out.push(format!(
                "peak currents back over forward {ratio:.2}, after Nicholson; 1 where nothing of the product is lost"
            ));
        }
        out
    }
}
