//! What text means, before any math happens.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{
    ErrorKind, Limits, ProductOp, Radix, Settings, Sign, Typed, TypedView, parse, parse_with,
};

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

#[test]
fn numbers_in_other_bases_are_exact() {
    for (text, value) in [
        ("hex(FF)", "255"),
        ("hex(ff)+1", "256"),
        ("hex (FF)", "255"),
        ("bin(0101)", "5"),
        ("bin(0101 1010)", "90"),
        ("oct(17)", "15"),
        ("0xFf", "255"),
        ("0XFF", "255"),
        ("0b0101", "5"),
        ("0o17", "15"),
        ("0xFF_FF", "65535"),
        // An `E` is a digit here.
        ("0x1E+3", "33"),
        ("hex(1E)-3", "27"),
        ("-hex(FF)", "-255"),
        ("2hex(FF)", "510"),
        ("hex(2)hex(3)", "6"),
        ("hex(2)3", "6"),
        ("√hex(4)", "2"),
        ("(2)0x10", "32"),
        ("0x10^2", "256"),
        ("bin(101)!", "120"),
        ("hex(e)", "14"),
        ("hex(add)", "2781"),
        // This is 0 times `x`, as in a graph.
        ("0x+1", "1"),
        ("10x5", "10x5"),
    ] {
        let typed = parse(text, &Limits::DEFAULT).unwrap();
        let found = typed.tidy(&Settings::default()).unwrap();
        assert_eq!(found.to_string(), value, "{text}");
        assert!(!typed.has_decimal(), "{text}");
    }
    // A function of the caller does not replace them.
    let typed = parse_with("hex(10)", &Limits::DEFAULT, &[("hex", 1)]).unwrap();
    assert_eq!(shape(&typed), "16");
}

#[test]
fn mistakes_in_other_bases_have_a_place() {
    use ErrorKind::*;
    let wrong = |digit, radix| WrongDigit { digit, radix };
    for (text, kind, span) in [
        ("1+bin(12)", wrong('2', Radix::Binary), 7..8),
        ("0b12", wrong('2', Radix::Binary), 3..4),
        ("0b1e5", wrong('e', Radix::Binary), 3..4),
        ("oct(8)", wrong('8', Radix::Octal), 4..5),
        ("hex(G)", wrong('G', Radix::Hex), 4..5),
        ("hex(m1)", wrong('m', Radix::Hex), 4..5),
        ("0xG", wrong('G', Radix::Hex), 2..3),
        ("0xy", wrong('y', Radix::Hex), 2..3),
        ("hex()", Syntax("digits are missing"), 4..4),
        ("hex( )", Syntax("digits are missing"), 4..5),
        ("hex(_)", Syntax("digits are missing"), 4..5),
        ("0x_", Syntax("digits are missing"), 0..3),
        ("hex(F.8)", NotWhole(Radix::Hex), 4..7),
        ("0xF.8", NotWhole(Radix::Hex), 0..5),
        ("hex(ans)", NeedsDigits(Radix::Hex), 4..7),
        ("hex(1+2)", NeedsDigits(Radix::Hex), 4..7),
        ("hex(sin(3))+1", NeedsDigits(Radix::Hex), 4..10),
        ("hex(-5)", NeedsDigits(Radix::Hex), 4..6),
        ("hex(é)", NeedsDigits(Radix::Hex), 4..6),
        ("hex", MissingParentheses("hex"), 0..3),
        ("hex(FF", Syntax("expected `)`"), 6..6),
        (
            "2 0xFF",
            Syntax("two numbers in a row need an operator"),
            2..6,
        ),
    ] {
        let error = parse(text, &Limits::DEFAULT).unwrap_err();
        assert_eq!((error.kind(), error.span()), (&kind, Some(span)), "{text}");
    }
}

#[test]
fn long_numbers_in_other_bases_have_a_limit() {
    let digits = "1".repeat(20_000);
    // About 6,000 and 24,000 decimal digits.
    assert!(parse(&format!("bin({digits})"), &Limits::DEFAULT).is_ok());
    for text in [format!("hex({digits})"), format!("0x{digits}")] {
        let error = parse(&text, &Limits::DEFAULT).unwrap_err();
        assert_eq!(*error.kind(), ErrorKind::TooLarge);
    }
    // The largest power of 2 with 10,000 decimal digits, and the next one.
    for (zeros, fits) in [(33_219, true), (33_220, false)] {
        let text = format!("0b1{}", "0".repeat(zeros));
        assert_eq!(parse(&text, &Limits::DEFAULT).is_ok(), fits, "{zeros}");
    }
    // Zeros in front do not count.
    let zeros = "0".repeat(20_000);
    assert_eq!(
        shape(&parse(&format!("0x{zeros}F"), &Limits::DEFAULT).unwrap()),
        "15"
    );
}
