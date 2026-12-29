//! The impedance of an electrochemical cell: the plot of Nyquist with both axes at one scale, that of Bode under it,
//! and a circuit fitted to both.

use std::fmt;

use libm::{atan2, exp, hypot, log, pow};
use ve_chart::{
    Axis, AxisOf, Chart, Column, Layer, Look, Mark, Name, Pane, Role, Scale, Series, Span, Symbol,
    Unit, Xy,
};

use super::dual::{Complex, Dual};
use super::fit::{Parameter, told};
use super::input::{InputError, check_length, check_values, is_positive};
use super::least::{Curve, Solved, Unsolved, solve};
use crate::value::Value;

/// Points of the fitted curve for each decade of the frequency.
const CURVE_POINTS: f64 = 24.0;
const TURN: f64 = 2.0 * std::f64::consts::PI;

/// The impedance of a cell to draw.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CellImpedance {
    /// The frequencies in hertz, in any order.
    pub frequency: Vec<f64>,
    /// The impedance at each in ohms: its real and its imaginary part. That of a capacitor is below 0.
    pub impedance: Vec<[f64; 2]>,
    /// The circuit to fit.
    pub circuit: Option<Circuit>,
    /// The frequencies in hertz that take part in the fit; the others are drawn, but quiet.
    pub over: Option<Span>,
}

/// A circuit that stands for a cell. `R0` is the electrolyte.
///
/// A spread capacitor, `Q`, has the admittance `Q·(jω)^α`; with α = 1 it is a capacitor. `W` is diffusion from afar with
/// the impedance `σ·(1 − j)/√ω`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Circuit {
    /// `R0 + (R1 || C1)`: one arc.
    Arc,
    /// `R0 + (R1 || Q1)`: one flat arc.
    FlatArc,
    /// `R0 + ((R1 + W) || C1)`: an arc and diffusion, after Randles.
    Diffusion,
    /// `R0 + ((R1 + W) || Q1)`: a flat arc and diffusion.
    FlatDiffusion,
    /// `R0 + (R1 || C1) + (R2 || C2)`: two arcs, the fast one first.
    TwoArcs,
    /// `R0 + (R1 || Q1) + (R2 || Q2)`: two flat arcs, the fast one first.
    TwoFlatArcs,
}

/// What was read from the impedance of a cell.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CellRead {
    /// The fitted circuit; `None` where none was asked for.
    pub fitted: Option<Result<CircuitRead, NoCircuit>>,
    /// The least and the largest frequency in hertz.
    pub frequencies: [f64; 2],
    /// How many points took part in the fit.
    pub used: usize,
    /// How many did not.
    pub left_out: usize,
}

/// A fitted circuit.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CircuitRead {
    /// The circuit.
    pub circuit: Circuit,
    /// Its parts with their standard errors.
    pub parts: Vec<Parameter>,
    /// The capacitor that each spread one acts as beside its resistor, in farads, after Hsu and Mansfeld.
    pub capacitance: Vec<f64>,
    /// The standard deviation of the points about the circuit, as a part of the size of the impedance.
    pub scatter: f64,
    solved: Solved,
}

/// Why no circuit was fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoCircuit {
    /// Fewer points than the circuit needs.
    TooFew {
        /// How many there are.
        have: usize,
        /// How many it needs.
        need: usize,
    },
    /// The steps to the closest circuit came to no rest.
    NoRest,
    /// The points say nothing about this part.
    Undetermined {
        /// Its name.
        part: &'static str,
    },
}

impl fmt::Display for NoCircuit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFew { have, need } => {
                write!(f, "no circuit: too few points, {have} of {need}")
            }
            Self::NoRest => write!(f, "no circuit: this one does not come close to the points"),
            Self::Undetermined { part } => write!(f, "no circuit: the points do not tell {part}"),
        }
    }
}

impl std::error::Error for NoCircuit {}

impl fmt::Display for Circuit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Arc => "R0 + (R1 || C1)",
            Self::FlatArc => "R0 + (R1 || Q1)",
            Self::Diffusion => "R0 + ((R1 + W) || C1)",
            Self::FlatDiffusion => "R0 + ((R1 + W) || Q1)",
            Self::TwoArcs => "R0 + (R1 || C1) + (R2 || C2)",
            Self::TwoFlatArcs => "R0 + (R1 || Q1) + (R2 || Q2)",
        })
    }
}

impl Circuit {
    fn is_flat(self) -> bool {
        matches!(
            self,
            Self::FlatArc | Self::FlatDiffusion | Self::TwoFlatArcs
        )
    }

    fn has_diffusion(self) -> bool {
        matches!(self, Self::Diffusion | Self::FlatDiffusion)
    }

    fn arcs(self) -> usize {
        match self {
            Self::TwoArcs | Self::TwoFlatArcs => 2,
            _ => 1,
        }
    }

    /// How many parameters an arc has.
    fn wide(self) -> usize {
        if self.is_flat() { 3 } else { 2 }
    }

    /// The name and the unit of each part, in the order of the parameters.
    fn parts(self) -> &'static [(&'static str, &'static str)] {
        const R0: (&str, &str) = ("R0", "Ω");
        const R1: (&str, &str) = ("R1", "Ω");
        const R2: (&str, &str) = ("R2", "Ω");
        const Q1: (&str, &str) = ("Q1", "S·s^α");
        const Q2: (&str, &str) = ("Q2", "S·s^α");
        const S: (&str, &str) = ("σ", "Ω/√s");
        match self {
            Self::Arc => &[R0, R1, ("C1", "F")],
            Self::FlatArc => &[R0, R1, Q1, ("α1", "")],
            Self::Diffusion => &[R0, R1, ("C1", "F"), S],
            Self::FlatDiffusion => &[R0, R1, Q1, ("α1", ""), S],
            Self::TwoArcs => &[R0, R1, ("C1", "F"), R2, ("C2", "F")],
            Self::TwoFlatArcs => &[R0, R1, Q1, ("α1", ""), R2, Q2, ("α2", "")],
        }
    }

    /// The impedance at `omega`. Resistors, capacitors and the diffusion are given by their logarithms.
    fn at(self, omega: f64, p: &[f64]) -> Dual {
        let mut all = Dual::above_0(0, p[0]);
        let wide = self.wide();
        for arc in 0..self.arcs() {
            let first = 1 + arc * wide;
            let mut through = Dual::above_0(first, p[first]);
            if self.has_diffusion() {
                let k = 1 + wide;
                // σ(1 − j)/√ω is σ·√2 over √(jω)
                let sigma = Dual::above_0(k, p[k] + 0.5 * std::f64::consts::LN_2);
                through = through.plus(sigma.times(Dual::power(None, omega, -0.5)));
            }
            let (alpha, exponent) = if self.is_flat() {
                (Some(first + 2), p[first + 2])
            } else {
                (None, 1.0)
            };
            let beside = Dual::above_0(first + 1, p[first + 1]);
            let beside = beside.times(Dual::power(alpha, omega, exponent));
            all = all.plus(through.inverse().plus(beside).inverse());
        }
        all
    }

    /// Where to start: `ohms` of the electrolyte and of all arcs, with the tops of the arcs at `tops` in radians a second,
    /// and the diffusion.
    fn start(self, [first, all]: [f64; 2], tops: &[f64], sigma: f64) -> Vec<f64> {
        let mut out = vec![log(first)];
        let ohms = all / self.arcs() as f64;
        for top in &tops[..self.arcs()] {
            let alpha = 0.9;
            out.push(log(ohms));
            if self.is_flat() {
                out.extend([-log(ohms * pow(*top, alpha)), alpha]);
            } else {
                out.push(-log(ohms * top));
            }
        }
        if self.has_diffusion() {
            out.push(log(sigma));
        }
        out
    }
}

/// Measured impedances to fit: the real parts, then the imaginary ones.
struct Points<'a> {
    circuit: Circuit,
    omega: &'a [f64],
    impedance: &'a [Complex],
}

impl Curve for Points<'_> {
    fn parameters(&self) -> usize {
        self.circuit.parts().len()
    }

    fn rows(&self) -> usize {
        2 * self.omega.len()
    }

    fn measured(&self, row: usize) -> f64 {
        self.impedance[row / 2][row % 2]
    }

    fn at(&self, row: usize, p: &[f64], slopes: &mut [f64]) -> f64 {
        let at = self.circuit.at(self.omega[row / 2], p);
        for (to, slope) in slopes.iter_mut().zip(at.slopes) {
            *to = slope[row % 2];
        }
        at.value[row % 2]
    }

    /// Instruments are off by a part of the impedance.
    fn variance(&self, row: usize, _value: f64) -> f64 {
        let [a, b] = self.impedance[row / 2];
        a * a + b * b
    }
}

impl CellImpedance {
    /// The `impedance` in ohms, real and imaginary part, at each `frequency` in hertz.
    pub fn new(frequency: impl Into<Vec<f64>>, impedance: impl Into<Vec<[f64; 2]>>) -> Self {
        Self {
            frequency: frequency.into(),
            impedance: impedance.into(),
            circuit: None,
            over: None,
        }
    }

    /// With `circuit` fitted.
    #[must_use]
    pub fn circuit(mut self, circuit: Circuit) -> Self {
        self.circuit = Some(circuit);
        self
    }

    /// Fitted only over the frequencies of `span`, in hertz.
    #[must_use]
    pub fn over(mut self, span: Span) -> Self {
        self.over = Some(span);
        self
    }

    fn check(&self) -> Result<(), InputError> {
        check_values("frequency", &self.frequency, is_positive)?;
        for (k, what) in ["real part", "imaginary part"].into_iter().enumerate() {
            let part: Vec<f64> = self.impedance.iter().map(|z| z[k]).collect();
            check_length(what, self.frequency.len(), &part)?;
            check_values(what, &part, f64::is_finite)?;
        }
        let sizes: Vec<f64> = self.impedance.iter().map(|z| hypot(z[0], z[1])).collect();
        check_values("size of impedance", &sizes, is_positive)
    }

    fn fit(
        circuit: Circuit,
        omega: &[f64],
        impedance: &[Complex],
    ) -> Result<CircuitRead, NoCircuit> {
        let points = Points {
            circuit,
            omega,
            impedance,
        };
        let names = circuit.parts();
        // one point more than parameters, so that the scatter tells the errors
        let need = names.len() / 2 + 1;
        if omega.len() < need {
            return Err(NoCircuit::TooFew {
                have: omega.len(),
                need,
            });
        }
        let mut why = NoCircuit::NoRest;
        let mut best: Option<Solved> = None;
        for start in starts(circuit, omega, impedance) {
            match solve(&points, &start) {
                Ok(solved) => {
                    if best
                        .as_ref()
                        .is_none_or(|b| solved.chi_square < b.chi_square)
                    {
                        best = Some(solved);
                    }
                }
                Err(Unsolved::Undetermined(k)) => {
                    why = NoCircuit::Undetermined { part: names[k].0 }
                }
                Err(_) => {}
            }
        }
        let mut best = best.ok_or(why)?;
        if circuit.arcs() == 2 && slowness(circuit, &best.p, 0) > slowness(circuit, &best.p, 1) {
            let (from, wide) = (1, circuit.wide());
            let mut start = best.p.clone();
            start[from..].rotate_left(wide);
            best = solve(&points, &start).map_err(|_| NoCircuit::NoRest)?;
        }
        let solved = best.by_scatter().ok_or(NoCircuit::NoRest)?;
        // the errors of logarithms: over 1, the part may as well be 0
        if let Some(k) = (0..names.len()).find(|k| solved.error(*k) > 1.0) {
            return Err(NoCircuit::Undetermined { part: names[k].0 });
        }
        Ok(CircuitRead::new(circuit, solved))
    }

    /// The chart and what was read from it.
    ///
    /// Above, the imaginary part is drawn downside up over the real one, both at one scale, so that an arc is round;
    /// whole decades of the frequency are written at their points. Below are size and phase over the frequency.
    pub fn draw(&self) -> Result<(Chart, CellRead), InputError> {
        self.check()?;
        let mut rows: Vec<usize> = (0..self.frequency.len()).collect();
        rows.sort_by(|a, b| self.frequency[*a].total_cmp(&self.frequency[*b]));
        let frequencies = [rows[0], rows[rows.len() - 1]].map(|r| self.frequency[r]);
        let is_in = |row: &usize| self.over.is_none_or(|o| o.holds(self.frequency[*row]));
        let (used, out): (Vec<usize>, Vec<usize>) = rows.into_iter().partition(is_in);
        let omega: Vec<f64> = used.iter().map(|r| TURN * self.frequency[*r]).collect();
        let impedance: Vec<Complex> = used.iter().map(|r| self.impedance[*r]).collect();
        let fitted = self
            .circuit
            .map(|circuit| Self::fit(circuit, &omega, &impedance));
        let mut layers = [const { Vec::new() }; 3];
        let mut add = |points: Vec<(f64, Complex)>, name: &str, look: Look, is_line: bool| {
            for (to, series) in layers.iter_mut().zip(views(&points)?) {
                let mark = if is_line {
                    Mark::Line(series)
                } else {
                    Mark::Points(series)
                };
                to.push(Layer::new(name, mark, look));
            }
            Ok::<_, InputError>(())
        };
        if let Some(Ok(fitted)) = &fitted {
            let name = fitted.circuit.to_string();
            add(fitted.curve(frequencies), &name, Look::series(1), true)?;
        }
        let points = |rows: &[usize]| -> Vec<(f64, Complex)> {
            let point = |r: &usize| (self.frequency[*r], self.impedance[*r]);
            rows.iter().map(point).collect()
        };
        if !out.is_empty() {
            let look = Look::role(Role::Quiet).symbol(Symbol::Ring).unnamed();
            add(points(&out), "left out", look, false)?;
        }
        if !used.is_empty() {
            let look = Look::series(0).size(4.0).unnamed();
            add(points(&used), "measured", look, false)?;
        }
        let [mut nyquist, size, phase] = layers;
        nyquist.extend(self.decades(frequencies));
        if let Some(Err(why)) = &fitted {
            let row = used.first().or(out.first()).copied().unwrap_or(0);
            let [a, b] = self.impedance[row];
            nyquist.push(told([a, -b], why));
        }
        let read = CellRead {
            fitted,
            frequencies,
            used: used.len(),
            left_out: out.len(),
        };
        let chart = Chart::new(panes(nyquist, size, phase)).notes(read.notes());
        Ok((chart, read))
    }

    /// The frequencies at the points nearest to whole decades.
    fn decades(&self, [low, high]: [f64; 2]) -> Option<Layer> {
        let hertz = Unit::new("Hz");
        let decade = |v: f64| libm::log10(v);
        let (from, to) = (decade(low).round() as i32, decade(high).round() as i32);
        let name = |k: i32| {
            let off = |r: &usize| (decade(self.frequency[*r]) - f64::from(k)).abs();
            let row = (0..self.frequency.len()).min_by(|a, b| off(a).total_cmp(&off(b)))?;
            let [a, b] = self.impedance[row];
            let text = hertz.text(super::stats::rough(self.frequency[row]));
            (off(&row) < 0.15).then(|| Name::new([a, -b], text))
        };
        let names: Vec<_> = (from..=to).filter_map(name).collect();
        (!names.is_empty()).then(|| Layer::new("", Mark::Names(names), Look::role(Role::Outline)))
    }
}

/// The three panes: Nyquist, and size and phase over one axis of frequencies.
fn panes(nyquist: Vec<Layer>, size: Vec<Layer>, phase: Vec<Layer>) -> [Pane; 3] {
    let across = Axis::new("Z′", "Ω");
    let up = Axis::new("−Z″", "Ω");
    let frequency = Axis::new("Frequency", "Hz").scale(Scale::Log);
    let ohms = Axis::new("|Z|", "Ω").scale(Scale::Log);
    [
        Pane::new(Xy::new(across, up).square(), nyquist).share(2.0),
        Pane::new(Xy::new(frequency, ohms), size),
        Pane::new(Xy::new(AxisOf::Before, Axis::new("Phase", "°")), phase),
    ]
}

/// The points of the three panes.
fn views(points: &[(f64, Complex)]) -> Result<[Series; 3], InputError> {
    let of = |f: &dyn Fn(&(f64, Complex)) -> f64| points.iter().map(f).collect::<Column>();
    let frequency = of(&|p| p.0);
    Ok([
        Series::new(of(&|p| p.1[0]), of(&|p| -p.1[1]))?,
        Series::new(frequency.clone(), of(&|p| hypot(p.1[0], p.1[1])))?,
        Series::new(frequency, of(&|p| atan2(p.1[1], p.1[0]).to_degrees()))?,
    ])
}

/// How slow arc `n` is: the logarithm of its resistor times its capacitor.
fn slowness(circuit: Circuit, p: &[f64], n: usize) -> f64 {
    let first = 1 + n * circuit.wide();
    let alpha = if circuit.is_flat() { p[first + 2] } else { 1.0 };
    (p[first] + p[first + 1]) / alpha
}

/// Places to start from: tops of the arcs all over the frequencies, much and little diffusion.
fn starts(circuit: Circuit, omega: &[f64], impedance: &[Complex]) -> Vec<Vec<f64>> {
    const TOPS: usize = 7;
    let (low, high) = super::groups::ends(impedance.iter().map(|z| z[0]));
    let size = impedance
        .iter()
        .map(|z| hypot(z[0], z[1]))
        .fold(0.0, f64::max);
    let first = low.max(1e-6 * size);
    let all = (high - low).max(1e-3 * size);
    let (from, to) = (omega[0], omega[omega.len() - 1]);
    let top = |k: usize| from * pow(to / from, (k as f64 + 0.5) / TOPS as f64);
    // at the lowest frequency both parts of the diffusion are σ/√ω
    let slow = (-impedance[0][1]).max(1e-3 * size) * from.sqrt();
    let mut out = Vec::new();
    for a in 0..TOPS {
        match circuit.arcs() {
            2 => out.extend((0..a).map(|b| circuit.start([first, all], &[top(a), top(b)], slow))),
            _ if circuit.has_diffusion() => out
                .extend([1.0, 0.1].map(|part| circuit.start([first, part * all], &[top(a)], slow))),
            _ => out.push(circuit.start([first, all], &[top(a)], slow)),
        }
    }
    out
}

impl CircuitRead {
    fn new(circuit: Circuit, solved: Solved) -> Self {
        let part = |(k, &(name, unit)): (usize, &(&'static str, &'static str))| {
            let (p, error) = (solved.p[k], solved.error(k));
            let value = if name.starts_with('α') {
                Value::new(p, error)
            } else {
                Value::new(exp(p), exp(p) * error)
            };
            Parameter {
                name,
                unit: Unit::new(unit),
                value,
            }
        };
        let flat = if circuit.is_flat() { circuit.arcs() } else { 0 };
        let capacitance = (0..flat).map(|arc| {
            let first = 1 + 3 * arc;
            let [ohms, q, alpha] = [0, 1, 2].map(|k| solved.p[first + k]);
            exp((ohms + q) / alpha - ohms)
        });
        Self {
            circuit,
            parts: circuit.parts().iter().enumerate().map(part).collect(),
            capacitance: capacitance.collect(),
            scatter: (solved.chi_square / solved.freedom as f64).sqrt(),
            solved,
        }
    }

    /// The impedance of the circuit in ohms at `frequency` in hertz: its real and its imaginary part.
    pub fn at(&self, frequency: f64) -> [f64; 2] {
        self.circuit.at(TURN * frequency, &self.solved.p).value
    }

    fn curve(&self, [low, high]: [f64; 2]) -> Vec<(f64, Complex)> {
        let points = (CURVE_POINTS * libm::log10(high / low))
            .ceil()
            .clamp(1.0, 1_000.0);
        (0..=points as usize)
            .map(|k| {
                let frequency = low * pow(high / low, k as f64 / points);
                (frequency, self.at(frequency))
            })
            .collect()
    }
}

impl CellRead {
    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        match &self.fitted {
            None => {}
            Some(Err(why)) => out.push(why.to_string()),
            Some(Ok(read)) => {
                let of = |p: &Parameter| format!("{} = {}", p.name, p.value.text(&p.unit));
                let parts: Vec<_> = read.parts.iter().map(of).collect();
                out.push(format!("{}: {}", read.circuit, parts.join(", ")));
                if !read.capacitance.is_empty() {
                    let farad = Unit::new("F");
                    let of = |c: &f64| farad.text(super::stats::rough(*c));
                    let all: Vec<_> = read.capacitance.iter().map(of).collect();
                    out.push(format!(
                        "each Q acts as a capacitor of {}, after Hsu and Mansfeld",
                        all.join(", ")
                    ));
                }
                out.push(format!(
                    "the points lie {:.2} % of |Z| about the circuit; every part of the fit weighs by |Z|, errors come \
                     from the scatter",
                    100.0 * read.scatter
                ));
            }
        }
        if self.left_out > 0 {
            out.push(format!(
                "{} points used, {} left out",
                self.used, self.left_out
            ));
        }
        out
    }
}
