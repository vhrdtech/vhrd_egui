//! Units of an axis, read by exact_units, and the numbers of an axis: one prefix and one count of decimals for all.

use std::fmt::{self, Write as _};

use exact_units::format::{Decimals, FIGURE_SPACE, Field, Held, NoUnit, SignPlace};
use exact_units::registry::ParsedUnit;
use exact_units::tree::{self, Node, Tree};
use exact_units::{Fraction, Prefix, Registry, UnitExpr, format::Format};

use crate::math::{decade, decimal};

/// Units that take no prefix, whatever exact_units says of the same symbol: angles in degrees, `g` as standard gravity,
/// ratios and levels.
const UNPREFIXED: [&str; 20] = [
    "°", "deg", "g", "gₙ", "g0", "%", "‰", "ppm", "ppb", "°C", "°F", "dB", "dBm", "dBV", "dBu",
    "dBFS", "dBc", "LUFS", "rpm", "rev",
];

/// The unit tables a symbol is read from.
static TABLES: [&[&UnitExpr]; 1] = [exact_units::units::ALL];
/// The registry of [`TABLES`].
static REGISTRY: Registry<'static> = Registry::new(&TABLES);

/// The significant digits of a number that stands alone: a card, a tick of a log axis.
const ALONE_DIGITS: u8 = 6;

/// The unit of an axis or a value, by its symbol: `V`, `m/s²`, `counts`, or none.
///
/// A symbol that exact_units reads takes the prefixes it chooses (`kHz`, `mm²`). Any other symbol stays as it is.
#[derive(Clone, Debug, Default)]
pub struct Unit {
    symbol: String,
    read: Option<ParsedUnit<'static>>,
}

impl PartialEq for Unit {
    fn eq(&self, other: &Self) -> bool {
        self.symbol == other.symbol
    }
}

impl From<&str> for Unit {
    fn from(symbol: &str) -> Self {
        Self::new(symbol)
    }
}

impl Unit {
    /// The unit written `symbol`, empty for a plain number.
    pub fn new(symbol: impl Into<String>) -> Self {
        let symbol = symbol.into();
        let bare = |u: &ParsedUnit<'static>| u.factors().all(|f| f.reading.prefix == Prefix::Unit);
        let named = !symbol.is_empty() && !UNPREFIXED.contains(&symbol.as_str());
        let read = named
            .then(|| REGISTRY.parse_unit(&symbol, None).ok())
            .flatten()
            .filter(bare);
        Self { symbol, read }
    }

    /// No unit: a plain number.
    pub fn none() -> Self {
        Self::default()
    }

    /// The symbol, empty for a plain number.
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// Whether some value of it is written with a prefix: `kHz`, never `k°`.
    pub fn takes_prefix(&self) -> bool {
        let tree = self.tree();
        [-3, 3]
            .into_iter()
            .any(|e| Format::new().prefix_for(Fraction::pow10(e), &tree) != Prefix::Unit)
    }

    fn tree(&self) -> UnitTree<'_> {
        match self.read {
            Some(read) => UnitTree::Read(read),
            None if self.symbol.is_empty() => UnitTree::None,
            None => UnitTree::Symbol(&self.symbol),
        }
    }

    /// `value` alone with its unit, for a card: `3.27 kHz`, `−12.4 dB`; `10⁻⁹` where no prefix fits.
    pub fn text(&self, value: f64) -> String {
        let mut out = String::new();
        write_alone(&mut out, value, self, true);
        out
    }
}

/// A unit as exact_units writes it.
#[derive(Clone, Copy)]
enum UnitTree<'a> {
    Read(ParsedUnit<'static>),
    Symbol(&'a str),
    None,
}

impl<'a> Tree<'a> for UnitTree<'a> {
    fn node(&self) -> Option<Node<'a, Self>> {
        match *self {
            Self::Read(u) => Some(u.node()?.map(Self::Read)),
            Self::Symbol(symbol) => Some(Node::Named {
                crate_name: None,
                name: symbol,
                symbol,
                names: None,
                dim: None,
                scale: None,
            }),
            Self::None => Some(NoUnit.node()?.map(|NoUnit| Self::None)),
        }
    }
}

/// Writes into a `String`, which cannot fail; a number exact_units refuses is left out.
fn put(out: &mut String, text: impl fmt::Display) {
    let before = out.len();
    if write!(out, "{text}").is_err() {
        out.truncate(before);
    }
}

/// Writes `text` without the spaces a field keeps for longer numbers.
fn put_trimmed(out: &mut String, text: impl fmt::Display) {
    let before = out.len();
    put(out, text);
    let is_pad = |c: char| c == FIGURE_SPACE || c == '\u{2008}' || c == '\u{2009}';
    let end = out[before..].trim_end_matches(is_pad).len() + before;
    out.truncate(end);
    let pads = out[before..].len() - out[before..].trim_start_matches(is_pad).len();
    out.replace_range(before..before + pads, "");
}

/// Writes `e` as an exponent: `⁻¹²`.
fn put_exponent(out: &mut String, e: i32) {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    if e < 0 {
        out.push('⁻');
    }
    let e = e.unsigned_abs();
    for place in [100, 10, 1] {
        if e >= place || place == 1 {
            out.push(DIGITS[(e / place % 10) as usize]);
        }
    }
}

/// `value` with a prefix of its own, or as a power of ten where the unit takes none and the number is long.
pub(crate) fn write_alone(out: &mut String, value: f64, unit: &Unit, with_unit: bool) {
    /// Past these decades a plain number is a power of ten.
    const PLAIN: std::ops::RangeInclusive<i32> = -3..=4;
    let field = Field::still(Decimals::significant(ALONE_DIGITS)).sign(SignPlace::WhenNegative);
    let e = if value == 0.0 || !value.is_finite() {
        0
    } else {
        decade(value.abs())
    };
    let takes_prefix = unit.takes_prefix();
    if takes_prefix || PLAIN.contains(&e) {
        // six digits and no `~`: the value itself is rounded to them first
        let value = if value == 0.0 || !value.is_finite() {
            value
        } else {
            rounded(value, e)
        };
        let tree = unit.tree();
        let text = field.show(&mut Held::new(), Some(value), &tree);
        if with_unit {
            put_trimmed(out, text);
        } else {
            put_trimmed(out, text.number());
        }
        return;
    }
    let mantissa = rounded(decimal(value, -e), 0);
    if mantissa == -1.0 {
        out.push('\u{2212}');
    } else if mantissa != 1.0 {
        put_trimmed(out, field.show(&mut Held::new(), Some(mantissa), &NoUnit));
        out.push('·');
    }
    out.push_str("10");
    put_exponent(out, e);
    if with_unit && !unit.symbol.is_empty() {
        out.push(' ');
        out.push_str(&unit.symbol);
    }
}

/// `value` of decade `e` with [`ALONE_DIGITS`] significant digits.
fn rounded(value: f64, e: i32) -> f64 {
    let place = i32::from(ALONE_DIGITS) - 1 - e;
    decimal(decimal(value, place).round(), -place)
}

/// How an axis writes its numbers: one prefix, one count of decimals. What it `held` stays over frames, so a range
/// that wanders about a power of a thousand keeps its prefix.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Numbers {
    field: Field,
    held: Held,
    /// The power of ten taken out of every number, of a unit without prefixes.
    factor: i32,
}

impl Default for Numbers {
    fn default() -> Self {
        Self {
            field: Field::live(Decimals::significant(1)).sign(SignPlace::WhenNegative),
            held: Held::new(),
            factor: 0,
        }
    }
}

impl Numbers {
    /// Set for numbers from `lo` to `hi`, a `step` apart.
    pub(crate) fn over(&mut self, unit: &Unit, (lo, hi): (f64, f64), step: f64) {
        let most = lo.abs().max(hi.abs());
        let e = if most > 0.0 { decade(most) } else { 0 };
        self.factor = if unit.takes_prefix() || (-3..=5).contains(&e) {
            0
        } else {
            e.div_euclid(3) * 3
        };
        let of = |v: f64| decimal(v, -self.factor);
        self.field
            .range_step(&mut self.held, (of(lo), of(hi)), of(step), &unit.tree());
    }

    /// Whether the unit says a power of ten that the numbers leave out.
    pub(crate) fn has_factor(&self) -> bool {
        self.factor != 0
    }

    /// Writes `value` without its unit.
    pub(crate) fn write(&mut self, out: &mut String, value: f64, unit: &Unit) {
        let tree = unit.tree();
        let shown = decimal(value, -self.factor);
        put_trimmed(
            out,
            self.field.show(&mut self.held, Some(shown), &tree).number(),
        );
    }

    /// Writes what every number is counted in: `kHz`, `10⁶ counts`, nothing for a plain number.
    pub(crate) fn write_unit(&mut self, out: &mut String, unit: &Unit) {
        if self.factor != 0 {
            out.push_str("10");
            put_exponent(out, self.factor);
            if !unit.symbol.is_empty() {
                out.push(' ');
            }
        }
        if unit.symbol.is_empty() {
            return;
        }
        let tree = unit.tree();
        put_trimmed(
            out,
            self.field.show(&mut self.held, Some(0.0), &tree).unit(),
        );
    }
}

/// The dimension of a unit as text, for a list of what an axis can share: the symbol exact_units writes.
impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.read {
            Some(read) => write!(f, "{}", tree::symbol(&UnitTree::Read(read))),
            None => f.write_str(&self.symbol),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn axis(unit: &str, range: (f64, f64), step: f64, value: f64) -> (String, String) {
        let unit = Unit::new(unit);
        let mut numbers = Numbers::default();
        numbers.over(&unit, range, step);
        let (mut number, mut symbol) = (String::new(), String::new());
        numbers.write(&mut number, value, &unit);
        numbers.write_unit(&mut symbol, &unit);
        (number, symbol)
    }

    #[test]
    fn an_axis_has_one_prefix() {
        let text = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(axis("Hz", (0.0, 1e6), 2e5, 2e5), text("0.2", "MHz"));
        assert_eq!(axis("V", (-0.02, 0.02), 0.01, -0.01), text("−10", "mV"));
        assert_eq!(axis("dB", (-90.0, 10.0), 20.0, -20.0), text("−20", "dB"));
        assert_eq!(axis("V", (2.41, 2.42), 0.002, 2.412), text("2.412", "V"));
    }

    #[test]
    fn a_unit_without_prefixes_gives_its_power_of_ten_to_the_title() {
        assert_eq!(
            axis("counts", (0.0, 2.5e6), 5e5, 5e5),
            ("0.5".into(), "10⁶ counts".into())
        );
        assert_eq!(
            axis("", (0.0, 4e-5), 1e-5, 1e-5),
            ("10".into(), "10⁻⁶".into())
        );
        assert_eq!(
            axis("counts", (0.0, 9e4), 2e4, 2e4),
            ("20\u{2009}000".into(), "counts".into())
        );
    }

    #[test]
    fn a_number_alone_has_its_own_prefix() {
        assert_eq!(Unit::new("Hz").text(10e3), "10 kHz");
        assert_eq!(Unit::new("Hz").text(3_271.234_567), "3.27123 kHz");
        assert_eq!(Unit::new("dB").text(-12.4), "−12.4 dB");
        assert_eq!(Unit::none().text(2e7), "2·10⁷");
        assert_eq!(Unit::none().text(-1e-9), "−10⁻⁹");
        assert_eq!(Unit::none().text(0.0), "0");
    }
}
