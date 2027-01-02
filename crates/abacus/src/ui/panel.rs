//! The lists of finished lines, stored values and names of the user.

use super::complete::cut;
use super::keypad::{Button, Label, cell};
use super::{Command, display, fonts, square, theme::Colors, words};
use crate::session::{Action, Answer, Entry, ExactEntry, MemoryKey, Mode, Note, Session};
use abacus_icons::icons;
use eframe::egui::{Align2, Rect, ScrollArea, Ui, UiBuilder, pos2, vec2};

/// Which list is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    /// The finished lines.
    #[default]
    History,
    /// The stored values.
    Memory,
    /// The variables and functions of the user.
    Names,
}

/// The lists that a mode has, with their names.
fn lists(mode: Mode) -> &'static [(&'static str, Panel)] {
    let all = &[
        ("History", Panel::History),
        ("Memory", Panel::Memory),
        ("Names", Panel::Names),
    ];
    match mode {
        Mode::Programmer => &all[..2],
        _ => all,
    }
}

/// The list that is shown in a mode, if `chosen` was the last one.
fn shown_in(mode: Mode, chosen: Panel) -> Panel {
    let is_there = lists(mode).iter().any(|(_, panel)| *panel == chosen);
    if is_there { chosen } else { Panel::default() }
}

/// Draws a list. Returns what was pressed.
pub fn show(
    ui: &mut Ui,
    rect: Rect,
    panel: Panel,
    session: &Session,
    colors: &Colors,
) -> Option<Command> {
    let panel = shown_in(session.mode(), panel);
    let (count, height, nothing) = match panel {
        Panel::History => (session.history().len(), 74.0, "There is no history yet"),
        Panel::Memory => (
            if session.mode() == Mode::Programmer {
                session.words().memory().len()
            } else {
                session.memory().len()
            },
            82.0,
            "There is nothing in the memory",
        ),
        Panel::Names => (session.own().len(), 44.0, "There are no names yet"),
    };
    if count == 0 {
        let place = rect.left_top() + vec2(12.0, 14.0);
        display::label(ui, place, nothing, colors.dim);
        return None;
    }
    let mut command = None;
    let mut list = rect;
    if panel == Panel::History {
        list.max.y -= 36.0;
        let corner = pos2(rect.right() - 36.0, rect.bottom() - 34.0);
        let place = Rect::from_min_size(corner, vec2(34.0, 32.0));
        let button = Button::new(Label::Icon(icons::DELETE), "Clear history");
        if button.show(ui, place, colors).clicked() {
            command = Some(Command::Act(Action::ClearHistory));
        }
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt(nothing));
    child.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let area = ScrollArea::vertical().auto_shrink(false);
    area.show_rows(&mut child, height, count, |ui, rows| {
        for row in rows {
            let size = vec2(ui.available_width(), height);
            let (_, place) = ui.allocate_space(size);
            let pressed = ui.push_id(row, |ui| match panel {
                // The newest comes first.
                Panel::History => entry(ui, place, session, count - 1 - row, colors),
                Panel::Memory => value(ui, place, session, row, colors),
                Panel::Names => name(ui, place, session, row, colors),
            });
            command = pressed.inner.or(command.take());
        }
    });
    command
}

/// The answer of an entry. In the converter, that is the converted one.
fn shown(entry: &ExactEntry) -> &Answer {
    let converted = entry.converted.as_ref();
    converted.map_or(&entry.answer, |converted| &converted.1)
}

fn entry(
    ui: &mut Ui,
    rect: Rect,
    session: &Session,
    index: usize,
    colors: &Colors,
) -> Option<Command> {
    let entry = session.history().get(index)?;
    let line = display::shown_as(entry.line());
    let answer = match entry {
        Entry::Exact(entry) => display::main_name(shown(entry)),
        Entry::Word(entry) => words::grouped(entry.answer.word, entry.base),
    };
    let tag = match entry {
        Entry::Exact(entry) => entry
            .converted
            .as_ref()
            .map_or_else(String::new, |converted| {
                let pair = converted.0;
                let units = format!("{} → {}", pair.from.symbol(), pair.to.symbol());
                match entry.rates {
                    Some(rates) => format!("{units}, {}", rates.day.short()),
                    None => units,
                }
            }),
        Entry::Word(entry) => {
            let tag = words::tag(entry.base, entry.kind);
            let is_cut = |note: &Note| matches!(note, Note::Cut { .. });
            if entry.answer.notes.iter().any(is_cut) {
                format!("{tag}, cut")
            } else {
                tag
            }
        }
    };
    let name = display::finished(&line, &answer);
    let name = if tag.is_empty() {
        name
    } else {
        format!("{name}, {tag}")
    };
    let mut command = None;
    if Button::new(Label::Text(""), &name)
        .show(ui, rect, colors)
        .clicked()
    {
        command = Some(Command::Act(Action::Recall(index)));
    }
    let inner = rect.shrink2(vec2(12.0, 4.0));
    let (above, below) = inner.split_top_bottom_at_y(inner.top() + 22.0);
    // How a line of programmer mode was calculated, or its units, stand before it.
    let font = fonts::text(11.0);
    let place = above.left_top() + vec2(0.0, 4.0);
    let tag = (ui.painter()).text(place, Align2::LEFT_TOP, &tag, font, colors.dim);
    let above = above.with_min_x(tag.right() + if tag.width() > 0.0 { 10.0 } else { 0.0 });
    let painter = ui.painter().with_clip_rect(above.intersect(ui.clip_rect()));
    let galley = painter.layout_no_wrap(line.clone(), fonts::text(14.0), colors.dim);
    let x = above.left().max(above.right() - galley.size().x);
    painter.galley(pos2(x, above.top() + 2.0), galley, colors.dim);

    let corner = pos2(rect.left() + 4.0, rect.bottom() - 32.0);
    let delete = Rect::from_min_size(corner, vec2(28.0, 28.0));
    let below = Rect::from_min_max(pos2(delete.right() + 4.0, below.top()), below.max);
    match entry {
        Entry::Exact(entry) => display::in_list(ui, below, shown(entry), colors.text),
        Entry::Word(_) => words::in_list(ui, below, &answer, colors.text),
    }
    let name = format!("Delete {line}");
    let button = Button::new(Label::Icon(icons::DELETE), &name).size(12.0);
    if button.show(ui, delete, colors).clicked() {
        command = Some(Command::Act(Action::Forget(index)));
    }
    command
}

fn value(
    ui: &mut Ui,
    rect: Rect,
    session: &Session,
    index: usize,
    colors: &Colors,
) -> Option<Command> {
    let words = session.words();
    let (stored_as, answer, text) = if session.mode() == Mode::Programmer {
        let stored = *words.memory().get(index)?;
        let text = words::stored(stored, words.base(), words.kind());
        (words.memory_name(index)?, None, text)
    } else {
        let answer = session.memory().get(index)?;
        let text = display::main_name(answer);
        (session.memory_name(index)?, Some(answer), text)
    };
    let mut command = None;
    let name = format!("Recall {text} as {stored_as}");
    if Button::new(Label::Text(""), &name)
        .show(ui, rect, colors)
        .clicked()
    {
        command = Some(Command::Act(Action::Memory(MemoryKey::Recall(index))));
    }
    let inner = rect.shrink2(vec2(12.0, 4.0));
    let (above, below) = inner.split_top_bottom_at_y(inner.bottom() - 28.0);
    match answer {
        Some(answer) => display::in_list(ui, above, answer, colors.text),
        None => words::in_list(ui, above, &text, colors.text),
    }
    let font = fonts::text(12.0);
    (ui.painter()).text(
        below.left_center(),
        Align2::LEFT_CENTER,
        stored_as.as_str(),
        font,
        colors.dim,
    );
    let keys = Rect::from_min_max(pos2(below.right() - 132.0, below.top()), below.max);
    for (column, (label, name, key)) in [
        (
            Label::Text("M+"),
            format!("Add to {stored_as}"),
            MemoryKey::Add(index),
        ),
        (
            Label::Text("M−"),
            format!("Subtract from {stored_as}"),
            MemoryKey::Subtract(index),
        ),
        (
            Label::Icon(icons::DELETE),
            format!("Remove {stored_as}"),
            MemoryKey::Forget(index),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let button = Button::new(label, &name).size(12.0);
        if button
            .show(ui, cell(keys, 3, 1, column, 0), colors)
            .clicked()
        {
            command = Some(Command::Act(Action::Memory(key)));
        }
    }
    command
}

/// Draws a name of the user with what it stands for.
fn name(
    ui: &mut Ui,
    rect: Rect,
    session: &Session,
    index: usize,
    colors: &Colors,
) -> Option<Command> {
    let own = session.own().get(index)?;
    let (form, text) = (own.form(), display::shown_as(&own.text()));
    let mut command = None;
    let label = format!("Type {form}, {text}");
    let row = Button::new(Label::Text(""), &label).show(ui, rect, colors);
    if row.clicked() {
        command = Some(Command::Act(Action::UseName(own.name.clone())));
    }
    let delete = square(pos2(rect.right() - 36.0, rect.center().y));
    let inside = rect.with_min_x(rect.left() + 12.0);
    let inside = inside.with_max_x(delete.left() - 6.0);
    let written = cut(
        ui,
        format!("{form} = {text}"),
        15.0,
        colors.text,
        inside.width(),
    );
    let place = Align2::LEFT_CENTER.align_size_within_rect(written.size(), inside);
    ui.painter().galley(place.min, written, colors.text);
    let label = format!("Delete {form}");
    let button = Button::new(Label::Icon(icons::DELETE), &label).size(12.0);
    if button.show(ui, delete, colors).clicked() {
        command = Some(Command::Act(Action::ForgetName(own.name.clone())));
    }
    command
}

/// Draws the names of the lists that a mode has. Returns which was pressed.
pub fn tabs(
    ui: &mut Ui,
    rect: Rect,
    chosen: Panel,
    mode: Mode,
    colors: &Colors,
) -> Option<Command> {
    let mut command = None;
    let (tabs, chosen) = (lists(mode), shown_in(mode, chosen));
    for (column, (name, panel)) in tabs.iter().copied().enumerate() {
        let width = (90.0 * tabs.len() as f32).min(rect.width());
        let place = Rect::from_min_size(rect.min, vec2(width, rect.height()));
        let place = cell(place, tabs.len(), 1, column, 0);
        let response = Button::new(Label::Text(""), name).show(ui, place, colors);
        let is_chosen = chosen == panel;
        let color = if is_chosen { colors.text } else { colors.dim };
        let font = fonts::semibold(15.0);
        let center = place.center();
        ui.painter()
            .text(center, Align2::CENTER_CENTER, name, font, color);
        if is_chosen {
            let line =
                Rect::from_center_size(pos2(center.x, place.bottom() - 4.0), vec2(18.0, 3.0));
            ui.painter().rect_filled(line, 1.5, colors.accent[0]);
        }
        if response.clicked() {
            command = Some(Command::Open(panel));
        }
    }
    command
}
