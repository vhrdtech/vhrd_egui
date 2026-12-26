//! Gamma spectra and decays.

use std::time::Duration;

use ve_chart_kinds::science::{self, Background, CountScale, EnergyScale, GammaLine, Resolution};

use super::{place, span};
use crate::error::Why;
use crate::kinds::{Input, Made, at_most, same_length};
use crate::read::Read;
use crate::take::{At, Numbers, Text, choices, inputs};

/// A usual detector, for the width of a peak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detector {
    Germanium,
    SodiumIodide,
}

choices! {
    CountScale {
        "even" => CountScale::Even, "even steps";
        "root" => CountScale::Root, "the square root: the noise of a count is as high everywhere";
        "log" => CountScale::Log, "even decades; a channel without counts leaves a gap";
    }
    Detector {
        "germanium" => Self::Germanium, "peaks 1.9 keV wide at 1332.5 keV";
        "sodium iodide" => Self::SodiumIodide, "peaks 46 keV wide at 661.7 keV";
    }
}

inputs! {
    /// Counts over energy.
    struct GammaSpectrum {
        /// The counts of each channel, from channel 0.
        counts: Numbers;
        /// The energy of channel 0.
        offset: Option<f64> ["keV"];
        /// From one channel to the next.
        gain: Option<f64> ["keV"];
        /// Known peaks, `[channel, energy in keV]`, that give the energies instead of `offset` and `gain`.
        peaks: Option<Vec<[f64; 2]>>;
        /// How wide a peak is, by the detector.
        detector: Detector = Detector::Germanium;
        /// How wide it is at half height at the energy `width_at`, instead of `detector`.
        width: Option<f64> ["keV"];
        /// The energy of `width`.
        width_at: Option<f64> ["keV"];
        /// The width at the energy 0, with `width`.
        width_noise: Option<f64> ["keV"];
        /// The lines to look for.
        lines: Option<Vec<Line>>;
        /// How long the detector listened, with `real_time`.
        live_time: Option<f64> ["s"];
        /// How long the clock ran.
        real_time: Option<f64> ["s"];
        /// The axis of the counts.
        scale: CountScale = CountScale::Root;
        /// The energies shown.
        shown: Option<[f64; 2]> ["keV"];
    }

    /// A line to look for.
    struct Line {
        /// Its nuclide, or another name.
        name: Text;
        /// Its energy.
        energy: f64 ["keV"];
    }

    /// Counts over time.
    struct DecayCurve {
        /// When each count began.
        start: Numbers ["s"];
        /// How long each took by the clock.
        length: Numbers ["s"];
        /// What was counted, before any correction.
        counts: Numbers;
        /// How long the detector sees nothing after each count.
        dead_time: f64 ["s"] = 0.0;
        /// What is counted in a second without the source.
        background: Option<f64> ["1/s"];
        /// The standard error of `background`.
        background_error: Option<f64> ["1/s"];
        /// Whether the background is read from the tail of the curve.
        fit_background: bool = false;
    }
}

impl Input for GammaSpectrum {
    fn make(self, at: &At<'_>) -> Made {
        let energy = match (self.peaks, self.offset, self.gain) {
            (Some(peaks), None, None) => EnergyScale::through(&peaks).map_err(|_| {
                at.field("peaks", "").fail(Why::Value(
                    "two peaks or more of different channels belong here",
                ))
            })?,
            (None, offset, Some(gain)) => EnergyScale::new(offset.unwrap_or(0.0), gain),
            _ => {
                return Err(at.field("gain", "").fail(Why::Value(
                    "one of these belongs here: gain, with offset; peaks",
                )));
            }
        };
        let resolution = match (self.width, self.width_at) {
            (Some(width), Some(energy)) => {
                Resolution::new(width, energy, self.width_noise.unwrap_or(0.0))
            }
            (None, None) => match self.detector {
                Detector::Germanium => Resolution::germanium(),
                Detector::SodiumIodide => Resolution::sodium_iodide(),
            },
            _ => {
                return Err(at
                    .field("width_at", "")
                    .fail(Why::Value("`width` and `width_at` belong together")));
            }
        };
        let lines = self.lines.unwrap_or_default();
        at_most(at, "lines", "lines", lines.len(), 200)?;
        let mut gamma = science::Gamma::new(self.counts.0, energy, resolution)
            .lines(
                lines
                    .into_iter()
                    .map(|l| GammaLine::new(l.name.0, l.energy)),
            )
            .scale(self.scale);
        gamma.times = match (self.live_time, self.real_time) {
            (Some(live), Some(real)) => Some([live, real]),
            (None, None) => None,
            _ => {
                return Err(at
                    .field("real_time", "")
                    .fail(Why::Value("`live_time` and `real_time` belong together")));
            }
        };
        gamma.shown = span(self.shown, at, "shown")?;
        let places = [
            ("count of channel", "counts"),
            ("offset", "offset!"),
            ("gain", "gain!"),
            ("resolution", "width!"),
            ("noise", "width_noise!"),
            ("energy of line", "lines"),
            ("time", "live_time!"),
            ("live time", "live_time!"),
        ];
        let (chart, got) = gamma.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        for line in &got.lines {
            let area = line.area.as_ref().copied().map_err(ToString::to_string);
            let energy = ve_chart::Unit::new("keV").text(line.energy);
            read.result(
                &format!("net area of {} at {energy}", line.name),
                area,
                "counts",
            );
        }
        read.number("all counts", got.total, "counts");
        if let Some(dead) = got.dead_part {
            read.number(
                "part of the time that the detector was dead",
                100.0 * dead,
                "%",
            );
        }
        read.table(
            "shapes of the lines",
            [
                ("name", ""),
                ("energy", "keV"),
                ("its error", "keV"),
                ("width", "keV"),
                ("area", "counts"),
                ("chance fits worse, probability", ""),
            ],
            got.lines.iter().filter_map(|l| {
                let s = l.shape.as_ref()?;
                Some([
                    l.name.as_str().into(),
                    s.energy.value.into(),
                    s.energy.error.into(),
                    s.width.value.into(),
                    s.area.value.into(),
                    s.probability.into(),
                ])
            }),
        );
        Ok((chart, read))
    }
}

impl Input for DecayCurve {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.counts.0.len();
        same_length(
            at,
            rows,
            &[
                ("start", self.start.0.len()),
                ("length", self.length.0.len()),
            ],
        )?;
        let dead = Duration::try_from_secs_f64(self.dead_time).map_err(|_| {
            at.field("dead_time", "")
                .fail(Why::Value("a time from 0 belongs here"))
        })?;
        let background = match (self.background, self.background_error, self.fit_background) {
            (Some(rate), error, false) => Background::Known {
                rate,
                error: error.unwrap_or(0.0),
            },
            (None, None, true) => Background::Fitted,
            (None, None, false) => {
                at.field("background", "")
                    .assume("none, or taken off before");
                Background::None
            }
            _ => {
                return Err(at
                    .field("background", "")
                    .fail(Why::Value("either a background is given or it is fitted")));
            }
        };
        let decay = science::Decay::new(self.start.0, self.length.0, self.counts.0)
            .dead_time(dead)
            .background(background);
        let places = [
            ("count", "counts"),
            ("starts", "start"),
            ("start", "start"),
            ("lengths", "length"),
            ("length", "length"),
            ("background", "background!"),
            ("count, for its dead time,", "counts"),
        ];
        let (chart, got) = decay.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        match &got.half_life {
            Err(why) => read.words("half-life", format_args!("not read: {why}")),
            Ok(h) => {
                read.value("half-life", h.seconds, "s");
                read.value("rate at the time 0", h.rate, "counts/s");
                read.value("background", h.background, "counts/s");
                read.number("chi-square", h.chi_square, "");
                read.count("degrees of freedom", h.freedom);
                read.number("chance alone leaves more, probability", h.probability, "");
            }
        }
        read.number(
            "largest part of a count in the dead time",
            100.0 * got.dead_most,
            "%",
        );
        Ok((chart, read))
    }
}
