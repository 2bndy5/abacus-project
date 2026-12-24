//! Fast evaluation with `f64`, for graphs.

use crate::{Error, ErrorKind, Expr, Head, Limits, Node};
use alloc::{boxed::Box, vec::Vec};
use libm::{fabs, floor, fmod, pow};

/// A function of one variable that can be evaluated quickly many times.
#[derive(Debug, Clone)]
pub struct Compiled(Step);

impl Compiled {
    /// The value at `x`, or NaN where the function is undefined.
    pub fn at(&self, x: f64) -> f64 {
        self.0.at(x)
    }
}

#[derive(Debug, Clone)]
enum Step {
    /// A value, and its sign and logarithm in case it is out of range.
    Constant(f64, (f64, f64)),
    X,
    Sum(Vec<Self>),
    Product(Vec<Self>),
    Reciprocal(Box<Self>),
    SquareRoot(Box<Self>),
    /// A power with an exact exponent, and what a negative base does.
    Fixed(Box<Self>, f64, BelowZero),
    Power(Box<Self>, Box<Self>),
    One(Head, Box<Self>),
    Two(Head, Box<Self>, Box<Self>),
}

/// The result of raising a negative number to a fraction.
#[derive(Debug, Clone, Copy)]
enum BelowZero {
    /// The denominator is odd and the numerator even.
    BecomesPositive,
    /// Both are odd.
    StaysNegative,
    /// The denominator is even.
    IsUndefined,
}

impl Expr {
    /// Prepares fast evaluation as a function of `variable`.
    ///
    /// Parts without the variable are worked out here. One that is past the limits, or has no value,
    /// makes the function undefined where it is needed.
    ///
    /// # Errors
    ///
    /// When there is any other variable.
    pub fn compile(&self, variable: &str, limits: &Limits) -> Result<Compiled, Error> {
        step(self, variable, limits).map(|step| match step {
            Some(step) => Compiled(step),
            None => Compiled(constant(self, limits)),
        })
    }
}

/// Evaluates something without variables precisely, so that huge numbers may cancel.
fn constant(expr: &Expr, limits: &Limits) -> Step {
    let value = expr.approx(limits.decimal_digits.min(17), &[], limits);
    match value {
        Ok(value) => Step::Constant(value.to_f64(), value.sign_and_ln()),
        Err(_) => Step::Constant(f64::NAN, (f64::NAN, f64::NAN)),
    }
}

/// Compiles one part, or returns `None` when it does not contain the variable.
fn step(expr: &Expr, variable: &str, limits: &Limits) -> Result<Option<Step>, Error> {
    let boxed =
        |expr: &Expr, step: Option<Step>| Box::new(step.unwrap_or_else(|| constant(expr, limits)));
    Ok(Some(match expr.view() {
        Node::Number(_) | Node::Constant(_) => return Ok(None),
        Node::Variable(name) if name == variable => Step::X,
        Node::Variable(name) => return Err(ErrorKind::MissingValue(name.clone()).into()),
        Node::Sum(parts) | Node::Product(parts) => {
            let Some(steps) = steps(parts, variable, limits)? else {
                return Ok(None);
            };
            if matches!(expr.view(), Node::Sum(_)) {
                Step::Sum(steps)
            } else {
                Step::Product(steps)
            }
        }
        Node::Power(base, exponent) => {
            let (base_step, power_step) = (
                step(base, variable, limits)?,
                step(exponent, variable, limits)?,
            );
            if base_step.is_none() && power_step.is_none() {
                return Ok(None);
            }
            let base = boxed(base, base_step);
            match exponent.as_number() {
                None => Step::Power(base, boxed(exponent, power_step)),
                Some(power) => match (power.to_f64(), power.denominator().is_even()) {
                    (-1.0, _) => Step::Reciprocal(base),
                    (0.5, _) => Step::SquareRoot(base),
                    (value, true) => Step::Fixed(base, value, BelowZero::IsUndefined),
                    (value, _) if power.is_even() => {
                        Step::Fixed(base, value, BelowZero::BecomesPositive)
                    }
                    (value, _) => Step::Fixed(base, value, BelowZero::StaysNegative),
                },
            }
        }
        Node::Function(head, args) => {
            let Some(steps) = steps(args, variable, limits)? else {
                return Ok(None);
            };
            let mut steps = steps.into_iter().map(Box::new);
            match (steps.next(), steps.next()) {
                (Some(a), None) => Step::One(*head, a),
                (Some(a), Some(b)) => Step::Two(*head, a, b),
                _ => return Ok(None),
            }
        }
    }))
}

/// Compiles parts that belong together, or returns `None` when none contains the variable.
fn steps(parts: &[Expr], variable: &str, limits: &Limits) -> Result<Option<Vec<Step>>, Error> {
    let mut found = Vec::with_capacity(parts.len());
    for part in parts {
        found.push(step(part, variable, limits)?);
    }
    if found.iter().all(Option::is_none) {
        return Ok(None);
    }
    let steps = found.into_iter().zip(parts);
    Ok(Some(
        steps
            .map(|(step, part)| step.unwrap_or_else(|| constant(part, limits)))
            .collect(),
    ))
}

/// Turns 0 into NaN, for divisors.
fn not_zero(value: f64) -> f64 {
    if value == 0.0 { f64::NAN } else { value }
}

impl Step {
    fn at(&self, x: f64) -> f64 {
        match self {
            Self::Constant(value, _) => *value,
            Self::X => x,
            Self::Sum(parts) => parts.iter().map(|part| part.at(x)).sum(),
            Self::Product(parts) => {
                let value: f64 = parts.iter().map(|part| part.at(x)).product();
                if value.is_finite() && value != 0.0 {
                    return value;
                }
                // A factor may be out of range although the product is not, as in 2^5000*x^5000.
                let (sign, ln) = self.sign_and_ln(x);
                sign * libm::exp(ln)
            }
            Self::Reciprocal(base) => 1.0 / not_zero(base.at(x)),
            Self::SquareRoot(base) => libm::sqrt(base.at(x)),
            Self::Fixed(base, exponent, negative) => {
                let base = base.at(x);
                if base == 0.0 && *exponent < 0.0 {
                    return f64::NAN;
                }
                let size = pow(fabs(base), *exponent);
                match negative {
                    _ if base >= 0.0 => size,
                    BelowZero::BecomesPositive => size,
                    BelowZero::StaysNegative => -size,
                    BelowZero::IsUndefined => f64::NAN,
                }
            }
            Self::Power(base, exponent) => {
                let (base, exponent) = (base.at(x), exponent.at(x));
                if base.is_nan() || exponent.is_nan() || (base == 0.0 && exponent <= 0.0) {
                    f64::NAN
                } else if base < 0.0 {
                    pow(base, snap(exponent))
                } else {
                    pow(base, exponent)
                }
            }
            Self::One(head, a) => one(*head, a.at(x)),
            Self::Two(head, a, b) => two(*head, a.at(x), b.at(x)),
        }
    }
}

impl Step {
    /// The sign, and the natural logarithm of the size.
    fn sign_and_ln(&self, x: f64) -> (f64, f64) {
        match self {
            Self::Constant(_, parts) => *parts,
            Self::Product(parts) => parts.iter().fold((1.0, 0.0), |(sign, ln), part| {
                let (other, more) = part.sign_and_ln(x);
                (sign * other, ln + more)
            }),
            Self::Fixed(base, exponent, negative) => {
                let (sign, ln) = base.sign_and_ln(x);
                if ln == f64::NEG_INFINITY && *exponent < 0.0 {
                    return (f64::NAN, f64::NAN);
                }
                let sign = match negative {
                    _ if sign > 0.0 => 1.0,
                    BelowZero::BecomesPositive => 1.0,
                    BelowZero::StaysNegative => -1.0,
                    BelowZero::IsUndefined => f64::NAN,
                };
                (sign, ln * exponent)
            }
            _ => {
                let value = self.at(x);
                (libm::copysign(1.0, value), libm::log(fabs(value)))
            }
        }
    }
}

fn one(head: Head, a: f64) -> f64 {
    match head {
        Head::Abs => fabs(a),
        Head::Sign if a == 0.0 || a.is_nan() => a,
        Head::Sign => libm::copysign(1.0, a),
        Head::Floor => floor(snap(a)),
        Head::Ceil => libm::ceil(snap(a)),
        Head::Factorial => factorial(a),
        Head::Ln => libm::log(not_zero(a)),
        Head::Sin => libm::sin(a),
        Head::Cos => libm::cos(a),
        Head::Tan => libm::tan(a),
        Head::Asin => libm::asin(a),
        Head::Acos => libm::acos(a),
        Head::Atan => libm::atan(a),
        Head::Sinh => libm::sinh(a),
        Head::Cosh => libm::cosh(a),
        Head::Tanh => libm::tanh(a),
        Head::Asinh => libm::asinh(a),
        Head::Acosh => libm::acosh(a),
        Head::Atanh if fabs(a) == 1.0 => f64::NAN,
        Head::Atanh => libm::atanh(a),
        Head::Mod | Head::Gcd | Head::Lcm => f64::NAN,
    }
}

/// Moves to the nearest whole number if rounding error alone could explain the difference.
fn snap(a: f64) -> f64 {
    let nearest = libm::round(a);
    if fabs(a - nearest) <= 1e-12 * fabs(a).max(1.0) {
        nearest
    } else {
        a
    }
}

fn is_whole(a: f64) -> bool {
    a.is_finite() && floor(a) == a
}

fn factorial(a: f64) -> f64 {
    let a = snap(a);
    if !is_whole(a) || a < 0.0 {
        return f64::NAN;
    }
    // 171! is past the largest `f64`.
    if a > 170.0 {
        return f64::INFINITY;
    }
    (2..=a as u32).map(f64::from).product()
}

fn gcd(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (fabs(a), fabs(b));
    while b != 0.0 {
        (a, b) = (b, fmod(a, b));
    }
    a
}

fn two(head: Head, a: f64, b: f64) -> f64 {
    if head == Head::Mod {
        return a - b * floor(snap(a / not_zero(b)));
    }
    let (a, b) = (snap(a), snap(b));
    match head {
        _ if !is_whole(a) || !is_whole(b) => f64::NAN,
        Head::Gcd => gcd(a, b),
        Head::Lcm if a == 0.0 || b == 0.0 => 0.0,
        Head::Lcm => fabs(a / gcd(a, b) * b),
        _ => f64::NAN,
    }
}
