//! Reading lines as curves, and their exact points and slopes.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::Limits;
use abacus_plot::{Curve, Kind, Mistake, Number, Slope};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

#[track_caller]
fn curve(text: &str) -> Curve {
    match Curve::read(text, &Limits::DEFAULT) {
        Ok(curve) => curve,
        Err(mistake) => panic!("{text}: {mistake:?}"),
    }
}

#[track_caller]
fn mistake(text: &str) -> Mistake {
    match Curve::read(text, &Limits::DEFAULT) {
        Ok(curve) => panic!("{text} is a {:?}", curve.kind()),
        Err(mistake) => mistake,
    }
}

#[track_caller]
fn at(text: &str, t: f64, expected: [f64; 2]) {
    let found = curve(text).path().at(t);
    for (found, expected) in found.iter().zip(expected) {
        assert!((found - expected).abs() < 1e-12, "{text} at {t}: {found}");
    }
}

fn text(number: &Number) -> &str {
    &number.text
}

#[test]
fn functions_can_be_written_in_three_ways() {
    for text in ["x^2", "y = x^2", "y=x^2", "f(x) = x^2", " f( x )=x^2 "] {
        assert_eq!(curve(text).kind(), Kind::Function, "{text}");
        at(text, 3.0, [3.0, 9.0]);
    }
    at("5", 2.0, [2.0, 5.0]);
    at("sin(x)", 1.0, [1.0, 1.0f64.sin()]);
    // Without a comma, parentheses are only parentheses.
    at("(x+1)", 2.0, [2.0, 3.0]);
    at("(x+1)*(2)", 2.0, [2.0, 6.0]);
    at("log(8, 2)", 2.0, [2.0, 3.0]);
    at("(x+1)*log(8, 2)", 2.0, [2.0, 9.0]);
}

#[test]
fn parametric_curves_have_two_parts() {
    assert_eq!(curve("(cos(t), sin(2t))").kind(), Kind::Parametric);
    at("(cos(t), sin(2t))", 0.5, [0.5f64.cos(), 1.0f64.sin()]);
    at("(log(8, 2)*t, t)", 1.0, [3.0, 1.0]);
    at(" (θ, 2θ) ", 1.5, [1.5, 3.0]);
}

#[test]
fn polar_curves_start_with_r() {
    for text in [
        "r = 1+cos(θ)",
        "r=1+cos(t)",
        "r = 1+cos(theta)",
        "r(θ) = 1+cos(θ)",
    ] {
        assert_eq!(curve(text).kind(), Kind::Polar, "{text}");
        at(text, 0.0, [2.0, 0.0]);
        at(text, FRAC_PI_2, [0.0, 1.0]);
    }
    at("r = 2", FRAC_PI_2, [0.0, 2.0]);
}

#[test]
fn undefined_points_are_not_numbers() {
    assert!(curve("1/x").path().at(0.0)[1].is_nan());
    assert!(curve("e^(x^2)").path().at(100.0)[1].is_nan());
    assert!(curve("1/x").point(0.0).is_none());
}

#[test]
fn mistakes_say_where_they_are() {
    for (text, message, part) in [
        ("x+t", "A function of x cannot contain `t`", "t"),
        ("cos(t)", "For a curve in t, write r = … or (…, …)", "t"),
        ("r = x", "This curve needs `t` in place of `x`", "x"),
        ("(x, t)", "This curve needs `t` in place of `x`", "x"),
        ("y = 2 + a*x", "`a` has no value", "a"),
        (
            "2^2 + k(x) = 3",
            "A line can start with y =, f(x) = or r =",
            "2^2 + k(x)",
        ),
        ("x = 3", "A line can start with y =, f(x) = or r =", "x"),
        ("(t, t, t)", "A curve in the plane has two parts", "t, t, t"),
        ("θ/ $", "unexpected character", "$"),
        ("y = 1 + 1/0", "division by zero", "0"),
    ] {
        let found = mistake(text);
        assert_eq!(found.message, message, "{text}");
        assert_eq!(&text[found.span.unwrap()], part, "{text}");
    }
    for text in [
        "(t, )", "(cos(t),", "r =", "y =", "x^", "2θ+", "", "x = = 2",
    ] {
        let span = mistake(text).span.unwrap_or(0..0);
        assert!(text.get(span).is_some(), "{text}");
    }
}

#[test]
fn derivatives_are_formulas() {
    let derivative = |text| curve(text).derivative(&Limits::DEFAULT);
    assert_eq!(derivative("x^2-2").unwrap(), "2x");
    assert_eq!(derivative("5").unwrap(), "0");
    assert!(derivative("floor(x)").is_err());
    assert!(derivative("r = 1+t").is_err());
}

#[test]
fn points_are_as_exact_as_they_can_be() {
    let [x, y] = curve("x^2").point(0.1).unwrap();
    assert_eq!((text(&x), text(&y)), ("0.1", "0.01"));
    assert!(!x.rounded && !y.rounded);
    let [_, y] = curve("sqrt(x)").point(2.0).unwrap();
    assert_eq!((text(&y), y.rounded), ("1.414213562…", true));
    assert_eq!(y.value, 2.0f64.sqrt());
    let [_, y] = curve("x/3").point(1.0).unwrap();
    assert_eq!(text(&y), "0.3333333333…");
    let [_, y] = curve("x/2").point(-1.0).unwrap();
    assert_eq!((text(&y), y.value), ("-0.5", -0.5));
    // Rounded digits that happen to be zeros are shown.
    let [_, y] = curve("x + 10^(-20)").point(2.0).unwrap();
    assert_eq!(text(&y), "2.000000000…");
    let [_, y] = curve("x*sqrt(2)").point(1e20).unwrap();
    assert_eq!(text(&y), "1.414213562…e20");
    let [_, y] = curve("sin(x)^2+cos(x)^2-1").point(1.0).unwrap();
    assert_eq!(text(&y), "0");
}

#[test]
fn slopes_are_exact_or_missing() {
    let slope = |text, t| match curve(text).slope(t) {
        Slope::Value(number) => number.text,
        Slope::Upright => "upright".into(),
        Slope::None => "none".into(),
    };
    assert_eq!(slope("x^2", 3.0), "6");
    assert_eq!(slope("sin(x)", 0.0), "1");
    assert_eq!(slope("abs(x)", 0.0), "none");
    assert_eq!(slope("abs(x)", -2.0), "-1");
    // The formula of the slope divides by zero here, but both sides agree.
    assert_eq!(slope("x*abs(x)", 0.0), "0.000000000…");
    assert_eq!(slope("abs(x)^3", 0.0), "0.000000000…");
    assert_eq!(slope("3x+x*abs(x)", 0.0), "3.000000000…");
    assert_eq!(slope("(x-1)*abs(x-1)", 1.0), "0.000000000…");
    // They do not, or the curve jumps, or it is upright.
    for corner in [
        "x+abs(x)",
        "abs(x)/10^20",
        "sign(x)",
        "floor(x)",
        "root(x,3)",
        "sqrt(abs(x))",
        "x*sin(1/x)",
        "sin(x)/x",
        "x/abs(x)",
    ] {
        assert_eq!(slope(corner, 0.0), "none", "{corner}");
    }
    assert_eq!(slope("floor(x)", 0.5), "none");
    // Its derivative has a value at -1, but the curve has no point there.
    assert_eq!(slope("ln(x)", -1.0), "none");
    assert_eq!(slope("(cos(t), sin(t))", 0.0), "upright");
    assert_eq!(slope("(t^2, t^3)", 0.0), "none");
    assert_eq!(slope("(2t, t^2)", 3.0), "3");
    let Slope::Value(number) = curve("r = 1").slope(FRAC_PI_4) else {
        panic!("no slope");
    };
    assert!((number.value + 1.0).abs() < 1e-12);
}
