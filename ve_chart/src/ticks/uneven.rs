//! Ticks at round values that lie unevenly: decades, square roots, reciprocals, shares, and second axes.

use super::{FINE, Line, Ticks, Weight};
use crate::math::{decade, decimal};
use crate::scale::Span;

/// How a second axis follows from the first: the same place, another number.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Relation {
    /// `factor · v + plus`: °F beside °C, energy beside a channel.
    Linear {
        /// What a step of the first axis is on the second.
        factor: f64,
        /// The second axis' value at 0.
        plus: f64,
    },
    /// `over / (v + shift) + plus`: eV beside nm, 1/T beside °C.
    Reciprocal {
        /// The product of the two.
        over: f64,
        /// What is added to the first axis' value.
        shift: f64,
        /// What is added to the quotient.
        plus: f64,
    },
}

impl Relation {
    /// The energy of a photon in eV, over its wavelength in nm.
    pub const PHOTON_ENERGY: Self = Self::Reciprocal {
        // h·c/e, exact since 2019, in eV·nm
        over: 1_239.841_984_332_002_6,
        shift: 0.0,
        plus: 0.0,
    };

    /// `1000 / T` in 1/K, over a temperature in °C.
    pub const PER_KELVIN: Self = Self::Reciprocal {
        over: 1_000.0,
        shift: 273.15,
        plus: 0.0,
    };

    /// The Raman shift in cm⁻¹ over the wavelength in nm, for a laser of `laser` nm.
    pub fn raman(laser: f64) -> Self {
        Self::Reciprocal {
            over: -1e7,
            shift: 0.0,
            plus: 1e7 / laser,
        }
    }

    /// The second axis' value at `v` of the first.
    pub fn of(self, v: f64) -> f64 {
        match self {
            Self::Linear { factor, plus } => factor * v + plus,
            Self::Reciprocal { over, shift, plus } => over / (v + shift) + plus,
        }
    }

    /// The first axis' value at `w` of the second.
    pub fn back(self, w: f64) -> f64 {
        match self {
            Self::Linear { factor, plus } => (w - plus) / factor,
            Self::Reciprocal { over, shift, plus } => over / (w - plus) - shift,
        }
    }

    pub(super) fn is_even(self) -> bool {
        matches!(self, Self::Linear { .. })
    }

    /// The second axis' values at the ends of `span`; `None` where it jumps between them, or stands still.
    pub(super) fn ends(self, span: Span) -> Option<(f64, f64)> {
        if let Self::Reciprocal { shift, .. } = self
            && span.holds(-shift)
        {
            return None;
        }
        let (a, b) = (self.of(span.lo()), self.of(span.hi()));
        (Span::new(a, b).or_else(|| Span::new(b, a))).map(|_| (a, b))
    }
}

/// The least distance of the lines within a decade, in points: 8, 9 and 10 crowd, which is how a log axis is known.
const IN_DECADE: f64 = 3.0;
/// How deep steps are split into tenths, past which a float has no more digits.
const DEPTH_MAX: u32 = 18;

/// A stretch between two round values: from `start` to `start + width`, in units of `10^e`.
#[derive(Clone, Copy)]
struct Stretch {
    start: f64,
    width: u8,
    e: i32,
}

/// How ticks are pushed: how far apart, and how they weigh.
#[derive(Clone, Copy)]
struct Pass {
    want: f64,
    weight: Weight,
}

impl Ticks {
    /// Powers of ten and round values between them.
    pub(super) fn decades(&mut self, line: &Line<'_>, want: f64) {
        let main = Pass {
            want,
            weight: Weight::Main,
        };
        self.decades_at(line, main, want);
        let fine = Pass {
            want: FINE,
            weight: Weight::Fine,
        };
        self.with_fine(|ticks| ticks.decades_at(line, fine, IN_DECADE));
    }

    fn decades_at(&mut self, line: &Line<'_>, pass: Pass, inner: f64) {
        let (from, to) = (decade(line.lo), decade(line.hi));
        let length = |a: f64, b: f64| Some((line.px(a)? - line.px(b)?).abs());
        let one = length(line.lo, line.lo * 10.0).unwrap_or(0.0);
        let every = [1, 2, 3, 5, 10, 20, 50, 100, 200, 500]
            .into_iter()
            .find(|n| one * f64::from(*n) >= pass.want);
        let Some(every) = every else { return };
        for e in from..=to {
            if e.rem_euclid(every) != 0 {
                continue;
            }
            self.push_value(line, decimal(1.0, e), pass.weight);
            if every == 1 {
                self.in_decade(line, e, pass, inner);
            }
        }
    }

    /// Round values from `10^e` to the next power: 2 to 9, or 2 and 5, or 3, as there is room.
    fn in_decade(&mut self, line: &Line<'_>, e: i32, pass: Pass, inner: f64) {
        const ROUND: [&[u8]; 3] = [&[2, 3, 4, 5, 6, 7, 8, 9], &[2, 5], &[3]];
        let at = |m: u8| decimal(f64::from(m), e);
        let fits = |list: &&&[u8]| {
            let all = [1].into_iter().chain(list.iter().copied()).chain([10]);
            is_apart(line, all.map(at), inner)
        };
        let Some(list) = ROUND.iter().find(fits) else {
            return;
        };
        for m in *list {
            self.push_value(line, at(*m), pass.weight);
        }
        if list.len() == 8 {
            for m in 1..10 {
                let start = f64::from(m) * 10.0;
                self.split(
                    line,
                    Stretch {
                        start,
                        width: 10,
                        e: e - 1,
                    },
                    pass,
                    0,
                );
            }
        }
    }

    /// Round values of an axis that is neither even nor over decades: the closest steps lie where it is stretched.
    pub(super) fn round_values(&mut self, line: &Line<'_>, want: f64) {
        let main = Pass {
            want,
            weight: Weight::Main,
        };
        self.round_at(line, main);
        if self.list.len() < 2 {
            self.loose_values(line, want);
        }
        let fine = Pass {
            want: FINE,
            weight: Weight::Fine,
        };
        self.with_fine(|ticks| ticks.round_at(line, fine));
        self.sort();
    }

    /// Round values wherever they have room, for an axis on which no even set has.
    fn loose_values(&mut self, line: &Line<'_>, want: f64) {
        self.list.clear();
        let most = line.lo.abs().max(line.hi.abs());
        let e = decade(most);
        for (m, e) in [e, e - 1]
            .into_iter()
            .flat_map(|e| [1.0, 5.0, 2.0, 3.0, 7.0].map(|m| (m, e)))
        {
            for value in [decimal(m, e), decimal(-m, e)] {
                let Some(px) = line.px(value) else { continue };
                if self
                    .list
                    .iter()
                    .all(|t| (f64::from(t.at) - px).abs() >= want)
                {
                    self.push_value(line, value, Weight::Main);
                }
            }
        }
        self.sort();
    }

    fn round_at(&mut self, line: &Line<'_>, pass: Pass) {
        self.push_value(line, 0.0, pass.weight);
        for (end, start) in [(line.hi, 0.0), (-line.lo, -10.0)] {
            if end > 0.0 {
                let e = decade(end);
                self.split(
                    line,
                    Stretch {
                        start,
                        width: 10,
                        e,
                    },
                    pass,
                    0,
                );
            }
        }
    }

    /// Splits a stretch into tenths, fifths or halves, the finest whose lines are far enough apart, and each of those
    /// again.
    fn split(&mut self, line: &Line<'_>, stretch: Stretch, pass: Pass, depth: u32) {
        let Stretch { start, width, e } = stretch;
        let at = |n: f64| decimal(n, e);
        let (from, to) = (at(start), at(start + f64::from(width)));
        // where the digits of a float end, all round values are the same
        if depth > DEPTH_MAX || from >= to || from > line.hi || to < line.lo {
            return;
        }
        let steps: &[u8] = match width {
            10 => &[1, 2, 5],
            2 | 5 => &[1],
            _ => {
                let tenths = Stretch {
                    start: start * 10.0,
                    width: 10,
                    e: e - 1,
                };
                return self.split(line, tenths, pass, depth + 1);
            }
        };
        let points = |step: u8| (0..=width / step).map(move |k| start + f64::from(k * step));
        let Some(step) = steps
            .iter()
            .copied()
            .find(|s| is_apart(line, points(*s).map(at), pass.want))
        else {
            return;
        };
        for n in points(step).skip(1).take(usize::from(width / step) - 1) {
            self.push_value(line, at(n), pass.weight);
        }
        for n in points(step).take(usize::from(width / step)) {
            self.split(
                line,
                Stretch {
                    start: n,
                    width: step,
                    e,
                },
                pass,
                depth + 1,
            );
        }
    }

    /// Shares in percent: the middle, then the tails by decades, then what still has room.
    pub(super) fn shares(&mut self, line: &Line<'_>, want: f64) {
        const MAIN: [f64; 33] = [
            50.0, 10.0, 90.0, 1.0, 99.0, 0.1, 99.9, 0.01, 99.99, 0.001, 99.999, 0.0001, 99.9999,
            20.0, 80.0, 30.0, 70.0, 5.0, 95.0, 2.0, 98.0, 40.0, 60.0, 0.5, 99.5, 0.2, 99.8, 0.05,
            99.95, 0.02, 99.98, 25.0, 75.0,
        ];
        for percent in MAIN {
            self.push_share(line, percent, want, Weight::Main);
        }
        if self.list.len() < 2 {
            self.list.clear();
            let main = Pass {
                want,
                weight: Weight::Main,
            };
            self.split(
                line,
                Stretch {
                    start: 0.0,
                    width: 10,
                    e: -1,
                },
                main,
                0,
            );
            for tick in &mut self.list {
                tick.shown = tick.value * 100.0;
            }
        }
        for e in -4..=1 {
            for m in 1..10 {
                let percent = decimal(f64::from(m), e);
                self.push_share(line, percent, FINE / 2.0, Weight::Fine);
                self.push_share(line, 100.0 - percent, FINE / 2.0, Weight::Fine);
            }
        }
        self.sort();
    }

    fn push_share(&mut self, line: &Line<'_>, percent: f64, want: f64, weight: Weight) {
        let share = percent / 100.0;
        let Some(px) = line.px(share) else { return };
        if self
            .list
            .iter()
            .all(|t| (f64::from(t.at) - px).abs() >= want)
        {
            self.push(line, (share, percent), weight);
        }
    }

    fn push_value(&mut self, line: &Line<'_>, value: f64, weight: Weight) {
        self.push(line, (value, value), weight);
    }

    /// Adds the ticks that `make` pushes, but for those on or close to one that is there.
    fn with_fine(&mut self, make: impl FnOnce(&mut Self)) {
        let mains = self.list.len();
        make(self);
        let mut kept = mains;
        for i in mains..self.list.len() {
            let tick = self.list[i];
            let near = |t: &super::Tick| (t.at - tick.at).abs() < IN_DECADE as f32 * 0.9;
            if !self.list[..mains].iter().any(near) {
                self.list[kept] = tick;
                kept += 1;
            }
        }
        self.list.truncate(kept);
        self.sort();
    }
}

/// Whether the neighbours of `values` that the axis shows both of are `want` points apart.
fn is_apart(line: &Line<'_>, values: impl Iterator<Item = f64>, want: f64) -> bool {
    let mut last: Option<f64> = None;
    for v in values {
        let px = if line.holds(v) { line.px(v) } else { None };
        if let (Some(a), Some(b)) = (last, px)
            && (a - b).abs() < want
        {
            return false;
        }
        last = px;
    }
    true
}
