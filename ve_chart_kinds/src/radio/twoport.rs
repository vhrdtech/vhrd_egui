//! A 2-port network at one frequency: its stability, its gains, its noise, and their circles.
//!
//! The formulas are those of W. H. Froehner, *Quick amplifier design with scattering parameters* (Electronics, 16 Oct
//! 1967, in HP Application Note 95), which also has the examples of the tests. All reflection coefficients of a source
//! belong to the reference resistance of port 1, all of a load to that of port 2.

use std::fmt;

use super::Complex;
use super::complex::{power_level, power_ratio};

/// Which end of a 2-port network a reflection coefficient closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// The source, at port 1.
    Source,
    /// The load, at port 2.
    Load,
}

/// A circle in the plane of reflection coefficients.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GammaCircle {
    /// Its middle.
    pub center: Complex,
    /// Its radius.
    pub radius: f64,
}

/// Which side of a stability circle is unstable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstable {
    /// The inside.
    Inside,
    /// The outside.
    Outside,
}

/// Why there is no circle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum CircleError {
    /// A value it needs is not finite, or cannot be: a standing wave ratio below 1, a noise resistance of 0.
    Value,
    /// No noise parameters are given.
    NoNoise,
    /// The noise figure of a network does not depend on its load.
    NoiseOfLoad,
    /// The noise figure is below the least one, given in decibels.
    BelowMinimum(f64),
    /// The gain is above the highest one, given in decibels.
    AboveMaximum(f64),
    /// No passive end gives this gain.
    NoSuchGain,
    /// The network passes nothing back or nothing on, so its other end does not matter.
    NotCoupled,
    /// The port reflects more than it gets, so its gain has no highest value.
    Reflects,
    /// The circle is so large that it is a straight line.
    Straight,
}

impl fmt::Display for CircleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value => write!(f, "a value it needs is missing or cannot be"),
            Self::NoNoise => write!(f, "no noise parameters are given"),
            Self::NoiseOfLoad => write!(f, "the noise figure does not depend on the load"),
            Self::BelowMinimum(level) => write!(f, "below the least noise figure, {level:.2} dB"),
            Self::AboveMaximum(level) => write!(f, "above the highest gain, {level:.2} dB"),
            Self::NoSuchGain => write!(f, "no passive end gives this gain"),
            Self::NotCoupled => write!(f, "the network does not couple its two ends"),
            Self::Reflects => write!(f, "the port reflects more than it gets"),
            Self::Straight => write!(f, "the circle is a straight line"),
        }
    }
}

impl std::error::Error for CircleError {}

/// The highest gain of a 2-port network, as a ratio of powers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaxGain {
    /// Both ends matched: the network is stable whatever closes it.
    Available(f64),
    /// The network can oscillate: the gain at the edge of stability once it is damped.
    Stable(f64),
}

/// The S-parameters of a 2-port network at one frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoPort {
    /// The reflection of port 1.
    pub s11: Complex,
    /// From port 2 to port 1.
    pub s12: Complex,
    /// From port 1 to port 2: the gain.
    pub s21: Complex,
    /// The reflection of port 2.
    pub s22: Complex,
}

/// What one end of the network sees of the other one.
struct Seen {
    /// `Sii − Δ·Sjj*`, for the end `i`.
    c: Complex,
    /// `|Sii|² − |Δ|²`.
    d: f64,
}

impl TwoPort {
    /// Of the four S-parameters.
    pub fn new(s11: Complex, s12: Complex, s21: Complex, s22: Complex) -> Self {
        Self { s11, s12, s21, s22 }
    }

    /// The determinant Δ.
    pub fn determinant(&self) -> Complex {
        self.s11 * self.s22 - self.s12 * self.s21
    }

    /// Rollett's stability factor K; infinite where one direction passes nothing and nothing can swing.
    pub fn k(&self) -> f64 {
        self.over() / (2.0 * (self.s12 * self.s21).abs())
    }

    /// `1 − |S11|² − |S22|² + |Δ|²`, which is 2K·|S12·S21|.
    fn over(&self) -> f64 {
        1.0 - self.s11.square() - self.s22.square() + self.determinant().square()
    }

    /// The stability factor µ: how far the nearest unstable load is from the middle of the Smith chart.
    ///
    /// Above 1 the network is stable whatever closes it.
    pub fn mu(&self) -> f64 {
        let under =
            (self.s22 - self.determinant() * self.s11.conj()).abs() + (self.s12 * self.s21).abs();
        (1.0 - self.s11.square()) / under
    }

    /// Whether no passive source and load makes it swing.
    pub fn is_stable(&self) -> bool {
        // K alone passes a network that reflects more than it gets
        let is_damped = self.s11.square() < 1.0 && self.s22.square() < 1.0;
        is_damped && self.determinant().square() < 1.0 && self.k() > 1.0
    }

    /// The reflection of port 1 with `load` at port 2.
    pub fn input(&self, load: Complex) -> Complex {
        self.s11 + self.s12 * self.s21 * load / (Complex::ONE - self.s22 * load)
    }

    /// The reflection of port 2 with `source` at port 1.
    pub fn output(&self, source: Complex) -> Complex {
        self.s22 + self.s12 * self.s21 * source / (Complex::ONE - self.s11 * source)
    }

    /// The gain at `gamma` with the other end matched to it: the available gain of a source, the operating gain of a
    /// load. `None` where the network swings.
    pub fn gain(&self, end: End, gamma: Complex) -> Option<f64> {
        let (near, far) = match end {
            End::Source => (self.s11, self.output(gamma)),
            End::Load => (self.s22, self.input(gamma)),
        };
        let under = (Complex::ONE - near * gamma).square() * (1.0 - far.square());
        let gain = self.s21.square() * (1.0 - gamma.square()) / under;
        (gamma.square() <= 1.0 && under > 0.0 && gain.is_finite()).then_some(gain)
    }

    /// The highest gain; `None` for a network that can swing although it passes nothing back.
    pub fn max_gain(&self) -> Option<MaxGain> {
        if self.is_stable() {
            let (over, two) = (self.over(), 2.0 * (self.s12 * self.s21).abs());
            // |S21/S12|·(K − √(K² − 1)), also where S12 is 0
            let under = over + (over * over - two * two).max(0.0).sqrt();
            return Some(MaxGain::Available(2.0 * self.s21.square() / under));
        }
        let gain = self.s21.abs() / self.s12.abs();
        gain.is_finite().then_some(MaxGain::Stable(gain))
    }

    /// The source and the load that match both ports at once; `None` where the network can swing.
    pub fn matched(&self) -> Option<[Complex; 2]> {
        if !self.is_stable() {
            return None;
        }
        let determinant = self.determinant().square();
        let end = |end, near: Complex, far: Complex| {
            let b = 1.0 + near.square() - far.square() - determinant;
            let c = self.seen(end).c;
            let root = (b * b - 4.0 * c.square()).max(0.0).sqrt();
            c.conj().times(2.0 / (b + root))
        };
        let source = end(End::Source, self.s11, self.s22);
        let load = end(End::Load, self.s22, self.s11);
        (source.is_finite() && load.is_finite()).then_some([source, load])
    }

    fn seen(&self, end: End) -> Seen {
        let (near, far) = match end {
            End::Source => (self.s11, self.s22),
            End::Load => (self.s22, self.s11),
        };
        let determinant = self.determinant();
        Seen {
            c: near - determinant * far.conj(),
            d: near.square() - determinant.square(),
        }
    }

    /// The edge of stability among the passive and active ends, and which side of it is unstable.
    pub fn stability_circle(&self, end: End) -> Result<(GammaCircle, Unstable), CircleError> {
        let coupling = (self.s12 * self.s21).abs();
        if coupling == 0.0 {
            return Err(CircleError::NotCoupled);
        }
        let Seen { c, d } = self.seen(end);
        let circle = circle(c.conj().times(1.0 / d), coupling / d.abs())?;
        let unstable = if d > 0.0 {
            Unstable::Inside
        } else {
            Unstable::Outside
        };
        Ok((circle, unstable))
    }

    /// Where the gain is `level` decibels with the other end matched: the available gain in the plane of the source,
    /// the operating gain in that of the load.
    ///
    /// For a network that can swing, a part of the circle may lie where it is not stable.
    pub fn gain_circle(&self, end: End, level: f64) -> Result<GammaCircle, CircleError> {
        if self.is_stable()
            && let Some(MaxGain::Available(most)) = self.max_gain()
        {
            let most = power_level(most);
            // the highest gain itself is a point, also after rounding
            if level > most + 1e-9 {
                return Err(CircleError::AboveMaximum(most));
            }
        }
        let g = power_ratio(level) / self.s21.square();
        let Seen { c, d } = self.seen(end);
        let coupling = (self.s12 * self.s21).square();
        let under = 1.0 + g * d;
        let root = 1.0 - g * self.over() + g * g * coupling;
        if root < -1e-9 {
            return Err(CircleError::NoSuchGain);
        }
        circle(
            c.conj().times(g / under),
            root.max(0.0).sqrt() / under.abs(),
        )
    }

    /// Where the gain that matching one port adds is `level` decibels, for a network that passes nothing back.
    ///
    /// It is an approximation for any other network; [`Self::gain_circle`] is exact.
    pub fn matching_circle(&self, end: End, level: f64) -> Result<GammaCircle, CircleError> {
        let port = match end {
            End::Source => self.s11,
            End::Load => self.s22,
        };
        let left = 1.0 - port.square();
        if left <= 0.0 {
            return Err(CircleError::Reflects);
        }
        let g = power_ratio(level) * left;
        if g > 1.0 + 1e-9 {
            return Err(CircleError::AboveMaximum(-power_level(left)));
        }
        let missing = (1.0 - g).max(0.0);
        let under = 1.0 - missing * port.square();
        circle(port.conj().times(g / under), missing.sqrt() * left / under)
    }
}

/// The noise parameters of a 2-port network at one frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Noise {
    /// The least noise figure, in decibels.
    pub minimum: f64,
    /// The source that gives it.
    pub optimum: Complex,
    /// The equivalent noise resistance, in ohms: how fast the noise rises away from the optimum.
    pub resistance: f64,
    /// The reference resistance of `optimum`, in ohms.
    pub reference: f64,
}

impl Noise {
    /// The least noise figure in decibels, the source that gives it, the noise resistance and the reference resistance
    /// in ohms.
    pub fn new(minimum: f64, optimum: Complex, resistance: f64, reference: f64) -> Self {
        Self {
            minimum,
            optimum,
            resistance,
            reference,
        }
    }

    /// The same noise, with its source referred to another resistance in ohms.
    #[must_use]
    pub fn referred_to(mut self, reference: f64) -> Self {
        if reference != self.reference {
            let shift = (reference - self.reference) / (reference + self.reference);
            let shift = Complex::new(shift, 0.0);
            self.optimum = (self.optimum - shift) / (Complex::ONE - shift * self.optimum);
            self.reference = reference;
        }
        self
    }

    /// The noise figure in decibels with `source` at port 1; `None` for a source that is not passive.
    pub fn figure(&self, source: Complex) -> Option<f64> {
        let away = (source - self.optimum).square();
        let under = (1.0 - source.square()) * (Complex::ONE + self.optimum).square();
        let factor =
            power_ratio(self.minimum) + 4.0 * self.resistance / self.reference * away / under;
        (source.square() < 1.0 && factor.is_finite()).then(|| power_level(factor))
    }

    /// The sources with a noise figure of `level` decibels.
    pub fn circle(&self, level: f64) -> Result<GammaCircle, CircleError> {
        let is_whole = self.minimum >= 0.0 && self.optimum.square() < 1.0;
        if !(is_whole && self.resistance > 0.0 && self.reference > 0.0) {
            return Err(CircleError::Value);
        }
        if level < self.minimum {
            return Err(CircleError::BelowMinimum(self.minimum));
        }
        let over = power_ratio(level) - power_ratio(self.minimum);
        let n = over * (Complex::ONE + self.optimum).square() * self.reference
            / (4.0 * self.resistance);
        circle(
            self.optimum.times(1.0 / (n + 1.0)),
            (n * (n + 1.0 - self.optimum.square())).sqrt() / (n + 1.0),
        )
    }
}

/// The reflection coefficients of a standing wave ratio.
pub fn swr_circle(ratio: f64) -> Result<GammaCircle, CircleError> {
    if !(ratio >= 1.0 && ratio.is_finite()) {
        return Err(CircleError::Value);
    }
    circle(Complex::ZERO, (ratio - 1.0) / (ratio + 1.0))
}

/// The standing wave ratio of a reflection coefficient; `None` where more comes back than goes in.
pub fn swr(gamma: Complex) -> Option<f64> {
    let size = gamma.abs();
    (size < 1.0).then(|| (1.0 + size) / (1.0 - size))
}

/// A circle that a picture can hold.
fn circle(center: Complex, radius: f64) -> Result<GammaCircle, CircleError> {
    /// A larger circle bends by less than a hundredth of a pixel across the chart.
    const RADIUS_MAX: f64 = 1e6;
    if radius.is_nan() || center.re.is_nan() || center.im.is_nan() {
        return Err(CircleError::Value);
    }
    if radius > RADIUS_MAX {
        return Err(CircleError::Straight);
    }
    Ok(GammaCircle { center, radius })
}
