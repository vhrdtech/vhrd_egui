//! What was read from the data of a chart: values with their errors and units, and tables of them.

use std::fmt::{Display, Write as _};

use serde::Serialize;
use ve_chart::Unit;
use ve_chart_kinds::Value;

use crate::limits::READ_ROWS_MAX;

/// What was read from a chart's data.
#[derive(Clone, Debug, Default, Serialize)]
#[non_exhaustive]
pub struct Read {
    /// Single values, the most asked for first.
    pub facts: Vec<Fact>,
    /// Lists of values: peaks, crossings, parameters.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tables: Vec<ReadTable>,
}

/// One value, or why there is none.
#[derive(Clone, Debug, Serialize)]
#[non_exhaustive]
pub struct Fact {
    /// What it is.
    pub name: String,
    /// The value in `unit`; `None` where it could not be read, which `text` explains, and for one in words.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// Its standard error in `unit`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<f64>,
    /// Its unit, without a prefix.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// It as a person reads it, with its error; the reason where there is no value.
    pub text: String,
}

/// A list of values.
#[derive(Clone, Debug, Serialize)]
#[non_exhaustive]
pub struct ReadTable {
    /// What it lists.
    pub name: String,
    /// The names of its columns.
    pub columns: Vec<ReadColumn>,
    /// Its rows, a cell for each column.
    pub rows: Vec<Vec<ReadCell>>,
    /// How many rows are not in it, as there are more than [`READ_ROWS_MAX`].
    #[serde(skip_serializing_if = "is_zero")]
    pub left_out: usize,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde gives a reference")]
fn is_zero(count: &usize) -> bool {
    *count == 0
}

/// A column of a [`ReadTable`].
#[derive(Clone, Debug, Serialize)]
pub struct ReadColumn {
    /// What it holds.
    pub name: &'static str,
    /// The unit of its numbers.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
}

/// A cell of a [`ReadTable`].
#[derive(Clone, Debug, Serialize)]
#[serde(untagged)]
pub enum ReadCell {
    /// A number in the unit of its column.
    Number(f64),
    /// Words.
    Text(String),
    /// Nothing.
    None,
}

impl From<f64> for ReadCell {
    fn from(v: f64) -> Self {
        if v.is_finite() {
            Self::Number(v)
        } else {
            Self::None
        }
    }
}

impl From<usize> for ReadCell {
    fn from(v: usize) -> Self {
        Self::Number(v as f64)
    }
}

impl From<&str> for ReadCell {
    fn from(v: &str) -> Self {
        Self::Text(v.to_owned())
    }
}

impl From<String> for ReadCell {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

impl<T: Into<Self>> From<Option<T>> for ReadCell {
    fn from(v: Option<T>) -> Self {
        v.map_or(Self::None, Into::into)
    }
}

impl Read {
    /// Adds a value.
    pub(crate) fn value(&mut self, name: &str, value: Value, unit: &str) {
        let text = value.text(&Unit::new(unit));
        let known = value.value.is_finite();
        self.facts.push(Fact {
            name: name.to_owned(),
            value: known.then_some(value.value),
            error: value.error.filter(|e| known && e.is_finite()),
            unit: unit.to_owned(),
            text,
        });
    }

    /// Adds a number without an error.
    pub(crate) fn number(&mut self, name: &str, value: f64, unit: &str) {
        self.value(name, Value::exact(value), unit);
    }

    pub(crate) fn count(&mut self, name: &str, count: usize) {
        self.number(name, count as f64, "");
    }

    /// Adds words.
    pub(crate) fn words(&mut self, name: &str, text: impl Display) {
        self.facts.push(Fact {
            name: name.to_owned(),
            value: None,
            error: None,
            unit: String::new(),
            text: text.to_string(),
        });
    }

    /// Adds a value, or why there is none.
    pub(crate) fn result(&mut self, name: &str, value: Result<Value, impl Display>, unit: &str) {
        match value {
            Ok(value) => self.value(name, value, unit),
            Err(why) => self.words(name, format_args!("not read: {why}")),
        }
    }

    /// Adds a list, where there is anything in it.
    pub(crate) fn table<const N: usize>(
        &mut self,
        name: &str,
        columns: [(&'static str, &str); N],
        rows: impl IntoIterator<Item = [ReadCell; N]>,
    ) {
        let mut rows = rows.into_iter();
        let shown: Vec<_> = rows.by_ref().take(READ_ROWS_MAX).map(Vec::from).collect();
        if !shown.is_empty() {
            self.tables.push(ReadTable {
                name: name.to_owned(),
                columns: columns
                    .map(|(name, unit)| ReadColumn {
                        name,
                        unit: unit.to_owned(),
                    })
                    .into(),
                rows: shown,
                left_out: rows.count(),
            });
        }
    }

    /// It as text, a line for each value and each row.
    pub fn text(&self) -> String {
        let mut out = String::new();
        // Writing into a `String` cannot fail.
        for fact in &self.facts {
            let _ = writeln!(out, "{}: {}", fact.name, fact.text);
        }
        for table in &self.tables {
            let _ = writeln!(out, "{}:", table.name);
            for row in &table.rows {
                let mut space = "  ";
                for (column, cell) in table.columns.iter().zip(row) {
                    let text = match cell {
                        ReadCell::None => continue,
                        ReadCell::Text(text) => text.clone(),
                        ReadCell::Number(v) => Unit::new(column.unit.as_str()).text(*v),
                    };
                    let _ = write!(out, "{space}{} {text}", column.name);
                    space = ", ";
                }
                out.push('\n');
            }
            if table.left_out > 0 {
                let _ = writeln!(out, "  and {} more", table.left_out);
            }
        }
        out
    }
}
