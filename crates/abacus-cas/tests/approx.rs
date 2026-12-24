//! Decimal results.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{Decimal, Error, ErrorKind, Expr, Limits, Undefined};
use common::{expr, tidy};

fn approx(text: &str, digits: usize) -> Result<Decimal, Error> {
    expr(text).approx(digits, &[], &Limits::DEFAULT)
}

#[track_caller]
fn all(cases: &[(&str, usize, &str)]) {
    let mut wrong = String::new();
    for (text, digits, expected) in cases {
        match approx(text, *digits) {
            Ok(value) if value.to_string() == *expected => {}
            other => wrong += &format!("{text}: {other:?}, not {expected}\n"),
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn numbers_round_to_the_requested_digits() {
    all(&[
        ("5/6", 32, "0.83333333333333333333333333333333"),
        ("1/4", 32, "0.25"),
        ("-1/4", 0, "-0.2"),
        ("sqrt(2)", 30, "1.41421356237309504880168872421"),
        ("ln(2)", 30, "0.693147180559945309417232121458"),
        ("(-2)^(1/3)", 10, "-1.25992105"),
        ("10^20", 10, "1e20"),
        ("10^20", 32, "100000000000000000000"),
        ("15/10^10", 10, "1.5e-9"),
        ("1/10^7", 10, "0.0000001"),
        ("0", 10, "0"),
        ("999999", 3, "1e6"),
    ]);
}

#[test]
fn lost_digits_are_recovered() {
    all(&[
        ("sin(10^22)", 16, "-0.8522008497671888"),
        ("sqrt(10^40+1)-10^20", 20, "5e-21"),
        ("sqrt(5+2sqrt(6))-sqrt(2)-sqrt(3)", 30, "0"),
        ("e^(-(10^30))", 10, "0"),
        ("acos(1-10^-30)", 30, "1.41421356237309504880168872421e-15"),
        ("ln(1+10^-40)", 30, "1e-40"),
        ("floor(sqrt(5+2sqrt(6))-sqrt(2)-sqrt(3)+2)", 30, "2"),
        (
            "floor(10^50*pi)",
            60,
            "314159265358979323846264338327950288419716939937510",
        ),
        ("floor(pi)!", 10, "6"),
        ("(-2)^floor(pi)", 10, "-8"),
    ]);
}

/// Expected values come from a separate Python program that uses only `decimal`'s square root,
/// logarithm and exponential, and power series for the trigonometric functions, at 80 digits.
#[test]
fn every_function_matches_an_independent_reference() {
    let references = [
        ("sin(7/10)", "0.644217687237691053672614351399"),
        ("cos(7/10)", "0.764842187284488426255859990192"),
        ("tan(7/10)", "0.842288380463079448128135002213"),
        ("asin(7/10)", "0.775397496610753063740353352715"),
        ("acos(7/10)", "0.795398830184143555490968338925"),
        ("atan(7/10)", "0.61072596438920861654375887649"),
        ("sinh(7/10)", "0.758583701839533503459874647593"),
        ("cosh(7/10)", "1.25516900563094301816467474099"),
        ("tanh(7/10)", "0.604367777117163496308687183104"),
        ("asinh(7/10)", "0.65266656608235578680868634411"),
        ("acosh(7/2)", "1.9248473002384137899910356537"),
        ("atanh(7/10)", "0.867300527694053194427144690475"),
        ("ln(7/10)", "-0.356674943938732378912638711241"),
        ("e^(7/10)", "2.01375270747047652162454938858"),
        ("sqrt(7)", "2.64575131106459059050161575364"),
        ("pi", "3.14159265358979323846264338328"),
        ("abs(1-pi)", "2.14159265358979323846264338328"),
        ("mod(10,pi)", "0.575222039230620284612069850161"),
        ("2^pi", "8.82497782707628762385642960421"),
        ("7^(1/5)", "1.47577316159455206927691669563"),
        ("(1+0.05/365)^3650", "1.6486648137654718302139994212"),
    ];
    all(&references.map(|(text, value)| (text, 30, value)));
    all(&[
        ("floor(-pi)", 5, "-4"),
        ("ceil(-pi)", 5, "-3"),
        ("sign(1-pi)", 5, "-1"),
        ("gcd(floor(4pi),18)", 5, "6"),
        ("lcm(floor(4pi),18)", 5, "36"),
    ]);
}

#[test]
fn long_powers_of_fractions_stay_unevaluated() {
    // Compound interest: the exact fraction would have over 14,000 digits.
    let kept = expr("(1+0.05/365)^3650");
    assert_eq!(tidy(&kept.to_string()), kept.to_string());
    assert_eq!(tidy("(1+0.05/365)^3650*(1+0.05/365)^-3650"), "1");
    assert!(approx("1.000001^(20000.5)*sqrt(2)", 10).is_ok());
}

#[test]
fn undefined_values() {
    for (text, reason) in [
        (
            "1/(sqrt(5+2sqrt(6))-sqrt(2)-sqrt(3))",
            Undefined::DivisionByZero,
        ),
        ("ln(-pi)", Undefined::LogOfNonPositive),
        (
            "ln(sqrt(5+2sqrt(6))-sqrt(2)-sqrt(3))",
            Undefined::LogOfNonPositive,
        ),
        ("sqrt(1-pi)", Undefined::EvenRootOfNegative),
        ("asin(pi)", Undefined::OutOfDomain("asin")),
        ("acosh(1/pi)", Undefined::OutOfDomain("acosh")),
        ("atanh(pi)", Undefined::OutOfDomain("atanh")),
        ("(-2)^pi", Undefined::OutOfDomain("^")),
        ("pi!", Undefined::NeedsInteger("!")),
        ("gcd(pi,2)", Undefined::NeedsInteger("gcd")),
    ] {
        let error = approx(text, 20).unwrap_err();
        assert_eq!(error.kind(), &ErrorKind::Undefined(reason), "{text}");
    }
}

#[test]
fn size_limits() {
    for (text, digits) in [
        ("e^(10^30)", 10),
        ("cosh(10^30)", 10),
        ("pi^(10^30)", 10),
        ("pi", 1001),
    ] {
        assert_eq!(
            approx(text, digits).unwrap_err().kind(),
            &ErrorKind::TooLarge,
            "{text}"
        );
    }
}

#[test]
fn variables_take_values() {
    let limits = Limits::DEFAULT;
    let root = expr("sqrt(2)");
    let square = expr("x^2");
    assert_eq!(
        square
            .approx(10, &[("x", &root)], &limits)
            .unwrap()
            .to_string(),
        "2"
    );
    let missing = |name: &str| ErrorKind::MissingValue(name.into());
    assert_eq!(
        square.approx(10, &[], &limits).unwrap_err().kind(),
        &missing("x")
    );
    let y = Expr::variable("y").unwrap();
    assert_eq!(
        square.approx(10, &[("x", &y)], &limits).unwrap_err().kind(),
        &missing("y")
    );
    let zero = Expr::integer(0);
    let error = expr("sin(x)/x")
        .approx(10, &[("x", &zero)], &limits)
        .unwrap_err();
    assert_eq!(
        error.kind(),
        &ErrorKind::Undefined(Undefined::DivisionByZero)
    );
}

#[test]
fn decimals_convert_to_floats() {
    assert_eq!(approx("pi", 20).unwrap().to_f64(), std::f64::consts::PI);
    assert_eq!(approx("0", 20).unwrap().to_f64(), 0.0);
}

#[test]
fn large_powers_of_numbers_near_one() {
    all(&[
        ("(1+pi/10^15)^(10^15)", 10, "23.14069263"),
        ("(1+1/(3*10^12))^(10^12)", 10, "1.395612425"),
        ("(1+1/(3*10^12))^(10^12)", 20, "1.3956124250860119946"),
        ("(1-10^-20)^(10^60)", 10, "0"),
        ("(1+10^-20)^(10^20)", 10, "2.718281828"),
    ]);
    for text in ["(1+10^-20)^(10^30)", "(1+10^-20)^(10^60)"] {
        assert_eq!(
            approx(text, 10).unwrap_err().kind(),
            &ErrorKind::TooLarge,
            "{text}"
        );
    }
}

#[test]
fn functions_of_tiny_numbers_are_not_exact() {
    all(&[
        ("(exp(1/10^16)-1-1/10^16)*10^32", 10, "0.5"),
        ("cot(asinh(1/10^23)^(-2))", 10, "-3.665892198"),
        (
            "mod(1,tanh(1/10^23))*10^23",
            20,
            "3.3333333333333333333e-24",
        ),
        (
            "(sinh(1/10^31)-1/10^31)*10^93",
            32,
            "0.16666666666666666666666666666667",
        ),
        ("acos(1-10^-50)", 10, "1.414213562e-25"),
        ("acosh(1+10^-50)", 10, "1.414213562e-25"),
        ("floor(exp(0*pi)+cos(0))", 10, "2"),
    ]);
}

#[test]
fn angles_past_a_thousand_digits_are_refused() {
    for text in [
        "cos(exp(23000))",
        "sin(10^9990)",
        "tan(10^1500)",
        "floor(exp(23000))",
    ] {
        assert_eq!(
            approx(text, 10).unwrap_err().kind(),
            &ErrorKind::TooLarge,
            "{text}"
        );
    }
    assert!(approx("sin(10^999)", 10).is_ok());
}
