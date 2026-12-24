//! The icon of the app: an equals sign on a blue square with round corners.
//!
//! The build script uses this file too.

/// Draws the icon with `size` pixels to a side. Each pixel is red, green, blue and alpha.
pub fn draw(size: i32) -> Vec<u8> {
    // The measures are those of 64 pixels.
    let scaled = |length: i32| (length * size + 32) / 64;
    let radius = f64::from(12 * size) / 64.0;
    let margin = scaled(14);
    let bar = scaled(7).max(1);
    // The sign can only be in the middle if this is as odd or even as the size.
    let gap = scaled(8) + (scaled(8) + size) % 2;
    let top = (size - gap) / 2 - bar;
    let is_bar = |y: i32| (top..top + bar).contains(&y);

    let mut rgba = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let to_corner = |at: i32| {
                let at = f64::from(at.min(size - 1 - at)) + 0.5;
                (radius - at).max(0.0)
            };
            let distance = to_corner(x).hypot(to_corner(y));
            let cover = (radius + 0.5 - distance).clamp(0.0, 1.0);
            let is_sign =
                (margin..size - margin).contains(&x) && (is_bar(y) || is_bar(size - 1 - y));
            let color = if is_sign { [255; 3] } else { [0, 95, 184] };
            rgba.extend(color);
            rgba.push((255.0 * cover) as u8);
        }
    }
    rgba
}
