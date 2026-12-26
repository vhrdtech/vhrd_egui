#![doc = include_str!("../README.md")]

pub mod analog;
pub mod protocol;
pub mod radio;
pub mod science;
pub mod timing;
mod value;

/// The core the charts are made with.
pub use ve_chart;

pub use value::Value;
