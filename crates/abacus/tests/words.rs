//! Programmer mode, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::{self, *};
use abacus::session::{
    Action, Base, Entry, Kind, MemoryKey, Mode, Note, Session, Settings, Shown, Size, Theme,
    WordShown, calculate,
};
use proptest::prelude::*;

/// Types into a session, and calculates at once where needed.
struct Keys(Session);

impl Keys {
    fn new() -> Self {
        let mut keys = Self(Session::default());
        keys.act(Action::Mode(Mode::Programmer));
        keys
    }

    fn act(&mut self, action: Action) {
        if let Some(job) = self.0.act(action) {
            self.0.finish(calculate(&job));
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
                ')' => self.edit(Close),
                c => self.edit(Insert(c.into())),
            }
        }
    }

    fn kind(&mut self, size: Size, signed: bool) {
        self.act(Action::Size(size));
        self.act(Action::Signed(signed));
    }

    fn line(&self) -> &str {
        self.0.line().text()
    }

    /// The answer in decimal, and the notes.
    fn answer(&self) -> (String, Vec<String>) {
        let (WordShown::Final(answer) | WordShown::Preview(answer)) = self.0.words().shown() else {
            panic!("{}: {:?}", self.line(), self.0.words().shown());
        };
        let notes = answer.notes.iter().map(|note| match note {
            Note::Cut { step, exact, word } => {
                let step = &self.line()[step.clone()];
                format!("{step} = {exact}, cut to {}", word.exact())
            }
            Note::Remainder { step, remainder } => {
                format!(
                    "{} leaves {}",
                    &self.line()[step.clone()],
                    remainder.exact()
                )
            }
        });
        (answer.word.to_text(Base::Decimal), notes.collect())
    }

    fn value(&self) -> String {
        self.answer().0
    }
}

#[test]
fn signs_are_written_as_words() {
    let mut keys = Keys::new();
    keys.type_in("6&3");
    assert_eq!(keys.line(), "6 and 3");
    assert!(matches!(keys.0.words().shown(), WordShown::Preview(_)));
    keys.type_in("=");
    assert!(matches!(keys.0.words().shown(), WordShown::Final(_)));
    assert_eq!(keys.0.copy().unwrap(), "2");
    for (typed, line) in [
        ("6|3", "6 or 3"),
        ("6^3", "6 xor 3"),
        ("~5", "not 5"),
        ("(~5)", "(not 5)"),
        ("6&~5", "6 and not 5"),
        ("6 & 5", "6 and  5"),
        ("1<<2>>>1", "1<<2>>>1"),
    ] {
        let mut keys = Keys::new();
        keys.type_in(typed);
        assert_eq!(keys.line(), line, "{typed}");
        let mut keys = Keys::new();
        keys.edit(Insert(typed.into()));
        assert_eq!(
            keys.line().replace("  ", " "),
            line.replace("  ", " "),
            "{typed}"
        );
    }
    // In the middle of a line, the cursor stays behind the new word.
    let mut keys = Keys::new();
    keys.type_in("63");
    keys.edit(Select {
        anchor: 1,
        cursor: 1,
    });
    keys.type_in("&");
    assert_eq!(
        (keys.line(), keys.0.line().selection()),
        ("6 and 3", (6, 6))
    );
    keys.edit(Write {
        text: "6|3".into(),
        anchor: 2,
        cursor: 2,
    });
    assert_eq!((keys.line(), keys.0.line().selection()), ("6 or 3", (5, 5)));
}

#[test]
fn answers_are_copied_as_code() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits8, true);
    keys.act(Action::Base(Base::Hex));
    keys.type_in("FF=");
    let copied = keys.0.copy().unwrap();
    assert_eq!(copied, "0xFF");
    for base in [Base::Decimal, Base::Hex, Base::Octal] {
        keys.act(Action::Base(base));
        keys.edit(Clear);
        assert_eq!(keys.0.copy(), None);
        keys.edit(Insert(copied.clone()));
        assert_eq!(keys.value(), "-1");
    }
}

#[test]
fn modes_keep_their_lines_answers_and_memory_apart() {
    let mut keys = Keys::new();
    keys.type_in("6=");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.type_in("+1");
    keys.act(Action::Mode(Mode::Scientific));
    assert_eq!((keys.line(), keys.0.shown()), ("", &Shown::Nothing));
    assert!(keys.0.memory().is_empty());
    keys.type_in("ans=");
    assert!(matches!(keys.0.shown(), Shown::Mistake(_)));
    keys.edit(Clear);
    keys.type_in("1÷3=");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.type_in("+2");
    keys.act(Action::Mode(Mode::Programmer));
    assert_eq!((keys.line(), keys.value().as_str()), ("ans+1", "7"));
    assert_eq!(keys.0.words().memory().len(), 1);
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.line(), "ans+2");
}

#[test]
fn changing_the_base_rewrites_the_line() {
    let mut keys = Keys::new();
    keys.type_in("255+1");
    let renames = keys.0.renames();
    keys.act(Action::Base(Base::Hex));
    assert_eq!((keys.line(), keys.value().as_str()), ("FF+1", "256"));
    assert_ne!(keys.0.renames(), renames, "undo must not bring back 255");
    keys.type_in("=");
    keys.act(Action::Base(Base::Binary));
    assert_eq!(keys.line(), "11111111+1");
    assert!(matches!(keys.0.words().shown(), WordShown::Final(_)));
    // The line is still finished.
    keys.type_in("+1");
    assert_eq!((keys.line(), keys.value().as_str()), ("ans+1", "257"));
    let renames = keys.0.renames();
    keys.act(Action::Mode(Mode::Scientific));
    assert_ne!(keys.0.renames(), renames, "undo must not mix up the lines");
}

#[test]
fn changing_the_size_calculates_again() {
    let mut keys = Keys::new();
    keys.type_in("200+100");
    assert_eq!(keys.answer(), ("300".into(), vec![]));
    keys.kind(Size::Bits8, false);
    let cut = || vec!["200+100 = 300, cut to 44".to_string()];
    assert_eq!(keys.answer(), ("44".into(), cut()));
    keys.type_in("=");
    keys.act(Action::Size(Size::Bits16));
    assert_eq!(keys.answer(), ("300".into(), vec![]));
    keys.act(Action::Size(Size::Bits8));
    assert_eq!(keys.answer(), ("44".into(), cut()));
    assert_eq!(keys.0.history().len(), 1);
}

#[test]
fn values_from_larger_words_are_cut_with_a_note() {
    let mut keys = Keys::new();
    keys.type_in("300=");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.kind(Size::Bits8, false);
    keys.type_in("+0=");
    assert_eq!(keys.line(), "ans+0");
    assert_eq!(
        keys.answer(),
        ("44".into(), vec!["ans = 300, cut to 44".into()])
    );
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "m1");
    assert_eq!(
        keys.answer(),
        ("44".into(), vec!["m1 = 300, cut to 44".into()])
    );
}

#[test]
fn stored_words_keep_their_names() {
    let mut keys = Keys::new();
    for number in ["5", "7"] {
        keys.type_in(number);
        keys.act(Action::Memory(MemoryKey::Store));
        keys.edit(Clear);
    }
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(1)));
    assert_eq!(keys.line(), "m2+m1");
    // `m1` stays 5 in this line.
    keys.act(Action::Memory(MemoryKey::Add(1)));
    assert_eq!(keys.0.words().memory()[1].to_string(), "17");
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(1)));
    assert_eq!(keys.line(), "m2+m1+m3");
    assert_eq!(keys.answer().0, "29");
}

#[test]
fn memory_adds_without_cutting() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits8, false);
    keys.type_in("200");
    keys.act(Action::Memory(MemoryKey::Add(0)));
    keys.act(Action::Memory(MemoryKey::Add(0)));
    assert_eq!(keys.0.words().memory()[0].to_string(), "400");
    keys.act(Action::Memory(MemoryKey::Subtract(0)));
    assert_eq!(keys.0.words().memory()[0].to_string(), "200");
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "200+m1");
    keys.act(Action::Memory(MemoryKey::Forget(0)));
    assert!(keys.0.words().memory().is_empty());
    assert_eq!(keys.answer().0, "144");
}

#[test]
fn the_next_line_continues_or_starts() {
    for (next, line) in [
        ("+", "ans+"),
        ("&", "ans and "),
        ("<<", "ans<<"),
        ("%", "ans%"),
        ("5", "5"),
        ("~", "not "),
        ("(", "("),
    ] {
        let mut keys = Keys::new();
        keys.type_in("6=");
        keys.edit(Insert(next.into()));
        assert_eq!(keys.line(), line, "{next}");
    }
    let mut keys = Keys::new();
    keys.type_in("6=");
    keys.edit(Insert(" nand ".into()));
    assert_eq!(keys.line(), "ans nand ");
    // `ans2` would be another name.
    keys.type_in("=");
    keys.edit(Clear);
    keys.type_in("ans2");
    assert_eq!(keys.line(), "ans×2");
}

#[test]
fn flipping_a_bit_starts_a_line_with_the_new_value() {
    let mut keys = Keys::new();
    keys.type_in("6=");
    keys.act(Action::Flip(0));
    assert_eq!((keys.line(), keys.value().as_str()), ("7", "7"));
    keys.act(Action::Flip(3));
    assert_eq!(keys.line(), "15");
    keys.act(Action::Flip(63));
    assert_eq!(keys.line(), "-9223372036854775793");
    keys.act(Action::Base(Base::Hex));
    keys.edit(Clear);
    keys.act(Action::Flip(4));
    assert_eq!(keys.line(), "10");
    keys.kind(Size::Bits8, true);
    keys.act(Action::Flip(8));
    assert_eq!(keys.line(), "10");
    // There is no value to change.
    keys.type_in("+(");
    keys.act(Action::Flip(0));
    assert_eq!(keys.line(), "10+(");
}

#[test]
fn keys_edit_numbers_of_every_base() {
    let edited = |line: &str, edit: Edit| {
        let mut keys = Keys::new();
        keys.act(Action::Base(Base::Hex));
        keys.edit(Insert(line.into()));
        keys.edit(edit);
        keys.line().to_string()
    };
    for (before, after) in [
        ("5", "-5"),
        ("1F", "-1F"),
        ("5+1E3", "5+(-1E3)"),
        ("5 and 3", "5 and (-3)"),
        ("5+", "5+-"),
        ("5×(1+2)", "5×(-(1+2))"),
        ("ans", "-ans"),
        ("not F", "not (-F)"),
        ("5 and ", "5 and -"),
    ] {
        assert_eq!(edited(before, Negate), after, "{before}");
        assert_eq!(edited(after, Negate), before, "{after}");
    }
    for (before, after) in [
        ("5+1E3", "5+"),
        ("5+(-1E)", "5+"),
        ("5+(1+2)", "5+"),
        ("5+", "5+"),
        ("0x1F", ""),
        ("5 and ", "5 and "),
    ] {
        assert_eq!(edited(before, ClearEntry), after, "{before}");
    }
    for (before, after) in [
        ("5 and ", "5"),
        ("5 xor", "5"),
        ("not ", ""),
        ("5 and 3", "5 and "),
        ("1F", "1"),
    ] {
        assert_eq!(edited(before, Backspace), after, "{before}");
    }
    // Powers and functions belong to the other modes.
    for edit in [Square, Reciprocal, Call("sin"), CallWith("mod"), Exponent] {
        assert_eq!(edited("5", edit), "5");
    }
}

#[test]
fn history_brings_back_the_whole_mode() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits8, false);
    keys.act(Action::Base(Base::Hex));
    keys.type_in("F0+20=");
    keys.act(Action::Mode(Mode::Standard));
    keys.act(Action::Base(Base::Decimal));
    keys.kind(Size::Bits64, true);
    keys.type_in("1÷3=");
    keys.act(Action::Recall(0));
    let words = keys.0.words();
    let kind = Kind {
        size: Size::Bits8,
        signed: false,
    };
    assert_eq!(
        (keys.0.mode(), words.base(), words.kind()),
        (Mode::Programmer, Base::Hex, kind)
    );
    assert_eq!((keys.line(), keys.value().as_str()), ("F0+20", "16"));
    assert!(matches!(words.shown(), WordShown::Final(_)));
    keys.act(Action::Recall(1));
    assert_eq!((keys.0.mode(), keys.line()), (Mode::Standard, "1÷3"));
    // The same line again is remembered once, unless its size differs.
    keys.act(Action::Recall(0));
    keys.type_in("=");
    assert_eq!(keys.0.history().len(), 3);
    keys.act(Action::Recall(2));
    keys.type_in("=");
    assert_eq!(keys.0.history().len(), 3);
    keys.act(Action::Size(Size::Bits16));
    keys.edit(Select {
        anchor: 0,
        cursor: 0,
    });
    keys.act(Action::Recall(2));
    keys.act(Action::Size(Size::Bits16));
    keys.type_in("=");
    assert_eq!(keys.0.history().len(), 4);
}

#[test]
fn the_next_line_continues_from_the_answer_on_the_screen() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits16, false);
    keys.type_in("(200+100)>>1=");
    assert_eq!(keys.value(), "150");
    keys.act(Action::Size(Size::Bits8));
    assert_eq!(keys.value(), "22");
    keys.type_in("+1=");
    assert_eq!((keys.line(), keys.value().as_str()), ("ans+1", "23"));

    let mut keys = Keys::new();
    keys.kind(Size::Bits8, false);
    keys.act(Action::Base(Base::Hex));
    keys.type_in("FF>>1=");
    keys.act(Action::Signed(true));
    assert_eq!(keys.value(), "-1");
    keys.type_in("+1=");
    assert_eq!(keys.answer(), ("0".into(), vec![]));
}

#[test]
fn a_refused_number_does_not_change_its_value_silently() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits8, true);
    keys.type_in("200");
    assert_eq!(keys.0.words().shown(), &WordShown::Nothing);
    assert_eq!(keys.0.words().repaired(), None);
    keys.act(Action::Base(Base::Hex));
    assert_eq!((keys.line(), keys.value().as_str()), ("C8", "-56"));
    assert_eq!(keys.0.words().repaired(), Some("200"));
    // It stays as long as the number does.
    keys.act(Action::Base(Base::Decimal));
    keys.type_in("+1=");
    assert_eq!((keys.line(), keys.value().as_str()), ("(-56)+1", "-55"));
    assert_eq!(keys.0.words().repaired(), Some("200"));
    keys.type_in("5");
    assert_eq!(keys.0.words().repaired(), None);

    for (from, to, line, refused) in [
        (Base::Binary, Base::Hex, "1+12", Some("12")),
        (Base::Decimal, Base::Hex, "1e5", Some("1e5")),
        (Base::Decimal, Base::Hex, "200+", Some("200")),
        (Base::Decimal, Base::Hex, "-128+ans", None),
        (Base::Hex, Base::Decimal, "0b10", None),
        (Base::Hex, Base::Decimal, "FFFFF", None),
        (Base::Hex, Base::Decimal, "FF and 1", None),
    ] {
        let mut keys = Keys::new();
        keys.act(Action::Base(from));
        keys.edit(Insert(line.into()));
        if line != "1e5" && line != "1+12" {
            keys.kind(Size::Bits8, true);
        }
        keys.act(Action::Base(to));
        assert_eq!(keys.0.words().repaired(), refused, "{line}");
    }
    // The number is edited.
    let mut keys = Keys::new();
    keys.kind(Size::Bits8, true);
    keys.type_in("1+200");
    keys.act(Action::Base(Base::Hex));
    assert_eq!(keys.0.words().repaired(), Some("200"));
    keys.edit(Backspace);
    assert_eq!((keys.line(), keys.0.words().repaired()), ("1+C", None));
}

#[test]
fn mistakes_wait_for_equals() {
    let mut keys = Keys::new();
    keys.act(Action::Base(Base::Hex));
    keys.type_in("0b10");
    assert_eq!(keys.0.words().shown(), &WordShown::Nothing);
    keys.type_in("=");
    assert!(matches!(keys.0.words().shown(), WordShown::Mistake(_)));
    assert!(keys.0.history().is_empty());
    keys.act(Action::Base(Base::Decimal));
    assert_eq!(keys.value(), "2");
    keys.edit(Clear);
    assert_eq!(keys.0.words().shown(), &WordShown::Nothing);
    keys.type_in("=");
    assert_eq!(keys.0.words().shown(), &WordShown::Nothing);
}

#[test]
fn equals_moves_the_cursor_to_the_mistake() {
    let mut keys = Keys::new();
    keys.edit(Insert("1÷0+5".into()));
    keys.edit(Select {
        anchor: 0,
        cursor: 0,
    });
    keys.act(Action::Equals);
    let WordShown::Mistake(mistake) = keys.0.words().shown() else {
        panic!("{:?}", keys.0.words().shown());
    };
    let end = mistake.span.clone().unwrap().end;
    assert!(end > 0 && end < keys.line().len());
    assert_eq!(keys.0.line().selection(), (end, end));
}

#[test]
fn files_of_the_first_version_still_load() {
    let session = Session::from_text(include_str!("saved-1.ron"));
    let lines: Vec<_> = session.history().iter().map(Entry::line).collect();
    assert_eq!(lines, ["sin(60)+π÷4", "0.1+0.2", "√(8)", "ans+m1"]);
    assert!(
        session
            .history()
            .iter()
            .all(|entry| matches!(entry, Entry::Exact(_)))
    );
    assert_eq!(session.memory().len(), 1);
    assert_eq!(session.mode(), Mode::Scientific);
    assert_eq!(
        (session.settings().digits, session.settings().theme),
        (20, Theme::Dark)
    );
    let mut keys = Keys(session);
    keys.type_in("ans+1=");
    let Shown::Final(answer) = keys.0.shown() else {
        panic!()
    };
    let decimal = &answer.decimal.as_ref().unwrap().text;
    assert!(decimal.starts_with("4.12842712474619"), "{decimal}");
    assert_eq!(keys.0.history().len(), 5);
}

#[test]
fn programmer_mode_is_saved() {
    let mut keys = Keys::new();
    keys.kind(Size::Bits16, false);
    keys.act(Action::Base(Base::Hex));
    keys.type_in("FFFF+2=");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.type_in("-1=");
    let text = keys.0.to_text();
    let mut back = Keys(Session::from_text(&text));
    assert_eq!(back.0.history(), keys.0.history());
    assert_eq!(back.0.words().memory(), keys.0.words().memory());
    assert_eq!(
        (back.0.words().base(), back.0.words().kind()),
        (Base::Hex, keys.0.words().kind())
    );
    assert_eq!(back.0.mode(), Mode::Programmer);
    assert_eq!(back.0.to_text(), text);
    back.type_in("ans+5");
    assert_eq!((back.line(), back.value().as_str()), ("ans+5", "5"));

    // One bad entry does not cost the others.
    let damaged = Session::from_text(&text.replace("FFFF+2", "FFFF+"));
    assert_eq!(damaged.history().len(), 1);
}

fn action() -> impl Strategy<Value = Action> {
    let texts = vec![
        "1", "7F", "300", "0b1", "0x1F", "&", "|", "^", "~", "+", "-", "×", "÷", "%", "<<", ">>",
        ">>>", " rol ", " nand ", "(", ")", " ", ".", "é", "ans", "sin(", "√",
    ];
    let edits = vec![
        Negate,
        Backspace,
        Delete,
        ClearEntry,
        Close,
        Clear,
        Square,
        Call("sin"),
    ];
    prop_oneof![
        12 => proptest::sample::select(texts).prop_map(|text| Action::Edit(Insert(text.into()))),
        4 => proptest::sample::select(edits).prop_map(Action::Edit),
        2 => (0..30usize, 0..30usize)
            .prop_map(|(anchor, cursor)| Action::Edit(Select { anchor, cursor })),
        4 => Just(Action::Equals),
        2 => proptest::sample::select(Base::ALL.to_vec()).prop_map(Action::Base),
        2 => proptest::sample::select(Size::ALL.to_vec()).prop_map(Action::Size),
        1 => any::<bool>().prop_map(Action::Signed),
        1 => (0..70u32).prop_map(Action::Flip),
        1 => proptest::sample::select(vec![
            Mode::Standard, Mode::Programmer, Mode::Programmer, Mode::Programmer,
        ]).prop_map(Action::Mode),
        2 => proptest::sample::select(vec![
            Action::Recall(0),
            Action::Recall(1),
            Action::Forget(1),
            Action::Memory(MemoryKey::Store),
            Action::Memory(MemoryKey::Recall(0)),
            Action::Memory(MemoryKey::Add(0)),
            Action::Memory(MemoryKey::Subtract(0)),
            Action::Change(Settings { history_limit: 5, ..Settings::default() }),
        ]),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_keys_give_the_right_answer(actions in proptest::collection::vec(action(), 1..40)) {
        let mut keys = Keys::new();
        for action in actions {
            let is_equals = action == Action::Equals;
            keys.act(action);
            let (anchor, cursor) = keys.0.line().selection();
            prop_assert!(keys.line().is_char_boundary(anchor) && keys.line().is_char_boundary(cursor));
            if let (Some(Entry::Word(entry)), true) = (keys.0.history().last(), is_equals) {
                let known = entry.known.iter();
                let known: Vec<_> = known
                    .map(|(name, value)| abacus_words::Known { name, value: *value })
                    .collect();
                let answer = abacus_words::calculate(&entry.line, entry.base, entry.kind, &known);
                prop_assert_eq!(answer.as_ref(), Ok(&entry.answer));
            }
        }
        let text = keys.0.to_text();
        let back = Session::from_text(&text);
        prop_assert_eq!(back.history(), keys.0.history());
        prop_assert_eq!(back.words().memory(), keys.0.words().memory());
        prop_assert_eq!(back.to_text(), text);
    }

    #[test]
    fn typing_goes_on_from_what_is_shown(
        first in 1..100u32,
        steps in proptest::collection::vec((proptest::sample::select(vec![
            "+", "-", "×", "÷", "%", "<<", ">>", ">>>", " and ", " xor ", " nor ", " rol ",
        ]), 1..100u32), 0..5),
        changes in proptest::collection::vec(prop_oneof![
            proptest::sample::select(Base::ALL.to_vec()).prop_map(Action::Base),
            proptest::sample::select(Size::ALL.to_vec()).prop_map(Action::Size),
            any::<bool>().prop_map(Action::Signed),
        ], 1..5),
    ) {
        let mut keys = Keys::new();
        let steps = steps.iter().map(|(sign, number)| format!("{sign}{number}"));
        keys.edit(Insert(first.to_string() + &steps.collect::<String>()));
        keys.act(Action::Equals);
        let is_final = |keys: &Keys| matches!(keys.0.words().shown(), WordShown::Final(_));
        prop_assume!(is_final(&keys));
        changes.into_iter().for_each(|action| keys.act(action));
        prop_assume!(is_final(&keys));
        let value = keys.value();
        keys.type_in("+0=");
        prop_assert_eq!(keys.line(), "ans+0");
        prop_assert_eq!(keys.answer(), (value, vec![]));
    }
}

#[test]
fn a_closed_bracket_shows_its_value_here_too() {
    let mut keys = Keys::new();
    keys.act(Action::Mode(Mode::Programmer));
    keys.type_in("2*(3+4)");
    assert_eq!(keys.0.copy().as_deref(), Some("7"));
    keys.type_in("+1");
    assert_eq!(keys.0.copy().as_deref(), Some("15"));
    keys.type_in("+(1+1)");
    keys.act(Action::Equals);
    assert_eq!(keys.0.copy().as_deref(), Some("17"));
    keys.type_in(" ");
    assert_eq!(keys.0.line().text(), "2*(3+4)+1+(1+1)");
}

#[test]
fn memory_does_not_join_the_digits_after_it() {
    let mut keys = Keys::new();
    keys.act(Action::Base(Base::Hex));
    keys.type_in("5=");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.edit(Clear);
    keys.type_in("A");
    keys.edit(Select {
        anchor: 0,
        cursor: 0,
    });
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "m1×A");
}

#[test]
fn a_typed_word_goes_on_from_the_answer() {
    for typed in ["nand 3", "and 3", "xor(3)", "ROL 3"] {
        for is_pasted in [false, true] {
            let mut keys = Keys::new();
            keys.type_in("6=");
            if is_pasted {
                keys.edit(Insert(typed.into()));
            } else {
                keys.type_in(typed);
            }
            assert_eq!(keys.line(), format!("ans {typed}"));
        }
    }
    // These start a line of their own.
    for typed in ["not 3", "(3)", "andy "] {
        let mut keys = Keys::new();
        keys.type_in("6=");
        keys.type_in(typed);
        assert_eq!(keys.line(), typed);
    }
    let mut keys = Keys::new();
    keys.type_in("and 3");
    assert_eq!(keys.line(), "and 3");
}

#[test]
fn memory_and_words_stay_apart() {
    for (before, after, line) in [
        ("5 and", "", "5 and m1"),
        ("not", "", "not m1"),
        ("", "and 3", "m1 and 3"),
        ("", " and 3", "m1 and 3"),
        ("5", "", "5×m1"),
    ] {
        let mut keys = Keys::new();
        keys.type_in("2=");
        keys.act(Action::Memory(MemoryKey::Store));
        keys.edit(Clear);
        keys.type_in(before);
        keys.type_in(after);
        let place = before.len();
        keys.edit(Select {
            anchor: place,
            cursor: place,
        });
        keys.act(Action::Memory(MemoryKey::Recall(0)));
        assert_eq!(keys.line(), line);
    }
}

#[test]
fn groups_of_digits_can_be_pasted() {
    for (base, pasted, line) in [
        (Base::Binary, "1111 0000", "11110000"),
        (Base::Binary, "0001 0010 1100\n", "000100101100"),
        (Base::Hex, "7F FFFF", "7FFFFF"),
        (Base::Octal, "1 234", "1234"),
        (Base::Decimal, "-1 234 567", "-1234567"),
        // These are no groups.
        (Base::Binary, "1111 000", "1111 000"),
        (Base::Decimal, "1 23", "1 23"),
        (Base::Binary, "1111 2000", "1111 2000"),
        (Base::Hex, "12345 6789", "12345 6789"),
    ] {
        let mut keys = Keys::new();
        keys.act(Action::Base(base));
        keys.edit(Insert(pasted.into()));
        assert_eq!(keys.line().trim_end(), line);
    }
}

#[test]
fn a_bracket_goes_around_selected_words() {
    let all = Select {
        anchor: 0,
        cursor: "F0 or 0F".len(),
    };
    for ending in ["", "="] {
        let mut keys = Keys::new();
        keys.act(Action::Base(Base::Hex));
        keys.type_in("F0 or 0F");
        keys.type_in(ending);
        keys.edit(all.clone());
        keys.edit(Open);
        assert_eq!(keys.line(), "(F0 or 0F)");
        keys.edit(Clear);
        keys.edit(Open);
        assert_eq!(keys.line(), "(");
    }
}
