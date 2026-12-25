//! Areas and lengths.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_cas::{Expr, Limits, Settings, parse};
use abacus_plot::{Curve, Measure, Measured, Number, Refused};
use proptest::prelude::*;

fn expr(text: &str) -> Expr {
    let typed = parse(text, &Limits::DEFAULT).unwrap();
    typed.tidy(&Settings::default()).unwrap()
}

fn curve(text: &str) -> Curve {
    match Curve::read(text, &Limits::DEFAULT) {
        Ok(curve) => curve,
        Err(mistake) => panic!("{text}: {mistake:?}"),
    }
}

fn start(line: &str, other: Option<&str>, from: &str, to: &str) -> Measure {
    Measure::new(curve(line), other.map(curve), [expr(from), expr(to)])
}

fn measure(line: &str, other: Option<&str>, from: &str, to: &str) -> Measured {
    let mut measure = start(line, other, from, to);
    assert!(measure.work(usize::MAX));
    measure.result().clone()
}

type Part = Option<Result<Number, Refused>>;

fn text(part: &Part) -> String {
    match part {
        None => "-".into(),
        Some(Ok(number)) => number.text.clone(),
        Some(Err(why)) => format!("{why:?}"),
    }
}

/// Integral, area and length as text.
fn texts(line: &str, from: &str, to: &str) -> [String; 3] {
    let found = measure(line, None, from, to);
    [&found.integral, &found.area, &found.length].map(text)
}

fn integral(line: &str, from: &str, to: &str) -> String {
    texts(line, from, to)[0].clone()
}

#[test]
fn areas_of_functions() {
    assert_eq!(texts("sin(x)", "0", "pi")[..2], ["2.000000000…", "-"]);
    assert_eq!(
        texts("sin(x)", "0", "2pi")[..2],
        ["0.000000000…", "4.000000000…"]
    );
    assert_eq!(
        texts("sin(x)", "pi", "0")[..2],
        ["-2.000000000…", "2.000000000…"]
    );
    assert_eq!(
        texts("ln(x)", "0", "1")[..2],
        ["-1.000000000…", "1.000000000…"]
    );
    assert_eq!(integral("e^x", "0", "1"), "1.718281828…");
    assert_eq!(integral("1/(1+x^2)", "-1", "1"), "1.570796327…");
    assert_eq!(integral("e^(-x^2)", "-10", "10"), "1.772453851…");
    assert_eq!(integral("abs(x-1/3)", "0", "1"), "0.2777777778…");
}

#[test]
fn polynomials_are_exact() {
    assert_eq!(
        texts("x^2", "0", "1"),
        ["0.3333333333…", "-", "1.478942858…"]
    );
    assert_eq!(texts("x", "0", "2")[..2], ["2", "-"]);
    assert_eq!(texts("x^3-x", "-1", "1")[..2], ["0", "0.5"]);
    assert_eq!(texts("(x-1)(x+2)", "1", "3")[..2], ["8.666666667…", "-"]);
    assert_eq!(texts("3", "2", "5"), ["9", "-", "3"]);
    assert_eq!(texts("0.1x", "0", "1")[0], "0.05");
    assert_eq!(texts("pi*x", "0", "1")[0], "1.570796327…");
    assert_eq!(texts("x", "2", "2"), ["0", "-", "0"]);
    assert_eq!(texts("sin(x)", "2", "2"), ["0", "-", "0"]);
}

#[test]
fn lengths() {
    assert_eq!(texts("3x/4", "0", "4")[2], "5");
    assert_eq!(texts("sqrt(1-x^2)", "-1", "1")[2], "3.141592654…");
    assert_eq!(texts("(cos(t), sin(t))", "0", "2pi")[2], "6.283185307…");
    assert_eq!(texts("(t-sin(t), 1-cos(t))", "0", "2pi")[2], "8.000000000…");
    assert_eq!(texts("floor(x)", "0", "3")[2], "-");
}

#[test]
fn areas_of_other_curves() {
    let circle = texts("(cos(t), sin(t))", "0", "2pi");
    assert_eq!(circle[..2], ["-3.141592654…", "-"]);
    assert_eq!(
        texts("r = 1+cos(θ)", "0", "2pi"),
        ["-", "4.712388980…", "8.000000000…"]
    );
    assert_eq!(texts("r = 2", "0", "4pi")[1], "25.13274123…");
    assert_eq!(texts("r = θ", "0", "1")[1], "0.1666666667…");
}

#[test]
fn areas_between_functions() {
    let between = |a, b, from, to| {
        let found = measure(a, Some(b), from, to);
        assert!(found.integral.is_none() && found.length.is_none());
        text(&found.area)
    };
    assert_eq!(between("x^2", "x", "0", "1"), "0.1666666667…");
    assert_eq!(between("x", "x^2", "0", "1"), "0.1666666667…");
    assert_eq!(between("x^3", "x", "-1", "1"), "0.5");
    assert_eq!(between("sin(x)", "cos(x)", "0", "pi"), "2.828427125…");
    assert_eq!(between("x^2", "x^2", "0", "1"), "0");
}

#[test]
fn jumps_and_open_edges() {
    assert_eq!(integral("floor(x)", "0", "3"), "3.000000000…");
    assert_eq!(integral("1/sqrt(x)", "0", "1"), "2.000000000…");
    assert_eq!(integral("1/sqrt(1-x)", "0", "1"), "2.000000000…");
    assert_eq!(integral("1/sqrt(4-x^2)", "-2", "2"), "3.141592654…");
    // One missing point does no harm.
    assert_eq!(integral("sin(x)/x", "-1", "1"), "1.892166141…");
}

#[test]
fn unlimited_or_missing_parts_are_refused() {
    for (text, from, to) in [
        ("1/x", "-1", "1"),
        ("1/x", "0", "1"),
        ("1/x^2", "-1", "1"),
        ("1/x^2", "0", "1"),
        ("1/(x-0.3)^2", "0", "1"),
        ("tan(x)", "0", "3"),
        ("sqrt(x-5)", "0", "1"),
        ("sqrt(x-0.5)", "0", "1"),
        ("x!", "0", "3"),
    ] {
        let found = measure(text, None, from, to);
        assert!(
            matches!(found.integral, Some(Err(_))),
            "{text}: {:?}",
            found.integral
        );
        assert!(!matches!(found.area, Some(Ok(_))), "{text}");
    }
    let gap = |text, from, to| measure(text, None, from, to).integral == Some(Err(Refused::Gap));
    assert!(gap("sqrt(x-5)", "0", "1"));
    assert!(gap("1/x", "-1", "1"));
}

#[test]
fn wild_curves_end_and_do_not_lie() {
    let mut wild = start("sin(1/x)", None, "0", "1");
    assert!(wild.work(400_000));
    if let Some(Ok(number)) = &wild.result().integral {
        assert!((number.value - 0.504_067_061_906_928_4).abs() < 1e-3 * number.value);
        assert!(number.text.starts_with("0.50"), "{}", number.text);
    }
    let mut wild = start("tan(100x)", None, "0", "1");
    assert!(wild.work(400_000));
    assert!(matches!(wild.result().integral, Some(Err(_))));
    let mut waves = start("sin(100x)", None, "0", "pi/100");
    assert!(waves.work(usize::MAX));
    assert_eq!(text(&waves.result().integral), "0.02000000000…");
}

#[test]
fn steps_give_the_same_as_all_at_once() {
    let mut slow = start("sin(x)", None, "0", "2pi");
    let mut rounds = 0;
    while !slow.work(300) {
        rounds += 1;
    }
    assert!(rounds > 3);
    assert_eq!(*slow.result(), measure("sin(x)", None, "0", "2pi"));
}

/// Whether each digit that is shown is right, with the last one rounded.
fn is_honest(shown: &Part, exact: f64) -> bool {
    let Some(Ok(number)) = shown else {
        return matches!(shown, Some(Err(Refused::Unreliable)));
    };
    let digits = number.text.trim_start_matches(['-', '0', '.']).chars();
    let count = digits.filter(char::is_ascii_digit).count() as i32;
    let first = exact.abs().log10().floor() as i32;
    let read: f64 = number.text.replace('…', "").parse().unwrap();
    (read - exact).abs() <= 0.501 * 10f64.powi(first + 1 - count)
}

#[test]
fn narrow_peaks_are_not_missed() {
    let root = std::f64::consts::PI.sqrt();
    for (line, from, to, exact) in [
        ("e^(-x^2)", "-1000", "900", root),
        ("e^(-x^2)", "-500", "400", root),
        ("e^(-x^2/2)/sqrt(2pi)", "-300", "200", 1.0),
        ("1+e^(-10000(x-3)^2)", "0", "10", 10.0 + root / 100.0),
        ("1+e^(-((x-0.3)*10000)^2)", "0", "1", 1.0 + root / 1e4),
        ("1+e^(-((x-0.30013)*1000000)^2)", "0", "1", 1.0 + root / 1e6),
        (
            "1+1/(1+((x-0.30013)*1000000)^2)",
            "0",
            "1",
            1.0 + 1e-6 * (300_130f64.atan() + 699_870f64.atan()),
        ),
        ("1/(1+x^2)", "-10000", "9000", 1e4f64.atan() + 9e3f64.atan()),
    ] {
        let found = measure(line, None, from, to).integral;
        assert!(matches!(found, Some(Ok(_))), "{line}: {found:?}");
        assert!(is_honest(&found, exact), "{line}: {} {exact}", text(&found));
    }
}

#[test]
fn a_tiny_error_does_not_change_the_last_digit() {
    // The value ends in …2774981, and is calculated as …2775048.
    let width = 158_489.319_246_111_4;
    let line = format!("e^(-({width}*(x-29))^2)");
    let found = measure(&line, None, "14", "43").integral;
    let exact = std::f64::consts::PI.sqrt() / width;
    assert!(is_honest(&found, exact), "{} {exact}", text(&found));
    assert!(matches!(found, Some(Ok(_))));
}

/// With these edges, a step of the first look lands beside the top, but not on it. Even what is
/// between the two has some weight then.
#[test]
fn nothing_is_left_out_at_the_top_of_a_narrow_peak() {
    let (width, steep) = (10f64.powf(4.3), 1e5f64);
    for (line, exact) in [
        (
            format!("e^(-({width}*x)^2)"),
            std::f64::consts::PI.sqrt() / width,
        ),
        (
            format!("1/(1+({steep}*x)^2)"),
            ((58.0 * steep).atan() + (232.0 * steep).atan()) / steep,
        ),
    ] {
        let found = measure(&line, None, "-58", "232").integral;
        assert!(is_honest(&found, exact), "{line}: {} {exact}", text(&found));
        assert!(matches!(found, Some(Ok(_))), "{line}");
    }
}

#[test]
fn canceled_digits_are_not_shown() {
    // Near 0, an f64 has no digits left of this.
    let found = measure("(1-cos(x))/x^2", None, "-1", "1").integral;
    assert!(is_honest(&found, 0.972_770_752), "{}", text(&found));
    assert!(matches!(found, Some(Ok(_))));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    /// The factor keeps it from being a polynomial, without changing its value.
    #[test]
    fn calculated_digits_are_right(
        factors in proptest::collection::vec(-5..=5i32, 1..5),
        from in -3..=3i32,
        size in 1..=4i32,
    ) {
        let terms = factors.iter().enumerate().map(|(n, c)| format!("({c})*x^{}", n + 1));
        let polynomial = terms.collect::<Vec<_>>().join("+");
        let hidden = format!("({polynomial})*(sin(x)^2+cos(x)^2)");
        let (from, to) = (from.to_string(), (from + size).to_string());
        let exact = measure(&polynomial, None, &from, &to).integral.unwrap().unwrap();
        let found = measure(&hidden, None, &from, &to).integral.unwrap().unwrap();
        prop_assert!(found.rounded || factors.iter().all(|c| *c == 0));
        let digits = found.text.trim_start_matches(['-', '0', '.']).chars();
        let count = digits.filter(char::is_ascii_digit).count() as i32;
        let near = 0.51 * 10f64.powi(1 - count) * exact.value.abs().max(1e-9);
        prop_assert!((found.value - exact.value).abs() <= near.max(1e-9), "{} {}", found.text, exact.text);
    }

    /// Bells of any width and place, with edges on both sides far from them.
    #[test]
    fn bells_are_found_anywhere(
        power in 0..=60i32,
        center in -30..=30i32,
        left in 1..=300i32,
        right in 1..=300i32,
    ) {
        let width = 10f64.powf(f64::from(power) / 10.0);
        let (from, to) = (center - left, center + right);
        let line = format!("e^(-({width}*(x-({center})))^2)");
        let found = measure(&line, None, &from.to_string(), &to.to_string()).integral;
        // Cut off by the edges, it is a little less.
        let rest = libm::erf(width * f64::from(left)) + libm::erf(width * f64::from(right));
        let exact = std::f64::consts::PI.sqrt() / width * rest / 2.0;
        prop_assert!(is_honest(&found, exact), "{line} {from} {to}: {} {exact}", text(&found));
    }
}

#[test]
fn a_missing_point_at_an_edge_does_no_harm() {
    for (line, from, to, exact) in [
        // Worked out from their series.
        ("(1-cos(x))/x^2", "0", "1/2", 0.24827254182381212),
        ("(1-cos(x))/x^2", "-1/2", "0", 0.24827254182381212),
        ("sin(x)/x", "0", "1", 0.946_083_070_367_183),
        ("(e^x-1)/x", "0", "1", 1.317_902_151_454_403_9),
    ] {
        let found = measure(line, None, from, to).integral;
        assert!(is_honest(&found, exact), "{line}: {}", text(&found));
        assert!(matches!(found, Some(Ok(_))), "{line}: {}", text(&found));
    }
    // Here more than a point is missing.
    for line in [
        "1/x",
        "(1-cos(x))/x^3",
        "(1-cos(x))/x^4",
        "ln(x)/x",
        "sin(1/x)/x",
    ] {
        let found = text(&measure(line, None, "0", "1/2").integral);
        assert!(
            ["Gap", "Unreliable"].contains(&found.as_str()),
            "{line}: {found}"
        );
    }
}

#[test]
fn numbers_on_the_way_may_be_huge() {
    let bell = "e^(-x)/(1+e^(-x))^2";
    for (line, from, to, exact) in [
        (bell, "-727", "700", 1.0),
        (bell, "-1000", "1000", 1.0),
        (
            "e^x/(1+e^x)",
            "-10",
            "1000",
            1000.0 - (1.0 + (-10f64).exp()).ln(),
        ),
        ("(e^x-e^(-x))/(e^x+e^(-x))", "-800", "900", 100.0),
    ] {
        let found = measure(line, None, from, to);
        assert!(
            matches!(found.integral, Some(Ok(_))),
            "{line}: {}",
            text(&found.integral)
        );
        assert!(
            is_honest(&found.integral, exact),
            "{line}: {}",
            text(&found.integral)
        );
        assert!(
            matches!(found.length, Some(Ok(_))),
            "{line}: {}",
            text(&found.length)
        );
    }
}

#[test]
fn many_waves_are_added_up() {
    let whole = |line, from, to| texts(line, from, to)[..2].to_vec();
    assert_eq!(
        whole("sin(x)", "0", "400pi"),
        ["0.000000000…", "800.0000000…"]
    );
    assert_eq!(
        whole("sin(100x)", "0", "8pi"),
        ["0.000000000…", "16.00000000…"]
    );
    assert_eq!(integral("abs(sin(x))", "0", "400pi"), "800.0000000…");
    assert_eq!(integral("floor(x)", "0", "300"), "44850.00000…");
    for (line, from, to, exact) in [
        ("sin(x)", "0", "1000", 1.0 - 1000f64.cos()),
        ("sin(100x)", "0", "10", (1.0 - 1000f64.cos()) / 100.0),
        ("sin(100x)", "0", "30", (1.0 - 3000f64.cos()) / 100.0),
    ] {
        let found = measure(line, None, from, to).integral;
        assert!(
            matches!(found, Some(Ok(_))),
            "{line} to {to}: {}",
            text(&found)
        );
        assert!(
            is_honest(&found, exact),
            "{line} to {to}: {} {exact}",
            text(&found)
        );
    }
}

#[test]
fn waves_too_short_to_be_seen_give_no_wrong_area() {
    // Whole numbers of waves, with about as many or a multiple of the steps that are looked at.
    for waves in [400, 1010, 1990, 2010, 4010, 7990, 8010] {
        let line = format!("sin(2pi*{waves}*x)");
        let found = measure(&line, None, "0", "1");
        let area = 2.0 / std::f64::consts::PI;
        let Some(Ok(integral)) = &found.integral else {
            continue;
        };
        assert!(integral.value.abs() < 1e-9, "{waves}: {}", integral.text);
        assert!(
            is_honest(&found.area, area),
            "{waves}: {}",
            text(&found.area)
        );
    }
}
