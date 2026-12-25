//! The Abacus icon font and the names of its icons.
#![no_std]

pub mod icons;

/// The font file, in TrueType format.
pub const FONT: &[u8] = include_bytes!("../abacus-icons.ttf");

/// The signs `−`, `√`, `π`, `θ`, `→`, `′`, `″`, `⇧`, `◆`, `⇆`, `▸`, `∞`, `∫`, `∠`, `≈`, `␣`, `⁻` and `ˣ`, to use after a text font that lacks them. Drawn to go with Selawik.
pub const SIGNS_REGULAR: &[u8] = include_bytes!("../abacus-signs-regular.ttf");

/// The same signs for semibold text.
pub const SIGNS_SEMIBOLD: &[u8] = include_bytes!("../abacus-signs-semibold.ttf");
