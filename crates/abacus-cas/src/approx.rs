//! Decimal results to any number of digits.

use crate::{
    Constant, Decimal, Error, ErrorKind, Expr, Head, Limits, Node, Rational, Undefined,
    number::{Real, Stop, Work},
};
use alloc::vec::Vec;

impl Expr {
    /// Evaluates to `digits` significant digits, after replacing variables with `values`.
    ///
    /// The result is correctly rounded except when the true value is almost exactly between two
    /// results. A result that cannot be told from zero with four times the digits, and at least
    /// 40, is given as zero.
    ///
    /// # Errors
    ///
    /// When a variable has no value, the expression has no real value there, or a limit is
    /// exceeded.
    pub fn approx(
        &self,
        digits: usize,
        values: &[(&str, &Self)],
        limits: &Limits,
    ) -> Result<Decimal, Error> {
        let digits = digits.max(1);
        if digits > limits.decimal_digits {
            return Err(ErrorKind::TooLarge.into());
        }
        for (_, value) in values {
            if let Some(name) = value.any_variable() {
                return Err(ErrorKind::MissingValue(name.into()).into());
            }
        }
        let expr = if values.is_empty() {
            self.clone()
        } else {
            self.substitute(values, limits)?
        };
        let highest = Work::highest(digits, limits);
        let mut precision = digits + 10;
        loop {
            let work = Work::new(precision, digits, limits);
            match evaluate(&expr, &work, limits).and_then(|real| work.finish(&real, digits)) {
                Ok(decimal) => return Ok(decimal),
                Err(Stop::Failed(error)) => return Err(error),
                Err(Stop::More(_)) if precision >= highest => {
                    return Err(ErrorKind::TooLarge.into());
                }
                Err(Stop::More(more)) => {
                    let more = usize::try_from(more).unwrap_or(1) + 2;
                    precision = (precision + more.max(precision / 4)).min(highest);
                }
            }
        }
    }

    fn any_variable(&self) -> Option<&str> {
        match self.view() {
            Node::Variable(name) => Some(name),
            Node::Power(base, exponent) => base.any_variable().or_else(|| exponent.any_variable()),
            _ => self.parts().iter().find_map(Self::any_variable),
        }
    }

    /// Replaces variables, all at once. Those not in `values` stay.
    ///
    /// # Errors
    ///
    /// When the expression has no real value there, or a limit is exceeded.
    pub fn substitute(&self, values: &[(&str, &Self)], limits: &Limits) -> Result<Self, Error> {
        let all = |parts: &[Self]| -> Result<Vec<Self>, Error> {
            (parts.iter())
                .map(|part| part.substitute(values, limits))
                .collect()
        };
        match self.view() {
            Node::Number(_) | Node::Constant(_) => Ok(self.clone()),
            Node::Variable(name) => Ok((values.iter())
                .find(|(other, _)| other == name)
                .map_or_else(|| self.clone(), |(_, value)| (*value).clone())),
            Node::Sum(terms) => Self::sum(all(terms)?, limits),
            Node::Product(factors) => Self::product(all(factors)?, limits),
            Node::Power(base, exponent) => {
                let base = base.substitute(values, limits)?;
                base.power(&exponent.substitute(values, limits)?, limits)
            }
            Node::Function(head, args) => Self::function(*head, all(args)?, limits),
        }
    }
}

fn evaluate(expr: &Expr, work: &Work<'_>, limits: &Limits) -> Result<Real, Stop> {
    match expr.view() {
        Node::Number(value) => work.number(value),
        Node::Constant(Constant::Pi) => work.pi(),
        Node::Constant(Constant::E) => work.exp(&work.number(&Rational::from(1))?),
        Node::Variable(name) => Err(Error::from(ErrorKind::MissingValue(name.clone())).into()),
        Node::Sum(terms) => {
            let mut values = Vec::with_capacity(terms.len());
            for term in terms {
                values.push(evaluate(term, work, limits)?);
            }
            work.sum(&values)
        }
        Node::Product(factors) => {
            let mut result = work.number(&Rational::from(1))?;
            for factor in factors {
                result = work.mul(&result, &evaluate(factor, work, limits)?)?;
            }
            Ok(result)
        }
        Node::Power(base, exponent) => {
            if matches!(base.view(), Node::Constant(Constant::E)) {
                return work.exp(&evaluate(exponent, work, limits)?);
            }
            let base = evaluate(base, work, limits)?;
            match exponent.as_number() {
                Some(exponent) => work.power_exact(&base, exponent),
                None => work.power(&base, &evaluate(exponent, work, limits)?),
            }
        }
        Node::Function(head, args) => function(*head, args, work, limits),
    }
}

fn function(head: Head, args: &[Expr], work: &Work<'_>, limits: &Limits) -> Result<Real, Stop> {
    let Some(first) = args.first() else {
        return Err(Undefined::OutOfDomain(head.name()).into());
    };
    let x = evaluate(first, work, limits)?;
    let whole = |x: &Real| -> Result<Rational, Stop> {
        (work.as_integer(x)?).ok_or_else(|| Undefined::NeedsInteger(head.name()).into())
    };
    match head {
        Head::Abs => Ok(x.abs()),
        Head::Sign => {
            let sign = i64::from(!x.is_zero()) - 2 * i64::from(x.is_negative());
            work.number(&Rational::from(sign))
        }
        Head::Floor => work.floor(&x),
        Head::Ceil => work.floor(&x.neg()).map(|floor| floor.neg()),
        Head::Factorial => work.number(&whole(&x)?.factorial(limits)?),
        Head::Mod | Head::Gcd | Head::Lcm => {
            let Some(second) = args.get(1) else {
                return Err(Undefined::OutOfDomain(head.name()).into());
            };
            let y = evaluate(second, work, limits)?;
            match head {
                Head::Mod => work.modulo(&x, &y),
                Head::Gcd => work.number(&whole(&x)?.gcd(&whole(&y)?, limits)?),
                _ => work.number(&whole(&x)?.lcm(&whole(&y)?, limits)?),
            }
        }
        Head::Ln => work.ln(&x),
        Head::Sin => work.sin(&x),
        Head::Cos => work.cos(&x),
        Head::Tan => work.tan(&x),
        Head::Asin => work.asin(&x),
        Head::Acos => work.acos(&x),
        Head::Atan => work.atan(&x),
        Head::Sinh => work.sinh(&x),
        Head::Cosh => work.cosh(&x),
        Head::Tanh => work.tanh(&x),
        Head::Asinh => work.asinh(&x),
        Head::Acosh => work.acosh(&x),
        Head::Atanh => work.atanh(&x),
    }
}
