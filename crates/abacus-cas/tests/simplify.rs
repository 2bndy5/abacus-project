//! Expanding and simplifying.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{ErrorKind, Limits};
use common::expr;

const L: Limits = Limits::DEFAULT;

#[test]
fn expand() {
    for (text, expected) in [
        ("(x+1)^2", "x^2 + 2x + 1"),
        ("(x+1)(x-1)", "x^2 - 1"),
        ("(x+y+1)^2", "x^2 + 2x*y + y^2 + 2x + 2y + 1"),
        ("x*(x+1)", "x^2 + x"),
        ("1/(x+1)^2", "1/(x^2 + 2x + 1)"),
        ("sin(x*(x+1))", "sin(x^2 + x)"),
        ("(sqrt(2)+1)^2", "2sqrt(2) + 3"),
        ("y*(sqrt(x+1)+1)^2", "x*y + 2y*sqrt(x + 1) + 2y"),
        ("(x+1)^y", "(x + 1)^y"),
        ("sqrt(x+1)", "sqrt(x + 1)"),
        ("7", "7"),
    ] {
        assert_eq!(
            expr(text).expand(&L).unwrap().to_string(),
            expected,
            "{text}"
        );
    }
    let row = expr("(x+1)^500").expand(&L).unwrap();
    assert_eq!(
        row.approx(10, &[("x", &expr("1"))], &L).unwrap(),
        expr("2^500").approx(10, &[], &L).unwrap()
    );
}

#[test]
fn products_of_many_sums_gather_as_they_go() {
    let factors: Vec<String> = (1..=30).map(|n| format!("(x+{n})")).collect();
    let expanded = expr(&factors.join("*")).expand(&L).unwrap();
    assert!(expanded.to_string().starts_with("x^30 + 465x^29"));
}

#[test]
fn expand_refuses_huge_results() {
    for text in [
        "(x+1)^100000",
        "(x+1)^(10^30)",
        "(a+b+c+d+f)^100",
        "(a+1)^9999(b+1)^9999",
    ] {
        assert_eq!(
            expr(text).expand(&L).unwrap_err().kind(),
            &ErrorKind::TooLarge,
            "{text}"
        );
    }
}

#[test]
fn simplify() {
    for (text, expected) in [
        ("sin(x)^2+cos(x)^2", "1"),
        ("3sin(x)^2+3cos(x)^2+y", "y + 3"),
        ("y*sin(x)^2+y*cos(x)^2", "y"),
        ("1-sin(x)^2", "cos(x)^2"),
        ("sin(2x)^2+cos(2x)^2+sin(y)^2+cos(y)^2", "2"),
        ("(x^2-1)/(x-1)", "x + 1"),
        ("(x^3-1)/(x^2-1)", "(x^2 + x + 1)/(x + 1)"),
        ("1/x+1/(x+1)-(2x+1)/(x*(x+1))", "0"),
        ("a/(a+b)+b/(a+b)", "1"),
        ("(x+1)^2-x^2-2x", "1"),
        ("(x+1)^10", "(x + 1)^10"),
        ("ln((x^2-1)/(x-1))", "ln(x + 1)"),
        ("y+(x^2-1)/(x-1)", "x + y + 1"),
        ("7", "7"),
        ("x", "x"),
    ] {
        assert_eq!(expr(text).simplify(&L).to_string(), expected, "{text}");
    }
}
