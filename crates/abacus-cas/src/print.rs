//! Writing an expression on one line, so that reading it back gives the same expression.

use crate::{Expr, Head, Node, Rational};
use alloc::{format, string::String, string::ToString, vec::Vec};
use core::{cmp::Ordering, fmt};

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.view() {
            Node::Number(value) => value.fmt(f),
            Node::Constant(constant) => f.write_str(constant.name()),
            Node::Variable(name) => f.write_str(name),
            Node::Sum(terms) => sum(terms, f),
            Node::Product(factors) => product(factors, f),
            Node::Power(_, exponent) if negative_number(exponent).is_some() => {
                product(core::slice::from_ref(self), f)
            }
            Node::Power(base, exponent) => power(base, exponent, f),
            Node::Function(head, args) => function(*head, args, f),
        }
    }
}

fn function(head: Head, args: &[Expr], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match (head, args) {
        (Head::Factorial, [arg]) if is_atom(arg) => write!(f, "{arg}!"),
        (Head::Factorial, [arg]) => write!(f, "({arg})!"),
        _ => {
            write!(f, "{}(", head.name())?;
            for (index, arg) in args.iter().enumerate() {
                let comma = if index == 0 { "" } else { ", " };
                write!(f, "{comma}{arg}")?;
            }
            f.write_str(")")
        }
    }
}

fn negative_number(expr: &Expr) -> Option<Rational> {
    (expr.as_number())
        .filter(|n| n.is_negative())
        .map(Rational::neg)
}

/// The power of all variables together, used to put the highest powers first.
fn degree(expr: &Expr) -> f64 {
    match expr.view() {
        Node::Variable(_) => 1.0,
        Node::Product(factors) => factors.iter().map(degree).sum(),
        Node::Power(base, exponent) => {
            let exponent = exponent.as_number().map_or(0.0, Rational::to_f64);
            degree(base) * exponent
        }
        Node::Sum(terms) => terms.iter().map(degree).fold(0.0, f64::max),
        _ => 0.0,
    }
}

/// Factors as bases and exponents, in the order of their bases.
fn powers(expr: &Expr) -> Vec<(&Expr, Option<&Expr>)> {
    let factors = match expr.view() {
        Node::Product(factors) => factors.as_slice(),
        _ => core::slice::from_ref(expr),
    };
    let mut powers: Vec<_> = (factors.iter())
        .map(|factor| match factor.view() {
            Node::Power(base, exponent) => (base, Some(exponent)),
            _ => (factor, None),
        })
        .collect();
    powers.sort();
    powers
}

/// Orders terms of the same degree as in `x^2 + x*y + y^2`.
fn by_powers(a: &Expr, b: &Expr) -> Ordering {
    let one = Expr::integer(1);
    let (a, b) = (powers(a), powers(b));
    for ((a, m), (b, n)) in a.iter().zip(&b) {
        let order = a
            .cmp(b)
            .then_with(|| n.unwrap_or(&one).cmp(m.unwrap_or(&one)));
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

fn sum(terms: &[Expr], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut terms: Vec<_> = (terms.iter())
        .map(|term| {
            let (coefficient, rest) = term.split_coefficient();
            (degree(term), rest, coefficient, term)
        })
        .collect();
    terms.sort_by(|a, b| {
        // The number has no variables, but still belongs after everything else of degree 0.
        let numbers = a.3.as_number().is_some().cmp(&b.3.as_number().is_some());
        (b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal))
            .then(numbers)
            .then_with(|| by_powers(&a.1, &b.1))
    });
    for (index, (_, _, _, term)) in terms.iter().enumerate() {
        let text = term.to_string();
        match (index, text.strip_prefix('-')) {
            (0, _) => f.write_str(&text)?,
            (_, Some(positive)) => write!(f, " - {positive}")?,
            (_, None) => write!(f, " + {text}")?,
        }
    }
    Ok(())
}

/// Joins factors with `*`, leaving it out after a number where that reads back correctly.
fn join(number: &Rational, factors: &[String]) -> String {
    let joined = factors.join("*");
    if factors.is_empty() {
        return number.to_string();
    }
    if number.is_one() {
        return joined;
    }
    // `2e3` would read back as 2000.
    let touches =
        joined.starts_with(|c: char| c == '(' || (c.is_ascii_alphabetic() && !"eE".contains(c)));
    format!("{number}{}{joined}", if touches { "" } else { "*" })
}

fn product(factors: &[Expr], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut number = Rational::from(1);
    let (mut above, mut below) = (Vec::new(), Vec::new());
    // By base, so that `x^2*y` keeps its variables in order.
    let mut factors: Vec<&Expr> = factors.iter().collect();
    factors.sort_by_key(|factor| match factor.view() {
        Node::Power(base, _) => base,
        _ => *factor,
    });
    for factor in &factors {
        match factor.view() {
            Node::Number(value) => number = value.clone(),
            Node::Power(base, exponent) => match negative_number(exponent) {
                Some(positive) if positive.is_one() => below.push(as_factor(base)),
                Some(positive) => {
                    below.push(Wrapped(base, &Expr::number(positive)).to_string());
                }
                None => above.push(factor.to_string()),
            },
            _ => above.push(as_factor(factor)),
        }
    }
    if number.is_negative() {
        f.write_str("-")?;
        number = number.neg();
    }
    f.write_str(&join(&number.numerator(), &above))?;
    let divisor = number.denominator();
    // `x/(2(y + 1))` would read back with the 2 multiplied into the sum.
    let lone_sum = (factors.iter()).any(|factor| match factor.view() {
        Node::Power(base, exponent) => {
            exponent.is_integer(-1) && matches!(base.view(), Node::Sum(_))
        }
        _ => false,
    });
    match (below.len(), divisor.is_one()) {
        (1, false) if lone_sum => write!(f, "/{divisor}/{}", below[0]),
        (0, true) => Ok(()),
        (0, false) => write!(f, "/{divisor}"),
        (1, true) => write!(f, "/{}", below[0]),
        _ => write!(f, "/({})", join(&divisor, &below)),
    }
}

/// A power whose parts are borrowed separately.
struct Wrapped<'a>(&'a Expr, &'a Expr);

impl fmt::Display for Wrapped<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        power(self.0, self.1, f)
    }
}

/// How something is written inside a product.
fn as_factor(expr: &Expr) -> String {
    match expr.view() {
        Node::Sum(_) | Node::Product(_) => format!("({expr})"),
        _ => expr.to_string(),
    }
}

fn is_root(exponent: &Expr) -> bool {
    exponent
        .as_number()
        .is_some_and(|n| *n == Rational::ratio(1, 2))
}

fn power(base: &Expr, exponent: &Expr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if is_root(exponent) {
        return write!(f, "sqrt({base})");
    }
    if is_atom(base) {
        write!(f, "{base}^")?;
    } else {
        write!(f, "({base})^")?;
    }
    if is_atom(exponent) {
        write!(f, "{exponent}")
    } else {
        write!(f, "({exponent})")
    }
}

/// Whether something can be raised to a power without parentheses.
fn is_atom(expr: &Expr) -> bool {
    match expr.view() {
        Node::Number(value) => value.is_integer() && !value.is_negative(),
        Node::Constant(_) | Node::Variable(_) | Node::Function(..) => true,
        Node::Power(_, exponent) => is_root(exponent),
        Node::Sum(_) | Node::Product(_) => false,
    }
}
