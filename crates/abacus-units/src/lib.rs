#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

mod convert;
mod rates;
mod table;

pub use convert::Problem;
pub use rates::Rates;
pub use table::{Quantity, Unit};
