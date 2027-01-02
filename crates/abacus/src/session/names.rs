//! Variables and functions of the user, and reading the lines that define them.

use super::line::{self, Kind, Line};
use super::{Answer, Mistake, bases};
use abacus_cas::{ErrorKind, Limits, parse};
use std::{collections::BTreeSet, ops::Range};

/// A name that the user gave, and what it stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    /// The name.
    pub name: String,
    /// What it stands for.
    pub meaning: Meaning,
}

/// What a name of the user stands for.
#[derive(Clone, Debug, PartialEq)]
pub enum Meaning {
    /// A value.
    Value(Answer),
    /// A formula.
    Function {
        /// The names in its brackets.
        parameters: Vec<String>,
        /// The formula as it was typed.
        body: String,
    },
}

impl Own {
    /// How it is written in a line: `a`, or `f(x, y)`.
    pub fn form(&self) -> String {
        match &self.meaning {
            Meaning::Value(_) => self.name.clone(),
            Meaning::Function { parameters, .. } => {
                format!("{}({})", self.name, parameters.join(", "))
            }
        }
    }

    /// What it stands for, as text that can be typed. A value has `…` if it was rounded.
    pub fn text(&self) -> String {
        match &self.meaning {
            Meaning::Value(answer) => answer.marked_text(),
            Meaning::Function { body, .. } => body.clone(),
        }
    }

    /// How many values it takes. A variable takes none.
    pub fn takes(&self) -> usize {
        match &self.meaning {
            Meaning::Value(_) => 0,
            Meaning::Function { parameters, .. } => parameters.len(),
        }
    }

    /// The names that its formula needs from elsewhere.
    fn needs(&self) -> Vec<&str> {
        match &self.meaning {
            Meaning::Value(_) => Vec::new(),
            Meaning::Function { parameters, body } => {
                let names = mentioned(body, parameters).into_iter();
                names.map(|(name, _)| name).collect()
            }
        }
    }
}

/// A line that gives something a name.
pub(super) struct Definition {
    pub name: String,
    /// The names in the brackets of a function.
    pub parameters: Option<Vec<String>>,
    /// Where the value or formula is.
    pub body: Range<usize>,
}

fn mistake(message: impl Into<String>, span: Range<usize>) -> Mistake {
    Mistake {
        message: message.into(),
        span: Some(span),
    }
}

/// What a line defines, or what is wrong with its left side. A line without `=` defines nothing.
pub(super) fn definition(text: &str) -> Option<Result<Definition, Mistake>> {
    let (left, _) = text.split_once('=')?;
    let body = left.len() + 1..text.len();
    Some(left_side(left).map(|(name, parameters)| Definition {
        name,
        parameters,
        body,
    }))
}

fn left_side(left: &str) -> Result<(String, Option<Vec<String>>), Mistake> {
    let tokens = line::tokens(left);
    let is_name = |kind| matches!(kind, Kind::Name | Kind::Constant);
    let (Some((kind, name)), Some((_, last))) = (tokens.first(), tokens.last()) else {
        return Err(mistake("Only a name can stand before =", 0..0));
    };
    let whole = name.start..last.end;
    let has_brackets = tokens.get(1).is_some_and(|(kind, _)| *kind == Kind::Open)
        && line::ends_with_first_bracket(&tokens[1..]);
    if !is_name(*kind) || (tokens.len() > 1 && !has_brackets) {
        return Err(mistake("Only a name can stand before =", whole));
    }
    let free = |range: &Range<usize>| {
        let name = &left[range.clone()];
        if is_taken(name) {
            let message = format!("{name} has a meaning already. Choose another name");
            return Err(mistake(message, range.clone()));
        }
        Ok(name.to_string())
    };
    let own_name = free(name)?;
    if !has_brackets {
        return Ok((own_name, None));
    }
    let inner = &tokens[2..tokens.len() - 1];
    let fits = |(place, token): (usize, &(Kind, _))| match place % 2 {
        0 => is_name(token.0),
        _ => token.0 == Kind::Comma,
    };
    if inner.len() % 2 == 0 || !inner.iter().enumerate().all(fits) {
        let brackets = tokens[1].1.start..whole.end;
        return Err(mistake("Only names can stand in these brackets", brackets));
    }
    let mut parameters = Vec::new();
    for (_, range) in inner.iter().step_by(2) {
        let name = free(range)?;
        if parameters.contains(&name) {
            return Err(mistake(format!("{name} is there twice"), range.clone()));
        }
        parameters.push(name);
    }
    Ok((own_name, Some(parameters)))
}

/// Whether a name belongs to a line, such as `ans` or the `m1` of a stored value. It keeps its
/// value there.
pub(super) fn is_of_line(name: &str) -> bool {
    let number = name.strip_prefix('m').unwrap_or_default();
    name == "ans" || (!number.is_empty() && number.bytes().all(|c| c.is_ascii_digit()))
}

/// Whether Abacus has a meaning for a name, so that the user cannot give it another.
pub(super) fn is_taken(name: &str) -> bool {
    // `2E3` is a number, so `E` and `E3` cannot be used after one.
    let is_exponent = (name.strip_prefix(['e', 'E']))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit()));
    // The signs `π` and `θ` are no names.
    is_of_line(name) || line::is_known(name) || is_exponent || !name.is_ascii()
}

/// Whether a line defines a function. Its answer is a formula then.
pub(super) fn defines_function(line: &str) -> bool {
    matches!(definition(line), Some(Ok(definition)) if definition.parameters.is_some())
}

/// Whether the user could have given a name this meaning, maybe with others that are gone by now.
pub(super) fn can_be(own: &Own) -> bool {
    let form = own.form();
    let is_form = left_side(&form).is_ok_and(|(name, parameters)| match &own.meaning {
        Meaning::Value(_) => name == own.name && parameters.is_none(),
        Meaning::Function {
            parameters: ours, ..
        } => name == own.name && parameters.as_ref() == Some(ours),
    });
    let Meaning::Function { parameters, body } = &own.meaning else {
        return is_form;
    };
    let needs = mentioned(body, parameters);
    let is_of_others = !needs.iter().any(|(name, _)| is_of_line(name));
    // Only what it means may depend on the other names.
    let is_readable = match parse(body, &Limits::DEFAULT) {
        Ok(_) => true,
        Err(error) => matches!(error.kind(), ErrorKind::UnknownFunction(_)),
    };
    is_form && is_of_others && is_readable
}

/// Whether `=` after the line would define something. `f(a)` asks for a value if it has one.
pub(super) fn can_define(line: &Line, own: &[Own]) -> bool {
    let (anchor, cursor) = line.selection();
    let text = line.text();
    if anchor != cursor || !text[cursor..].trim().is_empty() || text.contains('=') {
        return false;
    }
    let Ok((name, parameters)) = left_side(text) else {
        return false;
    };
    let is = |name: &str, is_function: bool| {
        let mut own = own.iter();
        own.any(|one| one.name == name && (one.takes() > 0) == is_function)
    };
    match parameters {
        Some(parameters) => !(is(&name, true) && parameters.iter().all(|name| is(name, false))),
        None => true,
    }
}

/// A formula without spaces between the functions of the user and their brackets. Without the
/// function, `f (x)` would be a multiplication.
pub(super) fn with_plain_calls(body: &str, parameters: &[String], own: &[Own]) -> String {
    let mut plain = String::new();
    let mut from = 0;
    for (name, range) in mentioned(body, parameters) {
        let rest = body[range.end..].trim_start();
        let is_function = own.iter().any(|one| one.name == name && one.takes() > 0);
        if is_function && rest.starts_with('(') {
            plain.push_str(&body[from..range.end]);
            from = body.len() - rest.len();
        }
    }
    plain + &body[from..]
}

/// The names in a formula, without its parameters.
fn mentioned<'a>(text: &'a str, parameters: &[String]) -> Vec<(&'a str, Range<usize>)> {
    let mut names = line::names(text);
    names.retain(|(name, _)| !parameters.iter().any(|parameter| parameter == name));
    names
}

/// The names that a line uses: for a definition, those of its value or formula.
pub(super) fn used(text: &str) -> Vec<(&str, Range<usize>)> {
    let text = bases::without_target(text);
    let Some(Ok(definition)) = definition(text) else {
        return line::names(text);
    };
    let start = definition.body.start;
    let parameters = definition.parameters.unwrap_or_default();
    let names = mentioned(&text[start..], &parameters).into_iter();
    names
        .map(|(name, range)| (name, range.start + start..range.end + start))
        .collect()
}

/// Which of the names of the user are needed for these, also through functions.
fn reach<'a>(names: impl Iterator<Item = &'a str>, own: &'a [Own]) -> Vec<&'a Own> {
    let mut next: Vec<&str> = names.collect();
    let mut is_found = vec![false; own.len()];
    while let Some(name) = next.pop() {
        if let Some(place) = own.iter().position(|one| one.name == name)
            && !std::mem::replace(&mut is_found[place], true)
        {
            next.extend(own[place].needs());
        }
    }
    let all = own.iter().zip(is_found);
    all.filter_map(|(one, is_found)| is_found.then_some(one))
        .collect()
}

/// The names of the user that a line needs, also through functions.
pub(super) fn reached(line: &str, own: &[Own]) -> Vec<Own> {
    let names = used(line).into_iter().map(|(name, _)| name);
    reach(names, own).into_iter().cloned().collect()
}

/// Checks the names of a line that is calculated with `own`. `has_value` knows the other names.
pub(super) fn check(
    text: &str,
    own: &[Own],
    has_value: impl Fn(&str) -> bool,
) -> Result<(), Mistake> {
    let mut names = used(text);
    // Each name once is enough, since a long line can use one thousands of times.
    let mut seen = BTreeSet::new();
    names.retain(|(name, _)| seen.insert(*name));
    let is_own = |name: &str| own.iter().any(|one| one.name == name);
    if let Some(Ok(definition)) = definition(text) {
        let Definition {
            name, parameters, ..
        } = &definition;
        for (used, span) in &names {
            let span = || span.clone();
            if parameters.is_some() {
                if is_of_line(used) {
                    return Err(mistake(format!("A formula cannot use {used}"), span()));
                }
                if used == name {
                    return Err(mistake(format!("{name} cannot use itself"), span()));
                }
                let through = reach([*used].into_iter(), own);
                if through
                    .iter()
                    .any(|one| one.needs().contains(&name.as_str()))
                {
                    let message = format!("{name} would use itself, through {used}");
                    return Err(mistake(message, span()));
                }
            }
            let is_call = text[span().end..].starts_with('(');
            if *used != "ans"
                && !is_own(used)
                && !has_value(used)
                && !line::is_known(used)
                && !is_call
            {
                return Err(mistake(format!("{used} has no value yet"), span()));
            }
        }
        // The formula is shown with its names, so each must mean one thing.
        let shown = own.iter().flat_map(|one| {
            let needs = one.needs().into_iter();
            needs.map(move |name| (name, one))
        });
        for (name, one) in shown {
            let parameters = parameters.iter().flatten();
            if let Some(place) = parameters.clone().position(|parameter| parameter == name) {
                let places = line::names(&text[..definition.body.start]);
                let message = format!("{name} has a meaning in {}. Choose another name", one.name);
                return Err(Mistake {
                    message,
                    span: places.get(place + 1).map(|(_, span)| span.clone()),
                });
            }
        }
    }
    for (name, span) in names {
        for one in reach([name].into_iter(), own) {
            let mut needs = one.needs().into_iter();
            if let Some(gone) = needs.find(|name| !is_own(name) && !line::is_known(name)) {
                let message = format!("{} uses {gone}, which is gone", one.name);
                return Err(mistake(message, span));
            }
        }
    }
    Ok(())
}
