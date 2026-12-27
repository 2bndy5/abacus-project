//! The date of today.

use crate::session::Moment;
use abacus_dates::Date;

/// The date where the computer is. Without a known time zone, it is that in UTC.
pub fn today() -> Date {
    now().day
}

/// The same with the seconds since 1970.
pub fn now() -> Moment {
    let now = jiff::ZonedDateTime::now();
    let part = |number: i8| u8::try_from(number).unwrap_or_default();
    let year = u16::try_from(now.year()).unwrap_or_default();
    // Only a clock that is wrong by thousands of years has none.
    let day = Date::new(year, part(now.month()), part(now.day())).unwrap_or(Date::MIN);
    let seconds = u64::try_from(now.timestamp().as_second()).unwrap_or_default();
    Moment { day, seconds }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn it_is_at_most_a_day_from_that_in_utc() {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let days = u32::try_from(seconds.as_secs() / 86_400).unwrap();
        let start = Date::new(1970, 1, 1).unwrap().number();
        assert!(today().number().abs_diff(start + days) <= 1);
        assert!(now().seconds.abs_diff(seconds.as_secs()) <= 60);
    }
}
