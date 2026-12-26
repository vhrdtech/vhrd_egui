//! The table of a document, which its columns are looked for in.

use crate::error::{DocError, Why};
use crate::limits::{NUMBERS_MAX, TABLE_COLUMNS_MAX};
use crate::table::{Cell, Style, Table, TableColumn};
use crate::take::{Around, At, LongText, Shape, Take, Text, choices, inputs};
use crate::tree::Tree;

/// The sign of decimals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decimal {
    Point,
    Comma,
}

choices! {
    Decimal {
        "point" => Self::Point, "1.5";
        "comma" => Self::Comma, "1,5";
    }
}

inputs! {
    /// A table: a file, or one of the others.
    struct Data {
        /// The name of a CSV file. Its first line may name the columns, with units: `Gain (dB)`.
        csv: Option<Text>;
        /// The name of a table that the app keeps, where it has any.
        table: Option<Text>;
        /// The text of a CSV file.
        text: Option<LongText>;
        /// Rows of cells; the first may name the columns.
        rows: Option<Rows>;
        /// Columns by their names, which may have units: `{"Gain (dB)": [1, 2]}`.
        columns: Option<Columns>;
        /// The sign between two cells, where it is not the one that the first line has most of: `,`, `;` or a tab.
        separator: Option<Text>;
        /// The sign of decimals in a text.
        decimal: Option<Decimal>;
    }
}

/// Rows of cells.
#[derive(Debug)]
pub(crate) struct Rows(Vec<Vec<Cell>>);

impl Take for Rows {
    const SHAPE: Shape = Shape::Rows;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let rows = tree.entries().ok_or_else(|| at.wrong("a list", tree))?;
        let mut left = NUMBERS_MAX;
        let mut out = Vec::new();
        for (i, row) in rows.enumerate() {
            let at = at.entry(i);
            let cells = row.entries().ok_or_else(|| at.wrong("a list", &row))?;
            left = left.checked_sub(cells.len().max(1)).ok_or_else(|| {
                at.fail(Why::TooMuch {
                    what: "cells",
                    most: NUMBERS_MAX,
                })
            })?;
            let cell = |(i, cell): (usize, std::borrow::Cow<'_, Tree>)| match &*cell {
                Tree::Null => Ok(Cell::Number(f64::NAN)),
                Tree::Number(v) => Ok(Cell::Number(*v)),
                Tree::Text(text) => Ok(Cell::Text(text.clone())),
                other => Err(at.entry(i).wrong("a number or a text", other)),
            };
            out.push(cells.enumerate().map(cell).collect::<Result<_, _>>()?);
        }
        Ok(Self(out))
    }
}

/// Columns by name.
#[derive(Debug)]
pub(crate) struct Columns(Vec<TableColumn>);

impl Take for Columns {
    const SHAPE: Shape = Shape::Columns;

    fn take(tree: &Tree, at: &At<'_>) -> Result<Self, DocError> {
        let Tree::Object(columns) = tree else {
            return Err(at.wrong("an object", tree));
        };
        if columns.len() > TABLE_COLUMNS_MAX {
            return Err(at.fail(Why::TooMuch {
                what: "columns in a table",
                most: TABLE_COLUMNS_MAX,
            }));
        }
        let column = |(name, values): &(String, Tree)| match values {
            Tree::Numbers(values) => Ok(TableColumn {
                header: Text::take(&Tree::Text(name.clone()), at)?.0,
                values: values.clone(),
                ..TableColumn::default()
            }),
            other => Err(at.field(name, "").wrong("a list of numbers", other)),
        };
        columns
            .iter()
            .map(column)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl Data {
    /// Reads the table and hands it to `around`, for the columns of the inputs.
    pub(crate) fn read(self, at: &At<'_>) -> Result<(Table, Style), DocError> {
        let around: &Around<'_> = at.around;
        let separator = match self.separator.as_ref().map(|t| t.0.as_str()) {
            None => None,
            Some("tab") => Some('\t'),
            Some(text) => {
                let mut chars = text.chars();
                let sign = chars.next().filter(|c| *c != '"' && chars.next().is_none());
                Some(sign.ok_or_else(|| {
                    let at = at.field("separator", "");
                    at.fail(Why::Value("one character belongs here, or `tab`"))
                })?)
            }
        };
        let style = Style {
            separator,
            has_comma: self.decimal == Some(Decimal::Comma),
        };
        let table = match (self.csv, self.table, self.text, self.rows, self.columns) {
            (Some(Text(name)), None, None, None, None) => {
                let text = around
                    .file(&name)
                    .map_err(|why| at.field("csv", "").fail(why))?;
                Table::csv(&text, style)
            }
            (None, Some(Text(name)), None, None, None) => {
                let kept = around.sources.table(&name).map_err(Why::File);
                let kept = kept.map_err(|why| at.field("table", "").fail(why))?;
                Table::kept(kept)
            }
            (None, None, Some(LongText(text)), None, None) => Table::csv(&text, style),
            (None, None, None, Some(Rows(rows)), None) => {
                let mut table = Table::default();
                let mut rows = rows.iter().enumerate();
                let added = rows.try_for_each(|(i, row)| table.add(i + 1, row, style.has_comma));
                added.map(|()| table)
            }
            (None, None, None, None, Some(Columns(columns))) => Ok(Table {
                rows: columns
                    .iter()
                    .map(|c| c.values.len())
                    .max()
                    .unwrap_or_default(),
                has_header: true,
                columns,
                kept: None,
            }),
            _ => Err(Why::Value(
                "one of these belongs here: csv, table, text, rows, columns",
            )),
        };
        let table = table.and_then(|t| around.counted(t));
        let table = table.map_err(|why| at.fail(why))?;
        if table.columns.is_empty() {
            return Err(at.fail(Why::Value("a table without a column")));
        }
        Ok((table, style))
    }
}
