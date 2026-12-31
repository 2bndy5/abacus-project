//! Where the keys of the TI-92 Plus and the Voyage 200 are.

use super::keypad::{Button, Label, cell, dpad};
use super::theme::Colors;
use super::ti::{BORDER, GAP, HEADER, LOW, LOW_WINDOW, Places, STRIP};
use crate::session::TiPage;
use crate::ti::keys::{self, TiKey};
use eframe::egui::{Rect, Ui, vec2};
use ti_emu_m68k::{CalculatorModel, KeyMask};

/// A window beside whose screen the keys are, and that is at least this high, shows all of them.
const ALL_KEYS: f32 = 420.0;

const FUNCTIONS: [KeyMask; 8] = [
    KeyMask::F1,
    KeyMask::F2,
    KeyMask::F3,
    KeyMask::F4,
    KeyMask::F5,
    KeyMask::F6,
    KeyMask::F7,
    KeyMask::F8,
];
const MODIFIERS: [[KeyMask; 3]; 2] = [
    [KeyMask::SECOND, KeyMask::SHIFT, KeyMask::ESC],
    [KeyMask::DIAMOND, KeyMask::HAND, KeyMask::APPS],
];
/// In the order of a D-pad.
const ARROWS: [KeyMask; 4] = [KeyMask::LEFT, KeyMask::UP, KeyMask::DOWN, KeyMask::RIGHT];
/// Beside the switch.
const EDITING: [KeyMask; 3] = [KeyMask::MODE, KeyMask::BACKSPACE, KeyMask::CLEAR];

const SINE: [KeyMask; 5] = [
    KeyMask::SIN,
    KeyMask::COS,
    KeyMask::TAN,
    KeyMask::LN,
    KeyMask::POWER,
];
const BRACKETS: [KeyMask; 5] = [
    KeyMask::EQUALS,
    KeyMask::LPAREN,
    KeyMask::RPAREN,
    KeyMask::COMMA,
    KeyMask::DIV,
];
const ONE: [KeyMask; 5] = [
    KeyMask::STO,
    KeyMask::D1,
    KeyMask::D2,
    KeyMask::D3,
    KeyMask::ADD,
];
const ZERO: [KeyMask; 5] = [
    KeyMask::ON,
    KeyMask::D0,
    KeyMask::DOT,
    KeyMask::NEGATE,
    KeyMask::ENTER,
];
/// The digits, with what is left of the two rows that have room for another key.
const fn digits(seven: KeyMask, four: KeyMask) -> [[KeyMask; 5]; 6] {
    [
        SINE,
        BRACKETS,
        [seven, KeyMask::D7, KeyMask::D8, KeyMask::D9, KeyMask::MUL],
        [four, KeyMask::D4, KeyMask::D5, KeyMask::D6, KeyMask::SUB],
        ONE,
        ZERO,
    ]
}

const TOP_LETTERS: [KeyMask; 10] = [
    KeyMask::Q,
    KeyMask::W,
    KeyMask::E,
    KeyMask::R,
    KeyMask::T,
    KeyMask::Y,
    KeyMask::U,
    KeyMask::I,
    KeyMask::O,
    KeyMask::P,
];

/// The page with the letters.
const LETTERS: [&[KeyMask]; 6] = [
    &[
        KeyMask::D1,
        KeyMask::D2,
        KeyMask::D3,
        KeyMask::D4,
        KeyMask::D5,
        KeyMask::D6,
        KeyMask::D7,
        KeyMask::D8,
        KeyMask::D9,
        KeyMask::D0,
    ],
    &TOP_LETTERS,
    &[
        KeyMask::A,
        KeyMask::S,
        KeyMask::D,
        KeyMask::F,
        KeyMask::G,
        KeyMask::H,
        KeyMask::J,
        KeyMask::K,
        KeyMask::L,
        KeyMask::COMMA,
    ],
    &[
        KeyMask::Z,
        KeyMask::X,
        KeyMask::C,
        KeyMask::V,
        KeyMask::B,
        KeyMask::N,
        KeyMask::M,
        KeyMask::LPAREN,
        KeyMask::RPAREN,
        KeyMask::EQUALS,
    ],
    &[
        KeyMask::ADD,
        KeyMask::SUB,
        KeyMask::MUL,
        KeyMask::DIV,
        KeyMask::POWER,
        KeyMask::NEGATE,
    ],
    &[
        KeyMask::ON,
        KeyMask::THETA,
        KeyMask::STO,
        KeyMask::SPACE,
        KeyMask::DOT,
        KeyMask::ENTER,
    ],
];

/// The letters where all keys are there. The last row ends with a space key of two columns.
const ALL_LETTERS: [&[KeyMask]; 3] = [
    &TOP_LETTERS,
    &[
        KeyMask::A,
        KeyMask::S,
        KeyMask::D,
        KeyMask::F,
        KeyMask::G,
        KeyMask::H,
        KeyMask::J,
        KeyMask::K,
        KeyMask::L,
        KeyMask::THETA,
    ],
    &[
        KeyMask::Z,
        KeyMask::X,
        KeyMask::C,
        KeyMask::V,
        KeyMask::B,
        KeyMask::N,
        KeyMask::M,
        KeyMask::BACKSPACE,
    ],
];

/// The keys that have their place.
struct Placed {
    model: CalculatorModel,
    keys: Vec<(&'static TiKey, Rect)>,
}

impl Placed {
    fn add(&mut self, mask: KeyMask, place: Rect) {
        let key = keys::find(self.model, mask);
        self.keys.extend(key.map(|key| (key, place)));
    }

    /// Puts keys side by side into one of the rows of an area.
    fn row(&mut self, area: Rect, rows: usize, row: usize, keys: &[KeyMask]) {
        for (column, &key) in keys.iter().enumerate() {
            self.add(key, cell(area, keys.len(), rows, column, row));
        }
    }

    /// Fills two rows with the modifiers and the arrows, as on the TI-89.
    fn modifiers(&mut self, area: Rect) {
        let part = |first, last| cell(area, 5, 1, first, 0).union(cell(area, 5, 1, last, 0));
        let keys = part(0, 2);
        for (row, masks) in MODIFIERS.iter().enumerate() {
            self.row(keys, 2, row, masks);
        }
        for (key, place) in ARROWS.into_iter().zip(dpad(part(3, 4))) {
            self.add(key, place);
        }
    }

    /// Fills seven rows, the first of them with the switch. Returns its place.
    fn page(&mut self, area: Rect, page: TiPage) -> Rect {
        let first = |column| cell(area, 5, 7, column, 0);
        for (column, key) in EDITING.into_iter().enumerate() {
            self.add(key, first(2 + column));
        }
        match page {
            TiPage::Numbers => {
                let rows = digits(KeyMask::X, KeyMask::THETA);
                for (row, keys) in rows.iter().enumerate() {
                    self.row(area, 7, 1 + row, keys);
                }
            }
            TiPage::Letters => {
                for (row, keys) in LETTERS.iter().enumerate() {
                    self.row(area, 7, 1 + row, keys);
                }
            }
        }
        first(0).union(first(1))
    }
}

/// The rows from `first` on, `count` of them.
fn rows(area: Rect, all: usize, first: usize, count: usize) -> Rect {
    cell(area, 1, all, 0, first).union(cell(area, 1, all, 0, first + count - 1))
}

/// Divides the window for a wide model. Upright, and on a phone on its side, the lower keys are one
/// of two pages. A window with enough room has all of them.
pub fn places(rect: Rect, page: TiPage, model: CalculatorModel) -> Places {
    let geometry = model.display_geometry();
    let flatness = geometry.height as f32 / geometry.width as f32;
    let is_beside = rect.width() >= super::WIDE && rect.width() > rect.height();
    let has_all = is_beside && rect.height() >= ALL_KEYS;
    let (left, right) = if is_beside {
        let part = if has_all { 0.5 } else { 0.45 };
        let width = (part * rect.width()).round();
        let (left, right) = rect.split_left_right_at_x(rect.left() + width);
        (left, right.with_min_x(right.left() + 8.0))
    } else {
        (rect, rect)
    };
    let mut all = Placed {
        model,
        keys: Vec::with_capacity(77),
    };

    if is_beside && rect.height() < LOW_WINDOW {
        // The rows are as high as those beside them.
        let above = rows(left, 8, 0, 6);
        let (header, screen) = above.split_left_right_at_x(left.left() + STRIP);
        all.row(right, 8, 0, &FUNCTIONS);
        all.modifiers(rows(left, 8, 6, 2));
        let switch = all.page(rows(right, 8, 1, 7), page);
        return Places {
            header,
            screen,
            keys: all.keys,
            switch: Some(switch),
        };
    }

    let (header, below) = left.split_top_bottom_at_y(left.top() + HEADER);
    let height = (left.width() - BORDER.x) * flatness + BORDER.y;
    let most = if is_beside {
        // The rows below get their height first.
        let count = if has_all { 6.0 } else { 2.0 };
        below.height() - GAP - count * (LOW + 2.0)
    } else {
        0.42 * below.height()
    };
    let height = height.min(most).round();
    let (screen, below) = below.split_top_bottom_at_y(below.top() + height);
    let below = below.with_min_y(below.top() + GAP);

    let switch = if has_all {
        all.row(below, 6, 0, &FUNCTIONS);
        all.modifiers(rows(below, 6, 1, 2));
        for (row, keys) in ALL_LETTERS.iter().enumerate() {
            for (column, &key) in keys.iter().enumerate() {
                all.add(key, cell(below, 10, 6, column, 3 + row));
            }
        }
        let space = cell(below, 10, 6, 8, 5).union(cell(below, 10, 6, 9, 5));
        all.add(KeyMask::SPACE, space);
        let digits = digits(KeyMask::MODE, KeyMask::CLEAR);
        for (row, keys) in digits.iter().enumerate() {
            all.row(right, 6, row, keys);
        }
        None
    } else if is_beside {
        all.row(right, 8, 0, &FUNCTIONS);
        all.modifiers(below);
        Some(all.page(rows(right, 8, 1, 7), page))
    } else {
        all.row(below, 10, 0, &FUNCTIONS);
        all.modifiers(rows(below, 10, 1, 2));
        Some(all.page(rows(below, 10, 3, 7), page))
    };
    Places {
        header,
        screen,
        keys: all.keys,
        switch,
    }
}

/// Draws the switch between the pages. Returns the page that was pressed.
pub fn switch(ui: &mut Ui, rect: Rect, page: TiPage, colors: &Colors) -> Option<TiPage> {
    let halves = [
        ("123", "Numbers", TiPage::Numbers),
        ("abc", "Letters", TiPage::Letters),
    ];
    let mut pressed = None;
    for (column, (label, name, other)) in halves.into_iter().enumerate() {
        let place = cell(rect, 2, 1, column, 0);
        let is_chosen = page == other;
        let button = Button::new(Label::Text(label), name).marked(is_chosen);
        if button.size(13.0).show(ui, place, colors).clicked() {
            pressed = Some(other);
        }
        if is_chosen {
            let mark = place.center_bottom() - vec2(0.0, 2.0);
            let mark = Rect::from_center_size(mark, vec2(16.0, 3.0));
            ui.painter().rect_filled(mark, 1.5, colors.accent[0]);
        }
    }
    pressed
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::ui::ti;
    use eframe::egui::pos2;
    use std::collections::HashMap;

    const BOTH: [TiPage; 2] = [TiPage::Numbers, TiPage::Letters];

    fn window(width: f32, height: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height)).shrink(4.0)
    }

    fn by_mask(places: &Places) -> HashMap<KeyMask, Rect> {
        let keys = places.keys.iter();
        let all: HashMap<_, _> = keys.map(|&(key, place)| (key.mask, place)).collect();
        assert_eq!(all.len(), places.keys.len(), "a key is there twice");
        all
    }

    #[test]
    fn everything_has_its_place() {
        for (width, height, least) in [
            (340.0, 580.0, vec2(31.0, 30.0)),
            (300.0, 460.0, vec2(27.0, 20.0)),
            (590.0, 600.0, vec2(55.0, 29.0)),
            (412.0, 915.0, vec2(38.0, 40.0)),
            (720.0, 580.0, vec2(33.0, 30.0)),
            (800.0, 360.0, vec2(38.0, 30.0)),
            (608.0, 428.0, vec2(27.0, 27.0)),
            // Phones on their side, with the bars of a browser.
            (627.0, 243.0, vec2(27.0, 27.0)),
            (667.0, 200.0, vec2(27.0, 21.0)),
            (740.0, 317.0, vec2(36.0, 36.0)),
            (740.0, 318.0, vec2(36.0, 27.0)),
            (1920.0, 1080.0, vec2(80.0, 80.0)),
            (2400.0, 430.0, vec2(80.0, 27.0)),
        ] {
            let whole = window(width, height);
            for model in [CalculatorModel::Ti92Plus, CalculatorModel::TiV200] {
                for page in BOTH {
                    let places = ti::places(whole, model, page);
                    let mut all = vec![places.header, places.screen];
                    all.extend(places.switch);
                    all.extend(places.keys.iter().map(|&(_, place)| place));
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
                    for (key, place) in &places.keys {
                        assert!(
                            place.height() >= least.y && place.width() >= least.x,
                            "{width}: {} {:?}",
                            key.name(),
                            place.size()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_large_window_has_all_keys() {
        for (width, height) in [(720.0, 580.0), (1920.0, 1080.0), (608.0, 428.0)] {
            let [numbers, letters] =
                BOTH.map(|page| places(window(width, height), page, CalculatorModel::TiV200));
            assert_eq!(by_mask(&numbers).len(), 77);
            assert_eq!(by_mask(&numbers), by_mask(&letters));
            assert!(numbers.switch.is_none() && letters.switch.is_none());
        }
    }

    #[test]
    fn other_windows_have_two_pages() {
        for (width, height) in [
            (340.0, 580.0),
            (300.0, 460.0),
            (590.0, 600.0),
            (800.0, 360.0),
            (627.0, 243.0),
        ] {
            let pages =
                BOTH.map(|page| places(window(width, height), page, CalculatorModel::Ti92Plus));
            assert!(pages[0].switch.is_some());
            assert_eq!(pages[0].switch, pages[1].switch);
            assert_eq!(pages[0].screen, pages[1].screen);
            let [numbers, letters] = pages.map(|places| by_mask(&places));
            assert_eq!((numbers.len(), letters.len()), (51, 73));
            for key in keys::all(CalculatorModel::Ti92Plus) {
                let mask = key.mask;
                assert!(numbers.contains_key(&mask) || letters.contains_key(&mask));
            }
            let fixed = FUNCTIONS.into_iter().chain(MODIFIERS.into_iter().flatten());
            for mask in fixed.chain(ARROWS).chain(EDITING) {
                assert_eq!(numbers[&mask], letters[&mask], "{mask:?}");
            }
        }
    }

    #[test]
    fn digits_are_where_the_ti_89_has_them() {
        let whole = window(340.0, 580.0);
        let digits = [
            KeyMask::D0,
            KeyMask::D1,
            KeyMask::D5,
            KeyMask::D9,
            KeyMask::ENTER,
        ];
        let [narrow, wide] = [CalculatorModel::Ti89, CalculatorModel::Ti92Plus].map(|model| {
            let places = ti::places(whole, model, TiPage::Numbers);
            let place = |(_, place): &(_, Rect)| *place;
            let all = places.keys.iter().map(place).reduce(Rect::union).unwrap();
            digits.map(|mask| {
                let key = places.keys.iter().find(|(key, _)| key.mask == mask);
                let from = key.unwrap().1.center() - all.min;
                (
                    (from.x / all.width() * 5.0) as u32,
                    (from.y / all.height() * 10.0) as u32,
                )
            })
        });
        assert_eq!(narrow, wide);
        assert_eq!(wide[2], (2, 7));
    }
}
