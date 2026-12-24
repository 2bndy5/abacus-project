//! Limits and angle units.

/// How text is turned into an expression.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    /// The unit of angles in the input.
    pub angle: AngleUnit,
    /// Bounds on size and work.
    pub limits: Limits,
}

/// The unit of angles given to `sin` and returned by `asin`, for example.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AngleUnit {
    /// 360 to a full turn.
    Degrees,
    /// 2 pi to a full turn.
    #[default]
    Radians,
    /// 400 to a full turn.
    Gradians,
}

impl AngleUnit {
    /// How many make half a turn. `None` for radians, where it is pi.
    pub(crate) fn per_half_turn(self) -> Option<u32> {
        match self {
            Self::Degrees => Some(180),
            Self::Radians => None,
            Self::Gradians => Some(200),
        }
    }
}

/// Bounds on size and work. Going past one gives [`ErrorKind::TooLarge`](crate::ErrorKind::TooLarge).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Digits in an exact integer.
    pub integer_digits: usize,
    /// Levels of nesting.
    pub depth: usize,
    /// Nodes in one expression.
    pub nodes: usize,
    /// Size of a decimal result's exponent.
    pub decimal_exponent: usize,
    /// Significant digits that may be requested.
    pub decimal_digits: usize,
    /// The largest factor tried when taking an exact root. Past it, the root is left as it is.
    /// Numbers of more than about 600 digits get proportionally fewer tries.
    pub root_factor: u32,
}

impl Limits {
    /// Suits desktops, phones and browsers.
    pub const DEFAULT: Self = Self {
        integer_digits: 10_000,
        depth: 128,
        nodes: 20_000,
        decimal_exponent: 10_000,
        decimal_digits: 1_000,
        root_factor: 1_000_000,
    };

    /// A starting point for microcontrollers such as the Raspberry Pi Pico.
    pub const SMALL: Self = Self {
        integer_digits: 1_000,
        depth: 32,
        nodes: 1_000,
        decimal_exponent: 1_000,
        decimal_digits: 50,
        root_factor: 1_000,
    };
}

impl Default for Limits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_limits_are_the_large_preset() {
        assert_eq!(Limits::default(), Limits::DEFAULT);
        assert_eq!(Limits::SMALL.depth, 32);
    }
}
