//! Derivatives.

use crate::{Error, ErrorKind, Expr, Head, Limits, Node};
use alloc::{vec, vec::Vec};

impl Expr {
    /// The derivative with respect to `variable`. Other variables count as constants.
    ///
    /// It holds wherever the expression has a slope. `abs(x)` has none at 0, and its derivative
    /// `x/abs(x)` is undefined there. It can also be undefined where the base of a root or
    /// of a changing power is 0, even if the slope there is 0.
    ///
    /// # Errors
    ///
    /// When `variable` is inside a function without a derivative, such as `floor`, or the result
    /// is larger than `limits` allow.
    pub fn diff(&self, variable: &str, limits: &Limits) -> Result<Self, Error> {
        if !self.contains(variable) {
            return Ok(Self::integer(0));
        }
        match self.view() {
            Node::Number(_) | Node::Constant(_) => Ok(Self::integer(0)),
            Node::Variable(_) => Ok(Self::integer(1)),
            Node::Sum(terms) => {
                let terms = terms.iter().map(|term| term.diff(variable, limits));
                Self::sum(terms.collect::<Result<_, _>>()?, limits)
            }
            Node::Product(factors) => product(factors, variable, limits),
            Node::Power(base, exponent) => power(self, base, exponent, variable, limits),
            Node::Function(head, args) => {
                let [arg] = args.as_slice() else {
                    return Err(ErrorKind::NotDifferentiable(head.name()).into());
                };
                let outer = slope(*head, arg, limits)?;
                Self::product(vec![outer, arg.diff(variable, limits)?], limits)
            }
        }
    }
}

fn product(factors: &[Expr], variable: &str, limits: &Limits) -> Result<Expr, Error> {
    let changing = factors.iter().filter(|f| f.contains(variable)).count();
    // Each of those gives a term with every factor in it.
    if changing.saturating_mul(factors.len()) > limits.nodes {
        return Err(ErrorKind::TooLarge.into());
    }
    let mut terms = Vec::with_capacity(changing);
    for (index, factor) in factors.iter().enumerate() {
        if factor.contains(variable) {
            let mut term = factors.to_vec();
            term[index] = factor.diff(variable, limits)?;
            terms.push(Expr::product(term, limits)?);
        }
    }
    Expr::sum(terms, limits)
}

fn power(
    whole: &Expr,
    base: &Expr,
    exponent: &Expr,
    variable: &str,
    limits: &Limits,
) -> Result<Expr, Error> {
    let ln = |x: &Expr| Expr::function(Head::Ln, vec![x.clone()], limits);
    if !exponent.contains(variable) {
        let lower = Expr::sum(vec![exponent.clone(), Expr::integer(-1)], limits)?;
        let factors = vec![
            exponent.clone(),
            base.power(&lower, limits)?,
            base.diff(variable, limits)?,
        ];
        return Expr::product(factors, limits);
    }
    let first = Expr::product(vec![exponent.diff(variable, limits)?, ln(base)?], limits)?;
    let second = Expr::product(
        vec![
            exponent.clone(),
            base.diff(variable, limits)?,
            base.invert(limits)?,
        ],
        limits,
    )?;
    Expr::product(
        vec![whole.clone(), Expr::sum(vec![first, second], limits)?],
        limits,
    )
}

/// The derivative of a function at `x`, before the chain rule.
fn slope(head: Head, x: &Expr, limits: &Limits) -> Result<Expr, Error> {
    let of = |head: Head| Expr::function(head, vec![x.clone()], limits);
    let one = || Expr::integer(1);
    let half = Expr::number(crate::Rational::ratio(1, 2));
    // `a + sign*u^2`
    let with_square = |a: i64, sign: i64, u: &Expr| {
        let square = u.power(&Expr::integer(2), limits)?;
        let square = Expr::product(vec![Expr::integer(sign), square], limits)?;
        Expr::sum(vec![Expr::integer(a), square], limits)
    };
    let inverse_root = |u: Expr| u.power(&half, limits)?.invert(limits);
    match head {
        Head::Abs => Expr::product(vec![x.clone(), of(Head::Abs)?.invert(limits)?], limits),
        Head::Ln => x.invert(limits),
        Head::Sin => of(Head::Cos),
        Head::Cos => of(Head::Sin)?.negate(limits),
        // Not `1/cos(x)^2`, so that the result reuses `tan(x)`.
        Head::Tan => with_square(1, 1, &of(Head::Tan)?),
        Head::Asin => inverse_root(with_square(1, -1, x)?),
        Head::Acos => inverse_root(with_square(1, -1, x)?)?.negate(limits),
        Head::Atan => with_square(1, 1, x)?.invert(limits),
        Head::Sinh => of(Head::Cosh),
        Head::Cosh => of(Head::Sinh),
        Head::Tanh => with_square(1, -1, &of(Head::Tanh)?),
        Head::Asinh => inverse_root(with_square(1, 1, x)?),
        // Two roots, so that it is undefined below -1 as `acosh` is.
        Head::Acosh => {
            let below = Expr::sum(vec![x.clone(), Expr::integer(-1)], limits)?;
            let above = Expr::sum(vec![x.clone(), one()], limits)?;
            Expr::product(vec![inverse_root(below)?, inverse_root(above)?], limits)
        }
        Head::Atanh => with_square(1, -1, x)?.invert(limits),
        Head::Sign
        | Head::Floor
        | Head::Ceil
        | Head::Mod
        | Head::Gcd
        | Head::Lcm
        | Head::Factorial => Err(ErrorKind::NotDifferentiable(head.name()).into()),
    }
}
