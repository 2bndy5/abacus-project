//! Calculating a line.

use super::{
    Answer, Converted, DecimalText, Meaning, Mistake, Own, Pair, RateTable,
    bases::{self, Target},
    line, names, units,
    worker::is_unwanted,
};
use abacus_cas::{
    AngleUnit, Error, ErrorKind, Expr, Function, Limits, Names, Radix, Settings, Undefined, parse,
    parse_with,
};
use std::sync::Arc;

/// Exact forms longer than this are left out when there is a decimal to show instead.
const LONGEST_EXACT: usize = 200;

/// A line to calculate.
#[derive(Clone, Debug)]
pub struct Job {
    /// Newer jobs have higher numbers.
    pub id: u64,
    /// The text.
    pub line: String,
    /// The values of `ans` and of recalled memory.
    pub known: Vec<Known>,
    /// The variables and functions of the user that the line needs, also through functions.
    pub own: Vec<Own>,
    /// The unit of angles.
    pub angle: AngleUnit,
    /// How many digits decimals get.
    pub digits: usize,
    /// The answer, if only the units or the digits are new.
    pub answer: Option<Answer>,
    /// Whether that answer has to be written with other digits.
    pub has_new_digits: bool,
    /// The units to convert the answer between.
    pub pair: Option<Pair>,
    /// Whether a value that cannot be converted is a mistake.
    pub must_convert: bool,
    /// The exchange rates, if there are any. Only currencies need them.
    pub table: Option<Arc<RateTable>>,
    /// Whether `=` was pressed. A preview has stricter limits, so that it stays quick.
    pub is_final: bool,
}

/// A name with an exact value.
#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    /// The name.
    pub name: String,
    /// The value.
    pub value: Value,
}

/// An exact value.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    /// The value.
    pub expr: Expr,
    /// Whether it came from decimals, so that its decimal form is the one to show first.
    pub is_decimal: bool,
}

/// What came of a [`Job`].
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The number of the job.
    pub id: u64,
    /// The answer, or why there is none.
    pub result: Result<Answer, Mistake>,
    /// The answer in other units, if the job asked for it.
    pub converted: Option<Converted>,
    /// What the line defined, if `=` was pressed.
    pub defined: Option<Own>,
}

/// Calculates a line. This can take a second or so, and needs about 300 KB of stack.
pub fn calculate(job: &Job) -> Outcome {
    let (result, converted) = match answer(job) {
        Ok((answer, converted)) => (Ok(answer), converted),
        Err(mistake) => (Err(mistake), None),
    };
    let defined = result.as_ref().ok().filter(|_| job.is_final);
    let defined = defined.and_then(|answer| defined_by(job, answer));
    Outcome {
        id: job.id,
        result,
        converted,
        defined,
    }
}

/// What a line without mistakes defines.
fn defined_by(job: &Job, answer: &Answer) -> Option<Own> {
    let line = &job.line;
    let definition = names::definition(line)?.ok()?;
    let body = line[definition.body].trim();
    let meaning = match definition.parameters {
        Some(parameters) => Meaning::Function {
            body: closed(&names::with_plain_calls(body, &parameters, &job.own)),
            parameters,
        },
        None => Meaning::Value(answer.clone()),
    };
    Some(Own {
        name: definition.name,
        meaning,
    })
}

/// A formula with the brackets that are missing at its end.
fn closed(text: &str) -> String {
    format!("{text}{}", ")".repeat(line::open_brackets(text)))
}

fn answer(job: &Job) -> Result<(Answer, Option<Converted>), Mistake> {
    // The web version calculates between two frames.
    let limits = if job.is_final && !cfg!(target_arch = "wasm32") {
        Limits::DEFAULT
    } else {
        Limits::SMALL
    };
    let limits = Limits {
        should_stop: is_unwanted,
        ..limits
    };
    let settings = Settings {
        angle: job.angle,
        limits,
    };
    let limits = &settings.limits;
    let definition = names::definition(&job.line).transpose()?;
    let target = bases::target(&job.line);
    if let Some(Target { radix, span }) = &target {
        let name = radix.name();
        let message = if definition.is_some() {
            format!("A definition cannot have to {name}")
        } else if job.must_convert {
            format!("The converter cannot show {}", radix.adjective())
        } else {
            String::new()
        };
        if !message.is_empty() {
            return Err(Mistake {
                message,
                span: Some(span.clone()),
            });
        }
    }
    let start = (definition.as_ref()).map_or(0, |definition| definition.body.start);
    let parameters = definition.and_then(|definition| definition.parameters);
    let in_line = |error: Error| {
        let length = job.line.len();
        let span = error.span();
        let span = span.map(|span| start + span.start..start + span.end);
        Mistake {
            message: explain(error.kind()),
            // Brackets that were filled in are not in the line.
            span: span.map(|span| span.start.min(length)..span.end.min(length)),
        }
    };

    // A formula is shown with its names, and has no units.
    let is_formula = parameters.is_some();
    let convert = |expr: &Expr| {
        let pair = job.pair.filter(|_| !is_formula);
        let converted = pair.map(|pair| {
            let result = units::convert(
                expr,
                pair,
                job.table.as_deref(),
                job.angle,
                job.digits,
                limits,
            );
            result.map_err(|mistake| Mistake {
                span: mistake.span.or(Some(0..job.line.len())),
                ..mistake
            })
        });
        match converted {
            Some(Err(mistake)) if job.must_convert => Err(mistake),
            converted => Ok(converted.and_then(Result::ok)),
        }
    };
    if let Some(answer) = &job.answer {
        let rewritten = job.has_new_digits.then(|| {
            let value = answer.value();
            both_forms(value, answer.angle, job.digits, limits).ok()
        });
        let rewritten = rewritten.flatten();
        let converted = convert(&answer.expr)?;
        return Ok((rewritten.unwrap_or_else(|| answer.clone()), converted));
    }

    let names = names::used(&job.line);
    let is_known = |name: &str| job.known.iter().any(|known| known.name == name);
    if parameters.is_none()
        && let Some((_, span)) = names.iter().find(|(name, _)| *name == "ans")
        && !is_known("ans")
    {
        return Err(Mistake {
            message: "There is no earlier answer yet".into(),
            span: Some(span.clone()),
        });
    }
    let used = |known: &&Known| names.iter().any(|(name, _)| *name == known.name);
    let known: Vec<_> = job.known.iter().filter(used).collect();
    names::check(&job.line, &job.own, is_known)?;

    let variables = job.own.iter().filter(|_| !is_formula);
    let variables: Vec<_> = variables
        .filter_map(|own| match &own.meaning {
            Meaning::Value(answer) => Some((own.name.as_str(), answer)),
            Meaning::Function { .. } => None,
        })
        .collect();
    // What was typed with the line comes first.
    let values = known
        .iter()
        .map(|known| (known.name.as_str(), &known.value.expr));
    let values: Vec<_> = values
        .chain(variables.iter().map(|(name, answer)| (*name, &answer.expr)))
        .collect();

    let signatures: Vec<_> = (job.own.iter())
        .filter(|own| own.takes() > 0 && !known.iter().any(|known| known.name == own.name))
        .map(|own| (own.name.as_str(), own.takes()))
        .collect();
    let read = |text: &str, parameters: &[String]| {
        let is_free = |(name, _): &&(&str, usize)| !parameters.iter().any(|one| one == name);
        let signatures: Vec<_> = signatures.iter().filter(is_free).copied().collect();
        parse_with(&closed(text), limits, &signatures)
    };
    let mut functions = Vec::new();
    for own in &job.own {
        let Meaning::Function { parameters, body } = &own.meaning else {
            continue;
        };
        let body = read(body, parameters).map_err(|error| Mistake {
            message: format!("In {}: {}", own.name, explain(error.kind())),
            span: Some(start..job.line.len()),
        })?;
        functions.push((own.name.as_str(), Function::new(parameters.clone(), body)));
    }
    let functions: Vec<_> = functions.iter().map(|(name, one)| (*name, one)).collect();

    let typed = read(
        &bases::without_target(&job.line)[start..],
        parameters.as_deref().unwrap_or_default(),
    );
    let typed = typed.map_err(in_line)?;
    let meanings = Names {
        values: &values,
        functions: &functions,
    };
    let expr = typed.tidy_using(&settings, &meanings).map_err(in_line)?;
    let is_decimal = typed.has_decimal()
        || known.iter().any(|known| known.value.is_decimal)
        || variables.iter().any(|(_, answer)| answer.decimal_first)
        || functions.iter().any(|(_, one)| one.body().has_decimal());
    let value = Value { expr, is_decimal };
    let converted = convert(&value.expr);
    // A value that has no decimal at all is explained as such.
    let answer = both_forms(value, job.angle, job.digits, limits).map_err(in_line)?;
    if let Some(target) = target {
        bases::check(&target, &answer)?;
    }
    Ok((answer, converted?))
}

/// Writes a value in its exact and decimal forms.
pub(super) fn both_forms(
    value: Value,
    angle: AngleUnit,
    digits: usize,
    limits: &Limits,
) -> Result<Answer, Error> {
    let decimal = decimal_form(&value.expr, digits, limits);
    with_decimal(value, angle, decimal, limits)
}

/// Adds both forms to a value, if its decimal form is more than out of reach.
pub(super) fn with_decimal(
    value: Value,
    angle: AngleUnit,
    decimal: Result<DecimalText, Error>,
    limits: &Limits,
) -> Result<Answer, Error> {
    let decimal = match decimal {
        Ok(decimal) => Some(decimal),
        Err(error) if matches!(error.kind(), ErrorKind::Undefined(_)) => return Err(error),
        // It has unknowns, or no decimal within the limits.
        Err(_) => None,
    };
    written(value, angle, decimal, limits)
}

/// Writes a value as a decimal number.
pub(super) fn decimal_form(
    expr: &Expr,
    digits: usize,
    limits: &Limits,
) -> Result<DecimalText, Error> {
    let text = expr.approx(digits, &[], limits)?.to_string();
    let read = parse(&text, limits).and_then(|typed| typed.tidy(&Settings::default()));
    let rounded = read.ok().as_ref() != Some(expr);
    Ok(DecimalText { text, rounded })
}

/// Adds the exact form to a value with a known decimal form.
pub(super) fn written(
    value: Value,
    angle: AngleUnit,
    decimal: Option<DecimalText>,
    limits: &Limits,
) -> Result<Answer, Error> {
    let exact = value.expr.for_angles(angle, limits);
    let exact = match exact.map(|exact| exact.to_string()) {
        Ok(text) if text.len() > LONGEST_EXACT && decimal.is_some() => None,
        Ok(text) => Some(text),
        Err(_) if decimal.is_some() => None,
        Err(error) => return Err(error),
    };
    let drawn = exact.as_ref().and_then(|text| parse(text, limits).ok());
    Ok(Answer {
        expr: value.expr,
        angle,
        exact,
        drawn,
        decimal,
        decimal_first: value.is_decimal,
    })
}

/// Says what went wrong in plain words.
pub(super) fn explain(kind: &ErrorKind) -> String {
    match kind {
        ErrorKind::Syntax(message) => match *message {
            "expected a value, but the input ended" => "Something is missing at the end",
            "expected a value here" => "A value is missing here",
            "expected `)`" => "A closing bracket is missing here",
            "there is no matching `(`" => "This bracket has no partner",
            "unexpected character" => "This character has no meaning here",
            "unexpected symbol" => "This sign has no meaning here",
            "two numbers in a row need an operator" => "Two numbers in a row need a sign between",
            "a decimal point needs a digit" => "A decimal point needs a digit",
            "a number can only have one decimal point" => "A number has one decimal point at most",
            "digits are missing" => "Digits are missing here",
            message => message,
        }
        .into(),
        ErrorKind::MissingParentheses(name) => format!("Write {name} with brackets: {name}(…)"),
        ErrorKind::MissingArguments(name) => format!("Write {name} with brackets: {name}(…)"),
        ErrorKind::WrongCount {
            function,
            expected,
            found,
        } => {
            let values = if *expected == 1 { "value" } else { "values" };
            match found {
                0 => format!("{function} takes {expected} {values}"),
                _ => format!("{function} takes {expected} {values}, not {found}"),
            }
        }
        ErrorKind::UnknownFunction(name) => {
            format!("There is no function {name}. To multiply, write {name}×(…)")
        }
        ErrorKind::WrongArgumentCount {
            function,
            expected,
            found,
        } => {
            let values = if *expected == "1" { "value" } else { "values" };
            match found {
                0 => format!("{function} takes {expected} {values}"),
                _ => format!("{function} takes {expected} {values}, not {found}"),
            }
        }
        ErrorKind::WrongDigit { digit, radix } => {
            let article = if *radix == Radix::Octal { "an" } else { "a" };
            format!("{digit} is not {article} {} digit", radix.adjective())
        }
        ErrorKind::NotWhole(radix) => format!("Only whole numbers can be {}", radix.adjective()),
        ErrorKind::NeedsDigits(radix) => {
            let (kind, name) = (radix.adjective(), radix.name());
            format!(
                "Only {kind} digits can stand here. To show an answer in {kind}, end the line with to {name}"
            )
        }
        ErrorKind::Undefined(reason) => match reason {
            Undefined::DivisionByZero => "Cannot divide by zero".into(),
            Undefined::ZeroToZero => "0 to the power of 0 has no value".into(),
            Undefined::EvenRootOfNegative => "A negative number has no real root here".into(),
            Undefined::LogOfNonPositive => "A logarithm needs a number above 0".into(),
            Undefined::OutOfDomain("tan") => "tan has no value at this angle".into(),
            Undefined::OutOfDomain(name @ ("asin" | "acos")) => {
                format!("{name} needs a number from −1 to 1")
            }
            Undefined::OutOfDomain("acosh") => "acosh needs a number of 1 or more".into(),
            // It grows without end towards both.
            Undefined::OutOfDomain("atanh") => "atanh needs a number between −1 and 1".into(),
            Undefined::OutOfDomain("^") => "A negative number has no real power here".into(),
            Undefined::OutOfDomain(name) => format!("{name} has no value here"),
            Undefined::NeedsInteger("!") => "! needs a whole number that is not negative".into(),
            Undefined::NeedsInteger(name) => format!("{name} needs whole numbers"),
            other => other.to_string(),
        },
        ErrorKind::TooLarge => "The result is too large".into(),
        other => other.to_string(),
    }
}
