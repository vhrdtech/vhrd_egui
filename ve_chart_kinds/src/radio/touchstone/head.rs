//! What stands before the data: the option line and the keywords.

use super::{
    Line, Lines, Mode, NUMBERS_MAX, PORTS_MAX, Parameter, TouchstoneError, Version, Word, number,
};

/// How a value is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// Magnitude and degrees.
    Magnitude,
    /// Decibels and degrees.
    Decibels,
    /// Real and imaginary part.
    Parts,
}

/// In which order the values of a matrix follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Layout {
    Rows,
    /// 11, 21, 12, 22: 2-port networks of version 1.
    Columns,
    Lower,
    Upper,
}

/// All that the data need.
#[derive(Clone, Debug)]
pub(super) struct Head {
    pub(super) version: Version,
    pub(super) unit: f64,
    pub(super) parameter: Parameter,
    pub(super) form: Form,
    /// The reference of the option line, that of port 1 where it has several.
    pub(super) option_reference: f64,
    pub(super) reference: Vec<f64>,
    pub(super) ports: usize,
    pub(super) modes: Vec<Mode>,
    pub(super) layout: Layout,
    /// How many frequencies and noise frequencies a version 2 file says it has.
    pub(super) counts: [Option<usize>; 2],
}

impl Head {
    /// The complex values of a matrix in the file.
    pub(super) fn pairs(&self) -> usize {
        let n = self.ports;
        match self.layout {
            Layout::Rows | Layout::Columns => n * n,
            Layout::Lower | Layout::Upper => n * (n + 1) / 2,
        }
    }
}

/// The option line.
struct Options {
    unit: f64,
    parameter: Parameter,
    form: Form,
    reference: Vec<f64>,
}

/// Reads up to the first line of data.
pub(super) fn read(lines: &mut Lines<'_>, ports: Option<usize>) -> Result<Head, TouchstoneError> {
    let first = lines
        .next()?
        .ok_or(TouchstoneError::Missing("option line"))?;
    if !first.text.starts_with('[') {
        return version_one(lines, options(&first)?, ports);
    }
    let (name, rest) = keyword(&first)?;
    if name != "version" {
        return Err(misplaced(&first));
    }
    if !matches!(rest, "2.0" | "2.1") {
        return Err(argument(&first, rest));
    }
    let line = lines
        .next()?
        .ok_or(TouchstoneError::Missing("option line"))?;
    version_two(lines, options(&line)?, ports)
}

/// What one word of the option line chooses.
enum Choice {
    /// In hertz.
    Unit(f64),
    Parameter(Parameter),
    Form(Form),
}

/// The choice of a word in small letters.
fn option(word: &str) -> Option<Choice> {
    Some(match word {
        "hz" => Choice::Unit(1.0),
        "khz" => Choice::Unit(1e3),
        "mhz" => Choice::Unit(1e6),
        "ghz" => Choice::Unit(1e9),
        "s" => Choice::Parameter(Parameter::S),
        "y" => Choice::Parameter(Parameter::Y),
        "z" => Choice::Parameter(Parameter::Z),
        "h" => Choice::Parameter(Parameter::H),
        "g" => Choice::Parameter(Parameter::G),
        "db" => Choice::Form(Form::Decibels),
        "ma" => Choice::Form(Form::Magnitude),
        "ri" => Choice::Form(Form::Parts),
        _ => return None,
    })
}

fn options(line: &Line<'_>) -> Result<Options, TouchstoneError> {
    let text = line
        .text
        .strip_prefix('#')
        .ok_or(TouchstoneError::Missing("option line"))?;
    let (mut unit, mut parameter, mut form) = (None, None, None);
    let mut reference = Vec::new();
    let mut words = text.split_ascii_whitespace().peekable();
    while let Some(word) = words.next() {
        let small = word.to_ascii_lowercase();
        let is_first = match small.as_str() {
            "r" if reference.is_empty() => {
                // as many numbers as follow, one for each port in version 1.1
                while let Some(word) = words.next_if(|w| number(line.number, w).is_ok()) {
                    if reference.len() == PORTS_MAX {
                        return Err(argument(line, word));
                    }
                    reference.push(resistance(line, word)?);
                }
                !reference.is_empty()
            }
            small => match option(small) {
                Some(Choice::Unit(v)) => unit.replace(v).is_none(),
                Some(Choice::Parameter(v)) => parameter.replace(v).is_none(),
                Some(Choice::Form(v)) => form.replace(v).is_none(),
                None => false,
            },
        };
        if !is_first {
            return Err(argument(line, word));
        }
    }
    if reference.is_empty() {
        reference.push(50.0);
    }
    Ok(Options {
        unit: unit.unwrap_or(1e9),
        parameter: parameter.unwrap_or(Parameter::S),
        form: form.unwrap_or(Form::Magnitude),
        reference,
    })
}

/// A resistance in ohms, above 0.
fn resistance(line: &Line<'_>, word: &str) -> Result<f64, TouchstoneError> {
    let value = number(line.number, word)?;
    // a reciprocal of the smallest ones is infinite
    (value > 0.0 && (1.0 / value).is_finite())
        .then_some(value)
        .ok_or_else(|| argument(line, word))
}

fn version_one(
    lines: &Lines<'_>,
    options: Options,
    ports: Option<usize>,
) -> Result<Head, TouchstoneError> {
    let ports = match ports {
        Some(ports) => ports,
        None => ports_of(lines.clone())?,
    };
    check_ports(ports, None)?;
    let several = options.reference.len();
    if several != 1 && several != ports {
        return Err(TouchstoneError::Ports { count: several });
    }
    let layout = if ports == 2 {
        Layout::Columns
    } else {
        Layout::Rows
    };
    finish(Version::One, options, ports, layout)
}

/// How many ports the lines of a version 1 file tell of: only a line that starts with a frequency has an odd count of
/// numbers.
fn ports_of(mut lines: Lines<'_>) -> Result<usize, TouchstoneError> {
    let mut count = 0usize;
    let mut first = 0;
    while let Some(line) = lines.next()? {
        if line.text.starts_with('#') {
            continue;
        }
        let here = line.text.split_ascii_whitespace().count();
        if count == 0 {
            first = line.number;
        } else if here % 2 == 1 {
            break;
        }
        count += here;
        if count > 1 + 2 * PORTS_MAX * PORTS_MAX {
            return Err(TouchstoneError::Ports {
                count: PORTS_MAX + 1,
            });
        }
    }
    if count == 0 {
        return Err(TouchstoneError::Missing("data"));
    }
    let pairs = (count - 1) / 2;
    let ports = pairs.isqrt();
    let is_whole = count % 2 == 1 && ports > 0 && ports * ports == pairs;
    is_whole
        .then_some(ports)
        .ok_or(TouchstoneError::Row { line: first })
}

fn check_ports(count: usize, named: Option<usize>) -> Result<(), TouchstoneError> {
    let is_named = named.is_none_or(|named| named == count);
    if (1..=PORTS_MAX).contains(&count) && is_named {
        Ok(())
    } else {
        Err(TouchstoneError::Ports { count })
    }
}

fn finish(
    version: Version,
    options: Options,
    ports: usize,
    layout: Layout,
) -> Result<Head, TouchstoneError> {
    if matches!(options.parameter, Parameter::H | Parameter::G) && ports != 2 {
        return Err(TouchstoneError::Ports { count: ports });
    }
    let option_reference = options.reference[0];
    let reference = if options.reference.len() == ports {
        options.reference
    } else {
        vec![option_reference; ports]
    };
    Ok(Head {
        version,
        unit: options.unit,
        parameter: options.parameter,
        form: options.form,
        option_reference,
        reference,
        ports,
        modes: (1..=ports).map(Mode::Single).collect(),
        layout,
        counts: [None; 2],
    })
}

/// The name of a keyword in small letters, its dashes as spaces, and what follows it.
pub(super) fn keyword<'a>(line: &Line<'a>) -> Result<(String, &'a str), TouchstoneError> {
    let inner = line.text.strip_prefix('[').and_then(|t| t.split_once(']'));
    let (name, rest) = inner.ok_or_else(|| misplaced(line))?;
    if !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return Err(misplaced(line));
    }
    let name = name.to_ascii_lowercase().replace('-', " ");
    Ok((name, rest.trim_ascii()))
}

pub(super) fn misplaced(line: &Line<'_>) -> TouchstoneError {
    TouchstoneError::Keyword {
        line: line.number,
        word: Word::new(line.text),
    }
}

fn argument(line: &Line<'_>, word: &str) -> TouchstoneError {
    TouchstoneError::Argument {
        line: line.number,
        word: Word::new(word),
    }
}

/// A count after a keyword, from 1.
fn count(line: &Line<'_>, word: &str, most: usize) -> Result<usize, TouchstoneError> {
    let is_count = !word.is_empty() && word.bytes().all(|b| b.is_ascii_digit());
    is_count
        .then(|| word.parse::<usize>().ok())
        .flatten()
        .filter(|v| (1..=most).contains(v))
        .ok_or_else(|| argument(line, word))
}

/// What the keywords between `[Number of Ports]` and `[Network Data]` say.
#[derive(Default)]
struct Found {
    order: Option<Layout>,
    counts: [Option<usize>; 2],
    reference: Option<Vec<f64>>,
    matrix: Option<Layout>,
    modes: Option<Vec<Mode>>,
}

/// The next line before the data.
fn line_of<'a>(lines: &mut Lines<'a>) -> Result<Line<'a>, TouchstoneError> {
    loop {
        let line = lines
            .next()?
            .ok_or(TouchstoneError::Missing("[Network Data]"))?;
        // a second option line says nothing
        if !line.text.starts_with('#') {
            return Ok(line);
        }
    }
}

fn version_two(
    lines: &mut Lines<'_>,
    options: Options,
    named: Option<usize>,
) -> Result<Head, TouchstoneError> {
    if options.reference.len() > 1 {
        // several belong into [Reference]
        return Err(TouchstoneError::Ports {
            count: options.reference.len(),
        });
    }
    let mut next = || line_of(lines);
    let line = next()?;
    let (name, rest) = keyword(&line)?;
    if name != "number of ports" {
        return Err(TouchstoneError::Missing("[Number of Ports]"));
    }
    let ports = count(&line, rest, PORTS_MAX)?;
    check_ports(ports, named)?;
    Found::read(ports, &mut next)?.head(options, ports)
}

impl Found {
    /// Reads up to `[Network Data]`.
    fn read<'a>(
        ports: usize,
        next: &mut impl FnMut() -> Result<Line<'a>, TouchstoneError>,
    ) -> Result<Self, TouchstoneError> {
        let mut found = Self::default();
        loop {
            let line = next()?;
            let (name, rest) = keyword(&line)?;
            if name == "network data" {
                if !rest.is_empty() {
                    return Err(argument(&line, rest));
                }
                return Ok(found);
            }
            if name == "begin information" {
                // only for a reader
                while keyword(&next()?).map_or(true, |(name, _)| name != "end information") {}
                continue;
            }
            let is_first = found.take(&line, (&name, rest), ports, next)?;
            if !is_first {
                return Err(misplaced(&line));
            }
        }
    }

    /// Takes one keyword; `false` for one that is unknown or there twice.
    fn take<'a>(
        &mut self,
        line: &Line<'a>,
        (name, rest): (&str, &'a str),
        ports: usize,
        next: &mut impl FnMut() -> Result<Line<'a>, TouchstoneError>,
    ) -> Result<bool, TouchstoneError> {
        Ok(match name {
            "two port data order" if ports == 2 && rest.contains('_') => {
                let order = layout(rest).ok_or_else(|| argument(line, rest))?;
                self.order.replace(order).is_none()
            }
            "number of frequencies" => {
                let count = count(line, rest, NUMBERS_MAX)?;
                self.counts[0].replace(count).is_none()
            }
            "number of noise frequencies" if ports == 2 => {
                let count = count(line, rest, NUMBERS_MAX)?;
                self.counts[1].replace(count).is_none()
            }
            "matrix format" if !rest.contains('_') => {
                let matrix = layout(rest).ok_or_else(|| argument(line, rest))?;
                self.matrix.replace(matrix).is_none()
            }
            "reference" => {
                let all = list(line, rest, ports, next, resistance)?;
                self.reference.replace(all).is_none()
            }
            "mixed mode order" => {
                let all = list(line, rest, ports, next, |line, word| {
                    mode(word, ports).ok_or_else(|| argument(line, word))
                })?;
                check_modes(line, &all, ports)?;
                self.modes.replace(all).is_none()
            }
            _ => false,
        })
    }

    fn head(self, options: Options, ports: usize) -> Result<Head, TouchstoneError> {
        let layout = match (ports, self.matrix.unwrap_or(Layout::Rows), self.order) {
            (2, Layout::Rows, Some(order)) => order,
            // the two are the same: 11, 21 or 12, 22
            (2, _, None) => return Err(TouchstoneError::Missing("[Two-Port Data Order]")),
            (_, matrix, _) => matrix,
        };
        if self.counts[0].is_none() {
            return Err(TouchstoneError::Missing("[Number of Frequencies]"));
        }
        let mut head = finish(Version::Two, options, ports, layout)?;
        head.counts = self.counts;
        if let Some(reference) = self.reference {
            head.reference = reference;
        }
        if let Some(modes) = self.modes {
            if matches!(head.parameter, Parameter::H | Parameter::G) {
                return Err(TouchstoneError::Ports { count: ports });
            }
            let is_even = |mode: &Mode| match mode {
                Mode::Single(_) => true,
                Mode::Common(a, b) | Mode::Differential(a, b) => {
                    head.reference[a - 1] == head.reference[b - 1]
                }
            };
            if !modes.iter().all(is_even) {
                return Err(TouchstoneError::Normalised);
            }
            head.modes = modes;
        }
        Ok(head)
    }
}

/// The order of a matrix by its word; only that of 2 ports has a line in it.
fn layout(word: &str) -> Option<Layout> {
    Some(match word.to_ascii_lowercase().as_str() {
        "full" | "12_21" => Layout::Rows,
        "21_12" => Layout::Columns,
        "lower" => Layout::Lower,
        "upper" => Layout::Upper,
        _ => return None,
    })
}

/// `count` words after a keyword, which may go on in the lines below it.
fn list<'a, T>(
    line: &Line<'a>,
    rest: &'a str,
    count: usize,
    next: &mut impl FnMut() -> Result<Line<'a>, TouchstoneError>,
    read: impl Fn(&Line<'a>, &'a str) -> Result<T, TouchstoneError>,
) -> Result<Vec<T>, TouchstoneError> {
    let mut all = Vec::with_capacity(count);
    let mut line = Line {
        number: line.number,
        text: rest,
    };
    loop {
        for word in line.text.split_ascii_whitespace() {
            if all.len() == count {
                return Err(argument(&line, word));
            }
            all.push(read(&line, word)?);
        }
        if all.len() == count {
            return Ok(all);
        }
        line = next()?;
    }
}

/// `S4`, `D1,2` or `C1,2`.
fn mode(word: &str, ports: usize) -> Option<Mode> {
    let port = |text: &str| {
        let is_plain = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
        let port = is_plain.then(|| text.parse::<usize>().ok()).flatten()?;
        (1..=ports).contains(&port).then_some(port)
    };
    let two = |text: &str| {
        let (a, b) = text.split_once(',')?;
        let (a, b) = (port(a)?, port(b)?);
        (a != b).then_some((a, b))
    };
    // the word is plain text, so its first byte is a letter of its own
    let (kind, rest) = word.split_at_checked(1)?;
    match kind {
        "s" | "S" => port(rest).map(Mode::Single),
        "c" | "C" => two(rest).map(|(a, b)| Mode::Common(a, b)),
        "d" | "D" => two(rest).map(|(a, b)| Mode::Differential(a, b)),
        _ => None,
    }
}

/// Every port is in one single mode, or in the common and the differential mode of one pair.
fn check_modes(line: &Line<'_>, modes: &[Mode], ports: usize) -> Result<(), TouchstoneError> {
    /// What a port is seen in: alone, or beside which port in the common and the differential mode.
    #[derive(Clone, Copy, Default)]
    struct Seen {
        alone: bool,
        common: Option<(usize, usize)>,
        differential: Option<(usize, usize)>,
    }
    let mut seen = vec![Seen::default(); ports];
    let mut is_twice = false;
    for mode in modes {
        match *mode {
            Mode::Single(port) => {
                is_twice |= std::mem::replace(&mut seen[port - 1].alone, true);
            }
            Mode::Common(a, b) => {
                for port in [a, b] {
                    is_twice |= seen[port - 1].common.replace((a, b)).is_some();
                }
            }
            Mode::Differential(a, b) => {
                for port in [a, b] {
                    is_twice |= seen[port - 1].differential.replace((a, b)).is_some();
                }
            }
        }
    }
    let is_whole = seen.iter().all(|s| match (s.common, s.differential) {
        (None, None) => s.alone,
        (common, differential) => !s.alone && common == differential,
    });
    if is_whole && !is_twice {
        Ok(())
    } else {
        Err(misplaced(line))
    }
}
