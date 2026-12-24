//! The names the input language knows.

/// A named constant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Constant {
    /// The ratio of a circle's circumference to its diameter.
    Pi,
    /// The base of natural logarithms.
    E,
}

impl Constant {
    /// How the constant is written.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pi => "pi",
            Self::E => "e",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "pi" => Some(Self::Pi),
            "e" => Some(Self::E),
            _ => None,
        }
    }
}

macro_rules! builtins {
    ($($variant:ident $name:literal $least:literal..=$most:literal $doc:literal,)*) => {
        /// A function of the input language.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Builtin { $(#[doc = $doc] $variant,)* }

        impl Builtin {
            /// How the function is written.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)* _ => None }
            }

            /// The fewest and most arguments accepted.
            pub(crate) fn arguments(self) -> (usize, usize) {
                match self { $(Self::$variant => ($least, $most),)* }
            }
        }
    };
}

builtins! {
    Sqrt "sqrt" 1..=1 "Square root.",
    Cbrt "cbrt" 1..=1 "Cube root.",
    Root "root" 2..=2 "`root(x, n)` is the nth root of x.",
    Abs "abs" 1..=1 "Absolute value.",
    Sign "sign" 1..=1 "-1, 0 or 1.",
    Floor "floor" 1..=1 "Rounds down.",
    Ceil "ceil" 1..=1 "Rounds up.",
    Mod "mod" 2..=2 "Remainder, with the sign of the second argument.",
    Gcd "gcd" 2..=2 "Greatest common divisor.",
    Lcm "lcm" 2..=2 "Least common multiple.",
    Exp "exp" 1..=1 "Power of e.",
    Ln "ln" 1..=1 "Natural logarithm.",
    Log "log" 1..=2 "`log(x)` is base 10; `log(x, b)` is base b.",
    Sin "sin" 1..=1 "Sine.",
    Cos "cos" 1..=1 "Cosine.",
    Tan "tan" 1..=1 "Tangent.",
    Sec "sec" 1..=1 "Secant.",
    Csc "csc" 1..=1 "Cosecant.",
    Cot "cot" 1..=1 "Cotangent.",
    Asin "asin" 1..=1 "Inverse sine.",
    Acos "acos" 1..=1 "Inverse cosine.",
    Atan "atan" 1..=1 "Inverse tangent.",
    Sinh "sinh" 1..=1 "Hyperbolic sine.",
    Cosh "cosh" 1..=1 "Hyperbolic cosine.",
    Tanh "tanh" 1..=1 "Hyperbolic tangent.",
    Asinh "asinh" 1..=1 "Inverse hyperbolic sine.",
    Acosh "acosh" 1..=1 "Inverse hyperbolic cosine.",
    Atanh "atanh" 1..=1 "Inverse hyperbolic tangent.",
}
