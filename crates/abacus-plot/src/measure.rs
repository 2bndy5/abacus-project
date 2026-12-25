//! Areas and lengths.

use crate::{
    Curve, Kind, Number,
    exact::{Place, Probe},
    number::exactly,
};
use abacus_cas::{Compiled, Expr, Head, Limits, Node};
use alloc::{collections::VecDeque, vec, vec::Vec};
use core::cmp::Ordering;

const LIMITS: &Limits = &Limits::DEFAULT;
/// How many steps the first look at a function takes.
const STEPS: u32 = 2000;
/// How many it takes if the function has many waves.
const MOST_STEPS: u32 = 8000;
/// A wave needs about this many steps to be seen reliably.
const STEPS_PER_TURN: usize = 8;
/// More parts than this are not worth adding up.
const MOST_PARTS: usize = 1000;
/// Narrow peaks that become ends of parts, as long as there are not more.
const MOST_PEAKS: usize = 40;
/// How much slower an exact evaluation is.
const EXACT_WORK: usize = 100;
/// The evaluations for one quantity, and how many more there may be for each part.
const MOST_WORK: usize = 100_000;
const WORK_PER_PART: usize = 1000;

/// Why there is no number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The curve has a gap there, or no bound.
    Gap,
    /// Two ways to calculate it do not agree.
    Unreliable,
}

/// What was measured. What does not apply to a curve, or is not known yet, is `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Measured {
    /// The integral of y dx.
    pub integral: Option<Result<Number, Refused>>,
    /// The area without signs, if it is not the same as the integral.
    pub area: Option<Result<Number, Refused>>,
    /// How long the curve is.
    pub length: Option<Result<Number, Refused>>,
}

/// What an integral stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Meaning {
    Integral,
    IntegralAndArea,
    Area,
    Length,
}

#[derive(Debug, Clone)]
enum Job {
    Plan(usize),
    /// A part between two parameters.
    Part(usize, f64, f64),
    Finish(usize),
}

/// Measures the part of a curve between two values of its parameter.
#[derive(Debug, Clone)]
pub struct Measure {
    integrals: Vec<Integral>,
    /// Whether the edges were given from right to left.
    is_backwards: bool,
    jobs: VecDeque<Job>,
    result: Measured,
}

impl Measure {
    /// Prepares to measure between two edges, which have no variables. With another function, only
    /// the area between the two is measured.
    pub fn new(curve: Curve, other: Option<Curve>, edges: [Expr; 2]) -> Self {
        let mut measure = Self {
            integrals: Vec::new(),
            is_backwards: false,
            jobs: VecDeque::new(),
            result: Measured::default(),
        };
        let wanted = wanted(&curve, other.as_ref());
        let [from, to] = edges.each_ref().map(Number::of);
        let (Some(from), Some(to)) = (from, to) else {
            for (meaning, _) in wanted {
                measure.report(meaning, Err(Refused::Unreliable), None);
            }
            return measure;
        };
        measure.is_backwards = from.value > to.value;
        let [a, b] = edges;
        let mut ends = [(a, from.value), (b, to.value)];
        if measure.is_backwards {
            ends.reverse();
        }
        for (meaning, integrand) in wanted {
            match Integral::new(meaning, integrand, curve.variable(), &ends) {
                Some(integral) => {
                    measure.jobs.push_back(Job::Plan(measure.integrals.len()));
                    measure.integrals.push(integral);
                }
                None => measure.report(meaning, Err(Refused::Unreliable), None),
            }
        }
        measure
    }

    /// Carries on for about as much time as this many evaluations take. Returns whether
    /// everything is done.
    pub fn work(&mut self, evaluations: usize) -> bool {
        let mut left = evaluations;
        while let Some(job) = self.jobs.pop_front() {
            let used = match job {
                Job::Plan(index) => {
                    let integral = &mut self.integrals[index];
                    let before = integral.used;
                    let parts = integral.plan();
                    let used = integral.used - before;
                    self.jobs.push_front(Job::Finish(index));
                    for (from, to) in parts.into_iter().rev() {
                        self.jobs.push_front(Job::Part(index, from, to));
                    }
                    used
                }
                Job::Part(index, from, to) => {
                    let integral = &mut self.integrals[index];
                    let before = integral.used;
                    integral.add(from, to);
                    integral.used - before
                }
                Job::Finish(index) => {
                    let integral = &self.integrals[index];
                    let (meaning, backwards) = (integral.meaning, self.is_backwards);
                    let signed = integral.signed(backwards);
                    let area = integral.area();
                    match meaning {
                        Meaning::Area | Meaning::Length => self.report(meaning, area, None),
                        Meaning::Integral => self.report(meaning, signed, None),
                        Meaning::IntegralAndArea => self.report(meaning, signed, Some(area)),
                    }
                    0
                }
            };
            left = left.saturating_sub(used.max(1));
            if left == 0 && !self.jobs.is_empty() {
                return false;
            }
        }
        true
    }

    /// What is known so far.
    pub fn result(&self) -> &Measured {
        &self.result
    }

    fn report(
        &mut self,
        meaning: Meaning,
        found: Result<Number, Refused>,
        area: Option<Result<Number, Refused>>,
    ) {
        match meaning {
            Meaning::Integral => self.result.integral = Some(found),
            Meaning::Area => self.result.area = Some(found),
            Meaning::Length => self.result.length = Some(found),
            Meaning::IntegralAndArea => {
                self.result.area = area.filter(|area| found.is_ok() && *area != found);
                self.result.integral = Some(found);
            }
        }
    }
}

/// The quantities that a curve has, and what to integrate for them.
fn wanted(curve: &Curve, other: Option<&Curve>) -> Vec<(Meaning, Option<Expr>)> {
    let [_, y] = &curve.parts;
    if let Some(other) = other {
        let difference = minus(y, &other.parts[1]);
        return vec![(Meaning::Area, difference)];
    }
    let mut wanted = Vec::new();
    match (curve.kind(), &curve.radius, &curve.slopes) {
        (Kind::Function, _, _) => wanted.push((Meaning::IntegralAndArea, Some(y.clone()))),
        (Kind::Parametric, _, Some([dx, _])) => {
            let under = Expr::product(vec![y.clone(), dx.clone()], LIMITS);
            wanted.push((Meaning::Integral, under.ok()));
        }
        (Kind::Polar, Some(radius), _) => {
            let square = radius.power(&Expr::integer(2), LIMITS);
            let half = square.and_then(|square| Expr::product(vec![square, half()?], LIMITS));
            wanted.push((Meaning::Area, half.ok()));
        }
        _ => {}
    }
    if let Some([dx, dy]) = &curve.slopes {
        let speed = [dx, dy].map(|part| part.power(&Expr::integer(2), LIMITS));
        let [Ok(dx), Ok(dy)] = speed else {
            return wanted;
        };
        let speed = Expr::sum(vec![dx, dy], LIMITS);
        let speed = speed.and_then(|speed| speed.power(&half()?, LIMITS));
        wanted.push((Meaning::Length, speed.ok()));
    }
    wanted
}

fn half() -> Result<Expr, abacus_cas::Error> {
    Expr::integer(2).power(&Expr::integer(-1), LIMITS)
}

fn minus(a: &Expr, b: &Expr) -> Option<Expr> {
    let negative = Expr::product(vec![Expr::integer(-1), b.clone()], LIMITS).ok()?;
    Expr::sum(vec![a.clone(), negative], LIMITS).ok()
}

/// One integral from left to right.
#[derive(Debug, Clone)]
struct Integral {
    meaning: Meaning,
    integrand: Expr,
    probe: Probe,
    variable: &'static str,
    ends: [(Expr, f64); 2],
    /// The integrand in terms of the distance from either end. This is precise even where the
    /// integrand has no bound.
    from_ends: [Compiled; 2],
    signed: Option<Number>,
    absolute: Option<Number>,
    /// Both ways to calculate each part, and the sum of the differences.
    parts: Vec<f64>,
    apart: f64,
    refused: Option<Refused>,
    /// Whether the integrand has both signs inside of a part, so that the area is not known.
    has_unseen_turns: bool,
    /// The evaluations that are allowed.
    most_work: usize,
    /// Whether only a single point is missing at each end, once that was looked at.
    is_point: [Option<bool>; 2],
    used: usize,
}

impl Integral {
    fn new(
        meaning: Meaning,
        integrand: Option<Expr>,
        variable: &'static str,
        ends: &[(Expr, f64); 2],
    ) -> Option<Self> {
        let integrand = integrand?;
        let distance = Expr::variable("u").ok()?;
        let away = [
            Expr::sum(vec![ends[0].0.clone(), distance.clone()], LIMITS).ok()?,
            minus(&ends[1].0, &distance)?,
        ];
        let probe = Probe::new(integrand.clone(), variable)?;
        let mut from_ends = Vec::new();
        for (away, (end, _)) in away.iter().zip(ends) {
            let moved = integrand.substitute(&[(variable, away)], LIMITS).ok()?;
            let there = integrand.substitute(&[(variable, end)], LIMITS);
            let is_open = there.ok().and_then(|value| Number::of(&value)).is_none()
                // Such as e^(-10^8), which is too small to calculate.
                && probe.at(ends[from_ends.len()].1) != 0.0;
            // Multiplied out, what cancels at the end is gone.
            let moved = if is_open {
                moved.expand(LIMITS).unwrap_or(moved)
            } else {
                moved
            };
            from_ends.push(moved.compile("u", LIMITS).ok()?);
        }
        let [left, right] = <[Compiled; 2]>::try_from(from_ends).ok()?;
        Some(Self {
            meaning,
            probe,
            integrand,
            variable,
            ends: ends.clone(),
            from_ends: [left, right],
            signed: None,
            absolute: None,
            parts: Vec::new(),
            apart: 0.0,
            refused: None,
            has_unseen_turns: false,
            most_work: MOST_WORK,
            is_point: [None; 2],
            used: 0,
        })
    }

    fn at(&mut self, t: f64) -> f64 {
        self.used += 1;
        self.probe.at(t)
    }

    /// Looks for exact results, gaps, jumps and sign changes. Returns the parts to add up.
    fn plan(&mut self) -> Vec<(f64, f64)> {
        let [from, to] = [self.ends[0].1, self.ends[1].1];
        if from == to {
            self.signed = Number::of(&Expr::integer(0));
            self.absolute = self.signed.clone();
            return Vec::new();
        }
        let mut steps = STEPS;
        let (mut grid, mut turns) = loop {
            let step = (to - from) / f64::from(steps);
            let grid: Vec<_> = (1..steps).map(|i| from + step * f64::from(i)).collect();
            self.used += grid.len();
            let turns = self.probe.places(&grid, 0.0);
            if turns.len() * STEPS_PER_TURN < steps as usize || steps >= MOST_STEPS {
                break (grid, turns);
            }
            steps *= 4;
        };
        turns.retain(|place| place.signs.0 * place.signs.1 < 0.0 && self.probe.is_steady(place));
        self.plan_exactly(&turns);
        if self.signed.is_some() && self.absolute.is_some() {
            return Vec::new();
        }
        let mut bends = Vec::new();
        bends_of(&self.integrand, self.variable, &mut bends);
        let mut ends: Vec<f64> = turns.iter().map(|place| place.t).collect();
        for bend in bends {
            self.used += grid.len();
            ends.extend(bend.places(&grid, 0.0).iter().map(|place| place.t));
        }
        // The look at the values must not miss a peak that is known.
        let seen = ends.iter().filter(|t| self.probe.at(**t).is_finite());
        grid.extend(seen);
        grid.sort_by(f64::total_cmp);
        grid.dedup();
        match self.breaks(&grid) {
            Ok(mut breaks) => {
                breaks.extend(ends.iter().map(|t| (*t, *t)));
                self.divide(from, to, breaks)
            }
            Err(why) => {
                self.refused = Some(why);
                Vec::new()
            }
        }
    }

    fn divide(&mut self, from: f64, to: f64, mut breaks: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        breaks.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
        breaks.push((to, to));
        let mut parts = Vec::new();
        let mut start = from;
        for (end, next) in breaks {
            if end - start > 1e-13 * (to - from) {
                parts.push((start, end));
            } else if end > start {
                self.add_short(start, end);
            }
            start = start.max(next);
        }
        if parts.len() > MOST_PARTS {
            self.refused = Some(Refused::Unreliable);
            return Vec::new();
        }
        self.most_work = self.used + MOST_WORK + WORK_PER_PART * parts.len();
        parts
    }

    /// Integrates polynomials exactly. The area without signs also needs exact zeros.
    fn plan_exactly(&mut self, turns: &[Place]) {
        let expanded = self.integrand.expand(LIMITS).ok();
        let whole = expanded.and_then(|expr| antiderivative(&expr, self.variable));
        let Some(whole) = whole else { return };
        let at = |t: &Expr| whole.substitute(&[(self.variable, t)], LIMITS).ok();
        let between = |a: &Expr, b: &Expr| minus(&at(b)?, &at(a)?);
        let [(from, _), (to, _)] = &self.ends;
        self.signed = between(from, to).and_then(|value| Number::of(&value));
        let zeros: Option<Vec<_>> = turns.iter().map(|t| self.probe.exact_zero(t)).collect();
        let Some(mut edges) = zeros else { return };
        edges.insert(0, from.clone());
        edges.push(to.clone());
        let parts = edges.windows(2).map(|pair| {
            let value = between(&pair[0], &pair[1])?;
            if Number::of(&value)?.value < 0.0 {
                minus(&Expr::integer(0), &value)
            } else {
                Some(value)
            }
        });
        let sum = parts.collect::<Option<Vec<_>>>();
        let sum = sum.and_then(|parts| Expr::sum(parts, LIMITS).ok());
        self.absolute = sum.and_then(|sum| Number::of(&sum));
    }

    /// Where the integrand jumps, as the last and first parameter on both sides.
    fn breaks(&mut self, grid: &[f64]) -> Result<Vec<(f64, f64)>, Refused> {
        let values: Vec<_> = grid.iter().map(|t| self.probe.at(*t)).collect();
        let mut sizes: Vec<_> = (values.iter().filter(|v| !v.is_nan()))
            .map(|v| v.abs())
            .collect();
        sizes.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let usual = sizes.get(sizes.len() / 2).copied().ok_or(Refused::Gap)?;
        let most = sizes.last().copied().unwrap_or(0.0);
        let mut found = narrow_peaks(grid, &values, most);
        for (index, value) in values.iter().enumerate() {
            if value.is_nan() {
                let beside = [index.checked_sub(1), Some(index + 1)]
                    .map(|at| at.and_then(|at| values.get(at)).copied());
                self.is_harmless(grid, index, beside)
                    .then_some(())
                    .ok_or(Refused::Gap)?;
                found.push((grid[index], grid[index]));
                continue;
            }
            let Some(next) = values.get(index + 1).filter(|next| !next.is_nan()) else {
                continue;
            };
            if (value - next).abs() <= 1e-12 * most {
                continue;
            }
            if let Some((low, high)) = self.jump((grid[index], *value), (grid[index + 1], *next))? {
                if low.1.abs().max(high.1.abs()) > 1e6 * usual.max(1e-3 * most.min(1e3)) {
                    return Err(Refused::Gap);
                }
                found.push((low.0, high.0));
            }
        }
        Ok(found)
    }

    /// Whether only one point is missing, and both sides meet there.
    fn is_harmless(&mut self, grid: &[f64], index: usize, beside: [Option<f64>; 2]) -> bool {
        let [Some(before), Some(after)] = beside else {
            return false;
        };
        let by = 1e-7 * (self.ends[1].1 - self.ends[0].1);
        let (a, b) = (self.at(grid[index] - by), self.at(grid[index] + by));
        let size = before.abs().max(after.abs());
        a.abs().max(b.abs()) <= 2.0 * size && (a - b).abs() <= 1e-3 * size
    }

    /// Whether the integrand jumps between two points. `None` if it only is steep.
    #[expect(clippy::type_complexity, reason = "two points")]
    fn jump(
        &mut self,
        mut low: (f64, f64),
        mut high: (f64, f64),
    ) -> Result<Option<((f64, f64), (f64, f64))>, Refused> {
        let start = (high.1 - low.1).abs();
        let mut is_first = true;
        loop {
            let t = f64::midpoint(low.0, high.0);
            if t <= low.0 || t >= high.0 {
                return Ok(Some((low, high)));
            }
            let value = self.at(t);
            if value.is_nan() {
                return Err(Refused::Gap);
            }
            if self.used > self.most_work {
                return Err(Refused::Unreliable);
            }
            let (left, right) = ((value - low.1).abs(), (high.1 - value).abs());
            let limit = if is_first { 0.8 } else { 0.5 };
            if left.max(right) < limit * start {
                return Ok(None);
            }
            is_first = false;
            if left > right {
                high = (t, value);
            } else {
                low = (t, value);
            }
        }
    }

    /// The integrand at a distance from one side of a part.
    fn near(&mut self, part: (f64, f64), is_right: bool, distance: f64) -> f64 {
        self.used += 1;
        let [from, to] = [self.ends[0].1, self.ends[1].1];
        let value = match is_right {
            false if part.0 == from => self.from_ends[0].at(distance),
            true if part.1 == to => self.from_ends[1].at(distance),
            false => self.probe.at(part.0 + distance),
            true => self.probe.at(part.1 - distance),
        };
        if value.is_finite() {
            return value;
        }
        // An edge can be the one point that is missing.
        let is_end = if is_right {
            part.1 == to
        } else {
            part.0 == from
        };
        if distance > 1e-12 * (part.1 - part.0)
            || is_end && !self.is_only_a_point(usize::from(is_right))
        {
            self.refused = Some(Refused::Gap);
        }
        0.0
    }

    /// Whether the integrand comes close to one value at an end, as `sin(x)/x` does at 0.
    fn is_only_a_point(&mut self, end: usize) -> bool {
        if let Some(known) = self.is_point[end] {
            return known;
        }
        let length = self.ends[1].1 - self.ends[0].1;
        let sign = if end == 0 { 1.0 } else { -1.0 };
        let mut at = |part: f64| {
            self.used += EXACT_WORK;
            let distance = exactly(sign * part * length)?;
            let t = Expr::sum(vec![self.ends[end].0.clone(), distance], LIMITS).ok()?;
            self.probe.value(&t)
        };
        let values = [1e-6, 1e-12, 1e-18].map(&mut at);
        let is_point = if let [Some(a), Some(b), Some(c)] = values {
            let size = a.abs().max(b.abs());
            (a - b).abs() <= 1e-3 * size && (b - c).abs() <= 1e-6 * size
        } else {
            false
        };
        self.is_point[end] = Some(is_point);
        is_point
    }

    /// Calculates one part in two ways.
    fn add(&mut self, from: f64, to: f64) {
        if self.refused.is_some() {
            return;
        }
        if self.used > self.most_work {
            self.refused = Some(Refused::Unreliable);
            return;
        }
        let part = (from, to);
        let (one, other) = (self.by_exponents(part), self.by_halves(part));
        self.parts.push(one);
        self.apart += (one - other).abs() + self.noise(part, one);
    }

    /// Adds a part that is too short for the rules. At the top of a narrow peak, it still has some
    /// weight.
    fn add_short(&mut self, from: f64, to: f64) {
        let [left, middle, right] = [from, f64::midpoint(from, to), to].map(|t| self.at(t));
        if !middle.is_finite() {
            return;
        }
        let spread = (left - middle).abs().max((right - middle).abs());
        // Without a bound, the part can be about twice as large.
        let spread = if spread.is_finite() {
            spread
        } else {
            middle.abs()
        };
        self.parts.push(middle * (to - from));
        self.apart += spread * (to - from);
    }

    /// What the errors of single values add up to. Both ways share these: near 0, for example,
    /// nothing is left of `1-cos(x)`. Only at the ends are such errors common.
    fn noise(&mut self, part: (f64, f64), value: f64) -> f64 {
        let length = part.1 - part.0;
        let places: Vec<_> = [(part.0, 1.0), (part.1, -1.0)]
            .into_iter()
            .flat_map(|(end, sign)| {
                (1..=12).map(move |power| (end, sign * length * libm::pow(10.0, -f64::from(power))))
            })
            .collect();
        // Exact values take long, so first see whether something divides by zero or looks rough.
        let is_open = !(self.at(part.0).is_finite() && self.at(part.1).is_finite());
        let is_rough = is_open
            || places.iter().any(|(end, distance)| {
                let [before, here, after] =
                    [1.0 - 1e-6, 1.0, 1.0 + 1e-6].map(|by| self.at(end + by * distance));
                let rough = (before - here + (after - here)).abs();
                // Where the integrand is zero it always looks rough, but that has no weight.
                rough > 1e-11 * here.abs() && rough * distance.abs() > 1e-13 * value.abs()
            });
        if !is_rough {
            return 0.0;
        }
        let mut sum = 0.0;
        for (end, distance) in places {
            // Not more digits than it takes to be that close.
            let unit = libm::pow(10.0, libm::floor(libm::log10(distance.abs())) - 1.0);
            let t = libm::round((end + distance) / unit) * unit;
            self.used += EXACT_WORK;
            let exact = exactly(t).and_then(|t| self.probe.value(&t));
            let calculated = self.at(t);
            if let Some(exact) = exact.filter(|_| calculated.is_finite()) {
                sum += (exact - calculated).abs() * distance.abs();
            }
        }
        sum
    }

    /// The tanh-sinh rule: its points crowd so fast towards both ends that open ends do no harm.
    fn by_exponents(&mut self, part: (f64, f64)) -> f64 {
        use core::f64::consts::FRAC_PI_2;
        const REACH: f64 = 6.0;
        let length = part.1 - part.0;
        let mut point = |s: f64| {
            let u = FRAC_PI_2 * libm::sinh(s.abs());
            // The distance from the nearer end, as part of the length.
            let distance = 1.0 / (1.0 + libm::exp(2.0 * u));
            let weight = 2.0 * FRAC_PI_2 * libm::cosh(s) * distance * (1.0 - distance);
            weight * self.near(part, s > 0.0, distance * length)
        };
        let mut step = 0.5;
        let count = |step: f64| (REACH / step) as i32;
        let all = -count(step)..=count(step);
        let mut sum: f64 = all.map(|i| point(f64::from(i) * step)).sum();
        let mut last = sum * step;
        let mut change = f64::INFINITY;
        for _ in 0..7 {
            step /= 2.0;
            let reach = count(step);
            let odd = (-reach..=reach).filter(|i| i % 2 != 0);
            sum += odd.map(|i| point(f64::from(i) * step)).sum::<f64>();
            let now = sum * step;
            let before = change;
            change = (now - last).abs();
            last = now;
            if change <= 1e-14 * now.abs() || is_only_noise(change, before, now) {
                break;
            }
        }
        last * length
    }

    /// Gauss-Kronrod rules on ever shorter pieces, after stretching both ends.
    fn by_halves(&mut self, part: (f64, f64)) -> f64 {
        let length = part.1 - part.0;
        let (mut low, mut high) = (0.0f64, 0.0f64);
        let mut point = |s: f64| {
            let (r, is_right) = if s > 0.5 { (1.0 - s, true) } else { (s, false) };
            let distance = (r * r) * (r * r) * (35.0 - r * (84.0 - r * (70.0 - 20.0 * r)));
            let both = r * (1.0 - r);
            let weight = 140.0 * both * both * both;
            let value = self.near(part, is_right, distance * length);
            (low, high) = (low.min(value), high.max(value));
            weight * value
        };
        let mut pieces: Vec<_> = (0..8u32)
            .map(|i| kronrod(&mut point, f64::from(i) / 8.0, f64::from(i + 1) / 8.0))
            .collect();
        let mut before = f64::INFINITY;
        for round in 0..150 {
            let sum: f64 = pieces.iter().map(|piece| piece.value).sum();
            let error: f64 = pieces.iter().map(|piece| piece.error).sum();
            if error <= 1e-14 * sum.abs() {
                break;
            }
            if round % 8 == 7 {
                if is_only_noise(error, before, sum) {
                    break;
                }
                before = error;
            }
            let worst = (0..pieces.len()).max_by(|a, b| {
                let (a, b) = (pieces[*a].error, pieces[*b].error);
                a.partial_cmp(&b).unwrap_or(Ordering::Equal)
            });
            let Some(worst) = worst else { break };
            let Piece { from, to, .. } = pieces.swap_remove(worst);
            let middle = f64::midpoint(from, to);
            pieces.push(kronrod(&mut point, from, middle));
            pieces.push(kronrod(&mut point, middle, to));
        }
        self.has_unseen_turns |= (-low).min(high) > 1e-9 * (-low).max(high);
        pieces.iter().map(|piece| piece.value).sum::<f64>() * length
    }

    fn signed(&self, is_backwards: bool) -> Result<Number, Refused> {
        let sign = if is_backwards { -1.0 } else { 1.0 };
        match &self.signed {
            Some(number) => Ok(turned(number, is_backwards)),
            None => self.known(sign * self.parts.iter().sum::<f64>()),
        }
    }

    /// The area, which has no direction.
    fn area(&self) -> Result<Number, Refused> {
        match &self.absolute {
            Some(number) => Ok(number.clone()),
            None if self.has_unseen_turns => Err(self.refused.unwrap_or(Refused::Unreliable)),
            None => self.known(self.parts.iter().map(|part| part.abs()).sum()),
        }
    }

    /// Keeps the digits on which both ways agree.
    fn known(&self, value: f64) -> Result<Number, Refused> {
        if let Some(why) = self.refused {
            return Err(why);
        }
        let all: f64 = self.parts.iter().map(|part| part.abs()).sum();
        let apart = self.apart + 1e-15 * all;
        let nothing = Number::rounded(0.0, 10).ok_or(Refused::Unreliable);
        if apart.is_nan() || !value.is_finite() {
            return Err(Refused::Unreliable);
        }
        if value.abs() <= 1e-12 * all && apart <= 1e-11 * all || all == 0.0 {
            return nothing;
        }
        let known = libm::floor(-libm::log10(apart / value.abs()));
        if known < 4.0 {
            return Err(Refused::Unreliable);
        }
        // A digit is only shown if everything that the value could be is rounded to it.
        let mut numbers = (3..=(known as usize - 1).min(10))
            .rev()
            .filter_map(|digits| {
                let [low, number, high] = [value - 2.0 * apart, value, value + 2.0 * apart]
                    .map(|value| Number::rounded(value, digits));
                let (low, number, high) = (low?, number?, high?);
                (low.text == number.text && number.text == high.text).then_some(number)
            });
        numbers.next().ok_or(Refused::Unreliable)
    }
}

/// Whether more work does not help any more, since the values themselves are not more precise. This
/// is common far from 0, where `sin(100x)` gets a rounded angle.
fn is_only_noise(change: f64, before: f64, value: f64) -> bool {
    change <= 1e-11 * value.abs() && change >= 0.5 * before
}

/// The same number with the other sign, if asked for.
fn turned(number: &Number, is_turned: bool) -> Number {
    if !is_turned || number.is_zero() {
        return number.clone();
    }
    let text = match number.text.strip_prefix('-') {
        Some(rest) => rest.into(),
        None => alloc::format!("-{}", number.text),
    };
    Number {
        value: -number.value,
        text,
        rounded: number.rounded,
    }
}

/// Whether a variable is anywhere inside.
fn has(expr: &Expr, variable: &str) -> bool {
    match expr.view() {
        Node::Number(_) | Node::Constant(_) => false,
        Node::Variable(name) => name == variable,
        Node::Sum(parts) | Node::Product(parts) | Node::Function(_, parts) => {
            parts.iter().any(|part| has(part, variable))
        }
        Node::Power(base, exponent) => has(base, variable) || has(exponent, variable),
        _ => true,
    }
}

/// The integral of an expanded polynomial. `None` for anything else.
fn antiderivative(expr: &Expr, variable: &'static str) -> Option<Expr> {
    let alone = core::slice::from_ref(expr);
    let terms = match expr.view() {
        Node::Sum(terms) => terms.as_slice(),
        _ => alone,
    };
    let terms = terms.iter().map(|term| {
        let alone = core::slice::from_ref(term);
        let factors = match term.view() {
            Node::Product(factors) => factors.as_slice(),
            _ => alone,
        };
        let mut power = 0;
        let mut kept = Vec::new();
        for factor in factors {
            if !has(factor, variable) {
                kept.push(factor.clone());
                continue;
            }
            power += match factor.view() {
                Node::Variable(_) => 1,
                Node::Power(base, exponent) if matches!(base.view(), Node::Variable(_)) => {
                    let Node::Number(power) = exponent.view() else {
                        return None;
                    };
                    let power = power.to_i64()?;
                    (1..=1000).contains(&power).then_some(power)?
                }
                _ => return None,
            };
        }
        let next = Expr::integer(power + 1);
        kept.push(Expr::variable(variable).ok()?.power(&next, LIMITS).ok()?);
        kept.push(next.power(&Expr::integer(-1), LIMITS).ok()?);
        Expr::product(kept, LIMITS).ok()
    });
    Expr::sum(terms.collect::<Option<_>>()?, LIMITS).ok()
}

/// Where the values rise and fall again within a hundredth of the way.
fn narrow_peaks(grid: &[f64], values: &[f64], most: f64) -> Vec<(f64, f64)> {
    let reach = STEPS as usize / 200;
    let mut found = Vec::new();
    for index in 1..values.len().saturating_sub(1) {
        let away = |other: usize| values[index] - values[other];
        let (before, after) = (away(index - 1), away(index + 1));
        if before * after < 0.0 || before == 0.0 {
            continue;
        }
        let far = [
            away(index.saturating_sub(reach)),
            away((index + reach).min(values.len() - 1)),
        ];
        if far[0] * far[1] > 0.0 && far[0].abs().min(far[1].abs()) > 0.1 * most {
            found.push((grid[index], grid[index]));
        }
    }
    // Waves are not peaks.
    if found.len() > MOST_PEAKS {
        found.clear();
    }
    found
}

/// Collects what must not be zero inside of a part: there `|x|` has a corner, `cbrt(x)` is
/// upright, and `e^(-x^2)` or `1/(1+x^2)` can have a peak that is too narrow to be seen.
fn bends_of(expr: &Expr, variable: &'static str, found: &mut Vec<Probe>) {
    let mut bend = |inner: &Expr| {
        if found.len() < 16 && has(inner, variable) {
            let probe = Probe::new(inner.clone(), variable);
            // It can touch zero too, as at the tip of a cardioid.
            found.extend(probe.as_ref().and_then(Probe::slope));
            found.extend(probe);
        }
    };
    let peak = |inner: &Expr, found: &mut Vec<Probe>| {
        if found.len() < 16 && has(inner, variable) {
            let probe = Probe::new(inner.clone(), variable);
            found.extend(probe.as_ref().and_then(Probe::slope));
        }
    };
    match expr.view() {
        Node::Function(head, parts) => {
            if *head == Head::Abs {
                parts.iter().for_each(&mut bend);
            }
            parts
                .iter()
                .for_each(|part| bends_of(part, variable, found));
        }
        Node::Sum(parts) | Node::Product(parts) => {
            parts
                .iter()
                .for_each(|part| bends_of(part, variable, found));
        }
        Node::Power(base, exponent) => {
            match exponent.view() {
                Node::Number(power) if !power.is_integer() => bend(base),
                Node::Number(power) if !(0..=8).contains(&power.to_i64().unwrap_or(-1)) => {
                    peak(base, found);
                }
                Node::Number(_) => {}
                _ => peak(exponent, found),
            }
            bends_of(base, variable, found);
            bends_of(exponent, variable, found);
        }
        _ => {}
    }
}

/// Part of an integral, with an estimate of its error.
struct Piece {
    from: f64,
    to: f64,
    value: f64,
    error: f64,
}

/// The points of the 15-point Kronrod rule, its weights, and those of the 7-point Gauss rule.
const KRONROD: [(f64, f64, f64); 8] = [
    (0.991_455_371_120_812_6, 0.022_935_322_010_529_22, 0.0),
    (
        0.949_107_912_342_758_5,
        0.063_092_092_629_978_55,
        0.129_484_966_168_869_7,
    ),
    (0.864_864_423_359_769_1, 0.104_790_010_322_250_2, 0.0),
    (
        0.741_531_185_599_394_4,
        0.140_653_259_715_525_9,
        0.279_705_391_489_276_7,
    ),
    (0.586_087_235_467_691_1, 0.169_004_726_639_267_9, 0.0),
    (
        0.405_845_151_377_397_2,
        0.190_350_578_064_785_4,
        0.381_830_050_505_118_9,
    ),
    (0.207_784_955_007_898_5, 0.204_432_940_075_298_9, 0.0),
    (0.0, 0.209_482_141_084_727_8, 0.417_959_183_673_469_4),
];

fn kronrod(function: &mut impl FnMut(f64) -> f64, from: f64, to: f64) -> Piece {
    let (middle, half) = (f64::midpoint(from, to), (to - from) / 2.0);
    let (mut fine, mut coarse) = (0.0, 0.0);
    for (place, weight, gauss) in KRONROD {
        let value = if place == 0.0 {
            function(middle)
        } else {
            function(middle - half * place) + function(middle + half * place)
        };
        fine += weight * value;
        coarse += gauss * value;
    }
    Piece {
        from,
        to,
        value: fine * half,
        error: ((fine - coarse) * half).abs(),
    }
}
