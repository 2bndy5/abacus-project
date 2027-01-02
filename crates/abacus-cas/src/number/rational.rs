//! Exact fractions.

use crate::{Error, ErrorKind, Limits, Radix, Undefined};
use alloc::{format, string::String, vec::Vec};
use core::fmt;
use dashu_int::{IBig, UBig, ops::*};
use dashu_ratio::RBig;

/// An exact fraction in lowest terms.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rational(RBig);

/// Below this many bits a number has fewer than `digits` decimal digits.
fn bits_for(digits: usize) -> usize {
    digits.saturating_mul(3321) / 1000
}

/// Above this many bits a number surely has more than `digits` decimal digits.
fn most_bits(digits: usize) -> usize {
    let limit = bits_for(digits);
    limit + limit / 1000 + 8
}

fn fits(n: &UBig, digits: usize) -> bool {
    let bits = n.bit_len();
    if bits < bits_for(digits) {
        return true;
    }
    // Within a few bits of the limit, compare exactly; far past it, do not bother.
    bits <= most_bits(digits) && *n < UBig::from(10u8).pow(digits)
}

impl Rational {
    fn checked(value: RBig, limits: &Limits) -> Result<Self, Error> {
        let digits = limits.integer_digits;
        if fits(&value.numerator().unsigned_abs(), digits) && fits(value.denominator(), digits) {
            Ok(Self(value))
        } else {
            Err(ErrorKind::TooLarge.into())
        }
    }

    pub(super) fn from_big(value: IBig) -> Self {
        Self(value.into())
    }

    fn whole(value: UBig) -> Self {
        Self(RBig::from(IBig::from(value)))
    }

    pub(crate) fn ratio(top: i64, bottom: u32) -> Self {
        Self(RBig::from_parts(top.into(), UBig::from(bottom.max(1))))
    }

    /// Reads digits with an optional point and exponent, as the lexer accepts them.
    pub(crate) fn from_decimal_text(text: &str, limits: &Limits) -> Result<Self, Error> {
        let too_large = || Error::from(ErrorKind::TooLarge);
        let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let digits: Vec<u8> = (whole.bytes().chain(fraction.bytes()))
            .skip_while(|b| *b == b'0')
            .collect();
        if digits.is_empty() {
            return Ok(Self::from(0));
        }
        if digits.len() > limits.integer_digits {
            return Err(too_large());
        }
        let shift = (exponent.parse::<i64>().ok())
            .and_then(|e| e.checked_sub(i64::try_from(fraction.len()).ok()?))
            .ok_or_else(too_large)?;
        let places = usize::try_from(shift.unsigned_abs()).map_err(|_| too_large())?;
        if places > limits.integer_digits {
            return Err(too_large());
        }
        let digits = core::str::from_utf8(&digits).map_err(|_| too_large())?;
        let value = UBig::from_str_radix(digits, 10).map_err(|_| too_large())?;
        let scale = UBig::from(10u8).pow(places);
        let value = if shift < 0 {
            RBig::from_parts(value.into(), scale)
        } else {
            RBig::from(IBig::from(value * scale))
        };
        Self::checked(value, limits)
    }

    /// Reads digits of another base, without a sign or anything between them.
    pub(crate) fn from_digits(digits: &str, radix: Radix, limits: &Limits) -> Result<Self, Error> {
        let too_large = || Error::from(ErrorKind::TooLarge);
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            return Ok(Self::from(0));
        }
        // The first digit may have one bit only.
        if (digits.len() - 1) * radix.bits() > most_bits(limits.integer_digits) {
            return Err(too_large());
        }
        let value = UBig::from_str_radix(digits, radix.value()).map_err(|_| too_large())?;
        Self::checked(RBig::from(IBig::from(value)), limits)
    }

    pub(crate) fn add(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        Self::checked(&self.0 + &other.0, limits)
    }

    pub(crate) fn sub(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        Self::checked(&self.0 - &other.0, limits)
    }

    pub(crate) fn mul(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        Self::checked(&self.0 * &other.0, limits)
    }

    pub(crate) fn div(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        if other.is_zero() {
            return Err(Undefined::DivisionByZero.into());
        }
        Self::checked(&self.0 / &other.0, limits)
    }

    /// Raises to a whole power, or returns `None` when the exponent is not whole.
    pub(crate) fn pow(&self, exponent: &Self, limits: &Limits) -> Result<Option<Self>, Error> {
        if !exponent.is_integer() {
            return Ok(None);
        }
        if self.is_zero() {
            return if exponent.is_zero() {
                Err(Undefined::ZeroToZero.into())
            } else if exponent.is_negative() {
                Err(Undefined::DivisionByZero.into())
            } else {
                Ok(Some(self.clone()))
            };
        }
        let odd = !exponent.is_even();
        if self.abs().is_one() {
            return Ok(Some(if odd { self.clone() } else { Self::from(1) }));
        }
        let power = (exponent.to_i64())
            .and_then(|e| usize::try_from(e.unsigned_abs()).ok())
            .ok_or(ErrorKind::TooLarge)?;
        let (top, bottom) = (self.0.numerator(), self.0.denominator());
        let size = top.unsigned_abs().bit_len().max(bottom.bit_len()) - 1;
        if size.saturating_mul(power) > bits_for(limits.integer_digits).saturating_add(8) {
            return Err(ErrorKind::TooLarge.into());
        }
        let (top, bottom) = (top.pow(power), bottom.pow(power));
        let value = if exponent.is_negative() {
            RBig::from_parts_signed(bottom.into(), top)
        } else {
            RBig::from_parts(top, bottom)
        };
        Self::checked(value, limits).map(Some)
    }

    /// Splits a positive whole number into factors with their multiplicities, smallest first.
    /// Factors above `limits.root_factor`, or less for long numbers, may be left multiplied
    /// together. So may all that are left when the calculation should stop.
    pub(crate) fn factor(&self, limits: &Limits) -> Vec<(Self, u32)> {
        let mut rest = self.0.numerator().unsigned_abs();
        let mut found = Vec::new();
        if rest.is_zero() {
            return found;
        }
        let mut try_factor = |rest: &mut UBig, p: u32| {
            let divides = match u64::try_from(&*rest) {
                Ok(small) => small % u64::from(p) == 0,
                Err(_) => rest.is_multiple_of(&UBig::from(p)),
            };
            if divides
                && let Some(count) = rest.remove(&UBig::from(p))
                && count > 0
            {
                found.push((Self::from(i64::from(p)), count as u32));
            }
        };
        // Each division takes longer in a longer number, so past 300 digits fewer are tried.
        let most = limits.root_factor
            / u32::try_from(rest.bit_len() / 1024)
                .unwrap_or(u32::MAX)
                .max(1);
        try_factor(&mut rest, 2);
        try_factor(&mut rest, 3);
        let mut p = 5u32;
        let mut finished = false;
        // Not each time, since a division of a short number is quick.
        let mut tries = 0_u32;
        while p <= most {
            tries += 1;
            if tries.is_multiple_of(256) && (limits.should_stop)() {
                break;
            }
            if let Ok(small) = u64::try_from(&rest)
                && u64::from(p) * u64::from(p) > small
            {
                finished = true;
                break;
            }
            try_factor(&mut rest, p);
            p += if p % 6 == 5 { 2 } else { 4 };
        }
        if !rest.is_one() {
            let rest = Self::whole(rest);
            found.push(if finished {
                (rest, 1)
            } else {
                rest.perfect_power()
            });
        }
        found
    }

    /// Writes a number above 1 as `base^k` with the largest possible `k`.
    pub(crate) fn perfect_power(&self) -> (Self, u32) {
        let (top, bottom) = (self.0.numerator().unsigned_abs(), self.0.denominator());
        let (top_base, top_power) = whole_perfect_power(top);
        if bottom.is_one() {
            return (Self::whole(top_base), top_power);
        }
        let (bottom_base, bottom_power) = whole_perfect_power(bottom.clone());
        let shared = top_power.gcd(bottom_power);
        let top = top_base.pow((top_power / shared) as usize);
        let bottom = bottom_base.pow((bottom_power / shared) as usize);
        (Self(RBig::from_parts(top.into(), bottom)), shared)
    }

    pub(crate) fn factorial(&self, limits: &Limits) -> Result<Self, Error> {
        if !self.is_integer() || self.is_negative() {
            return Err(Undefined::NeedsInteger("!").into());
        }
        let n = (self.to_i64())
            .and_then(|n| usize::try_from(n).ok())
            // From 25 on, n! has more than n digits.
            .filter(|n| *n < 25 || *n < limits.integer_digits)
            .ok_or(ErrorKind::TooLarge)?;
        let longest = bits_for(limits.integer_digits).saturating_add(64);
        let mut product = UBig::ONE;
        for factor in 2..=n {
            if factor.is_multiple_of(256) {
                limits.go_on()?;
            }
            product *= factor;
            if product.bit_len() > longest {
                return Err(ErrorKind::TooLarge.into());
            }
        }
        Self::checked(IBig::from(product).into(), limits)
    }

    fn whole_pair(&self, other: &Self, name: &'static str) -> Result<(UBig, UBig), Error> {
        if self.is_integer() && other.is_integer() {
            Ok((
                self.0.numerator().unsigned_abs(),
                other.0.numerator().unsigned_abs(),
            ))
        } else {
            Err(Undefined::NeedsInteger(name).into())
        }
    }

    pub(crate) fn gcd(&self, other: &Self, _limits: &Limits) -> Result<Self, Error> {
        let (a, b) = self.whole_pair(other, "gcd")?;
        // The library panics when both are zero.
        Ok(Self::whole(if a.is_zero() { b } else { a.gcd(b) }))
    }

    pub(crate) fn lcm(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        let (a, b) = self.whole_pair(other, "lcm")?;
        if a.is_zero() || b.is_zero() {
            return Ok(Self::from(0));
        }
        let shared = (&a).gcd(&b);
        Self::checked(IBig::from(a / shared * b).into(), limits)
    }

    /// The remainder with the sign of `other`.
    pub(crate) fn modulo(&self, other: &Self, limits: &Limits) -> Result<Self, Error> {
        let whole = self.div(other, limits)?.floor();
        self.sub(&other.mul(&whole, limits)?, limits)
    }

    pub(crate) fn floor(&self) -> Self {
        Self(self.0.floor().into())
    }

    pub(crate) fn ceil(&self) -> Self {
        Self(self.0.ceil().into())
    }

    pub(crate) fn neg(&self) -> Self {
        Self(-self.0.clone())
    }

    pub(crate) fn abs(&self) -> Self {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// The part above the fraction line, with the sign.
    pub fn numerator(&self) -> Self {
        Self(self.0.numerator().clone().into())
    }

    /// The part below the fraction line, always positive.
    pub fn denominator(&self) -> Self {
        Self::whole(self.0.denominator().clone())
    }

    /// Whether this is 0.
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }

    /// Whether this is 1.
    pub fn is_one(&self) -> bool {
        self.0.is_one()
    }

    /// Whether this is a whole number.
    pub fn is_integer(&self) -> bool {
        self.0.is_int()
    }

    /// Whether this is below 0.
    pub fn is_negative(&self) -> bool {
        self.0 < RBig::ZERO
    }

    /// Whether the numerator is even.
    pub(crate) fn is_even(&self) -> bool {
        self.0.numerator().trailing_zeros() != Some(0)
    }

    /// The digits in another base, with capitals, without a prefix and after a minus sign if it is
    /// negative. `None` if this is no whole number or has more than `longest` digits.
    ///
    /// ```
    /// use abacus_cas::{Radix, Rational};
    ///
    /// let number = Rational::from(1000);
    /// assert_eq!(number.digits_in(Radix::Hex, 10).as_deref(), Some("3E8"));
    /// assert_eq!(number.digits_in(Radix::Binary, 9), None);
    /// ```
    pub fn digits_in(&self, radix: Radix, longest: usize) -> Option<String> {
        let size = self.0.numerator().unsigned_abs();
        // Zero has a digit too.
        let digits = size.bit_len().div_ceil(radix.bits()).max(1);
        // Making digits takes long for a number that is far too long.
        if !self.is_integer() || digits > longest {
            return None;
        }
        let sign = if self.is_negative() { "-" } else { "" };
        Some(match radix {
            Radix::Hex => format!("{sign}{size:X}"),
            Radix::Binary => format!("{sign}{size:b}"),
            Radix::Octal => format!("{sign}{size:o}"),
        })
    }

    /// The value as an `i64`, when it is a whole number in range.
    pub fn to_i64(&self) -> Option<i64> {
        if self.is_integer() {
            i64::try_from(self.0.numerator()).ok()
        } else {
            None
        }
    }

    /// The nearest `f64`, which is infinite when out of range.
    pub fn to_f64(&self) -> f64 {
        self.0.to_f64().value()
    }

    /// Extra nodes a long number counts as, so that size limits also bound memory.
    pub(crate) fn weight(&self) -> usize {
        (self.0.numerator().unsigned_abs().bit_len() + self.0.denominator().bit_len()) / 256
    }

    /// Splits a positive whole number raised to a power into prime factors. Returns the number that
    /// can be taken out, and what stays inside with powers strictly between 0 and 1.
    pub(crate) fn split_roots(
        roots: &[(Self, Self)],
        limits: &Limits,
    ) -> Result<(Self, Vec<(Self, Self)>), Error> {
        let mut primes = Vec::new();
        for (base, exponent) in roots {
            for (prime, count) in base.factor(limits) {
                primes.push((prime, exponent.mul(&Self::from(i64::from(count)), limits)?));
            }
        }
        Self::combine_roots(primes, limits)
    }

    /// Multiplies roots that [`Self::split_roots`] has already been through.
    ///
    /// Each prime factor ends up in one root, chosen by its final power, which gives one form per
    /// value: `sqrt(6)/sqrt(2)` and `sqrt(3)` come out the same. Shared factors are found with
    /// common divisors, since finding the primes again would be slow.
    pub(crate) fn combine_roots(
        mut waiting: Vec<(Self, Self)>,
        limits: &Limits,
    ) -> Result<(Self, Vec<(Self, Self)>), Error> {
        let mut outside = Self::from(1);
        let mut inside: Vec<(Self, Self)> = Vec::new();
        while let Some((mut base, power)) = waiting.pop() {
            let whole = power.floor();
            if let Some(value) = base.pow(&whole, limits)? {
                outside = outside.mul(&value, limits)?;
            }
            let power = power.sub(&whole, limits)?;
            if power.is_zero() {
                continue;
            }
            for (other, other_power) in &mut inside {
                let shared = base.gcd(other, limits)?;
                if !shared.is_one() {
                    base = base.div(&shared, limits)?;
                    *other = other.div(&shared, limits)?;
                    waiting.push((shared, power.add(other_power, limits)?));
                }
            }
            match inside.iter_mut().find(|(_, p)| *p == power) {
                Some((other, _)) => *other = other.mul(&base, limits)?,
                None => inside.push((base, power)),
            }
            inside.retain(|(base, _)| !base.is_one());
        }
        Ok((outside, inside))
    }

    /// Whether raising this to `power` gives a value within the limits even though its exact
    /// digits are too many. Whole numbers never do, since their value is their digits.
    pub(crate) fn power_is_moderate(&self, power: &Self, limits: &Limits) -> bool {
        let whole = self.is_integer() || self.numerator().abs().is_one();
        let log = libm::fabs(libm::log10(libm::fabs(self.to_f64())) * power.to_f64());
        !whole && log <= limits.integer_digits as f64
    }

    pub(super) fn as_big(&self) -> &RBig {
        &self.0
    }
}

fn whole_perfect_power(n: UBig) -> (UBig, u32) {
    if n.bit_len() < 3 {
        return (n, 1);
    }
    // The power must divide the multiplicity of every factor, so one small factor narrows it down.
    let mut multiplicity = None;
    for p in 2..1000u32 {
        if n.is_multiple_of(&UBig::from(p)) {
            multiplicity = n.clone().remove(&UBig::from(p));
            break;
        }
    }
    // Without a small factor the base is above 1000, so each power adds over 9 bits.
    let mut highest = multiplicity.unwrap_or(n.bit_len() / 9);
    let (mut base, mut power) = (n, 1);
    let mut k = 2;
    while k <= highest {
        if is_prime(k as u64) && highest_allows(multiplicity, power * k) && may_be_power(&base, k) {
            let root = base.nth_root(k);
            if root.pow(k) == base {
                base = root;
                power *= k;
                highest /= k;
                continue;
            }
        }
        k += 1;
    }
    (base, power as u32)
}

fn highest_allows(multiplicity: Option<usize>, power: usize) -> bool {
    multiplicity.is_none_or(|m| m % power == 0)
}

fn is_prime(n: u64) -> bool {
    n > 1
        && (2..)
            .take_while(|d| d * d <= n)
            .all(|d| !n.is_multiple_of(d))
}

/// Quickly rules out most numbers that are not a `k`th power, for a prime `k`. Modulo a prime
/// `q = m*k + 1`, only one in `k` numbers is a `k`th power, and those give 1 when raised to `m`.
fn may_be_power(n: &UBig, k: usize) -> bool {
    let k = k as u64;
    let primes = (1..).map(|m| (m, m * k + 1)).filter(|(_, q)| is_prime(*q));
    primes.take(4).all(|(m, q)| {
        let rest = n % q;
        let (mut result, mut square, mut left) = (1, rest, m);
        while left > 0 {
            if left % 2 == 1 {
                result = result * square % q;
            }
            square = square * square % q;
            left /= 2;
        }
        rest == 0 || result == 1
    })
}

impl From<i64> for Rational {
    fn from(value: i64) -> Self {
        Self(IBig::from(value).into())
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[cfg(test)]
#[path = "rational_tests.rs"]
#[allow(clippy::unwrap_used)]
mod tests;
