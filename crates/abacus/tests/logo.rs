//! The icon of the app.
//!
//! `UPDATE_ICON=1 cargo test -p abacus-app --test logo` renews the icon of the web page.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus::logo::{bitmap, draw};
use std::{env, fs, path::Path};

fn pixel(rgba: &[u8], size: i32, x: i32, y: i32) -> &[u8] {
    &rgba[4 * (y * size + x) as usize..][..4]
}

#[test]
fn the_icon_has_beads_above_and_below_a_bar_at_every_size() {
    for size in [16, 20, 24, 32, 48, 64, 256] {
        let rgba = draw(size);
        assert_eq!(rgba.len(), (4 * size * size) as usize);
        // How often it gets bright from one pixel to the next.
        let count = |pixels: Vec<&[u8]>| {
            let is_bead = |pixel: &[u8]| pixel[0] > 200;
            let starts = pixels.windows(2);
            starts.filter(|p| !is_bead(p[0]) && is_bead(p[1])).count()
        };
        let at = |place: i32| place * size / 64;
        // Across the beads above the bar, and down each rod on both sides of it.
        let across = (0..size).map(|x| pixel(&rgba, size, x, at(8))).collect();
        assert_eq!(count(across), 3, "{size}");
        for rod in [12, 32, 52] {
            let down = |from: i32, to: i32| {
                let part = at(from)..at(to);
                count(part.map(|y| pixel(&rgba, size, at(rod), y)).collect())
            };
            assert_eq!((down(0, 16), down(25, 64)), (1, 2), "{size}: {rod}");
        }
        // The bar joins the rods.
        let is_joined = pixel(&rgba, size, at(22), at(20))[0] > 100;
        assert!(is_joined, "{size}");
        assert_eq!(pixel(&rgba, size, 0, 0)[3], 0, "{size}");
        assert_eq!(pixel(&rgba, size, size / 2, 0)[3], 255, "{size}");
    }
}

/// A `.ico` file for the tabs of browsers.
fn favicon() -> Vec<u8> {
    let images = [16, 32, 48].map(|size| (size, bitmap(size)));
    let mut file = [0, 1, images.len() as u16].map(u16::to_le_bytes).concat();
    let mut start = file.len() + 16 * images.len();
    for (size, image) in &images {
        file.extend([*size as u8, *size as u8, 0, 0]);
        // One plane with 32 bits for each pixel.
        file.extend([1_u16, 32].map(u16::to_le_bytes).concat());
        file.extend(
            [image.len() as u32, start as u32]
                .map(u32::to_le_bytes)
                .concat(),
        );
        start += image.len();
    }
    file.extend(images.into_iter().flat_map(|(_, image)| image));
    file
}

#[test]
fn the_web_page_has_the_icon() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
    let file = folder.join("favicon.ico");
    if env::var_os("UPDATE_ICON").is_some() {
        fs::write(&file, favicon()).unwrap();
    }
    let hint = "run `UPDATE_ICON=1 cargo test -p abacus-app --test logo`";
    assert!(fs::read(file).unwrap_or_default() == favicon(), "{hint}");
    let page = fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(page.contains(r#"<link rel="icon" href="favicon.ico""#));
}

#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn the_program_has_the_icon() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_abacus")).unwrap();
    // The start of the list of 7 icons, and its first one of 16 by 16 pixels.
    let list = [0, 0, 1, 0, 7, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    assert!(program.windows(list.len()).any(|part| part == list));
}
