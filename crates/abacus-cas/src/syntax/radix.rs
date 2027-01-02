//! Whole numbers in other bases, such as `hex(FF)` and `0xFF`.

use crate::{Error, ErrorKind, Limits, Rational};
use alloc::string::String;
use core::ops::Range;

/// A base that whole numbers can be written in, besides 10.
///
/// ```
/// use abacus_cas::Radix;
///
/// assert_eq!(Radix::Hex.form(), "hex(digits)");
/// assert_eq!(Radix::Hex.prefix(), "0x");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radix {
    /// Base 16.
    Hex,
    /// Base 2.
    Binary,
    /// Base 8.
    Octal,
}

impl Radix {
    /// All of them.
    pub const ALL: &'static [Self] = &[Self::Hex, Self::Binary, Self::Octal];

    /// The base as a number.
    pub fn value(self) -> u32 {
        match self {
            Self::Hex => 16,
            Self::Binary => 2,
            Self::Octal => 8,
        }
    }

    /// How many bits one digit has.
    pub(crate) fn bits(self) -> usize {
        match self {
            Self::Hex => 4,
            Self::Binary => 1,
            Self::Octal => 3,
        }
    }

    /// What is written before the brackets with the digits.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hex => "hex",
            Self::Binary => "bin",
            Self::Octal => "oct",
        }
    }

    /// What can stand before the digits instead. Capitals work too.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Hex => "0x",
            Self::Binary => "0b",
            Self::Octal => "0o",
        }
    }

    /// How a number is written with the name.
    pub fn form(self) -> &'static str {
        match self {
            Self::Hex => "hex(digits)",
            Self::Binary => "bin(digits)",
            Self::Octal => "oct(digits)",
        }
    }

    /// What it means, in one short line.
    pub fn help(self) -> &'static str {
        match self {
            Self::Hex => "Whole number from hex digits",
            Self::Binary => "Whole number from binary digits",
            Self::Octal => "Whole number from octal digits",
        }
    }

    /// The word for its digits and numbers: `hex`, `binary` or `octal`.
    pub fn adjective(self) -> &'static str {
        match self {
            Self::Hex => "hex",
            Self::Binary => "binary",
            Self::Octal => "octal",
        }
    }

    pub(super) fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|one| one.name() == name)
    }

    /// The one whose prefix the text starts with.
    fn from_prefix(text: &str) -> Option<Self> {
        let prefix = text.get(..2)?;
        let mut all = Self::ALL.iter().copied();
        all.find(|one| prefix.eq_ignore_ascii_case(one.prefix()))
    }
}

fn is_part(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The length of the number with a prefix that the text starts with. In `0x+1`, there is none.
pub(super) fn prefixed(text: &str) -> Option<usize> {
    Radix::from_prefix(text)?;
    let rest = &text[2..];
    let end = rest.find(|c| !is_part(c)).unwrap_or(rest.len());
    // A point belongs to it, so that the mistake is explained.
    let point = rest[end..].strip_prefix('.');
    let point = point.map_or(0, |rest| {
        1 + rest.find(|c| !is_part(c)).unwrap_or(rest.len())
    });
    (end > 0).then_some(2 + end + point)
}

/// The length of `hex(FF)`, if the text starts with one of these names and a bracket. `None` inside
/// if the bracket is not closed.
pub(super) fn bracketed(text: &str) -> Option<Option<usize>> {
    let (name, rest) = text.split_at_checked(3)?;
    Radix::from_name(name)?;
    let inner = rest.trim_start().strip_prefix('(')?;
    let mut open = 1_usize;
    let close = inner.find(|c| {
        match c {
            '(' => open += 1,
            ')' => open -= 1,
            _ => {}
        }
        open == 0
    });
    Some(close.map(|close| text.len() - inner.len() + close + 1))
}

/// Reads what [`prefixed`] or [`bracketed`] found at a place. `None` if it is another number.
pub(super) fn read(
    text: &str,
    span: &Range<usize>,
    limits: &Limits,
) -> Option<Result<Rational, Error>> {
    let number = &text[span.clone()];
    let prefix = Radix::from_prefix(number);
    let (radix, digits) = match prefix {
        Some(radix) => (radix, span.start + 2..span.end),
        None => {
            let radix = Radix::from_name(number.get(..3)?)?;
            let open = span.start + number.find('(')?;
            (radix, open + 1..span.end - 1)
        }
    };
    let whole = if prefix.is_some() { span } else { &digits };
    let clean = clean(&text[digits.clone()], radix, prefix.is_some());
    let digits = clean.map_err(|(kind, at)| {
        let digit = at.map(|at| digits.start + at..digits.start + at + 1);
        Error::new(kind).with_span(digit.unwrap_or_else(|| whole.clone()))
    });
    Some(digits.and_then(|digits| {
        let value = Rational::from_digits(&digits, radix, limits);
        value.map_err(|error| error.with_span(span.clone()))
    }))
}

/// The digits without what separates them, or what is wrong, and where if that is a single digit.
fn clean(
    digits: &str,
    radix: Radix,
    has_prefix: bool,
) -> Result<String, (ErrorKind, Option<usize>)> {
    let separates = |c: char| c == '_' || c.is_whitespace();
    if digits.chars().all(separates) {
        return Err((ErrorKind::Syntax("digits are missing"), None));
    }
    if digits
        .chars()
        .any(|c| !is_part(c) && !separates(c) && c != '.')
    {
        return Err((ErrorKind::NeedsDigits(radix), None));
    }
    if digits.contains('.') {
        return Err((ErrorKind::NotWhole(radix), None));
    }
    let word = digits.trim();
    let is_word = word.len() > 1 && word.chars().all(|c| c.is_ascii_alphabetic());
    let wrong = digits
        .char_indices()
        .find(|(_, c)| !separates(*c) && !c.is_digit(radix.value()));
    match wrong {
        // It is rather a name than a number with a wrong digit.
        Some(_) if is_word && !has_prefix => Err((ErrorKind::NeedsDigits(radix), None)),
        Some((at, digit)) => Err((ErrorKind::WrongDigit { digit, radix }, Some(at))),
        None => Ok(digits.chars().filter(|c| !separates(*c)).collect()),
    }
}
