//! The keys of each model, and what each of them shows and does.

use abacus_icons::icons;
use ti_emu_m68k::{CalculatorModel, KeyMask, Modifier};

/// What stands on a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// A text or sign.
    Text(&'static str),
    /// One of our icons.
    Icon(&'static str),
    /// A letter, as large or small as it will be typed.
    Letter(char),
}

/// Which modifier a label belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 2nd.
    Second,
    /// The diamond.
    Diamond,
    /// Alpha or shift.
    Letter,
}

/// What a key can do, and its name for screen readers.
#[derive(Clone, Copy, Debug)]
struct Label {
    face: Face,
    name: &'static str,
    /// Whether it types nothing by itself, but puts an accent on the next letter.
    is_dead: bool,
}

/// A key of the calculator.
#[derive(Clone, Copy, Debug)]
pub struct TiKey {
    /// The key for the emulator.
    pub mask: KeyMask,
    own: Label,
    second: Option<Label>,
    diamond: Option<Label>,
    letter: Option<char>,
}

/// What a key shows. A label without a role is the key's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// What the key does now.
    pub large: (Face, Option<Role>),
    /// The small label at the left.
    pub left: Option<(Face, Option<Role>)>,
    /// The small label at the right.
    pub right: Option<(Face, Option<Role>)>,
    /// What the key does now, for screen readers.
    pub name: String,
}

const fn label(text: &'static str, name: &'static str) -> Label {
    Label {
        face: Face::Text(text),
        name,
        is_dead: false,
    }
}

const fn icon(icon: &'static str, name: &'static str) -> Label {
    Label {
        face: Face::Icon(icon),
        name,
        is_dead: false,
    }
}

/// An accent for the next letter, shown on the letter that TI prints it with.
const fn accent(text: &'static str, name: &'static str) -> Label {
    Label {
        is_dead: true,
        ..label(text, name)
    }
}

/// A word that is its own name.
const fn word(word: &'static str) -> Label {
    label(word, word)
}

const fn key(mask: KeyMask, own: Label) -> TiKey {
    TiKey {
        mask,
        own,
        second: None,
        diamond: None,
        letter: None,
    }
}

impl TiKey {
    const fn second(self, label: Label) -> Self {
        Self {
            second: Some(label),
            ..self
        }
    }

    const fn diamond(self, label: Label) -> Self {
        Self {
            diamond: Some(label),
            ..self
        }
    }

    const fn letter(self, letter: char) -> Self {
        Self {
            letter: Some(letter),
            ..self
        }
    }

    /// The name of what it does without a modifier.
    pub const fn name(&self) -> &'static str {
        self.own.name
    }

    /// What it shows while a modifier is active, or without one.
    pub fn shown(&self, active: Option<Modifier>) -> Shown {
        let own = (self.own.face, None);
        let second = self.second.map(|label| (label.face, Some(Role::Second)));
        let diamond = self.diamond.map(|label| (label.face, Some(Role::Diamond)));
        let letter = self
            .letter
            .map(|letter| (written(letter), Some(Role::Letter)));
        let rest = Shown {
            large: own,
            left: second,
            right: diamond.or(letter),
            name: self.own.name.into(),
        };
        match active {
            Some(Modifier::Second) => self.second.map(|label| Shown {
                large: (label.face, Some(Role::Second)),
                left: Some(own),
                name: label.name.into(),
                ..rest.clone()
            }),
            Some(Modifier::Diamond) => self.diamond.map(|label| Shown {
                large: (label.face, Some(Role::Diamond)),
                right: Some(own),
                name: label.name.into(),
                ..rest.clone()
            }),
            Some(modifier) => self.letter.map(|letter| {
                let is_small = matches!(modifier, Modifier::Alpha | Modifier::AlphaLock);
                let letter = if is_small {
                    letter.to_ascii_lowercase()
                } else {
                    letter
                };
                Shown {
                    large: (written(letter), Some(Role::Letter)),
                    right: Some(own),
                    name: if letter == ' ' {
                        "Space".into()
                    } else {
                        letter.into()
                    },
                    ..rest.clone()
                }
            }),
            None => None,
        }
        .unwrap_or(rest)
    }
}

/// A letter as it is shown. A space could not be seen.
fn written(letter: char) -> Face {
    if letter == ' ' {
        Face::Text("␣")
    } else {
        Face::Letter(letter)
    }
}

/// F1 to F5.
pub const FUNCTIONS: [TiKey; 5] = [
    key(KeyMask::F1, word("F1"))
        .second(word("F6"))
        .diamond(label("Y=", "Y= editor")),
    key(KeyMask::F2, word("F2"))
        .second(word("F7"))
        .diamond(word("WINDOW")),
    key(KeyMask::F3, word("F3"))
        .second(word("F8"))
        .diamond(word("GRAPH")),
    key(KeyMask::F4, word("F4")).diamond(word("TblSet")),
    key(KeyMask::F5, word("F5")).diamond(word("TABLE")),
];

/// The keys left of the arrows.
pub const MODIFIERS: [[TiKey; 3]; 2] = [
    [
        key(KeyMask::SECOND, word("2nd")).diamond(word("CUT")),
        key(KeyMask::SHIFT, label("⇧", "Shift")).diamond(word("COPY")),
        key(KeyMask::ESC, word("ESC"))
            .second(word("QUIT"))
            .diamond(word("PASTE")),
    ],
    [
        key(KeyMask::DIAMOND, label("◆", "Diamond")),
        key(KeyMask::ALPHA, word("alpha")).second(word("a-lock")),
        key(KeyMask::APPS, word("APPS")).second(label("⇆", "Switch application")),
    ],
];

/// The arrows: left, up, down and right.
pub const ARROWS: [TiKey; 4] = [
    key(KeyMask::LEFT, icon(icons::CHEVRON_LEFT, "Left")),
    key(KeyMask::UP, icon(icons::CHEVRON_UP, "Up")),
    key(KeyMask::DOWN, icon(icons::CHEVRON_DOWN, "Down")),
    key(KeyMask::RIGHT, icon(icons::CHEVRON_RIGHT, "Right")),
];

/// All other keys.
pub const MAIN: [[TiKey; 5]; 7] = [
    [
        key(KeyMask::HOME, word("HOME")).second(word("CUSTOM")),
        key(KeyMask::MODE, word("MODE"))
            .second(label("▸", "Convert"))
            .diamond(label("_", "Underscore")),
        key(KeyMask::CATALOG, word("CATALOG"))
            .second(label("i", "Imaginary i"))
            .diamond(label("∞", "Infinity")),
        key(KeyMask::BACKSPACE, icon(icons::BACKSPACE, "Backspace"))
            .second(word("INS"))
            .diamond(word("DEL")),
        key(KeyMask::CLEAR, word("CLEAR")),
    ],
    [
        key(KeyMask::X, word("X"))
            .second(word("LN"))
            .diamond(label("eˣ", "e to the x")),
        key(KeyMask::Y, word("Y"))
            .second(word("SIN"))
            .diamond(label("SIN⁻¹", "Inverse sine")),
        key(KeyMask::Z, word("Z"))
            .second(word("COS"))
            .diamond(label("COS⁻¹", "Inverse cosine")),
        key(KeyMask::T, word("T"))
            .second(word("TAN"))
            .diamond(label("TAN⁻¹", "Inverse tangent")),
        key(KeyMask::POWER, label("^", "Power"))
            .second(label("π", "Pi"))
            .diamond(label("θ", "Theta")),
    ],
    [
        key(KeyMask::EQUALS, label("=", "Equals"))
            .second(label("′", "Prime"))
            .letter('A'),
        key(KeyMask::LPAREN, label("(", "Open bracket"))
            .second(label("{", "Open curly bracket"))
            .letter('B'),
        key(KeyMask::RPAREN, label(")", "Close bracket"))
            .second(label("}", "Close curly bracket"))
            .letter('C'),
        key(KeyMask::COMMA, label(",", "Comma"))
            .second(label("[", "Open square bracket"))
            .letter('D'),
        key(KeyMask::DIV, label("÷", "Divide"))
            .second(label("]", "Close square bracket"))
            .letter('E'),
    ],
    [
        key(KeyMask::PIPE, label("|", "With"))
            .second(label("°", "Degree"))
            .letter('F'),
        key(KeyMask::D7, word("7"))
            .second(label("∫", "Integral"))
            .letter('G'),
        key(KeyMask::D8, word("8"))
            .second(label("d", "Derivative"))
            .letter('H'),
        key(KeyMask::D9, word("9"))
            .second(label(";", "Semicolon"))
            .letter('I'),
        key(KeyMask::MUL, label("×", "Multiply"))
            .second(label("√", "Square root"))
            .letter('J'),
    ],
    [
        key(KeyMask::EE, word("EE"))
            .second(label("∠", "Angle"))
            .letter('K'),
        key(KeyMask::D4, word("4"))
            .second(label(":", "Colon"))
            .letter('L'),
        key(KeyMask::D5, word("5")).second(word("MATH")).letter('M'),
        key(KeyMask::D6, word("6")).second(word("MEM")).letter('N'),
        key(KeyMask::SUB, label("−", "Subtract"))
            .second(word("VAR-LINK"))
            .letter('O'),
    ],
    [
        key(KeyMask::STO, label("STO▸", "Store"))
            .second(label("RCL", "Recall"))
            .letter('P'),
        key(KeyMask::D1, word("1"))
            .second(label("\"", "Quote"))
            .letter('Q'),
        key(KeyMask::D2, word("2"))
            .second(label("\\", "Backslash"))
            .letter('R'),
        key(KeyMask::D3, word("3"))
            .second(word("UNITS"))
            .letter('S'),
        key(KeyMask::ADD, label("+", "Add"))
            .second(word("CHAR"))
            .letter('U'),
    ],
    [
        key(KeyMask::ON, word("ON")).second(word("OFF")),
        key(KeyMask::D0, word("0"))
            .second(label("<", "Less than"))
            .letter('V'),
        key(KeyMask::DOT, label(".", "Point"))
            .second(label(">", "Greater than"))
            .letter('W'),
        key(KeyMask::NEGATE, label("(−)", "Negative"))
            .second(label("ANS", "Answer"))
            .letter(' '),
        key(KeyMask::ENTER, word("ENTER"))
            .second(word("ENTRY"))
            .diamond(label("≈", "Approximate")),
    ],
];

static ALL: [&[TiKey]; 11] = [
    &FUNCTIONS,
    &MODIFIERS[0],
    &MODIFIERS[1],
    &ARROWS,
    &MAIN[0],
    &MAIN[1],
    &MAIN[2],
    &MAIN[3],
    &MAIN[4],
    &MAIN[5],
    &MAIN[6],
];

/// How many of the wide models' keys, at the start of their table, never type anything.
const WIDE_CONTROLS: usize = 18;

static TI92_PLUS: [TiKey; 77] = wide(false);
static VOYAGE_200: [TiKey; 77] = wide(true);

/// The keys of the TI-92 Plus or the Voyage 200, which differ in what the diamond does. Tried with
/// TI's systems 2.09 and 3.10.
const fn wide(is_v200: bool) -> [TiKey; 77] {
    /// Adds what the diamond only does on the Voyage 200.
    const fn if_v200(key: TiKey, is_v200: bool, label: Label) -> TiKey {
        if is_v200 { key.diamond(label) } else { key }
    }
    let apps = key(KeyMask::APPS, word("APPS")).second(label("⇆", "Switch application"));
    let apps = if is_v200 {
        apps.diamond(label("DESKTOP", "Apps desktop"))
    } else {
        apps.diamond(label("FLASH", "Flash applications"))
    };
    let log = label("log", "Logarithm");
    let root = label("root", "Root");
    [
        key(KeyMask::F1, word("F1")),
        key(KeyMask::F2, word("F2")),
        key(KeyMask::F3, word("F3")),
        key(KeyMask::F4, word("F4")),
        key(KeyMask::F5, word("F5")),
        key(KeyMask::F6, word("F6")),
        key(KeyMask::F7, word("F7")),
        key(KeyMask::F8, word("F8")),
        key(KeyMask::SECOND, word("2nd")),
        key(KeyMask::SHIFT, label("⇧", "Shift")),
        key(KeyMask::ESC, word("ESC")).second(word("QUIT")),
        key(KeyMask::DIAMOND, label("◆", "Diamond")),
        key(KeyMask::HAND, icon(icons::HAND, "Hand")),
        apps,
        key(KeyMask::LEFT, icon(icons::CHEVRON_LEFT, "Left")),
        key(KeyMask::UP, icon(icons::CHEVRON_UP, "Up")),
        key(KeyMask::DOWN, icon(icons::CHEVRON_DOWN, "Down")),
        key(KeyMask::RIGHT, icon(icons::CHEVRON_RIGHT, "Right")),
        key(KeyMask::MODE, word("MODE")),
        key(KeyMask::BACKSPACE, icon(icons::BACKSPACE, "Backspace"))
            .second(word("INS"))
            .diamond(word("DEL")),
        key(KeyMask::CLEAR, word("CLEAR")),
        key(KeyMask::Q, word("Q"))
            .second(label("?", "Question mark"))
            .diamond(word("HOME")),
        key(KeyMask::W, word("W"))
            .second(label("!", "Exclamation mark"))
            .diamond(label("Y=", "Y= editor")),
        key(KeyMask::E, word("E"))
            .second(accent("é", "Acute accent"))
            .diamond(word("WINDOW")),
        key(KeyMask::R, word("R"))
            .second(label("@", "At sign"))
            .diamond(word("GRAPH")),
        key(KeyMask::T, word("T"))
            .second(label("#", "Number sign"))
            .diamond(word("TblSet")),
        key(KeyMask::Y, word("Y"))
            .second(label("▸", "Convert"))
            .diamond(word("TABLE")),
        key(KeyMask::U, word("U")).second(accent("ü", "Diaeresis")),
        key(KeyMask::I, word("I")).second(label("i", "Imaginary i")),
        key(KeyMask::O, word("O"))
            .second(accent("ô", "Circumflex"))
            .diamond(word("OPEN")),
        key(KeyMask::P, word("P"))
            .second(label("_", "Underscore"))
            .diamond(word("UNITS")),
        key(KeyMask::A, word("A")).second(accent("à", "Grave accent")),
        key(KeyMask::S, word("S"))
            .second(label("ß", "Sharp s"))
            .diamond(word("SAVE")),
        key(KeyMask::D, word("D")).second(label("°", "Degree")),
        key(KeyMask::F, word("F"))
            .second(label("∠", "Angle"))
            .diamond(word("FORMAT")),
        key(KeyMask::G, word("G")).second(label("GREEK", "Greek letter")),
        key(KeyMask::H, word("H")).second(label("&", "Ampersand")),
        key(KeyMask::J, word("J")).second(label("∞", "Infinity")),
        key(KeyMask::K, word("K"))
            .second(label("|", "With"))
            .diamond(label("KEY", "Key map")),
        key(KeyMask::L, word("L")).second(label("\"", "Quote")),
        key(KeyMask::THETA, label("θ", "Theta")).second(label(":", "Colon")),
        key(KeyMask::Z, word("Z")).second(label("CAPS", "Capital lock")),
        key(KeyMask::X, word("X"))
            .second(label("©", "Comment"))
            .diamond(word("CUT")),
        key(KeyMask::C, word("C"))
            .second(accent("ç", "Cedilla"))
            .diamond(word("COPY")),
        key(KeyMask::V, word("V"))
            .second(label("≠", "Not equal"))
            .diamond(word("PASTE")),
        key(KeyMask::B, word("B")).second(label("′", "Prime")),
        key(KeyMask::N, word("N"))
            .second(accent("ñ", "Tilde"))
            .diamond(word("NEW")),
        key(KeyMask::M, word("M")).second(label(";", "Semicolon")),
        key(KeyMask::SPACE, label("space", "Space")),
        key(KeyMask::SIN, word("SIN")).second(label("SIN⁻¹", "Inverse sine")),
        key(KeyMask::COS, word("COS")).second(label("COS⁻¹", "Inverse cosine")),
        key(KeyMask::TAN, word("TAN")).second(label("TAN⁻¹", "Inverse tangent")),
        if_v200(
            key(KeyMask::LN, word("LN")).second(label("eˣ", "e to the x")),
            is_v200,
            log,
        ),
        if_v200(
            key(KeyMask::POWER, label("^", "Power")).second(label("π", "Pi")),
            is_v200,
            root,
        ),
        key(KeyMask::EQUALS, label("=", "Equals"))
            .second(label("\\", "Backslash"))
            .diamond(label("≠", "Not equal")),
        key(KeyMask::LPAREN, label("(", "Open bracket")).second(label("{", "Open curly bracket")),
        key(KeyMask::RPAREN, label(")", "Close bracket")).second(label("}", "Close curly bracket")),
        key(KeyMask::COMMA, label(",", "Comma")).second(label("[", "Open square bracket")),
        key(KeyMask::DIV, label("÷", "Divide")).second(label("]", "Close square bracket")),
        if_v200(
            key(KeyMask::D7, word("7")).second(label("∫", "Integral")),
            is_v200,
            log,
        ),
        key(KeyMask::D8, word("8")).second(label("d", "Derivative")),
        if_v200(
            key(KeyMask::D9, word("9")).second(label("x⁻¹", "Reciprocal")),
            is_v200,
            root,
        ),
        key(KeyMask::MUL, label("×", "Multiply")).second(label("√", "Square root")),
        key(KeyMask::D4, word("4")).second(label("Σ", "Sum")),
        key(KeyMask::D5, word("5")).second(word("MATH")),
        key(KeyMask::D6, word("6")).second(word("MEM")),
        key(KeyMask::SUB, label("−", "Subtract")).second(word("VAR-LINK")),
        key(KeyMask::STO, label("STO▸", "Store")).second(label("RCL", "Recall")),
        key(KeyMask::D1, word("1")).second(word("EE")),
        key(KeyMask::D2, word("2")).second(word("CATALOG")),
        key(KeyMask::D3, word("3")).second(word("CUSTOM")),
        key(KeyMask::ADD, label("+", "Add")).second(word("CHAR")),
        key(KeyMask::ON, word("ON")).second(word("OFF")),
        key(KeyMask::D0, word("0"))
            .second(label("<", "Less than"))
            .diamond(label("≤", "At most")),
        key(KeyMask::DOT, label(".", "Point"))
            .second(label(">", "Greater than"))
            .diamond(label("≥", "At least")),
        key(KeyMask::NEGATE, label("(−)", "Negative")).second(label("ANS", "Answer")),
        key(KeyMask::ENTER, word("ENTER"))
            .second(word("ENTRY"))
            .diamond(label("≈", "Approximate")),
    ]
}

/// Whether a model has the wide keyboard with all letters.
pub const fn is_wide(model: CalculatorModel) -> bool {
    matches!(model, CalculatorModel::Ti92Plus | CalculatorModel::TiV200)
}

/// The keys of a wide model, or `None` for the others.
fn wide_keys(model: CalculatorModel) -> Option<&'static [TiKey]> {
    match model {
        CalculatorModel::Ti92Plus => Some(&TI92_PLUS),
        CalculatorModel::TiV200 => Some(&VOYAGE_200),
        _ => None,
    }
}

/// Every key of a model, in the order of the window.
pub fn all(model: CalculatorModel) -> impl Iterator<Item = &'static TiKey> {
    let wide = wide_keys(model);
    let narrow = wide
        .is_none()
        .then_some(ALL)
        .into_iter()
        .flatten()
        .flatten();
    wide.into_iter().flatten().chain(narrow)
}

/// The key of a model for one of the emulator, or `None` if the model lacks it.
pub fn find(model: CalculatorModel, mask: KeyMask) -> Option<&'static TiKey> {
    all(model).find(|key| key.mask == mask)
}

/// The key of a model that types a character, and the modifier that it needs. `None` if there is
/// none.
pub fn key_for(model: CalculatorModel, character: char) -> Option<(KeyMask, Option<Modifier>)> {
    let character = match character {
        '*' => '×',
        '/' => '÷',
        '-' => '−',
        '\'' => '′',
        other => other,
    };
    // ENTER does something, but types nothing.
    let keys = || {
        let wide = wide_keys(model).into_iter().flatten().skip(WIDE_CONTROLS);
        let narrow = (!is_wide(model)).then_some(&MAIN).into_iter().flatten();
        wide.chain(narrow.flatten())
            .filter(|key| key.mask != KeyMask::ENTER)
    };
    let find = |modifier: Option<Modifier>, has: &dyn Fn(&TiKey) -> bool| {
        keys().find(|key| has(key)).map(|key| (key.mask, modifier))
    };
    let types = |label: Option<Label>, character: char| {
        matches!(label, Some(Label { face: Face::Text(text), is_dead: false, .. })
            if text.chars().eq([character]))
    };
    if character == ' ' && is_wide(model) {
        return Some((KeyMask::SPACE, None));
    }
    if character == ' ' || character.is_ascii_alphabetic() {
        let capital = character.to_ascii_uppercase();
        let is_capital = character.is_ascii_uppercase();
        // X, Y, Z and T have a key of their own, and all letters on the wide models.
        let shift = is_capital.then_some(Modifier::Shift);
        let letter = shift.or(Some(Modifier::Alpha));
        return find(shift, &|key| types(Some(key.own), capital))
            .or_else(|| find(letter, &|key| key.letter == Some(capital)));
    }
    find(None, &|key| types(Some(key.own), character))
        .or_else(|| find(Some(Modifier::Second), &|key| types(key.second, character)))
        .or_else(|| {
            find(Some(Modifier::Diamond), &|key| {
                types(key.diamond, character)
            })
        })
}
