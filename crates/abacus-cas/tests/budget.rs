//! Time and size limits. The timed tests need a release build:
//! `cargo test --release --test budget -- --ignored`
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{Error, ErrorKind, Expr, Limits, Settings, parse};
use common::expr;
use std::cell::Cell;
use std::time::{Duration, Instant};

const L: Limits = Limits::DEFAULT;

#[track_caller]
fn within<T>(limit: Duration, name: &str, work: impl Fn() -> T) -> T {
    // The best of three, so that a busy machine does not matter.
    let mut best = Duration::MAX;
    for _ in 0..2 {
        let start = Instant::now();
        work();
        best = best.min(start.elapsed());
    }
    let start = Instant::now();
    let result = work();
    best = best.min(start.elapsed());
    println!("{name}: {best:?}");
    assert!(best < limit, "{name} took {best:?}, over {limit:?}");
    result
}

fn millis(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn tidy(text: &str) -> Result<Expr, Error> {
    parse(text, &L)?.tidy(&Settings::default())
}

#[test]
#[ignore = "needs a release build"]
fn hopeless_input_is_refused_quickly() {
    let nested = "(".repeat(10_000);
    let sum = expr("(x+1)^100000");
    let refused = |result: Result<Expr, Error>| {
        assert_eq!(result.unwrap_err().kind(), &ErrorKind::TooLarge);
    };
    refused(within(millis(100), "9^9^9^9", || tidy("9^9^9^9")));
    refused(within(millis(100), "10,000 parentheses", || tidy(&nested)));
    refused(within(millis(100), "expand", || sum.expand(&L)));
}

#[test]
#[ignore = "needs a release build"]
fn a_graph_takes_under_a_millisecond() {
    let graph = expr("sin(x)/x+x^2").compile("x", &L).unwrap();
    within(millis(1), "1,000 points", || {
        (1..=1_000)
            .map(|x| graph.at(f64::from(x) / 100.0))
            .sum::<f64>()
    });
}

#[test]
#[ignore = "needs a release build"]
fn many_long_roots_do_not_add_up_to_a_hang() {
    let roots: Vec<String> = (1..40).map(|n| format!("sqrt(10^9000+{n})")).collect();
    let _ = within(millis(3_000), "39 long roots", || tidy(&roots.join("+")));
}

#[test]
#[ignore = "needs a release build"]
fn slow_cases_stay_bounded() {
    let hard = expr("(x+1)^20/(x-1)^20+sin(x)^2");
    within(millis(2_000), "simplify", || hard.simplify(&L));
    let wide = (1..1_000)
        .map(|n| format!("sin({n}x)^2/(x+{n})"))
        .collect::<Vec<_>>()
        .join("+");
    let wide = expr(&wide);
    within(millis(5_000), "simplify 1,000 fractions", || {
        wide.simplify(&L)
    });
    let dense = expr("(x^50+3x^7+1)/(7x^49+5x^3+2)");
    within(millis(2_000), "cancel high degrees", || dense.simplify(&L));
    let sum = expr("(a+b+c+d)^30");
    within(millis(2_000), "expand (a+b+c+d)^30", || sum.expand(&L).ok());
    let root = "sqrt(1000000000000000000000007)+sqrt(1000000000000000000000049)";
    let roots = expr(&format!("({root}+x)^100"));
    let _ = within(millis(1_000), "expand roots", || roots.expand(&L));
    within(millis(2_000), "simplify roots", || roots.simplify(&L));
    let many = |name: &str| (1..9_000).map(|n| format!("{name}{n}")).collect::<Vec<_>>();
    let long = expr(&format!(
        "{}*({})",
        many("x").join("*"),
        many("y").join("+")
    ));
    let _ = within(millis(100), "expand long terms", || long.expand(&L));
    for (text, digits, limit) in [
        ("sin(10^999)", 20, 500),
        ("cos(exp(23000))+cos(exp(22999))+cos(exp(22998))", 10, 100),
        ("floor(exp(23000))+mod(exp(22999),3)", 10, 100),
        ("sin(sqrt(2))", 1_000, 500),
        ("e^(e^9)", 1_000, 500),
        ("tan(ln(gcd(x,7)+pi)^20)", 100, 500),
    ] {
        let value = expr(text);
        let one = Expr::integer(1);
        let _ = within(millis(limit), text, || {
            value.approx(digits, &[("x", &one)], &L)
        });
    }
    for text in [
        "3248!",
        "2^(1/999983)*3^(1/999979)",
        "sqrt(10^9998+1)",
        "1.0000001^999",
        "sqrt(10^400+7)*sqrt(10^400+9)",
    ] {
        let _ = within(millis(1_000), text, || tidy(text));
    }
}

thread_local! {
    static END: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[test]
#[ignore = "needs a release build"]
fn a_calculation_stops_soon_after_it_is_asked_to() {
    let limits = Limits {
        should_stop: || END.get().is_some_and(|end| Instant::now() > end),
        ..L
    };
    let settings = Settings {
        limits: limits.clone(),
        ..Settings::default()
    };
    let roots: Vec<String> = (1..40).map(|n| format!("sqrt(10^9000+{n})")).collect();
    let roots = roots.join("+");
    let dense = expr("(x^50+3x^7+1)/(7x^49+5x^3+2)");
    let sine = expr("tan(ln(2)^20)+sin(sqrt(2))");
    let tidy = || drop(parse(&roots, &L).unwrap().tidy(&settings));
    let works: [(&str, &dyn Fn()); 3] = [
        ("39 long roots", &tidy),
        ("cancel high degrees", &|| drop(dense.simplify(&limits))),
        ("1,000 digits", &|| drop(sine.approx(1_000, &[], &limits))),
    ];
    for (name, work) in works {
        within(millis(100), name, || {
            END.set(Some(Instant::now() + millis(5)));
            work();
        });
    }
}

#[test]
fn the_small_preset() {
    let settings = Settings {
        limits: Limits::SMALL,
        ..Settings::default()
    };
    let small = |text: &str| parse(text, &settings.limits)?.tidy(&settings);
    assert_eq!(small("sin(pi/6)+1/3").unwrap().to_string(), "5/6");
    let nested = format!("{}1{}", "(".repeat(33), ")".repeat(33));
    for text in ["1000!", &nested] {
        assert_eq!(small(text).unwrap_err().kind(), &ErrorKind::TooLarge);
    }
}
