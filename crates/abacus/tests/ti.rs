//! The keys of the calculator, and the calculator itself, without a window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::ti::keys::{self, Face, Role, TiKey, key_for};
use abacus::ti::{MODELS, Pace, Ti, model_from_id, model_id};
use proptest::prelude::*;
use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use ti_emu_m68k::{CalculatorModel, KeyMask, Modifier};

/// Every key, in the order of the window.
fn all() -> Vec<&'static TiKey> {
    keys::all(CalculatorModel::Ti89).collect()
}

fn text(face: Face) -> String {
    match face {
        Face::Text(text) => text.into(),
        Face::Icon(_) => "⌫".into(),
        Face::Letter(letter) => letter.into(),
    }
}

fn large(active: Option<Modifier>) -> String {
    large_of(CalculatorModel::Ti89, active)
}

fn large_of(model: CalculatorModel, active: Option<Modifier>) -> String {
    let keys = keys::all(model).map(|key| text(key.shown(active).large.0));
    keys.collect::<Vec<_>>().join(" ")
}

#[test]
fn every_key_shows_what_it_does_now() {
    // The arrows are icons, and the backspace key too.
    let rest = "F1 F2 F3 F4 F5 \
        2nd ⇧ ESC ◆ alpha APPS ⌫ ⌫ ⌫ ⌫ \
        HOME MODE CATALOG ⌫ CLEAR \
        X Y Z T ^ \
        = ( ) , ÷ \
        | 7 8 9 × \
        EE 4 5 6 − \
        STO▸ 1 2 3 + \
        ON 0 . (−) ENTER";
    let second = "F6 F7 F8 F4 F5 \
        2nd ⇧ QUIT ◆ a-lock ⇆ ⌫ ⌫ ⌫ ⌫ \
        CUSTOM ▸ i INS CLEAR \
        LN SIN COS TAN π \
        ′ { } [ ] \
        ° ∫ d ; √ \
        ∠ : MATH MEM VAR-LINK \
        RCL \" \\ UNITS CHAR \
        OFF < > ANS ENTRY";
    let diamond = "Y= WINDOW GRAPH TblSet TABLE \
        CUT COPY PASTE ◆ alpha APPS ⌫ ⌫ ⌫ ⌫ \
        HOME _ ∞ DEL CLEAR \
        eˣ SIN⁻¹ COS⁻¹ TAN⁻¹ θ \
        = ( ) , ÷ \
        | 7 8 9 × \
        EE 4 5 6 − \
        STO▸ 1 2 3 + \
        ON 0 . (−) ≈";
    let small = "F1 F2 F3 F4 F5 \
        2nd ⇧ ESC ◆ alpha APPS ⌫ ⌫ ⌫ ⌫ \
        HOME MODE CATALOG ⌫ CLEAR \
        X Y Z T ^ \
        a b c d e \
        f g h i j \
        k l m n o \
        p q r s u \
        ON v w ␣ ENTER";
    assert_eq!(large(None), rest);
    assert_eq!(large(Some(Modifier::Second)), second);
    assert_eq!(large(Some(Modifier::Diamond)), diamond);
    assert_eq!(large(Some(Modifier::Alpha)), small);
    assert_eq!(large(Some(Modifier::AlphaLock)), small);
    let capital = small
        .replace("a b c d e", "A B C D E")
        .replace("f g h i j", "F G H I J")
        .replace("k l m n o", "K L M N O")
        .replace("p q r s u", "P Q R S U")
        .replace("v w", "V W");
    assert_eq!(large(Some(Modifier::Shift)), capital);
    assert_eq!(large(Some(Modifier::CapitalLock)), capital);
}

#[test]
fn every_wide_key_shows_what_it_does_now() {
    // The arrows, the hand and the backspace key are icons.
    let rest = "F1 F2 F3 F4 F5 F6 F7 F8 \
        2nd ⇧ ESC ◆ ⌫ APPS ⌫ ⌫ ⌫ ⌫ \
        MODE ⌫ CLEAR \
        Q W E R T Y U I O P \
        A S D F G H J K L θ \
        Z X C V B N M space \
        SIN COS TAN LN ^ \
        = ( ) , ÷ \
        7 8 9 × \
        4 5 6 − \
        STO▸ 1 2 3 + \
        ON 0 . (−) ENTER";
    let second = "F1 F2 F3 F4 F5 F6 F7 F8 \
        2nd ⇧ QUIT ◆ ⌫ ⇆ ⌫ ⌫ ⌫ ⌫ \
        MODE INS CLEAR \
        ? ! é @ # ▸ ü i ô _ \
        à ß ° ∠ GREEK & ∞ | \" : \
        CAPS © ç ≠ ′ ñ ; space \
        SIN⁻¹ COS⁻¹ TAN⁻¹ eˣ π \
        \\ { } [ ] \
        ∫ d x⁻¹ √ \
        Σ MATH MEM VAR-LINK \
        RCL EE CATALOG CUSTOM CHAR \
        OFF < > ANS ENTRY";
    let diamond = "F1 F2 F3 F4 F5 F6 F7 F8 \
        2nd ⇧ ESC ◆ ⌫ FLASH ⌫ ⌫ ⌫ ⌫ \
        MODE DEL CLEAR \
        HOME Y= WINDOW GRAPH TblSet TABLE U I OPEN UNITS \
        A SAVE D FORMAT G H J KEY L θ \
        Z CUT COPY PASTE B NEW M space \
        SIN COS TAN LN ^ \
        ≠ ( ) , ÷ \
        7 8 9 × \
        4 5 6 − \
        STO▸ 1 2 3 + \
        ON ≤ ≥ (−) ≈";
    let v200 = diamond
        .replace("FLASH", "DESKTOP")
        .replace("LN ^", "log root")
        .replace("7 8 9", "log 8 root");
    for model in [CalculatorModel::Ti92Plus, CalculatorModel::TiV200] {
        assert_eq!(large_of(model, None), rest);
        assert_eq!(large_of(model, Some(Modifier::Second)), second);
        // Letters are capitals already, as on the real keys.
        for modifier in [
            Modifier::Shift,
            Modifier::Alpha,
            Modifier::AlphaLock,
            Modifier::CapitalLock,
            Modifier::Hand,
        ] {
            assert_eq!(large_of(model, Some(modifier)), rest);
        }
    }
    let diamonds = [diamond, v200.as_str()];
    for (model, expected) in [CalculatorModel::Ti92Plus, CalculatorModel::TiV200]
        .into_iter()
        .zip(diamonds)
    {
        assert_eq!(large_of(model, Some(Modifier::Diamond)), expected);
    }
}

#[test]
fn wide_models_differ_in_five_keys() {
    let labels = |model| {
        let keys = keys::all(model).map(|key| key.shown(Some(Modifier::Diamond)).name);
        keys.collect::<Vec<_>>()
    };
    let plus = labels(CalculatorModel::Ti92Plus);
    let v200 = labels(CalculatorModel::TiV200);
    assert_eq!((plus.len(), v200.len()), (77, 77));
    let different = plus.iter().zip(&v200).filter(|(plus, v200)| plus != v200);
    assert_eq!(different.count(), 5);
}

#[test]
fn every_wide_key_has_its_own_name() {
    for model in [CalculatorModel::Ti92Plus, CalculatorModel::TiV200] {
        for active in [None, Some(Modifier::Second)] {
            let names: HashSet<String> =
                keys::all(model).map(|key| key.shown(active).name).collect();
            assert_eq!(names.len(), 77, "{active:?}");
        }
        for key in keys::all(model) {
            let found = keys::find(model, key.mask).unwrap();
            assert_eq!(found.name(), key.name());
        }
        assert!(keys::find(model, KeyMask::CATALOG).is_none());
    }
}

#[test]
fn wide_characters_have_their_keys() {
    let (second, diamond) = (Some(Modifier::Second), Some(Modifier::Diamond));
    for model in [CalculatorModel::Ti92Plus, CalculatorModel::TiV200] {
        for (character, key, modifier) in [
            ('q', KeyMask::Q, None),
            ('Q', KeyMask::Q, Some(Modifier::Shift)),
            ('i', KeyMask::I, None),
            ('d', KeyMask::D, None),
            ('θ', KeyMask::THETA, None),
            (' ', KeyMask::SPACE, None),
            ('7', KeyMask::D7, None),
            ('*', KeyMask::MUL, None),
            ('\'', KeyMask::B, second),
            ('[', KeyMask::COMMA, second),
            ('|', KeyMask::K, second),
            ('_', KeyMask::P, second),
            ('≠', KeyMask::V, second),
            ('≤', KeyMask::D0, diamond),
        ] {
            assert_eq!(
                key_for(model, character),
                Some((key, modifier)),
                "{character}"
            );
        }
        // Accents wait for the next letter.
        for character in ['é', 'ü', 'ô', 'à', 'ç', 'ñ', '\n', '≈', '⇧', '◆', '⇆', '␣']
        {
            assert_eq!(key_for(model, character), None, "{character}");
        }
        for character in ('!'..='~').filter(|&other| !"$%`~".contains(other)) {
            assert!(key_for(model, character).is_some(), "{character}");
        }
    }
}

#[test]
fn the_labels_swap_their_places() {
    let seven = all().into_iter().find(|key| key.mask == KeyMask::D7);
    let seven = seven.unwrap();
    let corners = |active| {
        let shown = seven.shown(active);
        let corner = |label: Option<(Face, Option<Role>)>| label.map(|(f, r)| (text(f), r));
        let (face, role) = shown.large;
        [
            Some((text(face), role)),
            corner(shown.left),
            corner(shown.right),
        ]
    };
    let label = |text: &str, role| Some((text.to_string(), role));
    let (second, letter) = (Some(Role::Second), Some(Role::Letter));
    assert_eq!(
        corners(None),
        [label("7", None), label("∫", second), label("G", letter)]
    );
    assert_eq!(
        corners(Some(Modifier::Second)),
        [label("∫", second), label("7", None), label("G", letter)]
    );
    assert_eq!(
        corners(Some(Modifier::Alpha)),
        [label("g", letter), label("∫", second), label("7", None)]
    );
    // It has nothing for the diamond.
    assert_eq!(corners(Some(Modifier::Diamond)), corners(None));
}

#[test]
fn every_key_has_its_own_name() {
    for active in [
        None,
        Some(Modifier::Second),
        Some(Modifier::Diamond),
        Some(Modifier::Shift),
        Some(Modifier::Alpha),
        Some(Modifier::AlphaLock),
        Some(Modifier::CapitalLock),
    ] {
        let names: HashSet<String> = all().iter().map(|key| key.shown(active).name).collect();
        assert_eq!(names.len(), 50, "{active:?}");
    }
    let masks: HashSet<KeyMask> = all().iter().map(|key| key.mask).collect();
    assert_eq!(masks.len(), 50);
}

#[test]
fn characters_have_their_keys() {
    let (second, diamond) = (Some(Modifier::Second), Some(Modifier::Diamond));
    let (alpha, shift) = (Some(Modifier::Alpha), Some(Modifier::Shift));
    for (character, key, modifier) in [
        ('7', KeyMask::D7, None),
        ('x', KeyMask::X, None),
        ('X', KeyMask::X, shift),
        ('a', KeyMask::EQUALS, alpha),
        ('A', KeyMask::EQUALS, shift),
        ('i', KeyMask::D9, alpha),
        ('d', KeyMask::COMMA, alpha),
        ('W', KeyMask::DOT, shift),
        (' ', KeyMask::NEGATE, alpha),
        ('*', KeyMask::MUL, None),
        ('×', KeyMask::MUL, None),
        ('/', KeyMask::DIV, None),
        ('-', KeyMask::SUB, None),
        ('−', KeyMask::SUB, None),
        ('\'', KeyMask::EQUALS, second),
        ('[', KeyMask::COMMA, second),
        ('<', KeyMask::D0, second),
        ('√', KeyMask::MUL, second),
        ('_', KeyMask::MODE, diamond),
        ('θ', KeyMask::POWER, diamond),
    ] {
        assert_eq!(
            key_for(CalculatorModel::Ti89, character),
            Some((key, modifier)),
            "{character}"
        );
    }
    for character in ['é', '\n', '≈', '⇧', '⇆', '#', '␣'] {
        assert_eq!(
            key_for(CalculatorModel::Ti89, character),
            None,
            "{character}"
        );
    }
    // Everything else that a keyboard has and the calculator shows.
    for character in ('0'..='9').chain('a'..='z').chain('A'..='Z') {
        assert!(
            key_for(CalculatorModel::Ti89, character).is_some(),
            "{character}"
        );
    }
    for character in "=(),|.+^{}[]°∫;∠:\"\\<>π∞▸".chars() {
        assert!(
            key_for(CalculatorModel::Ti89, character).is_some(),
            "{character}"
        );
    }
}

/// PedroM, started and waiting.
fn started(model: CalculatorModel) -> Ti {
    static STATES: [OnceLock<Vec<u8>>; 4] = [const { OnceLock::new() }; 4];
    let mut ti = Ti::pedrom(model).unwrap();
    let index = MODELS.iter().position(|&other| other == model).unwrap();
    let state = STATES[index].get_or_init(|| {
        let mut ti = Ti::pedrom(model).unwrap();
        ti.run(5.0, || true);
        ti.state()
    });
    ti.load(state).unwrap();
    ti
}

fn ti89() -> Ti {
    started(CalculatorModel::Ti89)
}

fn type_in(ti: &mut Ti, text: &str) {
    for character in text.chars() {
        assert!(ti.type_character(character), "{character}");
    }
    while ti.is_typing() {
        ti.run(0.1, || true);
    }
    ti.run(0.5, || true);
}

fn picture(ti: &Ti) -> String {
    let screen = ti.screen();
    let rows = screen.pixels().chunks(screen.geometry().width);
    let rows = rows.map(|row| {
        let row: String = (row.iter().map(|&p| if p == 0 { ' ' } else { '#' })).collect();
        row.trim_end().to_string() + "\n"
    });
    rows.collect()
}

/// The screen without the status line and the cursor, which blinks.
fn still(ti: &Ti) -> String {
    let screen = picture(ti);
    let lines = screen.lines().take(90);
    let lines = lines.map(|line| if line.trim() == "######" { "" } else { line });
    lines.collect::<Vec<_>>().join("\n")
}

/// Compares the screen with `tests/ti-screens/<name>.txt`. `UPDATE_SCREENS=1` writes the file.
/// Look at it before committing.
fn assert_screen(ti: &Ti, name: &str) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/ti-screens/{name}.txt"));
    let screen = picture(ti);
    if std::env::var_os("UPDATE_SCREENS").is_some() {
        std::fs::write(file, screen).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(file).unwrap().replace("\r\n", "\n");
    assert!(screen == expected, "{name}:\n{screen}");
}

#[test]
fn it_calculates() {
    for (model, name) in [
        (CalculatorModel::Ti89, "182-ti89"),
        (CalculatorModel::Ti89Ti, "182-titanium"),
    ] {
        let mut ti = started(model);
        assert_eq!(ti.model(), model);
        for character in "12+34*5".chars() {
            assert!(ti.type_character(character));
        }
        // It must not overtake what was typed before it.
        ti.hold(KeyMask::ENTER);
        ti.run(0.1, || true);
        ti.hold(KeyMask::empty());
        type_in(&mut ti, "");
        assert_screen(&ti, name);
    }
}

#[test]
fn typed_text_arrives_as_it_was_typed() {
    // Everything that PedroM shows as itself. It writes words such as `sin(` for other keys.
    let texts = [
        ("small", "abcdefghijklmnopqrstuvwxyz"),
        ("capital", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
        ("digits", "0123456789.,()=|+-*/^"),
        ("signs", "'{}[]°;:\"\\<>_a b7aB[7"),
    ];
    for (name, text) in texts {
        let mut plain = ti89();
        type_in(&mut plain, text);
        assert_screen(&plain, &format!("typed-{name}"));
        for speed in [1, 10] {
            for before in [
                &[KeyMask::ALPHA, KeyMask::ALPHA][..],
                &[KeyMask::ALPHA],
                &[KeyMask::SHIFT, KeyMask::ALPHA],
                &[KeyMask::SECOND],
                &[KeyMask::DIAMOND],
            ] {
                let mut ti = ti89();
                ti.set_speed(speed);
                for &key in before {
                    ti.tap(key);
                    ti.run(0.2, || true);
                }
                assert!(ti.active().is_some());
                type_in(&mut ti, text);
                assert_eq!(still(&ti), still(&plain), "{name} {speed} {before:?}");
            }
        }
    }
}

/// The screen while the cursor, which can stand beside text, is not there.
fn without_cursor(ti: &mut Ti) -> String {
    let screens = (0..12).map(|_| {
        ti.run(0.1, || true);
        still(ti)
    });
    let dark = |screen: &String| screen.matches('#').count();
    screens.min_by_key(dark).unwrap()
}

const WIDE: [CalculatorModel; 2] = [CalculatorModel::Ti92Plus, CalculatorModel::TiV200];

#[test]
fn wide_models_type_what_is_typed() {
    // PedroM has none of the signs on letters.
    let texts = [
        "abcdefghijklmnopqrstuvwxyz",
        "ABC xYz Qq",
        "0123.,()=+-*/^{}[]\\<>",
    ];
    for (model, name) in WIDE.into_iter().zip(["ti92plus", "v200"]) {
        for (number, text) in texts.into_iter().enumerate() {
            let mut plain = started(model);
            type_in(&mut plain, text);
            assert_screen(&plain, &format!("typed-{name}-{number}"));
            let expected = without_cursor(&mut plain);
            for before in [
                KeyMask::HAND,
                KeyMask::SECOND,
                KeyMask::DIAMOND,
                KeyMask::SHIFT,
            ] {
                let mut ti = started(model);
                ti.tap(before);
                ti.run(0.3, || true);
                assert!(ti.active().is_some());
                type_in(&mut ti, text);
                assert_eq!(
                    without_cursor(&mut ti),
                    expected,
                    "{model} {text} {before:?}"
                );
                assert_eq!(ti.active(), None);
            }
        }
    }
}

/// PedroM keeps the mark of 2nd while capitals are locked.
#[test]
fn text_after_the_lock_of_capitals_stays_text() {
    for model in WIDE {
        let mut capitals = started(model);
        type_in(&mut capitals, "ABCDEFGH");
        let mut ti = started(model);
        ti.type_key(KeyMask::Z, Some(Modifier::Second));
        ti.run(0.5, || true);
        type_in(&mut ti, "abcdefgh");
        let line = |ti: &mut Ti| -> Vec<String> {
            let screen = without_cursor(ti);
            // Without the line of the marks.
            screen.lines().take(110).map(Into::into).collect()
        };
        assert_eq!(line(&mut ti), line(&mut capitals), "{model}");
    }
}

#[test]
fn a_held_hand_is_active() {
    let mut ti = started(CalculatorModel::TiV200);
    ti.hold(KeyMask::HAND);
    ti.run(0.2, || true);
    assert_eq!(ti.active(), Some(Modifier::Hand));
}

/// The systems of `TI_92_PLUS_ROM` and `TI_V200_ROM`, at rest on the home screen.
fn wide_systems_of_ti() -> impl Iterator<Item = Ti> {
    ["TI_92_PLUS_ROM", "TI_V200_ROM"].into_iter().map(|name| {
        let file = std::env::var_os(name).unwrap();
        let mut ti = Ti::open(std::fs::read(file).unwrap().into()).unwrap();
        ti.run(45.0, || true);
        ti.type_key(KeyMask::ESC, None);
        ti.type_key(KeyMask::Q, Some(Modifier::Diamond));
        ti.run(3.0, || true);
        ti.tap(KeyMask::CLEAR);
        ti.run(0.5, || true);
        assert_eq!(ti.pace(), Pace::Waiting);
        ti
    })
}

/// The rows of the entry line, while the cursor is not there.
fn entry(ti: &mut Ti) -> String {
    let screens = (0..12).map(|_| {
        ti.run(0.1, || true);
        let screen = picture(ti);
        let lines = screen.lines().skip(108).take(13);
        lines.collect::<Vec<_>>().join("\n")
    });
    let dark = |screen: &String| screen.matches('#').count();
    screens.min_by_key(dark).unwrap()
}

#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn the_wide_systems_of_ti_type_too() {
    for mut ti in wide_systems_of_ti() {
        let model = ti.model();
        let start = ti.state();
        type_in(&mut ti, "aQ7(,[|\"b");
        let plain = entry(&mut ti);
        for before in [
            KeyMask::HAND,
            KeyMask::SECOND,
            KeyMask::DIAMOND,
            KeyMask::SHIFT,
        ] {
            ti.load(&start).unwrap();
            ti.tap(before);
            ti.run(0.3, || true);
            assert!(ti.active().is_some(), "{model} {before:?}");
            type_in(&mut ti, "aQ7(,[|\"b");
            assert_eq!(entry(&mut ti), plain, "{model} {before:?}");
        }
        // Each character writes something of its own.
        let mut all = std::collections::HashMap::new();
        let characters = ('!'..='~').filter(|&other| !"$%`~'*/-".contains(other));
        let characters: Vec<_> = characters.chain("π∞°θ∠≠≤≥√∫×÷−′Σ▸©ß".chars()).collect();
        for &character in &characters {
            ti.load(&start).unwrap();
            // Between letters, no sign starts with the last answer.
            type_in(&mut ti, &format!("a{character}b"));
            let same = all.insert(entry(&mut ti), character);
            assert_eq!(same, None, "{model} {character}\n{}", entry(&mut ti));
        }
        assert_eq!(all.len(), characters.len());
    }
}

/// The labels of ◆ that show nothing on an empty home screen.
#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn labels_of_ti_do_something() {
    for mut ti in wide_systems_of_ti() {
        let model = ti.model();
        let start = ti.state();
        let tap = |ti: &mut Ti, key: KeyMask| {
            ti.tap(key);
            ti.run(1.0, || true);
        };
        let press = |ti: &mut Ti, modifier: Modifier, label: &str| {
            let key = keys::all(model).find(|key| key.shown(Some(modifier)).name == label);
            ti.type_key(key.unwrap().mask, Some(modifier));
            ti.run(1.5, || true);
        };
        let written = |ti: &mut Ti, text: &str| {
            ti.load(&start).unwrap();
            type_in(ti, text);
            entry(ti)
        };
        let [xy, xz, xyz, xyzz, xyzzz] =
            ["xy", "xz", "xyz", "xyzz", "xyzzz"].map(|text| written(&mut ti, text));

        written(&mut ti, "xyz");
        tap(&mut ti, KeyMask::LEFT);
        tap(&mut ti, KeyMask::LEFT);
        press(&mut ti, Modifier::Diamond, "DEL");
        assert_eq!(entry(&mut ti), xz, "{model}");

        written(&mut ti, "xyz");
        ti.type_key(KeyMask::LEFT, Some(Modifier::Shift));
        ti.run(1.0, || true);
        press(&mut ti, Modifier::Diamond, "CUT");
        assert_eq!(entry(&mut ti), xy, "{model}");
        press(&mut ti, Modifier::Diamond, "PASTE");
        assert_eq!(entry(&mut ti), xyz, "{model}");
        press(&mut ti, Modifier::Diamond, "PASTE");
        assert_eq!(entry(&mut ti), xyzz, "{model}");

        written(&mut ti, "xyzz");
        ti.type_key(KeyMask::LEFT, Some(Modifier::Shift));
        ti.run(1.0, || true);
        press(&mut ti, Modifier::Diamond, "COPY");
        tap(&mut ti, KeyMask::RIGHT);
        press(&mut ti, Modifier::Diamond, "PASTE");
        assert_eq!(entry(&mut ti), xyzzz, "{model}");

        // The text editor, with a new text.
        ti.load(&start).unwrap();
        tap(&mut ti, KeyMask::APPS);
        if model == CalculatorModel::TiV200 {
            tap(&mut ti, KeyMask::DOWN);
            tap(&mut ti, KeyMask::ENTER);
        } else {
            tap(&mut ti, KeyMask::D8);
        }
        tap(&mut ti, KeyMask::D3);
        tap(&mut ti, KeyMask::DOWN);
        tap(&mut ti, KeyMask::DOWN);
        type_in(&mut ti, "t");
        tap(&mut ti, KeyMask::ENTER);
        tap(&mut ti, KeyMask::ENTER);
        ti.run(2.0, || true);
        // Below the menus and above the line of the modifiers.
        let middle = |ti: &Ti| -> Vec<String> {
            let screen = picture(ti);
            screen.lines().skip(40).take(70).map(Into::into).collect()
        };
        type_in(&mut ti, "q");
        let editor = ti.state();
        let before = middle(&ti);
        ti.type_key(KeyMask::J, Some(Modifier::Diamond));
        ti.run(1.5, || true);
        assert_eq!(middle(&ti), before, "{model}");
        for label in ["OPEN", "NEW"] {
            ti.load(&editor).unwrap();
            press(&mut ti, Modifier::Diamond, label);
            assert_ne!(middle(&ti), before, "{model} {label}");
        }
    }
}

#[test]
fn only_so_much_text_waits() {
    let mut ti = ti89();
    let taken = (0..1000).filter(|_| ti.type_character('1')).count();
    assert!((200..1000).contains(&taken), "{taken}");
    assert!(!ti.type_character('é'));
}

/// A system without a status line that only counts, and never sleeps.
fn counting() -> Vec<u8> {
    let mut rom = std::fs::read(asset("pedrom89.tib")).unwrap();
    // The field with the first stack pointer and program counter.
    let field = [0x80, 0x7F].as_slice();
    let field = rom.windows(2).position(|bytes| bytes == field).unwrap();
    let start = &rom[field + 14..field + 18];
    let start = u32::from_be_bytes(start.try_into().unwrap()) as usize - 0x21_2000;
    // addq.l #1,d0; bra back
    rom[start..start + 4].copy_from_slice(&[0x52, 0x80, 0x60, 0xFC]);
    rom
}

fn asset(name: &str) -> std::path::PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    folder.join("assets/pedrom").join(name)
}

#[test]
fn typing_into_an_unknown_system_ends() {
    let mut ti = Ti::open(counting().into()).unwrap();
    assert!(ti.type_character('a'));
    ti.run(10.0, || true);
    assert!(!ti.is_typing());
    assert_eq!((ti.active(), ti.pace()), (None, Pace::Busy));
}

#[test]
fn on_does_not_wait_while_it_works() {
    let mut ti = Ti::open(counting().into()).unwrap();
    for is_held in [false, true] {
        for _ in 0..20 {
            ti.type_character('a');
        }
        ti.run(0.1, || true);
        if is_held {
            ti.hold(KeyMask::ON);
        } else {
            ti.tap(KeyMask::ON);
        }
        ti.run(0.5, || true);
        assert!(!ti.is_typing());
    }
}

/// A key that is pressed while text still waits comes after it.
#[test]
fn a_modifier_held_behind_text_does_not_change_it() {
    for model in MODELS {
        let mut plain = started(model);
        type_in(&mut plain, "aQ7");
        let expected = without_cursor(&mut plain);
        let own = if keys::is_wide(model) {
            KeyMask::HAND
        } else {
            KeyMask::ALPHA
        };
        for key in [KeyMask::SECOND, KeyMask::DIAMOND, KeyMask::SHIFT, own] {
            let mut ti = started(model);
            for character in "aQ7".chars() {
                assert!(ti.type_character(character));
            }
            ti.hold(key);
            while ti.is_typing() {
                ti.run(0.1, || true);
            }
            ti.run(0.5, || true);
            assert!(ti.active().is_some());
            ti.hold(KeyMask::empty());
            ti.run(0.5, || true);
            assert_eq!(without_cursor(&mut ti), expected, "{model} {key:?}");
        }
    }
}

/// Letting go of it in between would press it once more.
#[test]
fn a_held_key_stays_down_while_it_is_typed_too() {
    for model in MODELS {
        let [held, both] = [0, 2].map(|taps| {
            let mut ti = started(model);
            ti.hold(KeyMask::D1);
            ti.run(0.1, || true);
            for _ in 0..taps {
                assert!(ti.type_key(KeyMask::D1, None));
            }
            ti.run(1.0, || true);
            assert!(!ti.is_typing());
            without_cursor(&mut ti)
        });
        assert_eq!(both, held, "{model}");
    }
}

/// It is pressed, let go and pressed again before the text is through.
#[test]
fn a_modifier_held_twice_behind_text_does_not_change_it() {
    for model in MODELS {
        let mut plain = started(model);
        type_in(&mut plain, "a7");
        let expected = without_cursor(&mut plain);
        let mut ti = started(model);
        assert!(ti.type_character('a'));
        ti.hold(KeyMask::SHIFT);
        ti.hold(KeyMask::empty());
        assert!(ti.type_character('7'));
        ti.hold(KeyMask::SHIFT);
        while ti.is_typing() {
            ti.run(0.1, || true);
        }
        ti.hold(KeyMask::empty());
        ti.run(0.5, || true);
        assert_eq!(without_cursor(&mut ti), expected, "{model}");
    }
}

#[test]
fn held_modifiers_are_active() {
    let mut ti = ti89();
    for (key, modifier) in [
        (KeyMask::SECOND, Modifier::Second),
        (KeyMask::DIAMOND, Modifier::Diamond),
        (KeyMask::SHIFT, Modifier::Shift),
        (KeyMask::ALPHA, Modifier::Alpha),
    ] {
        ti.hold(key);
        ti.run(0.2, || true);
        assert_eq!(ti.active(), Some(modifier));
        ti.hold(key | KeyMask::EQUALS);
        ti.run(0.2, || true);
        assert_eq!(ti.active(), Some(modifier));
        ti.hold(KeyMask::empty());
        ti.run(0.3, || true);
        assert_eq!(ti.active(), None, "{modifier:?}");
    }
}

#[test]
fn it_stops_when_it_is_told_to() {
    let mut ti = ti89();
    let before = ti.clock();
    ti.run(1.0, || false);
    let second = CalculatorModel::Ti89.clocks_per_second();
    assert!(ti.clock() - before <= second / 400);
    // Small steps add up to the same time.
    let before = ti.clock();
    for _ in 0..1000 {
        ti.run(0.0001, || true);
    }
    let passed = ti.clock() - before;
    assert!(passed.abs_diff(second / 10) < second / 400, "{passed}");
}

#[test]
fn it_tells_how_busy_it_is() {
    let mut ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
    ti.run(0.1, || true);
    assert_eq!(ti.pace(), Pace::Busy);
    let mut ti = ti89();
    ti.run(1.0, || true);
    assert_eq!(ti.pace(), Pace::Waiting);
    ti.tap(KeyMask::D1);
    ti.run(0.1, || true);
    assert_eq!(ti.pace(), Pace::Busy);
    ti.run(1.0, || true);
    assert_eq!(ti.pace(), Pace::Waiting);
    ti.type_key(KeyMask::ON, Some(Modifier::Second));
    ti.run(3.0, || true);
    assert_eq!(ti.pace(), Pace::Off);
    ti.tap(KeyMask::ON);
    assert_eq!(ti.pace(), Pace::Busy);
    ti.run(2.0, || true);
    assert_eq!(ti.pace(), Pace::Waiting);
}

#[test]
fn it_tells_when_there_is_something_to_keep() {
    let mut ti = ti89();
    ti.run(60.0, || true);
    assert!(!ti.is_changed());
    ti.tap(KeyMask::D1);
    assert!(ti.is_changed());
    ti.set_kept();
    ti.run(5.0, || true);
    assert!(!ti.is_changed());
    ti.reset().unwrap();
    assert!(ti.is_changed());
    ti.set_kept();
    // It starts again, which takes seconds.
    ti.run(2.0, || true);
    assert!(ti.is_changed());
}

#[test]
fn a_state_brings_everything_back_but_keys_and_speed() {
    let mut ti = ti89();
    type_in(&mut ti, "123");
    ti.hold(KeyMask::D4);
    ti.run(0.2, || true);
    let state = ti.state();
    let mut other = Ti::pedrom(CalculatorModel::Ti89).unwrap();
    other.set_speed(5);
    other.load(&state).unwrap();
    assert_eq!(picture(&other), picture(&ti));
    // No key repeats, since none is down.
    let before = still(&other);
    other.run(2.0, || true);
    assert_eq!(still(&other), before);
    assert_eq!(other.speed(), 5);
    let wrong = other.load(&state[..1000]).unwrap_err();
    assert!(!wrong.is_empty());
    let mut titanium = started(CalculatorModel::Ti89Ti);
    assert!(titanium.load(&state).is_err());
}

#[test]
fn pedrom_starts_as_every_model() {
    for model in MODELS {
        assert_eq!(Ti::pedrom(model).unwrap().model(), model);
        assert_eq!(model_from_id(model_id(model)), Some(model));
    }
    for (model, name) in [
        (CalculatorModel::Ti92Plus, "182-ti92plus"),
        (CalculatorModel::TiV200, "182-v200"),
    ] {
        let mut ti = started(model);
        type_in(&mut ti, "12+34*5");
        ti.tap(KeyMask::ENTER);
        ti.run(1.0, || true);
        assert_screen(&ti, name);
    }
    assert!(Ti::pedrom(CalculatorModel::Ti92).is_err());
}

/// PedroM for the Voyage 200 does not say which model it is for.
#[test]
fn a_rom_without_a_name_is_opened_as_asked() {
    let rom: Arc<[u8]> = std::fs::read(asset("pedromv2.tib")).unwrap().into();
    let ti = Ti::open_as(rom, CalculatorModel::TiV200).unwrap();
    assert_eq!(ti.model(), CalculatorModel::TiV200);
    // One with a name keeps it.
    let rom: Arc<[u8]> = std::fs::read(asset("pedrom89ti.tib")).unwrap().into();
    let ti = Ti::open_as(rom, CalculatorModel::TiV200).unwrap();
    assert_eq!(ti.model(), CalculatorModel::Ti89Ti);
}

#[test]
fn files_that_cannot_be_used_say_why() {
    let why = |bytes: Vec<u8>| Ti::open(bytes.into()).err().unwrap();
    let mut ti92 = vec![0xFF; 1 << 20];
    ti92[..8].copy_from_slice(&[0, 0, 0x4C, 0, 0, 0x40, 0x01, 0]);
    assert_eq!(why(ti92), "Abacus cannot show the TI-92 yet");
    assert_eq!(why(b"Hello".to_vec()), "This is not a calculator ROM");
    assert_eq!(why(Vec::new()), "This is not a calculator ROM");
    assert_eq!(why(vec![1; Ti::MOST + 1]), "This file is too large");
    let rom = std::fs::read(asset("pedrom89.tib")).unwrap();
    assert!(!why(rom[..200].to_vec()).is_empty());
    // It does not say which model it is for.
    assert_eq!(Ti::open(rom.into()).unwrap().model(), CalculatorModel::Ti89);
}

/// Where the owner's ROMs are: `TI_89_ROM` and `TI_89_TITANIUM_ROM`.
#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn the_systems_of_ti_calculate_too() {
    for (variable, model) in [
        ("TI_89_ROM", CalculatorModel::Ti89),
        ("TI_89_TITANIUM_ROM", CalculatorModel::Ti89Ti),
    ] {
        let file = std::env::var_os(variable).unwrap();
        let mut ti = Ti::open(std::fs::read(file).unwrap().into()).unwrap();
        assert_eq!(ti.model(), model);
        ti.run(40.0, || true);
        ti.tap(KeyMask::HOME);
        ti.run(2.0, || true);
        assert_eq!(ti.pace(), Pace::Waiting);
        type_in(&mut ti, "ab7cDe[x X]A_\"z\"");
        let screen = picture(&ti);
        let name = format!("{model}");
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
        std::fs::write(folder.join(format!("{name}.txt")), &screen).unwrap();
        ti.set_kept();
        ti.run(60.0, || true);
        assert!(!ti.is_changed(), "{model}");
        ti.type_key(KeyMask::ON, Some(Modifier::Second));
        ti.run(3.0, || true);
        assert_eq!(ti.pace(), Pace::Off, "{model}");
    }
}

/// Both systems, at rest on the home screen.
fn systems_of_ti() -> impl Iterator<Item = Ti> {
    ["TI_89_ROM", "TI_89_TITANIUM_ROM"].into_iter().map(|name| {
        let file = std::env::var_os(name).unwrap();
        let mut ti = Ti::open(std::fs::read(file).unwrap().into()).unwrap();
        ti.run(40.0, || true);
        ti.tap(KeyMask::HOME);
        ti.run(2.0, || true);
        ti
    })
}

/// Lets it work on this, and returns once it does.
fn work_on(ti: &mut Ti, text: &str) {
    type_in(ti, text);
    ti.tap(KeyMask::ENTER);
    ti.run(0.5, || true);
    assert_eq!(ti.pace(), Pace::Busy);
}

fn run_to_rest(ti: &mut Ti) {
    let mut seconds = 0;
    while ti.pace() == Pace::Busy {
        ti.run(1.0, || true);
        seconds += 1;
        assert!(seconds < 60, "still busy");
    }
}

#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn text_waits_while_ti_works() {
    for mut ti in systems_of_ti() {
        let start = ti.state();
        for text in ["12ab34+X[7]", "a1(b"] {
            let mut screens = [String::new(), String::new()];
            for (screen, is_busy) in screens.iter_mut().zip([false, true]) {
                ti.load(&start).unwrap();
                work_on(&mut ti, "For i,1,4000:EndFor");
                if !is_busy {
                    run_to_rest(&mut ti);
                }
                for character in text.chars() {
                    assert!(ti.type_character(character));
                }
                run_to_rest(&mut ti);
                ti.run(1.0, || true);
                *screen = still(&ti);
            }
            assert!(screens[0] == screens[1], "{}\n{}", screens[0], screens[1]);
        }
    }
}

#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn on_stops_ti_at_once() {
    for mut ti in systems_of_ti() {
        work_on(&mut ti, "Loop:EndLoop");
        for character in "abcabc".chars() {
            ti.type_character(character);
        }
        ti.run(3.0, || true);
        assert!(ti.is_typing());
        ti.tap(KeyMask::ON);
        ti.run(3.0, || true);
        assert_eq!((ti.is_typing(), ti.pace()), (false, Pace::Waiting));
    }
}

/// A program can ask for a key itself.
#[test]
#[ignore = "needs TI's systems, which cannot be in the repository"]
fn a_program_of_ti_gets_a_typed_key() {
    for mut ti in systems_of_ti() {
        work_on(&mut ti, "While getKey()=0:EndWhile");
        ti.type_character('y');
        ti.run(4.0, || true);
        assert_eq!((ti.is_typing(), ti.pace()), (false, Pace::Waiting));
    }
}

#[derive(Clone, Debug)]
enum Doing {
    Hold(usize),
    LetGo,
    Tap(usize),
    Type(char),
    Run(f64),
    Reset,
    Load,
    Speed(u32),
}

fn doing() -> impl Strategy<Value = Doing> {
    prop_oneof![
        3 => (0..77usize).prop_map(Doing::Hold),
        2 => Just(Doing::LetGo),
        3 => (0..77usize).prop_map(Doing::Tap),
        4 => any::<char>().prop_map(Doing::Type),
        4 => proptest::char::range(' ', '~').prop_map(Doing::Type),
        6 => (0.0..0.2).prop_map(Doing::Run),
        1 => Just(Doing::Reset),
        1 => Just(Doing::Load),
        1 => (0..20u32).prop_map(Doing::Speed),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn nothing_crashes_it(model in 0..MODELS.len(), all in proptest::collection::vec(doing(), 1..40)) {
        let model = MODELS[model];
        let mut ti = started(model);
        let state = ti.state();
        let key = |index: usize| keys::all(model).nth(index % keys::all(model).count()).unwrap().mask;
        let mut held = KeyMask::empty();
        for doing in all {
            match doing {
                Doing::Hold(index) => {
                    held |= key(index);
                    ti.hold(held);
                }
                Doing::LetGo => {
                    held = KeyMask::empty();
                    ti.hold(held);
                }
                Doing::Tap(index) => ti.tap(key(index)),
                Doing::Type(character) => {
                    ti.type_character(character);
                }
                Doing::Run(seconds) => ti.run(seconds, || true),
                Doing::Reset => ti.reset().unwrap(),
                Doing::Load => ti.load(&state).unwrap(),
                Doing::Speed(times) => ti.set_speed(times),
            }
            ti.active();
            ti.pace();
        }
    }

    #[test]
    fn damaged_files_do_no_harm(cut in 0..97_523usize, changes in proptest::collection::vec((0..97_523usize, any::<u8>()), 0..20)) {
        static ROM: OnceLock<Vec<u8>> = OnceLock::new();
        let rom = ROM.get_or_init(|| std::fs::read(asset("pedrom89.tib")).unwrap());
        let mut changed = rom.clone();
        for (at, byte) in changes {
            changed[at] = byte;
        }
        for bytes in [&rom[..cut], &changed] {
            let bytes: Arc<[u8]> = bytes.into();
            if let Ok(mut ti) = Ti::open(bytes) {
                ti.type_character('a');
                ti.run(0.3, || true);
            }
        }
    }
}
