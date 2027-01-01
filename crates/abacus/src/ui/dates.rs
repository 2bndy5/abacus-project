//! The forms of the date calculator.

use super::keypad::{Button, Label, cell};
use super::{Command, Field, display, fonts, theme::Colors, units};
use crate::math::group_digits;
use crate::session::{Action, Date, DateField, DatesAction, Form, Line, Part, Session};
use abacus_dates::{Span, days_in, month_name};
use abacus_icons::icons;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    Align2, EventFilter, FontId, Key, Modifiers, Popup, PopupCloseBehavior, Rect, Sense, Stroke,
    StrokeKind, Ui, pos2, vec2,
};

/// The heights of the name of a field, the field, and the space below it.
const NAME: f32 = 22.0;
const FIELD: f32 = 32.0;
const GAP: f32 = 6.0;
/// The most useful width of a form.
const WIDEST: f32 = 420.0;
/// The size of a day in the month to choose from. A low window makes it less high.
const DAY: [f32; 2] = [34.0, 30.0];

fn act(action: DatesAction) -> Command {
    Command::Act(Action::Dates(action))
}

/// Shows which form it is, as the title. Returns another choice.
pub fn form(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    let all = [
        ("Difference", Form::Difference),
        ("Add or subtract", Form::Add),
    ];
    let chosen = session.dates().form();
    let name = all.iter().find(|(_, form)| *form == chosen);
    let name = format!("Form: {}", name.map_or("", |(name, _)| name));
    let font = fonts::semibold(19.0);
    let (choice, _) = units::menu(ui, rect, ("form", &name), font, &all, chosen, colors);
    choice.map(|form| act(DatesAction::Form(form)))
}

/// The forms while they are drawn.
pub struct Forms<'a> {
    pub session: &'a Session,
    /// The field with the cursor, and what is in it.
    pub active: Option<&'a (Field, Line)>,
    /// The day where the calendar is.
    pub at: &'a mut Date,
    pub colors: &'a Colors,
}

impl Forms<'_> {
    /// Draws the chosen form. In a low window, the answer is beside it. Returns what was pressed, and
    /// where the answer is.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, is_low: bool) -> (Vec<Command>, Rect) {
        let rect = rect.shrink2(vec2(10.0, 0.0));
        let width = if is_low {
            0.5 * rect.width() - 10.0
        } else {
            rect.width()
        };
        let form = rect.with_max_x((rect.left() + width.min(WIDEST)).round());
        let mut top = form.top();
        let mut take = |height: f32| {
            let part = Rect::from_min_size(pos2(form.left(), top), vec2(form.width(), height));
            top += height;
            part
        };
        let mut commands = Vec::new();
        // They come last, so that the Tab key goes from one field to the next.
        let mut calendars = Vec::new();
        let mut date = |ui: &mut Ui, name: Rect, place: Rect, field| {
            let (place, calendar) = place.split_left_right_at_x(place.right() - FIELD);
            calendars.push((calendar, field));
            self.write(ui, name, date_name(field));
            let text = self.session.dates().text(field);
            let is_wrong = self.session.dates().date(field).is_none();
            let place = place.with_max_x(place.right() - 6.0);
            let id = (Field::Date(field), date_name(field));
            self.field(ui, place, id, (&text, is_wrong))
        };
        match self.session.dates().form() {
            Form::Difference => {
                for field in [DateField::From, DateField::To] {
                    commands.extend(date(ui, take(NAME), take(FIELD), field));
                    take(GAP);
                }
            }
            Form::Add => {
                commands.extend(date(ui, take(NAME), take(FIELD), DateField::Start));
                take(GAP);
                let place = take(FIELD);
                let is_subtracting = self.session.dates().is_subtracting();
                for (column, name) in ["Add", "Subtract"].into_iter().enumerate() {
                    let button = Button::new(Label::Text(name), name);
                    let button = button.chosen(is_subtracting == (column == 1));
                    let place = cell(place, 2, 1, column, 0);
                    if button.show(ui, place, self.colors).clicked() {
                        commands.push(act(DatesAction::Subtract(column == 1)));
                    }
                }
                let (names, fields) = (take(NAME), take(FIELD));
                let parts = [
                    ("Years", Part::Years),
                    ("Months", Part::Months),
                    ("Days", Part::Days),
                ];
                for (column, (name, part)) in parts.into_iter().enumerate() {
                    self.write(ui, cell(names, 3, 1, column, 0), name);
                    let amount = self.session.dates().amount(part);
                    let text = if amount.is_empty() { "0" } else { amount };
                    let place = cell(fields, 3, 1, column, 0);
                    let is_wrong = self.session.dates().number(part).is_none();
                    let id = (Field::Amount(part), name);
                    commands.extend(self.field(ui, place, id, (text, is_wrong)));
                }
                take(GAP);
            }
        }
        for (place, field) in calendars {
            commands.extend(self.calendar(ui, place, field));
        }
        let answer = if is_low {
            rect.with_min_x(form.right() + 20.0)
        } else {
            rect.with_min_y(top)
        };
        let place = self.answer(ui, answer);
        (commands, place)
    }

    /// Writes the name of a field above it.
    fn write(&self, ui: &Ui, rect: Rect, name: &str) {
        let place = rect.left_bottom() + vec2(1.0, -3.0);
        let font = fonts::text(13.0);
        ui.painter()
            .text(place, Align2::LEFT_BOTTOM, name, font, self.colors.dim);
    }

    /// A field to type in, or a button that starts it.
    fn field(
        &self,
        ui: &mut Ui,
        rect: Rect,
        (field, name): (Field, &'static str),
        (text, is_wrong): (&str, bool),
    ) -> Option<Command> {
        let colors = self.colors;
        let inner = rect.shrink2(vec2(10.0, 3.0));
        if let Some((_, line)) = self.active.filter(|(active, _)| *active == field) {
            let stroke = Stroke::new(1.5, colors.accent[0]);
            ui.painter()
                .rect(rect, 4.0, colors.digit[0], stroke, StrokeKind::Inside);
            let look = display::Look {
                name,
                align: Align2::LEFT_CENTER,
                keeps_focus: false,
                keeps_tab: false,
                size: 16.0,
                mistake: None,
                closed: None,
                is_math: false,
                has_items: false,
            };
            return display::edit(ui, inner, line, look, colors).map(Command::Act);
        }
        let full = format!("{name}: {text}");
        let button = Button::new(Label::Text(""), &full).id(name).boxed();
        let button = button.show(ui, rect, colors);
        let color = if is_wrong {
            colors.mistake
        } else {
            colors.text
        };
        let galley = super::curves::one_row(ui, text, 16.0, inner.width(), color);
        let corner = pos2(inner.left(), rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(corner, galley, color);
        // As in other forms, the Tab key also starts typing.
        let is_started = button.clicked() || button.gained_focus();
        is_started.then_some(Command::Field(field))
    }

    /// The key that opens a month, and the month.
    fn calendar(&mut self, ui: &mut Ui, rect: Rect, field: DateField) -> Option<Command> {
        let name = format!("Calendar for {}", date_name(field));
        let button = Button::new(Label::Icon(icons::CALENDAR), &name).boxed();
        let button = button.show(ui, rect, self.colors);
        let was_opened = button.clicked();
        let dates = self.session.dates();
        let chosen = dates.date(field);
        if was_opened {
            *self.at = chosen.unwrap_or(dates.today());
        }
        let by_key = was_opened && button.has_focus();
        let popup = Popup::from_toggle_button_response(&button);
        let popup = popup.close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        let choice = popup.show(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut command = None;
            self.turn(ui);
            if let Some(date) = self.days(ui, chosen, by_key) {
                command = Some(act(DatesAction::Set(field, date)));
            }
            let size = vec2(7.0 * DAY[0], 30.0);
            let (place, _) = ui.allocate_exact_size(size, Sense::hover());
            let today = Button::new(Label::Text("Today"), "Today");
            if today.show(ui, place, self.colors).clicked() {
                command = Some(Command::Today(field));
            }
            if command.is_some() {
                ui.close();
            }
            command
        });
        choice.and_then(|choice| choice.inner)
    }

    /// The month and the year, with keys for those before and after.
    fn turn(&mut self, ui: &mut Ui) {
        let (row, _) = ui.allocate_exact_size(vec2(7.0 * DAY[0], 28.0), Sense::hover());
        let (month, year) = row.split_left_right_at_x(row.left() + 138.0);
        let at = *self.at;
        let one = |is_year: bool| Span {
            years: is_year.into(),
            months: (!is_year).into(),
            days: 0,
        };
        for (place, text, names, span) in [
            (
                month,
                month_name(at.month()).to_string(),
                ["Month before", "Month after"],
                one(false),
            ),
            (
                year,
                at.year().to_string(),
                ["Year before", "Year after"],
                one(true),
            ),
        ] {
            let font = fonts::semibold(14.0);
            let color = self.colors.text;
            ui.painter()
                .text(place.center(), Align2::CENTER_CENTER, text, font, color);
            let (before, rest) = place.split_left_right_at_x(place.left() + 27.0);
            let (_, after) = rest.split_left_right_at_x(rest.right() - 27.0);
            let moved = [at.before(span), at.after(span)];
            let icons = [icons::CHEVRON_LEFT, icons::CHEVRON_RIGHT];
            for (index, place) in [before, after].into_iter().enumerate() {
                let button = Button::new(Label::Icon(icons[index]), names[index]);
                let button = button.on(moved[index].is_some()).size(11.0);
                if button.show(ui, place, self.colors).clicked()
                    && let Some(moved) = moved[index]
                {
                    *self.at = moved.date;
                }
            }
        }
    }

    /// The days of a month. Returns the one that was pressed.
    fn days(&mut self, ui: &mut Ui, chosen: Option<Date>, by_key: bool) -> Option<Date> {
        let scope = ui.scope_id();
        let id = |date: Date| scope.with(date.number().to_string().as_str());
        if !by_key {
            self.follow_arrows(ui, id, false);
        }
        let (year, month) = (self.at.year(), self.at.month());
        let first = Date::new(year, month, 1)?;

        let width = 7.0 * DAY[0];
        let (names, _) = ui.allocate_exact_size(vec2(width, 18.0), Sense::hover());
        for (column, name) in abacus_dates::Weekday::ALL.into_iter().enumerate() {
            let place = cell(names, 7, 1, column, 0).center();
            let (name, font) = (name.name().get(..2).unwrap_or(""), fonts::text(12.0));
            ui.painter()
                .text(place, Align2::CENTER_CENTER, name, font, self.colors.dim);
        }
        // Always six weeks, so that the keys stay where they are.
        let room = ui.ctx().content_rect().height() - 24.0 - 76.0;
        let height = (room / 6.0).floor().clamp(20.0, DAY[1]);
        let (weeks, _) = ui.allocate_exact_size(vec2(width, 6.0 * height), Sense::hover());
        let mut pressed = None;
        for day in 1..=days_in(year, month) {
            let date = Date::new(year, month, day)?;
            let index = first.weekday() as usize + usize::from(day) - 1;
            let place = cell(weeks, 7, 6, index % 7, index / 7);
            let (text, name) = (day.to_string(), date.long());
            let key = date.number().to_string();
            let button = Button::new(Label::Text(&text), &name).id(&key).size(14.0);
            let button = if chosen == Some(date) {
                button.chosen(true)
            } else {
                button.marked(false)
            };
            if button.show(ui, place, self.colors).clicked() {
                pressed = Some(date);
            }
            if date == self.session.dates().today() {
                let line = Stroke::new(1.0, self.colors.accent[0]);
                ui.painter()
                    .rect_stroke(place, 4.0, line, StrokeKind::Inside);
            }
        }
        if by_key {
            // The key that opened it does not press a day too.
            self.follow_arrows(ui, id, true);
        }
        pressed
    }

    /// Moves the focus by a day or a week, also into another month.
    fn follow_arrows(&mut self, ui: &Ui, id: impl Fn(Date) -> eframe::egui::Id, by_key: bool) {
        let focused = ui.memory(|memory| memory.focused());
        if let Some(focused) = focused.filter(|_| !by_key) {
            let days = 1..=days_in(self.at.year(), self.at.month());
            let mut days = days.filter_map(|day| Date::new(self.at.year(), self.at.month(), day));
            let Some(date) = days.find(|date| id(*date) == focused) else {
                return;
            };
            *self.at = date;
        }
        let [back, on, up, down] = ui.input_mut(|input| {
            let keys = [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
            ];
            keys.map(|key| input.count_and_consume_key(Modifiers::NONE, key) as i64)
        });
        let days = on - back + 7 * (down - up);
        if days == 0 && focused.is_none() {
            return;
        }
        let number = u32::try_from(i64::from(self.at.number()) + days);
        if let Some(date) = number.ok().and_then(Date::from_number) {
            *self.at = date;
        }
        let id = id(*self.at);
        let arrows = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..EventFilter::default()
        };
        ui.memory_mut(|memory| {
            if memory.focused() != Some(id) {
                memory.request_focus(id);
            }
            memory.set_focus_lock_filter(id, arrows);
        });
    }

    /// Writes the answer, or why there is none. Returns the place of the answer.
    fn answer(&self, ui: &mut Ui, rect: Rect) -> Rect {
        let colors = self.colors;
        let mut top = rect.top() + 4.0;
        let mut write = |ui: &mut Ui, text: &str, name: &str, font: FontId, color| {
            let job = LayoutJob::simple(text.into(), font, color, rect.width());
            let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
            let size = vec2(rect.width(), galley.size().y);
            let place = Rect::from_min_size(pos2(rect.left(), top), size);
            ui.painter().galley(place.min, galley, color);
            display::name_place(ui, place, name, name);
            top = place.bottom() + 2.0;
            place
        };
        let answer = match self.session.dates().answer() {
            Ok(answer) => answer,
            Err(message) => {
                write(ui, message, message, fonts::text(16.0), colors.text);
                return Rect::NOTHING;
            }
        };
        const LARGEST: f32 = 26.0;
        let width = display::width(ui.ctx(), &answer.main, fonts::semibold(LARGEST));
        let size = (LARGEST * rect.width() / width.max(1.0)).floor();
        let font = fonts::semibold(size.clamp(14.0, LARGEST));
        let name = format!("Answer: {}", answer.main);
        let mut place = write(ui, &answer.main, &name, font, colors.text);
        if let Some(days) = answer.days {
            let text = format!("{} days", group_digits(&days.to_string()));
            place = place.union(write(ui, &text, &text, fonts::text(16.0), colors.dim));
        }
        for note in &answer.notes {
            write(ui, note, note, fonts::text(14.0), colors.notice);
        }
        place
    }
}

fn date_name(field: DateField) -> &'static str {
    match field {
        DateField::From | DateField::Start => "From",
        DateField::To => "To",
    }
}
