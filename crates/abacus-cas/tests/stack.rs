//! Input nested to the limit must fit in a small stack.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus_cas::{Expr, Limits, Settings, parse};

/// Half of the 1 MiB that Windows and wasm give a program by default.
const STACK: usize = 512 * 1024;

#[test]
fn input_nested_to_the_limit_fits_in_a_small_stack() {
    let work = || {
        let (open, close) = ("(1+2*-".repeat(63), ")".repeat(63));
        for text in [
            format!("{open}x{close}"),
            "(".repeat(100_000),
            "2^".repeat(100_000),
            format!("{}x{}", "sin(".repeat(127), ")".repeat(127)),
            format!("{}x{}", "sqrt(1+".repeat(127), ")".repeat(127)),
            format!("{}x", "2^".repeat(127)),
            format!("{}x{}", "(1+y*".repeat(127), ")".repeat(127)),
        ] {
            if let Ok(typed) = parse(&text, &Limits::DEFAULT)
                && let Ok(expr) = typed.tidy(&Settings::default())
            {
                expr.to_string();
                let _ = expr.expand(&Limits::DEFAULT);
                let _ = expr.diff("x", &Limits::DEFAULT);
                expr.simplify(&Limits::DEFAULT);
                expr.compile("x", &Limits::DEFAULT)
                    .map(|fast| fast.at(1.0))
                    .ok();
                let _ = expr.approx(
                    10,
                    &[("x", &Expr::integer(2)), ("y", &Expr::integer(3))],
                    &Limits::DEFAULT,
                );
            }
        }
    };
    let thread = std::thread::Builder::new().stack_size(STACK);
    thread.spawn(work).unwrap().join().unwrap();
}
