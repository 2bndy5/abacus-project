#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

mod date;
mod text;

pub use date::{Date, Difference, Moved, Span, Weekday, days_in, month_name};
