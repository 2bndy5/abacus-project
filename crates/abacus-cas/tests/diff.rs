//! Derivatives.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{AngleUnit, ErrorKind, Expr, Limits, Settings, parse};
use common::expr;

const L: Limits = Limits::DEFAULT;

#[test]
fn rules() {
    for (text, expected) in [
        ("x^2+3x+1", "2x+3"),
        ("sin(x)", "cos(x)"),
        ("cos(2x)", "-2sin(2x)"),
        ("tan(x)", "1+tan(x)^2"),
        ("e^(2x)", "2*e^(2x)"),
        ("ln(x)", "1/x"),
        ("abs(x)", "x/abs(x)"),
        ("y*x", "y"),
        ("2^x", "2^x*ln(2)"),
        ("x^x", "x^x*(ln(x)+1)"),
        ("sqrt(x)", "1/(2sqrt(x))"),
        ("x*sin(x)", "sin(x)+x*cos(x)"),
        ("asin(x)", "1/sqrt(1-x^2)"),
        ("acos(x)", "-1/sqrt(1-x^2)"),
        ("atan(x)", "1/(x^2+1)"),
        ("sinh(x)", "cosh(x)"),
        ("cosh(x)", "sinh(x)"),
        ("tanh(x)", "1-tanh(x)^2"),
        ("asinh(x)", "1/sqrt(x^2+1)"),
        ("acosh(x)", "1/(sqrt(x-1)*sqrt(x+1))"),
        ("atanh(x)", "1/(1-x^2)"),
        ("7", "0"),
        ("floor(y)", "0"),
        ("y!+x", "1"),
    ] {
        assert_eq!(expr(text).diff("x", &L).unwrap(), expr(expected), "{text}");
    }
}

#[test]
fn angles_in_degrees() {
    let degrees = Settings {
        angle: AngleUnit::Degrees,
        ..Settings::default()
    };
    let sine = parse("sin(x)", &L).unwrap().tidy(&degrees).unwrap();
    assert_eq!(sine.diff("x", &L).unwrap(), expr("pi/180*cos(pi*x/180)"));
}

#[test]
fn steps_have_no_derivative() {
    for (text, name) in [
        ("floor(x)", "floor"),
        ("ceil(x)", "ceil"),
        ("sign(x)", "sign"),
        ("mod(x,2)", "mod"),
        ("gcd(x,2)", "gcd"),
        ("1+x!", "!"),
    ] {
        let error = expr(text).diff("x", &L).unwrap_err();
        assert_eq!(error.kind(), &ErrorKind::NotDifferentiable(name), "{text}");
    }
}

#[test]
fn long_products_are_refused_quickly() {
    let factors: Vec<Expr> = (1..5_000).map(|n| expr(&format!("sin({n}x)"))).collect();
    let product = Expr::product(factors, &L).unwrap();
    assert_eq!(
        product.diff("x", &L).unwrap_err().kind(),
        &ErrorKind::TooLarge
    );
}
