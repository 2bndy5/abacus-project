//! The icon of the app.
#![allow(missing_docs, clippy::unwrap_used)]

use abacus::logo::draw;

fn pixel(rgba: &[u8], size: i32, x: i32, y: i32) -> &[u8] {
    &rgba[4 * (y * size + x) as usize..][..4]
}

#[test]
fn the_icon_is_symmetric_at_every_size() {
    for size in [16, 20, 24, 32, 48, 64, 256] {
        let rgba = draw(size);
        assert_eq!(rgba.len(), (4 * size * size) as usize);
        for (x, y) in (0..size).flat_map(|y| (0..size).map(move |x| (x, y))) {
            let here = pixel(&rgba, size, x, y);
            assert_eq!(here, pixel(&rgba, size, size - 1 - x, y), "{size}: {x} {y}");
            assert_eq!(here, pixel(&rgba, size, x, size - 1 - y), "{size}: {x} {y}");
        }
        let middle = size / 2;
        let column: Vec<_> = (0..size)
            .map(|y| pixel(&rgba, size, middle, y)[0])
            .collect();
        let bars = column.windows(2).filter(|pair| pair[0] < pair[1]).count();
        assert_eq!(bars, 2, "{size}: {column:?}");
        assert_eq!(pixel(&rgba, size, 0, 0)[3], 0, "{size}");
        assert_eq!(pixel(&rgba, size, middle, 0)[3], 255, "{size}");
    }
}

#[cfg(all(windows, target_env = "msvc"))]
#[test]
fn the_program_has_the_icon() {
    let program = std::fs::read(env!("CARGO_BIN_EXE_abacus")).unwrap();
    // The start of the list of 7 icons, and its first one of 16 by 16 pixels.
    let list = [0, 0, 1, 0, 7, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    assert!(program.windows(list.len()).any(|part| part == list));
}
