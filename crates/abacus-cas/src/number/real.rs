//! Decimal numbers that know how wrong they might be.
//!
//! Each [`Real`] carries a bound on its error. When a decision depends on digits that are not
//! known, such as whether a difference is zero, the operation asks for more precision and the
//! caller starts again. A difference that still looks like zero after losing [`Work::cancel`]
//! digits is taken to be zero.

use super::Rational;
use crate::{Error, ErrorKind, Limits, Undefined};
use alloc::string::ToString;
use core::{cmp::Ordering, fmt};
use dashu_float::{Context, FBig, FpError, Repr, round::Rounded, round::mode::HalfEven};
use dashu_int::{IBig, UBig};

/// Finding the last digits before the point of a number with more digits than this takes long, and
/// nobody needs the sine of one.
const LONGEST_WHOLE_PART: i64 = 1_000;

type Float = Repr<10>;
type Rounding = Context<HalfEven>;

/// Why an evaluation stopped.
#[derive(Debug)]
pub(crate) enum Stop {
    /// It has no result.
    Failed(Error),
    /// It needs this many more digits.
    More(i64),
}

impl From<Error> for Stop {
    fn from(error: Error) -> Self {
        Self::Failed(error)
    }
}

impl From<Undefined> for Stop {
    fn from(reason: Undefined) -> Self {
        Self::Failed(reason.into())
    }
}

impl From<FpError> for Stop {
    fn from(error: FpError) -> Self {
        // Every domain is checked before calling the library, so what is left is about size.
        let _ = error;
        Self::Failed(ErrorKind::TooLarge.into())
    }
}

type Outcome<T = Real> = Result<T, Stop>;

/// The precision of one evaluation.
pub(crate) struct Work<'a> {
    context: Rounding,
    precision: i64,
    /// How many digits a subtraction may lose before its result counts as zero.
    cancel: i64,
    limits: &'a Limits,
}

/// A decimal within `10^error` of the true value, or exact when `error` is `None`.
///
/// It is only ever zero when it is exact.
#[derive(Debug, Clone)]
pub(crate) struct Real {
    value: Float,
    error: Option<i64>,
}

fn zero() -> Real {
    Real {
        value: Float::zero(),
        error: None,
    }
}

fn digits_in(n: usize) -> i64 {
    i64::from(n.checked_ilog10().unwrap_or(0)) + 1
}

/// The `n` for which `10^n <= abs(value) < 10^(n+1)`. `value` is not zero.
fn exponent(value: &Float) -> i64 {
    value.digits() as i64 + value.exponent() as i64 - 1
}

fn no_value(value: &Float) -> bool {
    value.significand().is_zero()
}

fn is_negative(value: &Float) -> bool {
    *value.significand() < IBig::ZERO
}

fn negated(value: &Float) -> Float {
    Float::new(-value.significand().clone(), value.exponent())
}

/// The library's number type, with room for every digit of `value`.
fn in_full(value: Float) -> FBig<HalfEven, 10> {
    let context = Rounding::new(value.digits().max(1));
    FBig::from_repr(value, context)
}

/// Roughly the base 10 logarithm of the size of `value`.
fn log10(value: &Float) -> f64 {
    exponent(value) as f64 + libm::log10(libm::fabs(leading(value)))
}

/// `value / 10^exponent(value)`, so between 1 and 10 in size.
fn leading(value: &Float) -> f64 {
    let shift = exponent(value) as isize;
    let value = Float::new(value.significand().clone(), value.exponent() - shift);
    in_full(value).to_f64().value()
}

/// Roughly the base 10 logarithm of `abs(base)^power`. Neither is zero.
fn log10_of_power(base: &Float, power: &Float) -> f64 {
    let size = if is_negative(base) {
        negated(base)
    } else {
        base.clone()
    };
    let gap = Rounding::new(0).sub(&size, &Float::one());
    let gap = gap.map(|gap| gap.value().into_repr());
    let (log, shift) = match gap {
        Ok(gap) if no_value(&gap) => return 0.0,
        // `ln(1 + gap)` is about `gap`, which an `f64` next to 1 could not hold.
        Ok(gap) if exponent(&gap) < -8 => {
            (leading(&gap) * core::f64::consts::LOG10_E, exponent(&gap))
        }
        _ => (log10(base), 0),
    };
    log * leading(power) * libm::pow(10.0, (shift + exponent(power)) as f64)
}

fn to_f64(value: &Float) -> f64 {
    if no_value(value) {
        return 0.0;
    }
    match exponent(value) {
        400.. => f64::INFINITY,
        ..-400 => 0.0,
        _ => in_full(value.clone()).to_f64().value(),
    }
}

impl Real {
    pub(crate) fn is_zero(&self) -> bool {
        no_value(&self.value)
    }

    pub(crate) fn is_negative(&self) -> bool {
        is_negative(&self.value)
    }

    pub(crate) fn neg(&self) -> Self {
        Self {
            value: negated(&self.value),
            error: self.error,
        }
    }

    pub(crate) fn abs(&self) -> Self {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// The nearest whole number.
    fn nearest(&self) -> IBig {
        in_full(self.value.clone()).to_int().value()
    }
}

impl<'a> Work<'a> {
    pub(crate) fn new(precision: usize, digits: usize, limits: &'a Limits) -> Self {
        Self {
            context: Rounding::new(precision),
            precision: precision as i64,
            cancel: (4 * digits as i64).max(40),
            limits,
        }
    }

    /// The highest precision worth trying.
    pub(crate) fn highest(digits: usize, limits: &Limits) -> usize {
        limits.decimal_exponent + 10 * digits + 400
    }

    /// Checks a result against the limits and against its error, which includes `inherited` from
    /// the operands. A result that could be zero counts as zero once its error is `cancel` digits
    /// below `10^scale`; without a scale it is known not to be zero.
    fn settle(
        &self,
        result: Rounded<FBig<HalfEven, 10>>,
        inherited: Option<i64>,
        scale: Option<i64>,
    ) -> Outcome {
        self.limits.go_on()?;
        let exact = matches!(result, Rounded::Exact(_));
        let value = result.value().into_repr();
        if no_value(&value) && inherited.is_none() {
            return Ok(zero());
        }
        let size = if no_value(&value) {
            None
        } else {
            Some(exponent(&value))
        };
        let limit = self.limits.decimal_exponent as i64;
        if size.is_some_and(|e| e > limit) {
            return Err(Error::from(ErrorKind::TooLarge).into());
        }
        if size.is_some_and(|e| e < -limit) {
            return Ok(zero());
        }
        let rounding = size.filter(|_| !exact).map(|e| e - self.precision + 1);
        let error = match (inherited, rounding) {
            (Some(a), Some(b)) => Some(a.max(b) + 1),
            (a, b) => a.or(b),
        };
        if let Some(error) = error
            && size.is_none_or(|e| e <= error)
        {
            // Not even the first digit is certain.
            let base = scale.or(size).unwrap_or(0);
            let missing = error - (base - self.cancel);
            return if missing <= 0 && scale.is_some() {
                Ok(zero())
            } else {
                Err(Stop::More(missing.max(1)))
            };
        }
        Ok(Real { value, error })
    }

    /// Like [`Self::settle`], for functions whose result is never exact here. The library can
    /// call a result exact when the argument is tiny, although it has been rounded.
    fn settle_rounded(
        &self,
        result: Rounded<FBig<HalfEven, 10>>,
        inherited: Option<i64>,
        scale: Option<i64>,
    ) -> Outcome {
        let value = result.value_ref().repr();
        let rounding = (!no_value(value)).then(|| exponent(value) - self.precision + 1);
        let error = match (inherited, rounding) {
            (Some(a), Some(b)) => Some(a.max(b) + 1),
            (a, b) => a.or(b),
        };
        self.settle(Rounded::Exact(result.value()), error, scale)
    }

    pub(crate) fn number(&self, value: &Rational) -> Outcome {
        let value = value.as_big();
        let top = Float::new(value.numerator().clone(), 0);
        let bottom = Float::new(value.denominator().clone().into(), 0);
        self.settle(self.context.div(&top, &bottom)?, None, None)
    }

    fn integer(&self, value: IBig) -> Real {
        Real {
            value: Float::new(value, 0),
            error: None,
        }
    }

    pub(crate) fn pi(&self) -> Outcome {
        self.settle_rounded(self.context.pi::<10>(None), None, None)
    }

    pub(crate) fn sum(&self, terms: &[Real]) -> Outcome {
        let mut total = Rounded::Exact(FBig::from_repr(Float::zero(), self.context));
        let mut exact = true;
        let mut largest = None;
        let mut error = None;
        for term in terms.iter().filter(|term| !term.is_zero()) {
            largest = largest.max(Some(exponent(&term.value)));
            error = error.max(term.error);
            total = self.context.add(total.value_ref().repr(), &term.value)?;
            exact &= matches!(total, Rounded::Exact(_));
        }
        let Some(largest) = largest else {
            return Ok(zero());
        };
        // Up to this many errors of the largest size add up.
        let count = digits_in(terms.len());
        if !exact {
            error = error.max(Some(largest + 1 + count - self.precision));
        }
        self.settle(
            Rounded::Exact(total.value()),
            error.map(|e| e + count),
            Some(largest),
        )
    }

    pub(crate) fn sub(&self, a: &Real, b: &Real) -> Outcome {
        self.sum(&[a.clone(), b.neg()])
    }

    pub(crate) fn mul(&self, a: &Real, b: &Real) -> Outcome {
        if a.is_zero() || b.is_zero() {
            return Ok(zero());
        }
        let from_a = a.error.map(|e| e + exponent(&b.value) + 2);
        let from_b = b.error.map(|e| e + exponent(&a.value) + 2);
        self.settle(
            self.context.mul(&a.value, &b.value)?,
            from_a.max(from_b),
            None,
        )
    }

    /// Compares with a whole number, asking for more digits until the answer is clear.
    /// They count as equal once they agree to `cancel` places after the point.
    fn compare(&self, x: &Real, whole: &IBig, cancel: i64) -> Outcome<Ordering> {
        let mut difference = x.clone();
        let result = Rounding::new(0).sub(&x.value, &Float::new(whole.clone(), 0))?;
        difference.value = result.value().into_repr();
        if let Some(error) = x.error
            && (difference.is_zero() || exponent(&difference.value) <= error)
        {
            if exponent(&x.value) >= LONGEST_WHOLE_PART {
                return Err(Error::from(ErrorKind::TooLarge).into());
            }
            let missing = error + cancel;
            return if missing <= 0 {
                Ok(Ordering::Equal)
            } else {
                Err(Stop::More(missing))
            };
        }
        Ok(if difference.is_zero() {
            Ordering::Equal
        } else if difference.is_negative() {
            Ordering::Less
        } else {
            Ordering::Greater
        })
    }

    /// The whole number this equals, if there is one.
    pub(crate) fn as_integer(&self, x: &Real) -> Outcome<Option<Rational>> {
        let nearest = x.nearest();
        Ok(match self.compare(x, &nearest, self.cancel)? {
            Ordering::Equal => Some(Rational::from_big(nearest)),
            _ => None,
        })
    }

    pub(crate) fn floor(&self, x: &Real) -> Outcome {
        let nearest = x.nearest();
        Ok(self.integer(match self.compare(x, &nearest, self.cancel)? {
            Ordering::Less => nearest - 1,
            _ => nearest,
        }))
    }

    /// The remainder with the sign of `b`.
    pub(crate) fn modulo(&self, a: &Real, b: &Real) -> Outcome {
        if b.is_zero() {
            return Err(Undefined::DivisionByZero.into());
        }
        let quotient = self.mul(a, &self.power_whole(b, IBig::from(-1))?)?;
        let whole = self.floor(&quotient)?;
        self.sub(a, &self.mul(b, &whole)?)
    }

    /// Refuses a power whose base 10 logarithm is about `log`, or returns true if it is about 0.
    fn vanishes(&self, log: f64) -> Outcome<bool> {
        let limit = self.limits.decimal_exponent as f64 + 2.0;
        if log > limit {
            return Err(Error::from(ErrorKind::TooLarge).into());
        }
        Ok(log < -limit)
    }

    fn power_whole(&self, base: &Real, power: IBig) -> Outcome {
        if base.is_zero() {
            return if power > IBig::ZERO {
                Ok(zero())
            } else if power.is_zero() {
                Err(Undefined::ZeroToZero.into())
            } else {
                Err(Undefined::DivisionByZero.into())
            };
        }
        let whole = Float::new(power.clone(), 0);
        if !power.is_zero() && self.vanishes(log10_of_power(&base.value, &whole))? {
            return Ok(zero());
        }
        if power == IBig::from(-1) {
            let error = base.error.map(|e| e - 2 * exponent(&base.value) + 1);
            return self.settle(self.context.div(&Float::one(), &base.value)?, error, None);
        }
        // Not `digits()`, which leaves out the zeros at the end.
        let digits = exponent(&whole) + 1;
        let result = self.context.powi(&base.value, power)?;
        let size = exponent(result.value_ref().repr());
        let error = base
            .error
            .map(|e| size + 2 + e - exponent(&base.value) + digits);
        self.settle_rounded(result, error, None)
    }

    /// Raises to an exact power, using the real root of a negative base where there is one.
    pub(crate) fn power_exact(&self, base: &Real, power: &Rational) -> Outcome {
        let parts = power.as_big();
        let (top, bottom) = (parts.numerator(), parts.denominator());
        if bottom.is_one() {
            return self.power_whole(base, top.clone());
        }
        if base.is_zero() {
            return self.power_whole(base, top.clone());
        }
        let negative = base.is_negative();
        if negative && power.denominator().is_even() {
            return Err(Undefined::EvenRootOfNegative.into());
        }
        let size = base.abs();
        let result = if *bottom == UBig::from(2u8) {
            let error = size
                .error
                .map(|e| e - exponent(&size.value).div_euclid(2) + 1);
            let root = self.settle(self.context.sqrt(&size.value)?, error, None)?;
            self.power_whole(&root, top.clone())?
        } else {
            self.power_positive(&size, &self.number(power)?)?
        };
        Ok(if negative && !power.is_even() {
            result.neg()
        } else {
            result
        })
    }

    pub(crate) fn power(&self, base: &Real, power: &Real) -> Outcome {
        if let Some(whole) = self.as_integer(power)? {
            return self.power_whole(base, whole.as_big().numerator().clone());
        }
        if base.is_zero() {
            return if power.is_negative() {
                Err(Undefined::DivisionByZero.into())
            } else {
                Ok(zero())
            };
        }
        if base.is_negative() {
            return Err(Undefined::OutOfDomain("^").into());
        }
        self.power_positive(base, power)
    }

    fn power_positive(&self, base: &Real, power: &Real) -> Outcome {
        if self.vanishes(log10_of_power(&base.value, &power.value))? {
            return Ok(zero());
        }
        let result = self.context.powf(&base.value, &power.value, None)?;
        let size = exponent(result.value_ref().repr());
        let base_size = exponent(&base.value);
        // The logarithm of the base is below 2.4 times this.
        let log = digits_in(base_size.unsigned_abs() as usize + 1) + 1;
        let from_power = power.error.map(|e| size + 2 + e + log);
        let from_base = (base.error).map(|e| size + 3 + e - base_size + exponent(&power.value));
        self.settle_rounded(result, from_power.max(from_base), None)
    }

    pub(crate) fn exp(&self, x: &Real) -> Outcome {
        if x.is_zero() {
            return Ok(self.integer(IBig::ONE));
        }
        if self.vanishes(to_f64(&x.value) * core::f64::consts::LOG10_E)? {
            return Ok(zero());
        }
        let result = self.context.exp(&x.value, None)?;
        let size = exponent(result.value_ref().repr());
        self.settle_rounded(result, x.error.map(|e| size + 2 + e), None)
    }

    pub(crate) fn ln(&self, x: &Real) -> Outcome {
        if x.is_zero() || x.is_negative() {
            return Err(Undefined::LogOfNonPositive.into());
        }
        let error = x.error.map(|e| e - exponent(&x.value) + 1);
        self.settle_rounded(self.context.ln(&x.value, None)?, error, Some(0))
    }

    /// Asks for more digits until `x` is known to well within one unit.
    fn angle(&self, x: &Real) -> Outcome<()> {
        if !x.is_zero() && exponent(&x.value) >= LONGEST_WHOLE_PART {
            return Err(Error::from(ErrorKind::TooLarge).into());
        }
        match x.error {
            Some(error) if error > -2 => Err(Stop::More(error + self.cancel)),
            _ => Ok(()),
        }
    }

    pub(crate) fn sin(&self, x: &Real) -> Outcome {
        self.angle(x)?;
        if x.is_zero() {
            return Ok(zero());
        }
        // Near zero the result is as small as the argument, which is not a cancellation.
        let scale = exponent(&x.value).min(0);
        self.settle_rounded(self.context.sin(&x.value, None)?, x.error, Some(scale))
    }

    pub(crate) fn cos(&self, x: &Real) -> Outcome {
        self.angle(x)?;
        if x.is_zero() {
            return Ok(self.integer(IBig::ONE));
        }
        self.settle_rounded(self.context.cos(&x.value, None)?, x.error, Some(0))
    }

    pub(crate) fn tan(&self, x: &Real) -> Outcome {
        let cos = self.cos(x)?;
        if cos.is_zero() {
            return Err(Undefined::OutOfDomain("tan").into());
        }
        self.mul(&self.sin(x)?, &self.power_whole(&cos, IBig::from(-1))?)
    }

    /// Compares the size of `x` with 1. When it is below or above, also returns the exponent of
    /// the difference. Twice the usual digits may cancel, because `acos` and `acosh` take about
    /// the square root of the difference.
    fn against_one(&self, x: &Real) -> Outcome<(Ordering, i64)> {
        let order = self.compare(x, &IBig::ONE, 2 * self.cancel)?;
        let gap = Rounding::new(0).sub(&x.value, &Float::one())?;
        let gap = gap.value().into_repr();
        let gap = if no_value(&gap) { 0 } else { exponent(&gap) };
        Ok((order, gap))
    }

    pub(crate) fn asin(&self, x: &Real) -> Outcome {
        let (order, gap) = self.against_one(&x.abs())?;
        match order {
            Ordering::Greater => Err(Undefined::OutOfDomain("asin").into()),
            Ordering::Equal => {
                let quarter = self.mul(&self.pi()?, &self.number(&Rational::ratio(1, 2))?)?;
                Ok(if x.is_negative() {
                    quarter.neg()
                } else {
                    quarter
                })
            }
            Ordering::Less if x.is_zero() => Ok(zero()),
            Ordering::Less => {
                let error = x.error.map(|e| e - gap.div_euclid(2) + 1);
                self.settle_rounded(self.context.asin(&x.value, None)?, error, None)
            }
        }
    }

    pub(crate) fn acos(&self, x: &Real) -> Outcome {
        let (order, gap) = self.against_one(&x.abs())?;
        match order {
            Ordering::Greater => Err(Undefined::OutOfDomain("acos").into()),
            Ordering::Equal if x.is_negative() => self.pi(),
            Ordering::Equal => Ok(zero()),
            Ordering::Less => {
                let error = x.error.map(|e| e - gap.div_euclid(2) + 1);
                self.settle_rounded(self.context.acos(&x.value, None)?, error, None)
            }
        }
    }

    pub(crate) fn atan(&self, x: &Real) -> Outcome {
        if x.is_zero() {
            return Ok(zero());
        }
        self.settle_rounded(self.context.atan(&x.value, None)?, x.error, None)
    }

    fn check_growth(&self, x: &Real) -> Outcome<()> {
        let log = libm::fabs(to_f64(&x.value)) * core::f64::consts::LOG10_E;
        self.vanishes(log).map(|_| ())
    }

    pub(crate) fn sinh(&self, x: &Real) -> Outcome {
        self.check_growth(x)?;
        if x.is_zero() {
            return Ok(zero());
        }
        let result = self.context.sinh(&x.value, None)?;
        let slope = exponent(result.value_ref().repr()).max(0) + 2;
        self.settle_rounded(result, x.error.map(|e| e + slope), None)
    }

    pub(crate) fn cosh(&self, x: &Real) -> Outcome {
        if x.is_zero() {
            return Ok(self.integer(IBig::ONE));
        }
        self.check_growth(x)?;
        let result = self.context.cosh(&x.value, None)?;
        let slope = exponent(result.value_ref().repr()) + 2;
        self.settle_rounded(result, x.error.map(|e| e + slope), None)
    }

    pub(crate) fn tanh(&self, x: &Real) -> Outcome {
        if x.is_zero() {
            return Ok(zero());
        }
        // Past this the difference from 1 is far below any digit that is kept.
        if libm::fabs(to_f64(&x.value)) > 3.0 * (self.precision + self.cancel) as f64 {
            let one = self.integer(IBig::from(if x.is_negative() { -1 } else { 1 }));
            let error = Some(-self.precision);
            return Ok(Real { error, ..one });
        }
        self.settle_rounded(self.context.tanh(&x.value, None)?, x.error, None)
    }

    pub(crate) fn asinh(&self, x: &Real) -> Outcome {
        if x.is_zero() {
            return Ok(zero());
        }
        self.settle_rounded(self.context.asinh(&x.value, None)?, x.error, None)
    }

    pub(crate) fn acosh(&self, x: &Real) -> Outcome {
        let (order, gap) = self.against_one(x)?;
        match order {
            Ordering::Less => Err(Undefined::OutOfDomain("acosh").into()),
            Ordering::Equal => Ok(zero()),
            Ordering::Greater => {
                let error = x.error.map(|e| e - gap.min(0).div_euclid(2) + 1);
                self.settle_rounded(self.context.acosh(&x.value, None)?, error, None)
            }
        }
    }

    pub(crate) fn atanh(&self, x: &Real) -> Outcome {
        let (order, gap) = self.against_one(&x.abs())?;
        if order != Ordering::Less {
            return Err(Undefined::OutOfDomain("atanh").into());
        }
        if x.is_zero() {
            return Ok(zero());
        }
        let error = x.error.map(|e| e - gap + 1);
        self.settle_rounded(self.context.atanh(&x.value, None)?, error, None)
    }

    /// Rounds to the final number of digits, asking for more if they are not all certain.
    pub(crate) fn finish(&self, x: &Real, digits: usize) -> Outcome<Decimal> {
        if x.is_zero() {
            return Ok(Decimal {
                value: Float::zero(),
                digits,
            });
        }
        if let Some(error) = x.error {
            let missing = error - (exponent(&x.value) - digits as i64 - 1);
            if missing > 0 {
                return Err(Stop::More(missing));
            }
        }
        let value = in_full(x.value.clone())
            .with_precision(digits)
            .value()
            .into_repr();
        Ok(Decimal { value, digits })
    }
}

/// A decimal result, rounded to the requested number of digits.
#[derive(Clone)]
pub struct Decimal {
    value: Float,
    digits: usize,
}

impl Decimal {
    /// The nearest `f64`, which is infinite when out of range.
    pub fn to_f64(&self) -> f64 {
        to_f64(&self.value)
    }
}

impl Decimal {
    /// The sign, and the natural logarithm of the size, which fits in an `f64` for any decimal.
    pub(crate) fn sign_and_ln(&self) -> (f64, f64) {
        if no_value(&self.value) {
            return (1.0, f64::NEG_INFINITY);
        }
        let sign = if is_negative(&self.value) { -1.0 } else { 1.0 };
        (sign, log10(&self.value) * core::f64::consts::LN_10)
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl fmt::Debug for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Decimal({self})")
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if no_value(&self.value) {
            return f.write_str("0");
        }
        if is_negative(&self.value) {
            f.write_str("-")?;
        }
        let digits = self.value.significand().clone().into_parts().1.to_string();
        let digits = digits.trim_end_matches('0');
        let exponent = exponent(&self.value);
        if exponent < -7 || exponent >= self.digits as i64 {
            let (first, rest) = digits.split_at(1);
            let point = if rest.is_empty() { "" } else { "." };
            return write!(f, "{first}{point}{rest}e{exponent}");
        }
        let zeros = |count: usize| "0".repeat(count);
        if exponent < 0 {
            return write!(f, "0.{}{digits}", zeros((-exponent - 1) as usize));
        }
        let whole = exponent as usize + 1;
        if digits.len() <= whole {
            return write!(f, "{digits}{}", zeros(whole - digits.len()));
        }
        let (whole, fraction) = digits.split_at(whole);
        write!(f, "{whole}.{fraction}")
    }
}
