//! Rules that hold for every expression, checked on random ones.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{AngleUnit, Error, ErrorKind, Expr, Limits, Node, Radix, Settings, parse};
use common::{POINTS, close, expression, value_of};
use proptest::prelude::*;

const L: Limits = Limits::DEFAULT;

/// Tidies valid text. Only size may stop it here.
fn tidy(text: &str) -> Result<Expr, Error> {
    parse(text, &L).unwrap().tidy(&Settings::default())
}

fn exact(text: &str) -> Expr {
    tidy(text).unwrap()
}

/// Builds an expression again from its parts.
fn rebuild(expr: &Expr) -> Result<Expr, Error> {
    let all = |parts: &[Expr]| parts.iter().map(rebuild).collect::<Result<Vec<_>, _>>();
    match expr.view() {
        Node::Sum(terms) => Expr::sum(all(terms)?, &L),
        Node::Product(factors) => Expr::product(all(factors)?, &L),
        Node::Power(base, exponent) => rebuild(base)?.power(&rebuild(exponent)?, &L),
        Node::Function(head, args) => Expr::function(*head, all(args)?, &L),
        _ => Ok(expr.clone()),
    }
}

proptest! {
    // Failures become named cases in `tidy.rs` instead of a file of seeds.
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn tidying_keeps_values(text in expression()) {
        let typed = parse(&text, &L).unwrap();
        let tidy = typed.tidy(&Settings::default());
        for (x, x_text) in POINTS {
            let Some(expected) = value_of(&typed, x) else { continue };
            let expr = match &tidy {
                Ok(expr) => expr,
                Err(error) if *error.kind() == ErrorKind::TooLarge => continue,
                Err(error) => panic!("{text} is {expected} at {x}, but tidying says: {error}"),
            };
            match expr.approx(20, &[("x", &exact(x_text))], &L) {
                Ok(found) => prop_assert!(
                    close(found.to_f64(), expected, 1e-6),
                    "{text} is {expected} at {x}, but {expr} is {found}"
                ),
                Err(error) if *error.kind() == ErrorKind::TooLarge => {}
                Err(error) => panic!("{text} is {expected} at {x}, but {expr} says: {error}"),
            }
        }
    }

    #[test]
    fn answers_in_degrees_read_back(text in expression()) {
        let settings = Settings { angle: AngleUnit::Degrees, ..Settings::default() };
        let Ok(expr) = parse(&text, &L).unwrap().tidy(&settings) else { return Ok(()) };
        let Ok(shown) = expr.for_angles(AngleUnit::Degrees, &L) else { return Ok(()) };
        let shown = shown.to_string();
        let back = match parse(&shown, &L).and_then(|typed| typed.tidy(&settings)) {
            Ok(back) => back,
            Err(error) if *error.kind() == ErrorKind::TooLarge => return Ok(()),
            Err(error) => panic!("{text} is shown as {shown}, which says: {error}"),
        };
        if back == expr {
            return Ok(());
        }
        for (_, x_text) in POINTS {
            let x = exact(x_text);
            let value = |expr: &Expr| expr.approx(20, &[("x", &x)], &L).map(|d| d.to_f64());
            if let (Ok(a), Ok(b)) = (value(&expr), value(&back)) {
                prop_assert!(close(a, b, 1e-9), "{text} is {a}, but {shown} is {b}");
            }
        }
    }

    #[test]
    fn the_fast_path_agrees_with_the_precise_one(text in expression()) {
        let typed = parse(&text, &L).unwrap();
        let Ok(expr) = tidy(&text) else { return Ok(()) };
        let fast = expr.compile("x", &L).unwrap();
        for (x, x_text) in POINTS {
            // Only where rounding on the way is harmless.
            if value_of(&typed, x).is_none() { continue }
            if let Ok(precise) = expr.approx(20, &[("x", &exact(x_text))], &L) {
                let found = fast.at(x);
                // An `f64` exponent cannot say that it is a third, so a negative base has no root.
                if found.is_nan() && has_computed_exponent(&expr) {
                    continue;
                }
                // Roots magnify a rounding error next to zero: sqrt(1e-16) is 1e-8.
                let near_zero = precise.to_f64() == 0.0 && found.abs() < 1e-4;
                prop_assert!(
                    near_zero || close(found, precise.to_f64(), 1e-6),
                    "{expr} at {x}: fast {found}, precise {precise}"
                );
            }
        }
    }

    #[test]
    fn more_digits_agree_with_fewer(text in expression(), tiny in 5..45, huge in 1..30) {
        // A jump turns a difference that is documented to be dropped into a visible one.
        let jumps = ["floor", "ceil", "sign", "mod", "gcd", "lcm", "!"];
        prop_assume!(!jumps.iter().any(|name| text.contains(name)));
        // Tiny and huge values are where digits get lost.
        let text = text.replacen("(x)", &format!("(1/10^{tiny})"), 2);
        let text = text.replacen("(x)", &format!("(10^{huge}+1/3)"), 1).replace("(x)", "(3/7)");
        let Ok(expr) = tidy(&text) else { return Ok(()) };
        if let (Ok(few), Ok(many)) = (expr.approx(12, &[], &L), expr.approx(60, &[], &L)) {
            let (few, many) = (few.to_string(), many.to_string());
            // A difference too small for the shorter request is documented to be 0.
            if few != "0" {
                let rounded = exact(&many).approx(12, &[], &L).unwrap().to_string();
                let off = exact(&format!("abs(({few})/({many})-1)*10^11"));
                let off = off.approx(5, &[], &L).unwrap().to_f64();
                prop_assert!(off <= 1.0, "{expr} is {few} or {rounded}");
            }
        }
    }

    #[test]
    fn tidying_again_changes_nothing(text in expression()) {
        if let Ok(expr) = tidy(&text) {
            let again = rebuild(&expr).unwrap();
            prop_assert_eq!(&again, &expr, "{} became {}", expr, again);
        }
    }

    #[test]
    fn printing_reads_back(text in expression()) {
        if let Ok(expr) = tidy(&text) {
            let printed = expr.to_string();
            let again = exact(&printed);
            prop_assert_eq!(&again, &expr, "{} reads back as {}", printed, again);
        }
    }

    #[test]
    fn expanding_and_simplifying_keep_values(text in expression()) {
        let typed = parse(&text, &L).unwrap();
        let Ok(expr) = tidy(&text) else { return Ok(()) };
        let simple = expr.simplify(&L);
        prop_assert!(simple.size() <= expr.size());
        for changed in [Ok(simple), expr.expand(&L)].into_iter().flatten() {
            for (x, x_text) in POINTS {
                let Some(expected) = value_of(&typed, x) else { continue };
                match changed.approx(20, &[("x", &exact(x_text))], &L) {
                    Ok(found) => prop_assert!(
                        close(found.to_f64(), expected, 1e-6),
                        "{text} is {expected} at {x}, but {changed} is {found}"
                    ),
                    Err(error) if *error.kind() == ErrorKind::TooLarge => {}
                    Err(error) => panic!("{text} is {expected} at {x}, but {changed} says: {error}"),
                }
            }
        }
    }

    #[test]
    fn derivatives_match_slopes(text in expression()) {
        let typed = parse(&text, &L).unwrap();
        let Ok(expr) = tidy(&text) else { return Ok(()) };
        let Ok(derivative) = expr.diff("x", &L) else { return Ok(()) };
        let derivative = derivative.compile("x", &L).unwrap();
        for (x, _) in POINTS {
            let slope = |step: f64| {
                let above = value_of(&typed, x + step)?;
                let below = value_of(&typed, x - step)?;
                let here = value_of(&typed, x)?;
                // At a corner or cusp the two sides disagree.
                close((above - here) / step, (here - below) / step, 1e-2)
                    .then_some((above - below) / (2.0 * step))
            };
            if let (Some(near), Some(far)) = (slope(1e-5), slope(2e-5))
                // Rounding hides a slope that is tiny next to the value.
                && value_of(&typed, x).is_some_and(|value| value.abs() < 1e4 * near.abs().max(1e-3))
                && close(near, far, 1e-5)
            {
                let found = derivative.at(x);
                // Documented: a flat stretch at 0 under a root or changing power is undefined.
                if found.is_nan() && near == 0.0 {
                    continue;
                }
                prop_assert!(
                    close(found, near, 1e-3),
                    "the slope of {text} at {x} is {near}, not {found}"
                );
            }
        }
    }

    #[test]
    fn digits_in_other_bases_read_back(value in any::<i64>(), factor in any::<i64>()) {
        let number = exact(&format!("{value}*{factor}"));
        let Node::Number(whole) = number.view() else { panic!("{number}") };
        for radix in Radix::ALL {
            let digits = whole.digits_in(*radix, 200).unwrap();
            let (sign, digits) = digits.strip_prefix('-').map_or(("", &*digits), |one| ("-", one));
            for text in [
                format!("{sign}{}({digits})", radix.name()),
                format!("{sign}{}{digits}", radix.prefix()),
            ] {
                prop_assert_eq!(&exact(&text), &number, "{}", text);
            }
        }
    }

    #[test]
    fn nothing_panics(text in prop_oneof!["\\PC{0,30}", token_soup()]) {
        if let Err(error) = parse(&text, &L) {
            let span = error.span().unwrap();
            prop_assert!(text.get(span).is_some());
        } else if let Ok(expr) = tidy(&text) {
            let one = Expr::integer(1);
            let values = [("x", &one), ("y", &one)];
            let _ = expr.approx(20, &values, &L);
            if let Ok(fast) = expr.compile("x", &L) {
                fast.at(1.0);
            }
        }
    }
}

fn has_computed_exponent(expr: &Expr) -> bool {
    match expr.view() {
        Node::Power(base, exponent) => {
            !matches!(exponent.view(), Node::Number(_)) || has_computed_exponent(base)
        }
        Node::Sum(parts) | Node::Product(parts) | Node::Function(_, parts) => {
            parts.iter().any(has_computed_exponent)
        }
        _ => false,
    }
}

/// Valid tokens in random order.
fn token_soup() -> impl Strategy<Value = String> {
    let tokens = vec![
        "1", "2", "9", "0", ".5", "1e3", "x", "y", "e", "pi", "+", "-", "*", "/", "^", "!", "(",
        ")", ",", "√", "×", "sin(", "ln(", "sqrt(", "mod(", "root(", "atanh(", "gcd(", "x)", "9)",
        "^9", "!)", " ", "0x", "0b", "hex(", "bin(", "F", "_",
    ];
    proptest::collection::vec(proptest::sample::select(tokens), 0..14).prop_map(|t| t.concat())
}
