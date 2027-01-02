//! Turning text into [`Typed`], which mirrors what was entered.

mod builtin;
mod lexer;
mod parser;
mod radix;
mod typed;

pub use builtin::{Builtin, Constant};
pub(crate) use lexer::is_name;
pub use parser::{parse, parse_with};
pub use radix::Radix;
pub use typed::{ProductOp, Sign, Typed, TypedView};
