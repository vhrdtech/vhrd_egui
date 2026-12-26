//! Units as a document writes them, turned into those of a field.

use exact_units::Registry;
use exact_units::registry::ParsedUnit;
use ve_chart::Unit;

/// Ratios and lengths of print that the registry does not have, by the first one, with how many of the second they are.
const EXTRA: [(&str, &str, f64); 15] = [
    ("%", "", 0.01),
    ("ppm", "", 1e-6),
    ("", "%", 100.0),
    // what is counted has no unit of its own
    ("counts", "", 1.0),
    // absorbance, which is a logarithm
    ("AU", "", 1.0),
    ("mAU", "", 1e-3),
    ("rad", "°", 180.0 / std::f64::consts::PI),
    ("deg", "°", 1.0),
    ("Ohm", "Ω", 1.0),
    ("ohm", "Ω", 1.0),
    ("nm", "Å", 10.0),
    ("pm", "Å", 0.01),
    ("pt", "mm", 25.4 / 72.0),
    ("in", "mm", 25.4),
    ("px", "mm", 25.4 / 96.0),
];

fn parse(unit: &str) -> Option<ParsedUnit<'static>> {
    static TABLES: [&[&exact_units::UnitExpr]; 1] = [exact_units::units::ALL];
    static REGISTRY: Registry<'static> = Registry::new(&TABLES);
    // a level counts from a reference and a temperature from a zero of its own: neither is a factor
    let is_factor = !unit.starts_with("dB") && !unit.contains('°') && !unit.is_empty();
    is_factor
        .then(|| REGISTRY.parse_unit(unit, None).ok())
        .flatten()
}

/// How many `to` one `from` is; `None` where they count different things.
pub(crate) fn factor(from: &str, to: &str) -> Option<f64> {
    if from == to {
        return Some(1.0);
    }
    if let Some((_, _, k)) = EXTRA.iter().find(|(a, b, _)| (*a, *b) == (from, to)) {
        return Some(*k);
    }
    let (from, to) = (parse(from)?, parse(to)?);
    if from.dim()? != to.dim()? {
        return None;
    }
    let k = from.scale()?.checked_div(to.scale()?).ok()?;
    k.apply_f64(1.0).filter(|k| k.is_finite() && *k > 0.0)
}

/// `unit` without its prefix, and what its values are multiplied by; as it is where the axis would not put one back.
pub(crate) fn bare(unit: &str) -> (String, f64) {
    let bare = parse(unit).and_then(|read| {
        let (bare, k) = read.unprefixed()?;
        let symbol = bare.to_string();
        let k = k.apply_f64(1.0)?;
        (k != 1.0 && Unit::new(symbol.as_str()).takes_prefix()).then_some((symbol, k))
    });
    bare.unwrap_or_else(|| (unit.to_owned(), 1.0))
}

/// `value` times `factor`, by a whole number where the factor is one over it: 3 ms are 0.003 s to the last digit.
pub(crate) fn scaled(value: f64, factor: f64) -> f64 {
    let over = (1.0 / factor).round();
    if factor < 1.0 && (over * factor - 1.0).abs() < 1e-15 {
        value / over
    } else {
        value * factor
    }
}

/// The name of a column and its unit: `Gain (dB)`, `f [kHz]`, `t / ms`.
pub(crate) fn header(text: &str) -> (&str, Option<&str>) {
    let text = text.trim();
    for (open, close) in [('(', ')'), ('[', ']')] {
        if let Some((name, unit)) = text.strip_suffix(close).and_then(|t| t.rsplit_once(open)) {
            return (name.trim(), Some(unit.trim()));
        }
    }
    match text.rsplit_once(" / ") {
        Some((name, unit)) => (name.trim(), Some(unit.trim())),
        None => (text, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_of_one_dimension_turn_into_each_other() {
        assert_eq!(factor("kHz", "Hz"), Some(1e3));
        assert_eq!(factor("min", "s"), Some(60.0));
        assert_eq!(factor("eV", "keV"), Some(1e-3));
        assert_eq!(factor("nm", "Å"), Some(10.0));
        assert_eq!(factor("%", ""), Some(0.01));
        assert_eq!(factor("counts", ""), Some(1.0));
        assert_eq!(factor("mAU", ""), Some(1e-3));
        for wavenumber in ["cm⁻¹", "1/cm", "cm^-1", "cm-1"] {
            assert_eq!(factor(wavenumber, "cm⁻¹"), Some(1.0), "{wavenumber}");
        }
        for (from, to) in [
            ("V", "A"),
            ("dB", "dBm"),
            ("°C", "K"),
            ("K", "°C"),
            ("V", ""),
            ("x y", "s"),
        ] {
            assert_eq!(factor(from, to), None, "{from} {to}");
        }
        assert_eq!(scaled(3.0, factor("ms", "s").unwrap()), 0.003);
    }

    #[test]
    fn a_prefix_goes_only_where_the_axis_puts_one_back() {
        assert_eq!(bare("mV"), ("V".to_owned(), 1e-3));
        for unit in ["V", "dBm", "a.u.", "", "counts", "°C"] {
            assert_eq!(bare(unit), (unit.to_owned(), 1.0));
        }
    }

    #[test]
    fn a_header_has_a_name_and_a_unit() {
        assert_eq!(header(" Gain (dB)"), ("Gain", Some("dB")));
        assert_eq!(header("f [kHz]"), ("f", Some("kHz")));
        assert_eq!(header("t / ms"), ("t", Some("ms")));
        assert_eq!(header("gain"), ("gain", None));
    }
}
