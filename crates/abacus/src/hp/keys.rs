//! The keys of the HP Saturn calculators, and what each of them shows and does.

use super::{HpModel, Shift};
use abacus_icons::icons;
use saturnus_core::io::Key;

/// What stands on a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// A text or sign.
    Text(&'static str),
    /// One of our icons.
    Icon(&'static str),
    /// A letter, shown in alpha mode.
    Letter(char),
}

/// Which modifier a label belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Left shift (or the single SHIFT key on the 38G, 39G and 40G).
    Left,
    /// Right shift (48SX, 48GX and 49G).
    Right,
    /// Alpha.
    Alpha,
}

#[derive(Clone, Copy, Debug)]
struct Label {
    face: Face,
    name: &'static str,
}

/// A key of an HP calculator.
#[derive(Clone, Copy, Debug)]
pub struct HpKey {
    /// The key for the emulator.
    pub key: Key,
    own: Label,
    left: Option<Label>,
    right: Option<Label>,
    alpha: Option<char>,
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
    }
}

const fn icon(icon: &'static str, name: &'static str) -> Label {
    Label {
        face: Face::Icon(icon),
        name,
    }
}

const fn word(word: &'static str) -> Label {
    label(word, word)
}

const fn key(key: Key, own: Label) -> HpKey {
    HpKey {
        key,
        own,
        left: None,
        right: None,
        alpha: None,
    }
}

impl HpKey {
    const fn left(self, label: Label) -> Self {
        Self {
            left: Some(label),
            ..self
        }
    }

    const fn right(self, label: Label) -> Self {
        Self {
            right: Some(label),
            ..self
        }
    }

    const fn alpha(self, letter: char) -> Self {
        Self {
            alpha: Some(letter),
            ..self
        }
    }

    /// The name of what it does without a modifier.
    pub const fn name(&self) -> &'static str {
        self.own.name
    }

    /// What it shows while a modifier is active, or without one.
    pub fn shown(&self, active: Option<Shift>) -> Shown {
        let own = (self.own.face, None);
        let left = self.left.map(|label| (label.face, Some(Role::Left)));
        let right = self.right.map(|label| (label.face, Some(Role::Right)));
        let alpha = self
            .alpha
            .map(|letter| (written(letter), Some(Role::Alpha)));
        let rest = Shown {
            large: own,
            left,
            // When both right-shift and alpha exist, right-shift takes the corner at rest.
            right: right.or(alpha),
            name: self.own.name.into(),
        };
        match active {
            Some(Shift::Left) => self.left.map(|label| Shown {
                large: (label.face, Some(Role::Left)),
                left: Some(own),
                name: label.name.into(),
                ..rest.clone()
            }),
            Some(Shift::Right) => self.right.map(|label| Shown {
                large: (label.face, Some(Role::Right)),
                right: Some(own),
                name: label.name.into(),
                ..rest.clone()
            }),
            Some(Shift::Alpha) => self.alpha.map(|letter| Shown {
                large: (written(letter), Some(Role::Alpha)),
                right: Some(own),
                name: if letter == ' ' {
                    "Space".into()
                } else {
                    letter.into()
                },
                ..rest.clone()
            }),
            None => None,
        }
        .unwrap_or(rest)
    }
}

fn written(letter: char) -> Face {
    if letter == ' ' {
        Face::Text("␣")
    } else {
        Face::Letter(letter)
    }
}

/// The keyboard definition of a 48-series or 38G calculator.
pub struct Layout48 {
    /// Softkeys A–F directly under the LCD.
    pub soft: [HpKey; 6],
    /// Upper two rows of 6 keys. Empty positions are `None` (on the 38G).
    pub upper: [[Option<HpKey>; 6]; 2],
    /// Row of 6 scientific function keys.
    pub functions: [HpKey; 6],
    /// Row starting with double-wide ENTER.
    pub enter_row: [HpKey; 5],
    /// Four rows of the modifier column + 4-column numpad.
    pub lower: [[HpKey; 5]; 4],
}

impl Layout48 {
    /// Every key of this layout.
    pub fn all(&self) -> impl Iterator<Item = &HpKey> {
        self.soft
            .iter()
            .chain(self.upper.iter().flatten().filter_map(Option::as_ref))
            .chain(&self.functions)
            .chain(&self.enter_row)
            .chain(self.lower.iter().flatten())
    }
}

/// The keyboard definition of a 49G, 39G or 40G calculator.
pub struct Layout49 {
    /// Softkeys F1–F6 directly under the LCD.
    pub soft: [HpKey; 6],
    /// Left upper 3×2 cluster.
    pub apps: [[HpKey; 3]; 2],
    /// Right upper D-pad: left, up, down, right.
    pub arrows: [HpKey; 4],
    /// Lower 7×5 grid.
    pub lower: [[HpKey; 5]; 7],
}

impl Layout49 {
    /// Every key of this layout.
    pub fn all(&self) -> impl Iterator<Item = &HpKey> {
        self.soft
            .iter()
            .chain(self.apps.iter().flatten())
            .chain(&self.arrows)
            .chain(self.lower.iter().flatten())
    }
}

/// The layout for a model.
pub enum ModelLayout {
    /// HP 48SX, 48GX or 38G.
    Hp48(&'static Layout48),
    /// HP 49G, 39G or 40G.
    Hp49(&'static Layout49),
}

/// Returns the keyboard layout for `model`.
pub fn layout(model: HpModel) -> ModelLayout {
    match model {
        HpModel::Hp48gx => ModelLayout::Hp48(&HP48GX),
        HpModel::Hp48sx => ModelLayout::Hp48(&HP48SX),
        HpModel::Hp38g => ModelLayout::Hp48(&HP38G),
        HpModel::Hp49g => ModelLayout::Hp49(&HP49G),
        HpModel::Hp39g | HpModel::Hp40g => ModelLayout::Hp49(&HP39G),
    }
}

/// The HP 48GX keyboard.
pub const HP48GX: Layout48 = Layout48 {
    soft: [
        key(Key::A, label("", "Menu A")).alpha('A'),
        key(Key::B, label("", "Menu B")).alpha('B'),
        key(Key::C, label("", "Menu C")).alpha('C'),
        key(Key::D, label("", "Menu D")).alpha('D'),
        key(Key::E, label("", "Menu E")).alpha('E'),
        key(Key::F, label("", "Menu F")).alpha('F'),
    ],
    upper: [
        [
            Some(
                key(Key::Mth, word("MTH"))
                    .left(word("RAD"))
                    .right(word("POLAR"))
                    .alpha('G'),
            ),
            Some(
                key(Key::Prg, word("PRG"))
                    .right(word("CHARS"))
                    .alpha('H'),
            ),
            Some(
                key(Key::Cst, word("CST"))
                    .right(word("MODES"))
                    .alpha('I'),
            ),
            Some(
                key(Key::Var, word("VAR"))
                    .right(word("MEMORY"))
                    .alpha('J'),
            ),
            Some(
                key(Key::Up, icon(icons::CHEVRON_UP, "Up"))
                    .right(word("STACK"))
                    .alpha('K'),
            ),
            Some(
                key(Key::Nxt, word("NXT"))
                    .left(word("PREV"))
                    .right(word("MENU"))
                    .alpha('L'),
            ),
        ],
        [
            Some(
                key(Key::Quote, label("'", "Quote"))
                    .left(word("UP"))
                    .right(word("HOME"))
                    .alpha('M'),
            ),
            Some(
                key(Key::Sto, word("STO"))
                    .left(word("DEF"))
                    .right(word("RCL"))
                    .alpha('N'),
            ),
            Some(
                key(Key::Eval, word("EVAL"))
                    .left(label("→NUM", "To number"))
                    .right(word("UNDO"))
                    .alpha('O'),
            ),
            Some(
                key(Key::Left, icon(icons::CHEVRON_LEFT, "Left"))
                    .left(word("PICTURE"))
                    .alpha('P'),
            ),
            Some(
                key(Key::Down, icon(icons::CHEVRON_DOWN, "Down"))
                    .left(word("VIEW"))
                    .alpha('Q'),
            ),
            Some(
                key(Key::Right, icon(icons::CHEVRON_RIGHT, "Right"))
                    .left(word("SWAP"))
                    .alpha('R'),
            ),
        ],
    ],
    functions: [
        key(Key::Sin, word("SIN"))
            .left(word("ASIN"))
            .right(label("∂", "Derivative"))
            .alpha('S'),
        key(Key::Cos, word("COS"))
            .left(word("ACOS"))
            .right(label("∫", "Integral"))
            .alpha('T'),
        key(Key::Tan, word("TAN"))
            .left(word("ATAN"))
            .right(label("Σ", "Sum"))
            .alpha('U'),
        key(Key::Sqrt, label("√x", "Square root"))
            .left(label("x²", "Square"))
            .right(label("ˣ√y", "Nth root"))
            .alpha('V'),
        key(Key::Power, label("yˣ", "Power"))
            .left(label("10ˣ", "Ten to the x"))
            .right(word("LOG"))
            .alpha('W'),
        key(Key::Inv, label("1/x", "Reciprocal"))
            .left(label("eˣ", "e to the x"))
            .right(word("LN"))
            .alpha('X'),
    ],
    enter_row: [
        key(Key::Enter, word("ENTER"))
            .left(word("EQUATION"))
            .right(word("MATRIX")),
        key(Key::Neg, label("+/−", "Negate"))
            .left(word("EDIT"))
            .right(word("CMD"))
            .alpha('Y'),
        key(Key::Eex, word("EEX"))
            .left(word("PURG"))
            .right(word("ARG"))
            .alpha('Z'),
        key(Key::Del, word("DEL")).left(word("CLEAR")),
        key(Key::Backspace, icon(icons::BACKSPACE, "Backspace")).left(word("DROP")),
    ],
    lower: [
        [
            key(Key::Alpha, label("α", "Alpha"))
                .left(word("USER"))
                .right(word("ENTRY")),
            key(Key::Seven, word("7")).right(word("SOLVE")),
            key(Key::Eight, word("8")).right(word("PLOT")),
            key(Key::Nine, word("9")).right(word("SYMBOLIC")),
            key(Key::Divide, label("÷", "Divide"))
                .left(label("()", "Parentheses"))
                .right(label("#", "Binary integer")),
        ],
        [
            key(Key::LeftShift, label("L⇧", "Left shift")),
            key(Key::Four, word("4")).right(word("TIME")),
            key(Key::Five, word("5")).right(word("STAT")),
            key(Key::Six, word("6")).right(word("UNITS")),
            key(Key::Multiply, label("×", "Multiply"))
                .left(label("[]", "Square brackets"))
                .right(label("_", "Underscore")),
        ],
        [
            key(Key::RightShift, label("R⇧", "Right shift")),
            key(Key::One, word("1")).right(word("I/O")),
            key(Key::Two, word("2")).right(word("LIBRARY")),
            key(Key::Three, word("3")).right(word("EQ LIB")),
            key(Key::Minus, label("−", "Subtract"))
                .left(label("«»", "Program delimiters"))
                .right(label("\"\"", "Quotes")),
        ],
        [
            key(Key::On, word("ON")).left(word("CONT")).right(word("OFF")),
            key(Key::Zero, word("0"))
                .left(label("=", "Equals"))
                .right(label("→", "Arrow")),
            key(Key::Point, label(".", "Point"))
                .left(label(",", "Comma"))
                .right(label("NL", "Newline")),
            key(Key::Space, word("SPC"))
                .left(label("π", "Pi"))
                .right(label("∠", "Angle")),
            key(Key::Plus, label("+", "Add"))
                .left(label("{}", "Curly braces"))
                .right(label("::", "Tagged")),
        ],
    ],
};

/// The HP 48SX keyboard.
pub const HP48SX: Layout48 = Layout48 {
    soft: HP48GX.soft,
    upper: [
        [
            Some(
                key(Key::Mth, word("MTH"))
                    .left(word("PRINT"))
                    .alpha('G'),
            ),
            Some(key(Key::Prg, word("PRG")).left(word("I/O")).alpha('H')),
            Some(
                key(Key::Cst, word("CST"))
                    .left(word("MODES"))
                    .alpha('I'),
            ),
            Some(
                key(Key::Var, word("VAR"))
                    .left(word("MEMORY"))
                    .alpha('J'),
            ),
            Some(
                key(Key::Up, icon(icons::CHEVRON_UP, "Up"))
                    .left(word("LIBRARY"))
                    .alpha('K'),
            ),
            Some(
                key(Key::Nxt, word("NXT"))
                    .left(word("PREV"))
                    .alpha('L'),
            ),
        ],
        [
            Some(
                key(Key::Quote, label("'", "Quote"))
                    .left(word("UP"))
                    .right(word("HOME"))
                    .alpha('M'),
            ),
            Some(
                key(Key::Sto, word("STO"))
                    .left(word("DEF"))
                    .right(word("RCL"))
                    .alpha('N'),
            ),
            Some(
                key(Key::Eval, word("EVAL"))
                    .left(label("→Q", "To fraction"))
                    .right(label("→NUM", "To number"))
                    .alpha('O'),
            ),
            Some(
                key(Key::Left, icon(icons::CHEVRON_LEFT, "Left"))
                    .left(word("GRAPH"))
                    .alpha('P'),
            ),
            Some(
                key(Key::Down, icon(icons::CHEVRON_DOWN, "Down"))
                    .left(word("REVIEW"))
                    .alpha('Q'),
            ),
            Some(
                key(Key::Right, icon(icons::CHEVRON_RIGHT, "Right"))
                    .left(word("SWAP"))
                    .alpha('R'),
            ),
        ],
    ],
    functions: HP48GX.functions,
    enter_row: [
        key(Key::Enter, word("ENTER"))
            .left(word("EQUATION"))
            .right(word("MATRIX")),
        key(Key::Neg, label("+/−", "Negate"))
            .left(word("EDIT"))
            .right(word("VISIT"))
            .alpha('Y'),
        key(Key::Eex, word("EEX"))
            .left(word("2D"))
            .right(word("3D"))
            .alpha('Z'),
        key(Key::Del, word("DEL")).left(word("PURGE")),
        key(Key::Backspace, icon(icons::BACKSPACE, "Backspace"))
            .left(word("DROP"))
            .right(word("CLR")),
    ],
    lower: [
        [
            key(Key::Alpha, label("α", "Alpha"))
                .left(word("USR"))
                .right(word("ENTRY")),
            key(Key::Seven, word("7")).left(word("SOLVE")),
            key(Key::Eight, word("8")).left(word("PLOT")),
            key(Key::Nine, word("9")).left(word("ALGEBRA")),
            HP48GX.lower[0][4],
        ],
        [
            key(Key::LeftShift, label("L⇧", "Left shift")),
            key(Key::Four, word("4")).left(word("TIME")),
            key(Key::Five, word("5")).left(word("STAT")),
            key(Key::Six, word("6")).left(word("UNITS")),
            HP48GX.lower[1][4],
        ],
        [
            key(Key::RightShift, label("R⇧", "Right shift")),
            key(Key::One, word("1"))
                .left(word("RAD"))
                .right(word("POLAR")),
            key(Key::Two, word("2"))
                .left(word("STACK"))
                .right(word("ARG")),
            key(Key::Three, word("3"))
                .left(word("CMD"))
                .right(word("MENU")),
            HP48GX.lower[2][4],
        ],
        HP48GX.lower[3],
    ],
};

/// The HP 38G keyboard.
pub const HP38G: Layout48 = Layout48 {
    soft: [
        key(Key::A, label("", "Menu 1")),
        key(Key::B, label("", "Menu 2")),
        key(Key::C, label("", "Menu 3")),
        key(Key::D, label("", "Menu 4")),
        key(Key::E, label("", "Menu 5")),
        key(Key::F, label("", "Menu 6")),
    ],
    upper: [
        [
            Some(key(Key::Plot, word("PLOT"))),
            Some(key(Key::Symb, word("SYMB"))),
            Some(key(Key::Num, word("NUM"))),
            None,
            Some(key(Key::Up, icon(icons::CHEVRON_UP, "Up"))),
            None,
        ],
        [
            Some(key(Key::Lib, word("LIB")).left(word("VIEWS"))),
            Some(key(Key::Var, word("VAR")).left(word("NOTE"))),
            Some(key(Key::Math, word("MATH")).left(word("SKETCH"))),
            Some(key(Key::Left, icon(icons::CHEVRON_LEFT, "Left"))),
            Some(key(Key::Down, icon(icons::CHEVRON_DOWN, "Down"))),
            Some(key(Key::Right, icon(icons::CHEVRON_RIGHT, "Right"))),
        ],
    ],
    functions: [
        key(Key::Home, word("HOME")).left(word("MODES")).alpha('A'),
        key(Key::Sin, word("SIN")).left(word("ASIN")).alpha('B'),
        key(Key::Cos, word("COS")).left(word("ACOS")).alpha('C'),
        key(Key::Tan, word("TAN")).left(word("ATAN")).alpha('D'),
        key(Key::Xt, label("X,T,θ", "X, T, theta"))
            .left(label("x⁻¹", "Reciprocal"))
            .alpha('E'),
        key(Key::Sqrt, label("√x", "Square root"))
            .left(icon(icons::NTH_ROOT, "Nth root"))
            .alpha('F'),
    ],
    enter_row: [
        key(Key::Enter, word("ENTER")).left(word("ANSWER")),
        key(Key::LParen, label("(", "Open bracket"))
            .left(word("CHARS"))
            .alpha('G'),
        key(Key::RParen, label(")", "Close bracket"))
            .left(word("EEX"))
            .alpha('H'),
        key(Key::Neg, label("−x", "Negate"))
            .left(word("ABS"))
            .alpha('I'),
        key(Key::Power, icon(icons::POWER, "Power"))
            .left(label("x²", "Square"))
            .alpha('J'),
    ],
    lower: [
        [
            key(Key::Alpha, label("A…Z", "Alpha")).left(word("a…z")),
            key(Key::Seven, word("7")).left(word("LIST")).alpha('K'),
            key(Key::Eight, word("8"))
                .left(label("{", "Open curly brace"))
                .alpha('L'),
            key(Key::Nine, word("9"))
                .left(label("}", "Close curly brace"))
                .alpha('M'),
            key(Key::Divide, label("÷", "Divide"))
                .left(word("LOG"))
                .alpha('N'),
        ],
        [
            key(Key::Shift, label("⇧", "Shift")),
            key(Key::Four, word("4")).left(word("MATRIX")).alpha('O'),
            key(Key::Five, word("5"))
                .left(label("[", "Open square bracket"))
                .alpha('P'),
            key(Key::Six, word("6"))
                .left(label("]", "Close square bracket"))
                .alpha('Q'),
            key(Key::Multiply, label("×", "Multiply"))
                .left(label("10ˣ", "Ten to the x"))
                .alpha('R'),
        ],
        [
            key(Key::Del, word("DEL")).left(word("CLEAR")),
            key(Key::One, word("1")).left(word("NOTEPAD")).alpha('S'),
            key(Key::Two, word("2"))
                .left(label("␣", "Space"))
                .alpha('T'),
            key(Key::Three, word("3"))
                .left(label("π", "Pi"))
                .alpha('U'),
            key(Key::Minus, label("−", "Subtract"))
                .left(word("LN"))
                .alpha('V'),
        ],
        [
            key(Key::On, word("ON")).left(word("OFF")),
            key(Key::Zero, word("0")).left(word("PROGRAM")).alpha('W'),
            key(Key::Point, label(".", "Point"))
                .left(label(":", "Colon"))
                .alpha('X'),
            key(Key::Comma, label(",", "Comma"))
                .left(label(";", "Semicolon"))
                .alpha('Y'),
            key(Key::Plus, label("+", "Add"))
                .left(label("eˣ", "e to the x"))
                .alpha('Z'),
        ],
    ],
};

/// The HP 49G keyboard.
pub const HP49G: Layout49 = Layout49 {
    soft: [
        key(Key::A, word("F1")).left(label("Y=", "Y= editor")).alpha('A'),
        key(Key::B, word("F2")).left(word("WIN")).alpha('B'),
        key(Key::C, word("F3")).left(word("GRAPH")).alpha('C'),
        key(Key::D, word("F4")).left(word("2D/3D")).alpha('D'),
        key(Key::E, word("F5")).left(word("TBLSET")).alpha('E'),
        key(Key::F, word("F6")).left(word("TABLE")).alpha('F'),
    ],
    apps: [
        [
            key(Key::Apps, word("APPS"))
                .left(word("FILES"))
                .right(word("BEGIN"))
                .alpha('G'),
            key(Key::Mode, word("MODE"))
                .left(word("CUSTOM"))
                .right(word("END"))
                .alpha('H'),
            key(Key::Tool, word("TOOL"))
                .left(label("i", "Imaginary i"))
                .right(label("|", "Where"))
                .alpha('I'),
        ],
        [
            key(Key::Var, word("VAR"))
                .left(word("UPDIR"))
                .right(word("COPY"))
                .alpha('J'),
            key(Key::Sto, label("STO▸", "Store"))
                .left(word("RCL"))
                .right(word("CUT"))
                .alpha('K'),
            key(Key::Nxt, word("NXT"))
                .left(word("PREV"))
                .right(word("PASTE"))
                .alpha('L'),
        ],
    ],
    arrows: [
        key(Key::Left, icon(icons::CHEVRON_LEFT, "Left")),
        key(Key::Up, icon(icons::CHEVRON_UP, "Up")),
        key(Key::Down, icon(icons::CHEVRON_DOWN, "Down")),
        key(Key::Right, icon(icons::CHEVRON_RIGHT, "Right")),
    ],
    lower: [
        [
            key(Key::Hist, word("HIST"))
                .left(word("CMD"))
                .right(word("UNDO"))
                .alpha('M'),
            key(Key::Cat, word("CAT"))
                .left(word("PRG"))
                .right(word("CHARS"))
                .alpha('N'),
            key(Key::Eqw, word("EQW"))
                .left(word("MTRW"))
                .right(label("'", "Quote"))
                .alpha('O'),
            key(Key::Symb, word("SYMB"))
                .left(word("MTH"))
                .right(word("EVAL"))
                .alpha('P'),
            key(Key::Backspace, icon(icons::BACKSPACE, "Backspace"))
                .left(word("DEL"))
                .right(word("CLEAR")),
        ],
        [
            key(Key::Power, label("yˣ", "Power"))
                .left(label("eˣ", "e to the x"))
                .right(word("LN"))
                .alpha('Q'),
            key(Key::Sqrt, label("√x", "Square root"))
                .left(label("x²", "Square"))
                .right(label("ˣ√y", "Nth root"))
                .alpha('R'),
            key(Key::Sin, word("SIN"))
                .left(word("ASIN"))
                .right(label("Σ", "Sum"))
                .alpha('S'),
            key(Key::Cos, word("COS"))
                .left(word("ACOS"))
                .right(label("∂", "Derivative"))
                .alpha('T'),
            key(Key::Tan, word("TAN"))
                .left(word("ATAN"))
                .right(label("∫", "Integral"))
                .alpha('U'),
        ],
        [
            key(Key::Eex, word("EEX"))
                .left(label("10ˣ", "Ten to the x"))
                .right(word("LOG"))
                .alpha('V'),
            key(Key::Neg, label("+/−", "Negate"))
                .left(label("≠", "Not equal"))
                .right(label("=", "Equals"))
                .alpha('W'),
            key(Key::X, word("X"))
                .left(label("≤", "Less or equal"))
                .right(label("<", "Less than"))
                .alpha('X'),
            key(Key::Inv, label("1/x", "Reciprocal"))
                .left(label("≥", "Greater or equal"))
                .right(label(">", "Greater than"))
                .alpha('Y'),
            key(Key::Divide, label("÷", "Divide"))
                .left(word("ABS"))
                .right(word("ARG"))
                .alpha('Z'),
        ],
        [
            key(Key::Alpha, word("ALPHA"))
                .left(word("USER"))
                .right(word("ENTRY")),
            key(Key::Seven, word("7"))
                .left(word("S.SLV"))
                .right(word("NUM.SLV")),
            key(Key::Eight, word("8"))
                .left(word("EXP&LN"))
                .right(word("TRIG")),
            key(Key::Nine, word("9"))
                .left(word("FINANCE"))
                .right(word("TIME")),
            key(Key::Multiply, label("×", "Multiply"))
                .left(label("[]", "Square brackets"))
                .right(label("\"\"", "Quotes")),
        ],
        [
            key(Key::LeftShift, label("L⇧", "Left shift")),
            key(Key::Four, word("4"))
                .left(word("CALC"))
                .right(word("ALG")),
            key(Key::Five, word("5"))
                .left(word("MATRICES"))
                .right(word("STAT")),
            key(Key::Six, word("6"))
                .left(word("CONVERT"))
                .right(word("UNITS")),
            key(Key::Minus, label("−", "Subtract"))
                .left(label("()", "Parentheses"))
                .right(label("_", "Underscore")),
        ],
        [
            key(Key::RightShift, label("R⇧", "Right shift")),
            key(Key::One, word("1"))
                .left(word("ARITH"))
                .right(word("CMPLX")),
            key(Key::Two, word("2"))
                .left(word("DEF"))
                .right(word("LIB")),
            key(Key::Three, word("3"))
                .left(label("#", "Binary integer"))
                .right(word("BASE")),
            key(Key::Plus, label("+", "Add"))
                .left(label("{}", "Curly braces"))
                .right(label("«»", "Program delimiters")),
        ],
        [
            key(Key::On, word("ON")).left(word("CONT")).right(word("OFF")),
            key(Key::Zero, word("0"))
                .left(label("∞", "Infinity"))
                .right(label("→", "Arrow")),
            key(Key::Point, label(".", "Point"))
                .left(label("::", "Tagged"))
                .right(label("NL", "Newline")),
            key(Key::Space, word("SPC"))
                .left(label("π", "Pi"))
                .right(label(",", "Comma")),
            key(Key::Enter, word("ENTER"))
                .left(word("ANS"))
                .right(label("→NUM", "To number")),
        ],
    ],
};

/// The HP 39G and HP 40G keyboard.
pub const HP39G: Layout49 = Layout49 {
    soft: [
        key(Key::A, label("", "Menu 1")),
        key(Key::B, label("", "Menu 2")),
        key(Key::C, label("", "Menu 3")),
        key(Key::D, label("", "Menu 4")),
        key(Key::E, label("", "Menu 5")),
        key(Key::F, label("", "Menu 6")),
    ],
    apps: [
        [
            key(Key::Symb, word("SYMB")),
            key(Key::Plot, word("PLOT")),
            key(Key::Num, word("NUM")),
        ],
        [
            key(Key::Home, word("HOME")).left(word("MODES")),
            key(Key::Aplet, word("APLET")).left(word("NOTE")),
            key(Key::Views, word("VIEWS")).left(word("SKETCH")),
        ],
    ],
    arrows: HP49G.arrows,
    lower: [
        [
            key(Key::Vars, word("VARS")).left(word("CHARS")).alpha('A'),
            key(Key::Math, word("MATH")).left(word("CMDS")).alpha('B'),
            key(Key::Ddx, word("d/dx")).left(label("∫", "Integral")).alpha('C'),
            key(Key::Xt, label("X,T,θ", "X, T, theta"))
                .left(word("EEX"))
                .alpha('D'),
            key(Key::Del, word("DEL")).left(word("CLEAR")),
        ],
        [
            key(Key::Sin, word("SIN")).left(word("ASIN")).alpha('E'),
            key(Key::Cos, word("COS")).left(word("ACOS")).alpha('F'),
            key(Key::Tan, word("TAN")).left(word("ATAN")).alpha('G'),
            key(Key::Ln, word("ln"))
                .left(label("eˣ", "e to the x"))
                .alpha('H'),
            key(Key::Log, word("log"))
                .left(label("10ˣ", "Ten to the x"))
                .alpha('I'),
        ],
        [
            key(Key::Square, label("x²", "Square"))
                .left(label("√", "Square root"))
                .alpha('J'),
            key(Key::Power, icon(icons::POWER, "Power"))
                .left(icon(icons::NTH_ROOT, "Nth root"))
                .alpha('K'),
            key(Key::LParen, label("(", "Open bracket"))
                .left(word("ABS"))
                .alpha('L'),
            key(Key::RParen, label(")", "Close bracket"))
                .left(word("ARG"))
                .alpha('M'),
            key(Key::Divide, label("÷", "Divide"))
                .left(label("x⁻¹", "Reciprocal"))
                .alpha('N'),
        ],
        [
            key(Key::Comma, label(",", "Comma"))
                .left(word("MEMORY"))
                .alpha('O'),
            key(Key::Seven, word("7")).left(word("LIST")).alpha('P'),
            key(Key::Eight, word("8"))
                .left(label("{", "Open curly brace"))
                .alpha('Q'),
            key(Key::Nine, word("9"))
                .left(label("}", "Close curly brace"))
                .alpha('R'),
            key(Key::Multiply, label("×", "Multiply"))
                .left(label("!", "Factorial"))
                .alpha('S'),
        ],
        [
            key(Key::Alpha, word("ALPHA")).left(word("alpha")),
            key(Key::Four, word("4")).left(word("MATRIX")).alpha('T'),
            key(Key::Five, word("5"))
                .left(label("[", "Open square bracket"))
                .alpha('U'),
            key(Key::Six, word("6"))
                .left(label("]", "Close square bracket"))
                .alpha('V'),
            key(Key::Minus, label("−", "Subtract"))
                .left(label("Δ", "Delta"))
                .alpha('W'),
        ],
        [
            key(Key::Shift, label("SHIFT", "Shift")),
            key(Key::One, word("1")).left(word("PROGRM")).alpha('X'),
            key(Key::Two, word("2")).left(word("SYNTAX")).alpha('Y'),
            key(Key::Three, word("3"))
                .left(label("π", "Pi"))
                .alpha('Z'),
            key(Key::Plus, label("+", "Add"))
                .left(label("Σ", "Sum"))
                .alpha(' '),
        ],
        [
            key(Key::On, word("ON")).left(word("OFF")),
            key(Key::Zero, word("0"))
                .left(word("NOTEPAD"))
                .alpha('θ'),
            key(Key::Point, label(".", "Point"))
                .left(label("=", "Equals"))
                .alpha(':'),
            key(Key::Neg, label("(−)", "Negative"))
                .left(word("AND"))
                .alpha(';'),
            key(Key::Enter, word("ENTER")).left(word("ANS")),
        ],
    ],
};

/// Returns every key of `model`.
pub fn all(model: HpModel) -> Vec<&'static HpKey> {
    match layout(model) {
        ModelLayout::Hp48(layout) => layout.all().collect(),
        ModelLayout::Hp49(layout) => layout.all().collect(),
    }
}

/// The key that types a character on `model`, and the shift state it needs.
pub fn key_for(model: HpModel, character: char) -> Option<(Key, Option<Shift>)> {
    let character = match character {
        '*' => '×',
        '/' => '÷',
        '-' => '−',
        other => other,
    };
    let keys = all(model);
    if character == ' ' {
        if model.core().has_key(Key::Space) {
            return Some((Key::Space, None));
        }
        return match model {
            HpModel::Hp38g => Some((Key::Two, Some(Shift::Left))),
            HpModel::Hp39g | HpModel::Hp40g => Some((Key::Plus, Some(Shift::Alpha))),
            _ => None,
        };
    }
    if character.is_ascii_alphabetic() {
        let capital = character.to_ascii_uppercase();
        return keys
            .iter()
            .find(|k| k.alpha == Some(capital))
            .map(|k| (k.key, Some(Shift::Alpha)));
    }
    let matches_char = |label: Option<Label>, ch: char| {
        matches!(
            label,
            Some(Label {
                face: Face::Text(text),
                ..
            }) if text.chars().eq([ch])
        )
    };
    if let Some(found) = keys.iter().find(|k| matches_char(Some(k.own), character)) {
        return Some((found.key, None));
    }
    if let Some(found) = keys.iter().find(|k| matches_char(k.left, character)) {
        return Some((found.key, Some(Shift::Left)));
    }
    if let Some(found) = keys.iter().find(|k| matches_char(k.right, character)) {
        return Some((found.key, Some(Shift::Right)));
    }
    None
}
