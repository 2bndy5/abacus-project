//! One constant per icon, to show with the Abacus icon font.
//!
//! Built by `cargo run -p icon-builder`. Do not edit.

/// The `add` icon.
pub const ADD: &str = "\u{e000}";

/// The `subtract` icon.
pub const SUBTRACT: &str = "\u{e001}";

/// The `multiply` icon.
pub const MULTIPLY: &str = "\u{e002}";

/// The `divide` icon.
pub const DIVIDE: &str = "\u{e003}";

/// The `equals` icon.
pub const EQUALS: &str = "\u{e004}";

/// The `percent` icon.
pub const PERCENT: &str = "\u{e005}";

/// The `negate` icon.
pub const NEGATE: &str = "\u{e006}";

/// The `backspace` icon.
pub const BACKSPACE: &str = "\u{e007}";

/// The `reciprocal` icon.
pub const RECIPROCAL: &str = "\u{e008}";

/// The `square` icon.
pub const SQUARE: &str = "\u{e009}";

/// The `cube` icon.
pub const CUBE: &str = "\u{e00a}";

/// The `power` icon.
pub const POWER: &str = "\u{e00b}";

/// The `square-root` icon.
pub const SQUARE_ROOT: &str = "\u{e00c}";

/// The `cube-root` icon.
pub const CUBE_ROOT: &str = "\u{e00d}";

/// The `nth-root` icon.
pub const NTH_ROOT: &str = "\u{e00e}";

/// The `ten-power` icon.
pub const TEN_POWER: &str = "\u{e00f}";

/// The `two-power` icon.
pub const TWO_POWER: &str = "\u{e010}";

/// The `e-power` icon.
pub const E_POWER: &str = "\u{e011}";

/// The `log-base` icon.
pub const LOG_BASE: &str = "\u{e012}";

/// The `factorial` icon.
pub const FACTORIAL: &str = "\u{e013}";

/// The `absolute` icon.
pub const ABSOLUTE: &str = "\u{e014}";

/// The `floor` icon.
pub const FLOOR: &str = "\u{e015}";

/// The `ceiling` icon.
pub const CEILING: &str = "\u{e016}";

/// The `pi` icon.
pub const PI: &str = "\u{e017}";

/// The `e` icon.
pub const E: &str = "\u{e018}";

/// The `second` icon.
pub const SECOND: &str = "\u{e019}";

/// The `trigonometry` icon.
pub const TRIGONOMETRY: &str = "\u{e01a}";

/// The `function` icon.
pub const FUNCTION: &str = "\u{e01b}";

/// The `menu` icon.
pub const MENU: &str = "\u{e01c}";

/// The `history` icon.
pub const HISTORY: &str = "\u{e01d}";

/// The `keep-on-top` icon.
pub const KEEP_ON_TOP: &str = "\u{e01e}";

/// The `back-to-full-view` icon.
pub const BACK_TO_FULL_VIEW: &str = "\u{e01f}";

/// The `settings` icon.
pub const SETTINGS: &str = "\u{e020}";

/// The `back` icon.
pub const BACK: &str = "\u{e021}";

/// The `delete` icon.
pub const DELETE: &str = "\u{e022}";

/// The `chevron-down` icon.
pub const CHEVRON_DOWN: &str = "\u{e023}";

/// The `keypad` icon.
pub const KEYPAD: &str = "\u{e024}";

/// The `bits` icon.
pub const BITS: &str = "\u{e025}";

/// The `swap` icon.
pub const SWAP: &str = "\u{e026}";

/// The `more` icon.
pub const MORE: &str = "\u{e027}";

/// The `show-everything` icon.
pub const SHOW_EVERYTHING: &str = "\u{e028}";

/// The `chevron-up` icon.
pub const CHEVRON_UP: &str = "\u{e029}";

/// The `chevron-left` icon.
pub const CHEVRON_LEFT: &str = "\u{e02a}";

/// The `chevron-right` icon.
pub const CHEVRON_RIGHT: &str = "\u{e02b}";

/// The `calendar` icon.
pub const CALENDAR: &str = "\u{e02c}";

/// The `renew` icon.
pub const RENEW: &str = "\u{e02d}";

/// The `about` icon.
pub const ABOUT: &str = "\u{e02e}";

/// The `hand` icon.
pub const HAND: &str = "\u{e02f}";

/// The `full-screen` icon.
pub const FULL_SCREEN: &str = "\u{e030}";

/// Every icon: its name, and the text that shows it.
#[rustfmt::skip]
pub const ALL: &[(&str, &str)] = &[
    ("add", ADD),
    ("subtract", SUBTRACT),
    ("multiply", MULTIPLY),
    ("divide", DIVIDE),
    ("equals", EQUALS),
    ("percent", PERCENT),
    ("negate", NEGATE),
    ("backspace", BACKSPACE),
    ("reciprocal", RECIPROCAL),
    ("square", SQUARE),
    ("cube", CUBE),
    ("power", POWER),
    ("square-root", SQUARE_ROOT),
    ("cube-root", CUBE_ROOT),
    ("nth-root", NTH_ROOT),
    ("ten-power", TEN_POWER),
    ("two-power", TWO_POWER),
    ("e-power", E_POWER),
    ("log-base", LOG_BASE),
    ("factorial", FACTORIAL),
    ("absolute", ABSOLUTE),
    ("floor", FLOOR),
    ("ceiling", CEILING),
    ("pi", PI),
    ("e", E),
    ("second", SECOND),
    ("trigonometry", TRIGONOMETRY),
    ("function", FUNCTION),
    ("menu", MENU),
    ("history", HISTORY),
    ("keep-on-top", KEEP_ON_TOP),
    ("back-to-full-view", BACK_TO_FULL_VIEW),
    ("settings", SETTINGS),
    ("back", BACK),
    ("delete", DELETE),
    ("chevron-down", CHEVRON_DOWN),
    ("keypad", KEYPAD),
    ("bits", BITS),
    ("swap", SWAP),
    ("more", MORE),
    ("show-everything", SHOW_EVERYTHING),
    ("chevron-up", CHEVRON_UP),
    ("chevron-left", CHEVRON_LEFT),
    ("chevron-right", CHEVRON_RIGHT),
    ("calendar", CALENDAR),
    ("renew", RENEW),
    ("about", ABOUT),
    ("hand", HAND),
    ("full-screen", FULL_SCREEN),
];
