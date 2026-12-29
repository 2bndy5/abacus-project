//! Tests for the HP calculator mode in the real window, using synthetic ROMs only.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::hp::keys;
use abacus::hp::{Hp, HpModel};
use abacus::session::Mode;
use abacus::ui::{App, SMALLEST};
use eframe::egui::{Key, Modifiers, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type Window = Harness<'static, App>;

fn window() -> Window {
    Harness::builder()
        .with_size(SMALLEST)
        .build_eframe(|cc| App::with_session(&cc.egui_ctx, Default::default()))
}

fn with_hp(model: HpModel, size: [f32; 2]) -> Window {
    // A tiny synthetic ROM filled with RTNSXM/NOPs (no proprietary code in the repo).
    let rom = vec![0x00u8; model.core().rom_bytes()];
    let hp = Hp::open(model, rom.into()).unwrap();
    Harness::builder()
        .with_size(vec2(size[0], size[1]))
        .build_eframe(move |cc| {
            let mut session = abacus::session::Session::default();
            session.act(abacus::session::Action::Mode(Mode::HpCalculator));
            App::with_session(&cc.egui_ctx, session).with_hp(hp)
        })
}

fn click(window: &mut Window, names: &[&str]) {
    for name in names {
        window.get_by_label(name).click();
        window.run_steps(2);
    }
}

fn chord(window: &mut Window, modifiers: Modifiers, key: Key) {
    window.key_press_modifiers(modifiers, key);
    window.run_steps(2);
}

#[test]
fn check_all_hp_glyphs() {
    let mut chars = std::collections::BTreeSet::new();
    for ch in [
        'α', '!', '⇆', '∂', '∫', 'Σ', 'Δ', 'ˣ', '⁻', '¹', '²', '√', 'π', 'θ', '≠', '≤', '≥', '«',
        '»', '→', '·', '−', '÷', '×', '▸', '∞', '∠', '⇧', '␣', '…', '±',
    ] {
        chars.insert(ch);
    }
    for model in HpModel::ALL {
        for key in keys::all(model) {
            for active in [
                None,
                Some(abacus::hp::Shift::Left),
                Some(abacus::hp::Shift::Right),
                Some(abacus::hp::Shift::Alpha),
            ] {
                let shown = key.shown(active);
                for face in [
                    Some(shown.large.0),
                    shown.left.map(|c| c.0),
                    shown.right.map(|c| c.0),
                ] {
                    if let Some(abacus::hp::keys::Face::Text(text)) = face {
                        chars.extend(text.chars());
                    }
                }
            }
        }
    }
    let mut window = window();
    window.run();
    window.ctx.fonts_mut(|fonts| {
        for ch in chars {
            for fam in [
                eframe::egui::FontFamily::Proportional,
                eframe::egui::FontFamily::Name("semibold".into()),
            ] {
                let id = eframe::egui::FontId::new(14.0, fam);
                let _ = fonts.layout_no_wrap(ch.to_string(), id, eframe::egui::Color32::WHITE);
            }
        }
    });
}

#[test]
fn hp_mode_opens_from_menu_and_alt_8_and_shows_download_consent() {
    let mut window = window();
    chord(&mut window, Modifiers::ALT, Key::Num8);
    assert_eq!(window.state().session().mode(), Mode::HpCalculator);
    window.get_by_label("Open a ROM…");
    window.get_by_label("Download a ROM…");

    // Choosing a model shows a consent prompt before connecting to hpcalc.org.
    click(&mut window, &["Download a ROM…", "HP 48GX (48GX R)"]);
    window.get_by_label_contains("www.hpcalc.org will see your IP address");
    click(&mut window, &["Cancel"]);
    window.get_by_label("Download a ROM…");

    // Invalid ROM shows a clear message.
    window.state_mut().open_hp(b"not a rom".to_vec());
    window.run();
    window.get_by_label_contains("not a supported HP ROM");

    // Ambiguous 512 KB ROM asks which model to use.
    window.state_mut().open_hp(vec![0u8; 512 * 1024]);
    window.run();
    window.get_by_label_contains("Which calculator is this ROM for?");
    window.get_by_label("HP 48GX");
    window.get_by_label("HP 38G");
    click(&mut window, &["HP 48GX"]);
    assert_eq!(window.state().hp().unwrap().model(), HpModel::Hp48gx);

    // Settings has HP calculator as a start mode.
    click(
        &mut window,
        &["Menu", "Settings", "Start with the HP calculator"],
    );
    assert_eq!(
        window.state().session().settings().start_mode,
        Some(Mode::HpCalculator)
    );
}

#[test]
fn every_model_shows_its_keys_and_shifts() {
    for model in HpModel::ALL {
        let mut window = with_hp(model, [340.0, 620.0]);
        for key in keys::all(model) {
            let name = key.name();
            assert!(
                window.query_by_label(name).is_some(),
                "{model}: missing button '{name}'"
            );
        }

        // Holding Left Shift / Shift dynamically swaps primary key labels.
        let shift_label = if model.is_single_shift() {
            "Shift"
        } else {
            "Left shift"
        };
        let shift_rect = window.get_by_label(shift_label).rect();
        window.hover_at(shift_rect.center());
        window.event(eframe::egui::Event::PointerButton {
            pos: shift_rect.center(),
            button: eframe::egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        window.run_steps(2);
        assert_eq!(
            window.state().hp().unwrap().active(),
            Some(abacus::hp::Shift::Left)
        );
        window.event(eframe::egui::Event::PointerButton {
            pos: shift_rect.center(),
            button: eframe::egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        window.run_steps(2);
        assert_eq!(window.state().hp().unwrap().active(), None);
        // Move off pointer cleanly.
        window.hover_at(pos2(0.0, 0.0));
    }
}

#[test]
fn the_title_switches_hp_models_and_restores_the_snapshot() {
    let mut window = with_hp(HpModel::Hp48gx, [340.0, 620.0]);
    window.run_steps(3);

    window.get_by_label("Calculator model: HP 48GX").click();
    window.run_steps(2);
    window.get_by_label("HP 49G").click();
    window.run_steps(2);
    assert!(window.state().hp().is_none());
    assert_eq!(
        window.state().session().settings().hp_model.as_deref(),
        Some("49g")
    );

    window.get_by_label("Calculator model: HP 49G").click();
    window.run_steps(2);
    window.get_by_label("HP 48GX").click();
    window.run_steps(2);
    assert_eq!(window.state().hp().unwrap().model(), HpModel::Hp48gx);
}

#[test]
fn the_39g_and_40g_share_one_model_choice() {
    let mut window = with_hp(HpModel::Hp40g, [340.0, 620.0]);
    window.get_by_label("Calculator model: HP 39G/40G").click();
    window.run_steps(2);
    window.get_by_label("HP 39G/40G");
    assert!(window.query_by_label("HP 40G").is_none());
    assert!(window.query_by_label("HP 39G").is_none());
}

/// Renders HP calculator pictures for visual inspection (skipped by CI like `window.rs`).
#[test]
fn pictures() {
    let cases = [
        ("hp-48gx-dark", HpModel::Hp48gx, [340.0, 620.0], true),
        ("hp-48gx-light", HpModel::Hp48gx, [340.0, 620.0], false),
        ("hp-48gx-wide-dark", HpModel::Hp48gx, [720.0, 500.0], true),
        ("hp-49g-dark", HpModel::Hp49g, [340.0, 620.0], true),
        ("hp-49g-wide-dark", HpModel::Hp49g, [720.0, 500.0], true),
        ("hp-38g-dark", HpModel::Hp38g, [340.0, 620.0], true),
        ("hp-39g-dark", HpModel::Hp39g, [340.0, 620.0], true),
    ];
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, model, size, is_dark) in cases {
        let rom = vec![0x00u8; model.core().rom_bytes()];
        let hp = Hp::open(model, rom.into()).unwrap();
        let mut window = Harness::builder()
            .with_size(vec2(size[0], size[1]))
            .build_eframe(move |cc| {
                let mut session = abacus::session::Session::default();
                let settings = abacus::session::Settings {
                    theme: if is_dark {
                        abacus::session::Theme::Dark
                    } else {
                        abacus::session::Theme::Light
                    },
                    ..Default::default()
                };
                session.act(abacus::session::Action::Change(settings));
                session.act(abacus::session::Action::Mode(Mode::HpCalculator));
                App::with_session(&cc.egui_ctx, session).with_hp(hp)
            });
        window.run_steps(2);
        results.add(window.try_snapshot(name));
    }
}
