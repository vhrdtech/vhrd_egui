//! A comb of ticks over runs of exact time, each tick as long as its coarsest level.

use crate::exact::{Grid, Instant};
use crate::ladder::{Level, MAJOR_LEN, Rung, TICK_LEN_MAX, tick_len};

/// A stretch of the axis on which instants of one clock map linearly to points.
#[derive(Debug, Clone, Copy)]
pub struct Run {
    /// The first and last instant on it.
    pub lo: Instant,
    pub hi: Instant,
    /// An instant and its place, close to the run, so f64 keeps precision.
    pub base: Instant,
    pub base_along: f64,
    pub px_per_s: f64,
    /// The opacity of its ticks and labels: 1 on true time, `1 - closed` across a fold that is closing.
    pub fade: f64,
}

impl Run {
    /// Where `t` is, in points along the axis.
    pub fn along(&self, g: &Grid, t: Instant) -> f64 {
        self.base_along + g.between(t, self.base).get() * self.px_per_s
    }
}

/// One scale's steps: the clock's grid, its ladder, the levels drawn at this zoom, and the zero they count from.
#[derive(Clone, Copy)]
pub struct Steps<'a> {
    pub grid: &'a Grid,
    pub ladder: &'a [Rung],
    pub levels: &'a [Level],
    pub origin: Instant,
}

impl Steps<'_> {
    /// The first step of `rung` at or after `t`.
    pub fn first(&self, rung: Rung, t: Instant) -> Instant {
        let f = rung.floor(t, self.origin, self.grid);
        if f < t { rung.next(f, self.grid) } else { f }
    }
}

/// The most levels of [Lengths].
const LEVELS_MAX: usize = 8;

/// How long the ticks of a comb of even steps are: each as long as its coarsest level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lengths {
    /// Of how many of the finest steps a step of the level is made, and the length of its ticks; fine to coarse.
    levels: [(u64, f64); LEVELS_MAX],
    count: usize,
}

impl Lengths {
    /// Ticks of one level, `spacing_px` points apart.
    pub fn new(spacing_px: f64) -> Self {
        let mut levels = [(1, 0.0); LEVELS_MAX];
        levels[0].1 = tick_len(spacing_px);
        Self { levels, count: 1 }
    }

    /// With a coarser level of every `every`th tick, `spacing_px` points apart; `None` where its steps are no steps of
    /// the level before, and for one level too many.
    pub fn with(mut self, every: u64, spacing_px: f64) -> Option<Self> {
        let (before, _) = self.levels[self.count - 1];
        if every <= before || !every.is_multiple_of(before) || self.count == LEVELS_MAX {
            return None;
        }
        self.levels[self.count] = (every, tick_len(spacing_px));
        self.count += 1;
        Some(self)
    }

    /// A number for the tick `index` steps from the ruler's zero, small and never negative, from which [Self::at] counts
    /// on.
    pub fn phase(&self, index: i128) -> u64 {
        let (every, _) = self.levels[self.count - 1];
        index.rem_euclid(i128::from(every)) as u64
    }

    /// The length of the tick at `phase`.
    pub fn at(&self, phase: u64) -> f64 {
        let mut levels = self.levels[..self.count].iter().rev();
        let on = levels.find(|(every, _)| phase.is_multiple_of(*every));
        on.map_or(0.0, |(_, len)| *len)
    }
}

/// A tick of a comb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tick {
    /// Points along the axis.
    pub along: f64,
    /// Its length across the ruler, in points.
    pub len: f64,
    /// A main tick, [MAJOR_LEN] long or longer before the comb's scale.
    pub major: bool,
    /// Its opacity, 0 to 1: that of its run.
    pub alpha: f64,
}

/// Ticks of a comb at the ladder's steps, each as long as its coarsest level, scaled by `k`, given to `out` one by one.
pub fn comb(runs: &[Run], st: &Steps, k: f64, mut out: impl FnMut(Tick)) {
    let Some(fine) = st.levels.first() else {
        return;
    };
    let g = st.grid;
    // levels past the first at full length draw no longer ticks: leave them out
    let full = st
        .levels
        .iter()
        .position(|l| tick_len(l.spacing_px) >= TICK_LEN_MAX)
        .map_or(st.levels.len(), |i| i + 1);
    let st = &Steps {
        levels: st.levels.get(..full).unwrap_or(st.levels),
        ..*st
    };
    // fixed steps, each a whole number of the finest: a tick's length follows from its index
    let fixed = fine.rung.step_units(g).and_then(|sf| {
        let mut lengths = Lengths::new(fine.spacing_px);
        for l in &st.levels[1..] {
            let s = l.rung.step_units(g)?;
            let every = u64::try_from(s / sf).ok().filter(|_| s % sf == 0)?;
            lengths = lengths.with(every, l.spacing_px)?;
        }
        Some((sf, lengths))
    });
    for r in runs {
        let t0 = st.first(fine.rung, r.lo);
        if t0 > r.hi {
            continue;
        }
        if let Some((sf, lengths)) = &fixed
            && let (Some(span), Some(from)) =
                (g.units(g.sub(r.hi, t0)), g.units(g.sub(t0, st.origin)))
            && let Ok(n) = u64::try_from(span / sf + 1)
        {
            let phase = lengths.phase(from / sf);
            let (a0, step_px) = (r.along(g, t0), *sf as f64 / g.per_s() as f64 * r.px_per_s);
            for i in 0..n {
                let len = lengths.at(phase + i);
                out(Tick {
                    along: a0 + i as f64 * step_px,
                    len: len * k,
                    major: len >= MAJOR_LEN,
                    alpha: r.fade,
                });
            }
            continue;
        }
        let mut t = t0;
        while t <= r.hi {
            let spacing = st
                .levels
                .iter()
                .rev()
                .find(|l| l.rung.holds(t, st.origin, st.grid))
                .map_or(fine.spacing_px, |l| l.spacing_px);
            let len = tick_len(spacing);
            out(Tick {
                along: r.along(st.grid, t),
                len: len * k,
                major: len >= MAJOR_LEN,
                alpha: r.fade,
            });
            t = fine.rung.next(t, st.grid);
        }
    }
}
