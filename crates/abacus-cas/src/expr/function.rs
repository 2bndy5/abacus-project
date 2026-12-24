//! Named functions.

use super::{Expr, Node};
use crate::{Constant, Error, ErrorKind, Limits, Rational, Undefined};
use alloc::{vec, vec::Vec};

/// The functions that remain after tidying. Others are rewritten: `sqrt` as a power and `sec`
/// as `1/cos`, for example.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
#[allow(missing_docs, reason = "each is named after its function")]
pub enum Head {
    Abs,
    Sign,
    Floor,
    Ceil,
    Mod,
    Gcd,
    Lcm,
    Factorial,
    Ln,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Sinh,
    Cosh,
    Tanh,
    Asinh,
    Acosh,
    Atanh,
}

impl Head {
    /// How the function is written.
    pub fn name(self) -> &'static str {
        match self {
            Self::Abs => "abs",
            Self::Sign => "sign",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Mod => "mod",
            Self::Gcd => "gcd",
            Self::Lcm => "lcm",
            Self::Factorial => "!",
            Self::Ln => "ln",
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Asin => "asin",
            Self::Acos => "acos",
            Self::Atan => "atan",
            Self::Sinh => "sinh",
            Self::Cosh => "cosh",
            Self::Tanh => "tanh",
            Self::Asinh => "asinh",
            Self::Acosh => "acosh",
            Self::Atanh => "atanh",
        }
    }

    /// Whether `f(-x) = -f(x)`.
    fn is_odd(self) -> bool {
        use Head::*;
        matches!(
            self,
            Sign | Sin | Tan | Asin | Atan | Sinh | Tanh | Asinh | Atanh
        )
    }

    /// Whether `f(-x) = f(x)`.
    fn is_even(self) -> bool {
        matches!(self, Self::Abs | Self::Cos | Self::Cosh)
    }
}

impl Expr {
    /// Applies a function. Angles are in radians.
    ///
    /// # Errors
    ///
    /// When the number of arguments is wrong, the result has no real value, or it is larger than
    /// `limits` allow.
    pub fn function(head: Head, args: Vec<Self>, limits: &Limits) -> Result<Self, Error> {
        match (head, args.as_slice()) {
            (Head::Mod | Head::Gcd | Head::Lcm, [a, b]) => two_arguments(head, a, b, limits),
            (Head::Mod | Head::Gcd | Head::Lcm, _) => Err(wrong_count(head, "2", args.len())),
            (_, [x]) => one_argument(head, x, limits),
            _ => Err(wrong_count(head, "1", args.len())),
        }
    }

    /// Whether the first part that is not a plain number has a minus sign. Exactly one of `x` and
    /// `-x` does, unless `x` is 0.
    pub(super) fn leads_negative(&self) -> bool {
        match self.view() {
            Node::Number(value) => value.is_negative(),
            Node::Sum(terms) => (terms.iter())
                .find(|term| term.as_number().is_none())
                .is_some_and(Self::leads_negative),
            Node::Product(factors) => (factors.first())
                .and_then(Self::as_number)
                .is_some_and(Rational::is_negative),
            _ => false,
        }
    }

    /// Whether this is above zero for every value of its variables, judging by its shape alone.
    pub(super) fn is_positive_base(&self) -> bool {
        match self.view() {
            Node::Number(value) => !value.is_negative() && !value.is_zero(),
            Node::Constant(_) => true,
            Node::Power(base, _) => base.is_positive_base(),
            _ => false,
        }
    }
}

fn wrong_count(head: Head, expected: &'static str, found: usize) -> Error {
    ErrorKind::WrongArgumentCount {
        function: head.name(),
        expected,
        found,
    }
    .into()
}

fn two_arguments(head: Head, a: &Expr, b: &Expr, limits: &Limits) -> Result<Expr, Error> {
    if let (Some(a), Some(b)) = (a.as_number(), b.as_number()) {
        return Ok(Expr::number(match head {
            Head::Gcd => a.gcd(b, limits)?,
            Head::Lcm => a.lcm(b, limits)?,
            _ => a.modulo(b, limits)?,
        }));
    }
    let mut args = vec![a.clone(), b.clone()];
    if head == Head::Mod {
        if b.is_integer(0) {
            return Err(Undefined::DivisionByZero.into());
        }
    } else {
        if (args.iter().filter_map(Expr::as_number)).any(|n| !n.is_integer()) {
            return Err(Undefined::NeedsInteger(head.name()).into());
        }
        args.sort();
    }
    Expr::build(Node::Function(head, args), limits)
}

fn one_argument(head: Head, x: &Expr, limits: &Limits) -> Result<Expr, Error> {
    if x.leads_negative() {
        if head.is_odd() {
            return one_argument(head, &x.negate(limits)?, limits)?.negate(limits);
        }
        if head.is_even() {
            return one_argument(head, &x.negate(limits)?, limits);
        }
    }
    if let Some(value) = x.as_number()
        && let Some(result) = at_number(head, value, limits)?
    {
        return Ok(result);
    }
    let exact = match head {
        Head::Abs => absolute(x, limits)?,
        Head::Sign if x.is_positive_base() => Some(Expr::integer(1)),
        Head::Ln => logarithm(x, limits)?,
        Head::Sin | Head::Cos | Head::Tan => match multiple_of_pi(x) {
            Some(turns) => trigonometric(head, &turns, limits)?,
            None => None,
        },
        Head::Asin => match inverse_sine(x, limits)? {
            Some(turns) => Some(times_pi(turns, limits)?),
            None => None,
        },
        Head::Acos => match inverse_sine(x, limits)? {
            Some(turns) => Some(times_pi(
                Rational::ratio(1, 2).sub(&turns, limits)?,
                limits,
            )?),
            None => None,
        },
        Head::Atan => {
            let mut found = None;
            for turns in [(0, 1), (1, 6), (1, 4), (1, 3)] {
                let turns = Rational::ratio(turns.0, turns.1);
                if trigonometric(Head::Tan, &turns, limits)?.as_ref() == Some(x) {
                    found = Some(times_pi(turns, limits)?);
                    break;
                }
            }
            found
        }
        _ => None,
    };
    match exact {
        Some(result) => Ok(result),
        None => Expr::build(Node::Function(head, vec![x.clone()]), limits),
    }
}

/// Evaluates at an exact number, checking the domain. `None` leaves the function in place.
fn at_number(head: Head, x: &Rational, limits: &Limits) -> Result<Option<Expr>, Error> {
    let one = Rational::from(1);
    let outside = || Err(Undefined::OutOfDomain(head.name()).into());
    let value = match head {
        Head::Abs => x.abs(),
        Head::Sign => Rational::from(i64::from(!x.is_zero())),
        Head::Floor => x.floor(),
        Head::Ceil => x.ceil(),
        Head::Factorial => x.factorial(limits)?,
        Head::Sinh | Head::Tanh | Head::Asinh | Head::Atanh if x.is_zero() => x.clone(),
        Head::Cosh if x.is_zero() => one,
        Head::Acosh if x.is_one() => Rational::from(0),
        Head::Asin | Head::Acos if x.abs() > one => return outside(),
        Head::Acosh if *x < one => return outside(),
        Head::Atanh if x.abs() >= one => return outside(),
        _ => return Ok(None),
    };
    Ok(Some(Expr::number(value)))
}

fn absolute(x: &Expr, limits: &Limits) -> Result<Option<Expr>, Error> {
    if x.is_positive_base() {
        return Ok(Some(x.clone()));
    }
    Ok(match x.view() {
        Node::Function(Head::Abs, _) => Some(x.clone()),
        Node::Product(factors) => {
            let factors = factors.iter().map(|f| one_argument(Head::Abs, f, limits));
            Some(Expr::product(factors.collect::<Result<_, _>>()?, limits)?)
        }
        Node::Power(base, exponent) if exponent.as_number().is_some() => {
            Some(one_argument(Head::Abs, base, limits)?.power(exponent, limits)?)
        }
        _ => None,
    })
}

fn logarithm(x: &Expr, limits: &Limits) -> Result<Option<Expr>, Error> {
    let ln = |x: &Expr| one_argument(Head::Ln, x, limits);
    Ok(match x.view() {
        Node::Constant(Constant::E) => Some(Expr::integer(1)),
        Node::Power(base, exponent) if base.is_positive_base() => {
            Some(Expr::product(vec![exponent.clone(), ln(base)?], limits)?)
        }
        Node::Number(value) => {
            let one = Rational::from(1);
            if value.is_negative() || value.is_zero() {
                return Err(Undefined::LogOfNonPositive.into());
            } else if value.is_one() {
                Some(Expr::integer(0))
            } else if *value < one {
                let inverse = Expr::number(one.div(value, limits)?);
                Some(ln(&inverse)?.negate(limits)?)
            } else {
                match value.perfect_power() {
                    (_, 1) => None,
                    (base, power) => {
                        let count = Rational::from(i64::from(power));
                        Some(ln(&Expr::number(base))?.scale(&count, limits)?)
                    }
                }
            }
        }
        _ => None,
    })
}

/// If `x` is a number times pi, that number.
fn multiple_of_pi(x: &Expr) -> Option<Rational> {
    let (number, rest) = x.split_coefficient();
    match rest.view() {
        Node::Constant(Constant::Pi) => Some(number),
        Node::Number(value) if value.is_zero() => Some(value.clone()),
        _ => None,
    }
}

fn times_pi(number: Rational, limits: &Limits) -> Result<Expr, Error> {
    Expr::constant(Constant::Pi).scale(&number, limits)
}

type Fraction = (i64, u32);

/// Exact sines from 0 to pi/2, as the angle divided by pi, the number in front, and the number
/// under the root.
const SINES: [(Fraction, Fraction, i64); 5] = [
    ((0, 1), (0, 1), 1),
    ((1, 6), (1, 2), 1),
    ((1, 4), (1, 2), 2),
    ((1, 3), (1, 2), 3),
    ((1, 2), (1, 1), 1),
];

fn table_value(front: Fraction, root: i64, limits: &Limits) -> Result<Expr, Error> {
    let half = Expr::number(Rational::ratio(1, 2));
    let root = Expr::integer(root).power(&half, limits)?;
    root.scale(&Rational::ratio(front.0, front.1), limits)
}

fn sine(turns: &Rational, limits: &Limits) -> Result<Option<Expr>, Error> {
    let one = Rational::from(1);
    let mut angle = turns.modulo(&Rational::from(2), limits)?;
    let negative = angle >= one;
    if negative {
        angle = angle.sub(&one, limits)?;
    }
    if angle > Rational::ratio(1, 2) {
        angle = one.sub(&angle, limits)?;
    }
    for (at, front, root) in SINES {
        if angle == Rational::ratio(at.0, at.1) {
            let value = table_value(front, root, limits)?;
            return Ok(Some(if negative {
                value.negate(limits)?
            } else {
                value
            }));
        }
    }
    Ok(None)
}

fn trigonometric(head: Head, turns: &Rational, limits: &Limits) -> Result<Option<Expr>, Error> {
    let cosine = |turns: &Rational| sine(&turns.add(&Rational::ratio(1, 2), limits)?, limits);
    match head {
        Head::Sin => sine(turns, limits),
        Head::Cos => cosine(turns),
        _ => match (sine(turns, limits)?, cosine(turns)?) {
            (_, Some(cos)) if cos.is_integer(0) => {
                Err(Undefined::OutOfDomain(Head::Tan.name()).into())
            }
            (Some(sin), Some(cos)) => {
                Expr::product(vec![sin, cos.invert(limits)?], limits).map(Some)
            }
            _ => Ok(None),
        },
    }
}

/// `asin(x) / pi`, when it is one of the exact angles.
fn inverse_sine(x: &Expr, limits: &Limits) -> Result<Option<Rational>, Error> {
    let negative = x.leads_negative();
    let size = if negative {
        x.negate(limits)?
    } else {
        x.clone()
    };
    for (at, front, root) in SINES {
        if table_value(front, root, limits)? == size {
            let angle = Rational::ratio(at.0, at.1);
            return Ok(Some(if negative { angle.neg() } else { angle }));
        }
    }
    Ok(None)
}
