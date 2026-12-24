//! Choosing the points of curves.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{Limits, Settings, parse};
use abacus_plot::{Curve, Look, Path, Plane, Trace};
use proptest::prelude::*;

#[path = "../../abacus-cas/tests/common/mod.rs"]
mod common;

const RANGE: (f64, f64) = (-10.0, 10.0);

fn plane() -> Plane {
    Plane {
        center: [0.0, 0.0],
        scale: [20.0 / 320.0; 2],
        size: [320.0, 320.0],
    }
}

type Lines = Vec<Vec<(f64, [f64; 2])>>;

fn path(text: &str) -> Path<2> {
    match Curve::read(text, &Limits::DEFAULT) {
        Ok(curve) => curve.path().clone(),
        Err(mistake) => panic!("{text}: {mistake:?}"),
    }
}

/// The lines, and how many evaluations they took.
fn trace(text: &str) -> (Lines, usize) {
    let mut trace = Trace::new(path(text), RANGE);
    assert!(trace.work(&plane(), usize::MAX));
    (trace.lines().to_vec(), trace.evaluations())
}

/// How far `p` is from the line between two places.
fn distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-300);
    let along = along.clamp(0.0, 1.0);
    (p[0] - a[0] - along * dx).hypot(p[1] - a[1] - along * dy)
}

/// Whether every point of the curve inside the view is close to a line.
fn follows(text: &str) {
    let (path, plane, (lines, _)) = (path(text), plane(), trace(text));
    let segments: Vec<_> = lines
        .iter()
        .flat_map(|line| line.windows(2).map(|pair| (pair[0], pair[1])))
        .collect();
    for step in 0..=5000 {
        let t = -10.0 + 0.004 * f64::from(step);
        let place = plane.place(path.at(t));
        let inside = place.iter().all(|c| (0.0..=320.0).contains(c));
        if !inside {
            continue;
        }
        let near = segments.iter().any(|(a, b)| {
            a.0 <= t && t <= b.0 && distance(place, plane.place(a.1), plane.place(b.1)) < 0.75
        });
        assert!(near, "{text} at {t}");
    }
}

#[test]
fn lines_follow_smooth_curves() {
    for text in [
        "x^2",
        "sin(x)",
        "5",
        "x^3-x",
        "e^x",
        "(5cos(t), 3sin(2t))",
        "r = 4cos(3t)",
    ] {
        follows(text);
    }
    let (lines, evaluations) = trace("x^2");
    assert_eq!(lines.len(), 1);
    assert!(evaluations < 2000, "{evaluations}");
    assert!(lines[0].iter().all(|(t, [x, y])| t == x && *y == x * x));
}

#[test]
fn lines_break_at_gaps_and_jumps() {
    for (text, pieces) in [
        ("1/x", 2),
        ("tan(x)", 7),
        ("1/(x-0.001)", 2),
        ("1/x^2", 2),
        ("floor(x+0.5)", 21),
        ("sqrt(x)", 1),
        ("abs(x)", 1),
        ("cbrt(x)", 1),
        ("x^400", 1),
        ("atan(10^9*x)", 1),
        ("ln(x)", 1),
        ("sqrt(x^2-1)", 2),
    ] {
        let (lines, evaluations) = trace(text);
        assert_eq!(lines.len(), pieces, "{text}");
        assert!(evaluations < 5000, "{text}: {evaluations}");
        if !text.starts_with("floor") {
            follows(text);
        }
    }
}

#[test]
fn ends_and_corners_are_found() {
    let plane = plane();
    let (lines, _) = trace("sqrt(x)");
    let start = plane.place(lines[0][0].1);
    assert!(
        (start[0] - 160.0).hypot(start[1] - 160.0) < 0.5,
        "{start:?}"
    );
    // It goes down to the edge of the view.
    let (lines, _) = trace("ln(x)");
    assert!(plane.place(lines[0][0].1)[1] > 320.0);
    let (lines, _) = trace("abs(x-0.3)");
    let corner = plane.place([0.3, 0.0]);
    let near = lines[0].iter().any(|(_, point)| {
        let place = plane.place(*point);
        (place[0] - corner[0]).hypot(place[1] - corner[1]) < 0.75
    });
    assert!(near);
}

#[test]
fn wild_curves_end() {
    for text in [
        "sin(1/x)",
        "tan(100x)",
        "x^x",
        "sin(1000x)",
        "floor(100x)",
        "sqrt(sin(1/x))",
    ] {
        let (lines, evaluations) = trace(text);
        assert!(evaluations <= 20_000, "{text}: {evaluations}");
        assert!(!lines.is_empty(), "{text}");
    }
    for text in ["sqrt(sin(x)-1.1)", "ln(-x^2)", "sqrt(-1-x^2)"] {
        let (lines, evaluations) = trace(text);
        assert!(lines.is_empty() && evaluations < 1000, "{text}");
    }
}

#[test]
fn steps_give_the_same_as_all_at_once() {
    for text in ["tan(x)", "sin(1/x)", "sqrt(x)"] {
        let mut slow = Trace::new(path(text), RANGE);
        let mut rounds = 0;
        while !slow.work(&plane(), 100) {
            rounds += 1;
        }
        assert!(rounds > 1);
        assert_eq!(slow.lines(), trace(text).0, "{text}");
    }
}

/// Looks at space from the side.
struct Space;

impl Look<3> for Space {
    fn place(&self, [x, y, z]: [f64; 3]) -> [f64; 2] {
        [160.0 + 50.0 * x + 20.0 * y, 160.0 - 50.0 * z - 10.0 * y]
    }

    fn size(&self) -> [f64; 2] {
        [320.0, 320.0]
    }
}

#[test]
fn curves_in_space_work_too() {
    let part = |text: &str| {
        let typed = parse(text, &Limits::DEFAULT).unwrap();
        let expr = typed.tidy(&Settings::default()).unwrap();
        expr.compile("t", &Limits::DEFAULT).unwrap()
    };
    let helix = Path::new([part("cos(t)"), part("sin(t)"), part("t/10")]);
    let mut trace = Trace::new(helix, RANGE);
    assert!(trace.work(&Space, usize::MAX));
    assert_eq!(trace.lines().len(), 1);
    let line = &trace.lines()[0];
    assert!(line.len() > 50);
    assert_eq!(line[line.len() - 1].1[2], 1.0);
}

#[test]
fn odd_ranges_are_harmless() {
    for range in [(1.0, 1.0), (f64::NAN, 1.0), (0.0, f64::INFINITY)] {
        let mut trace = Trace::new(path("x"), range);
        assert!(trace.work(&plane(), usize::MAX));
        assert!(trace.lines().is_empty());
    }
    let mut trace = Trace::new(path("(t, t)"), (3.0, -3.0));
    assert!(trace.work(&plane(), usize::MAX));
    assert_eq!(trace.lines().len(), 1);
}

#[test]
fn views_turn_points_into_places_and_back() {
    let mut plane = Plane {
        center: [3.0, -1.0],
        scale: [0.5, 0.25],
        size: [200.0, 100.0],
    };
    assert_eq!(plane.place([3.0, -1.0]), [100.0, 50.0]);
    assert_eq!(plane.place([4.0, 0.0]), [102.0, 46.0]);
    assert_eq!(plane.point([102.0, 46.0]), [4.0, 0.0]);
    plane.shift([10.0, -4.0]);
    assert_eq!(plane.place([4.0, 0.0]), [112.0, 42.0]);
    assert_eq!(plane.across(), (-52.0, 48.0));
}

#[test]
fn zooming_keeps_the_place_and_has_limits() {
    let close = |a: [f64; 2], b: [f64; 2]| (0..2).all(|i| (a[i] - b[i]).abs() < 1e-6);
    let mut plane = plane();
    let before = plane.point([40.0, 90.0]);
    plane.zoom([40.0, 90.0], [0.5, 0.5]);
    assert!(close(plane.point([40.0, 90.0]), before));
    assert_eq!(plane.scale, [10.0 / 320.0; 2]);
    plane.zoom([40.0, 90.0], [2.0, 1.0]);
    assert_eq!(plane.scale, [20.0 / 320.0, 10.0 / 320.0]);

    for (factor, center) in [(0.5, 0.0), (0.5, 1e6), (2.0, 0.0), (2.0, 1e6)] {
        let mut plane = Plane {
            center: [center, 3.0],
            ..self::plane()
        };
        for _ in 0..200 {
            plane.zoom([200.0, 100.0], [factor, factor]);
        }
        let wide = plane.scale[0] * 320.0;
        assert!(
            wide >= 1e-12 && wide >= plane.center[0].abs() * 1e-10,
            "{wide}"
        );
        assert!(wide <= 1.001e12);
        // Circles stay round at the limits.
        assert!((plane.scale[0] / plane.scale[1] - 1.0).abs() < 1e-9);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn random_curves_end_and_hold_only_real_points(text in common::expression()) {
        let Ok(curve) = Curve::read(&text, &Limits::DEFAULT) else {
            return Ok(());
        };
        let mut trace = Trace::new(curve.path().clone(), RANGE);
        prop_assert!(trace.work(&plane(), usize::MAX));
        prop_assert!(trace.evaluations() <= 20_000);
        for line in trace.lines() {
            prop_assert!(line.len() > 1);
            prop_assert!(line.windows(2).all(|pair| pair[0].0 < pair[1].0));
            prop_assert!(line.iter().all(|(_, [x, y])| x.is_finite() && y.is_finite()));
        }
    }
}

/// The curve can come into view and leave it again between two of the first points.
#[test]
fn far_away_valleys_are_drawn() {
    for (line, x) in [
        ("x^2", 0.0),
        ("(x-3*10^8)^2", 3e8),
        ("-(x+7*10^8)^2", -7e8),
        ("x^4", 0.0),
    ] {
        for width in [2e9, 7e9, 3e11, 1e15] {
            for off in [0.0, 0.123] {
                let view = Plane {
                    center: [off * width, 0.0],
                    scale: [width / 320.0; 2],
                    size: [320.0; 2],
                };
                let mut trace = Trace::new(path(line), view.across());
                assert!(trace.work(&view, usize::MAX));
                let nearest = trace
                    .lines()
                    .iter()
                    .flatten()
                    .map(|(t, point)| ((t - x).abs() / width).max(point[1].abs() / width));
                let nearest = nearest.fold(f64::INFINITY, f64::min);
                assert!(nearest < 0.01, "{line} {width} {off}: {nearest}");
                assert!(trace.evaluations() < 20_000);
            }
        }
    }
}
