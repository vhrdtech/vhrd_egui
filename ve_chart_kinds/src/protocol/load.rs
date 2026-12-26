//! Bus load: how full a bus is over time, by whom, and what is left free.

use libm::ceil;
use ve_chart::{
    Axis, Bins, Chart, Dash, Grow, Layer, Look, Mark, Name, Pane, Role, Rule, Span, Unit, Xy,
};

use super::ProtocolError;
use super::answers::round_up;
use super::error::{count, stretches};
use super::ladder::TEXT_MAX;
use crate::value::short;

/// The most frames.
pub const FRAMES_MAX: usize = 10_000_000;
/// The most addresses or message ids.
pub const OWNERS_MAX: usize = 4096;
/// The most windows.
pub const WINDOWS_MAX: usize = 100_000;

/// How many owners have bars of their own, as many as there are colours; the rest share one.
const NAMED_MAX: usize = 5;
/// About how many windows there are where none is given.
const WINDOWS: f64 = 100.0;
/// A window of which less than this part was recorded is no peak.
const PEAK_FROM: f64 = 0.5;

/// A stretch in which the bus is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// From when to when, in seconds.
    pub span: [f64; 2],
    /// Whose it is: a row of [`BusLoad::owners`].
    pub owner: usize,
}

/// The frames of a bus.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BusLoad {
    /// Addresses, senders or message ids.
    pub owners: Vec<String>,
    /// The frames in the order of their start.
    pub frames: Vec<Frame>,
    /// From when to when the bus was watched, in seconds.
    pub span: [f64; 2],
    /// Over how many seconds each load is taken; `None` for about a hundred windows.
    pub window: Option<f64>,
    /// Stretches within the span that were not recorded, in order and apart. They count neither as taken nor as free.
    pub missing: Vec<[f64; 2]>,
}

/// How much one owner takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OwnerLoad {
    /// A row of [`BusLoad::owners`].
    pub owner: usize,
    /// How many frames it has.
    pub frames: usize,
    /// Its part of the recorded time, from 0 to 1.
    pub share: f64,
}

/// The fullest window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    /// From when to when, in seconds.
    pub span: [f64; 2],
    /// How much of its recorded time is taken, from 0 to 1.
    pub share: f64,
}

/// What a bus load tells.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LoadReading {
    /// Over how many seconds each load is taken.
    pub window: f64,
    /// Every owner with a frame, the one that takes most first.
    pub owners: Vec<OwnerLoad>,
    /// The part of the recorded time that is taken, from 0 to 1.
    pub mean: f64,
    /// The part that is free.
    pub free: f64,
    /// The fullest window of which at least half was recorded.
    pub peak: Option<Peak>,
    /// How many seconds two frames claim at once. They count for the one that started first.
    pub overlap: f64,
    /// How many seconds were not recorded.
    pub missing: f64,
}

/// The windows and what is taken of each.
struct Windows {
    edges: Vec<f64>,
    /// How many seconds of each were recorded.
    recorded: Vec<f64>,
}

impl Windows {
    /// Gives the part of `span` in each window to `add`.
    fn split(&self, span: [f64; 2], mut add: impl FnMut(usize, f64)) {
        let first = self.edges.partition_point(|e| *e <= span[0]).max(1) - 1;
        for (at, edges) in self.edges.windows(2).enumerate().skip(first) {
            if edges[0] >= span[1] {
                break;
            }
            let part = edges[1].min(span[1]) - edges[0].max(span[0]);
            if part > 0.0 {
                add(at, part);
            }
        }
    }
}

impl BusLoad {
    /// The `frames` of `owners` on a bus watched over `span` in seconds.
    pub fn new(
        owners: impl IntoIterator<Item = impl Into<String>>,
        frames: Vec<Frame>,
        span: [f64; 2],
    ) -> Self {
        Self {
            owners: owners.into_iter().map(Into::into).collect(),
            frames,
            span,
            window: None,
            missing: Vec::new(),
        }
    }

    /// With each load over a window of `length` seconds.
    #[must_use]
    pub fn window(mut self, length: f64) -> Self {
        self.window = Some(length);
        self
    }

    /// With stretches that were not recorded.
    #[must_use]
    pub fn missing(mut self, stretches: Vec<[f64; 2]>) -> Self {
        self.missing = stretches;
        self
    }

    fn check(&self) -> Result<(), ProtocolError> {
        count("frames", self.frames.len(), [0, FRAMES_MAX])?;
        count("owners", self.owners.len(), [0, OWNERS_MAX])?;
        count(
            "stretches not recorded",
            self.missing.len(),
            [0, WINDOWS_MAX],
        )?;
        let longest = self.owners.iter().map(String::len).max().unwrap_or(0);
        count("bytes in a name", longest, [0, TEXT_MAX])?;
        let [from, to] = self.span;
        if Span::new(from, to).is_none() {
            return Err(ProtocolError::Setting("the time watched has no length"));
        }
        if self.window.is_some_and(|w| !(w > 0.0 && w.is_finite())) {
            return Err(ProtocolError::Setting("the window is not above 0"));
        }
        stretches("frame", self.frames.iter().map(|f| f.span))?;
        let is_unknown = |f: &Frame| f.owner >= self.owners.len();
        if let Some(at) = self.frames.iter().position(is_unknown) {
            return Err(ProtocolError::Unknown { what: "frame", at });
        }
        stretches("stretch not recorded", self.missing.iter().copied())?;
        let is_apart = |w: &[[f64; 2]]| w[0][1] <= w[1][0];
        if let Some(at) = self.missing.windows(2).position(|w| !is_apart(w)) {
            let what = "stretch not recorded";
            return Err(ProtocolError::Order { what, at: at + 1 });
        }
        Ok(())
    }

    fn windows(&self) -> Result<(Windows, f64), ProtocolError> {
        let [from, to] = self.span;
        let window = self
            .window
            .unwrap_or_else(|| round_up((to - from) / WINDOWS));
        // a last window that only rounding makes is none
        let windows = ceil((to - from) / window - 1e-6).max(1.0);
        if windows > WINDOWS_MAX as f64 {
            let (what, max) = ("windows", WINDOWS_MAX);
            let got = windows as usize;
            return Err(ProtocolError::TooMany { what, got, max });
        }
        let inner = (0..windows as usize).map(|k| from + k as f64 * window);
        let edges: Vec<f64> = inner.chain([to]).collect();
        let recorded = edges.windows(2).map(|e| e[1] - e[0]).collect();
        let mut all = Windows { edges, recorded };
        let mut lost = vec![0.0; all.recorded.len()];
        for stretch in &self.missing {
            all.split(*stretch, |at, part| lost[at] += part);
        }
        for (recorded, lost) in all.recorded.iter_mut().zip(lost) {
            // what rounding leaves of a window is nothing
            let left = *recorded - lost;
            *recorded = if left > *recorded * 1e-9 { left } else { 0.0 };
        }
        Ok((all, window))
    }

    /// The part of each frame within the time watched, without what an earlier one has taken.
    fn taken(&self) -> impl Iterator<Item = (usize, [f64; 2])> + '_ {
        let [from, to] = self.span;
        let mut end = from;
        self.frames.iter().filter_map(move |f| {
            let span = [f.span[0].max(end), f.span[1].min(to)];
            end = end.max(span[1]);
            (span[1] > span[0]).then_some((f.owner, span))
        })
    }

    /// How many seconds two frames claim at once.
    fn overlap(&self) -> f64 {
        let [from, to] = self.span;
        let whole = self.frames.iter();
        let whole: f64 = whole
            .map(|f| (f.span[1].min(to) - f.span[0].max(from)).max(0.0))
            .sum();
        let taken: f64 = self.taken().map(|(_, [a, b])| b - a).sum();
        let over = whole - taken;
        if over > whole * 1e-9 { over } else { 0.0 }
    }

    /// The chart and what was read.
    pub fn draw(&self) -> Result<(Chart, LoadReading), ProtocolError> {
        self.check()?;
        let (windows, window) = self.windows()?;
        let all: f64 = windows.recorded.iter().sum();
        if all <= 0.0 {
            let (what, got, want) = ("recorded windows", 0, 1);
            return Err(ProtocolError::TooFew { what, got, want });
        }
        let owners = self.by_owner(all);
        let bars = self.bars(&windows, &owners);
        let peak = windows.peak(&bars, window);
        let mean = owners.iter().map(|o| o.share).sum::<f64>().min(1.0);
        let reading = LoadReading {
            window,
            mean,
            free: 1.0 - mean,
            peak,
            overlap: self.overlap(),
            missing: windows.edges[windows.edges.len() - 1] - windows.edges[0] - all,
            owners,
        };
        let layers = self.layers(windows, bars, &reading)?;
        let time = Axis::new("Time", "s");
        let time = Span::new(self.span[0], self.span[1]).map_or(time.clone(), |s| time.over(s));
        let load = Axis::new("Bus load", "%");
        let load = Span::new(0.0, 100.0).map_or(load.clone(), |s| load.over(s));
        let chart = Chart::new([Pane::new(Xy::new(time, load), layers)]);
        Ok((chart.notes(self.notes(&reading)), reading))
    }

    /// What each owner takes of `all` seconds, the most first.
    fn by_owner(&self, all: f64) -> Vec<OwnerLoad> {
        let none = |owner| OwnerLoad {
            owner,
            frames: 0,
            share: 0.0,
        };
        let mut owners: Vec<OwnerLoad> = (0..self.owners.len()).map(none).collect();
        for frame in &self.frames {
            owners[frame.owner].frames += 1;
        }
        for (owner, [a, b]) in self.taken() {
            owners[owner].share += (b - a) / all;
        }
        owners.retain(|o| o.frames > 0);
        owners.sort_by(|a, b| b.share.total_cmp(&a.share));
        owners
    }

    /// The part of each window that each of the largest owners takes, and the rest of them together at the end.
    fn bars(&self, windows: &Windows, owners: &[OwnerLoad]) -> Vec<Vec<f64>> {
        let named = owners.len().min(NAMED_MAX);
        let count = named + usize::from(owners.len() > named);
        let mut bar_of = vec![named; self.owners.len()];
        for (bar, owner) in owners.iter().take(named).enumerate() {
            bar_of[owner.owner] = bar;
        }
        let mut bars = vec![vec![0.0; windows.recorded.len()]; count];
        for (owner, span) in self.taken() {
            let bar = &mut bars[bar_of[owner]];
            windows.split(span, |at, part| bar[at] += part);
        }
        for bar in &mut bars {
            for (taken, recorded) in bar.iter_mut().zip(&windows.recorded) {
                *taken = if *recorded > 0.0 {
                    *taken / recorded
                } else {
                    f64::NAN
                };
            }
        }
        bars
    }

    fn layers(
        &self,
        windows: Windows,
        bars: Vec<Vec<f64>>,
        reading: &LoadReading,
    ) -> Result<Vec<Layer>, ProtocolError> {
        let percent = |share: f64| format!("{} %", short(share * 100.0, &Unit::none()));
        let mut layers = Vec::new();
        let mut below: Option<Bins> = None;
        let mut taken = vec![0.0; windows.recorded.len()];
        let count = bars.len();
        for (bar, shares) in bars.into_iter().enumerate() {
            let (name, look) = match reading.owners.get(bar).filter(|_| bar < NAMED_MAX) {
                Some(owner) => (self.owners[owner.owner].clone(), Look::series(bar as u8)),
                None => {
                    let rest = reading.owners.len() + 1 - count;
                    (format!("{rest} others"), Look::role(Role::Outline))
                }
            };
            let heights: Vec<f64> = shares.iter().map(|s| s * 100.0).collect();
            for (taken, height) in taken.iter_mut().zip(&heights) {
                *taken += height;
            }
            layers.push(stacked(&windows.edges, heights, name, look, &mut below)?);
        }
        if !self.missing.is_empty() {
            let stretches = self.missing.iter().map(|[a, b]| [[*a, 0.0], [*b, 100.0]]);
            let mark = Mark::Boxes(stretches.collect::<Vec<_>>().into());
            layers.push(Layer::new("not recorded", mark, Look::role(Role::Quiet)));
        }
        let look = Look::role(Role::Outline).dash(Dash::Dashed);
        let name = format!("mean {}", percent(reading.mean));
        layers.push(Layer::new(
            name,
            Mark::Rule(Rule::Y(reading.mean * 100.0)),
            look,
        ));
        // what is free stays empty, and says so where it is widest
        let whole =
            (0..taken.len()).filter(|at| windows.recorded[*at] >= reading.window * PEAK_FROM);
        if let Some(at) = whole.min_by(|a, b| taken[*a].total_cmp(&taken[*b])) {
            let middle = windows.edges[at].midpoint(windows.edges[at + 1]);
            let name = format!("free {}", percent(reading.free));
            let names = vec![Name::new([middle, taken[at].midpoint(100.0)], name)];
            layers.push(Layer::new("", Mark::Names(names), Look::role(Role::Quiet)));
        }
        if let Some(peak) = reading.peak {
            let at = [peak.span[0].midpoint(peak.span[1]), peak.share * 100.0];
            let name = Name::new(at, format!("peak {}", percent(peak.share)));
            let look = Look::role(Role::Outline);
            layers.push(Layer::new("", Mark::Names(vec![name]), look));
        }
        Ok(layers)
    }

    fn notes(&self, reading: &LoadReading) -> Vec<String> {
        let seconds = Unit::new("s");
        let mut notes = vec![format!(
            "Each load is over {}. The mean is over all the time recorded.",
            short(reading.window, &seconds),
        )];
        if reading.missing > 0.0 {
            let missing = short(reading.missing, &seconds);
            notes.push(format!("Not recorded: {missing}, neither taken nor free."));
        }
        if reading.overlap > 0.0 {
            notes.push(format!(
                "Two frames at once for {}, counted for the one that started first.",
                short(reading.overlap, &seconds)
            ));
        }
        notes
    }
}

impl Windows {
    fn peak(&self, bars: &[Vec<f64>], window: f64) -> Option<Peak> {
        let mut peak: Option<Peak> = None;
        for (at, recorded) in self.recorded.iter().enumerate() {
            let share = bars.iter().map(|b| b[at]).sum::<f64>().min(1.0);
            let is_whole = *recorded >= window * PEAK_FROM;
            if is_whole && share > peak.map_or(0.0, |p| p.share) {
                let span = [self.edges[at], self.edges[at + 1]];
                peak = Some(Peak { span, share });
            }
        }
        peak
    }
}

/// Bars on those below, which they become.
fn stacked(
    edges: &[f64],
    heights: Vec<f64>,
    name: String,
    look: Look,
    below: &mut Option<Bins>,
) -> Result<Layer, ProtocolError> {
    let own = Bins::new(edges.to_vec(), heights.clone())?;
    let bins = match below.as_ref() {
        Some(below) => {
            let tops = (0..below.len())
                .map(|row| below.base(row) + below.bin(row).map_or(f64::NAN, |(_, height)| height));
            own.with_base(tops.collect::<Vec<f64>>())?
        }
        None => own,
    };
    *below = Some(bins.clone());
    let grow = Grow::Up;
    Ok(Layer::new(name, Mark::Bars { bins, grow }, look))
}
