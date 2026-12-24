//! Multiplying.

use super::{Expr, Node};
use crate::{Error, Limits, Rational};
use alloc::{vec, vec::Vec};

impl Expr {
    /// Multiplies factors together.
    ///
    /// # Errors
    ///
    /// When the result is larger than `limits` allow, or combining powers has no value.
    pub fn product(factors: Vec<Self>, limits: &Limits) -> Result<Self, Error> {
        let mut number = Rational::from(1);
        let mut roots: Vec<(Rational, Rational)> = Vec::new();
        let mut powers: Vec<(Self, Self)> = Vec::new();
        let mut waiting = factors;
        // Combining two powers can give something that combines further, so go around again until
        // nothing is waiting. Each round has fewer factors than the last.
        while !waiting.is_empty() {
            for factor in waiting.drain(..) {
                let parts = match factor.view() {
                    Node::Product(parts) => parts,
                    _ => core::slice::from_ref(&factor),
                };
                for part in parts {
                    match part.view() {
                        Node::Number(value) => number = number.mul(value, limits)?,
                        Node::Power(base, exponent) => {
                            match (base.as_number(), exponent.as_number()) {
                                (Some(b), Some(e)) if b.is_integer() => {
                                    roots.push((b.clone(), e.clone()))
                                }
                                _ => powers.push((base.clone(), exponent.clone())),
                            }
                        }
                        Node::Sum(_) if part.leads_negative() => {
                            number = number.neg();
                            powers.push((part.negate(limits)?, Self::integer(1)));
                        }
                        _ => powers.push((part.clone(), Self::integer(1))),
                    }
                }
            }
            powers.sort_by(|a, b| a.0.cmp(&b.0));
            let mut gathered: Vec<(Self, Self)> = Vec::with_capacity(powers.len());
            let mut rest = powers.drain(..).peekable();
            while let Some((base, exponent)) = rest.next() {
                let mut exponents = vec![exponent];
                while let Some((_, more)) = rest.next_if(|(other, _)| *other == base) {
                    exponents.push(more);
                }
                if let [only] = exponents.as_slice() {
                    gathered.push((base, only.clone()));
                } else {
                    let exponent = Self::sum(exponents, limits)?;
                    let power = base.power(&exponent, limits)?;
                    match power.view() {
                        Node::Power(b, e) if *b == base => gathered.push((base, e.clone())),
                        _ if power == base => gathered.push((base, Self::integer(1))),
                        _ => waiting.push(power),
                    }
                }
            }
            drop(rest);
            powers = gathered;
        }

        if roots.len() > 1 {
            let (outside, inside) = Rational::combine_roots(roots, limits)?;
            number = number.mul(&outside, limits)?;
            roots = inside;
        }
        if number.is_zero() {
            return Ok(Self::integer(0));
        }
        let mut result = Vec::with_capacity(roots.len() + powers.len() + 1);
        for (base, exponent) in roots {
            let node = Node::Power(Self::number(base), Self::number(exponent));
            result.push(Self::build(node, limits)?);
        }
        for (base, exponent) in powers {
            result.push(if exponent.is_integer(1) {
                base
            } else {
                Self::build(Node::Power(base, exponent), limits)?
            });
        }
        result.sort();
        Self::assemble(number, result, limits)
    }

    /// Joins a number to sorted factors that cannot be combined further.
    pub(super) fn assemble(
        number: Rational,
        mut factors: Vec<Self>,
        limits: &Limits,
    ) -> Result<Self, Error> {
        match factors.as_slice() {
            [] => return Ok(Self::number(number)),
            [only] if number.is_one() => return Ok(only.clone()),
            [only] => {
                if let Node::Sum(terms) = only.view() {
                    let terms = terms.iter().map(|term| term.scale(&number, limits));
                    return Self::sum(terms.collect::<Result<_, _>>()?, limits);
                }
            }
            _ => {}
        }
        if !number.is_one() {
            factors.insert(0, Self::number(number));
        }
        Self::build(Node::Product(factors), limits)
    }
}
