//! Draws a picture of every icon in a finished font, on light and dark calculator keys.

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Transform};

/// Icons per column.
pub const ROWS: usize = 12;
const ROW_HEIGHT: usize = 72;
/// Light keys, then dark keys.
const THEMES: [Theme; 2] = [
    Theme {
        key: [0xF9, 0xF9, 0xF9],
        icon: [0x1A, 0x1A, 0x1A],
    },
    Theme {
        key: [0x32, 0x32, 0x32],
        icon: [0xFF, 0xFF, 0xFF],
    },
];
/// Where each size goes within a key, and its size. The last is 16 pixels, enlarged 4 times.
const SIZES: [(usize, usize); 4] = [(12, 16), (40, 24), (76, 48), (136, 64)];
const KEY_WIDTH: usize = 212;

struct Theme {
    key: [u8; 3],
    icon: [u8; 3],
}

/// Draws the sheet as a PNG file. Icons go down each column, in the order of the font.
pub fn draw(font: &[u8]) -> Result<Vec<u8>, String> {
    let font = FontRef::new(font).map_err(|e| e.to_string())?;
    let mut icons: Vec<(u32, GlyphId)> = font.charmap().mappings().collect();
    icons.sort_unstable();
    let columns = icons.len().div_ceil(ROWS) * THEMES.len();
    let (width, height) = (columns * KEY_WIDTH, icons.len().min(ROWS) * ROW_HEIGHT);
    let mut sheet = pixmap(width, height)?;
    for (index, &(_, glyph)) in icons.iter().enumerate() {
        for (theme, colors) in THEMES.iter().enumerate() {
            let (x, y) = corner(index, theme, 0, ROW_HEIGHT);
            let gap = 1.0;
            let (w, h) = (KEY_WIDTH as f32 - 2.0 * gap, ROW_HEIGHT as f32 - 2.0 * gap);
            if let Some(key) = Rect::from_xywh(x as f32 + gap, y as f32 + gap, w, h) {
                sheet.fill_rect(key, &paint(colors.key), Transform::identity(), None);
            }
            for (left, size) in SIZES {
                let (x, y) = corner(index, theme, left, size);
                // The last one shows the pixels of the first.
                let drawn = if size == 64 { 16 } else { size };
                let icon = draw_icon(&font, glyph, drawn, colors.icon)?;
                let scale = (size / drawn) as f32;
                let place = Transform::from_row(scale, 0.0, 0.0, scale, x as f32, y as f32);
                let plain = PixmapPaint::default();
                sheet.draw_pixmap(0, 0, icon.as_ref(), &plain, place, None);
            }
        }
    }
    sheet.encode_png().map_err(|e| e.to_string())
}

/// Draws one icon at one size, on a clear background.
pub fn draw_icon(
    font: &FontRef<'_>,
    glyph: GlyphId,
    size: usize,
    color: [u8; 3],
) -> Result<Pixmap, String> {
    let mut image = pixmap(size, size)?;
    let outline = font.outline_glyphs().get(glyph).ok_or("missing outline")?;
    let settings = DrawSettings::unhinted(Size::new(size as f32), LocationRef::default());
    let mut pen = Pen(PathBuilder::new());
    outline
        .draw(settings, &mut pen)
        .map_err(|e| e.to_string())?;
    if let Some(path) = pen.0.finish() {
        let flip = Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, size as f32);
        image.fill_path(&path, &paint(color), FillRule::Winding, flip, None);
    }
    Ok(image)
}

fn pixmap(width: usize, height: usize) -> Result<Pixmap, String> {
    Pixmap::new(width as u32, height as u32).ok_or_else(|| "the font has no icons".into())
}

fn paint([red, green, blue]: [u8; 3]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(red, green, blue, 255));
    paint
}

struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to(cx, cy, x, y);
    }
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.0.cubic_to(ax, ay, bx, by, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

/// The top left corner of one icon at one size.
fn corner(icon: usize, theme: usize, left: usize, size: usize) -> (usize, usize) {
    let (column, row) = (icon / ROWS, icon % ROWS);
    let x = (column * THEMES.len() + theme) * KEY_WIDTH + left;
    (x, row * ROW_HEIGHT + (ROW_HEIGHT - size) / 2)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use abacus_icons::FONT;
    use abacus_icons::icons::ALL;

    #[test]
    fn the_sheet_shows_each_icon_light_and_dark() {
        let sheet = Pixmap::decode_png(&draw(FONT).unwrap()).unwrap();
        for (icon, (name, _)) in ALL.iter().enumerate() {
            for (index, theme) in THEMES.iter().enumerate() {
                for (left, size) in SIZES {
                    let (x, y) = corner(icon, index, left, size);
                    let pixels = (y..y + size).flat_map(|y| (x..x + size).map(move |x| (x, y)));
                    let ink = pixels.filter(|&(x, y)| {
                        let p = sheet.pixel(x as u32, y as u32).unwrap();
                        p.red().abs_diff(theme.key[0]) > 40
                    });
                    let share = ink.count() as f64 / (size * size) as f64;
                    assert!((0.02..0.6).contains(&share), "{name} at {size}: {share}");
                }
            }
        }
    }

    #[test]
    fn refuses_a_broken_font() {
        assert!(draw(b"no font").is_err());
    }
}
