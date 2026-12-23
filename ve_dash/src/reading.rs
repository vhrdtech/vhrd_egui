//! A quantity as one place on screen writes it: how, the value, the unit. What the place remembers (its prefix, its
//! widths) lies in egui's memory, so a value that changes moves nothing beside it.

use std::fmt;
use std::sync::Arc;

use egui::{Align, Align2, Color32, FontId, Id, Pos2, Rect, Ui, vec2};
use exact_units::Prefix;
use exact_units::format::{DASH, FIGURE_SPACE, Field, FieldText, Format, Held, NoUnit, Value};
use exact_units::tree::Tree;

use crate::steady::learned_id;

/// U+2008, the space a [`Field`] writes for a point that is not there.
const POINT_SPACE: char = '\u{2008}';

/// A quantity to show: a [`Field`] of `exact_units::format`, which says how it is written, the value and its unit.
/// Drawn by [`crate::Readout`], [`crate::StatTile::reading`] and [`crate::ActionChip::reading`]; `to_string` writes it
/// for a tooltip.
///
/// ```
/// use exact_units::Unit as _;
/// use exact_units::format::{Decimals, Field, SignPlace};
/// use exact_units::units::Second;
/// use ve_dash::Reading;
///
/// const RTT: Field = Field::live(Decimals::DownTo { step: -6, most: 3 }).sign(SignPlace::WhenNegative);
/// assert_eq!(Reading::new(RTT, Some(4.2e-3), Second::EXPR).to_string(), "4.200 ms");
/// assert_eq!(Reading::new(RTT, None::<f64>, Second::EXPR).to_string(), "– s");
/// ```
#[derive(Clone)]
#[must_use = "give it to a Readout, a StatTile or an ActionChip"]
pub struct Reading {
    field: Field,
    value: Option<Value>,
    unit: Arc<dyn Written>,
    range: Option<(Value, Value)>,
    least: Option<Value>,
}

impl Reading {
    /// `value` of the plain `unit`, `None` while there is none: `Reading::new(FIELD, Some(0.012), Ampere::EXPR)`.
    pub fn new<U>(field: Field, value: Option<impl Into<Value>>, unit: U) -> Self
    where
        U: Tree<'static> + Send + Sync + 'static,
    {
        Self::of(field, value, Arc::new(Quantity(unit)))
    }

    /// A number whose `unit` is only a word, or empty: `%`, `fps`, `baud`. It takes no prefix.
    pub fn plain(field: Field, value: Option<impl Into<Value>>, unit: impl Into<Arc<str>>) -> Self {
        Self::of(
            field.prefix(Prefix::Unit),
            value,
            Arc::new(Word(unit.into())),
        )
    }

    fn of(field: Field, value: Option<impl Into<Value>>, unit: Arc<dyn Written>) -> Self {
        Self {
            field,
            value: value.map(Into::into),
            unit,
            range: None,
            least: None,
        }
    }

    /// The range of the value, which sets one prefix, the decimals and the width for all of it. A range that changes
    /// sets them anew.
    pub fn range(mut self, lo: impl Into<Value>, hi: impl Into<Value>) -> Self {
        let (lo, hi) = (lo.into(), hi.into());
        self.range = (!magnitude(lo).is_nan() && !magnitude(hi).is_nan()).then_some((lo, hi));
        self
    }

    /// The smallest value worth a prefix of its own: what is nearer to zero is written in this one's prefix, and so is
    /// no value before the first. With 1 mA, noise around zero stays `0.0 mA`. For a field without a prefix and a
    /// reading without a range, which have one for every value.
    pub fn least(mut self, least: impl Into<Value>) -> Self {
        self.least = Some(least.into()).filter(|x| !magnitude(*x).is_nan());
        self
    }

    /// The same quantity without a value: a dash, with the unit it had.
    pub fn unknown(mut self) -> Self {
        self.value = None;
        self
    }

    /// Writes it in the place `id`, which remembers its prefix and widths until [`crate::reset_steady`]. For a widget
    /// that draws the number itself; `id` is the widget's own.
    pub fn text(&self, ui: &Ui, id: Id) -> ReadingText {
        let key = learned_id(ui, id.with("ve_dash::Reading"));
        let before = ui.data(|d| d.get_temp::<Place>(key));
        let (text, place) = self.write(before);
        ui.data_mut(|d| d.insert_temp(key, place));
        text
    }

    /// Writes it in a place that was `before`, and gives the place as it is then.
    fn write(&self, before: Option<Place>) -> (ReadingText, Place) {
        let settings = Settings {
            field: self.field,
            unit: self.unit.symbol(),
            least: self.least,
        };
        let mut place = match before {
            Some(place) if place.settings == settings => place,
            _ => Place {
                settings,
                range: None,
                held: Held::new(),
            },
        };
        let held = &mut place.held;
        let mut field = self.field;
        if self.range != place.range {
            match self.range {
                Some(range) => self.unit.range(&field, held, range),
                None => *held = Held::new(),
            }
            place.range = self.range;
        }
        if let (None, Some(least)) = (self.range, self.least) {
            if *held == Held::new() {
                self.unit.show(&field, held, Some(least));
            }
            let is_less = |x| magnitude(x) > 0.0 && magnitude(x) < magnitude(least);
            if self.value.is_some_and(is_less) {
                field = field.prefix(self.unit.prefix_for(least));
            }
        }
        let (number, unit) = self.unit.show(&field, held, self.value);
        let pads = [FIGURE_SPACE, POINT_SPACE];
        let digits = number.trim_end_matches(pads);
        let unit = unit.trim_end_matches(FIGURE_SPACE);
        let text = ReadingText {
            tail_cells: cells(&number).saturating_sub(cells(digits)),
            digits: digits
                .trim_start_matches(|c: char| c.is_whitespace())
                .to_owned(),
            number_cells: held.number_cells(),
            unit: unit.to_owned(),
            unit_cells: held.unit_cells().max(cells(unit)),
        };
        (text, place)
    }
}

impl fmt::Display for Reading {
    /// As a place that remembers nothing writes it, without the spaces of a column.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(None).0.fmt(f)
    }
}

impl fmt::Debug for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Reading({self})")
    }
}

/// A [`Reading`] as its place writes it now: the digits and the unit apart, each with the width its column keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingText {
    digits: String,
    /// The characters after the digits that another row of the column has.
    tail_cells: u16,
    number_cells: u16,
    unit: String,
    unit_cells: u16,
}

impl ReadingText {
    /// A text that stands in a number's place: a version, an address, `none`; a dash without one. It keeps no width,
    /// for which there is [`crate::steady_of`].
    pub fn of_text(text: Option<&str>, unit: &str) -> Self {
        let digits = text.map_or_else(|| DASH.to_string(), str::to_owned);
        Self {
            tail_cells: 0,
            number_cells: cells(&digits),
            digits,
            unit: unit.to_owned(),
            unit_cells: cells(unit),
        }
    }

    /// The digits, or a dash without a value.
    pub fn digits(&self) -> &str {
        &self.digits
    }

    /// The unit with its prefix.
    pub fn unit(&self) -> &str {
        &self.unit
    }

    /// The width every number of this place has in `font`, a monospace one.
    pub fn number_width(&self, ui: &Ui, font: &FontId) -> f32 {
        f32::from(self.number_cells) * cell(ui, font)
    }

    /// The width every unit of this place has in `font`, a monospace one; 0 without a unit.
    pub fn unit_width(&self, ui: &Ui, font: &FontId) -> f32 {
        f32::from(self.unit_cells) * cell(ui, font)
    }

    /// Paints the digits so that the column's last digit ends at `end`; `align` says where `end` is in the line's
    /// height. Gives the rectangle of the digits.
    pub fn paint_digits(
        &self,
        ui: &Ui,
        end: Pos2,
        align: Align,
        (font, color): (FontId, Color32),
    ) -> Rect {
        let tail = f32::from(self.tail_cells) * cell(ui, &font);
        let anchor = Align2([Align::Max, align]);
        ui.painter()
            .text(end - vec2(tail, 0.0), anchor, &self.digits, font, color)
    }
}

impl fmt::Display for ReadingText {
    /// The number and the unit without the spaces of a column.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.digits)?;
        if !self.unit.is_empty() {
            write!(f, " {}", self.unit)?;
        }
        Ok(())
    }
}

/// What a place was written with; other settings start it anew.
#[derive(Clone, PartialEq)]
struct Settings {
    field: Field,
    unit: String,
    least: Option<Value>,
}

/// What a place remembers between two frames.
#[derive(Clone)]
struct Place {
    settings: Settings,
    range: Option<(Value, Value)>,
    held: Held,
}

/// A unit of any kind behind one type, so that a tile or a chip is not generic over it.
trait Written: Send + Sync {
    /// The unit without a prefix, to tell units apart.
    fn symbol(&self) -> String;
    fn prefix_for(&self, x: Value) -> Prefix;
    fn range(&self, field: &Field, held: &mut Held, range: (Value, Value));
    /// The number and the unit, with the spaces of their columns.
    fn show(&self, field: &Field, held: &mut Held, x: Option<Value>) -> (String, String);
}

struct Quantity<U>(U);

impl<U: Tree<'static> + Send + Sync> Written for Quantity<U> {
    fn symbol(&self) -> String {
        Format::new().prefix(Prefix::Unit).unit(&self.0).to_string()
    }

    fn prefix_for(&self, x: Value) -> Prefix {
        Format::new().prefix_for(x, &self.0)
    }

    fn range(&self, field: &Field, held: &mut Held, (lo, hi): (Value, Value)) {
        field.range(held, lo, hi, &self.0);
    }

    fn show(&self, field: &Field, held: &mut Held, x: Option<Value>) -> (String, String) {
        parts(&field.show(held, x, &self.0))
    }
}

struct Word(Arc<str>);

impl Written for Word {
    fn symbol(&self) -> String {
        self.0.as_ref().to_owned()
    }

    fn prefix_for(&self, _: Value) -> Prefix {
        Prefix::Unit
    }

    fn range(&self, field: &Field, held: &mut Held, (lo, hi): (Value, Value)) {
        field.range(held, lo, hi, &NoUnit);
    }

    fn show(&self, field: &Field, held: &mut Held, x: Option<Value>) -> (String, String) {
        (parts(&field.show(held, x, &NoUnit)).0, self.symbol())
    }
}

fn parts<U: Tree<'static>>(text: &FieldText<'_, U>) -> (String, String) {
    (text.number().to_string(), text.unit().to_string())
}

/// How far `x` is from zero.
fn magnitude(x: Value) -> f64 {
    match x {
        Value::Float(x) => x.to_f64().abs(),
        Value::Exact(x) => x.to_f64().abs(),
    }
}

fn cells(text: &str) -> u16 {
    u16::try_from(text.chars().count()).unwrap_or(u16::MAX)
}

/// The width of a digit.
fn cell(ui: &Ui, font: &FontId) -> f32 {
    ui.fonts_mut(|f| f.glyph_width(font, '0'))
}

#[cfg(test)]
mod tests {
    use exact_units::Unit as _;
    use exact_units::format::{Decimals, SignPlace};
    use exact_units::units::{Ampere, Second, Volt};

    use super::*;

    const LIVE: Field = Field::live(Decimals::DownTo { step: -4, most: 3 });

    /// What one place writes for one reading after the other.
    fn written(readings: impl IntoIterator<Item = Reading>) -> Vec<ReadingText> {
        let mut place = None;
        let write = |r: Reading| {
            let (text, after) = r.write(place.take());
            place = Some(after);
            text
        };
        readings.into_iter().map(write).collect()
    }

    fn said(readings: impl IntoIterator<Item = Reading>) -> Vec<String> {
        let texts = written(readings);
        texts.iter().map(ToString::to_string).collect()
    }

    fn amps(x: f64) -> Reading {
        Reading::new(LIVE, Some(x), Ampere::EXPR)
    }

    #[test]
    fn the_prefix_changes_with_a_margin() {
        let texts = said([0.9, 1.1, 1.3, 0.9, 0.7].map(amps));
        let wanted = [
            "900.0 mA",
            "1\u{2009}100.0 mA",
            "1.300 A",
            "0.900 A",
            "700.0 mA",
        ];
        assert_eq!(texts, wanted);
    }

    #[test]
    fn a_value_under_the_least_stays_in_its_prefix() {
        let least = |x| amps(x).least(1e-3);
        let texts = said([0.0, 3e-4, -2e-6, 0.069].map(least));
        assert_eq!(texts, ["0.0 mA", "0.3 mA", "0.0 mA", "69.0 mA"]);
        assert_eq!(said([amps(3e-4)]), ["300 µA"], "without it");
        let nothing = Reading::new(LIVE, None::<f64>, Ampere::EXPR);
        assert_eq!(said([nothing.least(1e-3)]), ["– mA"]);
        let zero_after = said([least(2.0), least(0.0)]);
        assert_eq!(zero_after[1], "0.000 A", "zero has the prefix there is");
    }

    #[test]
    fn a_range_sets_one_prefix_and_its_width_grows_until_the_range_changes() {
        let in_range = |x: f64, top: f64| amps(x).range(-top, top);
        let texts = written([
            in_range(0.012, 2.0),
            in_range(-0.012, 2.0),
            in_range(123.0, 2.0),
            in_range(0.5, 2.0),
            in_range(0.5, 3.0),
        ]);
        let digits: Vec<_> = texts.iter().map(ReadingText::digits).collect();
        assert_eq!(digits, ["0.012", "−0.012", "123.000", "0.500", "0.500"]);
        let cells: Vec<_> = texts.iter().map(|t| t.number_cells).collect();
        assert_eq!(cells, [6, 6, 8, 8, 6]);
    }

    #[test]
    fn another_unit_or_field_starts_anew() {
        let volts = Reading::new(LIVE, Some(1.1), Volt::EXPR);
        let fine = Field::live(Decimals::Places(1));
        let texts = said([amps(0.9), volts, Reading::new(fine, Some(1.1), Volt::EXPR)]);
        assert_eq!(texts[1..], ["1.100 V", "1.1 V"], "no margin from the amps");
    }

    #[test]
    fn a_plain_number_has_its_word_and_no_prefix() {
        let field = Field::live(Decimals::Places(0)).sign(SignPlace::WhenNegative);
        let plain = |x: Option<i64>| Reading::plain(field, x, "baud");
        let texts = written([plain(Some(3_000_000)), plain(None)]);
        assert_eq!(texts[0].to_string(), "3\u{2009}000\u{2009}000 baud");
        assert_eq!(texts[1].to_string(), "– baud");
        assert_eq!(texts[0].unit_cells, 4);
        assert_eq!(texts[0].number_cells, texts[1].number_cells);
    }

    #[test]
    fn a_still_number_ends_before_the_decimals_it_lacks() {
        let card = Field::still(Decimals::Places(3));
        let secs = |x| Reading::new(card, Some(x), Second::EXPR);
        let texts = written([1.234, 1.2].map(secs));
        assert_eq!((texts[1].digits(), texts[1].tail_cells), ("1.2", 2));
    }

    #[test]
    fn a_range_that_is_no_number_is_none() {
        let texts = written([0.9, 0.95].map(|x| amps(x).range(f64::NAN, 1.0)));
        assert_eq!(texts[0].to_string(), "900.0 mA");
        assert_eq!(texts[0].number_cells, texts[1].number_cells);
    }
}
