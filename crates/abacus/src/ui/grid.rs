//! The lines and numbers behind a graph.

use super::{fonts, theme::Colors};
use crate::session::{Look, Plane};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, pos2, vec2};

/// How far apart the lines are at least.
const NEAREST: f64 = 40.0;
/// About how wide a character of a label is.
const CHARACTER: f64 = 7.0;
const SIZE: f32 = 12.0;

/// The round numbers to write on an axis that goes from one value to another in so many points:
/// 1, 2 or 5 times a power of ten apart, and with room for each, but at least two of them.
pub fn labels(from: f64, to: f64, room: f64) -> Vec<(f64, String)> {
    let width = to - from;
    if !(width > 0.0 && width.is_finite() && room > 0.0) {
        return Vec::new();
    }
    let smallest = width * NEAREST / room;
    let mut power = smallest.log10().floor() as i32;
    let mut best = Vec::new();
    loop {
        for factor in [1, 2, 5] {
            let step = f64::from(factor) * 10f64.powi(power);
            if step < smallest && width / step > 3.0 {
                continue;
            }
            let labels = with_step(from, to, factor, power);
            if labels.len() < 2 && !best.is_empty() {
                return best;
            }
            let longest = labels.iter().map(|(_, text)| text.chars().count());
            let longest = longest.max().unwrap_or(0) as f64;
            let is_roomy = longest * CHARACTER + 12.0 <= step / width * room;
            best = labels;
            if is_roomy {
                return best;
            }
        }
        power += 1;
    }
}

/// The multiples of `factor * 10^power`.
fn with_step(from: f64, to: f64, factor: i32, power: i32) -> Vec<(f64, String)> {
    let step = f64::from(factor) * 10f64.powi(power);
    let (first, last) = ((from / step).ceil(), (to / step).floor());
    let largest = from.abs().max(to.abs());
    let count = (last - first).clamp(-1.0, 1000.0) as i32;
    (0..=count)
        .map(|index| {
            let times = (first + f64::from(index)) * f64::from(factor);
            // Dividing gives the number that is nearest.
            let value = if power < 0 {
                times / 10f64.powi(-power)
            } else {
                times * 10f64.powi(power)
            };
            (value, text(value, largest, power))
        })
        .collect()
}

/// Writes a multiple of `10^power`. The largest one tells whether they are all written with `e`.
fn text(value: f64, largest: f64, power: i32) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let text = if largest >= 1e7 || power < -5 && largest < 0.01 {
        let digits = (largest.log10().floor() as i32 - power).max(0);
        format!("{value:.*e}", digits as usize)
    } else {
        format!("{value:.*}", (-power).max(0) as usize)
    };
    text.replace('-', "−")
}

/// Where the axes are on the screen, or the edge that is nearest to them.
pub fn axes(rect: Rect, view: &Plane) -> (f32, f32) {
    let [x, y] = view.place([0.0; 2]);
    let clamp = |value: f64, size: f32| value.clamp(0.0, f64::from(size)) as f32;
    (
        rect.left() + clamp(x, rect.width()),
        rect.top() + clamp(y, rect.height()),
    )
}

/// Draws the lines and the numbers.
pub fn draw(painter: &Painter, rect: Rect, view: &Plane, colors: &Colors) {
    let (left, right) = view.across();
    let (low, high) = view.up();
    let across = labels(left, right, view.size[0]);
    let up = labels(low, high, view.size[1]);
    let x_of = |x: f64| rect.left() + view.place([x, 0.0])[0] as f32;
    let y_of = |y: f64| rect.top() + view.place([0.0, y])[1] as f32;
    let line = |is_axis: bool| {
        let color = if is_axis { colors.dim } else { colors.grid };
        Stroke::new(1.0, color)
    };
    for (x, _) in &across {
        painter.vline(x_of(*x).round() + 0.5, rect.y_range(), line(*x == 0.0));
    }
    for (y, _) in &up {
        painter.hline(rect.x_range(), y_of(*y).round() + 0.5, line(*y == 0.0));
    }

    let (axis_x, axis_y) = axes(rect, view);
    let inside = rect.shrink(2.0);
    let mut taken: Vec<Rect> = Vec::new();
    let mut write = |place, align, text: &str| {
        let galley = painter.layout_no_wrap(text.into(), fonts::text(SIZE), Color32::PLACEHOLDER);
        let place: Rect = Align2::anchor_size(align, place, galley.size());
        // Never outside, and never one over another.
        let right = (inside.right() - place.right()).min(0.0);
        let below = (inside.bottom() - place.bottom()).min(0.0);
        let into = vec2(
            right.max(inside.left() - place.left()),
            below.max(inside.top() - place.top()),
        );
        let is_far = into.length() > 24.0;
        let place = place.translate(into);
        if is_far || !inside.expand(0.5).contains_rect(place) {
            return;
        }
        if taken.iter().any(|other| other.intersects(place)) {
            return;
        }
        painter.rect_filled(place, 2.0, colors.panel.gamma_multiply(0.8));
        painter.galley(place.min, galley, colors.dim);
        taken.push(place.expand2(vec2(4.0, 0.0)));
    };
    let is_zero_seen = left < 0.0 && right > 0.0 && low < 0.0 && high > 0.0;
    if is_zero_seen {
        write(pos2(axis_x - 4.0, axis_y + 2.0), Align2::RIGHT_TOP, "0");
    }
    for (y, text) in &up {
        if *y != 0.0 || !is_zero_seen {
            write(pos2(axis_x - 4.0, y_of(*y)), Align2::RIGHT_CENTER, text);
        }
    }
    for (x, text) in &across {
        if *x != 0.0 || !is_zero_seen {
            write(pos2(x_of(*x), axis_y + 2.0), Align2::CENTER_TOP, text);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_round_and_differ() {
        for center in [0.0, 1.0, -3.7, 1_000_000.0, -1e10, 0.001] {
            for power in -11..13 {
                let half = 10f64.powi(power);
                if half < f64::abs(center) * 1e-10 {
                    continue;
                }
                for (part, room) in [(1.0, 150.0), (0.37, 292.0), (0.8, 600.0), (1.0, 2000.0)] {
                    let (from, to) = (center - part * half, center + half);
                    let all = labels(from, to, room);
                    let context = format!("{from} to {to} in {room}: {all:?}");
                    assert!(all.len() >= 2, "{context}");
                    assert!(all.len() as f64 <= room / 30.0, "{context}");
                    let step = all[1].0 - all[0].0;
                    let first = format!("{step:.1e}");
                    assert!(
                        ["1.0", "2.0", "5.0"]
                            .iter()
                            .any(|digit| first.starts_with(digit)),
                        "{context}"
                    );
                    for (value, text) in &all {
                        let read: f64 = text.replace('−', "-").parse().unwrap();
                        assert!((read - value).abs() <= 1e-6 * step.abs(), "{context}");
                        let near = 1e-6 * step;
                        assert!(*value >= from - near && *value <= to + near, "{context}");
                        assert!(*value != 0.0 || text == "0", "{context}");
                    }
                    for pair in all.windows(2) {
                        assert!(pair[0].1 != pair[1].1, "{context}");
                    }
                }
            }
        }
        let texts = |from, to| {
            let labels = labels(from, to, 292.0);
            labels.into_iter().map(|label| label.1).collect::<Vec<_>>()
        };
        assert_eq!(texts(-10.0, 10.0), ["−10", "−5", "0", "5", "10"]);
        assert_eq!(
            texts(0.0, 1.0),
            ["0.0", "0.2", "0.4", "0.6", "0.8", "1.0"].map(|t| if t == "0.0" { "0" } else { t })
        );
        assert!(labels(1_000_000.0, 1_000_000.001, 300.0).len() >= 2);
    }
}
