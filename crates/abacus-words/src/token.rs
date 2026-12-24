//! Splits a line into parts, and reads numbers.

use crate::{Base, Exact, Kind, Word};
use alloc::vec::Vec;
use core::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operator {
    Times,
    Divide,
    Remainder,
    Plus,
    Minus,
    ShiftLeft,
    ShiftRight,
    /// Fills with zeros, also for signed words.
    LogicalRight,
    RotateLeft,
    RotateRight,
    And,
    Nand,
    Xor,
    Or,
    Nor,
}

impl Operator {
    /// The highest is calculated first.
    pub(crate) fn level(self) -> u32 {
        match self {
            Self::Times | Self::Divide | Self::Remainder => 5,
            Self::Plus | Self::Minus => 4,
            Self::ShiftLeft
            | Self::ShiftRight
            | Self::LogicalRight
            | Self::RotateLeft
            | Self::RotateRight => 3,
            Self::And | Self::Nand => 2,
            Self::Xor => 1,
            Self::Or | Self::Nor => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// A number or a name: letters, digits and `_`.
    Run,
    Operator(Operator),
    Not,
    Open,
    Close,
    Other,
}

pub(crate) type Token = (Part, Range<usize>);

/// Splits a line. Spaces are left out.
pub(crate) fn tokens(line: &str) -> Vec<Token> {
    use Operator::*;
    let mut tokens = Vec::new();
    let mut start = 0;
    while let Some(first) = line[start..].chars().next() {
        let rest = &line[start..];
        let is_in_run = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let (part, length) = if is_in_run(first) {
            let length = rest.find(|c| !is_in_run(c)).unwrap_or(rest.len());
            (word(&rest[..length]), length)
        } else if rest.starts_with(">>>") {
            (Part::Operator(LogicalRight), 3)
        } else if rest.starts_with(">>") {
            (Part::Operator(ShiftRight), 2)
        } else if rest.starts_with("<<") {
            (Part::Operator(ShiftLeft), 2)
        } else {
            let part = match first {
                '×' | '*' | '·' => Part::Operator(Times),
                '÷' | '/' => Part::Operator(Divide),
                '%' => Part::Operator(Remainder),
                '+' => Part::Operator(Plus),
                '-' | '−' => Part::Operator(Minus),
                '&' => Part::Operator(And),
                '|' => Part::Operator(Or),
                '^' => Part::Operator(Xor),
                '~' => Part::Not,
                '(' => Part::Open,
                ')' => Part::Close,
                _ => Part::Other,
            };
            (part, first.len_utf8())
        };
        if !first.is_whitespace() {
            tokens.push((part, start..start + length));
        }
        start += length;
    }
    tokens
}

fn word(run: &str) -> Part {
    let words = [
        ("and", Part::Operator(Operator::And)),
        ("or", Part::Operator(Operator::Or)),
        ("xor", Part::Operator(Operator::Xor)),
        ("nand", Part::Operator(Operator::Nand)),
        ("nor", Part::Operator(Operator::Nor)),
        ("rol", Part::Operator(Operator::RotateLeft)),
        ("ror", Part::Operator(Operator::RotateRight)),
        ("not", Part::Not),
    ];
    let found = words
        .iter()
        .find(|(word, _)| run.eq_ignore_ascii_case(word));
    found.map_or(Part::Run, |(_, part)| *part)
}

/// A number as it is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Number {
    pub(crate) base: Base,
    /// Whether its prefix names the base.
    pub(crate) has_prefix: bool,
    /// `None` if it is past 128 bits.
    pub(crate) value: Option<u128>,
}

/// Why a run is not a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotANumber {
    /// It does not start like one.
    Name,
    /// The character at this place is not a digit of the base.
    Digit(usize, Base),
    /// There is only a prefix.
    NoDigits,
    /// It could be hex or binary.
    Ambiguous,
}

pub(crate) fn number(run: &str, base: Base) -> Result<Number, NotANumber> {
    let prefixes = [Base::Hex, Base::Octal, Base::Binary].into_iter();
    let mut named = prefixes.filter_map(|base| {
        let (start, digits) = run.split_at_checked(2)?;
        (start.eq_ignore_ascii_case(base.prefix())).then_some((base, digits))
    });
    let mut named = named.next_back();
    if base == Base::Hex
        && let Some((Base::Binary, digits)) = named
    {
        // In hex, `0b` is also the start of a number.
        if digits.contains(['0', '1']) && !digits.contains(|c| !matches!(c, '0' | '1' | '_')) {
            return Err(NotANumber::Ambiguous);
        }
        named = None;
    }
    let has_prefix = named.is_some();
    let (base, digits) = named.unwrap_or((base, run));

    let mut value = Some(0_u128);
    let mut has_digits = false;
    for (index, c) in digits.char_indices() {
        if c == '_' && (has_digits || has_prefix) {
            continue;
        }
        let Some(digit) = c.to_digit(base.radix()) else {
            // `FG` is a name, `1G` is not.
            return Err(if run.starts_with(|c: char| c.is_ascii_digit()) {
                NotANumber::Digit(run.len() - digits.len() + index, base)
            } else {
                NotANumber::Name
            });
        };
        has_digits = true;
        value = (value.and_then(|value| value.checked_mul(base.radix().into())))
            .and_then(|value| value.checked_add(digit.into()));
    }
    if !has_digits {
        return Err(NotANumber::NoDigits);
    }
    Ok(Number {
        base,
        has_prefix,
        value,
    })
}

impl Number {
    /// The word it stands for, if it fits. Decimal numbers are values, and a minus sign before
    /// one belongs to it. The others are bits.
    pub(crate) fn word(self, is_negative: bool, kind: Kind) -> Option<Word> {
        let value = self.value?;
        if self.base == Base::Decimal {
            let (word, is_cut) = Word::cut(Exact::new(is_negative, value), kind);
            (!is_cut).then_some(word)
        } else {
            let bits = u64::try_from(value).ok()?;
            let word = Word::from_bits(bits, kind);
            (word.bits() == bits).then_some(word)
        }
    }

    /// Whether a minus sign directly before it belongs to it.
    pub(crate) fn takes_sign(self, kind: Kind) -> bool {
        self.base == Base::Decimal && kind.signed
    }
}

/// The smallest and the largest number of a kind.
pub(crate) fn range(kind: Kind) -> (Word, Word) {
    let highest = 1 << (kind.size.bits() - 1);
    if kind.signed {
        let least = Word::from_bits(highest, kind);
        (least, Word::from_bits(highest - 1, kind))
    } else {
        (Word::from_bits(0, kind), Word::from_bits(u64::MAX, kind))
    }
}
