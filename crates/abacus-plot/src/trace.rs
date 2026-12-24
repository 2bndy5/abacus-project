//! Choosing the points of a curve.

use crate::{Look, Path};
use alloc::{collections::VecDeque, vec, vec::Vec};
use core::cmp::Ordering;

/// Evaluations for halving, and for halving together with looking closely at jumps.
const HALVING: usize = 12_000;
const ALL: usize = 19_900;
/// How often a step is halved before it is looked at closely.
const DEPTH: u8 = 12;
/// How far the middle of a step may be from the straight line, on the screen.
const BEND: f64 = 0.4;
/// The longest straight line that is taken without another look, on the screen.
const STRAIGHT: f64 = 48.0;
/// How many turns outside of the view are looked at closely.
const TURNS: usize = 16;

/// One calculated point.
#[derive(Debug, Clone, Copy)]
struct Sample<const D: usize> {
    t: f64,
    point: [f64; D],
    /// Where it is on the screen, but not far outside. `None` when the curve is undefined.
    place: Option<[f64; 2]>,
}

/// A step between two neighbors.
#[derive(Debug, Clone, Copy)]
struct Step<const D: usize> {
    from: Sample<D>,
    to: Sample<D>,
    depth: u8,
}

/// Chooses points until the lines between them look like the curve.
#[derive(Debug, Clone)]
pub struct Trace<const D: usize> {
    path: Path<D>,
    range: (f64, f64),
    has_begun: bool,
    waiting: VecDeque<Step<D>>,
    /// Steps that are lines.
    lines: Vec<Step<D>>,
    evaluations: usize,
    joined: Vec<Vec<(f64, [f64; D])>>,
}

impl<const D: usize> Trace<D> {
    /// Prepares to trace a curve while its parameter goes through `range`.
    pub fn new(path: Path<D>, range: (f64, f64)) -> Self {
        Self {
            path,
            range: (range.0.min(range.1), range.0.max(range.1)),
            has_begun: false,
            waiting: VecDeque::new(),
            lines: Vec::new(),
            evaluations: 0,
            joined: Vec::new(),
        }
    }

    /// Carries on for about as many evaluations. Returns whether everything is done. `look` must
    /// stay the same from call to call.
    pub fn work(&mut self, look: &impl Look<D>, evaluations: usize) -> bool {
        let until = self.evaluations.saturating_add(evaluations);
        if !self.has_begun {
            self.has_begun = true;
            self.begin(look);
        }
        while let Some(step) = self.waiting.pop_front() {
            self.settle(look, step);
            if self.evaluations >= until && !self.waiting.is_empty() {
                return false;
            }
        }
        self.join();
        true
    }

    /// The pieces of the curve, each a line through its points with their parameters.
    pub fn lines(&self) -> &[Vec<(f64, [f64; D])>] {
        &self.joined
    }

    /// How many points were calculated.
    pub fn evaluations(&self) -> usize {
        self.evaluations
    }

    fn sample(&mut self, look: &impl Look<D>, t: f64) -> Sample<D> {
        self.evaluations += 1;
        let point = self.path.at(t);
        let [width, height] = look.size();
        let place = look.place(point);
        // Far outside, steep parts would take many points that nobody sees.
        let is_real = place.iter().all(|part| !part.is_nan());
        let place = is_real.then(|| {
            [
                place[0].clamp(-width, 2.0 * width),
                place[1].clamp(-height, 2.0 * height),
            ]
        });
        Sample { t, point, place }
    }

    fn begin(&mut self, look: &impl Look<D>) {
        let (from, to) = self.range;
        let length = to - from;
        if !(length > 0.0 && length.is_finite()) {
            return;
        }
        // Enough for waves in whole turns too.
        let turns = (length / core::f64::consts::TAU * 64.0).min(2048.0);
        let count = (look.size()[0] / 4.0).clamp(1.0, 2048.0).max(turns) as u32;
        let mut samples = vec![self.sample(look, from)];
        for index in 1..=count {
            let t = if index == count {
                to
            } else {
                from + length * (f64::from(index) / f64::from(count))
            };
            samples.push(self.sample(look, t));
        }
        let turns: Vec<_> = samples
            .windows(3)
            .filter_map(|near| turn(look, [near[0], near[1], near[2]]))
            .take(TURNS)
            .collect();
        for (from, to, axis, sign) in turns {
            if let Some(found) = self.visible_turn(look, (from, to), axis, sign) {
                let index = samples.partition_point(|sample| sample.t < found.t);
                if samples.get(index).is_none_or(|next| next.t > found.t) {
                    samples.insert(index, found);
                }
            }
        }
        self.waiting.extend(samples.windows(2).map(|pair| Step {
            from: pair[0],
            to: pair[1],
            depth: 0,
        }));
    }

    /// Where a curve that turns around outside of the view comes closest to it, if that is in view.
    /// It is a golden section search.
    fn visible_turn(
        &mut self,
        look: &impl Look<D>,
        (mut from, mut to): (f64, f64),
        axis: usize,
        sign: f64,
    ) -> Option<Sample<D>> {
        const PART: f64 = 0.618_033_988_749_894_9;
        let outside = |trace: &mut Self, t: f64| {
            let sample = trace.sample(look, t);
            let away = sign * look.place(sample.point)[axis];
            (sample, if away.is_nan() { f64::INFINITY } else { away })
        };
        let mut low = outside(self, to - PART * (to - from));
        let mut high = outside(self, from + PART * (to - from));
        for _ in 0..60 {
            if low.1 <= high.1 {
                to = high.0.t;
                high = low;
                low = outside(self, to - PART * (to - from));
            } else {
                from = low.0.t;
                low = high;
                high = outside(self, from + PART * (to - from));
            }
        }
        let best = if low.1 <= high.1 { low.0 } else { high.0 };
        let place = best.place?;
        (!are_beyond(look.size(), [place; 3])).then_some(best)
    }

    fn settle(&mut self, look: &impl Look<D>, step: Step<D>) {
        let Step { from, to, depth } = step;
        let middle_t = f64::midpoint(from.t, to.t);
        if self.evaluations >= HALVING || depth >= DEPTH || middle_t <= from.t || middle_t >= to.t {
            self.look_closely(look, step);
            return;
        }
        let middle = self.sample(look, middle_t);
        match (from.place, middle.place, to.place) {
            (None, None, None) => return,
            // Nobody sees this part, and it could hide a gap.
            (Some(a), Some(m), Some(b)) if are_beyond(look.size(), [a, m, b]) => return,
            (Some(a), Some(m), Some(b)) if is_straight(a, m, b) => {
                self.line(look, Step { to: middle, ..step });
                self.line(
                    look,
                    Step {
                        from: middle,
                        ..step
                    },
                );
                return;
            }
            _ => {}
        }
        for (from, to) in [(from, middle), (middle, to)] {
            self.waiting.push_back(Step {
                from,
                to,
                depth: depth + 1,
            });
        }
    }

    /// Decides whether a very short step is a line, a jump, or the end of a piece.
    fn look_closely(&mut self, look: &impl Look<D>, step: Step<D>) {
        let (mut from, mut to) = (step.from, step.to);
        let start = match (from.place, to.place) {
            (None, None) => return,
            (Some(a), Some(b)) if are_beyond(look.size(), [a, a, b]) => return,
            (Some(a), Some(b)) => far(a, b),
            _ => f64::INFINITY,
        };
        if start <= 1.0 {
            self.line(look, step);
            return;
        }
        while self.evaluations < ALL {
            let middle_t = f64::midpoint(from.t, to.t);
            if middle_t <= from.t || middle_t >= to.t {
                break;
            }
            let middle = self.sample(look, middle_t);
            match (from.place, middle.place, to.place) {
                (Some(a), Some(m), Some(b)) => {
                    let (left, right) = (far(a, m), far(m, b));
                    if left.max(right) < start / 2.0 {
                        // Steep, but without a jump.
                        self.line(look, Step { to: middle, ..step });
                        self.line(
                            look,
                            Step {
                                from: middle,
                                ..step
                            },
                        );
                        return;
                    }
                    if left > right {
                        to = middle;
                    } else {
                        from = middle;
                    }
                }
                // The end of a piece is between a point and none.
                (Some(_), None, _) => to = middle,
                (None, None, _) => from = middle,
                (Some(_), Some(_), None) => from = middle,
                (None, Some(_), _) => to = middle,
            }
        }
        // What is on either side belongs to its own piece.
        if from.place.is_some() && from.t > step.from.t {
            self.line(look, Step { to: from, ..step });
        }
        if to.place.is_some() && to.t < step.to.t {
            self.line(look, Step { from: to, ..step });
        }
    }

    fn line(&mut self, look: &impl Look<D>, step: Step<D>) {
        if let (Some(a), Some(b)) = (step.from.place, step.to.place)
            && !are_beyond(look.size(), [a, a, b])
        {
            self.lines.push(step);
        }
    }

    fn join(&mut self) {
        let mut lines = core::mem::take(&mut self.lines);
        lines.sort_by(|a, b| (a.from.t.partial_cmp(&b.from.t)).unwrap_or(Ordering::Equal));
        self.waiting = VecDeque::new();
        for Step { from, to, .. } in lines {
            let end = (to.t, to.point);
            match self.joined.last_mut() {
                Some(line) if line.last().is_some_and(|(t, _)| *t == from.t) => line.push(end),
                _ => self.joined.push(vec![(from.t, from.point), end]),
            }
        }
    }
}

/// Whether three neighbors are all beyond one side, the middle one closest to the view. Returns the
/// parameters around it, the axis and the direction.
fn turn<const D: usize>(
    look: &impl Look<D>,
    near: [Sample<D>; 3],
) -> Option<(f64, f64, usize, f64)> {
    let [Some(a), Some(b), Some(c)] = near.map(|sample| sample.place) else {
        return None;
    };
    let size = look.size();
    let raw = near.map(|sample| look.place(sample.point));
    let (axis, sign) = [(0, -1.0), (0, 1.0), (1, -1.0), (1, 1.0)]
        .into_iter()
        .find(|(axis, sign)| {
            let is_outside = |place: &[f64; 2]| {
                let edge = if *sign < 0.0 { 0.0 } else { size[*axis] };
                sign * (place[*axis] - edge) >= size[*axis]
            };
            [a, b, c].iter().all(is_outside)
        })?;
    let [before, here, after] = raw.map(|place| sign * place[axis]);
    (here <= before && here <= after && (here < before || here < after))
        .then_some((near[0].t, near[2].t, axis, sign))
}

/// Whether a line from `a` to `b` looks right, with `m` halfway in the parameter.
fn is_straight(a: [f64; 2], m: [f64; 2], b: [f64; 2]) -> bool {
    let length = far(a, b);
    // At a jump, the middle is at one of the ends.
    let is_steady = length <= 1.0 || far(a, m).max(far(m, b)) <= 0.8 * length;
    distance(m, a, b) <= BEND && length <= STRAIGHT && is_steady
}

/// Whether places are all far outside on the same side.
fn are_beyond(size: [f64; 2], places: [[f64; 2]; 3]) -> bool {
    (0..2).any(|axis| {
        places.iter().all(|place| place[axis] <= -size[axis])
            || places.iter().all(|place| place[axis] >= 2.0 * size[axis])
    })
}

fn far(a: [f64; 2], b: [f64; 2]) -> f64 {
    libm::hypot(a[0] - b[0], a[1] - b[1])
}

/// How far `p` is from the line between `a` and `b`.
fn distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    if length == 0.0 {
        return far(p, a);
    }
    let along = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / length;
    let along = along.clamp(0.0, 1.0);
    far(p, [a[0] + along * dx, a[1] + along * dy])
}
