//! Checks the real icons in this repository.
#![allow(clippy::unwrap_used)]

use abacus_icons::FONT;
use abacus_icons::icons::ALL;
use icon_builder::{Weight, build, build_signs, icons_folder};
use skrifa::{FontRef, MetadataProvider};
use ttf_parser::Face;

#[test]
fn the_built_files_are_up_to_date() {
    let built = build(&icons_folder()).unwrap();
    let hint = "is out of date: run `cargo run -p icon-builder` and commit the result";
    assert!(built.font == FONT, "abacus-icons.ttf {hint}");
    let rust = std::fs::read_to_string(icons_folder().join("src/icons.rs")).unwrap();
    assert!(built.rust == rust.replace("\r\n", "\n"), "icons.rs {hint}");
}

#[test]
fn the_sign_fonts_are_up_to_date_and_complete() {
    let folder = icons_folder().join("signs");
    for (weight, font, class) in [
        (Weight::Regular, abacus_icons::SIGNS_REGULAR, 400),
        (Weight::Semibold, abacus_icons::SIGNS_SEMIBOLD, 600),
    ] {
        let hint = "run `cargo run -p icon-builder` and commit the result";
        assert!(build_signs(&folder, weight).unwrap() == font, "{hint}");
        let face = Face::parse(font, 0).unwrap();
        assert_eq!(face.weight().to_number(), class);
        // The baseline is 5 of the 24 drawing units from the bottom.
        assert_eq!((face.ascender(), face.descender()), (1520, -400));
        for (sign, width) in [('−', 1312), ('√', 1040), ('π', 1072)] {
            let glyph = face.glyph_index(sign).unwrap();
            assert_eq!(face.glyph_hor_advance(glyph), Some(width), "{sign}");
            let bounds = face.glyph_bounding_box(glyph).unwrap();
            assert!(bounds.x_min >= 0 && bounds.x_max <= width as i16, "{sign}");
        }
        let pi = face.glyph_index('π').unwrap();
        let pi = face.glyph_bounding_box(pi).unwrap();
        assert!(pi.y_min.abs() <= 2, "π stands on the baseline");
    }
}

#[test]
fn every_name_finds_its_icon() {
    let face = Face::parse(FONT, 0).unwrap();
    assert!(!ALL.is_empty());
    for (name, text) in ALL {
        let glyph = face.glyph_index(text.chars().next().unwrap()).unwrap();
        assert_eq!(face.glyph_name(glyph), Some(*name));
    }
}

const PLANNED: [&str; 36] = [
    "add",
    "subtract",
    "multiply",
    "divide",
    "equals",
    "percent",
    "negate",
    "backspace",
    "reciprocal",
    "square",
    "cube",
    "power",
    "square-root",
    "cube-root",
    "nth-root",
    "ten-power",
    "two-power",
    "e-power",
    "log-base",
    "factorial",
    "absolute",
    "floor",
    "ceiling",
    "pi",
    "e",
    "second",
    "trigonometry",
    "function",
    "menu",
    "history",
    "keep-on-top",
    "back-to-full-view",
    "settings",
    "back",
    "delete",
    "chevron-down",
];

#[test]
fn all_planned_icons_exist() {
    let names: Vec<_> = ALL.iter().map(|(name, _)| *name).collect();
    // Later icons go after these, so that none of these changes its character.
    assert!(names.starts_with(&PLANNED), "{names:?}");
}

#[test]
fn lines_have_the_planned_thickness() {
    for (name, _) in ALL {
        let path = icons_folder().join(format!("svg/{name}.svg"));
        let svg = std::fs::read_to_string(path).unwrap();
        let widths = svg.split("stroke-width=\"").skip(1);
        for width in widths.map(|rest| rest.split('"').next().unwrap()) {
            assert!(["1.25", "1"].contains(&width), "{name}: {width}");
        }
    }
}

/// How dark each pixel of an icon is at 16 pixels.
fn pixels(character: &str) -> Vec<u8> {
    let font = FontRef::new(FONT).unwrap();
    let glyph = font.charmap().map(character.chars().next().unwrap());
    icon_builder::preview::draw_icon(&font, glyph.unwrap(), 16, [0; 3])
        .unwrap()
        .pixels()
        .iter()
        .map(|p| p.alpha())
        .collect()
}

#[test]
fn no_two_icons_look_the_same() {
    let icons: Vec<_> = ALL.iter().map(|(name, c)| (name, pixels(c))).collect();
    for (i, (name, a)) in icons.iter().enumerate() {
        for (other, b) in &icons[..i] {
            let pairs = a.iter().zip(b);
            let different = pairs.filter(|(a, b)| a.abs_diff(**b) > 32).count();
            assert!(different >= 6, "{name} and {other}: {different}");
        }
    }
}
