//! The converter, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::{self, *};
use abacus::session::{
    Action, Base, DecimalText, Entry, Job, MemoryKey, Mode, Quantity, Session, Settings, Shown,
    Theme, Unit, Work, calculate,
};
use abacus_cas::{AngleUnit, Limits};
use proptest::prelude::*;

/// Types into a session, and calculates at once where needed.
struct Keys(Session);

impl Keys {
    fn new() -> Self {
        let mut keys = Self(Session::default());
        keys.act(Action::Mode(Mode::Converter));
        keys
    }

    fn act(&mut self, action: Action) {
        if let Some(job) = self.0.act(action) {
            self.0.finish(calculate(&job));
        }
        while let Some(mut job) = self.0.memory_job() {
            self.0.finish_memory(job.work().unwrap());
        }
    }

    fn edit(&mut self, edit: Edit) {
        self.act(Action::Edit(edit));
    }

    /// One character after the other. `=` finishes the line.
    fn type_in(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '=' => self.act(Action::Equals),
                c => self.edit(Insert(c.into())),
            }
        }
    }

    fn line(&self) -> &str {
        self.0.line().text()
    }

    /// The converted value with `…` if it is rounded, and its unit.
    fn answer(&self) -> String {
        let converted = self.0.converted().unwrap();
        assert_eq!(converted.pair, self.0.pair());
        let decimal = converted.answer.decimal.as_ref().unwrap();
        format!("{} {}", decimal.marked(), converted.pair.to.symbol())
    }

    fn other(&self, symbol: &str) -> String {
        let others = &self.0.converted().unwrap().others;
        let other = others.iter().find(|(unit, _)| unit.symbol() == symbol);
        other.unwrap().1.marked()
    }

    fn mistake(&self) -> &str {
        match self.0.shown() {
            Shown::Mistake(mistake) => &mistake.message,
            shown => panic!("{}: {shown:?}", self.line()),
        }
    }

    fn pair(&self) -> (&str, &str) {
        let pair = self.0.pair();
        (pair.from.symbol(), pair.to.symbol())
    }
}

fn unit(quantity: Quantity, symbol: &str) -> &'static Unit {
    quantity.unit(symbol).unwrap()
}

fn from(symbol: &str) -> Action {
    Action::From(unit(Quantity::Length, symbol))
}

fn to(symbol: &str) -> Action {
    Action::To(unit(Quantity::Length, symbol))
}

#[test]
fn a_calculation_is_converted_to_every_unit() {
    let mut keys = Keys::new();
    keys.act(from("ft"));
    keys.type_in("5+1/3");
    assert_eq!(keys.answer(), "162.56 cm");
    assert_eq!(keys.other("in"), "64");
    assert_eq!(keys.other("yd"), "1.777777777777778…");
    let converted = keys.0.converted().unwrap();
    assert!(converted.answer.decimal_first);
    assert_eq!(converted.answer.exact.as_deref(), Some("4064/25"));
    let units: Vec<_> = converted
        .others
        .iter()
        .map(|(unit, _)| unit.symbol())
        .collect();
    assert_eq!(
        units,
        ["nm", "µm", "mm", "in", "yd", "m", "km", "mi", "nmi"]
    );
    keys.act(Action::Change(Settings {
        digits: 6,
        ..Settings::default()
    }));
    assert_eq!(keys.other("yd"), "1.77778…");
    // The line itself keeps its own value.
    let Shown::Preview(answer) = keys.0.shown() else {
        panic!()
    };
    assert_eq!(answer.exact.as_deref(), Some("16/3"));
}

#[test]
fn an_empty_line_counts_as_zero() {
    let mut keys = Keys::new();
    assert_eq!(keys.answer(), "0 cm");
    keys.act(Action::Quantity(Quantity::Temperature));
    assert_eq!(
        (keys.answer().as_str(), keys.other("K").as_str()),
        ("32 °F", "273.15")
    );
    keys.type_in("100");
    assert_eq!(keys.answer(), "212 °F");
    keys.edit(Clear);
    assert_eq!(keys.answer(), "32 °F");
    keys.act(Action::Swap);
    assert_eq!(keys.answer(), "-17.77777777777778… °C");
}

#[test]
fn the_line_is_shared_with_standard_mode() {
    let mut keys = Keys::new();
    keys.act(Action::Mode(Mode::Standard));
    assert!(keys.0.converted().is_none());
    keys.type_in("7×8=");
    keys.act(Action::Mode(Mode::Converter));
    assert_eq!((keys.line(), keys.answer().as_str()), ("7×8", "142.24 cm"));
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    assert_eq!(keys.0.history().len(), 1);
    keys.act(Action::Mode(Mode::Programmer));
    keys.act(Action::Mode(Mode::Standard));
    let Shown::Final(answer) = keys.0.shown() else {
        panic!()
    };
    assert_eq!(answer.exact.as_deref(), Some("56"));
    assert!(keys.0.converted().is_none());
    keys.type_in("+1");
    keys.act(Action::Mode(Mode::Converter));
    assert_eq!(
        (keys.line(), keys.answer().as_str()),
        ("ans+1", "144.78 cm")
    );
}

#[test]
fn the_next_line_goes_on_from_the_line() {
    for swaps in 0..3 {
        let mut keys = Keys::new();
        keys.type_in("1/3=");
        for _ in 0..swaps {
            keys.act(Action::Swap);
        }
        keys.act(Action::Quantity(Quantity::Weight));
        keys.act(Action::Quantity(Quantity::Length));
        keys.type_in("+1");
        assert_eq!(keys.line(), "ans+1");
        let answer = keys.answer();
        let expected = ["3.386666666666667… cm", "0.5249343832020997… in"][swaps % 2];
        assert_eq!(answer, expected);
    }
}

#[test]
fn pairs_are_swapped_and_remembered() {
    let mut keys = Keys::new();
    assert_eq!(keys.pair(), ("in", "cm"));
    keys.act(to("in"));
    assert_eq!(keys.pair(), ("cm", "in"));
    keys.act(from("in"));
    assert_eq!(keys.pair(), ("in", "cm"));
    keys.act(Action::Swap);
    keys.act(to("km"));
    assert_eq!(keys.pair(), ("cm", "km"));
    keys.act(Action::Quantity(Quantity::Data));
    assert_eq!(keys.pair(), ("GB", "GiB"));
    keys.act(Action::Quantity(Quantity::Length));
    assert_eq!(keys.pair(), ("cm", "km"));
    // A unit brings its quantity along.
    keys.act(Action::To(unit(Quantity::Time, "s")));
    assert_eq!(keys.pair(), ("h", "s"));
}

#[test]
fn late_answers_keep_to_their_units() {
    let mut session = Session::default();
    session.act(Action::Mode(Mode::Converter));
    let old = session.act(Action::Edit(Insert("5".into()))).unwrap();
    let new = session.act(to("m")).unwrap();
    session.finish(calculate(&old));
    assert!(session.converted().is_none());
    session.finish(calculate(&new));
    assert_eq!(session.converted().unwrap().pair, session.pair());

    // `=` is still being calculated when the unit changes.
    let old = session.act(Action::Equals).unwrap();
    let new = session.act(to("km")).unwrap();
    session.finish(calculate(&old));
    assert!(session.is_working() && session.converted().is_none());
    session.finish(calculate(&new));
    assert_eq!(session.converted().unwrap().pair.to.symbol(), "km");
    assert_eq!(session.history().len(), 1);

    let old = session.act(to("m")).unwrap();
    let new: Job = session.act(Action::Mode(Mode::Standard)).unwrap();
    session.finish(calculate(&old));
    session.finish(calculate(&new));
    assert!(session.converted().is_none());
    assert!(matches!(session.shown(), Shown::Final(_)));
}

#[test]
fn what_cannot_be_converted_is_explained() {
    let mut keys = Keys::new();
    keys.act(Action::Quantity(Quantity::Temperature));
    keys.type_in("-300");
    assert_eq!(keys.0.shown(), &Shown::Nothing);
    assert!(keys.0.converted().is_none());
    keys.type_in("=");
    assert_eq!(keys.mistake(), "Nothing is colder than −273.15 °C");
    assert!(keys.0.history().is_empty());
    // As a length, or in standard mode, it is fine.
    keys.act(Action::Mode(Mode::Standard));
    assert!(matches!(keys.0.shown(), Shown::Preview(_)));
    keys.type_in("=");
    keys.act(Action::Mode(Mode::Converter));
    assert_eq!(keys.mistake(), "Nothing is colder than −273.15 °C");
    keys.act(Action::Quantity(Quantity::Length));
    assert_eq!(keys.answer(), "-762 cm");

    let mut keys = Keys::new();
    keys.type_in("2x=");
    assert_eq!(keys.mistake(), "A converter needs a number");
    keys.edit(Clear);
    keys.type_in("1/0=");
    assert_eq!(keys.mistake(), "Cannot divide by zero");
}

#[test]
fn functions_use_the_angle_unit_of_scientific_mode() {
    let mut keys = Keys::new();
    keys.edit(Insert("sin(30)".into()));
    assert_eq!(keys.answer(), "1.27 cm");
    keys.act(Action::Angle(AngleUnit::Radians));
    assert_eq!(keys.answer(), "-2.509600325195869… cm");
}

/// The lines of the history with the units of their conversions.
fn history(keys: &Keys) -> Vec<String> {
    let entries = keys.0.history().iter().map(|entry| match entry {
        Entry::Exact(entry) => match &entry.converted {
            Some(converted) => {
                let (pair, answer) = converted.as_ref();
                let decimal = answer.decimal.as_ref().unwrap().marked();
                let (from, to) = (pair.from.symbol(), pair.to.symbol());
                format!("{} {from} = {decimal} {to}", entry.line)
            }
            None => entry.line.clone(),
        },
        Entry::Word(entry) => format!("word {}", entry.line),
    });
    entries.collect()
}

#[test]
fn history_keeps_the_units() {
    let mut keys = Keys::new();
    keys.type_in("5=");
    assert_eq!(history(&keys), ["5 in = 12.7 cm"]);
    keys.act(to("mm"));
    assert_eq!(history(&keys), ["5 in = 127 mm"]);
    for action in [
        from("m"),
        Action::Swap,
        Action::Quantity(Quantity::Time),
        Action::Mode(Mode::Standard),
        Action::Mode(Mode::Converter),
    ] {
        keys.act(action);
        assert_eq!(history(&keys), ["5 in = 127 mm"]);
    }
    keys.act(Action::Quantity(Quantity::Length));
    keys.edit(Clear);
    keys.type_in("5=");
    assert_eq!(keys.pair(), ("mm", "m"));
    assert_eq!(history(&keys), ["5 in = 127 mm", "5 mm = 0.005 m"]);
    // The history was cleared, so nothing is there to change.
    keys.act(Action::ClearHistory);
    keys.act(to("cm"));
    assert!(history(&keys).is_empty());
}

#[test]
fn an_entry_brings_its_units_back() {
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
    ] {
        let mut keys = Keys::new();
        keys.act(from("ft"));
        keys.type_in("1/3=+1=");
        keys.act(Action::Mode(Mode::Standard));
        keys.act(Action::Mode(Mode::Scientific));
        keys.type_in("7=");
        keys.act(Action::Mode(Mode::Converter));
        keys.act(Action::Quantity(Quantity::Data));
        keys.act(Action::Mode(mode));
        keys.type_in("9");
        keys.act(Action::Recall(1));
        assert_eq!(keys.0.mode(), Mode::Converter);
        assert_eq!((keys.line(), keys.pair()), ("ans+1", ("ft", "cm")));
        assert_eq!(
            (keys.answer().as_str(), keys.other("in").as_str()),
            ("40.64 cm", "16")
        );
        assert!(matches!(keys.0.shown(), Shown::Final(_)));
        // Another unit leaves it finished and the history alone.
        let before = history(&keys);
        keys.act(to("in"));
        assert!(matches!(keys.0.shown(), Shown::Final(_)));
        assert_eq!((keys.answer().as_str(), history(&keys)), ("16 in", before));
        // An ordinary entry has no units.
        keys.act(Action::Recall(2));
        let expected = if mode == Mode::Standard {
            mode
        } else {
            Mode::Scientific
        };
        assert_eq!((keys.0.mode(), keys.line()), (expected, "7"));
        assert!(keys.0.converted().is_none());
    }
}

#[test]
fn copying_and_memory_take_the_converted_value() {
    let mut keys = Keys::new();
    keys.act(from("ft"));
    keys.type_in("5+1/3");
    assert_eq!(keys.0.copy().unwrap(), "162.56");
    keys.edit(Clear);
    assert_eq!(keys.0.copy(), None);
    keys.act(from("in"));
    keys.type_in("1/3=");
    assert_eq!(keys.0.copy().unwrap(), "0.8466666666666667");
    keys.act(Action::Memory(MemoryKey::Store));
    assert_eq!(keys.0.memory()[0].exact.as_deref(), Some("127/150"));
    keys.act(Action::Memory(MemoryKey::Add(0)));
    assert_eq!(keys.0.memory()[0].exact.as_deref(), Some("127/75"));
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.0.copy().unwrap(), "1/3");
    keys.edit(Clear);
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    keys.type_in("×75=");
    assert_eq!(keys.0.copy().unwrap(), "127");
}

#[test]
fn the_converter_is_saved() {
    let mut keys = Keys::new();
    keys.act(Action::Mode(Mode::Standard));
    keys.type_in("8=");
    keys.act(Action::Mode(Mode::Converter));
    keys.act(from("ft"));
    keys.type_in("1/3=");
    keys.act(Action::Quantity(Quantity::Volume));
    keys.act(Action::To(unit(Quantity::Volume, "imp gal")));
    keys.type_in("2=");
    let text = keys.0.to_text();
    let mut back = Keys(Session::from_text(&text));
    assert_eq!(back.0.history(), keys.0.history());
    assert_eq!(
        (back.0.mode(), back.pair()),
        (Mode::Converter, ("US gal", "imp gal"))
    );
    assert_eq!(back.0.to_text(), text);
    assert_eq!(back.answer(), "0 imp gal");
    back.act(Action::Quantity(Quantity::Length));
    assert_eq!(back.pair(), ("ft", "cm"));
    back.type_in("ans");
    assert_eq!(back.answer(), "60.96 cm");

    // An unknown unit costs one entry.
    let damaged = Session::from_text(&text.replacen("\"ft\"", "\"ell\"", 1));
    assert_eq!(
        (damaged.history().len(), damaged.mode()),
        (2, Mode::Converter)
    );
}

#[test]
fn files_of_the_second_version_still_load() {
    let session = Session::from_text(include_str!("saved-2.ron"));
    let keys = Keys(session);
    let lines = [
        "sin(60)+π÷4",
        "0.1+0.2",
        "√(8)",
        "ans+m1",
        "1/3",
        "word F0+20",
    ];
    assert_eq!(history(&keys), lines);
    let session = &keys.0;
    assert_eq!(
        (session.memory().len(), session.words().memory().len()),
        (2, 1)
    );
    assert_eq!(session.mode(), Mode::Programmer);
    assert_eq!(
        (session.words().base(), session.words().kind().size.bits()),
        (Base::Hex, 8)
    );
    assert_eq!(
        (session.settings().digits, session.settings().theme),
        (20, Theme::Dark)
    );
    assert_eq!(keys.pair(), ("in", "cm"));
}

fn action() -> impl Strategy<Value = Action> {
    let texts = vec![
        "1", "7", ".5", "300", "+", "-", "×", "÷", "(", ")", "ans", "√", "π", "x", "sin(", "^",
        "e9",
    ];
    let edits = vec![
        Close, Negate, Backspace, ClearEntry, Clear, Reciprocal, Square,
    ];
    let modes = vec![
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Converter,
        Mode::Converter,
    ];
    let units: Vec<_> = Quantity::ALL
        .iter()
        .flat_map(|quantity| quantity.units())
        .collect();
    let others = vec![
        Action::Swap,
        Action::Recall(0),
        Action::Recall(1),
        Action::Forget(0),
        Action::Memory(MemoryKey::Store),
        Action::Memory(MemoryKey::Recall(0)),
        Action::Memory(MemoryKey::Add(0)),
        Action::Angle(AngleUnit::Radians),
        Action::Angle(AngleUnit::Degrees),
        Action::Change(Settings {
            digits: 8,
            ..Settings::default()
        }),
        Action::Change(Settings::default()),
    ];
    prop_oneof![
        10 => proptest::sample::select(texts).prop_map(|text| Action::Edit(Insert(text.into()))),
        3 => proptest::sample::select(edits).prop_map(Action::Edit),
        4 => Just(Action::Equals),
        3 => proptest::sample::select(modes).prop_map(Action::Mode),
        2 => proptest::sample::select(Quantity::ALL.to_vec()).prop_map(Action::Quantity),
        2 => proptest::sample::select(units.clone()).prop_map(Action::From),
        2 => proptest::sample::select(units).prop_map(Action::To),
        4 => proptest::sample::select(others),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_shown_conversion_is_that_of_the_line(actions in proptest::collection::vec(action(), 1..30)) {
        let mut keys = Keys::new();
        for action in actions {
            keys.act(action);
            let pair = keys.0.pair();
            prop_assert_eq!(pair.from.quantity(), pair.to.quantity());
            prop_assert!(pair.from != pair.to);
            let answer = match keys.0.shown() {
                Shown::Preview(answer) | Shown::Final(answer) => Some(answer),
                _ => None,
            };
            let is_converter = keys.0.mode() == Mode::Converter;
            let is_empty = keys.line().trim().is_empty();
            // There are no rates.
            let is_money = pair.from.quantity() == Quantity::Currency;
            let is_converted = is_converter && !is_money && (is_empty || answer.is_some());
            prop_assert_eq!(keys.0.converted().is_some(), is_converted);
            let (Some(converted), Some(answer)) = (keys.0.converted(), answer) else { continue };
            prop_assert_eq!(converted.pair, pair);
            let anew = pair.from.convert(&answer.expr, pair.to, &Limits::DEFAULT).unwrap();
            prop_assert_eq!(&converted.answer.expr, &anew);
            prop_assert_eq!(converted.others.len(), pair.from.quantity().units().len() - 2);
        }
        let text = keys.0.to_text();
        let back = Session::from_text(&text);
        prop_assert_eq!(back.history(), keys.0.history());
        prop_assert_eq!(back.to_text(), text);
    }
}

#[test]
fn units_past_the_limits_are_left_out() {
    let mut keys = Keys::new();
    keys.act(from("m"));
    keys.act(to("km"));
    keys.type_in("10^9995=");
    let converted = keys.0.converted().unwrap();
    assert_eq!(converted.answer.decimal.as_ref().unwrap().text, "1e9992");
    let units: Vec<_> = converted
        .others
        .iter()
        .map(|(unit, _)| unit.symbol())
        .collect();
    assert!(units.contains(&"cm") && !units.contains(&"nm"), "{units:?}");
}

/// Converts a line on its own, for each unit but `m`.
fn directly(line: &str, from: &'static Unit, digits: usize) -> Vec<(&'static str, DecimalText)> {
    let limits = &Limits::DEFAULT;
    let settings = abacus_cas::Settings::default();
    let expr = abacus_cas::parse(line, limits).unwrap().tidy(&settings);
    let expr = expr.unwrap();
    let mut found = Vec::new();
    for unit in from.quantity().units().iter().filter(|unit| *unit != from) {
        let expr = from.convert(&expr, unit, limits).unwrap();
        let text = expr.approx(digits, &[], limits).unwrap().to_string();
        let read = abacus_cas::parse(&text, limits).unwrap();
        let rounded = read.tidy(&settings).unwrap() != expr;
        found.push((unit.symbol(), DecimalText { text, rounded }));
    }
    found
}

#[test]
fn all_units_get_the_right_digits() {
    for (quantity, symbol, lines) in [
        (
            Quantity::Length,
            "m",
            vec![
                "1/3",
                "√2",
                "π*10^30",
                "√2/10^30",
                "-√3",
                "0",
                "2.5",
                "1.5√4",
            ],
        ),
        (
            Quantity::Temperature,
            "K",
            // Little is left of some of these in °C and °F.
            vec![
                "√2",
                "273.15+√2/10^30",
                "273.15",
                "459.67*5/9+π/10^9",
                "10^20*π",
                "1/3",
            ],
        ),
    ] {
        let from = quantity.unit(symbol).unwrap();
        for digits in [16, 50] {
            for line in &lines {
                let expected = directly(line, from, digits);
                let mut keys = Keys::new();
                let settings = Settings {
                    digits,
                    ..Settings::default()
                };
                keys.act(Action::Change(settings));
                keys.act(Action::Quantity(quantity));
                keys.act(Action::From(from));
                keys.edit(Insert((*line).into()));
                let converted = keys.0.converted().unwrap();
                for (unit, value) in &converted.others {
                    let (_, expected) = (expected.iter())
                        .find(|(symbol, _)| *symbol == unit.symbol())
                        .unwrap();
                    let symbol = unit.symbol();
                    assert_eq!(value, expected, "{line} in {symbol}, {digits} digits");
                }
            }
        }
    }
}

#[test]
fn all_units_take_little_longer_than_one() {
    let line: Vec<_> = (2..60).map(|n| format!("sin(√{n})^2")).collect();
    let line = line.join("+");
    let mut keys = Keys::new();
    let settings = Settings {
        digits: 50,
        ..Settings::default()
    };
    keys.act(Action::Change(settings));
    let job = keys.0.act(Action::Edit(Insert(line))).unwrap();
    let alone = Job {
        pair: None,
        must_convert: false,
        ..job.clone()
    };
    // The best of a few, so that a busy machine does not matter.
    let time = |job: &Job| {
        let times = (0..5).map(|_| {
            let start = std::time::Instant::now();
            calculate(job);
            start.elapsed()
        });
        times.min().unwrap()
    };
    let (alone, all) = (time(&alone), time(&job));
    assert!(all < alone * 5, "{all:?} in place of {alone:?}");
    let outcome = calculate(&job);
    assert!(outcome.converted.unwrap().others.len() > 8);
}

#[test]
fn a_new_unit_does_not_calculate_the_line_again() {
    let mut keys = Keys::new();
    keys.type_in("1+1=");
    let job = keys.0.act(to("km")).unwrap();
    assert!(job.answer.is_some());
    keys.0.finish(calculate(&job));
    assert_eq!(keys.0.converted().unwrap().pair.to.symbol(), "km");
    // The same goes for a line that is not finished.
    keys.type_in("+1");
    let job = keys.0.act(to("ft")).unwrap();
    assert_eq!(job.answer.as_ref().unwrap().exact.as_deref(), Some("3"));
    keys.0.finish(calculate(&job));
    // But not if the answer is still to come.
    let _ = keys.0.act(Action::Edit(Insert("+5".into())));
    assert!(keys.0.act(to("km")).unwrap().answer.is_none());
}

#[test]
fn leaving_the_converter_keeps_the_units_of_the_last_line() {
    let mut keys = Keys::new();
    keys.act(from("ft"));
    keys.act(to("m"));
    keys.type_in("5");
    let _ = keys.0.act(Action::Equals).unwrap();
    for mode in [Mode::Standard, Mode::Scientific] {
        if let Some(job) = keys.0.act(Action::Mode(mode)) {
            keys.0.finish(calculate(&job));
        }
    }
    assert_eq!(keys.0.copy().as_deref(), Some("5"));
    let [Entry::Exact(entry)] = keys.0.history() else {
        panic!("{:?}", keys.0.history());
    };
    assert_eq!(entry.converted.as_ref().unwrap().0.from.symbol(), "ft");
    // What cannot be converted still has an answer.
    let mut keys = Keys::new();
    keys.act(Action::From(Quantity::Temperature.unit("°C").unwrap()));
    keys.type_in("-300");
    let _ = keys.0.act(Action::Equals).unwrap();
    keys.act(Action::Mode(Mode::Standard));
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    assert_eq!(keys.0.history().len(), 1);
}

#[test]
fn a_recalled_line_stays_finished() {
    let mut keys = Keys::new();
    keys.act(Action::From(Quantity::Temperature.unit("°C").unwrap()));
    keys.act(Action::Mode(Mode::Standard));
    keys.type_in("-300=");
    keys.act(Action::Recall(0));
    keys.act(Action::Mode(Mode::Converter));
    assert!(matches!(keys.0.shown(), Shown::Mistake(_)));
    keys.act(Action::Mode(Mode::Standard));
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    keys.type_in("+1");
    assert!(matches!(keys.0.shown(), Shown::Preview(_)));
}

#[test]
fn a_moved_cursor_does_not_unfinish_a_line() {
    let mut keys = Keys::new();
    keys.type_in("12=");
    keys.edit(Select {
        anchor: 1,
        cursor: 1,
    });
    keys.act(to("km"));
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    keys.type_in("0");
    assert_eq!(keys.line(), "102");
}
