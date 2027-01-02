//! What tidying does to an expression, and how the result prints.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

mod common;

use abacus_cas::{AngleUnit, ErrorKind, Expr, Limits, Settings, Undefined, parse};
use common::{all_tidy, expr, tidy, tidy_err};

const L: Limits = Limits::DEFAULT;

#[test]
fn sums_gather_like_terms() {
    all_tidy(&[
        ("0.1+0.2", "3/10"),
        ("x+2+x", "2x + 2"),
        ("2+2x", "2x + 2"),
        ("x-x", "0"),
        ("1+x^2+3x", "x^2 + 3x + 1"),
        ("x-(y+1)", "x - y - 1"),
        ("-x", "-x"),
        ("-(x+1)", "-x - 1"),
        ("x/2+x/3", "5x/6"),
        ("y+2x", "2x + y"),
        ("--x", "x"),
    ]);
}

#[test]
fn products_gather_like_powers() {
    all_tidy(&[
        ("x*x^2", "x^3"),
        ("x/x", "1"),
        ("(x+1)(x+1)", "(x + 1)^2"),
        ("(x+1)/(x+1)", "1"),
        ("x*0", "0"),
        ("y*x", "x*y"),
        ("2^x*2^y", "2^(x + y)"),
        ("2^x*2^3", "8*2^x"),
        ("2^x/2^x", "1"),
        ("x^y*x", "x^(y + 1)"),
        ("2*3x*y*5", "30x*y"),
        ("2(x+1)y", "2y*(x + 1)"),
    ]);
}

#[test]
fn numbers_multiply_into_a_lone_sum() {
    all_tidy(&[
        ("2(x+1)", "2x + 2"),
        ("(2x+2)/2", "x + 1"),
        ("(x+1)^2", "(x + 1)^2"),
    ]);
}

#[test]
fn whole_powers() {
    all_tidy(&[
        ("(2x)^3", "8x^3"),
        ("(-2)^2", "4"),
        ("-2^2", "-4"),
        ("x^-2", "1/x^2"),
        ("1^x", "1"),
        ("x^0", "1"),
        ("0^pi", "0"),
        ("0^x", "0^x"),
        ("x^1", "x"),
        ("(x^2)^3", "x^6"),
        ("(x^y)^2", "x^(2y)"),
        ("2^-3", "1/8"),
        ("(x*y)^-1", "1/(x*y)"),
        ("x^(-y)", "x^(-y)"),
        ("(-x)^3", "-x^3"),
        ("(2/3)^x", "(2/3)^x"),
        ("(-2)^x", "(-2)^x"),
        ("(x^y)^z", "(x^y)^z"),
    ]);
}

#[test]
fn fractions_print_on_one_line() {
    all_tidy(&[
        ("x/3", "x/3"),
        ("2x/3", "2x/3"),
        ("1/x", "1/x"),
        ("-1/x", "-1/x"),
        ("x/(2y)", "x/(2y)"),
        ("x/y/z", "x/(y*z)"),
        ("x/(y+1)", "x/(y + 1)"),
        ("1/2x", "x/2"),
        ("x/2/(pi+x)", "x/2/(x + pi)"),
        ("1/(2x+2)", "1/(2x + 2)"),
        ("x/2/(y+1)^2", "x/(2(y + 1)^2)"),
    ]);
}

#[test]
fn a_number_never_runs_into_a_name_that_starts_with_e() {
    all_tidy(&[
        ("2*e3", "2*e3"),
        ("2*e", "2*e"),
        ("2*E3", "2*E3"),
        ("2e^x", "2*e^x"),
        ("2pi", "2pi"),
    ]);
    assert_ne!(expr("2*e3"), expr("2e3"));
}

#[test]
fn undefined_results_point_at_their_cause() {
    let undefined = ErrorKind::Undefined;
    assert_eq!(
        tidy_err("1/0"),
        (undefined(Undefined::DivisionByZero), Some(2..3))
    );
    assert_eq!(
        tidy_err("0*(1/0)"),
        (undefined(Undefined::DivisionByZero), Some(5..6))
    );
    assert_eq!(
        tidy_err("1/(x-x)"),
        (undefined(Undefined::DivisionByZero), Some(2..7))
    );
    assert_eq!(
        tidy_err("1+0^0"),
        (undefined(Undefined::ZeroToZero), Some(2..5))
    );
    assert_eq!(
        tidy_err("0^-1"),
        (undefined(Undefined::DivisionByZero), Some(0..4))
    );
}

#[test]
fn sizes_are_limited() {
    assert_eq!(tidy_err("9^9^9^9").0, ErrorKind::TooLarge);
    assert_eq!(tidy_err("(x+10^9000)*10^9000").0, ErrorKind::TooLarge);
    assert_eq!(tidy(&vec!["1"; 10_000].join("+")), "10000");
    let distinct: Vec<String> = (0..9_000).map(|i| format!("x{i}")).collect();
    assert_eq!(expr(&distinct.join("+")), expr(&distinct.join("+")));
}

#[test]
fn variables_need_a_free_name() {
    assert!(Expr::variable("x_1").is_ok());
    for name in ["hex", "bin", "oct", "", "1x", "x y", "pi", "sin", "é"] {
        assert!(Expr::variable(name).is_err(), "{name}");
    }
}

#[test]
fn degrees_of_nesting_that_parse_also_tidy() {
    let text = format!("{}x{}", "(1+y*".repeat(127), ")".repeat(127));
    assert!(parse(&text, &Limits::DEFAULT).is_ok());
    expr(&text);
}

#[test]
fn numeric_roots_are_exact_and_unique() {
    all_tidy(&[
        ("sqrt(8)", "2sqrt(2)"),
        ("1/sqrt(2)", "sqrt(2)/2"),
        ("sqrt(2)*sqrt(3)", "sqrt(6)"),
        ("sqrt(6)/sqrt(2)", "sqrt(3)"),
        ("sqrt(1/2)", "sqrt(2)/2"),
        ("8^(1/3)", "2"),
        ("(-8)^(1/3)", "-2"),
        ("(-8)^(2/3)", "4"),
        ("cbrt(-27)", "-3"),
        ("4^(1/3)", "2^(2/3)"),
        ("2^(3/2)", "2sqrt(2)"),
        ("sqrt(2)*cbrt(2)", "2^(5/6)"),
        ("root(32,5)", "2"),
        ("root(8,1/2)", "64"),
        ("root(-8,1/2)", "64"),
        ("root(8,3/2)", "4"),
        ("root(8,-3)", "1/2"),
        ("sqrt(0)", "0"),
        ("sqrt(2)^2", "2"),
        ("sqrt(2)+sqrt(8)", "3sqrt(2)"),
    ]);
    assert_eq!(expr("sqrt(6)*cbrt(2)"), expr("2^(5/6)*sqrt(3)"));
    assert_eq!(expr("18^(1/3)"), expr("2^(1/3)*9^(1/3)"));
}

#[test]
fn roots_of_variables_keep_their_sign_right() {
    all_tidy(&[
        ("sqrt(x^2)", "abs(x)"),
        ("sqrt(x)^2", "x"),
        ("(x^3)^(1/3)", "x"),
        ("(x^(2/3))^(3/2)", "abs(x)"),
        ("(x^3)^(1/2)", "x^(3/2)"),
        ("sqrt(4x)", "2sqrt(x)"),
        ("sqrt(-4x)", "2sqrt(-x)"),
        ("sqrt(4x*y)", "2sqrt(x*y)"),
        ("sqrt(x^2*y)", "sqrt(x^2*y)"),
        ("cbrt(8x*y)", "2x^(1/3)*y^(1/3)"),
        ("sqrt(pi*x)", "sqrt(pi)*sqrt(x)"),
        ("abs(x)^2", "x^2"),
        ("abs(x)^3", "abs(x)^3"),
        ("(x^2)^(1/4)", "sqrt(abs(x))"),
        ("sqrt(x)*sqrt(x)", "x"),
        ("1/sqrt(x)", "1/sqrt(x)"),
        ("sqrt(e^x)", "e^(x/2)"),
        ("(2^x)^y", "2^(x*y)"),
    ]);
}

#[test]
fn trigonometry_is_exact_at_common_angles() {
    all_tidy(&[
        ("sin(pi/6)+1/3", "5/6"),
        ("cos(pi/4)", "sqrt(2)/2"),
        ("sin(7pi/6)", "-1/2"),
        ("cos(2pi/3)", "-1/2"),
        ("sin(1000pi)", "0"),
        ("cos(0)", "1"),
        ("tan(pi/3)", "sqrt(3)"),
        ("tan(3pi/4)", "-1"),
        ("tan(pi/6)", "sqrt(3)/3"),
        ("sec(0)", "1"),
        ("csc(pi/6)", "2"),
        ("cot(pi/2)", "0"),
        ("asin(1/2)", "pi/6"),
        ("asin(-sqrt(3)/2)", "-pi/3"),
        ("acos(-1)", "pi"),
        ("acos(-1/2)", "2pi/3"),
        ("acos(1/3)", "acos(1/3)"),
        ("atan(sqrt(3))", "pi/3"),
        ("atan(-1)", "-pi/4"),
        ("sin(1)", "sin(1)"),
        ("sin(pi/5)", "sin(pi/5)"),
    ]);
}

#[test]
fn odd_and_even_functions() {
    all_tidy(&[
        ("sin(-x)", "-sin(x)"),
        ("cos(-x)", "cos(x)"),
        ("sin(1-x)", "-sin(x - 1)"),
        ("sin(x-1)", "sin(x - 1)"),
        ("cos(1-x)", "cos(x - 1)"),
        ("abs(-3x)", "3abs(x)"),
        ("abs(x*y)", "abs(x)*abs(y)"),
        ("abs(abs(x))", "abs(x)"),
        ("abs(x^3)", "abs(x)^3"),
        ("abs(x^2)", "x^2"),
        ("abs(-pi)", "pi"),
        ("abs(1-x)", "abs(x - 1)"),
        ("tanh(-x)", "-tanh(x)"),
        ("sinh(0)", "0"),
        ("cosh(0)", "1"),
        ("acosh(1)", "0"),
        ("sign(-3)", "-1"),
        ("sign(0)", "0"),
    ]);
}

#[test]
fn logarithms_and_exponentials() {
    all_tidy(&[
        ("ln(1)", "0"),
        ("ln(e)", "1"),
        ("ln(e^x)", "x"),
        ("e^(ln(x))", "x"),
        ("exp(2ln(3))", "9"),
        ("e^(ln(x)/2)", "sqrt(x)"),
        ("ln(1/2)", "-ln(2)"),
        ("ln(sqrt(2))", "ln(2)/2"),
        ("ln(2^x)", "x*ln(2)"),
        ("log(1000)", "3"),
        ("log(8,2)", "3"),
        ("log(8,4)", "3/2"),
        ("log(0.001)", "-3"),
        ("10^log(x)", "x"),
        ("exp(x)", "e^x"),
        ("e^x*e^-x", "1"),
    ]);
}

#[test]
fn integer_functions() {
    all_tidy(&[
        ("5!", "120"),
        ("x!", "x!"),
        ("(x+1)!", "(x + 1)!"),
        ("2x!^2", "2x!^2"),
        ("(x!)!", "x!!"),
        ("floor(-5/2)", "-3"),
        ("ceil(-5/2)", "-2"),
        ("floor(x)", "floor(x)"),
        ("mod(-7,3)", "2"),
        ("mod(x,3)", "mod(x, 3)"),
        ("gcd(12,18)", "6"),
        ("lcm(4,6)", "12"),
        ("gcd(y,x)", "gcd(x, y)"),
    ]);
}

#[test]
fn a_degree_gives_the_same_root_as_a_number_and_as_a_variable() {
    for degree in ["2", "3", "-3", "1/2", "3/2"] {
        let number = expr(degree);
        let later = expr("root(64,n)").substitute(&[("n", &number)], &Limits::DEFAULT);
        assert_eq!(
            expr(&format!("root(64,{degree})")),
            later.unwrap(),
            "{degree}"
        );
    }
}

#[test]
fn values_outside_a_domain_are_errors() {
    for (text, reason) in [
        ("sqrt(-1)", Undefined::EvenRootOfNegative),
        ("(-1)^(1/4)", Undefined::EvenRootOfNegative),
        ("0^(-1/2)", Undefined::DivisionByZero),
        ("root(8,0)", Undefined::DivisionByZero),
        ("root(-8,2/3)", Undefined::EvenRootOfNegative),
        ("ln(0)", Undefined::LogOfNonPositive),
        ("log(-1)", Undefined::LogOfNonPositive),
        ("asin(2)", Undefined::OutOfDomain("asin")),
        ("acos(-2)", Undefined::OutOfDomain("acos")),
        ("acosh(0)", Undefined::OutOfDomain("acosh")),
        ("atanh(1)", Undefined::OutOfDomain("atanh")),
        ("atanh(-1)", Undefined::OutOfDomain("atanh")),
        ("tan(pi/2)", Undefined::OutOfDomain("tan")),
        ("csc(0)", Undefined::DivisionByZero),
        ("0.5!", Undefined::NeedsInteger("!")),
        ("(-1)!", Undefined::NeedsInteger("!")),
        ("gcd(1/2,x)", Undefined::NeedsInteger("gcd")),
        ("mod(x,0)", Undefined::DivisionByZero),
    ] {
        assert_eq!(tidy_err(text).0, ErrorKind::Undefined(reason), "{text}");
    }
    assert_eq!(tidy_err("1+sqrt(-1)").1, Some(2..10));
}

#[test]
fn angle_units() {
    let in_unit = |text: &str, angle| {
        let settings = Settings {
            angle,
            ..Settings::default()
        };
        parse(text, &settings.limits)
            .unwrap()
            .tidy(&settings)
            .unwrap()
            .to_string()
    };
    for (text, expected) in [
        ("sin(30)", "1/2"),
        ("asin(1/2)", "30"),
        ("sin(x)", "sin(pi*x/180)"),
        ("cot(45)", "1"),
        ("sinh(0)+tan(45)", "1"),
    ] {
        assert_eq!(in_unit(text, AngleUnit::Degrees), expected, "{text}");
    }
    assert_eq!(in_unit("sin(100)", AngleUnit::Gradians), "1");
    assert_eq!(in_unit("acos(0)", AngleUnit::Gradians), "100");
}

#[test]
fn signs_leave_sums_inside_products_and_powers() {
    all_tidy(&[
        ("(1+x)/pi/(-x)", "-(x + 1)/(pi*x)"),
        ("(1-x)(x-1)", "-(x - 1)^2"),
        ("(1-x)^2", "(x - 1)^2"),
        ("1/(1-x)", "-1/(x - 1)"),
        ("(1-x)^(1/3)", "-(x - 1)^(1/3)"),
        ("sqrt(1-x)", "sqrt(-x + 1)"),
        ("-(x-1)", "-x + 1"),
    ]);
}

#[test]
fn examples_from_the_design() {
    all_tidy(&[
        ("0.1 + 0.2", "3/10"),
        ("sin(pi/6) + 1/3", "5/6"),
        ("√2x", "sqrt(2)*x"),
        ("√8", "2sqrt(2)"),
        ("1/√2", "sqrt(2)/2"),
        ("√(x^2)", "abs(x)"),
        ("2^-3", "1/8"),
        ("1/2x", "x/2"),
        ("(x^2-1)/(x-1)", "(x^2 - 1)/(x - 1)"),
    ]);
    let slope = expr("sin(pi*x/180)").diff("x", &Limits::DEFAULT).unwrap();
    assert_eq!(slope, expr("(pi/180) * cos(pi*x/180)"));
    assert_eq!(tidy("3248!").len(), 9998);
}

#[test]
fn percent() {
    all_tidy(&[
        ("10%", "1/10"),
        ("200+10%", "220"),
        ("200-10%", "180"),
        ("200*10%", "20"),
        ("100+50+10%", "165"),
        ("200+10%*3", "2003/10"),
        ("200+10%+10%", "242"),
        ("-10%", "-1/10"),
        ("(200+10%)*2", "440"),
        ("200+(10%)", "2001/10"),
        ("x+10%", "11x/10"),
        ("50%%", "1/200"),
        ("5!%", "6/5"),
        ("2^50%", "sqrt(2)"),
    ]);
    let decimal = |text| parse(text, &L).unwrap().has_decimal();
    assert!(decimal("200+10%") && !decimal("200+10"));
}

#[test]
fn known_values_are_filled_in_before_tidying() {
    let settings = Settings::default();
    let (zero, third) = (expr("0"), expr("1/3"));
    let line = parse("ans/ans", &L).unwrap();
    let error = line.tidy_with(&settings, &[("ans", &zero)]).unwrap_err();
    let kind = ErrorKind::Undefined(Undefined::DivisionByZero);
    assert_eq!(error.kind(), &kind);

    let line = parse("sin(pi*m1/2) + ans*x", &L).unwrap();
    let found = line.tidy_with(&settings, &[("ans", &expr("x")), ("m1", &third)]);
    assert_eq!(found.unwrap().to_string(), "x^2 + 1/2");
    assert_eq!(line.tidy(&settings).unwrap(), expr("sin(pi*m1/2) + ans*x"));
}

/// How an answer is written for someone who works in degrees.
fn in_degrees(text: &str) -> String {
    let settings = Settings {
        angle: AngleUnit::Degrees,
        ..Settings::default()
    };
    let expr = parse(text, &L).unwrap().tidy(&settings).unwrap();
    let shown = expr.for_angles(AngleUnit::Degrees, &L).unwrap();
    let again = parse(&shown.to_string(), &L).unwrap().tidy(&settings);
    assert_eq!(again.unwrap(), expr, "{text} is shown as {shown}");
    shown.to_string()
}

#[test]
fn answers_can_be_written_in_degrees() {
    for (text, shown) in [
        ("sin(1)", "sin(1)"),
        ("2cos(x)", "2cos(x)"),
        ("sin(x+30)", "sin(x + 30)"),
        ("tan(20)^2/3", "tan(20)^2/3"),
        ("asin(1/3)", "asin(1/3)"),
        ("asin(x)+1", "asin(x) + 1"),
        ("sin(asin(x)/2)", "sin(asin(x)/2)"),
        // Not zero: this is pi degrees.
        ("sin(pi)", "sin(pi)"),
        ("sqrt(8)/6", "sqrt(2)/3"),
        ("sinh(1)", "sinh(1)"),
    ] {
        assert_eq!(in_degrees(text), shown);
    }
    let sine = expr("sin(x)/2");
    assert_eq!(sine.for_angles(AngleUnit::Radians, &L).unwrap(), sine);
}
