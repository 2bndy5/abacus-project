//! The TI calculator in the window.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::session::{Action, Mode, Session, Settings, Theme};
use abacus::ti::{Ti, keys};
use abacus::ui::App;
use eframe::egui::{Context, FontFamily, FontId, Rect, Shape, vec2};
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
