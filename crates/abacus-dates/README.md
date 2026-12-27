# abacus-dates

Calculates with dates, without the standard library. It tells the time between two dates, and the date some time before
or after another.

```rust
use abacus_dates::{Date, Span};

fn main() -> Result<(), &'static str> {
    let read = |text| Date::read(text).ok_or("not a date");
    let start = read("31 Jan 2027")?;
    let month = Span { months: 1, ..Span::default() };
    let moved = start.after(month).ok_or("too late")?;
    assert_eq!(moved.date.long(), "Sunday, 28 February 2027");
    // February has no day 31.
    assert_eq!(moved.missing, Some((2, 31)));

    let time = read("2026-12-27")?.until(read("2027-03-01")?);
    assert_eq!((time.span.months, time.span.days, time.days), (2, 2, 64));
    Ok(())
}
```

- The calendar is the Gregorian one for the years 1 to 9999, also before it began in 1582.
- Years and months are added before days. A day that the month does not have becomes its last one, and the answer says
  so.
- There are no times and no time zones. Which day it is today is up to the caller.
- Dates such as `3/4/2026` are not read, since they mean different days in different countries.
