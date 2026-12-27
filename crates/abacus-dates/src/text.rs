//! Reading and writing dates.

use crate::{Date, month_name};
use alloc::{format, string::String, vec::Vec};

impl Date {
    /// Reads `2026-12-27`, `27 Dec 2026` or `Dec 27, 2026`, also with the whole name of the month,
    /// and with the right weekday before it. Years have four digits.
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<_> = (text.split(|c: char| c == ',' || c.is_whitespace()))
            .filter(|part| !part.is_empty())
            .collect();
        match parts[..] {
            [date] => {
                // The window shows a real minus sign, and that is what is copied elsewhere.
                let mut parts = date.split(['-', '−']);
                let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
                let date = Self::new(read_year(year)?, read_small(month)?, read_small(day)?);
                date.filter(|_| parts.next().is_none())
            }
            [first, second, year] => {
                let (month, day) = match read_month(second) {
                    Some(month) => (month, first),
                    None => (read_month(first)?, second),
                };
                Self::new(read_year(year)?, month, read_small(day)?)
            }
            [weekday, ref rest @ ..] if matches!(rest.len(), 1 | 3) => {
                let date = Self::read(&rest.join(" "))?;
                let is_right = weekday.eq_ignore_ascii_case(date.weekday().name());
                is_right.then_some(date)
            }
            _ => None,
        }
    }

    /// The date as `27 Dec 2026`.
    pub fn short(self) -> String {
        let month = month_name(self.month());
        let month = month.get(..3).unwrap_or(month);
        format!("{} {month} {:04}", self.day(), self.year())
    }

    /// The date as `Sunday, 27 December 2026`.
    pub fn long(self) -> String {
        let (weekday, month) = (self.weekday().name(), month_name(self.month()));
        format!("{weekday}, {} {month} {:04}", self.day(), self.year())
    }
}

fn is_digits(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Two digits could mean another century.
fn read_year(text: &str) -> Option<u16> {
    let is_year = text.len() == 4 && is_digits(text);
    text.parse().ok().filter(|_| is_year)
}

/// Reads a day, or a month as a number.
fn read_small(text: &str) -> Option<u8> {
    let is_small = text.len() <= 2 && is_digits(text);
    text.parse().ok().filter(|_| is_small)
}

fn read_month(text: &str) -> Option<u8> {
    (1..=12).find(|&month| {
        let name = month_name(month);
        name.eq_ignore_ascii_case(text)
            || (name.get(..3)).is_some_and(|short| short.eq_ignore_ascii_case(text))
    })
}
