//! Adding.

use super::{Expr, Node};
use crate::{Error, Limits, Rational};
use alloc::{vec, vec::Vec};

impl Expr {
    /// Adds terms together.
    ///
    /// # Errors
    ///
    /// When the result is larger than `limits` allow.
    pub fn sum(terms: Vec<Self>, limits: &Limits) -> Result<Self, Error> {
        let mut number = Rational::from(0);
        let mut found: Vec<(Self, Rational)> = Vec::with_capacity(terms.len());
        for term in &terms {
            let parts = match term.view() {
                Node::Sum(parts) => parts,
                _ => core::slice::from_ref(term),
            };
            for part in parts {
                match part.as_number() {
                    Some(value) => number = number.add(value, limits)?,
                    None => {
                        let (coefficient, rest) = part.split_coefficient();
                        found.push((rest, coefficient));
                    }
                }
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));

        let mut gathered: Vec<(Self, Rational)> = Vec::with_capacity(found.len());
        for (rest, coefficient) in found {
            match gathered.last_mut() {
                Some((last, total)) if *last == rest => *total = total.add(&coefficient, limits)?,
                _ => gathered.push((rest, coefficient)),
            }
        }
        let mut result = Vec::with_capacity(gathered.len() + 1);
        if !number.is_zero() {
            result.push(Self::number(number));
        }
        for (rest, coefficient) in gathered {
            if !coefficient.is_zero() {
                result.push(rest.with_coefficient(coefficient, limits)?);
            }
        }
        match result.len() {
            0 => Ok(Self::integer(0)),
            1 => Ok(result.swap_remove(0)),
            _ => Self::build(Node::Sum(result), limits),
        }
    }

    /// Separates the number in front, so `3x` gives 3 and `x`.
    pub(crate) fn split_coefficient(&self) -> (Rational, Self) {
        if let Node::Product(factors) = self.view()
            && let [first, rest @ ..] = factors.as_slice()
            && let Some(number) = first.as_number()
        {
            let rest = match rest {
                [only] => only.clone(),
                _ => Self(super::Shared::new(super::Inner {
                    node: Node::Product(rest.to_vec()),
                    size: self.0.size - first.size(),
                    depth: self.0.depth,
                })),
            };
            return (number.clone(), rest);
        }
        (Rational::from(1), self.clone())
    }

    /// Undoes [`Self::split_coefficient`]. `self` is not a number or a sum.
    fn with_coefficient(self, coefficient: Rational, limits: &Limits) -> Result<Self, Error> {
        if coefficient.is_one() {
            return Ok(self);
        }
        let mut factors = vec![Self::number(coefficient)];
        match self.view() {
            Node::Product(parts) => factors.extend(parts.iter().cloned()),
            _ => factors.push(self),
        }
        Self::build(Node::Product(factors), limits)
    }
}
