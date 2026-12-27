//! The icon of the app: an abacus with a bar across its rods, white on a blue square with round corners.
//!
//! The build script uses this file too.

const BLUE: [f64; 3] = [0.0, 95.0, 184.0];
const LIGHT_BLUE: [f64; 3] = [150.0, 200.0, 245.0];
const WHITE: [f64; 3] = [255.0; 3];

/// The middle of each rod, and where its beads start. As all measures, they are those of 64 pixels.
/// Beads start and end at multiples of 4, so that they are sharp with 16 pixels too.
const RODS: [(f64, [f64; 3]); 3] = [
    (12.0, [4.0, 40.0, 52.0]),
    (32.0, [4.0, 28.0, 52.0]),
    (52.0, [4.0, 28.0, 40.0]),
];

/// Draws the icon with `size` pixels to a side. Each pixel is red, green, blue and alpha.
pub fn draw(size: i32) -> Vec<u8> {
    let scale = f64::from(size) / 64.0;
    let mut rgba = Vec::new();
    for y in 0..size {
        for x in 0..size {
            // How much of the pixel a box with round corners covers.
            let cover = |left: f64, top: f64, width: f64, height: f64, radius: f64| {
                let outside = |at: i32, start: f64, length: f64| {
                    let from_middle = f64::from(at) + 0.5 - (start + length / 2.0) * scale;
                    from_middle.abs() - (length / 2.0 - radius) * scale
                };
                let (x, y) = (outside(x, left, width), outside(y, top, height));
                let distance = x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0);
                (radius * scale - distance + 0.5).clamp(0.0, 1.0)
            };
            let mut color = BLUE;
            let mut paint = |new: [f64; 3], cover: f64| {
                for (old, new) in color.iter_mut().zip(new) {
                    *old += (new - *old) * cover;
                }
            };
            for (middle, beads) in RODS {
                paint(LIGHT_BLUE, cover(middle - 2.0, 4.0, 4.0, 56.0, 0.0));
                for top in beads {
                    paint(WHITE, cover(middle - 8.0, top, 16.0, 8.0, 3.0));
                }
            }
            paint(WHITE, cover(4.0, 18.0, 56.0, 4.0, 0.0));
            rgba.extend(color.map(|part| part.round() as u8));
            rgba.push((255.0 * cover(0.0, 0.0, 64.0, 64.0, 12.0)).round() as u8);
        }
    }
    rgba
}

/// Writes the icon as the bitmap that `.ico` files and Windows programs have: a header, the pixels from the bottom up, and an unused mask.
pub fn bitmap(size: i32) -> Vec<u8> {
    let mut image = Vec::new();
    // The height counts the mask too.
    for number in [40, size, 2 * size, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        image.extend(number.to_le_bytes());
    }
    let rgba = draw(size);
    for row in rgba.chunks(4 * size as usize).rev() {
        image.extend(row.chunks(4).flat_map(|p| [p[2], p[1], p[0], p[3]]));
    }
    // One bit for each pixel, in rows of whole groups of 32.
    let row = (size as usize).div_ceil(32) * 4;
    image.resize(image.len() + row * size as usize, 0);
    image
}
