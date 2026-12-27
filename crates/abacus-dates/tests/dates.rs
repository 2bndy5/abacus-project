//! The calendar, compared with known dates.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus_dates::{Date, Span, Weekday, days_in, month_name};

fn date(text: &str) -> Date {
    Date::read(text).unwrap()
}

fn span(years: u32, months: u32, days: u32) -> Span {
    Span {
        years,
        months,
        days,
    }
}

#[test]
fn weekdays_are_those_of_the_calendar() {
    for (day, weekday) in [
        ("2026-12-27", Weekday::Sunday),
        ("2000-01-01", Weekday::Saturday),
        ("1970-01-01", Weekday::Thursday),
        ("1582-10-15", Weekday::Friday),
        ("0001-01-01", Weekday::Monday),
    ] {
        assert_eq!(date(day).weekday(), weekday, "{day}");
    }
    assert_eq!(Weekday::Wednesday.name(), "Wednesday");
}

#[test]
fn days_are_numbered_from_the_first_one() {
    assert_eq!(Date::MIN.number(), 0);
    assert_eq!(date("1970-01-01").number(), 719_162);
    assert_eq!(Date::from_number(719_162), Some(date("1970-01-01")));
    let last = Date::MAX.number();
    assert_eq!(Date::from_number(last), Some(Date::MAX));
    assert_eq!(Date::from_number(last + 1), None);
    assert_eq!(Date::from_number(u32::MAX), None);
}

#[test]
fn only_days_of_the_calendar_exist() {
    for (year, days) in [(1900, 28), (2000, 29), (2024, 29), (2026, 28)] {
        assert_eq!(days_in(year, 2), days, "{year}");
        assert_eq!(Date::new(year, 2, 29).is_some(), days == 29, "{year}");
    }
    for (year, month, day) in [(0, 1, 1), (10_000, 1, 1), (2026, 0, 1), (2026, 13, 1)] {
        assert_eq!(Date::new(year, month, day), None);
    }
    assert_eq!(
        (Date::new(2026, 4, 31), Date::new(2026, 4, 0)),
        (None, None)
    );
    assert_eq!((days_in(2026, 0), days_in(2026, 13)), (0, 0));
    assert_eq!(
        (month_name(12), month_name(0), month_name(13)),
        ("December", "", "")
    );
    assert_eq!(Date::GREGORIAN, date("1582-10-15"));
}

#[test]
fn the_time_between_two_dates() {
    for (from, to, parts, days, missing) in [
        ("2026-12-27", "2027-03-01", span(0, 2, 2), 64, None),
        ("2027-01-31", "2027-02-28", span(0, 1, 0), 28, Some((2, 31))),
        ("2027-01-31", "2027-03-01", span(0, 1, 1), 29, Some((2, 31))),
        (
            "2024-02-29",
            "2025-02-28",
            span(1, 0, 0),
            365,
            Some((2, 29)),
        ),
        ("2026-12-27", "2026-12-27", span(0, 0, 0), 0, None),
        ("2025-12-31", "2026-01-01", span(0, 0, 1), 1, None),
        (
            "0001-01-01",
            "9999-12-31",
            span(9998, 11, 30),
            3_652_058,
            None,
        ),
    ] {
        for (a, b) in [(from, to), (to, from)] {
            let found = date(a).until(date(b));
            let found = (found.span, found.days, found.missing);
            assert_eq!(found, (parts, days, missing), "{a} {b}");
        }
    }
}

#[test]
fn a_date_some_time_before_or_after() {
    for (from, time, is_later, to, missing) in [
        (
            "2027-01-31",
            span(0, 1, 0),
            true,
            "2027-02-28",
            Some((2, 31)),
        ),
        (
            "2027-01-31",
            span(0, 1, 1),
            true,
            "2027-03-01",
            Some((2, 31)),
        ),
        (
            "2024-02-29",
            span(1, 0, 0),
            true,
            "2025-02-28",
            Some((2, 29)),
        ),
        (
            "2024-02-29",
            span(1, 0, 0),
            false,
            "2023-02-28",
            Some((2, 29)),
        ),
        ("2024-02-29", span(4, 0, 0), true, "2028-02-29", None),
        (
            "2027-03-31",
            span(0, 1, 0),
            false,
            "2027-02-28",
            Some((2, 31)),
        ),
        ("2026-12-27", span(0, 13, 0), true, "2028-01-27", None),
        ("2027-01-01", span(0, 0, 1), false, "2026-12-31", None),
        ("2026-12-27", span(0, 0, 0), true, "2026-12-27", None),
    ] {
        let start = date(from);
        let moved = if is_later {
            start.after(time)
        } else {
            start.before(time)
        };
        let moved = moved.unwrap();
        assert_eq!(
            (moved.date, moved.missing),
            (date(to), missing),
            "{from} {time:?}"
        );
    }
}

#[test]
fn nothing_leaves_the_years_that_there_are() {
    let day = span(0, 0, 1);
    assert_eq!(Date::MAX.after(day), None);
    assert_eq!(Date::MIN.before(day), None);
    let today = date("2026-12-27");
    for time in [
        span(0, 0, 9_999_999),
        span(u32::MAX, 0, 0),
        span(0, u32::MAX, 0),
        span(0, 0, u32::MAX),
        span(u32::MAX, u32::MAX, u32::MAX),
    ] {
        assert_eq!(
            (today.after(time), today.before(time)),
            (None, None),
            "{time:?}"
        );
    }
}

#[test]
fn dates_are_read_in_forms_that_mean_one_day() {
    let day = Date::new(2026, 12, 27).unwrap();
    for text in [
        "2026-12-27",
        "2026−12−27",
        "27 Dec 2026",
        "27 december 2026",
        "Dec 27, 2026",
        " 27  Dec  2026 ",
        // As `long` writes it.
        "Sunday, 27 December 2026",
        "Sunday, 2026-12-27",
        "sunday Dec 27, 2026",
    ] {
        assert_eq!(Date::read(text), Some(day), "{text}");
    }
    assert_eq!(Date::read("2026-1-5"), Date::new(2026, 1, 5));
    assert_eq!(Date::read("0033-01-01"), Date::new(33, 1, 1));
    for text in [
        "",
        " ",
        "🙂",
        "3/4/2026",
        "2026-02-30",
        "2026-12-",
        "2026-12-27-1",
        "27 D 2026",
        "27 Dec 26",
        "27 Dec",
        "27 Dec 2026 1",
        "+27 Dec 2026",
        "0000-01-01",
        "10000-01-01",
        "2026-012-27",
        "Monday, 27 December 2026",
        "Monday, 2026-12-27",
        "Sunday",
        "Sunday, Sunday, 2026-12-27",
        "Sunday, 27 Dec",
        "🙂🙂 27 Dec 2026",
    ] {
        assert_eq!(Date::read(text), None, "{text}");
    }
}

#[test]
fn dates_are_written() {
    let day = date("2027-02-28");
    assert_eq!(day.short(), "28 Feb 2027");
    assert_eq!(day.long(), "Sunday, 28 February 2027");
    assert_eq!(date("0033-01-01").short(), "1 Jan 0033");
    assert_eq!((day.year(), day.month(), day.day()), (2027, 2, 28));
}
