//! The S-parameters of a network over frequency, whatever parameters its file has.

use std::fmt;

use super::Complex;
use super::complex::divide;
use super::touchstone::{Mode, NoiseRow, Parameter, Touchstone};
use super::twoport::{Noise, TwoPort};

/// Why there are no S-parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum NetworkError {
    /// The matrices, the ports and the frequencies differ in count.
    Lengths,
    /// The frequencies do not rise, or a value is not finite, or a resistance is not above 0.
    Value {
        /// Which frequency, counted from 0.
        row: usize,
    },
    /// At this frequency the network has no S-parameters: its matrix has no inverse.
    NoInverse {
        /// Which frequency, counted from 0.
        row: usize,
    },
    /// Common and differential modes are read as S-parameters only.
    Modes,
}

impl fmt::Display for NetworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lengths => write!(f, "the matrices do not fit the ports and frequencies"),
            Self::Value { row } => write!(f, "frequency {row} is out of order or has no number"),
            Self::NoInverse { row } => write!(f, "frequency {row} has no S-parameters"),
            Self::Modes => write!(f, "common and differential modes only as S-parameters"),
        }
    }
}

impl std::error::Error for NetworkError {}

/// S-parameters over frequency, referred to a resistance for each port.
#[derive(Clone, Debug, PartialEq)]
pub struct Network {
    modes: Vec<Mode>,
    reference: Vec<f64>,
    frequency: Vec<f64>,
    values: Vec<Complex>,
    noise: Vec<NoiseRow>,
}

impl Network {
    /// Of a reference resistance in ohms for each port, rising frequencies in hertz, and one matrix after the other,
    /// each row by row.
    pub fn new(
        reference: Vec<f64>,
        frequency: Vec<f64>,
        values: Vec<Complex>,
    ) -> Result<Self, NetworkError> {
        let modes = (1..=reference.len()).map(Mode::Single).collect();
        let network = Self {
            modes,
            reference,
            frequency,
            values,
            noise: Vec::new(),
        };
        network.check()?;
        Ok(network)
    }

    fn check(&self) -> Result<(), NetworkError> {
        let n = self.reference.len();
        let is_whole = n > 0 && !self.frequency.is_empty();
        let count = n
            .checked_mul(n)
            .and_then(|p| p.checked_mul(self.frequency.len()));
        if !is_whole || count != Some(self.values.len()) {
            return Err(NetworkError::Lengths);
        }
        if !self.reference.iter().all(|r| *r > 0.0 && r.is_finite()) {
            return Err(NetworkError::Value { row: 0 });
        }
        let mut before = f64::NEG_INFINITY;
        for (row, (frequency, matrix)) in self
            .frequency
            .iter()
            .zip(self.values.chunks(n * n))
            .enumerate()
        {
            let is_above = frequency.is_finite() && *frequency > before;
            if !is_above || !matrix.iter().all(|v| v.is_finite()) {
                return Err(NetworkError::Value { row });
            }
            before = *frequency;
        }
        Ok(())
    }

    /// The network of a file. Impedances, admittances and hybrid parameters are turned into S-parameters.
    pub fn from_file(file: &Touchstone) -> Result<Self, NetworkError> {
        let n = file.ports();
        let is_mixed = file.modes.iter().any(|m| !matches!(m, Mode::Single(_)));
        if is_mixed && file.parameter != Parameter::S {
            return Err(NetworkError::Modes);
        }
        let port = |p: usize| {
            file.reference
                .get(p - 1)
                .copied()
                .ok_or(NetworkError::Lengths)
        };
        // a common mode has the two ports beside each other, a differential one behind each other
        let reference = file.modes.iter().map(|mode| match *mode {
            Mode::Single(p) => port(p),
            Mode::Common(p, _) => Ok(port(p)? / 2.0),
            Mode::Differential(p, _) => Ok(port(p)? * 2.0),
        });
        let mut network = Self {
            modes: file.modes.clone(),
            reference: reference.collect::<Result<_, _>>()?,
            frequency: file.frequency.clone(),
            values: file.values.clone(),
            noise: Vec::new(),
        };
        network.check()?;
        // a [Reference] keyword does not touch the noise parameters, which stay with the option line
        let source = network.reference[0];
        let noise = file.noise.iter().map(|row| NoiseRow {
            frequency: row.frequency,
            noise: row.noise.referred_to(source),
        });
        network.noise = noise.collect();
        if file.parameter != Parameter::S {
            let roots: Vec<f64> = network.reference.iter().map(|r| r.sqrt()).collect();
            for (row, matrix) in network.values.chunks_mut(n * n).enumerate() {
                scattering(file.parameter, matrix, &roots)
                    .ok_or(NetworkError::NoInverse { row })?;
            }
        }
        Ok(network)
    }

    /// How many ports it has.
    pub fn ports(&self) -> usize {
        self.reference.len()
    }

    /// The frequencies in hertz.
    pub fn frequency(&self) -> &[f64] {
        &self.frequency
    }

    /// The reference resistance of `port`, counted from 1, in ohms.
    pub fn reference(&self, port: usize) -> Option<f64> {
        self.reference.get(port.checked_sub(1)?).copied()
    }

    /// The noise parameters by frequency; empty without any.
    pub fn noise(&self) -> &[NoiseRow] {
        &self.noise
    }

    /// What goes from port `from` to port `to`, counted from 1, at each frequency.
    pub fn curve(&self, to: usize, from: usize) -> Option<Vec<Complex>> {
        let n = self.ports();
        let is_there = (1..=n).contains(&to) && (1..=n).contains(&from);
        is_there.then(|| {
            let matrices = self.values.chunks_exact(n * n);
            matrices.map(|m| m[(to - 1) * n + from - 1]).collect()
        })
    }

    /// The name of what goes from port `from` to port `to`: `S21`, `S12,3` from port 10 on, `SD1,2 C1,2` for modes.
    pub fn name(&self, to: usize, from: usize) -> Option<String> {
        let mode = |port: usize| self.modes.get(port.checked_sub(1)?);
        let text = |mode: &Mode| match mode {
            Mode::Single(p) => p.to_string(),
            Mode::Common(a, b) => format!("C{a},{b}"),
            Mode::Differential(a, b) => format!("D{a},{b}"),
        };
        let (a, b) = (mode(to)?, mode(from)?);
        let is_short = |m: &Mode| matches!(m, Mode::Single(p) if *p < 10);
        let between = match (a, b) {
            _ if is_short(a) && is_short(b) => "",
            (Mode::Single(_), Mode::Single(_)) => ",",
            _ => " ",
        };
        Some(format!("S{}{between}{}", text(a), text(b)))
    }

    /// The 2-port network at `row`, counted from 0; `None` past the end and for any other count of ports.
    pub fn two_port(&self, row: usize) -> Option<TwoPort> {
        if self.ports() != 2 {
            return None;
        }
        let [s11, s12, s21, s22] = *self.values.as_chunks::<4>().0.get(row)?;
        Some(TwoPort { s11, s12, s21, s22 })
    }

    /// The noise parameters at `frequency`, on a straight line between two that the file has; `None` outside of them.
    pub fn noise_at(&self, frequency: f64) -> Option<Noise> {
        let at = self.noise.partition_point(|n| n.frequency < frequency);
        let high = self.noise.get(at)?;
        if high.frequency == frequency {
            return Some(high.noise);
        }
        let low = self.noise.get(at.checked_sub(1)?)?;
        let share = (frequency - low.frequency) / (high.frequency - low.frequency);
        let between = |a: f64, b: f64| a + (b - a) * share;
        let (a, b) = (&low.noise, &high.noise);
        Some(Noise::new(
            between(a.minimum, b.minimum),
            a.optimum.toward(b.optimum, share),
            between(a.resistance, b.resistance),
            a.reference,
        ))
    }
}

/// Turns a matrix into S-parameters, `roots` being those of the reference resistances; `None` without an inverse.
fn scattering(parameter: Parameter, m: &mut [Complex], roots: &[f64]) -> Option<()> {
    let n = roots.len();
    // in parts of the references
    for (at, value) in m.iter_mut().enumerate() {
        let (i, j) = (roots[at / n], roots[at % n]);
        // the hybrid ones turn the roles of a port's current and voltage about
        let by = match (parameter, at / n, at % n) {
            (Parameter::S, ..) => return None,
            (Parameter::Z, ..) => 1.0 / (i * j),
            (Parameter::Y, ..) => i * j,
            (Parameter::H, 0, 0) | (Parameter::G, 1, 1) => 1.0 / (i * i),
            (Parameter::H, 1, 1) | (Parameter::G, 0, 0) => i * i,
            (Parameter::H, 0, _) | (Parameter::G, 1, _) => j / i,
            (Parameter::H, ..) | (Parameter::G, ..) => i / j,
        };
        *value = value.times(by);
    }
    // (m − 1)·(m + 1)⁻¹, of the sign that the parameter has on its rows
    let mut under = m.to_vec();
    let mut over = m.to_vec();
    for k in 0..n {
        under[k * n + k] = under[k * n + k] + Complex::ONE;
        over[k * n + k] = over[k * n + k] - Complex::ONE;
    }
    let mut out = divide(over, under, n)?;
    let is_admittance = |row: usize| match parameter {
        Parameter::Y => true,
        Parameter::H => row == 1,
        Parameter::G => row == 0,
        Parameter::S | Parameter::Z => false,
    };
    // a wave that leaves is v − i, and i − v on a row of currents
    for (at, value) in out.iter_mut().enumerate() {
        let is_turned = is_admittance(at / n);
        *value = if is_turned { -*value } else { *value };
    }
    m.copy_from_slice(&out);
    // where there is no inverse, rounding can leave a very large value: 180 dB is no network
    const LARGEST: f64 = 1e9;
    m.iter().all(|v| v.abs() < LARGEST).then_some(())
}
