//! A waterfall under its spectrum: who sends when and where.

use std::fmt;

use ve_chart::{
    Axis, AxisOf, Cells, Chart, Column, Dash, DataError, DecibelOf, Layer, Look, Mark, Name, Pane,
    Role, Rule, Scale, Series, Span, Symbol, Unit, Xy,
};

use super::complex::{power_level, power_ratio};
use crate::value::short;

/// The most cells.
pub const CELLS_MAX: usize = 1 << 24;

/// Power levels over frequency and time.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Waterfall {
    /// The frequency of the first column and the step to the next, in hertz.
    pub frequency: [f64; 2],
    /// The start of the first row and how long a row is, in seconds.
    pub time: [f64; 2],
    /// How many columns a row has.
    pub columns: usize,
    /// The levels row by row, the earliest first, in decibels; one that is not finite is missing.
    pub levels: Vec<f64>,
    /// The unit of the levels, such as `dBm`.
    pub unit: String,
    /// The row whose spectrum stands beside the mean and the highest: the one under a pointer.
    pub row: Option<usize>,
    /// The levels with the faintest and the strongest colour; `None` for the middle level and the highest.
    pub colours: Option<[f64; 2]>,
}

/// The strongest cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strongest {
    /// Its row.
    pub row: usize,
    /// Its column.
    pub column: usize,
    /// The middle of its row in seconds.
    pub time: f64,
    /// Its frequency in hertz.
    pub frequency: f64,
    /// Its level.
    pub level: f64,
}

/// What a waterfall tells.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WaterfallReading {
    /// The mean power of each column as a level; NaN for one without a value.
    pub mean: Vec<f64>,
    /// The highest level of each column; NaN for one without a value.
    pub highest: Vec<f64>,
    /// The strongest cell.
    pub strongest: Strongest,
    /// The middle level of all cells: the noise, where signals take less than half of them.
    pub middle: f64,
    /// How many rows have no value.
    pub missing: usize,
}

/// Why there is no waterfall.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum WaterfallError {
    /// No level at all.
    Empty,
    /// The levels are no whole rows.
    Rows,
    /// More cells than [`CELLS_MAX`].
    TooMany(usize),
    /// A start that is not finite, or a step that is not above 0.
    Axis,
    /// The colours are not two levels, the first under the second.
    Colours,
    /// The row to show is not there.
    Row(usize),
    /// The core refuses the data.
    Data(DataError),
}

impl fmt::Display for WaterfallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "no level"),
            Self::Rows => write!(f, "the levels are no whole rows"),
            Self::TooMany(count) => write!(f, "{count} cells, at most {CELLS_MAX} are drawn"),
            Self::Axis => write!(f, "a start is no number or a step is not above 0"),
            Self::Colours => write!(f, "the first colour is not under the second"),
            Self::Row(row) => write!(f, "there is no row {row}"),
            Self::Data(_) => write!(f, "the levels cannot be drawn"),
        }
    }
}

impl std::error::Error for WaterfallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<DataError> for WaterfallError {
    fn from(e: DataError) -> Self {
        Self::Data(e)
    }
}

impl Waterfall {
    /// `levels` in `unit`, row by row of `columns`. `frequency` is that of the first column and the step to the next in
    /// hertz, `time` the start of the first row and the length of a row in seconds.
    pub fn new(
        frequency: [f64; 2],
        time: [f64; 2],
        columns: usize,
        levels: Vec<f64>,
        unit: impl Into<String>,
    ) -> Self {
        Self {
            frequency,
            time,
            columns,
            levels,
            unit: unit.into(),
            row: None,
            colours: None,
        }
    }

    /// With the spectrum of `row` too.
    #[must_use]
    pub fn row(mut self, row: usize) -> Self {
        self.row = Some(row);
        self
    }

    /// With the faintest colour at `low` and the strongest at `high`.
    #[must_use]
    pub fn colours(mut self, low: f64, high: f64) -> Self {
        self.colours = Some([low, high]);
        self
    }

    fn check(&self) -> Result<(), WaterfallError> {
        if self.levels.len() > CELLS_MAX {
            return Err(WaterfallError::TooMany(self.levels.len()));
        }
        if self.levels.is_empty() {
            return Err(WaterfallError::Empty);
        }
        if self.columns == 0 || !self.levels.len().is_multiple_of(self.columns) {
            return Err(WaterfallError::Rows);
        }
        let rows = self.levels.len() / self.columns;
        let is_axis = |[start, step]: [f64; 2], len: usize| {
            step > 0.0 && Span::new(start, start + step * len as f64).is_some()
        };
        if !is_axis(self.frequency, self.columns) || !is_axis(self.time, rows) {
            return Err(WaterfallError::Axis);
        }
        if self.colours.is_some_and(|[a, b]| Span::new(a, b).is_none()) {
            return Err(WaterfallError::Colours);
        }
        match self.row {
            Some(row) if row >= rows => Err(WaterfallError::Row(row)),
            _ => Ok(()),
        }
    }

    fn frequency_of(&self, column: usize) -> f64 {
        self.frequency[0] + self.frequency[1] * column as f64
    }

    fn time_of(&self, row: usize) -> f64 {
        self.time[0] + self.time[1] * (row as f64 + 0.5)
    }

    /// What the levels tell.
    pub fn read(&self) -> Result<WaterfallReading, WaterfallError> {
        self.check()?;
        let mut sums = vec![(0.0, 0u32); self.columns];
        let mut highest = vec![f64::NAN; self.columns];
        let mut strongest: Option<(usize, f64)> = None;
        let mut missing = 0;
        for (row, levels) in self.levels.chunks(self.columns).enumerate() {
            let mut is_missing = true;
            for (column, level) in levels.iter().enumerate().filter(|(_, l)| l.is_finite()) {
                is_missing = false;
                let (sum, count) = &mut sums[column];
                *sum += power_ratio(*level);
                *count += 1;
                // of NaN and a level the level
                highest[column] = highest[column].max(*level);
                if strongest.is_none_or(|(_, most)| *level > most) {
                    strongest = Some((row * self.columns + column, *level));
                }
            }
            missing += usize::from(is_missing);
        }
        let (at, level) = strongest.ok_or(WaterfallError::Empty)?;
        let (row, column) = (at / self.columns, at % self.columns);
        let mut all: Vec<f64> = self
            .levels
            .iter()
            .copied()
            .filter(|l| l.is_finite())
            .collect();
        let half = (all.len() - 1) / 2;
        let mean = |(sum, count): (f64, u32)| match count {
            0 => f64::NAN,
            _ => power_level(sum / f64::from(count)),
        };
        Ok(WaterfallReading {
            mean: sums.into_iter().map(mean).collect(),
            highest,
            strongest: Strongest {
                row,
                column,
                time: self.time_of(row),
                frequency: self.frequency_of(column),
                level,
            },
            middle: *all.select_nth_unstable_by(half, f64::total_cmp).1,
            missing,
        })
    }

    /// The chart and what was read: the spectrum above, the waterfall with time running down under it, one axis of
    /// frequency.
    pub fn draw(&self) -> Result<(Chart, WaterfallReading), WaterfallError> {
        let reading = self.read()?;
        let above = self.spectrum(&reading)?;
        let below = self.cells(&reading)?;
        Ok((Chart::new([above, below.share(2.0)]), reading))
    }

    fn level_axis(&self) -> Axis {
        Axis::new("Level", self.unit.as_str()).scale(Scale::Decibel(DecibelOf::Level))
    }

    /// The edges of `len` cells from `start`.
    fn edges(start: f64, step: f64, len: usize) -> Column {
        Column::Even {
            start,
            step,
            len: len + 1,
        }
    }

    fn spectrum(&self, reading: &WaterfallReading) -> Result<Pane, WaterfallError> {
        let [start, step] = self.frequency;
        let line = |name: &str, levels: &[f64], look: Look| {
            let x = Column::Even {
                start,
                step,
                len: self.columns,
            };
            let y = levels.iter().copied().collect::<Column>();
            Ok::<_, DataError>(Layer::new(name, Mark::Line(Series::new(x, y)?), look))
        };
        let thin = Look::series(1).width(1.0).dash(Dash::Dotted);
        let mut layers = vec![
            line("highest", &reading.highest, thin)?,
            line("mean", &reading.mean, Look::series(0))?,
        ];
        if let Some(row) = self.row {
            let name = format!("at {}", short(self.time_of(row), &Unit::new("s")));
            let levels = &self.levels[row * self.columns..(row + 1) * self.columns];
            let look = Look::role(Role::Outline).width(1.0);
            layers.push(line(&name, levels, look)?);
        }
        let ends = Span::new(
            start - step / 2.0,
            start + step * (self.columns as f64 - 0.5),
        );
        let axis = Axis::new("Frequency", "Hz");
        let axis = ends.map_or(axis.clone(), |span| axis.over(span));
        Ok(Pane::new(Xy::new(axis, self.level_axis()), layers))
    }

    fn cells(&self, reading: &WaterfallReading) -> Result<Pane, WaterfallError> {
        let rows = self.levels.len() / self.columns;
        let [start, step] = self.frequency;
        let ends = self
            .colours
            .unwrap_or([reading.middle, reading.strongest.level]);
        let heat = self.level_axis();
        let heat = Span::new(ends[0], ends[1]).map_or(heat.clone(), |span| heat.over(span));
        let cells = Cells::new(
            Self::edges(start - step / 2.0, step, self.columns),
            Self::edges(self.time[0], self.time[1], rows),
            self.levels.clone(),
            heat,
        )?;
        let mark = Mark::Cells {
            cells,
            written: false,
        };
        let mut layers = vec![Layer::new("levels", mark, Look::series(0))];
        let gaps = self.gaps();
        if !gaps.is_empty() {
            let look = Look::role(Role::Quiet);
            layers.push(Layer::new("not recorded", Mark::Boxes(gaps.into()), look));
        }
        if let Some(row) = self.row {
            let look = Look::role(Role::Outline).width(1.0).unnamed();
            layers.push(Layer::new(
                "row",
                Mark::Rule(Rule::Y(self.time_of(row))),
                look,
            ));
        }
        let at = [reading.strongest.frequency, reading.strongest.time];
        let look = Look::role(Role::Outline).symbol(Symbol::Ring).size(9.0);
        let ring = Series::new(vec![at[0]], vec![at[1]])?;
        layers.push(Layer::new("strongest", Mark::Points(ring), look.unnamed()));
        let level = short(reading.strongest.level, &Unit::new(self.unit.as_str()));
        let name = Name::new(at, format!("strongest {level}"));
        layers.push(Layer::new("", Mark::Names(vec![name]), look));
        let time = Axis::new("Time", "s").reversed();
        let end = self.time[0] + self.time[1] * rows as f64;
        let time = Span::new(self.time[0], end).map_or(time.clone(), |span| time.over(span));
        Ok(Pane::new(Xy::new(AxisOf::Before, time), layers))
    }

    /// The rows without a value, those beside each other as one box: a missing cell looks like the faintest one.
    fn gaps(&self) -> Vec<[[f64; 2]; 2]> {
        let rows: Vec<bool> = self
            .levels
            .chunks(self.columns)
            .map(|row| row.iter().all(|l| !l.is_finite()))
            .collect();
        let [start, step] = self.frequency;
        let across = [
            start - step / 2.0,
            start + step * (self.columns as f64 - 0.5),
        ];
        let edge = |row: usize| self.time[0] + self.time[1] * row as f64;
        let mut from = 0;
        let mut gaps = Vec::new();
        for part in rows.chunk_by(|a, b| a == b) {
            let to = from + part.len();
            if part[0] {
                gaps.push([[across[0], edge(from)], [across[1], edge(to)]]);
            }
            from = to;
        }
        gaps
    }
}
