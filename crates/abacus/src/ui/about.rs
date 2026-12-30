//! The about page.

use super::{fonts, theme::Colors};
use eframe::egui::{CollapsingHeader, Margin, Rect, RichText, ScrollArea, Ui, UiBuilder};

const LIBRARIES: &str = include_str!("../../assets/libraries.txt");
const TEXTS: &str = include_str!("../../assets/library-licenses.txt");
const PEDROM: &str = include_str!("../../assets/pedrom/pedrom.txt");
const PEDROM_SOURCE: &str = "\
Its source comes with the source of Abacus: https://github.com/2bndy5/abacus-project, in the folder \
crates/abacus/assets/pedrom, as pedrom-src.tar.bz2.\n\n";
const SELAWIK: &str = include_str!("../../assets/selawik-license.txt");
const FUNDING: &str = include_str!("../../../../.github/FUNDING.yml");

/// Draws the about page.
pub fn show(ui: &mut Ui, rect: Rect, colors: &Colors) {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("about"));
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
                .show(ui, |ui| fill(ui, colors));
        });
}

fn fill(ui: &mut Ui, colors: &Colors) {
    let text = |text: &str| {
        RichText::new(text)
            .font(fonts::text(13.0))
            .color(colors.dim)
    };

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

    ui.add_space(14.0);
    ui.hyperlink_to(
        RichText::new("Source code").font(fonts::text(13.0)),
        "https://github.com/2bndy5/abacus-project",
    );

    title(ui, "Fund");
    for (name, url) in funding() {
        ui.hyperlink_to(RichText::new(name).font(fonts::text(13.0)), url);
    }

    title(ui, "Licenses");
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

fn funding() -> Vec<(&'static str, String)> {
    let mut links = Vec::new();
    for line in FUNDING.lines() {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        let value = value.split('#').next().unwrap_or("").trim();
        if value.is_empty() {
            continue;
        }
        match name {
            "github" => links.push((
                "GitHub Sponsors",
                format!("https://github.com/sponsors/{value}"),
            )),
            "custom" => {
                for url in custom_urls(value) {
                    let name = if url.contains("paypal") {
                        "PayPal"
                    } else {
                        "Sponsor"
                    };
                    links.push((name, url));
                }
            }
            _ => {}
        }
    }
    links
}

fn custom_urls(value: &str) -> Vec<String> {
    let value = value.trim().trim_start_matches('[').trim_end_matches(']');
    value
        .split(',')
        .filter_map(|url| {
            let url = url.trim().trim_matches('"').trim_matches('\'');
            (!url.is_empty()).then(|| url.to_owned())
        })
        .collect()
}
