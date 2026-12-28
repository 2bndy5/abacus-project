//! The page of settings.

use super::keypad::{Button, Label, cell};
use super::{Command, display, fonts, theme::Colors};
use crate::session::{Action, DIGITS, Fetching, Mode, Settings, Source, Theme};
use eframe::egui::{
    CollapsingHeader, Margin, Rect, RichText, ScrollArea, Sense, Slider, Ui, UiBuilder, vec2,
};

/// The accent colors, with their names.
const ACCENTS: [(&str, [u8; 3]); 8] = [
    ("Accent: blue", [0, 95, 184]),
    ("Accent: teal", [0, 120, 130]),
    ("Accent: green", [16, 124, 16]),
    ("Accent: orange", [202, 80, 16]),
    ("Accent: red", [196, 43, 28]),
    ("Accent: pink", [191, 0, 119]),
    ("Accent: purple", [116, 77, 169]),
    ("Accent: gray", [93, 90, 88]),
];

const LIBRARIES: &str = include_str!("../../assets/libraries.txt");
const TEXTS: &str = include_str!("../../assets/library-licenses.txt");
const PEDROM: &str = include_str!("../../assets/pedrom/pedrom.txt");
const PEDROM_SOURCE: &str = "\
Its source comes with the source of Abacus: https://github.com/2bndy5/abacus-project, in the folder \
crates/abacus/assets/pedrom, as pedrom-src.tar.bz2.\n\n";
const SELAWIK: &str = include_str!("../../assets/selawik-license.txt");

/// Draws the settings. Returns what was changed.
pub fn show(ui: &mut Ui, rect: Rect, settings: &Settings, colors: &Colors) -> Option<Command> {
    let mut new = settings.clone();
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("settings"));
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(&mut child, |ui| {
            let margin = Margin {
                left: 12,
                right: 14,
                top: 0,
                bottom: 12,
            };
            eframe::egui::Frame::NONE
                .inner_margin(margin)
                .show(ui, |ui| {
                    fill(ui, &mut new, colors);
                });
        });
    (new != *settings).then_some(Command::Act(Action::Change(new)))
}

fn fill(ui: &mut Ui, new: &mut Settings, colors: &Colors) {
    title(ui, "Theme");
    let themes = [
        ("System", "System", Theme::System),
        ("Light", "Light", Theme::Light),
        ("Dark", "Dark", Theme::Dark),
    ];
    choices(ui, &mut new.theme, &themes, themes.len(), colors);

    title(ui, "Accent color");
    let (place, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
    for (column, (name, accent)) in ACCENTS.into_iter().enumerate() {
        let button = Button::new(Label::Swatch(accent), name).chosen(new.accent == accent);
        let place = cell(place, ACCENTS.len(), 1, column, 0);
        if button.show(ui, place, colors).clicked() {
            new.accent = accent;
        }
    }

    title(ui, "Mode at the start");
    let modes = [
        ("Last used", "Start in the last used mode", None),
        ("Standard", "Start in standard mode", Some(Mode::Standard)),
        (
            "Scientific",
            "Start in scientific mode",
            Some(Mode::Scientific),
        ),
        (
            "Programmer",
            "Start in programmer mode",
            Some(Mode::Programmer),
        ),
        (
            "Converter",
            "Start in converter mode",
            Some(Mode::Converter),
        ),
        ("Graphing", "Start in graphing mode", Some(Mode::Graphing)),
        (
            "TI calculator",
            "Start with the TI calculator",
            Some(Mode::TiCalculator),
        ),
        (
            "HP calculator",
            "Start with the HP calculator",
            Some(Mode::HpCalculator),
        ),
        ("Date", "Start with the date calculator", Some(Mode::Date)),
    ];
    choices(ui, &mut new.start_mode, &modes, 3, colors);

    ui.add_space(14.0);
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new("Digits").font(fonts::semibold(15.0)));
        ui.spacing_mut().slider_width = (ui.available_width() - 44.0).max(60.0);
        let slider = Slider::new(&mut new.digits, DIGITS).show_value(false);
        ui.add(slider).labelled_by(label.id);
        ui.label(RichText::new(new.digits.to_string()).font(fonts::text(15.0)));
    });

    title(ui, "Entries in the history");
    let limits = [
        ("0", "Keep no entries", 0),
        ("50", "Keep 50 entries", 50),
        ("200", "Keep 200 entries", 200),
        ("1000", "Keep 1000 entries", 1000),
    ];
    choices(ui, &mut new.history_limit, &limits, limits.len(), colors);

    let text = |text: &str| {
        RichText::new(text)
            .font(fonts::text(13.0))
            .color(colors.dim)
    };
    title(ui, "Get exchange rates");
    let times = [
        ("Daily", "Get exchange rates daily", Fetching::Daily),
        (
            "Only when I press",
            "Get exchange rates only when I press",
            Fetching::ByHand,
        ),
        ("Never", "Never get exchange rates", Fetching::Never),
    ];
    choices(ui, &mut new.fetching, &times, times.len(), colors);
    // With only one source, there is nothing to choose.
    if Source::AVAILABLE.len() > 1 {
        title(ui, "Source of exchange rates");
        let sources = Source::AVAILABLE.iter().map(|source| match source {
            Source::CentralBank => ("European Central Bank", "European Central Bank", *source),
            Source::Frankfurter => ("Frankfurter", "Frankfurter", *source),
        });
        let sources: Vec<_> = sources.collect();
        choices(ui, &mut new.source, &sources, sources.len(), colors);
    }
    ui.add_space(4.0);
    for source in Source::AVAILABLE {
        ui.label(text(match source {
            Source::CentralBank => {
                "European Central Bank: www.ecb.europa.eu, which sees your IP address."
            }
            Source::Frankfurter => {
                "Frankfurter: api.frankfurter.dev. Passes on the rates of the European Central Bank. The web version \
                 always uses it. Its traffic goes through Cloudflare, which sees your IP address."
            }
        }));
    }
    ui.label(text(
        "Rates are only for information, as the bank says itself.",
    ));

    title(ui, "About");
    let version = env!("CARGO_PKG_VERSION");
    let license = env!("CARGO_PKG_LICENSE");
    ui.label(text(&format!(
        "Abacus {version}. Free software: {license}."
    )));
    ui.label(text(
        "Icons and the signs −, √, π, θ, →, ′ and ″: drawn for Abacus, same license.",
    ));
    ui.label(text("Text: Selawik, SIL Open Font License 1.1."));
    ui.label(text(
        "PedroM, a system for TI calculators: GNU General Public License, version 2 or later.",
    ));
    let pedrom = [PEDROM_SOURCE, PEDROM].concat();
    for (name, content) in [
        ("License of Selawik", SELAWIK),
        ("PedroM and its source", &pedrom),
        ("Libraries and their licenses", LIBRARIES),
        ("Full texts of their licenses", TEXTS),
    ] {
        let header = RichText::new(name).font(fonts::text(13.0));
        CollapsingHeader::new(header).show(ui, |ui| ui.label(text(content)));
    }
}

fn title(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.label(RichText::new(text).font(fonts::semibold(15.0)));
    ui.add_space(4.0);
}

/// Rows of choices, each with its text, name and value.
fn choices<T: PartialEq + Copy>(
    ui: &mut Ui,
    chosen: &mut T,
    all: &[(&str, &str, T)],
    columns: usize,
    colors: &Colors,
) {
    let rows = all.len().div_ceil(columns);
    let size = vec2(ui.available_width(), 34.0 * rows as f32 - 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    // All get the size that the longest text needs.
    let room = cell(rect, columns, rows, 0, 0).width() - 8.0;
    let widths = all.iter();
    let widths = widths.map(|(text, ..)| display::width(ui.ctx(), text, fonts::text(14.0)));
    let widest = widths.fold(1.0, f32::max);
    let size = (2.0 * 14.0 * room / widest).floor() / 2.0;
    for (index, (text, name, value)) in all.iter().enumerate() {
        let button = Button::new(Label::Text(text), name).chosen(chosen == value);
        let place = cell(rect, columns, rows, index % columns, index / columns);
        if button
            .size(size.min(14.0))
            .show(ui, place, colors)
            .clicked()
        {
            *chosen = *value;
        }
    }
}
