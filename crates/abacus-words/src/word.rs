//! Words, and how they are written.

use alloc::{format, string::String, string::ToString, vec::Vec};
use core::fmt;

/// How numbers are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Base {
    /// Base 16.
    Hex,
    /// Base 10.
    #[default]
    Decimal,
    /// Base 8.
    Octal,
    /// Base 2.
    Binary,
}

impl Base {
    /// All bases, largest first.
    pub const ALL: [Self; 4] = [Self::Hex, Self::Decimal, Self::Octal, Self::Binary];

    /// How many digits there are.
    pub fn radix(self) -> u32 {
        match self {
            Self::Hex => 16,
            Self::Decimal => 10,
            Self::Octal => 8,
            Self::Binary => 2,
        }
    }

    /// What stands before a number to name its base.
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Hex => "0x",
            Self::Decimal => "",
            Self::Octal => "0o",
            Self::Binary => "0b",
        }
    }
}

/// How many bits a word has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    /// 8 bits.
    Bits8,
    /// 16 bits.
    Bits16,
    /// 32 bits.
    Bits32,
    /// 64 bits.
    #[default]
    Bits64,
}

impl Size {
    /// All sizes, smallest first.
    pub const ALL: [Self; 4] = [Self::Bits8, Self::Bits16, Self::Bits32, Self::Bits64];

    /// The number of bits.
    pub fn bits(self) -> u32 {
        match self {
            Self::Bits8 => 8,
            Self::Bits16 => 16,
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        }
    }

    fn mask(self) -> u64 {
        u64::MAX >> (64 - self.bits())
    }
}

/// The size of a word, and whether it can be negative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    /// How many bits it has.
    pub size: Size,
    /// Whether the highest bit makes it negative.
    pub signed: bool,
}

impl Default for Kind {
    fn default() -> Self {
        Self {
            size: Size::Bits64,
            signed: true,
        }
    }
}

/// A whole number that is not cut to a word. Large enough for any single step with two words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Exact {
    is_negative: bool,
    magnitude: u128,
}

impl Exact {
    /// A number from its sign and size. Zero has no sign.
    pub fn new(is_negative: bool, magnitude: u128) -> Self {
        Self {
            is_negative: is_negative && magnitude != 0,
            magnitude,
        }
    }

    /// Whether it is less than zero.
    pub fn is_negative(self) -> bool {
        self.is_negative
    }

    /// The sum of two numbers, unless it is past 128 bits.
    pub fn checked_add(self, other: Self) -> Option<Self> {
        let (more, less) = if self.magnitude < other.magnitude {
            (other, self)
        } else {
            (self, other)
        };
        let magnitude = if more.is_negative == less.is_negative {
            more.magnitude.checked_add(less.magnitude)?
        } else {
            more.magnitude - less.magnitude
        };
        Some(Self::new(more.is_negative, magnitude))
    }

    /// Writes it, with a minus sign if it is negative.
    pub fn to_text(self, base: Base) -> String {
        let sign = if self.is_negative { "-" } else { "" };
        format!("{sign}{}", digits(self.magnitude, base))
    }

    /// The number without its sign.
    pub fn magnitude(self) -> u128 {
        self.magnitude
    }
}

impl From<i128> for Exact {
    fn from(value: i128) -> Self {
        Self::new(value < 0, value.unsigned_abs())
    }
}

impl fmt::Display for Exact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.is_negative { "-" } else { "" };
        write!(f, "{sign}{}", self.magnitude)
    }
}

/// A word of a certain kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    /// Those past the size are 0.
    bits: u64,
    kind: Kind,
}

impl Word {
    /// The lowest bits of a number, and whether that changed it.
    pub fn cut(exact: Exact, kind: Kind) -> (Self, bool) {
        // The lowest 64 bits.
        let bits = exact.magnitude as u64;
        let bits = if exact.is_negative {
            bits.wrapping_neg()
        } else {
            bits
        };
        let word = Self::from_bits(bits, kind);
        (word, word.exact() != exact)
    }

    /// A word from its bits. Those past the size are left out.
    pub fn from_bits(bits: u64, kind: Kind) -> Self {
        Self {
            bits: bits & kind.size.mask(),
            kind,
        }
    }

    /// The bits. Those past the size are 0.
    pub fn bits(self) -> u64 {
        self.bits
    }

    /// The kind of word.
    pub fn kind(self) -> Kind {
        self.kind
    }

    /// Whether it is less than zero.
    pub fn is_negative(self) -> bool {
        self.kind.signed && self.bits >> (self.kind.size.bits() - 1) == 1
    }

    /// The number it stands for.
    pub fn exact(self) -> Exact {
        if self.is_negative() {
            let magnitude = self.bits.wrapping_neg() & self.kind.size.mask();
            Exact::new(true, magnitude.into())
        } else {
            Exact::new(false, self.bits.into())
        }
    }

    /// Changes one bit, counted from the lowest. Past the size, nothing changes.
    pub fn flip(self, bit: u32) -> Self {
        let changed = 1_u64.checked_shl(bit).unwrap_or(0);
        Self::from_bits(self.bits ^ changed, self.kind)
    }

    /// Writes it. Decimal shows the number, the other bases the bits.
    pub fn to_text(self, base: Base) -> String {
        if base == Base::Decimal {
            self.exact().to_string()
        } else {
            digits(self.bits.into(), base)
        }
    }

    /// Writes it with the prefix of its base, as in program code.
    pub fn to_code(self, base: Base) -> String {
        format!("{}{}", base.prefix(), self.to_text(base))
    }
}

/// Writes a number in a base, without a prefix.
pub(crate) fn digits(mut value: u128, base: Base) -> String {
    let radix = base.radix();
    let mut digits = Vec::new();
    loop {
        let digit = (value % u128::from(radix)) as u32;
        digits.push(char::from_digit(digit, radix).unwrap_or('0'));
        value /= u128::from(radix);
        if value == 0 {
            break;
        }
    }
    let digits = digits.iter().rev();
    digits.map(|digit| digit.to_ascii_uppercase()).collect()
}
