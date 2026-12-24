//! Finding exact places near calculated ones.

use crate::number::{Number, exactly};
use abacus_cas::{Compiled, Constant, Expr, Limits};
use alloc::{vec, vec::Vec};

const LIMITS: &Limits = &Limits::DEFAULT;

/// An expression in one variable, to look for places where it is zero.
#[derive(Debug, Clone)]
pub(crate) struct Probe {
    expr: Expr,
    variable: &'static str,
    fast: Compiled,
}

/// Where a value changes its sign or is zero.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    pub t: f64,
    /// The neighbors between which it was found.
    pub between: (f64, f64),
    /// The signs before and after.
    pub signs: (f64, f64),
    /// Whether the value was zero for a while.
    pub is_flat: bool,
}

impl Probe {
    pub fn new(expr: Expr, variable: &'static str) -> Option<Self> {
        let fast = expr.compile(variable, LIMITS).ok()?;
        Some(Self {
            expr,
            variable,
            fast,
        })
    }

    pub fn slope(&self) -> Option<Self> {
        Self::new(self.expr.diff(self.variable, LIMITS).ok()?, self.variable)
    }

    pub fn at(&self, t: f64) -> f64 {
        let value = self.fast.at(t);
        if value.is_finite() { value } else { f64::NAN }
    }

    /// The exact value, if there is one.
    pub fn exact(&self, t: &Expr) -> Option<Number> {
        let filled = self.expr.substitute(&[(self.variable, t)], LIMITS).ok()?;
        Number::of(&filled)
    }

    /// The nearest `f64` to the exact value, if there is one.
    pub fn value(&self, t: &Expr) -> Option<f64> {
        let value = self.expr.approx(20, &[(self.variable, t)], LIMITS);
        Some(value.ok()?.to_f64())
    }

    /// Finds sign changes and zeros between neighbors in `grid`. Smaller values than `noise` have
    /// no reliable sign.
    pub fn places(&self, grid: &[f64], noise: f64) -> Vec<Place> {
        let values: Vec<_> = grid.iter().map(|t| self.at(*t)).collect();
        let mut found = Vec::new();
        let mut index = 0;
        while index < grid.len() {
            let start = index;
            index += 1;
            let value = values[start];
            if value.is_nan() {
                continue;
            }
            if value == 0.0 {
                while index < grid.len() && values[index] == 0.0 {
                    index += 1;
                }
                let sign = |at: Option<usize>| {
                    let value = at.and_then(|at| values.get(at)).copied();
                    value.map_or(f64::NAN, |v| if v.is_nan() { v } else { v.signum() })
                };
                let before = start.checked_sub(1);
                let sizes = [before.map(|at| values[at]), values.get(index).copied()];
                let is_flat = index - start > 1;
                // Around 0, x^400 is too small for an `f64`.
                let least = if is_flat { 0.0 } else { noise };
                if sizes.iter().flatten().any(|v| v.abs() > least) {
                    found.push(Place {
                        t: f64::midpoint(grid[start], grid[index - 1]),
                        between: (
                            grid[before.unwrap_or(start)],
                            grid[index.min(grid.len() - 1)],
                        ),
                        signs: (sign(before), sign(Some(index))),
                        is_flat,
                    });
                }
                continue;
            }
            let Some(next) = values.get(index).copied() else {
                break;
            };
            if value * next < 0.0 && value.abs().max(next.abs()) > noise {
                found.push(self.bisect((grid[start], value), (grid[index], next)));
            }
        }
        found
    }

    fn bisect(&self, from: (f64, f64), to: (f64, f64)) -> Place {
        let (mut low, mut high) = (from, to);
        loop {
            let t = f64::midpoint(low.0, high.0);
            if t <= low.0 || t >= high.0 {
                break;
            }
            let value = self.at(t);
            // A slope has no value at a corner.
            if value == 0.0 || value.is_nan() {
                (low, high) = ((t, value), (t, value));
                break;
            }
            if value * low.1 > 0.0 {
                low = (t, value);
            } else {
                high = (t, value);
            }
        }
        let best = if low.1.is_nan() || low.1.abs() <= high.1.abs() {
            low
        } else {
            high
        };
        Place {
            t: best.0,
            between: (from.0, to.0),
            signs: (from.1.signum(), to.1.signum()),
            is_flat: false,
        }
    }

    /// Whether this goes through zero at a place, rather than jumping over it.
    pub fn is_steady(&self, place: &Place) -> bool {
        let ends = [place.between.0, place.between.1].map(|t| self.at(t).abs());
        let near = [1.0 - 1e-14, 1.0 + 1e-14].map(|by| self.at(place.t * by).abs());
        let far = ends[0].max(ends[1]);
        near[0].min(near[1]).min(self.at(place.t).abs()) <= 1e-6 * far
    }

    /// Looks for a fraction, or such a part of π, where this is exactly zero.
    pub fn exact_zero(&self, place: &Place) -> Option<Expr> {
        candidates(place).find(|t| self.exact(t).is_some_and(|value| value.is_zero()))
    }

    /// How many digits of `t` are certain, since the sign changes that close to it.
    pub fn digits(&self, t: f64) -> Option<usize> {
        let sign = |t: f64| Some(self.exact(&exactly(t)?)?.value.signum());
        [(1e-12, 10), (1e-10, 8), (1e-8, 6), (1e-6, 4)]
            .into_iter()
            .find(|(by, _)| {
                let sides = (sign(t * (1.0 - by)), sign(t * (1.0 + by)));
                matches!(sides, (Some(a), Some(b)) if a != b)
            })
            .map(|(_, digits)| digits)
    }
}

/// Simple fractions near a place, and such parts of π.
pub(crate) fn candidates(place: &Place) -> impl Iterator<Item = Expr> {
    let (low, high) = place.between;
    let t = place.t;
    let (low, high) = (low.min(t), high.max(t));
    let near = 1e-4 * t.abs().max(1.0);
    let fits = move |value: f64| (value - t).abs() <= near && value >= low && value <= high;
    let pi = core::f64::consts::PI;
    let whole = fractions(t, 1000)
        .into_iter()
        .filter(move |(top, bottom)| fits(*top as f64 / *bottom as f64))
        .filter_map(|(top, bottom)| fraction(top, bottom));
    let turns = fractions(t / pi, 24)
        .into_iter()
        .filter(move |(top, bottom)| *top != 0 && fits(*top as f64 / *bottom as f64 * pi))
        .filter_map(|(top, bottom)| {
            let parts = vec![fraction(top, bottom)?, Expr::constant(Constant::Pi)];
            Expr::product(parts, LIMITS).ok()
        });
    whole.chain(turns)
}

fn fraction(top: i64, bottom: i64) -> Option<Expr> {
    let under = Expr::integer(bottom).power(&Expr::integer(-1), LIMITS);
    Expr::product(vec![Expr::integer(top), under.ok()?], LIMITS).ok()
}

/// The best fractions for a value, simplest first.
fn fractions(value: f64, most: i64) -> Vec<(i64, i64)> {
    let mut found = Vec::new();
    if value.is_nan() || value.abs() >= 1e12 {
        return found;
    }
    let (mut last, mut now) = ((1i64, 0i64), (libm::floor(value) as i64, 1i64));
    let mut rest = value - libm::floor(value);
    loop {
        found.push(now);
        if rest < 1e-9 {
            return found;
        }
        let part = libm::floor(1.0 / rest);
        rest = 1.0 / rest - part;
        let part = part.min(1e9) as i64;
        let next = (part * now.0 + last.0, part * now.1 + last.1);
        if next.1 > most {
            return found;
        }
        (last, now) = (now, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_fractions_come_first() {
        assert_eq!(fractions(0.5, 10), [(0, 1), (1, 2)]);
        assert_eq!(fractions(-1.25, 10), [(-2, 1), (-1, 1), (-5, 4)]);
        assert!(fractions(1.0 / 3.0 - 1e-15, 1000).contains(&(1, 3)));
        assert!(fractions(2.9999999999, 1000).contains(&(3, 1)));
        assert!(fractions(f64::NAN, 10).is_empty());
    }
}
