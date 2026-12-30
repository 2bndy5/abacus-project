//! The colors of the window.

use crate::session::{Settings, Theme};
use eframe::egui::{self, Color32, Context, Stroke, ThemePreference};

/// Everything that has a color.
#[derive(Clone, Copy)]
pub struct Colors {
    /// Behind everything.
    pub background: Color32,
    /// Behind menus and panels.
    pub panel: Color32,
    /// The lines of a graph's grid.
    pub grid: Color32,
    /// The curves of a graph.
    pub curves: [Color32; 10],
    /// Around keys and panels.
    pub edge: Color32,
    /// Text.
    pub text: Color32,
    /// Text that matters less.
    pub dim: Color32,
    /// Text on keys that do nothing now.
    pub off: Color32,
    /// Marks of mistakes.
    pub mistake: Color32,
    /// Notes that something was cut off.
    pub notice: Color32,
    /// Digit keys: at rest, under the pointer and pressed.
    pub digit: [Color32; 3],
    /// Other keys.
    pub other: [Color32; 3],
    /// Keys without a box.
    pub flat: [Color32; 3],
    /// The equals key, and everything that is chosen.
    pub accent: [Color32; 3],
    /// Text on the accent color.
    pub on_accent: Color32,
    /// The 2nd key of a TI calculator, and what it changes.
    pub second: Color32,
    /// The diamond key, and what it changes.
    pub diamond: Color32,
    /// The alpha key, and the letters.
    pub letter: Color32,
}

impl Colors {
    /// The colors for a dark or light window.
    pub fn new(is_dark: bool, accent: [u8; 3]) -> Self {
        let gray = Color32::from_gray;
        let [r, g, b] = accent;
        let accent = Color32::from_rgb(r, g, b);
        if is_dark {
            // A strong color glares on a dark window.
            let accent = accent.lerp_to_gamma(Color32::WHITE, 0.5);
            Self {
                background: gray(0x20),
                panel: gray(0x2B),
                grid: gray(0x3C),
                curves: [
                    0x4C9BF0, 0xF07A3A, 0x1FC0AE, 0xF2606B, 0x9F8CF7, 0xB5BD2A, 0xA9B4C0, 0x45C25C,
                    0xEE79BD, 0xC79A6B,
                ]
                .map(from_hex),
                edge: Color32::from_white_alpha(14),
                text: gray(0xFF),
                dim: gray(0xA8),
                off: gray(0x68),
                mistake: Color32::from_rgb(0xFF, 0x99, 0xA4),
                notice: Color32::from_rgb(0xFC, 0xC8, 0x5C),
                digit: [gray(0x3B), gray(0x34), gray(0x2B)],
                other: [gray(0x31), gray(0x3A), gray(0x29)],
                flat: [Color32::TRANSPARENT, gray(0x2D), gray(0x28)],
                accent: shades(accent, gray(0x20)),
                on_accent: contrast(accent),
                second: from_hex(0xFCC85C),
                diamond: from_hex(0x3FD0BF),
                letter: from_hex(0xB3A5FF),
            }
        } else {
            Self {
                background: gray(0xF3),
                panel: gray(0xFB),
                grid: gray(0xE4),
                curves: [
                    0x1F6FD0, 0xD4500C, 0x00857A, 0xC8282D, 0x6A4CE2, 0x6B8000, 0x4A5A6A, 0x0B7F2B,
                    0xB0368F, 0x8A5A2B,
                ]
                .map(from_hex),
                edge: Color32::from_black_alpha(20),
                text: gray(0x1B),
                dim: gray(0x5E),
                off: gray(0xA6),
                mistake: Color32::from_rgb(0xC4, 0x2B, 0x1C),
                notice: Color32::from_rgb(0x8A, 0x52, 0x00),
                digit: [gray(0xFF), gray(0xF8), gray(0xF1)],
                other: [gray(0xF9), gray(0xF1), gray(0xEB)],
                flat: [Color32::TRANSPARENT, gray(0xE9), gray(0xED)],
                accent: shades(accent, gray(0xF3)),
                on_accent: contrast(accent),
                second: from_hex(0x8A5200),
                diamond: from_hex(0x007F75),
                letter: from_hex(0x6A4CE2),
            }
        }
    }
}

fn from_hex(color: u32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub(super) fn shades(color: Color32, background: Color32) -> [Color32; 3] {
    [0.0, 0.1, 0.2].map(|part| color.lerp_to_gamma(background, part))
}

/// Black or white, whichever can be read on a color.
pub(super) fn contrast(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array().map(f32::from);
    if 0.3 * r + 0.59 * g + 0.11 * b > 140.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// Applies the settings, and tells which colors to draw with.
pub fn apply(ctx: &Context, settings: &Settings) -> Colors {
    ctx.set_theme(match settings.theme {
        Theme::System => ThemePreference::System,
        Theme::Light => ThemePreference::Light,
        Theme::Dark => ThemePreference::Dark,
    });
    let look = ctx.theme();
    let colors = Colors::new(look == egui::Theme::Dark, settings.accent);
    let current = ctx.style_of(look);
    let mut style = egui::Style::clone(&current);
    style.visuals.panel_fill = colors.background;
    style.visuals.window_fill = colors.panel;
    style.visuals.window_stroke = Stroke::new(1.0, colors.edge);
    style.visuals.override_text_color = Some(colors.text);
    style.visuals.selection.bg_fill = colors.accent[0].gamma_multiply(0.45);
    style.visuals.selection.stroke = Stroke::new(1.0, colors.text);
    style.visuals.text_cursor.stroke = Stroke::new(1.5, colors.text);
    // A blinking cursor would draw the window again and again.
    style.visuals.text_cursor.blink = false;
    style.visuals.extreme_bg_color = colors.background;
    if *current != style {
        ctx.set_style_of(look, style);
    }
    colors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lcd_decoration_is_off_by_default() {
        assert!(!Settings::default().lcd);
    }

    /// How bright a color is, and what tells it from others, both as the eye sees them.
    fn seen(color: Color32) -> (f32, [f32; 3]) {
        let [r, g, b, _] = egui::Rgba::from(color).to_array();
        let cones = [
            0.4122 * r + 0.5363 * g + 0.0515 * b,
            0.2119 * r + 0.6807 * g + 0.1074 * b,
            0.0883 * r + 0.2817 * g + 0.6300 * b,
        ];
        let [l, m, s] = cones.map(f32::cbrt);
        let lab = [
            0.2105 * l + 0.7936 * m - 0.0041 * s,
            1.9780 * l - 2.4286 * m + 0.4506 * s,
            0.0259 * l + 0.7828 * m - 0.8087 * s,
        ];
        (0.2126 * r + 0.7152 * g + 0.0722 * b, lab)
    }

    #[test]
    fn labels_of_the_ti_calculator_can_be_read() {
        for is_dark in [true, false] {
            let colors = Colors::new(is_dark, [0, 95, 184]);
            let Colors {
                second,
                diamond,
                letter,
                text,
                ..
            } = colors;
            let contrast_of = |a: Color32, b: Color32| {
                let (a, b) = (seen(a).0, seen(b).0);
                (a.max(b) + 0.05) / (a.min(b) + 0.05)
            };
            for color in [second, diamond, letter, text] {
                for key in [colors.digit[0], colors.other[0], contrast(color)] {
                    let contrast = contrast_of(color, key);
                    assert!(contrast >= 4.5, "{color:?} on {key:?}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn curves_can_be_seen_and_told_apart() {
        for is_dark in [true, false] {
            let colors = Colors::new(is_dark, [0, 95, 184]);
            let (background, _) = seen(colors.panel);
            for (index, color) in colors.curves.into_iter().enumerate() {
                let (bright, look) = seen(color);
                let (light, dark) = (bright.max(background), bright.min(background));
                assert!((light + 0.05) / (dark + 0.05) >= 3.0, "{color:?}");
                for other in &colors.curves[..index] {
                    let (_, other) = seen(*other);
                    let far = (look.iter().zip(other)).map(|(a, b)| (a - b).powi(2));
                    assert!(far.sum::<f32>().sqrt() > 0.075, "{color:?} {other:?}");
                }
            }
        }
    }
}
