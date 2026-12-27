//! The units of the converter.

use super::answer::{decimal_form, explain, with_decimal};
use super::rates::{amount, is_money};
use super::{Answer, DecimalText, Mistake, Quantity, RateTable, RatesFrom, Unit, Value};
use abacus_cas::{AngleUnit, Error, ErrorKind, Expr, Limits, Node, Settings, parse};
use abacus_units::{Problem, Rates};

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
    /// The rates that were used, if these are currencies.
    pub rates: Option<RatesFrom>,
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

/// Writes a value in the way of its unit.
fn written_in(
    unit: &Unit,
    value: &Expr,
    digits: usize,
    limits: &Limits,
) -> Result<DecimalText, Error> {
    if unit.quantity() == Quantity::Currency {
        amount(value, unit, digits, limits)
    } else {
        decimal_form(value, digits, limits)
    }
}

/// Converts to one unit.
fn convert_one(
    value: &Expr,
    pair: Pair,
    rates: &Rates,
    angle: AngleUnit,
    digits: usize,
    limits: &Limits,
) -> Result<Answer, Mistake> {
    let say = |problem| say(problem, rates);
    let expr = pair.from.convert_with(value, pair.to, rates, limits);
    let expr = expr.map_err(say)?;
    let value = Value {
        expr,
        is_decimal: true,
    };
    let decimal = written_in(pair.to, &value.expr, digits, limits);
    let answer = with_decimal(value, angle, decimal, limits).map_err(Problem::Math);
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
    fn convert(&self, from: &Unit, to: &Unit, rates: &Rates) -> Option<DecimalText> {
        let [low, high] = self.ends.each_ref().map(|end| {
            let converted = from.convert_with(end, to, rates, &self.limits).ok()?;
            if to.quantity() == Quantity::Currency {
                return Some(amount(&converted, to, self.digits, &self.limits).ok()?.text);
            }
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
    table: Option<&RateTable>,
    angle: AngleUnit,
    digits: usize,
    limits: &Limits,
) -> Result<Converted, Mistake> {
    let none = Rates::default();
    let rates = table.map_or(&none, |table| &table.rates);
    let answer = convert_one(value, pair, rates, angle, digits, limits)?;
    let units = pair.from.quantity().units().iter();
    let others = units.filter(|unit| **unit != *pair.from && **unit != *pair.to);
    let near = Near::new(value, digits, limits);
    let others = others.filter_map(|unit| {
        let quick = near
            .as_ref()
            .and_then(|near| near.convert(pair.from, unit, rates));
        let slow = || {
            let expr = pair.from.convert_with(value, unit, rates, limits).ok()?;
            written_in(unit, &expr, digits, limits).ok()
        };
        Some((unit, quick.or_else(slow)?))
    });
    Ok(Converted {
        pair,
        answer,
        others: others.collect(),
        rates: (table.filter(|_| is_money(pair))).map(|table| table.from),
    })
}

/// Says in plain words why something cannot be converted.
fn say(problem: Problem, rates: &Rates) -> Mistake {
    let message = match problem {
        Problem::BelowAbsoluteZero => "Nothing is colder than −273.15 °C".into(),
        Problem::NoRate if rates.is_empty() => "There are no exchange rates yet".into(),
        Problem::NoRate => "There is no rate for this currency".into(),
        Problem::OtherQuantity => "These units measure different things".into(),
        Problem::Math(error) => explain(error.kind()),
    };
    Mistake {
        message,
        span: None,
    }
}
