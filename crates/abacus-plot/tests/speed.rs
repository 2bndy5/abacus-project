//! Limits on time, which only a release build keeps:
//! `cargo test --release -p abacus-plot --test speed -- --ignored`
#![allow(clippy::unwrap_used, clippy::print_stdout)]

use abacus_cas::Limits;
use abacus_plot::{Curve, Plane, Trace};
use std::time::{Duration, Instant};

/// Moving the view with ten curves must leave time for 60 pictures per second.
#[test]
#[ignore = "needs a release build"]
fn ten_curves_are_traced_in_a_frame() {
    let view = Plane {
        center: [0.0; 2],
        scale: [20.0 / 1200.0; 2],
        size: [1200.0, 800.0],
    };
    let curves: Vec<_> = (1..=10)
        .map(|n| Curve::read(&format!("{n}*sin(x)*e^(-x/5)"), &Limits::DEFAULT).unwrap())
        .collect();
    let trace_all = || {
        let start = Instant::now();
        for curve in &curves {
            let mut trace = Trace::new(curve.path().clone(), view.across());
            while !trace.work(&view, 10_000) {}
            assert!(!trace.lines().is_empty());
        }
        start.elapsed()
    };
    // The best of a few, since other programs run too.
    let best = (0..20).map(|_| trace_all()).min().unwrap();
    println!("ten curves: {best:?}");
    assert!(best < Duration::from_millis(16), "{best:?}");
}
