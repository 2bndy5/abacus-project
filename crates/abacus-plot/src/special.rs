//! Zeros, peaks, crossings and the like.

use crate::{
    Curve, Kind, Look, Number, Plane, Slope, Trace,
    exact::{Place, Probe, candidates},
    number::exactly,
};
use abacus_cas::{Expr, Limits};
use alloc::{collections::VecDeque, vec, vec::Vec};
use core::cmp::Ordering;

const LIMITS: &Limits = &Limits::DEFAULT;
/// More than this are of no use.
const MOST: usize = 100;
/// This close to each other in the picture, two curves may touch.
const NEAR: f64 = 3.0;
/// What an exact evaluation costs, compared to a fast one.
const EXACT: usize = 200;

/// What is special about a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Found {
    /// A function is zero.
    Zero,
    /// A function is higher than on both sides.
    Peak,
    /// A function is lower than on both sides.
    Valley,
    /// It is also on another curve.
    Crossing {
        /// The index of the other curve.
        with: usize,
    },
    /// A parametric or polar curve goes through the same point more than once.
    CrossesItself,
    /// A parametric or polar curve is on the x axis.
    MeetsX,
    /// The curve is on the y axis.
    MeetsY,
    /// The tangent of a parametric or polar curve is level.
    Level,
    /// The tangent of a parametric or polar curve is upright.
    Upright,
}

/// A point of a curve where something happens.
#[derive(Debug, Clone, PartialEq)]
pub struct Special {
    /// The index of the curve.
    pub curve: usize,
    /// The parameter.
    pub t: f64,
    /// Where it is.
    pub point: [Number; 2],
    /// How steep the curve is there.
    pub slope: Slope,
    /// What happens there, at least one thing.
    pub found: Vec<Found>,
}

/// There are more than 100 special points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooMany;

/// What a probe looks for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Aim {
    /// The probe is zero there, which means this.
    Zero(Found),
    /// The probe is a slope. Where it changes its sign, a function has a peak or valley.
    Turn,
    /// The probe is the slope of another one, which could touch zero there.
    Touch(Found),
}

#[derive(Debug, Clone)]
enum Job {
    Trace(usize, Trace<2>),
    Scan(usize, Probe, Option<Probe>, Aim),
    /// The curves have no formula for their common points. It can be the same curve twice.
    Meet(usize, usize),
    Settle(Candidate),
    SettleMeeting(Contact, usize, usize, f64, f64),
}

#[derive(Debug, Clone)]
struct Candidate {
    curve: usize,
    place: Place,
    probe: Probe,
    /// For `Aim::Touch`, what must be zero as well.
    value: Option<Probe>,
    aim: Aim,
}

/// A parameter, as exactly as it is known.
enum Exactness {
    Exact(Expr),
    /// This many digits are certain.
    Digits(usize),
}

/// Looks for the special points of curves inside a view.
#[derive(Debug, Clone)]
pub struct Search {
    curves: Vec<Option<(Curve, (f64, f64))>>,
    view: Plane,
    jobs: VecDeque<Job>,
    /// The parameters of the traced points, in pieces.
    grids: Vec<Vec<Vec<f64>>>,
    candidates: usize,
    found: Vec<Special>,
    has_too_many: bool,
}

impl Search {
    /// Prepares to search curves. Each one has the range of its parameter, which functions ignore.
    pub fn new(curves: Vec<Option<(Curve, (f64, f64))>>, view: Plane) -> Self {
        let mut jobs = VecDeque::new();
        for (index, curve) in curves.iter().enumerate() {
            if let Some((curve, range)) = curve {
                let range = if curve.kind() == Kind::Function {
                    view.across()
                } else {
                    *range
                };
                jobs.push_back(Job::Trace(index, Trace::new(curve.path().clone(), range)));
            }
        }
        for (index, curve) in curves.iter().enumerate() {
            let Some((curve, _)) = curve else { continue };
            single(index, curve, &mut jobs);
            for (other, second) in curves.iter().enumerate().take(index) {
                if let Some((second, _)) = second {
                    pair((other, second), (index, curve), &mut jobs);
                }
            }
        }
        Self {
            grids: vec![Vec::new(); curves.len()],
            curves,
            view,
            jobs,
            candidates: 0,
            found: Vec::new(),
            has_too_many: false,
        }
    }

    /// Carries on for about as much time as this many evaluations take. Returns whether
    /// everything is done.
    pub fn work(&mut self, evaluations: usize) -> bool {
        let mut left = evaluations;
        while let Some(job) = self.jobs.pop_front() {
            let used = match job {
                Job::Trace(index, mut trace) => {
                    let before = trace.evaluations();
                    if trace.work(&self.view, left) {
                        let pieces = trace.lines().iter();
                        self.grids[index] = pieces
                            .map(|line| line.iter().map(|(t, _)| *t).collect())
                            .collect();
                    } else {
                        self.jobs.push_front(Job::Trace(index, trace));
                        return false;
                    }
                    trace.evaluations() - before
                }
                Job::Scan(index, probe, value, aim) => self.scan(index, &probe, value, aim),
                Job::Meet(a, b) => self.meet(a, b),
                Job::Settle(candidate) => {
                    self.settle(&candidate);
                    10 * EXACT
                }
                Job::SettleMeeting(contact, a, b, t, s) => {
                    self.settle_meeting(contact, a, b, t, s);
                    10 * EXACT
                }
            };
            left = left.saturating_sub(used);
            if left == 0 && !self.jobs.is_empty() {
                return false;
            }
        }
        self.found.sort_by(|a, b| {
            let order = a.curve.cmp(&b.curve);
            order.then(a.t.partial_cmp(&b.t).unwrap_or(Ordering::Equal))
        });
        true
    }

    /// What was found, by curve and parameter.
    ///
    /// # Errors
    ///
    /// When there are more than 100.
    pub fn specials(&self) -> Result<&[Special], TooMany> {
        if self.has_too_many {
            Err(TooMany)
        } else {
            Ok(&self.found)
        }
    }

    fn sees(&self, point: [f64; 2]) -> bool {
        let place = self.view.place(point);
        (0..2).all(|axis| place[axis] >= -0.01 && place[axis] <= self.view.size[axis] + 0.01)
    }

    /// Adds a job for a likely special point, unless there are too many.
    fn suggest(&mut self, job: Job) {
        self.candidates += 1;
        if self.candidates > MOST {
            self.has_too_many = true;
            self.jobs.clear();
        } else {
            self.jobs.push_back(job);
        }
    }

    fn scan(&mut self, curve: usize, probe: &Probe, value: Option<Probe>, aim: Aim) -> usize {
        // Values this small cannot be told from zero in the picture.
        let [across, up] = self.view.scale;
        let noise = match aim {
            Aim::Zero(Found::Level | Found::Upright) => 1e-12 * across.min(up),
            Aim::Turn | Aim::Touch(_) => 1e-12 * (up / across).min(1.0),
            Aim::Zero(_) => 1e-10 * across.min(up),
        };
        let mut used = 0;
        for piece in self.grids[curve].clone() {
            used += 2 * piece.len();
            for place in self.places_in(probe, &piece, noise, aim) {
                used += 60;
                let candidate = Candidate {
                    curve,
                    place,
                    probe: probe.clone(),
                    value: value.clone(),
                    aim,
                };
                if !self.has_too_many && self.is_likely(&candidate) {
                    self.suggest(Job::Settle(candidate));
                }
            }
        }
        used
    }

    fn places_in(&self, probe: &Probe, piece: &[f64], noise: f64, aim: Aim) -> Vec<Place> {
        let mut places = probe.places(piece, noise);
        if matches!(aim, Aim::Zero(_)) {
            // Where a piece ends, as √x does at 0, no sign changes.
            for (end, next) in [(0, 1), (piece.len() - 1, piece.len() - 2)] {
                let (t, next) = (piece[end], piece[next]);
                let next_size = probe.at(next).abs();
                let small = next_size > noise && probe.at(t).abs() <= 1e-3 * next_size;
                if small && !places.iter().any(|place| place.t == t) {
                    places.push(Place {
                        t,
                        between: (t.min(next).min(0.0), t.max(next).max(0.0)),
                        signs: (f64::NAN, f64::NAN),
                        is_flat: false,
                    });
                }
            }
        }
        places
    }

    /// A quick look at whether something special can be here, and can be seen.
    fn is_likely(&self, candidate: &Candidate) -> bool {
        let Some((curve, _)) = &self.curves[candidate.curve] else {
            return false;
        };
        let place = &candidate.place;
        let point = curve.path().at(place.t);
        if !self.sees(point) {
            return false;
        }
        match candidate.aim {
            Aim::Zero(_) => candidate.probe.is_steady(place),
            Aim::Turn => place.signs.0 * place.signs.1 < 0.0,
            Aim::Touch(_) => candidate.value.as_ref().is_some_and(|value| {
                let ends = [place.between.0, place.between.1].map(|t| value.at(t).abs());
                // The slope can be zero for a while around x^400.
                value.at(place.t).abs() <= 1e-9 * ends[0].max(ends[1])
            }),
        }
    }

    fn settle(&mut self, candidate: &Candidate) {
        let Candidate {
            curve: index,
            place,
            probe,
            value,
            aim,
        } = candidate;
        let Some((curve, _)) = self.curves[*index].clone() else {
            return;
        };
        let mut found = Vec::new();
        let mut is_corner = false;
        let exact = match aim {
            Aim::Zero(_) => probe.exact_zero(place),
            Aim::Turn | Aim::Touch(_) => probe.exact_zero(place).or_else(|| {
                // At a corner there is no slope, but there is a point.
                let corner = candidates(place).find(|t| {
                    let distance = Number::of(t).map(|t| (t.value - place.t).abs());
                    let is_close = distance.is_some_and(|d| d <= 1e-12 * place.t.abs().max(1.0));
                    is_close && probe.exact(t).is_none() && curve.point_at(t).is_some()
                });
                is_corner = corner.is_some();
                corner
            }),
        };
        if place.is_flat {
            // Zero for a while, and not only too small for an `f64`.
            let beside = f64::midpoint(place.between.0, place.t);
            let beside = exactly(beside).and_then(|t| probe.exact(&t));
            if exact.is_none() || beside.is_none_or(|value| value.is_zero()) {
                return;
            }
        }
        let exactness = match exact {
            Some(t) => Exactness::Exact(t),
            None => match probe.digits(place.t) {
                Some(digits) => Exactness::Digits(digits),
                None => return,
            },
        };
        if !is_corner && matches!(exactness, Exactness::Digits(_)) {
            is_corner = !matches!(aim, Aim::Zero(_)) && !probe.is_steady(place);
        }
        let touches = |value: &Probe| match &exactness {
            Exactness::Exact(t) => value.exact(t).is_some_and(|value| value.is_zero()),
            Exactness::Digits(_) => {
                let ends = [place.between.0, place.between.1].map(|t| value.at(t).abs());
                let near = if is_corner { 1e-12 } else { 1e-24 };
                (exactly(place.t).and_then(|t| value.exact(&t)))
                    .is_some_and(|value| value.value.abs() <= near * ends[0].max(ends[1]))
            }
        };
        // Which coordinate is zero, although the parameter may not be exact.
        let mut zero = [false; 2];
        match aim {
            Aim::Zero(what) => found.push(*what),
            Aim::Turn => {
                found.push(if place.signs.0 > 0.0 {
                    Found::Peak
                } else {
                    Found::Valley
                });
                if value.as_ref().is_some_and(touches) {
                    found.push(Found::Zero);
                }
            }
            Aim::Touch(what) => {
                if !value.as_ref().is_some_and(touches) {
                    return;
                }
                found.push(*what);
            }
        }
        for what in &found {
            zero[0] |= *what == Found::MeetsY;
            zero[1] |= matches!(what, Found::Zero | Found::MeetsX);
        }
        let slope = match (&found[0], &exactness) {
            _ if is_corner => Slope::None,
            (Found::Peak | Found::Valley | Found::Level, Exactness::Digits(_)) => {
                Slope::Value(nothing())
            }
            (Found::Upright, Exactness::Digits(_)) => Slope::Upright,
            (_, Exactness::Exact(t)) => curve.slope_at(t),
            _ => curve.slope(place.t),
        };
        // Both slopes are zero at a cusp, and then its direction is unknown.
        if matches!(found[0], Found::Level | Found::Upright) && slope == Slope::None {
            return;
        }
        self.add(*index, &curve, &exactness, place.t, zero, slope, &found);
    }

    /// Adds a special point, or what was found to one at the same point.
    #[expect(clippy::too_many_arguments, reason = "all of it describes one point")]
    fn add(
        &mut self,
        index: usize,
        curve: &Curve,
        exactness: &Exactness,
        t: f64,
        zero: [bool; 2],
        slope: Slope,
        found: &[Found],
    ) {
        let (point, t) = match exactness {
            Exactness::Exact(exact) => {
                let t = Number::of(exact).map_or(t, |number| number.value);
                (curve.point_at(exact), t)
            }
            Exactness::Digits(digits) => (rounded_point(curve, t, *digits), t),
        };
        let Some(mut point) = point else { return };
        for axis in 0..2 {
            if zero[axis] {
                point[axis] = nothing();
            }
        }
        if !self.sees([point[0].value, point[1].value]) {
            return;
        }
        if let [Found::Crossing { with }] = found
            && let Some((other, _)) = &self.curves[*with]
            && other.kind() == Kind::Function
        {
            // The function goes through the same point.
            let slope = match exactness {
                Exactness::Exact(t) => curve
                    .fill(&curve.parts[0], t)
                    .map_or(Slope::None, |x| other.slope_at(&x)),
                Exactness::Digits(_) => other.slope(point[0].value),
            };
            self.put(Special {
                curve: *with,
                t: point[0].value,
                point: point.clone(),
                slope,
                found: vec![Found::Crossing { with: index }],
            });
        }
        self.put(Special {
            curve: index,
            t,
            point,
            slope,
            found: found.to_vec(),
        });
    }

    fn put(&mut self, special: Special) {
        let scale = self.view.scale;
        let same = self.found.iter_mut().find(|other| {
            let near = |axis: usize| {
                let distance = other.point[axis].value - special.point[axis].value;
                distance.abs() <= 1e-7 * scale[axis]
            };
            other.curve == special.curve && near(0) && near(1)
        });
        let Some(other) = same else {
            self.found.push(special);
            return;
        };
        for found in special.found {
            if !other.found.contains(&found) {
                other.found.push(found);
            }
        }
        for (known, new) in other.point.iter_mut().zip(special.point) {
            if known.rounded && !new.rounded {
                *known = new;
            }
        }
        if other.slope == Slope::None {
            other.slope = special.slope;
        }
    }

    /// Looks for common points of two curves of which neither is a function, or of one with itself.
    fn meet(&mut self, a: usize, b: usize) -> usize {
        let (Some(first), Some(second)) = (self.motion(a), self.motion(b)) else {
            return 0;
        };
        let (ones, others) = (self.chunks(a, &first.curve), self.chunks(b, &second.curve));
        let mut used = 0;
        // Where something was found, in the picture.
        let mut known: Vec<[f64; 2]> = Vec::new();
        for (i, one) in ones.iter().enumerate() {
            for (j, other) in others.iter().enumerate() {
                used += 1;
                if a == b && j < i || !one.touches(other) {
                    continue;
                }
                used += one.points.len() * other.points.len() / 8;
                let mut starts = Vec::new();
                for (k, p) in one.points.windows(2).enumerate() {
                    let skipped = if a == b && i == j { k + 1 } else { 0 };
                    for q in other.points.windows(2).skip(skipped) {
                        let start = cross(p[0], p[1], q[0], q[1]);
                        starts.extend(start.map(|start| (Contact::Crossing, start)));
                    }
                }
                if a != b {
                    used += one.points.len() * other.points.len() / 4;
                    let near = nearest(&one.points, &other.points).into_iter();
                    let back = nearest(&other.points, &one.points).into_iter();
                    let near = near.chain(back.map(|(s, t)| (t, s)));
                    starts.extend(near.map(|start| (Contact::Touch, start)));
                }
                for (contact, (t, s)) in starts {
                    // Petals can go through the same point again and again.
                    let is_known = |place: [f64; 2]| {
                        let gap = |other: &[f64; 2]| {
                            libm::hypot(place[0] - other[0], place[1] - other[1])
                        };
                        known.iter().any(|other| gap(other) < 0.1)
                    };
                    let place = |t: f64| self.view.place(first.curve.path().at(t));
                    if (a == b || contact == Contact::Touch) && is_known(place(t)) {
                        continue;
                    }
                    used += 20;
                    let Some((t, s)) = contact.settle(&first, &second, t, s) else {
                        continue;
                    };
                    if a == b && !first.is_twice(t, s) || !self.sees(first.curve.path().at(t)) {
                        continue;
                    }
                    if (a == b || contact == Contact::Touch) && is_known(place(t)) {
                        continue;
                    }
                    known.push(place(t));
                    if !self.has_too_many {
                        self.suggest(Job::SettleMeeting(contact, a, b, t, s));
                    }
                }
            }
        }
        used
    }

    fn motion(&self, index: usize) -> Option<Motion> {
        let (curve, range) = self.curves[index].clone()?;
        let slopes = curve.slopes.clone().and_then(|slopes| {
            let [dx, dy] = slopes.map(|slope| Probe::new(slope, curve.variable()));
            Some([dx?, dy?])
        });
        Some(Motion {
            curve,
            range,
            slopes,
        })
    }

    fn chunks(&self, index: usize, curve: &Curve) -> Vec<Chunk> {
        let mut chunks = Vec::new();
        for piece in &self.grids[index] {
            let points: Vec<_> = piece
                .iter()
                .map(|t| (*t, self.view.place(curve.path().at(*t))))
                .collect();
            let mut start = 0;
            while start + 1 < points.len() {
                let end = (start + 32).min(points.len() - 1);
                chunks.push(Chunk::new(points[start..=end].to_vec()));
                start = end;
            }
        }
        chunks
    }

    fn settle_meeting(&mut self, contact: Contact, a: usize, b: usize, t: f64, s: f64) {
        let (Some(first), Some(second)) = (self.motion(a), self.motion(b)) else {
            return;
        };
        // Another start has to lead to the same place.
        let by = 1e-7;
        let (near_t, near_s) = (t * (1.0 + by) + by, s * (1.0 - by) - by);
        let Some((t2, s2)) = contact.settle(&first, &second, near_t, near_s) else {
            return;
        };
        let (first, second) = (first.curve, second.curve);
        let apart = ((t - t2) / t.abs().max(1e-3)).abs();
        let apart = apart.max(((s - s2) / s.abs().max(1e-3)).abs());
        let known = if apart == 0.0 {
            16.0
        } else {
            -libm::log10(apart)
        };
        if known < 6.0 {
            return;
        }
        let digits = (known as usize - 2).min(10);
        let near = |t: f64| Place {
            t,
            between: (t - 1e-6 * t.abs().max(1.0), t + 1e-6 * t.abs().max(1.0)),
            signs: (0.0, 0.0),
            is_flat: false,
        };
        let exact = candidates(&near(t)).find_map(|t| {
            let same = candidates(&near(s)).find(|s| {
                (0..2).all(|axis| {
                    let one = first.fill(&first.parts[axis], &t);
                    let other = second.fill(&second.parts[axis], s);
                    let difference = one.zip(other).and_then(|(a, b)| minus(&a, &b));
                    let difference = difference.and_then(|d| Number::of(&d));
                    difference.is_some_and(|d| d.is_zero())
                })
            });
            same.map(|s| (t, s))
        });
        let (t_known, s_known) = match exact {
            Some((t, s)) => (Exactness::Exact(t), Exactness::Exact(s)),
            None => (Exactness::Digits(digits), Exactness::Digits(digits)),
        };
        let slope = |curve: &Curve, known: &Exactness, t: f64| match known {
            Exactness::Exact(t) => curve.slope_at(t),
            Exactness::Digits(_) => curve.slope(t),
        };
        if a == b {
            let slope = slope(&first, &t_known, t);
            self.add(
                a,
                &first,
                &t_known,
                t,
                [false; 2],
                slope,
                &[Found::CrossesItself],
            );
            return;
        }
        let slopes = (slope(&first, &t_known, t), slope(&second, &s_known, s));
        let crossing = |with| [Found::Crossing { with }];
        self.add(a, &first, &t_known, t, [false; 2], slopes.0, &crossing(b));
        self.add(b, &second, &s_known, s, [false; 2], slopes.1, &crossing(a));
    }
}

/// The number zero.
fn nothing() -> Number {
    Number {
        value: 0.0,
        text: "0".into(),
        rounded: false,
    }
}

/// A point at a parameter of which only some digits are known.
fn rounded_point(curve: &Curve, t: f64, digits: usize) -> Option<[Number; 2]> {
    let here = curve.point(t)?;
    let by = 1e-14;
    let sides = [t * (1.0 - by), t * (1.0 + by)].map(|t| curve.point(t));
    let [Some(before), Some(after)] = sides else {
        return None;
    };
    let mut point = [nothing(), nothing()];
    for axis in 0..2 {
        let value = here[axis].value;
        let spread = (before[axis].value - after[axis].value).abs() / value.abs().max(1e-300);
        let known = if spread == 0.0 {
            16.0
        } else {
            -libm::log10(spread)
        };
        let digits = if known < 11.0 { known as usize } else { 10 }.min(digits);
        if digits < 3 {
            // It is so close to zero that hardly any digit is certain.
            point[axis] = Number::rounded(0.0, 10)?;
        } else {
            point[axis] = Number::rounded(value, digits)?;
        }
    }
    Some(point)
}

fn minus(a: &Expr, b: &Expr) -> Option<Expr> {
    let negative = Expr::product(vec![Expr::integer(-1), b.clone()], LIMITS).ok()?;
    Expr::sum(vec![a.clone(), negative], LIMITS).ok()
}

/// What to look for on one curve.
fn single(index: usize, curve: &Curve, jobs: &mut VecDeque<Job>) {
    let mut scan = |expr: &Expr, aim: Aim, touch: bool| {
        let Some(probe) = Probe::new(expr.clone(), curve.variable()) else {
            return;
        };
        if let Aim::Zero(found) = aim
            && touch
            && let Some(slope) = probe.slope()
        {
            let value = Some(probe.clone());
            jobs.push_back(Job::Scan(index, slope, value, Aim::Touch(found)));
        }
        jobs.push_back(Job::Scan(index, probe, None, aim));
    };
    let [x, y] = &curve.parts;
    if curve.kind() == Kind::Function {
        scan(y, Aim::Zero(Found::Zero), false);
        scan(x, Aim::Zero(Found::MeetsY), false);
        let value = Probe::new(y.clone(), curve.variable());
        let slope = value.as_ref().and_then(Probe::slope);
        if let Some(slope) = slope {
            jobs.push_back(Job::Scan(index, slope, value, Aim::Turn));
        }
        return;
    }
    scan(y, Aim::Zero(Found::MeetsX), true);
    scan(x, Aim::Zero(Found::MeetsY), true);
    if let Some([dx, dy]) = &curve.slopes {
        scan(dy, Aim::Zero(Found::Level), false);
        scan(dx, Aim::Zero(Found::Upright), false);
    }
    jobs.push_back(Job::Meet(index, index));
}

/// How to look for the crossings of two curves.
fn pair(a: (usize, &Curve), b: (usize, &Curve), jobs: &mut VecDeque<Job>) {
    // Along one curve, the height above the other one, which must be a function.
    let (along, function) = match (a.1.kind(), b.1.kind()) {
        (_, Kind::Function) => (a, b),
        (Kind::Function, _) => (b, a),
        _ => {
            jobs.push_back(Job::Meet(a.0, b.0));
            return;
        }
    };
    let [x, y] = &along.1.parts;
    let below = function.1.parts[1].substitute(&[("x", x)], LIMITS);
    let height = below.ok().and_then(|below| minus(y, &below));
    let probe = height.and_then(|height| Probe::new(height, along.1.variable()));
    let Some(probe) = probe else { return };
    let found = Found::Crossing { with: function.0 };
    if let Some(slope) = probe.slope() {
        let value = Some(probe.clone());
        jobs.push_back(Job::Scan(along.0, slope, value, Aim::Touch(found)));
    }
    jobs.push_back(Job::Scan(along.0, probe, None, Aim::Zero(found)));
}

/// Some neighbors on a curve, and the box around them on the screen.
struct Chunk {
    points: Vec<(f64, [f64; 2])>,
    low: [f64; 2],
    high: [f64; 2],
}

impl Chunk {
    fn new(points: Vec<(f64, [f64; 2])>) -> Self {
        let (mut low, mut high) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
        for (_, place) in &points {
            for axis in 0..2 {
                low[axis] = low[axis].min(place[axis]);
                high[axis] = high[axis].max(place[axis]);
            }
        }
        Self { points, low, high }
    }

    fn touches(&self, other: &Self) -> bool {
        // Lines between points on curves that touch do not have to.
        (0..2).all(|axis| {
            self.low[axis] <= other.high[axis] + NEAR && other.low[axis] <= self.high[axis] + NEAR
        })
    }
}

type Knot = (f64, [f64; 2]);

/// The parameters where two short lines cross, with a little room at their ends.
fn cross(p: Knot, q: Knot, r: Knot, s: Knot) -> Option<(f64, f64)> {
    let along = [q.1[0] - p.1[0], q.1[1] - p.1[1]];
    let other = [s.1[0] - r.1[0], s.1[1] - r.1[1]];
    let between = [r.1[0] - p.1[0], r.1[1] - p.1[1]];
    let size = along[0] * other[1] - along[1] * other[0];
    if size == 0.0 {
        return None;
    }
    let u = (between[0] * other[1] - between[1] * other[0]) / size;
    let v = (between[0] * along[1] - between[1] * along[0]) / size;
    let room = -0.05..=1.05;
    let place = (p.0 + u * (q.0 - p.0), r.0 + v * (s.0 - r.0));
    (room.contains(&u) && room.contains(&v)).then_some(place)
}

/// The parameters of the points that come nearer to a line than their neighbors do, and of the
/// places on that line.
fn nearest(points: &[Knot], line: &[Knot]) -> Vec<(f64, f64)> {
    let distances: Vec<_> = (points.iter())
        .map(|(_, point)| {
            let all = line
                .windows(2)
                .map(|ends| to_line(*point, ends[0], ends[1]));
            all.fold((f64::INFINITY, 0.0), |a, b| if b.0 < a.0 { b } else { a })
        })
        .collect();
    let mut found = Vec::new();
    for (index, (distance, s)) in distances.iter().enumerate() {
        let beside = [index.checked_sub(1), Some(index + 1)];
        let mut beside = beside.iter().flatten().filter_map(|at| distances.get(*at));
        if *distance < NEAR && beside.all(|(other, _)| distance <= other) {
            found.push((points[index].0, *s));
        }
    }
    found
}

/// The distance of a point from a short line, and the parameter there.
fn to_line(point: [f64; 2], from: Knot, to: Knot) -> (f64, f64) {
    let along = [to.1[0] - from.1[0], to.1[1] - from.1[1]];
    let away = [point[0] - from.1[0], point[1] - from.1[1]];
    let size = along[0] * along[0] + along[1] * along[1];
    let part = if size > 0.0 {
        ((away[0] * along[0] + away[1] * along[1]) / size).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let distance = libm::hypot(away[0] - part * along[0], away[1] - part * along[1]);
    (distance, from.0 + part * (to.0 - from.0))
}

/// A curve with its range and the speed along it.
struct Motion {
    curve: Curve,
    range: (f64, f64),
    slopes: Option<[Probe; 2]>,
}

impl Motion {
    fn speed(&self, t: f64) -> [f64; 2] {
        match &self.slopes {
            Some(slopes) => slopes.each_ref().map(|slope| slope.at(t)),
            None => change(t, 1e-6, |t| self.curve.path().at(t)),
        }
    }

    fn has(&self, t: f64) -> bool {
        let (low, high) = (
            self.range.0.min(self.range.1),
            self.range.0.max(self.range.1),
        );
        let room = 1e-9 * (high - low);
        t >= low - room && t <= high + room
    }

    /// Whether two parameters are different ones, and not only both ends of a closed curve.
    fn is_twice(&self, t: f64, s: f64) -> bool {
        let (from, to) = self.range;
        let near = 1e-6 * (to - from).abs();
        let is_end = |t: f64| (t - from).abs() <= near || (t - to).abs() <= near;
        (t - s).abs() > near && !(is_end(t) && is_end(s))
    }
}

/// How fast a point changes.
fn change(t: f64, by: f64, at: impl Fn(f64) -> [f64; 2]) -> [f64; 2] {
    let by = by * t.abs().max(1.0);
    let (before, after) = (at(t - by), at(t + by));
    [0, 1].map(|axis| (after[axis] - before[axis]) / (2.0 * by))
}

/// How two curves meet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contact {
    Crossing,
    /// They have the same direction, but not the same curvature.
    Touch,
}

impl Contact {
    /// Newton's method for a common point of two curves near these parameters. `None` if they do
    /// not clearly meet this way.
    fn settle(self, a: &Motion, b: &Motion, t: f64, s: f64) -> Option<(f64, f64)> {
        let (start, mut t, mut s) = ((t, s), t, s);
        for _ in 0..30 {
            let (dt, ds) = match self {
                Self::Crossing => to_crossing(a, b, t, s)?,
                Self::Touch => to_touch(a, b, t, s)?,
            };
            t += dt;
            s += ds;
            if dt.abs() <= 1e-15 * t.abs().max(1.0) && ds.abs() <= 1e-15 * s.abs().max(1.0) {
                break;
            }
        }
        let is_near = (t - start.0).abs() < 0.5 && (s - start.1).abs() < 0.5;
        let (p, q) = (a.curve.path().at(t), b.curve.path().at(s));
        let size = p[0].abs().max(p[1].abs()).max(1.0);
        let is_common = (0..2).all(|axis| (p[axis] - q[axis]).abs() <= 1e-12 * size);
        (is_near && is_common && a.has(t) && b.has(s)).then_some((t, s))
    }
}

fn times(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Zero if both have the same direction.
fn across(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// One step towards a crossing.
fn to_crossing(a: &Motion, b: &Motion, t: f64, s: f64) -> Option<(f64, f64)> {
    let (p, q) = (a.curve.path().at(t), b.curve.path().at(s));
    let (u, v) = (a.speed(t), b.speed(s));
    let size = -across(u, v);
    let together = libm::hypot(u[0], u[1]) * libm::hypot(v[0], v[1]);
    if size.is_nan() || size.abs() <= 1e-4 * together {
        return None;
    }
    let gap = [q[0] - p[0], q[1] - p[1]];
    Some((-across(gap, v) / size, across(u, gap) / size))
}

/// One step to where both have the same direction, and the gap between them is upright to it.
/// Asking for no gap instead would not lead to a single place.
fn to_touch(a: &Motion, b: &Motion, t: f64, s: f64) -> Option<(f64, f64)> {
    let (p, q) = (a.curve.path().at(t), b.curve.path().at(s));
    let (u, v) = (a.speed(t), b.speed(s));
    let turn_a = change(t, 1e-5, |t| a.speed(t));
    let turn_b = change(s, 1e-5, |s| b.speed(s));
    let gap = [p[0] - q[0], p[1] - q[1]];
    let (direction, along) = (across(u, v), times(gap, u));
    let by_t = (across(turn_a, v), times(u, u) + times(gap, turn_a));
    let by_s = (across(u, turn_b), -times(v, u));
    let size = by_t.0 * by_s.1 - by_s.0 * by_t.1;
    let length = |a: [f64; 2]| libm::hypot(a[0], a[1]);
    let usual = times(u, u) * (length(turn_a) * length(v) + length(u) * length(turn_b));
    // Two lines, or twice the same circle.
    if size.is_nan() || size.abs() <= 1e-6 * usual {
        return None;
    }
    let dt = (by_s.0 * along - direction * by_s.1) / size;
    let ds = (direction * by_t.1 - by_t.0 * along) / size;
    Some((dt, ds))
}
