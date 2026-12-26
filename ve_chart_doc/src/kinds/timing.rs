//! Edges, eyes and bathtubs.

use ve_chart_kinds::Value;
use ve_chart_kinds::timing::{self, BitClock, Clock, Quantity, TimingError};

use super::{Input, Made, at_most, wrong, wrong_entry};
use crate::error::{DocError, Why};
use crate::read::Read;
use crate::take::{At, Beside, Measured, Numbers, Units, choices, inputs};

choices! {
    Quantity {
        "error" => Quantity::Error, "how much later than its place on an even clock each edge comes";
        "period" => Quantity::Period, "how much longer than the mean each period is";
        "cycle to cycle" => Quantity::CycleToCycle, "how much longer than the one before each period is";
    }
}

inputs! {
    /// Edges to be compared with an even clock.
    struct EdgeTiming {
        /// The moments of the edges, rising; of a clock those of one direction.
        edges: Numbers ["s"];
        /// About the time of a bit, for data, which have no edge at every bit.
        period: Option<f64> ["s"], else "one edge a period, as a clock has";
        /// After more than this many periods without an edge the clock starts anew.
        pause: f64 = 64.0;
        /// What the chart shows.
        show: Quantity = Quantity::Error;
    }

    /// A signal of two levels, to be laid bit over bit.
    struct Eye {
        /// Its samples; `null` for a missing one.
        value: Measured;
        /// From one sample to the next.
        step: f64 ["s"];
        /// The moment of the first sample.
        start: f64 ["s"] = 0.0;
        /// The time of a bit. Without `bit_start` it is a rough one, and the clock is recovered from the edges.
        bit: Option<f64> ["s"];
        /// When a bit begins, for a known clock of exactly `bit`.
        bit_start: Option<f64> ["s"];
        /// The moments at which a clock line takes each bit, instead of `bit`.
        clock_edges: Option<Numbers> ["s"];
        /// The level between 0 and 1.
        threshold: Option<Beside> ["*"], else "midway between the two levels";
        /// Where no trace may go.
        mask: Option<EyeMask>;
    }

    /// A mask of an eye. Its places in the bit go from 0 to 1, its levels are in the unit of the values.
    struct EyeMask {
        /// A hexagon in the middle.
        hexagon: Option<Hexagon>;
        /// The levels that are forbidden everywhere: under the first and over the second.
        limits: Option<[Beside; 2]> ["*"];
        /// Closed outlines of `[place, level]`.
        outlines: Option<Vec<Vec<[Beside; 2]>>> ["*"];
    }

    /// A hexagon with two tips at half its height.
    struct Hexagon {
        /// The places of its tips in the bit.
        tips: [f64; 2];
        /// Between which places its upper and lower side are.
        flat: [f64; 2];
        /// Its lowest and its highest level.
        levels: [Beside; 2] ["*"];
    }

    /// How far edges are from their places.
    struct Bathtub {
        /// How much later than its place each edge comes.
        late: Numbers ["s"];
        /// The time of a bit.
        bit: f64 ["s"];
        /// How often a bit ends with an edge: 1 for a clock, about 0.5 for data.
        edges_a_bit: f64 = 0.5;
        /// The share of wrong bits that the margin is asked for.
        target: f64 = 1e-12;
    }
}

/// The field that an error belongs to.
fn place(at: &At<'_>, list: &str, setting: &str, error: TimingError) -> DocError {
    match error {
        TimingError::NotFinite { at: row }
        | TimingError::Order { at: row }
        | TimingError::OffGrid { at: row, .. } => wrong_entry(at, list, row, error),
        TimingError::Setting(_) => wrong(at, setting, error),
        _ => wrong(at, list, error),
    }
}

impl Input for EdgeTiming {
    fn make(self, at: &At<'_>) -> Made {
        let clock = self.period.map_or(Clock::EachPeriod, Clock::Near);
        let edges = timing::EdgeTiming::new(self.edges.0)
            .clock(clock)
            .pause(self.pause)
            .show(self.show);
        let (chart, got) = edges.draw().map_err(|e| place(at, "edges", "period", e))?;
        let mut read = Read::default();
        read.value("period", got.period, "s");
        read.value("error, root mean square", got.error.rms, "s");
        read.number("error, peak to peak", got.error.peak_to_peak(), "s");
        let rms = |s: &Result<timing::Spread, TimingError>| {
            s.as_ref().map(|s| s.rms).map_err(ToString::to_string)
        };
        read.result(
            "period jitter, root mean square",
            rms(&got.period_jitter),
            "s",
        );
        read.result(
            "cycle to cycle jitter, root mean square",
            rms(&got.cycle_to_cycle),
            "s",
        );
        read.count("runs of edges between pauses", got.runs);
        read.count("periods without an edge", got.skipped);
        Ok((chart, read))
    }
}

impl EyeMask {
    fn mask(self, units: &Units, at: &At<'_>) -> Result<timing::Mask, DocError> {
        /// The most corners of a mask: each is compared with each bit.
        const CORNERS_MAX: usize = 256;
        let outlines = self.outlines.unwrap_or_default();
        let corners = outlines.iter().map(Vec::len).sum();
        at_most(at, "outlines", "corners of a mask", corners, CORNERS_MAX)?;
        let list = at.field("outlines", "");
        let corner = |[place, level]: [Beside; 2]| {
            let place = place.turned(&Units::kept(""), &list)?;
            Ok([place, level.turned(units, &list)?])
        };
        let outline = |o: Vec<[Beside; 2]>| o.into_iter().map(corner).collect();
        let outlines = outlines.into_iter().map(outline);
        let outlines = outlines.collect::<Result<Vec<Vec<_>>, DocError>>()?;
        let mut mask = timing::Mask::new(outlines);
        if let Some(h) = self.hexagon {
            let levels = at.field("hexagon", "");
            let levels = Beside::all(&h.levels, units, &levels.field("levels", ""))?;
            mask.parts
                .extend(timing::Mask::hexagon(h.tips, h.flat, levels).parts);
        }
        if let Some(limits) = self.limits {
            mask = mask.forbid(Beside::all(&limits, units, &at.field("limits", ""))?);
        }
        if mask.parts.is_empty() {
            return Err(at.fail(Why::Value(
                "one of these belongs here: hexagon, limits, outlines",
            )));
        }
        if mask
            .parts
            .iter()
            .flatten()
            .flatten()
            .any(|v| !v.is_finite())
        {
            return Err(at.fail(Why::Value("a corner that is no number")));
        }
        Ok(mask)
    }
}

impl Input for Eye {
    fn make(self, at: &At<'_>) -> Made {
        let clock = match (self.clock_edges, self.bit, self.bit_start) {
            (Some(edges), None, None) => BitClock::Sampled(edges.0),
            (None, Some(period), Some(start)) => BitClock::Known { start, period },
            (None, Some(bit), None) => {
                at.field("bit", "")
                    .assume("a rough one; the clock is recovered from the edges");
                BitClock::Recovered(bit)
            }
            _ => {
                return Err(at.field("bit", "").fail(Why::Value(
                    "one of these belongs here: bit; bit and bit_start; clock_edges",
                )));
            }
        };
        let unit = self.value.unit;
        let units = self.value.units;
        let mut eye =
            timing::Eye::new(self.start, self.step, self.value.values, clock).unit(unit.as_str());
        let threshold = self
            .threshold
            .map(|t| t.turned(&units, &at.field("threshold", "")));
        eye.threshold = threshold.transpose()?;
        eye.mask = self
            .mask
            .map(|m| m.mask(&units, &at.field("mask", "")))
            .transpose()?;
        let (chart, got) = eye.draw().map_err(|e| place(at, "value", "step", e))?;
        let mut read = Read::default();
        read.value("time of a bit", got.period, "s");
        read.count("bits", got.bits.len());
        read.count("bits left out", got.left_out);
        read.number("threshold", got.threshold, &unit);
        for (name, level) in ["level of 0", "level of 1"].into_iter().zip(&got.levels) {
            let mean = level
                .as_ref()
                .map(|l| l.spread.mean)
                .map_err(ToString::to_string);
            read.result(name, mean, &unit);
        }
        let why = ToString::to_string;
        read.result(
            "height, less three deviations of each level",
            got.opening.as_ref().map(|o| o.height).map_err(why),
            &unit,
        );
        read.result(
            "height that was seen",
            got.opening
                .as_ref()
                .map(|o| Value::exact(o.seen))
                .map_err(why),
            &unit,
        );
        read.result(
            "width, less six deviations",
            got.crossings.as_ref().map(|c| c.width).map_err(why),
            "s",
        );
        read.result(
            "width that was seen",
            got.crossings
                .as_ref()
                .map(|c| Value::exact(c.seen))
                .map_err(why),
            "s",
        );
        if let Some(mask) = &got.mask {
            read.count("bits that touch the mask", mask.failed);
            let columns = [
                ("bit", ""),
                ("moment", "s"),
                ("place in the bit", ""),
                ("level", unit.as_str()),
                ("part of the mask", ""),
            ];
            let row = |h: &timing::Hit| {
                [
                    h.bit.into(),
                    h.time.into(),
                    h.place.into(),
                    h.level.into(),
                    h.part.into(),
                ]
            };
            read.table("touches of the mask", columns, mask.hits.iter().map(row));
        }
        Ok((chart, read))
    }
}

impl Input for Bathtub {
    fn make(self, at: &At<'_>) -> Made {
        let bathtub = timing::Bathtub::new(self.late.0, self.bit)
            .edges_a_bit(self.edges_a_bit)
            .target(self.target);
        let (chart, got) = bathtub.draw().map_err(|e| place(at, "late", "bit", e))?;
        let mut read = Read::default();
        read.number("target, share of wrong bits", got.target, "");
        read.number("counted down to, share of wrong bits", got.counted_to(), "");
        let margin = got.margin.as_ref().map_err(ToString::to_string);
        for (name, of) in [
            (
                "open at the target",
                (|m| m.open) as fn(&timing::Margin) -> Value,
            ),
            ("jitter at the target", |m| m.total),
            ("random jitter, deviation", |m| m.random),
            ("bounded jitter of the model", |m| m.bounded),
        ] {
            read.result(name, margin.clone().map(of), "s");
        }
        Ok((chart, read))
    }
}
