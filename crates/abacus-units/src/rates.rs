//! What currencies are worth.

use crate::{Quantity, Unit, convert::read};
use abacus_cas::Expr;
use alloc::vec::Vec;

/// The most characters of a rate.
const LONGEST: usize = 20;

/// What one euro is in other currencies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rates {
    per_euro: Vec<(&'static Unit, Expr)>,
}

impl Rates {
    /// Reads pairs of a code, such as `USD`, and a rate, such as `1.0695`. Leaves out unknown
    /// codes, and what is not a positive decimal number of at most 20 characters. If there are two
    /// for a currency, the last one counts.
    pub fn new<'a>(per_euro: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut rates = Self::default();
        for (code, text) in per_euro {
            let unit = Quantity::Currency.unit(code);
            let unit = unit.filter(|unit| !unit.is_euro());
            if let Some(unit) = unit
                && is_rate(text)
                && let Ok(rate) = read(text)
            {
                rates.per_euro.retain(|(other, _)| *other != unit);
                rates.per_euro.push((unit, rate));
            }
        }
        rates
    }

    /// Whether a unit can be converted with these. The euro always can.
    pub fn has(&self, unit: &Unit) -> bool {
        unit.is_euro() || self.get(unit).is_some()
    }

    /// How many currencies there are, without the euro.
    pub fn len(&self) -> usize {
        self.per_euro.len()
    }

    /// Whether there is no currency but the euro.
    pub fn is_empty(&self) -> bool {
        self.per_euro.is_empty()
    }

    /// How much of a currency one euro is.
    pub(crate) fn per_euro(&self, unit: &Unit) -> Option<Expr> {
        if unit.is_euro() {
            return Some(Expr::integer(1));
        }
        self.get(unit).cloned()
    }

    fn get(&self, unit: &Unit) -> Option<&Expr> {
        let mut all = self.per_euro.iter();
        all.find(|(other, _)| *other == unit).map(|(_, rate)| rate)
    }
}

/// Whether a text is a positive decimal number, written with digits and at most one point.
fn is_rate(text: &str) -> bool {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let is_digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    text.len() <= LONGEST
        && is_digits(whole)
        && is_digits(part)
        && text.bytes().any(|byte| matches!(byte, b'1'..=b'9'))
}
