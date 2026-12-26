//! The kinds of `ve_chart_kinds::timing`.

use ve_chart_kinds::Value;
use ve_chart_kinds::timing::{
    Bathtub, BitClock, Clock, EdgeTiming, Eye, Mask, Quantity, TimingError,
};
use ve_chart_kinds::ve_chart::Chart;

use crate::picture::picture;

const PS: f64 = 1e-12;
const NS: f64 = 1e-9;

/// The same numbers in every run (xorshift64*).
struct Random(u64);

impl Random {
    /// Even between 0 and 1, neither of them.
    fn even(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let bits = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11;
        (bits as f64 + 0.5) / (1u64 << 53) as f64
    }

    /// Normal, of deviation 1 (Box and Muller).
    fn normal(&mut self) -> f64 {
        let r = (-2.0 * libm::log(self.even())).sqrt();
        r * libm::cos(std::f64::consts::TAU * self.even())
    }

    fn bit(&mut self) -> bool {
        self.even() < 0.5
    }
}

fn near(got: f64, want: f64, off: f64) {
    assert!((got - want).abs() <= off, "{got} is not {want} ± {off}");
}

/// Within four of its own standard errors, and those at most `share` of it.
fn within(got: Value, want: f64, share: f64) {
    let error = got.error.expect("enough data for an error");
    near(got.value, want, 4.0 * error);
    assert!(
        error < share * want.abs(),
        "{error} is a loose error of {want}"
    );
}

/// A clock of `period` with `late` for the lateness of each edge.
fn clock(count: usize, period: f64, mut late: impl FnMut(usize) -> f64) -> Vec<f64> {
    (0..count).map(|i| i as f64 * period + late(i)).collect()
}

fn bits(count: usize, random: &mut Random) -> Vec<bool> {
    (0..count).map(|_| random.bit()).collect()
}

#[test]
fn four_edges_by_hand() {
    // the line through 0, 1.1, 1.9, 3.0 has the slope 4.9 / 5
    let r = EdgeTiming::new([0.0, 1.1, 1.9, 3.0]).read().unwrap();
    near(r.period.value, 0.98, 1e-12);
    let late = &r.track(Quantity::Error).values;
    for (got, want) in late.iter().zip([-0.03, 0.09, -0.09, 0.03]) {
        near(*got, want, 1e-12);
    }
    // two numbers fitted to four edges
    near(r.error.rms.value, (0.018f64 / 2.0).sqrt(), 1e-12);
    near(r.error.peak_to_peak(), 0.18, 1e-12);
    let period = r.period_jitter.unwrap();
    near(period.mean.value, 1.0, 1e-12);
    near(period.rms.value, (0.06f64 / 2.0).sqrt(), 1e-12);
    let change = r.cycle_to_cycle.unwrap();
    near(change.rms.value, 0.3, 1e-12);
    near(change.largest(), 0.3, 1e-12);
    assert_eq!(r.period.error, None, "four edges tell no error");
}

#[test]
fn jitter_put_in_comes_out() {
    // independent jitter of each edge: a period has √2 of it, the change of a period √6
    let (period, sigma) = (10.0 * NS, 5.0 * PS);
    let mut random = Random(1);
    let edges = clock(20_000, period, |_| sigma * random.normal());
    let r = EdgeTiming::new(edges).read().unwrap();
    within(r.period, period, 1e-6);
    within(r.error.rms, sigma, 0.01);
    within(r.period_jitter.unwrap().rms, sigma * 2f64.sqrt(), 0.015);
    within(r.cycle_to_cycle.unwrap().rms, sigma * 6f64.sqrt(), 0.015);
    assert_eq!([r.runs, r.skipped], [1, 0]);
}

#[test]
fn errors_are_as_large_as_they_say() {
    // two standard errors hold 95 of 100, a little less with an error told from 20 blocks
    let (period, sigma) = (1.0, 0.01);
    let mut held = [0; 4];
    for seed in 1..=200 {
        let mut random = Random(seed * 7919);
        let edges = clock(1000, period, |_| sigma * random.normal());
        let r = EdgeTiming::new(edges).read().unwrap();
        let read = [
            (r.period, period),
            (r.error.rms, sigma),
            (r.period_jitter.unwrap().rms, sigma * 2f64.sqrt()),
            (r.cycle_to_cycle.unwrap().rms, sigma * 6f64.sqrt()),
        ];
        for (count, (got, want)) in held.iter_mut().zip(read) {
            *count += usize::from((got.value - want).abs() < 2.0 * got.error.unwrap());
        }
    }
    assert!(
        held.iter().all(|n| (180..=198).contains(n)),
        "{held:?} of 200"
    );
}

#[test]
fn a_sine_disturbs_by_its_own_measure() {
    // of amplitude a: a/√2 over time; the period changes by 2a·sin(π f T)
    let (period, a, turns) = (10.0 * NS, 20.0 * PS, 1.0 / 25.0);
    let wave = |i: usize| a * libm::sin(std::f64::consts::TAU * turns * i as f64);
    let r = EdgeTiming::new(clock(10_000, period, wave)).read().unwrap();
    near(r.error.rms.value, a / 2f64.sqrt(), 1e-3 * a);
    let change = 2.0 * a * libm::sin(std::f64::consts::PI * turns);
    near(
        r.period_jitter.unwrap().rms.value,
        change / 2f64.sqrt(),
        1e-3 * a,
    );
}

#[test]
fn data_have_edges_where_bits_change() {
    let (bit, sigma) = (1.0 * NS, 8.0 * PS);
    let mut random = Random(5);
    let data = bits(20_000, &mut random);
    let edges: Vec<f64> = (1..data.len())
        .filter(|i| data[*i] != data[i - 1])
        .map(|i| i as f64 * bit + sigma * random.normal())
        .collect();
    let span = data.len();
    let count = edges.len();
    // the time of a bit told 2 % wrong
    let timing = EdgeTiming::new(edges).clock(Clock::Near(1.02 * bit));
    let r = timing.read().unwrap();
    within(r.period, bit, 1e-5);
    within(r.error.rms, sigma, 0.015);
    assert!(r.skipped + count > span - 20, "{} + {count}", r.skipped);
    near(Bathtub::of(&r).edges_a_bit, 0.5, 0.02);
}

#[test]
fn a_pause_starts_the_clock_anew_and_a_missing_edge_does_not() {
    let mut edges = clock(50, 1.0, |_| 0.0);
    edges.remove(20);
    edges.extend(clock(50, 1.0, |_| 0.0).iter().map(|t| t + 1000.3));
    let r = EdgeTiming::new(edges.clone()).read().unwrap();
    assert_eq!([r.runs, r.skipped], [2, 1]);
    near(r.period.value, 1.0, 1e-12);
    near(r.error.rms.value, 0.0, 1e-12);
    assert_eq!(r.track(Quantity::Error).breaks, [49]);
    // no period over the missing edge or the pause: 48 less 1, and 49
    let period = r.track(Quantity::Period);
    assert_eq!(period.values.len(), 47 + 49);
    assert!(period.values.iter().all(|v| (v - 1.0).abs() < 1e-9));
    assert_eq!(period.breaks, [47]);
    assert_eq!(edges[period.edges[47]], 1001.3);
    // and no change over them: 18 + 27 + 48
    let change = r.track(Quantity::CycleToCycle);
    assert_eq!(change.values.len(), 18 + 27 + 48);
    assert_eq!(change.breaks, [45]);
}

#[test]
fn no_line_crosses_a_pause_however_many_there_are() {
    use ve_chart_kinds::ve_chart::Mark;
    let bursts = |count: usize| {
        let edges = (0..count * 3).map(|i| i as f64 + 200.0 * (i / 3) as f64);
        let r = EdgeTiming::new(edges.collect::<Vec<_>>())
            .clock(Clock::Near(1.0))
            .read()
            .unwrap();
        assert_eq!(r.runs, count);
        let chart = r.chart(Quantity::Error).unwrap();
        chart.panes[0].layers[1].mark.clone()
    };
    assert!(matches!(bursts(100), Mark::Line(s) if s.gaps().len() == 99));
    assert!(matches!(bursts(10_002), Mark::Points(_)));
}

#[test]
fn edges_that_make_no_clock_are_refused() {
    let read = |edges: &[f64]| EdgeTiming::new(edges).read().unwrap_err();
    assert_eq!(read(&[0.0, 1.0, 1.0, 2.0]), TimingError::Order { at: 2 });
    assert_eq!(
        read(&[0.0, f64::NAN, 1.0, 2.0]),
        TimingError::NotFinite { at: 1 }
    );
    assert!(matches!(
        read(&[0.0, 1.0]),
        TimingError::TooFew { got: 2, .. }
    ));
    let glitch = [0.0, 1.0, 2.0, 2.2, 3.0, 4.0, 5.0];
    assert!(matches!(read(&glitch), TimingError::OffGrid { at: 3, .. }));
    // seconds since 1970 have steps of 0.2 µs
    let late = clock(100, 1e-6, |_| 1.8e9);
    assert_eq!(read(&late), TimingError::Resolution);
}

/// Bits as a signal of 0 and 3.3 V with edges of 0.2 bits, 20 samples a bit, noise, and jitter of the edges.
struct Signal {
    data: Vec<bool>,
    values: Vec<f64>,
}

const BIT: f64 = 1e-6;
const SAMPLES: usize = 20;

impl Signal {
    fn new(count: usize, noise: f64, jitter: f64, random: &mut Random) -> Self {
        let data = bits(count, random);
        let late: Vec<f64> = (0..count).map(|_| jitter * random.normal()).collect();
        let level = |b: bool| if b { 3.3 } else { 0.0 };
        let values = (0..count * SAMPLES).map(|row| {
            let t = row as f64 / SAMPLES as f64;
            // the nearest start of a bit
            let k = t.round() as usize;
            let part = if k == 0 || k >= count {
                1.0
            } else {
                ((t - k as f64 - late[k]) / 0.2 + 0.5).clamp(0.0, 1.0)
            };
            let after = level(data[k.min(count - 1)]);
            let before = if k == 0 { after } else { level(data[k - 1]) };
            before + (after - before) * part + noise * random.normal()
        });
        let values = values.collect();
        Self { data, values }
    }

    fn eye(&self, clock: BitClock) -> Eye {
        Eye::new(0.0, BIT / SAMPLES as f64, self.values.clone(), clock)
    }
}

const KNOWN: BitClock = BitClock::Known {
    start: 0.0,
    period: BIT,
};

fn mask() -> Mask {
    Mask::hexagon([0.2, 0.8], [0.35, 0.65], [0.9, 2.4])
}

#[test]
fn an_eye_reads_the_levels_and_edges_put_in() {
    let (noise, jitter) = (0.05, 0.01);
    let signal = Signal::new(4000, noise, jitter, &mut Random(3));
    let r = signal.eye(BitClock::Recovered(1.01 * BIT)).read().unwrap();
    within(r.period, BIT, 1e-5);
    let [zero, one] = r.levels.clone().map(|l| l.unwrap().spread);
    near(zero.mean.value, 0.0, 4.0 * zero.mean.error.unwrap());
    within(one.mean, 3.3, 0.001);
    within(zero.rms, noise, 0.05);
    within(one.rms, noise, 0.05);
    let opening = r.opening.unwrap();
    within(opening.height, 3.3 - 6.0 * noise, 0.01);
    assert!(opening.seen < 3.3 - 4.0 * noise && opening.seen > 3.3 - 9.0 * noise);
    // noise n on an edge of slope 3.3 V in 0.2 bits moves it too
    let crossings = r.crossings.unwrap();
    let least = jitter * BIT;
    let rms = crossings.spread.rms.value;
    assert!(rms > 0.98 * least && rms < 1.1 * least, "{rms}");
    near(crossings.width.value, r.period.value - 6.0 * rms, 1e-18);
}

/// Pushes the level in the middle of bit `at` to the middle of the eye.
fn spoil(signal: &mut Signal, at: usize) {
    signal.values[at * SAMPLES + SAMPLES / 2] = 1.6;
}

#[test]
fn each_hit_leads_to_its_bit() {
    let mut signal = Signal::new(500, 0.02, 0.005, &mut Random(11));
    let spoilt = [37, 38, 401];
    spoilt.iter().for_each(|at| spoil(&mut signal, *at));
    let clocks = [
        KNOWN,
        BitClock::Recovered(BIT),
        BitClock::Sampled((0..500).map(|i| (f64::from(i) + 0.5) * BIT).collect()),
    ];
    for clock in clocks {
        let r = signal.eye(clock.clone()).mask(mask()).read().unwrap();
        let found = r.mask.as_ref().unwrap();
        assert_eq!(found.failed, 3, "{clock:?}");
        assert!(found.tested >= 490 && found.tested <= 500);
        for (hit, at) in found.hits.iter().zip(spoilt) {
            let start = r.bits[hit.bit];
            near(start, at as f64 * BIT, 0.02 * BIT);
            near(hit.time, (at as f64 + 0.475) * BIT, 0.05 * BIT);
            near(hit.time, start + hit.place * BIT, 1e-12);
            // on the way from the right level into the mask
            let border = if signal.data[at] { 2.4 } else { 0.9 };
            near(hit.level, border, 1e-6);
        }
    }
}

#[test]
fn a_mask_without_a_hit_gives_a_limit() {
    let signal = Signal::new(1000, 0.02, 0.005, &mut Random(4));
    let r = signal.eye(KNOWN).mask(mask()).read().unwrap();
    let found = r.mask.unwrap();
    assert_eq!(
        [found.tested, found.failed],
        [999, 0],
        "the last bit has no end"
    );
    near(found.below().unwrap(), 0.003, 1e-5);
}

#[test]
fn bits_with_missing_samples_are_left_out() {
    let mut signal = Signal::new(100, 0.02, 0.005, &mut Random(4));
    signal.values[50 * SAMPLES + 3] = f64::NAN;
    let r = signal.eye(KNOWN).read().unwrap();
    assert_eq!([r.bits.len(), r.left_out], [98, 1]);
    assert!(r.bits.iter().all(|t| (t / BIT - 50.0).abs() > 0.5));
}

#[test]
fn signals_that_make_no_eye_are_refused() {
    let mut random = Random(9);
    let noise: Vec<f64> = (0..5000).map(|_| random.normal()).collect();
    let read = |values: Vec<f64>, period| {
        let clock = BitClock::Known { start: 0.0, period };
        Eye::new(0.0, 1.0, values, clock).read().unwrap_err()
    };
    assert_eq!(read(noise, 10.0), TimingError::OneLevel);
    assert_eq!(read(vec![1.0; 100], 10.0), TimingError::OneLevel);
    let square: Vec<f64> = (0..100).map(|i| f64::from(i / 3 % 2)).collect();
    assert_eq!(
        read(square.clone(), 3.0),
        TimingError::Coarse { samples: 3.0 }
    );
    // nanoseconds since 1970
    let clock = BitClock::Recovered(10.0 * NS);
    let late = Eye::new(1.8e9, NS, square, clock).read();
    assert_eq!(late.unwrap_err(), TimingError::Resolution);
}

/// How far out a share `p` of a normal distribution lies, from tables.
const Z_1E12: f64 = 7.034_484;
const Z_2E12: f64 = 6.937_36;

#[test]
fn random_jitter_alone_takes_fourteen_deviations() {
    let sigma = 3.0 * PS;
    let mut random = Random(21);
    let late: Vec<f64> = (0..50_000).map(|_| sigma * random.normal()).collect();
    let tub = Bathtub::new(late, 100.0 * PS).edges_a_bit(1.0);
    let margin = tub.read().unwrap().margin.unwrap();
    within(margin.total, 2.0 * Z_1E12 * sigma, 0.05);
    within(margin.open, 100.0 * PS - 2.0 * Z_1E12 * sigma, 0.05);
}

/// Edges half early and half late by `apart` / 2, with random jitter.
fn two_places(count: usize, apart: f64, sigma: f64, random: &mut Random) -> Vec<f64> {
    let side = |random: &mut Random| if random.bit() { 0.5 } else { -0.5 };
    (0..count)
        .map(|_| side(random) * apart + sigma * random.normal())
        .collect()
}

#[test]
fn both_kinds_of_jitter_are_told_apart() {
    let (sigma, apart) = (2.0 * PS, 20.0 * PS);
    let late = two_places(50_000, apart, sigma, &mut Random(8));
    let r = Bathtub::new(late, 200.0 * PS)
        .edges_a_bit(1.0)
        .read()
        .unwrap();
    let margin = r.margin.clone().unwrap();
    within(margin.random, sigma, 0.05);
    within(margin.bounded, apart, 0.05);
    // half of the edges in each place: a share of 2·10⁻¹² of its own
    within(margin.total, apart + 2.0 * Z_2E12 * sigma, 0.05);
    // at the middle of the late half: a quarter of the edges is later
    near(r.counted(apart / 2.0), 0.25, 0.01);
    near(r.fitted(apart / 2.0).unwrap(), 0.25, 0.01);
    assert_eq!(r.counted(100.0 * PS), 0.0);
    let far = r.fitted(apart / 2.0 + Z_2E12 * sigma).unwrap();
    assert!(far > 0.2e-12 && far < 5e-12, "{far}");
}

#[test]
fn errors_of_the_margin_are_as_large_as_they_say() {
    let (sigma, apart) = (1.0, 6.0);
    let mut held = 0;
    for seed in 1..=60 {
        let late = two_places(10_000, apart, sigma, &mut Random(seed * 104_729));
        let r = Bathtub::new(late, 100.0).edges_a_bit(1.0).read().unwrap();
        let total = r.margin.unwrap().total;
        let want = apart + 2.0 * Z_2E12 * sigma;
        held += usize::from((total.value - want).abs() < 2.0 * total.error.unwrap());
    }
    assert!((51..=60).contains(&held), "{held} of 60");
}

#[test]
fn what_cannot_be_extrapolated_is_not() {
    let mut random = Random(2);
    let mut late = |count: usize| -> Vec<f64> { (0..count).map(|_| random.even()).collect() };
    let read = |late: Vec<f64>| Bathtub::new(late, 10.0).read().unwrap();
    // even between two ends, no random jitter
    let r = read(late(50_000));
    assert_eq!(r.margin, Err(TimingError::NotRandom));
    assert_eq!(r.fitted(0.5), None);
    near(r.counted(0.5), 0.25, 0.01);
    assert!(matches!(
        read(late(999)).margin,
        Err(TimingError::TooFew { got: 999, .. })
    ));
    // a counter of few steps
    let steps = late(50_000).iter().map(|v| (v * 3.0).floor()).collect();
    assert_eq!(read(steps).margin, Err(TimingError::Resolution));
}

fn eye_chart(spoilt: &[usize]) -> Chart {
    let mut signal = Signal::new(1000, 0.06, 0.02, &mut Random(17));
    spoilt.iter().for_each(|at| spoil(&mut signal, *at));
    signal
        .eye(BitClock::Recovered(BIT))
        .mask(mask())
        .draw()
        .unwrap()
        .0
}

fn tub_chart(count: usize) -> Chart {
    let late = two_places(count, 12.0 * PS, 2.0 * PS, &mut Random(8));
    Bathtub::new(late, 100.0 * PS).draw().unwrap().0
}

#[test]
fn edge_timing_has_its_picture() {
    let mut random = Random(6);
    let wave = |i: usize| 6.0 * PS * libm::sin(i as f64 / 40.0);
    let mut edges = clock(1500, 10.0 * NS, |i| wave(i) + 3.0 * PS * random.normal());
    edges.drain(600..700);
    let timing = EdgeTiming::new(edges);
    for (name, quantity) in [
        ("edge_error", Quantity::Error),
        ("edge_period", Quantity::Period),
        ("edge_cycle", Quantity::CycleToCycle),
    ] {
        let (chart, r) = timing.clone().show(quantity).draw().unwrap();
        assert_eq!(r.runs, 2);
        picture(name, &chart, [480.0, 260.0]);
    }
    let still = EdgeTiming::new(clock(100, 1.0, |_| 0.0)).read().unwrap();
    picture(
        "edge_still",
        &still.chart(Quantity::Error).unwrap(),
        [480.0, 260.0],
    );
}

#[test]
fn a_reading_that_is_missing_says_why_in_the_picture() {
    // every second edge missing: no two periods follow each other
    let edges = [0.0, 1.0, 3.0, 4.0, 6.0, 7.0, 9.0, 10.0];
    let timing = EdgeTiming::new(edges).clock(Clock::Near(1.0));
    let r = timing.read().unwrap();
    let why = r.cycle_to_cycle.clone().unwrap_err();
    assert_eq!(why.to_string(), "0 pairs of periods, at least 2 needed");
    picture(
        "edge_why",
        &r.chart(Quantity::CycleToCycle).unwrap(),
        [480.0, 260.0],
    );
}

#[test]
fn an_eye_has_its_picture() {
    picture("eye_clean", &eye_chart(&[]), [480.0, 320.0]);
    picture("eye_hits", &eye_chart(&[100, 333]), [480.0, 320.0]);
}

#[test]
fn a_bathtub_has_its_picture() {
    picture("bathtub", &tub_chart(20_000), [480.0, 320.0]);
    picture("bathtub_why", &tub_chart(500), [480.0, 320.0]);
}
