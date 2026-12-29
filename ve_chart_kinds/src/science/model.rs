//! The curves that a fit can take, each a sum of shapes with a factor.

use libm::{exp, log, pow};
use ve_chart::Unit;

use super::least::PARAMETERS_MAX;

/// The highest power of [`Model::Polynomial`].
pub const POWER_MAX: u8 = 5;
/// `4 ln 2`: a bell curve is half as high at half its width.
const HALF: f64 = 4.0 * std::f64::consts::LN_2;
/// The most rows from which a start is guessed.
const START_ROWS_MAX: usize = 4_096;

/// A curve with parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Model {
    /// `a + b·x`.
    Line,
    /// `c₀ + c₁·x + c₂·x² + …` up to this power, 1 to [`POWER_MAX`].
    Polynomial(u8),
    /// `a·e^(−k·x)`, growing where k is under 0; with a `base` it is `+ c`.
    Decay {
        /// Whether it ends at a value other than 0.
        base: bool,
    },
    /// `a·(1 − e^(−k·x))`: a rise to a plateau.
    Saturation,
    /// `a·x^b`, for x above 0.
    Power,
    /// A bell curve of height `a` at `m`, `w` wide at half its height; with a `base` it is `+ c`.
    Gaussian {
        /// Whether it stands on a value other than 0.
        base: bool,
    },
    /// A resonance of height `a` at `m`, `w` wide at half its height; with a `base` it is `+ c`.
    Lorentzian {
        /// Whether it stands on a value other than 0.
        base: bool,
    },
}

/// What the parameters are measured in.
#[derive(Clone, Copy)]
enum Of {
    /// y over x to this power.
    Y(u8),
    X,
    PerX,
    Nothing,
}

const POWERS: [&str; 6] = ["", "", "²", "³", "⁴", "⁵"];
const FACTORS: [&str; 6] = ["c₀", "c₁", "c₂", "c₃", "c₄", "c₅"];

impl Model {
    /// The curve as it is written.
    pub fn equation(self) -> String {
        let with = |text: &str, base: bool| format!("y = {text}{}", if base { " + c" } else { "" });
        match self {
            Self::Line => "y = a + b·x".into(),
            Self::Polynomial(_) => {
                let terms = (0..self.factors()).map(|k| match k {
                    0 => FACTORS[0].to_owned(),
                    k => format!("{}·x{}", FACTORS[k], POWERS[k]),
                });
                format!("y = {}", terms.collect::<Vec<_>>().join(" + "))
            }
            Self::Decay { base } => with("a·exp(−k·x)", base),
            Self::Saturation => "y = a·(1 − exp(−k·x))".into(),
            Self::Power => "y = a·x^b".into(),
            Self::Gaussian { base } => with("a·exp(−4 ln2·(x − m)²/w²)", base),
            Self::Lorentzian { base } => with("a/(1 + 4·(x − m)²/w²)", base),
        }
    }

    /// How many shapes it is a sum of.
    pub(crate) fn factors(self) -> usize {
        match self {
            Self::Line => 2,
            Self::Polynomial(power) => usize::from(power.clamp(1, POWER_MAX)) + 1,
            Self::Decay { base } | Self::Gaussian { base } | Self::Lorentzian { base } => {
                1 + usize::from(base)
            }
            Self::Saturation | Self::Power => 1,
        }
    }

    /// How many parameters the shapes themselves have.
    fn bends(self) -> usize {
        match self {
            Self::Line | Self::Polynomial(_) => 0,
            Self::Decay { .. } | Self::Saturation | Self::Power => 1,
            Self::Gaussian { .. } | Self::Lorentzian { .. } => 2,
        }
    }

    /// How many parameters it has: the factors, then those of the shapes.
    pub(crate) fn parameters(self) -> usize {
        self.factors() + self.bends()
    }

    /// The name of parameter `k` and its unit.
    pub(crate) fn parameter(self, k: usize, x: &Unit, y: &Unit) -> (&'static str, Unit) {
        let factors = self.factors();
        let (name, of) = match (self, k) {
            (Self::Line, 0) => ("a", Of::Y(0)),
            (Self::Line, _) => ("b", Of::Y(1)),
            (Self::Polynomial(_), k) => (FACTORS[k.min(5)], Of::Y(k as u8)),
            (_, 0) => ("a", Of::Y(0)),
            (_, 1) if factors == 2 => ("c", Of::Y(0)),
            (Self::Decay { .. } | Self::Saturation, _) => ("k", Of::PerX),
            (Self::Power, _) => ("b", Of::Nothing),
            (_, k) if k == factors => ("m", Of::X),
            _ => ("w", Of::X),
        };
        (name, unit_of(of, x, y))
    }

    /// The value at `x` for `p`, and into `slopes` its change with each parameter.
    pub(crate) fn at(self, x: f64, p: &[f64], slopes: &mut [f64]) -> f64 {
        let (factors, bends) = p.split_at(self.factors());
        let mut turned = [0.0; 2];
        self.shapes(x, bends, slopes, &mut turned);
        let value = factors.iter().zip(&*slopes).map(|(f, s)| f * s).sum();
        // only the first shape bends
        for (slope, turned) in slopes[factors.len()..].iter_mut().zip(turned) {
            *slope = factors[0] * turned;
        }
        value
    }

    /// The shapes at `x` into `out`, and the change of the first with each of `bends` into `turned`.
    fn shapes(self, x: f64, bends: &[f64], out: &mut [f64], turned: &mut [f64; 2]) {
        out[..self.factors()].fill(1.0);
        match self {
            Self::Line | Self::Polynomial(_) => {
                for k in 1..self.factors() {
                    out[k] = out[k - 1] * x;
                }
            }
            Self::Decay { .. } => {
                out[0] = exp(-bends[0] * x);
                turned[0] = -x * out[0];
            }
            Self::Saturation => {
                out[0] = -libm::expm1(-bends[0] * x);
                turned[0] = x * exp(-bends[0] * x);
            }
            Self::Power => {
                out[0] = pow(x, bends[0]);
                turned[0] = out[0] * log(x);
            }
            Self::Gaussian { .. } => {
                let off = (x - bends[0]) / bends[1];
                out[0] = exp(-HALF * off * off);
                let by = 2.0 * HALF * off / bends[1] * out[0];
                *turned = [by, by * off];
            }
            Self::Lorentzian { .. } => {
                let off = (x - bends[0]) / bends[1];
                out[0] = 1.0 / (1.0 + 4.0 * off * off);
                let by = 8.0 * off / bends[1] * out[0] * out[0];
                *turned = [by, by * off];
            }
        }
    }

    /// Parameters near the best ones: of many bends, those whose factors, which follow by themselves, leave least over.
    /// `None` where none has a finite value.
    pub(crate) fn start(self, points: &[[f64; 2]]) -> Option<Vec<f64>> {
        let every = points.len().div_ceil(START_ROWS_MAX).max(1);
        let n = self.factors();
        let mut best: Option<(f64, Vec<f64>)> = None;
        for bends in self.bends_to_try(points) {
            let rows = points.iter().step_by(every).map(|[x, y]| {
                let (mut shapes, mut turned) = ([0.0; PARAMETERS_MAX], [0.0; 2]);
                self.shapes(*x, &bends, &mut shapes, &mut turned);
                (shapes, *y)
            });
            let Some((factors, left)) = super::least::linear(n, rows) else {
                continue;
            };
            if best.as_ref().is_none_or(|(least, _)| left < *least) {
                let p = factors[..n].iter().chain(&bends[..self.bends()]);
                best = Some((left, p.copied().collect()));
            }
        }
        best.map(|(_, p)| p)
    }

    fn bends_to_try(self, points: &[[f64; 2]]) -> Vec<[f64; 2]> {
        let ends = |i: usize| {
            points
                .iter()
                .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], p| {
                    [a.min(p[i]), b.max(p[i])]
                })
        };
        let [from, to] = ends(0);
        let long = (to - from).max(f64::MIN_POSITIVE);
        // even on a log axis, `per` to a decade
        let decades = |from: i32, to: i32, per: i32| {
            (from * per..=to * per).map(move |k| libm::exp10(f64::from(k) / f64::from(per)))
        };
        match self {
            Self::Line | Self::Polynomial(_) => vec![[0.0; 2]],
            Self::Decay { .. } | Self::Saturation => decades(-2, 3, 8)
                .flat_map(|k| [[k / long, 0.0], [-k / long, 0.0]])
                .collect(),
            Self::Power => (-32..=32).map(|k| [f64::from(k) / 4.0, 0.0]).collect(),
            Self::Gaussian { .. } | Self::Lorentzian { .. } => {
                let [low, high] = ends(1);
                let is = |v: f64| points.iter().find(|p| p[1] == v).map(|p| p[0]);
                let even = (0..=20).map(|k| from + long * f64::from(k) / 20.0);
                let places: Vec<f64> = even.chain(is(low)).chain(is(high)).collect();
                let widths: Vec<f64> = decades(-4, 0, 6).map(|w| w * long).collect();
                places
                    .iter()
                    .flat_map(|m| widths.iter().map(move |w| [*m, *w]))
                    .collect()
            }
        }
    }
}

fn unit_of(of: Of, x: &Unit, y: &Unit) -> Unit {
    let (x, y) = (x.symbol(), y.symbol());
    let safe = |symbol: &str| {
        if symbol.contains(['/', '·', ' ']) {
            format!("({symbol})")
        } else {
            symbol.to_owned()
        }
    };
    match of {
        Of::Y(0) => Unit::new(y),
        Of::Y(_) if x.is_empty() => Unit::new(y),
        Of::Y(power) => {
            let over = if y.is_empty() { "1".into() } else { safe(y) };
            Unit::new(format!(
                "{over}/{}{}",
                safe(x),
                POWERS[usize::from(power).min(5)]
            ))
        }
        Of::X => Unit::new(x),
        Of::PerX if x.is_empty() => Unit::none(),
        Of::PerX => Unit::new(format!("1/{}", safe(x))),
        Of::Nothing => Unit::none(),
    }
}
