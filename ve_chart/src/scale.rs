//! Scales: where a value lies along an axis.

use crate::fold::{Folded, Folds};
use crate::math::{decimal, exp, exp10, ln, log10, normal_place, normal_share};

/// How the values of an axis are placed along it.
///
/// Any scale can run the other way ([`Axis::reversed`](crate::Axis::reversed)).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub enum Scale {
    /// Even steps.
    #[default]
    Linear,
    /// Even decades, for values above 0.
    Log,
    /// Values shown as decibels.
    Decibel(DecibelOf),
    /// Angles, with steps of 15, 30, 45 and 90 degrees.
    Angle(AngleUnit),
    /// Time in seconds, with steps of a clock or a calendar.
    Time(TimeOrigin),
    /// The square root of values from 0, for counts: the noise of a count is as high everywhere.
    SquareRoot,
    /// The reciprocal of values above 0. A larger value is still further along: reverse the axis of an Arrhenius plot.
    Reciprocal,
    /// Shares between 0 and 1, so that a distribution is a straight line.
    Probability(Distribution),
    /// Names, [`Axis::names`](crate::Axis::names): the first is at 0, the next at 1. A box from −0.4 to 0.4 is about the
    /// first one.
    Names,
}

/// What the values of a decibel scale are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecibelOf {
    /// Decibels already.
    Level,
    /// A ratio of powers: 10 dB a decade.
    Power,
    /// A ratio of amplitudes: 20 dB a decade.
    Amplitude,
}

/// The unit of the values of an angle scale. The numbers at its ticks are degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AngleUnit {
    /// 360 a turn.
    Degrees,
    /// 2π a turn.
    Radians,
    /// Whole turns.
    Turns,
}

impl AngleUnit {
    /// Degrees in one of the unit.
    pub fn degrees(self) -> f64 {
        match self {
            Self::Degrees => 1.0,
            Self::Radians => 180.0 / std::f64::consts::PI,
            Self::Turns => 360.0,
        }
    }
}

/// Where the seconds of a time scale count from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeOrigin {
    /// A start of its own: ticks are durations.
    Start,
    /// `epoch` seconds after 1 Jan 1970, UTC: ticks are times of day and dates. An epoch near the data keeps their
    /// fractions of a second.
    Calendar {
        /// The moment of the value 0, in seconds of Unix time.
        epoch: i64,
    },
}

/// The distribution that a probability scale draws as a straight line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Distribution {
    /// The normal one.
    Normal,
    /// Weibull's, over a log axis.
    Weibull,
}

impl Scale {
    /// The place of `v` on the scale, rising with `v`; `None` where the scale has none.
    // spirit-level: allow(function-complexity) one flat arm a scale
    pub(crate) fn place(self, v: f64) -> Option<f64> {
        let place = match self {
            Self::Linear | Self::Time(_) | Self::Decibel(DecibelOf::Level) | Self::Names => v,
            Self::Angle(unit) => v * unit.degrees(),
            Self::Log => log10(positive(v)?),
            Self::Decibel(DecibelOf::Power) => 10.0 * log10(positive(v)?),
            Self::Decibel(DecibelOf::Amplitude) => 20.0 * log10(positive(v)?),
            Self::SquareRoot => (v >= 0.0).then(|| v.sqrt())?,
            Self::Reciprocal => -1.0 / positive(v)?,
            Self::Probability(of) => {
                let p = (v > 0.0 && v < 1.0).then_some(v)?;
                match of {
                    Distribution::Normal => normal_place(p),
                    Distribution::Weibull => ln(-libm::log1p(-p)),
                }
            }
        };
        place.is_finite().then_some(place)
    }

    /// The value at a place: the inverse of [`Self::place`]. Past an end of the scale it is that end.
    pub(crate) fn value(self, place: f64) -> f64 {
        match self {
            Self::Linear | Self::Time(_) | Self::Decibel(DecibelOf::Level) | Self::Names => place,
            Self::Angle(unit) => place / unit.degrees(),
            Self::Log => exp10(place),
            Self::Decibel(DecibelOf::Power) => exp10(place / 10.0),
            Self::Decibel(DecibelOf::Amplitude) => exp10(place / 20.0),
            Self::SquareRoot => place.max(0.0) * place.max(0.0),
            Self::Reciprocal if place >= 0.0 => f64::INFINITY,
            Self::Reciprocal => -1.0 / place,
            Self::Probability(Distribution::Normal) => normal_share(place),
            Self::Probability(Distribution::Weibull) => -libm::expm1(-exp(place)),
        }
    }

    /// Whether both ends of `span` have a place.
    pub(crate) fn has(self, span: Span) -> bool {
        self.place(span.lo).is_some() && self.place(span.hi).is_some()
    }

    /// Whether only values above 0 have a place.
    pub(crate) fn needs_positive(self) -> bool {
        matches!(
            self,
            Self::Log
                | Self::Reciprocal
                | Self::Probability(_)
                | Self::Decibel(DecibelOf::Power | DecibelOf::Amplitude)
        )
    }

    /// Whether equal steps of the shown number are equal lengths.
    pub(crate) fn is_even(self) -> bool {
        matches!(
            self,
            Self::Linear | Self::Decibel(_) | Self::Angle(_) | Self::Time(_)
        )
    }
}

fn positive(v: f64) -> Option<f64> {
    (v > 0.0).then_some(v)
}

/// A range of values: finite, the low end under the high one by more than rounding.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    lo: f64,
    hi: f64,
}

impl Span {
    /// From `lo` to `hi`; `None` unless both are finite and `lo` is under `hi` by more than a millionth of a millionth
    /// of them, under which ticks could not be told apart.
    pub fn new(lo: f64, hi: f64) -> Option<Self> {
        let apart = hi - lo > lo.abs().max(hi.abs()) * 1e-12;
        (lo.is_finite() && hi.is_finite() && apart && (hi - lo).is_finite())
            .then_some(Self { lo, hi })
    }

    /// The low end.
    pub fn lo(self) -> f64 {
        self.lo
    }

    /// The high end.
    pub fn hi(self) -> f64 {
        self.hi
    }

    /// Whether `v` lies in it, its ends included.
    pub fn holds(self, v: f64) -> bool {
        self.lo <= v && v <= self.hi
    }

    /// A span about the one value `v`, for data that never changes.
    pub(crate) fn about(v: f64) -> Option<Self> {
        let half = if v == 0.0 { 1.0 } else { decimal(v.abs(), -1) };
        Self::new(v - half, v + half)
    }
}

/// An axis placed on screen: a scale, the values at its ends and where those ends are, in points.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    scale: Scale,
    span: Span,
    from: f64,
    place: f64,
    per_place: f64,
    folded: Option<Folded>,
}

/// Places further off the screen than this are here: a painter's `f32` has them, and sums of them.
const FURTHEST: f64 = 1e7;

impl Placed {
    /// `span` on `scale` from the point `ends[0]` to `ends[1]`; `None` where the scale has no place for an end, or the
    /// ends are not apart.
    pub fn new(scale: Scale, span: Span, ends: [f64; 2]) -> Option<Self> {
        let (a, b) = (scale.place(span.lo)?, scale.place(span.hi)?);
        let per_place = (ends[1] - ends[0]) / (b - a);
        (b > a && per_place.is_finite() && per_place != 0.0).then_some(Self {
            scale,
            span,
            from: ends[0],
            place: a,
            per_place,
            folded: None,
        })
    }

    /// As [`Self::new`], with `folds` drawn short. Only an axis of even values, [`Scale::Linear`] and [`Scale::Time`],
    /// can fold.
    pub fn folded(scale: Scale, span: Span, ends: [f64; 2], folds: Option<&Folds>) -> Option<Self> {
        let mut placed = Self::new(scale, span, ends)?;
        if matches!(scale, Scale::Linear | Scale::Time(_)) {
            placed.folded = folds.and_then(|f| Folded::new(f, span, ends[1] - ends[0]));
        }
        Some(placed)
    }

    /// The ends of a part so that what `now`, another part of it, has at `px` stays there: a fold is as wide in every
    /// part, so its ends alone do not say where the rest is.
    pub(crate) fn held(&self, now: &Self, mut ends: [f64; 2], px: f64) -> [f64; 2] {
        const TURNS: usize = 4;
        let Some(folded) = &self.folded else {
            return ends;
        };
        let v = now.value(px);
        for _ in 0..TURNS {
            let part = Span::new(ends[0], ends[1])
                .and_then(|span| Self::folded(self.scale, span, self.ends(), Some(folded.folds())));
            let Some((part, at)) = part.and_then(|p| p.px(v).map(|at| (p, at))) else {
                break;
            };
            ends = part.ends().map(|end| part.value(end + at - px));
        }
        ends
    }

    /// Whether a part of it is folded.
    pub(crate) fn has_folds(&self) -> bool {
        self.folded.is_some()
    }

    /// The folded stretches that it shows a part of.
    pub(crate) fn folds(&self) -> impl ExactSizeIterator<Item = [f64; 2]> + '_ {
        let list = self.folded.as_ref().map(|f| f.within(self.span));
        list.unwrap_or_default().iter().map(|f| (*f).into())
    }

    /// How much of the value lies under a point of the screen, folds and uneven scales aside.
    pub(crate) fn step(&self) -> f64 {
        match &self.folded {
            Some(folded) => 1.0 / folded.per_unit(),
            None => (self.span.hi - self.span.lo) / self.len(),
        }
    }

    /// The scale.
    pub fn scale(&self) -> Scale {
        self.scale
    }

    /// The values at its ends.
    pub fn span(&self) -> Span {
        self.span
    }

    /// Where `v` is, in points, at most ten million of them away; `None` where the scale has no place for it.
    pub fn px(&self, v: f64) -> Option<f64> {
        if let Some(folded) = &self.folded {
            return v.is_finite().then(|| near(self.from + folded.px(v)));
        }
        Some(near(
            self.from + (self.scale.place(v)? - self.place) * self.per_place,
        ))
    }

    /// How many points on screen a step of 1 in the value is, where that is the same everywhere.
    pub(crate) fn per_unit(&self) -> Option<f64> {
        if self.folded.is_some() {
            return None;
        }
        let each = match self.scale {
            Scale::Linear | Scale::Time(_) | Scale::Decibel(DecibelOf::Level) | Scale::Names => 1.0,
            Scale::Angle(unit) => unit.degrees(),
            _ => return None,
        };
        Some((each * self.per_place).abs())
    }

    /// The value at `px`.
    pub fn value(&self, px: f64) -> f64 {
        if let Some(folded) = &self.folded {
            return folded.value(px - self.from);
        }
        self.scale
            .value(self.place + (px - self.from) / self.per_place)
    }

    /// Where the low end and the high end are.
    pub fn ends(&self) -> [f64; 2] {
        let hi = self.px(self.span.hi).unwrap_or(self.from);
        [self.from, hi]
    }

    /// Its length in points.
    pub fn len(&self) -> f64 {
        let [a, b] = self.ends();
        (b - a).abs()
    }
}

/// `px`, pulled in where it is further than [`FURTHEST`].
pub(crate) fn near(px: f64) -> f64 {
    px.clamp(-FURTHEST, FURTHEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Scale; 14] = [
        Scale::Linear,
        Scale::Log,
        Scale::Decibel(DecibelOf::Level),
        Scale::Decibel(DecibelOf::Power),
        Scale::Decibel(DecibelOf::Amplitude),
        Scale::Angle(AngleUnit::Degrees),
        Scale::Angle(AngleUnit::Radians),
        Scale::Angle(AngleUnit::Turns),
        Scale::Time(TimeOrigin::Start),
        Scale::SquareRoot,
        Scale::Reciprocal,
        Scale::Probability(Distribution::Normal),
        Scale::Probability(Distribution::Weibull),
        Scale::Names,
    ];

    #[test]
    fn every_scale_rises_and_comes_back() {
        let span = Span::new(0.02, 0.97).unwrap();
        for scale in ALL {
            // reversed: the low end to the right
            let axis = Placed::new(scale, span, [500.0, 100.0]).unwrap();
            assert_eq!(axis.px(0.02), Some(500.0), "{scale:?}");
            let mut before = f64::INFINITY;
            for k in 0..=20 {
                let v = 0.02 + 0.95 * f64::from(k) / 20.0;
                let px = axis.px(v).unwrap();
                assert!(px < before, "{scale:?} at {v}");
                before = px;
                assert!((axis.value(px) - v).abs() < 1e-9, "{scale:?} at {v}");
            }
        }
    }

    #[test]
    fn a_value_without_a_place_has_none() {
        assert_eq!(Scale::Log.place(0.0), None);
        assert_eq!(Scale::Log.place(f64::NAN), None);
        assert_eq!(Scale::Probability(Distribution::Normal).place(1.0), None);
        assert_eq!(Scale::SquareRoot.place(-1.0), None);
        assert_eq!(Scale::Reciprocal.value(0.5), f64::INFINITY);
    }

    #[test]
    fn a_span_is_finite_and_apart() {
        assert!(Span::new(1.0, 1.0).is_none());
        assert!(Span::new(2.0, 1.0).is_none());
        assert!(Span::new(0.0, f64::INFINITY).is_none());
        assert!(Span::new(1e15, 1e15 + 0.25).is_none(), "ticks would repeat");
        assert!(Span::about(5.0).unwrap().holds(5.0));
    }
}
