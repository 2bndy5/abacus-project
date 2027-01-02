//! What keys do, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::{self, *};
use abacus::session::{
    Action, DecimalText, Fetching, Job, Line, MemoryKey, Mode, Outcome, Session, Settings, Shown,
    Source,
    Step::{self, Newer, Older},
    Suggestion, Theme, TiPage, Work, Worker, calculate,
};
use abacus_cas::AngleUnit;
use std::ops::Range;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

/// Reads a line where `|` is the cursor, or `[` and `]` surround a selection.
fn line(marked: &str) -> Line {
    let mut line = Line::default();
    line.edit(&Insert(marked.replace(['|', '[', ']'], "")));
    let (anchor, cursor) = match marked.find('|') {
        Some(at) => (at, at),
        None => (marked.find('[').unwrap(), marked.find(']').unwrap() - 1),
    };
    line.edit(&Select { anchor, cursor });
    line
}

fn after_edit(before: &str, edit: &Edit) -> String {
    let mut line = line(before);
    line.edit(edit);
    let (anchor, cursor) = line.selection();
    assert_eq!(anchor, cursor, "{before}");
    let (left, right) = line.text().split_at(cursor);
    format!("{left}|{right}")
}

fn insert(text: &str) -> Edit {
    Insert(text.into())
}

#[test]
fn keys_edit_the_line() {
    for (before, edit, after) in [
        ("2+|3", insert("5"), "2+5|3"),
        ("2+[34]", insert("5"), "2+5|"),
        ("2|", insert("+3\r\n+4\t"), "2+3  +4 |"),
        ("2+|", Call("sin"), "2+sin(|"),
        ("[2+3]", Call("sin"), "sin(2+3)|"),
        ("√π|", Backspace, "√|"),
        ("[√π]", Backspace, "|"),
        ("|√π", Backspace, "|√π"),
        ("|√π", Delete, "|π"),
        ("√π|", Delete, "√π|"),
        ("12+34|", Clear, "|"),
    ] {
        assert_eq!(after_edit(before, &edit), after, "{before} {edit:?}");
    }
}

#[test]
fn a_closing_bracket_needs_an_open_one_before_it() {
    for (before, after) in [
        ("|", "|"),
        ("2|", "2|"),
        ("(2+3)|", "(2+3)|"),
        ("2)(3|", "2)(3)|"),
        ("|(2", "|(2"),
        ("(2|", "(2)|"),
        ("sin((2)|", "sin((2))|"),
        ("([2+3]", "()|"),
        // It would leave the one after it without a partner.
        ("9×sin(6|)-36", "9×sin(6|)-36"),
        ("(2+3|×4)", "(2+3|×4)"),
        ("(1|+(2)", "(1)|+(2)"),
        ("((1|)", "((1)|)"),
        ("(1|))+(2", "(1|))+(2"),
        // The selected one goes away.
        ("(2[+3)]", "(2)|"),
    ] {
        assert_eq!(after_edit(before, &Close), after, "{before}");
    }
    // Nothing happens to what is selected either.
    let mut selected = line("[2+3]");
    selected.edit(&Close);
    assert_eq!((selected.text(), selected.selection()), ("2+3", (0, 3)));
    // Pasted text stays as it is, and `=` tells what is wrong with it.
    assert_eq!(after_edit("|", &insert("2)")), "2)|");
    assert_eq!(after_edit("|", &insert(")")), ")|");
}

#[test]
fn a_bracket_that_is_closed_later_is_not_open() {
    for (before, count) in [
        ("9×sin(6|)-36", 0),
        ("sin(|", 1),
        ("((1|)", 1),
        ("((1|", 2),
        ("(1|+(2", 1),
        ("(1|)+(2", 0),
        ("(1|))", 0),
        ("|(1", 0),
    ] {
        assert_eq!(line(before).open_brackets(), count, "{before}");
    }
}

#[test]
fn a_closing_bracket_leaves_a_finished_line_alone() {
    for mode in [Mode::Standard, Mode::Programmer] {
        let mut keys = Keys::default();
        keys.act(Action::Mode(mode));
        keys.type_in("(1+2");
        assert_eq!(keys.0.open_brackets(), 1);
        keys.act(Action::Equals);
        assert_eq!(keys.0.open_brackets(), 0, "the next key starts a line");
        let answer = keys.0.copy();
        keys.type_in(")");
        assert_eq!(keys.0.line().text(), "(1+2", "{mode:?}");
        assert_eq!(keys.0.copy(), answer, "{mode:?}");
        keys.type_in("+1");
        assert_eq!(keys.0.line().text(), "ans+1", "{mode:?}");
    }
}

#[test]
fn powers_act_on_the_item_before_the_cursor() {
    for (before, edit, after) in [
        ("2+3|", Square, "2+3^2|"),
        ("(2+3)|", Reciprocal, "(2+3)^(-1)|"),
        ("sin(3)|", Cube, "sin(3)^3|"),
        ("2^3|", Square, "(2^3)^2|"),
        ("5+2^(3)^4|", Square, "5+(2^(3)^4)^2|"),
        ("2^-3|", Square, "(2^-3)^2|"),
        ("√(9)|", Square, "√(9)^2|"),
        ("5!|", Square, "5!^2|"),
        ("2π|", Square, "2π^2|"),
        ("1.5e-3|", Square, "1.5e-3^2|"),
        ("12|34+1", Square, "1234^2|+1"),
        ("3 |", Square, "3^2 |"),
        // A negative number counts as one item, as in Windows.
        ("-3|", Square, "(-3)^2|"),
        ("sin(-3|)", Square, "sin((-3)^2|)"),
        ("2-3|", Square, "2-3^2|"),
        ("|", Square, "|"),
        ("2+|", Reciprocal, "2+|"),
        ("2)|", Square, "2)|"),
        ("[2+3]", Square, "(2+3)^2|"),
    ] {
        assert_eq!(after_edit(before, &edit), after, "{before} {edit:?}");
    }
}

#[test]
fn negate_changes_the_sign_and_back() {
    for (before, after) in [
        ("2+3|", "2+(-3)|"),
        ("2+(-3)|", "2+3|"),
        ("2+(−3)|", "2+3|"),
        ("3|", "-3|"),
        ("-3|", "3|"),
        ("−3|", "3|"),
        ("sin(3|)", "sin(-3|)"),
        ("mod(7,3|)", "mod(7,-3|)"),
        ("2×sin(3)|", "2×(-sin(3))|"),
        ("2×(-sin(3))|", "2×sin(3)|"),
        ("2^3|", "2^(-3)|"),
        ("2^-3|", "2^3|"),
        ("(-3+2)|", "-(-3+2)|"),
        ("5-(-3+2)|", "5-(-(-3+2))|"),
        ("2-3|", "2-(-3)|"),
        ("|", "-|"),
        ("2×|", "2×-|"),
        ("2×-|", "2×|"),
        ("2-|", "2--|"),
        ("2--|", "2-|"),
    ] {
        assert_eq!(after_edit(before, &Negate), after, "{before}");
    }
}

#[test]
fn clear_entry_removes_one_item() {
    for (before, after) in [
        ("12+34|", "12+|"),
        ("12+3|4", "12+|"),
        ("12+|", "12+|"),
        ("12+sin(3)|", "12+|"),
        ("12+x_1|", "12+|"),
        ("1[2+3]4", "1|4"),
        ("|", "|"),
    ] {
        assert_eq!(after_edit(before, &ClearEntry), after, "{before}");
    }
}

#[test]
fn functions_of_two_values_take_the_item_before_the_cursor() {
    for (before, edit, after) in [
        ("7|", CallWith("mod"), "mod(7,|"),
        ("e(8)|", CallWith("log"), "e×log((8),|"),
        ("e[(8)]", CallWith("log"), "e×log((8),|"),
        ("1+(2+3)|", CallWith("log"), "1+log((2+3),|"),
        ("2+|", CallWith("root"), "2+root(|"),
        ("[2+3]", CallWith("gcd"), "gcd(2+3,|"),
        ("2|", Exponent, "2e|"),
        ("2.5|", Exponent, "2.5e|"),
        ("x|", Name("e".into()), "x×e|"),
        ("2|", Name("e".into()), "2×e|"),
        ("2+|", Name("m1".into()), "2+m1|"),
        ("[2]", Name("e".into()), "e|"),
        ("e|", Call("sin"), "sin(e)|"),
        ("x|", CallWith("mod"), "mod(x,|"),
        ("2|", Call("sin"), "sin(2)|"),
        ("2e3|", Exponent, "2e3|"),
        ("x|", Exponent, "x|"),
        ("|", Exponent, "|"),
    ] {
        assert_eq!(after_edit(before, &edit), after, "{before} {edit:?}");
    }
}

#[test]
fn roots_go_around_the_item_before_the_cursor() {
    for (before, after) in [
        ("9|", "√(9)|"),
        ("x|", "√(x)|"),
        ("2+9|", "2+√(9)|"),
        ("2+1|6×3", "2+√(16)|×3"),
        ("2+(3+4)|", "2+√(3+4)|"),
        ("(1+2)(3+4)|", "(1+2)√(3+4)|"),
        ("(3+4)!|", "√((3+4)!)|"),
        ("(3)^(4)|", "√((3)^(4))|"),
        ("2×sin(3)|", "2×√(sin(3))|"),
        ("√(9)|", "√(√(9))|"),
        ("2^3|", "√(2^3)|"),
        ("2-9|", "2-√(9)|"),
        // As in the other keys, a negative number counts as one item.
        ("-9|", "√(-9)|"),
        ("[2+3]×4", "√(2+3)|×4"),
        // Without such an item, its number is typed after it.
        ("|", "√(|"),
        ("2+|", "2+√(|"),
        ("sin(|", "sin(√(|"),
        ("√(|", "√(√(|"),
    ] {
        assert_eq!(after_edit(before, &Call("√")), after, "{before}");
    }
    assert_eq!(after_edit("2+8|", &Call("cbrt")), "2+cbrt(8)|");
}

#[test]
fn functions_go_around_the_item_before_the_cursor() {
    for (before, after) in [
        ("2+30|", "2+sin(30)|"),
        ("(1+2)|", "sin(1+2)|"),
        ("(1+2)!|", "sin((1+2)!)|"),
        ("2π|", "2sin(π)|"),
        ("e|", "sin(e)|"),
        ("θ|", "sin(θ)|"),
        ("y = x^2|", "y = sin(x^2)|"),
        ("-30|", "sin(-30)|"),
        ("5-30|", "5-sin(30)|"),
        ("1|2+3", "sin(12)|+3"),
        ("ln(2)|", "sin(ln(2))|"),
        ("[2+3]×4", "sin(2+3)|×4"),
        // Without such an item, its number is typed after it.
        ("|", "sin(|"),
        ("2×|", "2×sin(|"),
        ("(|", "(sin(|"),
        ("2(3)|", "2sin(3)|"),
        // The names would join.
        ("e(1+2)|", "e×sin(1+2)|"),
        ("2pi(1+2)|", "2pi×sin(1+2)|"),
        ("e√(9)|", "e×sin(√(9))|"),
        ("e[(1+2)]", "e×sin((1+2))|"),
        // This is a function's name, not a value.
        ("ln|(30)", "ln×sin(|(30)"),
        ("ln| (30)", "ln×sin(| (30)"),
    ] {
        assert_eq!(after_edit(before, &Call("sin")), after, "{before}");
    }
    assert_eq!(after_edit("ln|(30)", &Call("√")), "ln√(|(30)");
}

/// A session that calculates each job at once.
#[derive(Default)]
struct Keys(Session);

impl Keys {
    fn act(&mut self, action: Action) {
        if let Some(job) = self.0.act(action) {
            self.0.finish(calculate(&job));
        }
        while let Some(mut job) = self.0.memory_job() {
            self.0.finish_memory(job.work().unwrap());
        }
    }

    /// Types characters. `=` is the equals key.
    fn type_in(&mut self, keys: &str) -> &mut Self {
        for key in keys.chars() {
            self.act(match key {
                '=' => Action::Equals,
                ')' => Action::Edit(Close),
                key => Action::Edit(Insert(key.into())),
            });
        }
        self
    }

    fn line(&self) -> &str {
        self.0.line().text()
    }

    /// Both forms of the answer, final or not.
    fn forms(&self) -> (String, String) {
        let (Shown::Final(answer) | Shown::Preview(answer)) = self.0.shown() else {
            panic!("{:?}: {:?}", self.line(), self.0.shown());
        };
        let decimal = answer.decimal.as_ref().map(DecimalText::marked);
        (
            answer.exact.clone().unwrap_or_default(),
            decimal.unwrap_or_default(),
        )
    }

    fn mistake(&self) -> (&str, Option<Range<usize>>) {
        let Shown::Mistake(mistake) = self.0.shown() else {
            panic!("{:?}: {:?}", self.line(), self.0.shown());
        };
        (&mistake.message, mistake.span.clone())
    }
}

fn keys(keys: &str) -> Keys {
    let mut session = Keys::default();
    session.type_in(keys);
    session
}

#[test]
fn answers() {
    for (typed, exact, decimal) in [
        ("√(8)÷6=", "sqrt(2)/3", "0.4714045207910317…"),
        ("0.1+0.2=", "3/10", "0.3"),
        ("sin(30=", "1/2", "0.5"),
        ("sin(1)=", "sin(1)", "0.01745240643728351…"),
        ("1÷3=", "1/3", "0.3333333333333333…"),
        ("x+x=", "2x", ""),
        ("2+3=×4=", "20", "20"),
        ("1÷3=×3=", "1", "1"),
        ("2+3=^2=", "25", "25"),
        ("2+3=-1=", "4", "4"),
        (
            "1÷3^50=",
            "1/717897987691852588770249",
            "1.392955569098538…e-24",
        ),
        ("10^20=", "100000000000000000000", "1e20"),
        ("√(8)÷6", "sqrt(2)/3", "0.4714045207910317…"),
    ] {
        let forms = keys(typed).forms();
        assert_eq!(forms, (exact.into(), decimal.into()), "{typed}");
    }
}

#[test]
fn the_decimal_comes_first_when_decimals_were_typed() {
    let first = |typed: &str| {
        let session = keys(typed);
        let Shown::Final(answer) = session.0.shown() else {
            panic!()
        };
        answer.decimal_first
    };
    assert!(first("0.1+0.2="));
    assert!(first("200+10%="));
    assert!(!first("1÷3="));
    // It stays that way for the rest of the calculation.
    assert!(first("0.1+0.2=×2="));
    assert!(!first("0.1+0.2=1÷3="));
}

#[test]
fn long_exact_forms_give_way_to_the_decimal() {
    let session = keys("200!=");
    assert_eq!(
        session.forms(),
        (String::new(), "7.886578673647905…e374".into())
    );
    // Without a decimal there is nothing else to show.
    let long: String = (1..60).map(|n| format!("x^{n}+")).collect();
    let session = keys(&format!("{long}1="));
    assert!(session.forms().0.len() > 200);
}

#[test]
fn a_number_after_an_answer_starts_a_new_line() {
    for (typed, line) in [
        ("2+3=7", "7"),
        ("2+3=.", "."),
        ("2+3=x", "x"),
        ("2+3=(", "("),
        ("2+3=+", "ans+"),
        ("2+3=−", "ans−"),
        ("2+3=×", "ans×"),
        ("2+3=÷", "ans÷"),
        ("2+3=%", "ans%"),
        ("2+3=!", "ans!"),
    ] {
        assert_eq!(keys(typed).line(), line, "{typed}");
    }
    for (edit, line) in [
        (Square, "ans^2"),
        (Reciprocal, "ans^(-1)"),
        (Call("√"), "√(ans)"),
        (Negate, "-ans"),
        (CallWith("mod"), "mod(ans,"),
        (Call("sin"), "sin(ans)"),
        (Clear, ""),
        (ClearEntry, ""),
        // These repair the line instead.
        (Backspace, "2+"),
        (
            Select {
                anchor: 1,
                cursor: 1,
            },
            "2+3",
        ),
    ] {
        let mut session = keys("2+3=");
        session.act(Action::Edit(edit.clone()));
        assert_eq!(session.line(), line, "{edit:?}");
    }
    let mut session = keys("2+3=");
    session.act(Action::Edit(Select {
        anchor: 1,
        cursor: 1,
    }));
    session.type_in("0");
    assert_eq!(session.line(), "20+3");
}

#[test]
fn ans_keeps_its_meaning_while_a_line_is_repaired() {
    // 5, then 10. Repairing the second line still starts from 5.
    let mut session = keys("5=×2=");
    session.act(Action::Edit(Backspace));
    session.type_in("3");
    assert_eq!((session.line(), session.forms().0), ("ans×3", "15".into()));
    session.type_in("=+1=");
    assert_eq!(session.forms().0, "16");
}

#[test]
fn ans_needs_an_answer() {
    let session = keys("1+ans=");
    let expected = ("There is no earlier answer yet", Some(2..5));
    assert_eq!(session.mistake(), expected);
    assert_eq!(keys("0=÷ans=").mistake().0, "Cannot divide by zero");
}

#[test]
fn unfinished_lines_are_only_mistakes_after_equals() {
    for (typed, message, span) in [
        ("2+", "Something is missing at the end", 2..2),
        ("sin(", "sin takes 1 value", 0..4),
        ("2)", "This bracket has no partner", 1..2),
        ("5 mod 3", "Write mod with brackets: mod(…)", 2..5),
        (
            "f(2)",
            "There is no function f. To multiply, write f×(…)",
            0..1,
        ),
        ("log(1,2,3)", "log takes 1 or 2 values, not 3", 0..10),
        ("1÷0", "Cannot divide by zero", 3..4),
        ("√(-1)", "A negative number has no real root here", 0..7),
        ("ln(0)", "A logarithm needs a number above 0", 0..5),
        ("tan(90)", "tan has no value at this angle", 0..7),
        ("asin(2)", "asin needs a number from −1 to 1", 0..7),
        ("acos(60)", "acos needs a number from −1 to 1", 0..8),
        ("acosh(0)", "acosh needs a number of 1 or more", 0..8),
        ("atanh(1)", "atanh needs a number between −1 and 1", 0..8),
        ("(-3)!", "! needs a whole number that is not negative", 0..5),
        ("2é", "This character has no meaning here", 1..3),
        ("9^9^9^9", "The result is too large", 2..7),
    ] {
        let mut session = Keys::default();
        // Pasted, since a closing bracket without a partner cannot be typed.
        session.act(Action::Edit(insert(typed)));
        assert_eq!(session.0.shown(), &Shown::Nothing, "{typed}");
        session.type_in("=");
        assert_eq!(session.mistake(), (message, Some(span)), "{typed}");
        assert_eq!(session.line(), typed);
        // Then it can be repaired.
        session.act(Action::Edit(Backspace));
        assert!(!matches!(session.0.shown(), Shown::Mistake(_)));
    }
    assert_eq!(keys("=").0.shown(), &Shown::Nothing);
}

#[test]
fn only_the_decimal_shows_that_some_lines_have_no_value() {
    for (typed, message) in [
        ("asin(π)", "asin needs a number from −1 to 1"),
        ("acosh(1÷π)", "acosh needs a number of 1 or more"),
        ("atanh(π)", "atanh needs a number between −1 and 1"),
        ("(-2)^π", "A negative number has no real power here"),
    ] {
        let mut session = Keys::default();
        session.act(Action::Edit(insert(typed)));
        session.type_in("=");
        // Nothing tells where it is.
        assert_eq!(session.mistake(), (message, None), "{typed}");
    }
}

#[test]
fn equals_moves_the_cursor_to_the_mistake() {
    for (typed, marked) in [
        ("1÷0+5", "1÷0|+5"),
        ("2é+3", "2é|+3"),
        ("π+f(2)", "π+f|(2)"),
        ("2+", "2+|"),
        ("sin(", "sin(|"),
    ] {
        let mut keys = Keys::default();
        keys.act(Action::Edit(insert(typed)));
        keys.act(Action::Edit(Select {
            anchor: 0,
            cursor: 0,
        }));
        keys.type_in("=");
        let (_, span) = keys.mistake();
        let cursor = marked.find('|').unwrap();
        assert_eq!(span.unwrap().end, cursor, "{typed}");
        assert_eq!(keys.0.line().selection(), (cursor, cursor), "{typed}");
        assert_eq!(keys.line(), typed);
    }
}

#[test]
fn an_answer_leaves_the_cursor_alone() {
    let mut keys = keys("1+2");
    keys.act(Action::Edit(Select {
        anchor: 1,
        cursor: 1,
    }));
    keys.type_in("=");
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    assert_eq!(keys.0.line().selection(), (1, 1));
}

#[test]
fn a_late_mistake_leaves_the_cursor_alone() {
    let mut session = Session::default();
    session.act(Action::Edit(insert("1÷0+5")));
    let late = session.act(Action::Equals).unwrap();
    session.act(Action::Edit(insert("6")));
    session.finish(calculate(&late));
    let end = session.line().text().len();
    assert_eq!(session.line().selection(), (end, end));
}

#[test]
fn a_late_mistake_leaves_a_moved_cursor_alone() {
    let mut session = Session::default();
    session.act(Action::Edit(insert("1÷0+5")));
    let late = session.act(Action::Equals).unwrap();
    let moved = Select {
        anchor: 1,
        cursor: 1,
    };
    session.act(Action::Edit(moved));
    session.finish(calculate(&late));
    assert!(matches!(session.shown(), Shown::Mistake(_)));
    assert_eq!(session.line().selection(), (1, 1));
}

#[test]
fn late_answers_are_ignored() {
    let mut session = Session::default();
    let mut act = |action| session.act(action);
    let first = act(Action::Edit(insert("2"))).unwrap();
    let second = act(Action::Edit(insert("+3"))).unwrap();
    let last = act(Action::Equals).unwrap();
    let edited = act(Action::Edit(insert("4"))).unwrap();
    session.finish(calculate(&edited));
    let before = session.shown().clone();
    assert!(matches!(&before, Shown::Preview(answer) if answer.exact.as_deref() == Some("36")));
    for job in [first, second, last] {
        session.finish(calculate(&job));
        assert_eq!(session.shown(), &before);
    }
}

#[test]
fn a_calculation_shows_that_it_is_running() {
    let mut session = Session::default();
    session.act(Action::Edit(insert("2+3")));
    assert!(!session.is_working());
    let job = session.act(Action::Equals).unwrap();
    assert!(session.is_working() && job.is_final);
    assert!(
        session.act(Action::Equals).is_none(),
        "it is already running"
    );
    session.finish(calculate(&job));
    assert!(!session.is_working());
    assert!(session.act(Action::Equals).is_none(), "it is done");
}

#[test]
fn units_and_digits_can_change() {
    let mut session = Keys::default();
    session.act(Action::Angle(AngleUnit::Gradians));
    session.type_in("sin(100=");
    assert_eq!(session.forms().0, "1");
    // An answer keeps the unit it was made with, and the line after it gets the new one.
    session.act(Action::Angle(AngleUnit::Degrees));
    assert_eq!(session.forms().0, "1");
    session.type_in("sin(90)");
    assert_eq!(session.forms().0, "1");
    session.act(Action::Angle(AngleUnit::Radians));
    assert_eq!(session.forms().0, "sin(90)");

    let mut session = keys("1÷3=");
    let mut digits = |digits| {
        let settings = Settings {
            digits,
            ..session.0.settings().clone()
        };
        session.act(Action::Change(settings));
        session.forms().1
    };
    assert_eq!(digits(6), "0.333333…");
    assert_eq!(digits(1000).chars().count(), 2 + 50 + 1);
    session.type_in("×3=");
    assert_eq!(session.forms().0, "1");
}

#[test]
fn copying_gives_text_that_can_be_pasted() {
    for (typed, copied) in [
        ("√(8)÷6=", "sqrt(2)/3"),
        ("0.1+√(2)=", "1.514213562373095"),
        ("50!÷48!×1000=", "2450000"),
        ("200!=", "7.886578673647905e374"),
        ("2+=", ""),
    ] {
        let session = keys(typed);
        assert_eq!(session.0.copy().unwrap_or_default(), copied, "{typed}");
    }
}

#[test]
fn the_worker_answers_and_skips_old_jobs() {
    let (wake, woken) = channel();
    let worker = Worker::new(move || {
        let _ = wake.send(());
    });
    let mut session = Session::default();
    for digit in "1234567".chars() {
        let job = session.act(Action::Edit(insert(&digit.to_string())));
        worker.send(job.unwrap());
    }
    let limit = std::time::Duration::from_secs(10);
    while session.shown() == &Shown::Nothing {
        woken.recv_timeout(limit).unwrap();
        while let Some(outcome) = worker.receive() {
            session.finish(outcome);
        }
    }
    assert!(matches!(session.shown(), Shown::Preview(a) if a.exact.as_deref() == Some("1234567")));
}

#[test]
fn digits_do_not_join_names_that_have_a_value() {
    let mut session = keys("5=+1");
    assert_eq!(session.line(), "ans+1");
    session.type_in("+ans2");
    assert_eq!(session.line(), "ans+1+ans×2");
    assert_eq!(keys("e2").line(), "e×2");
    // This is a variable.
    assert_eq!(keys("x2").line(), "x2");
}

fn history(session: &Keys) -> Vec<&str> {
    let entries = session.0.history().iter();
    entries.map(|entry| entry.line()).collect()
}

#[test]
fn finished_lines_go_into_the_history() {
    let mut session = keys("2+3=×2=1÷0=");
    assert_eq!(history(&session), ["2+3", "ans×2"]);
    // The same again adds nothing.
    session.act(Action::Recall(1));
    session.type_in("==");
    assert_eq!(history(&session), ["2+3", "ans×2"]);
    session.act(Action::Forget(0));
    assert_eq!(history(&session), ["ans×2"]);
    session.act(Action::Forget(7));
    session.act(Action::Recall(7));
    session.act(Action::ClearHistory);
    assert!(history(&session).is_empty());
}

#[test]
fn a_recalled_line_gives_its_answer_again() {
    let mut session = keys("5=+sin(30)=");
    assert_eq!(session.forms().0, "11/2");
    session.type_in("7=");
    session.act(Action::Angle(AngleUnit::Radians));
    session.act(Action::Recall(1));
    assert_eq!(session.line(), "ans+sin(30)");
    assert_eq!(session.0.angle(), AngleUnit::Degrees);
    assert_eq!(session.forms().0, "11/2");
    // It is there to be edited.
    session.type_in("+1=");
    assert_eq!(session.line(), "ans+sin(30)+1");
    assert_eq!(session.forms().0, "13/2");
}

#[test]
fn the_oldest_entries_go_first() {
    let mut session = Keys::default();
    let settings = Settings {
        history_limit: 3,
        ..Settings::default()
    };
    session.act(Action::Change(settings.clone()));
    session.type_in("1=2=3=4=5=");
    assert_eq!(history(&session), ["3", "4", "5"]);
    session.act(Action::Change(Settings {
        history_limit: 1,
        ..settings
    }));
    assert_eq!(history(&session), ["5"]);
}

fn memory(session: &Keys) -> Vec<String> {
    let values = session.0.memory().iter();
    values.map(|answer| answer.expr.to_string()).collect()
}

#[test]
fn memory_keeps_exact_values() {
    let mut session = keys("1÷3=");
    let mut key = |key| {
        session.act(Action::Memory(key));
        memory(&session)
    };
    assert_eq!(key(MemoryKey::Store), ["1/3"]);
    assert_eq!(key(MemoryKey::Add(0)), ["2/3"]);
    assert_eq!(key(MemoryKey::Subtract(0)), ["1/3"]);
    session.act(Action::Edit(Clear));
    session.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(session.line(), "m1");
    session.type_in("×3=");
    assert_eq!(session.line(), "m1×3");
    assert_eq!(session.forms().0, "1");

    // The newest value is first. A line keeps the value it was given.
    session.act(Action::Memory(MemoryKey::Store));
    assert_eq!(memory(&session), ["1", "1/3"]);
    session.type_in("2+");
    session.act(Action::Memory(MemoryKey::Recall(0)));
    session.act(Action::Memory(MemoryKey::Recall(1)));
    assert_eq!(session.line(), "2+m2×m1");
    assert_eq!(session.forms().0, "7/3");
    session.act(Action::Memory(MemoryKey::Forget(0)));
    assert_eq!(memory(&session), ["1/3"]);
    session.act(Action::Memory(MemoryKey::Clear));
    assert!(memory(&session).is_empty());
    session.type_in("=");
    assert_eq!(session.forms().0, "7/3");
}

/// The names of the stored values, newest first.
fn memory_names(session: &Session) -> Vec<String> {
    (0..)
        .map_while(|index| session.memory_name(index))
        .collect()
}

/// Stores the answers of some lines, one after the other.
fn stored(lines: &[&str]) -> Keys {
    let mut keys = Keys::default();
    for line in lines {
        keys.type_in(line);
        keys.act(Action::Memory(MemoryKey::Store));
        keys.act(Action::Edit(Clear));
    }
    keys
}

#[test]
fn stored_values_keep_their_names() {
    let mut keys = stored(&["10", "20", "30"]);
    assert_eq!(memory_names(&keys.0), ["m3", "m2", "m1"]);
    keys.act(Action::Memory(MemoryKey::Recall(2)));
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "m1+m3");
    assert_eq!(keys.forms().0, "40");
    // Neither adding to one nor removing another changes them.
    keys.act(Action::Memory(MemoryKey::Add(1)));
    keys.act(Action::Memory(MemoryKey::Forget(2)));
    assert_eq!(memory(&keys), ["30", "60"]);
    assert_eq!(memory_names(&keys.0), ["m3", "m2"]);
    // A new one never gets a name that is still in the list.
    keys.act(Action::Memory(MemoryKey::Forget(1)));
    keys.act(Action::Memory(MemoryKey::Store));
    assert_eq!(memory_names(&keys.0), ["m4", "m3"]);
    keys.act(Action::Memory(MemoryKey::Clear));
    keys.act(Action::Memory(MemoryKey::Store));
    assert_eq!(memory_names(&keys.0), ["m1"]);
}

#[test]
fn a_line_keeps_the_value_of_a_name() {
    let mut keys = stored(&["5", "7"]);
    keys.act(Action::Memory(MemoryKey::Recall(1)));
    keys.act(Action::Memory(MemoryKey::Add(1)));
    assert_eq!(memory(&keys), ["7", "10"]);
    // `m1` is 5 in this line. `m2` would be wrong too, since that is 7.
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(1)));
    assert_eq!(keys.line(), "m1+m3");
    assert_eq!(keys.forms().0, "15");
    // The same one again needs no other name.
    keys.type_in("+");
    keys.act(Action::Memory(MemoryKey::Recall(1)));
    assert_eq!(keys.line(), "m1+m3+m3");

    // Once the line no longer has it, the name is free.
    let mut keys = stored(&["5"]);
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    keys.act(Action::Memory(MemoryKey::Add(0)));
    keys.type_in("+");
    for _ in 0.."m1+".len() {
        keys.act(Action::Edit(Backspace));
    }
    assert_eq!(keys.line(), "");
    keys.act(Action::Memory(MemoryKey::Recall(0)));
    assert_eq!(keys.line(), "m1");
    assert_eq!(keys.forms().0, "10");
}

#[test]
fn names_of_stored_values_are_saved() {
    let mut keys = stored(&["10", "20", "30"]);
    keys.act(Action::Memory(MemoryKey::Forget(1)));
    keys.act(Action::Mode(Mode::Programmer));
    for digit in ["4", "5", "6"] {
        keys.type_in(digit);
        keys.act(Action::Memory(MemoryKey::Store));
        keys.act(Action::Edit(Clear));
    }
    keys.act(Action::Memory(MemoryKey::Forget(0)));
    keys.act(Action::Memory(MemoryKey::Forget(1)));
    let names = |session: &Session| {
        let words = session.words();
        let of_words = (0..).map_while(|index| words.memory_name(index));
        (memory_names(session), of_words.collect::<Vec<_>>())
    };
    let text = keys.0.to_text();
    let (back, is_whole) = Session::read(&text);
    assert!(is_whole);
    let expected = (vec!["m3".into(), "m1".into()], vec!["m2".into()]);
    assert_eq!(names(&back), expected);

    // Older files have no numbers, and damaged ones may have some that cannot be. All get new ones.
    for wrong in ["[]", "[3]", "[1,3]", "[3,3]", "[1,0]", "[4294967295,1]"] {
        let changed = text.replacen(
            "memory_numbers:[3,1]",
            &format!("memory_numbers:{wrong}"),
            1,
        );
        assert_ne!(changed, text);
        assert_eq!(
            memory_names(&Session::from_text(&changed)),
            ["m2", "m1"],
            "{wrong}"
        );
    }
    // The same for programmer mode, without losing the value or the base.
    for wrong in ["[]", "[0]", "[-1]", "[1.5]", "no list"] {
        let changed = text.replacen("word_numbers:[2]", &format!("word_numbers:{wrong}"), 1);
        let changed = changed.replacen("no list", "\"no list\"", 1);
        assert_ne!(changed, text);
        let (back, is_whole) = Session::read(&changed);
        // The app keeps a copy of a file that it could not read whole.
        assert_eq!(is_whole, ["[]", "[0]"].contains(&wrong), "{wrong}");
        assert_eq!(names(&back).1, ["m1"], "{wrong}");
        assert_eq!(back.words().memory(), keys.0.words().memory(), "{wrong}");
        assert_eq!(back.words().base(), keys.0.words().base(), "{wrong}");
    }
    let without = text.replacen(",word_numbers:[2]", "", 1);
    assert_ne!(without, text);
    assert!(Session::read(&without).1);
    let older = Session::from_text(include_str!("saved-4.ron"));
    assert_eq!(
        names(&older),
        (vec!["m2".into(), "m1".into()], vec!["m1".into()])
    );
}

#[test]
fn memory_starts_from_nothing() {
    let mut session = keys("5");
    session.act(Action::Memory(MemoryKey::Subtract(0)));
    assert_eq!(memory(&session), ["-5"]);
    session.act(Action::Memory(MemoryKey::Clear));
    session.act(Action::Memory(MemoryKey::Add(0)));
    assert_eq!(memory(&session), ["5"]);
    // Without an answer there is nothing to store or recall.
    let mut session = keys("5+");
    for key in [MemoryKey::Store, MemoryKey::Add(0), MemoryKey::Recall(0)] {
        session.act(Action::Memory(key));
    }
    assert!(memory(&session).is_empty());
    assert_eq!(session.line(), "5+");
}

#[test]
fn modes_share_the_calculation() {
    let mut session = keys("2+3");
    assert_eq!(session.0.mode(), Mode::Standard);
    session.act(Action::Mode(Mode::Scientific));
    assert_eq!(session.0.mode(), Mode::Scientific);
    assert_eq!((session.line(), session.forms().0), ("2+3", "5".into()));
}

/// A session with something in every part.
fn used() -> Keys {
    let mut session = keys("√(8)÷6=0.1+0.2=ans×x=sin(1)=1÷3=");
    session.act(Action::Memory(MemoryKey::Store));
    session.act(Action::Mode(Mode::Scientific));
    session.act(Action::Angle(AngleUnit::Radians));
    session.act(Action::Change(Settings {
        theme: Theme::Dark,
        lcd: false,
        accent: [1, 2, 3],
        start_mode: None,
        digits: 20,
        history_limit: 50,
        suggests: false,
        ti_speed: 1,
        hp_speed: 1,
        ti_page: TiPage::Letters,
        ti_model: None,
        hp_model: None,
        fetching: Fetching::ByHand,
        source: Source::Frankfurter,
    }));
    session
}

#[test]
fn everything_comes_back_after_a_restart() {
    let before = used();
    let text = before.0.to_text();
    let mut after = Keys(Session::from_text(&text));
    assert_eq!(after.0.history().len(), 5);
    assert_eq!(after.0.history(), before.0.history());
    assert_eq!(after.0.memory(), before.0.memory());
    assert_eq!(after.0.settings(), before.0.settings());
    assert_eq!(after.0.mode(), Mode::Scientific);
    assert_eq!(after.0.angle(), AngleUnit::Radians);
    assert_eq!((after.line(), after.0.shown()), ("", &Shown::Nothing));
    assert_eq!(after.0.to_text(), text);
    after.type_in("ans×3=");
    assert_eq!(after.forms().0, "1");
    // A fixed mode at the start wins over the last one.
    let start_mode = Some(Mode::Standard);
    let settings = Settings {
        start_mode,
        ..after.0.settings().clone()
    };
    after.act(Action::Change(settings));
    assert_eq!(after.0.mode(), Mode::Scientific);
    assert_eq!(
        Session::from_text(&after.0.to_text()).mode(),
        Mode::Standard
    );
}

#[test]
fn damaged_files_give_a_working_calculator() {
    let text = used().0.to_text();
    let half: String = text.chars().take(text.len() / 2).collect();
    let newer = text.replacen("version:12", "version:1099", 1);
    assert_ne!(newer, text);
    for damaged in ["", "(", "\0\u{1}é", &half] {
        let mut session = Keys(Session::from_text(damaged));
        assert!(session.0.history().is_empty() && session.0.memory().is_empty());
        assert_eq!(session.0.settings(), &Settings::default());
        session.type_in("1+1=");
        assert_eq!(session.forms().0, "2");
    }
    // What a newer version wrote is read as far as possible.
    assert_eq!(Session::from_text(&newer).history().len(), 5);
    // One bad entry does not cost the others, and wild numbers are brought back in range.
    let bad = text
        .replacen("sqrt(2)/3", "sqrt(2)/", 1)
        .replacen("digits:20", "digits:9999", 1)
        .replacen("history_limit:50", "history_limit:99999999", 1);
    let session = Session::from_text(&bad);
    assert_eq!(session.history().len(), 4);
    assert_eq!(session.settings().digits, 50);
    assert_eq!(session.settings().history_limit, 1000);
}

fn typed_one_by_one(text: &str) -> Session {
    let mut session = Session::default();
    for character in text.chars() {
        let action = match character {
            '=' => Action::Equals,
            _ => Action::Edit(insert(&character.to_string())),
        };
        if let Some(job) = session.act(action) {
            session.finish(calculate(&job));
        }
    }
    session
}

#[test]
fn exponents_can_be_typed_digit_by_digit() {
    for (keys, line, value) in [
        ("2e3=", "2e3", "2000"),
        ("1e5+1=", "1e5+1", "100001"),
        ("2.5e-3=", "2.5e-3", "0.0025"),
        ("1.e12=", "1.e12", "1000000000000"),
    ] {
        let session = typed_one_by_one(keys);
        assert_eq!(session.line().text(), line);
        assert_eq!(session.copy().as_deref(), Some(value), "{keys}");
    }
    // Here `e` is the number.
    for (keys, line) in [("e3", "e×3"), ("2×e3", "2×e×3"), ("2e3e4", "2e3e×4")] {
        assert_eq!(typed_one_by_one(keys).line().text(), line);
    }
    let mut session = typed_one_by_one("2");
    let _ = session.act(Action::Edit(Exponent));
    let _ = session.act(Action::Edit(insert("3")));
    assert_eq!(session.line().text(), "2e3");
}

#[test]
fn an_older_preview_is_not_used() {
    let mut session = typed_one_by_one("1+1");
    let job = session.act(Action::Edit(insert("0"))).unwrap();
    assert_eq!(session.copy(), None);
    for key in [MemoryKey::Store, MemoryKey::Add(0), MemoryKey::Subtract(0)] {
        assert!(session.act(Action::Memory(key)).is_none());
        assert!(session.memory().is_empty());
    }
    session.finish(calculate(&job));
    assert_eq!(session.copy().as_deref(), Some("11"));
}

#[test]
fn a_slow_calculation_does_not_hold_up_the_next() {
    let worker = Worker::new(|| ());
    let mut session = Session::default();
    let roots: Vec<_> = (0..100)
        .map(|i| format!("√(10^200+{})", 2 * i + 1))
        .collect();
    let _ = session.act(Action::Edit(insert(&roots.join("+"))));
    worker.send(session.act(Action::Equals).unwrap());
    std::thread::sleep(std::time::Duration::from_millis(50));
    let _ = session.act(Action::Edit(Clear));
    worker.send(session.act(Action::Edit(insert("2+2"))).unwrap());
    let start = std::time::Instant::now();
    while session.is_waiting() {
        if let Some(outcome) = worker.receive() {
            session.finish(outcome);
        }
        assert!(start.elapsed().as_millis() < 700, "it had to wait");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(session.copy().as_deref(), Some("4"));
}

/// A calculation that tells when it is over.
struct Told {
    job: Job,
    is_over: Sender<()>,
}

impl Work for Told {
    type Outcome = Outcome;

    fn work(&mut self) -> Option<Outcome> {
        let outcome = calculate(&self.job);
        let _ = self.is_over.send(());
        Some(outcome)
    }

    fn is_optional(&self) -> bool {
        self.job.is_optional()
    }

    fn failed(&mut self) -> Option<Outcome> {
        self.job.failed()
    }
}

#[test]
fn a_calculation_ends_once_nobody_waits_for_it() {
    let roots: Vec<_> = (0..1000)
        .map(|i| format!("√(10^200+{})", 2 * i + 1))
        .collect();
    let job = |line: &str| {
        let mut session = Session::default();
        let _ = session.act(Action::Edit(insert(line)));
        session.act(Action::Equals).unwrap()
    };
    for is_replaced in [true, false] {
        let worker = Worker::new(|| ());
        let (is_over, over) = channel();
        let told = |line: &str| Told {
            job: job(line),
            is_over: is_over.clone(),
        };
        worker.send(told(&roots.join("+")));
        assert!(over.recv_timeout(Duration::from_millis(100)).is_err());
        if is_replaced {
            worker.send(told("2+2"));
            over.recv_timeout(Duration::from_millis(500)).unwrap();
        } else {
            worker.stop();
        }
        over.recv_timeout(Duration::from_millis(500)).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let outcomes: Vec<_> = std::iter::from_fn(|| worker.receive()).collect();
        assert_eq!(outcomes.len(), usize::from(is_replaced));
    }
}

#[test]
fn a_bracket_closed_in_programmer_mode_does_not_cut_the_other_line() {
    let digits = Action::Change(Settings {
        digits: 20,
        ..Settings::default()
    });
    for (line, action) in [
        ("1", digits.clone()),
        ("1", Action::Angle(AngleUnit::Radians)),
        // The end of the bracket would be inside of a sign.
        ("1×√√√√4", digits.clone()),
        ("100+20", digits),
    ] {
        let mut keys = Keys::default();
        keys.act(Action::Edit(insert(line)));
        let expected = keys.0.copy();
        assert!(expected.is_some());
        keys.act(Action::Mode(Mode::Programmer));
        keys.act(Action::Edit(insert("(1+2")));
        keys.act(Action::Edit(insert(")")));
        assert_eq!(keys.0.closed(), Some(0..5));
        keys.act(action);
        keys.act(Action::Mode(Mode::Standard));
        assert_eq!(keys.0.copy(), expected, "{line}");
    }
}

#[test]
fn a_closed_bracket_shows_its_value() {
    for (line, closed, whole) in [
        ("2×(3+4)", "7", "14"),
        ("2×(3+4", "14", "14"),
        ("1+((2+3)", "5", "6"),
        ("2×√(9)", "3", "6"),
        ("1+sin(30)", "1/2", "3/2"),
        ("2^(3)", "3", "8"),
        ("2×root(8,3)", "2", "4"),
        ("(1+2)", "3", "3"),
    ] {
        let mut keys = Keys::default();
        keys.type_in(line);
        assert_eq!(keys.0.copy().as_deref(), Some(closed), "{line}");
        // Moving the cursor or finishing the line shows its answer again.
        let end = line.len();
        keys.act(Action::Edit(Select {
            anchor: 0,
            cursor: end,
        }));
        assert_eq!(keys.0.copy().as_deref(), Some(whole), "{line}");
        let mut keys = Keys::default();
        keys.type_in(line);
        keys.act(Action::Equals);
        assert_eq!(keys.0.copy().as_deref(), Some(whole), "{line}");
    }
    let mut keys = Keys::default();
    keys.type_in("2×(3+4)");
    keys.type_in("+1");
    assert_eq!(keys.0.copy().as_deref(), Some("15"));
    // The rest of the line may be unfinished, but not the bracket.
    let mut keys = Keys::default();
    keys.type_in("2×+(3+4)");
    assert_eq!(keys.0.copy().as_deref(), Some("7"));
    keys.type_in("+(1/0)");
    assert_eq!(keys.0.copy(), None);
    // Only a bracket that was typed counts.
    let mut keys = Keys::default();
    keys.type_in("5+3");
    keys.act(Action::Edit(Negate));
    assert_eq!(keys.0.copy().as_deref(), Some("2"));
    // It keeps the values of names, and its value goes to the memory, since it is shown.
    let mut keys = Keys::default();
    keys.type_in("5");
    keys.act(Action::Equals);
    keys.type_in("*(ans+1)");
    assert_eq!(keys.0.copy().as_deref(), Some("6"));
    keys.act(Action::Memory(MemoryKey::Store));
    assert_eq!(keys.0.memory()[0].exact.as_deref(), Some("6"));
}

#[test]
fn recalled_memory_does_not_join_what_follows() {
    for (after, line_after) in [
        ("5", "m1|×5"),
        ("x", "m1|×x"),
        ("(2)", "m1|×(2)"),
        ("+5", "m1|+5"),
    ] {
        assert_eq!(
            after_edit(&format!("|{after}"), &Name("m1".into())),
            line_after
        );
    }
}

#[test]
fn a_space_keeps_a_finished_line() {
    let mut keys = Keys::default();
    keys.type_in("1/3");
    keys.act(Action::Equals);
    keys.type_in(" ");
    assert_eq!(keys.0.line().text(), "1/3");
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    // It is still finished.
    keys.type_in("+1");
    assert_eq!(keys.0.line().text(), "ans+1");
}

#[test]
fn negate_turns_a_percentage_around() {
    for (before, after) in [
        ("200+10%|", "200-10%|"),
        ("200-10%|", "200+10%|"),
        ("200−10%|", "200+10%|"),
        ("2×(3+10%|)", "2×(3-10%|)"),
        ("200×10%|", "200×(-10%)|"),
        ("10%|", "-10%|"),
        ("+10%|", "+(-10%)|"),
    ] {
        assert_eq!(after_edit(before, &Negate), after, "{before}");
    }
    let mut keys = Keys::default();
    keys.type_in("200+10%");
    keys.act(Action::Edit(Negate));
    assert_eq!(keys.0.copy().as_deref(), Some("180"));
}

#[test]
fn one_unreadable_part_does_not_cost_the_others() {
    let text = used().0.to_text();
    let (session, is_whole) = Session::read(&text);
    let entries = session.history().len();
    assert!(is_whole && entries > 1 && !session.memory().is_empty());
    let memory = session.memory().len();
    for (old, new, lost) in [
        ("digits:20", "digits:\"many\"", [false, false]),
        ("theme:", "theme:Pink,old:", [false, false]),
        ("mode:", "mode:Nothing,old:", [false, false]),
        ("version:12", "version:1099", [false, false]),
        ("version:12", "version:\"four\"", [false, false]),
        ("history:[", "history:7,old:[", [true, false]),
        ("memory:[", "memory:(),old:[", [false, true]),
        ("graph:(", "graph:5,old:(", [false, false]),
    ] {
        let damaged = text.replacen(old, new, 1);
        assert_ne!(damaged, text, "{old}");
        let (session, is_whole) = Session::read(&damaged);
        assert!(!is_whole, "{old}");
        let found = [session.history().len(), session.memory().len()];
        let expected =
            [(entries, lost[0]), (memory, lost[1])].map(|(n, lost)| if lost { 0 } else { n });
        assert_eq!(found, expected, "{old}");
    }
    let (_, is_whole) = Session::read(&text.replacen("sqrt(2)/3", "sqrt(2)/", 1));
    assert!(!is_whole);
    for (version, text) in [
        (1, include_str!("saved-1.ron")),
        (2, include_str!("saved-2.ron")),
        (3, include_str!("saved-3.ron")),
        (4, include_str!("saved-4.ron")),
        (5, include_str!("saved-5.ron")),
        (6, include_str!("saved-6.ron")),
        (7, include_str!("saved-7.ron")),
    ] {
        let (session, is_whole) = Session::read(text);
        assert!(is_whole, "{version}");
        assert_eq!(session.settings().ti_page, TiPage::Numbers);
    }
}

#[test]
fn files_of_the_tenth_version_still_load() {
    let (session, is_whole) = Session::read(include_str!("saved-10.ron"));
    assert!(is_whole);
    let settings = session.settings();
    assert_eq!(settings.ti_page, TiPage::Letters);
    assert_eq!(settings.ti_model.as_deref(), Some("ti-v200"));
    assert_eq!(session.history().len(), 5);
}

#[test]
fn memory_adds_up_in_order() {
    let mut keys = keys("2=");
    for key in [
        MemoryKey::Store,
        MemoryKey::Add(0),
        MemoryKey::Subtract(0),
        MemoryKey::Add(0),
    ] {
        assert!(keys.0.act(Action::Memory(key)).is_none());
    }
    assert!(keys.0.is_adding());
    assert_eq!(memory(&keys), ["2"]);
    let mut job = keys.0.memory_job().unwrap();
    // One after the other, since each goes on from the last.
    assert!(keys.0.memory_job().is_none());
    keys.0.finish_memory(job.work().unwrap());
    assert_eq!(memory(&keys), ["4"]);
    keys.act(Action::Edit(Clear));
    assert_eq!(memory(&keys), ["4"]);
    assert!(!keys.0.is_adding());
}

#[test]
fn files_of_the_fourth_version_still_load() {
    let session = Session::from_text(include_str!("saved-4.ron"));
    assert_eq!(session.history().len(), 7);
    assert_eq!(
        (session.memory().len(), session.words().memory().len()),
        (2, 1)
    );
    assert_eq!(session.pair().to.symbol(), "m");
    assert_eq!(session.mode(), Mode::Programmer);
    let expected = Settings {
        theme: Theme::Light,
        accent: [16, 124, 16],
        start_mode: Some(Mode::Programmer),
        digits: 24,
        history_limit: 50,
        ti_speed: 1,
        ..Settings::default()
    };
    assert_eq!(session.settings(), &expected);
    let lines = session.graph().lines().iter();
    let lines: Vec<_> = lines.map(|line| line.line().text()).collect();
    assert_eq!(lines, ["r=sin(2θ)", "x^2-2"]);
    assert_eq!(session.graph().lines()[0].range(), &["0", "π"]);
    assert_eq!(session.graph().area().unwrap().edges()[1], "√(2)");
}

#[test]
fn files_of_the_fifth_version_still_load() {
    let session = Session::from_text(include_str!("saved-5.ron"));
    assert_eq!(session.mode(), Mode::TiCalculator);
    assert_eq!(session.settings().ti_speed, 5);
    let older = Session::from_text(include_str!("saved-4.ron"));
    assert_eq!(session.history(), older.history());
    assert_eq!(session.memory(), older.memory());
    assert_eq!(session.words().memory(), older.words().memory());
    assert_eq!(session.pair(), older.pair());
    assert_eq!(session.graph().lines().len(), 2);
}

#[test]
fn files_of_the_sixth_version_still_load() {
    let session = Session::from_text(include_str!("saved-6.ron"));
    assert_eq!(session.mode(), Mode::Date);
    let older = Session::from_text(include_str!("saved-5.ron"));
    assert_eq!(session.history(), older.history());
    assert_eq!(session.memory(), older.memory());
    assert_eq!(session.settings(), older.settings());
    assert_eq!(session.pair(), older.pair());
}

#[test]
fn the_ti_calculator_leaves_the_others_alone() {
    let mut keys = used();
    keys.type_in("1+2");
    let before = keys.0.to_text_in(Mode::Standard);
    keys.0.act(Action::Mode(Mode::TiCalculator));
    for action in [
        Action::Edit(Insert("7".into())),
        Action::Edit(Clear),
        Action::Equals,
        Action::Memory(MemoryKey::Store),
        Action::Memory(MemoryKey::Clear),
    ] {
        assert!(keys.0.act(action).is_none());
    }
    assert_eq!(keys.0.copy(), None);
    assert!(!keys.0.is_waiting() && !keys.0.is_working());
    assert_eq!(keys.0.to_text_in(Mode::Standard), before);
    keys.0.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.0.line().text(), "1+2");
}

#[test]
fn the_speed_of_the_ti_calculator_is_kept() {
    for (wanted, speed) in [(1, 1), (2, 2), (5, 5), (10, 10), (0, 1), (3, 1), (4_000, 1)] {
        let mut session = Session::default();
        session.act(Action::Mode(Mode::TiCalculator));
        session.act(Action::Change(Settings {
            ti_speed: wanted,
            ..Settings::default()
        }));
        assert_eq!(session.settings().ti_speed, speed);
        let session = Session::from_text(&session.to_text());
        assert_eq!(
            (session.mode(), session.settings().ti_speed),
            (Mode::TiCalculator, speed)
        );
    }
    let text = Session::default().to_text();
    let text = text.replacen("ti_speed:1", "ti_speed:7", 1);
    assert_eq!(Session::from_text(&text).settings().ti_speed, 1);
}

/// Types something in the REPL.
fn repl(typed: &str) -> Keys {
    let mut keys = Keys::default();
    keys.act(Action::Mode(Mode::Repl));
    keys.type_in(typed);
    keys
}

/// The lines that the REPL shows, and their answers.
fn pairs(keys: &Keys) -> Vec<(String, String)> {
    let pairs = keys.0.pairs().into_iter();
    pairs
        .filter_map(|(_, entry)| entry.exact())
        .map(|entry| (entry.line.clone(), entry.answer.text().unwrap().clone()))
        .collect()
}

fn pair(line: &str, answer: &str) -> (String, String) {
    (line.into(), answer.into())
}

#[test]
fn the_repl_empties_the_line_after_an_answer() {
    let keys = repl("1÷3+1÷6=");
    assert_eq!(keys.line(), "");
    assert_eq!(pairs(&keys), [pair("1÷3+1÷6", "1/2")]);
    assert_eq!(keys.0.copy().as_deref(), Some("1/2"));
}

#[test]
fn an_operator_goes_on_from_the_answer() {
    for (typed, line) in [
        ("×2", "ans×2"),
        ("-1", "ans-1"),
        ("!", "ans!"),
        ("^2", "ans^2"),
        ("2", "2"),
        ("(", "("),
    ] {
        assert_eq!(repl("5!=").type_in(typed).line(), line, "{typed}");
    }
    let mut keys = repl("5!=");
    keys.act(Action::Edit(Call("sin")));
    assert_eq!(keys.line(), "sin(ans)");
    assert_eq!(repl("5!=×2=").forms().0, "240");
}

#[test]
fn after_escape_a_minus_is_a_sign() {
    for clear in [Clear, ClearEntry] {
        let mut keys = repl("5!=");
        keys.act(Action::Edit(clear));
        assert_eq!(*keys.0.shown(), Shown::Nothing);
        assert_eq!(keys.type_in("-1").line(), "-1");
        // The answer still has its name.
        keys.type_in("+ans=");
        assert_eq!(pairs(&keys)[1], pair("-1+ans", "119"));
    }
}

#[test]
fn a_mistake_stays_in_the_repl() {
    let typed = "1÷(2-2)+5=";
    let mut repl = repl(typed);
    let standard = keys(typed);
    assert_eq!(repl.line(), "1÷(2-2)+5");
    assert_eq!(repl.mistake(), standard.mistake());
    assert_eq!(repl.0.line().selection(), standard.0.line().selection());
    assert_eq!(pairs(&repl), []);
    repl.act(Action::Edit(Clear));
    repl.type_in("1+1=");
    assert_eq!(pairs(&repl), [pair("1+1", "2")]);
}

#[test]
fn the_repl_shares_what_it_knows() {
    for (first, second) in [
        (Mode::Scientific, Mode::Repl),
        (Mode::Repl, Mode::Scientific),
    ] {
        let mut keys = Keys::default();
        keys.act(Action::Mode(first));
        keys.type_in("2+3=");
        keys.act(Action::Memory(MemoryKey::Store));
        keys.act(Action::Mode(second));
        keys.type_in("×2=");
        let expected = [pair("2+3", "5"), pair("ans×2", "10")];
        assert_eq!(pairs(&keys), expected, "{second:?}");
        keys.act(Action::Memory(MemoryKey::Recall(0)));
        keys.type_in("+1=");
        assert_eq!(pairs(&keys)[2], pair("m1+1", "6"), "{second:?}");
    }
}

#[test]
fn the_repl_leaves_out_other_lines() {
    let mut keys = keys("1+2=");
    for mode in [Mode::Programmer, Mode::Converter] {
        keys.act(Action::Mode(mode));
        keys.type_in("7=");
    }
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(keys.0.history().len(), 3);
    assert_eq!(pairs(&keys), [pair("1+2", "3")]);
}

#[test]
fn without_a_history_the_latest_pair_stays() {
    for remove in [Action::ClearHistory, Action::Change(Settings::default())] {
        let mut keys = repl("");
        keys.act(Action::Change(Settings {
            history_limit: 0,
            ..Settings::default()
        }));
        keys.type_in("1+1=2+2=");
        assert_eq!(pairs(&keys), [pair("2+2", "4")]);
        assert_eq!(keys.0.pairs()[0].0, None);
        // From now on there may be a history again, but this one is not in it.
        keys.act(remove);
        assert_eq!(pairs(&keys), []);
    }
}

#[test]
fn leaving_the_repl_shows_the_last_line() {
    let mut keys = repl("1+2=");
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.line(), "1+2");
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(keys.line(), "");
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.type_in("+1").line(), "ans+1");
    // What is being typed goes along.
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(keys.line(), "ans+1");

    let mut keys = repl("1+2=");
    keys.act(Action::ClearHistory);
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!((keys.line(), keys.0.shown()), ("", &Shown::Nothing));
}

#[test]
fn a_finished_line_is_not_in_the_input_too() {
    let mut keys = keys("1+2=");
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(keys.line(), "");
    assert_eq!(pairs(&keys), [pair("1+2", "3")]);
}

#[test]
fn a_finished_line_of_the_converter_stays() {
    let mut keys = Keys::default();
    keys.act(Action::Mode(Mode::Converter));
    keys.type_in("5=");
    for mode in [Mode::Repl, Mode::Standard, Mode::Repl] {
        keys.act(Action::Mode(mode));
        assert_eq!(keys.line(), "5", "{mode:?}");
        assert_eq!(pairs(&keys), []);
    }
}

#[test]
fn changing_the_mode_during_a_calculation_loses_nothing() {
    for (from, to, line) in [
        (Mode::Standard, Mode::Repl, ""),
        (Mode::Repl, Mode::Standard, "1+2"),
    ] {
        let mut keys = Keys::default();
        keys.act(Action::Mode(from));
        keys.type_in("1+2");
        let job = keys.0.act(Action::Equals).unwrap();
        keys.act(Action::Mode(to));
        assert_eq!(keys.line(), "1+2");
        keys.0.finish(calculate(&job));
        assert_eq!(keys.line(), line, "{to:?}");
        assert_eq!(pairs(&keys), [pair("1+2", "3")]);
        assert_eq!(keys.0.history().len(), 1);
        // Also with a third mode in between.
        for mode in [Mode::Programmer, Mode::Repl] {
            keys.act(Action::Mode(mode));
        }
        assert_eq!(keys.line(), "", "{to:?}");
    }
}

/// Goes through the lines of the REPL, and says what is in the input after each step.
fn steps(keys: &mut Keys, steps: &[Step]) -> Vec<String> {
    let line = |step: &Step| {
        keys.act(Action::Step(*step));
        keys.line().to_string()
    };
    steps.iter().map(line).collect()
}

#[test]
fn up_and_down_go_through_the_lines() {
    let mut keys = repl("1+1=2+2=3+3=4+");
    keys.act(Action::Edit(Edit::Select {
        anchor: 1,
        cursor: 1,
    }));
    let back = steps(&mut keys, &[Older; 4]);
    assert_eq!(back, ["3+3", "2+2", "1+1", "1+1"]);
    assert_eq!(keys.0.stepped(), Some(0));
    assert!(matches!(keys.0.shown(), Shown::Final(_)));
    assert_eq!(steps(&mut keys, &[Newer; 2]), ["2+2", "3+3"]);
    // The cursor is at the end, so it can be changed at once.
    keys.type_in("4");
    assert_eq!(keys.line(), "3+34");
    assert_eq!(steps(&mut keys, &[Newer; 2]), ["4+", "4+"]);
    assert_eq!(keys.0.line().selection(), (1, 1));
    assert_eq!(keys.0.stepped(), None);

    // A finished line is the newest one.
    keys.act(Action::Step(Step::To(1)));
    assert_eq!((keys.line(), keys.0.stepped()), ("2+2", Some(1)));
    keys.type_in("+1=");
    assert_eq!(pairs(&keys)[3], pair("2+2+1", "5"));
    assert_eq!(steps(&mut keys, &[Older, Newer]), ["2+2+1", ""]);
}

#[test]
fn a_line_keeps_its_ans() {
    let mut keys = repl("5=ans+1=7=");
    steps(&mut keys, &[Older; 2]);
    keys.type_in("=");
    assert_eq!(pairs(&keys)[3], pair("ans+1", "6"));
}

#[test]
fn the_draft_keeps_its_ans_and_angle() {
    let mut keys = repl("sin(30)=");
    keys.act(Action::Angle(AngleUnit::Radians));
    keys.type_in("ans×2");
    steps(&mut keys, &[Older]);
    assert_eq!(keys.0.angle(), AngleUnit::Degrees);
    assert_eq!(steps(&mut keys, &[Newer]), ["ans×2"]);
    assert_eq!(keys.0.angle(), AngleUnit::Radians);
    assert_eq!(keys.forms().0, "1");
    keys.type_in("=");
    assert_eq!(pairs(&keys)[1], pair("ans×2", "1"));
}

#[test]
fn an_empty_input_comes_back_empty() {
    let mut keys = repl("5=");
    assert_eq!(steps(&mut keys, &[Older, Newer]), ["5", ""]);
    assert_eq!(keys.type_in("×2").line(), "ans×2");
    // The same after Escape.
    let mut keys = repl("5=");
    keys.act(Action::Edit(Clear));
    steps(&mut keys, &[Older, Newer]);
    assert_eq!(*keys.0.shown(), Shown::Nothing);
    assert_eq!(keys.type_in("-2").line(), "-2");
    // Escape forgets where it was.
    steps(&mut keys, &[Older]);
    keys.act(Action::Edit(Clear));
    assert_eq!(steps(&mut keys, &[Newer, Older]), ["", "5"]);
}

#[test]
fn a_mistake_comes_back_too() {
    let mut keys = repl("5=1÷0=");
    let mistake = keys.0.shown().clone();
    assert!(matches!(mistake, Shown::Mistake(_)));
    assert_eq!(steps(&mut keys, &[Older, Newer]), ["5", "1÷0"]);
    assert_eq!(*keys.0.shown(), mistake);
}

#[test]
fn steps_skip_other_lines() {
    let mut keys = repl("1+1=");
    keys.act(Action::Mode(Mode::Programmer));
    keys.type_in("7=");
    keys.act(Action::Mode(Mode::Repl));
    keys.type_in("2+2=");
    assert_eq!(steps(&mut keys, &[Older; 2]), ["2+2", "1+1"]);
}

#[test]
fn deleting_does_not_confuse_the_steps() {
    // The input is at `3`, the third of five.
    for (deleted, older, newer) in [(1, "1", "4"), (2, "2", "4"), (3, "2", "5"), (0, "2", "4")] {
        for (step, expected) in [(Older, older), (Newer, newer)] {
            let mut keys = repl("1=2=3=4=5=9+");
            steps(&mut keys, &[Older; 3]);
            keys.act(Action::Forget(deleted));
            assert_eq!(keys.line(), "3");
            assert_eq!(steps(&mut keys, &[step]), [expected], "{deleted}");
        }
    }
    let less = Action::Change(Settings {
        history_limit: 1,
        ..Settings::default()
    });
    for (action, older, newer) in [(Action::ClearHistory, "3", "9+"), (less, "3", "5")] {
        for (step, expected) in [(Older, older), (Newer, newer)] {
            let mut keys = repl("1=2=3=4=5=9+");
            steps(&mut keys, &[Older; 3]);
            keys.act(action.clone());
            assert_eq!(steps(&mut keys, &[step]), [expected], "{action:?}");
        }
    }
    // The newest one is gone, so what was typed is next.
    let mut keys = repl("1=2=9+");
    steps(&mut keys, &[Older]);
    keys.act(Action::Forget(1));
    assert_eq!(keys.0.stepped(), None);
    assert_eq!(steps(&mut keys, &[Newer]), ["9+"]);
}

#[test]
fn steps_work_without_a_history() {
    let mut keys = repl("");
    keys.act(Action::Change(Settings {
        history_limit: 0,
        ..Settings::default()
    }));
    keys.type_in("1+1=2+2=");
    assert_eq!(steps(&mut keys, &[Older, Older, Newer]), ["2+2", "2+2", ""]);
}

#[test]
fn steps_do_nothing_elsewhere() {
    let mut keys = keys("1+1=2");
    assert_eq!(steps(&mut keys, &[Older, Step::To(0)]), ["2", "2"]);
    // Leaving the REPL keeps what is in the input.
    let mut keys = repl("1+1=2+");
    steps(&mut keys, &[Older]);
    keys.act(Action::Mode(Mode::Standard));
    assert_eq!(keys.line(), "1+1");
    keys.act(Action::Mode(Mode::Repl));
    assert_eq!(steps(&mut keys, &[Newer]), ["1+1"]);
}

#[test]
fn the_repl_is_saved() {
    let mut keys = repl("1+1=1÷0=ans×2");
    let (session, is_whole) = Session::read(&keys.0.to_text());
    assert!(is_whole);
    assert_eq!(session.mode(), Mode::Repl);
    let back = Keys(session);
    assert_eq!(pairs(&back), [pair("1+1", "2")]);
    keys.0 = back.0;
    keys.type_in("ans+1=");
    assert_eq!(pairs(&keys)[1], pair("ans+1", "3"));
}

#[test]
fn files_of_the_eleventh_version_still_load() {
    let text = include_str!("saved-11.ron");
    let (session, is_whole) = Session::read(text);
    assert!(is_whole && text.starts_with("(version:11,"));
    assert_eq!(session.mode(), Mode::Repl);
    assert_eq!((session.history().len(), session.memory().len()), (4, 1));
    let expected = [
        pair("1÷3+1÷6", "1/2"),
        pair("ans×2", "1"),
        pair("sin(60)", "sqrt(3)/2"),
    ];
    assert_eq!(pairs(&Keys(session)), expected);
}

#[test]
fn the_angle_of_an_old_line_ends_with_it() {
    let end: [fn(&mut Keys); 2] = [
        |keys| keys.act(Action::Edit(Clear)),
        |keys| keys.act(Action::Equals),
    ];
    for end in end {
        let mut keys = repl("sin(30)=");
        keys.act(Action::Angle(AngleUnit::Radians));
        steps(&mut keys, &[Older]);
        assert_eq!(keys.0.angle(), AngleUnit::Degrees);
        end(&mut keys);
        assert_eq!(keys.0.angle(), AngleUnit::Radians);
        assert_eq!(
            keys.0.pairs()[0].1.exact().unwrap().answer.angle,
            AngleUnit::Degrees
        );
        // One that was chosen meanwhile stays.
        steps(&mut keys, &[Older]);
        keys.act(Action::Angle(AngleUnit::Gradians));
        end(&mut keys);
        assert_eq!(keys.0.angle(), AngleUnit::Gradians);
    }
}

#[test]
fn an_old_line_can_use_the_latest_answer() {
    let mut keys = repl("5=1+1=");
    steps(&mut keys, &[Older, Older]);
    keys.type_in("+ans=");
    assert_eq!(pairs(&keys)[2], pair("5+ans", "7"));
}

#[test]
fn the_repl_goes_on_after_a_restart() {
    for mode in [Mode::Repl, Mode::Standard] {
        let mut keys = repl("1+1=");
        keys.act(Action::Mode(mode));
        let mut back = Keys(Session::from_text(&keys.0.to_text()));
        back.act(Action::Mode(Mode::Repl));
        back.type_in("×2=");
        assert_eq!(pairs(&back)[1], pair("ans×2", "4"), "{mode:?}");
    }
}

#[test]
fn a_line_of_the_converter_can_be_finished_again() {
    let mut keys = Keys::default();
    keys.act(Action::Mode(Mode::Converter));
    keys.type_in("5=");
    keys.act(Action::Mode(Mode::Repl));
    keys.type_in("=");
    assert_eq!((keys.line(), pairs(&keys)), ("", vec![pair("5", "5")]));
}

#[test]
fn a_name_is_completed() {
    for (before, name, after) in [
        ("2×lo|", "log", "2×log(|"),
        ("lo|30", "log", "log(30)|"),
        ("lo|30^2", "log", "log(30)|^2"),
        ("lo|(1+2)", "log", "log(1+2)|"),
        ("lo|(1+2", "log", "log(|1+2"),
        ("sq|√4+1", "sqrt", "sqrt(√4)|+1"),
        ("si|√(4)", "sin", "sin(√(4))|"),
        ("lo|+1", "log", "log(|+1"),
        ("lo| 30", "log", "log(30)|"),
        ("lo|  (1+2)", "log", "log(1+2)|"),
        ("lo| (1+2", "log", "log(|1+2"),
        ("lo| +1", "log", "log(| +1"),
        ("ta|sin(60)", "tan", "tan(sin(60))|"),
        ("ta| sin(60)+1", "tan", "tan(sin(60))|+1"),
        ("[ta]sin(60)", "tan", "tan(sin(60))|"),
        ("ta|sin(60", "tan", "tan(|sin(60"),
        ("ta| sin", "tan", "tan(| sin"),
        ("ta|sin (60)+1", "tan", "tan(sin (60))|+1"),
        ("ta| x (60)", "tan", "tan(x)| (60)"),
        ("ta|√sin(60)", "tan", "tan(√sin(60))|"),
        ("mo|sin(60)", "mod", "mod(sin(60),|"),
        ("lo|pi", "log", "log(pi)|"),
        ("lo|π", "log", "log(π)|"),
        ("lo|ans+1", "log", "log(ans)|+1"),
        ("lo| x", "log", "log(x)|"),
        ("pi|sin(60)", "pi", "pi×|sin(60)"),
        ("mo|7", "mod", "mod(7,|"),
        ("mo|(7,3)", "mod", "mod(7,3)|"),
        ("2an|", "ans", "2ans|"),
        ("pi|30", "pi", "pi×|30"),
        ("an|", "ans", "ans|"),
        ("an|(1+2)", "ans", "ans×|(1+2)"),
        ("pi|(1+2)", "pi", "pi×|(1+2)"),
        ("Si|", "sin", "sin(|"),
        ("2+[lo]", "log", "2+log(|"),
        ("2+|", "log", "2+|"),
    ] {
        assert_eq!(after_edit(before, &Complete(name)), after, "{before}");
    }
}

#[test]
fn letters_that_may_become_a_name() {
    for (line, letters) in [
        ("lo|", Some("lo")),
        ("2lo|", Some("lo")),
        ("2+[lo]", Some("lo")),
        ("x+Si|", Some("Si")),
        ("lo|30", Some("lo")),
        ("|", None),
        ("2|", None),
        ("l|", None),
        ("2e|", None),
        ("lo|g", None),
        ("lo|_", None),
        ("ta|sin(60)", Some("ta")),
        ("[ta]sin(60)", Some("ta")),
        ("lo|pi", Some("lo")),
        ("lo|ans", Some("lo")),
        ("lo|sing", None),
        // They are in the middle of a name.
        ("si|n(60)", None),
        ("flo|or(2)", None),
        ("lo |", None),
        ("lo(|", None),
        ("π|", None),
    ] {
        assert_eq!(self::line(line).letters(), letters, "{line}");
    }
}

/// The names that are suggested.
fn names(keys: &Keys) -> Vec<String> {
    let all = keys.0.suggestions().into_iter();
    all.map(|suggestion| suggestion.name.to_string()).collect()
}

fn suggestion(keys: &Keys, name: &str) -> Suggestion {
    let mut all = keys.0.suggestions().into_iter();
    all.find(|suggestion| suggestion.name == name).unwrap()
}

#[test]
fn names_are_suggested_in_order() {
    for (typed, expected) in [
        ("sin", vec!["sin", "sinh", "asin", "asinh"]),
        ("SI", vec!["sin", "sign", "sinh", "asin", "asinh"]),
        ("2×lo", vec!["log", "floor"]),
        ("pi", vec!["pi"]),
        ("xyz", vec![]),
        ("e", vec![]),
        ("s", vec![]),
    ] {
        assert_eq!(names(&repl(typed)), expected, "{typed}");
    }
    assert!(!names(&repl("an")).contains(&"ans".into()));
    let keys = repl("1+1=an");
    assert_eq!(names(&keys)[0], "ans");
    assert_eq!(suggestion(&keys, "ans").help, "The last answer");
}

#[test]
fn constants_show_their_value() {
    let pi = suggestion(&repl("pi"), "pi");
    assert_eq!(pi.value.as_deref(), Some("3.14159…"));
    assert!(pi.forms.is_empty());
    let log = suggestion(&repl("log"), "log");
    assert_eq!(log.value, None);
    assert_eq!(log.forms, ["log(x)", "log(x, b)"]);

    // A rounded value says so.
    let keys = repl("0.1÷3=ans");
    let value = suggestion(&keys, "ans").value.unwrap();
    assert!(
        value.starts_with("0.0333") && value.ends_with('…'),
        "{value}"
    );
    let keys = repl("0.1+0.2=ans");
    assert_eq!(suggestion(&keys, "ans").value.as_deref(), Some("0.3"));

    let mut keys = repl("1÷3+1÷6=ans+1=ans");
    assert_eq!(suggestion(&keys, "ans").value.as_deref(), Some("3/2"));
    // The line that is brought back has the answer before it.
    keys.act(Action::Step(Step::Older));
    keys.type_in("+ans");
    assert_eq!(suggestion(&keys, "ans").value.as_deref(), Some("1/2"));
}

#[test]
fn a_name_that_is_there_needs_no_completion() {
    for (typed, name, is_typed) in [
        ("pi", "pi", true),
        ("1+1=ans", "ans", true),
        ("lo", "log", false),
        ("sin", "sin", false),
        ("SIN", "sin", false),
    ] {
        assert_eq!(suggestion(&repl(typed), name).is_typed, is_typed, "{typed}");
    }
}

#[test]
fn only_typing_opens_the_suggestions() {
    let is_open = |keys: &Keys| !names(keys).is_empty();
    let mut keys = repl("2+pi=lo");
    assert!(is_open(&keys));
    keys.act(Action::Step(Step::Older));
    assert_eq!(keys.line(), "2+pi");
    assert!(!is_open(&keys));

    for action in [
        Action::Edit(Select {
            anchor: 1,
            cursor: 1,
        }),
        Action::Edit(Complete("log")),
        Action::CloseSuggestions,
    ] {
        let mut keys = repl("lo");
        keys.act(action.clone());
        assert!(!is_open(&keys), "{action:?}");
    }
    let mut keys = repl("lo");
    keys.act(Action::Mode(Mode::Standard));
    assert!(!is_open(&keys));
    keys.act(Action::Mode(Mode::Repl));
    assert!(!is_open(&keys));
    keys.act(Action::Edit(insert("g")));
    assert!(is_open(&keys));
    keys.act(Action::CloseSuggestions);
    keys.act(Action::Edit(Backspace));
    assert!(is_open(&keys));

    // The mistake is shown now.
    assert!(!is_open(&repl("lo=")));
    let mut keys = repl("log(");
    assert!(!is_open(&keys));
    keys.act(Action::Edit(Backspace));
    assert!(is_open(&keys));

    let mut keys = Keys::default();
    keys.type_in("lo");
    assert!(!is_open(&keys));
}

#[test]
fn suggestions_come_while_a_word_is_composed() {
    let mut keys = repl("2+");
    let composed = Write {
        text: "2+lo".into(),
        anchor: 2,
        cursor: 4,
    };
    keys.act(Action::Edit(composed));
    assert_eq!(names(&keys), ["log", "floor"]);
    // The keyboard is done with the word.
    keys.act(Action::Edit(Select {
        anchor: 4,
        cursor: 4,
    }));
    assert_eq!(names(&keys), ["log", "floor"]);
    keys.act(Action::Edit(Select {
        anchor: 4,
        cursor: 2,
    }));
    assert!(names(&keys).is_empty());
}

#[test]
fn a_bracket_goes_around_the_selection() {
    for (text, anchor, cursor, after) in [
        ("1+2×3", 0, 3, "(1+2)|×3"),
        ("1+2×3", 3, 0, "(1+2)|×3"),
        ("2π", 1, 3, "2(π)|"),
        ("1+2", 1, 1, "1(|+2"),
    ] {
        let mut line = Line::new(text);
        line.edit(&Select { anchor, cursor });
        line.edit(&Open);
        let (start, end) = line.selection();
        assert_eq!(start, end, "{text}");
        let (left, right) = line.text().split_at(end);
        assert_eq!(format!("{left}|{right}"), after);
    }
    // Composed letters are selected, but not by the user.
    let mut line = Line::default();
    line.edit(&Write {
        text: "lo".into(),
        anchor: 0,
        cursor: 2,
    });
    assert!(!line.is_chosen());
}

#[test]
fn a_selection_in_a_finished_line_is_used() {
    for (edit, after) in [
        (Open, "(1+2)×3"),
        (Call("sin"), "sin(1+2)×3"),
        (Square, "(1+2)^2×3"),
        (Negate, "-(1+2)×3"),
    ] {
        let mut keys = keys("1+2×3=");
        keys.act(Action::Edit(Select {
            anchor: 0,
            cursor: 3,
        }));
        keys.act(Action::Edit(edit.clone()));
        assert_eq!(keys.line(), after, "{edit:?}");
    }
    // Without a selection, they start the next line as before.
    let mut keys = keys("1+2=");
    keys.act(Action::Edit(Open));
    assert_eq!(keys.line(), "(");
}

#[test]
fn a_completed_name_takes_the_selection() {
    for (name, letters, after) in [
        ("tan", "ta", "tan(1+2)|×3"),
        ("mod", "mo", "mod(1+2,|×3"),
        ("pi", "p", "pi|×3"),
    ] {
        let mut line = Line::new("1+2×3");
        line.edit(&Select {
            anchor: 0,
            cursor: 3,
        });
        for letter in letters.chars() {
            line.edit(&Insert(letter.into()));
        }
        // `p` alone is too short for the list.
        if letters.len() == 1 {
            line.edit(&insert("i"));
        }
        line.edit(&Complete(name));
        let (left, right) = line.text().split_at(line.selection().1);
        assert_eq!(format!("{left}|{right}"), after);
    }
}

/// A line where `ta` was typed over the `1+2` of `1+2×3`.
fn typed_over() -> Line {
    let mut line = line("[1+2]×3");
    line.edit(&insert("t"));
    line.edit(&insert("a"));
    line
}

#[test]
fn what_was_replaced_is_forgotten() {
    let move_to = |at| Select {
        anchor: at,
        cursor: at,
    };
    for (edits, after) in [
        (vec![], "tan(1+2)×3"),
        // A phone does this when a word is finished.
        (vec![move_to(2)], "tan(1+2)×3"),
        (vec![Backspace, insert("a")], "tan(1+2)×3"),
        (vec![insert("+"), insert("t"), insert("a")], "ta+tan(×3"),
        (vec![move_to(0), move_to(2)], "tan(×3"),
        (
            vec![Backspace, Backspace, insert("t"), insert("a")],
            "tan(×3",
        ),
    ] {
        let mut line = typed_over();
        for edit in &edits {
            line.edit(edit);
        }
        line.edit(&Complete("tan"));
        assert_eq!(line.text(), after, "{edits:?}");
    }
    // These letters were not typed over anything.
    for cursor in [0, 2] {
        let mut line = line("[ta]");
        line.edit(&Select {
            anchor: cursor,
            cursor: 2,
        });
        line.edit(&Complete("tan"));
        assert_eq!(line.text(), "tan(");
    }
    // Brackets that are there already are enough.
    let mut line = line("2×[(1+2)]");
    line.edit(&insert("ta"));
    line.edit(&Complete("tan"));
    assert_eq!(line.text(), "2×tan(1+2)");
}

#[test]
fn items_of_a_line() {
    for (text, touched, item) in [
        ("12.5+sin(60)×7", "2.5", "12.5"),
        ("12.5+sin(60)×7", "+", "+"),
        ("12.5+sin(60)×7", "in", "sin(60)"),
        ("12.5+sin(60)×7", "(", "sin(60)"),
        ("12.5+sin(60)×7", ")", "sin(60)"),
        ("12.5+sin(60)×7", "60", "60"),
        ("12.5+sin(60)×7", "", "7"),
        ("2×((1+2)+3)", "(1", "(1+2)"),
        ("√(8)+1", "√", "√(8)"),
        ("√(8)+1", "(", "√(8)"),
        ("2e-3+1", "e", "2e-3"),
        ("2+(1", "(", "("),
        ("2+sin", "sin", "sin"),
        ("1 + 2", " +", "1"),
    ] {
        let at = if touched.is_empty() {
            text.len()
        } else {
            text.find(touched).unwrap()
        };
        let range = Line::new(text).item_at(at).unwrap();
        assert_eq!(&text[range], item, "{text} at {touched}");
    }
    assert_eq!(Line::default().item_at(0), None);
    let word = Line::new("DEAD_BEEF and 1F").word_at(6).unwrap();
    assert_eq!(word, 0..9);
}

#[test]
fn a_function_of_two_values_keeps_its_comma() {
    for (before, after) in [
        ("[(1+2)]×3", "mod((1+2),×3"),
        ("[(mod(7,3))]", "mod((mod(7,3)),"),
        ("[(7,3)]×3", "mod(7,3)×3"),
        ("[1+2]", "mod(1+2,"),
    ] {
        let mut line = line(before);
        line.edit(&insert("m"));
        line.edit(&insert("o"));
        line.edit(&Complete("mod"));
        assert_eq!(line.text(), after, "{before}");
        assert_eq!(
            line.text().len() - line.selection().1,
            after.len() - after.trim_end_matches("×3").len()
        );
    }
}
