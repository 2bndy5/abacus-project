#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

mod calculate;
mod rewrite;
mod token;
mod word;

pub use calculate::{Answer, Known, Mistake, Note, calculate};
pub use rewrite::{repaired, rewrite};
pub use word::{Base, Exact, Kind, Size, Word};
