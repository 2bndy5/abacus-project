//! Giving up on a calculation that nobody waits for.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{Error, ErrorKind, Expr, Function, Limits, Names, Settings, parse, parse_with};
use common::expr;
use std::cell::Cell;

thread_local! {
    static ASKED: Cell<u32> = const { Cell::new(0) };
    static MOST: Cell<u32> = const { Cell::new(0) };
}

/// Says yes from the given question on.
fn stopping_after(questions: u32) -> Limits {
    ASKED.set(0);
    MOST.set(questions);
    Limits {
        should_stop: || {
            ASKED.set(ASKED.get() + 1);
            ASKED.get() > MOST.get()
        },
        ..Limits::DEFAULT
    }
}

#[track_caller]
fn stops<T: std::fmt::Debug>(name: &str, work: impl Fn(&Limits) -> Result<T, Error>) {
    let all = stopping_after(u32::MAX);
    let _ = work(&all);
    let questions = ASKED.get();
    assert!(questions > 0, "{name} never asks");
    for after in [0, questions / 2, questions - 1] {
        let error = work(&stopping_after(after)).unwrap_err();
        assert_eq!(error.kind(), &ErrorKind::Stopped, "{name} after {after}");
        // It does not go on for long.
        assert!(
            ASKED.get() < after + 10,
            "{name} after {after}: {}",
            ASKED.get()
        );
    }
}

#[test]
fn every_slow_operation_stops_when_asked() {
    let tidy = |text: &'static str| {
        move |limits: &Limits| {
            let settings = Settings {
                limits: limits.clone(),
                ..Settings::default()
            };
            parse(text, limits)?.tidy(&settings)
        }
    };
    stops("a long root", tidy("sqrt(10^500+1)"));
    stops("a factorial", tidy("3000!"));
    stops("a sum", tidy("x+x^2+sin(x)"));
    stops("a function in a function", |limits| {
        let known = [("f", 1), ("g", 1)];
        let body = |text| parse_with(text, limits, &known).unwrap();
        let f = Function::new(vec!["x".into()], body("g(g(x))"));
        let g = Function::new(vec!["x".into()], body("x"));
        let names = Names {
            values: &[],
            functions: &[("f", &f), ("g", &g)],
        };
        let settings = Settings {
            limits: limits.clone(),
            ..Settings::default()
        };
        body("f(f(1))").tidy_using(&settings, &names)
    });
    stops("a decimal", |limits| {
        expr("sin(sqrt(2))").approx(50, &[], limits)
    });
    stops("a derivative", |limits| {
        expr("x^3*sin(x)").diff("x", limits)
    });
    stops("an expansion", |limits| expr("(x+y+1)^8").expand(limits));
}

#[test]
fn a_stopped_simplification_returns_what_it_had() {
    let hard = expr("(x+1)^20/(x-1)^20+sin(x)^2+cos(x)^2");
    assert_eq!(hard.simplify(&stopping_after(0)), hard);
}

#[test]
fn nothing_stops_by_default() {
    assert!(!(Limits::DEFAULT.should_stop)() && !(Limits::SMALL.should_stop)());
    assert_eq!(Limits::default(), Limits::DEFAULT);
    let _: Expr = expr("1");
}
