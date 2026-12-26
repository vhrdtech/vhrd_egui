//! Tables of numbers: a CSV file, or rows of cells.

use std::borrow::Cow;
use std::fmt;
use std::rc::Rc;

use crate::error::{FileError, Why, shown};
use crate::limits::{NUMBERS_MAX, TABLE_COLUMNS_MAX, TABLE_NUMBERS_MAX};
use crate::sources::SourceTable;
use crate::units::header;

/// How a table is written.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Style {
    /// The sign between two cells; `None` for the one that the first line has most of.
    pub(crate) separator: Option<char>,
    /// Whether decimals follow a comma.
    pub(crate) has_comma: bool,
}

/// Columns of numbers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Table {
    pub(crate) columns: Vec<TableColumn>,
    /// Whether its first line names the columns.
    pub(crate) has_header: bool,
    /// Its rows so far, without the header.
    pub(crate) rows: usize,
    /// Where the values of its columns are read when they are asked for; the columns themselves have none then.
    pub(crate) kept: Option<Kept>,
}

/// A table of the caller.
#[derive(Clone)]
pub(crate) struct Kept(Rc<dyn SourceTable>);

impl fmt::Debug for Kept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Kept")
    }
}

/// A column.
#[derive(Clone, Debug, Default)]
pub(crate) struct TableColumn {
    /// Its header as it stands; empty without one.
    pub(crate) header: String,
    /// Its values, NaN for an empty cell.
    pub(crate) values: Vec<f64>,
    /// The first cell that is no number: its line and its text.
    pub(crate) wrong: Option<(usize, String)>,
    /// Its name and its unit, where they are known apart from its header.
    pub(crate) told: Option<(String, Option<String>)>,
}

impl TableColumn {
    /// Its name and its unit.
    pub(crate) fn named(&self) -> (&str, Option<&str>) {
        match &self.told {
            Some((name, unit)) => (name, unit.as_deref()),
            None => header(&self.header),
        }
    }
}

/// A cell of a row.
#[derive(Clone, Debug)]
pub(crate) enum Cell {
    Number(f64),
    Text(String),
}

impl Table {
    /// The table that a caller keeps, none of its values read yet.
    pub(crate) fn kept(source: Box<dyn SourceTable>) -> Result<Self, Why> {
        let columns = source.columns();
        if columns.len() > TABLE_COLUMNS_MAX {
            return Err(Why::TooMuch {
                what: "columns in a table",
                most: TABLE_COLUMNS_MAX,
            });
        }
        let column = |c: crate::SourceColumn| TableColumn {
            header: if c.unit.is_empty() {
                c.name.clone()
            } else {
                format!("{} ({})", c.name, c.unit)
            },
            told: Some((c.name, (!c.unit.is_empty()).then_some(c.unit))),
            ..TableColumn::default()
        };
        Ok(Self {
            columns: columns.into_iter().map(column).collect(),
            has_header: true,
            rows: source.row_count(),
            kept: Some(Kept(source.into())),
        })
    }

    /// The values of the column at `at`, read now where the caller keeps them.
    pub(crate) fn values(&self, at: usize) -> Result<Cow<'_, [f64]>, Why> {
        let column = &self.columns[at];
        if let Some((line, text)) = column.wrong.clone() {
            return Err(Why::Cell { line, text });
        }
        let Some(Kept(source)) = &self.kept else {
            return Ok(Cow::Borrowed(&column.values));
        };
        if self.rows > NUMBERS_MAX {
            return Err(Why::TooMuch {
                what: "rows of a table",
                most: NUMBERS_MAX,
            });
        }
        let mut values = source.values(at).map_err(Why::File)?;
        if values.len() != self.rows {
            let (want, got) = (self.rows, values.len());
            let told = format!("the table gave {got} of its {want} rows");
            return Err(Why::File(FileError(told)));
        }
        let endless = values.iter_mut().filter(|v| !v.is_finite());
        endless.for_each(|v| *v = f64::NAN);
        Ok(Cow::Owned(values))
    }

    /// Reads CSV: cells may stand in quotes, `#` begins a comment, empty lines are skipped.
    pub(crate) fn csv(text: &str, style: Style) -> Result<Self, Why> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let is_data = |line: &str| !line.trim().is_empty() && !line.starts_with('#');
        let separator = style.separator.unwrap_or_else(|| {
            let first = text.lines().find(|l| is_data(l)).unwrap_or_default();
            let count = |c: &char| first.matches(*c).count();
            let signs = ['\t', ';', ','].into_iter();
            let most = signs
                .filter(|c| *c != ',' || !style.has_comma)
                .max_by_key(count);
            most.unwrap_or(',')
        });
        let mut out = Self::default();
        let mut cells = Vec::new();
        let mut rest = text;
        let mut line = 1;
        while !rest.is_empty() {
            let begin = line;
            let first = rest.lines().next().unwrap_or_default();
            if !is_data(first) {
                rest = rest.split_once('\n').map_or("", |(_, rest)| rest);
                line += 1;
                continue;
            }
            cells.clear();
            rest = row(rest, separator, &mut cells, &mut line)?;
            out.add(begin, &cells, style.has_comma)?;
        }
        Ok(out)
    }

    /// Adds the cells of `line`; the first ones are the header where one of them is no number.
    pub(crate) fn add(&mut self, line: usize, cells: &[Cell], has_comma: bool) -> Result<(), Why> {
        if cells.len() > TABLE_COLUMNS_MAX {
            return Err(Why::TooMuch {
                what: "columns in a table",
                most: TABLE_COLUMNS_MAX,
            });
        }
        let is_first = self.rows == 0 && !self.has_header;
        let is_name = |c: &Cell| match c {
            Cell::Number(_) => false,
            Cell::Text(c) => !c.trim().is_empty() && number(c, has_comma).is_none(),
        };
        if is_first && cells.iter().any(is_name) {
            self.has_header = true;
            self.columns = cells
                .iter()
                .map(|cell| TableColumn {
                    header: match cell {
                        Cell::Number(v) => v.to_string(),
                        Cell::Text(text) => shown(text.trim()),
                    },
                    ..TableColumn::default()
                })
                .collect();
            return Ok(());
        }
        let width = self.columns.len().max(cells.len());
        if (self.rows + 1).saturating_mul(width) > TABLE_NUMBERS_MAX {
            return Err(Why::TooMuch {
                what: "numbers in a table",
                most: TABLE_NUMBERS_MAX,
            });
        }
        if width > self.columns.len() {
            let mut column = TableColumn::default();
            column.values.resize(self.rows, f64::NAN);
            self.columns.resize(width, column);
        }
        for (at, column) in self.columns.iter_mut().enumerate() {
            let value = match cells.get(at) {
                Some(Cell::Number(v)) => *v,
                Some(Cell::Text(text)) if !text.trim().is_empty() => number(text, has_comma)
                    .unwrap_or_else(|| {
                        column.wrong.get_or_insert_with(|| (line, shown(text)));
                        f64::NAN
                    }),
                _ => f64::NAN,
            };
            column.values.push(value);
        }
        self.rows += 1;
        Ok(())
    }

    /// The column whose header is `name`, with or without its unit; case and spaces do not count.
    pub(crate) fn find(&self, name: &str) -> Option<usize> {
        let exact = self.columns.iter().position(|c| c.header == name.trim());
        let told = |c: &TableColumn| c.told.as_ref().is_some_and(|(n, _)| n == name.trim());
        let exact = exact.or_else(|| self.columns.iter().position(told));
        let alike = |c: &TableColumn| plain(c.named().0) == plain(header(name).0);
        exact.or_else(|| {
            let is_name = !name.trim().is_empty() && self.has_header;
            is_name.then(|| self.columns.iter().position(alike))?
        })
    }

    /// The headers, for an error.
    pub(crate) fn headers(&self) -> Vec<String> {
        const SHOWN: usize = 20;
        if self.has_header {
            let headers = self.columns.iter().take(SHOWN);
            headers.map(|c| format!("`{}`", c.header)).collect()
        } else {
            vec![format!("{} without names", self.columns.len())]
        }
    }
}

/// `name` for a comparison: `Phase given` is `phase_given`.
fn plain(name: &str) -> String {
    let signs = name.chars().flat_map(char::to_lowercase);
    signs
        .map(|c| if matches!(c, ' ' | '-') { '_' } else { c })
        .collect()
}

/// Reads one row into `cells` and returns what follows it. A quoted cell may hold line ends, which `line` counts.
fn row<'a>(
    text: &'a str,
    separator: char,
    cells: &mut Vec<Cell>,
    line: &mut usize,
) -> Result<&'a str, Why> {
    /// The longest cell in bytes: a quote that is never closed must not take the file.
    const CELL_BYTES_MAX: usize = 10_000;
    let mut cell = String::new();
    let mut is_quoted = false;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        match c {
            '"' if is_quoted && chars.next_if(|(_, c)| *c == '"').is_some() => cell.push('"'),
            '"' if is_quoted || cell.trim().is_empty() => is_quoted = !is_quoted,
            c if c == separator && !is_quoted => {
                cells.push(Cell::Text(std::mem::take(&mut cell)));
                if cells.len() > TABLE_COLUMNS_MAX {
                    return Err(Why::TooMuch {
                        what: "columns in a table",
                        most: TABLE_COLUMNS_MAX,
                    });
                }
            }
            '\n' => {
                *line += 1;
                if !is_quoted {
                    cells.push(Cell::Text(cell));
                    return Ok(&text[at + 1..]);
                }
                cell.push(' ');
            }
            '\r' if !is_quoted => {}
            c => cell.push(c),
        }
        if cell.len() > CELL_BYTES_MAX {
            return Err(Why::TooMuch {
                what: "bytes in a cell",
                most: CELL_BYTES_MAX,
            });
        }
    }
    cells.push(Cell::Text(cell));
    Ok("")
}

/// The number in `cell`. `nan`, `n/a` and the like are none, and no text either: `Some(NaN)`.
fn number(cell: &str, has_comma: bool) -> Option<f64> {
    let cell = cell.trim();
    let is_number = cell
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',' | b'+' | b'-' | b'e' | b'E'));
    if is_number {
        let value: f64 = if has_comma {
            cell.replace(',', ".").parse().ok()?
        } else {
            cell.parse().ok()?
        };
        return Some(if value.is_finite() { value } else { f64::NAN });
    }
    let is_none = ["nan", "na", "n/a", "null", "inf", "-inf", "+inf"];
    let is_none = is_none.iter().any(|n| cell.eq_ignore_ascii_case(n));
    is_none.then_some(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Table {
        Table::csv(text, Style::default()).unwrap()
    }

    #[test]
    fn a_table_has_names_gaps_and_quotes() {
        let t = read("# made up\nf (kHz);\"Gain; closed\"\r\n1;2\n\n3;\n4;x;5\n");
        assert_eq!(t.headers(), ["`f (kHz)`", "`Gain; closed`", "``"]);
        assert_eq!((t.find("F"), t.find("gain; closed")), (Some(0), Some(1)));
        assert_eq!(t.columns[0].values, [1.0, 3.0, 4.0]);
        assert!(t.columns[1].values[1].is_nan());
        assert_eq!(t.columns[1].wrong, Some((6, "x".to_owned())));
        assert!(t.columns[2].values[0].is_nan());
    }

    #[test]
    fn a_table_without_names_and_with_decimal_commas() {
        let style = Style {
            separator: None,
            has_comma: true,
        };
        let t = Table::csv("1,5;2\n2,5;3", style).unwrap();
        assert!(!t.has_header);
        assert_eq!(t.columns[0].values, [1.5, 2.5]);
        assert_eq!(t.find("a"), None);
    }

    #[test]
    fn an_open_quote_does_not_take_the_file() {
        let text = format!("a,\"{}", "x\n".repeat(20_000));
        assert!(Table::csv(&text, Style::default()).is_err());
        assert_eq!(read("").columns.len(), 0);
        assert_eq!(read("1,2").columns.len(), 2);
    }
}
