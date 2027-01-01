//! The handles below the line, for fingers.

use super::display::{self, Drawn};
use super::keypad::{Button, Label};
use super::{Command, clipboard, theme::Colors};
use crate::session::{Action, Edit, Line};
use eframe::egui::text::CCursor;
use eframe::egui::{
    self, Area, Context, Frame, Id, Margin, Order, Rect, Role, Stroke, Vec2, WidgetInfo, pos2, vec2,
};
use std::time::Duration;

/// The size of a ring.
const RADIUS: f32 = 8.0;
/// How far its center is below the text.
const BELOW: f32 = 12.0;
/// How far the centers of two rings are from each other at least.
const APART: f32 = 18.0;

/// What a handle moves.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Cursor,
    Start,
    End,
}

impl Part {
    const ALL: [Self; 3] = [Self::Cursor, Self::Start, Self::End];

    fn id(self) -> Id {
        Id::unique(self.name())
    }

    /// For screen readers.
    fn name(self) -> &'static str {
        match self {
            Self::Cursor => "Cursor handle",
            Self::Start => "Start of the selection",
            Self::End => "End of the selection",
        }
    }
}

/// One of the handles.
struct Handle {
    part: Part,
    /// The character that it is before.
    at: usize,
    /// The place of that in the window.
    caret: Rect,
    /// The center of its ring, from left to right.
    ring: f32,
    /// Where it can be touched.
    place: Rect,
}

/// How a handle is being dragged.
#[derive(Clone, Copy)]
struct Grip {
    /// How far to the right of its place in the text it was grabbed.
    beside: f32,
    /// Where the finger was then.
    start: f32,
    /// When the line was scrolled last.
    scrolled: f64,
    /// Whether the finger has gone anywhere.
    is_moved: bool,
}

/// Whether a finger is on a handle or the bar, or has just left it.
pub fn is_held(ctx: &Context) -> bool {
    let finger = ctx.input(|input| {
        let pointer = &input.pointer;
        let is_there = pointer.any_down() || pointer.any_released();
        pointer.interact_pos().filter(|_| is_there)
    });
    let bar = ctx.read_response(bar_id());
    let is_on_bar = bar.is_some_and(|bar| finger.is_some_and(|at| bar.rect.contains(at)));
    is_on_bar || Part::ALL.into_iter().any(|part| is_part_held(ctx, part))
}

fn bar_id() -> Id {
    Id::unique("selection bar")
}

fn is_part_held(ctx: &Context, part: Part) -> bool {
    let handle = ctx.read_response(part.id());
    handle.is_some_and(|handle| {
        handle.is_pointer_button_down_on() || handle.drag_started() || handle.drag_stopped()
    })
}

/// Whether a finger has just left a handle without moving it.
fn is_tapped(ctx: &Context, part: Part) -> bool {
    let is_over = (ctx.read_response(part.id())).is_some_and(|handle| handle.drag_stopped());
    let grip: Option<Grip> = ctx.data(|data| data.get_temp(part.id()));
    is_over && grip.is_some_and(|grip| !grip.is_moved)
}

/// Shows a handle below the cursor of the line, or one below each end of the selection, over
/// everything else. Returns where one was dragged. A tap on that of the cursor offers to paste, or
/// takes the offer back.
pub fn show(ctx: &Context, line: &Line, offers_paste: bool, colors: &Colors) -> Option<Command> {
    let drawn: Drawn = ctx.data(|data| data.get_temp(display::line_id()))?;
    let text = line.text();
    let (anchor, cursor) = line.selection();
    let to_char = |byte: usize| text[..byte].chars().count();
    let (start, end) = (to_char(anchor.min(cursor)), to_char(anchor.max(cursor)));
    let mut handles = if start == end {
        vec![Handle::new(ctx, &drawn, Part::Cursor, start)]
    } else {
        let mut first = Handle::new(ctx, &drawn, Part::Start, start);
        let mut last = Handle::new(ctx, &drawn, Part::End, end);
        let missing = (APART - (last.ring - first.ring)).max(0.0);
        first.ring -= missing / 2.0;
        last.ring += missing / 2.0;
        let middle = first.ring.midpoint(last.ring);
        first.place.max.x = first.place.max.x.min(middle);
        last.place.min.x = last.place.min.x.max(middle);
        vec![first, last]
    };
    handles.retain(|handle| {
        // The cursor is always in sight, or is about to be.
        handle.part == Part::Cursor
            || is_part_held(ctx, handle.part)
            || (drawn.visible.x_range().expand(1.0)).contains(handle.caret.center().x)
    });
    let mut moved = None;
    for handle in &handles {
        let to = handle.show(ctx, &drawn, colors);
        moved = to.map(|to| (handle.part, to)).or(moved);
    }
    if is_tapped(ctx, Part::Cursor) {
        return Some(Command::OfferPaste(!offers_paste));
    }
    let (part, to) = moved?;
    let to_byte = |index: usize| {
        let mut starts = text.char_indices().map(|(byte, _)| byte);
        starts.nth(index).unwrap_or(text.len())
    };
    // The text field scrolls to its cursor, so that is the end that moves.
    let (anchor, cursor) = match part {
        Part::Cursor => (to, to),
        Part::Start => (end, to.min(end - 1)),
        Part::End => (start, to.max(start + 1)),
    };
    let (anchor, cursor) = (to_byte(anchor), to_byte(cursor));
    let is_new = match part {
        Part::Cursor | Part::Start => cursor != to_byte(start),
        Part::End => cursor != to_byte(end),
    };
    is_new.then_some(Command::Act(Action::Edit(Edit::Select { anchor, cursor })))
}

impl Handle {
    fn new(ctx: &Context, drawn: &Drawn, part: Part, at: usize) -> Self {
        let caret = drawn.galley.pos_from_cursor(CCursor::new(at));
        let caret = caret.translate(drawn.at.to_vec2());
        let window = ctx.content_rect();
        let size = vec2(44.0, 36.0);
        let top = caret.bottom().min(window.bottom() - size.y);
        let ring = caret.center().x;
        let left = (ring - size.x / 2.0).clamp(0.0, (window.right() - size.x).max(0.0));
        Self {
            part,
            at,
            caret,
            ring,
            place: Rect::from_min_size(pos2(left, top), size),
        }
    }

    /// Draws it. Returns the character that it was dragged to.
    fn show(&self, ctx: &Context, drawn: &Drawn, colors: &Colors) -> Option<usize> {
        /// How close to the edge of the line it scrolls, and how many seconds each character takes.
        const EDGE: f32 = 8.0;
        const PACE: f64 = 0.05;
        /// How far a finger moves without meaning to.
        const STILL: f32 = 3.0;

        let (id, place, caret) = (self.part.id(), self.place, self.caret);
        let area = Area::new(id.with("area"))
            .order(Order::Foreground)
            .fixed_pos(place.min)
            .constrain(false)
            .movable(false)
            .fade_in(false);
        let shown = area.show(ctx, |ui| {
            ui.allocate_exact_size(place.size(), egui::Sense::hover());
            let center = pos2(self.ring, place.top() + BELOW);
            // A hollow ring in the color of the cursor, like the one of Windows.
            let outline = Stroke::new(1.5, colors.text);
            // That of a neighbor may be over the edge.
            let painter = ui.painter().with_clip_rect(ctx.content_rect());
            painter.line_segment([caret.center_bottom(), center], outline);
            painter.circle(center, RADIUS, colors.panel, outline);
            ui.interact(place, id, egui::Sense::drag())
        });
        let response = shown.inner;
        response.widget_info(|| WidgetInfo::labeled(Role::Label, true, self.part.name()));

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
                is_moved: false,
            };
            ctx.data_mut(|data| data.insert_temp(id, grip));
        }
        let mut grip: Grip = ctx.data(|data| data.get_temp(id))?;
        if !grip.is_moved && (finger.x - grip.start).abs() > STILL {
            grip.is_moved = true;
            ctx.data_mut(|data| data.insert_temp(id, grip));
        }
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
        if !is_left && !is_right {
            return Some(character(x));
        }
        ctx.request_repaint_after(Duration::from_secs_f64(PACE));
        if now - grip.scrolled < PACE {
            return None;
        }
        let grip = Grip {
            scrolled: now,
            ..grip
        };
        ctx.data_mut(|data| data.insert_temp(id, grip));
        Some(if is_left {
            character(visible.left()).min(self.at).saturating_sub(1)
        } else {
            character(visible.right()).max(self.at) + 1
        })
    }
}

/// Shows what can be done with the selection, near it but inside `visible`. Without one, it can
/// offer to paste. There is nothing while a handle is dragged. Returns what was pressed.
pub fn bar(
    ctx: &Context,
    line: &Line,
    visible: Rect,
    offers_paste: bool,
    colors: &Colors,
) -> Option<Command> {
    /// The size of a button, which is enough for a finger.
    const BUTTON: Vec2 = vec2(50.0, 36.0);
    /// The space between the bar and the line or the rings.
    const GAP: f32 = 4.0;

    let is_chosen = line.is_chosen();
    if !(is_chosen || offers_paste) || Part::ALL.into_iter().any(|part| is_part_held(ctx, part)) {
        return None;
    }
    let drawn: Drawn = ctx.data(|data| data.get_temp(display::line_id()))?;
    let (anchor, cursor) = line.selection();
    let [anchor, cursor] = [anchor, cursor].map(|byte| {
        let at = line.text()[..byte].chars().count();
        let caret = drawn.galley.pos_from_cursor(CCursor::new(at));
        caret.translate(drawn.at.to_vec2())
    });
    let mut buttons = vec![
        ("( )", "Brackets", Command::Act(Action::Edit(Edit::Open))),
        ("Cut", "Cut", Command::Cut),
        ("Copy", "Copy", Command::Copy),
    ];
    if !is_chosen {
        buttons.clear();
    }
    if clipboard::can_paste() {
        buttons.push(("Paste", "Paste", Command::Paste));
    }
    let frame = Frame::popup(&ctx.global_style()).inner_margin(Margin::same(4));
    let inside = vec2(BUTTON.x * buttons.len() as f32, BUTTON.y);
    let size = inside + frame.total_margin().sum();
    let above = anchor.top() - GAP - size.y;
    let below = anchor.bottom() + BELOW + RADIUS + GAP;
    // The ends may be scrolled out of sight.
    let shown = drawn.visible.x_range();
    let (one, other) = (
        shown.clamp(anchor.center().x),
        shown.clamp(cursor.center().x),
    );
    let last = (visible.right() - size.x).max(visible.left());
    let centered = (one.midpoint(other) - size.x / 2.0).clamp(visible.left(), last);
    // So that the rings have room between it and the selection.
    let beside = 2.0 * RADIUS + APART / 2.0;
    let before = one.min(other) - beside - size.x;
    let after = one.max(other) + beside;
    let (left, top) = if above >= visible.top() {
        (centered, above)
    } else if below + size.y <= visible.bottom() {
        (centered, below)
    } else if above + 2.0 * GAP >= visible.top() {
        // A phone on its side with its keyboard: close to the line and the edge of the window.
        (centered, above + GAP)
    } else {
        // This may cover other parts of the line, but not the selection.
        let left = if before >= visible.left() {
            before
        } else if after <= last {
            after
        } else {
            return None;
        };
        let top = (anchor.center().y - size.y / 2.0).min(visible.bottom() - size.y);
        (left, top.max(visible.top()))
    };
    let place = Rect::from_min_size(pos2(left, top), size);

    let area = Area::new(bar_id().with("area"))
        .order(Order::Foreground)
        .fixed_pos(place.min)
        .constrain(false)
        .movable(false)
        .fade_in(false);
    let shown = area.show(ctx, |ui| {
        ui.interact(place, bar_id(), egui::Sense::click());
        frame.show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(inside, egui::Sense::hover());
            let mut pressed = None;
            for (index, (label, name, command)) in buttons.into_iter().enumerate() {
                let start = rect.min + vec2(BUTTON.x * index as f32, 0.0);
                // The line keeps the focus.
                let button = Button::new(Label::Text(label), name).without_focus();
                let response = button.show(ui, Rect::from_min_size(start, BUTTON), colors);
                if response.clicked() {
                    pressed = Some(command);
                }
            }
            pressed
        })
    });
    shown.inner.inner
}
