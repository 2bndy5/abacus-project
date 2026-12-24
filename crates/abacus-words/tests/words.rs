//! Words, lines and bases by example.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use Base::{Binary, Decimal, Hex, Octal};
use abacus_words::{Answer, Base, Exact, Kind, Known, Note, Size, Word, calculate, rewrite};

const I8: Kind = Kind {
    size: Size::Bits8,
    signed: true,
};
const U8: Kind = Kind {
    size: Size::Bits8,
    signed: false,
};

#[test]
fn a_word_is_written_in_every_base() {
    let word = Word::from_bits(0xFF, I8);
    for (base, text, code) in [
        (Base::Hex, "FF", "0xFF"),
        (Base::Decimal, "-1", "-1"),
        (Base::Octal, "377", "0o377"),
        (Base::Binary, "11111111", "0b11111111"),
    ] {
        assert_eq!(word.to_text(base), text);
        assert_eq!(word.to_code(base), code);
    }
    assert_eq!(Word::from_bits(0xFF, U8).to_text(Base::Decimal), "255");
    assert_eq!(Word::from_bits(0, U8).to_text(Base::Binary), "0");
    let least = Word::from_bits(1 << 63, Kind::default());
    assert_eq!(least.to_text(Base::Decimal), "-9223372036854775808");
}

#[test]
fn what_does_not_fit_is_cut() {
    for (value, kind, cut, did_not_fit) in [
        (300, U8, 44, true),
        (-2, U8, 254, true),
        (255, U8, 255, false),
        (-128, I8, -128, false),
        (128, I8, -128, true),
        (-129, I8, 127, true),
    ] {
        let (word, is_cut) = Word::cut(Exact::from(value), kind);
        assert_eq!(
            (word.exact(), is_cut),
            (Exact::from(cut), did_not_fit),
            "{value}"
        );
    }
    assert_eq!(Exact::new(true, 0), Exact::from(0));
    assert_eq!(Exact::from(-5).to_string(), "-5");
    assert_eq!(Exact::from(-300).to_text(Hex), "-12C");
    assert_eq!(Exact::new(false, u128::MAX).to_text(Hex), "F".repeat(32));
}

#[test]
fn bits_can_be_flipped() {
    let zero = Word::from_bits(0, I8);
    assert_eq!(zero.flip(7).exact(), Exact::from(-128));
    assert_eq!(zero.flip(8), zero);
    assert_eq!(zero.flip(64), zero);
    assert_eq!(Word::from_bits(0x1FF, U8).bits(), 0xFF);
}

const I64: Kind = Kind {
    size: Size::Bits64,
    signed: true,
};

fn answer(line: &str, base: Base, kind: Kind) -> Answer {
    let known = [Known {
        name: "ans",
        value: Exact::from(300),
    }];
    calculate(line, base, kind, &known).unwrap_or_else(|mistake| panic!("{line}: {mistake:?}"))
}

/// The number, and the notes as text.
#[track_caller]
fn check(line: &str, base: Base, kind: Kind, value: i128, notes: &[&str]) {
    let answer = answer(line, base, kind);
    assert_eq!(answer.word.exact(), Exact::from(value), "{line}");
    let found = answer.notes.iter().map(|note| match note {
        Note::Cut { step, exact, word } => {
            format!("{} = {exact}, cut to {}", &line[step.clone()], word.exact())
        }
        Note::Remainder { step, remainder } => {
            format!("{} leaves {}", &line[step.clone()], remainder.exact())
        }
    });
    assert_eq!(found.collect::<Vec<_>>(), notes, "{line}");
}

/// Which part is wrong, and why.
#[track_caller]
fn mistake(line: &str, base: Base, kind: Kind, part: &str, message: &str) {
    let mistake = calculate(line, base, kind, &[]).unwrap_err();
    assert_eq!(&line[mistake.span.unwrap()], part, "{line}");
    assert_eq!(mistake.message, message, "{line}");
}

#[test]
fn steps_that_do_not_fit_are_cut_and_noted() {
    check(
        "(200+100)>>1",
        Decimal,
        U8,
        22,
        &["200+100 = 300, cut to 44"],
    );
    check("3-5", Decimal, U8, 254, &["3-5 = -2, cut to 254"]);
    check("-5", Decimal, U8, 251, &["-5 = -5, cut to 251"]);
    check("-128", Decimal, I8, -128, &[]);
    check(
        "-(-128)",
        Decimal,
        I8,
        -128,
        &["-(-128) = 128, cut to -128"],
    );
    check(
        "-128÷-1",
        Decimal,
        I8,
        -128,
        &["-128÷-1 = 128, cut to -128"],
    );
    check(
        "(200+100)×(7÷2)",
        Decimal,
        U8,
        132,
        &["200+100 = 300, cut to 44", "7÷2 leaves 1"],
    );
    check(
        "7÷2+200+100",
        Decimal,
        U8,
        47,
        &["7÷2+200+100 = 303, cut to 47", "7÷2 leaves 1"],
    );
    let largest = "18446744073709551615";
    let u64 = Kind {
        size: Size::Bits64,
        signed: false,
    };
    let square = answer(&format!("{largest}*{largest}"), Decimal, u64);
    let exact = Exact::new(false, u128::from(u64::MAX) * u128::from(u64::MAX));
    assert!(matches!(square.notes[..], [Note::Cut { exact: found, .. }] if found == exact));
}

#[test]
fn division_gives_whole_numbers() {
    check("7÷2", Decimal, I8, 3, &["7÷2 leaves 1"]);
    check("-7/2", Decimal, I8, -3, &["-7/2 leaves -1"]);
    check("-7%2", Decimal, I8, -1, &[]);
    check("7%-2", Decimal, I8, 1, &[]);
    check("6÷2", Decimal, I8, 3, &[]);
    mistake("5÷0", Decimal, I8, "5÷0", "Cannot divide by zero");
    mistake("5%0", Decimal, I8, "5%0", "Cannot divide by zero");
}

#[test]
fn shifts_and_rotations_work_as_on_a_chip() {
    check("-128>>1", Decimal, I8, -64, &[]);
    check("-128>>>1", Decimal, I8, 64, &[]);
    check("1<<8", Decimal, I8, 0, &[]);
    check("1<<7", Decimal, I8, -128, &[]);
    check("-1>>100", Decimal, I8, -1, &[]);
    check("-1>>>100", Decimal, I8, 0, &[]);
    check("81 rol 1", Hex, U8, 3, &[]);
    check("81 ror 9", Hex, U8, 0xC0, &[]);
    check("81 rol 0", Hex, U8, 0x81, &[]);
    mistake(
        "1<<-1",
        Decimal,
        I8,
        "-1",
        "A shift needs a number that is not negative",
    );
}

#[test]
fn operators_have_the_order_of_rust() {
    check("1+2<<3", Hex, U8, 0x18, &[]);
    check("2+3*4", Decimal, U8, 14, &[]);
    check("9-3-2", Decimal, U8, 4, &[]);
    check("6 and 3 or 8", Hex, U8, 0xA, &[]);
    check("not 0 and F", Hex, U8, 0xF, &[]);
    check("1 or 3 xor 1", Hex, U8, 3, &[]);
    check("6 nand 3", Decimal, U8, 253, &[]);
    check("6 nor 3", Decimal, U8, 248, &[]);
    check("5&3", Decimal, U8, 1, &[]);
    check("5|3", Decimal, U8, 7, &[]);
    check("5^3", Decimal, U8, 6, &[]);
    check("~5", Decimal, U8, 250, &[]);
    check("5 AND 3", Decimal, U8, 1, &[]);
}

#[test]
fn numbers_are_read_in_their_base() {
    check("0b10", Decimal, I64, 2, &[]);
    check("0x1F", Decimal, I64, 31, &[]);
    check("0o17", Hex, I64, 15, &[]);
    check("1_000", Decimal, I64, 1000, &[]);
    check("ff+1", Hex, I8, 0, &[]);
    check("0xFF", Decimal, I8, -1, &[]);
    check("0B2", Hex, U8, 0xB2, &[]);
    check("A and B", Hex, U8, 0xA, &[]);
    check("ans", Hex, U8, 44, &["ans = 300, cut to 44"]);
    let both = "0b10 can be hex or binary. Write B10 for the hex number, 0x2 for the binary one";
    mistake("0b10", Hex, I64, "0b10", both);
    let range = "255 does not fit: signed 8-bit numbers go from -128 to 127";
    mistake("255", Decimal, I8, "255", range);
    mistake(
        "-129",
        Decimal,
        I8,
        "-129",
        "-129 does not fit: signed 8-bit numbers go from -128 to 127",
    );
    mistake("1+100", Hex, I8, "100", "100 does not fit in 8 bits");
    let long = "1".repeat(60);
    let message = format!("{long} does not fit in 64 bits");
    mistake(&long, Hex, I64, &long, &message);
    mistake("0x", Decimal, I64, "0x", "Digits are missing after 0x");
    mistake("12", Binary, I64, "2", "2 is not a binary digit");
    mistake("9", Octal, I64, "9", "9 is not an octal digit");
    mistake("1.5", Decimal, I64, ".", "This mode has whole numbers only");
    mistake("x", Decimal, I64, "x", "x has no value here");
    mistake("Dand 5", Hex, U8, "Dand", "Dand has no value here");
    mistake("ans", Decimal, U8, "ans", "There is no earlier answer yet");
}

#[test]
fn unfinished_and_broken_lines_are_explained() {
    check("2×(3+4", Decimal, U8, 14, &[]);
    mistake("", Decimal, U8, "", "Something is missing at the end");
    mistake("5+", Decimal, U8, "", "Something is missing at the end");
    mistake("5+×3", Decimal, U8, "×", "A value is missing here");
    mistake("5 3", Decimal, U8, "3", "A sign is missing before this");
    mistake("2(3)", Decimal, U8, "(", "A sign is missing before this");
    mistake(
        "5 not 3",
        Decimal,
        U8,
        "not",
        "A sign is missing before this",
    );
    mistake("(5))", Decimal, U8, ")", "This bracket has no partner");
    mistake(
        "√π é",
        Decimal,
        U8,
        "√",
        "This character has no meaning here",
    );
    let nested = |depth| format!("{}5{}", "(".repeat(depth), ")".repeat(depth));
    check(&nested(100), Decimal, U8, 5, &[]);
    for line in [nested(101), nested(100_000), "~".repeat(100_000)] {
        let mistake = calculate(&line, Decimal, U8, &[]).unwrap_err();
        assert_eq!(mistake.message, "This is nested too deeply");
    }
}

#[track_caller]
fn rewritten(line: &str, from: Base, to: Base, kind: Kind, expected: &str) {
    assert_eq!(rewrite(line, from, to, kind), expected, "{line}");
}

#[test]
fn changing_the_base_keeps_what_numbers_stand_for() {
    rewritten("7F+1", Hex, Decimal, I8, "127+1");
    rewritten("5-FF", Hex, Decimal, I8, "5-(-1)");
    rewritten("5-FF", Hex, Decimal, U8, "5-255");
    rewritten("-128", Decimal, Hex, I8, "80");
    rewritten("5-128", Decimal, Hex, U8, "5-80");
    rewritten("-5", Decimal, Hex, U8, "-5");
    rewritten("5 and-5", Decimal, Hex, I8, "5 and FB");
    rewritten("0x1F+10", Decimal, Binary, I8, "0x1F+1010");
    rewritten("ans + 10", Decimal, Hex, I8, "ans + A");
    rewritten("1_000", Decimal, Hex, I64, "3E8");
    rewritten("1_000", Decimal, Decimal, I64, "1_000");
}

#[test]
fn unfinished_lines_change_their_base_too() {
    rewritten("10+(", Decimal, Hex, I8, "A+(");
    rewritten("10 and", Decimal, Hex, I8, "A and");
    rewritten("10√x é", Decimal, Hex, I8, "A√x é");
    rewritten("", Decimal, Hex, I8, "");
    rewritten("1z+2", Decimal, Hex, I8, "1z+2");
}

#[test]
fn a_number_is_never_read_in_another_base_by_accident() {
    // It would be ambiguous in hex.
    rewritten("0b1010", Decimal, Hex, I8, "A");
    // It is too large in both, and must not become a hundred.
    rewritten("100", Hex, Decimal, I8, "0x100");
    rewritten("300", Decimal, Hex, I8, "12C");
    rewritten("-129", Decimal, Hex, I8, "FFFFFFFFFFFFFF7F");
    rewritten(
        "100000000000000000000",
        Decimal,
        Binary,
        I64,
        &format!("{:b}", 10_u128.pow(20)),
    );
}

#[test]
fn going_back_and_forth_does_not_pile_up_brackets() {
    let mut line = String::from("5-FF");
    for _ in 0..3 {
        line = rewrite(&line, Hex, Decimal, I8);
        assert_eq!(line, "5-(-1)");
        line = rewrite(&line, Decimal, Hex, I8);
        assert_eq!(line, "5-(FF)");
    }
}
