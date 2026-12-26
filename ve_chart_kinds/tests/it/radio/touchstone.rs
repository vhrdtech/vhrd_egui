//! The reader of Touchstone files, with the numbers of the examples of the specification (version 2.1, IBIS Open Forum,
//! 26 Jan 2024), and the seeds of its fuzz target.

use std::path::PathBuf;

use ve_chart_kinds::radio::Complex;
use ve_chart_kinds::radio::network::{Network, NetworkError};
use ve_chart_kinds::radio::touchstone::{
    Mode, PORTS_MAX, Parameter, Touchstone, TouchstoneError, Version, read,
};

use super::{close, near};

#[path = "../../../../fuzz/props/touchstone.rs"]
mod props;

fn of(text: &str) -> Touchstone {
    read(text.as_bytes(), None).unwrap()
}

fn refused(text: &str) -> TouchstoneError {
    read(text.as_bytes(), None).unwrap_err()
}

/// Line numbers of errors and texts are tested on the text itself, so nothing of it is indented.
const NOISE_ONE: &str = "\
! a transistor with its noise, version 1
# GHz S MA R 50
2 0.95 -26 3.57 157 0.04 76 0.66 -14
22 0.60 -144 1.30 40 0.14 40 0.56 -85
! noise
4 0.7 0.64 69 0.38
18 2.7 0.46 -33 0.40
";

const NOISE_TWO: &str = "\
[Version] 2.0
# GHz S MA R 50
[Number of Ports] 2
[Two-Port Data Order] 21_12
[Number of Frequencies] 2
[Number of Noise Frequencies] 2
[Reference] 50 50
[Network Data]
2 0.95 -26 3.57 157 0.04 76 0.66 -14
22 0.60 -144 1.30 40 0.14 40 0.56 -85
[Noise Data]
4 0.7 0.64 69 19
18 2.7 0.46 -33 20
[End]
";

const FOUR_FULL: &str = "\
[Version] 2.0
# GHz S MA R 50
[Number of Ports] 4
[Number of Frequencies] 1
[Reference] 50 75
0.01 0.01
[Matrix Format] Full
[Network Data]
5.00000 0.60 161.24 0.40 -42.20 0.42 -66.58 0.53 -79.34
0.40 -42.20 0.60 161.20 0.53 -79.34 0.42 -66.58
0.42 -66.58 0.53 -79.34 0.60 161.24 0.40 -42.20
0.53 -79.34 0.42 -66.58 0.40 -42.20 0.60 161.24
[End]
";

const FOUR_LOWER: &str = "\
[Version] 2.0
# GHz S MA R 50
[Number of Ports] 4
[Number of Frequencies] 1
[Reference] 50 75 0.01 0.01
[Matrix Format] Lower
[Network Data]
5.00000 0.60 161.24
0.40 -42.20 0.60 161.20
0.42 -66.58 0.53 -79.34 0.60 161.24
0.53 -79.34 0.42 -66.58 0.40 -42.20 0.60 161.24
[End]
";

const FOUR_UPPER: &str = "\
[Version] 2.1
# GHz S MA R 50
[Number of Ports] 4
[Number of Frequencies] 1
[Reference] 50 75 0.01 0.01
[Matrix Format] Upper
[Network Data]
5.00000 0.60 161.24 0.40 -42.20 0.42 -66.58 0.53 -79.34
0.60 161.20 0.53 -79.34 0.42 -66.58
0.60 161.24 0.40 -42.20
0.60 161.24
[End]
";

const MIXED: &str = "\
[Version] 2.0
# MHz S RI R 50
[Number of Ports] 4
[Number of Frequencies] 1
[Mixed-Mode Order] D2,3 C2,3
S1 S4
[Begin Information]
[Manufacturer] nobody
anything at all 1 2 3
[End Information]
[Network Data]
100 1 0 2 0 3 0 4 0
5 0 6 0 7 0 8 0
9 0 10 0 11 0 12 0
13 0 14 0 15 0 16 0
[End]
";

#[test]
fn one_port_of_version_one() {
    let file = of(
        "! 1-port S-parameter file, single frequency point\r\n# MHz S MA R 50\r\n! freq mag ang\r\n2.000 0.894 -12.136\r\n",
    );
    assert_eq!((file.version, file.parameter), (Version::One, Parameter::S));
    assert_eq!((file.ports(), file.reference), (1, vec![50.0]));
    assert_eq!(file.frequency, [2e6]);
    close(file.values[0], Complex::polar(0.894, -12.136), 1e-15);
}

/// Version 1 has impedances in parts of the reference, version 2 in ohms.
#[test]
fn impedances_of_both_versions_agree() {
    let one = of("# MHz Z MA R 75\n100 0.99 -4\n200 0.80 -22\n");
    let two = of(
        "[Version] 2.0\n# MHz Z MA\n[Number of Ports] 1\n[Number of Frequencies] 2\n[Reference] 75\n[Network Data]\n100 74.25 -4\n200 60 -22\n[End]\n",
    );
    for (a, b) in one.values.iter().zip(&two.values) {
        close(*a, *b, 1e-12);
    }
    close(one.values[0], Complex::polar(74.25, -4.0), 1e-12);
    let networks = [one, two].map(|file| Network::from_file(&file).unwrap());
    let r = Complex::new(75.0, 0.0);
    let z = Complex::polar(60.0, -22.0);
    for network in networks {
        close(network.curve(1, 1).unwrap()[1], (z - r) / (z + r), 1e-12);
    }
}

#[test]
fn defaults_and_any_order_of_options() {
    let plain = of("#\n1 0.5 90\n");
    assert_eq!((plain.frequency[0], plain.reference[0]), (1e9, 50.0));
    close(plain.values[0], Complex::new(0.0, 0.5), 1e-15);
    let turned = of("# r 75 db S khz ! last\n1 -20 180\n# Hz Z RI R 1\n2 -6 0\n");
    assert_eq!(
        turned.frequency,
        [1e3, 2e3],
        "a second option line says nothing"
    );
    close(turned.values[0], Complex::new(-0.1, 0.0), 1e-15);
    let ports = of("# Hz S RI R 50 75\n1 1 0 2 0 3 0 4 0\n");
    assert_eq!(ports.reference, [50.0, 75.0]);
}

/// 11, 21, 12, 22 in a 2-port file of version 1, and as the keyword says in version 2.
#[test]
fn two_ports_have_their_own_order() {
    let reals = |file: &Touchstone| file.values.iter().map(|v| v.re).collect::<Vec<_>>();
    let one = of("# Hz S RI\n1 11 0 21 0 12 0 22 0\n");
    assert_eq!(reals(&one), [11.0, 12.0, 21.0, 22.0]);
    assert_eq!(one.at(0, 2, 1).unwrap().re, 21.0);
    let two = |order: &str| {
        of(&format!(
            "[Version] 2.0\n# Hz S RI\n[Number of Ports] 2\n[Two-Port Data Order] {order}\n[Number of Frequencies] 1\n[Network Data]\n1 11 0 21 0 12 0 22 0\n[End]"
        ))
    };
    assert_eq!(reals(&two("21_12")), [11.0, 12.0, 21.0, 22.0]);
    assert_eq!(reals(&two("12_21")), [11.0, 21.0, 12.0, 22.0]);
    let three = of("# Hz S RI\n1 11 0 12 0 13 0\n21 0 22 0 23 0\n31 0 32 0 33 0\n");
    assert_eq!(three.at(0, 3, 1).unwrap().re, 31.0);
}

#[test]
fn full_lower_and_upper_are_the_same_matrix() {
    let full = of(FOUR_FULL);
    assert_eq!(full.reference, [50.0, 75.0, 0.01, 0.01]);
    assert_eq!(full.values, of(FOUR_LOWER).values);
    assert_eq!(full.values, of(FOUR_UPPER).values);
    close(
        full.at(0, 4, 1).unwrap(),
        Complex::polar(0.53, -79.34),
        1e-15,
    );
}

#[test]
fn noise_of_both_versions_agrees() {
    let (one, two) = (of(NOISE_ONE), of(NOISE_TWO));
    assert_eq!(one.values, two.values);
    assert_eq!(one.noise.len(), 2);
    for (a, b) in one.noise.iter().zip(&two.noise) {
        assert_eq!(a.frequency, b.frequency);
        assert_eq!(
            (a.noise.minimum, a.noise.optimum),
            (b.noise.minimum, b.noise.optimum)
        );
        near(a.noise.resistance, b.noise.resistance, 1e-12);
    }
    let network = Network::from_file(&two).unwrap();
    let noise = network.noise_at(11e9).unwrap();
    near(noise.minimum, 1.7, 1e-12);
    near(noise.resistance, 19.5, 1e-12);
    assert_eq!(network.noise_at(3e9), None);
    assert_eq!(network.noise_at(18e9), Some(network.noise()[1].noise));
}

#[test]
fn modes_are_named_and_have_their_reference() {
    let file = of(MIXED);
    let modes = [
        Mode::Differential(2, 3),
        Mode::Common(2, 3),
        Mode::Single(1),
        Mode::Single(4),
    ];
    assert_eq!(file.modes, modes);
    let network = Network::from_file(&file).unwrap();
    let references: Vec<_> = (1..=4).filter_map(|p| network.reference(p)).collect();
    assert_eq!(references, [100.0, 25.0, 50.0, 50.0]);
    assert_eq!(network.name(1, 2).unwrap(), "SD2,3 C2,3");
    assert_eq!(network.name(3, 4).unwrap(), "S14");
    let z = MIXED.replace(" S RI", " Z RI");
    assert_eq!(Network::from_file(&of(&z)), Err(NetworkError::Modes));
}

/// A resistor of 100 Ω from port to port: S11 = 1/2, S21 = 1/2, in each kind of parameter.
#[test]
fn all_parameters_give_the_same_network() {
    let series = 100.0;
    // h: v1 = 100·i1 + v2, i2 = −i1; g: i1 = −i2 has no v1 form of its own, so a shunt of 100 Ω beside it
    let y = 1.0 / series;
    let files = [
        format!("# Hz Y RI R 1\n1 {y} 0 -{y} 0 -{y} 0 {y} 0\n"),
        format!("# Hz H RI R 1\n1 {series} 0 -1 0 1 0 0 0\n"),
        // i1 = 0·v1 − i2, v2 = v1 + 100·i2
        format!("# Hz G RI R 1\n1 0 0 1 0 -1 0 {series} 0\n"),
    ];
    for text in files {
        let mut file = of(&text);
        file.reference = vec![50.0; 2];
        let network = Network::from_file(&file).unwrap();
        for (to, from) in [(1, 1), (2, 1), (1, 2), (2, 2)] {
            let got = network.curve(to, from).unwrap()[0];
            close(got, Complex::new(0.5, 0.0), 1e-12);
        }
    }
    // a shunt of 100 Ω: z has all four alike, S11 = −1/5, S21 = 4/5
    let shunt = of("# Hz Z RI R 50\n1 2 0 2 0 2 0 2 0\n");
    let network = Network::from_file(&shunt).unwrap().two_port(0).unwrap();
    close(network.s11, Complex::new(-0.2, 0.0), 1e-12);
    close(network.s21, Complex::new(0.8, 0.0), 1e-12);
    // −50 Ω in 50 Ω swings
    let swings = Network::from_file(&of("# Hz Z RI R 50\n1 -1 0\n"));
    assert_eq!(swings, Err(NetworkError::NoInverse { row: 0 }));
}

/// An ideal transformer of 1:2 between 50 Ω and 200 Ω passes all: unequal references are used in full.
#[test]
fn unequal_references_are_used() {
    // v1 = v2/2, i2 = −i1/2
    let mut file = of("# Hz H RI R 1\n1 0 0 -0.5 0 0.5 0 0 0\n");
    file.reference = vec![50.0, 200.0];
    let network = Network::from_file(&file).unwrap().two_port(0).unwrap();
    close(network.s11, Complex::ZERO, 1e-12);
    close(network.s21, Complex::ONE, 1e-12);
    close(network.s12, Complex::ONE, 1e-12);
}

#[test]
fn each_error_names_its_line() {
    use TouchstoneError as E;
    assert_eq!(refused(""), E::Missing("option line"));
    assert_eq!(refused("1 2 3\n"), E::Missing("option line"));
    assert_eq!(refused("# Hz\n"), E::Missing("data"));
    assert!(matches!(
        refused("# Hz Hz\n1 2 3"),
        E::Argument { line: 1, .. }
    ));
    assert!(matches!(
        refused("# R -50\n1 2 3"),
        E::Argument { line: 1, .. }
    ));
    assert!(matches!(refused("# Hz\n1 2 x"), E::Number { line: 2, .. }));
    assert!(matches!(
        refused("# Hz\n1 2 inf"),
        E::Number { line: 2, .. }
    ));
    assert!(matches!(
        refused("# Hz DB\n1 1e9 0"),
        E::Number { line: 2, .. }
    ));
    assert_eq!(refused("# Hz\n!\n1 2 3 4"), E::Row { line: 3 });
    assert_eq!(refused("# Hz\n1 2 3\n1 2 3"), E::Order { line: 3 });
    assert_eq!(refused("# Hz\n1 2 \u{b0}"), E::NotText { line: 2 });
    assert_eq!(refused("# Hz H\n1 2 3"), E::Ports { count: 1 });
    assert_eq!(read(b"# Hz\n1 2 3", Some(0)), Err(E::Ports { count: 0 }));
    let many = read(b"# Hz\n1 2 3", Some(PORTS_MAX + 1));
    assert!(matches!(many, Err(E::Ports { .. })));
    assert_eq!(read(b"# Hz\n1 2 3", Some(2)), Err(E::Row { line: 2 }));
    assert_eq!(refused("# Hz Z R 50 75\n1 1 0 2 0 3 0 4 0"), E::Normalised);
}

#[test]
fn each_error_of_version_two_names_its_line() {
    use TouchstoneError as E;
    let without = |line: &str| {
        assert!(NOISE_TWO.contains(line));
        refused(&NOISE_TWO.replace(line, ""))
    };
    assert_eq!(
        without("[Two-Port Data Order] 21_12\n"),
        E::Missing("[Two-Port Data Order]")
    );
    assert_eq!(
        without("[Number of Ports] 2\n"),
        E::Missing("[Number of Ports]")
    );
    assert_eq!(
        without("[Number of Frequencies] 2\n"),
        E::Missing("[Number of Frequencies]")
    );
    assert_eq!(without("[End]\n"), E::Missing("[End]"));
    let with = |old: &str, new: &str| {
        assert!(NOISE_TWO.contains(old));
        refused(&NOISE_TWO.replacen(old, new, 1))
    };
    assert_eq!(
        with("Noise Frequencies] 2", "Noise Frequencies] 3"),
        E::Count { said: 3, got: 2 }
    );
    assert!(matches!(
        with("[Version] 2.0", "[Version] 3.0"),
        E::Argument { line: 1, .. }
    ));
    assert!(matches!(
        with("[End]", "[End]\nmore"),
        E::Keyword { line: 15, .. }
    ));
    assert!(matches!(
        with("[Reference]", "[Referee]"),
        E::Keyword { line: 7, .. }
    ));
    assert!(matches!(
        with("50 50", "50 50 50"),
        E::Argument { line: 7, .. }
    ));
    assert!(matches!(
        with("Ports] 2", "Ports] 99999999999999999999"),
        E::Argument { .. }
    ));
    // it claims more than any file holds; nothing is allocated for that
    assert!(matches!(
        with("Frequencies] 2", "Frequencies] 8000000"),
        E::Count { got: 2, .. }
    ));
    assert_eq!(
        read(NOISE_TWO.as_bytes(), Some(3)),
        Err(E::Ports { count: 2 })
    );
    for order in [
        "D2,3 C2,3 S1 S1",
        "D2,3 C3,2 S1 S4",
        "D2,3 S2 S3 S1",
        "D2,2 C2,2 S1 S4",
    ] {
        let text = MIXED.replace("D2,3 C2,3\nS1 S4", order);
        assert!(read(text.as_bytes(), None).is_err(), "{order}");
    }
}

/// `fuzz/seeds/touchstone`, made here: good files, then ways to be refused.
fn seeds() -> Vec<(&'static str, Vec<u8>)> {
    let texts = [
        ("good-noise-1", NOISE_ONE),
        ("good-noise-2", NOISE_TWO),
        ("good-full", FOUR_FULL),
        ("good-lower", FOUR_LOWER),
        ("good-upper", FOUR_UPPER),
        ("good-mixed", MIXED),
        (
            "good-impedance",
            "# MHz Z MA R 75\r\n100 0.99 -4\r\n200 0.80 -22\r\n",
        ),
        (
            "good-hybrid",
            "# kHz H MA R 1\n2 .95 -26 3.57 157 .04 76 .66 -14\n",
        ),
        (
            "good-decibels",
            "# r 75 db S khz\n1 -20 180\n# Hz\n2 -6 0\n",
        ),
        ("huge-level", "# Hz DB\n1 1e300 0\n"),
        (
            "huge-ports",
            "[Version] 2.0\n#\n[Number of Ports] 256\n[Number of Frequencies] 8000000\n[Network Data]\n1 2\n[End]\n",
        ),
        (
            "no-end-of-information",
            "[Version] 2.0\n#\n[Number of Ports] 1\n[Begin Information]\n[x\n",
        ),
        ("no-inverse", "# Hz Z RI R 50\n1 -1 0\n"),
    ];
    let mut all: Vec<_> = texts
        .map(|(name, text)| (name, text.as_bytes().to_vec()))
        .into();
    all.push(("not-text", b"# Hz ! \xff\n1 2 \xff\n".to_vec()));
    all
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a test on the desk reads its seeds"
)]
fn the_seeds_of_the_fuzz_target_hold() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fuzz/seeds/touchstone");
    for (name, bytes) in seeds() {
        if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
            std::fs::write(folder.join(name), &bytes).unwrap();
        }
        assert_eq!(std::fs::read(folder.join(name)).unwrap(), bytes, "{name}");
        let ports = [None, Some(1), Some(2), Some(4)];
        let is_read = ports.iter().any(|p| read(&bytes, *p).is_ok());
        assert_eq!(
            is_read,
            name.starts_with("good") || name == "no-inverse",
            "{name}"
        );
    }
    // findings of the fuzzer lie beside them
    for entry in std::fs::read_dir(&folder).unwrap() {
        props::touchstone(&std::fs::read(entry.unwrap().path()).unwrap());
    }
}
