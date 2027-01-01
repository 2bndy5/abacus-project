//! The handles below the line, for fingers.

use super::display::{self, Drawn};
use super::theme::Colors;
use crate::session::{Action, Edit, Line};
use eframe::egui::text::CCursor;
use eframe::egui::{self, Area, Context, Id, Order, Rect, Role, Stroke, WidgetInfo, pos2, vec2};
use std::time::Duration;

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
fn handle_id() -> Id {
    Id::unique("cursor handle")
}

/// Whether a finger is on the handle, or has just left it.
pub fn is_held(ctx: &Context) -> bool {
    let handle = ctx.read_response(handle_id());
    handle.is_some_and(|handle| {
        handle.is_pointer_button_down_on() || handle.drag_started() || handle.drag_stopped()
    })
}

/// Shows a handle below the cursor of the line, over everything else. Returns where it was dragged.
pub fn show(ctx: &Context, line: &Line, colors: &Colors) -> Option<Action> {
    const RADIUS: f32 = 8.0;
    /// How far its center is below the text.
    const BELOW: f32 = 12.0;
    /// How close to the edge of the line it scrolls, and how many seconds each character takes.
    const EDGE: f32 = 8.0;
    const PACE: f64 = 0.05;
    /// How far a finger moves without meaning to.
    const STILL: f32 = 3.0;

    let drawn: Drawn = ctx.data(|data| data.get_temp(display::line_id()))?;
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
