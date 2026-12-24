//! Raising to a power.

use super::{Expr, Head, Node};
use crate::{Error, ErrorKind, Limits, Rational, Undefined};
use alloc::{vec, vec::Vec};

impl Expr {
    /// Raises this to a power.
    ///
    /// # Errors
    ///
    /// When the result has no real value or is larger than `limits` allow.
    pub fn power(&self, exponent: &Self, limits: &Limits) -> Result<Self, Error> {
        if let Some(value) = exponent.as_number() {
            return self.power_number(exponent, value, limits);
        }
        if self.is_integer(1) || (self.is_integer(0) && exponent.is_positive_base()) {
            return Ok(self.clone());
        }
        // Something always positive can take any exponent inside: (2^x)^y is 2^(x*y).
        if let Node::Power(base, inner) = self.view()
            && base.is_positive_base()
        {
            let exponent = Self::product(vec![inner.clone(), exponent.clone()], limits)?;
            return base.power(&exponent, limits);
        }
        if let Some((argument, power)) = self.undo_logarithm(exponent, limits)? {
            return argument.power(&power, limits);
        }
        Self::build(Node::Power(self.clone(), exponent.clone()), limits)
    }

    /// If `self^exponent` is `b^(k*ln(u)/ln(b))` for a number `k`, returns `u` and `k`.
    fn undo_logarithm(
        &self,
        exponent: &Self,
        limits: &Limits,
    ) -> Result<Option<(Self, Self)>, Error> {
        if !self.is_positive_base() {
            return Ok(None);
        }
        let ln_base = Self::function(Head::Ln, vec![self.clone()], limits)?;
        let per_base = Self::product(vec![exponent.clone(), ln_base], limits)?;
        let (count, rest) = per_base.split_coefficient();
        Ok(match rest.view() {
            Node::Function(Head::Ln, args) => {
                args.first().map(|u| (u.clone(), Self::number(count)))
            }
            _ => None,
        })
    }

    fn power_number(
        &self,
        exponent: &Self,
        value: &Rational,
        limits: &Limits,
    ) -> Result<Self, Error> {
        if value.is_one() {
            return Ok(self.clone());
        }
        if value.is_zero() {
            return if self.is_integer(0) {
                Err(Undefined::ZeroToZero.into())
            } else {
                Ok(Self::integer(1))
            };
        }
        match self.view() {
            Node::Number(base) => {
                let result = match base.pow(value, limits) {
                    Ok(Some(result)) => Ok(Self::number(result)),
                    Ok(None) => number_root(base, value, limits),
                    Err(error) => Err(error),
                };
                // Compound interest such as `(7301/7300)^3650` has too many digits to write out,
                // but an ordinary value, so it stays as it is.
                return match result {
                    Err(error)
                        if *error.kind() == ErrorKind::TooLarge
                            && base.power_is_moderate(value, limits) =>
                    {
                        Self::build(Node::Power(self.clone(), exponent.clone()), limits)
                    }
                    result => result,
                };
            }
            // An odd root keeps the sign, so it applies to each factor.
            Node::Product(factors) if !value.denominator().is_even() => {
                let factors = factors.iter().map(|f| f.power(exponent, limits));
                return Self::product(factors.collect::<Result<_, _>>()?, limits);
            }
            Node::Product(factors) => {
                // `sqrt(x^2*y)` cannot become `abs(x)*sqrt(y)`: at x = 0 and y = -1 the first is 0
                // and the second is undefined. Only what is always positive may leave.
                let mut outside = Vec::new();
                let mut inside = Vec::new();
                for factor in factors {
                    match factor.as_number() {
                        Some(number) if number.is_negative() => {
                            outside.push(Self::number(number.neg()));
                            inside.push(Self::integer(-1));
                        }
                        _ if factor.is_positive_base() => outside.push(factor.clone()),
                        _ => inside.push(factor.clone()),
                    }
                }
                let moved = outside.iter().any(|factor| !factor.is_integer(1));
                if moved {
                    let mut powers = Vec::with_capacity(outside.len() + 1);
                    for factor in outside {
                        powers.push(factor.power(exponent, limits)?);
                    }
                    powers.push(Self::product(inside, limits)?.power(exponent, limits)?);
                    return Self::product(powers, limits);
                }
            }
            Node::Sum(_) if self.leads_negative() && !value.denominator().is_even() => {
                let result = self.negate(limits)?.power(exponent, limits)?;
                return if value.is_even() {
                    Ok(result)
                } else {
                    result.negate(limits)
                };
            }
            Node::Function(Head::Abs, args) if value.is_even() => {
                if let [inner] = args.as_slice() {
                    return inner.power(exponent, limits);
                }
            }
            // The root of a whole number is already split into its factors.
            Node::Power(base, inner)
                if let (Some(number), Some(first)) = (base.as_number(), inner.as_number())
                    && number.is_integer()
                    && !number.is_negative() =>
            {
                let roots = vec![(number.clone(), first.mul(value, limits)?)];
                let (outside, inside) = Rational::combine_roots(roots, limits)?;
                return assemble_roots(outside, inside, limits);
            }
            Node::Power(base, inner) if value.is_integer() || base.is_positive_base() => {
                let exponent = Self::product(vec![inner.clone(), exponent.clone()], limits)?;
                return base.power(&exponent, limits);
            }
            Node::Power(base, inner) => {
                if let Some(first) = inner.as_number() {
                    let exponent = Self::number(first.mul(value, limits)?);
                    // An even power loses the sign, and an even root needs it: sqrt(x^2) is abs(x).
                    return if first.is_even() && value.denominator().is_even() {
                        let size = Self::function(Head::Abs, vec![base.clone()], limits)?;
                        size.power(&exponent, limits)
                    } else {
                        base.power(&exponent, limits)
                    };
                }
            }
            _ => {}
        }
        Self::build(Node::Power(self.clone(), exponent.clone()), limits)
    }
}

/// A number to a fractional power.
fn number_root(base: &Rational, exponent: &Rational, limits: &Limits) -> Result<Expr, Error> {
    if base.is_zero() {
        return if exponent.is_negative() {
            Err(Undefined::DivisionByZero.into())
        } else {
            Ok(Expr::integer(0))
        };
    }
    if base.is_negative() && exponent.denominator().is_even() {
        return Err(Undefined::EvenRootOfNegative.into());
    }
    let size = base.abs();
    let roots = [
        (size.numerator(), exponent.clone()),
        (size.denominator(), exponent.neg()),
    ];
    let (mut outside, inside) = Rational::split_roots(&roots, limits)?;
    if base.is_negative() && !exponent.is_even() {
        outside = outside.neg();
    }
    assemble_roots(outside, inside, limits)
}

/// Joins what came out of a root to what stayed inside.
fn assemble_roots(
    outside: Rational,
    inside: Vec<(Rational, Rational)>,
    limits: &Limits,
) -> Result<Expr, Error> {
    let mut factors = Vec::with_capacity(inside.len());
    for (base, exponent) in inside {
        let node = Node::Power(Expr::number(base), Expr::number(exponent));
        factors.push(Expr::build(node, limits)?);
    }
    factors.sort();
    Expr::assemble(outside, factors, limits)
}
