//! The HP calculator: its LCD screen, annunciators and Fluent-styled keys.

use super::keypad::{Button, Kind, Label, cell, dpad};
use super::theme::Colors;
use crate::hp::keys::{self, Face, HpKey, ModelLayout, Role};
use crate::hp::{Hp, HpModel, Shift};
use eframe::egui::{
    self, Align2, Color32, ColorImage, EventFilter, PointerButton, Rect, Sense, TextureHandle,
    TextureOptions, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use saturnus_core::io::Key;

/// The pixels of the calculator's screen that are dark, and what is behind them.
const DARK: Color32 = Color32::from_rgb(0x1A, 0x21, 0x18);
const LIGHT: Color32 = Color32::from_rgb(0xC3, 0xCF, 0xAE);
const OFF_INK: Color32 = Color32::from_rgba_unmultiplied_const(0x1A, 0x21, 0x18, 0x18);

/// The height of the title.
pub const HEADER: f32 = 40.0;
/// A wide window lower than this puts the menus in a strip left of the screen.
const LOW_WINDOW: f32 = 310.0;
/// Width of that menu strip.
const STRIP: f32 = 38.0;
/// Space above and below the screen.
const GAP: f32 = 4.0;
/// Padding between the screen bezel and the LCD pixel area.
const BORDER: Vec2 = vec2(12.0, 8.0);
/// Height of the hardware annunciator strip inside the bezel.
const ANNUNCIATOR_HEIGHT: f32 = 14.0;
/// Height / width of the 131×64 LCD pixel grid.
const FLATNESS: f32 = 64.0 / 131.0;
/// Keys lower than this use smaller labels.
const LOW: f32 = 27.0;
/// Fraction of width that may stay empty to keep sharp integer pixel scaling.
const EMPTY: f32 = 0.2;

/// Where every element of the HP calculator is drawn.
pub struct Places {
    /// The title and menus.
    pub header: Rect,
    /// The LCD bezel (annunciators + pixel screen).
    pub screen: Rect,
    /// All keys of the model.
    pub keys: Vec<(&'static HpKey, Rect)>,
}

/// Computes the layout of the screen and keys for `model` inside `rect`.
pub fn places(rect: Rect, model: HpModel) -> Places {
    let is_beside = rect.width() >= super::WIDE && rect.width() > rect.height();
    let (left, main) = if is_beside {
        let widest = 0.55 * (rect.height() - HEADER - ANNUNCIATOR_HEIGHT) / FLATNESS;
        let width = (0.43 * rect.width()).min(widest).max(336.0).round();
        let (left, right) = rect.split_left_right_at_x(rect.left() + width);
        (left, Some(right.with_min_x(right.left() + 8.0)))
    } else {
        (rect, None)
    };
    let is_low = is_beside && rect.height() < LOW_WINDOW;
    let (header, screen, below) = if is_low {
        // Screen gets full height above the softkeys (and upper block when not too cramped).
        let (above, soft_band) = left.split_top_bottom_at_y(left.bottom() - 32.0);
        let (header, screen) = above.split_left_right_at_x(left.left() + STRIP);
        (header, screen, soft_band.with_min_y(soft_band.top() + 2.0))
    } else {
        let (header, rest) = left.split_top_bottom_at_y(left.top() + HEADER);
        let ideal = (left.width() - BORDER.x) * FLATNESS + BORDER.y + ANNUNCIATOR_HEIGHT;
        let most = if is_beside {
            // Leave room below the screen for softkeys + 2 upper rows.
            rest.height() - GAP - 3.0 * (LOW + 2.0)
        } else {
            0.34 * rest.height()
        };
        let height = ideal.min(most).max(80.0).round();
        let (screen, below) = rest.split_top_bottom_at_y(rest.top() + height);
        (header, screen, below.with_min_y(below.top() + GAP))
    };

    let mut all = Vec::with_capacity(51);
    match keys::layout(model) {
        ModelLayout::Hp48(layout) => {
            if is_low {
                let Some(right) = main else {
                    return Places {
                        header,
                        screen,
                        keys: all,
                    };
                };
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(below, 6, 1, col, 0)));
                }
                // Put the 8 body rows on the right side.
                for (row, keys) in layout.upper.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        if let Some(key) = key {
                            all.push((key, cell(right, 6, 8, col, row)));
                        }
                    }
                }
                for (col, key) in layout.functions.iter().enumerate() {
                    all.push((key, cell(right, 6, 8, col, 2)));
                }
                place_enter_row(&mut all, &layout.enter_row, right, 8, 3);
                place_hp48_lower(&mut all, &layout.lower, right, 8, 4);
            } else if let Some(right) = main {
                // Sleek softkeys directly under the screen, plus 2 roomy upper rows.
                let soft_h = (below.height() * 0.24).clamp(22.0, 34.0).round();
                let (soft_area, upper) = below.split_top_bottom_at_y(below.top() + soft_h);
                let upper = upper.with_min_y(upper.top() + 3.0);
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(soft_area, 6, 1, col, 0)));
                }
                for (row, keys) in layout.upper.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        if let Some(key) = key {
                            all.push((key, cell(upper, 6, 2, col, row)));
                        }
                    }
                }
                // Functions + ENTER row + 4 numpad rows over full height on the right.
                for (col, key) in layout.functions.iter().enumerate() {
                    all.push((key, cell(right, 6, 6, col, 0)));
                }
                place_enter_row(&mut all, &layout.enter_row, right, 6, 1);
                place_hp48_lower(&mut all, &layout.lower, right, 6, 2);
            } else {
                // Portrait: softkeys (slim) + 8 rows matching the real HP 48 rhythm.
                let soft_h = (below.height() * 0.085).clamp(22.0, 34.0).round();
                let (soft_area, body) = below.split_top_bottom_at_y(below.top() + soft_h);
                let body = body.with_min_y(body.top() + 3.0);
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(soft_area, 6, 1, col, 0)));
                }
                for (row, keys) in layout.upper.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        if let Some(key) = key {
                            all.push((key, cell(body, 6, 8, col, row)));
                        }
                    }
                }
                for (col, key) in layout.functions.iter().enumerate() {
                    all.push((key, cell(body, 6, 8, col, 2)));
                }
                place_enter_row(&mut all, &layout.enter_row, body, 8, 3);
                place_hp48_lower(&mut all, &layout.lower, body, 8, 4);
            }
        }
        ModelLayout::Hp49(layout) => {
            if is_low {
                let Some(right) = main else {
                    return Places {
                        header,
                        screen,
                        keys: all,
                    };
                };
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(below, 6, 1, col, 0)));
                }
                let (top, lower) = right.split_top_bottom_at_y(right.top() + right.height() * 0.24);
                place_hp49_upper(&mut all, &layout.apps, &layout.arrows, top);
                let lower = lower.with_min_y(lower.top() + 2.0);
                for (row, keys) in layout.lower.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        all.push((key, cell(lower, 5, 7, col, row)));
                    }
                }
            } else if let Some(right) = main {
                // Softkeys + APPS 3×2 + D-pad on the left under the screen.
                let soft_h = (below.height() * 0.24).clamp(22.0, 34.0).round();
                let (soft_area, upper) = below.split_top_bottom_at_y(below.top() + soft_h);
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(soft_area, 6, 1, col, 0)));
                }
                place_hp49_upper(
                    &mut all,
                    &layout.apps,
                    &layout.arrows,
                    upper.with_min_y(upper.top() + 3.0),
                );
                // Lower 7×5 grid on the right.
                for (row, keys) in layout.lower.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        all.push((key, cell(right, 5, 7, col, row)));
                    }
                }
            } else {
                // Portrait: softkeys (slim) + upper (2 rows) + lower (7 rows).
                let soft_h = (below.height() * 0.08).clamp(22.0, 32.0).round();
                let (soft_area, body) = below.split_top_bottom_at_y(below.top() + soft_h);
                let body = body.with_min_y(body.top() + 3.0);
                let upper_h = (body.height() * 0.23).round();
                let (upper, lower) = body.split_top_bottom_at_y(body.top() + upper_h);
                let lower = lower.with_min_y(lower.top() + 3.0);
                for (col, key) in layout.soft.iter().enumerate() {
                    all.push((key, cell(soft_area, 6, 1, col, 0)));
                }
                place_hp49_upper(&mut all, &layout.apps, &layout.arrows, upper);
                for (row, keys) in layout.lower.iter().enumerate() {
                    for (col, key) in keys.iter().enumerate() {
                        all.push((key, cell(lower, 5, 7, col, row)));
                    }
                }
            }
        }
    }
    Places {
        header,
        screen,
        keys: all,
    }
}

/// Places the HP 48 ENTER row (double-wide ENTER + 4 single keys) in row `row` of `rows`.
fn place_enter_row(
    all: &mut Vec<(&'static HpKey, Rect)>,
    keys: &'static [HpKey; 5],
    area: Rect,
    rows: usize,
    row: usize,
) {
    let enter = cell(area, 6, rows, 0, row).union(cell(area, 6, rows, 1, row));
    all.push((&keys[0], enter));
    for (col, key) in keys[1..].iter().enumerate() {
        all.push((key, cell(area, 6, rows, 2 + col, row)));
    }
}

/// Places the 4 HP 48 numpad rows: a slightly narrower modifier column + 4 wider digit/op columns.
fn place_hp48_lower(
    all: &mut Vec<(&'static HpKey, Rect)>,
    lower: &'static [[HpKey; 5]; 4],
    area: Rect,
    rows: usize,
    first_row: usize,
) {
    let gap = 2.0;
    let mod_w = (area.width() * 0.165).round();
    let rest_left = area.left() + mod_w + gap;
    for (offset, keys) in lower.iter().enumerate() {
        let row = first_row + offset;
        let sample = cell(area, 1, rows, 0, row);
        let mod_rect = Rect::from_min_max(
            pos2(area.left(), sample.top()),
            pos2(area.left() + mod_w, sample.bottom()),
        );
        all.push((&keys[0], mod_rect));
        let rest_rect = Rect::from_min_max(
            pos2(rest_left, sample.top()),
            pos2(area.right(), sample.bottom()),
        );
        for (col, key) in keys[1..].iter().enumerate() {
            all.push((key, cell(rest_rect, 4, 1, col, 0)));
        }
    }
}

/// Places the HP 49G / 39G / 40G upper 3×2 apps block on the left and cross D-pad on the right.
fn place_hp49_upper(
    all: &mut Vec<(&'static HpKey, Rect)>,
    apps: &'static [[HpKey; 3]; 2],
    arrows: &'static [HpKey; 4],
    area: Rect,
) {
    let (left, right) = area.split_left_right_at_x(area.left() + (area.width() * 0.60).round());
    let right = right.with_min_x(right.left() + 2.0);
    for (row, keys) in apps.iter().enumerate() {
        for (col, key) in keys.iter().enumerate() {
            all.push((key, cell(left, 3, 2, col, row)));
        }
    }
    all.extend(arrows.iter().zip(dpad(right)));
}

/// The picture of the screen, as it was given to egui last.
#[derive(Default)]
pub struct Picture {
    texture: Option<TextureHandle>,
    pixels: Vec<bool>,
    is_sharp: bool,
    lcd: bool,
    on: Color32,
    off: Color32,
}

fn picture_size(room: Vec2, pixels: [usize; 2], pixels_per_point: f32) -> (Vec2, bool) {
    let pixels = vec2(pixels[0] as f32, pixels[1] as f32);
    let room = room.max(Vec2::ZERO);
    let scale = (room.x / pixels.x).min(room.y / pixels.y) * pixels_per_point;
    let whole = (scale + 0.001).floor();
    let is_sharp = whole >= (1.0 - EMPTY) * scale - 0.001;
    let scale = if is_sharp { whole } else { scale };
    (pixels * scale / pixels_per_point, is_sharp)
}

/// Draws the HP calculator's LCD screen and its 6 hardware annunciators.
pub fn screen(ui: &mut Ui, rect: Rect, hp: &Hp, picture: &mut Picture, lcd: bool, colors: &Colors) {
    let fb = hp.screen();
    let width = fb.pixels.width();
    let height = fb.pixels.height();
    let flat: Vec<bool> = fb.pixels.pixels.iter().flatten().copied().collect();
    let pixels_per_point = ui.ctx().pixels_per_point();
    let lcd_room = rect.size() - BORDER - vec2(0.0, ANNUNCIATOR_HEIGHT);
    let (points, is_sharp) = picture_size(lcd_room, [width, height], pixels_per_point);
    let (off, on) = if lcd {
        (LIGHT, DARK)
    } else {
        (colors.background, colors.text)
    };
    if picture.texture.is_none()
        || picture.is_sharp != is_sharp
        || picture.pixels != flat
        || picture.lcd != lcd
        || picture.off != off
        || picture.on != on
    {
        let colors: Vec<Color32> = flat
            .iter()
            .map(|&is_on| if is_on { on } else { off })
            .collect();
        let image = ColorImage::new([width, height], colors);
        let options = if is_sharp {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        match &mut picture.texture {
            Some(texture) => texture.set(image, options),
            None => {
                let texture = ui.ctx().load_texture("hp-screen", image, options);
                picture.texture = Some(texture);
            }
        }
        picture.is_sharp = is_sharp;
        picture.lcd = lcd;
        picture.off = off;
        picture.on = on;
        picture.pixels = flat;
    }
    let response = ui.interact(rect, ui.scope_id().with("hp-screen"), Sense::hover());
    response
        .widget_info(|| WidgetInfo::labeled(egui::Role::Image, true, "Screen of the calculator"));
    blank(ui, rect, lcd, colors);

    let inner = rect.shrink2(BORDER / 2.0);
    let (ann_row, pixel_area) = inner.split_top_bottom_at_y(inner.top() + ANNUNCIATOR_HEIGHT);
    // Align annunciators to the rendered LCD width.
    let ann_width = points.x.max(120.0).min(ann_row.width());
    let ann_rect = Rect::from_center_size(ann_row.center(), vec2(ann_width, ANNUNCIATOR_HEIGHT));
    if lcd {
        draw_annunciators(ui, ann_rect, hp.model(), fb.annunciators);
    } else {
        let font = super::fonts::semibold(9.5);
        let items: &[(&str, bool)] = if hp.model().is_single_shift() {
            &[
                ("⇧", fb.annunciators.left_shift),
                ("α", fb.annunciators.alpha),
                ("!", fb.annunciators.alert),
                ("BUSY", fb.annunciators.busy),
                ("⇆", fb.annunciators.transmitting),
            ]
        } else {
            &[
                ("L⇧", fb.annunciators.left_shift),
                ("R⇧", fb.annunciators.right_shift),
                ("α", fb.annunciators.alpha),
                ("!", fb.annunciators.alert),
                ("BUSY", fb.annunciators.busy),
                ("⇆", fb.annunciators.transmitting),
            ]
        };
        let width = ann_rect.width() / items.len() as f32;
        for (index, &(glyph, is_on)) in items.iter().enumerate() {
            let x = ann_rect.left() + (index as f32 + 0.5) * width;
            ui.painter().text(
                pos2(x, ann_rect.center().y),
                Align2::CENTER_CENTER,
                glyph,
                font.clone(),
                if is_on { colors.text } else { colors.dim },
            );
        }
    }

    if let Some(texture) = &picture.texture {
        let corner = pixel_area.center() - points / 2.0;
        let corner = (corner.to_vec2() * pixels_per_point).round() / pixels_per_point;
        let place = Rect::from_min_size(corner.to_pos2(), points);
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter()
            .image(texture.id(), place, whole, Color32::WHITE);
    }
}

/// Draws the classic LCD annunciators above the pixel area.
fn draw_annunciators(ui: &Ui, rect: Rect, model: HpModel, ann: saturnus_core::Annunciators) {
    let items: &[(&str, bool)] = if model.is_single_shift() {
        &[
            ("⇧", ann.left_shift),
            ("α", ann.alpha),
            ("!", ann.alert),
            ("BUSY", ann.busy),
            ("⇆", ann.transmitting),
        ]
    } else {
        &[
            ("L⇧", ann.left_shift),
            ("R⇧", ann.right_shift),
            ("α", ann.alpha),
            ("!", ann.alert),
            ("BUSY", ann.busy),
            ("⇆", ann.transmitting),
        ]
    };
    let font = super::fonts::semibold(9.5);
    let width = rect.width() / items.len() as f32;
    for (index, &(glyph, is_on)) in items.iter().enumerate() {
        let x = rect.left() + (index as f32 + 0.5) * width;
        let color = if is_on { DARK } else { OFF_INK };
        ui.painter().text(
            pos2(x, rect.center().y),
            Align2::CENTER_CENTER,
            glyph,
            font.clone(),
            color,
        );
    }
}

/// Draws a blank LCD bezel.
pub fn blank(ui: &Ui, rect: Rect, lcd: bool, colors: &Colors) {
    ui.painter()
        .rect_filled(rect, 6.0, if lcd { LIGHT } else { colors.background });
}

/// Shift colors tailored to each model while keeping strong Fluent contrast.
fn role_color(model: HpModel, role: Role, colors: &Colors) -> Color32 {
    match (model, role) {
        (HpModel::Hp48sx, Role::Left) => colors.second,
        (HpModel::Hp48sx, Role::Right) => colors.curves[0],
        (HpModel::Hp49g, Role::Left) => colors.letter,
        (HpModel::Hp49g, Role::Right) => colors.mistake,
        (HpModel::Hp38g, Role::Left) => colors.diamond,
        (HpModel::Hp39g | HpModel::Hp40g, Role::Left) => colors.second,
        (_, Role::Left) => colors.letter,
        (_, Role::Right) => colors.diamond,
        (HpModel::Hp38g | HpModel::Hp39g | HpModel::Hp40g, Role::Alpha) => colors.letter,
        (_, Role::Alpha) => colors.dim,
    }
}

/// The modifier that a key gives, with its color.
fn modifier(model: HpModel, key: &HpKey, colors: &Colors) -> Option<(Color32, Shift)> {
    match key.key {
        Key::LeftShift | Key::Shift => Some((role_color(model, Role::Left, colors), Shift::Left)),
        Key::RightShift => Some((role_color(model, Role::Right, colors), Shift::Right)),
        Key::Alpha => {
            let color = if model.is_single_shift() {
                colors.letter
            } else {
                colors.text
            };
            Some((color, Shift::Alpha))
        }
        _ => None,
    }
}

/// Draws all keys for `hp`. Returns the key pressed via keyboard focus / screen reader, if any.
pub fn keys(
    ui: &mut Ui,
    places: &Places,
    hp: &Hp,
    down: &std::collections::HashSet<Key>,
    colors: &Colors,
) -> Option<Key> {
    let model = hp.model();
    let active = hp.active();
    let mut pressed = None;
    for &(key, place) in &places.keys {
        let shown = key.shown(active);
        let mut letters = [[0; 4]; 3];
        let [large, left, right] = &mut letters;
        let color = |role: Option<Role>| match role {
            Some(role) => role_color(model, role, colors),
            None => colors.dim,
        };
        let is_digit = matches!(
            key.key,
            Key::Zero
                | Key::One
                | Key::Two
                | Key::Three
                | Key::Four
                | Key::Five
                | Key::Six
                | Key::Seven
                | Key::Eight
                | Key::Nine
                | Key::Point
                | Key::Space
        );
        let kind = match key.key {
            Key::Enter => Kind::Accent,
            _ if is_digit => Kind::Digit,
            _ => Kind::Other,
        };
        let modifier = modifier(model, key, colors);
        let (face, role) = shown.large;
        let label = label(face, large);
        let is_arrow = matches!(key.key, Key::Left | Key::Right | Key::Up | Key::Down);
        let is_soft = matches!(key.key, Key::A | Key::B | Key::C | Key::D | Key::E | Key::F);
        let mut button = Button::new(label, &shown.name)
            .id(key.name())
            .kind(kind)
            .strong(is_digit || matches!(key.key, Key::Alpha | Key::Shift))
            .down(down.contains(&key.key));
        button = if is_arrow && shown.left.is_none() && shown.right.is_none() {
            button.size(14.0)
        } else if is_soft && shown.left.is_none() && shown.right.is_none() {
            button.size(11.0)
        } else if shown.left.is_none() && shown.right.is_none() {
            button.size(large_size(label, place.height()))
        } else {
            let corner = |corner: Option<(Face, Option<Role>)>, letter| {
                corner.map(|(face, role)| (self::label(face, letter), color(role)))
            };
            let size = large_size(label, place.height());
            let (left, right) = (corner(shown.left, left), corner(shown.right, right));
            let small = if place.height() < LOW {
                7.5
            } else if place.height() >= 44.0 {
                9.0
            } else {
                8.5
            };
            button.size(size).corners(left, right, small)
        };
        if let Some((tint, gives)) = modifier {
            button = button.tint(tint, active == Some(gives));
        }
        if role.is_some() {
            button = button.colored(color(role));
        }
        let response = button.show(ui, place, colors);
        if response.has_focus() {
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
            pressed = Some(key.key);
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

fn large_size(label: Label<'_>, height: f32) -> f32 {
    let size = if height < LOW {
        11.0
    } else {
        (0.40 * height).clamp(12.0, 18.0)
    };
    let part = match label {
        Label::Text("L⇧" | "R⇧") => 0.92,
        Label::Text(text) => match text.chars().count() {
            0..=3 => 1.0,
            4..=6 => 0.78,
            _ => 0.68,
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
    fn everything_has_its_place_for_all_models() {
        for model in HpModel::ALL {
            for (width, height) in [
                (340.0, 580.0),
                (300.0, 460.0),
                (412.0, 915.0),
                (720.0, 580.0),
                (800.0, 360.0),
                (627.0, 243.0),
                (1920.0, 1080.0),
            ] {
                let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height)).shrink(4.0);
                let Places {
                    header,
                    screen,
                    keys,
                } = places(whole, model);
                let expected = match model {
                    HpModel::Hp48gx | HpModel::Hp48sx => 49,
                    HpModel::Hp38g => 47,
                    HpModel::Hp49g | HpModel::Hp39g | HpModel::Hp40g => 51,
                };
                assert_eq!(keys.len(), expected, "{model} {width}x{height}");
                let mut all = vec![header, screen];
                all.extend(keys.iter().map(|&(_, place)| place));
                for (index, place) in all.iter().enumerate() {
                    assert!(
                        whole.expand(1.0).contains_rect(*place),
                        "{model} {width}x{height}: {place} not in {whole}"
                    );
                    for other in &all[..index] {
                        let common = place.intersect(*other);
                        assert!(
                            common.width() <= 0.0 || common.height() <= 0.0,
                            "{model} {width}x{height}: overlap {place} and {other}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn hp49_arrows_are_a_fluent_dpad() {
        for model in [HpModel::Hp49g, HpModel::Hp39g, HpModel::Hp40g] {
            let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(340.0, 620.0)).shrink(4.0);
            let places = places(whole, model);
            let place = |name| {
                places
                    .keys
                    .iter()
                    .find(|(key, _)| key.name() == name)
                    .unwrap()
                    .1
            };
            let left = place("Left");
            let up = place("Up");
            let down = place("Down");
            let right = place("Right");

            assert!(
                left.height() > up.height(),
                "{model}: side keys are full-height"
            );
            assert_eq!(left.top(), up.top());
            assert_eq!(left.bottom(), down.bottom());
            assert_eq!(right.top(), up.top());
            assert_eq!(right.bottom(), down.bottom());
            assert!(left.right() < up.left());
            assert!(up.right() < right.left());
            assert!(up.bottom() < down.top());
            assert_eq!(up.width(), down.width());
            let last_app = if model == HpModel::Hp49g {
                "TOOL"
            } else {
                "NUM"
            };
            let apps_right = place(last_app).right();
            assert!(apps_right <= left.left(), "{apps_right} and {left}");
            assert!(
                (left.left() - apps_right - 2.0).abs() < 1.0,
                "{} and {apps_right}",
                left.left()
            );
        }
    }
}
