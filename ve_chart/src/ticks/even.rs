//! Ticks an even step apart: linear, decibel and angle axes, and durations.

use ve_ruler::ladder::{DECADE, SECONDS as SECONDS_OF_A_CLOCK};

use super::{FINE, Finest, Line, Ticks, Weight};
use crate::math::{decade, decimal};
use crate::scale::{DecibelOf, Scale};

/// A step between two ticks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Step {
    /// `m · 10^e`, `m` 1, 2 or 5.
    Decimal { m: u8, e: i32 },
    /// A whole number of its own: 45 degrees, 900 seconds.
    Whole(u32),
}

impl Step {
    pub(super) fn value(self) -> f64 {
        self.times(1.0)
    }

    /// `n` steps, the float nearest to it.
    pub(super) fn times(self, n: f64) -> f64 {
        match self {
            Self::Decimal { m, e } => decimal(n * f64::from(m), e),
            Self::Whole(w) => n * f64::from(w),
        }
    }

    /// How many of `fine` make this step, where they do so evenly.
    pub(super) fn parts(self, fine: Self) -> Option<f64> {
        let n = (self.value() / fine.value()).round();
        (n >= 2.0 && (fine.value() * n - self.value()).abs() < self.value() * 1e-9).then_some(n)
    }
}

/// The steps of decibels from 1 up: 20 and 40 are what filters fall by.
const DECIBELS: [u32; 7] = [1, 2, 5, 10, 20, 40, 100];
/// The steps of degrees from 1 up.
const DEGREES: [u32; 13] = [1, 2, 5, 10, 15, 30, 45, 90, 180, 360, 720, 1_800, 3_600];
// spirit-level: allow(exact-units-quantity) steps of an axis whose values are f64 in its own unit
/// The steps of seconds from 1 up: those of the timeline's ruler and the halves and thirds a chart has room for.
pub(super) const SECONDS: [u32; 18] = [
    1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 10_800, 21_600, 43_200,
    86_400,
];

/// Every step of a kind from about `least` up: decimal ones under the first of `table`, the table, and past its last
/// one decimal multiples of that.
pub(super) fn ladder(table: &'static [u32], least: f64) -> impl Iterator<Item = Step> {
    let from = decade(least.max(1e-300));
    let first = table.first().map_or(f64::INFINITY, |w| f64::from(*w));
    let decimals = (from..from + 40).flat_map(|e| [1, 2, 5].map(|m| Step::Decimal { m, e }));
    let under = decimals.take_while(move |s| s.value() < first);
    let whole = table.iter().map(|w| Step::Whole(*w));
    let last = table.last().copied().unwrap_or(1);
    let over = [2, 5, 10, 20, 50, 100, 200, 500, 1_000, 2_000, 5_000, 10_000]
        .into_iter()
        .filter_map(move |n| last.checked_mul(n).map(Step::Whole));
    let beyond = (10..300).flat_map(|e| [1, 2, 5].map(|m| Step::Decimal { m, e }));
    under.chain(whole).chain(over).chain(beyond)
}

/// The finest step of the ladder that is `apart` or more and divides `main`, with how many make a main one.
pub(super) fn fine_of(table: &'static [u32], main: Step, apart: f64) -> Option<(Step, f64)> {
    ladder(table, main.value() / 100.0)
        .take_while(|s| s.value() < main.value())
        .filter(|s| s.value() >= apart)
        .find_map(|s| Some((s, main.parts(s)?)))
}

/// The steps of a timeline's ruler from `apart` up that divide `main`, each with how many make a main one: 1 and 5 of each
/// decade, and from a second up those of a clock where the axis `is_time`.
pub(super) fn ruler_steps(
    is_time: bool,
    main: Step,
    apart: f64,
) -> impl Iterator<Item = (Step, f64)> {
    let from = decade(apart.max(1e-300));
    let to = if is_time {
        main.value().min(1.0)
    } else {
        main.value()
    };
    let decimals = (from..from + 40).flat_map(|e| DECADE.map(|m| Step::Decimal { m: m as u8, e }));
    let clock = SECONDS_OF_A_CLOCK.iter().map(|s| Step::Whole(*s as u32));
    let clock = clock.filter(move |_| is_time);
    decimals
        .take_while(move |s| s.value() < to)
        .chain(clock)
        .filter(move |s| s.value() >= apart && s.value() < main.value())
        .filter_map(move |s| Some((s, main.parts(s)?)))
}

/// The number that an even `scale` counts for the value `v`.
pub(super) fn shown(scale: Scale, v: f64) -> f64 {
    if scale.is_even() {
        scale.place(v).unwrap_or(v)
    } else {
        v
    }
}

/// The value whose number is `at`. That of a linear axis is the number itself, not a rounding of it.
pub(super) fn value(scale: Scale, at: f64) -> f64 {
    match scale {
        Scale::Linear | Scale::Time(_) | Scale::Decibel(DecibelOf::Level) | Scale::Names => at,
        _ => scale.value(at),
    }
}

impl Ticks {
    /// Ticks at even steps of the shown number; gives the main step.
    pub(super) fn even(&mut self, line: &Line<'_>, scale: Scale, want: f64) -> f64 {
        let table: &'static [u32] = match scale {
            Scale::Decibel(_) => &DECIBELS,
            Scale::Angle(_) => &DEGREES,
            _ => &[],
        };
        self.steps(line, scale, table, want)
    }

    pub(super) fn steps(
        &mut self,
        line: &Line<'_>,
        scale: Scale,
        table: &'static [u32],
        want: f64,
    ) -> f64 {
        let shown = |v: f64| shown(scale, v);
        let whole = shown(line.hi) - shown(line.lo);
        let per_px = line.per_px() * whole / (line.hi - line.lo);
        let least = want * per_px;
        if !least.is_finite() {
            return whole;
        }
        let finest = if line.is_whole { 1.0 } else { 0.0 };
        let least = least.max(finest);
        let Some(main) = ladder(table, least).find(|s| s.value() >= least) else {
            return whole;
        };
        let (step, parts) =
            fine_of(table, main, (FINE * per_px).max(finest)).unwrap_or((main, 1.0));
        self.finest = Some(Finest {
            step,
            is_time: matches!(scale, Scale::Time(_)),
            per_px,
            least: finest,
            zero: 0.0,
        });
        let slack = 1e-9;
        for ends in (0..).map_while(|i| line.stretch(i)) {
            let [lo, hi] = ends.map(shown);
            let first = (lo / step.value() - slack).ceil();
            let count = ((hi / step.value() + slack).floor() - first + 1.0)
                .clamp(0.0, super::TICKS_MAX as f64);
            for k in 0..count as u32 {
                let n = first + f64::from(k);
                let at = step.times(n);
                let is_main = n.rem_euclid(parts) == 0.0;
                let value = value(scale, at);
                self.push(
                    line,
                    (value, at),
                    if is_main { Weight::Main } else { Weight::Fine },
                );
            }
        }
        if line.placed.has_folds() {
            self.sort();
        }
        main.value()
    }
}
