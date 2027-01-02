//! Reading a line as a curve.

use crate::number::{DIGITS, Number, exactly};
use abacus_cas::{
    Compiled, Error, ErrorKind, Expr, Head, Limits, Settings, Typed, TypedView, parse,
};
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::ops::Range;

/// What a curve is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `y` for each `x`.
    Function,
    /// A point for each `t`.
    Parametric,
    /// A distance from the origin for each angle `t`.
    Polar,
}

/// A point with `D` coordinates for each value of a parameter.
#[derive(Debug, Clone)]
pub struct Path<const D: usize>([Compiled; D]);

impl<const D: usize> Path<D> {
    /// Makes a path from a function for each coordinate.
    pub fn new(parts: [Compiled; D]) -> Self {
        Self(parts)
    }

    /// The point at `t`. All of it is NaN where any part is undefined or out of range.
    pub fn at(&self, t: f64) -> [f64; D] {
        let point = self.0.each_ref().map(|part| part.at(t));
        if point.iter().all(|part| part.is_finite()) {
            point
        } else {
            [f64::NAN; D]
        }
    }
}

/// How steep a curve is at a point.
#[derive(Debug, Clone, PartialEq)]
pub enum Slope {
    /// How much it rises for each step to the right.
    Value(Number),
    /// It goes straight up or down.
    Upright,
    /// It has no slope there, or none can be found.
    None,
}

/// Why a line is not a curve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    /// What is wrong.
    pub message: String,
    /// What the library said, if it could not read the formula.
    pub kind: Option<ErrorKind>,
    /// Where it is, in bytes of the text.
    pub span: Option<Range<usize>>,
}

/// A curve in the plane.
#[derive(Debug, Clone)]
pub struct Curve {
    kind: Kind,
    /// `x` and `y`, in terms of the parameter.
    pub(crate) parts: [Expr; 2],
    /// The distance from the origin, for polar curves.
    pub(crate) radius: Option<Expr>,
    /// The derivatives of `parts`, if both have one.
    pub(crate) slopes: Option<[Expr; 2]>,
    path: Path<2>,
}

impl Curve {
    /// Reads `x^2`, `y = x^2`, `f(x) = x^2`, `(cos(t), sin(t))` or `r = 1+cos(θ)`.
    ///
    /// # Errors
    ///
    /// When it is none of these, or has no value anywhere.
    pub fn read(text: &str, limits: &Limits) -> Result<Self, Mistake> {
        read(&plain(text), limits).map_err(|mut mistake| {
            mistake.span = mistake.span.map(|span| widen(text, span));
            mistake
        })
    }

    /// What kind of curve this is.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// Its points, calculated quickly. The parameter of a function is `x`.
    pub fn path(&self) -> &Path<2> {
        &self.path
    }

    /// The name of its parameter.
    pub(crate) fn variable(&self) -> &'static str {
        variable(self.kind)
    }

    /// The exact point at `t`, which counts as the shortest decimal that is this `f64`.
    pub fn point(&self, t: f64) -> Option<[Number; 2]> {
        self.point_at(&exactly(t)?)
    }

    pub(crate) fn point_at(&self, t: &Expr) -> Option<[Number; 2]> {
        let [x, y] = self.parts.each_ref().map(|part| self.fill(part, t));
        Some([Number::of(&x?)?, Number::of(&y?)?])
    }

    /// Puts a value in place of the parameter.
    pub(crate) fn fill(&self, expr: &Expr, t: &Expr) -> Option<Expr> {
        let values = [(self.variable(), t)];
        expr.substitute(&values, &Limits::DEFAULT).ok()
    }

    /// The slope at `t`.
    pub fn slope(&self, t: f64) -> Slope {
        exactly(t).map_or(Slope::None, |t| self.slope_at(&t))
    }

    pub(crate) fn slope_at(&self, t: &Expr) -> Slope {
        let slope = self.find_slope(t).or_else(|| self.slope_beside(t));
        slope.unwrap_or(Slope::None)
    }

    /// The slope of a function where the formula for it has no value, as for `x*abs(x)` at 0. If the
    /// function does not jump, it is what the slopes on both sides come close to.
    fn slope_beside(&self, t: &Expr) -> Option<Slope> {
        if self.kind != Kind::Function {
            return None;
        }
        let limits = &Limits::DEFAULT;
        let [_, dy] = self.slopes.as_ref()?;
        let value = |expr: &Expr, t: &Expr| {
            let value = expr.approx(20, &[(self.variable(), t)], limits);
            Some(value.ok()?.to_f64())
        };
        let here = value(&self.parts[1], t)?;
        let beside = |distance: f64| {
            let t = Expr::sum(vec![t.clone(), exactly(distance)?], limits).ok()?;
            let jump = value(&self.parts[1], &t)? - here;
            let is_joined = jump.abs() <= 1e-9 * libm::sqrt(distance.abs());
            value(dy, &t).filter(|_| is_joined)
        };
        let far = [beside(-1e-20)?, beside(1e-20)?];
        let near = [beside(-1e-30)?, beside(1e-30)?];
        let most = |values: [f64; 2]| values[0].abs().max(values[1].abs());
        if most(near) <= 1e-4 * most(far) {
            return Some(Slope::Value(Number::rounded(0.0, DIGITS)?));
        }
        let is_same = |value: &f64| (value - near[0]).abs() <= 1e-14 * near[0].abs();
        let agree = near.iter().chain(&far).all(is_same);
        agree.then_some(Slope::Value(Number::rounded(near[0], DIGITS)?))
    }

    fn find_slope(&self, t: &Expr) -> Option<Slope> {
        // The derivative can have a value where the curve has none, as for `ln(x)` left of 0.
        self.point_at(t)?;
        let [dx, dy] = self.slopes.as_ref()?;
        let (dx, dy) = (self.fill(dx, t)?, self.fill(dy, t)?);
        if self.kind == Kind::Function {
            return Some(Slope::Value(Number::of(&dy)?));
        }
        let (right, up) = (Number::of(&dx)?.value, Number::of(&dy)?.value);
        if right == 0.0 {
            return Some(if up == 0.0 {
                Slope::None
            } else {
                Slope::Upright
            });
        }
        let limits = &Limits::DEFAULT;
        let under = dx.power(&Expr::integer(-1), limits).ok()?;
        let slope = Expr::product(vec![dy, under], limits).ok()?;
        Some(Slope::Value(Number::of(&slope)?))
    }

    /// The derivative of a function, as a formula.
    ///
    /// # Errors
    ///
    /// When this is not a function, part of it has no derivative, or it is too large.
    pub fn derivative(&self, limits: &Limits) -> Result<String, Error> {
        if self.kind != Kind::Function {
            return Err(ErrorKind::Syntax("only functions of x have a derivative here").into());
        }
        Ok(self.parts[1].diff("x", limits)?.to_string())
    }
}

fn variable(kind: Kind) -> &'static str {
    if kind == Kind::Function { "x" } else { "t" }
}

/// Writes `t` for `θ` and `theta`, without moving anything else.
fn plain(text: &str) -> String {
    let mut plain = text.replace('θ', " t");
    let mut from = 0;
    while let Some(at) = plain[from..].find("theta").map(|at| at + from) {
        let end = at + "theta".len();
        let joins = |c: char| c.is_ascii_alphabetic() || c == '_';
        let is_word = !plain[..at].ends_with(joins)
            && !plain[end..].starts_with(|c: char| joins(c) || c.is_ascii_digit());
        if is_word {
            plain.replace_range(at..end, "t    ");
        }
        from = end;
    }
    plain
}

/// Makes a range start and end between two characters.
fn widen(text: &str, span: Range<usize>) -> Range<usize> {
    let mut start = span.start.min(text.len());
    while !text.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = span.end.clamp(start, text.len());
    while !text.is_char_boundary(end) {
        end += 1;
    }
    start..end
}

/// The range of `part`, which is a piece of `text`, without the spaces around it.
fn trimmed(text: &str, part: Range<usize>) -> Range<usize> {
    let inner = &text[part.clone()];
    let start = part.end - inner.trim_start().len();
    let end = part.start + inner.trim_end().len();
    start..end.max(start)
}

fn read(text: &str, limits: &Limits) -> Result<Curve, Mistake> {
    let Some(at) = text.find('=') else {
        let all = trimmed(text, 0..text.len());
        return match parts(text, &all) {
            Some(parts) => parametric(text, &all, &parts, limits),
            None => function(text, all, limits, false),
        };
    };
    let left = trimmed(text, 0..at);
    let right = trimmed(text, at + 1..text.len());
    let name: String = (text[left.clone()].chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    match name.as_str() {
        "y" | "f(x)" | "y(x)" => function(text, right, limits, true),
        "r" | "r(t)" => polar(text, right, limits),
        _ => Err(Mistake {
            message: "A line can start with y =, f(x) = or r =".into(),
            kind: None,
            span: Some(left),
        }),
    }
}

/// Splits `(…, …)` at the commas outside of further parentheses. `None` if there are none, or if
/// the first parenthesis closes before the end.
fn parts(text: &str, all: &Range<usize>) -> Option<Vec<Range<usize>>> {
    let inner = text[all.clone()].strip_prefix('(')?.strip_suffix(')')?;
    let first = all.start + 1;
    let (mut depth, mut start, mut parts) = (0usize, first, Vec::new());
    for (at, c) in inner.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => {
                parts.push(start..first + at);
                start = first + at + 1;
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(start..all.end - 1);
    Some(parts)
}

/// Reads part of the text. Places in it stay places in the whole text.
fn typed(text: &str, part: &Range<usize>, limits: &Limits) -> Result<Typed, Mistake> {
    let alone = " ".repeat(part.start) + &text[part.clone()];
    parse(&alone, limits).map_err(|error| Mistake::from_error(&error))
}

impl Mistake {
    fn from_error(error: &Error) -> Self {
        Self {
            message: error.to_string(),
            kind: Some(error.kind().clone()),
            span: error.span(),
        }
    }
}

fn tidy(typed: &Typed, limits: &Limits) -> Result<Expr, Mistake> {
    let settings = Settings {
        limits: limits.clone(),
        ..Settings::default()
    };
    let tidy = typed.tidy(&settings);
    tidy.map_err(|error| Mistake::from_error(&error))
}

/// Collects the variables with their places.
fn names<'a>(typed: &'a Typed, found: &mut Vec<(&'a str, Range<usize>)>) {
    match typed.view() {
        TypedView::Number(_) | TypedView::Constant(_) => {}
        TypedView::Variable(name) => found.push((name, typed.span())),
        TypedView::Group(a)
        | TypedView::Negate(a)
        | TypedView::Factorial(a)
        | TypedView::Percent(a) => names(a, found),
        TypedView::Sum(parts) => parts.iter().for_each(|(_, part)| names(part, found)),
        TypedView::Product(parts) => parts.iter().for_each(|(_, part)| names(part, found)),
        TypedView::Power(a, b) => {
            names(a, found);
            names(b, found);
        }
        TypedView::Call(_, args) | TypedView::Apply(_, args) => {
            args.iter().for_each(|arg| names(arg, found))
        }
    }
}

/// Checks that there is no variable but `wanted`. `explain` words what is wrong with the other
/// parameter.
fn only(typed: &Typed, wanted: &str, explain: impl Fn(bool) -> String) -> Result<(), Mistake> {
    let mut found = Vec::new();
    names(typed, &mut found);
    let has_wanted = found.iter().any(|(name, _)| *name == wanted);
    match found.into_iter().find(|(name, _)| *name != wanted) {
        None => Ok(()),
        Some((name, span)) => Err(Mistake {
            message: if name == "x" || name == "t" {
                explain(has_wanted)
            } else {
                format!("`{name}` has no value")
            },
            kind: None,
            span: Some(span),
        }),
    }
}

fn only_t(typed: &Typed) -> Result<(), Mistake> {
    only(typed, "t", |_| {
        "This curve needs `t` in place of `x`".into()
    })
}

fn function(
    text: &str,
    part: Range<usize>,
    limits: &Limits,
    is_named: bool,
) -> Result<Curve, Mistake> {
    let typed = typed(text, &part, limits)?;
    only(&typed, "x", |has_x| {
        if is_named || has_x {
            "A function of x cannot contain `t`".into()
        } else {
            "For a curve in t, write r = … or (…, …)".into()
        }
    })?;
    let x = Expr::variable("x").map_err(|error| Mistake::from_error(&error))?;
    finish(Kind::Function, [x, tidy(&typed, limits)?], None, limits)
}

fn parametric(
    text: &str,
    all: &Range<usize>,
    parts: &[Range<usize>],
    limits: &Limits,
) -> Result<Curve, Mistake> {
    let [x, y] = parts else {
        return Err(Mistake {
            message: "A curve in the plane has two parts".into(),
            kind: None,
            span: Some(all.start + 1..all.end - 1),
        });
    };
    let part = |part: &Range<usize>| {
        let typed = typed(text, part, limits)?;
        only_t(&typed)?;
        tidy(&typed, limits)
    };
    finish(Kind::Parametric, [part(x)?, part(y)?], None, limits)
}

fn polar(text: &str, part: Range<usize>, limits: &Limits) -> Result<Curve, Mistake> {
    let typed = typed(text, &part, limits)?;
    only_t(&typed)?;
    let radius = tidy(&typed, limits)?;
    let along = |head| {
        let angle = Expr::function(head, vec![Expr::variable("t")?], limits)?;
        Expr::product(vec![radius.clone(), angle], limits)
    };
    let [x, y] =
        [Head::Cos, Head::Sin].map(|head| along(head).map_err(|error| Mistake::from_error(&error)));
    finish(Kind::Polar, [x?, y?], Some(radius), limits)
}

fn finish(
    kind: Kind,
    parts: [Expr; 2],
    radius: Option<Expr>,
    limits: &Limits,
) -> Result<Curve, Mistake> {
    let name = variable(kind);
    let [x, y] = parts
        .each_ref()
        .map(|part| (part.compile(name, limits)).map_err(|error| Mistake::from_error(&error)));
    let path = Path::new([x?, y?]);
    let [dx, dy] = parts.each_ref().map(|part| part.diff(name, limits).ok());
    Ok(Curve {
        kind,
        slopes: dx.zip(dy).map(<[Expr; 2]>::from),
        parts,
        radius,
        path,
    })
}
