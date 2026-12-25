//! Checks the real icons in this repository.
#![allow(clippy::unwrap_used, clippy::panic)]

use abacus_icons::FONT;
use abacus_icons::icons::ALL;
use icon_builder::{Weight, build, build_signs, icons_folder};
use skrifa::{FontRef, MetadataProvider};
use ttf_parser::Face;
use usvg::{Group, Node, Options, Resolvers, Tree};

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
        for sign in "−√πθ→′″⇧◆⇆▸∞∫∠≈␣⁻ˣ".chars() {
            let glyph = face.glyph_index(sign);
            let glyph = glyph.unwrap_or_else(|| panic!("{sign} is missing"));
            let width = face.glyph_hor_advance(glyph).unwrap();
            let ink = face.glyph_bounding_box(glyph).unwrap();
            let is_inside = ink.x_min >= 0 && ink.x_max <= width as i16;
            assert!(is_inside && ink.width() > 0, "{sign}: {ink:?}");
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

/// How thick the lines of a drawing are, in units of a 24 by 24 drawing.
fn thicknesses(svg: &str) -> Vec<f32> {
    fn collect(group: &Group, scale: f32, found: &mut Vec<f32>) {
        for node in group.children() {
            match node {
                Node::Group(group) => collect(group, scale, found),
                Node::Path(path) => found.extend(path.stroke().map(|line| {
                    let (x, y) = path.abs_transform().get_scale();
                    line.width().get() * (x * y).sqrt() * scale
                })),
                _ => {}
            }
        }
    }
    let tree = Tree::from_str(svg, &Options::default(), &Resolvers::default()).unwrap();
    let mut found = Vec::new();
    collect(tree.root(), 24.0 / tree.size().width(), &mut found);
    found
}

fn is_planned(thickness: f32) -> bool {
    [1.25, 1.0]
        .iter()
        .any(|planned| (thickness - planned).abs() < 0.001)
}

#[test]
fn lines_have_the_planned_thickness() {
    let mut lines = 0;
    for (name, _) in ALL {
        let path = icons_folder().join(format!("svg/{name}.svg"));
        for thickness in thicknesses(&std::fs::read_to_string(path).unwrap()) {
            assert!(is_planned(thickness), "{name}: {thickness}");
            lines += 1;
        }
    }
    assert!(lines > ALL.len(), "only {lines} lines were found");
}

#[test]
fn every_way_to_set_a_thickness_is_seen() {
    let svg = |size: &str, body: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" {size} viewBox="0 0 24 24" stroke="black">{body}</svg>"#
        )
    };
    for (size, body, expected) in [
        ("", r#"<path stroke-width="2" d="M4 12H20"/>"#, 2.0),
        ("", r#"<path style="stroke-width:2" d="M4 12H20"/>"#, 2.0),
        (
            "",
            r#"<g style="stroke-width: 2px"><path d="M4 12H20"/></g>"#,
            2.0,
        ),
        ("", r#"<path d="M4 12H20"/>"#, 1.0),
        ("", r#"<path transform="scale(2)" d="M4 6H10"/>"#, 2.0),
        (
            r#"width="48" height="48""#,
            r#"<path stroke-width="2" d="M4 12H20"/>"#,
            2.0,
        ),
    ] {
        let found = thicknesses(&svg(size, body));
        let is_right = found.len() == 1 && (found[0] - expected).abs() < 0.001;
        assert!(is_right, "{body}: {found:?}");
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
