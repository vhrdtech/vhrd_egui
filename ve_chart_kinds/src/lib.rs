#![doc = include_str!("../README.md")]

pub mod analog;
pub mod radio;
pub mod science;
pub mod timing;

/// The core the charts are made with.
pub use ve_chart;

use libm as _;
