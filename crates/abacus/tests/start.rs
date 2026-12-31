//! What the app starts with, from its arguments or from the address of its page.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus::session::Mode;
use abacus::start::{Address, Start, Step, mode, name};
use std::path::PathBuf;

const NAMES: [(&str, Mode); 9] = [
    ("standard", Mode::Standard),
    ("scientific", Mode::Scientific),
    ("graphing", Mode::Graphing),
    ("programmer", Mode::Programmer),
    ("converter", Mode::Converter),
    ("ti-calc", Mode::TiCalculator),
    ("hp-calc", Mode::HpCalculator),
    ("date", Mode::Date),
    ("repl", Mode::Repl),
];

fn start(arguments: &[&str]) -> Start {
    Start::read(arguments.iter().map(Into::into))
}

#[test]
fn every_mode_has_a_name() {
    for (text, expected) in NAMES {
        assert_eq!(name(expected), text);
        assert_eq!(mode(text), Some(expected));
        // Phones like to begin with a capital letter.
        assert_eq!(mode(&text.to_uppercase()), Some(expected));
    }
    for text in ["", "ti", "standard ", "#standard"] {
        assert_eq!(mode(text), None, "{text}");
    }
}

#[test]
fn arguments_name_a_mode_or_a_rom() {
    assert_eq!(start(&[]), Start::default());
    for (text, mode) in NAMES {
        let expected = Start {
            mode: Some(mode),
            rom: None,
        };
        assert_eq!(start(&[text]), expected);
    }
    let rom = Start {
        mode: Some(Mode::TiCalculator),
        rom: Some(PathBuf::from("my ti89.rom")),
    };
    // The file decides, wherever it is.
    for arguments in [
        &["my ti89.rom"][..],
        &["ti-calc", "my ti89.rom"],
        &["my ti89.rom", "standard"],
    ] {
        assert_eq!(start(arguments), rom, "{arguments:?}");
    }
    let named_like_a_mode = start(&["./standard"]);
    assert_eq!(named_like_a_mode.rom, Some(PathBuf::from("./standard")));
}

#[test]
fn options_are_not_files() {
    assert_eq!(start(&["--help", "-psn_0_1", ""]), Start::default());
    assert_eq!(start(&["-x", "graphing"]).mode, Some(Mode::Graphing));
}

#[test]
fn an_address_chooses_the_mode() {
    let mut address = Address::default();
    let go = address.follow("#ti-calc", Mode::Standard);
    assert_eq!(go, Some(Step::Go(Mode::TiCalculator)));
    // The change can take a while.
    assert_eq!(address.follow("#ti-calc", Mode::Standard), None);
    assert_eq!(address.follow("#ti-calc", Mode::TiCalculator), None);
    // Typed later, or with the button for going back.
    let go = address.follow("#graphing", Mode::TiCalculator);
    assert_eq!(go, Some(Step::Go(Mode::Graphing)));
}

#[test]
fn an_address_follows_the_mode() {
    let mut address = Address::default();
    // Nothing is added until there is something to say.
    assert_eq!(address.follow("", Mode::Converter), None);
    let write = address.follow("", Mode::Scientific);
    assert_eq!(write, Some(Step::Write("#scientific".into())));
    assert_eq!(address.follow("#scientific", Mode::Scientific), None);
    // The same address again, after the mode was changed.
    let write = address.follow("#scientific", Mode::Standard);
    assert_eq!(write, Some(Step::Write("#standard".into())));
    let go = address.follow("#scientific", Mode::Standard);
    assert_eq!(go, Some(Step::Go(Mode::Scientific)));
}

#[test]
fn an_address_that_says_nothing_changes_nothing() {
    let mut address = Address::default();
    for hash in ["#nothing", "#", "", "#%E2%88%9A"] {
        assert_eq!(address.follow(hash, Mode::Programmer), None, "{hash}");
    }
    assert_eq!(address.follow("#programmer", Mode::Programmer), None);
}
