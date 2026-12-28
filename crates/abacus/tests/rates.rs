//! Exchange rates, without a window and without a network.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::Insert;
use abacus::session::{
    Action, Date, Edit, Entry, Fetching, Job, MemoryKey, Mode, Moment, Quantity, RatesFrom,
    RatesNote, Session, Settings, Shown, Source, Work, calculate,
};
use abacus_cas::Limits;
use abacus_units::Rates;
use proptest::prelude::*;

const ECB: &str = include_str!("rates/ecb.xml");
const FRANKFURTER: &str = include_str!("rates/frankfurter.json");
const DAY: u64 = 86_400;

fn date(year: u16, month: u8, day: u8) -> Date {
    Date::new(year, month, day).unwrap()
}

/// So many days and seconds after noon of 27 December 2026.
fn at(days: i64, seconds: u64) -> Moment {
    let day = i64::from(date(2026, 12, 27).number()) + days;
    let noon = 1_798_372_800_i64 + days * DAY as i64;
    Moment {
        day: Date::from_number(day as u32).unwrap(),
        seconds: noon as u64 + seconds,
    }
}

fn now() -> Moment {
    at(0, 0)
}

struct Keys(Session);

impl Keys {
    /// The converter with currencies. The owner has not been asked yet.
    fn new() -> Self {
        let mut keys = Self(Session::default());
        keys.act(Action::Mode(Mode::Converter));
        keys.act(Action::Quantity(Quantity::Currency));
        keys
    }

    fn with(fetching: Fetching) -> Self {
        let mut keys = Self::new();
        keys.set(fetching);
        keys
    }

    /// With the rates of 24 December 2026.
    fn with_rates() -> Self {
        let mut keys = Self::with(Fetching::Daily);
        let source = keys.0.rates_to_get(now()).unwrap();
        assert!(keys.answer_with(source, Some(table(source)), now()));
        keys
    }

    fn set(&mut self, fetching: Fetching) {
        let settings = self.0.settings().clone();
        self.act(Action::Change(Settings {
            fetching,
            ..settings
        }));
    }

    fn from(&mut self, source: Source) {
        let settings = self.0.settings().clone();
        self.act(Action::Change(Settings { source, ..settings }));
    }

    fn run(&mut self, job: Option<Job>) {
        if let Some(job) = job {
            self.0.finish(calculate(&job));
        }
    }

    fn act(&mut self, action: Action) {
        let job = self.0.act(action);
        self.run(job);
    }

    /// Gives an answer of the network. Returns whether there are new rates.
    fn answer_with(&mut self, source: Source, text: Option<&str>, now: Moment) -> bool {
        let before = self.0.rates_to_text();
        let job = self.0.finish_rates(source, text, now);
        self.run(job);
        let has_failed = |note| {
            matches!(
                note,
                Some(
                    RatesNote::Failed
                        | RatesNote::From {
                            has_failed: true,
                            ..
                        }
                )
            )
        };
        before != self.0.rates_to_text() && !has_failed(self.0.rates_note(now))
    }

    fn type_in(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '=' => self.act(Action::Equals),
                c => self.act(Action::Edit(Insert(c.into()))),
            }
        }
    }

    fn clear(&mut self) {
        self.act(Action::Edit(Edit::Clear));
    }

    fn units(&mut self, from: &str, to: &str) {
        self.act(Action::From(Quantity::Currency.unit(from).unwrap()));
        self.act(Action::To(Quantity::Currency.unit(to).unwrap()));
    }

    fn shown(&self) -> String {
        let converted = self.0.converted().unwrap();
        converted.answer.decimal.as_ref().unwrap().marked()
    }

    fn note(&self, now: Moment) -> RatesNote {
        self.0.rates_note(now).unwrap()
    }

    fn mistake(&self) -> &str {
        match self.0.shown() {
            Shown::Mistake(mistake) => &mistake.message,
            shown => panic!("{shown:?}"),
        }
    }

    fn entries(&self) -> Vec<(String, Option<RatesFrom>)> {
        let entries = self.0.history().iter();
        let entries = entries.map(|entry| match entry {
            Entry::Exact(entry) => {
                let converted = entry.converted.as_ref().unwrap();
                let decimal = converted.1.decimal.as_ref().unwrap();
                (decimal.marked(), entry.rates)
            }
            Entry::Word(_) => panic!(),
        });
        entries.collect()
    }
}

fn table(source: Source) -> &'static str {
    match source {
        Source::CentralBank => ECB,
        Source::Frankfurter => FRANKFURTER,
    }
}

/// The table of the bank with other rates and another day.
fn later(day: &str) -> String {
    let text = ECB.replace("2026-12-24", day);
    text.replace("rate='1.0695'", "rate='1.25'")
}

const CHRISTMAS: fn(Source) -> RatesFrom = |source| RatesFrom {
    day: Date::new(2026, 12, 24).unwrap(),
    source,
};

#[test]
fn both_sources_are_read() {
    for source in [Source::CentralBank, Source::Frankfurter] {
        let mut keys = Keys::new();
        keys.from(source);
        keys.set(Fetching::Daily);
        assert_eq!(keys.0.rates_to_get(now()), Some(source));
        assert!(keys.answer_with(source, Some(table(source)), now()));
        keys.type_in("100");
        assert_eq!(keys.shown(), "93.50…");
        assert_eq!(keys.0.converted().unwrap().others.len(), 28);
        keys.act(Action::Swap);
        assert_eq!(keys.shown(), "106.95");
        let expected = RatesNote::From {
            rates: CHRISTMAS(source),
            is_old: false,
            has_failed: false,
        };
        assert_eq!(keys.note(now()), expected);
    }
    assert_eq!(Source::CentralBank.name(), "ECB");
    assert_eq!(Source::Frankfurter.name(), "ECB via Frankfurter");
    for source in [Source::CentralBank, Source::Frankfurter] {
        assert!(source.url().starts_with("https://"));
        assert!(source.url().contains(source.host()));
    }
}

#[test]
fn money_is_rounded_as_money() {
    let mut keys = Keys::with_rates();
    for (line, from, to, shown) in [
        ("100", "USD", "EUR", "93.50…"),
        ("100", "EUR", "USD", "106.95"),
        ("100", "USD", "JPY", "16195…"),
        ("1", "IDR", "EUR", "0.00005074…"),
        ("1/1000", "IDR", "EUR", "5.074…e-8"),
        ("10000", "EUR", "USD", "10695"),
        ("1000", "EUR", "CHF", "924.90"),
        ("0", "EUR", "CHF", "0"),
        ("-100", "USD", "EUR", "-93.50…"),
        ("0.5/1.0695", "EUR", "USD", "0.50"),
        ("0.5/173.21", "EUR", "JPY", "0.5"),
        ("1/1.0695", "EUR", "USD", "1"),
        // Rounding makes these longer.
        ("99.999/1.0695", "EUR", "USD", "100.00…"),
        ("0.99999/1.0695", "EUR", "USD", "1.00…"),
        ("0.99999/173.21", "EUR", "JPY", "1…"),
        ("9.7/173.21", "EUR", "JPY", "10…"),
        ("-999.7/173.21", "EUR", "JPY", "-1000…"),
        ("√(2)", "EUR", "USD", "1.51…"),
        // As many digits as the settings say, and no more.
        ("10^40", "JPY", "EUR", "5.773338721783…e37"),
        ("10^12+0.01", "EUR", "USD", "1069500000000.01…"),
    ] {
        keys.clear();
        keys.units(from, to);
        keys.type_in(line);
        let found = keys.shown();
        // Only the first digits of a long one are written down here.
        match shown.split_once("…e").filter(|_| line == "10^40") {
            Some((start, exponent)) => {
                assert!(
                    found.starts_with(&start[..8]) && found.ends_with(exponent),
                    "{found}"
                );
                assert_eq!(
                    found.chars().filter(char::is_ascii_digit).count(),
                    16 + 2,
                    "{found}"
                );
            }
            None => assert_eq!(found, shown, "{line} {from} in {to}"),
        }
        let copied = keys.0.copy().unwrap();
        assert_eq!(copied, found.replace('…', ""), "{line}");
    }
    // The list is written the same way, also for values that take the longer way.
    for line in ["100", "50√(4)", "100+0*√(2)"] {
        keys.clear();
        keys.units("USD", "EUR");
        keys.type_in(line);
        let others = &keys.0.converted().unwrap().others;
        let find = |code: &str| others.iter().find(|(unit, _)| unit.symbol() == code);
        let found = ["GBP", "JPY", "CHF", "SEK"].map(|code| find(code).unwrap().1.marked());
        assert_eq!(found, ["78.28…", "16195…", "86.48…", "1050.77…"], "{line}");
    }
    keys.clear();
    keys.type_in("100√(2)");
    let others = &keys.0.converted().unwrap().others;
    let pounds = others.iter().find(|(unit, _)| unit.symbol() == "GBP");
    assert_eq!(pounds.unwrap().1.marked(), "110.70…");
}

#[test]
fn few_digits_are_all_that_is_shown() {
    let mut keys = Keys::with_rates();
    let settings = keys.0.settings().clone();
    keys.act(Action::Change(Settings {
        digits: 6,
        ..settings
    }));
    keys.type_in("1234567");
    assert_eq!(keys.shown(), "1.15434…e6");
    keys.clear();
    keys.type_in("12345");
    assert_eq!(keys.shown(), "11542.8…");
}

#[test]
fn memory_keeps_the_exact_amount_and_ans_the_line() {
    let mut keys = Keys::with_rates();
    keys.type_in("100=");
    keys.act(Action::Memory(MemoryKey::Store));
    let stored = &keys.0.memory()[0];
    assert_eq!(stored.decimal.as_ref().unwrap().marked(), "93.50…");
    assert_eq!(stored.expr.to_string(), "200000/2139");
    keys.type_in("+1");
    assert_eq!(keys.0.line().text(), "ans+1");
    assert_eq!(keys.shown(), "94.44…");
}

#[test]
fn nothing_is_fetched_without_a_yes() {
    for fetching in [Fetching::Unasked, Fetching::ByHand, Fetching::Never] {
        let mut keys = Keys::with(fetching);
        assert_eq!(keys.0.rates_to_get(now()), None);
        keys.type_in("100=");
        assert_eq!(keys.0.rates_to_get(now()), None);
        let by_hand = keys.0.get_rates();
        assert_eq!(by_hand.is_some(), fetching == Fetching::ByHand);
    }
    assert_eq!(Settings::default().fetching, Fetching::Unasked);
    assert_eq!(Settings::default().source, Source::CentralBank);
    // Files from before there were currencies, and one that is damaged.
    let mut keys = Keys::with(Fetching::Daily);
    let daily = keys.0.to_text();
    assert!(daily.contains("fetching:Daily"));
    let texts = [
        include_str!("saved-1.ron").to_string(),
        include_str!("saved-2.ron").to_string(),
        include_str!("saved-3.ron").to_string(),
        include_str!("saved-4.ron").to_string(),
        include_str!("saved-5.ron").to_string(),
        include_str!("saved-6.ron").to_string(),
        include_str!("saved-7.ron").to_string(),
        daily.replace("fetching:Daily", "fetching:Hourly"),
        daily.replace("fetching:Daily", "fetching:"),
    ];
    for text in texts {
        keys.0 = Session::from_text(&text);
        assert_eq!(keys.0.settings().fetching, Fetching::Unasked, "{text}");
        keys.act(Action::Mode(Mode::Converter));
        keys.act(Action::Quantity(Quantity::Currency));
        assert_eq!(keys.0.rates_to_get(now()), None);
        assert_eq!(keys.0.get_rates(), None);
        assert_eq!(keys.note(now()), RatesNote::Ask);
    }
    keys.0 = Session::from_text(&daily);
    assert!(keys.0.rates_to_get(now()).is_some());
}

#[test]
fn nothing_is_fetched_for_other_kinds_and_modes() {
    let mut keys = Keys::with(Fetching::Daily);
    for quantity in Quantity::ALL {
        if quantity != Quantity::Currency {
            keys.act(Action::Quantity(quantity));
            assert_eq!(keys.0.rates_to_get(now()), None);
            assert_eq!(keys.0.get_rates(), None);
            assert_eq!(keys.0.rates_note(now()), None);
        }
    }
    keys.act(Action::Quantity(Quantity::Currency));
    for mode in [
        Mode::Standard,
        Mode::Scientific,
        Mode::Programmer,
        Mode::Graphing,
        Mode::TiCalculator,
        Mode::Date,
    ] {
        keys.act(Action::Mode(mode));
        assert_eq!(keys.0.rates_to_get(now()), None);
        assert_eq!(keys.0.get_rates(), None);
        assert_eq!(keys.0.rates_note(now()), None);
    }
    keys.act(Action::Mode(Mode::Converter));
    assert!(keys.0.rates_to_get(now()).is_some());
}

#[test]
fn daily_means_once_a_day() {
    let mut keys = Keys::with(Fetching::Daily);
    let bank = Source::CentralBank;
    assert_eq!(keys.0.rates_to_get(now()), Some(bank));
    assert!(keys.0.is_getting_rates());
    assert_eq!(keys.0.rates_to_get(now()), None);
    assert_eq!(keys.0.get_rates(), None);
    // It fails, so it waits for an hour.
    assert!(!keys.answer_with(bank, None, now()));
    assert!(!keys.0.is_getting_rates());
    assert_eq!(keys.0.rates_to_get(at(0, 3599)), None);
    assert_eq!(keys.0.rates_to_get(at(0, 3600)), Some(bank));
    assert!(keys.answer_with(bank, Some(ECB), at(0, 3601)));
    // It is saved when that was.
    let (text, rates) = (keys.0.to_text(), keys.0.rates_to_text());
    keys.0 = Session::from_text(&text);
    keys.0.restore_rates(&rates);
    for seconds in [3602, 8000, 40_000] {
        assert_eq!(keys.0.rates_to_get(at(0, seconds)), None);
    }
    // By hand, it goes at any time.
    assert_eq!(keys.0.get_rates(), Some(bank));
    assert!(!keys.answer_with(bank, None, at(0, 8000)));
    assert_eq!(keys.0.rates_to_get(at(0, 8001)), None);
    assert_eq!(keys.0.rates_to_get(at(1, 0)), Some(bank));
    // The bank had none since, which is a success.
    let job = keys.0.finish_rates(bank, Some(ECB), at(1, 5));
    keys.run(job);
    assert_eq!(keys.0.rates_to_get(at(1, 10_000)), None);
    // Another source is asked at once, and so is the first one after it.
    keys.from(Source::Frankfurter);
    assert_eq!(
        keys.0.rates_to_get(at(1, 10_001)),
        Some(Source::Frankfurter)
    );
    assert!(keys.answer_with(Source::Frankfurter, Some(FRANKFURTER), at(1, 10_002)));
    assert_eq!(keys.0.rates_to_get(at(1, 10_003)), None);
    keys.from(bank);
    assert_eq!(keys.0.rates_to_get(at(1, 10_004)), Some(bank));
}

#[test]
fn a_changed_clock_does_not_stop_it() {
    let bank = Source::CentralBank;
    for has_failed in [false, true] {
        let mut keys = Keys::with(Fetching::Daily);
        assert!(keys.0.rates_to_get(at(400, 0)).is_some());
        let text = (!has_failed).then_some(ECB);
        keys.answer_with(bank, text, at(400, 0));
        assert_eq!(keys.0.rates_to_get(at(400, 1)), None);
        // Set right again.
        assert_eq!(keys.0.rates_to_get(now()), Some(bank));
        assert!(keys.0.rates_to_get(now()).is_none());
        keys.answer_with(bank, Some(ECB), now());
        assert_eq!(keys.0.rates_to_get(at(0, 1)), None);
    }
    // While it is far behind, every table is from the future. That is tried once an hour.
    let mut keys = Keys::with_rates();
    assert_eq!(keys.0.rates_to_get(at(-400, 0)), Some(bank));
    assert!(!keys.answer_with(bank, Some(ECB), at(-400, 0)));
    assert_eq!(keys.0.rates_to_get(at(-400, 3599)), None);
    assert_eq!(keys.shown(), "0");
}

#[test]
fn a_bad_table_changes_nothing() {
    let bank = Source::CentralBank;
    let line = |code: &str| {
        let start = ECB.find(&format!("<Cube currency='{code}'")).unwrap();
        let end = start + ECB[start..].find("/>").unwrap() + 2;
        &ECB[start..end]
    };
    let codes = "JPY CZK DKK GBP HUF PLN RON SEK CHF ISK";
    let few = codes
        .split(' ')
        .fold(ECB.to_string(), |text, code| text.replace(line(code), ""));
    let bad = [
        String::new(),
        "<!DOCTYPE html><html><body>Please log in to our WLAN</body></html>".into(),
        ECB[..ECB.len() / 2].into(),
        // Only the end is gone.
        ECB[..ECB.len() - 30].into(),
        "<Cube".repeat(200_000),
        ECB.replace(line("USD"), ""),
        few,
        ECB.replace("2026-12-24", "2026-12-29"),
        ECB.replace("2026-12-24", "2026-12-23"),
        ECB.replace("2026-12-24", "2026-13-01"),
        ECB.replace("2026-12-24", "+2026-12-24"),
        ECB.replace(" time='2026-12-24'", ""),
        ECB.replace("rate='1.0695'", "rate='-1'"),
        ECB.replace("rate='1.0695'", "rate='1.0695"),
        ECB.replace("rate='1.0695'", ""),
        ECB.replace("rate='173.21'", "rate='0'"),
        ECB.replace(line("JPY"), line("USD")),
        FRANKFURTER.into(),
    ];
    let mut keys = Keys::with_rates();
    keys.type_in("100");
    let expected = RatesNote::From {
        rates: CHRISTMAS(bank),
        is_old: false,
        has_failed: true,
    };
    for text in &bad {
        assert_eq!(keys.0.get_rates(), Some(bank));
        assert!(!keys.answer_with(bank, Some(text), now()));
        let start: String = text.chars().take(200).collect();
        assert_eq!(keys.note(now()), expected, "{start}");
        assert_eq!(keys.shown(), "93.50…", "{start}");
    }
    let other = Source::Frankfurter;
    keys.from(other);
    let old = FRANKFURTER.replace("2026-12-24", "2026-12-23");
    for text in [
        ECB.to_string(),
        "[]".into(),
        "null".into(),
        FRANKFURTER[..FRANKFURTER.len() - 1].into(),
        FRANKFURTER.replace("\"base\":\"EUR\"", "\"base\":\"USD\""),
        FRANKFURTER.replace("\"rate\":1.0695", "\"rate\":null"),
        FRANKFURTER.replace("\"rate\":1.0695", "\"rate\":1.0695e0"),
        FRANKFURTER.replace(",\"rate\":1.0695", ""),
    ] {
        assert_eq!(keys.0.get_rates(), Some(other));
        assert!(!keys.answer_with(other, Some(&text), now()), "{text}");
        assert_eq!(keys.shown(), "93.50…");
    }
    // An earlier day is fine from another source.
    assert_eq!(keys.0.get_rates(), Some(other));
    assert!(keys.answer_with(other, Some(&old), now()));
    // Spaces make no difference, and neither do unknown currencies.
    let spaced = FRANKFURTER.replace(':', " : ").replace(',', " ,\n ");
    let spaced = spaced.replace("\"USD\"", "\"USD\" ").replace("CHF", "XYZ");
    assert_eq!(keys.0.get_rates(), Some(other));
    assert!(keys.answer_with(other, Some(&spaced), now()));
    let others = &keys.0.converted().unwrap().others;
    assert!(others.iter().all(|(unit, _)| unit.symbol() != "CHF"));
    assert_eq!(others.len(), 27);
}

#[test]
fn a_missing_currency_is_explained() {
    let mut keys = Keys::with(Fetching::Daily);
    let source = keys.0.rates_to_get(now()).unwrap();
    assert!(keys.answer_with(source, Some(&ECB.replace("CHF", "XYZ")), now()));
    keys.units("USD", "CHF");
    keys.type_in("100=");
    assert_eq!(keys.mistake(), "There is no rate for this currency");
    assert!(keys.0.history().is_empty());
}

#[test]
fn a_late_answer_is_thrown_away() {
    let bank = Source::CentralBank;
    let mut keys = Keys::with(Fetching::Daily);
    assert!(keys.0.rates_to_get(now()).is_some());
    keys.set(Fetching::Never);
    assert!(!keys.answer_with(bank, Some(ECB), now()));
    assert_eq!(keys.note(now()), RatesNote::Never);

    let mut keys = Keys::with(Fetching::Daily);
    assert!(keys.0.rates_to_get(now()).is_some());
    keys.from(Source::Frankfurter);
    let asked = keys.0.rates_to_get(now());
    assert_eq!(asked, Some(Source::Frankfurter));
    assert!(!keys.answer_with(bank, Some(ECB), now()));
    assert!(keys.0.is_getting_rates());
    assert!(keys.answer_with(Source::Frankfurter, Some(FRANKFURTER), now()));
    // Nobody asked for this one.
    let other = later("2026-12-25");
    assert!(!keys.answer_with(Source::Frankfurter, Some(&other), now()));
    assert!(!keys.answer_with(Source::Frankfurter, None, now()));

    // Whoever leaves the converter still gets what they asked for.
    let mut keys = Keys::with(Fetching::Daily);
    assert!(keys.0.rates_to_get(now()).is_some());
    keys.act(Action::Mode(Mode::Standard));
    assert!(keys.answer_with(bank, Some(ECB), now()));
    keys.act(Action::Mode(Mode::Converter));
    assert_eq!(keys.0.rates_to_get(now()), None);
    keys.type_in("100");
    assert_eq!(keys.shown(), "93.50…");
}

#[test]
fn new_rates_reach_the_line() {
    let bank = Source::CentralBank;
    let mut keys = Keys::with(Fetching::Daily);
    assert!(keys.0.converted().is_none());
    keys.type_in("100");
    assert!(keys.0.converted().is_none());
    keys.0.rates_to_get(now());
    keys.answer_with(bank, Some(ECB), now());
    assert_eq!(keys.shown(), "93.50…");
    assert!(matches!(keys.0.shown(), Shown::Preview(_)));

    // `=` waits for the rates.
    let mut keys = Keys::with(Fetching::Daily);
    keys.type_in("100=");
    assert_eq!(keys.mistake(), "There are no exchange rates yet");
    assert!(keys.0.history().is_empty());
    keys.0.rates_to_get(now());
    keys.answer_with(bank, Some(ECB), now());
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    assert_eq!(keys.entries(), [("93.50…".into(), Some(CHRISTMAS(bank)))]);

    // A finished answer keeps its value and day.
    keys.0.get_rates();
    assert!(keys.answer_with(bank, Some(&later("2026-12-28")), at(1, 0)));
    assert_eq!(keys.shown(), "93.50…");
    let day = |keys: &Keys| match keys.note(at(1, 0)) {
        RatesNote::From { rates, .. } => rates.day.day(),
        note => panic!("{note:?}"),
    };
    assert_eq!(day(&keys), 24);
    // The next one has the new rates, and does not replace the old entry.
    keys.type_in("100");
    assert_eq!((keys.shown().as_str(), day(&keys)), ("80", 28));
    keys.type_in("=");
    let values: Vec<_> = keys.entries().into_iter().map(|(value, _)| value).collect();
    assert_eq!(values, ["93.50…", "80"]);
    let text = keys.0.to_text();
    let back = Session::from_text(&text);
    assert_eq!(back.history(), keys.0.history());
    assert_eq!(back.to_text(), text);
}

#[test]
fn a_line_that_is_being_calculated_gets_new_rates() {
    let bank = Source::CentralBank;
    let mut keys = Keys::with(Fetching::Daily);
    keys.type_in("100");
    let old = keys.0.act(Action::Equals).unwrap();
    keys.0.rates_to_get(now());
    let new = keys.0.finish_rates(bank, Some(ECB), now()).unwrap();
    keys.0.finish(calculate(&old));
    assert!(keys.0.is_working());
    keys.0.finish(calculate(&new));
    assert_eq!(keys.entries().len(), 1);
    assert_eq!(keys.shown(), "93.50…");
}

#[test]
fn other_lines_do_not_notice_new_rates() {
    let bank = Source::CentralBank;
    let mut keys = Keys::with(Fetching::Daily);
    keys.type_in("100");
    keys.0.rates_to_get(now());
    keys.act(Action::Quantity(Quantity::Length));
    let before = keys.shown();
    assert!(keys.0.finish_rates(bank, Some(ECB), now()).is_none());
    assert_eq!(keys.shown(), before);
}

#[test]
fn an_entry_of_the_history_comes_back() {
    let mut keys = Keys::with_rates();
    keys.type_in("100=");
    let text = keys.0.to_text();
    // The rates are gone, so it stays as it was.
    keys.0 = Session::from_text(&text);
    keys.act(Action::Recall(0));
    assert_eq!(keys.shown(), "93.50…");
    assert!(matches!(
        keys.note(now()),
        RatesNote::From { .. } | RatesNote::Ask
    ));
    // With other units, there is no answer.
    keys.act(Action::To(Quantity::Currency.unit("GBP").unwrap()));
    assert_eq!(keys.mistake(), "There are no exchange rates yet");
    // With new rates, it is calculated again, and its entry stays.
    keys.act(Action::To(Quantity::Currency.unit("EUR").unwrap()));
    keys.0.rates_to_get(at(1, 0));
    keys.answer_with(Source::CentralBank, Some(&later("2026-12-28")), at(1, 0));
    assert_eq!(keys.shown(), "80");
    keys.act(Action::Recall(0));
    assert_eq!(keys.shown(), "80");
    assert_eq!(keys.entries()[0].0, "93.50…");
    assert_eq!(keys.entries().len(), 1);
}

#[test]
fn notes_say_what_is_going_on() {
    let bank = Source::CentralBank;
    let mut keys = Keys::new();
    assert_eq!(keys.note(now()), RatesNote::Ask);
    keys.set(Fetching::ByHand);
    assert_eq!(keys.note(now()), RatesNote::ByHand);
    keys.0.get_rates();
    assert_eq!(keys.note(now()), RatesNote::Getting);
    keys.answer_with(bank, None, now());
    assert_eq!(keys.note(now()), RatesNote::Failed);
    keys.set(Fetching::Never);
    assert_eq!(keys.note(now()), RatesNote::Never);
    keys.set(Fetching::Daily);
    assert_eq!(keys.note(now()), RatesNote::Failed);

    let keys = Keys::with_rates();
    // From the 24th, 7 days is the 31st.
    for (days, expected) in [
        (0, false),
        (4, false),
        (5, true),
        (400, true),
        (-400, false),
    ] {
        let note = keys.note(at(days, 0));
        let is_old = matches!(note, RatesNote::From { is_old: true, .. });
        assert_eq!(is_old, expected, "{days}");
    }
}

#[test]
fn saved_rates_are_checked() {
    let mut keys = Keys::with_rates();
    let text = keys.0.rates_to_text();
    keys.0.restore_rates("");
    keys.type_in("100");
    let mut fresh = Keys::with(Fetching::Daily);
    fresh.0.restore_rates(&text);
    assert_eq!(fresh.0.rates_to_text(), text);
    assert_eq!(fresh.0.rates_to_get(now()), None);
    for damaged in [
        String::new(),
        "()".into(),
        text[..text.len() / 2].into(),
        text.replace("1.0695", "sin(1)"),
        text.replace("USD", "XYZ"),
        text.replace("2026-12-24", "2026-02-30"),
    ] {
        let mut keys = Keys::with(Fetching::Daily);
        keys.0.restore_rates(&damaged);
        assert_eq!(keys.note(now()), RatesNote::Getting, "{damaged}");
        assert!(keys.0.rates_to_get(now()).is_some());
    }
    // A damaged day must not keep new rates out for ever.
    let mut keys = Keys::with(Fetching::ByHand);
    keys.0
        .restore_rates(&text.replace("2026-12-24", "9999-12-24"));
    keys.0.get_rates();
    assert!(keys.answer_with(Source::CentralBank, Some(ECB), now()));
}

#[derive(Clone, Debug)]
enum Step {
    Act(Action),
    Wait(u64),
    /// Which table comes, if any, and what is cut out of it.
    Answer(Option<usize>, usize, usize),
    Press,
    Restart,
}

fn step() -> impl Strategy<Value = Step> {
    let settings = |fetching, source| {
        Action::Change(Settings {
            fetching,
            source,
            ..Settings::default()
        })
    };
    let (bank, other) = (Source::CentralBank, Source::Frankfurter);
    let unit = |code| Quantity::Currency.unit(code).unwrap();
    let actions = vec![
        settings(Fetching::Daily, bank),
        settings(Fetching::Daily, other),
        settings(Fetching::ByHand, bank),
        settings(Fetching::Never, other),
        Action::Quantity(Quantity::Currency),
        Action::Quantity(Quantity::Length),
        Action::Mode(Mode::Converter),
        Action::Mode(Mode::Converter),
        Action::Mode(Mode::Standard),
        Action::Mode(Mode::Programmer),
        Action::From(unit("JPY")),
        Action::To(unit("GBP")),
        Action::To(unit("EUR")),
        Action::Swap,
        Action::Equals,
        Action::Equals,
        Action::Edit(Insert("5".into())),
        Action::Edit(Insert("+√(2)".into())),
        Action::Edit(Insert("(".into())),
        Action::Edit(Edit::Backspace),
        Action::Edit(Edit::Clear),
        Action::Recall(0),
        Action::Memory(MemoryKey::Store),
        Action::Memory(MemoryKey::Recall(0)),
    ];
    prop_oneof![
        8 => proptest::sample::select(actions).prop_map(Step::Act),
        1 => (0..200_000_u64).prop_map(Step::Wait),
        2 => (proptest::option::of(0..3_usize), 0..3000_usize, prop_oneof![3 => Just(0), 1 => 0..50_usize])
            .prop_map(|(which, at, length)| Step::Answer(which, at, length)),
        1 => Just(Step::Press),
        1 => Just(Step::Restart),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn rates_never_break_anything(steps in proptest::collection::vec(step(), 1..40)) {
        let mut keys = Keys::new();
        let mut seconds = 0;
        // What the network is still busy with.
        let mut asked = Vec::new();
        for step in steps {
            let now = at((seconds / DAY) as i64, seconds % DAY);
            match step {
                Step::Act(action) => keys.act(action),
                Step::Wait(more) => seconds += more,
                Step::Press => asked.extend(keys.0.get_rates()),
                Step::Restart => {
                    let (text, rates) = (keys.0.to_text(), keys.0.rates_to_text());
                    keys.0 = Session::from_text(&text);
                    keys.0.restore_rates(&rates);
                    prop_assert_eq!(keys.0.to_text(), text);
                    prop_assert_eq!(keys.0.rates_to_text(), rates);
                    asked.clear();
                }
                Step::Answer(which, at, length) => {
                    let Some(source) = asked.pop() else { continue };
                    let newer = later("2026-12-25");
                    let mut text = which.map(|which| [ECB, FRANKFURTER, &newer][which].to_string());
                    if let Some(text) = &mut text {
                        let start = at.min(text.len());
                        text.replace_range(start..(start + length).min(text.len()), "");
                    }
                    keys.answer_with(source, text.as_deref(), now);
                }
            }
            let is_shown = keys.0.mode() == Mode::Converter
                && keys.0.pair().from.quantity() == Quantity::Currency;
            let wanted = keys.0.rates_to_get(now);
            let settings = keys.0.settings();
            prop_assert!(wanted.is_none() || is_shown && settings.fetching == Fetching::Daily);
            asked.extend(wanted);
            prop_assert_eq!(keys.0.rates_note(now).is_some(), is_shown);
            prop_assert!(!keys.0.is_waiting() && !keys.0.is_working());
            if let Some(converted) = keys.0.converted() {
                prop_assert_eq!(converted.rates.is_some(), is_shown);
                prop_assert_eq!(converted.pair, keys.0.pair());
            }
        }
    }

    #[test]
    fn any_text_can_come(parts in proptest::collection::vec(proptest::sample::select(vec![
        "<Cube ", "time='2026-12-24'", "currency='USD'", "rate='1'", ">", "/>", "Envelope>",
        "[", "{", "}", "]", ":", ",", "'", "=", "é", " ", "\"date\"", "\"2026-12-24\"",
        "\"base\":\"EUR\"", "\"quote\":", "\"USD\"", "\"rate\":1", "time=", "rate=é", "(", ")",
        "table:Some(", "source:CentralBank", "day:", "failed:Some((Frankfurter,5))",
    ]), 0..60)) {
        let text = parts.concat();
        let mut keys = Keys::with(Fetching::Daily);
        let source = keys.0.rates_to_get(now()).unwrap();
        prop_assert!(!keys.answer_with(source, Some(&text), now()));
        keys.from(Source::Frankfurter);
        let source = keys.0.get_rates().unwrap();
        prop_assert!(!keys.answer_with(source, Some(&text), now()));
        keys.0.restore_rates(&text);
        prop_assert_eq!(keys.0.converted(), None);
    }

    #[test]
    fn conversions_agree_with_the_table(above in 1_i64..1_000_000_000, below in 1_i64..1000) {
        let mut keys = Keys::with_rates();
        keys.units("GBP", "SEK");
        keys.type_in(&format!("{above}/{below}"));
        let Shown::Preview(answer) = keys.0.shown() else { panic!() };
        let rates = Rates::new([("GBP", "0.83718"), ("SEK", "11.238")]);
        let pair = keys.0.pair();
        let limits = &Limits::DEFAULT;
        let expected = pair.from.convert_with(&answer.expr, pair.to, &rates, limits).unwrap();
        prop_assert_eq!(&keys.0.converted().unwrap().answer.expr, &expected);
    }
}

#[test]
fn a_job_can_be_worked_on_elsewhere() {
    fn check<T: Work>(_: &T) {}
    let mut keys = Keys::with_rates();
    keys.type_in("1");
    check(&keys.0.act(Action::Equals).unwrap());
}

/// The line of the converter must not go on saying that there are none.
#[test]
fn rates_that_come_in_another_mode_are_used_later() {
    for mode in [Mode::Programmer, Mode::Graphing, Mode::Date, Mode::Standard] {
        for line in ["100", "100="] {
            let mut keys = Keys::with(Fetching::Daily);
            keys.type_in(line);
            let source = keys.0.rates_to_get(now()).unwrap();
            keys.act(Action::Mode(mode));
            let job = keys.0.finish_rates(source, Some(ECB), now());
            keys.run(job);
            keys.act(Action::Mode(Mode::Converter));
            assert_eq!(keys.shown(), "93.50…", "{mode:?} {line}");
            let is_final = matches!(keys.0.shown(), Shown::Final(_));
            // Standard mode shows the line without units, so `=` no longer waits.
            let was_waiting = line.ends_with('=') && mode != Mode::Standard;
            assert_eq!(is_final, was_waiting, "{mode:?} {line}");
        }
    }
}

/// What was calculated without them comes too late.
#[test]
fn rates_can_come_before_an_answer_without_them() {
    let mut keys = Keys::with(Fetching::Daily);
    keys.act(Action::Quantity(Quantity::Length));
    keys.type_in("100=");
    let old = keys.0.act(Action::Quantity(Quantity::Currency));
    let source = keys.0.rates_to_get(now()).unwrap();
    let new = keys.0.finish_rates(source, Some(ECB), now());
    keys.run(old);
    keys.run(new);
    assert_eq!(keys.shown(), "93.50…");
}

/// Its answer comes with the old rates, while the other mode is shown.
#[test]
fn a_calculation_under_way_in_another_mode_gets_new_rates() {
    let newer = ECB
        .replace("2026-12-24", "2026-12-28")
        .replace("'1.0695'", "'1.25'");
    for (line, is_pending) in [("100", true), ("100=", true), ("100=", false)] {
        let mut keys = Keys::with_rates();
        keys.type_in(line.get(..2).unwrap());
        // The last key is still being worked on.
        let mut last = keys.0.act(Action::Edit(Insert("0".into())));
        if line.ends_with('=') {
            keys.run(last.take());
            last = keys.0.act(Action::Equals);
        }
        if !is_pending {
            keys.run(last.take());
        }
        let source = keys.0.rates_to_get(at(1, 0)).unwrap();
        keys.act(Action::Mode(Mode::Programmer));
        let new = keys.0.finish_rates(source, Some(&newer), at(1, 0));
        keys.run(last);
        keys.run(new);
        keys.act(Action::Mode(Mode::Converter));
        let wanted = if is_pending { "80" } else { "93.50…" };
        assert_eq!(keys.shown(), wanted, "{line} {is_pending}");
        let count = usize::from(line.ends_with('='));
        assert_eq!(keys.entries().len(), count, "{line} {is_pending}");
    }
}

/// Frankfurter also lists the euro, which is always 1.
#[test]
fn a_wrong_rate_of_the_euro_spoils_the_table() {
    let euro =
        |rate: &str| format!(r#"{{"date":"2026-12-24","base":"EUR","quote":"EUR","rate":{rate}}}"#);
    assert_eq!(FRANKFURTER.matches(&euro("1.0")).count(), 1);
    // Another row takes its place, so that the commas stay right.
    let other = euro("1").replace(r#""quote":"EUR""#, r#""quote":"XXX""#);
    let with = |euros: &[&str]| {
        let rows = euros.iter().map(|rate| euro(rate)).chain([other.clone()]);
        let rows: Vec<_> = rows.collect();
        FRANKFURTER.replace(&euro("1.0"), &rows.join(","))
    };
    for (euros, is_good) in [
        (&[][..], true),
        (&["1"], true),
        (&["1.0"], true),
        (&["null"], false),
        (&["0"], false),
        (&["-1"], false),
        (&["1.07"], false),
        (&["1", "1"], false),
    ] {
        let mut keys = Keys::with(Fetching::Daily);
        keys.from(Source::Frankfurter);
        let source = keys.0.rates_to_get(now()).unwrap();
        let text = with(euros);
        assert_eq!(
            keys.answer_with(source, Some(&text), now()),
            is_good,
            "{euros:?}"
        );
    }
}
