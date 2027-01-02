//! Random keys never break anything.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::{self, *};
use abacus::session::{Action, Line, MemoryKey, Mode, Session, Settings, Shown, Step, calculate};
use abacus_cas::{AngleUnit, Expr, Limits, parse};
use proptest::prelude::*;

fn text() -> impl Strategy<Value = String> {
    let parts = vec![
        "1", "2.5", "3e-4", "x", "e", "pi", "lo", "sin(", "√", "π", "−", "é", "+", "-", "×", "÷",
        "^", "!", "%", "(", ")", ",", " ", ".", "🙂", "e\u{301}", "=", "f(", "a", "hex(", "bin(",
        "0x", "0b", "F", "to hex", "to ",
    ];
    let part = proptest::sample::select(parts);
    proptest::collection::vec(part, 0..12).prop_map(|parts| parts.concat())
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        4 => text().prop_map(Insert),
        3 => (0..40usize, 0..40usize).prop_map(|(anchor, cursor)| Select { anchor, cursor }),
        1 => (text(), 0..40usize, 0..40usize)
            .prop_map(|(text, anchor, cursor)| Write { text, anchor, cursor }),
        1 => proptest::sample::select(vec![Call("sin"), Call("√"), CallWith("mod")]),
        2 => proptest::sample::select(vec![Complete("log"), Complete("mod"), Complete("pi"), Complete("hex")]),
        4 => proptest::sample::select(vec![
            Square, Cube, Reciprocal, Negate, Backspace, Delete, ClearEntry, Exponent, Open, Close,
        ]),
        1 => Just(Clear),
    ]
}

/// Mostly keys that belong together, so that many lines have an answer.
fn action() -> impl Strategy<Value = Action> {
    let values = vec![
        "1",
        "2",
        "3.5",
        "x",
        "π",
        "e",
        "√(8)",
        "1÷3",
        "sin(30)",
        "sin(1)",
        "asin(x)",
        "acos(1÷3)",
        "ln(2)",
        "mod(7,3)",
        "(2-x)",
        "ans",
        "2e-3",
        "tan(x+30)",
        "a",
        "f(2)",
        "a=3",
        "a=a",
        "f(x)=x",
        "f(x)=a×x",
        "x=1÷x",
        "hex(FF)",
        "0x1E",
        "9 to hex",
    ];
    let signs = vec!["+", "-", "×", "÷", "^2", "^", "%", "!", ")", "(", "+10%"];
    let units = vec![AngleUnit::Degrees, AngleUnit::Radians, AngleUnit::Gradians];
    let insert = |text: &str| Action::Edit(Insert(text.into()));
    prop_oneof![
        8 => (proptest::sample::select(values), proptest::sample::select(signs))
            .prop_map(move |(value, sign)| insert(&format!("{value}{sign}"))),
        3 => edit().prop_map(Action::Edit),
        2 => proptest::sample::select(vec![Square, Reciprocal, Negate, Backspace, Clear])
            .prop_map(Action::Edit),
        5 => Just(Action::Equals),
        1 => Just(Action::CloseSuggestions),
        2 => Just(Action::EqualsSign),
        2 => proptest::sample::select(vec!["a", "f", "x"]).prop_flat_map(|name| {
            proptest::sample::select(vec![
                Action::UseName(name.into()),
                Action::ForgetName(name.into()),
            ])
        }),
        1 => Just(Action::Mode(Mode::TiCalculator)),
        1 => Just(Action::Mode(Mode::Programmer)),
        2 => Just(Action::Mode(Mode::Standard)),
        3 => Just(Action::Mode(Mode::Repl)),
        3 => proptest::sample::select(vec![Step::Older, Step::Newer, Step::To(1)])
            .prop_map(Action::Step),
        1 => proptest::sample::select(units).prop_map(Action::Angle),
        1 => (0..60usize).prop_map(|digits| Action::Change(Settings {
            digits,
            history_limit: digits % 6,
            ..Settings::default()
        })),
        2 => proptest::sample::select(vec![
            Action::Recall(0),
            Action::Forget(1),
            Action::ClearHistory,
            Action::Memory(MemoryKey::Store),
            Action::Memory(MemoryKey::Recall(0)),
            Action::Memory(MemoryKey::Recall(1)),
            Action::Memory(MemoryKey::Add(0)),
        ]),
    ]
}

/// Whether two expressions agree at a few places. Equal ones can be arranged differently.
fn same_value(a: &Expr, b: &Expr) -> bool {
    let places = [(3, 10), (-7, 3), (41, 1)];
    a == b
        || places.iter().all(|(top, bottom)| {
            let x = parse(&format!("{top}/{bottom}"), &Limits::DEFAULT).unwrap();
            let x = x.tidy(&Default::default()).unwrap();
            let value = |expr: &Expr| expr.approx(15, &[("x", &x)], &Limits::DEFAULT);
            match (value(a), value(b)) {
                (Ok(a), Ok(b)) if a.to_f64().is_finite() => {
                    (a.to_f64() - b.to_f64()).abs() <= 1e-12 * a.to_f64().abs()
                }
                (Ok(a), Ok(b)) => a == b,
                (a, b) => a.is_err() && b.is_err(),
            }
        })
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_cursor_stays_between_characters(edits in proptest::collection::vec(edit(), 1..40)) {
        let mut line = Line::default();
        for edit in &edits {
            line.edit(edit);
            let (anchor, cursor) = line.selection();
            prop_assert!(line.text().is_char_boundary(anchor), "{line:?} after {edit:?}");
            prop_assert!(line.text().is_char_boundary(cursor), "{line:?} after {edit:?}");
        }
    }

    #[test]
    fn every_place_has_an_item(text in text()) {
        let line = Line::new(&text);
        for at in 0..=text.len() {
            for item in [line.item_at(at), line.word_at(at)] {
                let Some(item) = item else {
                    prop_assert!(text.is_empty());
                    continue;
                };
                prop_assert!(text.get(item.clone()).is_some_and(|item| !item.is_empty()), "{item:?}");
            }
        }
    }

    #[test]
    fn every_suggestion_can_be_accepted(
        actions in proptest::collection::vec(action(), 0..12),
        typed in "[a-z]{2}|lo|si|an|pi",
    ) {
        let mut session = Session::default();
        session.act(Action::Mode(Mode::Repl));
        for action in actions.into_iter().chain([Action::Edit(Insert(typed))]) {
            if let Some(job) = session.act(action) {
                session.finish(calculate(&job));
            }
        }
        for one in session.suggestions() {
            prop_assert!(session.line().letters().is_some());
            let mut line = session.line().clone();
            line.edit(&one.edit());
            prop_assert_eq!(line.text() == session.line().text(), one.is_typed);
            prop_assert!(line.text().contains(one.name.as_ref()));
            let (anchor, cursor) = line.selection();
            prop_assert!(anchor == cursor && line.text().is_char_boundary(cursor));
        }
    }

    #[test]
    fn answers_can_be_typed_back(actions in proptest::collection::vec(action(), 1..25)) {
        let mut session = Session::default();
        for action in actions {
            let Some(job) = session.act(action) else { continue };
            session.finish(calculate(&job));
            let (Shown::Final(answer), true) = (session.shown(), job.is_final) else { continue };
            let Some(exact) = &answer.exact else { continue };
            let settings = abacus_cas::Settings { angle: job.angle, ..Default::default() };
            let back = parse(exact, &Limits::DEFAULT).and_then(|typed| typed.tidy(&settings));
            match back {
                Ok(back) => prop_assert!(
                    same_value(&back, &answer.expr),
                    "{} gave {exact}, which is {back}",
                    job.line
                ),
                Err(error) => prop_assert!(false, "{exact} from {}: {error}", job.line),
            }
        }
    }

    #[test]
    fn old_answers_never_change(actions in proptest::collection::vec(action(), 1..25)) {
        let mut session = Session::default();
        for action in actions {
            let before = session.history().to_vec();
            let shown = format!("{action:?}");
            if let Some(job) = session.act(action) {
                session.finish(calculate(&job));
            }
            // Only the newest can be new, or get other digits.
            let old = session.history().split_last().map_or(&[][..], |(_, old)| old);
            for entry in old {
                prop_assert!(before.contains(entry), "{shown} changed {}", entry.line());
            }
        }
    }

    #[test]
    fn any_session_comes_back(actions in proptest::collection::vec(action(), 1..25)) {
        let mut session = Session::default();
        for action in actions {
            if let Some(job) = session.act(action) {
                session.finish(calculate(&job));
            }
        }
        let text = session.to_text();
        let back = Session::from_text(&text);
        prop_assert_eq!(back.history(), session.history());
        prop_assert_eq!(back.memory(), session.memory());
        prop_assert_eq!(back.to_text(), text);
    }

    #[test]
    fn no_file_stops_the_start(text in "\\PC{0,60}", cut in 0..2000usize) {
        Session::from_text(&text);
        let mut session = Session::default();
        for action in [Action::Edit(Insert("1÷3".into())), Action::Equals] {
            if let Some(job) = session.act(action) {
                session.finish(calculate(&job));
            }
        }
        let mut file = session.to_text();
        file.insert_str(file.floor_char_boundary(cut % file.len()), &text);
        Session::from_text(&file);
    }
}
