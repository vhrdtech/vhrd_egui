//! The sciences.

mod matter;
mod nuclear;

use ve_chart::{Scale, Span};
use ve_chart_kinds::Value;
use ve_chart_kinds::science::{self, Errors, FitRead, InputError, Model, POWER_MAX, Quality};

use super::{Input, Made, same_length, wrong, wrong_entry};
use crate::error::{DocError, Why};
use crate::read::{Read, ReadCell};
use crate::take::{At, Beside, BesideColumn, Measured, Text, Units, choices, inputs};

pub(crate) use matter::{
    Chromatogram, Diffraction, Impedance, MassSpectrum, Spectrum, Voltammogram,
};
pub(crate) use nuclear::{DecayCurve, GammaSpectrum};

/// The curve of a fit by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Curve {
    Model(Model),
    Polynomial,
}

choices! {
    Curve {
        "line" => Self::Model(Model::Line), "a + b·x";
        "polynomial" => Self::Polynomial, "powers of x up to `power`";
        "decay" => Self::Model(Model::Decay { base: false }), "a·e^(−k·x)";
        "decay over a base" => Self::Model(Model::Decay { base: true }), "a·e^(−k·x) + c";
        "saturation" => Self::Model(Model::Saturation), "a·(1 − e^(−k·x))";
        "power" => Self::Model(Model::Power), "a·x^b, for x above 0";
        "gaussian" => Self::Model(Model::Gaussian { base: false }), "a bell curve";
        "gaussian over a base" => Self::Model(Model::Gaussian { base: true }), "a bell curve on a value";
        "lorentzian" => Self::Model(Model::Lorentzian { base: false }), "a resonance";
        "lorentzian over a base" => Self::Model(Model::Lorentzian { base: true }), "a resonance on a value";
    }
}

inputs! {
    /// Points and the curve that describes them.
    struct Fit {
        /// What was set.
        x: Measured;
        /// What was measured.
        y: Measured;
        /// The curve.
        model: Curve = Curve::Model(Model::Line);
        /// The highest power of a polynomial, from 1 to 5.
        power: Option<u32>;
        /// One standard error for all values.
        error: Option<Beside> ["*"];
        /// One standard error for each value.
        errors: Option<BesideColumn> ["*"];
        /// Whether the values are counts, whose errors follow from the curve.
        counts: bool = false;
        /// The x that take part in the fit; the others are drawn, but quiet.
        over: Option<[Beside; 2]> ["*"];
        /// The scale of x.
        x_scale: Scale = Scale::Linear;
        /// The scale of y.
        y_scale: Scale = Scale::Linear;
    }

    /// Standards and samples to read back.
    struct Calibration {
        /// The amounts of the standards.
        amount: Measured;
        /// Their responses.
        response: Measured;
        /// Responses of blanks, whose scatter then sets the detection limit.
        blanks: Option<BesideColumn> ["*"], else "none; the scatter about the line sets the detection limit";
        /// Samples whose amount is wanted.
        unknowns: Option<Vec<Unknown>>;
    }

    /// A sample whose amount is wanted.
    struct Unknown {
        /// What it is called.
        name: Text;
        /// Its responses, one for each time it was measured.
        responses: BesideColumn ["*"];
    }

    /// Groups of values to compare.
    struct Groups {
        /// The groups.
        groups: Option<Vec<Group>>, else "every column of the data is a group";
        /// What is compared.
        title: Text = Text("Value".to_owned());
        /// Its unit.
        unit: Option<Text>;
    }

    /// A group.
    struct Group {
        /// Its name.
        name: Text;
        /// Its values; `null` for a missing one.
        values: BesideColumn ["*"];
    }

    /// One sample of values.
    struct Distribution {
        /// The values; `null` for a missing one.
        values: Measured;
    }
}

/// The field of an error whose words for its columns are `places`: `("y", "errors")` where `y` of the kind is `errors`
/// of the document.
fn place(at: &At<'_>, places: &[(&str, &str)], error: InputError) -> DocError {
    let field = |what: &str| {
        places
            .iter()
            .find(|(w, _)| *w == what)
            .map(|(_, field)| *field)
    };
    match &error {
        InputError::Value { what, at: row, .. } | InputError::Order { what, at: row } => {
            let row = *row;
            match field(what) {
                // a single number has no rows
                Some(name) if name.ends_with('!') => wrong(at, name.trim_end_matches('!'), error),
                Some(name) => wrong_entry(at, name, row, error),
                None => wrong(at, "", error),
            }
        }
        InputError::Empty { what } | InputError::Lengths { what, .. } => {
            let name = field(what).unwrap_or_default().trim_end_matches('!');
            wrong(at, name, error)
        }
        _ => wrong(at, "", error),
    }
}

/// Two ends as a stretch.
fn span(ends: Option<[f64; 2]>, at: &At<'_>, name: &str) -> Result<Option<Span>, DocError> {
    let read = |[a, b]: [f64; 2]| {
        Span::new(a.min(b), a.max(b)).ok_or_else(|| {
            at.field(name, "")
                .fail(Why::Value("two different numbers belong here"))
        })
    };
    ends.map(read).transpose()
}

/// Adds the curve of a fit and its parameters.
fn say_fit(read: &mut Read, fit: &FitRead) {
    match &fit.fitted {
        Err(why) => read.words("fit", format_args!("none: {why}")),
        Ok(fitted) => {
            read.words("curve", &fitted.equation);
            for p in &fitted.parameters {
                read.value(p.name, p.value, p.unit.symbol());
            }
            match fitted.quality {
                Quality::Judged {
                    chi_square,
                    freedom,
                    probability,
                } => {
                    read.number("chi-square", chi_square, "");
                    read.count("degrees of freedom", freedom);
                    read.number("chance alone leaves more, probability", probability, "");
                }
                Quality::Scatter {
                    r_square, freedom, ..
                } => {
                    if let Some(r) = r_square {
                        read.number("R²", r, "");
                    }
                    read.count("degrees of freedom", freedom);
                }
                _ => {}
            }
            if fitted.is_poor() {
                read.words(
                    "warning",
                    "the curve does not describe the points within their errors",
                );
            }
        }
    }
    read.count("points in the fit", fit.used);
    if fit.left_out > 0 {
        read.count("points left out", fit.left_out);
    }
    if fit.missing > 0 {
        read.count("points without a value", fit.missing);
    }
}

impl Input for Fit {
    fn make(self, at: &At<'_>) -> Made {
        same_length(at, self.x.values.len(), &[("y", self.y.values.len())])?;
        let model = match (self.model, self.power) {
            (Curve::Model(model), None) => model,
            (Curve::Polynomial, Some(power)) if (1..=u32::from(POWER_MAX)).contains(&power) => {
                Model::Polynomial(u8::try_from(power).unwrap_or(POWER_MAX))
            }
            (Curve::Polynomial, _) => {
                return Err(at
                    .field("power", "")
                    .fail(Why::Value("a polynomial has a power from 1 to 5")));
            }
            (Curve::Model(_), Some(_)) => {
                return Err(at
                    .field("power", "")
                    .fail(Why::Value("only a polynomial has a power")));
            }
        };
        let has_one_error = self.error.is_some();
        let errors = match (self.error, self.errors, self.counts) {
            (None, None, false) => {
                at.field("error", "")
                    .assume("unknown and alike, read from the scatter about the curve");
                Errors::Unknown
            }
            (Some(error), None, false) => {
                Errors::Same(error.turned(&self.y.units, &at.field("error", ""))?)
            }
            (None, Some(errors), false) => {
                Errors::Each(errors.turned(&self.y.units, &at.field("errors", ""))?)
            }
            (None, None, true) => Errors::Counts,
            _ => {
                return Err(at.field("errors", "").fail(Why::Value(
                    "only one of these belongs here: error, errors, counts",
                )));
            }
        };
        let over = at.field("over", "");
        let over = self.over.map(|o| Beside::all(&o, &self.x.units, &over));
        let over = over.transpose()?;
        let mut fit = science::Fit::new(self.x.quantity(), self.y.quantity(), model)
            .errors(errors)
            .scales([self.x_scale, self.y_scale]);
        fit.over = span(over, at, "over")?;
        let error = if has_one_error { "error!" } else { "errors" };
        let places = [
            ("x", "x"),
            ("y", "y"),
            ("error", error),
            ("errors", "errors"),
            ("count", "y"),
            ("points", "x"),
        ];
        let (chart, got) = fit.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        say_fit(&mut read, &got);
        Ok((chart, read))
    }
}

impl Input for Calibration {
    fn make(self, at: &At<'_>) -> Made {
        same_length(
            at,
            self.amount.values.len(),
            &[("response", self.response.values.len())],
        )?;
        let unit = self.amount.unit.clone();
        let unknowns = self.unknowns.unwrap_or_default();
        super::at_most(at, "unknowns", "unknowns", unknowns.len(), 100)?;
        let units = &self.response.units;
        let list = at.field("unknowns", "");
        let unknown = |(i, u): (usize, Unknown)| {
            let responses = u.responses.turned(units, &list.entry(i))?;
            Ok(science::Unknown::new(u.name.0, responses))
        };
        let unknowns = unknowns.into_iter().enumerate().map(unknown);
        let unknowns = unknowns.collect::<Result<Vec<_>, DocError>>()?;
        let blanks = self
            .blanks
            .map(|b| b.turned(units, &at.field("blanks", "")));
        let blanks = blanks.transpose()?.unwrap_or_default();
        let calibration =
            science::Calibration::new(self.amount.quantity(), self.response.quantity())
                .blanks(blanks)
                .unknowns(unknowns);
        let places = [
            ("amount", "amount"),
            ("response", "response"),
            ("responses", "response"),
            ("blank", "blanks"),
            ("blanks", "blanks"),
            ("response of an unknown", "unknowns!"),
        ];
        let (chart, got) = calibration.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        let limit = |l: &Result<f64, science::NoAmount>| match l {
            Ok(v) => Ok(Value::exact(*v)),
            Err(e) => Err(e.to_string()),
        };
        read.result("detection limit", limit(&got.detection_limit), &unit);
        read.result(
            "quantification limit",
            limit(&got.quantification_limit),
            &unit,
        );
        for u in &got.unknowns {
            read.result(
                &u.name,
                u.amount.as_ref().copied().map_err(ToString::to_string),
                &unit,
            );
        }
        say_fit(&mut read, &got.line);
        Ok((chart, read))
    }
}

impl Input for Groups {
    fn make(self, at: &At<'_>) -> Made {
        let mut said = self.unit.map(|u| u.0);
        let mut groups = Vec::new();
        match (self.groups, at.around.data.as_ref()) {
            (Some(list), _) => {
                for group in list {
                    said = said.or_else(|| group.values.unit().map(str::to_owned));
                    groups.push((group.name.0, group.values));
                }
            }
            (None, Some(table)) => {
                for (i, column) in table.columns.iter().enumerate() {
                    let values = at.around.values(table, i);
                    let values = values.map_err(|why| at.field("groups", "").entry(i).fail(why))?;
                    let (name, unit) = column.named();
                    said = said.or_else(|| unit.map(str::to_owned));
                    let name = if name.is_empty() {
                        (i + 1).to_string()
                    } else {
                        name.to_owned()
                    };
                    groups.push((name, BesideColumn::new(values.into_owned(), unit)));
                }
            }
            (None, None) => {
                return Err(at.field("groups", "").fail(Why::Missing {
                    columns: Vec::new(),
                }));
            }
        }
        super::at_most(at, "groups", "groups", groups.len(), 100)?;
        // all of them on one axis: that of the unit asked for, else of the first one
        let to = Units::bared(&said.unwrap_or_default());
        let list = at.field("groups", "");
        let turned = |(i, (name, values)): (usize, (String, BesideColumn))| {
            Ok((name, values.turned(&to, &list.entry(i))?))
        };
        let groups = groups.into_iter().enumerate().map(turned);
        let groups = groups.collect::<Result<Vec<_>, DocError>>()?;
        let unit = to.now().to_owned();
        let mut chart = science::Groups::new(self.title.0, unit.as_str());
        chart.groups = groups;
        let places = [
            ("groups", "groups"),
            ("values", "groups!"),
            ("value", "groups!"),
        ];
        let (chart, got) = chart.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        let unit = unit.as_str();
        read.table(
            "groups",
            [
                ("name", ""),
                ("values", ""),
                ("missing", ""),
                ("mean", unit),
                ("its error", unit),
                ("deviation", unit),
                ("median", unit),
            ],
            got.groups.iter().map(|g| {
                [
                    g.name.as_str().into(),
                    g.count.into(),
                    g.missing.into(),
                    g.mean.map(|m| m.value).into(),
                    g.mean.and_then(|m| m.error).into(),
                    g.deviation.into(),
                    g.five.as_ref().map_or(ReadCell::None, |f| f.median.into()),
                ]
            }),
        );
        Ok((chart, read))
    }
}

impl Input for Distribution {
    fn make(self, at: &At<'_>) -> Made {
        let unit = self.values.unit.clone();
        let sample = science::Sample::new(self.values.quantity());
        let (chart, got) = sample
            .draw()
            .map_err(|e| place(at, &[("value", "values"), ("values", "values")], e))?;
        let mut read = Read::default();
        read.value("mean", got.mean, &unit);
        if let Some(deviation) = got.deviation {
            read.number("standard deviation", deviation, &unit);
        }
        read.number("median", got.median, &unit);
        read.count("values", got.count);
        if got.missing > 0 {
            read.count("values missing", got.missing);
        }
        let normal = got
            .normal
            .as_ref()
            .map(|n| Value::exact(n.probability))
            .map_err(ToString::to_string);
        read.result("normal values lie further off, probability", normal, "");
        if got.is_not_normal() {
            read.words("verdict", "not a normal distribution");
        }
        Ok((chart, read))
    }
}
