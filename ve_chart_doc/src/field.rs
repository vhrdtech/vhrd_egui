//! The inputs of a kind one by one, for an app that asks a person for them.

use std::fmt;

use serde_json::Value;

use crate::kinds::Kind;
use crate::take::{FieldSpec, Shape, line};
use crate::units;

/// A field of the inputs of a kind. The schema says the same as text.
#[derive(Clone, Copy)]
pub struct Field(&'static FieldSpec);

/// The unit of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldUnit {
    /// Its numbers are plain ones, or it has none.
    None,
    /// The one of the values that it goes with.
    OfValues,
    /// This one; values in another unit of the same dimension are turned into it.
    Of(&'static str),
}

/// What a field takes.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum Takes {
    /// A number, or a text of one with its unit: `3.3 kHz`.
    Number,
    /// A whole number from 0.
    Whole,
    /// `true` or `false`.
    Flag,
    /// A text.
    Text,
    /// A column of numbers.
    Column,
    /// A column of numbers that also says what it counts.
    Measured,
    /// A list of this many numbers.
    Numbers(usize),
    /// The name of one of these.
    Choice(Vec<FieldChoice>),
    /// A list, each entry of which takes this.
    List(Box<Takes>),
    /// An object of these fields.
    Fields(Vec<Field>),
    /// Something that is written into the document by hand.
    Other,
}

/// A choice of a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldChoice {
    /// Its name, which the document has.
    pub name: &'static str,
    /// What it means.
    pub text: &'static str,
}

impl Kind {
    /// The inputs that it takes, in the order in which a person thinks of them.
    pub fn fields(&self) -> impl ExactSizeIterator<Item = Field> + use<> {
        self.fields.iter().map(Field)
    }
}

impl Field {
    /// Its name in the document.
    pub fn name(&self) -> &'static str {
        self.0.name
    }

    /// What it is, in a sentence or two.
    pub fn text(&self) -> String {
        line(self.0.text)
    }

    /// Its unit.
    pub fn unit(&self) -> FieldUnit {
        match self.0.unit {
            "" => FieldUnit::None,
            "*" => FieldUnit::OfValues,
            unit => FieldUnit::Of(unit),
        }
    }

    /// Whether a column in `unit` can be given for it. One without a unit can always: it is taken as in that of the
    /// field.
    pub fn takes_unit(&self, unit: &str) -> bool {
        if unit.is_empty() || matches!(self.0.shape, Shape::Measured) {
            return true;
        }
        match self.unit() {
            FieldUnit::None => units::factor(unit, "").is_some(),
            FieldUnit::OfValues => true,
            FieldUnit::Of(own) => units::factor(unit, own).is_some(),
        }
    }

    /// Whether a document without it makes no chart.
    pub fn is_required(&self) -> bool {
        self.0.is_required()
    }

    /// What it is where the document leaves it out, as the document would write it.
    pub fn default(&self) -> Option<Value> {
        let given = self.0.default?();
        serde_json::to_value(given).ok()
    }

    /// What is done where the document leaves it out and it has no [`Self::default`], in words.
    pub fn left_out(&self) -> Option<&'static str> {
        self.0.absent
    }

    /// What it takes.
    pub fn takes(&self) -> Takes {
        Takes::of(&self.0.shape)
    }
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Field").field(&self.0.name).finish()
    }
}

impl Takes {
    fn of(shape: &'static Shape) -> Self {
        match shape {
            Shape::Number => Self::Number,
            Shape::Whole => Self::Whole,
            Shape::Flag => Self::Flag,
            Shape::Text => Self::Text,
            Shape::Column => Self::Column,
            Shape::Measured => Self::Measured,
            Shape::Few(count) => Self::Numbers(*count),
            Shape::Choice(list) => {
                let choice = |c: &crate::take::ChoiceSpec| FieldChoice {
                    name: c.name,
                    text: c.text,
                };
                Self::Choice(list.iter().map(choice).collect())
            }
            Shape::List(of) => Self::List(Box::new(Self::of(of))),
            Shape::Object(fields) => Self::Fields(fields.iter().map(Field).collect()),
            Shape::LongText
            | Shape::Length
            | Shape::Rows
            | Shape::Columns
            | Shape::Grid
            | Shape::Input => Self::Other,
        }
    }
}
