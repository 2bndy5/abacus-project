//! The REPL: the finished lines with their answers, and the next line below them.

use super::keypad::{Button, Label};
use super::{Command, display, fonts, item_height, mark, theme::Colors, words};
use crate::session::{Action, Listed, Session, Step, WordEntry};
use abacus_icons::icons;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align, Color32, Context, Galley, Key, Modifiers, Popup, Pos2, Rect, Response, ScrollArea,
    Sense, SetOpenCommand, Ui, UiBuilder, pos2, vec2,
};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

/// The space around the texts of a pair, between its rows, and between two pairs.
const AROUND: f32 = 6.0;
const BETWEEN_ROWS: f32 = 4.0;
const BETWEEN: f32 = 10.0;
/// The space at the left and right of the texts.
const SIDE: f32 = 12.0;

/// The list of finished lines.
#[derive(Default)]
pub struct Repl {
    /// Where the list is, apart from the input.
    place: Option<Rect>,
    /// The heights of pairs, by what they show.
    heights: HashMap<u64, f32>,
    /// The width and scale that they were measured for.
    measured: Option<[f32; 2]>,
    /// The part of the list that each pair takes.
    rows: Vec<Range<f32>>,
    /// What the session had then.
    revision: Option<u64>,
    /// How far it is scrolled, and how far it can be.
    offset: f32,
    end: f32,
    /// Whether it still has to be scrolled to its offset.
    is_late: bool,
    /// The height of its place.
    height: f32,
    /// The line that was brought back.
    stepped: Option<usize>,
}

impl Repl {
    /// Forgets how far the list was scrolled, so that it starts at its end.
    pub fn leave(&mut self) {
        (self.place, self.revision) = (None, None);
    }

    /// Whether a place is in the list.
    pub fn has(&self, at: Pos2) -> bool {
        self.place.is_some_and(|place| place.contains(at))
    }

    /// Draws the list. Returns what was pressed.
    pub fn list(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        session: &Session,
        colors: &Colors,
    ) -> Option<Command> {
        let pairs = session.pairs();
        let is_first = self.place.is_none();
        let was_at_end = is_first || self.offset >= self.end - 1.0;
        let count = self.rows.len();
        self.place = Some(rect);
        self.height = rect.height();
        let is_changed = self.measure(ui.ctx(), rect.width(), session, &pairs);
        // Without a removal, what changed is a new answer.
        let is_new = is_changed && pairs.len() >= count.max(1);
        let content = self.rows.last().map_or(0.0, |row| row.end);
        let known_end = std::mem::replace(&mut self.end, (content - self.height).max(0.0));

        let mut offset = self.offset;
        if was_at_end || is_new {
            offset = self.end;
        }
        let stepped = session.stepped();
        let wants_menu = wants_menu(ui);
        if (stepped != self.stepped || wants_menu)
            && let Some(row) = stepped.and_then(|place| self.rows.get(place))
        {
            // The end of a pair that is higher than the list matters more.
            offset = offset.min(row.start).max(row.end - self.height);
        }
        self.stepped = stepped;
        offset += self.pages(ui) * 0.9 * self.height;
        let offset = offset.clamp(0.0, self.end);

        let mut area = ScrollArea::vertical()
            .auto_shrink(false)
            .min_scrolled_height(0.0);
        // The area springs back from an offset past the end that it knows. It learns the new one now,
        // so it is scrolled when this frame is drawn once more.
        let is_late = offset > known_end + 0.5;
        if !is_late && (is_first || self.is_late || offset != self.offset) {
            area = area.vertical_scroll_offset(offset);
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt("pairs"));
        child.spacing_mut().item_spacing = vec2(0.0, 0.0);
        let rows = &self.rows;
        let shown = area.show_viewport(&mut child, |ui, visible| {
            let size = vec2(ui.available_width(), content.max(rect.height()));
            let (_, whole) = ui.allocate_space(size);
            // A few pairs are at the bottom, above the input.
            let top = whole.bottom() - content;
            let first = rows.partition_point(|row| top + row.end < whole.top() + visible.top());
            let mut command = None;
            for (index, (row, (place, entry))) in rows.iter().zip(&pairs).enumerate().skip(first) {
                if top + row.start > whole.top() + visible.bottom() {
                    break;
                }
                let rect = Rect::from_min_max(
                    pos2(whole.left(), top + row.start),
                    pos2(whole.right(), top + row.end),
                );
                let is_chosen = stepped == Some(index);
                let pressed = ui.push_id(place.unwrap_or(index), |ui| {
                    let response = pair(ui, rect, *entry, is_chosen, colors);
                    let is_by_key = wants_menu && (is_chosen || response.has_focus());
                    let chosen = menu(&response, is_by_key, *place, *entry, colors);
                    // Without a history, there is only the latest one.
                    let back = place.map_or(Action::Step(Step::To(index)), Action::Recall);
                    // The first click of several may have been on a list of names above it.
                    let is_first = !response.double_clicked() && !response.triple_clicked();
                    chosen
                        .or_else(|| (response.clicked() && is_first).then_some(Command::Act(back)))
                });
                let opens = matches!(entry, Listed::Word(_))
                    && matches!(pressed.inner, Some(Command::Act(Action::Recall(_))));
                if pressed.inner.is_some() && !opens {
                    // What is typed next goes to the line.
                    ui.memory_mut(|memory| memory.request_focus(display::line_id()));
                }
                command = pressed.inner.or(command);
            }
            command
        });
        self.offset = shown.state.clamped_offset().y;
        self.is_late = is_late;
        if is_late {
            self.offset = offset;
            ui.ctx().request_discard("the list has grown");
            ui.ctx().request_repaint();
        }
        shown.inner
    }

    /// Finds out where each pair is, if something changed. Returns whether the pairs did.
    fn measure(
        &mut self,
        ctx: &Context,
        width: f32,
        session: &Session,
        pairs: &[(Option<usize>, Listed<'_>)],
    ) -> bool {
        let measured = Some([width, ctx.pixels_per_point()]);
        let is_changed = self.revision != Some(session.revision());
        if !is_changed && self.measured == measured {
            return false;
        }
        if self.measured != measured {
            self.heights.clear();
        }
        let mut heights = HashMap::with_capacity(pairs.len());
        let mut top = 0.0;
        self.rows.clear();
        for (index, (_, entry)) in pairs.iter().enumerate() {
            let mut hasher = DefaultHasher::new();
            match entry {
                Listed::Exact(entry) => {
                    let answer = &entry.answer;
                    let decimal = answer.decimal.as_ref().map(|decimal| &decimal.text);
                    (&entry.line, &answer.exact, decimal, answer.decimal_first).hash(&mut hasher);
                }
                Listed::Word(entry) => {
                    let answer = words::grouped(entry.answer.word, entry.base);
                    (&entry.line, words::entry_tag(entry), answer).hash(&mut hasher);
                }
            }
            let key = hasher.finish();
            let height = self.heights.get(&key).copied();
            let height = height.unwrap_or_else(|| height_of(ctx, width, *entry));
            heights.insert(key, height);
            if index > 0 {
                top += BETWEEN;
            }
            self.rows.push(top..top + height);
            top += height;
        }
        self.heights = heights;
        (self.measured, self.revision) = (measured, Some(session.revision()));
        is_changed
    }

    /// How many pages to scroll down.
    fn pages(&self, ui: &Ui) -> f32 {
        if Popup::is_any_open(ui.ctx()) {
            return 0.0;
        }
        ui.input_mut(|input| {
            let none = Modifiers::NONE;
            let down = input.count_and_consume_key(none, Key::PageDown);
            down as f32 - input.count_and_consume_key(none, Key::PageUp) as f32
        })
    }
}

/// The text of a line, in as many rows as it needs.
fn wrapped(ctx: &Context, width: f32, line: &str, colors: Option<&Colors>) -> Arc<Galley> {
    let color = colors.map_or(Color32::PLACEHOLDER, |colors| colors.text);
    let mut job = LayoutJob::simple(
        display::shown_as(line),
        fonts::text(16.0),
        color,
        width - 2.0 * SIDE,
    );
    job.wrap.break_anywhere = true;
    ctx.fonts_mut(|fonts| fonts.layout_job(job))
}

/// What was calculated in programmer mode: how, and the answer in as many rows as it needs.
struct WordTexts {
    tag: Arc<Galley>,
    answer: Arc<Galley>,
}

impl WordTexts {
    fn new(ctx: &Context, width: f32, entry: &WordEntry, colors: Option<&Colors>) -> Self {
        let color = |color: fn(&Colors) -> Color32| colors.map_or(Color32::PLACEHOLDER, color);
        let text = words::grouped(entry.answer.word, entry.base);
        let is_short = display::width(ctx, &text, fonts::semibold(20.0)) <= width;
        let font = fonts::semibold(if is_short { 20.0 } else { 14.0 });
        let mut answer = LayoutJob::simple(text, font, color(|colors| colors.text), width);
        answer.halign = Align::RIGHT;
        let tag = LayoutJob::simple(
            words::entry_tag(entry),
            fonts::text(11.0),
            color(|colors| colors.dim),
            width,
        );
        ctx.fonts_mut(|fonts| Self {
            tag: fonts.layout_job(tag),
            answer: fonts.layout_job(answer),
        })
    }
}

fn height_of(ctx: &Context, width: f32, entry: Listed<'_>) -> f32 {
    let line = wrapped(ctx, width, entry.line(), None).size().y;
    let entry = match entry {
        Listed::Exact(entry) => entry,
        Listed::Word(entry) => {
            let texts = WordTexts::new(ctx, width - 2.0 * SIDE, entry, None);
            let height = texts.tag.size().y + line + BETWEEN_ROWS + texts.answer.size().y;
            return (2.0 * AROUND + height).ceil();
        }
    };
    let in_base = entry.in_base();
    let width = width - 2.0 * SIDE;
    let answer = display::PairAnswer::new(ctx, width, &entry.answer, in_base.as_deref());
    (2.0 * AROUND + line + BETWEEN_ROWS + answer.height()).round()
}

/// Whether a key asks for the menu of a pair.
fn wants_menu(ui: &Ui) -> bool {
    !Popup::is_any_open(ui.ctx())
        && ui.input_mut(|input| {
            input.consume_key(Modifiers::SHIFT, Key::F10)
                || input.consume_key(Modifiers::NONE, Key::Menu)
        })
}

/// The menu of a pair, on a right-click, a long press or a key. Returns what was chosen.
fn menu(
    response: &Response,
    is_by_key: bool,
    place: Option<usize>,
    entry: Listed<'_>,
    colors: &Colors,
) -> Option<Command> {
    let mut popup = Popup::context_menu(response);
    // Then it is not where the pointer is, as long as it is open.
    let id = popup.get_id().with("by key");
    let was_by_key = response.ctx.data(|data| data.get_temp(id).unwrap_or(false));
    let has_place = is_by_key || was_by_key && !response.secondary_clicked();
    if has_place != was_by_key {
        response
            .ctx
            .data_mut(|data| data.insert_temp(id, has_place));
    }
    if is_by_key {
        popup = popup.open_memory(Some(SetOpenCommand::Bool(true)));
    }
    if has_place {
        popup = popup.at_position(response.rect.left_top() + vec2(2.0 * SIDE, 2.0 * SIDE));
    }
    let shown = popup.show(|ui| {
        // Without a history, there is only the latest one.
        let delete = place.map_or(Action::ClearHistory, Action::Forget);
        let answer = match entry {
            Listed::Exact(entry) => entry.answer.text().cloned().unwrap_or_default(),
            Listed::Word(entry) => entry.to_type(),
        };
        let items = [
            ("", "Copy answer", Command::CopyText(answer)),
            ("", "Copy line", Command::CopyText(entry.line().into())),
            (icons::DELETE, "Delete", Command::Act(delete)),
            ("", "Clear history", Command::Act(Action::ClearHistory)),
        ];
        let size = vec2(170.0, item_height(ui, items.len()));
        let mut chosen = None;
        for (index, (icon, name, command)) in items.into_iter().enumerate() {
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            let button = Button::new(Label::Item(icon, name), name).show(ui, place, colors);
            if is_by_key && index == 0 {
                button.request_focus();
            }
            if button.clicked() {
                chosen = Some(command);
                ui.close();
            }
        }
        chosen
    });
    shown.and_then(|shown| shown.inner)
}

/// Draws a line and its answer.
fn pair(ui: &mut Ui, rect: Rect, entry: Listed<'_>, is_chosen: bool, colors: &Colors) -> Response {
    let entry = match entry {
        Listed::Exact(entry) => entry,
        Listed::Word(entry) => return word_pair(ui, rect, entry, colors),
    };
    let line = display::shown_as(&entry.line);
    let in_base = entry.in_base();
    let mut name = display::finished(&line, &display::main_name(&entry.answer));
    if let Some(form) = &in_base {
        name += &format!(", also {form}");
    }
    let response = Button::new(Label::Text(""), &name).show(ui, rect, colors);
    if is_chosen {
        mark(ui, rect, colors);
    }
    let inside = rect.shrink2(vec2(SIDE, AROUND));
    let galley = wrapped(ui.ctx(), rect.width(), &entry.line, Some(colors));
    let below = inside.with_min_y(inside.top() + galley.size().y + BETWEEN_ROWS);
    ui.painter().galley(inside.min, galley, colors.text);
    display::PairAnswer::new(ui.ctx(), inside.width(), &entry.answer, in_base.as_deref())
        .draw(ui, below, colors);
    response
}

/// Draws a line of programmer mode, with how it was calculated above it.
fn word_pair(ui: &mut Ui, rect: Rect, entry: &WordEntry, colors: &Colors) -> Response {
    let inside = rect.shrink2(vec2(SIDE, AROUND));
    let texts = WordTexts::new(ui.ctx(), inside.width(), entry, Some(colors));
    let line = display::shown_as(&entry.line);
    let finished = display::finished(&line, texts.answer.text());
    let name = format!("{}: {finished}. Open in programmer mode", texts.tag.text());
    let response = Button::new(Label::Text(""), &name).show(ui, rect, colors);
    let line = wrapped(ui.ctx(), rect.width(), &entry.line, Some(colors));
    let below_tag = inside.top() + texts.tag.size().y;
    let below_line = below_tag + line.size().y + BETWEEN_ROWS;
    let painter = ui.painter();
    painter.galley(inside.min, texts.tag, colors.dim);
    painter.galley(pos2(inside.left(), below_tag), line, colors.text);
    painter.galley(pos2(inside.right(), below_line), texts.answer, colors.text);
    response
}
