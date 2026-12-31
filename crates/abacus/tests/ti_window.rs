//! The TI calculator in the window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{Action, Mode, Session, Settings, Theme, TiPage};
use abacus::start::Start;
use abacus::ti::store::Store;
use abacus::ti::{MODELS, Pace, Ti, keys};
use abacus::ui::App;
use eframe::egui::{
    Context, DroppedFile, Event, FontFamily, FontId, Key, Modifiers, PointerButton, Pos2, Rect,
    Shape, TouchDeviceId, TouchId, TouchPhase, ViewportId, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use ti_emu_m68k::{CalculatorModel, KeyMask, Modifier};

type Window = Harness<'static, App>;

/// PedroM, started and waiting.
fn pedrom() -> Ti {
    pedrom_as(CalculatorModel::Ti89)
}

fn pedrom_as(model: CalculatorModel) -> Ti {
    static STATES: [OnceLock<Vec<u8>>; 4] = [const { OnceLock::new() }; 4];
    let index = MODELS.iter().position(|&other| other == model).unwrap();
    let state = STATES[index].get_or_init(|| {
        let mut ti = Ti::pedrom(model).unwrap();
        ti.run(5.0, || true);
        for character in "12+34*5".chars() {
            ti.type_character(character);
        }
        ti.tap(KeyMask::ENTER);
        ti.run(3.0, || true);
        ti.state()
    });
    let mut ti = Ti::pedrom(model).unwrap();
    ti.load(state).unwrap();
    ti.run(0.1, || true);
    ti
}

/// PedroM with a modifier that is active.
fn pedrom_with(modifier: Option<Modifier>) -> Ti {
    model_with(CalculatorModel::Ti89, modifier)
}

fn model_with(model: CalculatorModel, modifier: Option<Modifier>) -> Ti {
    let mut ti = pedrom_as(model);
    let keys: &[KeyMask] = match modifier {
        None => &[],
        Some(Modifier::Second) => &[KeyMask::SECOND],
        Some(Modifier::Diamond) => &[KeyMask::DIAMOND],
        Some(Modifier::Shift) => &[KeyMask::SHIFT],
        Some(Modifier::Alpha) => &[KeyMask::ALPHA],
        Some(Modifier::AlphaLock) => &[KeyMask::ALPHA, KeyMask::ALPHA],
        Some(Modifier::CapitalLock) => &[KeyMask::SHIFT, KeyMask::ALPHA],
        Some(Modifier::Hand) => &[KeyMask::HAND],
    };
    for &key in keys {
        ti.tap(key);
        ti.run(0.3, || true);
    }
    assert_eq!(ti.active(), modifier);
    ti
}

const EVERY: [Option<Modifier>; 7] = [
    None,
    Some(Modifier::Second),
    Some(Modifier::Diamond),
    Some(Modifier::Shift),
    Some(Modifier::Alpha),
    Some(Modifier::AlphaLock),
    Some(Modifier::CapitalLock),
];

fn window_with(ti: Ti, size: (f32, f32), theme: Theme) -> Window {
    window_at(TiPage::Numbers, ti, size, theme)
}

fn window_at(ti_page: TiPage, ti: Ti, size: (f32, f32), theme: Theme) -> Window {
    let mut window = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        .with_step_dt(0.01)
        .build_eframe(move |cc| {
            let mut session = Session::default();
            let settings = Settings {
                theme,
                ti_page,
                ..Settings::default()
            };
            session.act(Action::Change(settings));
            session.act(Action::Mode(Mode::TiCalculator));
            App::with_session(&cc.egui_ctx, session).with_ti(ti)
        });
    window.run_steps(3);
    window
}

/// The painted texts, with the places of their ink.
fn painted(window: &Window) -> Vec<(String, Rect)> {
    let shapes = window.output().shapes.iter();
    let texts = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Text(text) => {
            let place = text.galley.mesh_bounds.translate(text.pos.to_vec2());
            Some((text.galley.text().to_string(), place))
        }
        _ => None,
    });
    texts.collect()
}

#[test]
fn keys_are_found_by_what_they_do() {
    let window = window_with(pedrom_with(None), (340.0, 580.0), Theme::Dark);
    let title = painted(&window)
        .into_iter()
        .any(|(text, _)| text == "TI-89");
    assert!(title);
    window.get_by_label("Screen of the calculator");
    let is_chosen = |window: &Window, name: &str| {
        let node = window.get_by_label(name);
        node.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
    };
    for key in keys::all(CalculatorModel::Ti89) {
        let place = window.get_by_label(key.name()).rect();
        assert!(place.height() >= 29.0, "{}", key.name());
    }

    assert!(!is_chosen(&window, "2nd"));
    let ti = pedrom_with(Some(Modifier::Second));
    let window = window_with(ti, (340.0, 580.0), Theme::Dark);
    window.get_by_label("F6");
    assert!(window.query_by_label("F1").is_none());
    assert!(is_chosen(&window, "2nd"));
    assert!(!is_chosen(&window, "Diamond"));
}

#[test]
fn the_title_switches_ti_models_and_restores_the_snapshot() {
    let mut window = window_with(pedrom_with(None), (340.0, 580.0), Theme::Dark);
    let clock = window.state().ti().unwrap().clock();

    window.get_by_label("Calculator model: TI-89").click();
    window.run_steps(2);
    window.get_by_label("TI-89 Titanium").click();
    window.run_steps(2);
    assert!(window.state().ti().is_none());
    assert_eq!(
        window.state().session().settings().ti_model.as_deref(),
        Some("ti-89ti")
    );

    window
        .get_by_label("Calculator model: TI-89 Titanium")
        .click();
    window.run_steps(2);
    window.get_by_label("TI-89").click();
    window.run_steps(2);
    let restored = window.state().ti().unwrap();
    assert_eq!(restored.model(), CalculatorModel::Ti89);
    assert!(restored.clock() >= clock);
    assert!(restored.clock() < clock + 2_000_000);
}

#[test]
fn both_menus_fit_in_a_low_window() {
    for (menu, items) in [
        ("Menu", ["Standard", "TI calculator", "Settings"]),
        ("More", ["Open a ROM…", "Reset…", "Remove this calculator…"]),
    ] {
        for item in items {
            let mut window = window_with(pedrom(), (627.0, 243.0), Theme::Dark);
            click(&mut window, menu);
            window.get_by_label(item).scroll_to_me();
            window.run_steps(30);
            let place = window.get_by_label(item).rect();
            let whole = Rect::from_min_size(Pos2::ZERO, vec2(627.0, 243.0));
            assert!(whole.contains_rect(place), "{item} {place}");
        }
    }
}

/// The boxes of the keys: fill and border.
fn boxes(window: &Window) -> Vec<(Rect, [u8; 4], [u8; 4])> {
    let shapes = window.output().shapes.iter();
    let boxes = shapes.filter_map(|clipped| match &clipped.shape {
        Shape::Rect(shape) if shape.stroke.width > 0.0 => Some((
            shape.rect,
            shape.fill.to_array(),
            shape.stroke.color.to_array(),
        )),
        _ => None,
    });
    boxes.collect()
}

#[test]
fn only_active_modifier_keys_are_filled() {
    const SECOND: [u8; 4] = [0xFC, 0xC8, 0x5C, 0xFF];
    const DIAMOND: [u8; 4] = [0x3F, 0xD0, 0xBF, 0xFF];
    const LETTER: [u8; 4] = [0xB3, 0xA5, 0xFF, 0xFF];
    const TEXT: [u8; 4] = [0xFF; 4];
    let at_rest = boxes(&window_with(pedrom(), (340.0, 580.0), Theme::Dark));
    assert_eq!(at_rest.len(), 50);
    for modifier in EVERY {
        let window = window_with(pedrom_with(modifier), (340.0, 580.0), Theme::Dark);
        let filled = match modifier {
            None => None,
            Some(Modifier::Second) => Some(KeyMask::SECOND),
            Some(Modifier::Diamond) => Some(KeyMask::DIAMOND),
            Some(Modifier::Shift) => Some(KeyMask::SHIFT),
            Some(_) => Some(KeyMask::ALPHA),
        };
        let now = boxes(&window);
        for ((key, now), before) in keys::all(CalculatorModel::Ti89).zip(now).zip(&at_rest) {
            let color = match key.mask {
                KeyMask::SECOND => Some(SECOND),
                KeyMask::DIAMOND => Some(DIAMOND),
                KeyMask::SHIFT => Some(TEXT),
                KeyMask::ALPHA => Some(LETTER),
                _ => None,
            };
            let name = format!("{} with {modifier:?}", key.name());
            assert_eq!((now.0, now.2), (before.0, before.2), "{name}");
            if let Some(color) = color {
                assert_eq!(now.2, color, "{name}");
            }
            let fill = if filled == Some(key.mask) {
                color.unwrap()
            } else {
                before.1
            };
            assert_eq!(now.1, fill, "{name}");
        }
    }
}

#[test]
fn no_label_is_cut_off() {
    let narrow = EVERY.map(|modifier| (CalculatorModel::Ti89, TiPage::Numbers, modifier));
    let mut all = narrow.to_vec();
    for model in WIDE {
        for page in [TiPage::Numbers, TiPage::Letters] {
            all.extend(EVERY[..4].iter().map(|&modifier| (model, page, modifier)));
        }
    }
    for (size, is_for_all) in [
        ((300.0, 460.0), true),
        ((340.0, 580.0), true),
        ((800.0, 360.0), true),
        ((627.0, 243.0), true),
        ((412.0, 915.0), false),
        ((720.0, 580.0), false),
        ((850.0, 390.0), false),
        ((932.0, 430.0), false),
        ((1000.0, 700.0), false),
        ((608.0, 428.0), false),
    ] {
        for &(model, page, modifier) in &all {
            if model == CalculatorModel::Ti89 && !is_for_all {
                continue;
            }
            let window = window_at(page, model_with(model, modifier), size, Theme::Dark);
            let boxes = boxes(&window);
            let texts = painted(&window);
            let mut on_keys = 0;
            for (index, (text, place)) in texts.iter().enumerate() {
                let mut keys = boxes.iter().map(|(key, ..)| key);
                let Some(key) = keys.find(|key| key.contains(place.center())) else {
                    continue;
                };
                on_keys += 1;
                assert!(
                    key.contains_rect(*place),
                    "{text} {place} {key} {modifier:?}"
                );
                for (other, beside) in &texts[..index] {
                    let common = place.intersect(*beside);
                    assert!(
                        common.width() <= 0.0 || common.height() <= 1.0,
                        "{text} {other} {modifier:?} {size:?} {place} {beside}"
                    );
                }
            }
            let least = if model == CalculatorModel::Ti89 {
                120
            } else {
                73
            };
            assert!(on_keys > least, "{on_keys} {model} {page:?} {size:?}");
        }
    }
}

#[test]
fn every_sign_can_be_written() {
    let window = window_with(pedrom(), (340.0, 580.0), Theme::Dark);
    let mut fonts = window.ctx.fonts_mut(|fonts| fonts.definitions().clone());
    // Without the fonts of egui, which come last and look different.
    for family in fonts.families.values_mut() {
        family.truncate(2);
    }
    let icons = FontFamily::Name("icons".into());
    fonts.families.get_mut(&icons).unwrap().truncate(1);
    let ctx = Context::default();
    ctx.set_fonts(fonts);
    ctx.run_ui(Default::default(), |_| {})
        .textures_delta
        .clear();
    ctx.fonts_mut(|fonts| {
        for modifier in EVERY {
            for key in CalculatorModel::ALL.into_iter().flat_map(keys::all) {
                let shown = key.shown(modifier);
                let faces = [Some(shown.large), shown.left, shown.right];
                for (face, _) in faces.into_iter().flatten() {
                    let (text, families) = match face {
                        keys::Face::Icon(icon) => (icon.to_string(), vec![icons.clone()]),
                        keys::Face::Text(text) => (text.to_string(), text_families()),
                        keys::Face::Letter(letter) => (letter.to_string(), text_families()),
                    };
                    for family in families {
                        let font = FontId::new(14.0, family);
                        for character in text.chars() {
                            assert!(fonts.has_glyph(&font, character), "{character} of {text}");
                        }
                    }
                }
            }
        }
    });
}

fn text_families() -> Vec<FontFamily> {
    vec![
        FontFamily::Proportional,
        FontFamily::Name("semibold".into()),
    ]
}

/// Pictures approved by the owner. `UPDATE_SNAPSHOTS=1 cargo test` makes new ones.
/// Takes pictures, each with its name.
fn pictures(all: Vec<(String, Ti, (f32, f32), Theme)>) {
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, ti, size, theme) in all {
        let mut window = window_with(ti, size, theme);
        window.snapshot(format!("ti-{name}"));
        results.extend_harness(&mut window);
    }
}

const UPRIGHT: (f32, f32) = (340.0, 580.0);

// In parts, since each takes a while.
#[test]
fn pictures_of_the_ti_calculator() {
    let second = pedrom_with(Some(Modifier::Second));
    pictures(vec![
        ("dark".into(), pedrom(), UPRIGHT, Theme::Dark),
        ("light".into(), pedrom(), UPRIGHT, Theme::Light),
        ("landscape".into(), pedrom(), (800.0, 360.0), Theme::Dark),
        ("low".into(), pedrom(), (627.0, 243.0), Theme::Dark),
        ("smallest".into(), second, (300.0, 460.0), Theme::Dark),
    ]);
}

fn with_each(modifiers: &[Modifier]) -> Vec<(String, Ti, (f32, f32), Theme)> {
    let all = modifiers.iter().map(|&modifier| {
        let name = format!("{modifier:?}").to_lowercase();
        (name, pedrom_with(Some(modifier)), UPRIGHT, Theme::Dark)
    });
    all.collect()
}

#[test]
fn pictures_of_the_wide_models() {
    use TiPage::{Letters, Numbers};
    let model = CalculatorModel::Ti92Plus;
    let of = |modifier| model_with(model, modifier);
    let (second, diamond) = (Some(Modifier::Second), Some(Modifier::Diamond));
    let landscape = (720.0, 580.0);
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, page, modifier, size, theme) in [
        ("numbers", Numbers, None, UPRIGHT, Theme::Dark),
        ("letters", Letters, None, UPRIGHT, Theme::Dark),
        ("letters-light", Letters, None, UPRIGHT, Theme::Light),
        ("second", Letters, second, UPRIGHT, Theme::Dark),
        ("diamond", Letters, diamond, UPRIGHT, Theme::Dark),
        ("landscape", Numbers, None, landscape, Theme::Dark),
        ("low", Letters, None, (627.0, 243.0), Theme::Dark),
        ("side", Letters, None, (800.0, 360.0), Theme::Dark),
        ("smallest", Letters, second, (300.0, 460.0), Theme::Dark),
    ] {
        let mut window = window_at(page, of(modifier), size, theme);
        window.snapshot(format!("ti-92-{name}"));
        results.extend_harness(&mut window);
    }
}

#[test]
fn pictures_of_second_and_diamond() {
    let mut all = with_each(&[Modifier::Second, Modifier::Diamond]);
    let second = pedrom_with(Some(Modifier::Second));
    all.push(("second-light".into(), second, UPRIGHT, Theme::Light));
    pictures(all);
}

#[test]
fn pictures_of_shift_and_alpha() {
    use Modifier::{Alpha, AlphaLock, CapitalLock, Shift};
    pictures(with_each(&[Shift, Alpha, AlphaLock, CapitalLock]));
}

/// Lets some seconds pass.
fn wait(window: &mut Window, seconds: f64) {
    window.run_steps((seconds / 0.01).ceil() as usize);
}

fn ti(window: &Window) -> &Ti {
    window.state().ti().unwrap()
}

/// The screen above the status line, without the cursor, which blinks.
fn still(ti: &Ti) -> Vec<Vec<bool>> {
    let width = ti.screen().geometry().width;
    let rows = ti.screen().pixels().chunks(width).take(90);
    let rows = rows.map(|row| row.iter().map(|&pixel| pixel != 0).collect::<Vec<_>>());
    let is_cursor = |row: &Vec<bool>| row.iter().filter(|&&is_dark| is_dark).count() == 6;
    let rows = rows.map(|row| {
        if is_cursor(&row) {
            vec![false; width]
        } else {
            row
        }
    });
    rows.collect()
}

/// Waits until the window shows the same as this calculator, whose cursor stands still.
fn comes_to(window: &mut Window, expected: &Ti) {
    let expected = still(expected);
    for _ in 0..20 {
        if still(ti(window)) == expected {
            return;
        }
        wait(window, 0.1);
    }
    panic!("the screens differ");
}

/// What the screen shows after these keys. A letter comes with alpha before it.
fn after(keys: &[KeyMask]) -> Vec<Vec<bool>> {
    let mut ti = pedrom();
    for &key in keys {
        ti.tap(key);
        ti.run(0.2, || true);
    }
    ti.run(0.5, || true);
    still(&ti)
}

fn upright(ti: Ti) -> Window {
    window_with(ti, (340.0, 580.0), Theme::Dark)
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

fn touch(finger: u64, phase: TouchPhase, pos: Pos2) -> Event {
    Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(finger),
        phase,
        pos,
        force: None,
    }
}

fn place(window: &Window, name: &str) -> Pos2 {
    window.get_by_label(name).rect().center()
}

fn key_event(key: Key, pressed: bool, repeat: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat,
        modifiers,
    }
}

/// Presses and releases a key of the computer, some steps apart.
fn press(window: &mut Window, key: Key) {
    window.event(key_event(key, true, false, Modifiers::NONE));
    wait(window, 0.05);
    window.event(key_event(key, false, false, Modifiers::NONE));
    wait(window, 0.1);
}

const SUM: [(&str, KeyMask); 8] = [
    ("1", KeyMask::D1),
    ("2", KeyMask::D2),
    ("Add", KeyMask::ADD),
    ("3", KeyMask::D3),
    ("4", KeyMask::D4),
    ("Multiply", KeyMask::MUL),
    ("5", KeyMask::D5),
    ("ENTER", KeyMask::ENTER),
];

#[test]
fn clicks_fingers_and_the_keyboard_do_the_same() {
    let expected = after(&SUM.map(|(_, key)| key));
    let mut window = upright(pedrom());
    for (name, _) in SUM {
        window.get_by_label(name).click();
        wait(&mut window, 0.1);
    }
    wait(&mut window, 1.0);
    assert!(still(ti(&window)) == expected, "clicks");

    let mut window = upright(pedrom());
    for (name, _) in SUM {
        let pos = place(&window, name);
        // As browsers tell it: the pointer first, and all of it within one frame.
        for event in [
            button(pos, true),
            touch(0, TouchPhase::Start, pos),
            button(pos, false),
            touch(0, TouchPhase::End, pos),
            Event::PointerGone,
        ] {
            window.event(event);
        }
        window.step();
    }
    wait(&mut window, 2.5);
    assert!(still(ti(&window)) == expected, "fingers");

    let mut window = upright(pedrom());
    for character in "12+34*5".chars() {
        window.event(Event::Text(character.into()));
    }
    press(&mut window, Key::Enter);
    wait(&mut window, 2.5);
    assert!(still(ti(&window)) == expected, "keyboard");
}

#[test]
fn two_fingers_hold_two_keys() {
    let mut window = upright(pedrom());
    let (second, equals) = (place(&window, "2nd"), place(&window, "Equals"));
    window.event(touch(0, TouchPhase::Start, second));
    wait(&mut window, 0.2);
    window.event(touch(1, TouchPhase::Start, equals));
    // The system moves the mouse too.
    window.event(button(equals, true));
    wait(&mut window, 0.2);
    assert_eq!(ti(&window).held(), KeyMask::SECOND | KeyMask::EQUALS);
    window.event(touch(0, TouchPhase::End, second));
    wait(&mut window, 0.1);
    assert_eq!(ti(&window).held(), KeyMask::EQUALS);
    window.event(touch(1, TouchPhase::Cancel, equals));
    wait(&mut window, 0.1);
    assert_eq!(ti(&window).held(), KeyMask::empty());
}

#[test]
fn what_slides_off_a_key_lets_it_go() {
    let mut window = upright(pedrom());
    let (from, to) = (place(&window, "7"), place(&window, "8"));
    window.event(touch(0, TouchPhase::Start, from));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::D7);
    window.event(touch(0, TouchPhase::Move, from + vec2(5.0, 5.0)));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::D7);
    for pos in [to, from] {
        window.event(touch(0, TouchPhase::Move, pos));
        window.step();
        assert_eq!(ti(&window).held(), KeyMask::empty());
    }
    window.event(touch(0, TouchPhase::End, from));
    window.event(button(from, true));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::D7);
    for pos in [to, from] {
        window.event(Event::PointerMoved(pos));
        window.step();
        assert_eq!(ti(&window).held(), KeyMask::empty());
    }
}

#[test]
fn keys_of_the_computer_are_held() {
    let mut window = upright(pedrom());
    for (key, mask) in [
        (Key::Enter, KeyMask::ENTER),
        (Key::Escape, KeyMask::ESC),
        (Key::Backspace, KeyMask::BACKSPACE),
        (Key::ArrowLeft, KeyMask::LEFT),
        (Key::ArrowRight, KeyMask::RIGHT),
        (Key::ArrowUp, KeyMask::UP),
        (Key::ArrowDown, KeyMask::DOWN),
        (Key::Delete, KeyMask::CLEAR),
        (Key::Home, KeyMask::HOME),
        (Key::End, KeyMask::ON),
        (Key::F1, KeyMask::F1),
        (Key::F2, KeyMask::F2),
        (Key::F3, KeyMask::F3),
        (Key::F4, KeyMask::F4),
        (Key::F5, KeyMask::F5),
        (Key::PageUp, KeyMask::SECOND),
        (Key::PageDown, KeyMask::DIAMOND),
        (Key::Insert, KeyMask::ALPHA),
    ] {
        window.event(key_event(key, true, false, Modifiers::NONE));
        window.step();
        assert_eq!(ti(&window).held(), mask, "{key:?}");
        window.event(key_event(key, true, true, Modifiers::NONE));
        window.step();
        assert_eq!(ti(&window).held(), mask, "{key:?}");
        window.event(key_event(key, false, false, Modifiers::NONE));
        window.step();
        assert_eq!(ti(&window).held(), KeyMask::empty(), "{key:?}");
    }
    // The next frames show that it is active.
    let mut window = upright(pedrom());
    press(&mut window, Key::PageUp);
    window.get_by_label("F6");
}

#[test]
fn text_that_repeats_is_typed_once() {
    let mut window = upright(pedrom());
    for repeat in [false, true, true, true] {
        window.event(key_event(Key::Num7, true, repeat, Modifiers::NONE));
        window.event(Event::Text("7".into()));
        window.step();
    }
    window.event(key_event(Key::Num7, false, false, Modifiers::NONE));
    window.event(key_event(Key::Num7, true, false, Modifiers::NONE));
    window.event(Event::Text("7".into()));
    wait(&mut window, 1.0);
    assert!(still(ti(&window)) == after(&[KeyMask::D7, KeyMask::D7]));
}

/// Sets which modifier keys of the computer are down.
fn hold_modifiers(window: &mut Window, modifiers: Modifiers) {
    window.event(Event::ModifiersChanged(modifiers));
    window.step();
}

#[test]
fn shift_is_the_calculators_or_the_computers() {
    // Tapped alone.
    let mut window = upright(pedrom());
    hold_modifiers(&mut window, Modifiers::SHIFT);
    wait(&mut window, 0.1);
    assert_eq!(ti(&window).active(), None);
    hold_modifiers(&mut window, Modifiers::NONE);
    wait(&mut window, 0.2);
    assert_eq!(ti(&window).active(), Some(Modifier::Shift));

    // With an arrow.
    let mut window = upright(pedrom());
    hold_modifiers(&mut window, Modifiers::SHIFT);
    window.event(key_event(Key::ArrowLeft, true, false, Modifiers::SHIFT));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::SHIFT | KeyMask::LEFT);
    window.event(key_event(Key::ArrowLeft, false, false, Modifiers::SHIFT));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::SHIFT);
    hold_modifiers(&mut window, Modifiers::NONE);
    assert_eq!(ti(&window).held(), KeyMask::empty());

    // For a character.
    let mut window = upright(pedrom());
    hold_modifiers(&mut window, Modifiers::SHIFT);
    window.event(key_event(Key::ShiftLeft, true, false, Modifiers::SHIFT));
    window.event(key_event(Key::Num8, true, false, Modifiers::SHIFT));
    window.event(Event::Text("(".into()));
    window.step();
    hold_modifiers(&mut window, Modifiers::NONE);
    wait(&mut window, 0.5);
    assert!(still(ti(&window)) == after(&[KeyMask::LPAREN]));
    assert_eq!(ti(&window).active(), None);
}

#[test]
fn further_function_keys_need_second() {
    let mut window = upright(pedrom());
    press(&mut window, Key::F6);
    let mut expected = pedrom();
    expected.type_key(KeyMask::F1, Some(Modifier::Second));
    expected.run(1.0, || true);
    wait(&mut window, 1.0);
    assert!(still(ti(&window)) == still(&expected));
}

const WIDE: [CalculatorModel; 2] = [CalculatorModel::Ti92Plus, CalculatorModel::TiV200];

fn is_chosen(window: &Window, name: &str) -> bool {
    let node = window.get_by_label(name);
    node.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
}

#[test]
fn the_switch_changes_the_page() {
    let mut window = upright(pedrom_as(CalculatorModel::Ti92Plus));
    assert!(is_chosen(&window, "Numbers") && !is_chosen(&window, "Letters"));
    window.get_by_label("SIN");
    assert!(window.query_by_label("Q").is_none());
    window.get_by_label("Letters").click();
    window.run_steps(2);
    let page = window.state().session().settings().ti_page;
    assert_eq!(page, TiPage::Letters);
    assert!(!is_chosen(&window, "Numbers") && is_chosen(&window, "Letters"));
    window.get_by_label("Q").click();
    wait(&mut window, 1.0);
    let mut expected = pedrom_as(CalculatorModel::Ti92Plus);
    expected.tap(KeyMask::Q);
    expected.run(1.0, || true);
    comes_to(&mut window, &expected);
    // The TI-89 has none.
    assert!(upright(pedrom()).query_by_label("Letters").is_none());
}

#[test]
fn a_page_that_goes_away_lets_go() {
    let model = CalculatorModel::TiV200;
    let mut window = upright(pedrom_as(model));
    let shift = place(&window, "Shift");
    window.event(touch(0, TouchPhase::Start, place(&window, "7")));
    window.event(touch(1, TouchPhase::Start, shift));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::D7 | KeyMask::SHIFT);
    window.get_by_label("Letters").click_accesskit();
    window.run_steps(3);
    // What is still under its finger stays down.
    assert_eq!(ti(&window).held(), KeyMask::SHIFT);

    // The window turns.
    let mut window = window_at(
        TiPage::Letters,
        pedrom_as(model),
        (340.0, 580.0),
        Theme::Dark,
    );
    window.event(touch(0, TouchPhase::Start, place(&window, "Z")));
    window.step();
    assert_eq!(ti(&window).held(), KeyMask::Z);
    window.set_size(vec2(800.0, 360.0));
    window.run_steps(3);
    assert_eq!(ti(&window).held(), KeyMask::empty());
}

#[test]
fn the_hand_is_filled() {
    let model = CalculatorModel::Ti92Plus;
    let mut window = upright(pedrom_as(model));
    assert!(!is_chosen(&window, "Hand"));
    window.get_by_label("Hand").click();
    wait(&mut window, 0.3);
    assert!(is_chosen(&window, "Hand"));
}

#[test]
fn computer_keys_of_the_wide_models() {
    for model in WIDE {
        let mut window = upright(pedrom_as(model));
        for (key, mask) in [
            (Key::F1, KeyMask::F1),
            (Key::F6, KeyMask::F6),
            (Key::F7, KeyMask::F7),
            (Key::F8, KeyMask::F8),
            (Key::Insert, KeyMask::HAND),
            (Key::Enter, KeyMask::ENTER),
        ] {
            window.event(key_event(key, true, false, Modifiers::NONE));
            window.step();
            assert_eq!(ti(&window).held(), mask, "{key:?}");
            window.event(key_event(key, false, false, Modifiers::NONE));
            window.step();
            assert_eq!(ti(&window).held(), KeyMask::empty(), "{key:?}");
        }
        let mut window = upright(pedrom_as(model));
        press(&mut window, Key::Home);
        wait(&mut window, 1.0);
        let mut expected = pedrom_as(model);
        expected.type_key(KeyMask::Q, Some(Modifier::Diamond));
        expected.run(1.0, || true);
        comes_to(&mut window, &expected);
        // Letters need no page.
        let mut window = upright(pedrom_as(model));
        window.event(Event::Text("q Q7".into()));
        wait(&mut window, 2.0);
        let mut expected = pedrom_as(model);
        for key in [
            KeyMask::Q,
            KeyMask::SPACE,
            KeyMask::SHIFT,
            KeyMask::Q,
            KeyMask::D7,
        ] {
            expected.tap(key);
            expected.run(0.3, || true);
        }
        comes_to(&mut window, &expected);
    }
}

#[test]
fn shortcuts_do_not_reach_the_calculator() {
    let mut window = upright(pedrom());
    let before = still(ti(&window));
    for event in [
        Event::Copy,
        Event::Cut,
        Event::Paste("7".into()),
        key_event(Key::M, true, false, Modifiers::COMMAND),
        key_event(Key::Enter, true, false, Modifiers::ALT),
        key_event(Key::Num6, true, false, Modifiers::ALT),
    ] {
        window.event(event);
        window.step();
        assert_eq!(ti(&window).held(), KeyMask::empty());
    }
    wait(&mut window, 0.5);
    assert!(still(ti(&window)) == before);
    window.event(key_event(Key::Num1, true, false, Modifiers::ALT));
    window.step();
    assert_eq!(window.state().session().mode(), Mode::Standard);
}

#[test]
fn it_works_without_a_mouse() {
    let mut window = upright(pedrom());
    while !window.get_by_label("7").accesskit_node().is_focused() {
        window.key_press(Key::Tab);
        window.step();
    }
    window.key_press(Key::Enter);
    wait(&mut window, 0.2);
    window.event(key_event(Key::Space, true, false, Modifiers::NONE));
    window.event(Event::Text(" ".into()));
    window.event(key_event(Key::Space, false, false, Modifiers::NONE));
    wait(&mut window, 0.2);
    // An arrow is the calculator's.
    press(&mut window, Key::ArrowLeft);
    assert!(window.get_by_label("7").accesskit_node().is_focused());
    press(&mut window, Key::ArrowRight);
    wait(&mut window, 1.0);
    assert!(still(ti(&window)) == after(&[KeyMask::D7, KeyMask::D7]));
}

#[test]
fn nothing_reaches_a_calculator_that_is_covered() {
    let mut window = upright(pedrom());
    let before = still(ti(&window));
    window.event(touch(0, TouchPhase::Start, place(&window, "7")));
    window.event(key_event(Key::PageUp, true, false, Modifiers::NONE));
    window.step();
    window.get_by_label("Menu").click();
    window.run_steps(3);
    window.get_by_label("Graphing");
    assert_eq!(ti(&window).held(), KeyMask::empty());
    window.event(Event::Text("8".into()));
    // This closes the menu.
    window.event(key_event(Key::Escape, true, false, Modifiers::NONE));
    window.run_steps(3);
    assert!(window.query_by_label("Graphing").is_none());
    assert_eq!(ti(&window).held(), KeyMask::empty());

    window.get_by_label("Menu").click();
    window.run_steps(3);
    window.get_by_label("Settings").click();
    window.run_steps(3);
    let clock = ti(&window).clock();
    window.event(Event::Text("8".into()));
    window.run_steps(20);
    assert_eq!(ti(&window).clock(), clock);
    window.event(key_event(Key::Escape, true, false, Modifiers::NONE));
    window.event(key_event(Key::Escape, false, false, Modifiers::NONE));
    window.run_steps(30);
    window.get_by_label("ESC");
    // Only the 7 and 2nd arrived.
    assert!(still(ti(&window)) != before);
    press(&mut window, Key::Backspace);
    wait(&mut window, 0.5);
}

#[test]
fn a_phone_never_shows_its_keyboard() {
    let mut window = upright(pedrom());
    let wants = |window: &Window| window.output().platform_output.ime.is_some();
    for name in ["7", "2nd", "ENTRY"] {
        assert!(!wants(&window));
        let pos = place(&window, name);
        window.event(touch(0, TouchPhase::Start, pos));
        window.step();
        assert!(!wants(&window));
        window.event(touch(0, TouchPhase::End, pos));
        wait(&mut window, 0.2);
    }
    // Also after a mode that asks for it, as it does without fingers.
    let mut window = upright(pedrom());
    for (key, is_wanted) in [(Key::Num1, true), (Key::Num7, false)] {
        window.key_press_modifiers(Modifiers::ALT, key);
        window.run_steps(5);
        assert_eq!(wants(&window), is_wanted);
    }
}

/// A folder of its own for the kept calculator, which goes away at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("abacus-ti-window-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn has(&self, name: &str) -> bool {
        self.0.join(name).exists()
    }

    /// How often the state was written.
    fn writes(&self) -> u64 {
        let state = fs::read(self.0.join("ti-state")).unwrap_or_default();
        let count = state.get(13..21).map(|count| count.try_into().unwrap());
        count.map_or(0, u64::from_be_bytes)
    }

    /// The window in TI mode, with what is kept here.
    fn window(&self) -> Window {
        self.window_in(Mode::TiCalculator, (340.0, 580.0))
    }

    fn window_in(&self, mode: Mode, size: (f32, f32)) -> Window {
        let mut window = self.new_window(mode, size);
        if mode == Mode::TiCalculator {
            settle(&mut window);
        }
        window
    }

    fn new_window(&self, mode: Mode, size: (f32, f32)) -> Window {
        let folder = self.0.clone();
        let storage = Memory::default();
        self.build(size, move |ctx| {
            let mut app = App::with_storage(ctx, Some(&storage));
            app.act(ctx, Action::Mode(mode));
            app.with_ti_store(Store::in_folder(folder, || {}))
        })
    }

    fn build(&self, size: (f32, f32), new: impl FnOnce(&Context) -> App + 'static) -> Window {
        Harness::builder()
            .with_size(vec2(size.0, size.1))
            .with_os(eframe::egui::os::OperatingSystem::Windows)
            .with_step_dt(0.01)
            .build_eframe(move |cc| new(&cc.egui_ctx))
    }

    /// With PedroM, started and kept.
    fn with_pedrom() -> Self {
        let folder = Self::new();
        let ti = pedrom();
        let mut store = Store::in_folder(folder.0.clone(), || {});
        store.replace(ti.rom().clone());
        store.save(ti.state());
        store.finish();
        folder
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Lets the files be read, which happens on another thread.
fn settle(window: &mut Window) {
    let start = Instant::now();
    loop {
        window.run_steps(2);
        let is_there = window.state().ti().is_some();
        if is_there || window.query_by_label("Try PedroM").is_some() {
            return;
        }
        assert!(start.elapsed().as_secs() < 10, "nothing came");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Waits for something that another thread does.
fn until(window: &mut Window, what: &str, is_so: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !is_so(window) {
        assert!(start.elapsed().as_secs() < 10, "{what}");
        window.step();
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// What eframe keeps.
#[derive(Clone, Default)]
struct Memory(HashMap<String, String>);

impl eframe::Storage for Memory {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.into(), value);
    }

    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }

    fn flush(&mut self) {}
}

/// Closes the window as eframe does. Returns what it keeps.
fn close(window: Window) -> Memory {
    let mut storage = Memory::default();
    let mut app = window.into_state();
    eframe::App::save(&mut app, &mut storage);
    eframe::App::on_exit(&mut app, None);
    storage
}

fn click(window: &mut Window, name: &str) {
    window.get_by_label(name).click();
    window.run_steps(4);
}

fn says(window: &Window, part: &str) -> bool {
    window.query_by_label_contains(part).is_some()
}

fn type_seven(window: &mut Window) {
    window.event(Event::Text("7".into()));
    wait(window, 0.5);
}

/// The first line that is typed next.
fn seven() -> Vec<Vec<bool>> {
    after(&[KeyMask::D7])
}

/// Lets eframe tell only that the window is hidden, without a frame.
fn hide(window: &mut Window) {
    let mut input = window.input().clone();
    let viewport = input.viewports.entry(ViewportId::ROOT).or_default();
    viewport.minimized = Some(true);
    let ctx = window.ctx.clone();
    let mut frame = eframe::Frame::_new_kittest();
    let app = window.state_mut();
    let _ = ctx.run_logic(&input, |ctx| eframe::App::logic(app, ctx, &mut frame));
}

/// How long egui waits for the next frame.
fn delay(window: &Window) -> Duration {
    window.output().viewport_output[&ViewportId::ROOT].repaint_delay
}

#[test]
fn without_a_calculator_there_is_a_start_page() {
    let folder = Folder::new();
    for (name, model) in [
        ("TI-89", CalculatorModel::Ti89),
        ("TI-89 Titanium", CalculatorModel::Ti89Ti),
    ] {
        let mut window = folder.window();
        window.get_by_label("Open a ROM…");
        assert!(says(&window, "but not the menus and the algebra of TI"));
        assert!(window.query_by_label("More").is_none());
        click(&mut window, "Try PedroM");
        click(&mut window, name);
        assert_eq!(ti(&window).model(), model);
        let titles = painted(&window).into_iter();
        assert!(titles.into_iter().any(|(text, _)| text == name));
        wait(&mut window, 6.0);
        let screen = still(ti(&window));
        assert!(screen.concat().contains(&true));
        close(window);
        // The model comes back too.
        let mut window = folder.window();
        assert_eq!(ti(&window).model(), model);
        assert!(still(ti(&window)) == screen, "{name}");
        click(&mut window, "More");
        click(&mut window, "Remove this calculator…");
        click(&mut window, "Remove");
        window.get_by_label("Try PedroM");
        close(window);
        assert!(!folder.has("ti-rom") && !folder.has("ti-state"));
    }
}

/// Each way of leaving it writes the state, and lets go of the keys.
#[test]
fn everything_is_there_after_leaving_it() {
    type Leave = fn(&mut Window);
    let ways: [(&str, Leave); 5] = [
        ("closing", |_| {}),
        ("another mode", |window| {
            window.key_press_modifiers(Modifiers::ALT, Key::Num1);
            window.run_steps(3);
        }),
        ("the settings", |window| {
            click(window, "Menu");
            click(window, "Settings");
        }),
        ("the focus", |window| {
            window.input_mut().focused = false;
            window.run_steps(2);
        }),
        ("hiding", hide),
    ];
    for (name, leave) in ways {
        let folder = Folder::with_pedrom();
        let mut window = folder.window();
        window.event(key_event(Key::Num7, true, false, Modifiers::NONE));
        window.event(Event::Text("7".into()));
        wait(&mut window, 0.5);
        window.event(key_event(Key::ArrowLeft, true, false, Modifiers::NONE));
        window.run_steps(2);
        assert_eq!(ti(&window).held(), KeyMask::LEFT);
        let writes = folder.writes();
        leave(&mut window);
        if name == "closing" {
            close(window);
        } else {
            assert_eq!(ti(&window).held(), KeyMask::empty(), "{name}");
            until(&mut window, name, |_| folder.writes() > writes);
            // As if the computer stopped now.
            std::mem::forget(window);
        }
        let mut window = folder.window();
        assert!(!says(&window, "OK"), "{name}");
        assert_eq!(ti(&window).held(), KeyMask::empty(), "{name}");
        wait(&mut window, 1.0);
        press(&mut window, Key::ArrowRight);
        wait(&mut window, 0.5);
        assert!(still(ti(&window)) == seven(), "{name}");
    }
}

#[test]
fn it_is_written_once_when_it_waits() {
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    wait(&mut window, 6.0);
    let before = folder.writes();
    type_seven(&mut window);
    wait(&mut window, 5.5);
    until(&mut window, "nothing written", |_| folder.writes() > before);
    wait(&mut window, 60.0);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(folder.writes(), before + 1);
    // Not more often than every 5 seconds.
    for _ in 0..5 {
        type_seven(&mut window);
        wait(&mut window, 0.6);
    }
    std::thread::sleep(Duration::from_millis(100));
    assert!(folder.writes() <= before + 3);
}

/// eframe asks every 30 seconds, also while the calculator works.
#[test]
fn a_busy_calculator_is_written_when_eframe_asks() {
    let folder = Folder::new();
    let mut window = folder.window();
    window
        .state_mut()
        .open_ti(Ti::pedrom(CalculatorModel::Ti89).unwrap().rom().to_vec());
    wait(&mut window, 0.05);
    eframe::App::save(window.state_mut(), &mut Memory::default());
    until(&mut window, "nothing written", |_| folder.writes() > 1);
}

fn titanium() -> Vec<u8> {
    Ti::pedrom(CalculatorModel::Ti89Ti).unwrap().rom().to_vec()
}

#[test]
fn another_rom_asks_first() {
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    type_seven(&mut window);
    let model = |window: &Window| ti(window).model();
    for is_escape in [false, true] {
        window.state_mut().open_ti(titanium());
        window.run_steps(3);
        assert!(says(&window, "Everything in its memory will be lost"));
        // It is not the calculator's now.
        window.event(Event::Text("8".into()));
        window.step();
        if is_escape {
            window.key_press(Key::Escape);
        } else {
            // The harmless answer has the focus.
            window.key_press(Key::Enter);
        }
        window.run_steps(4);
        assert!(!says(&window, "will be lost"));
        assert_eq!(model(&window), CalculatorModel::Ti89);
        wait(&mut window, 0.5);
        assert!(still(ti(&window)) == seven());
    }
    window.state_mut().open_ti(titanium());
    window.run_steps(3);
    click(&mut window, "Replace");
    assert_eq!(model(&window), CalculatorModel::Ti89Ti);
    // Without a word of the old one, even if it stops now.
    until(&mut window, "nothing written", |_| {
        fs::read(folder.0.join("ti-rom")).is_ok_and(|rom| rom == titanium())
    });
    std::mem::forget(window);
    let window = folder.window();
    assert_eq!(model(&window), CalculatorModel::Ti89Ti);
    assert!(!says(&window, "damaged"));
}

#[test]
fn files_that_are_no_rom_change_nothing() {
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    let mut cut = ti(&window).rom().to_vec();
    cut.truncate(cut.len() / 2);
    for bytes in [Vec::new(), b"Hello".to_vec(), cut, vec![0; 9 << 20]] {
        let size = bytes.len();
        window.state_mut().open_ti(bytes);
        window.run_steps(3);
        assert!(!says(&window, "will be lost"), "{size}");
        // It goes on below the message.
        assert_eq!(ti(&window).model(), CalculatorModel::Ti89);
        click(&mut window, "OK");
        assert!(window.query_by_label("OK").is_none(), "{size}");
    }
    window.state_mut().open_ti(vec![0; 9 << 20]);
    window.run_steps(3);
    assert!(says(&window, "This file is too large"));

    // A better file ends that.
    window.state_mut().open_ti(titanium());
    window.run_steps(3);
    click(&mut window, "Cancel");
    assert!(!says(&window, "This file is too large"));

    // The page without a calculator says it too.
    let mut window = Folder::new().window();
    window.state_mut().open_ti(b"Hello".to_vec());
    window.run_steps(3);
    assert!(window.state().ti().is_none());
    window.get_by_label("Try PedroM");
    assert!(painted(&window).len() > 5);
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        fs::read(&self.0).map_err(|error| error.to_string())
    }
}

fn drop_file(window: &mut Window, path: PathBuf) {
    let files = &mut window.input_mut().dropped_files;
    files.push(Arc::new(Dropped(path)));
    window.run_steps(4);
}

#[test]
fn files_can_be_dropped() {
    let folder = Folder::new();
    let path = folder.0.join("titanium.tib");
    fs::write(&path, titanium()).unwrap();
    let mut window = folder.window_in(Mode::Standard, (340.0, 580.0));
    drop_file(&mut window, path.clone());
    window.key_press_modifiers(Modifiers::ALT, Key::Num7);
    settle(&mut window);
    assert!(window.state().ti().is_none());
    drop_file(&mut window, folder.0.join("missing"));
    assert!(says(&window, "This file cannot be read"));
    drop_file(&mut window, path);
    assert_eq!(ti(&window).model(), CalculatorModel::Ti89Ti);
}

#[test]
fn a_file_that_comes_early_waits_and_asks() {
    let folder = Folder::with_pedrom();
    let mut window = folder.new_window(Mode::TiCalculator, (340.0, 580.0));
    window.state_mut().open_ti(titanium());
    settle(&mut window);
    window.run_steps(3);
    assert_eq!(ti(&window).model(), CalculatorModel::Ti89);
    assert!(says(&window, "will be lost"));
}

/// The window after a start with this file.
fn started_with(folder: &Folder, rom: PathBuf) -> Window {
    let place = folder.0.clone();
    let mut window = folder.build((340.0, 580.0), move |ctx| {
        let app = App::with_session(ctx, Session::default());
        let app = app.with_ti_store(Store::in_folder(place, || {}));
        app.starting(Start::read([rom.into_os_string()]))
    });
    settle(&mut window);
    window.run_steps(3);
    window
}

#[test]
fn it_can_start_with_a_rom() {
    let folder = Folder::new();
    let path = folder.0.join("titanium.tib");
    fs::write(&path, titanium()).unwrap();
    let window = started_with(&folder, path);
    assert_eq!(ti(&window).model(), CalculatorModel::Ti89Ti);

    let folder = Folder::new();
    let window = started_with(&folder, folder.0.join("missing"));
    assert!(says(&window, "This file cannot be read"));
    assert!(window.state().ti().is_none());
}

#[test]
fn starting_with_the_same_rom_goes_on() {
    let folder = Folder::with_pedrom();
    let path = folder.0.join("mine.89u");
    fs::write(&path, pedrom().rom()).unwrap();
    let mut window = started_with(&folder, path);
    assert!(!says(&window, "will be lost"));
    wait(&mut window, 0.5);
    assert!(still(ti(&window)) == still(&pedrom()));
    drop(window);

    // Another one asks, as always.
    let path = folder.0.join("other.tib");
    fs::write(&path, titanium()).unwrap();
    let window = started_with(&folder, path);
    assert!(says(&window, "will be lost"));
    assert_eq!(ti(&window).model(), CalculatorModel::Ti89);
}

#[test]
fn a_rom_that_is_gone_or_damaged_does_not_cost_the_memory() {
    for (rom, message) in [
        (None, "is not there any more"),
        (Some(b"no ROM".as_slice()), "cannot be used"),
    ] {
        let folder = Folder::with_pedrom();
        let whole = fs::read(folder.0.join("ti-state")).unwrap();
        let path = folder.0.join("ti-rom");
        match rom {
            Some(rom) => fs::write(&path, rom).unwrap(),
            None => fs::remove_file(&path).unwrap(),
        }
        let mut window = folder.new_window(Mode::TiCalculator, (340.0, 580.0));
        let start = Instant::now();
        while !says(&window, message) {
            assert!(start.elapsed() < Duration::from_secs(10), "{message}");
            window.run_steps(2);
        }
        assert!(says(&window, "A copy of its memory is kept."));
        window.state_mut().open_ti(pedrom().rom().to_vec());
        settle(&mut window);
        window.run_steps(3);
        drop(window);
        assert!(fs::read(folder.0.join("ti-state-unread-1")).unwrap() == whole);
    }
}

#[test]
fn reset_and_remove_ask_first() {
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    type_seven(&mut window);
    for name in ["Reset…", "Remove this calculator…"] {
        click(&mut window, "More");
        click(&mut window, name);
        assert!(says(&window, "will be lost"), "{name}");
        click(&mut window, "Cancel");
        assert!(still(ti(&window)) == seven(), "{name}");
    }
    click(&mut window, "More");
    click(&mut window, "Reset…");
    click(&mut window, "Reset");
    wait(&mut window, 5.0);
    let mut new = Ti::pedrom(CalculatorModel::Ti89).unwrap();
    new.run(5.0, || true);
    assert!(still(ti(&window)) == still(&new));
}

#[test]
fn the_speed_is_kept() {
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    assert_eq!(ti(&window).speed(), 1);
    for (name, speed) in [
        ("2 times as fast", 2),
        ("5 times as fast", 5),
        ("10 times as fast", 10),
        ("Real speed", 1),
        ("5 times as fast", 5),
    ] {
        click(&mut window, "More");
        click(&mut window, name);
        window.run_steps(2);
        assert_eq!(ti(&window).speed(), speed);
    }
    let storage = close(window);
    let store = Store::in_folder(folder.0.clone(), || {});
    let mut window = folder.build((340.0, 580.0), move |ctx| {
        App::with_storage(ctx, Some(&storage)).with_ti_store(store)
    });
    settle(&mut window);
    window.run_steps(2);
    assert_eq!(ti(&window).speed(), 5);
}

#[test]
fn a_state_that_cannot_be_used_starts_anew() {
    for is_header in [false, true] {
        let folder = Folder::with_pedrom();
        let path = folder.0.join("ti-state");
        let mut state = fs::read(&path).unwrap();
        if is_header {
            state[0] ^= 1;
        } else {
            state.truncate(1000);
        }
        fs::write(&path, state).unwrap();
        let mut window = folder.window();
        assert!(says(&window, "could not be read"));
        click(&mut window, "OK");
        assert!(!says(&window, "could not be read"));
        wait(&mut window, 5.0);
        assert!(still(ti(&window)).concat().contains(&true));
        close(window);
        assert!(folder.has("ti-state-unread-1"));
        assert!(!says(&folder.window(), "could not be read"));
    }
}

#[test]
fn problems_with_the_files_are_told() {
    // Another window was faster.
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    let mut other = folder.window();
    type_seven(&mut other);
    close(other);
    window.event(Event::Text("8".into()));
    until(&mut window, "Taken", |window| {
        says(window, "Abacus is open twice")
    });
    click(&mut window, "OK");
    let writes = folder.writes();
    wait(&mut window, 6.0);
    type_seven(&mut window);
    close(window);
    assert_eq!(folder.writes(), writes);
    assert!(still(ti(&folder.window())) == seven());

    // Nothing can be read there.
    let folder = Folder::new();
    fs::create_dir(folder.0.join("ti-rom")).unwrap();
    let mut window = folder.window();
    assert!(says(&window, "will not be kept"));
    window.state_mut().open_ti(titanium());
    window.run_steps(3);
    assert_eq!(ti(&window).model(), CalculatorModel::Ti89Ti);
    assert!(says(&window, "will not be kept"));

    // Nothing can be written there, until later.
    let folder = Folder::new();
    let mut window = folder.window();
    fs::create_dir(folder.0.join("ti-rom.new")).unwrap();
    window.state_mut().open_ti(titanium());
    until(&mut window, "Failed", |window| {
        says(window, "could not be saved")
    });
    click(&mut window, "OK");
    wait(&mut window, 10.0);
    assert!(!says(&window, "could not be saved"));
    fs::remove_dir(folder.0.join("ti-rom.new")).unwrap();
    let screen = still(ti(&window));
    close(window);
    let window = folder.window();
    assert!(still(ti(&window)) == screen);
}

#[test]
fn it_stands_still_while_nobody_sees_it() {
    let mut window = upright(pedrom());
    wait(&mut window, 0.5);
    let clock = |window: &Window| ti(window).clock();
    let second = ti(&window).model().clocks_per_second();
    // Another mode.
    window.key_press_modifiers(Modifiers::ALT, Key::Num1);
    window.run_steps(2);
    let before = clock(&window);
    window.run_steps(200);
    assert_eq!(clock(&window), before);
    assert_eq!(delay(&window), Duration::MAX);
    window.key_press_modifiers(Modifiers::ALT, Key::Num6);
    window.run_steps(2);
    assert!(clock(&window) - before < second / 10);
    // The small window.
    click(&mut window, "Keep on top");
    let before = clock(&window);
    window.run_steps(200);
    assert_eq!(clock(&window), before);
    click(&mut window, "Back to full view");
    // Minimized for an hour.
    hide(&mut window);
    let before = clock(&window);
    for _ in 0..10 {
        hide(&mut window);
    }
    assert_eq!(clock(&window), before);
    let now = window.ctx.input(|input| input.time);
    window.input_mut().time = Some(now + 3600.0);
    window.step();
    assert!(clock(&window) - before <= second / 10);
    window.input_mut().time = None;
    // Not drawn for an hour, as when the computer sleeps.
    let before = clock(&window);
    window.input_mut().time = Some(now + 7200.0);
    window.step();
    assert!(clock(&window) - before <= second / 10);
}

#[test]
fn frames_come_as_often_as_needed() {
    let mut window = upright(pedrom());
    wait(&mut window, 3.0);
    assert!((0.03..=0.05).contains(&delay(&window).as_secs_f64()));
    press(&mut window, Key::ArrowLeft);
    assert_eq!(delay(&window), Duration::ZERO);

    // Off, by 2nd and ON.
    press(&mut window, Key::PageUp);
    wait(&mut window, 0.3);
    press(&mut window, Key::End);
    wait(&mut window, 3.0);
    assert_eq!(ti(&window).pace(), Pace::Off);
    assert!((0.9..=1.0).contains(&delay(&window).as_secs_f64()));
    let second = ti(&window).model().clocks_per_second();
    // A frame that takes too long is cut off, which a busy computer can cause.
    let mut frames = (0..50).map(|_| {
        let (clock, now) = (ti(&window).clock(), window.ctx.input(|input| input.time));
        window.input_mut().time = Some(now + 1.0);
        window.step();
        window.input_mut().time = None;
        let passed = ti(&window).clock() - clock;
        assert!(passed < second + second / 50, "{passed}");
        passed
    });
    assert!(frames.any(|passed| passed > second - second / 50));
    window.event(key_event(Key::End, true, false, Modifiers::NONE));
    window.step();
    assert_eq!(delay(&window), Duration::ZERO);
    wait(&mut window, 0.1);
    window.event(key_event(Key::End, false, false, Modifiers::NONE));
    wait(&mut window, 1.0);
    assert_eq!(ti(&window).pace(), Pace::Waiting);
}

#[test]
fn the_about_page_tells_about_pedrom() {
    let mut window = upright(pedrom());
    click(&mut window, "Menu");
    click(&mut window, "About");
    window
        .get_by_label("PedroM and its source")
        .click_accesskit();
    window.run_steps(30);
    assert!(says(&window, "GNU GENERAL PUBLIC LICENSE"));
    assert!(says(&window, "pedrom-src.tar.bz2"));
}

#[test]
fn pages_and_cards_fit() {
    for size in [
        (300.0, 460.0),
        (340.0, 580.0),
        (800.0, 360.0),
        (627.0, 243.0),
    ] {
        let folder = Folder::new();
        let mut window = folder.window_in(Mode::TiCalculator, size);
        window.state_mut().open_ti(b"Hello".to_vec());
        window.run_steps(3);
        let whole = Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1));
        let check = |window: &Window| {
            let texts = painted(window);
            let texts = texts.iter().filter(|(text, _)| !text.is_empty());
            for (text, place) in texts {
                assert!(whole.contains_rect(*place), "{size:?} {place} {text}");
            }
        };
        check(&window);
        window.state_mut().open_ti(titanium());
        window.run_steps(3);
        click(&mut window, "More");
        check(&window);
        click(&mut window, "Remove this calculator…");
        let texts = painted(&window).into_iter();
        let mut texts = texts.filter(|(text, _)| text.contains("will be lost"));
        let (_, text) = texts.next().unwrap();
        let yes = window.get_by_label("Remove").rect();
        assert!(!text.intersects(yes), "{size:?} {text} {yes}");
        check(&window);
    }
}

#[test]
fn pictures_of_what_is_around_it() {
    let mut all = egui_kittest::SnapshotResults::new();
    let folder = Folder::new();
    for (name, size) in [
        ("ti-start", (340.0, 580.0)),
        ("ti-start-landscape", (800.0, 360.0)),
    ] {
        let mut window = folder.window_in(Mode::TiCalculator, size);
        window.remove_cursor();
        window.run_steps(3);
        window.snapshot(name);
        all.extend_harness(&mut window);
    }
    let folder = Folder::with_pedrom();
    let mut window = folder.window();
    click(&mut window, "More");
    window.run_steps(20);
    window.snapshot("ti-menu");
    click(&mut window, "Remove this calculator…");
    window.remove_cursor();
    window.run_steps(20);
    window.snapshot("ti-question");
    all.extend_harness(&mut window);
}
