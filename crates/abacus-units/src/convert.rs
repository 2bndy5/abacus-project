//! Converting exact values.

use crate::{Quantity, Rates, Unit};
use abacus_cas::{Error, Expr, Limits, Settings, parse};
use alloc::{string::ToString, vec};

/// Why a value cannot be converted.
#[derive(Clone, Debug)]
pub enum Problem {
    /// The units measure different things.
    OtherQuantity,
    /// The temperature cannot exist.
    BelowAbsoluteZero,
    /// There is no rate for one of the currencies.
    NoRate,
    /// The result is past the limits.
    Math(Error),
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        Self::Math(error)
    }
}

impl Unit {
    /// Converts a value of this unit to another one of the same quantity, exactly. Two currencies
    /// need [`Unit::convert_with`].
    pub fn convert(&self, value: &Expr, to: &Unit, limits: &Limits) -> Result<Expr, Problem> {
        self.convert_with(value, to, &Rates::default(), limits)
    }

    /// The same with rates, which only currencies need.
    pub fn convert_with(
        &self,
        value: &Expr,
        to: &Unit,
        rates: &Rates,
        limits: &Limits,
    ) -> Result<Expr, Problem> {
        if self.quantity() != to.quantity() {
            return Err(Problem::OtherQuantity);
        }
        let mut value = value.clone();
        if self.quantity() == Quantity::Temperature {
            let kelvins = Expr::product(vec![value.clone(), read(self.size)?], limits)?;
            let kelvins = Expr::sum(vec![kelvins, read(self.offset)?], limits)?;
            // A few digits are enough for the sign, since exact zeros are known as such. An `f64`
            // would be 0 for tiny values.
            let decimal = kelvins.approx(5, &[], limits);
            if decimal.is_ok_and(|decimal| decimal.to_string().starts_with('-')) {
                return Err(Problem::BelowAbsoluteZero);
            }
            if self == to {
                return Ok(value);
            }
            let offset = Expr::product(vec![Expr::integer(-1), read(to.offset)?], limits)?;
            value = Expr::sum(vec![kelvins, offset], limits)?;
        } else if self == to {
            return Ok(value);
        } else if self.quantity() == Quantity::Currency {
            let (Some(from), Some(to)) = (rates.per_euro(self), rates.per_euro(to)) else {
                return Err(Problem::NoRate);
            };
            let euros = from.power(&Expr::integer(-1), limits)?;
            return Ok(Expr::product(vec![value, to, euros], limits)?);
        } else {
            value = Expr::product(vec![value, read(self.size)?], limits)?;
        }
        let size = read(to.size)?.power(&Expr::integer(-1), limits)?;
        Ok(Expr::product(vec![value, size], limits)?)
    }
}

/// Reads a size from the table.
pub(crate) fn read(text: &str) -> Result<Expr, Error> {
    let settings = Settings {
        limits: Limits::SMALL,
        ..Settings::default()
    };
    parse(text, &settings.limits)?.tidy(&settings)
}
