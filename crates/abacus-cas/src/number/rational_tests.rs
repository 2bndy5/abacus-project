use super::Rational;
use crate::{Error, ErrorKind, Limits, Radix, Undefined};
use alloc::{string::ToString, vec};

const L: Limits = Limits::DEFAULT;

fn n(text: &str) -> Rational {
    let (top, bottom) = text.split_once('/').unwrap_or((text, "1"));
    let (sign, top) = top.strip_prefix('-').map_or((1, top), |t| (-1, t));
    let top = Rational::from_decimal_text(top, &L).unwrap();
    let bottom = Rational::from_decimal_text(bottom, &L).unwrap();
    let value = top.div(&bottom, &L).unwrap();
    if sign < 0 { value.neg() } else { value }
}

fn undefined(reason: Undefined) -> Error {
    reason.into()
}

fn too_large() -> Error {
    ErrorKind::TooLarge.into()
}

#[test]
fn decimals_are_exact() {
    assert_eq!(n("0.1").add(&n("0.2"), &L), Ok(n("3/10")));
    assert_eq!(n("1.5e-3"), n("3/2000"));
    assert_eq!(n(".5"), n("5.").div(&n("10"), &L).unwrap());
    assert_eq!(n("2e3").to_string(), "2000");
    assert_eq!(n("-5/6").to_string(), "-5/6");
    assert_eq!(n("0e999999999999999999999"), n("0"));
}

#[test]
fn huge_decimals_are_rejected_without_building_them() {
    for text in ["1e999999999", "1e-999999999", "1e99999999999999999999999"] {
        assert_eq!(Rational::from_decimal_text(text, &L), Err(too_large()));
    }
}

#[test]
fn whole_powers() {
    assert_eq!(n("2/3").pow(&n("-2"), &L), Ok(Some(n("9/4"))));
    assert_eq!(n("-2").pow(&n("3"), &L), Ok(Some(n("-8"))));
    assert_eq!(n("2").pow(&n("1/2"), &L), Ok(None));
    assert_eq!(
        n("0").pow(&n("0"), &L),
        Err(undefined(Undefined::ZeroToZero))
    );
    assert_eq!(
        n("0").pow(&n("-1"), &L),
        Err(undefined(Undefined::DivisionByZero))
    );
    assert_eq!(n("9").pow(&n("387420489"), &L), Err(too_large()));
    assert_eq!(n("-1").pow(&n("1e30"), &L), Ok(Some(n("1"))));
    assert_eq!(n("2").pow(&n("1e30"), &L), Err(too_large()));
}

#[test]
fn division_by_zero_is_an_error() {
    assert_eq!(
        n("1").div(&n("0"), &L),
        Err(undefined(Undefined::DivisionByZero))
    );
}

#[test]
fn factors() {
    assert_eq!(
        n("360").factor(&L),
        vec![(n("2"), 3), (n("3"), 2), (n("5"), 1)]
    );
    assert_eq!(n("1").factor(&L), vec![]);
    let big = n("10").pow(&n("200"), &L).unwrap().unwrap();
    assert_eq!(big.factor(&L), vec![(n("2"), 200), (n("5"), 200)]);
}

#[test]
fn factors_past_the_limit_stay_together_except_perfect_powers() {
    // Both primes are above one million.
    assert_eq!(n("1000036000099").factor(&L), vec![(n("1000036000099"), 1)]);
    assert_eq!(n("1000006000009").factor(&L), vec![(n("1000003"), 2)]);
}

#[test]
fn perfect_powers() {
    assert_eq!(n("1000").perfect_power(), (n("10"), 3));
    assert_eq!(n("9/4").perfect_power(), (n("3/2"), 2));
    assert_eq!(n("12").perfect_power(), (n("12"), 1));
    assert_eq!(n("64").perfect_power(), (n("2"), 6));
    assert_eq!(n("1000006000009").perfect_power(), (n("1000003"), 2));
    let big = n("10").pow(&n("9999"), &L).unwrap().unwrap();
    assert_eq!(big.perfect_power(), (n("10"), 9999));
}

#[test]
fn factorials() {
    assert_eq!(n("5").factorial(&L), Ok(n("120")));
    assert_eq!(n("0").factorial(&L), Ok(n("1")));
    assert_eq!(n("3248").factorial(&L).unwrap().to_string().len(), 9998);
    assert_eq!(n("3249").factorial(&L), Err(too_large()));
    assert_eq!(n("1e30").factorial(&L), Err(too_large()));
    for bad in ["-1", "1/2"] {
        assert_eq!(
            n(bad).factorial(&L),
            Err(undefined(Undefined::NeedsInteger("!")))
        );
    }
}

#[test]
fn integer_functions() {
    assert_eq!(n("-7").modulo(&n("3"), &L), Ok(n("2")));
    assert_eq!(n("7").modulo(&n("-3"), &L), Ok(n("-2")));
    assert_eq!(n("5/2").modulo(&n("1"), &L), Ok(n("1/2")));
    assert_eq!(
        n("1").modulo(&n("0"), &L),
        Err(undefined(Undefined::DivisionByZero))
    );
    assert_eq!(n("12").gcd(&n("-18"), &L), Ok(n("6")));
    assert_eq!(n("0").gcd(&n("0"), &L), Ok(n("0")));
    assert_eq!(n("4").lcm(&n("6"), &L), Ok(n("12")));
    assert_eq!(n("4").lcm(&n("0"), &L), Ok(n("0")));
    assert_eq!(
        n("1/2").gcd(&n("3"), &L),
        Err(undefined(Undefined::NeedsInteger("gcd")))
    );
    assert_eq!(n("-5/2").floor(), n("-3"));
    assert_eq!(n("-5/2").ceil(), n("-2"));
}

#[test]
fn close_ratios_of_huge_numbers_convert_to_floats() {
    let big = n("10").pow(&n("400"), &L).unwrap().unwrap();
    let ratio = big.add(&n("1"), &L).unwrap().div(&big, &L).unwrap();
    assert_eq!(ratio.to_f64(), 1.0);
    assert_eq!(big.to_f64(), f64::INFINITY);
}

#[test]
fn whole_numbers_have_digits_in_other_bases() {
    for (number, radix, longest, digits) in [
        ("1000", Radix::Hex, 200, Some("3E8")),
        ("-255", Radix::Hex, 200, Some("-FF")),
        ("0", Radix::Binary, 200, Some("0")),
        ("0", Radix::Hex, 1, Some("0")),
        ("0", Radix::Hex, 0, None),
        ("15", Radix::Octal, 200, Some("17")),
        ("15", Radix::Binary, 4, Some("1111")),
        ("-15", Radix::Binary, 4, Some("-1111")),
        ("16", Radix::Binary, 4, None),
        ("511", Radix::Octal, 3, Some("777")),
        ("512", Radix::Octal, 3, None),
        ("1/2", Radix::Hex, 200, None),
    ] {
        let found = n(number).digits_in(radix, longest);
        assert_eq!(found.as_deref(), digits, "{number}");
    }
}
