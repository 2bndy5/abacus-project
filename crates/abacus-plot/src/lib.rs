#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

mod curve;
mod exact;
mod measure;
mod number;
mod special;
mod trace;
mod view;

pub use curve::{Curve, Kind, Mistake, Path, Slope};
pub use measure::{Measure, Measured, Refused};
pub use number::Number;
pub use special::{Found, Search, Special, TooMany};
pub use trace::Trace;
pub use view::{Look, Plane};
