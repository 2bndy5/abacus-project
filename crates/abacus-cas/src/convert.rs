//! Turning what was typed into a tidy expression.

use crate::{
    AngleUnit, Builtin, Constant, Error, ErrorKind, Expr, Head, Limits, Names, ProductOp, Rational,
    Settings, Sign, Typed, TypedView, Undefined,
};
use alloc::{vec, vec::Vec};
use core::cell::Cell;

/// What tidying needs to know besides the expression.
struct Context<'a> {
    settings: &'a Settings,
    names: &'a Names<'a>,
    /// What the parameters of the function stand for, inside of one.
    arguments: &'a [(&'a str, Expr)],
    /// The depths of the input and of the functions around this.
    depth: usize,
    /// Whether this is a part of a function.
    is_inside: bool,
    /// How many of those were worked on.
    visited: &'a Cell<usize>,
}

impl Context<'_> {
    fn limits(&self) -> &Limits {
        &self.settings.limits
    }

    fn value(&self, name: &str) -> Option<&Expr> {
        let argument = self.arguments.iter().find(|(known, _)| *known == name);
        let value = || self.names.values.iter().find(|(known, _)| *known == name);
        argument
            .map(|(_, value)| value)
            .or_else(|| value().map(|(_, value)| *value))
    }

    /// Counts a part of a function. A short formula can use others many times.
    fn count(&self) -> Result<(), Error> {
        self.visited.set(self.visited.get() + 1);
        if self.visited.get() > self.limits().nodes {
            return Err(ErrorKind::TooLarge.into());
        }
        self.limits().go_on()
    }
}

impl Typed {
    /// Evaluates and rearranges this into its tidy form.
    ///
    /// # Errors
    ///
    /// When part of it has no real value, even if that part is multiplied by zero, or when the
    /// result is larger than the limits allow. The error carries the byte range of that part.
    pub fn tidy(&self, settings: &Settings) -> Result<Expr, Error> {
        self.tidy_with(settings, &[])
    }

    /// Like [`Typed::tidy`], with values for some names.
    ///
    /// They are filled in first. Doing that later would lose errors: `a/a` tidies to `1`, but is
    /// undefined when `a` is 0.
    ///
    /// # Errors
    ///
    /// As for [`Typed::tidy`].
    pub fn tidy_with(&self, settings: &Settings, values: &[(&str, &Expr)]) -> Result<Expr, Error> {
        let names = Names {
            values,
            ..Names::default()
        };
        self.tidy_using(settings, &names)
    }

    /// Like [`Typed::tidy_with`], also with functions that are not built in.
    ///
    /// The places in an error are those of this text. If something inside of a function is wrong,
    /// that is where the function is used.
    ///
    /// # Errors
    ///
    /// As for [`Typed::tidy`]. Functions inside of each other count together for the limits, so one
    /// that uses itself is too large.
    pub fn tidy_using(&self, settings: &Settings, names: &Names<'_>) -> Result<Expr, Error> {
        self.tidy_in(&Context {
            settings,
            names,
            arguments: &[],
            depth: self.depth(),
            is_inside: false,
            visited: &Cell::new(0),
        })
    }

    fn tidy_in(&self, context: &Context<'_>) -> Result<Expr, Error> {
        if context.is_inside {
            context.count()?;
        }
        let result = match self.view() {
            TypedView::Number(value) => Ok(Expr::number(value.clone())),
            TypedView::Constant(constant) => Ok(Expr::constant(*constant)),
            TypedView::Variable(name) => match context.value(name) {
                Some(value) => Ok(value.clone()),
                None => Expr::variable(name),
            },
            TypedView::Group(inner) => inner.tidy_in(context),
            TypedView::Negate(inner) => negate(inner, context),
            TypedView::Sum(terms) => sum(terms, context),
            TypedView::Product(factors) => product(factors, context),
            TypedView::Power(base, exponent) => power(base, exponent, context),
            TypedView::Factorial(inner) => factorial(inner, context),
            TypedView::Percent(inner) => percent(inner, context),
            TypedView::Call(function, args) => call(*function, args, context),
            TypedView::Apply(name, args) => apply(name, args, context),
        };
        result.map_err(|error| error.with_span(self.span()))
    }
}

/// Calculates a function that is not built in, with its arguments filled in.
fn apply(name: &str, args: &[Typed], context: &Context<'_>) -> Result<Expr, Error> {
    let function = context.names.functions.iter();
    let function = function.copied().find(|(known, _)| *known == name);
    let Some((_, function)) = function else {
        return Err(ErrorKind::UnknownFunction(name.into()).into());
    };
    let parameters = function.parameters();
    if parameters.len() != args.len() {
        return Err(Error::new(ErrorKind::WrongCount {
            function: name.into(),
            expected: parameters.len(),
            found: args.len(),
        }));
    }
    let depth = context.depth + function.body().depth() + 1;
    if depth > context.limits().depth {
        return Err(ErrorKind::TooLarge.into());
    }
    let mut arguments = Vec::with_capacity(args.len());
    for (parameter, arg) in parameters.iter().zip(args) {
        arguments.push((parameter.as_str(), arg.tidy_in(context)?));
    }
    let inside = Context {
        arguments: &arguments,
        depth,
        is_inside: true,
        ..*context
    };
    // Its places are those of another text.
    (function.body().tidy_in(&inside)).map_err(Error::without_span)
}

fn negate(inner: &Typed, context: &Context<'_>) -> Result<Expr, Error> {
    inner.tidy_in(context)?.negate(context.limits())
}

fn power(base: &Typed, exponent: &Typed, context: &Context<'_>) -> Result<Expr, Error> {
    let base = base.tidy_in(context)?;
    base.power(&exponent.tidy_in(context)?, context.limits())
}

fn sum(terms: &[(Sign, Typed)], context: &Context<'_>) -> Result<Expr, Error> {
    let mut tidy = Vec::with_capacity(terms.len());
    for (sign, term) in terms {
        let is_percent = matches!(term.view(), TypedView::Percent(_));
        let mut term = term.tidy_in(context)?;
        if is_percent && !tidy.is_empty() {
            // A percentage of everything before it.
            let before = Expr::sum(core::mem::take(&mut tidy), context.limits())?;
            term = Expr::product(vec![before.clone(), term], context.limits())?;
            tidy.push(before);
        }
        tidy.push(match sign {
            Sign::Plus => term,
            Sign::Minus => term.negate(context.limits())?,
        });
    }
    Expr::sum(tidy, context.limits())
}

fn product(factors: &[(ProductOp, Typed)], context: &Context<'_>) -> Result<Expr, Error> {
    let mut tidy = Vec::with_capacity(factors.len());
    for (operator, factor) in factors {
        let value = factor.tidy_in(context)?;
        tidy.push(match operator {
            ProductOp::Times => value,
            ProductOp::Divide => divisor(&value, factor, context.limits())?,
        });
    }
    Expr::product(tidy, context.limits())
}

fn divisor(value: &Expr, source: &Typed, limits: &Limits) -> Result<Expr, Error> {
    (value.invert(limits)).map_err(|error| error.with_span(source.span()))
}

fn factorial(inner: &Typed, context: &Context<'_>) -> Result<Expr, Error> {
    Expr::function(
        Head::Factorial,
        vec![inner.tidy_in(context)?],
        context.limits(),
    )
}

fn percent(inner: &Typed, context: &Context<'_>) -> Result<Expr, Error> {
    (inner.tidy_in(context)?).scale(&Rational::ratio(1, 100), context.limits())
}

/// How many radians one unit is, divided by pi. `None` for radians themselves.
fn unit(angle: AngleUnit) -> Option<Rational> {
    (angle.per_half_turn()).map(|half_turn| Rational::ratio(1, half_turn))
}

/// Applies a function whose argument is an angle in the chosen unit.
fn of_angle(head: Head, args: Vec<Expr>, context: &Context<'_>) -> Result<Expr, Error> {
    let limits = context.limits();
    let Some(unit) = unit(context.settings.angle) else {
        return Expr::function(head, args, limits);
    };
    let mut radians = Vec::with_capacity(args.len());
    for arg in args {
        let factors = vec![
            arg,
            Expr::constant(Constant::Pi),
            Expr::number(unit.clone()),
        ];
        radians.push(Expr::product(factors, limits)?);
    }
    Expr::function(head, radians, limits)
}

/// Applies a function whose result is an angle in the chosen unit.
fn to_angle(head: Head, args: Vec<Expr>, context: &Context<'_>) -> Result<Expr, Error> {
    let limits = context.limits();
    let radians = Expr::function(head, args, limits)?;
    let Some(unit) = unit(context.settings.angle) else {
        return Ok(radians);
    };
    let one = Expr::constant(Constant::Pi).scale(&unit, limits)?;
    Expr::product(vec![radians, one.invert(limits)?], limits)
}

fn call(function: Builtin, args: &[Typed], context: &Context<'_>) -> Result<Expr, Error> {
    let limits = context.limits();
    let mut tidy = Vec::with_capacity(args.len());
    for arg in args {
        tidy.push(arg.tidy_in(context)?);
    }
    // The parser has already checked how many arguments there are.
    let root = |args: &[Expr], degree: &Expr| match args.first() {
        Some(x) => x.power(&degree.invert(limits)?, limits),
        None => Err(Undefined::OutOfDomain(function.name()).into()),
    };
    let head = match function {
        Builtin::Sqrt => return root(&tidy, &Expr::integer(2)),
        Builtin::Cbrt => return root(&tidy, &Expr::integer(3)),
        Builtin::Root => {
            let degree = tidy.pop().unwrap_or_else(|| Expr::integer(0));
            return root(&tidy, &degree);
        }
        Builtin::Exp => {
            return Expr::constant(Constant::E).power(&Expr::product(tidy, limits)?, limits);
        }
        Builtin::Log => {
            let base = if tidy.len() > 1 { tidy.pop() } else { None };
            let base = base.unwrap_or_else(|| Expr::integer(10));
            let base = Expr::function(Head::Ln, vec![base], limits)?;
            let value = Expr::function(Head::Ln, tidy, limits)?;
            return Expr::product(vec![value, base.invert(limits)?], limits);
        }
        Builtin::Sin => return of_angle(Head::Sin, tidy, context),
        Builtin::Cos => return of_angle(Head::Cos, tidy, context),
        Builtin::Tan => return of_angle(Head::Tan, tidy, context),
        Builtin::Sec => return of_angle(Head::Cos, tidy, context)?.invert(limits),
        Builtin::Csc => return of_angle(Head::Sin, tidy, context)?.invert(limits),
        Builtin::Cot => {
            let sine = of_angle(Head::Sin, tidy.clone(), context)?.invert(limits)?;
            return Expr::product(vec![of_angle(Head::Cos, tidy, context)?, sine], limits);
        }
        Builtin::Asin => return to_angle(Head::Asin, tidy, context),
        Builtin::Acos => return to_angle(Head::Acos, tidy, context),
        Builtin::Atan => return to_angle(Head::Atan, tidy, context),
        Builtin::Abs => Head::Abs,
        Builtin::Sign => Head::Sign,
        Builtin::Floor => Head::Floor,
        Builtin::Ceil => Head::Ceil,
        Builtin::Mod => Head::Mod,
        Builtin::Gcd => Head::Gcd,
        Builtin::Lcm => Head::Lcm,
        Builtin::Ln => Head::Ln,
        Builtin::Sinh => Head::Sinh,
        Builtin::Cosh => Head::Cosh,
        Builtin::Tanh => Head::Tanh,
        Builtin::Asinh => Head::Asinh,
        Builtin::Acosh => Head::Acosh,
        Builtin::Atanh => Head::Atanh,
    };
    Expr::function(head, tidy, limits)
}
