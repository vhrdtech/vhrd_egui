//! The property of the `touchstone` target, also replayed over its seeds by ve_chart_kinds' tests.

use ve_chart_kinds::radio::network::Network;
use ve_chart_kinds::radio::touchstone::{NUMBERS_MAX, PORTS_MAX, Touchstone, read};

/// `data` is refused, or is a network of finite numbers within every limit, whatever count of ports its name gives.
pub fn touchstone(data: &[u8]) {
    for ports in [None, Some(1), Some(2), Some(3), Some(4)] {
        let Ok(file) = read(data, ports) else {
            continue;
        };
        assert!(
            ports.is_none_or(|p| p == file.ports()),
            "other ports than named"
        );
        check(&file);
    }
}

fn check(file: &Touchstone) {
    let n = file.ports();
    assert!((1..=PORTS_MAX).contains(&n), "ports");
    assert_eq!(file.reference.len(), n, "a reference for each port");
    assert!(!file.frequency.is_empty(), "no frequency");
    assert_eq!(file.values.len(), file.frequency.len() * n * n, "matrices");
    // a triangle of a matrix stands for all of it
    assert!(file.values.len() <= NUMBERS_MAX, "too many values");
    assert!(file.values.iter().all(|v| v.is_finite()), "a value");
    let is_rising = |f: &[f64]| f.windows(2).all(|w| w[0] < w[1]);
    assert!(is_rising(&file.frequency), "frequencies");
    let noise: Vec<f64> = file.noise.iter().map(|n| n.frequency).collect();
    assert!(is_rising(&noise), "noise frequencies");
    assert!(
        file.reference.iter().all(|r| *r > 0.0 && r.is_finite()),
        "a reference"
    );
    if let Ok(network) = Network::from_file(file) {
        for port in 1..=n.min(4) {
            let curve = network.curve(port, 1).expect("the port is there");
            assert_eq!(curve.len(), file.frequency.len(), "a value each");
            assert!(curve.iter().all(|v| v.is_finite()), "a finite one");
        }
    }
}
