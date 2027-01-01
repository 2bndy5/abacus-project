//! The names that complete what is being typed.

use super::{Edit, Known, Line};
use abacus_cas::{Builtin, Constant};

/// A name that can complete what is being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// The name.
    pub name: &'static str,
    /// The ways to write a function. A constant has none.
    pub forms: &'static [&'static str],
    /// What a constant is, as a decimal or as its answer was shown.
    pub value: Option<String>,
    /// What it means.
    pub help: &'static str,
    /// Whether it is there already, so that completing it would change nothing.
    pub is_typed: bool,
}

/// The names that start with the letters before the cursor or contain them, the best first.
/// `value_of` finds what a known value was shown as.
pub(super) fn suggestions(
    line: &Line,
    known: &[Known],
    value_of: impl Fn(&Known) -> Option<String>,
) -> Vec<Suggestion> {
    let Some(letters) = line.letters().map(str::to_ascii_lowercase) else {
        return Vec::new();
    };
    let constant = |name, value, help| Suggestion {
        name,
        forms: &[],
        value,
        help,
        is_typed: false,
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
        forms: function.forms(),
        ..constant(function.name(), None, function.help())
    });
    let all = constants.chain(ans).chain(functions);
    let mut found: Vec<_> = all.filter(|one| one.name.contains(&letters)).collect();
    // The shorter name is the more likely one. The exact one is the shortest that starts so.
    found.sort_by_key(|one| (!one.name.starts_with(&letters), one.name.len()));
    for one in &mut found {
        let mut completed = line.clone();
        completed.edit(&Edit::Complete(one.name));
        one.is_typed = completed.text() == line.text();
    }
    found
}
