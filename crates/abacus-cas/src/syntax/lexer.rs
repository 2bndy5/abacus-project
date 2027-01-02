//! Splitting text into tokens.

use super::radix;
use crate::{Error, ErrorKind};
use core::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Token {
    Number,
    /// A number in another base with its brackets, such as `hex(FF)`.
    Digits,
    Name,
    Plus,
    Minus,
    Times,
    Divide,
    Caret,
    Bang,
    Percent,
    Root,
    Pi,
    Open,
    Close,
    Comma,
    End,
}

/// Whether `text` could be the name of a variable or function.
pub(crate) fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic()) && name_length(text) == text.len()
}

fn name_length(text: &str) -> usize {
    text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .unwrap_or(text.len())
}

fn digits(text: &str) -> usize {
    text.find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len())
}

/// The length of the number `text` starts with, including an exponent only if it has digits.
fn number_length(text: &str) -> usize {
    let mut end = digits(text);
    if text[end..].starts_with('.') {
        end += 1 + digits(&text[end + 1..]);
    }
    if let Some(rest) = text[end..].strip_prefix(['e', 'E']) {
        let sign = usize::from(rest.starts_with(['+', '-']));
        let count = digits(&rest[sign..]);
        if count > 0 {
            end += 1 + sign + count;
        }
    }
    end
}

/// Reads the token at or after `position`.
pub(super) fn next(text: &str, position: usize) -> Result<(Token, Range<usize>), Error> {
    let rest = text[position..].trim_start();
    let start = text.len() - rest.len();
    let Some(first) = rest.chars().next() else {
        return Ok((Token::End, start..start));
    };
    if let Some(length) = radix::bracketed(rest) {
        let Some(length) = length else {
            let kind = ErrorKind::Syntax("expected `)`");
            return Err(Error::new(kind).with_span(text.len()..text.len()));
        };
        return Ok((Token::Digits, start..start + length));
    }
    if let Some(length) = radix::prefixed(rest) {
        return Ok((Token::Number, start..start + length));
    }
    let (token, length) = match first {
        '0'..='9' | '.' => {
            let length = number_length(rest);
            if first == '.' && digits(&rest[1..]) == 0 {
                let kind = ErrorKind::Syntax("a decimal point needs a digit");
                return Err(Error::new(kind).with_span(start..start + 1));
            }
            if rest[length..].starts_with('.') {
                let at = start + length;
                let kind = ErrorKind::Syntax("a number can only have one decimal point");
                return Err(Error::new(kind).with_span(at..at + 1));
            }
            (Token::Number, length)
        }
        c if c.is_ascii_alphabetic() => (Token::Name, name_length(rest)),
        '+' => (Token::Plus, 1),
        '-' | '−' => (Token::Minus, first.len_utf8()),
        '*' | '×' | '·' => (Token::Times, first.len_utf8()),
        '/' | '÷' => (Token::Divide, first.len_utf8()),
        '^' => (Token::Caret, 1),
        '!' => (Token::Bang, 1),
        '%' => (Token::Percent, 1),
        '√' => (Token::Root, first.len_utf8()),
        'π' => (Token::Pi, first.len_utf8()),
        '(' => (Token::Open, 1),
        ')' => (Token::Close, 1),
        ',' => (Token::Comma, 1),
        _ => {
            let kind = ErrorKind::Syntax("unexpected character");
            return Err(Error::new(kind).with_span(start..start + first.len_utf8()));
        }
    };
    Ok((token, start..start + length))
}
