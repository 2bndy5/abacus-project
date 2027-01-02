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
