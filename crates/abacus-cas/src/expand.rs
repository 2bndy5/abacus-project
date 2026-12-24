//! Multiplying out.

use crate::{Error, ErrorKind, Expr, Limits, Node, Rational};
use alloc::{vec, vec::Vec};

impl Expr {
    /// Multiplies out products and whole powers of sums, everywhere inside.
    ///
    /// # Errors
    ///
    /// When the result is larger than `limits` allow, which is checked before doing the work.
    pub fn expand(&self, limits: &Limits) -> Result<Self, Error> {
        let mut result = self.expand_once(limits)?;
        // Multiplying out can join roots into new sums, as in (sqrt(x+1)+1)^2.
        for _ in 0..4 {
            if !result.has_product_of_sums() {
                break;
            }
            result = result.expand_once(limits)?;
        }
        Ok(result)
    }

    fn expand_once(&self, limits: &Limits) -> Result<Self, Error> {
        let all = |parts: &[Self]| -> Result<Vec<Self>, Error> {
            parts.iter().map(|part| part.expand_once(limits)).collect()
        };
        match self.view() {
            Node::Number(_) | Node::Constant(_) | Node::Variable(_) => Ok(self.clone()),
            Node::Sum(terms) => Self::sum(all(terms)?, limits),
            Node::Function(head, args) => Self::function(*head, all(args)?, limits),
            Node::Power(base, exponent) => {
                let base = base.expand_once(limits)?;
                let exponent = exponent.expand_once(limits)?;
                let whole = exponent.as_number().filter(|n| n.is_integer());
                match (base.view(), whole) {
                    (Node::Sum(terms), Some(n)) if !n.abs().is_one() => {
                        let result = power_of_sum(terms, &n.abs(), limits)?;
                        if n.is_negative() {
                            result.invert(limits)
                        } else {
                            Ok(result)
                        }
                    }
                    _ => base.power(&exponent, limits),
                }
            }
            Node::Product(factors) => {
                let mut single = Vec::new();
                let mut sums = Vec::new();
                for factor in factors {
                    let factor = factor.expand_once(limits)?;
                    match factor.view() {
                        Node::Sum(terms) => sums.push(terms.clone()),
                        _ => single.push(factor),
                    }
                }
                let mut terms = vec![Self::product(single, limits)?];
                for sum in sums {
                    // The size before gathering. Terms can be long as well as many.
                    let left: usize = terms.iter().map(Self::size).sum();
                    let right: usize = sum.iter().map(Self::size).sum();
                    let size = (left.saturating_mul(sum.len()))
                        .saturating_add(right.saturating_mul(terms.len()));
                    if size > limits.nodes.saturating_mul(4) {
                        return Err(ErrorKind::TooLarge.into());
                    }
                    let mut next = Vec::with_capacity(terms.len() * sum.len());
                    for a in &terms {
                        for b in &sum {
                            next.push(Self::product(vec![a.clone(), b.clone()], limits)?);
                        }
                    }
                    let total = Self::sum(next, limits)?;
                    terms = match total.view() {
                        Node::Sum(terms) => terms.clone(),
                        _ => vec![total],
                    };
                }
                Self::sum(terms, limits)
            }
        }
    }

    fn has_product_of_sums(&self) -> bool {
        match self.view() {
            Node::Product(factors) => (factors.iter())
                .any(|f| matches!(f.view(), Node::Sum(_)) || f.has_product_of_sums()),
            Node::Power(base, exponent) => {
                let whole = exponent.as_number().is_some_and(Rational::is_integer);
                (whole && !exponent.is_integer(-1) && matches!(base.view(), Node::Sum(_)))
                    || base.has_product_of_sums()
                    || exponent.has_product_of_sums()
            }
            _ => self.parts().iter().any(Self::has_product_of_sums),
        }
    }
}

/// `(a + b + ...)^n` by the multinomial theorem.
fn power_of_sum(terms: &[Expr], n: &Rational, limits: &Limits) -> Result<Expr, Error> {
    let too_large = || Error::from(ErrorKind::TooLarge);
    let n = n.to_i64().ok_or_else(too_large)?;
    // There are C(n + k - 1, k - 1) terms.
    let mut count = 1u128;
    for i in 1..terms.len() as u128 {
        count = count.saturating_mul(n as u128 + i) / i;
        if count > limits.nodes as u128 {
            return Err(too_large());
        }
    }
    // Each term has up to `n` of the bases in it.
    let size: usize = terms.iter().map(Expr::size).sum();
    let used = terms.len().min(usize::try_from(n).unwrap_or(usize::MAX));
    let size = (count as usize).saturating_mul(size).saturating_mul(used) / terms.len().max(1);
    if size > limits.nodes.saturating_mul(4) {
        return Err(too_large());
    }
    let mut result = Vec::with_capacity(count as usize);
    // Parts of terms still to finish: what is multiplied so far, the power left, the next base.
    let mut waiting = vec![(Expr::integer(1), n, 0)];
    while let Some((so_far, left, index)) = waiting.pop() {
        let Some(base) = terms.get(index) else {
            continue;
        };
        if index + 1 == terms.len() {
            let last = base.power(&Expr::integer(left), limits)?;
            result.push(Expr::product(vec![so_far, last], limits)?);
            continue;
        }
        let mut choose = Rational::from(1);
        for used in 0..=left {
            let factors = vec![
                so_far.clone(),
                Expr::number(choose.clone()),
                base.power(&Expr::integer(used), limits)?,
            ];
            waiting.push((Expr::product(factors, limits)?, left - used, index + 1));
            // C(left, used + 1) from C(left, used).
            choose = (choose.mul(&Rational::from(left - used), limits)?)
                .div(&Rational::from(used + 1), limits)?;
        }
    }
    Expr::sum(result, limits)
}
