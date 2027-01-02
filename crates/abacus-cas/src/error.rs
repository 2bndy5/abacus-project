//! The error type shared by every operation.

use crate::Radix;
use alloc::string::String;
use core::{fmt, ops::Range};

/// Why an operation failed, and where in the input when that is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: ErrorKind,
    span: Option<Range<usize>>,
}

impl Error {
    pub(crate) fn new(kind: ErrorKind) -> Self {
        Self { kind, span: None }
    }

    /// Records where the error happened, unless a more precise place is already known.
    pub(crate) fn with_span(mut self, span: Range<usize>) -> Self {
        self.span.get_or_insert(span);
        self
    }

    /// Forgets the place, which is in another text.
    pub(crate) fn without_span(self) -> Self {
        Self { span: None, ..self }
    }

    /// What went wrong.
    pub fn kind(&self) -> &ErrorKind {
        &self.kind
    }

    /// The byte range of the input that caused the error, when it is known.
    pub fn span(&self) -> Option<Range<usize>> {
        self.span.clone()
    }
}

impl From<ErrorKind> for Error {
    fn from(kind: ErrorKind) -> Self {
        Self::new(kind)
    }
}

impl From<Undefined> for Error {
    fn from(reason: Undefined) -> Self {
        Self::new(ErrorKind::Undefined(reason))
    }
}

/// The kinds of failure.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// The text is not a valid expression.
    Syntax(&'static str),
    /// A function name was used without its parentheses.
    MissingParentheses(&'static str),
    /// A name before `(` is not a known function.
    UnknownFunction(String),
    /// A function was given the wrong number of arguments.
    WrongArgumentCount {
        /// The function's name.
        function: &'static str,
        /// How many arguments it takes, in words.
        expected: &'static str,
        /// How many it was given.
        found: usize,
    },
    /// A function that is not built in was used without its parentheses.
    MissingArguments(String),
    /// A function that is not built in was given the wrong number of arguments.
    WrongCount {
        /// The function's name.
        function: String,
        /// How many arguments it takes.
        expected: usize,
        /// How many it was given.
        found: usize,
    },
    /// A number in another base has a digit or letter that the base does not have.
    WrongDigit {
        /// The digit or letter.
        digit: char,
        /// The base.
        radix: Radix,
    },
    /// A number in another base has a point.
    NotWhole(Radix),
    /// `hex()` or the like was given something else than digits.
    NeedsDigits(Radix),
    /// The expression has no real value.
    Undefined(Undefined),
    /// A variable has no value.
    MissingValue(String),
    /// The function has no derivative.
    NotDifferentiable(&'static str),
    /// The result, or the work to reach it, exceeds the limits.
    TooLarge,
    /// [`Limits::should_stop`](crate::Limits::should_stop) said yes.
    Stopped,
}

/// Why an expression has no real value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Undefined {
    /// Division by zero.
    DivisionByZero,
    /// Zero to the power of zero.
    ZeroToZero,
    /// An even root of a negative number.
    EvenRootOfNegative,
    /// The logarithm of zero or a negative number.
    LogOfNonPositive,
    /// The argument is outside the named function's domain.
    OutOfDomain(&'static str),
    /// The named function only accepts whole numbers, or non-negative ones for `!`.
    NeedsInteger(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(f)
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(message) => f.write_str(message),
            Self::MissingParentheses(name) => write!(f, "`{name}` needs parentheses: {name}(...)"),
            Self::UnknownFunction(name) => write!(
                f,
                "unknown function `{name}`; to multiply, write {name}*(...)"
            ),
            Self::WrongArgumentCount {
                function,
                expected,
                found,
            } => write!(f, "`{function}` takes {expected} argument(s), not {found}"),
            Self::MissingArguments(name) => write!(f, "`{name}` needs parentheses: {name}(...)"),
            Self::WrongCount {
                function,
                expected,
                found,
            } => write!(f, "`{function}` takes {expected} argument(s), not {found}"),
            Self::WrongDigit { digit, radix } => {
                let article = if *radix == Radix::Octal { "an" } else { "a" };
                write!(f, "`{digit}` is not {article} {} digit", radix.adjective())
            }
            Self::NotWhole(radix) => {
                write!(f, "only whole numbers can be {}", radix.adjective())
            }
            Self::NeedsDigits(radix) => write!(
                f,
                "`{}` takes {} digits, not a calculation",
                radix.name(),
                radix.adjective()
            ),
            Self::Undefined(reason) => reason.fmt(f),
            Self::MissingValue(name) => write!(f, "`{name}` has no value"),
            Self::NotDifferentiable(name) => write!(f, "`{name}` has no derivative"),
            Self::TooLarge => f.write_str("result is too large"),
            Self::Stopped => f.write_str("the calculation was stopped"),
        }
    }
}

impl fmt::Display for Undefined {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DivisionByZero => f.write_str("division by zero"),
            Self::ZeroToZero => f.write_str("0^0 is undefined"),
            Self::EvenRootOfNegative => f.write_str("even root of a negative number"),
            Self::LogOfNonPositive => f.write_str("logarithm of zero or a negative number"),
            Self::OutOfDomain(name) => write!(f, "argument is outside the domain of `{name}`"),
            Self::NeedsInteger("!") => f.write_str("`!` needs a whole number that is not negative"),
            Self::NeedsInteger(name) => write!(f, "`{name}` needs whole numbers"),
        }
    }
}

impl core::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;

    #[test]
    fn messages_are_readable() {
        let undefined = Error::new(ErrorKind::Undefined(Undefined::DivisionByZero));
        assert_eq!(undefined.to_string(), "division by zero");
        assert_eq!(
            Error::new(ErrorKind::TooLarge).to_string(),
            "result is too large"
        );
    }

    #[test]
    fn digits_of_a_base_have_the_right_article() {
        let message = |radix| ErrorKind::WrongDigit { digit: '9', radix }.to_string();
        assert_eq!(message(Radix::Octal), "`9` is not an octal digit");
        assert_eq!(message(Radix::Hex), "`9` is not a hex digit");
    }

    #[test]
    fn the_first_span_wins() {
        let error = Error::new(ErrorKind::TooLarge)
            .with_span(2..5)
            .with_span(0..9);
        assert_eq!(error.span(), Some(2..5));
    }
}
