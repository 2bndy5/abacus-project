//! Numbers with ten honest digits.

use abacus_cas::{Expr, Limits, Node, Settings, parse};
use alloc::{
    format,
    string::{String, ToString},
};

/// The digits that are shown.
pub(crate) const DIGITS: usize = 10;

/// A number as it can be shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Number {
    /// The nearest `f64`.
    pub value: f64,
    /// At most ten digits. A `…` follows them if the number is not exactly this.
    pub text: String,
    /// Whether digits are missing.
    pub rounded: bool,
}

impl Number {
    /// The value of an expression without variables, or `None` if it has none.
    pub(crate) fn of(expr: &Expr) -> Option<Self> {
        let decimal = expr.approx(20, &[], &Limits::DEFAULT).ok()?;
        let text = expr.approx(DIGITS, &[], &Limits::DEFAULT).ok()?.to_string();
        let value = decimal.to_f64();
        // Tiny numbers are 0 as an `f64`, but not in the text.
        if text == "0" || is_exactly(expr, &text) {
            return Some(Self {
                value,
                text,
                rounded: false,
            });
        }
        Some(Self {
            value,
            text: mark(&text, DIGITS),
            rounded: true,
        })
    }

    /// Whether this cannot be told from zero, not even with many digits.
    pub(crate) fn is_zero(&self) -> bool {
        self.text == "0"
    }

    /// A number of which only some digits are known.
    pub(crate) fn rounded(value: f64, digits: usize) -> Option<Self> {
        let known = Self::of(&exactly(value)?)?;
        let shown = exactly(value)?.approx(digits.min(DIGITS), &[], &Limits::DEFAULT);
        Some(Self {
            text: mark(&shown.ok()?.to_string(), digits.min(DIGITS)),
            rounded: true,
            ..known
        })
    }
}

fn is_exactly(expr: &Expr, text: &str) -> bool {
    matches!(expr.view(), Node::Number(_)) && read(text).as_ref() == Some(expr)
}

fn read(text: &str) -> Option<Expr> {
    let typed = parse(text, &Limits::DEFAULT).ok()?;
    typed.tidy(&Settings::default()).ok()
}

/// The shortest decimal that is this `f64`, as an exact number: 0.1 becomes 1/10.
pub(crate) fn exactly(value: f64) -> Option<Expr> {
    if !value.is_finite() {
        return None;
    }
    read(&format!("{value:e}"))
}

/// Fills up to `digits` digits and adds the mark, before any exponent.
fn mark(text: &str, digits: usize) -> String {
    let (number, exponent) = match text.find('e') {
        Some(at) => text.split_at(at),
        None => (text, ""),
    };
    let mut number = String::from(number);
    let significant = number.trim_start_matches(['-', '0', '.']);
    let mut count = significant.bytes().filter(u8::is_ascii_digit).count();
    // Zero has no other digit than itself.
    count = count.max(1);
    if count < digits && !number.contains('.') {
        number.push('.');
    }
    while count < digits {
        number.push('0');
        count += 1;
    }
    number.push('…');
    number + exponent
}
