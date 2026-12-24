//! Fast evaluation for graphs.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::ErrorKind;
use common::expr;

#[track_caller]
fn at(text: &str, x: f64) -> f64 {
    expr(text).compile("x").unwrap().at(x)
}

#[test]
fn values() {
    for (text, x, expected) in [
        ("x^2+1", 3.0, 10.0),
        ("x^(1/3)", -8.0, -2.0),
        ("x^(2/3)", -8.0, 4.0),
        ("(10^400+1)/10^400+x", 0.0, 1.0),
        ("x!", 5.0, 120.0),
        ("mod(x,3)", -7.0, 2.0),
        ("gcd(x,18)", 12.0, 6.0),
        ("lcm(x,6)", 4.0, 12.0),
        ("(-2)^x", 3.0, -8.0),
        ("0^x", 2.0, 0.0),
        ("sign(x)", -4.0, -1.0),
        ("sign(x^400)", 10.0, 1.0),
        // The logarithms divide to just below 1.
        ("log(x,3)!", 3.0, 1.0),
        ("floor(log(x,3))", 3.0, 1.0),
        ("mod(log(x,3),1)", 3.0, 0.0),
        ("floor(x)", 2.999, 2.0),
        // Neither 2^5040 nor 0.5^5040 fits in an `f64`.
        ("(2x)^5040", 0.5, 1.0),
        ("-(2x)^5041", -0.5, 1.0),
        ("(2x)^5040", 0.0, 0.0),
        ("sqrt(10^400*x)", 1e-300, 1e50),
        ("(x-1)^log(8,x)", 0.5, -8.0),
        ("(1+x/365)^3650", 0.05, 1.648_664_813_765_471_8),
        ("(1+0.05/365)^3650*x", 1.0, 1.648_664_813_765_471_8),
    ] {
        let found = at(text, x);
        assert!(
            (found - expected).abs() <= 1e-12 * expected.abs().max(1.0),
            "{text} at {x}: {found}"
        );
    }
}

#[test]
fn undefined_points_are_not_numbers() {
    for (text, x) in [
        ("sin(x)/x", 0.0),
        ("1/x", 0.0),
        ("10^400*ln(x)/x^2", 0.0),
        ("sqrt(x)", -1.0),
        ("ln(x)", -1.0),
        ("ln(x)", 0.0),
        ("x^x", 0.0),
        ("0^x", -1.0),
        ("x^pi", -1.0),
        ("asin(x)", 2.0),
        ("atanh(x)", 1.0),
        ("acosh(x)", 0.5),
        ("x!", 0.5),
        ("x!", -1.0),
        ("mod(3,x)", 0.0),
        ("gcd(x,2)", 0.5),
        ("x+sqrt(1-pi)", 1.0),
        ("sqrt(x)^floor(x+1)", -0.5),
        ("floor(x)^sqrt(x-5)", 1.5),
        ("ln(x)^x", 0.0),
    ] {
        let found = at(text, x);
        assert!(found.is_nan(), "{text} at {x}: {found}");
    }
}

#[test]
fn other_variables_have_no_value() {
    let error = expr("x+y").compile("x").err().unwrap();
    assert_eq!(error.kind(), &ErrorKind::MissingValue("y".into()));
}
