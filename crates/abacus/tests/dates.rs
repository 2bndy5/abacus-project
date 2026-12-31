//! The date calculator, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{
    Action, Date, DateField, DatesAction, DatesAnswer, Edit, Form, MemoryKey, Mode, Part, Session,
    calculate,
};
use proptest::prelude::*;

const WRITE: &str = "Write a date as 2026-12-27 or 27 Dec 2026";
const YEARS: &str = "The years go from 1 to 9999";
const OLD: &str = "Counted with today's calendar, which began in 1582";

struct Keys(Session);

impl Keys {
    fn new(form: Form) -> Self {
        let mut keys = Self(Session::default());
        keys.0.act(Action::Mode(Mode::Date));
        keys.act(DatesAction::Today(Date::new(2026, 12, 27).unwrap()));
        keys.act(DatesAction::Form(form));
        keys
    }

    fn act(&mut self, action: DatesAction) {
        assert!(self.0.act(Action::Dates(action)).is_none());
    }

    fn write(&mut self, field: DateField, text: &str) {
        self.act(DatesAction::Write(field, text.into()));
    }

    fn answer(&self) -> Result<DatesAnswer, &'static str> {
        self.0.dates().answer()
    }
}

fn between(from: &str, to: &str) -> Keys {
    let mut keys = Keys::new(Form::Difference);
    keys.write(DateField::From, from);
    keys.write(DateField::To, to);
    keys
}

fn moved(start: &str, is_subtracting: bool, amounts: [&str; 3]) -> Keys {
    let mut keys = Keys::new(Form::Add);
    keys.write(DateField::Start, start);
    keys.act(DatesAction::Subtract(is_subtracting));
    for (part, amount) in [Part::Years, Part::Months, Part::Days]
        .into_iter()
        .zip(amounts)
    {
        keys.act(DatesAction::Amount(part, amount.into()));
    }
    keys
}

fn answer(main: &str, days: Option<u32>, notes: &[&str]) -> Result<DatesAnswer, &'static str> {
    Ok(DatesAnswer {
        main: main.into(),
        days,
        notes: notes.iter().map(|note| note.to_string()).collect(),
    })
}

#[test]
fn a_difference_is_told_in_parts_and_in_days() {
    let no_31 = "February has no day 31";
    for (from, to, main, days, notes) in [
        (
            "27 Dec 2026",
            "1 Mar 2027",
            "2 months, 2 days",
            Some(64),
            &[][..],
        ),
        ("2026-12-27", "2026-12-28", "1 day", None, &[]),
        ("2026-12-27", "2027-12-27", "1 year", Some(365), &[]),
        (
            "2026-12-27",
            "2029-01-28",
            "2 years, 1 month, 1 day",
            Some(763),
            &[],
        ),
        ("2026-12-27", "2026-12-27", "Same date", None, &[]),
        ("2027-01-31", "2027-02-28", "1 month", Some(28), &[no_31]),
        ("1500-01-01", "1500-01-03", "2 days", None, &[OLD]),
    ] {
        for (from, to) in [(from, to), (to, from)] {
            assert_eq!(
                between(from, to).answer(),
                answer(main, days, notes),
                "{from} {to}"
            );
        }
    }
}

#[test]
fn a_moved_date_has_its_weekday() {
    for (start, is_subtracting, amounts, main, notes) in [
        (
            "31 Jan 2027",
            false,
            ["0", "1", "0"],
            "Sunday, 28 February 2027",
            &["February has no day 31"][..],
        ),
        (
            "30 Apr 2027",
            true,
            ["", "2", ""],
            "Sunday, 28 February 2027",
            &["February has no day 30"],
        ),
        // There is such a day in other years.
        (
            "29 Feb 2024",
            false,
            ["1", "", ""],
            "Friday, 28 February 2025",
            &["This February has no day 29"],
        ),
        (
            "27 Dec 2026",
            false,
            ["", "", ""],
            "Sunday, 27 December 2026",
            &[],
        ),
        (
            "27 Dec 2026",
            false,
            ["", "", "90"],
            "Saturday, 27 March 2027",
            &[],
        ),
        (
            "27 Dec 2026",
            true,
            ["500", "", ""],
            "Monday, 27 December 1526",
            &[OLD],
        ),
    ] {
        let keys = moved(start, is_subtracting, amounts);
        assert_eq!(
            keys.answer(),
            answer(main, None, notes),
            "{start} {amounts:?}"
        );
    }
}

#[test]
fn what_is_no_date_is_explained() {
    // The answer to the old date must not stay.
    assert_eq!(between("2026-12-", "1 Mar 2027").answer(), Err(WRITE));
    assert_eq!(between("27 Dec 2026", "3/4/2027").answer(), Err(WRITE));
    assert_eq!(moved("", false, ["", "", ""]).answer(), Err(WRITE));
    assert_eq!(between("2026-12-", "1 Mar 2027").0.copy(), None);
    for is_subtracting in [false, true] {
        let keys = moved("27 Dec 2026", is_subtracting, ["", "", "9999999"]);
        assert_eq!(keys.answer(), Err(YEARS));
    }
}

#[test]
fn fields_keep_what_was_typed() {
    let mut keys = between("2026-12-27", "2026-12-");
    let dates = keys.0.dates();
    assert_eq!(dates.text(DateField::From), "27 Dec 2026");
    assert_eq!(dates.date(DateField::From), Date::new(2026, 12, 27));
    assert_eq!(
        (dates.text(DateField::To), dates.date(DateField::To)),
        ("2026-12-".into(), None)
    );
    keys.write(DateField::To, &"9".repeat(10_000));
    assert!(keys.0.dates().text(DateField::To).len() < 100);
}

#[test]
fn what_is_no_amount_is_explained() {
    // Another number would give the answer to another question.
    let wrong = [
        "1.5", "-5", "−5", "1e3", "12a", "1 2", "12345678", "🙂", "+5",
    ];
    for text in wrong {
        let keys = moved("27 Dec 2026", false, ["", "", text]);
        let explained = Err("Write a whole number of up to 7 digits");
        assert_eq!(keys.answer(), explained, "{text}");
        let dates = keys.0.dates();
        let kept = (dates.amount(Part::Days), dates.number(Part::Days));
        assert_eq!(kept, (text, None));
        assert_eq!(keys.0.copy(), None);
    }
    for (text, number) in [
        ("", 0),
        (" ", 0),
        (" 5 ", 5),
        ("0000012", 12),
        ("9999999", 9_999_999),
    ] {
        let keys = moved("27 Dec 2026", false, ["", "", text]);
        assert_eq!(keys.0.dates().number(Part::Days), Some(number), "{text}");
    }
    // What is cut off does not make a number of it.
    let long = format!("{}5", " ".repeat(100));
    let keys = moved("27 Dec 2026", false, ["", "", &long]);
    assert_eq!(keys.0.dates().number(Part::Days), Some(5));
    let keys = moved("27 Dec 2026", false, ["", "", &"1".repeat(10_000)]);
    assert!(keys.answer().is_err() && keys.0.dates().amount(Part::Days).len() < 100);
}

#[test]
fn today_fills_what_was_not_changed() {
    let mut keys = Keys::new(Form::Difference);
    let today = Date::new(2026, 12, 27);
    for field in [DateField::From, DateField::To, DateField::Start] {
        assert_eq!(keys.0.dates().date(field), today);
    }
    let other = Date::new(2000, 1, 1).unwrap();
    keys.act(DatesAction::Set(DateField::To, other));
    let tomorrow = Date::new(2026, 12, 28).unwrap();
    keys.act(DatesAction::Today(tomorrow));
    let dates = keys.0.dates();
    assert_eq!(dates.today(), tomorrow);
    assert_eq!(dates.date(DateField::From), Some(tomorrow));
    assert_eq!(dates.date(DateField::To), Some(other));
}

#[test]
fn the_forms_keep_apart_from_the_other_modes() {
    let mut session = Session::default();
    for action in [
        Action::Edit(Edit::Insert("6×7".into())),
        Action::Equals,
        Action::Memory(MemoryKey::Store),
        Action::Edit(Edit::Insert("1+2".into())),
    ] {
        if let Some(job) = session.act(action) {
            session.finish(calculate(&job));
        }
    }
    let before = session.to_text();
    session.act(Action::Mode(Mode::Date));
    session.act(Action::Dates(DatesAction::Today(
        Date::new(2026, 12, 27).unwrap(),
    )));
    for action in [
        Action::Edit(Edit::Insert("7".into())),
        Action::Edit(Edit::Clear),
        Action::Equals,
        Action::Memory(MemoryKey::Store),
        Action::Memory(MemoryKey::Recall(0)),
        Action::Memory(MemoryKey::Clear),
    ] {
        assert!(session.act(action.clone()).is_none(), "{action:?}");
    }
    assert_eq!(session.copy().as_deref(), Some("Same date"));
    assert!(session.line().text().is_empty());
    session.act(Action::Mode(Mode::Standard));
    assert_eq!(session.line().text(), "1+2");
    assert_eq!(session.copy().as_deref(), Some("3"));
    assert_eq!(session.to_text(), before);
}

#[test]
fn only_the_mode_is_saved() {
    let mut keys = between("1 Jan 2000", "2 Jan 2000");
    keys.act(DatesAction::Form(Form::Add));
    let text = keys.0.to_text();
    assert!(text.starts_with("(version:10,mode:Date,"), "{text}");
    let (session, is_whole) = Session::read(&text);
    assert!(is_whole);
    assert_eq!(session.mode(), Mode::Date);
    assert_eq!(session.dates().form(), Form::Difference);
    assert_ne!(session.dates().date(DateField::To), Date::new(2000, 1, 2));
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_input_is_fine(texts in proptest::collection::vec("[0-9a-zA-Z🙂 ,−-]{0,14}", 6), on: bool) {
        let dates = between(&texts[0], &texts[1]);
        let amounts = [&*texts[3], &*texts[4], &*texts[5]];
        let _ = (dates.answer(), moved(&texts[2], on, amounts).answer());
        let _ = moved("27 Dec 2026", on, amounts).answer();
    }
}
