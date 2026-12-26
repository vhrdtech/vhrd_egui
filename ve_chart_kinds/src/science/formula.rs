//! Sum formulas, and the isotope pattern of an ion.

use super::elements::{ELECTRON, Isotope, isotopes};
use super::input::InputError;

/// The most atoms of an ion.
const ATOMS_MAX: u32 = 10_000;
/// The deepest brackets.
const DEPTH_MAX: usize = 8;
/// A share under this part of all is left out.
const SHARE_MIN: f64 = 1e-9;

/// An ion by its sum formula and its charge.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Ion {
    /// All its atoms, such as `C8H11N4O2` for caffeine with a proton.
    pub formula: String,
    /// Its charge, not 0.
    pub charge: i8,
}

/// The ions of one number of nucleons.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct IsotopePeak {
    /// Their mean mass over their charge.
    pub mz: f64,
    /// Their share of all ions, from 0 to 1.
    pub share: f64,
}

impl Ion {
    /// The ion of `formula`, with all its atoms, and `charge`.
    pub fn new(formula: impl Into<String>, charge: i8) -> Self {
        Self {
            formula: formula.into(),
            charge,
        }
    }

    /// Its isotope pattern, from light to heavy: what an instrument sees that tells whole mass numbers apart.
    pub fn pattern(&self) -> Result<Vec<IsotopePeak>, InputError> {
        if self.charge == 0 {
            return Err(InputError::Value {
                what: "charge",
                at: 0,
                value: 0.0,
            });
        }
        let atoms = parse(&self.formula)?;
        let mut whole = vec![[1.0, 0.0]];
        for (isotopes, count) in atoms {
            whole = joined(&whole, &many(isotopes, count));
        }
        let charge = f64::from(self.charge);
        let peak = |[share, mass]: &[f64; 2]| IsotopePeak {
            mz: (mass - charge * ELECTRON) / charge.abs(),
            share: *share,
        };
        let is_there = |s: &&[f64; 2]| s[0] > SHARE_MIN;
        Ok(whole.iter().filter(is_there).map(peak).collect())
    }

    /// The mass over the charge of the ion with the most common isotope of each element.
    pub fn mono(&self) -> Result<f64, InputError> {
        let atoms = parse(&self.formula)?;
        let most = |isotopes: &[Isotope]| {
            let most = isotopes.iter().max_by(|a, b| a.2.total_cmp(&b.2));
            most.map_or(0.0, |i| i.1)
        };
        let mass: f64 = atoms.iter().map(|(i, n)| most(i) * f64::from(*n)).sum();
        let charge = f64::from(self.charge);
        Ok((mass - charge * ELECTRON) / charge.abs())
    }
}

/// Shares and mean masses by the number of nucleons, from the lightest on.
type Pattern = Vec<[f64; 2]>;

/// The pattern of two parts together.
fn joined(a: &Pattern, b: &Pattern) -> Pattern {
    let mut out = vec![[0.0; 2]; a.len() + b.len() - 1];
    for (i, [p, m]) in a.iter().enumerate() {
        for (j, [q, n]) in b.iter().enumerate() {
            let share = p * q;
            out[i + j][0] += share;
            out[i + j][1] += share * (m + n);
        }
    }
    for [share, mass] in &mut out {
        if *share > 0.0 {
            *mass /= *share;
        }
    }
    // the light end counts the nucleons, so only the heavy one is cut
    while out.len() > 1 && out[out.len() - 1][0] < SHARE_MIN * 1e-6 {
        out.pop();
    }
    out
}

/// The pattern of `count` atoms of one element.
fn many(isotopes: &[Isotope], count: u32) -> Pattern {
    let first = isotopes[0].0;
    let last = isotopes[isotopes.len() - 1].0;
    let mut power = vec![[0.0; 2]; usize::from(last - first) + 1];
    for (nucleons, mass, share) in isotopes {
        power[usize::from(nucleons - first)] = [*share, *mass];
    }
    let mut out = vec![[1.0, 0.0]];
    let mut left = count;
    while left > 0 {
        if left % 2 == 1 {
            out = joined(&out, &power);
        }
        left /= 2;
        if left > 0 {
            power = joined(&power, &power);
        }
    }
    out
}

/// The elements of `formula` and how many atoms of each.
fn parse(formula: &str) -> Result<Vec<(&'static [Isotope], u32)>, InputError> {
    let wrong = |part: &str| InputError::Formula { part: part.into() };
    let mut open: Vec<Vec<(&'static [Isotope], u32)>> = vec![Vec::new()];
    let mut rest = formula;
    while let Some(first) = rest.chars().next() {
        let (atoms, after) = match first {
            '(' if open.len() < DEPTH_MAX => {
                open.push(Vec::new());
                rest = &rest[1..];
                continue;
            }
            ')' if open.len() > 1 => (open.pop().unwrap_or_default(), &rest[1..]),
            'A'..='Z' => {
                let is_small = |c: char| c.is_ascii_lowercase();
                let len = 1 + rest[1..].chars().take_while(|c| is_small(*c)).count();
                let found = isotopes(&rest[..len]).ok_or_else(|| wrong(&rest[..len]))?;
                (vec![(found, 1)], &rest[len..])
            }
            _ => return Err(wrong(rest)),
        };
        let len = after.chars().take_while(char::is_ascii_digit).count();
        let count = match &after[..len] {
            "" => 1,
            digits => digits
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=ATOMS_MAX).contains(n))
                .ok_or_else(|| wrong(digits))?,
        };
        let into = open.last_mut().ok_or_else(|| wrong(rest))?;
        for (element, n) in atoms {
            into.push((element, n.saturating_mul(count)));
        }
        rest = &after[len..];
    }
    let atoms = open.pop().unwrap_or_default();
    let all = atoms
        .iter()
        .fold(0u32, |sum, (_, n)| sum.saturating_add(*n));
    if !open.is_empty() || all == 0 || all > ATOMS_MAX {
        return Err(wrong(formula));
    }
    Ok(atoms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formulas_are_read_and_wrong_ones_told() {
        let mass = |f: &str| Ion::new(f, 1).mono().map(|m| m + ELECTRON);
        let near = |f: &str, want: f64| {
            let got = mass(f).unwrap();
            assert!((got - want).abs() < 2e-4, "{f}: {got}");
        };
        near("C8H10N4O2", 194.0804);
        near("C6H12O6", 180.0634);
        near("Ca(OH)2", 73.9681);
        near("C6H5Br", 155.9575);
        for wrong in [
            "",
            "Xx2",
            "C0",
            "(CH2",
            "CH2)",
            "c6",
            "C99999999999",
            "H2O ",
            "Hé",
        ] {
            assert!(
                matches!(mass(wrong), Err(InputError::Formula { .. })),
                "{wrong}"
            );
        }
        assert!(Ion::new("H", 0).pattern().is_err());
    }

    #[test]
    fn patterns_agree_with_a_count_by_hand() {
        // two chlorine atoms: p², 2pq, q²
        let (p, q) = (0.7576, 0.2424);
        let got = Ion::new("Cl2", -1).pattern().unwrap();
        for (peak, want) in got
            .iter()
            .filter(|p| p.share > 1e-6)
            .zip([p * p, 2.0 * p * q, q * q])
        {
            assert!((peak.share - want).abs() < 1e-12, "{peak:?}");
        }
        assert!((got[0].mz - (2.0 * 34.968_852_682 + ELECTRON)).abs() < 1e-9);
        // 60 carbon atoms: the second peak is 60 · 0.0107 / 0.9893 of the first
        let got = Ion::new("C60", 2).pattern().unwrap();
        assert!((got[1].share / got[0].share - 0.648_944).abs() < 1e-5);
        assert!((got[1].mz - got[0].mz - 0.5 * 1.003_354_835).abs() < 1e-8);
        let all: f64 = got.iter().map(|p| p.share).sum();
        assert!((all - 1.0).abs() < 1e-6, "{all}");
    }
}
