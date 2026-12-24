//! Exact and decimal numbers. Nothing outside this module touches `dashu`, which panics on
//! invalid input, so every domain is checked here first.

mod rational;
mod real;

pub use rational::Rational;
pub use real::Decimal;
pub(crate) use real::{Real, Stop, Work};
