//! Looking for a smaller form.

use crate::{Error, Expr, Head, Limits, Node, poly};
use alloc::{string::String, vec, vec::Vec};

/// How often a form that got smaller is tried again.
const ROUNDS: usize = 4;

impl Expr {
    /// Looks for an equal expression with fewer parts, and returns the smallest it finds.
    ///
    /// It uses `sin(u)^2 + cos(u)^2 = 1`, puts fractions over a common denominator, cancels
    /// common factors of polynomials in one variable, and multiplies out. The result is not
    /// always the simplest possible form. Work is bounded by `limits`.
    pub fn simplify(&self, limits: &Limits) -> Self {
        let mut fuel = limits.nodes.saturating_mul(10);
        let result = simplify(self, limits, &mut fuel);
        if result.size() < self.size() {
            result
        } else {
            self.clone()
        }
    }
}

/// `fuel` counts the parts that may still be handled.
fn simplify(expr: &Expr, limits: &Limits, fuel: &mut usize) -> Expr {
    let mut best = inside(expr, limits, fuel).unwrap_or_else(|_| expr.clone());
    for _ in 0..ROUNDS {
        let size = best.size();
        for strategy in [pythagoras, common_denominator, cancel, multiply_out] {
            if size < 3 || *fuel < size {
                return best;
            }
            let limits = Limits {
                nodes: limits.nodes.min(50 * size + 1_000).min(*fuel),
                ..limits.clone()
            };
            let found = strategy(&best, &limits);
            let used = found.as_ref().map_or(limits.nodes / 4, |found| {
                found.as_ref().map_or(0, Expr::size)
            });
            *fuel = fuel.saturating_sub(size + used);
            if let Ok(Some(found)) = found
                && found.size() < best.size()
            {
                best = found;
            }
        }
        if best.size() == size {
            break;
        }
    }
    best
}

/// Simplifies the parts first.
fn inside(expr: &Expr, limits: &Limits, fuel: &mut usize) -> Result<Expr, Error> {
    let mut all = |parts: &[Expr]| -> Vec<Expr> {
        parts
            .iter()
            .map(|part| simplify(part, limits, fuel))
            .collect()
    };
    match expr.view() {
        Node::Number(_) | Node::Constant(_) | Node::Variable(_) => Ok(expr.clone()),
        Node::Sum(terms) => Expr::sum(all(terms), limits),
        Node::Product(factors) => Expr::product(all(factors), limits),
        Node::Function(head, args) => Expr::function(*head, all(args), limits),
        Node::Power(base, exponent) => {
            let parts = all(&[base.clone(), exponent.clone()]);
            match parts.as_slice() {
                [base, exponent] => base.power(exponent, limits),
                _ => Ok(expr.clone()),
            }
        }
    }
}

type Found = Result<Option<Expr>, Error>;

/// Writes every even power of a sine with the cosine, and the other way around.
fn pythagoras(expr: &Expr, limits: &Limits) -> Found {
    let mut angles = Vec::new();
    squared_angles(expr, &mut angles);
    let mut best = expr.clone();
    for angle in angles.into_iter().take(8) {
        for (from, to) in [(Head::Sin, Head::Cos), (Head::Cos, Head::Sin)] {
            let replaced = replace_square(&best, from, to, &angle, limits)?;
            for candidate in [Ok(replaced.clone()), replaced.expand(limits)]
                .into_iter()
                .flatten()
            {
                if candidate.size() < best.size() {
                    best = candidate;
                }
            }
        }
    }
    Ok(Some(best))
}

/// If `expr` is an even positive power of a sine or cosine, that function, its angle, and half
/// the power.
fn even_power(expr: &Expr) -> Option<(Head, &Expr, i64)> {
    if let Node::Power(base, exponent) = expr.view()
        && let Node::Function(head @ (Head::Sin | Head::Cos), args) = base.view()
        && let Some(power) = exponent.as_number()?.to_i64()
        && power > 0
        && power % 2 == 0
    {
        return Some((*head, args.first()?, power / 2));
    }
    None
}

fn squared_angles(expr: &Expr, found: &mut Vec<Expr>) {
    if let Some((_, angle, _)) = even_power(expr)
        && !found.contains(angle)
    {
        found.push(angle.clone());
    }
    match expr.view() {
        Node::Sum(parts) | Node::Product(parts) => {
            parts.iter().for_each(|part| squared_angles(part, found));
        }
        Node::Power(base, _) => squared_angles(base, found),
        _ => {}
    }
}

fn replace_square(
    expr: &Expr,
    from: Head,
    to: Head,
    angle: &Expr,
    limits: &Limits,
) -> Result<Expr, Error> {
    let all = |parts: &[Expr]| -> Result<Vec<Expr>, Error> {
        (parts.iter())
            .map(|part| replace_square(part, from, to, angle, limits))
            .collect()
    };
    match (even_power(expr), expr.view()) {
        (Some((head, found, half)), _) if head == from && found == angle => {
            let other = Expr::function(to, vec![angle.clone()], limits)?;
            let square = other.power(&Expr::integer(2), limits)?;
            let rest = Expr::sum(vec![Expr::integer(1), square.negate(limits)?], limits)?;
            rest.power(&Expr::integer(half), limits)
        }
        (_, Node::Sum(terms)) => Expr::sum(all(terms)?, limits),
        (_, Node::Product(factors)) => Expr::product(all(factors)?, limits),
        (_, Node::Power(base, exponent)) => {
            replace_square(base, from, to, angle, limits)?.power(exponent, limits)
        }
        _ => Ok(expr.clone()),
    }
}

/// Adds fractions: `a/(a+b) + b/(a+b)` is `(a+b)/(a+b)`.
fn common_denominator(expr: &Expr, limits: &Limits) -> Found {
    let Node::Sum(terms) = expr.view() else {
        return Ok(None);
    };
    // Each base that is divided by, with its highest power.
    let mut below: Vec<(Expr, Expr)> = Vec::new();
    for term in terms {
        let factors = match term.view() {
            Node::Product(factors) => factors.as_slice(),
            _ => core::slice::from_ref(term),
        };
        for factor in factors {
            if let Node::Power(base, exponent) = factor.view()
                && base.as_number().is_none()
                && exponent
                    .as_number()
                    .is_some_and(crate::Rational::is_negative)
            {
                let power = exponent.negate(limits)?;
                match below.iter_mut().find(|(other, _)| other == base) {
                    Some((_, highest)) if highest.as_number() < power.as_number() => {
                        *highest = power;
                    }
                    Some(_) => {}
                    None => below.push((base.clone(), power)),
                }
            }
        }
    }
    if below.is_empty() || below.len().saturating_mul(expr.size()) > limits.nodes {
        return Ok(None);
    }
    let mut factors = Vec::with_capacity(below.len());
    for (base, power) in below {
        factors.push(base.power(&power, limits)?);
    }
    let mut above = Vec::with_capacity(terms.len());
    for term in terms {
        let mut parts = factors.clone();
        parts.push(term.clone());
        above.push(Expr::product(parts, limits)?);
    }
    let mut result = vec![Expr::sum(above, limits)?.expand(limits)?];
    for factor in &factors {
        result.push(factor.invert(limits)?);
    }
    Expr::product(result, limits).map(Some)
}

/// Cancels common factors of polynomials when there is exactly one variable.
fn cancel(expr: &Expr, limits: &Limits) -> Found {
    let mut variable = None;
    if !divides(expr) || !one_variable(expr, &mut variable) {
        return Ok(None);
    }
    Ok(variable.and_then(|variable| poly::cancel(expr, &variable, limits)))
}

/// Whether there is any division by something with a variable.
fn divides(expr: &Expr) -> bool {
    match expr.view() {
        Node::Sum(parts) | Node::Product(parts) => parts.iter().any(divides),
        Node::Power(_, exponent) => exponent
            .as_number()
            .is_some_and(crate::Rational::is_negative),
        _ => false,
    }
}

fn one_variable(expr: &Expr, found: &mut Option<String>) -> bool {
    match expr.view() {
        Node::Number(_) => true,
        Node::Variable(name) => found.get_or_insert_with(|| name.clone()) == name,
        Node::Sum(parts) | Node::Product(parts) => {
            parts.iter().all(|part| one_variable(part, found))
        }
        Node::Power(base, exponent) => {
            exponent
                .as_number()
                .is_some_and(crate::Rational::is_integer)
                && one_variable(base, found)
        }
        Node::Constant(_) | Node::Function(..) => false,
    }
}

fn multiply_out(expr: &Expr, limits: &Limits) -> Found {
    expr.expand(limits).map(Some)
}
