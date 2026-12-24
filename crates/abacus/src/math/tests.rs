#![allow(clippy::unwrap_used, clippy::panic)]

use super::*;
use abacus_cas::{Limits, parse};
use proptest::prelude::*;

const SIZE: f32 = 20.0;

/// Every character is half as wide as the text size.
fn width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size / 2.0
}

fn draw(text: &str) -> Layout {
    layout(&parse(text, &Limits::DEFAULT).unwrap(), SIZE, &width)
}

/// The texts from left to right.
fn texts(layout: &Layout) -> Vec<&str> {
    let texts = layout.items.iter().filter_map(|item| match item {
        Item::Text { text, .. } => Some(text.as_str()),
        Item::Line { .. } => None,
    });
    texts.collect()
}

fn lines(layout: &Layout) -> Vec<&[(f32, f32)]> {
    let lines = layout.items.iter().filter_map(|item| match item {
        Item::Line { points, .. } => Some(points.as_slice()),
        Item::Text { .. } => None,
    });
    lines.collect()
}

/// Where a text stands: left, right, baseline and size.
#[track_caller]
fn find(layout: &Layout, wanted: &str) -> (f32, f32, f32, f32) {
    let found = layout.items.iter().find_map(|item| match item {
        Item::Text { text, x, y, size } if text == wanted => {
            Some((*x, x + width(text, *size), *y, *size))
        }
        _ => None,
    });
    found.unwrap_or_else(|| panic!("no {wanted} in {:?}", texts(layout)))
}

#[test]
fn a_fraction_has_its_parts_centered_on_a_bar() {
    let drawn = draw("sqrt(2)/3");
    let [root, bar] = lines(&drawn)[..] else {
        panic!("{drawn:?}")
    };
    let [(left, y), (right, end)] = bar[..] else {
        panic!("{bar:?}")
    };
    assert_eq!(y, end);
    let root_left = root.iter().map(|p| p.0).fold(f32::MAX, f32::min);
    let root_right = root.iter().map(|p| p.0).fold(0.0, f32::max);
    assert!(left <= root_left && root_right <= right);
    let (two, three) = (find(&drawn, "2"), find(&drawn, "3"));
    assert!(two.2 < y && y < three.2 - 0.6 * three.3);
    let middle = (left + right) / 2.0;
    assert!(((three.0 + three.1) / 2.0 - middle).abs() < 0.01);
    assert!(((root_left + root_right) / 2.0 - middle).abs() < 0.5);
}

#[test]
fn powers_are_smaller_and_higher() {
    let drawn = draw("x^2");
    let (x, two) = (find(&drawn, "x"), find(&drawn, "2"));
    assert!(two.3 < x.3 && two.2 < x.2 - 0.2 * SIZE && two.0 >= x.1);
}

#[test]
fn powers_of_one_over_a_number_are_roots() {
    for text in ["x^(1/2)", "sqrt(x)"] {
        let drawn = draw(text);
        assert_eq!((texts(&drawn), lines(&drawn).len()), (vec!["x"], 1));
    }
    for text in ["x^(1/3)", "cbrt(x)", "root(x, 3)"] {
        let drawn = draw(text);
        assert_eq!((texts(&drawn), lines(&drawn).len()), (vec!["3", "x"], 1));
        let (three, x) = (find(&drawn, "3"), find(&drawn, "x"));
        assert!(three.3 < x.3 && three.1 < x.0 && three.2 < x.2);
    }
    assert_eq!(texts(&draw("x^(2/3)")), ["x", "2", "3"]);
}

#[test]
fn brackets_are_as_tall_as_what_they_hold() {
    assert_eq!(texts(&draw("(x+1)^2")), ["(", "x", "+", "1", ")", "2"]);
    let drawn = draw("(1/3)^x");
    let [left, bar, right] = lines(&drawn)[..] else {
        panic!("{drawn:?}")
    };
    let height = |points: &[(f32, f32)]| {
        let ys = || points.iter().map(|p| p.1);
        (ys().fold(f32::MAX, f32::min), ys().fold(0.0, f32::max))
    };
    let (one, three) = (find(&drawn, "1"), find(&drawn, "3"));
    for bracket in [left, right] {
        let (top, bottom) = height(bracket);
        assert!(
            top <= one.2 - 0.65 * one.3 && bottom >= three.2,
            "{drawn:?}"
        );
    }
    assert!(left[0].0 < bar[0].0 && bar[1].0 < right[0].0);
}

#[test]
fn signs_stand_where_they_are_needed() {
    for (text, expected) in [
        ("-x", vec!["−", "x"]),
        ("2x", vec!["2", "x"]),
        ("2*3^x", vec!["2", "×", "3", "x"]),
        ("x - 1", vec!["x", "−", "1"]),
        ("1/(2pi)", vec!["1", "2", "π"]),
        ("-x/3", vec!["−", "x", "3"]),
        ("x*(y + 1)", vec!["x", "·", "(", "y", "+", "1", ")"]),
        ("5!", vec!["5", "!"]),
        (
            "(x + 1)/2/(y + 1)",
            vec!["x", "+", "1", "2", "(", "y", "+", "1", ")"],
        ),
        ("sin(x)^2", vec!["sin", "(", "x", ")", "2"]),
        ("mod(x, 3)", vec!["mod", "(", "x", ",", "3", ")"]),
        ("abs(x)", vec!["x"]),
        ("floor(x)", vec!["x"]),
        ("1234567/2", vec!["1,234,567", "2"]),
    ] {
        assert_eq!(texts(&draw(text)), expected, "{text}");
    }
    // The minus sign is beside the bar, not above it.
    let drawn = draw("-x/3");
    assert!(find(&drawn, "−").1 <= lines(&drawn)[0][0].0);
}

#[test]
fn digits_are_grouped_in_threes() {
    for (number, grouped) in [
        ("123", "123"),
        ("1234", "1,234"),
        ("-1234.5678", "−1,234.5678"),
        ("-123456", "−123,456"),
        ("1.5e20", "1.5e20"),
        ("1.39…e-24", "1.39…e−24"),
        ("1234.5…", "1,234.5…"),
        ("0", "0"),
    ] {
        assert_eq!(group_digits(number), grouped);
    }
    let long = "30414093201713378043612608166064768844377641568960512000000000000";
    assert_eq!(texts(&draw(long)).len(), 1);
}

#[test]
fn deep_nesting_needs_little_stack() {
    let text = "sqrt(1+".repeat(100) + "x" + &")".repeat(100);
    let thread = std::thread::Builder::new().stack_size(512 * 1024);
    let handle = thread.spawn(move || draw(&text).size).unwrap();
    assert!(handle.join().unwrap().0 > 0.0);
}

fn expression() -> impl Strategy<Value = String> {
    let leaf = proptest::sample::select(vec!["x", "y", "2", "13", "1234567", "pi", "e"]);
    let leaf = leaf.prop_map(String::from);
    leaf.prop_recursive(6, 40, 2, |inner| {
        let part = inner.clone();
        prop_oneof![
            (
                part,
                proptest::sample::select(vec!["+", "-", "*", "/", "^"]),
                inner.clone()
            )
                .prop_map(|(a, op, b)| format!("({a}){op}({b})")),
            (
                proptest::sample::select(vec!["sqrt", "cbrt", "abs", "ceil", "sin", "-"]),
                inner
            )
                .prop_map(|(name, a)| format!("{name}({a})")),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn everything_stays_inside(text in expression()) {
        let drawn = draw(&text);
        let (width_of_all, height) = drawn.size;
        let inside = |x: f32, y: f32| {
            (-0.01..=width_of_all + 0.01).contains(&x) && (-0.01..=height + 0.01).contains(&y)
        };
        for item in &drawn.items {
            match item {
                Item::Text { text, x, y, size } => {
                    prop_assert!(*size >= SIZE * 0.55 - 0.01);
                    prop_assert!(inside(*x, y - 0.7 * size), "{text} in {drawn:?}");
                    prop_assert!(inside(x + width(text, *size), *y), "{text} in {drawn:?}");
                }
                Item::Line { points, .. } => {
                    prop_assert!(points.iter().all(|(x, y)| inside(*x, *y)), "{drawn:?}");
                }
            }
        }
    }
}

#[test]
fn long_numbers_are_shortened_honestly() {
    for (number, room, short) in [
        ("1.777777777777778…", 20, "1.777777777777778…"),
        ("1.777777777777778…", 8, "1.77777…"),
        ("123.4567", 7, "123.45…"),
        ("-123.4567", 8, "−123.45…"),
        // Whole digits are never just cut off.
        ("1234567890123", 9, "1.234…e12"),
        ("1000000000000", 8, "1e12"),
        ("1000000000000…", 8, "1…e12"),
        ("0.000012345678", 9, "1.234…e-5"),
        ("0.0123456789", 9, "0.012345…"),
        ("1.23456789e-30", 9, "1.23…e-30"),
        ("9.87654321…e30", 1, "9…e30"),
    ] {
        let short = short.replace('-', "−");
        let found = shorten(number, |text| text.chars().count() <= room);
        let limit = |text: &str| text.chars().count() <= room.max(5);
        assert_eq!(found.replace('-', "−"), short, "{number} in {room}");
        assert!(limit(&found), "{found} is longer than {room}");
    }
}
