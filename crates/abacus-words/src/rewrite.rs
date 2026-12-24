//! Changes the base that a line is written in.

use crate::token::{self, Number, Operator, Part, Token};
use crate::word::digits;
use crate::{Base, Kind};
use alloc::{format, string::String, vec::Vec};
use core::ops::Range;

/// Writes the numbers of a line in another base, so that it keeps its meaning. Numbers with a
/// prefix, names and everything else stay, and the line may be unfinished.
///
/// A number that does not fit the word still does not fit afterwards, or is written with the bits
/// it would have. [`repaired`] finds the latter.
pub fn rewrite(line: &str, from: Base, to: Base, kind: Kind) -> String {
    if from == to {
        return line.into();
    }
    let tokens = token::tokens(line);
    let part = |index: Option<usize>| index.and_then(|i| tokens.get(i)).map(|(part, _)| *part);
    let mut new = String::new();
    let mut copied = 0;
    for (index, (_, span)) in tokens.iter().enumerate() {
        let run = &line[span.clone()];
        let is_run = part(Some(index)) == Some(Part::Run);
        let Some(number) = is_run.then(|| token::number(run, from).ok()).flatten() else {
            continue;
        };
        let sign = sign_of(&tokens, index).filter(|_| number.takes_sign(kind));
        let first = sign.unwrap_or(index);
        let Some(text) = write(run, number, sign.is_some(), to, kind) else {
            continue;
        };
        let is_enclosed = part(first.checked_sub(1)) == Some(Part::Open)
            && part(Some(index + 1)) == Some(Part::Close);
        let start = tokens[first].1.start;
        new.push_str(&line[copied..start]);
        if new.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            // The minus sign kept it apart from a word.
            new.push(' ');
        }
        if text.starts_with('-') && !is_enclosed {
            new.push_str(&format!("({text})"));
        } else {
            new.push_str(&text);
        }
        copied = span.end;
    }
    new.push_str(&line[copied..]);
    new
}

/// Compares a line with what [`rewrite`] made of it. Returns the first number that was a mistake and
/// has a value now, such as `200` in signed 8 bits after it became `C8`: its place in the old and in
/// the new line.
pub fn repaired(
    (old, from): (&str, Base),
    (new, to): (&str, Base),
    kind: Kind,
) -> Option<(Range<usize>, Range<usize>)> {
    // The runs stay in order. Only signs and brackets change.
    let runs = |line, base| {
        let tokens = token::tokens(line);
        let runs = (0..tokens.len()).filter(|index| tokens[*index].0 == Part::Run);
        let runs = runs.map(|index| {
            let span = tokens[index].1.clone();
            let number = token::number(&line[span.clone()], base).ok();
            let has_prefix = number.is_some_and(|number| number.has_prefix);
            let word = number.and_then(|number| {
                let sign = sign_of(&tokens, index).filter(|_| number.takes_sign(kind));
                number.word(sign.is_some(), kind)
            });
            (span, has_prefix, word.is_some())
        });
        runs.collect::<Vec<_>>()
    };
    let pairs = runs(old, from).into_iter().zip(runs(new, to));
    // A prefix names the value, so it cannot change.
    let mut pairs = pairs.filter(|(old, new)| !old.1 && !new.1 && !old.2 && new.2);
    pairs.next().map(|(old, new)| (old.0, new.0))
}

/// The minus sign directly before a token, unless it subtracts.
fn sign_of(tokens: &[Token], index: usize) -> Option<usize> {
    let sign = index.checked_sub(1)?;
    let before = sign.checked_sub(1).map(|before| tokens[before].0);
    let subtracts = matches!(before, Some(Part::Run | Part::Close));
    (tokens[sign].0 == Part::Operator(Operator::Minus) && !subtracts).then_some(sign)
}

/// Writes one number. `None` leaves it as it is.
fn write(run: &str, number: Number, is_negative: bool, to: Base, kind: Kind) -> Option<String> {
    // In hex, `0b` would be ambiguous.
    if number.has_prefix && !(number.base == Base::Binary && to == Base::Hex) {
        return None;
    }
    if let Some(word) = number.word(is_negative, kind) {
        return Some(word.to_text(to));
    }
    let value = number.value?;
    if number.base != Base::Decimal {
        return Some(match to {
            _ if number.has_prefix => digits(value, to),
            _ => format!("{}{run}", number.base.prefix()),
        });
    }
    let bits = match u64::try_from(value) {
        _ if !is_negative => value,
        Ok(value) if value <= 1 << 63 => value.wrapping_neg().into(),
        _ => value.wrapping_neg(),
    };
    Some(digits(bits, to))
}
