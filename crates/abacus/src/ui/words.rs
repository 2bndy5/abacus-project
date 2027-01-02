//! What only programmer mode shows.

use super::keypad::{self, Button, Label, cell};
use super::{Command, display, fonts, theme::Colors};
use crate::math::group_digits;
use crate::session::{
    Action, Base, Exact, Kind, Note, Session, Size, Word, WordAnswer, WordEntry, WordShown,
};
use abacus_icons::icons;
use eframe::egui::text::LayoutJob;
use eframe::egui::{Align, Align2, Color32, FontId, Popup, Rect, Ui, pos2, vec2};
use std::ops::Range;

/// The height of the rows with all bases. Binary has two lines.
pub const BASES: f32 = 3.0 * 20.0 + 32.0;

/// Writes a word with its digits in groups. Binary fills its last group with zeros.
pub fn grouped(word: Word, base: Base) -> String {
    let text = word.to_text(base);
    let size = match base {
        Base::Decimal => return group_digits(&text),
        Base::Octal => 3,
        Base::Hex | Base::Binary => 4,
    };
    let missing = match base {
        Base::Binary => text.len().next_multiple_of(4) - text.len(),
        _ => 0,
    };
    let text = "0".repeat(missing) + &text;
    let first = (text.len() + size - 1) % size + 1;
    let mut groups = String::new();
    for (index, digit) in text.chars().enumerate() {
        if index >= first && (index - first).is_multiple_of(size) {
            groups.push(' ');
        }
        groups.push(digit);
    }
    groups
}

/// Writes a stored value. It may be larger than a word.
pub fn stored(value: Exact, base: Base, kind: Kind) -> String {
    match Word::cut(value, kind) {
        (word, false) => grouped(word, base),
        _ => value.to_text(base).replace('-', "−"),
    }
}

fn name(base: Base) -> &'static str {
    match base {
        Base::Hex => "HEX",
        Base::Decimal => "DEC",
        Base::Octal => "OCT",
        Base::Binary => "BIN",
    }
}

/// How a line was calculated, as in `HEX, 8 bits, unsigned`.
pub fn tag(base: Base, kind: Kind) -> String {
    let sign = if kind.signed { "" } else { ", unsigned" };
    format!("{}, {} bits{sign}", name(base), kind.size.bits())
}

/// The same for a finished line, with `cut` if a step did not fit.
pub fn entry_tag(entry: &WordEntry) -> String {
    let tag = tag(entry.base, entry.kind);
    let is_cut = |note: &Note| matches!(note, Note::Cut { .. });
    if entry.answer.notes.iter().any(is_cut) {
        format!("{tag}, cut")
    } else {
        tag
    }
}

/// The value of the line. An empty one counts as 0.
fn value(session: &Session) -> Option<Word> {
    let words = session.words();
    let answer = words.answer().map(|answer| answer.word);
    let is_empty = session.line().text().trim().is_empty();
    answer.or_else(|| is_empty.then(|| Word::from_bits(0, words.kind())))
}

/// Shows the answer and its notes, or what is wrong.
pub fn answer(ui: &mut Ui, rect: Rect, notes: Rect, session: &Session, colors: &Colors) {
    let words = session.words();
    let color = match words.shown() {
        WordShown::Mistake(mistake) => {
            display::explain(ui, rect.union(notes), mistake, colors);
            return;
        }
        WordShown::Preview(_) => colors.dim,
        WordShown::Nothing | WordShown::Final(_) => colors.text,
    };
    if let Some(word) = value(session) {
        let text = grouped(word, words.base());
        digits(ui, rect, &text, 34.0, Align::Max, fonts::semibold, color);
        display::name_place(ui, rect, "answer", &display::answer_name(session, &text));
    }
    if let Some(answer) = words.answer() {
        let line = session.line().text();
        note(
            ui,
            notes,
            session.closed().map_or(line, |closed| &line[closed]),
            (words.base(), words.repaired()),
            answer,
            colors,
        );
    }
}

/// Draws a word in a list.
pub fn in_list(ui: &Ui, place: Rect, text: &str, color: Color32) {
    digits(ui, place, text, 20.0, Align::Max, fonts::semibold, color);
}

/// Draws digits as large as fits, on two lines if they would be tiny on one.
fn digits(
    ui: &Ui,
    place: Rect,
    text: &str,
    largest: f32,
    align: Align,
    font: fn(f32) -> FontId,
    color: Color32,
) {
    let fit = |text: &str| {
        let width = display::width(ui.ctx(), text, font(largest)).max(1.0);
        (largest * place.width() / width).min(largest)
    };
    let mut lines = vec![text.to_string()];
    let mut size = fit(text).min(0.9 * place.height());
    let groups: Vec<_> = text.split(' ').collect();
    if size < 13.0 && groups.len() > 1 {
        let (first, second) = groups.split_at(groups.len() / 2);
        lines = vec![first.join(" "), second.join(" ")];
        size = fit(&lines[0])
            .min(fit(&lines[1]))
            .min(0.44 * place.height());
    }
    // Half points keep the letters sharp enough, and the text inside.
    let size = (2.0 * size).floor() / 2.0;
    let (anchor, x) = match align {
        Align::Max => (Align2::RIGHT_CENTER, place.right()),
        _ => (Align2::LEFT_CENTER, place.left()),
    };
    let height = place.height() / lines.len() as f32;
    for (index, line) in lines.iter().enumerate() {
        let y = place.top() + (index as f32 + 0.5) * height;
        ui.painter()
            .text(pos2(x, y), anchor, line, font(size), color);
    }
}

/// Says what was cut or left over, or that a number which was a mistake has a value now.
fn note(
    ui: &Ui,
    rect: Rect,
    line: &str,
    (base, repaired): (Base, Option<&str>),
    answer: &WordAnswer,
    colors: &Colors,
) {
    // Binary numbers would take too much room.
    let write = |text: String, exact: Exact| match base {
        Base::Decimal => group_digits(&text),
        Base::Binary => {
            let hex = exact.to_text(Base::Hex);
            match hex.strip_prefix('-') {
                Some(hex) => format!("−0x{hex}"),
                None => format!("0x{hex}"),
            }
        }
        Base::Hex | Base::Octal => text.replace('-', "−"),
    };
    let write_word = |word: Word| match base {
        Base::Binary => word.to_code(Base::Hex),
        _ => write(word.to_text(base), word.exact()),
    };
    let part = |step: &Range<usize>| line.get(step.clone()).unwrap_or_default();
    let (color, step, mut end) = match (repaired, answer.notes.first()) {
        (Some(number), _) => {
            let end = " was not valid before the base changed".to_string();
            (colors.notice, number, end)
        }
        (None, Some(Note::Cut { step, exact, word })) => {
            let value = write(exact.to_text(base), *exact);
            let mut cut = write_word(*word);
            if cut == value {
                // The same digits, but the highest bit is a sign now.
                cut = write(word.exact().to_text(base), word.exact());
            }
            let end = format!(" = {value}, cut to {cut}");
            (colors.notice, part(step), end)
        }
        (None, Some(Note::Remainder { step, remainder })) => {
            let end = format!(" leaves {}", write_word(*remainder));
            (colors.dim, part(step), end)
        }
        (None, None) => return,
    };
    let count = answer.notes.len() + usize::from(repaired.is_some());
    let more = count - 1;
    if more > 0 {
        end += &format!(", and {more} more");
    }
    let step = display::shown_as(step);
    display::name_place(ui, rect, "note", &format!("{step}{end}"));

    let layout = |text: String, size: f32| {
        let job = LayoutJob {
            halign: Align::RIGHT,
            ..LayoutJob::simple(text, fonts::text(size), color, rect.width())
        };
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let mut galley = layout(format!("{step}{end}"), 14.0);
    if galley.rows.len() > 1 {
        galley = layout(format!("{step}{end}"), 11.0);
    }
    // The end of a long step says most about where it is.
    let mut kept = step.chars().count().min(60);
    while galley.rows.len() > 2 && kept > 0 {
        kept -= 1;
        let start = step
            .char_indices()
            .rev()
            .nth(kept)
            .map_or(0, |(start, _)| start);
        galley = layout(format!("…{}{end}", &step[start..]), 11.0);
    }
    let corner = pos2(rect.right(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(corner, galley, color);
}

/// Shows the answer in every base. Returns which was pressed.
pub fn bases(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    let mut command = None;
    let mut top = rect.top();
    for base in Base::ALL {
        let height = if base == Base::Binary { 32.0 } else { 20.0 };
        let place = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
        top += height;
        let text = value(session).map(|word| grouped(word, base));
        let text = text.unwrap_or_default();
        let is_chosen = base == session.words().base();
        let title = format!("{}: {text}", name(base));
        let button = Button::new(Label::Text(""), &title);
        let button = button.id(name(base)).marked(is_chosen);
        if button.show(ui, place, colors).clicked() {
            command = Some(Command::Act(Action::Base(base)));
        }
        if is_chosen {
            let mark =
                Rect::from_center_size(place.left_center() + vec2(3.0, 0.0), vec2(3.0, 14.0));
            ui.painter().rect_filled(mark, 1.5, colors.accent[0]);
        }
        let color = if is_chosen { colors.text } else { colors.dim };
        let label = place.left_center() + vec2(12.0, 0.0);
        let font = fonts::semibold(13.0);
        (ui.painter()).text(label, Align2::LEFT_CENTER, name(base), font, color);
        let value = place.with_min_x(place.left() + 48.0);
        let value = value.with_max_x(place.right() - 8.0);
        digits(ui, value, &text, 15.0, Align::Min, fonts::text, colors.text);
    }
    command
}

/// Draws the switch between keys and bits, and the keys for the kind of word and for the memory.
/// Returns what was pressed.
pub fn tools(
    ui: &mut Ui,
    rect: Rect,
    session: &Session,
    is_bits: bool,
    colors: &Colors,
) -> Option<Command> {
    let mut command = None;
    let kind = session.words().kind();
    let place = |column| cell(rect, 7, 1, column, 0);

    let views = [
        (icons::KEYPAD, "Keypad", false),
        (icons::BITS, "Bits", true),
    ];
    for (column, (icon, name, shows_bits)) in views.into_iter().enumerate() {
        let is_chosen = is_bits == shows_bits;
        let button = Button::new(Label::Icon(icon), name).marked(is_chosen);
        if button.show(ui, place(column), colors).clicked() {
            command = Some(Command::Bits(shows_bits));
        }
        if is_chosen {
            let mark = place(column).center_bottom() - vec2(0.0, 2.0);
            let mark = Rect::from_center_size(mark, vec2(16.0, 3.0));
            ui.painter().rect_filled(mark, 1.5, colors.accent[0]);
        }
    }
    let bits = kind.size.bits();
    let (label, name) = (format!("{bits} BIT"), format!("Word size: {bits} bits"));
    let button = Button::new(Label::Text(&label), &name)
        .id("size")
        .size(12.0);
    if button.show(ui, place(2), colors).clicked() {
        let smaller = Size::ALL.into_iter().rev().find(|size| *size < kind.size);
        command = Some(Command::Act(Action::Size(smaller.unwrap_or(Size::Bits64))));
    }
    let (label, name) = if kind.signed {
        ("SIGNED", "Signed words")
    } else {
        ("UNSIGNED", "Unsigned words")
    };
    let button = Button::new(Label::Text(label), name).id("sign").size(12.0);
    if button.show(ui, place(3).union(place(4)), colors).clicked() {
        command = Some(Command::Act(Action::Signed(!kind.signed)));
    }
    let [.., store, list] = &keypad::MEMORY;
    for (key, column) in [(store, 5), (list, 6)] {
        let button = Button::of(key).size(13.0);
        if button.show(ui, place(column), colors).clicked() {
            command = Some((key.action)());
        }
    }
    command
}

/// Draws all bits, the highest first. Returns which was pressed.
pub fn bits(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    const GAP: f32 = 8.0;
    let mut command = None;
    let word = value(session);
    let rect = rect.shrink2(vec2(4.0, 0.0));
    let group = (rect.width() + GAP) / 4.0;
    let size = vec2((group - GAP) / 4.0, rect.height() / 4.0);
    let text = (0.45 * size.y).clamp(14.0, 22.0).round();
    for bit in (0..64_u32).rev() {
        let (row, column) = ((63 - bit) / 16, (63 - bit) % 16);
        let x = (column / 4) as f32 * group + (column % 4) as f32 * size.x;
        let place = Rect::from_min_size(rect.min + vec2(x, row as f32 * size.y), size);
        let cell = place.with_max_y(place.bottom() - 14.0);

        let is_set = word.is_some_and(|word| word.bits() >> bit & 1 == 1);
        let digit = if is_set { "1" } else { "0" };
        let is_on = word.is_some() && bit < session.words().kind().size.bits();
        let (id, name) = (format!("bit {bit}"), format!("Bit {bit}: {digit}"));
        let button = Button::new(Label::Text(""), &name).id(&id).on(is_on);
        if button.show(ui, cell, colors).clicked() {
            command = Some(Command::Act(Action::Flip(bit)));
        }
        let (font, color) = match (is_on, is_set) {
            (false, _) => (fonts::text(text), colors.off),
            (true, false) => (fonts::text(text), colors.text),
            (true, true) => (fonts::semibold(text), colors.accent[0]),
        };
        (ui.painter()).text(cell.center(), Align2::CENTER_CENTER, digit, font, color);
        if bit.is_multiple_of(4) {
            let under = pos2(cell.center().x, cell.bottom() + 5.0);
            let font = fonts::text(10.0);
            (ui.painter()).text(under, Align2::CENTER_CENTER, bit, font, colors.dim);
        }
    }
    command
}

/// Draws the menus of operators. Returns what was pressed.
pub fn menus(ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
    let mut command = None;
    let menus = [
        ("Bitwise", keypad::BITWISE, 3),
        ("Shift", keypad::SHIFTS, 1),
    ];
    for (column, (name, operators, columns)) in menus.into_iter().enumerate() {
        let button = Button::new(Label::Menu("", name), name).size(13.0);
        let button = button.show(ui, cell(rect, 2, 1, column, 0), colors);
        let popup = Popup::from_toggle_button_response(&button);
        let pressed = popup.show(|ui| keypad::operators(ui, operators, columns, colors));
        command = pressed.and_then(|pressed| pressed.inner).or(command);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Kind;

    #[test]
    fn digits_come_in_groups() {
        let word = |bits| Word::from_bits(bits, Kind::default());
        assert_eq!(grouped(word(0x12345), Base::Hex), "1 2345");
        assert_eq!(grouped(word(0x2345), Base::Hex), "2345");
        assert_eq!(grouped(word(0o1234), Base::Octal), "1 234");
        assert_eq!(grouped(word(22), Base::Binary), "0001 0110");
        assert_eq!(grouped(word(0), Base::Binary), "0000");
        assert_eq!(grouped(word(0), Base::Hex), "0");
    }
}
