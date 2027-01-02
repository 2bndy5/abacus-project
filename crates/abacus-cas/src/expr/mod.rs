//! Tidy expressions. The constructors here are the only way to build one, so every expression is
//! always in normal form:
//!
//! - A sum has at least two terms, none a sum, sorted, with one number at most, placed first. No
//!   two terms differ only by a number in front.
//! - A product has at least two factors, none a product, sorted, with one number at most, placed
//!   first. The number is never 0 or 1, and no two other factors have the same base.
//! - A sum inside a product, or under a power that keeps or drops signs, does not start with a
//!   minus sign; the sign is in front instead.
//! - A number times nothing but a sum is multiplied into the sum.
//! - Division is a power of -1 and subtraction a factor of -1.
//! - A power never has the exponent 0 or 1, nor a whole exponent over a product or another power.
//! - A power of a fraction too long to write out stays as it is.
//! - Any other number under a root is whole, positive and free of factors that could leave the root.
//!
//! Every rule keeps the value wherever the original had one. It may add places where the
//! expression is defined, as when `x/x` becomes 1.

mod angles;
mod function;
mod power;
mod product;
mod sum;

pub use function::Head;

use crate::{
    Constant, Error, ErrorKind, Limits, Radix, Rational,
    shared::Shared,
    syntax::{Builtin, is_name},
};
use alloc::{string::String, vec::Vec};

/// A tidy expression. Cloning is cheap.
///
/// Expressions are equal when their tidy forms match. Unequal expressions can still have the same
/// value: `sin(x)^2 + cos(x)^2` is not equal to `1` until it is simplified.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Expr(Shared<Inner>);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Inner {
    node: Node,
    size: usize,
    depth: usize,
}

/// The outermost operation of an [`Expr`] and its parts.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Node {
    /// An exact number.
    Number(Rational),
    /// `pi` or `e`.
    Constant(Constant),
    /// A name standing for a value.
    Variable(String),
    /// Terms added together.
    Sum(Vec<Expr>),
    /// Factors multiplied together.
    Product(Vec<Expr>),
    /// A base and its exponent. Roots have a fraction as the exponent.
    Power(Expr, Expr),
    /// A function and its arguments.
    Function(Head, Vec<Expr>),
}

impl Expr {
    /// The outermost operation and its parts.
    pub fn view(&self) -> &Node {
        &self.0.node
    }

    /// How many numbers, names and operations this contains.
    pub fn size(&self) -> usize {
        self.0.size
    }

    /// A number.
    pub fn number(value: Rational) -> Self {
        let size = 1 + value.weight();
        Self(Shared::new(Inner {
            node: Node::Number(value),
            size,
            depth: 0,
        }))
    }

    /// A whole number.
    pub fn integer(value: i64) -> Self {
        Self::number(value.into())
    }

    /// `pi` or `e`.
    pub fn constant(constant: Constant) -> Self {
        Self(Shared::new(Inner {
            node: Node::Constant(constant),
            size: 1,
            depth: 0,
        }))
    }

    /// A variable.
    ///
    /// # Errors
    ///
    /// When `name` is not a letter followed by letters, digits or `_`, or is already the name of
    /// a function, constant or base.
    pub fn variable(name: &str) -> Result<Self, Error> {
        if !is_name(name)
            || Builtin::from_name(name).is_some()
            || Constant::from_name(name).is_some()
            || Radix::ALL.iter().any(|radix| radix.name() == name)
        {
            return Err(ErrorKind::Syntax("not a valid variable name").into());
        }
        Ok(Self(Shared::new(Inner {
            node: Node::Variable(name.into()),
            size: 1,
            depth: 0,
        })))
    }

    /// Wraps a node that is already in normal form.
    fn build(node: Node, limits: &Limits) -> Result<Self, Error> {
        let (parts, nests): (&[Self], bool) = match &node {
            Node::Number(_) | Node::Constant(_) | Node::Variable(_) => (&[], false),
            Node::Sum(terms) => (terms, false),
            Node::Product(factors) => {
                let nests = factors.iter().any(|f| matches!(f.view(), Node::Sum(_)));
                (factors, nests)
            }
            Node::Function(_, args) => (args, true),
            Node::Power(base, exponent) => {
                let size = 1 + base.size() + exponent.size();
                let depth = 1 + base.0.depth.max(exponent.0.depth);
                return Self::limited(node, size, depth, limits);
            }
        };
        let size = parts.iter().fold(1, |sum, part| sum + part.size());
        let depth = parts.iter().map(|part| part.0.depth).max().unwrap_or(0);
        Self::limited(node, size, depth + usize::from(nests), limits)
    }

    fn limited(node: Node, size: usize, depth: usize, limits: &Limits) -> Result<Self, Error> {
        limits.go_on()?;
        if size > limits.nodes || depth > limits.depth {
            return Err(ErrorKind::TooLarge.into());
        }
        Ok(Self(Shared::new(Inner { node, size, depth })))
    }

    pub(crate) fn as_number(&self) -> Option<&Rational> {
        match self.view() {
            Node::Number(value) => Some(value),
            _ => None,
        }
    }

    pub(crate) fn is_integer(&self, value: i64) -> bool {
        self.as_number().is_some_and(|n| n.to_i64() == Some(value))
    }

    /// The parts directly inside this.
    pub(crate) fn parts(&self) -> &[Self] {
        match self.view() {
            Node::Number(_) | Node::Constant(_) | Node::Variable(_) => &[],
            Node::Sum(parts) | Node::Product(parts) | Node::Function(_, parts) => parts,
            // The base; callers that need the exponent match on the node.
            Node::Power(..) => &[],
        }
    }

    /// Whether the variable `name` appears anywhere inside.
    pub(crate) fn contains(&self, name: &str) -> bool {
        match self.view() {
            Node::Variable(found) => found == name,
            Node::Power(base, exponent) => base.contains(name) || exponent.contains(name),
            _ => self.parts().iter().any(|part| part.contains(name)),
        }
    }

    pub(crate) fn negate(&self, limits: &Limits) -> Result<Self, Error> {
        if let Node::Sum(terms) = self.view() {
            // Done here because `product` itself moves signs out of sums.
            let terms = terms.iter().map(|term| term.negate(limits));
            return Self::sum(terms.collect::<Result<_, _>>()?, limits);
        }
        self.scale(&Rational::from(-1), limits)
    }

    /// Multiplies by a number.
    pub(crate) fn scale(&self, by: &Rational, limits: &Limits) -> Result<Self, Error> {
        Self::product(alloc::vec![Self::number(by.clone()), self.clone()], limits)
    }

    /// `1 / self`.
    pub(crate) fn invert(&self, limits: &Limits) -> Result<Self, Error> {
        self.power(&Self::integer(-1), limits)
    }
}
