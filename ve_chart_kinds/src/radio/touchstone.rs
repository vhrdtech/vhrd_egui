//! A reader of Touchstone files (`.s1p`, `.s2p`, `.sNp`, `.ts`), versions 1 and 2.
//!
//! After the *Touchstone File Format Specification*, version 2.1, IBIS Open Forum, 26 Jan 2024. A file comes from
//! outside, so its size, its ports and its numbers are bounded, nothing is allocated for a count that it only claims,
//! and whatever does not fit is a [`TouchstoneError`] with its line. No type of a chart is used here.
//!
//! What a file leaves open is refused, not guessed: a 2-port file of version 2 without `[Two-Port Data Order]`, or
//! impedances in parts of a resistance that differs from port to port.

mod error;
mod head;
mod rows;

pub use error::{TouchstoneError, Word};

use super::Complex;
use super::twoport::Noise;
use head::{Form, Head, Layout};

/// The most bytes of a file.
pub const FILE_BYTES_MAX: usize = 64 * 1024 * 1024;
/// The most ports of a network.
pub const PORTS_MAX: usize = 256;
/// The most numbers in the data of a file: a 4-port network at 240 000 frequencies.
pub const NUMBERS_MAX: usize = 8_000_000;

/// What the parameters of a file are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parameter {
    /// Scattering parameters.
    S,
    /// Admittances, in siemens.
    Y,
    /// Impedances, in ohms.
    Z,
    /// Hybrid parameters h of a 2-port network: ohms, a ratio, a ratio, siemens.
    H,
    /// Hybrid parameters g of a 2-port network: siemens, a ratio, a ratio, ohms.
    G,
}

/// The version of a file's syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    /// 1.0 or 1.1: an option line and numbers.
    One,
    /// 2.0 or 2.1: with keywords.
    Two,
}

/// What a row and a column of the matrix stand for. Ports count from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// One port against ground.
    Single(usize),
    /// The common mode of two ports.
    Common(usize, usize),
    /// The differential mode of two ports, the second one its reference.
    Differential(usize, usize),
}

/// The noise of a 2-port network at one frequency.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoiseRow {
    /// In hertz.
    pub frequency: f64,
    /// The noise parameters.
    pub noise: Noise,
}

/// A network as its file has it, in hertz, ohms and siemens.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Touchstone {
    /// The version of its syntax.
    pub version: Version,
    /// What the values are.
    pub parameter: Parameter,
    /// What each row and column stands for, as many as there are ports.
    pub modes: Vec<Mode>,
    /// The reference resistance of each port in ohms, in the order of the ports.
    pub reference: Vec<f64>,
    /// The frequencies in hertz, rising.
    pub frequency: Vec<f64>,
    /// The matrices, one after the other, each row by row.
    pub values: Vec<Complex>,
    /// The noise parameters, by rising frequency; empty without any.
    pub noise: Vec<NoiseRow>,
}

impl Touchstone {
    /// How many ports it has.
    pub fn ports(&self) -> usize {
        self.modes.len()
    }

    /// The value from port `from` to port `to`, counted from 1, at frequency `row`, counted from 0.
    pub fn at(&self, row: usize, to: usize, from: usize) -> Option<Complex> {
        let n = self.ports();
        let is_there = (1..=n).contains(&to) && (1..=n).contains(&from);
        let at = is_there.then(|| (row * n + to - 1) * n + from - 1)?;
        self.values.get(at).copied()
    }
}

/// Reads the bytes of a file.
///
/// `ports` is the count that the name of a version 1 file gives: 2 for `amplifier.s2p`. Without it the lines tell. A
/// file that has another count is refused.
pub fn read(bytes: &[u8], ports: Option<usize>) -> Result<Touchstone, TouchstoneError> {
    if bytes.len() > FILE_BYTES_MAX {
        return Err(TouchstoneError::TooLong);
    }
    let mut lines = Lines::new(bytes);
    let head = head::read(&mut lines, ports)?;
    let data = rows::read(&mut lines, &head)?;
    build(&head, data)
}

/// A line without its comment.
#[derive(Clone, Copy, Debug)]
struct Line<'a> {
    /// Its number, counted from 1.
    number: usize,
    text: &'a str,
}

/// The lines of a file that hold more than a comment.
#[derive(Clone, Debug)]
struct Lines<'a> {
    rest: &'a [u8],
    number: usize,
}

impl<'a> Lines<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            rest: bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes),
            number: 0,
        }
    }

    /// The next line; `None` at the end of the file.
    fn next(&mut self) -> Result<Option<Line<'a>>, TouchstoneError> {
        while !self.rest.is_empty() {
            self.number += 1;
            let rest = self.rest;
            let len = rest.iter().position(|b| matches!(b, b'\n' | b'\r'));
            let line = &rest[..len.unwrap_or(rest.len())];
            let is_two = len.is_some_and(|len| rest[len..].starts_with(b"\r\n"));
            self.rest = len.map_or(&[], |len| &rest[len + 1 + usize::from(is_two)..]);
            // a comment may hold any byte: many programs write a degree sign there
            let end = line.iter().position(|b| *b == b'!');
            let line = line[..end.unwrap_or(line.len())].trim_ascii();
            if line.is_empty() {
                continue;
            }
            let number = self.number;
            let is_plain = |b: &u8| matches!(b, b' '..=b'~' | b'\t');
            let text = std::str::from_utf8(line)
                .ok()
                .filter(|_| line.iter().all(is_plain))
                .ok_or(TouchstoneError::NotText { line: number })?;
            return Ok(Some(Line { number, text }));
        }
        Ok(None)
    }

    /// The next line, without going past it.
    fn peek(&self) -> Result<Option<Line<'a>>, TouchstoneError> {
        self.clone().next()
    }
}

/// A finite number of a file.
fn number(line: usize, word: &str) -> Result<f64, TouchstoneError> {
    // `inf` and `nan` are numbers for Rust, not for a file
    let is_number = |b: u8| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.' | b'e' | b'E');
    word.bytes()
        .all(is_number)
        .then(|| word.parse::<f64>().ok())
        .flatten()
        .filter(|v| v.is_finite())
        .ok_or_else(|| TouchstoneError::Number {
            line,
            word: Word::new(word),
        })
}

fn build(head: &Head, data: rows::Rows) -> Result<Touchstone, TouchstoneError> {
    let n = head.ports;
    let mut values = Vec::with_capacity(data.frequency.len() * n * n);
    for (matrix, line) in data.numbers.chunks_exact(2 * head.pairs()).zip(&data.lines) {
        let from = values.len();
        let pair = |k: usize| complex(head.form, matrix[2 * k], matrix[2 * k + 1]);
        for (row, column) in (0..n).flat_map(|row| (0..n).map(move |column| (row, column))) {
            values.push(pair(place(head.layout, n, row, column)));
        }
        if head.version == Version::One {
            scale(&mut values[from..], n, head)?;
        }
        // a level of 10 000 dB has no amplitude
        if !values[from..].iter().all(|v| v.is_finite()) {
            return Err(TouchstoneError::Number {
                line: *line,
                word: Word::new("too large"),
            });
        }
    }
    let noise = data.noise.iter().map(|(line, row)| {
        let [frequency, minimum, magnitude, angle, resistance] = *row;
        // version 1 gives it in parts of the reference of port 1
        let resistance = match head.version {
            Version::One => resistance * head.option_reference,
            Version::Two => resistance,
        };
        let optimum = Complex::polar(magnitude, angle);
        if !(resistance.is_finite() && resistance >= 0.0 && magnitude >= 0.0) {
            return Err(TouchstoneError::Number {
                line: *line,
                word: Word::new("noise"),
            });
        }
        Ok(NoiseRow {
            frequency,
            noise: Noise::new(minimum, optimum, resistance, head.option_reference),
        })
    });
    Ok(Touchstone {
        version: head.version,
        parameter: head.parameter,
        modes: head.modes.clone(),
        reference: head.reference.clone(),
        frequency: data.frequency,
        noise: noise.collect::<Result<_, _>>()?,
        values,
    })
}

fn complex(form: Form, a: f64, b: f64) -> Complex {
    match form {
        Form::Parts => Complex::new(a, b),
        Form::Magnitude => Complex::polar(a, b),
        Form::Decibels => Complex::polar(libm::exp10(a / 20.0), b),
    }
}

/// Which pair of a matrix in the file is that of `row` and `column`.
fn place(layout: Layout, n: usize, row: usize, column: usize) -> usize {
    let (low, high) = (row.min(column), row.max(column));
    match layout {
        Layout::Rows => row * n + column,
        Layout::Columns => column * n + row,
        Layout::Lower => high * (high + 1) / 2 + low,
        // the rows before are n, n − 1, … long
        Layout::Upper => low * (2 * n - low + 1) / 2 + high - low,
    }
}

/// From parts of the reference to ohms and siemens.
fn scale(matrix: &mut [Complex], n: usize, head: &Head) -> Result<(), TouchstoneError> {
    if head.parameter == Parameter::S {
        return Ok(());
    }
    let r = head.option_reference;
    if head.reference.iter().any(|other| *other != r) {
        return Err(TouchstoneError::Normalised);
    }
    for (at, value) in matrix.iter_mut().enumerate() {
        let by = match (head.parameter, at / n, at % n) {
            (Parameter::Z, ..) | (Parameter::H, 0, 0) | (Parameter::G, 1, 1) => r,
            (Parameter::Y, ..) | (Parameter::H, 1, 1) | (Parameter::G, 0, 0) => 1.0 / r,
            _ => 1.0,
        };
        *value = value.times(by);
    }
    Ok(())
}
