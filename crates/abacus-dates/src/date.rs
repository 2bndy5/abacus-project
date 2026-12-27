//! Dates, and the time between them.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The days of a month, or 0 if there is no such month.
pub fn days_in(year: u16, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    }
}

/// The English name of a month. It is empty if there is no such month.
pub fn month_name(month: u8) -> &'static str {
    let index = usize::from(month).checked_sub(1);
    index
        .and_then(|index| MONTHS.get(index))
        .copied()
        .unwrap_or_default()
}

fn is_leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// The days before a year, counted from the year 1.
fn days_before(year: u16) -> u32 {
    let years = u32::from(year).saturating_sub(1);
    365 * years + years / 4 - years / 100 + years / 400
}

/// A day of the Gregorian calendar, in the years 1 to 9999.
// The order of the parts makes earlier days smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// The first day of the week, as in ISO 8601.
    Monday,
    /// The day after Monday.
    Tuesday,
    /// The day after Tuesday.
    Wednesday,
    /// The day after Wednesday.
    Thursday,
    /// The day after Thursday.
    Friday,
    /// The day after Friday.
    Saturday,
    /// The last day of the week.
    Sunday,
}

impl Weekday {
    /// All of them in order.
    pub const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    /// The English name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Monday => "Monday",
            Self::Tuesday => "Tuesday",
            Self::Wednesday => "Wednesday",
            Self::Thursday => "Thursday",
            Self::Friday => "Friday",
            Self::Saturday => "Saturday",
            Self::Sunday => "Sunday",
        }
    }
}

/// A time in parts that differ in length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    /// Whole years.
    pub years: u32,
    /// Whole months.
    pub months: u32,
    /// Days.
    pub days: u32,
}

/// The end of a calculation with a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The date.
    pub date: Date,
    /// A month on the way, and the day that it does not have. Its last day was taken instead.
    pub missing: Option<(u8, u8)>,
}

/// The time between two dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    /// In years, up to 11 months, and days. Added to the earlier date, it gives the later one.
    pub span: Span,
    /// In days alone.
    pub days: u32,
    /// As in [`Moved`], on the way from the earlier date to the later one.
    pub missing: Option<(u8, u8)>,
}

impl Date {
    /// The first day that there is.
    pub const MIN: Self = Self {
        year: 1,
        month: 1,
        day: 1,
    };
    /// The last day that there is.
    pub const MAX: Self = Self {
        year: 9999,
        month: 12,
        day: 31,
    };
    /// The first day on which this calendar was used.
    pub const GREGORIAN: Self = Self {
        year: 1582,
        month: 10,
        day: 15,
    };

    /// A date, if there is such a day.
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let is_year = (Self::MIN.year..=Self::MAX.year).contains(&year);
        let is_day = (1..=days_in(year, month)).contains(&day);
        (is_year && is_day).then_some(Self { year, month, day })
    }

    /// The year, from 1 to 9999.
    pub fn year(self) -> u16 {
        self.year
    }

    /// The month, from 1 to 12.
    pub fn month(self) -> u8 {
        self.month
    }

    /// The day of the month, from 1.
    pub fn day(self) -> u8 {
        self.day
    }

    /// The days since the first one that there is.
    pub fn number(self) -> u32 {
        let months = (1..self.month).map(|month| u32::from(days_in(self.year, month)));
        days_before(self.year) + months.sum::<u32>() + u32::from(self.day) - 1
    }

    /// The date with this number of days before it.
    pub fn from_number(number: u32) -> Option<Self> {
        if number > Self::MAX.number() {
            return None;
        }
        // Years are at most 366 days, so this is the year or an earlier one.
        let mut year = u16::try_from(number / 366 + 1).ok()?;
        // Off by about 20 years at the end, since most years are shorter.
        while days_before(year + 1) <= number {
            year += 1;
        }
        let mut left = number - days_before(year);
        for month in 1..=12 {
            let days = u32::from(days_in(year, month));
            if left < days {
                return Self::new(year, month, u8::try_from(left + 1).ok()?);
            }
            left -= days;
        }
        None
    }

    /// The day of the week.
    pub fn weekday(self) -> Weekday {
        // The first day of the calendar is a Monday.
        Weekday::ALL[self.number() as usize % 7]
    }

    /// The date some time later: first the years and months, then the days. There is none after
    /// the year 9999.
    pub fn after(self, span: Span) -> Option<Moved> {
        let months = self.months().checked_add(months_of(span)?)?;
        let moved = self.in_month(months)?;
        let number = moved.date.number().checked_add(span.days)?;
        Some(Moved {
            date: Self::from_number(number)?,
            ..moved
        })
    }

    /// The date some time earlier: first the years and months, then the days. There is none before
    /// the year 1.
    pub fn before(self, span: Span) -> Option<Moved> {
        let months = self.months().checked_sub(months_of(span)?)?;
        let moved = self.in_month(months)?;
        let number = moved.date.number().checked_sub(span.days)?;
        Some(Moved {
            date: Self::from_number(number)?,
            ..moved
        })
    }

    /// The time to another date, or from it if that is earlier. Only one of the two days counts.
    pub fn until(self, other: Self) -> Difference {
        let (from, to) = (self.min(other), self.max(other));
        let most = to.months() - from.months();
        // The last month may not be whole.
        let moved = [most, most.saturating_sub(1)].map(|months| {
            let moved = from.in_month(from.months() + months)?;
            (moved.date <= to).then_some((months, moved))
        });
        let start = Moved {
            date: from,
            missing: None,
        };
        let (months, moved) = moved.into_iter().flatten().next().unwrap_or((0, start));
        Difference {
            span: Span {
                years: months / 12,
                months: months % 12,
                days: to.number() - moved.date.number(),
            },
            days: to.number() - from.number(),
            missing: moved.missing,
        }
    }

    /// The months since the first one that there is.
    fn months(self) -> u32 {
        12 * (u32::from(self.year) - 1) + u32::from(self.month) - 1
    }

    /// The same day in the month with this number, or its last day.
    fn in_month(self, months: u32) -> Option<Moved> {
        let year = u16::try_from(months / 12 + 1).ok()?;
        let month = u8::try_from(months % 12 + 1).ok()?;
        let day = self.day.min(days_in(year, month));
        Some(Moved {
            date: Self::new(year, month, day)?,
            missing: (day < self.day).then_some((month, self.day)),
        })
    }
}

fn months_of(span: Span) -> Option<u32> {
    span.years.checked_mul(12)?.checked_add(span.months)
}
