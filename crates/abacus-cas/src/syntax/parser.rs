//! A parser that keeps unfinished operations in a list instead of recursing, so that nested input
//! costs little stack. From loosest to tightest: sums, products, signs, powers, then `!` and `%`.

use super::{
    builtin::{Builtin, Constant},
    lexer::{self, Token},
    radix::{self, Radix},
    typed::{ProductOp, Sign, Typed, TypedView},
};
use crate::{Error, ErrorKind, Limits, Rational};
use alloc::{boxed::Box, string::String, vec, vec::Vec};
use core::ops::Range;

/// Reads an expression.
///
/// # Errors
///
/// When the text is not a valid expression or is larger than `limits` allow. The error carries
/// the byte range of the problem.
pub fn parse(text: &str, limits: &Limits) -> Result<Typed, Error> {
    parse_with(text, limits, &[])
}

/// Like [`parse`], for input that can use more functions: each with its name and its number of
/// arguments. A name that the library has itself keeps its meaning.
///
/// # Errors
///
/// As for [`parse`].
pub fn parse_with(
    text: &str,
    limits: &Limits,
    functions: &[(&str, usize)],
) -> Result<Typed, Error> {
    let (token, span) = lexer::next(text, 0)?;
    let mut parser = Parser {
        text,
        limits,
        functions,
        token,
        span,
        previous: Token::End,
        end: 0,
        open: Vec::new(),
        level: 0,
        nodes: 0,
    };
    loop {
        if let Some(value) = parser.operand()?
            && let Some(typed) = parser.continue_after(value)?
        {
            return Ok(typed);
        }
    }
}

/// An operation waiting for its next part.
enum Open {
    Sum(Vec<(Sign, Typed)>, Sign),
    Product(Vec<(ProductOp, Typed)>, ProductOp),
    Negate(usize),
    Power(Box<Typed>),
    Root(usize),
    Group(usize),
    Call(usize, Callee, Vec<Typed>),
}

/// What is called.
enum Callee {
    Builtin(Builtin),
    /// One that is not built in, and how many arguments it takes.
    Other(String, usize),
}

struct Parser<'a> {
    text: &'a str,
    limits: &'a Limits,
    functions: &'a [(&'a str, usize)],
    token: Token,
    span: Range<usize>,
    /// The last token consumed and where it ended.
    previous: Token,
    end: usize,
    /// Unfinished operations, outermost first.
    open: Vec<Open>,
    /// How many of them add nesting.
    level: usize,
    nodes: usize,
}

impl Parser<'_> {
    fn syntax(&self, message: &'static str) -> Error {
        Error::new(ErrorKind::Syntax(message)).with_span(self.span.clone())
    }

    fn advance(&mut self) -> Result<(), Error> {
        self.previous = self.token;
        self.end = self.span.end;
        (self.token, self.span) = lexer::next(self.text, self.span.end)?;
        Ok(())
    }

    fn too_large(&self) -> Error {
        Error::new(ErrorKind::TooLarge).with_span(self.span.clone())
    }

    /// Starts an operation that nests what follows.
    fn nest(&mut self, operation: Open) -> Result<(), Error> {
        self.level += 1;
        if self.level > self.limits.depth {
            return Err(self.too_large());
        }
        self.open.push(operation);
        Ok(())
    }

    fn unnest(&mut self) {
        self.level -= 1;
        self.open.pop();
    }

    /// Builds a node that started at `start` and ends with the last token consumed.
    fn node(&mut self, start: usize, view: TypedView) -> Result<Typed, Error> {
        fn deepest<'a>(parts: impl Iterator<Item = &'a Typed>) -> (usize, bool) {
            parts.fold((0, false), |(depth, decimal), part| {
                (depth.max(part.depth), decimal || part.decimal)
            })
        }
        let (depth, decimal) = match &view {
            TypedView::Number(_) | TypedView::Constant(_) | TypedView::Variable(_) => (0, false),
            TypedView::Group(a) | TypedView::Negate(a) | TypedView::Factorial(a) => {
                (a.depth + 1, a.decimal)
            }
            TypedView::Percent(a) => (a.depth + 1, true),
            TypedView::Power(a, b) => (a.depth.max(b.depth) + 1, a.decimal || b.decimal),
            TypedView::Call(_, args) | TypedView::Apply(_, args) => {
                let (depth, decimal) = deepest(args.iter());
                (depth + 1, decimal)
            }
            TypedView::Sum(terms) => deepest(terms.iter().map(|(_, t)| t)),
            TypedView::Product(factors) => deepest(factors.iter().map(|(_, f)| f)),
        };
        self.nodes += 1;
        if depth > self.limits.depth || self.nodes > self.limits.nodes {
            return Err(self.too_large());
        }
        Ok(Typed {
            view,
            span: start..self.end,
            depth,
            decimal,
        })
    }

    /// Reads the start of a value. Returns `None` after opening something that needs a value inside.
    fn operand(&mut self) -> Result<Option<Typed>, Error> {
        let span = self.span.clone();
        let start = span.start;
        let view = match self.token {
            Token::Minus if !matches!(self.open.last(), Some(Open::Root(_))) => {
                self.nest(Open::Negate(start))?;
                self.advance()?;
                return Ok(None);
            }
            Token::Root => {
                self.nest(Open::Root(start))?;
                self.advance()?;
                return Ok(None);
            }
            Token::Open => {
                self.nest(Open::Group(start))?;
                self.advance()?;
                return Ok(None);
            }
            Token::Name => return self.name(),
            Token::Number | Token::Digits => {
                if let Some(value) = radix::read(self.text, &span, self.limits) {
                    self.advance()?;
                    return self.node(start, TypedView::Number(value?)).map(Some);
                }
                let text = &self.text[span.clone()];
                let value = Rational::from_decimal_text(text, self.limits)
                    .map_err(|error| error.with_span(span))?;
                self.advance()?;
                let mut typed = self.node(start, TypedView::Number(value))?;
                typed.decimal = text.contains(['.', 'e', 'E']);
                return Ok(Some(typed));
            }
            Token::Pi => TypedView::Constant(Constant::Pi),
            Token::End => return Err(self.syntax("expected a value, but the input ended")),
            _ => return Err(self.syntax("expected a value here")),
        };
        self.advance()?;
        self.node(start, view).map(Some)
    }

    fn name(&mut self) -> Result<Option<Typed>, Error> {
        let span = self.span.clone();
        let start = span.start;
        let name = &self.text[span.clone()];
        self.advance()?;
        let calls = self.token == Token::Open;
        if let Some(constant) = Constant::from_name(name) {
            return self.node(start, TypedView::Constant(constant)).map(Some);
        }
        if let Some(radix) = Radix::from_name(name) {
            let kind = ErrorKind::MissingParentheses(radix.name());
            return Err(Error::new(kind).with_span(span));
        }
        let other = self.functions.iter().find(|(known, _)| *known == name);
        let callee = match (Builtin::from_name(name), other) {
            (Some(function), _) => Some(Callee::Builtin(function)),
            (None, Some((_, count))) => Some(Callee::Other(name.into(), *count)),
            (None, None) => None,
        };
        if let Some(callee) = callee {
            if !calls {
                let kind = match callee {
                    Callee::Builtin(function) => ErrorKind::MissingParentheses(function.name()),
                    Callee::Other(name, _) => ErrorKind::MissingArguments(name),
                };
                return Err(Error::new(kind).with_span(span));
            }
            self.nest(Open::Call(start, callee, Vec::new()))?;
            self.advance()?;
            if self.token != Token::Close {
                return Ok(None);
            }
            return match self.open.pop() {
                Some(Open::Call(start, callee, args)) => {
                    self.level -= 1;
                    self.call(start, callee, args).map(Some)
                }
                _ => Ok(None),
            };
        }
        if calls && self.span.start == span.end {
            return Err(Error::new(ErrorKind::UnknownFunction(name.into())).with_span(span));
        }
        self.node(start, TypedView::Variable(name.into())).map(Some)
    }

    /// Consumes the `)` after a function's last argument.
    fn call(&mut self, start: usize, callee: Callee, args: Vec<Typed>) -> Result<Typed, Error> {
        self.advance()?;
        let function = match callee {
            Callee::Builtin(function) => function,
            Callee::Other(name, expected) if args.len() == expected => {
                return self.node(start, TypedView::Apply(name, args));
            }
            Callee::Other(function, expected) => {
                let kind = ErrorKind::WrongCount {
                    function,
                    expected,
                    found: args.len(),
                };
                return Err(Error::new(kind).with_span(start..self.end));
            }
        };
        let (least, most) = function.arguments();
        if (least..=most).contains(&args.len()) {
            return self.node(start, TypedView::Call(function, args));
        }
        let kind = ErrorKind::WrongArgumentCount {
            function: function.name(),
            expected: match (least, most) {
                (1, 1) => "1",
                (1, 2) => "1 or 2",
                _ => "2",
            },
            found: args.len(),
        };
        Err(Error::new(kind).with_span(start..self.end))
    }

    /// Uses a value to finish every operation that ends here. Returns the whole expression at the
    /// end of the input, or `None` when another value must follow.
    fn continue_after(&mut self, mut value: Typed) -> Result<Option<Typed>, Error> {
        loop {
            while let Some(Open::Root(start)) = self.open.last() {
                let start = *start;
                self.unnest();
                value = self.node(start, TypedView::Call(Builtin::Sqrt, vec![value]))?;
            }
            while matches!(self.token, Token::Bang | Token::Percent) {
                let view = match self.token {
                    Token::Bang => TypedView::Factorial,
                    _ => TypedView::Percent,
                };
                self.advance()?;
                value = self.node(value.span.start, view(Box::new(value)))?;
            }
            if self.token == Token::Caret {
                self.nest(Open::Power(Box::new(value)))?;
                self.advance()?;
                return Ok(None);
            }
            loop {
                match self.open.pop() {
                    Some(Open::Negate(start)) => {
                        self.level -= 1;
                        value = self.node(start, TypedView::Negate(Box::new(value)))?;
                    }
                    Some(Open::Power(base)) => {
                        self.level -= 1;
                        let start = base.span.start;
                        value = self.node(start, TypedView::Power(base, Box::new(value)))?;
                    }
                    Some(other) => {
                        self.open.push(other);
                        break;
                    }
                    None => break,
                }
            }

            let next = match self.token {
                Token::Times => Some((ProductOp::Times, true)),
                Token::Divide => Some((ProductOp::Divide, true)),
                Token::Name | Token::Digits | Token::Pi | Token::Root | Token::Open => {
                    Some((ProductOp::Times, false))
                }
                Token::Number if self.previous != Token::Number => Some((ProductOp::Times, false)),
                _ => None,
            };
            let mut factors = Vec::new();
            let mut operator = ProductOp::Times;
            match self.open.pop() {
                Some(Open::Product(found, op)) => (factors, operator) = (found, op),
                Some(other) => self.open.push(other),
                None => {}
            }
            if let Some((op, written)) = next {
                factors.push((operator, value));
                self.open.push(Open::Product(factors, op));
                if written {
                    self.advance()?;
                }
                return Ok(None);
            }
            if !factors.is_empty() {
                factors.push((operator, value));
                value = self.node(factors[0].1.span.start, TypedView::Product(factors))?;
            }

            let next = match self.token {
                Token::Plus => Some(Sign::Plus),
                Token::Minus => Some(Sign::Minus),
                _ => None,
            };
            let mut terms = Vec::new();
            let mut operator = Sign::Plus;
            match self.open.pop() {
                Some(Open::Sum(found, sign)) => (terms, operator) = (found, sign),
                Some(other) => self.open.push(other),
                None => {}
            }
            if let Some(sign) = next {
                terms.push((operator, value));
                self.open.push(Open::Sum(terms, sign));
                self.advance()?;
                return Ok(None);
            }
            if !terms.is_empty() {
                terms.push((operator, value));
                value = self.node(terms[0].1.span.start, TypedView::Sum(terms))?;
            }

            match (self.open.pop(), self.token) {
                (None, Token::End) => return Ok(Some(value)),
                (Some(Open::Group(start)), Token::Close) => {
                    self.level -= 1;
                    self.advance()?;
                    value = self.node(start, TypedView::Group(Box::new(value)))?;
                }
                (Some(Open::Call(start, callee, mut args)), Token::Close) => {
                    self.level -= 1;
                    args.push(value);
                    value = self.call(start, callee, args)?;
                }
                (Some(Open::Call(start, callee, mut args)), Token::Comma) => {
                    args.push(value);
                    self.open.push(Open::Call(start, callee, args));
                    self.advance()?;
                    return Ok(None);
                }
                (_, Token::Number) => {
                    return Err(self.syntax("two numbers in a row need an operator"));
                }
                (None, Token::Close) => return Err(self.syntax("there is no matching `(`")),
                (None, _) => return Err(self.syntax("unexpected symbol")),
                (Some(_), _) => return Err(self.syntax("expected `)`")),
            }
        }
    }
}
