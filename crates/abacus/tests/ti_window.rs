//! The TI calculator in the window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{Action, Mode, Session, Settings, Theme};
use abacus::ti::{Ti, keys};
use abacus::ui::App;
use eframe::egui::{
    Context, Event, FontFamily, FontId, Key, Modifiers, PointerButton, Pos2, Rect, Shape,
    TouchDeviceId, TouchId, TouchPhase, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::sync::OnceLock;
use ti_emu_m68k::{CalculatorModel, KeyMask, Modifier};

type Window = Harness<'static, App>;

/// PedroM, started and waiting.
fn pedrom() -> Ti {
    static STATE: OnceLock<Vec<u8>> = OnceLock::new();
    let state = STATE.get_or_init(|| {
        let mut ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        ti.run(5.0, || true);
        for character in "12+34*5".chars() {
            ti.type_character(character);
        }
        ti.tap(KeyMask::ENTER);
        ti.run(3.0, || true);
        ti.state()
    });
    let mut ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
    ti.load(state).unwrap();
    ti.run(0.1, || true);
    ti
}

/// PedroM with a modifier that is active.
fn pedrom_with(modifier: Option<Modifier>) -> Ti {
    let mut ti = pedrom();
    let keys: &[KeyMask] = match modifier {
        None => &[],
        Some(Modifier::Second) => &[KeyMask::SECOND],
        Some(Modifier::Diamond) => &[KeyMask::DIAMOND],
        Some(Modifier::Shift) => &[KeyMask::SHIFT],
        Some(Modifier::Alpha) => &[KeyMask::ALPHA],
        Some(Modifier::AlphaLock) => &[KeyMask::ALPHA, KeyMask::ALPHA],
        Some(Modifier::CapitalLock) => &[KeyMask::SHIFT, KeyMask::ALPHA],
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
    let mut window = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_os(eframe::egui::os::OperatingSystem::Windows)
        .with_step_dt(0.01)
        .build_eframe(move |cc| {
            let mut session = Session::default();
            let settings = Settings {
                theme,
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
    for key in keys::all() {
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
        for ((key, now), before) in keys::all().zip(now).zip(&at_rest) {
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
    for size in [(300.0, 460.0), (340.0, 580.0), (800.0, 360.0)] {
        for modifier in EVERY {
            let window = window_with(pedrom_with(modifier), size, Theme::Dark);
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
            assert!(on_keys > 120, "{on_keys}");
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
            for key in keys::all() {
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
#[test]
fn pictures_of_the_ti_calculator() {
    let mut all = egui_kittest::SnapshotResults::new();
    let mut take = |ti, size, theme, name: &str| {
        let mut window = window_with(ti, size, theme);
        window.snapshot(format!("ti-{name}"));
        all.extend_harness(&mut window);
    };
    let upright = (340.0, 580.0);
    take(pedrom(), upright, Theme::Dark, "dark");
    take(pedrom(), upright, Theme::Light, "light");
    for modifier in EVERY.into_iter().flatten() {
        let name = format!("{modifier:?}").to_lowercase();
        take(pedrom_with(Some(modifier)), upright, Theme::Dark, &name);
    }
    let second = || pedrom_with(Some(Modifier::Second));
    take(second(), upright, Theme::Light, "second-light");
    take(pedrom(), (800.0, 360.0), Theme::Dark, "landscape");
    take(second(), (300.0, 460.0), Theme::Dark, "smallest");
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
    let rows = ti.screen().pixels().chunks(160).take(90);
    let rows = rows.map(|row| row.iter().map(|&pixel| pixel != 0).collect::<Vec<_>>());
    let is_cursor = |row: &Vec<bool>| row.iter().filter(|&&is_dark| is_dark).count() == 6;
    let rows = rows.map(|row| {
        if is_cursor(&row) {
            vec![false; 160]
        } else {
            row
        }
    });
    rows.collect()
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
    for (key, is_wanted) in [(Key::Num1, true), (Key::Num6, false)] {
        window.key_press_modifiers(Modifiers::ALT, key);
        window.run_steps(5);
        assert_eq!(wants(&window), is_wanted);
    }
}
