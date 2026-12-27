//! The forms of the date calculator.

use super::Line;
use abacus_dates::{Date, Difference, Moved, Span, month_name};

/// How many characters of something that is no date or amount are kept.
const LONGEST: usize = 40;
/// How many digits an amount can have.
const DIGITS: usize = 7;

const NO_DATE: &str = "Write a date as 2026-12-27 or 27 Dec 2026";
const NO_AMOUNT: &str = "Write a whole number of up to 7 digits";
const NO_YEAR: &str = "The years go from 1 to 9999";
const EARLY: &str = "Counted with today's calendar, which began in 1582";

/// What the date calculator answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// How long it is between two dates.
    #[default]
    Difference,
    /// Which date is some time before or after another.
    Add,
}

/// A field for a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateField {
    /// The first date of a difference.
    From,
    /// The second one.
    To,
    /// The date that something is added to.
    Start,
}

/// A part of the time that is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Whole years.
    Years,
    /// Whole months.
    Months,
    /// Days.
    Days,
}

/// A change to the forms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatesAction {
    /// Tells which day it is. Fields that were never changed get it too.
    Today(Date),
    /// Chooses the form.
    Form(Form),
    /// Writes in a field.
    Write(DateField, String),
    /// Sets a field.
    Set(DateField, Date),
    /// Writes an amount.
    Amount(Part, String),
    /// Whether the time is subtracted.
    Subtract(bool),
}

/// The answer of a form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DatesAnswer {
    /// The date, or the time in years, months and days.
    pub main: String,
    /// The time in days alone, if that says more.
    pub days: Option<u32>,
    /// What one should know about it.
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
enum Written {
    /// Nobody has changed it.
    Today,
    Date(Date),
    /// Something that is no date.
    Text(String),
}

/// The state of both forms.
#[derive(Clone, Debug)]
pub struct Dates {
    today: Date,
    form: Form,
    /// In the order of [`DateField`].
    fields: [Written; 3],
    /// In the order of [`Part`].
    amounts: [String; 3],
    is_subtracting: bool,
    /// There is none in this mode, so it stays empty.
    pub(super) line: Line,
}

impl Default for Dates {
    fn default() -> Self {
        Self {
            // The window tells the real one.
            today: Date::new(2000, 1, 1).unwrap_or(Date::MIN),
            form: Form::default(),
            fields: [Written::Today, Written::Today, Written::Today],
            amounts: Default::default(),
            is_subtracting: false,
            line: Line::default(),
        }
    }
}

impl Dates {
    /// Which day it is.
    pub fn today(&self) -> Date {
        self.today
    }

    /// The chosen form.
    pub fn form(&self) -> Form {
        self.form
    }

    /// What a field shows: the date in its usual form, or else what was written.
    pub fn text(&self, field: DateField) -> String {
        match &self.fields[field as usize] {
            Written::Today => self.today.short(),
            Written::Date(date) => date.short(),
            Written::Text(text) => text.clone(),
        }
    }

    /// The date in a field.
    pub fn date(&self, field: DateField) -> Option<Date> {
        match &self.fields[field as usize] {
            Written::Today => Some(self.today),
            Written::Date(date) => Some(*date),
            Written::Text(_) => None,
        }
    }

    /// An amount as it was written, without the spaces around it.
    pub fn amount(&self, part: Part) -> &str {
        &self.amounts[part as usize]
    }

    /// The number of an amount. An empty one is 0.
    pub fn number(&self, part: Part) -> Option<u32> {
        let text = self.amount(part);
        // Rust would also read a sign.
        let is_number = text.len() <= DIGITS && text.bytes().all(|byte| byte.is_ascii_digit());
        match text {
            "" => Some(0),
            text => text.parse().ok().filter(|_| is_number),
        }
    }

    /// Whether the time is subtracted.
    pub fn is_subtracting(&self) -> bool {
        self.is_subtracting
    }

    pub(super) fn act(&mut self, action: DatesAction) {
        match action {
            DatesAction::Today(date) => self.today = date,
            DatesAction::Form(form) => self.form = form,
            DatesAction::Write(field, text) => {
                self.fields[field as usize] = match Date::read(&text) {
                    Some(date) => Written::Date(date),
                    None => Written::Text(text.chars().take(LONGEST).collect()),
                };
            }
            DatesAction::Set(field, date) => self.fields[field as usize] = Written::Date(date),
            DatesAction::Amount(part, text) => {
                // More than fits is no number, so cutting it does not make one.
                self.amounts[part as usize] = text.trim().chars().take(LONGEST).collect();
            }
            DatesAction::Subtract(is_subtracting) => self.is_subtracting = is_subtracting,
        }
    }

    /// The answer, or why there is none.
    pub fn answer(&self) -> Result<DatesAnswer, &'static str> {
        let date = |field| self.date(field).ok_or(NO_DATE);
        match self.form {
            Form::Difference => {
                let (from, to) = (date(DateField::From)?, date(DateField::To)?);
                let Difference {
                    span,
                    days,
                    missing,
                } = from.until(to);
                Ok(DatesAnswer {
                    main: written(span),
                    days: (span.days != days).then_some(days),
                    notes: notes(missing, from.min(to)),
                })
            }
            Form::Add => {
                let start = date(DateField::Start)?;
                let amount = |part| self.number(part).ok_or(NO_AMOUNT);
                let span = Span {
                    years: amount(Part::Years)?,
                    months: amount(Part::Months)?,
                    days: amount(Part::Days)?,
                };
                let moved = if self.is_subtracting {
                    start.before(span)
                } else {
                    start.after(span)
                };
                let Moved { date, missing } = moved.ok_or(NO_YEAR)?;
                Ok(DatesAnswer {
                    main: date.long(),
                    days: None,
                    notes: notes(missing, start.min(date)),
                })
            }
        }
    }
}

fn written(span: Span) -> String {
    let parts = [
        (span.years, "year"),
        (span.months, "month"),
        (span.days, "day"),
    ];
    let parts = parts.into_iter().filter(|(count, _)| *count > 0);
    let parts: Vec<_> = parts
        .map(|(count, name)| format!("{count} {name}{}", if count == 1 { "" } else { "s" }))
        .collect();
    if parts.is_empty() {
        "Same date".into()
    } else {
        parts.join(", ")
    }
}

fn notes(missing: Option<(u8, u8)>, first: Date) -> Vec<String> {
    let missing = missing.map(|(month, day)| {
        // Only February has a day that comes and goes.
        let this = if day == 29 { "This " } else { "" };
        format!("{this}{} has no day {day}", month_name(month))
    });
    let early = (first < Date::GREGORIAN).then(|| EARLY.to_string());
    missing.into_iter().chain(early).collect()
}
