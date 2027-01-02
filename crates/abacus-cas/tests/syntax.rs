//! What text means, before any math happens.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{ErrorKind, Limits, ProductOp, Sign, Typed, TypedView, parse};

/// Writes a parsed expression in prefix form, such as `(+ 1 2)`.
fn shape(typed: &Typed) -> String {
    let join = |parts: Vec<String>| format!("({})", parts.join(" "));
    match typed.view() {
        TypedView::Number(n) => n.to_string(),
        TypedView::Constant(c) => c.name().into(),
        TypedView::Variable(name) => name.clone(),
        TypedView::Group(inner) => join(vec!["group".into(), shape(inner)]),
        TypedView::Negate(inner) => join(vec!["neg".into(), shape(inner)]),
        TypedView::Factorial(inner) => join(vec!["!".into(), shape(inner)]),
        TypedView::Percent(inner) => join(vec!["%".into(), shape(inner)]),
        TypedView::Power(base, exponent) => join(vec!["^".into(), shape(base), shape(exponent)]),
        TypedView::Sum(terms) => {
            let mut parts = vec!["+".into()];
            parts.extend(terms.iter().map(|(sign, t)| match sign {
                Sign::Plus => shape(t),
                Sign::Minus => format!("(- {})", shape(t)),
            }));
            join(parts)
        }
        TypedView::Product(factors) => {
            let mut parts = vec!["*".into()];
            parts.extend(factors.iter().map(|(op, f)| match op {
                ProductOp::Times => shape(f),
                ProductOp::Divide => format!("(/ {})", shape(f)),
            }));
            join(parts)
        }
        TypedView::Apply(name, args) => {
            let parts = args.iter().map(shape);
            join([name.clone()].into_iter().chain(parts).collect())
        }
        TypedView::Call(function, args) => {
            let mut parts = vec![function.name().to_string()];
            parts.extend(args.iter().map(shape));
            join(parts)
        }
    }
}

#[track_caller]
fn reads_as(text: &str, expected: &str) {
    match parse(text, &Limits::DEFAULT) {
        Ok(typed) => assert_eq!(shape(&typed), expected, "{text}"),
        Err(error) => panic!("{text}: {error} at {:?}", error.span()),
    }
}

#[test]
fn precedence_and_grouping() {
    for (text, expected) in [
        ("-x^2", "(neg (^ x 2))"),
        ("2^3^2", "(^ 2 (^ 3 2))"),
        ("2^-3", "(^ 2 (neg 3))"),
        ("2^-x^2", "(^ 2 (neg (^ x 2)))"),
        ("3!^2", "(^ (! 3) 2)"),
        ("3!%", "(% (! 3))"),
        ("2^5%", "(^ 2 (% 5))"),
        ("√4%", "(% (sqrt 4))"),
        ("5%x", "(* (% 5) x)"),
        ("a-b+c", "(+ a (- b) c)"),
        ("-2*3", "(* (neg 2) 3)"),
        ("2*-3", "(* 2 (neg 3))"),
        ("((x))", "(group (group x))"),
    ] {
        reads_as(text, expected);
    }
}

#[test]
fn implied_multiplication() {
    for (text, expected) in [
        ("1/2x", "(* 1 (/ 2) x)"),
        ("2(x+1)", "(* 2 (group (+ x 1)))"),
        ("(a)(b)", "(* (group a) (group b))"),
        ("x y", "(* x y)"),
        ("xy", "xy"),
        ("2x^2", "(* 2 (^ x 2))"),
        ("x (y+1)", "(* x (group (+ y 1)))"),
        ("pi(x+1)", "(* pi (group (+ x 1)))"),
        ("2sin(x)", "(* 2 (sin x))"),
    ] {
        reads_as(text, expected);
    }
}

#[test]
fn numbers_and_the_letter_e() {
    for (text, expected) in [
        ("2e3", "2000"),
        ("2E3", "2000"),
        ("2e-3", "1/500"),
        ("2e", "(* 2 e)"),
        ("2e-x", "(+ (* 2 e) (- x))"),
        ("2e^x", "(* 2 (^ e x))"),
        (".5+5.", "(+ 1/2 5)"),
        ("2e3x", "(* 2000 x)"),
    ] {
        reads_as(text, expected);
    }
}

#[test]
fn calculator_symbols() {
    for (text, expected) in [
        ("√2x", "(* (sqrt 2) x)"),
        ("√(x+1)", "(sqrt (group (+ x 1)))"),
        ("√√x", "(sqrt (sqrt x))"),
        ("√x^2", "(^ (sqrt x) 2)"),
        ("2×3÷4−π", "(+ (* 2 3 (/ 4)) (- pi))"),
        ("2·3", "(* 2 3)"),
        ("2πr", "(* 2 pi r)"),
        ("log(8, 2)", "(log 8 2)"),
        ("sin (x)", "(sin x)"),
    ] {
        reads_as(text, expected);
    }
}

#[track_caller]
fn fails(text: &str, span: std::ops::Range<usize>) -> ErrorKind {
    let error = parse(text, &Limits::DEFAULT).unwrap_err();
    assert_eq!(error.span(), Some(span), "{text}: {error}");
    error.kind().clone()
}

#[test]
fn syntax_errors_point_at_the_problem() {
    for (text, span) in [
        ("", 0..0),
        ("   ", 3..3),
        ("2+", 2..2),
        ("(1", 2..2),
        ("1)", 1..2),
        ("()", 1..2),
        ("1.2.3", 3..4),
        ("2 3", 2..3),
        (".", 0..1),
        (".e5", 0..1),
        ("x.e3", 1..2),
        ("2+é", 2..4),
        ("1,2", 1..2),
        ("|x|", 0..1),
    ] {
        assert!(
            matches!(fails(text, span.clone()), ErrorKind::Syntax(_)),
            "{text}"
        );
        assert!(text.get(span).is_some());
    }
}

#[test]
fn function_mistakes_name_the_function() {
    assert_eq!(fails("sin 30", 0..3), ErrorKind::MissingParentheses("sin"));
    assert_eq!(
        fails("x(y+1)", 0..1),
        ErrorKind::UnknownFunction("x".into())
    );
    let message = parse("x(y+1)", &Limits::DEFAULT).unwrap_err().to_string();
    assert!(message.contains("x*("), "{message}");
    for (text, function, expected, found) in [
        ("root(8)", "root", "2", 1),
        ("log(1,2,3)", "log", "1 or 2", 3),
        ("sin()", "sin", "1", 0),
    ] {
        let kind = ErrorKind::WrongArgumentCount {
            function,
            expected,
            found,
        };
        assert_eq!(fails(text, 0..text.len()), kind);
    }
}

#[test]
fn spans_cover_the_source_of_each_part() {
    let typed = parse(" 1 + (x*2) ", &Limits::DEFAULT).unwrap();
    assert_eq!(typed.span(), 1..10);
    let TypedView::Sum(terms) = typed.view() else {
        panic!("not a sum")
    };
    assert_eq!(terms[1].1.span(), 5..10);
}

#[test]
fn decimals_are_noticed() {
    for (text, expected) in [
        ("1.0", true),
        ("x+0.5", true),
        ("2e3", true),
        ("1", false),
        ("2e", false),
    ] {
        assert_eq!(
            parse(text, &Limits::DEFAULT).unwrap().has_decimal(),
            expected,
            "{text}"
        );
    }
}

#[test]
fn deep_nesting_is_refused_and_long_sums_are_not() {
    let many = 10_000;
    for text in [
        "(".repeat(many),
        "-".repeat(many),
        format!("1{}", "!".repeat(many)),
        "√".repeat(many),
        "2^".repeat(many),
        "sin(".repeat(many),
        "x ".repeat(30_000),
    ] {
        assert_eq!(
            parse(&text, &Limits::DEFAULT).unwrap_err().kind(),
            &ErrorKind::TooLarge
        );
    }
    let typed = parse(&vec!["1"; many].join("+"), &Limits::DEFAULT).unwrap();
    let TypedView::Sum(terms) = typed.view() else {
        panic!("not a sum")
    };
    assert_eq!(terms.len(), many);
}
