//! Loops and steps.

use ve_chart_kinds::Value;
use ve_chart_kinds::analog::{self, AnalogError, Critical, PhaseGiven};

use super::{Input, Made, same_length, wrong, wrong_entry};
use crate::error::DocError;
use crate::read::Read;
use crate::take::{At, Beside, BesideColumn, Measured, Numbers, choices, inputs};

/// Which phase is the edge of stability, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edge {
    Loop(Critical),
    None,
}

choices! {
    Edge {
        "half turn" => Self::Loop(Critical::HalfTurn), "−180°: a loop without the minus sign of its feedback, as simulators give it";
        "zero" => Self::Loop(Critical::Zero), "0°: the minus sign is in the data, as an analyzer measures an injected loop";
        "none" => Self::None, "no loop: a filter, without margins";
    }
    PhaseGiven {
        "folded" => PhaseGiven::Folded, "within one turn, or anyhow: whole turns are added so that each step is the shortest";
        "whole" => PhaseGiven::Whole, "with all its turns: drawn as it is";
    }
}

inputs! {
    /// Gain and phase over frequency.
    struct Bode {
        /// The frequencies, above 0 and rising.
        frequency: Numbers ["Hz"];
        /// The gain at each.
        gain: Numbers ["dB"];
        /// The phase at each.
        phase: Numbers ["°"];
        /// The coherence at each, from 0 to 1.
        coherence: Option<Numbers>;
        /// Rows of a lower coherence are not trusted.
        coherence_min: Option<f64>;
        /// Where the loop would ring: the phase at which a gain of 0 dB is the edge of stability.
        critical: Edge = Edge::Loop(Critical::HalfTurn);
        /// How the phase is given.
        phase_given: PhaseGiven = PhaseGiven::Folded;
        /// The first phase is put in the turn about this one.
        phase_near: Option<f64> ["°"];
    }

    /// A step response over time.
    struct Step {
        /// The time of each sample, rising.
        time: Numbers ["s"];
        /// The value at each; `null` for a missing one.
        value: Measured;
        /// When the step was asked for: settling counts from it.
        start: Option<f64> ["s"], else "not given, so no settling time is read";
        /// The level before the step.
        from: Option<Beside> ["*"], else "the mean before the start, or of the first tenth";
        /// The level it settles to.
        to: Option<Beside> ["*"], else "the mean of the last tenth";
        /// How far a settled value may be from its last level, as a part of the step.
        band: f64 = 0.02;
        /// Between which parts of the step the rise time is.
        rise: [f64; 2] = [0.1, 0.9];
        /// Values of other steps at the same times, drawn quietly and not measured.
        others: Option<Vec<BesideColumn>> ["*"];
    }
}

/// The field that an error of an analog chart belongs to; `x` is the name of the column across.
fn place(at: &At<'_>, x: &str, setting: &str, error: AnalogError) -> DocError {
    match error {
        AnalogError::NotRising { row } | AnalogError::NotPositive { row } => {
            wrong_entry(at, x, row, error)
        }
        AnalogError::Setting(_) => wrong(at, setting, error),
        _ => wrong(at, "", error),
    }
}

impl Input for Bode {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.frequency.0.len();
        let coherence = self.coherence.as_ref().map_or(rows, |c| c.0.len());
        same_length(
            at,
            rows,
            &[
                ("gain", self.gain.0.len()),
                ("phase", self.phase.0.len()),
                ("coherence", coherence),
            ],
        )?;
        let mut bode = analog::Bode::new(self.frequency.0, self.gain.0, self.phase.0);
        bode.phase_given = self.phase_given;
        bode.phase_near = self.phase_near;
        bode.coherence = self.coherence.map(|c| c.0.into());
        if let Some(least) = self.coherence_min {
            bode.coherence_min = least;
        } else if bode.coherence.is_some() {
            at.field("coherence_min", "")
                .assume(&bode.coherence_min.to_string());
        }
        bode.critical = match self.critical {
            Edge::Loop(critical) => Some(critical),
            Edge::None => None,
        };
        let (chart, got) = bode
            .draw()
            .map_err(|e| place(at, "frequency", "coherence_min", e))?;
        let mut read = Read::default();
        if bode.critical.is_some() {
            let margin = got.phase_margin;
            read.result("phase margin", margin.map(|c| Value::exact(c.margin)), "°");
            read.result(
                "crossover frequency",
                margin.map(|c| Value::exact(c.frequency)),
                "Hz",
            );
            let margin = got.gain_margin;
            read.result("gain margin", margin.map(|c| Value::exact(c.margin)), "dB");
            read.result(
                "frequency of the gain margin",
                margin.map(|c| Value::exact(c.frequency)),
                "Hz",
            );
        }
        let row = |c: &analog::Crossing| [c.frequency, c.gain, c.phase, c.margin].map(Into::into);
        let columns = |unit| {
            [
                ("frequency", "Hz"),
                ("gain", "dB"),
                ("phase", "°"),
                ("margin", unit),
            ]
        };
        read.table(
            "gain passes 0 dB",
            columns("°"),
            got.crossovers.iter().map(row),
        );
        read.table(
            "phase passes the critical one",
            columns("dB"),
            got.phase_crossings.iter().map(row),
        );
        let hidden = got.hidden.iter();
        read.table(
            "crossings that the data hide",
            [("from", "Hz"), ("to", "Hz"), ("why", "")],
            hidden.map(|h| {
                [
                    h.between[0].into(),
                    h.between[1].into(),
                    h.to_string().into(),
                ]
            }),
        );
        read.table(
            "steps of the phase that may go the other way round",
            [("from", "Hz"), ("to", "Hz"), ("step", "°")],
            got.doubts
                .iter()
                .map(|d| [d.between[0], d.between[1], d.step].map(Into::into)),
        );
        Ok((chart, read))
    }
}

impl Input for Step {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.time.0.len();
        same_length(at, rows, &[("value", self.value.values.len())])?;
        let unit = self.value.unit;
        let units = self.value.units;
        let level = |level: Option<Beside>, name: &str| {
            let level = level.map(|l| l.turned(&units, &at.field(name, "")));
            level.transpose()
        };
        let time = ve_chart::Column::from(self.time.0);
        let mut step = analog::Step::new(
            self.value.title,
            unit.as_str(),
            time.clone(),
            self.value.values,
        );
        step.start = self.start;
        (step.from, step.to) = (level(self.from, "from")?, level(self.to, "to")?);
        (step.band, step.rise) = (self.band, self.rise);
        for (i, other) in self.others.into_iter().flatten().enumerate() {
            let other = other.turned(&units, &at.field("others", "").entry(i))?;
            let series = ve_chart::Series::new(time.clone(), other);
            step.others
                .push(series.map_err(|e| wrong_entry(at, "others", i, e))?);
        }
        let (chart, got) = step.draw().map_err(|e| place(at, "time", "band", e))?;
        let mut read = Read::default();
        let level = |l: analog::Level| Value::new(l.value, l.noise);
        let s = "s";
        read.result("rise time", got.rise.map(|r| Value::exact(r.time)), s);
        let past = got.overshoot.map(|o| Value::exact(100.0 * o.part));
        read.result("overshoot", past, "%");
        read.result(
            "settling time",
            got.settling.map(|v| Value::exact(v.time)),
            s,
        );
        read.result("level before, with its noise", got.from.map(level), &unit);
        read.result("level after, with its noise", got.to.map(level), &unit);
        Ok((chart, read))
    }
}
