//! The version of a nightly release, `X.Y.Z-nightly.YYYYMMDD.N`, and the serial that follows from it.

use semver::Version;

/// The first pre-release identifier of a nightly's version.
const NIGHTLY: &str = "nightly";

/// The digits of a day, `YYYYMMDD`.
const DAY_DIGITS: usize = 8;

/// One more than the most nightlies of a day: the factor between the day and the count in a serial.
const PER_DAY: u64 = 10_000;

/// Which nightly a version names: the day it was built and its count on that day.
///
/// ```
/// use ve_release::manifest::{Nightly, Version};
/// let nightly = Nightly::of(&Version::parse("0.37.0-nightly.20261227.1")?).expect("a nightly");
/// assert_eq!(nightly.serial(), 202_612_270_001);
/// # Ok::<(), semver::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Nightly {
    day: u64,
    count: u64,
}

impl Nightly {
    /// The nightly `version` names; `None` when it is not exactly `X.Y.Z-nightly.YYYYMMDD.N` with N from 1 to 9999
    /// and no build metadata.
    #[must_use]
    pub fn of(version: &Version) -> Option<Self> {
        let mut parts = version.pre.as_str().split('.');
        let (name, day, count) = (parts.next()?, parts.next()?, parts.next()?);
        if name != NIGHTLY || parts.next().is_some() || !version.build.is_empty() {
            return None;
        }
        // semver allows no leading zero in a number, so a day of 8 digits starts with 1 to 9
        let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if day.len() != DAY_DIGITS || !digits(day) || !digits(count) {
            return None;
        }
        let nightly = Self {
            day: day.parse().ok()?,
            count: count.parse().ok()?,
        };
        let (month, of_month) = (nightly.day / 100 % 100, nightly.day % 100);
        let is_day = (1..=12).contains(&month) && (1..=31).contains(&of_month);
        (is_day && (1..PER_DAY).contains(&nightly.count)).then_some(nightly)
    }

    /// The serial of the nightly's manifest: the day and the count as one number, `YYYYMMDDNNNN`. It rises with every
    /// nightly, and whoever signs one can check it without the manifest before.
    #[must_use]
    pub fn serial(self) -> u64 {
        self.day * PER_DAY + self.count
    }

    /// Whether `version` calls itself a nightly, in the exact form or not: no other channel may carry it.
    #[must_use]
    pub fn is_named_by(version: &Version) -> bool {
        version.pre.as_str().split('.').next() == Some(NIGHTLY)
    }
}
