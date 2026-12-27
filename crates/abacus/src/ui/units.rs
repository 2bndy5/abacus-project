//! What only the converter shows.

use super::keypad::{Button, Label, cell};
use super::{Command, copy_menu, display, fonts, mark, theme::Colors};
use crate::math::{group_digits, shorten};
use crate::session::{Action, Quantity, Session, Unit};
use abacus_icons::icons;
use eframe::egui::{
    Align, Align2, EventFilter, FontId, Key, Modifiers, Popup, Rect, ScrollArea, Sense, Ui,
    UiBuilder, pos2, vec2,
};

/// The height of a row of the list.
pub const ROW: f32 = 24.0;

/// Shows what is converted, as the title. Returns another choice.
pub fn quantity(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    let chosen = session.pair().from.quantity();
    let name = format!("Quantity: {}", chosen.name());
    let font = fonts::semibold(19.0);
    // Currencies cannot be chosen before there is a way to get rates.
    let all = Quantity::ALL.into_iter();
    let all = all.filter(|quantity| *quantity != Quantity::Currency);
    let all: Vec<_> = all.map(|quantity| (quantity.name(), quantity)).collect();
    let (choice, _) = menu(ui, rect, ("quantity", &name), font, &all, chosen, colors);
    choice.map(|quantity| Command::Act(Action::Quantity(quantity)))
}

fn unit(
    ui: &mut Ui,
    rect: Rect,
    (side, chosen): (&str, &'static Unit),
    colors: &Colors,
) -> (Option<&'static Unit>, Rect) {
    let name = format!("{side}: {}", chosen.name());
    let units = chosen.quantity().units().iter();
    let all: Vec<_> = units.map(|unit| (unit.name(), unit)).collect();
    let font = fonts::text(15.0);
    menu(ui, rect, (side, &name), font, &all, chosen, colors)
}

/// Shows the unit of the line, and the key that swaps both. Returns what was chosen.
pub fn from(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    let (place, swap) = rect.split_left_right_at_x(rect.right() - 36.0);
    let (choice, _) = unit(ui, place, ("From", session.pair().from), colors);
    let button = Button::new(Label::Icon(icons::SWAP), "Swap units");
    let swap = Rect::from_center_size(swap.center(), vec2(34.0, 30.0));
    if button.show(ui, swap, colors).clicked() {
        return Some(Command::Act(Action::Swap));
    }
    choice.map(|unit| Command::Act(Action::From(unit)))
}

/// Shows the unit of the answer. Returns what was chosen, and the free place beside it.
pub fn to(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> (Option<Command>, Rect) {
    let (choice, button) = unit(ui, rect, ("To", session.pair().to), colors);
    let free = rect.with_min_x(button.right() + 8.0);
    let free = free.with_max_x((rect.right() - 10.0).max(free.left()));
    (choice.map(|unit| Command::Act(Action::To(unit))), free)
}

/// Shows a choice that opens all others. Returns a new choice, and where the button is.
pub(super) fn menu<T: Copy + PartialEq>(
    ui: &mut Ui,
    rect: Rect,
    (id, name): (&str, &str),
    font: FontId,
    all: &[(&'static str, T)],
    chosen: T,
    colors: &Colors,
) -> (Option<T>, Rect) {
    let text = all.iter().find(|(_, value)| *value == chosen);
    let text = text.map_or("", |(text, _)| text);
    let width = display::width(ui.ctx(), text, font.clone());
    let place = rect.with_max_x((rect.left() + width + 34.0).min(rect.right()));
    let place = place.shrink2(vec2(0.0, 2.0));
    let button = Button::new(Label::Text(""), name).id(id);
    let button = button.show(ui, place, colors);
    let painter = ui.painter();
    let left = place.left_center() + vec2(10.0, 0.0);
    painter.text(left, Align2::LEFT_CENTER, text, font, colors.text);
    let end = pos2(left.x + width + 6.0, place.center().y - 5.5).round();
    let icon = fonts::icon(11.0);
    painter.text(end, Align2::LEFT_TOP, icons::CHEVRON_DOWN, icon, colors.dim);

    let was_opened = button.clicked();
    let by_key = was_opened && button.has_focus();
    let popup = Popup::from_toggle_button_response(&button);
    let choice = popup.show(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let room = (ui.ctx().content_rect().height() - 60.0).min(400.0);
        let area = ScrollArea::vertical().max_height(room);
        area.show(ui, |ui| {
            let mut choice = None;
            let mut lines = Vec::new();
            for (text, value) in all {
                let size = vec2(230.0, 32.0);
                let (line, _) = ui.allocate_exact_size(size, Sense::hover());
                let response = Button::new(Label::Item("", text), text).show(ui, line, colors);
                if response.clicked() {
                    choice = Some(*value);
                    ui.close();
                }
                if *value == chosen {
                    mark(ui, line, colors);
                    if was_opened {
                        ui.scroll_to_rect(line, Some(Align::Center));
                    }
                }
                lines.push(response.id);
            }
            let first = all.iter().position(|(_, value)| *value == chosen);
            arrows(ui, &lines, first.unwrap_or(0), by_key);
            choice
        })
        .inner
    });
    (choice.and_then(|choice| choice.inner), place)
}

/// Moves the focus in a menu with the arrow keys.
fn arrows(ui: &Ui, lines: &[eframe::egui::Id], first: usize, by_key: bool) {
    let focused = ui.memory(|memory| memory.focused());
    let at = lines.iter().position(|line| Some(*line) == focused);
    let (up, down) = ui.input_mut(|input| {
        let mut count = |key| input.count_and_consume_key(Modifiers::NONE, key);
        (count(Key::ArrowUp), count(Key::ArrowDown))
    });
    let next = match at {
        None if by_key || up + down > 0 => first,
        None => return,
        Some(at) => (at + down).saturating_sub(up).min(lines.len() - 1),
    };
    let Some(&line) = lines.get(next) else { return };
    let keep = EventFilter {
        vertical_arrows: true,
        ..EventFilter::default()
    };
    ui.memory_mut(|memory| {
        if at != Some(next) {
            memory.request_focus(line);
        }
        memory.set_focus_lock_filter(line, keep);
    });
}

/// Shows the value in all other units. Returns the unit that was pressed.
pub fn list(
    ui: &mut Ui,
    rect: Rect,
    session: &Session,
    is_slow: bool,
    colors: &Colors,
) -> Option<Command> {
    let pair = session.pair();
    let units = pair.from.quantity().units().iter();
    let units: Vec<_> = units.filter(|u| *u != pair.from && *u != pair.to).collect();
    let converted = session.converted().filter(|_| !is_slow);
    let font = fonts::text(14.0);
    let widths = units.iter();
    let widths = widths.map(|unit| display::width(ui.ctx(), unit.symbol(), font.clone()));
    let symbols = widths.fold(24.0, f32::max);

    let mut command = None;
    let salt = pair.from.quantity().name();
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(salt));
    // The area would show a little of the next row.
    child.shrink_clip_rect(rect);
    let area = ScrollArea::vertical().auto_shrink(false);
    area.show(&mut child, |ui| {
        let rows = units.len().div_ceil(2);
        let size = vec2(ui.available_width(), ROW * rows as f32);
        let (all, _) = ui.allocate_exact_size(size, Sense::hover());
        for (index, unit) in units.iter().enumerate() {
            let place = cell(all, 2, rows, index % 2, index / 2);
            let others = converted.map(|converted| converted.others.iter());
            let value = others.and_then(|mut others| others.find(|(other, _)| other == unit));
            let number = value.map(|(_, number)| number.marked());
            let name = match &number {
                Some(number) => format!("{}: {}", unit.name(), group_digits(number)),
                None => format!("{}: no value", unit.name()),
            };
            let button = Button::new(Label::Text(""), &name).id(unit.symbol());
            let button = button.show(ui, place, colors);
            if button.clicked() {
                command = Some(Command::Act(Action::To(unit)));
            }
            if let Some((_, number)) = value
                && copy_menu(&button, colors)
            {
                command = Some(Command::CopyText(number.text.clone()));
            }
            let left = place.left_center() + vec2(10.0, 0.0);
            let painter = ui.painter();
            let (anchor, dim) = (Align2::LEFT_CENTER, colors.dim);
            painter.text(left, anchor, unit.symbol(), font.clone(), dim);
            if let Some(number) = number {
                let left = left + vec2(symbols + 8.0, 0.0);
                let room = place.right() - 4.0 - left.x;
                let fits = |text: &str| display::width(ui.ctx(), text, font.clone()) <= room;
                let text = shorten(&number, fits);
                painter.text(left, anchor, text, font.clone(), colors.text);
            }
        }
    });
    command
}
