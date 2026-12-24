//! Zeros, peaks, crossings and the like.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::Limits;
use abacus_plot::{Curve, Found, Plane, Search, Slope, Special};
use proptest::prelude::*;
use std::f64::consts::TAU;

#[path = "../../abacus-cas/tests/common/mod.rs"]
mod common;

fn plane() -> Plane {
    Plane {
        center: [0.0, 0.0],
        scale: [20.0 / 320.0; 2],
        size: [320.0, 320.0],
    }
}

fn search_for(lines: &[&str]) -> Search {
    let curves = lines.iter().map(|text| {
        let curve = Curve::read(text, &Limits::DEFAULT).ok()?;
        Some((curve, (0.0, TAU)))
    });
    Search::new(curves.collect(), plane())
}

#[track_caller]
fn all(lines: &[&str]) -> Vec<Special> {
    let mut search = search_for(lines);
    assert!(search.work(usize::MAX));
    match search.specials() {
        Ok(specials) => specials.to_vec(),
        Err(_) => panic!("too many for {lines:?}"),
    }
}

/// The points of one kind on the first curve, as text, from left to right.
#[track_caller]
fn points(lines: &[&str], found: Found) -> Vec<String> {
    let mut points: Vec<_> = all(lines)
        .into_iter()
        .filter(|special| special.curve == 0 && special.found.contains(&found))
        .collect();
    points.sort_by(|a, b| {
        let key = |s: &Special| (s.point[0].value, s.point[1].value);
        key(a).partial_cmp(&key(b)).unwrap()
    });
    let text = |s: &Special| format!("{}, {}", s.point[0].text, s.point[1].text);
    points.iter().map(text).collect()
}

const CROSSING: Found = Found::Crossing { with: 1 };

#[test]
fn zeros_are_exact_or_marked() {
    assert_eq!(
        points(&["x^2-2"], Found::Zero),
        ["-1.414213562…, 0", "1.414213562…, 0"]
    );
    assert_eq!(points(&["x^3-x"], Found::Zero), ["-1, 0", "0, 0", "1, 0"]);
    assert_eq!(
        points(&["(x-1/3)*x"], Found::Zero),
        ["0, 0", "0.3333333333…, 0"]
    );
    let zeros = points(&["sin(x)"], Found::Zero);
    assert_eq!(zeros.len(), 7);
    assert_eq!(zeros[3..5], ["0, 0", "3.141592654…, 0"]);
    assert_eq!(points(&["e^x-5"], Found::Zero), ["1.609437912…, 0"]);
    assert_eq!(points(&["sqrt(x)"], Found::Zero), ["0, 0"]);
}

#[test]
fn double_zeros_are_found_once() {
    let specials = all(&["x^2"]);
    assert_eq!(specials.len(), 1);
    for found in [Found::Zero, Found::Valley, Found::MeetsY] {
        assert!(specials[0].found.contains(&found), "{found:?}");
    }
    assert_eq!(points(&["(x-1/3)^2"], Found::Zero), ["0.3333333333…, 0"]);
    assert_eq!(points(&["(x-sqrt(2))^2"], Found::Zero), ["1.414213562…, 0"]);
    assert_eq!(points(&["abs(x^2-2)"], Found::Zero).len(), 2);
    assert_eq!(points(&["x^400"], Found::Zero), ["0, 0"]);
}

#[test]
fn gaps_and_near_misses_are_no_zeros() {
    for text in [
        "1/x",
        "1/(x-0.001)",
        "floor(x)+1/2",
        "x^2+0.0001",
        "tan(x+1)/tan(x+1)",
        "0",
        "sin(x)^2+cos(x)^2-1",
    ] {
        assert_eq!(points(&[text], Found::Zero), [""; 0], "{text}");
    }
}

#[test]
fn peaks_and_valleys() {
    assert_eq!(points(&["x*e^(-x)"], Found::Peak), ["1, 0.3678794412…"]);
    assert_eq!(points(&["x^2-2"], Found::Valley), ["0, -2"]);
    assert_eq!(points(&["abs(x-1)"], Found::Valley), ["1, 0"]);
    assert_eq!(
        points(&["x^4-4x^2"], Found::Valley),
        [
            "-1.414213562…, -4.000000000…",
            "1.414213562…, -4.000000000…"
        ]
    );
    let peaks = points(&["sin(x)"], Found::Peak);
    assert_eq!(peaks.len(), 3);
    assert_eq!(peaks[1], "1.570796327…, 1");
    for text in ["x^3", "5", "e^x", "1/x^2", "abs(x-1)+abs(x+1)", "tan(x)"] {
        assert_eq!(points(&[text], Found::Peak), [""; 0], "{text}");
        assert_eq!(points(&[text], Found::Valley), [""; 0], "{text}");
    }
    let slope = |text: &str| {
        let specials = all(&[text]);
        let valley = specials.iter().find(|s| s.found.contains(&Found::Valley));
        valley.unwrap().slope.clone()
    };
    assert!(matches!(slope("(x-1)^2"), Slope::Value(n) if n.text == "0"));
    assert_eq!(slope("abs(x)"), Slope::None);
}

#[test]
fn crossings_of_functions() {
    assert_eq!(points(&["x^2", "x+2"], CROSSING), ["-1, 1", "2, 4"]);
    let near = "0.7390851332…";
    assert_eq!(
        points(&["cos(x)", "x"], CROSSING),
        [format!("{near}, {near}")]
    );
    // They only touch.
    assert_eq!(points(&["x^2", "2x-1"], CROSSING), ["1, 1"]);
    for other in ["x^2", "x*x", "x^2+1", "1/x-1/x+x^2"] {
        assert_eq!(points(&["x^2", other], CROSSING), [""; 0], "{other}");
    }
    assert_eq!(points(&["sin(x)^2", "1-cos(x)^2"], CROSSING), [""; 0]);
    assert_eq!(points(&["1/x", "0"], CROSSING), [""; 0]);
    // Both curves know about it.
    let specials = all(&["x^2", "x+2"]);
    let others = (specials.iter()).filter(|s| s.found.contains(&Found::Crossing { with: 0 }));
    assert_eq!(others.count(), 2);
}

#[test]
fn crossings_of_other_curves() {
    let circle = "(cos(t), sin(t))";
    assert_eq!(
        points(&[circle, "x"], CROSSING),
        [
            "-0.7071067812…, -0.7071067812…",
            "0.7071067812…, 0.7071067812…"
        ]
    );
    assert_eq!(points(&["x", circle], CROSSING).len(), 2);
    // It touches the circle at the bottom.
    assert_eq!(
        points(&["x^2-1", circle], CROSSING),
        ["-1, 0", "0, -1", "1, 0"]
    );
    assert_eq!(points(&[circle, "r = 1"], CROSSING), [""; 0]);
    let found = points(&[circle, "(cos(t)+1, sin(t))"], CROSSING);
    assert_eq!(found, ["0.5, -0.8660254038…", "0.5, 0.8660254038…"]);
}

#[test]
fn special_points_of_other_curves() {
    let cardioid = "r = 1+cos(θ)";
    assert_eq!(points(&[cardioid], Found::MeetsX), ["0, 0", "2, 0"]);
    assert_eq!(
        points(&[cardioid], Found::MeetsY),
        ["0, -1", "0, 0", "0, 1"]
    );
    let circle = "(cos(t), sin(t))";
    assert_eq!(points(&[circle], Found::Level), ["0, -1", "0, 1"]);
    assert_eq!(points(&[circle], Found::Upright), ["-1, 0", "1, 0"]);
    // It touches the axis there.
    assert_eq!(points(&["r = 2sin(θ)"], Found::MeetsX), ["0, 0"]);
    assert_eq!(points(&["(t-1, 2)"], Found::MeetsY), ["0, 2"]);
}

#[test]
fn only_what_is_seen_counts() {
    assert_eq!(points(&["x-11"], Found::Zero), [""; 0]);
    assert_eq!(points(&["x^2+20"], Found::Valley), [""; 0]);
    assert_eq!(points(&["x+3"], Found::MeetsY), ["0, 3"]);
}

#[test]
fn too_many_are_not_listed() {
    let mut search = search_for(&["sin(1000x)"]);
    assert!(search.work(usize::MAX));
    assert!(search.specials().is_err());
    // Another view, another count.
    assert!(all(&["sin(4x)"]).len() > 50);
}

#[test]
fn wild_curves_end_soon() {
    for text in [
        "sin(1/x)",
        "tan(100x)",
        "x^x",
        "floor(100x)",
        "sqrt(sin(x)-1)",
        "x^400",
        "r = sin(50θ)",
    ] {
        let mut search = search_for(&[text]);
        assert!(search.work(400_000), "{text}");
    }
}

#[test]
fn nothing_breaks_without_curves() {
    let mut search = Search::new(vec![None, None], plane());
    assert!(search.work(1));
    assert!(search.specials().unwrap().is_empty());
}

#[test]
fn steps_give_the_same_as_all_at_once() {
    let lines = ["x^3-x", "sin(x)", "r = 1+cos(θ)"];
    let mut slow = search_for(&lines);
    let mut rounds = 0;
    while !slow.work(500) {
        rounds += 1;
    }
    assert!(rounds > 5);
    assert_eq!(slow.specials().unwrap(), all(&lines));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn found_zeros_are_zeros(text in common::expression()) {
        let Ok(curve) = Curve::read(&text, &Limits::DEFAULT) else {
            return Ok(());
        };
        let mut search = Search::new(vec![Some((curve.clone(), (0.0, 1.0)))], plane());
        prop_assert!(search.work(usize::MAX));
        for special in search.specials().unwrap_or_default() {
            if special.found.contains(&Found::Zero) && !special.point[0].rounded {
                let [_, y] = curve.point(special.t).unwrap();
                prop_assert!(y.value.abs() < 1e-6, "{} at {}: {}", text, special.t, y.value);
            }
        }
    }
}
