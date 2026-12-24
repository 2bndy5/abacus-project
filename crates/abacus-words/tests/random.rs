//! Random lines agree with Rust's own integers.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus_words::{Base, Exact, Kind, Note, Size, calculate, rewrite};
use proptest::prelude::*;

#[derive(Clone, Debug)]
enum Tree {
    /// The bits of a number. Only those that fit the word are used.
    Number(u64),
    Negate(Box<Tree>),
    Not(Box<Tree>),
    Two(&'static str, Box<Tree>, Box<Tree>),
}

/// Which operators come first. The highest does.
fn level(sign: &str) -> u32 {
    match sign {
        "×" | "÷" | "%" => 5,
        "+" | "-" => 4,
        "<<" | ">>" | ">>>" | " rol " | " ror " => 3,
        " and " | " nand " => 2,
        " xor " => 1,
        " or " | " nor " => 0,
        _ => panic!("{sign}"),
    }
}

fn tree() -> impl Strategy<Value = Tree> {
    let number = prop_oneof![
        any::<u64>(),
        0..10u64,
        proptest::sample::select(vec![0x7F, 0x80, 0xFF, 1 << 63, u64::MAX, u64::MAX >> 1]),
    ];
    let signs = vec![
        "×", "÷", "%", "+", "-", "<<", ">>", ">>>", " rol ", " ror ", " and ", " nand ", " xor ",
        " or ", " nor ",
    ];
    number
        .prop_map(Tree::Number)
        .prop_recursive(5, 12, 2, move |part| {
            prop_oneof![
                1 => part.clone().prop_map(|a| Tree::Negate(Box::new(a))),
                1 => part.clone().prop_map(|a| Tree::Not(Box::new(a))),
                6 => (proptest::sample::select(signs.clone()), part.clone(), part)
                    .prop_map(|(sign, a, b)| Tree::Two(sign, Box::new(a), Box::new(b))),
            ]
        })
}

/// Shifts mostly by little, so that not everything becomes 0.
fn small_shifts(tree: Tree) -> Tree {
    match tree {
        Tree::Two(sign, a, b) => {
            let b = match *b {
                Tree::Number(bits) if level(sign) == 3 => Tree::Number(bits % 70),
                b => small_shifts(b),
            };
            Tree::Two(sign, Box::new(small_shifts(*a)), Box::new(b))
        }
        Tree::Negate(a) => Tree::Negate(Box::new(small_shifts(*a))),
        Tree::Not(a) => Tree::Not(Box::new(small_shifts(*a))),
        number => number,
    }
}

/// What Rust gets, with the true value of every step that did not fit.
struct Checked {
    bits: u64,
    cuts: Vec<Exact>,
}

/// Calculates and writes a tree with one of Rust's types.
macro_rules! reference {
    ($name:ident, $int:ty, $unsigned:ty) => {
        mod $name {
            use super::*;

            fn step(tree: &Tree, cuts: &mut Vec<Exact>) -> Option<$int> {
                let wide = |value: $int| i128::from(value);
                Some(match tree {
                    Tree::Number(bits) => *bits as $int,
                    Tree::Not(a) => !step(a, cuts)?,
                    Tree::Negate(a) => {
                        let a = step(a, cuts)?;
                        if a.checked_neg().is_none() {
                            cuts.push(Exact::from(-wide(a)));
                        }
                        a.wrapping_neg()
                    }
                    Tree::Two(sign, a, b) => {
                        let (a, b) = (step(a, cuts)?, step(b, cuts)?);
                        let bits = <$int>::BITS;
                        #[allow(unused_comparisons)]
                        let is_negative = b < 0;
                        let count = u32::try_from(b).unwrap_or(u32::MAX);
                        let turns = (b as u64 % u64::from(bits)) as u32;
                        match *sign {
                            "+" => {
                                if a.checked_add(b).is_none() {
                                    cuts.push(Exact::from(wide(a) + wide(b)));
                                }
                                a.wrapping_add(b)
                            }
                            "-" => {
                                if a.checked_sub(b).is_none() {
                                    cuts.push(Exact::from(wide(a) - wide(b)));
                                }
                                a.wrapping_sub(b)
                            }
                            "×" => {
                                if a.checked_mul(b).is_none() {
                                    let size = wide(a).unsigned_abs() * wide(b).unsigned_abs();
                                    cuts.push(Exact::new((wide(a) < 0) != (wide(b) < 0), size));
                                }
                                a.wrapping_mul(b)
                            }
                            "÷" | "%" if b == 0 => return None,
                            "÷" => {
                                if a.checked_div(b).is_none() {
                                    cuts.push(Exact::from(-wide(a)));
                                }
                                a.wrapping_div(b)
                            }
                            "%" => a.wrapping_rem(b),
                            " rol " => a.rotate_left(turns),
                            " ror " => a.rotate_right(turns),
                            "<<" | ">>" | ">>>" if is_negative => return None,
                            "<<" => a.checked_shl(count).unwrap_or(0),
                            ">>" => a >> count.min(bits - 1) >> u32::from(count >= bits),
                            ">>>" => (a as $unsigned).checked_shr(count).unwrap_or(0) as $int,
                            " and " => a & b,
                            " nand " => !(a & b),
                            " xor " => a ^ b,
                            " or " => a | b,
                            " nor " => !(a | b),
                            _ => panic!("{sign}"),
                        }
                    }
                })
            }

            pub fn check(tree: &Tree) -> Option<Checked> {
                let mut cuts = Vec::new();
                let value = step(tree, &mut cuts)?;
                let bits = u64::from(value as $unsigned);
                Some(Checked { bits, cuts })
            }

            pub fn write(bits: u64, base: Base) -> String {
                let bits = bits as $unsigned;
                match base {
                    Base::Hex => format!("{bits:X}"),
                    Base::Octal => format!("{bits:o}"),
                    Base::Binary => format!("{bits:b}"),
                    Base::Decimal => match bits as $int {
                        #[allow(unused_comparisons)]
                        value if value < 0 => format!("({value})"),
                        value => value.to_string(),
                    },
                }
            }
        }
    };
}

reference!(of_i8, i8, u8);
reference!(of_u8, u8, u8);
reference!(of_i16, i16, u16);
reference!(of_u16, u16, u16);
reference!(of_i32, i32, u32);
reference!(of_u32, u32, u32);
reference!(of_i64, i64, u64);
reference!(of_u64, u64, u64);

type Reference = (Kind, fn(&Tree) -> Option<Checked>, fn(u64, Base) -> String);

fn references() -> [Reference; 8] {
    let kind = |size, signed| Kind { size, signed };
    [
        (kind(Size::Bits8, true), of_i8::check, of_i8::write),
        (kind(Size::Bits8, false), of_u8::check, of_u8::write),
        (kind(Size::Bits16, true), of_i16::check, of_i16::write),
        (kind(Size::Bits16, false), of_u16::check, of_u16::write),
        (kind(Size::Bits32, true), of_i32::check, of_i32::write),
        (kind(Size::Bits32, false), of_u32::check, of_u32::write),
        (kind(Size::Bits64, true), of_i64::check, of_i64::write),
        (kind(Size::Bits64, false), of_u64::check, of_u64::write),
    ]
}

/// Writes a line with only the brackets it needs.
fn line(tree: &Tree, base: Base, number: fn(u64, Base) -> String) -> String {
    let part = |tree: &Tree, least: u32| {
        let text = line(tree, base, number);
        match tree {
            Tree::Two(sign, ..) if level(sign) < least => format!("({text})"),
            _ => text,
        }
    };
    match tree {
        Tree::Number(bits) => number(*bits, base),
        Tree::Negate(a) => format!("-{}", part(a, 9)),
        Tree::Not(a) => format!("not {}", part(a, 9)),
        Tree::Two(sign, a, b) => {
            let level = level(sign);
            format!("{}{sign}{}", part(a, level), part(b, level + 1))
        }
    }
}

fn any_line() -> impl Strategy<Value = String> {
    let parts = vec![
        "1", "FF", "0b", "0x", "_", "ans", "and", " or ", "not", "~", "+", "-", "−", "×", "÷", "%",
        "<<", ">>>", ">", "(", ")", " ", ".", "é", "🙂", "9", "e\u{301}", "rol ",
    ];
    let part = prop_oneof![
        9 => proptest::sample::select(parts).prop_map(String::from),
        1 => any::<char>().prop_map(String::from),
    ];
    proptest::collection::vec(part, 0..60).prop_map(|parts| parts.concat())
}

proptest! {
    #[test]
    fn lines_agree_with_rust(tree in tree().prop_map(small_shifts)) {
        for (kind, check, number) in references() {
            for base in Base::ALL {
                let line = line(&tree, base, number);
                let found = calculate(&line, base, kind, &[]);
                let Some(checked) = check(&tree) else {
                    prop_assert!(found.is_err(), "{line} {kind:?}");
                    continue;
                };
                let found = found.map_err(|m| TestCaseError::fail(format!("{line}: {m:?}")))?;
                prop_assert_eq!(found.word.bits(), checked.bits, "{} {:?}", line, kind);
                let cuts = found.notes.iter().filter_map(|note| match note {
                    Note::Cut { exact, .. } => Some(*exact),
                    Note::Remainder { .. } => None,
                });
                prop_assert_eq!(cuts.collect::<Vec<_>>(), checked.cuts, "{} {:?}", line, kind);
            }
        }
    }

    #[test]
    fn changing_the_base_keeps_the_answer(tree in tree().prop_map(small_shifts)) {
        for (kind, _, number) in references() {
            for from in Base::ALL {
                let line = line(&tree, from, number);
                let Ok(before) = calculate(&line, from, kind, &[]) else { continue };
                for to in Base::ALL {
                    let new = rewrite(&line, from, to, kind);
                    let after = calculate(&new, to, kind, &[]);
                    let after = after.map_err(|m| TestCaseError::fail(format!("{new}: {m:?}")))?;
                    prop_assert_eq!(after.word, before.word, "{} -> {}", line, new);
                    let values = |notes: &[Note]| -> Vec<_> {
                        let values = notes.iter().map(|note| match note {
                            Note::Cut { exact, .. } => *exact,
                            Note::Remainder { remainder, .. } => remainder.exact(),
                        });
                        values.collect()
                    };
                    prop_assert_eq!(values(&after.notes), values(&before.notes), "{}", new);
                    // `-0` may become `0`, but brackets must not pile up.
                    let there_and_back = |line: &str| {
                        rewrite(&rewrite(line, to, from, kind), from, to, kind)
                    };
                    let once = there_and_back(&new);
                    prop_assert!(there_and_back(&once).len() <= once.len(), "{once}");
                }
            }
        }
    }

    #[test]
    fn any_text_gives_a_result_or_a_mistake(line in any_line()) {
        for (kind, ..) in references() {
            for base in Base::ALL {
                for to in Base::ALL {
                    rewrite(&line, base, to, kind);
                }
                if let Err(mistake) = calculate(&line, base, kind, &[]) {
                    let span = mistake.span.unwrap_or_default();
                    prop_assert!(line.get(span.clone()).is_some(), "{line} {span:?}");
                }
            }
        }
    }
}
