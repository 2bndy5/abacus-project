//! What holds for all dates.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus_dates::{Date, Span};
use proptest::prelude::*;

fn date() -> impl Strategy<Value = Date> {
    (0..=Date::MAX.number()).prop_map(|number| Date::from_number(number).unwrap())
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn each_number_is_one_day(day in date()) {
        prop_assert_eq!(Date::new(day.year(), day.month(), day.day()), Some(day));
        if let Some(next) = Date::from_number(day.number() + 1) {
            prop_assert!(next > day);
            prop_assert_eq!((day.weekday() as u8 + 1) % 7, next.weekday() as u8);
        }
    }

    #[test]
    fn the_time_between_leads_to_the_other_date(a in date(), b in date()) {
        let (a, b) = (a.min(b), a.max(b));
        let time = a.until(b);
        prop_assert_eq!(a.after(time.span).map(|moved| moved.date), Some(b));
        prop_assert_eq!(time.days, b.number() - a.number());
        prop_assert!(time.span.months < 12 && time.span.days < 31, "{:?}", time);
    }

    #[test]
    fn written_dates_can_be_read(day in date()) {
        prop_assert_eq!(Date::read(&day.short()), Some(day));
        prop_assert_eq!(Date::read(&day.long()), Some(day));
    }

    #[test]
    fn any_text_and_any_time_are_fine(
        text in "[0-9a-zA-Z🙂é,\\-− ]{0,30}", day in date(),
        years: u32, months: u32, days: u32,
    ) {
        let _ = Date::read(&text);
        let _ = (day.after(Span { years, months, days }), day.before(Span { years, months, days }));
    }
}
