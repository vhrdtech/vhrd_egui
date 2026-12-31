//! Which level of a ruler has labels, what they say, and where they stand.

use crate::FloatSecs;
use crate::comb::{Run, Steps};
use crate::exact::Instant;
use crate::fit::{
    CROSSING_SPANS_MAX, CROSSING_STEPS_MAX, LINE_PX, LabelFit, Orientation, SLOT_GAP, label_alpha,
};
use crate::ladder::{Level, Rung, nests};
use crate::text::{dmy_label, split_prefix};

/// Spans already taken on one line of the ruler, to keep labels apart.
#[derive(Debug, Default)]
pub struct Slots(Vec<(f64, f64)>);

impl Slots {
    /// Whether `a..b` keeps clear of every slot.
    pub fn free(&self, a: f64, b: f64) -> bool {
        self.0
            .iter()
            .all(|(x, y)| b + SLOT_GAP <= *x || a >= *y + SLOT_GAP)
    }

    /// Takes `a..b`.
    pub fn take(&mut self, a: f64, b: f64) {
        self.0.push((a, b));
    }

    /// How many are taken.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// Whether `a..b` keeps clear of the first `hard` slots.
    fn free_of(&self, a: f64, b: f64, hard: usize) -> bool {
        self.0
            .iter()
            .take(hard)
            .all(|(x, y)| b + SLOT_GAP <= *x || a >= *y + SLOT_GAP)
    }

    /// Points from `a..b` to the nearest of the first `hard` slots, past the gap kept from them.
    fn clearance(&self, a: f64, b: f64, hard: usize) -> f64 {
        self.0
            .iter()
            .take(hard)
            .map(|(x, y)| {
                if b <= *x {
                    *x - b - SLOT_GAP
                } else {
                    a - *y - SLOT_GAP
                }
            })
            .fold(f64::INFINITY, f64::min)
    }
}

/// How one scale's labels read.
pub struct LabelSpec<'a> {
    /// The label of instant `t` at a level of `rung`; `None` where it cannot be written.
    pub text: &'a dyn Fn(Instant, Rung) -> Option<String>,
    /// The wall scale: labels leave out the prefix they share, and an edge label names the tick the window starts in.
    pub wall: Option<WallSpec<'a>>,
    /// The longest label of a rung, for a scale that is not the wall's and knows it.
    pub longest: Option<&'a dyn Fn(Rung) -> Option<String>>,
    /// Lines of a label, for the vertical fit.
    pub lines: usize,
    /// Room across a vertical ruler.
    pub room_v: f64,
}

/// What the wall scale adds to its labels.
#[derive(Clone, Copy)]
pub struct WallSpec<'a> {
    /// The full text of an instant, exact where its decimal terminates: the edge label's.
    pub exact: &'a dyn Fn(Instant) -> String,
    /// The window's start, rounded down to the grid's unit.
    pub start: Instant,
    /// Labels and texts are ISO; each label is written day, month, year past its prefix ([dmy_label]).
    pub dmy: bool,
    /// Instants before the clock's zero read with a sign, as on a clock without a calendar.
    pub signed: bool,
    /// The wall instant of the clock's tick 0: the scale's instants are the clock's shifted by it.
    pub zero: Instant,
}

impl WallSpec<'_> {
    /// `label`, ISO past the ISO `prefix`, as the scale writes it.
    fn style(&self, prefix: &str, label: &str) -> String {
        if self.dmy {
            dmy_label(prefix, label)
        } else {
            label.to_owned()
        }
    }
}

/// A label before placement.
#[derive(Debug, Clone)]
pub struct LabelAt {
    pub at: Instant,
    pub along: f64,
    pub text: String,
    pub bold: bool,
    /// Its run's fade.
    pub fade: f64,
}

/// The edge label: the tick the window starts in, past `prefix`, the ticks' prefix or one of its own.
#[derive(Debug, Clone)]
pub struct Edge {
    pub label: LabelAt,
    pub prefix: String,
}

/// Labels of the chosen level, before placement, and the edge label for when none of them is placed.
pub struct Labelled {
    pub ticks: Vec<LabelAt>,
    pub edge: Option<Edge>,
    pub prefix: String,
    /// The labelled level's rung.
    pub level: Option<Rung>,
}

/// `full` past the prefix it shares with nothing else, which keeps [SUFFIX_MIN_CHARS] characters.
fn own_split(full: &str) -> (String, String) {
    let (prefix, cut) = split_prefix(std::slice::from_ref(&full.to_owned()));
    (prefix, full.chars().skip(cut).collect())
}

/// `span` to six significant digits: as a window follows an edge, rounding to the clock's ticks moves its length by a
/// tick from one frame to the next, and a round length (20 spans of 3 s are a minute) must not cross a rung by it.
fn steady_span(span: FloatSecs) -> FloatSecs {
    let s = span.get();
    if !(s.is_finite() && s > 0.0) {
        return span;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the decimal exponent of an f64"
    )]
    let digits = 5 - s.log10().floor() as i32;
    // a power of ten of a positive exponent is exact up to 10^22, so round lengths come out as they are written
    FloatSecs::of(if digits >= 0 {
        let ten = 10f64.powi(digits);
        (s * ten).round() / ten
    } else {
        let ten = 10f64.powi(-digits);
        (s / ten).round() * ten
    })
}

/// Chooses the finest level whose labels fit and writes them: a wall label's sample is the window start past the
/// prefix it shares with the window end; another scale's is [LabelSpec::longest]. A wall scale also gets an edge label naming the
/// clock tick the window starts in, in full, for when no labelled tick is placed: below the finest level, where no
/// level's labels fit across a vertical ruler, or where none of them finds room.
pub fn label_level(runs: &[Run], st: &Steps, spec: &LabelSpec, fit: &LabelFit) -> Option<Labelled> {
    let (first, last) = (runs.first()?.lo, runs.last()?.hi);
    let g = st.grid;
    // the wall sample: windows of this span across the boundary of each rung whose period holds at most
    // CROSSING_SPANS_MAX spans, near both ends of the clock's ticks, where counts that grow (hours since a free
    // origin, years) are widest; the longest label of their steps past the prefix they share. What the fit measures
    // depends on the scale, the room and the clock, never on where the window sits
    let span = steady_span(g.between(last, first));
    let zero = Instant { sec: 0, sub: 0 };
    let half = g.offset(zero, span / 2.0, false);
    let whole = g.offset(zero, span, false);
    let beyond = st
        .ladder
        .iter()
        .find(|r| r.nominal().get() > span.get() * CROSSING_SPANS_MAX);
    let wall_zero = spec.wall.map_or(zero, |w| w.zero);
    let (clock_lo, clock_hi) = (
        g.add(g.tick(i64::MIN), wall_zero),
        g.add(g.tick(i64::MAX), wall_zero),
    );
    #[expect(clippy::cast_precision_loss, reason = "a small count of steps")]
    let steps = CROSSING_STEPS_MAX as f64 + 2.0;
    let windows: Vec<(Instant, Instant)> = st
        .ladder
        .iter()
        .filter(|r| {
            r.nominal().get() > span.get() && r.nominal().get() <= span.get() * CROSSING_SPANS_MAX
        })
        .flat_map(|r| {
            let back = g.offset(zero, r.nominal() * steps + span, false);
            [g.add(clock_lo, back), g.sub(clock_hi, back)].map(|a| (*r, a))
        })
        .map(|(r, a)| {
            // a boundary of this rung that is none of the first rung past the range: a longer one is crossed in
            // so few places that sampling it would hang on where it is
            let mut b = r.floor(a, st.origin, g);
            for _ in 0..CROSSING_STEPS_MAX {
                if beyond.is_none_or(|x| x.floor(b, st.origin, g) != b) {
                    break;
                }
                b = r.next(b, g);
            }
            let from = g.sub(b, half);
            (from, g.add(from, whole))
        })
        .collect();
    let sample = |l: &Level| -> Option<String> {
        if let Some(w) = spec.wall {
            let mut longest: Option<String> = None;
            for (from, to) in windows.iter().copied().chain(
                [
                    (clock_lo, g.add(clock_lo, whole)),
                    (g.sub(clock_hi, whole), clock_hi),
                ]
                .into_iter()
                .filter(|_| windows.is_empty()),
            ) {
                let s0 = st.first(l.rung, from);
                let s1 = l.rung.floor(to, st.origin, g).max(s0);
                let ends = [(spec.text)(s0, l.rung)?, (spec.text)(s1, l.rung)?];
                let (p, cut) = split_prefix(&ends);
                for e in &ends {
                    let s = w.style(&p, &e.chars().skip(cut).collect::<String>());
                    if longest
                        .as_ref()
                        .is_none_or(|x| (fit.width)(x, false) < (fit.width)(&s, false))
                    {
                        longest = Some(s);
                    }
                }
            }
            longest
        } else if let Some(longest) = spec.longest {
            longest(l.rung)
        } else {
            // the longest of nine steps from the origin and the level's first and last steps in view: a device's
            // seconds since boot write longer than the steps near zero
            let mut t = st.origin;
            for _ in 0..9 {
                t = l.rung.next(t, g);
            }
            let ends = [t, st.first(l.rung, first), l.rung.floor(last, st.origin, g)];
            ends.iter()
                .filter_map(|t| (spec.text)(*t, l.rung))
                .max_by_key(|s| s.chars().count())
        }
    };
    // a window across zero, where the sign changes: its two sides share no prefix, so its labels read whole. Left
    // out, a level fit only for the shorter labels elsewhere overlapped there and lost every other label, in a phase
    // that flipped as the window slid. Only such a window weighs, and on the spacing alone: a window away
    // from zero keeps its finer level, a vertical ruler too narrow for them its labels elsewhere
    let across_zero = spec
        .wall
        .filter(|w| w.signed)
        .map(|_| (first, last))
        .filter(|(from, to)| *from < zero && zero < *to);
    let zero_fits = |l: &Level| {
        across_zero.is_none_or(|(from, to)| {
            let ends = [st.first(l.rung, from), l.rung.floor(to, st.origin, g)];
            ends.iter()
                .filter_map(|t| (spec.text)(*t, l.rung))
                .all(|s| l.spacing_px >= fit.need(&s, false, spec.lines))
        })
    };
    let fits = |l: &Level| {
        sample(l).is_some_and(|s| {
            l.spacing_px >= fit.need(&s, false, spec.lines)
                && fit.fits_across(&s, false, spec.room_v)
        }) && zero_fits(l)
    };
    // only levels drawn with the finest can be labelled
    let finest = st.levels.first().map(|l| l.rung);
    let level = st
        .levels
        .iter()
        .filter(|l| finest.is_none_or(|f| nests(f, l.rung)))
        .find(|l| fits(l))
        .copied();
    let mut ticks = Vec::new();
    if let Some(level) = level {
        let bold = st
            .ladder
            .iter()
            .skip(level.index + 1)
            .filter(|r| nests(level.rung, **r))
            .nth(1)
            .copied();
        for r in runs {
            let mut t = st.first(level.rung, r.lo);
            while t <= r.hi {
                if let Some(text) = (spec.text)(t, level.rung) {
                    let bold = bold.is_some_and(|b| b.holds(t, st.origin, g));
                    ticks.push(LabelAt {
                        at: t,
                        along: r.along(g, t),
                        text,
                        bold,
                        fade: r.fade,
                    });
                }
                t = level.rung.next(t, g);
            }
        }
    }
    let rung = level.map(|l| l.rung);
    let Some(wall) = spec.wall else {
        return level.map(|_| Labelled {
            ticks,
            edge: None,
            prefix: String::new(),
            level: rung,
        });
    };
    // a window starting outside the clock's ticks names its first or last tick
    let start = wall.start.clamp(clock_lo, clock_hi);
    let edge_at = g
        .tick_at(g.sub(start, wall.zero))
        .map(|k| g.add(g.tick(k), wall.zero));
    let edge_full = edge_at.map(|at| (at, (wall.exact)(at)));
    let own = |at: Instant, full: &str| {
        let (prefix, text) = own_split(full);
        let text = wall.style(&prefix, &text);
        Edge {
            label: LabelAt {
                at,
                along: 0.0,
                text,
                bold: false,
                fade: 1.0,
            },
            prefix,
        }
    };
    if ticks.is_empty() {
        let edge = edge_full.map(|(at, full)| own(at, &full));
        let prefix = edge.as_ref().map(|e| e.prefix.clone()).unwrap_or_default();
        return edge.is_some().then_some(Labelled {
            ticks,
            edge,
            prefix,
            level: rung,
        });
    }
    let full: Vec<String> = ticks.iter().map(|t| t.text.clone()).collect();
    let (prefix, cut) = split_prefix(&full);
    for t in &mut ticks {
        t.text = wall.style(&prefix, &t.text.chars().skip(cut).collect::<String>());
    }
    let edge = edge_full.map(|(at, full)| {
        match full
            .strip_prefix(prefix.as_str())
            .map(|r| wall.style(&prefix, r))
        {
            Some(rest) if !prefix.is_empty() && fit.fits_across(&rest, false, spec.room_v) => {
                Edge {
                    label: LabelAt {
                        at,
                        along: 0.0,
                        text: rest,
                        bold: false,
                        fade: 1.0,
                    },
                    prefix: prefix.clone(),
                }
            }
            _ => own(at, &full),
        }
    });
    Some(Labelled {
        ticks,
        edge,
        prefix,
        level: rung,
    })
}

/// Where labels may go: inside `0..len`, clear of `slots`, within `room_v` across a vertical ruler.
pub struct Room<'a> {
    pub len: f64,
    pub room_v: f64,
    pub lines: usize,
    pub slots: &'a mut Slots,
    /// The slots taken before any label of this line: labels fade as they near them.
    pub hard: usize,
    /// [`crate::fit::LABEL_FADE_PX`] or the input's.
    pub fade_px: f64,
}

/// A label in its place, centred on its tick along the axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    /// The instant it names.
    pub at: Instant,
    /// Points along the axis of its tick.
    pub along: f64,
    /// The text, past the prefix that all labels share.
    pub text: String,
    /// Bold: its tick is on the level two steps coarser than the labelled one.
    pub bold: bool,
    /// It names the tick the window starts in and sits at the start edge, `along` being its middle.
    pub edge: bool,
    /// Its opacity, 0 to 1, from where it is ([label_alpha]).
    pub alpha: f64,
}

/// Places labels where they fit, taking their room.
pub fn place(labelled: &Labelled, fit: &LabelFit, room: &mut Room) -> Vec<Label> {
    labelled
        .ticks
        .iter()
        .filter_map(|l| put(l, l.along, false, fit, room))
        .collect()
}

/// Places the edge label at the start edge if it fits.
pub fn place_edge(e: &Edge, fit: &LabelFit, room: &mut Room) -> Option<Label> {
    let along = 1.0 + half_along(&e.label.text, false, fit, room.lines);
    put(&e.label, along, true, fit, room)
}

/// Half a label's extent along the axis.
pub fn half_along(text: &str, bold: bool, fit: &LabelFit, lines: usize) -> f64 {
    match fit.orientation {
        Orientation::Horizontal => fit.size(text, bold) / 2.0,
        Orientation::Vertical => lines as f64 * fit.px(LINE_PX) / 2.0,
    }
}

/// Places `l` at `along` if it fits.
fn put(l: &LabelAt, along: f64, edge: bool, fit: &LabelFit, room: &mut Room) -> Option<Label> {
    let h = half_along(&l.text, l.bold, fit, room.lines);
    let (a, b) = (along - h, along + h);
    // the edge label shares its room with tick labels fading out there
    let free = if edge {
        room.slots.free_of(a, b, room.hard)
    } else {
        room.slots.free(a, b)
    };
    if a < 1.0 || b > room.len - 1.0 || !free || !fit.fits_across(&l.text, l.bold, room.room_v) {
        return None;
    }
    room.slots.take(a, b);
    let clear = (a - 1.0)
        .min(room.len - 1.0 - b)
        .min(room.slots.clearance(a, b, room.hard));
    let alpha = l.fade
        * if edge {
            1.0
        } else {
            label_alpha(clear, room.fade_px)
        };
    Some(Label {
        at: l.at,
        along,
        text: l.text.clone(),
        bold: l.bold,
        edge,
        alpha,
    })
}
