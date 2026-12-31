//! The names the input language knows, with their help.

macro_rules! constants {
    ($($variant:ident $name:literal $help:literal,)*) => {
        /// A named constant.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Constant { $(#[doc = concat!($help, ".")] $variant,)* }

        impl Constant {
            /// All constants.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// How the constant is written.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// What it is, in one short line.
            #[cfg(feature = "help")]
            pub fn help(self) -> &'static str {
                match self { $(Self::$variant => $help,)* }
            }

            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$variant),)* _ => None }
            }
        }
    };
}

constants! {
    Pi "pi" "Circumference of a circle with diameter 1",
    E "e" "Base of the natural logarithm",
}

macro_rules! builtins {
    ($($variant:ident $name:literal $least:literal..=$most:literal $forms:tt $help:literal,)*) => {
        /// A function of the input language.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Builtin { $(#[doc = concat!($help, ".")] $variant,)* }

        impl Builtin {
            /// All functions, related ones next to each other.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// How the function is written.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// The ways to write it with its arguments.
            ///
            /// ```
            /// use abacus_cas::Builtin;
            ///
            /// let log = Builtin::Log;
            /// assert_eq!(log.forms(), ["log(x)", "log(x, b)"]);
            /// assert_eq!(log.help(), "Logarithm, base 10 or base b");
            /// ```
            #[cfg(feature = "help")]
            pub fn forms(self) -> &'static [&'static str] {
                match self { $(Self::$variant => &$forms,)* }
            }

            /// What it does, in one short line.
            #[cfg(feature = "help")]
            pub fn help(self) -> &'static str {
                match self { $(Self::$variant => $help,)* }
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
    Sqrt "sqrt" 1..=1 ["sqrt(x)"] "Square root",
    Cbrt "cbrt" 1..=1 ["cbrt(x)"] "Cube root",
    Root "root" 2..=2 ["root(x, n)"] "The nth root of x",
    Abs "abs" 1..=1 ["abs(x)"] "Absolute value, without the sign",
    Sign "sign" 1..=1 ["sign(x)"] "-1, 0 or 1, for the sign of x",
    Floor "floor" 1..=1 ["floor(x)"] "Rounds down",
    Ceil "ceil" 1..=1 ["ceil(x)"] "Rounds up",
    Mod "mod" 2..=2 ["mod(a, b)"] "Remainder of a/b, with the sign of b",
    Gcd "gcd" 2..=2 ["gcd(a, b)"] "Greatest common divisor",
    Lcm "lcm" 2..=2 ["lcm(a, b)"] "Least common multiple",
    Exp "exp" 1..=1 ["exp(x)"] "e to the power of x",
    Ln "ln" 1..=1 ["ln(x)"] "Natural logarithm, base e",
    Log "log" 1..=2 ["log(x)", "log(x, b)"] "Logarithm, base 10 or base b",
    Sin "sin" 1..=1 ["sin(x)"] "Sine of an angle",
    Cos "cos" 1..=1 ["cos(x)"] "Cosine of an angle",
    Tan "tan" 1..=1 ["tan(x)"] "Tangent of an angle",
    Sec "sec" 1..=1 ["sec(x)"] "Secant, 1/cos(x)",
    Csc "csc" 1..=1 ["csc(x)"] "Cosecant, 1/sin(x)",
    Cot "cot" 1..=1 ["cot(x)"] "Cotangent, 1/tan(x)",
    Asin "asin" 1..=1 ["asin(x)"] "Angle with the sine x",
    Acos "acos" 1..=1 ["acos(x)"] "Angle with the cosine x",
    Atan "atan" 1..=1 ["atan(x)"] "Angle with the tangent x",
    Sinh "sinh" 1..=1 ["sinh(x)"] "Hyperbolic sine",
    Cosh "cosh" 1..=1 ["cosh(x)"] "Hyperbolic cosine",
    Tanh "tanh" 1..=1 ["tanh(x)"] "Hyperbolic tangent",
    Asinh "asinh" 1..=1 ["asinh(x)"] "Inverse hyperbolic sine",
    Acosh "acosh" 1..=1 ["acosh(x)"] "Inverse hyperbolic cosine",
    Atanh "atanh" 1..=1 ["atanh(x)"] "Inverse hyperbolic tangent",
}
