//! The menu of the TI calculator, the page without one, and the cards over its screen.

use super::keypad::{Button, Kind, Label};
use super::theme::Colors;
use super::ti_mode::TiCommand;
use super::{Command, cell, fonts, item_height, mark};
use crate::session::{Action, Settings, TI_SPEEDS};
use abacus_icons::icons;
use eframe::egui::{Align, Align2, Layout, Popup, Rect, RichText, Sense, Ui, UiBuilder, vec2};
use ti_emu_m68k::CalculatorModel;

/// The models that PedroM is there for.
const MODELS: [(&str, CalculatorModel); 4] = [
    ("TI-89", CalculatorModel::Ti89),
    ("TI-89 Titanium", CalculatorModel::Ti89Ti),
    ("TI-92 Plus", CalculatorModel::Ti92Plus),
    ("Voyage 200", CalculatorModel::TiV200),
];

/// Shows the selected TI model as a menu in the app bar.
pub fn model(
    ui: &mut Ui,
    place: Rect,
    selected: CalculatorModel,
    colors: &Colors,
) -> Option<Command> {
    let name = format!("Calculator model: {selected}");
    let (choice, _) = super::units::menu(
        ui,
        place,
        ("ti-model", &name),
        fonts::semibold(19.0),
        &MODELS,
        selected,
        colors,
    );
    choice.map(|model| Command::Ti(TiCommand::Select(model)))
}

/// An item of a menu. Returns whether it was chosen.
fn item(ui: &mut Ui, name: &str, is_marked: bool, colors: &Colors) -> bool {
    // As if it were in the longest menu.
    let height = item_height(ui, TI_SPEEDS.len() + 3);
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

/// The button with the menu of a calculator.
pub fn more(ui: &mut Ui, place: Rect, settings: &Settings, colors: &Colors) -> Option<Command> {
    let button = Button::new(Label::Icon(icons::MORE), "More");
    let button = button.show(ui, place, colors);
    let mut command = None;
    Popup::from_toggle_button_response(&button).show(|ui| {
        if item(ui, "Open a ROM…", false, colors) {
            command = Some(Command::Ti(TiCommand::Pick));
        }
        for speed in TI_SPEEDS {
            let name = if speed == 1 {
                "Real speed".into()
            } else {
                format!("{speed} times as fast")
            };
            if item(ui, &name, speed == settings.ti_speed, colors) {
                let settings = Settings {
                    ti_speed: speed,
                    ..settings.clone()
                };
                command = Some(Command::Act(Action::Change(settings)));
            }
        }
        if item(ui, "Reset…", false, colors) {
            command = Some(Command::Ti(TiCommand::Reset));
        }
        if item(ui, "Remove this calculator…", false, colors) {
            command = Some(Command::Ti(TiCommand::Remove));
        }
    });
    command
}

/// The page without a calculator.
pub fn start(ui: &mut Ui, rect: Rect, message: Option<&str>, colors: &Colors) -> Option<Command> {
    // In a low window, longer lines and less space leave room for both buttons.
    let (most, space) = if rect.height() < 270.0 {
        (600.0, 2.0)
    } else {
        (380.0, 8.0)
    };
    let width = (rect.width() - 24.0).min(most);
    let place = Align2::CENTER_TOP.align_size_within_rect(vec2(width, rect.height()), rect);
    let layout = Layout::top_down(Align::Min);
    let mut child = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
    let ui = &mut child;
    let text = |ui: &mut Ui, text: &str, color| {
        ui.label(RichText::new(text).font(fonts::text(14.0)).color(color));
        ui.add_space(space);
    };
    let button = |ui: &mut Ui, name: &str, kind| {
        let (place, _) = ui.allocate_exact_size(vec2(width, 36.0), Sense::hover());
        let response = Button::new(Label::Text(name), name)
            .kind(kind)
            .size(14.0)
            .show(ui, place, colors);
        ui.add_space(space);
        response
    };
    let mut command = None;
    ui.add_space(space);
    if let Some(message) = message {
        text(ui, message, colors.text);
    }
    text(
        ui,
        "This runs a real TI-89, TI-89 Titanium, TI-92 Plus or Voyage 200. It needs the ROM of your \
         own calculator, or an upgrade of its system. You can also drop the file here.",
        colors.dim,
    );
    if button(ui, "Open a ROM…", Kind::Accent).clicked() {
        command = Some(TiCommand::Pick);
    }
    ui.add_space(space);
    text(
        ui,
        "PedroM is a free system that comes with Abacus. It has a command line, but not the menus \
         and the algebra of TI.",
        colors.dim,
    );
    let pedrom = button(ui, "Try PedroM", Kind::Other);
    Popup::from_toggle_button_response(&pedrom).show(|ui| {
        for (name, model) in MODELS {
            if item(ui, name, false, colors) {
                command = Some(TiCommand::Pedrom(model));
            }
        }
    });
    command.map(Command::Ti)
}

/// Draws a text with its answers over the calculator's screen. Returns the chosen answer.
pub fn card(
    ui: &mut Ui,
    screen: Rect,
    text: &str,
    buttons: &[(&str, TiCommand)],
    colors: &Colors,
) -> Option<TiCommand> {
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
        // Without a mouse, the harmless answer is the nearest.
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
