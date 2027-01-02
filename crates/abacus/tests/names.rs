//! Variables and functions of the user.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::{self, *};
use abacus::session::{
    Action, Job, Meaning, MemoryKey, Mode, Outcome, Own, Session, Settings, Shown, Step, calculate,
};
use std::time::{Duration, Instant};

/// A session that calculates each job at once.
struct Keys(Session);

impl Keys {
    fn act(&mut self, action: Action) -> &mut Self {
        if let Some(job) = self.0.act(action) {
            self.0.finish(calculate(&job));
        }
        self
    }

    /// Types characters. `=` is the one of a keyboard, and `\n` is Enter.
    fn type_in(&mut self, keys: &str) -> &mut Self {
        for key in keys.chars() {
            self.act(match key {
                '=' => Action::EqualsSign,
                '\n' => Action::Equals,
                ')' => Action::Edit(Close),
                key => Action::Edit(Insert(key.into())),
            });
        }
        self
    }

    fn write(&mut self, line: &str) -> &mut Self {
        self.act(Action::Edit(Clear));
        self.act(Action::Edit(Insert(line.into())))
    }

    fn line(&self) -> &str {
        self.0.line().text()
    }

    /// The main form of the answer so far, or nothing.
    fn preview(&self) -> String {
        match self.0.shown() {
            Shown::Preview(answer) => answer.text().unwrap().clone(),
            Shown::Nothing => String::new(),
            other => panic!("{other:?}"),
        }
    }

    fn pairs(&self) -> Vec<String> {
        let pairs = self.0.pairs().into_iter();
        pairs
            .filter_map(|(_, entry)| entry.exact())
            .map(|entry| format!("{} → {}", entry.line, entry.answer.text().unwrap()))
            .collect()
    }

    fn last(&self) -> String {
        self.pairs().pop().unwrap()
    }

    /// The names with what they stand for, the newest first.
    fn names(&self) -> Vec<String> {
        self.0.own().iter().map(written).collect()
    }
}

fn written(own: &Own) -> String {
    match &own.meaning {
        Meaning::Value(answer) => format!("{} = {}", own.form(), answer.text().unwrap()),
        Meaning::Function { body, .. } => format!("{} = {body}", own.form()),
    }
}

fn repl(typed: &str) -> Keys {
    let mut keys = Keys(Session::default());
    keys.act(Action::Mode(Mode::Repl));
    keys.type_in(typed);
    keys
}

/// Calculates a line after some definitions.
fn after(definitions: &[&str], line: &str) -> Outcome {
    let mut keys = repl("");
    for one in definitions {
        keys.write(one).act(Action::Equals);
        assert_eq!(keys.line(), "", "{one}: {:?}", keys.0.shown());
    }
    keys.0.act(Action::Edit(Insert(line.into())));
    let job: Job = keys.0.act(Action::Equals).unwrap();
    calculate(&job)
}

fn value(definitions: &[&str], line: &str) -> String {
    let outcome = after(definitions, line);
    let answer = outcome
        .result
        .unwrap_or_else(|mistake| panic!("{line}: {mistake:?}"));
    answer.text().unwrap().clone()
}

/// What is wrong with a line, and the part that is underlined.
fn mistake(definitions: &[&str], line: &str) -> (String, String) {
    let mistake = after(definitions, line).result.unwrap_err();
    (mistake.message, line[mistake.span.unwrap()].to_string())
}

#[test]
fn definitions_are_read() {
    for (line, name) in [
        ("a=5", "a = 5"),
        (" a = 5 ", "a = 5"),
        ("rate_2 = 0.19", "rate_2 = 0.19"),
        ("A=2^3", "A = 8"),
        ("f(x)=x^2", "f(x) = x^2"),
        ("f( x , y ) = x+y ", "f(x, y) = x+y"),
        ("f (x) = (x+1", "f(x) = (x+1)"),
        ("f(f) = f+1", "f(f) = f+1"),
    ] {
        let defined = after(&[], line).defined.unwrap();
        assert_eq!(written(&defined), name, "{line}");
    }
    assert_eq!(after(&[], "2+3").defined, None);
}

#[test]
fn wrong_definitions_are_explained() {
    let known = &["a=5", "g(x)=x+a", "h(x)=g(x)"][..];
    for (line, message, span) in [
        ("c = b+1", "b has no value yet", "b"),
        ("f(x) = b×x", "b has no value yet", "b"),
        (
            "sin = 3",
            "sin has a meaning already. Choose another name",
            "sin",
        ),
        (
            "ans = 3",
            "ans has a meaning already. Choose another name",
            "ans",
        ),
        (
            "m12 = 3",
            "m12 has a meaning already. Choose another name",
            "m12",
        ),
        ("π = 3", "π has a meaning already. Choose another name", "π"),
        (
            "f(e) = 2",
            "e has a meaning already. Choose another name",
            "e",
        ),
        ("f(x) = f(x-1)", "f cannot use itself", "f"),
        ("g(x) = 2+h(x)", "g would use itself, through h", "h"),
        ("f(x, x) = x", "x is there twice", "x"),
        ("2+3 = 5", "Only a name can stand before =", "2+3"),
        ("= 5", "Only a name can stand before =", ""),
        ("f(x)+1 = 5", "Only a name can stand before =", "f(x)+1"),
        ("f(2) = 5", "Only names can stand in these brackets", "(2)"),
        ("f() = 5", "Only names can stand in these brackets", "()"),
        ("f(x) = ans+x", "A formula cannot use ans", "ans"),
        ("f(x) = m1×x", "A formula cannot use m1", "m1"),
        ("a = ", "Something is missing at the end", ""),
        ("f(x) = ", "Something is missing at the end", ""),
        ("a=2+3=5", "This character has no meaning here", "="),
        ("f(x) = x÷(1-1)", "Cannot divide by zero", "(1-1)"),
        // The formula that is shown would mix both.
        (
            "f(a) = g(1)+a",
            "a has a meaning in g. Choose another name",
            "a",
        ),
    ] {
        let expected = (message.to_string(), span.to_string());
        assert_eq!(mistake(known, line), expected, "{line}");
        assert_eq!(after(known, line).defined, None, "{line}");
    }
}

#[test]
fn answers_use_names() {
    let f = &["a=5", "f(x)=a×x^2+1"][..];
    assert_eq!(value(f, "f(3)+a"), "51");
    assert_eq!(value(&["h(x,y)=x-y", "h2(x)=h(x,1)"], "h2(5)"), "4");
    // What is in the brackets is not the variable.
    assert_eq!(value(&["x=9", "q(x)=x^2"], "q(2)+x"), "13");
    assert_eq!(value(&["b=2", "b(x)=x+1"], "b(2)"), "3");
    assert_eq!(value(&["r(x)=0.5x"], "r(1)"), "0.5");
    assert_eq!(value(&["d=0.5"], "d×3"), "1.5");
    assert_eq!(value(&["s(x)=sin(x)"], "s(30)"), "1/2");
    assert_eq!(value(&["w=2"], "c+c"), "2c");
    for (definitions, line, message, span) in [
        (&["i(x)=1÷x"][..], "2+i(0)", "Cannot divide by zero", "i(0)"),
        (f, "f(1,2)", "f takes 1 value, not 2", "f(1,2)"),
        (f, "f()", "f takes 1 value", "f()"),
        (f, "1+f", "Write f with brackets: f(…)", "f"),
    ] {
        let expected = (message.to_string(), span.to_string());
        assert_eq!(mistake(definitions, line), expected, "{line}");
    }
}

#[test]
fn defining_shows_what_was_defined() {
    let f = after(&["a=5"], "f(x) = a×x^2+1");
    let shown = f.result.unwrap();
    assert!(shown.exact.unwrap().contains('a') && shown.decimal.is_none());
    let defined = after(&["a=5"], "a=a+1").defined.unwrap();
    assert_eq!(written(&defined), "a = 6");
}

#[test]
fn what_uses_something_gone_says_so() {
    let mut keys = repl("g(x)=2x\nf(x)=g(x)+1\nk=3\nj(x)=k×x\n");
    keys.act(Action::ForgetName("g".into()));
    keys.act(Action::ForgetName("k".into()));
    for (line, message, span) in [
        ("1+f(1)", "f uses g, which is gone", 2..3),
        ("j(1)", "j uses k, which is gone", 0..1),
    ] {
        keys.write(line).act(Action::Equals);
        let Shown::Mistake(mistake) = keys.0.shown() else {
            panic!("{line}")
        };
        assert_eq!(mistake.message, message);
        assert_eq!(mistake.span, Some(span));
    }
    // It works again with another one, unless that takes other values.
    keys.write("g(x)=3x").act(Action::Equals);
    keys.write("f(1)").act(Action::Equals);
    assert_eq!(keys.last(), "f(1) → 4");
    keys.write("g(x,y)=x").act(Action::Equals);
    keys.write("f(1)").act(Action::Equals);
    let Shown::Mistake(mistake) = keys.0.shown() else {
        panic!()
    };
    assert_eq!(mistake.message, "In f: g takes 2 values, not 1");
}

#[test]
fn equals_is_a_sign_only_where_it_defines() {
    let mut known = repl("a=5\nf(x)=x+1\n");
    for (line, is_sign) in [
        ("b", true),
        ("a", true),
        ("f(x)", true),
        ("f(y, x)", true),
        ("f", true),
        ("g(a)", true),
        ("pi", false),
        ("ans", false),
        ("m1", false),
        ("sin(x)", false),
        ("2+a", false),
        ("f(2)", false),
        ("f(a)", false),
        ("b=5", false),
        ("", false),
    ] {
        known.write(line);
        known.0.act(Action::EqualsSign);
        let after = known.line().strip_prefix(line).unwrap().to_string();
        assert_eq!(after == "=", is_sign, "{line}");
        // The next one starts clean.
        known.act(Action::Mode(Mode::Standard));
        known.act(Action::Edit(Clear));
        known.act(Action::Mode(Mode::Repl));
    }
    known.write("bc").act(Action::Edit(Edit::Select {
        anchor: 1,
        cursor: 1,
    }));
    known.0.act(Action::EqualsSign);
    assert!(!known.line().contains('='));

    for mode in [Mode::Standard, Mode::Scientific, Mode::Converter] {
        let mut keys = Keys(Session::default());
        keys.act(Action::Mode(mode)).type_in("b=");
        assert_eq!(keys.line(), "b", "{mode:?}");
    }
}

#[test]
fn names_stay_and_change() {
    let mut keys = repl("a=5\nf(x)=a×x^2+1\nans+1\nf(3)+a\n");
    let before = keys.pairs();
    assert_eq!(before[0], "a=5 → 5");
    assert_eq!(before[2..], ["ans+1 → 6", "f(3)+a → 51"]);
    keys.type_in("a=7\nf(3)+a\n");
    assert_eq!(keys.pairs()[..4], before);
    assert_eq!(keys.last(), "f(3)+a → 71");
    assert_eq!(keys.names(), ["a = 7", "f(x) = a×x^2+1"]);
    // One name has one meaning.
    keys.type_in("f=2\n2f\n");
    assert_eq!(keys.last(), "2f → 4");
    assert_eq!(keys.names(), ["f = 2", "a = 7"]);
    keys.act(Action::ClearHistory);
    assert_eq!(keys.names().len(), 2);
}

#[test]
fn a_line_that_comes_back_uses_todays_value() {
    let mut keys = repl("a=5\na×2\na=7\n");
    for _ in 0..2 {
        keys.act(Action::Step(Step::Older));
    }
    assert_eq!((keys.line(), keys.preview().as_str()), ("a×2", "14"));
    assert_eq!(keys.pairs()[1], "a×2 → 10");
    keys.act(Action::Equals);
    assert_eq!(keys.pairs(), ["a=5 → 5", "a×2 → 10", "a=7 → 7", "a×2 → 14"]);
    // The same from the history of another mode.
    keys.act(Action::Mode(Mode::Standard));
    keys.act(Action::Recall(1));
    assert_eq!((keys.line(), keys.preview().as_str()), ("a×2", "14"));
}

#[test]
fn a_function_that_changed_or_is_gone_shows_no_old_answer() {
    let mut keys = repl("f(x)=x+1\nf(1)\nf(x)=x+2\n");
    let back = |keys: &mut Keys| {
        keys.act(Action::Step(Step::To(1)));
        keys.preview()
    };
    assert_eq!(back(&mut keys), "3");
    keys.act(Action::ForgetName("f".into()));
    assert_eq!(back(&mut keys), "");
}

#[test]
fn ans_of_an_old_line_stays() {
    let mut keys = repl("a=5\n3\nans×a\na=7\n");
    keys.act(Action::Step(Step::To(2)));
    assert_eq!((keys.line(), keys.preview().as_str()), ("ans×a", "21"));
}

#[test]
fn a_letter_keeps_its_answer_until_it_is_a_name() {
    let mut keys = repl("c+c\nc=4\n");
    keys.act(Action::Step(Step::To(0)));
    assert_eq!(keys.preview(), "8");
}

#[test]
fn a_deleted_name_is_a_letter_again() {
    let mut keys = repl("a=5\n");
    let late = keys.0.act(Action::Edit(Insert("a×2".into()))).unwrap();
    keys.act(Action::ForgetName("a".into()));
    assert_eq!(keys.preview(), "2a");
    keys.0.finish(calculate(&late));
    assert_eq!(keys.preview(), "2a");
    assert!(keys.names().is_empty());
}

#[test]
fn a_name_deleted_while_its_line_is_calculated_stays_deleted() {
    let mut keys = repl("a=5\n");
    keys.act(Action::Edit(Insert("b=a+1".into())));
    let job = keys.0.act(Action::Equals).unwrap();
    keys.act(Action::ForgetName("a".into()));
    keys.0.finish(calculate(&job));
    assert_eq!(keys.names(), ["b = 6"]);
}

#[test]
fn other_digits_do_not_define_again() {
    let mut keys = repl("a=1÷3\na=a+1\n");
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.line(), "a=a+1");
    let digits = |digits| {
        Action::Change(Settings {
            digits,
            ..Settings::default()
        })
    };
    let shown = |keys: &Keys| match keys.0.shown() {
        Shown::Final(answer) => (
            answer.text().unwrap().clone(),
            answer.decimal.clone().unwrap().text,
        ),
        other => panic!("{other:?}"),
    };
    keys.act(digits(8));
    assert_eq!(shown(&keys), ("4/3".into(), "1.3333333".into()));
    assert_eq!(keys.names(), ["a = 4/3"]);
    assert_eq!(keys.0.history().len(), 2);

    // The line that is shown keeps what it was calculated with.
    let mut keys = repl("f(x)=x÷3\nf(2)\n");
    keys.act(Action::Mode(Mode::Standard));
    keys.act(Action::ForgetName("f".into()));
    keys.act(digits(8));
    assert_eq!(shown(&keys), ("2/3".into(), "0.66666667".into()));
}

#[test]
fn a_function_is_no_last_answer() {
    let mut keys = repl("7\nf(x)=x+1\n+1\n");
    assert_eq!(keys.last(), "ans+1 → 8");
    // There is none that a sign could go on from.
    keys = repl("f(x)=x+1\n-3\n");
    assert_eq!(keys.last(), "-3 → -3");
}

#[test]
fn a_bracket_of_a_definition_has_no_value_of_its_own() {
    let mut keys = repl("x=9\n");
    keys.act(Action::Edit(Insert("f(x)=2(x+1".into())));
    keys.act(Action::Edit(Close));
    assert_eq!(keys.0.closed(), None);
    assert!(keys.preview().contains('x'), "{}", keys.preview());
}

#[test]
fn names_from_the_list_are_typed() {
    let mut keys = repl("a=5\nf(x)=x+1\nh(x,y)=x+y\n");
    let used = |keys: &mut Keys, before: &str, name: &str| {
        keys.act(Action::Edit(Clear));
        keys.act(Action::Edit(Insert(before.into())));
        keys.act(Action::UseName(name.into()));
        keys.line().to_string()
    };
    for (before, name, after) in [
        ("2", "a", "2×a"),
        ("", "a", "a"),
        ("2+", "f", "2+f("),
        ("2+30", "f", "2+f(30)"),
        ("7", "h", "h(7,"),
        ("7", "gone", "7"),
    ] {
        assert_eq!(used(&mut keys, before, name), after);
    }
    let mut keys = repl("3\nf(x)=x+1\n");
    keys.act(Action::UseName("f".into()));
    assert_eq!(keys.line(), "f(");
}

#[test]
fn stored_values_and_names_live_together() {
    let mut keys = repl("4\n");
    keys.act(Action::Memory(MemoryKey::Store));
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "m1");
    keys.act(Action::Edit(Clear));
    keys.type_in("a=");
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    keys.type_in("+1\n");
    assert_eq!(keys.names(), ["a = 5"]);
}

#[test]
fn names_can_end_in_digits() {
    // After `ans`, a digit gets a sign, since nobody can name anything `ans2`.
    let keys = repl("a=5\na2=3\na2+a\n");
    assert_eq!(keys.last(), "a2+a → 8");
}

#[test]
fn a_chain_of_functions_ends_at_once() {
    let started = Instant::now();
    let mut keys = repl("f0(x)=x\n");
    for number in 1..=40 {
        let before = number - 1;
        keys.write(&format!("f{number}(x)=f{before}(x)+f{before}(x)"));
        keys.act(Action::Equals);
    }
    // Those that cannot be calculated any more are not defined.
    assert!(matches!(keys.0.shown(), Shown::Mistake(_)));
    assert!(keys.names().len() < 40);
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn own_names_are_suggested() {
    let keys = repl("grad=1\nrate=0.19\narea(r)=pi×r^2\nRaw=2\nra");
    let names: Vec<_> = (keys.0.suggestions().into_iter())
        .map(|one| one.name.to_string())
        .collect();
    assert_eq!(names[..2], ["Raw", "rate"]);
    assert!(names.contains(&"grad".to_string()));
    let rate = &keys.0.suggestions()[1];
    assert_eq!(rate.value.as_deref(), Some("0.19"));
    assert_eq!((rate.help.as_ref(), rate.forms.len()), ("Your variable", 0));

    let keys = repl("area(r)=pi×r^2\nar");
    let area = &keys.0.suggestions()[0];
    assert_eq!((area.name.as_ref(), area.help.as_ref()), ("area", "pi×r^2"));
    assert_eq!(area.forms, ["area(r)"]);

    // What was typed in full is meant.
    let keys = repl("pixel=2\nsinus=3\npi");
    assert_eq!(keys.0.suggestions()[0].name, "pi");
}

#[test]
fn own_names_are_completed() {
    for (before, after, cursor) in [
        ("ar|30", "area(30)", 8),
        ("ar|sin(60)", "area(sin(60))", 13),
        ("ar|", "area(", 5),
        ("2+ra|", "2+rate", 6),
        ("ra|(2)", "rate×(2)", 6),
        ("hy|7", "hyp(7,", 6),
        ("hy|(3,4)", "hyp(3,4)", 8),
    ] {
        let mut keys = repl("area(r)=pi×r^2\nrate=2\nhyp(x,y)=√(x^2+y^2)\n");
        let at = before.find('|').unwrap();
        keys.write(&before.replace('|', ""));
        let (anchor, cursor_at) = (at - 1, at - 1);
        keys.act(Action::Edit(Select {
            anchor,
            cursor: cursor_at,
        }));
        // Typing opens the list.
        keys.act(Action::Edit(Delete));
        keys.act(Action::Edit(Insert(before[at - 1..at].into())));
        let edit = keys.0.suggestions()[0].edit();
        keys.act(Action::Edit(edit));
        assert_eq!(keys.line(), after, "{before}");
        assert_eq!(keys.0.line().selection().1, cursor, "{before}");
    }
}

#[test]
fn names_survive_a_restart() {
    let keys = repl("a=1÷3\nr(x)=0.5x\nf(x, y)=a×x+r(y)\n7\ng(x)=√(x\n");
    let text = keys.0.to_text();
    let (session, is_whole) = Session::read(&text);
    assert!(is_whole);
    assert_eq!(session.own(), keys.0.own());
    assert_eq!(session.to_text(), text);
    let mut keys = Keys(session);
    keys.type_in("f(3,4)\n");
    assert_eq!(keys.last(), "f(3,4) → 3");
}

#[test]
fn ans_after_a_restart_is_no_formula() {
    let keys = repl("7\nf(x)=x+1\n");
    let mut keys = Keys(Session::from_text(&keys.0.to_text()));
    keys.type_in("+1\n");
    assert_eq!(keys.last(), "ans+1 → 8");
}

#[test]
fn a_finished_line_keeps_its_values_after_a_restart() {
    let keys = repl("a=5\na÷3\n");
    let mut keys = Keys(Session::from_text(&keys.0.to_text()));
    keys.act(Action::ForgetName("a".into()));
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.line(), "a÷3");
    keys.act(Action::Change(Settings {
        digits: 8,
        ..Settings::default()
    }));
    let Shown::Final(answer) = keys.0.shown() else {
        panic!("{:?}", keys.0.shown())
    };
    assert_eq!(answer.decimal.as_ref().unwrap().text, "1.6666667");
}

#[test]
fn damaged_names_cost_only_themselves() {
    let keys = repl("a=5\nb=6\nf(x)=x+1\ng(x)=f(x)\n");
    let text = keys.0.to_text();
    for (old, new, left) in [
        ("name:\"b\"", "name:\"sin\"", 3),
        ("name:\"b\"", "name:\"a\"", 3),
        ("name:\"b\"", "name:\"2b\"", 3),
        ("name:\"b\"", "name:\"b=\"", 3),
        ("name:\"b\"", "name:\"b(x)\"", 3),
        ("name:\"b\"", "nome:\"b\"", 3),
        ("body:\"x+1\"", "body:\"x+\"", 3),
        ("body:\"x+1\"", "body:\"ans\"", 3),
        ("body:\"x+1\"", "body:\"\"", 3),
        (
            "parameters:[\"x\"],body:\"x+1\"",
            "parameters:[],body:\"1\"",
            3,
        ),
        (
            "parameters:[\"x\"],body:\"x+1\"",
            "parameters:[\"x\",\"x\"],body:\"x\"",
            3,
        ),
    ] {
        let damaged = text.replacen(old, new, 1);
        assert_ne!(damaged, text, "{old}");
        let (session, is_whole) = Session::read(&damaged);
        assert!(!is_whole, "{new}");
        assert_eq!(session.own().len(), left, "{new}");
        assert_eq!(session.history().len(), 4);
    }
    // One that uses something that is gone is fine.
    let mut keys = keys;
    keys.act(Action::ForgetName("f".into()));
    let (session, is_whole) = Session::read(&keys.0.to_text());
    assert!(is_whole);
    assert_eq!(session.own().len(), 3);
}

#[test]
fn files_of_the_twelfth_version_still_load() {
    let text = include_str!("saved-12.ron");
    let (session, is_whole) = Session::read(text);
    assert!(is_whole && text.starts_with("(version:12,"));
    let mut keys = Keys(session);
    assert_eq!(
        keys.names(),
        ["hyp(x, y) = √(x^2+y^2)", "f(x) = a×x^2+1", "a = 5"]
    );
    assert_eq!(keys.pairs()[2], "f(3)+a → 51");
    assert!(text.contains(",ans:Some((exact:\"51\""));
    keys.type_in("hyp(3,4)+a\n");
    assert_eq!(keys.last(), "hyp(3,4)+a → 10");

    let (older, is_whole) = Session::read(include_str!("saved-11.ron"));
    assert!(is_whole && older.own().is_empty());
}

#[test]
fn names_that_numbers_are_written_with_are_taken() {
    // `2E+3` is a number, so it could not use a variable `E`.
    for name in ["E", "E1", "e2", "E1x"] {
        let message = format!("{name} has a meaning already. Choose another name");
        let line = format!("{name}=5");
        assert_eq!(mistake(&[], &line), (message.clone(), name.into()));
        assert_eq!(mistake(&[], &format!("f({name})=5")).0, message);
    }
    assert_eq!(value(&["Ex=5"], "2Ex"), "10");
}

#[test]
fn a_space_before_a_bracket_changes_nothing() {
    let mut keys = repl("");
    for line in ["h(x,y)=x-y", "f(x)=2h  (x , 1)+x (2)", "g(x)=f (x)+1"] {
        keys.write(line).act(Action::Equals);
    }
    assert_eq!(keys.names()[1], "f(x) = 2h(x , 1)+x (2)");
    let (session, is_whole) = Session::read(&keys.0.to_text());
    assert!(is_whole);
    assert_eq!(session.own(), keys.0.own());

    keys.write("f (3)").act(Action::Equals);
    assert_eq!(keys.last(), "f (3) → 10");
    keys.write("f=3").act(Action::Equals);
    keys.write("g(2)").act(Action::Equals);
    assert!(matches!(keys.0.shown(), Shown::Mistake(_)));
    // The answer of a function that is gone does not come back.
    keys.act(Action::ForgetName("f".into()));
    keys.act(Action::Step(Step::To(3)));
    assert_eq!((keys.line(), keys.preview().as_str()), ("f (3)", "3f"));
}

fn with_digits(keys: &mut Keys, digits: usize) -> String {
    keys.act(Action::Change(Settings {
        digits,
        ..Settings::default()
    }));
    let Shown::Final(answer) = keys.0.shown() else {
        panic!("{:?}", keys.0.shown())
    };
    answer.text().unwrap().clone()
}

#[test]
fn other_digits_never_change_the_value() {
    let mut keys = repl("a=5\na=a+1\n");
    keys.act(Action::Mode(Mode::Standard));
    keys.act(Action::Forget(1));
    assert_eq!(with_digits(&mut keys, 8), "6");

    let keys = repl("a=5\nf(x)=a×x\na=f(2)\n");
    let mut keys = Keys(Session::from_text(&keys.0.to_text()));
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(with_digits(&mut keys, 8), "10");

    let mut keys = repl("a=5\nf(x)=a×x\nf(3)\na=7\n");
    keys.act(Action::Forget(3));
    for mode in [Mode::Standard, Mode::Repl, Mode::Standard] {
        keys.act(Action::Mode(mode));
    }
    assert_eq!(with_digits(&mut keys, 8), "15");
}

#[test]
fn many_uses_of_a_long_formula_are_quick() {
    let mut keys = repl("g(x)=x\n");
    let long = vec!["g(x)"; 3_000].join("+");
    keys.write(&format!("f(x)={long}")).act(Action::Equals);
    let started = Instant::now();
    keys.write(&vec!["f(1)"; 10_000].join("+"));
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_formula_is_not_stored() {
    let store = |keys: &mut Keys| {
        keys.act(Action::Memory(MemoryKey::Store));
        for key in [MemoryKey::Add(0), MemoryKey::Subtract(0)] {
            keys.act(Action::Memory(key));
            assert!(keys.0.memory_job().is_none());
        }
        keys.0.memory().len()
    };
    let mut keys = repl("4\nf(x)=x+1\n");
    assert_eq!(store(&mut keys), 0);
    // The other modes show the formula.
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(store(&mut keys), 0);
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(store(&mut keys), 0);
    // Also when its line is deleted, or not finished.
    keys.act(Action::Forget(1));
    assert_eq!(store(&mut keys), 0);
    keys.type_in("+1\n");
    assert_eq!(keys.last(), "ans+1 → 5");
    for remove in [Action::Forget(2), Action::ClearHistory] {
        // Also while an older line is looked at.
        keys.type_in("h(x)=x\n").act(Action::Step(Step::Older));
        keys.act(remove).act(Action::Step(Step::Newer));
        assert_eq!(keys.line(), "");
        assert_eq!(store(&mut keys), 0);
    }
    keys.type_in("h(x)=x\n").act(Action::ClearHistory);
    assert_eq!(store(&mut keys), 0);
    keys.write("g(x)=x+2");
    assert_eq!(store(&mut keys), 0);

    // Values still are.
    keys.write("a=5").act(Action::Equals);
    keys.act(Action::Memory(MemoryKey::Store));
    assert_eq!(keys.0.memory().len(), 1);
}

#[test]
fn a_function_can_be_defined_in_the_converter() {
    let mut keys = repl("");
    keys.act(Action::Mode(Mode::Converter));
    keys.write("f(x)=x+1").act(Action::Equals);
    assert!(
        matches!(keys.0.shown(), Shown::Final(_)),
        "{:?}",
        keys.0.shown()
    );
    assert!(keys.0.converted().is_none());
    assert_eq!(keys.names(), ["f(x) = x+1"]);
    // Other units change nothing about it.
    keys.act(Action::Swap);
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    keys.write("f(1)").act(Action::Equals);
    assert!(keys.0.converted().is_some());

    // Also when the mode changes before it is finished, or after.
    let mut keys = repl("");
    keys.0.act(Action::Edit(Insert("g(x)=x+1".into())));
    let first = keys.0.act(Action::Equals);
    let job = keys.0.act(Action::Mode(Mode::Converter)).or(first).unwrap();
    keys.0.finish(calculate(&job));
    assert_eq!(keys.names(), ["g(x) = x+1"]);
    let mut keys = repl("g(x)=x+1\n");
    keys.act(Action::Mode(Mode::Converter));
    assert!(
        matches!(keys.0.shown(), Shown::Final(_)),
        "{:?}",
        keys.0.shown()
    );
}

#[test]
fn the_name_that_was_typed_comes_first() {
    for name in ["rate", "RATE", "Rate"] {
        let mut keys = repl("rate=1\nRate=2\nRATE=3\n");
        keys.type_in(name);
        let edit = keys.0.suggestions()[0].edit();
        keys.act(Action::Edit(edit));
        assert_eq!(keys.line(), name);
    }
}

#[test]
fn ans_survives_a_restart_without_its_line() {
    let restarted = |keys: &Keys| {
        let text = keys.0.to_text();
        let (session, is_whole) = Session::read(&text);
        assert!(is_whole);
        assert_eq!(session.to_text(), text);
        Keys(session)
    };
    for history_limit in [0, 1] {
        let mut keys = repl("");
        keys.act(Action::Change(Settings {
            history_limit,
            ..Settings::default()
        }));
        keys.type_in("1÷3\nf(x)=x\n");
        let mut keys = restarted(&keys);
        keys.write("ans×3").act(Action::Equals);
        assert_eq!(keys.last(), "ans×3 → 1");

        // Programmer mode has its own.
        keys.act(Action::Mode(Mode::Programmer));
        keys.write("7").act(Action::Equals);
        keys.act(Action::Mode(Mode::Repl));
        keys.type_in("5\n");
        let mut keys = restarted(&keys);
        keys.act(Action::Mode(Mode::Programmer));
        keys.write("ans+1").act(Action::Equals);
        assert_eq!(keys.0.words().answer().unwrap().word.exact(), 8.into());
    }

    // There is none yet, and that is no damage.
    let mut keys = restarted(&repl("f(x)=x\n"));
    keys.write("ans").act(Action::Equals);
    assert!(matches!(keys.0.shown(), Shown::Mistake(_)));
}

#[test]
fn a_damaged_ans_is_the_one_of_the_history() {
    let text = repl("4\n").0.to_text();
    for (old, new) in [
        (",ans:Some((exact:\"4\"", ",ans:Some((exact:\"4+\""),
        (",ans:Some(", ",ans:Sum("),
    ] {
        let damaged = text.replacen(old, new, 1);
        assert_ne!(damaged, text);
        let (session, is_whole) = Session::read(&damaged);
        assert!(!is_whole);
        let mut keys = Keys(session);
        keys.write("ans+1").act(Action::Equals);
        assert_eq!(keys.last(), "ans+1 → 5");
    }
}

#[test]
fn names_with_signs_and_digits_behave_like_words() {
    // `a_5` would be another name.
    let mut keys = repl("a_=2\na_5=7\n5");
    for to in ["(", "b", "5"] {
        keys.write(to);
        keys.act(Action::Edit(Select {
            anchor: 0,
            cursor: 0,
        }));
        keys.act(Action::UseName("a_".into()));
        assert_eq!(keys.line(), format!("a_×{to}"));
    }
    keys.act(Action::Equals);
    assert_eq!(keys.last(), "a_×5 → 10");

    for name in ["f_1", "g2"] {
        let mut keys = repl(&format!("{name}(x)=x+1\n"));
        keys.write("2+5");
        keys.act(Action::Edit(Select {
            anchor: 2,
            cursor: 3,
        }));
        keys.type_in(name);
        let edit = keys.0.suggestions()[0].edit();
        keys.act(Action::Edit(edit));
        assert_eq!(keys.line(), format!("2+{name}(5)"));
    }
}
