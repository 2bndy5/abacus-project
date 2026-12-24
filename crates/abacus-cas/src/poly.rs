//! Polynomials in one variable with exact coefficients, for cancelling common factors.

use crate::{Error, Expr, Limits, Node, Rational};
use alloc::{vec, vec::Vec};

/// Past this degree, common factors are not looked for.
const MOST_COEFFICIENTS: usize = 101;

/// Coefficients from the constant upwards. The last is not zero, so zero is empty.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Poly(Vec<Rational>);

/// `None` when the degree or a coefficient gets too large to be worth it.
type Outcome<T = Poly> = Option<T>;

impl Poly {
    fn new(mut coefficients: Vec<Rational>) -> Outcome {
        while coefficients.last().is_some_and(Rational::is_zero) {
            coefficients.pop();
        }
        (coefficients.len() <= MOST_COEFFICIENTS).then_some(Self(coefficients))
    }

    fn constant(value: Rational) -> Self {
        Self(if value.is_zero() { vec![] } else { vec![value] })
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn is_constant(&self) -> bool {
        self.0.len() < 2
    }

    fn add(&self, other: &Self, limits: &Limits) -> Outcome {
        let zero = Rational::from(0);
        let count = self.0.len().max(other.0.len());
        let sums = (0..count).map(|i| {
            let (a, b) = (self.0.get(i), other.0.get(i));
            a.unwrap_or(&zero).add(b.unwrap_or(&zero), limits).ok()
        });
        Self::new(sums.collect::<Option<_>>()?)
    }

    pub(crate) fn mul(&self, other: &Self, limits: &Limits) -> Outcome {
        if self.is_zero() || other.is_zero() {
            return Some(Self(vec![]));
        }
        let count = self.0.len() + other.0.len() - 1;
        if count > MOST_COEFFICIENTS {
            return None;
        }
        let mut result = vec![Rational::from(0); count];
        for (i, a) in self.0.iter().enumerate() {
            for (j, b) in other.0.iter().enumerate() {
                result[i + j] = result[i + j].add(&a.mul(b, limits).ok()?, limits).ok()?;
            }
        }
        Self::new(result)
    }

    /// Quotient and remainder. `other` is not zero.
    pub(crate) fn div_rem(&self, other: &Self, limits: &Limits) -> Outcome<(Self, Self)> {
        let lead = other.0.last()?;
        let mut rest = self.0.clone();
        let mut quotient = vec![Rational::from(0); (rest.len() + 1).saturating_sub(other.0.len())];
        for shift in (0..quotient.len()).rev() {
            let factor = rest[shift + other.0.len() - 1].div(lead, limits).ok()?;
            for (i, b) in other.0.iter().enumerate() {
                let taken = factor.mul(b, limits).ok()?;
                rest[shift + i] = rest[shift + i].sub(&taken, limits).ok()?;
            }
            quotient[shift] = factor;
        }
        Some((Self::new(quotient)?, Self::new(rest)?))
    }

    /// The greatest common divisor, with a leading coefficient of 1.
    pub(crate) fn gcd(&self, other: &Self, limits: &Limits) -> Outcome {
        let (mut a, mut b) = (self.clone(), other.clone());
        while !b.is_zero() {
            let rest = a.div_rem(&b, limits)?.1;
            // Keeping the leading coefficient at 1 stops the others from exploding.
            (a, b) = (b, rest.monic(limits)?);
        }
        a.monic(limits)
    }

    fn monic(&self, limits: &Limits) -> Outcome {
        let Some(lead) = self.0.last() else {
            return Some(self.clone());
        };
        let scaled = self.0.iter().map(|c| c.div(lead, limits).ok());
        Some(Self(scaled.collect::<Option<_>>()?))
    }

    pub(crate) fn from_expr(expr: &Expr, variable: &str, limits: &Limits) -> Outcome {
        let one = Self::constant(Rational::from(1));
        match expr.view() {
            Node::Number(value) => Some(Self::constant(value.clone())),
            Node::Variable(name) if name == variable => {
                Some(Self(vec![Rational::from(0), Rational::from(1)]))
            }
            Node::Sum(terms) => terms.iter().try_fold(Self(vec![]), |sum, term| {
                sum.add(&Self::from_expr(term, variable, limits)?, limits)
            }),
            Node::Product(factors) => factors.iter().try_fold(one, |product, factor| {
                product.mul(&Self::from_expr(factor, variable, limits)?, limits)
            }),
            Node::Power(base, exponent) => {
                let power = usize::try_from(exponent.as_number()?.to_i64()?).ok()?;
                if power >= MOST_COEFFICIENTS {
                    return None;
                }
                let base = Self::from_expr(base, variable, limits)?;
                (0..power).try_fold(one, |product, _| product.mul(&base, limits))
            }
            _ => None,
        }
    }

    pub(crate) fn to_expr(&self, variable: &str, limits: &Limits) -> Result<Expr, Error> {
        let x = Expr::variable(variable)?;
        let mut terms = Vec::with_capacity(self.0.len());
        for (power, coefficient) in self.0.iter().enumerate() {
            if !coefficient.is_zero() {
                let power = x.power(&Expr::integer(power as i64), limits)?;
                terms.push(power.scale(coefficient, limits)?);
            }
        }
        Expr::sum(terms, limits)
    }
}

/// A fraction of polynomials in lowest terms.
struct Fraction {
    top: Poly,
    bottom: Poly,
}

impl Fraction {
    fn new(top: Poly, bottom: Poly, limits: &Limits) -> Outcome<Self> {
        if bottom.is_zero() {
            return None;
        }
        let shared = top.gcd(&bottom, limits)?;
        if shared.is_constant() {
            return Some(Self { top, bottom });
        }
        Some(Self {
            top: top.div_rem(&shared, limits)?.0,
            bottom: bottom.div_rem(&shared, limits)?.0,
        })
    }

    fn from_expr(expr: &Expr, variable: &str, limits: &Limits) -> Outcome<Self> {
        let one = || Poly::constant(Rational::from(1));
        match expr.view() {
            Node::Sum(terms) => {
                let zero = Self {
                    top: Poly(vec![]),
                    bottom: one(),
                };
                terms.iter().try_fold(zero, |a, term| {
                    let b = Self::from_expr(term, variable, limits)?;
                    let left = a.top.mul(&b.bottom, limits)?;
                    let right = b.top.mul(&a.bottom, limits)?;
                    let bottom = a.bottom.mul(&b.bottom, limits)?;
                    Self::new(left.add(&right, limits)?, bottom, limits)
                })
            }
            Node::Product(factors) => {
                let start = Self {
                    top: one(),
                    bottom: one(),
                };
                factors.iter().try_fold(start, |a, factor| {
                    let b = Self::from_expr(factor, variable, limits)?;
                    let bottom = a.bottom.mul(&b.bottom, limits)?;
                    Self::new(a.top.mul(&b.top, limits)?, bottom, limits)
                })
            }
            Node::Power(base, exponent) if exponent.as_number()?.is_negative() => {
                let power = base.power(&exponent.negate(limits).ok()?, limits).ok()?;
                let inverse = Self::from_expr(&power, variable, limits)?;
                Self::new(inverse.bottom, inverse.top, limits)
            }
            _ => Some(Self {
                top: Poly::from_expr(expr, variable, limits)?,
                bottom: one(),
            }),
        }
    }
}

/// Combines fractions of polynomials in one variable and cancels what they share. `None` when
/// `expr` is something else.
pub(crate) fn cancel(expr: &Expr, variable: &str, limits: &Limits) -> Option<Expr> {
    let Fraction { top, bottom } = Fraction::from_expr(expr, variable, limits)?;
    let top = top.to_expr(variable, limits).ok()?;
    let bottom = bottom.to_expr(variable, limits).ok()?;
    Expr::product(vec![top, bottom.invert(limits).ok()?], limits).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const L: Limits = Limits::DEFAULT;

    fn poly(coefficients: &[i64]) -> Poly {
        Poly::new(coefficients.iter().map(|c| Rational::from(*c)).collect()).unwrap()
    }

    #[test]
    fn division() {
        let (quotient, rest) = poly(&[-1, 0, 0, 1]).div_rem(&poly(&[-1, 1]), &L).unwrap();
        assert_eq!((quotient, rest), (poly(&[1, 1, 1]), poly(&[])));
        let (quotient, rest) = poly(&[1, 1]).div_rem(&poly(&[0, 0, 1]), &L).unwrap();
        assert_eq!((quotient, rest), (poly(&[]), poly(&[1, 1])));
    }

    #[test]
    fn common_divisors() {
        // (x-1)(x+2) and 3(x-1)(x+5)
        assert_eq!(
            poly(&[-2, 1, 1]).gcd(&poly(&[-15, 12, 3]), &L),
            Some(poly(&[-1, 1]))
        );
        assert_eq!(poly(&[1, 1]).gcd(&poly(&[2, 1]), &L), Some(poly(&[1])));
        assert_eq!(poly(&[]).gcd(&poly(&[2, 2]), &L), Some(poly(&[1, 1])));
    }
}
