//! The names that complete what is being typed.

use super::{Edit, Known, Line, Meaning, Own};
use abacus_cas::{Builtin, Constant, Radix};
use std::borrow::Cow;

/// A name that can complete what is being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// The name.
    pub name: Cow<'static, str>,
    /// The ways to write a function. A constant has none.
    pub forms: Vec<Cow<'static, str>>,
    /// What a constant is, as a decimal or as its answer was shown.
    pub value: Option<String>,
    /// What it means. For a function of the user, its formula.
    pub help: Cow<'static, str>,
    /// Whether it is there already, so that completing it would change nothing.
    pub is_typed: bool,
    /// How many values a name of the user takes.
    takes: Option<usize>,
}

impl Suggestion {
    /// Puts the name in place of the letters.
    pub fn edit(&self) -> Edit {
        match (self.takes, &self.name) {
            (None, Cow::Borrowed(name)) => Edit::Complete(name),
            (takes, name) => Edit::CompleteOwn {
                name: name.to_string(),
                takes: takes.unwrap_or(0),
            },
        }
    }
}

/// What `to hex` and the like do.
fn shown_in(radix: Radix) -> &'static str {
    match radix {
        Radix::Hex => "Shows the answer in hex",
        Radix::Binary => "Shows the answer in binary",
        Radix::Octal => "Shows the answer in octal",
    }
}

/// The names that start with the letters before the cursor or contain them, the best first.
/// `value_of` finds what a known value was shown as.
pub(super) fn suggestions(
    line: &Line,
    known: &[Known],
    own: &[Own],
    value_of: impl Fn(&Known) -> Option<String>,
) -> Vec<Suggestion> {
    let Some(typed) = line.letters() else {
        return Vec::new();
    };
    let letters = typed.to_ascii_lowercase();
    let constant = |name: &'static str, value, help: &'static str| Suggestion {
        name: name.into(),
        forms: Vec::new(),
        value,
        help: help.into(),
        is_typed: false,
        takes: None,
    };
    let constants = Constant::ALL.iter().map(|one| {
        let value = match one {
            Constant::Pi => "3.14159…",
            Constant::E => "2.71828…",
        };
        constant(one.name(), Some(value.into()), one.help())
    });
    let is_ans = |known: &&Known| known.name == "ans" && "ans".contains(&letters);
    let ans = known.iter().filter(is_ans);
    let ans = ans.map(|known| constant("ans", value_of(known), "The last answer"));
    let functions = Builtin::ALL.iter().map(|function| Suggestion {
        forms: function
            .forms()
            .iter()
            .map(|form| Cow::from(*form))
            .collect(),
        ..constant(function.name(), None, function.help())
    });
    let bases = Radix::ALL.iter().map(|radix| Suggestion {
        forms: vec![radix.form().into()],
        ..constant(radix.name(), None, radix.help())
    });
    if line.is_after_to() {
        let bases = Radix::ALL.iter();
        let bases = bases.filter(|radix| radix.name().starts_with(&letters));
        let mut bases: Vec<_> = bases
            .map(|radix| constant(radix.name(), None, shown_in(*radix)))
            .collect();
        for one in &mut bases {
            one.is_typed = one.name == letters;
        }
        return bases;
    }
    let own = own.iter().map(|own| {
        let (forms, value, help) = match &own.meaning {
            Meaning::Value(_) => (Vec::new(), Some(own.text()), "Your variable".into()),
            Meaning::Function { .. } => (vec![own.form().into()], None, own.text().into()),
        };
        Suggestion {
            name: own.name.clone().into(),
            forms,
            value,
            help,
            is_typed: false,
            takes: Some(own.takes()),
        }
    });
    let all = constants
        .chain(ans)
        .chain(functions)
        .chain(bases)
        .chain(own);
    let all = all.map(|one| (one.name.to_ascii_lowercase(), one));
    let mut found: Vec<_> = all.filter(|(name, _)| name.contains(&letters)).collect();
    // What was typed in full is meant, in the same case if there are several. Then come names that
    // start with it, so that `si` stays `sin` with a variable `mysine`. Of those that match equally
    // well, the user's own come first, and then the shorter ones, which are more likely.
    found.sort_by_key(|(name, one)| {
        let starts = name.starts_with(&letters);
        let is_other = (one.name != typed, *name != letters);
        (is_other, !starts, one.takes.is_none(), name.len())
    });
    let mut found: Vec<_> = found.into_iter().map(|(_, one)| one).collect();
    for one in &mut found {
        let mut completed = line.clone();
        completed.edit(&one.edit());
        one.is_typed = completed.text() == line.text();
    }
    found
}
