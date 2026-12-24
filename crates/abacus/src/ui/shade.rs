//! The shaded part of a graph.

use super::graph::to_screen;
use crate::session::{Graph, GraphLine};
use eframe::egui::{Color32, Mesh, Rect};

type Point = [f64; 2];

/// Fills the part that is measured, as far as its curve is drawn.
pub fn mesh(graph: &Graph, rect: Rect, color: Color32) -> Option<Mesh> {
    let area = graph.area()?;
    let line = graph.lines().get(area.curve)?;
    if line.is_old() {
        return None;
    }
    let [from, to] = area.ends();
    let (from, to) = (from.min(to), from.max(to));
    let other = area
        .against
        .map(|index| Outline::new(&graph.lines()[index]));
    let mut mesh = Mesh::default();
    let mut add = |points: &[Point]| {
        let first = mesh.vertices.len() as u32;
        for point in points {
            mesh.colored_vertex(to_screen(rect, graph.view(), *point), color);
        }
        for next in 1..points.len().saturating_sub(1) as u32 {
            mesh.add_triangle(first, first + next, first + next + 1);
        }
    };
    for piece in line.pieces() {
        for pair in piece.windows(2) {
            let [(t, a), (u, b)] = [pair[0], pair[1]];
            if u <= from || t >= to || u <= t {
                continue;
            }
            let at = |s: f64| mix(a, b, (s - t) / (u - t));
            let (start, end) = (t.max(from), u.min(to));
            if line.is_polar() {
                add(&[[0.0; 2], at(start), at(end)]);
                continue;
            }
            // Corners of the other curve can lie between.
            let mut stops = vec![start];
            if let Some(other) = &other {
                stops.extend(other.between(start, end));
            }
            stops.push(end);
            for pair in stops.windows(2) {
                let (a, b) = (at(pair[0]), at(pair[1]));
                let below = match &other {
                    Some(other) => other.height(a[0]).zip(other.height(b[0])),
                    None => Some((0.0, 0.0)),
                };
                if let Some((c, d)) = below {
                    strip(a, b, [a[0], c], [b[0], d], &mut add);
                }
            }
        }
    }
    (!mesh.is_empty()).then_some(mesh)
}

/// Fills the part between two lines, from a and c on the left to b and d on the right.
fn strip(a: Point, b: Point, c: Point, d: Point, add: &mut impl FnMut(&[Point])) {
    let (left, right) = (a[1] - c[1], b[1] - d[1]);
    if left * right < 0.0 {
        let middle = mix(a, b, left / (left - right));
        add(&[a, middle, c]);
        add(&[b, middle, d]);
    } else {
        add(&[a, b, d, c]);
    }
}

fn mix(a: Point, b: Point, part: f64) -> Point {
    [0, 1].map(|axis| a[axis] + (b[axis] - a[axis]) * part)
}

/// The curve of a function as it is drawn. It answers quickly for places in any order.
struct Outline<'a> {
    pieces: &'a [Vec<(f64, Point)>],
    /// Where its corners are, from left to right.
    corners: Vec<f64>,
}

impl<'a> Outline<'a> {
    fn new(line: &'a GraphLine) -> Self {
        let pieces = line.pieces();
        let corners = pieces.iter().flatten().map(|(x, _)| *x).collect();
        Self { pieces, corners }
    }

    /// The corners between two places.
    fn between(&self, start: f64, end: f64) -> &[f64] {
        let from = self.corners.partition_point(|x| *x <= start);
        let to = self.corners.partition_point(|x| *x < end);
        self.corners.get(from..to).unwrap_or_default()
    }

    /// How high the curve is at `x`.
    fn height(&self, x: f64) -> Option<f64> {
        let is_before = |piece: &Vec<(f64, Point)>| piece.last().is_none_or(|(t, _)| *t < x);
        let piece = self.pieces.get(self.pieces.partition_point(is_before))?;
        let next = piece.partition_point(|(t, _)| *t < x);
        let (t, b) = piece.get(next)?;
        if *t == x {
            return Some(b[1]);
        }
        let (s, a) = piece.get(next.checked_sub(1)?)?;
        Some(mix(*a, *b, (x - s) / (t - s))[1])
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::print_stdout)]
mod tests {
    use super::*;
    use crate::session::{Action, Edit, GraphAction, Mode, Session};
    use eframe::egui::{pos2, vec2};
    use std::time::{Duration, Instant};

    /// Between two dense curves, there is time for 60 pictures per second.
    #[test]
    fn dense_curves_are_shaded_quickly() {
        let mut session = Session::default();
        session.act(Action::Mode(Mode::Graphing));
        for action in [
            Action::Graph(GraphAction::Size([1200.0, 800.0])),
            Action::Edit(Edit::Insert("tan(100x)".into())),
            Action::Graph(GraphAction::Add),
            Action::Edit(Edit::Insert("sin(100x)".into())),
            Action::Graph(GraphAction::Area(true)),
            Action::Graph(GraphAction::Against(Some(0))),
            Action::Graph(GraphAction::Edge(0, "-9".into())),
            Action::Graph(GraphAction::Edge(1, "9".into())),
        ] {
            session.act(action);
            for mut job in session.graph_jobs() {
                // The area itself is not needed, and takes long here.
                for _ in 0..100 {
                    if let Some(outcome) = job.work(1000) {
                        session.finish_graph(outcome);
                        break;
                    }
                }
            }
        }
        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(1200.0, 800.0));
        let shade = || {
            let start = Instant::now();
            let mesh = mesh(session.graph(), rect, Color32::RED).unwrap();
            (start.elapsed(), mesh)
        };
        let best = (0..5).map(|_| shade()).min_by_key(|(time, _)| *time);
        let (time, mesh) = best.unwrap();
        let sum: f64 = mesh
            .vertices
            .iter()
            .map(|v| f64::from(v.pos.x * v.pos.y))
            .sum();
        println!("SHADE {time:?}, {} corners, {sum}", mesh.vertices.len());
        assert!(mesh.vertices.len() > 10_000);
        assert!(time < Duration::from_millis(60), "{time:?}");
    }
}
