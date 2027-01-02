//! Numbers in hex, octal and binary in the modes that calculate exactly.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::Edit::*;
use abacus::session::{Action, Mode, Session, Shown, calculate};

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
            .map(|(_, entry)| format!("{} → {}", entry.line, entry.answer.text().unwrap()))
            .collect()
    }

    fn last(&self) -> String {
        self.pairs().pop().unwrap()
    }
}

fn repl(typed: &str) -> Keys {
    let mut keys = Keys(Session::default());
    keys.act(Action::Mode(Mode::Repl));
    keys.type_in(typed);
    keys
}

/// The message of a line that cannot be calculated, and the part it is about.
fn mistake(keys: &mut Keys, line: &str) -> (String, String) {
    keys.write(line).act(Action::Equals);
    let Shown::Mistake(mistake) = keys.0.shown() else {
        panic!("{line}: {:?}", keys.0.shown());
    };
    let part = mistake.span.clone().map_or("", |span| &line[span]);
    (mistake.message.clone(), part.into())
}

#[test]
fn numbers_in_other_bases_can_be_typed() {
    for (line, answer) in [
        ("hex(FF)+1", "256"),
        ("hex(FF", "255"),
        ("0xFF+1", "256"),
        ("oct(377)+1", "256"),
        ("bin(1111 1111)+1", "256"),
        ("0x1E+3", "33"),
        ("0x1e-3", "27"),
        ("hex(1E)-3", "27"),
        ("hex(e5)", "229"),
        ("0xe5", "229"),
    ] {
        for mode in [Mode::Repl, Mode::Standard, Mode::Scientific] {
            let mut keys = repl("7\n");
            keys.act(Action::Mode(mode)).act(Action::Edit(Clear));
            keys.type_in(line);
            assert_eq!(keys.line(), line);
            keys.act(Action::Equals);
            assert_eq!(keys.last(), format!("{line} → {answer}"), "{mode:?}");
        }
    }
}

#[test]
fn letters_in_the_brackets_are_digits() {
    let mut keys = repl("a=5\nf(x)=x+1\n");
    for (line, answer) in [
        ("hex(a)", "10"),
        ("a+hex(A)", "15"),
        ("hex(AF)", "175"),
        ("f(hex(f))", "16"),
        ("0xaf", "175"),
    ] {
        keys.type_in(line).act(Action::Equals);
        assert_eq!(keys.last(), format!("{line} → {answer}"));
    }
    // `g` does not need `a`.
    keys.type_in("g(x)=hex(a)+x\n");
    keys.act(Action::ForgetName("a".into()));
    keys.type_in("g(1)\n");
    assert_eq!(keys.last(), "g(1) → 11");
}

#[test]
fn mistakes_in_other_bases_are_explained() {
    let hint = "Only hex digits can stand here. To show an answer in hex, end the line with to hex";
    for (line, message, part) in [
        ("bin(12)", "2 is not a binary digit", "2"),
        ("0b12", "2 is not a binary digit", "2"),
        ("oct(8)", "8 is not an octal digit", "8"),
        ("hex(G)", "G is not a hex digit", "G"),
        ("0xG", "G is not a hex digit", "G"),
        ("hex()", "Digits are missing here", ""),
        ("hex(F.8)", "Only whole numbers can be hex", "F.8"),
        ("0xF.8", "Only whole numbers can be hex", "0xF.8"),
        ("hex(ans)", hint, "ans"),
        ("hex(rate)", hint, "rate"),
        ("hex(1+2)", hint, "1+2"),
        ("hex(-5)", hint, "-5"),
        ("hex", "Write hex with brackets: hex(…)", "hex"),
        (
            "bin=5",
            "bin has a meaning already. Choose another name",
            "bin",
        ),
    ] {
        let found = mistake(&mut repl("1\nrate=2\n"), line);
        assert_eq!(found, (message.into(), part.into()), "{line}");
    }
}

#[test]
fn bases_complete() {
    let complete = |keys: &mut Keys| {
        let edit = keys.0.suggestions()[0].edit();
        keys.act(Action::Edit(edit));
        let (_, cursor) = keys.0.line().selection();
        let (before, after) = keys.line().split_at(cursor);
        format!("{before}|{after}")
    };
    for (before, after, completed) in [
        ("he", "", "hex(|"),
        ("oc", "17", "oct(17)|"),
        ("1+bi", "", "1+bin(|"),
    ] {
        let mut keys = repl("");
        keys.write(after).act(Action::Edit(Select {
            anchor: 0,
            cursor: 0,
        }));
        keys.type_in(before);
        assert_eq!(complete(&mut keys), completed);
    }
    let mut keys = repl("");
    keys.write("FF").act(Action::Edit(Select {
        anchor: 0,
        cursor: 2,
    }));
    keys.type_in("hex");
    assert_eq!(complete(&mut keys), "hex(FF)|");

    let hex = &repl("hex").0.suggestions()[0];
    assert_eq!(
        (&*hex.forms[0], &*hex.help),
        ("hex(digits)", "Whole number from hex digits")
    );
    // Digits are no start of a name.
    for line in ["hex(ad", "0xad", "hex(as", "bin(si"] {
        assert!(repl(line).0.suggestions().is_empty(), "{line}");
    }
}

#[test]
fn brackets_of_other_bases_close() {
    let mut keys = repl("hex(FF)");
    assert_eq!(keys.line(), "hex(FF)");
    keys.type_in(")");
    assert_eq!(keys.line(), "hex(FF)", "it has no partner");
    keys.act(Action::Edit(Call("sin")));
    assert_eq!(keys.line(), "sin(hex(FF))");
}

/// The last answer in its base.
fn last_form(keys: &Keys) -> Option<String> {
    keys.0.pairs().pop().unwrap().1.in_base()
}

#[test]
fn whole_answers_show_the_base() {
    for (line, answer, form) in [
        ("hex(FF)+1", "256", Some("hex(100)")),
        ("0xff+1", "256", Some("0x100")),
        ("0XFF", "255", Some("0xFF")),
        ("1000 to hex", "1000", Some("hex(3E8)")),
        ("1000to hex ", "1000", Some("hex(3E8)")),
        ("5 to bin", "5", Some("bin(101)")),
        ("8 to  oct", "8", Some("oct(10)")),
        ("(1+2 to bin", "3", Some("bin(11)")),
        ("hex(FF to bin", "255", Some("bin(11111111)")),
        ("0xFF+1 to bin", "256", Some("0b100000000")),
        // The first number decides.
        ("bin(11)+0xF", "18", Some("bin(10010)")),
        ("1-hex(FF)", "-254", Some("-hex(FE)")),
        ("1-0xFF", "-254", Some("-0xFE")),
        ("2.5×4 to hex", "10", Some("hex(A)")),
        // It is the number on the screen, and not the angle in radians.
        ("asin(1) to hex", "90", Some("hex(5A)")),
        ("b=hex(FF)", "255", Some("hex(FF)")),
        ("hex(FF)/2", "255/2", None),
        ("sqrt(0x2)", "sqrt(2)", None),
        ("hex(F)x", "15x", None),
        ("255", "255", None),
        ("f(x)=hex(F)+x", "x + 15", None),
    ] {
        let mut keys = repl("");
        keys.write(line).act(Action::Equals);
        assert_eq!(keys.last(), format!("{line} → {answer}"));
        assert_eq!(last_form(&keys).as_deref(), form, "{line}");
        let again = Keys(Session::read(&keys.0.to_text()).0);
        assert_eq!(last_form(&again).as_deref(), form, "{line}");
        if let Some(form) = form {
            keys.write(form).act(Action::Equals);
            assert_eq!(keys.last(), format!("{form} → {answer}"));
        }
    }
    let mut keys = repl("");
    keys.write("bin(1)×2^300").act(Action::Equals);
    assert_eq!(last_form(&keys), None, "more than 200 digits");

    // The next line goes on from the ordinary number.
    let keys = repl("1000 to hex\n+1\n");
    assert_eq!(keys.last(), "ans+1 → 1001");
    assert_eq!(last_form(&keys), None);
}

#[test]
fn the_shown_answer_has_its_base() {
    for mode in [Mode::Repl, Mode::Standard, Mode::Scientific] {
        let mut keys = repl("");
        keys.act(Action::Mode(mode)).type_in("2×hex(FF)");
        // The value of the bracket that was just closed is shown.
        assert_eq!(keys.0.in_base(), None, "{mode:?}");
        keys.type_in("+1");
        assert_eq!(keys.preview(), "511");
        assert_eq!(keys.0.in_base().as_deref(), Some("hex(1FF)"), "{mode:?}");
        keys.write("10 to hex");
        assert_eq!(keys.0.in_base().as_deref(), Some("hex(A)"), "{mode:?}");
        keys.act(Action::Equals);
        let form = (mode != Mode::Repl).then_some("hex(A)");
        assert_eq!(keys.0.in_base().as_deref(), form, "{mode:?}");
    }
}

#[test]
fn what_has_no_form_is_explained() {
    for (line, message, part) in [
        (
            "1÷3 to hex",
            "Only a whole number can be shown in hex",
            "to hex",
        ),
        (
            "√2 to bin",
            "Only a whole number can be shown in binary",
            "to bin",
        ),
        (
            "x to oct",
            "Only a whole number can be shown in octal",
            "to oct",
        ),
        (
            "2^300 to bin",
            "The answer is too long to show in binary",
            "to bin",
        ),
        (
            "2^30000 to bin",
            "The answer is too long to show in binary",
            "to bin",
        ),
        ("a=255 to hex", "A definition cannot have to hex", "to hex"),
        ("f(x)=x to oct", "A definition cannot have to oct", "to oct"),
        ("1+ to hex", "Something is missing at the end", ""),
        // What is wrong in the line comes first.
        ("1÷0 to hex", "Cannot divide by zero", "0"),
    ] {
        let found = mistake(&mut repl(""), line);
        assert_eq!(found, (message.into(), part.into()), "{line}");
    }
    let mut keys = repl("");
    keys.act(Action::Mode(Mode::Converter));
    let found = mistake(&mut keys, "5 to hex");
    let message = "The converter cannot show hex";
    assert_eq!(found, (message.into(), "to hex".into()));
}

#[test]
fn to_hex_goes_on_from_the_answer() {
    for mode in [Mode::Repl, Mode::Standard, Mode::Scientific] {
        let mut keys = repl("1000\n");
        keys.act(Action::Mode(mode)).type_in("to hex");
        assert_eq!(keys.line(), "ans to hex", "{mode:?}");
        keys.act(Action::Equals);
        assert_eq!(last_form(&keys).as_deref(), Some("hex(3E8)"));
    }
    // A phone or the clipboard sends it at once.
    let mut keys = repl("1000\n");
    keys.write("to hex");
    assert_eq!(keys.line(), "ans to hex");
    keys.act(Action::Edit(Clear)).act(Action::Edit(Write {
        text: "to ".into(),
        anchor: 3,
        cursor: 3,
    }));
    assert_eq!(keys.line(), "ans to ");

    // There is no answer, or `to` is a variable.
    assert_eq!(repl("to hex").line(), "to hex");
    assert_eq!(repl("to=5\nto hex").line(), "to hex");
    // It is in front of a line that was there.
    let mut keys = repl("1\n2to 3");
    keys.act(Action::Edit(Select {
        anchor: 0,
        cursor: 1,
    }));
    keys.act(Action::Edit(Delete));
    assert_eq!(keys.line(), "to 3");
}

#[test]
fn to_is_still_a_name() {
    let mut keys = repl("to=5\n");
    for (line, answer, form) in [
        ("to+1", "6", None),
        ("2to", "10", None),
        ("to to hex", "5", Some("hex(5)")),
    ] {
        keys.type_in(line).act(Action::Equals);
        assert_eq!(keys.last(), format!("{line} → {answer}"));
        assert_eq!(last_form(&keys).as_deref(), form);
    }
}

#[test]
fn bases_complete_after_to() {
    for (line, name, completed) in [
        ("1000 to he", "hex", "1000 to hex"),
        ("5 to bi", "bin", "5 to bin"),
    ] {
        let mut keys = repl(line);
        let found = keys.0.suggestions();
        assert_eq!((found.len(), &*found[0].name), (1, name));
        assert!(found[0].forms.is_empty());
        keys.act(Action::Edit(found[0].edit()));
        assert_eq!(keys.line(), completed);
    }
    // Here it is a name like any other.
    let edit = repl("5 two he").0.suggestions()[0].edit();
    let mut keys = repl("5 two he");
    keys.act(Action::Edit(edit));
    assert_eq!(keys.line(), "5 two hex(");
}
