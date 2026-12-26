//! Float functions with the same bits on every target: libm's, and powers of ten from a table.
//!
//! `floor`, `ceil`, `round`, `sqrt` and the four operations are exact by IEEE 754 everywhere, so those of `f64` stay.

use std::f64::consts::FRAC_1_SQRT_2;

pub(crate) use libm::{atan2, cos, exp, hypot, log as ln, log10, sin};

/// The powers of ten that an `f64` holds exactly.
const EXACT: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// `10^e` for `e` from 0; infinite past the range of an `f64`.
fn power(e: u32) -> f64 {
    let mut left = e.min(400) as usize;
    let mut out = 1.0;
    while left >= EXACT.len() {
        out *= EXACT[EXACT.len() - 1];
        left -= EXACT.len() - 1;
    }
    out * EXACT[left]
}

/// `n · 10^e`, the `f64` nearest to it where `n` is a whole number and `e` within ±22.
pub(crate) fn decimal(n: f64, e: i32) -> f64 {
    let p = power(e.unsigned_abs());
    if e >= 0 { n * p } else { n / p }
}

/// `10^x`.
pub(crate) fn exp10(x: f64) -> f64 {
    let whole = x.floor();
    if x == whole && x.abs() < 400.0 {
        return decimal(1.0, whole as i32);
    }
    libm::exp10(x)
}

/// The decade of `x` above 0: the `e` with `10^e <= x < 10^(e+1)`.
pub(crate) fn decade(x: f64) -> i32 {
    let e = log10(x).floor() as i32;
    // a logarithm just under a whole number rounds onto it, and the other way round
    if decimal(1.0, e + 1) <= x {
        e + 1
    } else if decimal(1.0, e) > x {
        e - 1
    } else {
        e
    }
}

/// The share of a normal distribution under `z` standard deviations.
pub(crate) fn normal_share(z: f64) -> f64 {
    0.5 * libm::erfc(-z * FRAC_1_SQRT_2)
}

/// The standard deviations under which a share `p` of a normal distribution lies, for `p` between 0 and 1: Wichura's
/// AS 241, about 16 digits.
pub(crate) fn normal_place(p: f64) -> f64 {
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = 0.180_625 - q * q;
        return q * ratio(&NEAR, r);
    }
    let tail = if q < 0.0 { p } else { 1.0 - p };
    let r = (-ln(tail)).sqrt();
    let z = if r <= 5.0 {
        ratio(&MIDDLE, r - 1.6)
    } else {
        ratio(&FAR, r - 5.0)
    };
    if q < 0.0 { -z } else { z }
}

/// A polynomial over another, the coefficients from the highest power down.
fn ratio([over, under]: &[[f64; 8]; 2], r: f64) -> f64 {
    let at = |c: &[f64; 8]| c.iter().fold(0.0, |sum, c| sum * r + c);
    at(over) / at(under)
}

const NEAR: [[f64; 8]; 2] = [
    [
        2_509.080_928_730_122_7,
        33_430.575_583_588_13,
        67_265.770_927_008_7,
        45_921.953_931_549_87,
        13_731.693_765_509_46,
        1_971.590_950_306_551_3,
        133.141_667_891_784_38,
        3.387_132_872_796_366_5,
    ],
    [
        5_226.495_278_852_854,
        28_729.085_735_721_943,
        39_307.895_800_092_71,
        21_213.794_301_586_597,
        5_394.196_021_424_751,
        687.187_007_492_057_9,
        42.313_330_701_600_91,
        1.0,
    ],
];
const MIDDLE: [[f64; 8]; 2] = [
    [
        7.745_450_142_783_414e-4,
        0.022_723_844_989_269_184,
        0.241_780_725_177_450_6,
        1.270_458_252_452_368_4,
        3.647_848_324_763_204_5,
        5.769_497_221_460_691,
        4.630_337_846_156_546,
        1.423_437_110_749_683_5,
    ],
    [
        1.050_750_071_644_416_9e-9,
        5.475_938_084_995_345e-4,
        0.015_198_666_563_616_457,
        0.148_103_976_427_480_08,
        0.689_767_334_985_1,
        1.676_384_830_183_803_8,
        2.053_191_626_637_759,
        1.0,
    ],
];
const FAR: [[f64; 8]; 2] = [
    [
        2.010_334_399_292_288_1e-7,
        2.711_555_568_743_487_6e-5,
        0.001_242_660_947_388_078_4,
        0.026_532_189_526_576_124,
        0.296_560_571_828_504_87,
        1.784_826_539_917_291_3,
        5.463_784_911_164_114,
        6.657_904_643_501_103,
    ],
    [
        2.044_263_103_389_939_8e-15,
        1.421_511_758_316_446e-7,
        1.846_318_317_510_054_8e-5,
        7.868_691_311_456_133e-4,
        0.014_875_361_290_850_615,
        0.136_929_880_922_735_8,
        0.599_832_206_555_888,
        1.0,
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powers_of_ten_are_the_nearest_floats() {
        for e in -22..=22 {
            let text = format!("3e{e}");
            assert_eq!(decimal(3.0, e), text.parse::<f64>().unwrap(), "{text}");
        }
        assert_eq!(exp10(-3.0), 1e-3);
        assert_eq!(decimal(1.0, 400), f64::INFINITY);
    }

    #[test]
    fn a_decade_starts_at_its_power_of_ten() {
        for e in -20..=20 {
            let p = decimal(1.0, e);
            assert_eq!(decade(p), e);
            assert_eq!(decade(p.next_down()), e - 1);
        }
    }

    #[test]
    fn the_normal_scale_agrees_with_its_table() {
        // the quantiles of any table of the normal distribution
        for (p, z) in [
            (0.5, 0.0),
            (0.841_344_746_068_542_9, 1.0),
            (0.975, 1.959_963_984_540_054),
            (0.001, -3.090_232_306_167_813_5),
            (1e-9, -5.997_807_015_007_687),
            (1e-12, -7.034_483_825_301_131),
        ] {
            assert!((normal_place(p) - z).abs() < 1e-9, "{p}");
            assert!((normal_share(z) - p).abs() < 1e-12, "{z}");
        }
    }
}
