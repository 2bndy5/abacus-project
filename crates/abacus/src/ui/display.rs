//! The line and the answer.

use super::{fonts, theme::Colors};
use crate::math::{Item, Layout, group_digits, layout, shorten};
use crate::session::{
    Action, Answer, DecimalText, Edit, Line, Mistake, Mode, Session, Shown, WordShown,
};
use abacus_cas::Typed;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{
    self, Align, Align2, Area, Color32, Context, FontId, Frame, Galley, Id, Margin, Order, Painter,
    Popup, Pos2, Rect, Response, Role, ScrollArea, Shape, Stroke, SurrenderFocusOn, TextBuffer,
    TextEdit, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use std::ops::Range;
use std::sync::Arc;
use std::time::Duration;

/// The text field of the line.
pub fn line_id() -> Id {
    Id::unique("line")
}

/// Forgets the earlier lines that undo would bring back.
pub fn forget_undo(ctx: &Context) {
    if let Some(mut state) = TextEdit::load_state(ctx, line_id()) {
        state.clear_undoer();
        TextEdit::store_state(ctx, line_id(), state);
    }
}

/// Ends the word that the keyboard of a phone composes, or it would send the letters again.
pub fn end_composition(ctx: &Context) {
    ctx.memory_mut(|memory| memory.interrupt_ime());
    if let Some(old) = TextEdit::load_state(ctx, line_id()) {
        // The old state hides the cursor until the keyboard ends the word itself.
        let mut state = TextEditState::default();
        state.set_undoer(old.undoer());
        TextEdit::store_state(ctx, line_id(), state);
    }
}

/// Shows the line for editing. Returns what was changed in ways only the text field knows, such as
/// moving the cursor.
pub fn line(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Action> {
    let mistake = match (session.mode(), session.words().shown(), session.shown()) {
        (Mode::Programmer, WordShown::Mistake(mistake), _) => Some(mistake),
        (Mode::Programmer, ..) => None,
        (_, _, Shown::Mistake(mistake)) => Some(mistake),
        _ => None,
    };
    let is_repl = session.mode() == Mode::Repl;
    let look = Look {
        name: "Calculation",
        align: if is_repl {
            Align2::LEFT_CENTER
        } else {
            Align2::RIGHT_CENTER
        },
        keeps_focus: is_repl,
        // A menu can be reached with it.
        keeps_tab: is_repl && !Popup::is_any_open(ui.ctx()),
        size: 20.0,
        mistake: mistake.and_then(|mistake| mistake.span.clone()),
        closed: session.closed(),
        is_math: true,
        has_items: session.mode() != Mode::Programmer,
    };
    edit(ui, rect, session.line(), look, colors)
}

/// How a line is shown for editing.
pub struct Look<'a> {
    /// Its name, for screen readers.
    pub name: &'a str,
    /// The side it starts from.
    pub align: Align2,
    /// Whether it keeps the focus while something else is pressed.
    pub keeps_focus: bool,
    /// Whether the Tab key does not move the focus by itself.
    pub keeps_tab: bool,
    /// The size of the text, if the line is not too long.
    pub size: f32,
    /// What is wrong, if that should be marked.
    pub mistake: Option<Range<usize>>,
    /// What the value below belongs to, if that is not the whole line.
    pub closed: Option<Range<usize>>,
    /// Whether it is written with the signs of math, such as `÷`.
    pub is_math: bool,
    /// Whether a double tap takes a function with its brackets, not just letters and digits.
    pub has_items: bool,
}

/// Shows any line for editing, in the one text field that the window has. Returns what was changed.
pub fn edit(
    ui: &mut Ui,
    rect: Rect,
    line: &Line,
    look: Look<'_>,
    colors: &Colors,
) -> Option<Action> {
    let mut text = line.text().to_string();
    let mistake = look.mistake.map(|span| visible(&text, &span));
    let closed = look.closed.map(|span| visible(&text, &span));

    // A long line gets smaller before it starts to scroll.
    let shown = |text: &str| {
        if look.is_math {
            shown_as(text)
        } else {
            text.to_string()
        }
    };
    let measure = |size| width(ui.ctx(), &shown(&text), fonts::text(size));
    let largest = look.size;
    let fits = largest * rect.width() / measure(largest).max(1.0);
    let size = fits.clamp((0.7 * largest).max(12.0), largest);
    let size = size.floor();

    let (anchor, cursor) = line.selection();
    let to_char = |byte: usize| CCursor::new(text[..byte].chars().count());
    let before = CCursorRange {
        secondary: to_char(anchor),
        primary: to_char(cursor),
        h_pos: None,
    };
    let mut state = TextEdit::load_state(ui.ctx(), line_id()).unwrap_or_default();
    state.cursor.set_char_range(Some(before));
    TextEdit::store_state(ui.ctx(), line_id(), state);

    let mut layouter = |ui: &Ui, buffer: &dyn TextBuffer, _: f32| {
        let text = shown(buffer.as_str());
        let mut job = LayoutJob {
            break_on_newline: false,
            keep_trailing_whitespace: true,
            ..LayoutJob::default()
        };
        let plain = TextFormat::simple(fonts::text(size), colors.text);
        let wrong = TextFormat {
            underline: Stroke::new(1.5, colors.mistake),
            ..TextFormat::simple(fonts::text(size), colors.mistake)
        };
        let dim = TextFormat::simple(fonts::text(size), colors.dim);
        let (part, inside, outside) = match (&mistake, &closed) {
            (Some(part), _) => (part.clone(), &wrong, &plain),
            (None, Some(part)) => (part.clone(), &plain, &dim),
            (None, None) => (0..0, &plain, &plain),
        };
        let mut position = 0;
        for (length, format) in [
            (part.start, outside),
            (part.len(), inside),
            (usize::MAX, outside),
        ] {
            let part: String = (text.chars().skip(position)).take(length).collect();
            position = position.saturating_add(length);
            if !part.is_empty() || text.is_empty() {
                job.append(&part, 0.0, format.clone());
            }
        }
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    let mut place = ui.new_child(UiBuilder::new().max_rect(rect));
    // A tap on the handle would take the focus from the line, and close the keyboard of a phone.
    let is_held = look.keeps_focus || is_handle_held(ui.ctx());
    let usual = ui.options(|options| options.input_options.surrender_focus_on);
    if is_held {
        let never = SurrenderFocusOn::Never;
        (ui.ctx()).options_mut(|options| options.input_options.surrender_focus_on = never);
    }
    let output = TextEdit::singleline(&mut text)
        .id(line_id())
        .frame(Frame::NONE)
        .margin(Margin::ZERO)
        .desired_width(rect.width())
        .min_size(rect.size())
        .align(look.align)
        .return_key(None)
        .lock_focus(look.keeps_tab)
        .layouter(&mut layouter)
        .show(&mut place);
    if is_held {
        (ui.ctx()).options_mut(|options| options.input_options.surrender_focus_on = usual);
    }
    let drawn = Drawn {
        galley: output.galley.clone(),
        at: output.galley_pos,
        visible: output.text_clip_rect,
    };
    ui.data_mut(|data| data.insert_temp(line_id(), drawn));
    output.response.widget_info(|| {
        let mut info = WidgetInfo::text_edit(true, line.text(), &text, "");
        info.label = Some(look.name.into());
        info
    });

    let after = output.state.cursor.char_range().unwrap_or(before);
    let to_byte = |cursor: CCursor| {
        let mut starts = text.char_indices().map(|(byte, _)| byte);
        starts.nth(cursor.index.0).unwrap_or(text.len())
    };
    let (anchor, cursor) = (to_byte(after.secondary), to_byte(after.primary));
    if text != line.text() {
        return Some(Action::Edit(Edit::Write {
            text,
            anchor,
            cursor,
        }));
    }
    if let Some(at) = chosen_at(
        ui.ctx(),
        &output.response,
        &output.galley,
        output.galley_pos,
    ) {
        let at = to_byte(CCursor::new(at));
        let item = if look.has_items {
            line.item_at(at)
        } else {
            line.word_at(at)
        };
        return item.map(|item| {
            Action::Edit(Edit::Select {
                anchor: item.start,
                cursor: item.end,
            })
        });
    }
    if is_long_press(ui.ctx()) {
        return None;
    }
    // Losing the focus to a key also moves the cursor, but the key acts on what was selected.
    let is_moved = output.response.has_focus() && (anchor, cursor) != line.selection();
    is_moved.then_some(Action::Edit(Edit::Select { anchor, cursor }))
}

/// Marks a long press that selected something.
fn long_press_id() -> Id {
    line_id().with("long press")
}

/// The character that was tapped twice or pressed long.
fn chosen_at(ctx: &Context, line: &Response, galley: &Galley, at: Pos2) -> Option<usize> {
    let is_long = line.long_touched();
    if !is_long && !line.double_clicked() {
        return None;
    }
    ctx.data_mut(|data| data.insert_temp(long_press_id(), is_long));
    let x = ctx.input(|input| input.pointer.interact_pos())?.x - at.x;
    let nearest = galley.cursor_from_pos(vec2(x, galley.size().y / 2.0));
    let is_before = x < galley.pos_from_cursor(nearest).center().x;
    Some(nearest.index.0.saturating_sub(usize::from(is_before)))
}

/// Whether a finger is still down after a long press. The text field takes that for a drag, and
/// would select up to the finger.
fn is_long_press(ctx: &Context) -> bool {
    let is_held = ctx.data(|data| data.get_temp(long_press_id()) == Some(true));
    if is_held && !ctx.input(|input| input.pointer.any_down()) {
        ctx.data_mut(|data| data.insert_temp(long_press_id(), false));
    }
    is_held
}

/// Where the text of the line was drawn last.
#[derive(Clone)]
struct Drawn {
    galley: Arc<Galley>,
    at: Pos2,
    visible: Rect,
}

/// How the handle is being dragged.
#[derive(Clone, Copy)]
struct Grip {
    /// How far to the right of the cursor it was grabbed.
    beside: f32,
    /// Where the finger was then.
    start: f32,
    /// When the line was scrolled last.
    scrolled: f64,
}

/// The handle below the cursor.
pub fn handle_id() -> Id {
    Id::unique("cursor handle")
}

/// Whether a finger is on the handle, or has just left it.
pub fn is_handle_held(ctx: &Context) -> bool {
    let handle = ctx.read_response(handle_id());
    handle.is_some_and(|handle| {
        handle.is_pointer_button_down_on() || handle.drag_started() || handle.drag_stopped()
    })
}

/// Shows a handle below the cursor of the line, over everything else. Returns where it was dragged.
pub fn handle(ctx: &Context, line: &Line, colors: &Colors) -> Option<Action> {
    const RADIUS: f32 = 8.0;
    /// How far its center is below the text.
    const BELOW: f32 = 12.0;
    /// How close to the edge of the line it scrolls, and how many seconds each character takes.
    const EDGE: f32 = 8.0;
    const PACE: f64 = 0.05;
    /// How far a finger moves without meaning to.
    const STILL: f32 = 3.0;

    let drawn: Drawn = ctx.data(|data| data.get_temp(line_id()))?;
    let text = line.text();
    let (_, cursor) = line.selection();
    let at = text[..cursor].chars().count();
    let caret = drawn.galley.pos_from_cursor(CCursor::new(at));
    let caret = caret.translate(drawn.at.to_vec2());

    let window = ctx.content_rect();
    let size = vec2(44.0, 36.0);
    let top = caret.bottom().min(window.bottom() - size.y);
    let left = (caret.center().x - size.x / 2.0).clamp(0.0, (window.right() - size.x).max(0.0));
    let place = Rect::from_min_size(pos2(left, top), size);
    let area = Area::new(handle_id().with("area"))
        .order(Order::Foreground)
        .fixed_pos(place.min)
        .constrain(false)
        .movable(false)
        .fade_in(false);
    let shown = area.show(ctx, |ui| {
        ui.allocate_exact_size(size, egui::Sense::hover());
        let center = pos2(caret.center().x, top + BELOW);
        // A hollow ring in the color of the cursor, like the one of Windows.
        let outline = Stroke::new(1.5, colors.text);
        ui.painter()
            .line_segment([pos2(center.x, caret.bottom()), center], outline);
        ui.painter().circle(center, RADIUS, colors.panel, outline);
        ui.interact(place, handle_id(), egui::Sense::drag())
    });
    let response = shown.inner;
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, "Cursor handle"));

    let finger = response.interact_pointer_pos()?;
    if !response.dragged() {
        return None;
    }
    let now = ctx.input(|input| input.time);
    if response.drag_started() {
        let grip = Grip {
            beside: finger.x - caret.center().x,
            start: finger.x,
            scrolled: now,
        };
        ctx.data_mut(|data| data.insert_temp(handle_id(), grip));
    }
    let grip: Grip = ctx.data(|data| data.get_temp(handle_id()))?;
    // A browser that cancels a touch does not say that the pointer is gone.
    if !ctx.input(|input| input.any_touches()) {
        return None;
    }
    let x = finger.x - grip.beside;
    let character = |x: f32| {
        let inside = vec2(x - drawn.at.x, drawn.galley.size().y / 2.0);
        drawn.galley.cursor_from_pos(inside).index.0
    };
    let whole = drawn.galley.rect.translate(drawn.at.to_vec2());
    let visible = drawn.visible;
    // After scrolling, the handle is at the edge. Touching it there is no wish to go on.
    let moved = finger.x - grip.start;
    let is_left =
        whole.left() < visible.left() - 0.5 && x < visible.left() + EDGE && moved < -STILL;
    let is_right =
        whole.right() > visible.right() + 0.5 && x > visible.right() - EDGE && moved > STILL;
    let to = if is_left || is_right {
        ctx.request_repaint_after(Duration::from_secs_f64(PACE));
        if now - grip.scrolled < PACE {
            return None;
        }
        let grip = Grip {
            scrolled: now,
            ..grip
        };
        ctx.data_mut(|data| data.insert_temp(handle_id(), grip));
        // The text field scrolls to its cursor.
        if is_left {
            character(visible.left()).min(at).saturating_sub(1)
        } else {
            character(visible.right()).max(at) + 1
        }
    } else {
        character(x)
    };
    let mut starts = text.char_indices().map(|(byte, _)| byte);
    let to = starts.nth(to).unwrap_or(text.len());
    (to != cursor).then_some(Action::Edit(Edit::Select {
        anchor: to,
        cursor: to,
    }))
}

/// The line with a real minus sign, one character for each.
pub fn shown_as(text: &str) -> String {
    text.replace('-', "−").replace('*', "×").replace('/', "÷")
}

/// The characters to underline. Where something is missing, that is the one before it.
fn visible(text: &str, span: &Range<usize>) -> Range<usize> {
    let to_char = |byte: usize| {
        let byte = text.floor_char_boundary(byte);
        text[..byte].chars().count()
    };
    let (start, end) = (to_char(span.start), to_char(span.end));
    if start < end {
        return start..end;
    }
    start.saturating_sub(1)..start.max(1)
}

/// How wide a text is.
pub fn width(ctx: &Context, text: &str, font: FontId) -> f32 {
    let galley = |fonts: &mut egui::epaint::FontsView<'_>| {
        fonts.layout_no_wrap(text.into(), font, Color32::PLACEHOLDER)
    };
    ctx.fonts_mut(galley).size().x
}

/// A font for a size.
type Font = fn(f32) -> FontId;

/// One of the forms of an answer.
enum Form<'a> {
    Math(&'a Typed),
    Text(String),
}

impl Form<'_> {
    fn arrange(&self, ctx: &Context, size: f32, font: Font) -> Layout {
        let measure = |text: &str, size| width(ctx, text, font(size));
        match self {
            Form::Math(typed) => layout(typed, size, &measure),
            Form::Text(text) => Layout {
                size: (measure(text, size), 0.94 * size),
                items: vec![Item::Text {
                    text: text.clone(),
                    x: 0.0,
                    y: 0.74 * size,
                    size,
                }],
            },
        }
    }

    /// Arranges it as large as fits, within limits.
    fn fit(&self, ctx: &Context, place: Rect, largest: f32, smallest: f32, font: Font) -> Layout {
        let at_largest = self.arrange(ctx, largest, font);
        let (width, height) = at_largest.size;
        let fits = (place.width() / width).min(place.height() / height);
        if fits >= 1.0 {
            return at_largest;
        }
        self.arrange(ctx, (largest * fits).floor().max(smallest), font)
    }
}

/// The main form of an answer and the other one, if they differ.
fn forms(answer: &Answer) -> (Option<Form<'_>>, Option<Form<'_>>) {
    let exact = answer.exact.as_ref().map(|text| match &answer.drawn {
        Some(typed) => Form::Math(typed),
        None => Form::Text(text.clone()),
    });
    let decimal = answer.decimal.as_ref();
    let is_same = decimal.is_some_and(|decimal| answer.exact.as_ref() == Some(&decimal.text));
    let decimal = decimal.map(|decimal| Form::Text(group_digits(&decimal.marked())));
    match (exact, decimal) {
        (exact, _) if is_same => (exact, None),
        (None, decimal) => (decimal, None),
        (exact, decimal) if answer.decimal_first && decimal.is_some() => (decimal, exact),
        forms => forms,
    }
}

/// What a form says, for screen readers.
fn name(answer: &Answer, form: &Form<'_>) -> String {
    match form {
        Form::Math(_) => answer.exact.clone().unwrap_or_default(),
        Form::Text(text) => text.clone(),
    }
}

/// The main form of an answer, for screen readers.
pub fn main_name(answer: &Answer) -> String {
    let (main, _) = forms(answer);
    main.map(|form| name(answer, &form)).unwrap_or_default()
}

/// Draws the main form of an answer in a list. If it is too long, a shorter decimal stands for it.
/// Without a decimal, what does not fit is cut off.
pub fn in_list(ui: &Ui, place: Rect, answer: &Answer, color: Color32) {
    let Some((layout, _)) = main_in(ui.ctx(), place, answer) else {
        return;
    };
    let x = place.left().max(place.right() - layout.size.0);
    let corner = pos2(x, place.center().y - layout.size.1 / 2.0);
    let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
    draw(&painter, corner, &layout, fonts::semibold, color);
}

/// The main form of an answer as large as it fits a place in a list. Also says whether a shorter
/// decimal stands for it.
fn main_in(ctx: &Context, place: Rect, answer: &Answer) -> Option<(Layout, bool)> {
    const SMALLEST: f32 = 12.0;
    let form = forms(answer).0?;
    let layout = form.fit(ctx, place, 20.0, SMALLEST, fonts::semibold);
    if let Some(decimal) = answer.decimal.as_ref()
        && layout.size.0 > place.width()
    {
        let short = shortened(ctx, decimal, place.width(), fonts::semibold(SMALLEST));
        return Some((short.arrange(ctx, SMALLEST, fonts::semibold), true));
    }
    Some((layout, false))
}

/// A decimal with as many digits as fit.
fn shortened(ctx: &Context, decimal: &DecimalText, room: f32, font: FontId) -> Form<'static> {
    let fits = |text: &str| width(ctx, text, font.clone()) <= room;
    Form::Text(shorten(&decimal.marked(), fits))
}

/// The space between both forms of an answer, in the REPL.
const BETWEEN_FORMS: f32 = 4.0;

/// Both forms of an answer below its line, in the REPL.
pub struct PairAnswer {
    main: Option<Layout>,
    other: Option<Layout>,
}

impl PairAnswer {
    /// Arranges an answer for a width.
    pub fn new(ctx: &Context, width: f32, answer: &Answer) -> Self {
        const HIGHEST: f32 = 72.0;
        const SMALLEST: f32 = 11.0;
        let place = |height| Rect::from_min_size(Pos2::ZERO, vec2(width, height));
        let (main, is_short) = main_in(ctx, place(HIGHEST), answer).unzip();
        // A short decimal in place of the exact form is the other one already.
        let is_there = is_short == Some(true) && !answer.decimal_first;
        let other = forms(answer).1.filter(|_| !is_there);
        let other = other.and_then(|form| {
            let layout = form.fit(ctx, place(HIGHEST / 2.0), 13.0, SMALLEST, fonts::text);
            if layout.size.0 <= width {
                return Some(layout);
            }
            // An exact form is not cut.
            let decimal = answer.decimal.as_ref().filter(|_| !answer.decimal_first)?;
            let short = shortened(ctx, decimal, width, fonts::text(SMALLEST));
            Some(short.arrange(ctx, SMALLEST, fonts::text))
        });
        Self { main, other }
    }

    /// How much room both need.
    pub fn height(&self) -> f32 {
        let height = |form: &Option<Layout>| form.as_ref().map_or(0.0, |form| form.size.1);
        height(&self.main)
            + self.other.as_ref().map_or(0.0, |_| BETWEEN_FORMS)
            + height(&self.other)
    }

    /// Draws them at the right of a place, from its top.
    pub fn draw(&self, ui: &Ui, place: Rect, colors: &Colors) {
        let mut top = place.top();
        let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
        let forms = [
            (&self.main, fonts::semibold as Font, colors.text),
            (&self.other, fonts::text as Font, colors.dim),
        ];
        for (form, font, color) in forms {
            let Some(layout) = form else { continue };
            let x = place.left().max(place.right() - layout.size.0);
            draw(&painter, pos2(x, top), layout, font, color);
            top += layout.size.1 + BETWEEN_FORMS;
        }
    }
}

/// Shows the answer of the converter. If that is rounded, its exact
/// form stands in `beside`, if it has room there.
pub fn converted(
    ui: &mut Ui,
    rect: Rect,
    beside: Rect,
    session: &Session,
    is_slow: bool,
    colors: &Colors,
) {
    if is_slow {
        let form = Form::Text("Working…".into());
        show(ui, rect, &form, 15.0, 15.0, colors.dim, "Working");
        return;
    }
    if let Shown::Mistake(mistake) = session.shown() {
        explain(ui, rect, mistake, colors);
        return;
    }
    let Some(converted) = session.converted() else {
        return;
    };
    let is_preview = matches!(session.shown(), Shown::Preview(_));
    let color = if is_preview { colors.dim } else { colors.text };
    let (main, other) = forms(&converted.answer);
    if let Some(form) = &main {
        let name = format!("Answer: {}", name(&converted.answer, form));
        show(ui, rect, form, 40.0, 18.0, color, &name);
    }
    let decimal = converted.answer.decimal.as_ref();
    let is_rounded = decimal.is_some_and(|decimal| decimal.rounded);
    // Nobody thinks of money as a fraction.
    let is_money = converted.rates.is_some();
    if let Some(form) = other.filter(|_| is_rounded && !is_money) {
        let (width, height) = form.fit(ui.ctx(), beside, 16.0, 11.0, fonts::text).size;
        if width <= beside.width() && height <= beside.height() {
            let name = format!("Also: {}", name(&converted.answer, &form));
            show(ui, beside, &form, 16.0, 11.0, colors.dim, &name);
        }
    }
}

/// Shows the answer, or what is wrong.
pub fn answer(ui: &mut Ui, rect: Rect, session: &Session, is_slow: bool, colors: &Colors) {
    // The REPL has less room, and nothing stands for its empty line.
    let is_repl = session.mode() == Mode::Repl;
    let is_empty = session.line().text().is_empty();
    if is_repl && is_empty {
        return;
    }
    // In a low window, it only has room for the main form.
    let is_low = is_repl && rect.height() < 40.0;
    let (height, largest) = match (is_repl, is_low) {
        (_, true) => (0.0, 20.0),
        (true, _) => (22.0, 24.0),
        _ => (34.0, 40.0),
    };
    let (above, below) = rect.split_top_bottom_at_y((rect.bottom() - height).max(rect.top()));
    if is_slow {
        let form = Form::Text("Working…".into());
        let place = if is_low { above } else { below };
        show(ui, place, &form, 15.0, 15.0, colors.dim, "Working");
    }
    match session.shown() {
        Shown::Nothing if is_empty => {
            show(
                ui,
                above,
                &Form::Text("0".into()),
                40.0,
                40.0,
                colors.text,
                "Answer: 0",
            );
        }
        Shown::Nothing => {}
        Shown::Mistake(mistake) => explain(ui, rect, mistake, colors),
        // It belongs to an older line.
        Shown::Preview(_) if is_slow => {}
        Shown::Preview(answer) | Shown::Final(answer) => {
            let is_final = matches!(session.shown(), Shown::Final(_));
            let color = if is_final { colors.text } else { colors.dim };
            let (main, other) = forms(answer);
            if let Some(form) = &main {
                show(
                    ui,
                    above,
                    form,
                    largest,
                    18.0,
                    color,
                    &answer_name(session, &name(answer, form)),
                );
            }
            if let Some(form) = other.filter(|_| !is_slow && !is_low) {
                let name = format!("Also: {}", name(answer, &form));
                show(ui, below, &form, 16.0, 13.0, colors.dim, &name);
            }
        }
    }
}

/// What screen readers say about the answer, or about the value of a bracket.
pub fn answer_name(session: &Session, value: &str) -> String {
    match session.closed() {
        Some(closed) => {
            let part = shown_as(&session.line().text()[closed]);
            format!("Value of {part}: {value}")
        }
        None => format!("Answer: {value}"),
    }
}

/// Cuts names that are too long to be read.
fn shorten_names(text: &str) -> String {
    const LONGEST: usize = 24;
    let mut short = String::new();
    let mut length = 0;
    for c in text.chars() {
        length = if c.is_alphanumeric() || c == '_' {
            length + 1
        } else {
            0
        };
        match length.cmp(&LONGEST) {
            std::cmp::Ordering::Less => short.push(c),
            std::cmp::Ordering::Equal => short.push('…'),
            std::cmp::Ordering::Greater => {}
        }
    }
    short
}

/// Says what is wrong.
pub fn explain(ui: &mut Ui, rect: Rect, mistake: &Mistake, colors: &Colors) {
    let message = shorten_names(&mistake.message);
    let job = LayoutJob {
        halign: Align::RIGHT,
        ..LayoutJob::simple(
            message.clone(),
            fonts::text(17.0),
            colors.text,
            rect.width(),
        )
    };
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let corner = pos2(rect.right(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(corner, galley, colors.text);
    name_place(ui, rect, "mistake", &message);
}

/// Tells screen readers what stands in a place.
pub fn name_place(ui: &Ui, rect: Rect, id: &str, name: &str) {
    let response = ui.interact(rect, ui.scope_id().with(id), egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}

/// Draws a form at the right of its place. If it is still too large at the smallest size, it can
/// be scrolled.
fn show(
    ui: &mut Ui,
    place: Rect,
    form: &Form<'_>,
    largest: f32,
    smallest: f32,
    color: Color32,
    name: &str,
) {
    // What matters most stands out.
    let font = if largest > 20.0 {
        fonts::semibold
    } else {
        fonts::text
    };
    let layout = form.fit(ui.ctx(), place, largest, smallest, font);
    let size = vec2(layout.size.0, layout.size.1);
    let response = ui.interact(
        place,
        ui.scope_id().with(("answer", largest as i32)),
        egui::Sense::hover(),
    );
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    if size.x <= place.width() + 1.0 && size.y <= place.height() + 1.0 {
        let corner = pos2(place.right() - size.x, place.center().y - size.y / 2.0);
        draw(ui.painter(), corner, &layout, font, color);
        return;
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(place).id_salt(name));
    // Otherwise it would be at least 64 points high, and lie over what is below.
    ScrollArea::both()
        .min_scrolled_width(0.0)
        .min_scrolled_height(0.0)
        .auto_shrink(false)
        .show(&mut child, |ui| {
            let room = size.max(ui.available_size());
            let (_, response) = ui.allocate_space(room);
            let corner = pos2(
                response.left().max(response.right() - size.x),
                response.center().y - size.y / 2.0,
            );
            draw(ui.painter(), corner, &layout, font, color);
        });
}

fn draw(painter: &Painter, corner: egui::Pos2, layout: &Layout, font: Font, color: Color32) {
    for item in &layout.items {
        match item {
            Item::Text { text, x, y, size } => {
                let galley = painter.layout_no_wrap(text.clone(), font(*size), color);
                let row = galley.rows.first();
                let baseline = row.and_then(|row| Some(row.pos.y + row.glyphs.first()?.pos.y));
                let top = corner + vec2(*x, y - baseline.unwrap_or(0.0));
                painter.galley(top, galley, color);
            }
            Item::Line { points, width } => {
                let points = points.iter().map(|(x, y)| corner + vec2(*x, *y));
                painter.add(Shape::line(points.collect(), Stroke::new(*width, color)));
            }
        }
    }
}

/// Writes a line of text.
pub fn label(ui: &mut Ui, place: egui::Pos2, text: &str, color: Color32) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.into(), fonts::text(15.0), color);
    let rect = Rect::from_min_size(place, galley.size());
    ui.painter().galley(place, galley, color);
    let response = ui.interact(rect, ui.scope_id().with(text), egui::Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
}
