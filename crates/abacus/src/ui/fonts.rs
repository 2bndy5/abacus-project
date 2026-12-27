//! The fonts of the window.

use eframe::egui::{Context, FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

const REGULAR: &[u8] = include_bytes!("../../assets/selawik-regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/selawik-semibold.ttf");

/// Ordinary text.
pub fn text(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Titles and answers.
pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Our icons.
pub fn icon(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// Gives the fonts to egui.
pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("regular", REGULAR),
        ("regular signs", abacus_icons::SIGNS_REGULAR),
        ("semibold", SEMIBOLD),
        ("semibold signs", abacus_icons::SIGNS_SEMIBOLD),
        ("icons", abacus_icons::FONT),
    ] {
        let data = Arc::new(FontData::from_static(data));
        fonts.font_data.insert(name.into(), data);
    }
    // egui's own fonts come last, for characters from elsewhere that get pasted.
    let others = fonts.families.get(&FontFamily::Proportional).cloned();
    let others = others.unwrap_or_default();
    let family = |first: &[&str]| {
        let first = first.iter().map(|name| name.to_string());
        first.chain(others.iter().cloned()).collect::<Vec<_>>()
    };
    // A text can name a key by its icon.
    let regular = family(&["regular", "regular signs", "icons"]);
    let semibold = family(&["semibold", "semibold signs"]);
    let icons = family(&["icons"]);
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold);
    fonts
        .families
        .insert(FontFamily::Name("icons".into()), icons);
    ctx.set_fonts(fonts);
}
