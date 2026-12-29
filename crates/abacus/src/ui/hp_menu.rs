//! The menu of the HP calculator, the page without one, and the cards over its screen.

use super::hp_mode::HpCommand;
use super::keypad::{Button, Kind, Label};
use super::theme::Colors;
use super::{Command, cell, fonts, item_height, mark};
use crate::hp::HpModel;
use crate::hp::roms;
use crate::session::{Action, HP_SPEEDS, Settings};
use abacus_icons::icons;
use eframe::egui::{
    Align, Align2, Layout, Popup, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder, vec2,
};

const MODELS: [(&str, HpModel); 5] = [
    ("HP 48GX", HpModel::Hp48gx),
    ("HP 48SX", HpModel::Hp48sx),
    ("HP 38G", HpModel::Hp38g),
    ("HP 49G", HpModel::Hp49g),
    ("HP 39G/40G", HpModel::Hp39g),
];

/// Shows the selected HP model as a menu in the app bar.
pub fn model(ui: &mut Ui, place: Rect, selected: HpModel, colors: &Colors) -> Option<Command> {
    let name = format!("Calculator model: {}", selected.title());
    let selected = if selected == HpModel::Hp40g {
        HpModel::Hp39g
    } else {
        selected
    };
    let (choice, _) = super::units::menu(
        ui,
        place,
        ("hp-model", &name),
        fonts::semibold(19.0),
        &MODELS,
        selected,
        colors,
    );
    choice.map(|model| Command::Hp(HpCommand::Select(model)))
}

fn item(ui: &mut Ui, name: &str, is_marked: bool, colors: &Colors) -> bool {
    let height = item_height(ui, HP_SPEEDS.len() + 4);
    let (place, _) = ui.allocate_exact_size(vec2(220.0, height), Sense::hover());
    let button = Button::new(Label::Item("", name), name);
    let is_chosen = button.show(ui, place, colors).clicked();
    if is_marked {
        mark(ui, place, colors);
    }
    if is_chosen {
        ui.close();
    }
    is_chosen
}

/// The `⋯` menu button of an active HP calculator.
pub fn more(ui: &mut Ui, place: Rect, settings: &Settings, colors: &Colors) -> Option<Command> {
    let button = Button::new(Label::Icon(icons::MORE), "More");
    let button = button.show(ui, place, colors);
    let mut command = None;
    Popup::from_toggle_button_response(&button).show(|ui| {
        if item(ui, "Open a ROM…", false, colors) {
            command = Some(Command::Hp(HpCommand::Pick));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let download = Button::new(Label::Item("", "Download a ROM…"), "Download a ROM…");
            let height = item_height(ui, HP_SPEEDS.len() + 4);
            let (place, _) = ui.allocate_exact_size(vec2(220.0, height), Sense::hover());
            let response = download.show(ui, place, colors);
            Popup::from_toggle_button_response(&response).show(|ui| {
                for model in HpModel::MENU {
                    if item(ui, model.title(), false, colors) {
                        command = Some(Command::Hp(HpCommand::AskDownload(model)));
                    }
                }
            });
        }
        for speed in HP_SPEEDS {
            let name = if speed == 1 {
                "Real speed".into()
            } else {
                format!("{speed} times as fast")
            };
            if item(ui, &name, speed == settings.hp_speed, colors) {
                let settings = Settings {
                    hp_speed: speed,
                    ..settings.clone()
                };
                command = Some(Command::Act(Action::Change(settings)));
            }
        }
        if item(ui, "Reset…", false, colors) {
            command = Some(Command::Hp(HpCommand::Reset));
        }
        if item(ui, "Remove this calculator…", false, colors) {
            command = Some(Command::Hp(HpCommand::Remove));
        }
    });
    command
}

/// The page shown when no HP ROM is loaded.
pub fn start(
    ui: &mut Ui,
    rect: Rect,
    message: Option<&str>,
    is_downloading: bool,
    confirm_download: Option<HpModel>,
    colors: &Colors,
) -> Option<Command> {
    let (most, space) = if rect.height() < 270.0 {
        (600.0, 4.0)
    } else {
        (380.0, 8.0)
    };
    let width = (rect.width() - 24.0).min(most);
    let place = Align2::CENTER_TOP.align_size_within_rect(vec2(width, rect.height()), rect);
    let mut command = None;

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let layout = Layout::top_down(Align::Min);
        let mut child = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
        let ui = &mut child;
        let text = |ui: &mut Ui, text: &str, color| {
            ui.label(RichText::new(text).font(fonts::text(14.0)).color(color));
            ui.add_space(space);
        };
        let button = |ui: &mut Ui, name: &str, kind, enabled: bool| {
            let (place, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
            let response = Button::new(Label::Text(name), name)
                .kind(kind)
                .on(enabled)
                .size(14.0)
                .show(ui, place, colors);
            ui.add_space(space);
            response
        };
        ui.add_space(space);
        if let Some(model) = confirm_download {
            let known = roms::known_for(model);
            text(
                ui,
                &format!(
                    "Download the official {} ROM ({}) from hpcalc.org?\n\n{}\n\n\
                         The file is HP's copyrighted software, hosted by hpcalc.org with HP's \
                         permission for emulator use. www.hpcalc.org will see your IP address.",
                    model.title(),
                    known.revision,
                    known.url
                ),
                colors.text,
            );
            let (row, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
            let yes = Button::new(Label::Text("Download"), "Download")
                .kind(Kind::Accent)
                .size(14.0)
                .show(ui, cell(row, 2, 1, 0, 0), colors);
            let cancel = Button::new(Label::Text("Cancel"), "Cancel")
                .kind(Kind::Other)
                .size(14.0)
                .show(ui, cell(row, 2, 1, 1, 0), colors);
            if yes.clicked() {
                command = Some(HpCommand::Download(model));
            } else if cancel.clicked() {
                command = Some(HpCommand::Answer(false));
            }
            return;
        }
        if let Some(message) = message {
            text(ui, message, colors.text);
        }
        text(
            ui,
            "This runs a real HP 48SX, 48GX, 38G, 49G or 39G/40G. Open a ROM file or zip \
                 archive, or drop it here.",
            colors.dim,
        );
        if button(ui, "Open a ROM…", Kind::Accent, !is_downloading).clicked() {
            command = Some(HpCommand::Pick);
        }
        ui.add_space(space);
        text(
            ui,
            "Official ROM updates are hosted by hpcalc.org with HP's permission for use with \
                 emulators.",
            colors.dim,
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            let label = if is_downloading {
                "Downloading…"
            } else {
                "Download a ROM…"
            };
            let picker = button(ui, label, Kind::Other, !is_downloading);
            if !is_downloading {
                Popup::from_toggle_button_response(&picker).show(|ui| {
                    for model in HpModel::MENU {
                        let known = roms::known_for(model);
                        let name = format!("{} ({})", model.title(), known.revision);
                        if item(ui, &name, false, colors) {
                            command = Some(HpCommand::AskDownload(model));
                        }
                    }
                });
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            for model in HpModel::ALL {
                let known = roms::known_for(model);
                let label = format!("{} ({}) on hpcalc.org", model.title(), known.revision);
                ui.hyperlink_to(RichText::new(label).font(fonts::text(13.0)), known.page);
            }
        }
    });
    command.map(Command::Hp)
}

/// Draws a text with buttons over the calculator's screen.
pub fn card(
    ui: &mut Ui,
    screen: Rect,
    text: &str,
    buttons: &[(&str, HpCommand)],
    colors: &Colors,
) -> Option<HpCommand> {
    let place = screen.shrink(6.0);
    ui.painter().rect_filled(place, 6.0, colors.background);
    let inside = place.shrink(10.0);
    let (above, row) = inside.split_top_bottom_at_y(inside.bottom() - 34.0);
    let font = fonts::text(14.0);
    let lines = ui
        .painter()
        .layout(text.into(), font, colors.text, above.width());
    let _ = ui.put(above, eframe::egui::Label::new(lines));
    let mut command = None;
    let count = buttons.len();
    for (index, &(name, answer)) in buttons.iter().enumerate() {
        let place = cell(row, count, 1, index, 0);
        let kind = if index == 0 {
            Kind::Accent
        } else {
            Kind::Other
        };
        let button = Button::new(Label::Text(name), name).kind(kind).size(14.0);
        let response = button.show(ui, place, colors);
        let is_new = ui.ctx().memory(|memory| memory.focused()).is_none();
        if count > 1 && index == count - 1 && is_new {
            response.request_focus();
        }
        if response.clicked() {
            command = Some(answer);
        }
    }
    command
}
