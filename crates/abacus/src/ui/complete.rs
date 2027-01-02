//! The list of names that complete what is typed in the REPL.

use super::keypad::{Button, Label};
use super::{Command, display, fonts, mark, theme::Colors};
use crate::session::{Action, Edit, Session, Suggestion};
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align2, Area, Color32, Frame, Galley, Id, Margin, Order, Popup, Pos2, Rect, ScrollArea, Sense,
    Stroke, Ui, pos2, vec2,
};
use std::sync::Arc;

/// The height of an entry.
const ROW: f32 = 32.0;
/// The space around the entries.
const AROUND: i8 = 4;
/// How many entries must fit, or there is no list.
const LEAST: usize = 3;
/// The space at the left and right of the texts.
const SIDE: f32 = 12.0;
/// The size of the sign of the Tab key.
const SIGN: f32 = 14.0;

/// The list of names.
#[derive(Default)]
pub struct Complete {
    /// The letters that something was chosen for, and what.
    chosen: Option<(String, String)>,
    /// Whether the chosen entry may be out of sight.
    is_moved: bool,
    /// Whether there was room for the list in the last frame.
    has_room: bool,
    /// Where it was drawn then.
    place: Option<Rect>,
}

impl Complete {
    /// Forgets the list, since something else is shown.
    pub fn leave(&mut self) {
        *self = Self::default();
    }

    /// Whether a place is in the list.
    pub fn has(&self, at: Pos2) -> bool {
        self.place.is_some_and(|place| place.contains(at))
    }

    /// Whether it was on the screen in the last frame.
    pub fn is_open(&self) -> bool {
        self.place.is_some()
    }

    /// What the list has, also if it was not drawn yet.
    fn entries(&self, session: &Session) -> Vec<Suggestion> {
        if self.has_room && session.settings().suggests {
            session.suggestions()
        } else {
            Vec::new()
        }
    }

    /// The place of the chosen entry. Without a choice for these letters, it is the first.
    fn index(&self, session: &Session, entries: &[Suggestion]) -> usize {
        let chosen = self.chosen.as_ref();
        let chosen = chosen.filter(|(letters, _)| session.line().letters() == Some(letters));
        let place = chosen.and_then(|(_, name)| entries.iter().position(|one| one.name == *name));
        place.unwrap_or(0)
    }

    /// Chooses the next entry, or the one before. Returns whether there was a choice.
    pub fn choose(&mut self, session: &Session, is_next: bool) -> bool {
        let entries = self.entries(session);
        let count = entries.len();
        let Some(letters) = session.line().letters().filter(|_| count > 1) else {
            return false;
        };
        let step = if is_next { 1 } else { count - 1 };
        let index = (self.index(session, &entries) + step) % count;
        self.chosen = Some((letters.into(), entries[index].name.to_string()));
        self.is_moved = true;
        true
    }

    /// What completes the name: the chosen entry, or the first without a list. There is nothing to
    /// do if it is typed already.
    pub fn accepted(&self, session: &Session) -> Option<Edit> {
        let entries = session.suggestions();
        let index = if self.entries(session).is_empty() {
            0
        } else {
            self.index(session, &entries)
        };
        let entry = entries.get(index).filter(|entry| !entry.is_typed)?;
        Some(entry.edit())
    }

    /// Draws the list at the bottom of `above`, if there is something to show and room for it in
    /// that share of the height.
    /// Returns what was pressed.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        above: Rect,
        share: f32,
        session: &Session,
        is_touch: bool,
        colors: &Colors,
    ) -> Option<Command> {
        let around = 2.0 * f32::from(AROUND);
        let room = ((above.height() * share - around) / ROW).floor().max(0.0) as usize;
        self.has_room = room >= LEAST;
        self.place = None;
        let entries = self.entries(session);
        if entries.is_empty() {
            self.chosen = None;
            return None;
        }
        let has_focus = ui.memory(|memory| memory.has_focus(display::line_id()));
        if !has_focus || Popup::is_any_open(ui.ctx()) {
            return None;
        }
        let letters = session.line().letters();
        // For other letters, the choice starts again, also if these come back.
        self.chosen = self.chosen.take().filter(|(old, _)| letters == Some(old));
        let chosen = self.index(session, &entries);
        let is_moved = std::mem::take(&mut self.is_moved);
        let height = ROW * entries.len().min(room) as f32 + around;
        let size = vec2(above.width().min(420.0), height);
        let place = Rect::from_min_size(above.left_bottom() - vec2(0.0, height), size);
        self.place = Some(place);

        let area = Area::new(Id::unique("names"))
            .order(Order::Foreground)
            .fixed_pos(place.min)
            .constrain(false)
            .movable(false)
            .fade_in(false);
        let shown = area.show(ui.ctx(), |ui| {
            let frame = Frame::popup(ui.style()).inner_margin(Margin::same(AROUND));
            // The edge is a part of the size.
            let inside = size - frame.total_margin().sum();
            frame.show(ui, |ui| {
                ui.set_min_size(inside);
                ui.set_max_size(inside);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let area = ScrollArea::vertical()
                    .auto_shrink(false)
                    .animated(false)
                    .min_scrolled_height(0.0);
                let shown = area.show(ui, |ui| {
                    let mut command = None;
                    for (index, entry) in entries.iter().enumerate() {
                        let size = vec2(ui.available_width(), ROW);
                        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                        let is_chosen = index == chosen;
                        if is_chosen && is_moved {
                            ui.scroll_to_rect(rect, None);
                        }
                        if row(ui, rect, entry, is_chosen, is_touch, colors) {
                            command = Some(Command::Act(Action::Edit(entry.edit())));
                        }
                    }
                    command
                });
                shown.inner
            })
        });
        shown.inner.inner
    }
}

/// Draws an entry. Returns whether it was pressed.
fn row(
    ui: &mut Ui,
    rect: Rect,
    entry: &Suggestion,
    is_chosen: bool,
    is_touch: bool,
    colors: &Colors,
) -> bool {
    let title = match &entry.value {
        Some(value) => format!("{} = {}", entry.name, display::shown_as(value)),
        None if entry.forms.is_empty() => entry.name.to_string(),
        None => entry.forms.join(", "),
    };
    let name = format!("{title}: {}", entry.help);
    // The line keeps the focus.
    let button = Button::new(Label::Text(""), &name).without_focus();
    let button = button.id(&entry.name).marked(is_chosen);
    let response = button.show(ui, rect, colors);
    let inside = rect.shrink2(vec2(SIDE, 0.0));
    // The texts of all entries end at the same place.
    let end = if is_touch {
        inside.right()
    } else {
        inside.right() - SIGN - 8.0
    };
    if is_chosen {
        mark(ui, rect, colors);
        if !is_touch && !entry.is_typed {
            tab_sign(ui, inside.right_center(), colors.dim);
        }
    }
    let width = end - inside.left();
    let left = cut(ui, title, 14.0, colors.text, 0.65 * width);
    let right = width - left.size().x - 10.0;
    let help = match entry.edit() {
        // It is a formula.
        Edit::CompleteOwn { .. } => display::shown_as(&entry.help),
        _ => entry.help.to_string(),
    };
    let help = cut(ui, help, 13.0, colors.dim, right);
    let left_at = Align2::LEFT_CENTER.align_size_within_rect(left.size(), inside);
    let help_at = Align2::RIGHT_CENTER.align_size_within_rect(help.size(), inside.with_max_x(end));
    ui.painter().galley(left_at.min, left, colors.text);
    ui.painter().galley(help_at.min, help, colors.dim);
    response.clicked()
}

/// A text in one row, which ends with `…` where the room does.
pub fn cut(ui: &Ui, text: String, size: f32, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text, fonts::text(size), color);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

/// Draws the sign of the Tab key, an arrow to a bar, with its right end there.
fn tab_sign(ui: &Ui, right: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let (x, y) = (right.x.round() - 1.0, right.y);
    let tip = pos2(x - 3.0, y);
    let painter = ui.painter();
    painter.line_segment([pos2(x, y - 5.0), pos2(x, y + 5.0)], stroke);
    painter.line_segment([pos2(x + 1.0 - SIGN, y), tip], stroke);
    for side in [-4.0, 4.0] {
        painter.line_segment([tip + vec2(-4.0, side), tip], stroke);
    }
}
