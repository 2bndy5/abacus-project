//! Showing whole answers in hex, octal and binary: `1000 to hex`.

use super::{
    Answer, ExactEntry, Mistake, Mode, Session, Shown,
    line::{self, Kind},
    names,
};
use abacus_cas::{Limits, Node, Radix, Rational};
use std::ops::Range;

/// Longer forms are no help, and only make the list long.
const MOST_DIGITS: usize = 200;

/// What the end of a line asks for, such as `to hex`.
pub(super) struct Target {
    pub radix: Radix,
    /// Where it is.
    pub span: Range<usize>,
}

/// What the end of a line asks for.
pub(super) fn target(line: &str) -> Option<Target> {
    let text = line.trim_end();
    let mut all = Radix::ALL.iter();
    let radix = *all.find(|radix| text.ends_with(radix.name()))?;
    let before = &text[..text.len() - radix.name().len()];
    let start = before_to(before)?;
    Some(Target {
        radix,
        span: start..text.len(),
    })
}

/// Where the word `to` is, if the text ends with it and a space. Another name can end in `to` too,
/// but a decimal number can stand directly before it.
pub(super) fn before_to(text: &str) -> Option<usize> {
    let word = text.trim_end();
    let before = word
        .strip_suffix("to")
        .filter(|_| word.len() < text.len())?;
    let is_part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let run = &before[before.trim_end_matches(is_part).len()..];
    run.bytes()
        .all(|c| c.is_ascii_digit())
        .then_some(before.len())
}

/// Whether a text is the start of `hex`, `bin` or `oct`.
pub(super) fn starts_name(text: &str) -> bool {
    !text.is_empty() && Radix::ALL.iter().any(|one| one.name().starts_with(text))
}

/// A line without what its end asks for.
pub(super) fn without_target(line: &str) -> &str {
    target(line).map_or(line, |target| &line[..target.span.start])
}

/// The number on the screen, if it is a whole one. Angles are in their unit.
fn whole(answer: &Answer) -> Option<Rational> {
    let shown = answer.expr.for_angles(answer.angle, &Limits::SMALL).ok()?;
    match shown.view() {
        Node::Number(number) if number.is_integer() => Some(number.clone()),
        _ => None,
    }
}

/// Whether an answer can be shown as the end of its line asks for.
pub(super) fn check(target: &Target, answer: &Answer) -> Result<(), Mistake> {
    let kind = target.radix.adjective();
    let message = match whole(answer) {
        None => format!("Only a whole number can be shown in {kind}"),
        Some(number) if number.digits_in(target.radix, MOST_DIGITS).is_none() => {
            format!("The answer is too long to show in {kind}")
        }
        Some(_) => return Ok(()),
    };
    Err(Mistake {
        message,
        span: Some(target.span.clone()),
    })
}

/// The first number of a line that is in another base, and whether it has a prefix.
fn first_base(line: &str) -> Option<(Radix, bool)> {
    let tokens = line::tokens(line);
    let mut all = tokens
        .iter()
        .enumerate()
        .filter_map(|(index, (kind, range))| {
            let text = &line[range.clone()];
            let mut bases = Radix::ALL.iter();
            match kind {
                Kind::Number => {
                    let prefix = text.get(..2)?;
                    let radix = bases.find(|one| prefix.eq_ignore_ascii_case(one.prefix()))?;
                    // In `hex(0b)`, these are digits.
                    let is_inside = index >= 2 && is_base(&line[tokens[index - 2].1.clone()]);
                    (!is_inside).then_some((*radix, true))
                }
                Kind::Name => {
                    let radix = bases.find(|one| one.name() == text)?;
                    Some((*radix, false))
                }
                _ => None,
            }
        });
    all.next()
}

fn is_base(name: &str) -> bool {
    Radix::ALL.iter().any(|one| one.name() == name)
}

/// The answer as `hex(100)` or `0x100`, if its line has such a number or asks for it.
fn form(line: &str, answer: &Answer) -> Option<String> {
    if names::defines_function(line) {
        return None;
    }
    let first = first_base(without_target(line));
    let radix = match target(line) {
        Some(target) => target.radix,
        None => first?.0,
    };
    let digits = whole(answer)?.digits_in(radix, MOST_DIGITS)?;
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", &*digits),
    };
    let has_prefix = first.is_some_and(|(_, has_prefix)| has_prefix);
    Some(if has_prefix {
        format!("{sign}{}{digits}", radix.prefix())
    } else {
        format!("{sign}{}({digits})", radix.name())
    })
}

impl ExactEntry {
    /// The answer in another base, as it can be typed, if the line has a number in one or asks for
    /// it.
    pub fn in_base(&self) -> Option<String> {
        form(&self.line, &self.answer).filter(|_| self.converted.is_none())
    }
}

impl Session {
    /// The shown answer in another base, as it can be typed, if the line has a number in one or
    /// asks for it. There is none while the value of a closed bracket is shown.
    pub fn in_base(&self) -> Option<String> {
        let has_one = matches!(self.mode, Mode::Repl | Mode::Standard | Mode::Scientific);
        let answer = match &self.shown {
            Shown::Final(answer) | Shown::Preview(answer) if has_one => answer,
            _ => return None,
        };
        if self.closed.is_some() {
            return None;
        }
        form(self.line.text(), answer)
    }
}
