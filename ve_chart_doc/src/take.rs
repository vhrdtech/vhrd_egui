//! From the values of a document to the inputs of a kind. A struct made with `inputs!` is all there is of its fields: it
//! reads them, names what is wrong with them, and gives the schema.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::error::{DocError, Why, shown};
use crate::limits::{
    ENTRIES_MAX, FILE_BYTES_MAX, FILES_MAX, NUMBERS_MAX, TABLE_NUMBERS_MAX, TABLES_MAX,
    TEXT_BYTES_MAX,
};
use crate::sources::Sources;
use crate::table::{Style, Table};
use crate::tree::Tree;
use crate::units;

/// What is known while a document is read.
pub(crate) struct Around<'a> {
    pub(crate) sources: &'a dyn Sources,
    /// The table of the document.
    pub(crate) data: Option<Rc<Table>>,
    pub(crate) style: Style,
    files: RefCell<Vec<(String, Rc<Table>)>>,
    /// The tables of the caller that columns name.
    tables: RefCell<Vec<(String, Rc<Table>)>>,
    names: Cell<usize>,
    numbers: Cell<usize>,
    table_numbers: Cell<usize>,
    /// The next column of a table without names.
    next_column: Cell<usize>,
    /// What the document left open and what was taken for it.
    pub(crate) assumed: RefCell<Vec<String>>,
}

impl<'a> Around<'a> {
    pub(crate) fn new(sources: &'a dyn Sources) -> Self {
        Self {
            sources,
            data: None,
            style: Style::default(),
            files: RefCell::default(),
            tables: RefCell::default(),
            names: Cell::new(0),
            numbers: Cell::new(0),
            table_numbers: Cell::new(0),
            next_column: Cell::new(0),
            assumed: RefCell::default(),
        }
    }

    /// The text of the file `name`.
    pub(crate) fn file(&self, name: &str) -> Result<String, Why> {
        if self.names.replace(self.names.get() + 1) >= FILES_MAX {
            return Err(Why::TooMuch {
                what: "files",
                most: FILES_MAX,
            });
        }
        let text = self.sources.text(name).map_err(Why::File)?;
        if text.len() > FILE_BYTES_MAX {
            return Err(Why::TooMuch {
                what: "bytes in a file",
                most: FILE_BYTES_MAX,
            });
        }
        Ok(text)
    }

    /// The CSV file `name`, read once.
    pub(crate) fn csv(&self, name: &str) -> Result<Rc<Table>, Why> {
        let known = self.files.borrow();
        if let Some((_, table)) = known.iter().find(|(n, _)| n == name) {
            return Ok(Rc::clone(table));
        }
        drop(known);
        let table = Rc::new(self.counted(Table::csv(&self.file(name)?, self.style)?)?);
        self.files
            .borrow_mut()
            .push((name.to_owned(), Rc::clone(&table)));
        Ok(table)
    }

    /// The table `name` that the caller keeps, opened once.
    fn kept(&self, name: &str) -> Result<Rc<Table>, Why> {
        let mut known = self.tables.borrow_mut();
        if let Some((_, table)) = known.iter().find(|(n, _)| n == name) {
            return Ok(Rc::clone(table));
        }
        if known.len() >= TABLES_MAX {
            return Err(Why::TooMuch {
                what: "tables",
                most: TABLES_MAX,
            });
        }
        let table = self.sources.table(name).map_err(Why::File)?;
        let table = Rc::new(Table::kept(table)?);
        known.push((name.to_owned(), Rc::clone(&table)));
        Ok(table)
    }

    /// `table`, where all tables together are not too much.
    pub(crate) fn counted(&self, table: Table) -> Result<Table, Why> {
        let size: usize = table.columns.iter().map(|c| c.values.len()).sum();
        self.count_table(size)?;
        Ok(table)
    }

    /// The values of the column at `at` of `table`. Those that the caller keeps count now, as they were not read before.
    pub(crate) fn values<'t>(&self, table: &'t Table, at: usize) -> Result<Cow<'t, [f64]>, Why> {
        let values = table.values(at)?;
        if table.kept.is_some() {
            self.count_table(values.len())?;
        }
        Ok(values)
    }

    /// Counts `size` more numbers of tables.
    fn count_table(&self, size: usize) -> Result<(), Why> {
        let all = self.table_numbers.get().saturating_add(size);
        self.table_numbers.set(all);
        if all > TABLE_NUMBERS_MAX {
            return Err(Why::TooMuch {
                what: "numbers in all tables",
                most: TABLE_NUMBERS_MAX,
            });
        }
        Ok(())
    }

    fn count_numbers(&self, more: usize) -> Result<(), Why> {
        let all = self.numbers.get().saturating_add(more);
        self.numbers.set(all);
        if all > NUMBERS_MAX {
            return Err(Why::TooMuch {
                what: "numbers in all columns",
                most: NUMBERS_MAX,
            });
        }
        Ok(())
    }
}

/// A field that is being read: the way to it, its unit.
#[derive(Clone, Copy)]
pub(crate) struct At<'a> {
    before: Option<&'a At<'a>>,
    step: Step<'a>,
    /// The unit of its numbers: empty for plain ones, `*` for whatever the field beside it says.
    unit: &'a str,
    pub(crate) around: &'a Around<'a>,
    /// Whether a column of the document's table may stand for it.
    is_filled: bool,
}

#[derive(Clone, Copy)]
enum Step<'a> {
    Name(&'a str),
    Entry(usize),
}

impl<'a> At<'a> {
    /// The document itself, or `name` of it.
    pub(crate) fn root(name: &'a str, around: &'a Around<'a>) -> Self {
        Self {
            before: None,
            step: Step::Name(name),
            unit: "",
            around,
            is_filled: false,
        }
    }

    /// The field `name` of it, in `unit`.
    pub(crate) fn field(&'a self, name: &'a str, unit: &'a str) -> Self {
        Self {
            before: Some(self),
            step: Step::Name(name),
            unit,
            around: self.around,
            is_filled: self.before.is_none(),
        }
    }

    /// Its entry `at`.
    pub(crate) fn entry(&'a self, at: usize) -> Self {
        Self {
            before: Some(self),
            step: Step::Entry(at),
            is_filled: false,
            ..*self
        }
    }

    fn name(&self) -> &'a str {
        match self.step {
            Step::Name(name) => name,
            Step::Entry(_) => "",
        }
    }

    /// The way to it: `input.curves[2].y`.
    fn path(&self) -> String {
        let mut out = self.before.map(Self::path).unwrap_or_default();
        match self.step {
            Step::Name(name) => {
                if !(out.is_empty() || name.is_empty()) {
                    out.push('.');
                }
                out.push_str(name);
            }
            Step::Entry(at) => out.push_str(&format!("[{at}]")),
        }
        out
    }

    pub(crate) fn fail(&self, why: Why) -> DocError {
        DocError::new(self.path(), why)
    }

    /// The error of a type that does not belong here.
    pub(crate) fn wrong(&self, want: &'static str, got: &Tree) -> DocError {
        let got = got.what();
        self.fail(Why::Type { want, got })
    }

    /// Notes that `text` was taken for the field.
    pub(crate) fn assume(&self, text: &str) {
        let path = self.path();
        let name = path.strip_prefix("input.").unwrap_or(&path);
        self.around
            .assumed
            .borrow_mut()
            .push(format!("{name}: {text}"));
    }
}

/// A type that a field can have.
pub(crate) trait Take: Sized {
    const SHAPE: Shape;
    /// Whether the field may be left out without a default.
    const IS_OPTIONAL: bool = false;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError>;

    /// What stands for the field where it is left out; `None` for nothing.
    fn absent(_at: &At<'_>) -> Result<Option<Self>, DocError> {
        Ok(None)
    }

    /// How a document writes it, for a default.
    fn give(&self) -> Tree {
        Tree::Null
    }
}

/// What a field takes, for the schema.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Shape {
    Number,
    Whole,
    Flag,
    Text,
    LongText,
    Length,
    Column,
    Measured,
    Rows,
    /// Columns by name.
    Columns,
    /// Rows of numbers.
    Grid,
    /// Whatever the kind says.
    Input,
    /// This many numbers.
    Few(usize),
    Choice(&'static [ChoiceSpec]),
    List(&'static Shape),
    Object(&'static [FieldSpec]),
}

/// A choice and what it means.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct ChoiceSpec {
    pub(crate) name: &'static str,
    pub(crate) text: &'static str,
}

/// A field, for the schema.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldSpec {
    pub(crate) name: &'static str,
    pub(crate) text: &'static str,
    pub(crate) unit: &'static str,
    pub(crate) shape: Shape,
    pub(crate) is_optional: bool,
    pub(crate) default: Option<fn() -> Tree>,
    /// What is taken where it is left out and has no default.
    pub(crate) absent: Option<&'static str>,
}

impl Shape {
    /// Its name in the schema.
    pub(crate) fn name(&self) -> String {
        match self {
            Self::Number => "number".into(),
            Self::Whole => "whole number".into(),
            Self::Flag => "true or false".into(),
            Self::Text | Self::LongText => "text".into(),
            Self::Length => "length".into(),
            Self::Column => "column".into(),
            Self::Measured => "measured column".into(),
            Self::Rows => "list of rows".into(),
            Self::Columns => "object of columns".into(),
            Self::Grid => "list of columns, one a row".into(),
            Self::Input => "object of the kind".into(),
            Self::Few(n) => format!("list of {n} numbers"),
            Self::Choice(_) => "choice".into(),
            Self::List(of) => format!("list: {}", of.name()),
            Self::Object(_) => "object".into(),
        }
    }

    fn choices(&self) -> Option<&'static [ChoiceSpec]> {
        match self {
            Self::Choice(list) => Some(list),
            Self::List(of) => of.choices(),
            _ => None,
        }
    }

    pub(crate) fn fields(&self) -> Option<&'static [FieldSpec]> {
        match self {
            Self::Object(list) => Some(list),
            Self::List(of) => of.fields(),
            _ => None,
        }
    }
}

/// A documentation comment as one line.
pub(crate) fn line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl FieldSpec {
    pub(crate) fn is_required(&self) -> bool {
        !self.is_optional && self.default.is_none()
    }
}

impl Serialize for FieldSpec {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut out = to.serialize_map(None)?;
        out.serialize_entry("name", self.name)?;
        out.serialize_entry("type", &self.shape.name())?;
        match self.unit {
            "" => {}
            "*" => out.serialize_entry("unit", "that of the values")?,
            unit => out.serialize_entry("unit", unit)?,
        }
        out.serialize_entry("text", &line(self.text))?;
        if self.is_required() {
            out.serialize_entry("required", &true)?;
        }
        if let Some(default) = self.default {
            out.serialize_entry("default", &default())?;
        }
        if let Some(absent) = self.absent {
            out.serialize_entry("left_out", absent)?;
        }
        if let Some(choices) = self.shape.choices() {
            out.serialize_entry("choices", choices)?;
        }
        if let Some(fields) = self.shape.fields() {
            out.serialize_entry("fields", fields)?;
        }
        out.end()
    }
}

/// Checks that `tree` is an object with no other fields than `known`.
pub(crate) fn check_fields(
    tree: &Tree,
    known: &'static [FieldSpec],
    at: &At<'_>,
) -> Result<(), DocError> {
    let Tree::Object(fields) = tree else {
        return Err(at.wrong("an object", tree));
    };
    let is_strange = |name: &str| known.iter().all(|f| f.name != name);
    match fields.iter().find(|(name, _)| is_strange(name)) {
        Some((name, _)) => Err(at.fail(Why::Unknown {
            got: shown(name),
            known: known.iter().map(|f| f.name.to_owned()).collect(),
        })),
        None => Ok(()),
    }
}

/// A struct whose fields a document gives: its comments are the texts of the schema, `[unit]` the unit of a field,
/// `= value` what it is where it is left out, `else "text"` what is taken then in words.
macro_rules! inputs {
    ($(
        $(#[doc = $about:literal])+
        struct $name:ident {
            $(
                $(#[doc = $doc:literal])+
                $field:ident : $ty:ty $([$unit:literal])? $(= $default:expr)? $(, else $absent:literal)?;
            )*
        }
    )*) => {$(
        $(#[doc = $about])+
        #[derive(Debug)]
        pub(crate) struct $name {
            $( $(#[doc = $doc])+ pub(crate) $field: $ty, )*
        }

        impl $name {
            pub(crate) const FIELDS: &'static [$crate::take::FieldSpec] = &[$(
                $crate::take::FieldSpec {
                    name: stringify!($field),
                    text: concat!($($doc),+),
                    unit: concat!($($unit)?),
                    shape: <$ty as $crate::take::Take>::SHAPE,
                    is_optional: <$ty as $crate::take::Take>::IS_OPTIONAL,
                    default: inputs!(@default $ty $(, $default)?),
                    absent: inputs!(@absent $($absent)?),
                },
            )*];
        }

        impl $crate::take::Take for $name {
            const SHAPE: $crate::take::Shape = $crate::take::Shape::Object(Self::FIELDS);

            fn take(
                tree: &$crate::tree::Tree,
                at: &$crate::take::At<'_>,
            ) -> Result<Self, $crate::error::DocError> {
                $crate::take::check_fields(tree, Self::FIELDS, at)?;
                Ok(Self {$(
                    $field: {
                        let at = at.field(stringify!($field), concat!($($unit)?));
                        let given = match tree.get(stringify!($field)) {
                            None | Some($crate::tree::Tree::Null) => {
                                <$ty as $crate::take::Take>::absent(&at)?
                            }
                            Some(tree) => Some(<$ty as $crate::take::Take>::take(tree, &at)?),
                        };
                        inputs!(@else given, at $(, $absent)?);
                        inputs!(@given given, at, concat!($($doc),+) $(, $default)?)
                    },
                )*})
            }
        }
    )*};
    (@default $ty:ty) => { None };
    (@default $ty:ty, $default:expr) => {
        Some(|| {
            let value: $ty = $default;
            $crate::take::Take::give(&value)
        })
    };
    (@absent) => { None };
    (@absent $absent:literal) => { Some($absent) };
    (@else $given:ident, $at:ident) => {};
    (@else $given:ident, $at:ident, $absent:literal) => {
        if let Some(None) = $given {
            $at.assume($absent);
        }
    };
    (@given $given:ident, $at:ident, $doc:expr) => {
        $crate::take::given($given, &$at)?
    };
    (@given $given:ident, $at:ident, $doc:expr, $default:expr) => {
        match $given {
            Some(given) => given,
            None => $crate::take::by_default($default, $doc, &$at),
        }
    };
}
pub(crate) use inputs;

/// The names of choices and what they stand for.
macro_rules! choices {
    ($($ty:ty { $($name:literal => $value:expr, $text:literal;)+ })*) => {$(
        impl $crate::take::Take for $ty {
            const SHAPE: $crate::take::Shape = $crate::take::Shape::Choice(&[$(
                $crate::take::ChoiceSpec { name: $name, text: $text },
            )+]);

            fn take(
                tree: &$crate::tree::Tree,
                at: &$crate::take::At<'_>,
            ) -> Result<Self, $crate::error::DocError> {
                let $crate::tree::Tree::Text(name) = tree else {
                    return Err(at.wrong("the name of a choice", tree));
                };
                match name.as_str() {
                    $($name => Ok($value),)+
                    _ => Err(at.fail($crate::error::Why::Unknown {
                        got: $crate::error::shown(name),
                        known: vec![$($name.to_owned()),+],
                    })),
                }
            }

            fn give(&self) -> $crate::tree::Tree {
                $(if *self == $value {
                    return $crate::tree::Tree::Text($name.to_owned());
                })+
                $crate::tree::Tree::Null
            }
        }
    )*};
}
pub(crate) use choices;

/// What was given or stands for it, else the error of a field that is missing.
pub(crate) fn given<T>(value: Option<T>, at: &At<'_>) -> Result<T, DocError> {
    value.ok_or_else(|| {
        let data = at.around.data.as_ref().filter(|_| at.is_filled);
        let columns = data.map(|t| t.headers()).unwrap_or_default();
        at.fail(Why::Missing { columns })
    })
}

/// The default of a field, noted with the first sentence of its text.
pub(crate) fn by_default<T: Take>(value: T, text: &str, at: &At<'_>) -> T {
    let written = match value.give() {
        Tree::Text(text) => text,
        Tree::Flag(false) => return value,
        other => serde_json::to_string(&other).unwrap_or_default(),
    };
    let text = line(text);
    let text = text.split([';', ':']).next().unwrap_or_default();
    let text = text.split(". ").next().unwrap_or_default();
    let text = text.trim_end_matches('.');
    let unit = if at.unit == "*" { "" } else { at.unit };
    let space = if unit.is_empty() { "" } else { " " };
    at.assume(&format!("{written}{space}{unit} ({text})"));
    value
}

impl<T: Take> Take for Option<T> {
    const SHAPE: Shape = T::SHAPE;
    const IS_OPTIONAL: bool = true;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        T::take(tree, at).map(Some)
    }

    fn absent(at: &At<'_>) -> Result<Option<Self>, DocError> {
        T::absent(at).map(Some)
    }
}

impl<T: Take> Take for Vec<T> {
    const SHAPE: Shape = Shape::List(&T::SHAPE);

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let entries = tree.entries().ok_or_else(|| at.wrong("a list", tree))?;
        if entries.len() > ENTRIES_MAX {
            return Err(at.fail(Why::TooMuch {
                what: "entries",
                most: ENTRIES_MAX,
            }));
        }
        let entry = |(i, tree): (usize, std::borrow::Cow<'_, Tree>)| T::take(&tree, &at.entry(i));
        entries.enumerate().map(entry).collect()
    }

    fn give(&self) -> Tree {
        Tree::List(self.iter().map(Take::give).collect())
    }
}

impl Take for bool {
    const SHAPE: Shape = Shape::Flag;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Flag(v) => Ok(*v),
            _ => Err(at.wrong("true or false", tree)),
        }
    }

    fn give(&self) -> Tree {
        Tree::Flag(*self)
    }
}

impl Take for f64 {
    const SHAPE: Shape = Shape::Number;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Number(v) => Ok(*v),
            Tree::Text(text) => {
                let (value, unit) = number_and_unit(text)
                    .ok_or_else(|| at.fail(Why::Value("a number with a unit, as `3.3 kHz`")))?;
                Ok(units::scaled(value, factor(unit, at)?))
            }
            _ => Err(at.wrong("a number", tree)),
        }
    }

    fn give(&self) -> Tree {
        Tree::Number(*self)
    }
}

impl Take for u32 {
    const SHAPE: Shape = Shape::Whole;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Number(v) if *v >= 0.0 && *v <= f64::from(Self::MAX) && *v == v.trunc() => {
                Ok(*v as Self)
            }
            Tree::Number(_) => Err(at.fail(Why::Value("a whole number from 0 belongs here"))),
            _ => Err(at.wrong("a whole number", tree)),
        }
    }

    fn give(&self) -> Tree {
        Tree::Number(f64::from(*self))
    }
}

impl<T: Take, const N: usize> Take for [T; N] {
    const SHAPE: Shape = Shape::Few(N);

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let entries = tree.entries().ok_or_else(|| at.wrong("a list", tree))?;
        let got = entries.len();
        if got != N {
            return Err(at.fail(Why::Lengths { want: N, got }));
        }
        let entry = |(i, tree): (usize, Cow<'_, Tree>)| T::take(&tree, &at.entry(i));
        let entries = entries.enumerate().map(entry);
        let entries = entries.collect::<Result<Vec<T>, _>>()?;
        let count = |_| at.fail(Why::Lengths { want: N, got });
        entries.try_into().map_err(count)
    }

    fn give(&self) -> Tree {
        Tree::List(self.iter().map(Take::give).collect())
    }
}

/// A name or a title.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Text(pub(crate) String);

impl Take for Text {
    const SHAPE: Shape = Shape::Text;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let Tree::Text(text) = tree else {
            return Err(at.wrong("a text", tree));
        };
        if text.len() > TEXT_BYTES_MAX {
            return Err(at.fail(Why::TooMuch {
                what: "bytes in a text",
                most: TEXT_BYTES_MAX,
            }));
        }
        if text.chars().any(is_unseen) {
            return Err(at.fail(Why::Value("a text without control characters belongs here")));
        }
        Ok(Self(text.clone()))
    }

    fn give(&self) -> Tree {
        Tree::Text(self.0.clone())
    }
}

/// A character that is not seen, or that turns the others round, so that a text reads as another one.
fn is_unseen(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// A whole file, within the document.
#[derive(Clone, Debug)]
pub(crate) struct LongText(pub(crate) String);

impl Take for LongText {
    const SHAPE: Shape = Shape::LongText;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Text(text) => Ok(Self(text.clone())),
            _ => Err(at.wrong("a text", tree)),
        }
    }
}

/// A length on paper, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Length(pub(crate) f32);

impl Take for Length {
    const SHAPE: Shape = Shape::Length;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let Tree::Text(text) = tree else {
            return Err(at.wrong("a length with its unit, as `80 mm` or `9 pt`,", tree));
        };
        let wrong = || {
            at.fail(Why::Value(
                "a length with its unit belongs here, as `80 mm`",
            ))
        };
        let (value, unit) = number_and_unit(text).ok_or_else(wrong)?;
        let mm = value * units::factor(unit, "mm").ok_or_else(wrong)?;
        Ok(Self(mm as f32))
    }

    fn give(&self) -> Tree {
        Tree::Text(format!("{} mm", self.0))
    }
}

/// The two parts of `3.3 kHz` or `80mm`.
fn number_and_unit(text: &str) -> Option<(f64, &str)> {
    let text = text.trim();
    let is_number = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+');
    let mut end = text.find(|c| !is_number(c)).unwrap_or(text.len());
    // an exponent, but not the unit `eV`
    if let Some(power) = text[end..].strip_prefix(['e', 'E']) {
        let digits = power.strip_prefix(['-', '+']).unwrap_or(power);
        let count = digits.bytes().take_while(u8::is_ascii_digit).count();
        if count > 0 {
            end += 1 + power.len() - digits.len() + count;
        }
    }
    let value: f64 = text[..end].parse().ok()?;
    value.is_finite().then_some((value, text[end..].trim()))
}

/// How many of the unit of `at` one `unit` is.
fn factor(unit: &str, at: &At<'_>) -> Result<f64, DocError> {
    if at.unit == "*" {
        return Ok(1.0);
    }
    units::factor(unit, at.unit).ok_or_else(|| {
        at.fail(Why::Unit {
            got: shown(unit),
            want: at.unit.to_owned(),
        })
    })
}

inputs! {
    /// A column of numbers that is not written out.
    struct ColumnFrom {
        /// The numbers themselves; `null` for one that is missing.
        values: Option<Plain>;
        /// The column of a table: its name, without its unit if need be, or its number from 1.
        column: Option<ColumnName>;
        /// The CSV file of that column; without it, `data` of the document.
        csv: Option<Text>;
        /// The table of the app with that column; without it, `data` of the document.
        table: Option<Text>;
        /// The first of evenly spaced numbers.
        from: Option<Beside> ["*"];
        /// From one evenly spaced number to the next.
        step: Option<Beside> ["*"];
        /// How many evenly spaced numbers.
        count: Option<u32>;
        /// The unit they are given in, where it is another than that of the field: `kHz`.
        unit: Option<Text>;
        /// What each is multiplied by, before its unit is looked at.
        times: Option<f64>;
    }
}

/// Numbers written out.
#[derive(Debug)]
pub(crate) struct Plain(Vec<f64>);

impl Take for Plain {
    const SHAPE: Shape = Shape::Column;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Numbers(list) => Ok(Self(list.clone())),
            Tree::List(list) => {
                let mut wrong = list.iter().enumerate();
                let wrong = wrong.find(|(_, v)| !matches!(v, Tree::Null | Tree::Number(_)));
                let (i, entry) = wrong.unwrap_or((0, tree));
                Err(at.entry(i).wrong("a number", entry))
            }
            _ => Err(at.wrong("a list of numbers", tree)),
        }
    }
}

/// The name of a column or its number from 1.
#[derive(Debug)]
pub(crate) enum ColumnName {
    Name(String),
    Number(u32),
}

impl Take for ColumnName {
    const SHAPE: Shape = Shape::Text;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        match tree {
            Tree::Number(_) => u32::take(tree, at).map(Self::Number),
            _ => Text::take(tree, at).map(|t| Self::Name(t.0)),
        }
    }
}

/// Numbers as they stand somewhere, with what is said of them there.
#[derive(Clone, Debug, Default)]
struct Raw {
    values: Vec<f64>,
    unit: Option<String>,
    title: Option<String>,
}

impl Raw {
    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let raw = match tree {
            Tree::Numbers(_) | Tree::List(_) => Self {
                values: Plain::take(tree, at)?.0,
                ..Self::default()
            },
            Tree::Text(_) => Self::named(&ColumnName::take(tree, at)?, None, at)?,
            Tree::Object(_) => Self::given(ColumnFrom::take(tree, at)?, at)?,
            _ => return Err(at.wrong("numbers or the name of a column", tree)),
        };
        let counted = at.around.count_numbers(raw.values.len());
        counted.map_err(|why| at.fail(why)).map(|()| raw)
    }

    fn given(from: ColumnFrom, at: &At<'_>) -> Result<Self, DocError> {
        let from_unit = from.unit.as_ref().map(|t| t.0.clone());
        let mut out = match (from.values, &from.column, from.from, from.step, from.count) {
            (Some(Plain(values)), None, None, None, None)
                if from.csv.is_none() && from.table.is_none() =>
            {
                Self {
                    values,
                    ..Self::default()
                }
            }
            (None, Some(name), None, None, None) => {
                let table = match (&from.csv, &from.table) {
                    (None, None) => None,
                    (Some(Text(csv)), None) => Some(at.around.csv(csv)),
                    (None, Some(Text(table))) => Some(at.around.kept(table)),
                    (Some(_), Some(_)) => {
                        let why = "a column is of one place: `csv` or `table`, not both";
                        Some(Err(Why::Value(why)))
                    }
                };
                Self::named(name, table.transpose().map_err(|why| at.fail(why))?, at)?
            }
            (None, None, Some(from), Some(step), Some(count)) => {
                if count as usize > NUMBERS_MAX {
                    let what = "numbers in all columns";
                    let most = NUMBERS_MAX;
                    return Err(at.fail(Why::TooMuch { what, most }));
                }
                // in the unit of the column, else in the one that either has
                let unit = from_unit.or_else(|| from.unit.clone());
                let unit = unit.or_else(|| step.unit.clone());
                let to = Units::kept(unit.as_deref().unwrap_or_default());
                let from = from.turned(&to, &at.field("from", "*"))?;
                let step = step.turned(&to, &at.field("step", "*"))?;
                let value = |i| from + step * f64::from(i);
                Self {
                    values: (0..count).map(value).collect(),
                    unit,
                    ..Self::default()
                }
            }
            _ => {
                return Err(at.fail(Why::Value(
                    "one of these belongs here: values; column; from, step and count",
                )));
            }
        };
        if let Some(times) = from.times {
            out.values.iter_mut().for_each(|v| *v *= times);
        }
        if let Some(Text(unit)) = from.unit {
            out.unit = Some(unit);
        }
        Ok(out)
    }

    /// The column `name` of `table`, or of the table of the document.
    fn named(name: &ColumnName, table: Option<Rc<Table>>, at: &At<'_>) -> Result<Self, DocError> {
        let table = table.or_else(|| at.around.data.clone()).ok_or_else(|| {
            at.fail(Why::Value(
                "a column is named, but the document has no `data` to look for it in",
            ))
        })?;
        let (column, got) = match name {
            ColumnName::Name(name) => (table.find(name), shown(name)),
            ColumnName::Number(n) => ((*n as usize).checked_sub(1), n.to_string()),
        };
        match column.filter(|c| *c < table.columns.len()) {
            Some(column) => Self::column(&table, column, at),
            None => Err(at.fail(Why::Unknown {
                got,
                known: table.headers(),
            })),
        }
    }

    fn column(table: &Table, column: usize, at: &At<'_>) -> Result<Self, DocError> {
        let values = at.around.values(table, column);
        let values = values.map_err(|why| at.fail(why))?;
        let (title, unit) = table.columns[column].named();
        Ok(Self {
            values: values.into_owned(),
            unit: unit.map(str::to_owned),
            title: (!title.is_empty()).then(|| title.to_owned()),
        })
    }

    /// The column of the document's table that stands for a field left out: the one of its name, or the next one where
    /// they have none.
    fn absent(at: &At<'_>) -> Result<Option<Self>, DocError> {
        let Some(table) = at.around.data.as_ref().filter(|_| at.is_filled) else {
            return Ok(None);
        };
        let column = if table.has_header {
            table.find(at.name())
        } else {
            let next = at.around.next_column.get();
            at.around.next_column.set(next + 1);
            (next < table.columns.len()).then_some(next)
        };
        let Some(column) = column else {
            return Ok(None);
        };
        let raw = Self::column(table, column, at)?;
        if table.has_header {
            let header = &table.columns[column].header;
            at.assume(&format!("the column `{header}` of the data"));
        } else {
            at.assume(&format!(
                "column {} of the data, which has no names",
                column + 1
            ));
        }
        let counted = at.around.count_numbers(raw.values.len());
        counted.map_err(|why| at.fail(why)).map(|()| Some(raw))
    }
}

/// A column of numbers in the unit of its field, NaN for a missing one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Numbers(pub(crate) Vec<f64>);

impl Numbers {
    fn of(raw: Raw, at: &At<'_>) -> Result<Self, DocError> {
        let mut values = raw.values;
        if let Some(unit) = &raw.unit {
            let k = factor(unit, at)?;
            if k != 1.0 {
                values.iter_mut().for_each(|v| *v = units::scaled(*v, k));
            }
        }
        Ok(Self(values))
    }
}

impl Take for Numbers {
    const SHAPE: Shape = Shape::Column;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        Self::of(Raw::take(tree, at)?, at)
    }

    fn absent(at: &At<'_>) -> Result<Option<Self>, DocError> {
        Raw::absent(at)?.map(|raw| Self::of(raw, at)).transpose()
    }

    fn give(&self) -> Tree {
        Tree::Numbers(self.0.clone())
    }
}

/// The unit that values were given in, and the one that they have now.
#[derive(Clone, Debug)]
pub(crate) struct Units {
    given: String,
    now: String,
}

impl Units {
    /// Values given in `given`, and turned into its bare unit.
    pub(crate) fn bared(given: &str) -> Self {
        Self {
            given: given.to_owned(),
            now: units::bare(given).0,
        }
    }

    /// Values that stay in the unit `unit` that they were given in.
    pub(crate) fn kept(unit: &str) -> Self {
        Self {
            given: unit.to_owned(),
            now: unit.to_owned(),
        }
    }

    /// The unit that the values have now.
    pub(crate) fn now(&self) -> &str {
        &self.now
    }

    /// What a value in the unit `own`, or without one in that of the values, is multiplied by.
    fn factor(&self, own: Option<&str>, at: &At<'_>) -> Result<f64, DocError> {
        let from = own.unwrap_or(&self.given);
        units::factor(from, &self.now).ok_or_else(|| {
            at.fail(Why::Unit {
                got: shown(from),
                want: shown(&self.now),
            })
        })
    }
}

/// A number that goes with values: in the unit that those were given in, or in one of its own.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Beside {
    value: f64,
    unit: Option<String>,
}

impl Beside {
    /// It as the values are now.
    pub(crate) fn turned(&self, to: &Units, at: &At<'_>) -> Result<f64, DocError> {
        let k = to.factor(self.unit.as_deref(), at)?;
        Ok(units::scaled(self.value, k))
    }

    /// Two or more of them, those of the field `name` of `at`.
    pub(crate) fn all<const N: usize>(
        list: &[Self; N],
        to: &Units,
        at: &At<'_>,
    ) -> Result<[f64; N], DocError> {
        let mut out = [0.0; N];
        for (i, (one, out)) in list.iter().zip(&mut out).enumerate() {
            *out = one.turned(to, &at.entry(i))?;
        }
        Ok(out)
    }
}

impl Take for Beside {
    const SHAPE: Shape = Shape::Number;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let (value, unit) = match tree {
            Tree::Text(text) => number_and_unit(text)
                .ok_or_else(|| at.fail(Why::Value("a number with a unit, as `3.3 kHz`")))?,
            _ => (f64::take(tree, at)?, ""),
        };
        let unit = (!unit.is_empty()).then(|| unit.to_owned());
        Ok(Self { value, unit })
    }
}

/// Numbers that go with values, as [`Beside`] does.
#[derive(Clone, Debug)]
pub(crate) struct BesideColumn(Raw);

impl BesideColumn {
    /// `values` in `unit`, where they have one.
    pub(crate) fn new(values: Vec<f64>, unit: Option<&str>) -> Self {
        Self(Raw {
            values,
            unit: unit.map(str::to_owned),
            title: None,
        })
    }

    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        self.0.values.len()
    }

    /// The unit that they were given in.
    pub(crate) fn unit(&self) -> Option<&str> {
        self.0.unit.as_deref()
    }

    /// They as the values are now.
    pub(crate) fn turned(self, to: &Units, at: &At<'_>) -> Result<Vec<f64>, DocError> {
        let k = to.factor(self.unit(), at)?;
        let mut values = self.0.values;
        if k != 1.0 {
            values.iter_mut().for_each(|v| *v = units::scaled(*v, k));
        }
        Ok(values)
    }
}

impl Take for BesideColumn {
    const SHAPE: Shape = Shape::Column;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        Raw::take(tree, at).map(Self)
    }

    fn absent(at: &At<'_>) -> Result<Option<Self>, DocError> {
        Ok(Raw::absent(at)?.map(Self))
    }
}

/// A column of numbers with what they count and their unit.
#[derive(Clone, Debug)]
pub(crate) struct Measured {
    pub(crate) title: String,
    pub(crate) unit: String,
    /// The unit that they were given in, and [`Self::unit`].
    pub(crate) units: Units,
    pub(crate) values: Vec<f64>,
}

inputs! {
    /// A column with its title and its unit.
    struct MeasuredFrom {
        /// What the numbers count, without the unit; the name of the column if left out.
        title: Option<Text>;
        /// Their unit: `V`, `mV`, `counts`; that of the column if left out.
        unit: Option<Text>;
        /// The numbers.
        values: Values ["*"];
    }
}

/// The numbers of a [`Measured`].
#[derive(Debug)]
pub(crate) struct Values(Raw);

impl Take for Values {
    const SHAPE: Shape = Shape::Column;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        Raw::take(tree, at).map(Self)
    }
}

impl Measured {
    pub(crate) const FIELDS: &'static [FieldSpec] = MeasuredFrom::FIELDS;

    fn of(raw: Raw, at: &At<'_>) -> Self {
        let title = raw.title.unwrap_or_else(|| {
            let mut name = at.name().replace('_', " ");
            if let Some(first) = name.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            name
        });
        let given = raw.unit.unwrap_or_default();
        let (unit, k) = units::bare(&given);
        let mut values = raw.values;
        if k != 1.0 {
            values.iter_mut().for_each(|v| *v = units::scaled(*v, k));
        }
        let units = Units {
            given,
            now: unit.clone(),
        };
        Self {
            title,
            unit,
            units,
            values,
        }
    }

    /// As the kinds of the sciences take it.
    pub(crate) fn quantity(self) -> ve_chart_kinds::science::Quantity {
        ve_chart_kinds::science::Quantity::new(self.title, self.unit.as_str(), self.values)
    }
}

impl Take for Measured {
    const SHAPE: Shape = Shape::Measured;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        // an object of a column alone, as `{"csv": …}`, is the numbers
        let is_column = |(name, _): &(String, Tree)| Self::FIELDS.iter().all(|f| f.name != name);
        let raw = match tree {
            Tree::Object(fields) if !fields.iter().any(is_column) => {
                let from = MeasuredFrom::take(tree, at)?;
                let mut raw = from.values.0;
                if let Some(Text(unit)) = from.unit {
                    if let Some(got) = raw.unit.filter(|got| *got != unit) {
                        let k = units::factor(&got, &unit).ok_or_else(|| {
                            at.field("unit", "").fail(Why::Unit {
                                got: shown(&got),
                                want: shown(&unit),
                            })
                        })?;
                        raw.values
                            .iter_mut()
                            .for_each(|v| *v = units::scaled(*v, k));
                    }
                    raw.unit = Some(unit);
                }
                raw.title = from.title.map(|t| t.0).or(raw.title);
                raw
            }
            _ => Raw::take(tree, at)?,
        };
        Ok(Self::of(raw, at))
    }

    fn absent(at: &At<'_>) -> Result<Option<Self>, DocError> {
        Ok(Raw::absent(at)?.map(|raw| Self::of(raw, at)))
    }
}

/// The fields of a column that is not written out, for the schema.
pub(crate) const COLUMN_FIELDS: &[FieldSpec] = ColumnFrom::FIELDS;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_ends_where_its_unit_begins() {
        assert_eq!(number_and_unit("3.3 kHz"), Some((3.3, "kHz")));
        assert_eq!(number_and_unit("80mm"), Some((80.0, "mm")));
        assert_eq!(number_and_unit("-1e-3 V"), Some((-1e-3, "V")));
        assert_eq!(number_and_unit("5eV"), Some((5.0, "eV")));
        assert_eq!(number_and_unit("V"), None);
        assert_eq!(number_and_unit(""), None);
    }
}
