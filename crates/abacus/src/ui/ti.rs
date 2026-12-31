//! The TI calculator: its screen and its keys.

use super::fonts;
use super::keypad::{Button, Kind, Label, cell, dpad};
use super::theme::Colors;
use super::ti_wide;
use crate::session::TiPage;
use crate::ti::Ti;
use crate::ti::keys::{self, Face, Role, TiKey};
use eframe::egui::{
    self, Color32, ColorImage, EventFilter, PointerButton, Rect, Sense, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use ti_emu_m68k::{CalculatorModel, KeyMask, Modifier};

/// The pixels of the calculator's screen that are dark, and what is behind them.
const DARK: Color32 = Color32::from_rgb(0x1A, 0x21, 0x18);
const LIGHT: Color32 = Color32::from_rgb(0xC3, 0xCF, 0xAE);

/// The height of the title.
pub const HEADER: f32 = 40.0;
/// A window beside whose screen the keys are, and that is lower than this, has no title.
pub(super) const LOW_WINDOW: f32 = 310.0;
/// The width of the menus then, which are left of the screen.
pub(super) const STRIP: f32 = 38.0;
/// The space above and below the screen.
pub(super) const GAP: f32 = 4.0;
/// How much larger than the picture the screen is.
pub(super) const BORDER: Vec2 = vec2(12.0, 8.0);
/// The height of the narrow picture for its width.
const FLATNESS: f32 = 100.0 / 160.0;
/// Keys that are lower than this have smaller labels.
pub(super) const LOW: f32 = 27.0;
/// Keys of the wide models that are narrower than this have no small labels at rest.
const NARROW: f32 = 48.0;
/// The least size of their large labels.
const SMALLEST: f32 = 5.0;
/// The part of the width that may stay empty for sharp pixels.
const EMPTY: f32 = 0.2;

/// Where everything is.
pub struct Places {
    /// The title and the menus. If this is upright, it only has room for the menus.
    pub header: Rect,
    /// The calculator's screen, with its border.
    pub screen: Rect,
    /// The keys that are there now.
    pub keys: Vec<(&'static TiKey, Rect)>,
    /// The switch between the pages, if there are any.
    pub switch: Option<Rect>,
}

/// Divides the window for a model. Only the wide ones can have pages.
pub fn places(rect: Rect, model: CalculatorModel, page: TiPage) -> Places {
    if keys::is_wide(model) {
        ti_wide::places(rect, page, model)
    } else {
        narrow(rect)
    }
}

/// Divides the window for a TI-89. In a wide one, most keys are beside the screen. If it is low too, as a phone
/// on its side, the screen gets the height of the title and of the function keys.
fn narrow(rect: Rect) -> Places {
    let is_beside = rect.width() >= super::WIDE && rect.width() > rect.height();
    let (left, main) = if is_beside {
        // The other keys need some height too.
        let widest = 0.55 * (rect.height() - HEADER) / FLATNESS;
        let width = (0.415 * rect.width()).min(widest).max(332.0).round();
        let (left, right) = rect.split_left_right_at_x(rect.left() + width);
        (left, Some(right.with_min_x(right.left() + 8.0)))
    } else {
        (rect, None)
    };
    let is_low = is_beside && rect.height() < LOW_WINDOW;
    let (header, screen, below) = if is_low {
        // The rows are as high as those beside them.
        let below = cell(left, 1, 8, 0, 6).union(cell(left, 1, 8, 0, 7));
        let above = cell(left, 1, 8, 0, 0).union(cell(left, 1, 8, 0, 5));
        let (header, screen) = above.split_left_right_at_x(left.left() + STRIP);
        (header, screen, below)
    } else {
        let (header, below) = left.split_top_bottom_at_y(left.top() + HEADER);
        let height = (left.width() - BORDER.x) * FLATNESS + BORDER.y;
        let most = if is_beside {
            // The three rows below get their height first.
            below.height() - GAP - 3.0 * (LOW + 2.0)
        } else {
            0.42 * below.height()
        };
        let height = height.min(most).round();
        let (screen, below) = below.split_top_bottom_at_y(below.top() + height);
        (header, screen, below.with_min_y(below.top() + GAP))
    };

    // The row of the modifiers, and how many there are.
    let (second, rows) = match (is_low, is_beside) {
        (true, _) => (0, 2),
        (_, true) => (1, 3),
        _ => (1, 10),
    };
    let mut all = Vec::with_capacity(50);
    for (column, key) in keys::FUNCTIONS.iter().enumerate() {
        let place = match main {
            Some(main) if is_low => cell(main, 5, 8, column, 0),
            _ => cell(below, 5, rows, column, 0),
        };
        all.push((key, place));
    }
    let area = |row: usize, columns: std::ops::Range<usize>| {
        let first = cell(below, 5, rows, columns.start, row);
        first.union(cell(below, 5, rows, columns.end - 1, row + 1))
    };
    let modifiers = area(second, 0..3);
    for (row, keys) in keys::MODIFIERS.iter().enumerate() {
        for (column, key) in keys.iter().enumerate() {
            all.push((key, cell(modifiers, 3, 2, column, row)));
        }
    }
    let arrows = area(second, 3..5);
    all.extend(keys::ARROWS.iter().zip(dpad(arrows)));
    let (main, first, rows) = match main {
        Some(main) if is_low => (main, 1, 8),
        Some(main) => (main, 0, 7),
        None => (below, 3, 10),
    };
    for (row, keys) in keys::MAIN.iter().enumerate() {
        for (column, key) in keys.iter().enumerate() {
            all.push((key, cell(main, 5, rows, column, first + row)));
        }
    }
    Places {
        header,
        screen,
        keys: all,
        switch: None,
    }
}

/// The picture of the screen, as it was given to egui last.
#[derive(Default)]
pub struct Picture {
    texture: Option<TextureHandle>,
    pixels: Vec<u8>,
    is_sharp: bool,
    lcd: bool,
    on: Color32,
    off: Color32,
}

/// The size of the picture in a screen, and whether its pixels are whole pixels of the monitor.
fn picture_size(screen: Vec2, pixels: [usize; 2], pixels_per_point: f32) -> (Vec2, bool) {
    let pixels = vec2(pixels[0] as f32, pixels[1] as f32);
    let room = (screen - BORDER).max(Vec2::ZERO);
    // In pixels of the monitor for one of the calculator.
    let scale = (room.x / pixels.x).min(room.y / pixels.y) * pixels_per_point;
    let whole = (scale + 0.001).floor();
    let is_sharp = whole >= (1.0 - EMPTY) * scale - 0.001;
    let scale = if is_sharp { whole } else { scale };
    (pixels * scale / pixels_per_point, is_sharp)
}

/// Draws the calculator's screen.
pub fn screen(ui: &mut Ui, rect: Rect, ti: &Ti, picture: &mut Picture, lcd: bool, colors: &Colors) {
    let display = ti.screen();
    let geometry = display.geometry();
    let size = [geometry.width, geometry.height];
    let pixels_per_point = ui.ctx().pixels_per_point();
    let (points, is_sharp) = picture_size(rect.size(), size, pixels_per_point);
    let (off, on) = if lcd {
        (LIGHT, DARK)
    } else {
        (colors.background, colors.text)
    };
    if picture.texture.is_none()
        || picture.is_sharp != is_sharp
        || picture.pixels != display.pixels()
        || picture.lcd != lcd
        || picture.off != off
        || picture.on != on
    {
        let colors = display.pixels().iter();
        let colors = colors.map(|&pixel| if pixel == 0 { off } else { on });
        let image = ColorImage::new(size, colors.collect());
        let options = if is_sharp {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        match &mut picture.texture {
            Some(texture) => texture.set(image, options),
            None => {
                let texture = ui.ctx().load_texture("ti-screen", image, options);
                picture.texture = Some(texture);
            }
        }
        picture.is_sharp = is_sharp;
        picture.lcd = lcd;
        picture.off = off;
        picture.on = on;
        picture.pixels.clear();
        picture.pixels.extend(display.pixels());
    }
    let response = ui.interact(rect, ui.scope_id().with("ti-screen"), Sense::hover());
    let name = "Screen of the calculator";
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, name));
    blank(ui, rect, lcd, colors);
    if let Some(texture) = &picture.texture {
        let corner = rect.center() - points / 2.0;
        let corner = (corner.to_vec2() * pixels_per_point).round() / pixels_per_point;
        let place = Rect::from_min_size(corner.to_pos2(), points);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter()
            .image(texture.id(), place, whole, Color32::WHITE);
    }
}

/// Draws a screen that shows nothing.
pub fn blank(ui: &Ui, rect: Rect, lcd: bool, colors: &Colors) {
    ui.painter()
        .rect_filled(rect, 6.0, if lcd { LIGHT } else { colors.background });
}

/// The modifier that a key gives, with its color.
fn modifier(key: &TiKey, colors: &Colors) -> Option<(Color32, [Option<Modifier>; 3])> {
    use Modifier::{Alpha, AlphaLock, CapitalLock, Diamond, Hand, Second, Shift};
    match key.mask {
        KeyMask::SECOND => Some((colors.second, [Some(Second), None, None])),
        KeyMask::DIAMOND => Some((colors.diamond, [Some(Diamond), None, None])),
        // It has no color of its own on the original.
        KeyMask::SHIFT => Some((colors.text, [Some(Shift), None, None])),
        KeyMask::ALPHA => Some((
            colors.letter,
            [Some(Alpha), Some(AlphaLock), Some(CapitalLock)],
        )),
        // PedroM takes it for alpha.
        KeyMask::HAND => Some((colors.text, [Some(Hand), Some(Alpha), None])),
        _ => None,
    }
}

/// Draws the keys, and those that are down as pressed. Returns those that were pressed without a
/// pointer: with Enter, Space or a screen reader.
pub fn keys(ui: &mut Ui, places: &Places, ti: &Ti, down: KeyMask, colors: &Colors) -> KeyMask {
    let active = ti.active();
    let is_wide = keys::is_wide(ti.model());
    let mut pressed = KeyMask::empty();
    for &(key, place) in &places.keys {
        let shown = key.shown(active);
        let mut letters = [[0; 4]; 3];
        let [large, left, right] = &mut letters;
        let color = |role: Option<Role>| match role {
            Some(Role::Second) => colors.second,
            Some(Role::Diamond) => colors.diamond,
            Some(Role::Letter) => colors.letter,
            None => colors.dim,
        };
        let is_digit = matches!(
            key.mask,
            KeyMask::D0
                | KeyMask::D1
                | KeyMask::D2
                | KeyMask::D3
                | KeyMask::D4
                | KeyMask::D5
                | KeyMask::D6
                | KeyMask::D7
                | KeyMask::D8
                | KeyMask::D9
                | KeyMask::DOT
                | KeyMask::NEGATE
        );
        let kind = match key.mask {
            KeyMask::ENTER => Kind::Accent,
            _ if is_digit => Kind::Digit,
            _ => Kind::Other,
        };
        let modifier = modifier(key, colors);
        let is_word = matches!(key.mask, KeyMask::SECOND | KeyMask::ALPHA);
        let (face, role) = shown.large;
        let label = label(face, large);
        let is_arrow = keys::ARROWS.iter().any(|arrow| arrow.mask == key.mask);
        let mut button = Button::new(label, &shown.name)
            .id(key.name())
            .kind(kind)
            .strong(is_digit || is_word)
            .down(down.contains(key.mask));
        button = if is_arrow {
            button.size(15.0)
        } else {
            // There, only the name of a key that does something else now has room.
            let is_narrow = is_wide && place.width() < NARROW;
            let corner = |corner: Option<(Face, Option<Role>)>, letter| {
                let corner = corner.filter(|(_, role)| !is_narrow || role.is_none());
                corner.map(|(face, role)| (self::label(face, letter), color(role)))
            };
            let mut size = large_size(label, place.height());
            if is_wide && let Label::Text(text) = label {
                let width = |size| {
                    let font = if is_digit || is_word {
                        fonts::semibold(size)
                    } else {
                        fonts::text(size)
                    };
                    let galley = ui.painter().layout_no_wrap(text.into(), font, colors.text);
                    galley.size().x
                };
                // Widths do not grow evenly with the size.
                while size > SMALLEST && width(size) > place.width() - 4.0 {
                    size -= 0.5;
                }
            }
            let (left, right) = (corner(shown.left, left), corner(shown.right, right));
            let small = if place.height() < LOW { 7.5 } else { 9.0 };
            button.size(size).corners(left, right, small)
        };
        if let Some((tint, gives)) = modifier {
            button = button.tint(tint, active.is_some() && gives.contains(&active));
        }
        if role.is_some() {
            button = button.colored(color(role));
        }
        let response = button.show(ui, place, colors);
        if response.has_focus() {
            // The calculator needs these keys itself.
            let filter = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
                ..EventFilter::default()
            };
            let id = response.id;
            ui.memory_mut(|memory| memory.set_focus_lock_filter(id, filter));
        }
        if response.clicked() && !response.clicked_by(PointerButton::Primary) {
            pressed |= key.mask;
        }
    }
    pressed
}

fn label(face: Face, letter: &mut [u8; 4]) -> Label<'_> {
    match face {
        Face::Text(text) => Label::Text(text),
        Face::Icon(icon) => Label::Icon(icon),
        Face::Letter(character) => Label::Text(character.encode_utf8(letter)),
    }
}

/// The size of the large label on a key.
fn large_size(label: Label<'_>, height: f32) -> f32 {
    let size = if height < LOW {
        // Both rows of labels still have to fit.
        12.0
    } else {
        (0.42 * height).clamp(14.0, 19.0)
    };
    let part = match label {
        // The sign is smaller than letters.
        Label::Text("◆") => 1.3,
        Label::Text(text) => match text.chars().count() {
            0..=3 => 1.0,
            4..=6 => 0.78,
            _ => 0.7,
        },
        _ => 1.0,
    };
    (size * part).round()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn everything_has_its_place() {
        for (width, height, smallest) in [
            (340.0, 580.0, 30.0),
            (300.0, 460.0, 20.0),
            (590.0, 600.0, 20.0),
            (412.0, 915.0, 40.0),
            (720.0, 580.0, 30.0),
            (800.0, 360.0, 30.0),
            // Phones on their side, with the bars of a browser.
            (627.0, 243.0, 27.0),
            (667.0, 200.0, 21.0),
            (740.0, 317.0, 36.0),
            (740.0, 318.0, 27.0),
            (1920.0, 1080.0, 30.0),
        ] {
            let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height)).shrink(4.0);
            let Places {
                header,
                screen,
                keys,
                switch,
            } = narrow(whole);
            assert_eq!(switch, None);
            assert_eq!(keys.len(), 50);
            let mut all = vec![header, screen];
            all.extend(keys.iter().map(|&(_, place)| place));
            for (index, place) in all.iter().enumerate() {
                assert!(
                    whole.expand(0.5).contains_rect(*place),
                    "{width}: {place} in {whole}"
                );
                for other in &all[..index] {
                    let common = place.intersect(*other);
                    assert!(
                        common.width() <= 0.0 || common.height() <= 0.0,
                        "{width}: {place} {other}"
                    );
                }
            }
            for (key, place) in &keys {
                assert!(
                    place.height() >= smallest && place.width() >= 36.0,
                    "{width}: {} {place}",
                    key.name()
                );
            }
            let main = keys[15..].iter().map(|(_, place)| place);
            let is_beside = main.clone().all(|place| place.left() > screen.right());
            let is_below = main.clone().all(|place| place.top() > screen.bottom());
            assert_eq!((is_beside, is_below), (width >= 600.0, width < 600.0));
            if is_beside {
                // In a low window, the function keys are above them.
                let highest = if height < 318.0 { 0 } else { 15 };
                assert_eq!(keys[highest].1.top(), whole.top());
            }
        }
    }

    #[test]
    fn pixels_are_sharp_unless_too_much_stays_empty() {
        for (width, height) in [
            (340.0, 580.0),
            (300.0, 460.0),
            (800.0, 360.0),
            (627.0, 243.0),
        ] {
            for pixels_per_point in [1.0, 1.25, 1.5, 2.0, 2.625, 3.0] {
                let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
                let screen = narrow(whole.shrink(4.0)).screen.size();
                let (size, is_sharp) = picture_size(screen, [160, 100], pixels_per_point);
                assert!(size.x <= screen.x && size.y <= screen.y);
                let scale = size.x * pixels_per_point / 160.0;
                assert!((size.x / size.y - 1.6).abs() < 1e-3);
                if is_sharp {
                    assert!((scale - scale.round()).abs() < 1e-3, "{scale}");
                }
                let best = ((screen - BORDER).x * FLATNESS).min((screen - BORDER).y) / FLATNESS;
                assert!(size.x >= 0.79 * best, "{size} of {best}");
            }
        }
        // On a phone on its side, it is as large as it can be.
        for pixels_per_point in [1.0, 2.0, 2.625, 3.0, 3.5] {
            let whole = Rect::from_min_size(pos2(4.0, 4.0), vec2(619.0, 235.0));
            let (size, _) = picture_size(narrow(whole).screen.size(), [160, 100], pixels_per_point);
            assert!(size.x >= 228.0, "{size} at {pixels_per_point}");
        }
        let (size, is_sharp) = picture_size(vec2(332.0, 208.0), [160, 100], 1.0);
        assert_eq!((size, is_sharp), (vec2(320.0, 200.0), true));
        assert!(!picture_size(vec2(292.0, 183.0), [160, 100], 1.0).1);
    }
}
