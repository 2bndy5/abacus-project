//! Functions that the library is told about.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{
    Error, ErrorKind, Expr, Function, Limits, Names, Settings, TypedView, Undefined, parse,
    parse_with,
};
use std::time::{Duration, Instant};

/// A name, its parameters and its formula.
type Definition<'a> = (&'a str, &'a [&'a str], &'a str);

const F: Definition<'_> = ("f", &["x"], "a*x^2+1");

fn expr_within(
    functions: &[Definition<'_>],
    values: &[(&str, &str)],
    text: &str,
    limits: &Limits,
) -> Result<Expr, Error> {
    let known: Vec<_> = functions.iter().map(|one| (one.0, one.1.len())).collect();
    let settings = Settings {
        limits: limits.clone(),
        ..Settings::default()
    };
    let bodies = functions.iter().map(|(name, parameters, body)| {
        let parameters = parameters.iter().map(ToString::to_string).collect();
        let body = parse_with(body, limits, &known).unwrap();
        (*name, Function::new(parameters, body))
    });
    let bodies: Vec<_> = bodies.collect();
    let bodies: Vec<_> = bodies.iter().map(|(name, body)| (*name, body)).collect();
    let read = |text| parse(text, limits).unwrap().tidy(&settings).unwrap();
    let values: Vec<_> = values
        .iter()
        .map(|(name, text)| (*name, read(text)))
        .collect();
    let values: Vec<_> = values.iter().map(|(name, value)| (*name, value)).collect();
    let names = Names {
        values: &values,
        functions: &bodies,
    };
    parse_with(text, limits, &known)?.tidy_using(&settings, &names)
}

fn value(
    functions: &[Definition<'_>],
    values: &[(&str, &str)],
    text: &str,
) -> Result<String, Error> {
    expr_within(functions, values, text, &Limits::DEFAULT).map(|expr| expr.to_string())
}

#[test]
fn a_function_uses_its_arguments_and_other_names() {
    let five = ("a", "5");
    assert_eq!(value(&[F], &[five], "f(3)+a").unwrap(), "51");
    // What is in the brackets, and not the variable of that name.
    assert_eq!(value(&[F], &[five, ("x", "9")], "f(2)*x").unwrap(), "189");
    let h: Definition<'_> = ("h", &["x", "y"], "x-y");
    assert_eq!(value(&[h], &[], "h(h(5,1),1)").unwrap(), "3");
    assert_eq!(value(&[h], &[], "h (5, 1)2").unwrap(), "8");
    let letters = value(&[], &[], "a*y^2+1").unwrap();
    assert_eq!(value(&[F], &[], "f(y)").unwrap(), letters);
    // The `x` of the function that calls another is not that of the other.
    let g: Definition<'_> = ("g", &["y"], "x+y");
    let k: Definition<'_> = ("k", &["x"], "g(1)*x");
    assert_eq!(value(&[g, k], &[("x", "9")], "k(2)").unwrap(), "20");
}

#[test]
fn arguments_are_filled_in_first() {
    let q: Definition<'_> = ("q", &["x"], "x/x");
    let r: Definition<'_> = ("r", &["x"], "q(x-1)");
    assert_eq!(value(&[q], &[], "q(3)").unwrap(), "1");
    for (text, span) in [("2+q(0)", 2..6), ("2+r(1)", 2..6), ("q(3)+q(1/0)", 9..10)] {
        let error = value(&[q, r], &[], text).unwrap_err();
        let kind = ErrorKind::Undefined(Undefined::DivisionByZero);
        assert_eq!((error.kind(), error.span()), (&kind, Some(span)), "{text}");
    }
}

#[test]
fn a_wrong_call_is_an_error() {
    let wrong = |found| ErrorKind::WrongCount {
        function: "f".into(),
        expected: 1,
        found,
    };
    for (text, kind, span) in [
        ("f(1,2)", wrong(2), 0..6),
        ("1+f()", wrong(0), 2..5),
        ("f+1", ErrorKind::MissingArguments("f".into()), 0..1),
        ("g(1)", ErrorKind::UnknownFunction("g".into()), 0..1),
    ] {
        let error = value(&[F], &[], text).unwrap_err();
        assert_eq!((error.kind(), error.span()), (&kind, Some(span)), "{text}");
    }
    // Read with a function that is gone when it is calculated.
    let typed = parse_with("1+f(2)", &Limits::DEFAULT, &[("f", 1)]).unwrap();
    let error = typed.tidy(&Settings::default()).unwrap_err();
    let kind = ErrorKind::UnknownFunction("f".into());
    assert_eq!((error.kind(), error.span()), (&kind, Some(2..6)));
    // What the library has itself stays as it is.
    let typed = parse_with("sin(1)", &Limits::DEFAULT, &[("sin", 2)]).unwrap();
    assert!(matches!(typed.view(), TypedView::Call(..)));
}

#[test]
fn calls_cannot_go_on_forever() {
    let started = Instant::now();
    let names: Vec<_> = (0..=40).map(|number| format!("f{number}")).collect();
    let bodies: Vec<_> = (0..=40)
        .map(|number: usize| match number.checked_sub(1) {
            Some(before) => format!("f{before}(x)+f{before}(x)"),
            None => "x".into(),
        })
        .collect();
    let chain: Vec<Definition<'_>> = (names.iter().zip(&bodies))
        .map(|(name, body)| (name.as_str(), &["x"][..], body.as_str()))
        .collect();
    let forever: Definition<'_> = ("f", &["x"], "f(x)");
    for limits in [Limits::DEFAULT, Limits::SMALL] {
        for (functions, text) in [(&chain[..], "f40(1)"), (&[forever], "f(1)")] {
            let error = expr_within(functions, &[], text, &limits).unwrap_err();
            assert_eq!(*error.kind(), ErrorKind::TooLarge, "{text}");
            assert_eq!(error.span(), Some(0..text.len()));
        }
        assert!(expr_within(&chain, &[], "f4(1)", &limits).is_ok());
    }
    assert!(started.elapsed() < Duration::from_secs(5));
}
