#![doc = include_str!("../README.md")]
#![no_std]

extern crate alloc;

mod approx;
mod compile;
mod convert;
mod diff;
mod error;
mod expand;
mod expr;
mod function;
mod number;
mod poly;
mod print;
mod settings;
mod shared;
mod simplify;
mod syntax;

pub use compile::Compiled;
pub use error::{Error, ErrorKind, Undefined};
pub use expr::{Expr, Head, Node};
pub use function::{Function, Names};
pub use number::{Decimal, Rational};
pub use settings::{AngleUnit, Limits, Settings};
pub use syntax::{Builtin, Constant, ProductOp, Radix, Sign, Typed, TypedView, parse, parse_with};
