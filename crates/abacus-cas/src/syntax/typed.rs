//! The parsed form of what was entered.

use super::builtin::{Builtin, Constant};
use crate::Rational;
use alloc::{boxed::Box, string::String, vec::Vec};
use core::ops::Range;

/// An expression as it was entered, with the place of each part in the text.
///
/// Nothing is rearranged or evaluated.
#[derive(Debug, Clone, PartialEq)]
pub struct Typed {
    pub(super) view: TypedView,
    pub(super) span: Range<usize>,
    pub(super) depth: usize,
    pub(super) decimal: bool,
}

impl Typed {
    /// The outermost operation and its parts.
    pub fn view(&self) -> &TypedView {
        &self.view
    }

    /// The byte range of the text this came from.
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// How many levels it has.
    pub(crate) fn depth(&self) -> usize {
        self.depth
    }

    /// Whether it has a `%`, or a number with a decimal point or exponent. Either suggests that a
    /// decimal answer is wanted.
    pub fn has_decimal(&self) -> bool {
        self.decimal
    }
}

/// One operation of a [`Typed`] expression.
#[derive(Debug, Clone, PartialEq)]
pub enum TypedView {
    /// A number.
    Number(Rational),
    /// `pi` or `e`.
    Constant(Constant),
    /// A name standing for a value.
    Variable(String),
    /// Something in parentheses.
    Group(Box<Typed>),
    /// A leading minus sign.
    Negate(Box<Typed>),
    /// Terms added or subtracted, left to right.
    Sum(Vec<(Sign, Typed)>),
    /// Factors multiplied or divided, left to right.
    Product(Vec<(ProductOp, Typed)>),
    /// A base and its exponent.
    Power(Box<Typed>, Box<Typed>),
    /// A trailing `!`.
    Factorial(Box<Typed>),
    /// A trailing `%`.
    Percent(Box<Typed>),
    /// A function and its arguments.
    Call(Builtin, Vec<Typed>),
    /// A function that is not built in, and its arguments.
    Apply(String, Vec<Typed>),
}

/// Whether a term is added or subtracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// Added.
    Plus,
    /// Subtracted.
    Minus,
}

/// Whether a factor multiplies or divides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductOp {
    /// Multiplied.
    Times,
    /// Divided by.
    Divide,
}
