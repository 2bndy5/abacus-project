//! The units of the converter.

use super::answer::{both_forms, decimal_form, explain};
use super::{Answer, DecimalText, Mistake, Quantity, Unit, Value};
use abacus_cas::{AngleUnit, ErrorKind, Expr, Limits, Node, Settings, parse};
use abacus_units::Problem;

/// Two different units of the same quantity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    /// The unit of the line.
    pub from: &'static Unit,
    /// The unit of the answer.
    pub to: &'static Unit,
}

/// A value in other units than its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Converted {
    /// The units it was converted from and to.
    pub pair: Pair,
    /// The value in the chosen unit. Its decimal form comes first.
    pub answer: Answer,
    /// The value in all other units of the quantity, smallest unit first.
    pub others: Vec<(&'static Unit, DecimalText)>,
}

/// The chosen units.
pub(super) struct Units {
    pub(super) quantity: Quantity,
    /// One for each quantity, in the order of [`Quantity::ALL`].
    pub(super) pairs: [Pair; Quantity::ALL.len()],
}

impl Default for Units {
    fn default() -> Self {
        Self {
            quantity: Quantity::Length,
            pairs: Quantity::ALL.map(|quantity| {
                let (from, to) = quantity.first_pair();
                Pair { from, to }
            }),
        }
    }
}

impl Units {
    pub(super) fn pair(&self) -> Pair {
        self.pairs[self.quantity as usize]
    }

    /// Chooses a pair and its quantity.
    pub(super) fn set(&mut self, pair: Pair) {
        self.quantity = pair.from.quantity();
        self.pairs[self.quantity as usize] = pair;
    }

    pub(super) fn swap(&mut self) {
        let Pair { from, to } = self.pair();
        self.set(Pair { from: to, to: from });
    }

    pub(super) fn set_from(&mut self, from: &'static Unit) {
        self.quantity = from.quantity();
        let pair = self.pair();
        if from == pair.to {
            self.swap();
        } else {
            self.set(Pair { from, ..pair });
        }
    }

    pub(super) fn set_to(&mut self, to: &'static Unit) {
        self.quantity = to.quantity();
        let pair = self.pair();
        if to == pair.from {
            self.swap();
        } else {
            self.set(Pair { to, ..pair });
        }
    }
}

/// Converts to one unit.
pub(super) fn convert_one(
    value: &Expr,
    pair: Pair,
    angle: AngleUnit,
    digits: usize,
    limits: &Limits,
) -> Result<Answer, Mistake> {
    let expr = pair.from.convert(value, pair.to, limits).map_err(say)?;
    let value = Value {
        expr,
        is_decimal: true,
    };
    let answer = both_forms(value, angle, digits, limits).map_err(Problem::Math);
    let answer = answer.map_err(say)?;
    if answer.decimal.is_none() {
        let message = match answer.expr.approx(digits, &[], limits) {
            Err(error) if *error.kind() == ErrorKind::TooLarge => explain(error.kind()),
            _ => "A converter needs a number".into(),
        };
        return Err(Mistake {
            message,
            span: None,
        });
    }
    Ok(answer)
}

/// Two decimal numbers with a value between them that takes longer to work with.
struct Near {
    ends: [Expr; 2],
    digits: usize,
    limits: Limits,
}

impl Near {
    /// Finds numbers near a value, unless it is a number itself or has no decimal form.
    fn new(value: &Expr, digits: usize, limits: &Limits) -> Option<Self> {
        if matches!(value.view(), Node::Number(_)) {
            return None;
        }
        // The more digits, the rarer it is that the two ends do not round to the same.
        let more = digits + 10;
        let limits = Limits {
            decimal_digits: limits.decimal_digits.max(more),
            ..limits.clone()
        };
        let settings = Settings {
            limits: limits.clone(),
            ..Settings::default()
        };
        let read = |text: &str| parse(text, &limits).ok()?.tidy(&settings).ok();
        let decimal = read(&value.approx(more, &[], &limits).ok()?.to_string())?;
        // The decimal is off by half of its last digit at most, which is less than this part of it.
        let part = |sign: char| read(&format!("1{sign}10^(-{})", more - 1));
        let end = |sign| Expr::product(vec![decimal.clone(), part(sign)?], &limits).ok();
        let ends = [end('-')?, end('+')?];
        Some(Self {
            ends,
            digits,
            limits,
        })
    }

    /// Converts both numbers. If they are the same after rounding, so is the value between them.
    fn convert(&self, from: &Unit, to: &Unit) -> Option<DecimalText> {
        let [low, high] = self.ends.each_ref().map(|end| {
            let converted = from.convert(end, to, &self.limits).ok()?;
            let decimal = converted.approx(self.digits, &[], &self.limits).ok()?;
            Some(decimal.to_string())
        });
        let text = low.filter(|low| Some(low) == high.as_ref())?;
        // The value is not a plain number, so no decimal is known to be exact.
        Some(DecimalText {
            text,
            rounded: true,
        })
    }
}

/// Converts to every unit of a quantity. Other units than the chosen one are left out if their
/// values are past the limits.
pub(super) fn convert(
    value: &Expr,
    pair: Pair,
    angle: AngleUnit,
    digits: usize,
    limits: &Limits,
) -> Result<Converted, Mistake> {
    let answer = convert_one(value, pair, angle, digits, limits)?;
    let units = pair.from.quantity().units().iter();
    let others = units.filter(|unit| **unit != *pair.from && **unit != *pair.to);
    let near = Near::new(value, digits, limits);
    let others = others.filter_map(|unit| {
        let quick = near.as_ref().and_then(|near| near.convert(pair.from, unit));
        let slow = || {
            let expr = pair.from.convert(value, unit, limits).ok()?;
            decimal_form(&expr, digits, limits).ok()
        };
        Some((unit, quick.or_else(slow)?))
    });
    Ok(Converted {
        pair,
        answer,
        others: others.collect(),
    })
}

/// Says in plain words why something cannot be converted.
fn say(problem: Problem) -> Mistake {
    let message = match problem {
        Problem::BelowAbsoluteZero => "Nothing is colder than −273.15 °C".into(),
        Problem::NoRate => "There is no rate for this currency".into(),
        Problem::OtherQuantity => "These units measure different things".into(),
        Problem::Math(error) => explain(error.kind()),
    };
    Mistake {
        message,
        span: None,
    }
}
