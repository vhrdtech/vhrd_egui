//! The numbers of a file, matrix by matrix.

use super::head::{Head, keyword, misplaced};
use super::{Line, Lines, NUMBERS_MAX, TouchstoneError, Version, Word, number};

/// The numbers of a noise line.
const NOISE: usize = 5;

/// The data of a file: whole matrices, frequencies in hertz.
#[derive(Debug, Default)]
pub(super) struct Rows {
    pub(super) frequency: Vec<f64>,
    /// In which line each matrix starts.
    pub(super) lines: Vec<usize>,
    /// The numbers of the matrices, without the frequencies.
    pub(super) numbers: Vec<f64>,
    /// The noise lines with their numbers.
    pub(super) noise: Vec<(usize, [f64; NOISE])>,
}

pub(super) fn read(lines: &mut Lines<'_>, head: &Head) -> Result<Rows, TouchstoneError> {
    let mut rows = Rows::default();
    match head.version {
        Version::One => version_one(&mut rows, lines, head)?,
        Version::Two => version_two(&mut rows, lines, head)?,
    }
    if rows.frequency.is_empty() {
        return Err(TouchstoneError::Missing("data"));
    }
    Ok(rows)
}

fn version_one(rows: &mut Rows, lines: &mut Lines<'_>, head: &Head) -> Result<(), TouchstoneError> {
    while let Some(line) = lines.next()? {
        // option lines after the first one say nothing
        if line.text.starts_with('#') {
            continue;
        }
        if line.text.starts_with('[') {
            return Err(misplaced(&line));
        }
        if !rows.noise.is_empty() || is_noise(rows, &line, head)? {
            rows.noise(&line, head)?;
        } else {
            rows.matrix(line, lines, head)?;
        }
    }
    Ok(())
}

/// Whether the noise of a 2-port network starts here: a line of 5 numbers whose frequency is not above the last one.
fn is_noise(rows: &Rows, line: &Line<'_>, head: &Head) -> Result<bool, TouchstoneError> {
    let mut words = line.text.split_ascii_whitespace();
    let (Some(first), Some(last)) = (words.next(), rows.frequency.last()) else {
        return Ok(false);
    };
    if head.ports != 2 || words.count() != NOISE - 1 {
        return Ok(false);
    }
    Ok(number(line.number, first)? * head.unit <= *last)
}

fn version_two(rows: &mut Rows, lines: &mut Lines<'_>, head: &Head) -> Result<(), TouchstoneError> {
    let mut is_in_noise = false;
    loop {
        let line = lines.next()?.ok_or(TouchstoneError::Missing("[End]"))?;
        if !line.text.starts_with('[') {
            if is_in_noise {
                rows.noise(&line, head)?;
            } else {
                rows.matrix(line, lines, head)?;
            }
            continue;
        }
        match keyword(&line)? {
            (name, "") if name == "noise data" && head.counts[1].is_some() && !is_in_noise => {
                is_in_noise = true;
            }
            (name, "") if name == "end" => break,
            _ => return Err(misplaced(&line)),
        }
    }
    match lines.next()? {
        Some(line) => Err(misplaced(&line)),
        None => check_counts(rows, head),
    }
}

/// Whether a version 2 file has as many frequencies as it says.
fn check_counts(rows: &Rows, head: &Head) -> Result<(), TouchstoneError> {
    let has = [rows.frequency.len(), rows.noise.len()];
    for (said, got) in head.counts.into_iter().zip(has) {
        let said = said.unwrap_or(0);
        if said != got {
            return Err(TouchstoneError::Count { said, got });
        }
    }
    Ok(())
}

/// The frequency of a line in hertz, above `before`.
fn frequency(
    line: &Line<'_>,
    word: &str,
    head: &Head,
    before: Option<f64>,
) -> Result<f64, TouchstoneError> {
    let value = number(line.number, word)? * head.unit;
    if !(value >= 0.0 && value.is_finite()) {
        return Err(TouchstoneError::Number {
            line: line.number,
            word: Word::new(word),
        });
    }
    if before.is_some_and(|before| value <= before) {
        return Err(TouchstoneError::Order { line: line.number });
    }
    Ok(value)
}

impl Rows {
    /// Reads the matrix that starts in `line` and goes on in `lines`.
    fn matrix<'a>(
        &mut self,
        mut line: Line<'a>,
        lines: &mut Lines<'a>,
        head: &Head,
    ) -> Result<(), TouchstoneError> {
        let want = self.numbers.len() + 2 * head.pairs();
        if want + self.frequency.len() >= NUMBERS_MAX {
            return Err(TouchstoneError::TooManyNumbers);
        }
        let mut words = line.text.split_ascii_whitespace();
        let first = words.next().unwrap_or_default();
        let value = frequency(&line, first, head, self.frequency.last().copied())?;
        self.frequency.push(value);
        self.lines.push(line.number);
        loop {
            for word in words {
                if self.numbers.len() == want {
                    return Err(TouchstoneError::Row { line: line.number });
                }
                self.numbers.push(number(line.number, word)?);
            }
            if self.numbers.len() == want {
                return Ok(());
            }
            let is_more = lines.peek()?.is_some_and(|l| !l.text.starts_with('['));
            let Some(next) = lines.next()?.filter(|_| is_more) else {
                return Err(TouchstoneError::Row { line: line.number });
            };
            line = next;
            words = line.text.split_ascii_whitespace();
        }
    }

    /// Reads one line of noise.
    fn noise(&mut self, line: &Line<'_>, head: &Head) -> Result<(), TouchstoneError> {
        if self.noise.len() >= NUMBERS_MAX / NOISE {
            return Err(TouchstoneError::TooManyNumbers);
        }
        let mut row = [0.0; NOISE];
        let mut words = line.text.split_ascii_whitespace();
        for value in &mut row {
            let word = words
                .next()
                .ok_or(TouchstoneError::Row { line: line.number })?;
            *value = number(line.number, word)?;
        }
        if words.next().is_some() {
            return Err(TouchstoneError::Row { line: line.number });
        }
        let first = line
            .text
            .split_ascii_whitespace()
            .next()
            .unwrap_or_default();
        row[0] = frequency(line, first, head, self.noise.last().map(|(_, r)| r[0]))?;
        self.noise.push((line.number, row));
        Ok(())
    }
}
