//! Functions that are not built in, and what names stand for.

use crate::{Expr, Typed};
use alloc::{string::String, vec::Vec};

/// A function that is not built in.
///
/// ```
/// use abacus_cas::{Function, Limits, Names, Settings, parse, parse_with};
///
/// # fn main() -> Result<(), abacus_cas::Error> {
/// let limits = &Limits::DEFAULT;
/// let area = Function::new(vec!["r".into()], parse("pi*r^2", limits)?);
/// let names = Names { functions: &[("area", &area)], ..Names::default() };
///
/// let typed = parse_with("area(3)", limits, &[("area", 1)])?;
/// assert_eq!(typed.tidy_using(&Settings::default(), &names)?.to_string(), "9pi");
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    parameters: Vec<String>,
    body: Typed,
}

impl Function {
    /// A function with the names of its parameters and its formula.
    pub fn new(parameters: Vec<String>, body: Typed) -> Self {
        Self { parameters, body }
    }

    /// The names that stand for its arguments in the formula.
    pub fn parameters(&self) -> &[String] {
        &self.parameters
    }

    /// Its formula.
    pub fn body(&self) -> &Typed {
        &self.body
    }
}

/// What names stand for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Names<'a> {
    /// The values of variables.
    pub values: &'a [(&'a str, &'a Expr)],
    /// The functions that are not built in.
    pub functions: &'a [(&'a str, &'a Function)],
}
