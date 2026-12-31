//! The charts of the tests, from made data.

use ve_chart::{
    AngleUnit, Axis, AxisOf, Band, Bins, Canvas, Cells, Chart, Circle, Column, Contours, Dash,
    DecibelOf, Error, Flow, Folds, Gap, GapWhy, Grow, Layer, Layout, LineAtZero, Look, Mark, Name,
    NameFit, Pane, Polar, Relation, Role, Rule, Scale, Scene, Second, Series, Shades, Smith, Span,
    TimeOrigin, Triangle, Words, Xy, Zero,
};

pub fn span(lo: f64, hi: f64) -> Span {
    Span::new(lo, hi).unwrap()
}

pub fn even(start: f64, step: f64, len: usize) -> Column {
    Column::Even { start, step, len }
}

pub fn series(x: Column, y: impl Fn(f64) -> f64) -> Series {
    let y = (0..x.len())
        .map(|i| y(x.get(i).unwrap()))
        .collect::<Column>();
    Series::new(x, y).unwrap()
}

/// Noise between −1 and 1 that is the same in every run.
pub fn noise(i: usize) -> f64 {
    let mut x = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

pub fn lay_out(chart: &Chart, size: [f32; 2]) -> Scene {
    lay_out_with(chart, size, NameFit::Cut)
}

pub fn lay_out_with(chart: &Chart, size: [f32; 2], name_fit: NameFit) -> Scene {
    let words = Words::default();
    let mut layout = Layout::new();
    let mut canvas = Canvas::new(size, &words);
    canvas.name_fit = name_fit;
    layout.update(chart, &canvas).unwrap().clone()
}

/// The Data plot: two measured curves with symbols over a log axis, a gap of each kind, a limit.
pub fn data_plot() -> Chart {
    let x: Column = (0..41)
        .map(|i| 100.0 * libm::exp10(f64::from(i) / 10.0))
        .collect();
    let gain = |f: f64, corner: f64| -10.0 * libm::log10(1.0 + (f / corner) * (f / corner));
    let of = |corner: f64, gaps: Vec<Gap>| {
        let y = (0..41)
            .map(|i| gain(x.get(i).unwrap(), corner))
            .collect::<Column>();
        Series::with_gaps(x.clone(), y, gaps).unwrap()
    };
    let gap = |rows, why| Gap { rows, why };
    let gaps = vec![
        gap(6..9, GapWhy::NotRecorded),
        gap(15..18, GapWhy::NotTrusted),
        gap(24..26, GapWhy::LeftOut),
    ];
    let (first, second) = (of(20e3, gaps), of(3e3, vec![]));
    let layers = [
        Layer::new("before", Mark::Line(first.clone()), Look::series(0)),
        Layer::new("before", Mark::Points(first), Look::series(0).unnamed()),
        Layer::new(
            "after",
            Mark::Line(second.clone()),
            Look::series(1).dash(Dash::Dashed),
        ),
        Layer::new("after", Mark::Points(second), Look::series(1).unnamed()),
        Layer::new(
            "limit",
            Mark::Rule(Rule::Y(-3.0)),
            Look::role(Role::Outline).dash(Dash::Dotted),
        ),
    ];
    let plane = Xy::new(
        Axis::new("Frequency", "Hz").scale(Scale::Log),
        Axis::new("Gain", "").scale(Scale::Decibel(DecibelOf::Level)),
    );
    let mut chart = Chart::new([Pane::new(plane, layers)]);
    if let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane {
        // the unit of a level is the caller's
        if let AxisOf::Own(axis) = &mut xy.y {
            axis.unit = "dB".into();
        }
    }
    chart
}

/// Counts over jitter, with its limits, percentiles and a region.
pub fn histogram() -> Chart {
    let heights = (0..80).map(|i| {
        let z = (f64::from(i) - 36.0) / 9.0;
        (900.0 * libm::exp(-z * z / 2.0) * (1.0 + 0.1 * noise(i as usize))).floor()
    });
    let mut heights: Vec<f64> = heights.collect();
    heights[76] = 1.0;
    let bins = Bins::new(even(-40e-9, 1e-9, 81), heights).unwrap();
    let names = [("p50", -4e-9), ("p95", 11e-9), ("p99", 17e-9)];
    let mut layers = vec![
        Layer::new(
            "allowed",
            Mark::Region {
                x: Some([-20e-9, 20e-9]),
                y: None,
            },
            Look::role(Role::Quiet),
        ),
        Layer::new(
            "edges",
            Mark::Bars {
                bins,
                grow: Grow::Up,
            },
            Look::series(0).unnamed(),
        ),
    ];
    layers.extend(names.map(|(name, x)| {
        Layer::new(
            name,
            Mark::Rule(Rule::X(x)),
            Look::role(Role::Outline).dash(Dash::Dashed),
        )
    }));
    let y = Axis::new("Edges", "counts").scale(Scale::SquareRoot);
    Chart::new([Pane::new(Xy::new(Axis::new("Jitter", "s"), y), layers)])
}

/// An antenna's match over frequency.
pub fn smith() -> Chart {
    let at = |i: usize| {
        let f = 0.8 + 0.4 * i as f64 / 200.0;
        // a series resonance with some loss
        Smith::reflection([0.6 + 0.2 * f, 9.0 * (f - 1.0 / f)])
    };
    let column = |k: usize| (0..201).map(|i| at(i)[k]).collect::<Column>();
    let trace = Series::new(column(0), column(1)).unwrap();
    let markers = Mark::Names(vec![
        Name::new(at(0), "800 MHz"),
        Name::new(at(100), "1 GHz"),
        Name::new(at(200), "1.2 GHz"),
    ]);
    let circle = Mark::Circles(vec![Circle::new([0.0, 0.0], 1.0 / 3.0)]);
    let layers = [
        Layer::new(
            "SWR 2",
            circle,
            Look::role(Role::Outline).dash(Dash::Dashed),
        ),
        Layer::new("S11", Mark::Line(trace), Look::series(0)),
        Layer::new("", markers, Look::role(Role::Outline)),
    ];
    let plane = Smith::in_ohms(50.0);
    Chart::new([Pane::new(plane, layers)])
}

/// A decay with its fit, the band of the fit and the pulls below.
pub fn fit() -> Chart {
    let x = even(0.0, 0.5, 41);
    let model = |t: f64| 40.0 + 960.0 * libm::exp(-t / 4.2);
    let counts = (0..41).map(|i| {
        let y = model(0.5 * f64::from(i));
        (y + noise(i as usize) * y.sqrt() * 1.4).round()
    });
    let gap = Gap {
        rows: 0..2,
        why: GapWhy::LeftOut,
    };
    let measured = Series::with_gaps(x.clone(), counts.collect::<Column>(), vec![gap]).unwrap();
    let measured = measured.measured(Error::Count).unwrap();
    let fitted = series(x.clone(), model);
    let pulls = measured.pulls(&fitted).unwrap();
    let off = |by: f64| {
        (0..41)
            .map(|i| model(0.5 * f64::from(i)) * (1.0 + by))
            .collect::<Column>()
    };
    let band = Band::new(x, off(-0.06), off(0.06)).unwrap();
    let above = Pane::new(
        Xy::new(
            Axis::new("Time", "s"),
            Axis::new("Rate", "counts").scale(Scale::Log),
        ),
        [
            Layer::new("", Mark::Band(band), Look::series(1).unnamed()),
            Layer::new("fit", Mark::Line(fitted), Look::series(1)),
            Layer::new("measured", Mark::Points(measured), Look::series(0)),
        ],
    )
    .share(3.0);
    let below = Pane::new(
        Xy::new(AxisOf::Before, Axis::new("Pull", "σ")),
        [Layer::new(
            "",
            Mark::Points(pulls),
            Look::series(0).unnamed(),
        )],
    );
    Chart::new([above, below])
}

/// A spectrum over wavelength with its energies above, curves over each other and names at the lines.
pub fn spectrum() -> Chart {
    let x = even(400.0, 0.5, 801);
    let peak = |x: f64, at: f64, high: f64| high / (1.0 + (x - at) * (x - at) / 9.0);
    let one = |k: f64| {
        series(x.clone(), move |x| {
            0.02 + peak(x, 486.1, 0.4 - 0.1 * k)
                + peak(x, 588.0, 0.2 * k)
                + peak(x, 656.3, 1.0 - 0.2 * k)
        })
    };
    let lines = [("Hβ", 486.1), ("Na", 588.0), ("Na′", 589.6), ("Hα", 656.3)];
    let names = lines.map(|(text, x)| Name::new([x, 1.0], text));
    let layers = [
        Layer::new("cold", Mark::Line(one(0.0)), Look::series(0)),
        Layer::new("warm", Mark::Line(one(1.0)), Look::series(1)).lift(0.5),
        Layer::new("hot", Mark::Line(one(2.0)), Look::series(2)).lift(1.0),
        Layer::new("", Mark::Names(names.into()), Look::role(Role::Outline)),
    ];
    let wavelength =
        Axis::new("Wavelength", "nm").second(Second::new("Energy", "eV", Relation::PHOTON_ENERGY));
    Chart::new([Pane::new(
        Xy::new(wavelength, Axis::new("Intensity", "")),
        layers,
    )])
}

/// A density with contours, few cells with their values, and a trace beside its own histogram.
pub fn maps() -> Chart {
    let (columns, rows) = (12, 8);
    let hill = |c: usize, r: usize| {
        let (x, y) = (c as f64 - 6.5, r as f64 - 3.0);
        libm::floor(200.0 * libm::exp(-(x * x / 12.0 + y * y / 5.0)))
    };
    let mut values: Vec<f64> = (0..columns * rows)
        .map(|i| hill(i % columns, i / columns))
        .collect();
    values[17] = f64::NAN;
    let heat = Axis::new("Errors", "counts");
    let cells = Cells::new(
        even(1.0, 0.2, columns + 1),
        even(-40.0, 15.0, rows + 1),
        values,
        heat,
    )
    .unwrap();
    let contours = Contours::new(&cells, &[50.0, 150.0]);
    let layers = [
        Layer::new(
            "errors",
            Mark::Cells {
                cells,
                written: true,
            },
            Look::series(0),
        ),
        Layer::new("", Mark::Contours(contours), Look::role(Role::Outline)),
    ];
    let plane = Xy::new(Axis::new("Supply", "V"), Axis::new("Temperature", "°C"));
    Chart::new([Pane::new(plane, layers)])
}

/// A trace over the time of day and the histogram of its values, sharing the axis up.
pub fn trace_and_values() -> Chart {
    // 26 Dec 2026, 10:00 UTC
    let day = Scale::Time(TimeOrigin::Calendar {
        epoch: 1_798_279_200,
    });
    let y = |i: usize| 3.3 + 0.04 * noise(i) + 0.02 * noise(i / 97);
    let trace = Series::new(even(0.0, 1.0, 9_000), (0..9_000).map(y).collect::<Column>()).unwrap();
    let mut counts = vec![0.0; 40];
    (0..9_000).for_each(|i| counts[((y(i) - 3.2) / 0.005) as usize] += 1.0);
    let bins = Bins::new(even(3.2, 0.005, 41), counts).unwrap();
    let left = Pane::new(
        Xy::new(Axis::new("", "").scale(day), Axis::new("Supply", "V")),
        [Layer::new("3V3", Mark::Line(trace), Look::series(0))],
    )
    .share(3.0);
    let right = Pane::new(
        Xy::new(Axis::new("Samples", "counts"), AxisOf::Before),
        [Layer::new(
            "",
            Mark::Bars {
                bins,
                grow: Grow::Right,
            },
            Look::series(0).unnamed(),
        )],
    );
    Chart::new([left, right]).flow(Flow::Across)
}

/// The pattern of an antenna.
pub fn polar() -> Chart {
    let pattern = |a: f64| {
        let c = libm::cos(a.to_radians());
        (20.0 * libm::log10((c.abs() * (0.6 + 0.4 * c)).max(1e-3))).max(-40.0)
    };
    let gain = series(even(0.0, 1.0, 361), pattern);
    let plane = Polar::new(
        AngleUnit::Degrees,
        Zero::Up,
        Axis::new("Gain", "dBi").over(span(-40.0, 0.0)),
    );
    Chart::new([Pane::new(
        plane,
        [Layer::new("2.4 GHz", Mark::Area(gain), Look::series(0))],
    )])
}

/// Mixtures of three solvents.
pub fn triangle() -> Chart {
    let points = Series::new(vec![20.0, 35.0, 50.0, 62.0], vec![60.0, 40.0, 25.0, 12.0]).unwrap();
    let mask = Series::new(vec![10.0, 40.0, 30.0, 10.0], vec![70.0, 45.0, 20.0, 40.0]).unwrap();
    let plane = Triangle::new(["Water", "Ethanol", "Glycerol"], 100.0);
    Chart::new([Pane::new(
        plane,
        [
            Layer::new("clear", Mark::Outline(mask), Look::series(1)),
            Layer::new("mixtures", Mark::Points(points), Look::series(0)),
        ],
    )])
}

/// Every chart with the size it is drawn in.
/// The frames of a bus by sender over time, two pauses folded; each colour is what a frame does.
pub fn ladder() -> Chart {
    let senders = [
        "host",
        "motor left",
        "motor right",
        "gripper",
        "a sensor with a long name",
    ];
    let starts = [0.0, 1.8, 3.65];
    let frames = |kind: usize| {
        let all = (0..60).filter(move |i| i % 3 == kind).map(move |i| {
            let from = starts[i / 20] + 0.4e-3 * (i % 20) as f64;
            let row = ((noise(i) + 1.0) * 2.5).floor();
            let len = 0.12e-3 + 0.1e-3 * (noise(i + 500) + 1.0);
            [[from, row - 0.3], [from + len, row + 0.3]]
        });
        Mark::Boxes(all.collect::<Vec<_>>().into())
    };
    let folds = Folds::new([[0.01, 1.795], [1.81, 3.645]]).unwrap();
    let plane = Xy::new(
        Axis::new("Time", "s")
            .scale(Scale::Time(TimeOrigin::Start))
            .folded(folds),
        Axis::of_names("Sender", senders).reversed(),
    );
    let layers = ["read", "write", "answer"]
        .into_iter()
        .enumerate()
        .map(|(k, name)| Layer::new(name, frames(k), Look::series(k as u8)));
    Chart::new([Pane::new(plane, layers)])
}

/// Where the time of each step goes, over names.
pub fn stacked() -> Chart {
    let steps = ["import", "place", "route", "check", "export", "review"];
    let edges = || even(-0.5, 1.0, 7);
    let times = |at: usize| {
        (0..6)
            .map(move |i| (noise(i + at) + 1.4) * 4.0)
            .collect::<Column>()
    };
    let cpu = Bins::new(edges(), times(0)).unwrap();
    let disk = Bins::new(edges(), times(20)).unwrap().on(&cpu).unwrap();
    let wait = Bins::new(edges(), times(40)).unwrap().on(&disk).unwrap();
    let layers = [("CPU", cpu), ("disk", disk), ("waiting", wait)]
        .into_iter()
        .enumerate()
        .map(|(k, (name, bins))| {
            let grow = Grow::Up;
            Layer::new(name, Mark::Bars { bins, grow }, Look::series(k as u8))
        });
    let plane = Xy::new(Axis::of_names("", steps), Axis::new("Time", "s"));
    Chart::new([Pane::new(plane, layers)])
}

/// Points and circles that have a colour for a third value, with notes at the foot.
pub fn shaded() -> Chart {
    let x: Column = (0..300).map(|i| 3.0 * noise(i)).collect();
    let y: Column = (0..300).map(|i| 2.0 * noise(i + 1_000)).collect();
    let far: Vec<f64> = (0..300)
        .map(|i| {
            let (x, y) = (3.0 * noise(i), 2.0 * noise(i + 1_000));
            if i == 7 {
                f64::NAN
            } else {
                20.0 + 6.0 * libm::hypot(x, y)
            }
        })
        .collect();
    let heat = || Axis::new("Temperature", "°C").over(span(20.0, 45.0));
    let circles = vec![Circle::new([4.5, 1.0], 0.4), Circle::new([4.5, -1.0], 0.6)];
    let layers = [
        Layer::new(
            "holes",
            Mark::Points(Series::new(x, y).unwrap()),
            Look::series(0),
        )
        .shaded(Shades::new(far, heat()).unwrap()),
        Layer::new("vias", Mark::Circles(circles), Look::series(1))
            .shaded(Shades::new(vec![24.0, 41.0], heat()).unwrap()),
    ];
    let plane = Xy::new(Axis::new("x", "mm"), Axis::new("y", "mm"));
    Chart::new([Pane::new(plane, layers)]).notes([
        "T = 20 °C + 6 °C/mm · r, a made field: the middle is the coolest and the corners are the warmest.",
        "One point has no value and is grey.",
    ])
}

/// A day's log on a calendar axis with the nights folded.
pub fn log_with_pauses() -> Chart {
    const DAY: f64 = 86_400.0;
    let x: Column = (0..3 * 600)
        .map(|i| DAY * f64::from(i / 600) + 9.0 * 3_600.0 + 60.0 * f64::from(i % 600))
        .collect();
    let s = series(x, |t| 21.0 + 2.0 * libm::sin(t / 9_000.0) + t / DAY);
    let night = |day: f64| {
        [
            DAY * day + 19.0 * 3_600.0,
            DAY * (day + 1.0) + 9.0 * 3_600.0,
        ]
    };
    let plane = Xy::new(
        Axis::new("Time", "s")
            .scale(Scale::Time(TimeOrigin::Calendar {
                epoch: 1_791_936_000,
            }))
            .folded(Folds::new([night(0.0), night(1.0)]).unwrap()),
        Axis::new("Temperature", "°C"),
    );
    Chart::new([Pane::new(
        plane,
        [Layer::new("room", Mark::Line(s), Look::series(0))],
    )])
}

pub fn all() -> [(&'static str, Chart, [f32; 2]); 16] {
    [
        ("data_plot", data_plot(), [640.0, 360.0]),
        ("histogram", histogram(), [640.0, 320.0]),
        ("smith", smith(), [480.0, 460.0]),
        ("fit", fit(), [640.0, 460.0]),
        ("spectrum", spectrum(), [640.0, 380.0]),
        ("maps", maps(), [640.0, 380.0]),
        ("trace_and_values", trace_and_values(), [760.0, 300.0]),
        ("polar", polar(), [420.0, 400.0]),
        ("triangle", triangle(), [440.0, 400.0]),
        ("ladder", ladder(), [760.0, 300.0]),
        ("stacked", stacked(), [640.0, 320.0]),
        ("shaded", shaded(), [640.0, 360.0]),
        ("log_with_pauses", log_with_pauses(), [640.0, 260.0]),
        ("two_sides", two_sides(), [520.0, 300.0]),
        ("four_quarters", four_quarters(), [420.0, 360.0]),
        ("small", four_quarters_small(), [200.0, 120.0]),
    ]
}

/// Two axes up that share the row of their names, one of them reversed, over an axis across that is reversed too.
pub fn two_sides() -> Chart {
    let line = |k: f64| series(even(0.0, 0.5, 61), move |x| 40.0 * k * libm::exp(-x / 12.0));
    let right = Look::series(1).dash(Dash::Dashed);
    let layers = [
        Layer::new("panel", Mark::Line(line(1.0)), Look::series(0)),
        Layer::new("depth", Mark::Line(line(25.0)), right).right(),
    ];
    let plane = Xy::new(
        Axis::new("Distance to the shore", "m").reversed(),
        Axis::new("Current of the solar panel", "mA"),
    )
    .right(Axis::new("Depth under the surface of the lake", "m").reversed());
    Chart::new([Pane::new(plane, layers)])
}

/// Values both ways on both axes: the lines stand at 0, their numbers at the edge.
pub fn four_quarters() -> Chart {
    let curve = series(even(-3.0, 0.1, 61), |x| 4e-3 * libm::sin(x) * x.abs());
    let across = Axis::new("Voltage", "V").line_at_zero(LineAtZero::On);
    let plane = Xy::new(across, Axis::new("Current", "A"));
    let layer = Layer::new("diode", Mark::Line(curve), Look::series(0));
    Chart::new([Pane::new(plane, [layer])])
}

/// The same with its lines at the edges, for a small picture.
pub fn four_quarters_small() -> Chart {
    let mut chart = four_quarters();
    if let ve_chart::Plane::Xy(xy) = &mut chart.panes[0].plane {
        for axis in [&mut xy.x, &mut xy.y] {
            if let AxisOf::Own(axis) = axis {
                axis.line_at_zero = LineAtZero::Off;
            }
        }
    }
    chart
}
