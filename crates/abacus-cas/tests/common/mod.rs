//! Helpers shared by the tests.
#![allow(dead_code)]

use abacus_cas::{
    Builtin, Constant, ErrorKind, Expr, Limits, Node, ProductOp, Rational, Settings, Sign, Typed,
    TypedView, parse,
};
use proptest::prelude::*;
use std::ops::Range;

/// Tidies text with the default settings.
#[track_caller]
pub fn expr(text: &str) -> Expr {
    let typed = parse(text, &Limits::DEFAULT);
    match typed.and_then(|typed| typed.tidy(&Settings::default())) {
        Ok(expr) => expr,
        Err(error) => panic!("{text}: {error}"),
    }
}

/// Tidies text and prints the result.
#[track_caller]
pub fn tidy(text: &str) -> String {
    expr(text).to_string()
}

/// The error from tidying text.
#[track_caller]
pub fn tidy_err(text: &str) -> (ErrorKind, Option<Range<usize>>) {
    let typed = parse(text, &Limits::DEFAULT).unwrap();
    match typed.tidy(&Settings::default()) {
        Ok(expr) => panic!("{text} gave {expr}"),
        Err(error) => (error.kind().clone(), error.span()),
    }
}

/// Checks that each input tidies to its output, and that the output reads back as the same thing.
#[track_caller]
pub fn all_tidy(cases: &[(&str, &str)]) {
    let mut wrong = String::new();
    for (input, expected) in cases {
        let found = expr(input);
        if found.to_string() != *expected {
            wrong += &format!("{input} gave {found}, not {expected}\n");
        }
        if expr(&found.to_string()) != found {
            wrong += &format!("{found} reads back as {}\n", tidy(&found.to_string()));
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

/// Random input in the variable `x`, using every operator and function.
pub fn expression() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        4 => Just("x".to_string()),
        4 => (0..10i32).prop_map(|n| n.to_string()),
        1 => (0..100i32).prop_map(|n| format!("{}.{}", n / 10, n % 10)),
        1 => (1..9i32, 2..9i32).prop_map(|(a, b)| format!("({a}/{b})")),
        1 => Just("pi".to_string()),
        1 => Just("e".to_string()),
    ];
    leaf.prop_recursive(5, 24, 3, |inner| {
        let one = proptest::sample::select(vec![
            "sqrt", "cbrt", "abs", "sign", "floor", "ceil", "exp", "ln", "log", "sin", "cos",
            "tan", "sec", "csc", "cot", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh",
            "acosh", "atanh",
        ]);
        let two = proptest::sample::select(vec!["mod", "gcd", "lcm", "log"]);
        let operator = proptest::sample::select(vec!["+", "-", "*", "/", "^"]);
        let power = proptest::sample::select(vec![
            "2", "3", "(-1)", "(-2)", "(1/2)", "(1/3)", "(2/3)", "(3/2)", "(-1/2)",
        ]);
        prop_oneof![
            8 => (inner.clone(), operator, inner.clone())
                .prop_map(|(a, op, b)| format!("({a}){op}({b})")),
            3 => (inner.clone(), power).prop_map(|(a, n)| format!("({a})^{n}")),
            3 => (one, inner.clone()).prop_map(|(f, a)| format!("{f}({a})")),
            1 => (two, inner.clone(), inner.clone()).prop_map(|(f, a, b)| format!("{f}({a},{b})")),
            1 => (inner.clone(), 2..5i32).prop_map(|(a, n)| format!("root({a},{n})")),
            1 => inner.clone().prop_map(|a| format!("-({a})")),
            1 => inner.clone().prop_map(|a| format!("({a})%")),
            1 => (inner.clone(), proptest::bool::ANY, 1..200i32)
                .prop_map(|(a, plus, n)| format!("({a}){}{n}%", if plus { "+" } else { "-" })),
            1 => inner.prop_map(|a| format!("({a})!")),
        ]
    })
}

/// Where random expressions are evaluated.
pub const POINTS: [(f64, &str); 4] = [(-2.5, "-5/2"), (-1.0, "-1"), (0.5, "1/2"), (3.0, "3")];

/// Evaluates what was typed, without tidying it first. `None` when it is undefined, or when a
/// value on the way is too large, too small or too close to a jump for `f64` to be trusted.
pub fn value_of(typed: &Typed, x: f64) -> Option<f64> {
    let of = |typed: &Typed| value_of(typed, x);
    let whole = |a: f64| (a.fract() == 0.0).then_some(a);
    let steady = |a: f64| (a.fract() == 0.0 || (a - a.round()).abs() > 1e-9).then_some(a);
    let gcd = |mut a: f64, mut b: f64| {
        while b != 0.0 {
            (a, b) = (b, a % b);
        }
        a.abs()
    };
    let value = match typed.view() {
        TypedView::Number(n) => n.to_f64(),
        TypedView::Constant(Constant::Pi) => std::f64::consts::PI,
        TypedView::Constant(Constant::E) => std::f64::consts::E,
        TypedView::Variable(_) => x,
        TypedView::Group(a) => of(a)?,
        TypedView::Negate(a) => -of(a)?,
        TypedView::Percent(a) => of(a)? / 100.0,
        TypedView::Factorial(a) => {
            let n = whole(of(a)?).filter(|n| (0.0..20.0).contains(n))?;
            (1..=n as u64).product::<u64>() as f64
        }
        TypedView::Sum(terms) => {
            let mut total = 0.0;
            for (i, (sign, term)) in terms.iter().enumerate() {
                let mut value = of(term)?;
                if i > 0 && matches!(term.view(), TypedView::Percent(_)) {
                    value *= total;
                }
                total += if *sign == Sign::Plus { value } else { -value };
            }
            total
        }
        TypedView::Product(factors) => {
            let mut total = 1.0;
            for (op, factor) in factors {
                let value = of(factor)?;
                match op {
                    ProductOp::Times => total *= value,
                    ProductOp::Divide if value == 0.0 => return None,
                    ProductOp::Divide => total /= value,
                }
            }
            total
        }
        TypedView::Power(base, exponent) => {
            let exact = exponent.tidy(&Settings::default()).ok()?;
            let (a, b) = (of(base)?, of(exponent)?);
            let value = match exact.view() {
                Node::Number(n) => rational_power(a, n)?,
                _ if a == 0.0 && b <= 0.0 => return None,
                _ => a.powf(b),
            };
            if value == 0.0 && a != 0.0 {
                return None;
            }
            value
        }
        TypedView::Apply(..) => return None,
        TypedView::Call(function, args) => {
            let a = of(&args[0])?;
            let b = args.get(1).map(of);
            // The slope of some functions is unlimited here.
            if matches!(
                function,
                Builtin::Asin | Builtin::Acos | Builtin::Acosh | Builtin::Atanh
            ) && (a.abs() - 1.0).abs() < 1e-9
            {
                return None;
            }
            match function {
                Builtin::Sqrt => a.sqrt(),
                Builtin::Cbrt => a.cbrt(),
                Builtin::Root if b?? % 2.0 == 0.0 => a.powf(1.0 / b??),
                Builtin::Root => a.signum() * a.abs().powf(1.0 / b??),
                Builtin::Abs => a.abs(),
                Builtin::Sign if a == 0.0 => 0.0,
                Builtin::Sign => a.signum(),
                Builtin::Floor => steady(a)?.floor(),
                Builtin::Ceil => steady(a)?.ceil(),
                Builtin::Mod => {
                    let b = b??;
                    a - b * steady(a / b)?.floor()
                }
                Builtin::Gcd => gcd(whole(a)?, whole(b??)?),
                Builtin::Lcm => {
                    let (a, b) = (whole(a)?, whole(b??)?);
                    if a == 0.0 || b == 0.0 {
                        0.0
                    } else {
                        (a * b).abs() / gcd(a, b)
                    }
                }
                Builtin::Exp => a.exp(),
                Builtin::Ln | Builtin::Log if a <= 0.0 => return None,
                Builtin::Ln => a.ln(),
                Builtin::Log => match b {
                    Some(b) => a.ln() / b.filter(|b| *b > 0.0 && *b != 1.0)?.ln(),
                    None => a.log10(),
                },
                Builtin::Sin => a.sin(),
                Builtin::Cos => a.cos(),
                Builtin::Tan => a.tan(),
                Builtin::Sec => 1.0 / a.cos(),
                Builtin::Csc => 1.0 / a.sin(),
                Builtin::Cot => a.cos() / a.sin(),
                Builtin::Asin => a.asin(),
                Builtin::Acos => a.acos(),
                Builtin::Atan => a.atan(),
                Builtin::Sinh => a.sinh(),
                Builtin::Cosh => a.cosh(),
                // Past this an `f64` rounds to exactly 1.
                Builtin::Tanh if a.abs() > 15.0 => return None,
                Builtin::Tanh => a.tanh(),
                Builtin::Asinh => a.asinh(),
                Builtin::Acosh => a.acosh(),
                Builtin::Atanh => a.atanh(),
                other => panic!("{} is not covered", other.name()),
            }
        }
    };
    (value == 0.0 || (1e-6..1e6).contains(&value.abs())).then_some(value)
}

fn rational_power(base: f64, power: &Rational) -> Option<f64> {
    if base == 0.0 {
        return (!power.is_negative() && !power.is_zero()).then_some(0.0);
    }
    let odd = |n: Rational| n.to_i64().map(|n| n % 2 != 0);
    let size = base.abs().powf(power.to_f64());
    if base > 0.0 {
        return Some(size);
    }
    odd(power.denominator())?.then_some(if odd(power.numerator())? { -size } else { size })
}

/// Whether two results are the same up to rounding.
pub fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1e-3)
}
