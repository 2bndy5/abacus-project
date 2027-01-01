//! The keys.

use super::theme::{Colors, contrast, shades};
use super::{Command, Panel, fonts};
use crate::session::{Action, Base, Edit, Line, MemoryKey, Session};
use abacus_icons::icons;
use eframe::egui::{
    Align2, Color32, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

/// What is on a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label<'a> {
    /// Text.
    Text(&'a str),
    /// One of our icons.
    Icon(&'static str),
    /// An icon and text, for a key that opens a menu.
    Menu(&'static str, &'a str),
    /// An icon and text, for a line of a menu.
    Item(&'static str, &'a str),
    /// A color to choose.
    Swatch([u8; 3]),
}

/// How a key looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Digits and the decimal point.
    Digit,
    /// Operators and functions.
    Other,
    /// The equals key, and what is chosen.
    Accent,
    /// Without a box.
    Flat,
}

/// A key.
#[derive(Clone, Copy, Debug)]
pub struct Key {
    /// What is on it.
    pub label: Label<'static>,
    /// Its name, for screen readers.
    pub name: &'static str,
    /// What it does.
    pub action: fn() -> Command,
    /// How it looks.
    pub kind: Kind,
}

const fn key(
    label: Label<'static>,
    name: &'static str,
    kind: Kind,
    action: fn() -> Command,
) -> Key {
    Key {
        label,
        name,
        action,
        kind,
    }
}

macro_rules! digit {
    ($text:literal) => {
        key(Label::Text($text), $text, Kind::Digit, || insert($text))
    };
}

fn edit(edit: Edit) -> Command {
    Command::Act(Action::Edit(edit))
}

fn insert(text: &str) -> Command {
    edit(Edit::Insert(text.into()))
}

fn name(text: &str) -> Command {
    edit(Edit::Name(text.into()))
}

fn memory_key(key: MemoryKey) -> Command {
    Command::Act(Action::Memory(key))
}

const PERCENT: Key = key(Label::Icon(icons::PERCENT), "Percent", Kind::Other, || {
    insert("%")
});
const CLEAR_ENTRY: Key = key(Label::Text("CE"), "Clear entry", Kind::Other, || {
    edit(Edit::ClearEntry)
});
const CLEAR: Key = key(Label::Text("C"), "Clear", Kind::Other, || edit(Edit::Clear));
const BACKSPACE: Key = key(
    Label::Icon(icons::BACKSPACE),
    "Backspace",
    Kind::Other,
    || edit(Edit::Backspace),
);
const RECIPROCAL: Key = key(
    Label::Icon(icons::RECIPROCAL),
    "Reciprocal",
    Kind::Other,
    || edit(Edit::Reciprocal),
);
const SQUARE: Key = key(Label::Icon(icons::SQUARE), "Square", Kind::Other, || {
    edit(Edit::Square)
});
const ROOT: Key = key(
    Label::Icon(icons::SQUARE_ROOT),
    "Square root",
    Kind::Other,
    || edit(Edit::Call("√")),
);
const DIVIDE: Key = key(Label::Icon(icons::DIVIDE), "Divide", Kind::Other, || {
    insert("÷")
});
const MULTIPLY: Key = key(
    Label::Icon(icons::MULTIPLY),
    "Multiply",
    Kind::Other,
    || insert("×"),
);
const SUBTRACT: Key = key(
    Label::Icon(icons::SUBTRACT),
    "Subtract",
    Kind::Other,
    || insert("-"),
);
const ADD: Key = key(Label::Icon(icons::ADD), "Add", Kind::Other, || insert("+"));
const NEGATE: Key = key(
    Label::Icon(icons::NEGATE),
    "Change sign",
    Kind::Digit,
    || edit(Edit::Negate),
);
const POINT: Key = key(Label::Text("."), "Decimal point", Kind::Digit, || {
    insert(".")
});
const EQUALS: Key = key(Label::Icon(icons::EQUALS), "Equals", Kind::Accent, || {
    Command::Act(Action::Equals)
});

/// The keys of the standard mode, row by row.
pub const STANDARD: [[Key; 4]; 6] = [
    [PERCENT, CLEAR_ENTRY, CLEAR, BACKSPACE],
    [RECIPROCAL, SQUARE, ROOT, DIVIDE],
    [digit!("7"), digit!("8"), digit!("9"), MULTIPLY],
    [digit!("4"), digit!("5"), digit!("6"), SUBTRACT],
    [digit!("1"), digit!("2"), digit!("3"), ADD],
    [NEGATE, digit!("0"), POINT, EQUALS],
];

macro_rules! other {
    ($label:expr, $name:literal, $action:expr) => {
        key($label, $name, Kind::Other, || $action)
    };
}

const SECOND: Key = other!(
    Label::Icon(icons::SECOND),
    "Second functions",
    Command::Second
);
const PI: Key = other!(Label::Icon(icons::PI), "Pi", name("π"));
const E: Key = other!(Label::Icon(icons::E), "Euler's number", name("e"));
const ABSOLUTE: Key = other!(
    Label::Icon(icons::ABSOLUTE),
    "Absolute value",
    edit(Edit::Call("abs"))
);
const EXPONENT: Key = other!(Label::Text("exp"), "Exponent", edit(Edit::Exponent));
const MOD: Key = other!(Label::Text("mod"), "Remainder", edit(Edit::CallWith("mod")));
const OPEN: Key = other!(Label::Text("("), "Open bracket", edit(Edit::Open));
const CLOSE: Key = other!(Label::Text(")"), "Close bracket", edit(Edit::Close));
const FACTORIAL: Key = other!(Label::Icon(icons::FACTORIAL), "Factorial", insert("!"));
const POWER: Key = other!(Label::Icon(icons::POWER), "Power", insert("^"));
const TEN_POWER: Key = other!(
    Label::Icon(icons::TEN_POWER),
    "Ten to a power",
    name("10^(")
);
const LOG: Key = other!(Label::Text("log"), "Logarithm", edit(Edit::Call("log")));
const LN: Key = other!(
    Label::Text("ln"),
    "Natural logarithm",
    edit(Edit::Call("ln"))
);

/// The keys of the scientific mode, row by row.
pub const SCIENTIFIC: [[Key; 5]; 7] = [
    [SECOND, PI, E, CLEAR, BACKSPACE],
    [SQUARE, RECIPROCAL, ABSOLUTE, EXPONENT, MOD],
    [ROOT, OPEN, CLOSE, FACTORIAL, DIVIDE],
    [POWER, digit!("7"), digit!("8"), digit!("9"), MULTIPLY],
    [TEN_POWER, digit!("4"), digit!("5"), digit!("6"), SUBTRACT],
    [LOG, digit!("1"), digit!("2"), digit!("3"), ADD],
    [LN, NEGATE, digit!("0"), POINT, EQUALS],
];

macro_rules! letter {
    ($text:literal, $name:literal) => {
        key(Label::Text($text), $name, Kind::Digit, || insert($text))
    };
}

const SHIFT_LEFT: Key = other!(Label::Text("<<"), "Shift left", insert("<<"));
const SHIFT_RIGHT: Key = other!(Label::Text(">>"), "Shift right", insert(">>"));
const REMAINDER: Key = other!(Label::Icon(icons::PERCENT), "Remainder", insert("%"));

/// The keys of the programmer mode, row by row.
pub const PROGRAMMER: [[Key; 5]; 6] = [
    [
        letter!("A", "Digit A"),
        SHIFT_LEFT,
        SHIFT_RIGHT,
        CLEAR,
        BACKSPACE,
    ],
    [letter!("B", "Digit B"), OPEN, CLOSE, REMAINDER, DIVIDE],
    [
        letter!("C", "Digit C"),
        digit!("7"),
        digit!("8"),
        digit!("9"),
        MULTIPLY,
    ],
    [
        letter!("D", "Digit D"),
        digit!("4"),
        digit!("5"),
        digit!("6"),
        SUBTRACT,
    ],
    [
        letter!("E", "Digit E"),
        digit!("1"),
        digit!("2"),
        digit!("3"),
        ADD,
    ],
    [letter!("F", "Digit F"), NEGATE, digit!("0"), POINT, EQUALS],
];

/// The keys of the converter, row by row.
pub const CONVERTER: [[Key; 5]; 4] = [
    [digit!("7"), digit!("8"), digit!("9"), BACKSPACE, CLEAR],
    [digit!("4"), digit!("5"), digit!("6"), MULTIPLY, DIVIDE],
    [digit!("1"), digit!("2"), digit!("3"), ADD, SUBTRACT],
    [digit!("0"), POINT, OPEN, CLOSE, EQUALS],
];

/// The keys of the graphing mode, row by row.
pub const GRAPHING: [[Key; 6]; 4] = [
    [
        other!(Label::Text("x"), "x", name("x")),
        digit!("7"),
        digit!("8"),
        digit!("9"),
        DIVIDE,
        OPEN,
    ],
    [
        other!(Label::Text("t"), "t", name("t")),
        digit!("4"),
        digit!("5"),
        digit!("6"),
        MULTIPLY,
        CLOSE,
    ],
    [
        other!(Label::Text("θ"), "Theta", name("θ")),
        digit!("1"),
        digit!("2"),
        digit!("3"),
        SUBTRACT,
        POWER,
    ],
    [
        PI,
        digit!("0"),
        POINT,
        other!(Label::Text(","), "Comma", insert(",")),
        ADD,
        ROOT,
    ],
];

/// Whether a key of the programmer mode can be used with a base.
pub fn is_in_base(key: &Key, base: Base) -> bool {
    match key.label {
        Label::Text(text) if key.kind == Kind::Digit => {
            let digit = text.chars().next().and_then(|digit| digit.to_digit(16));
            digit.is_some_and(|digit| digit < base.radix())
        }
        _ => true,
    }
}

/// Whether `key` is useful in the session's current input.
pub fn is_on(key: &Key, session: &Session) -> bool {
    is_on_at(key, session.open_brackets(), session.operand_has_decimal())
}

/// Whether `key` is useful at this line and cursor.
pub fn is_on_line(key: &Key, line: &Line, open: usize) -> bool {
    is_on_at(key, open, line.operand_has_decimal())
}

fn is_on_at(key: &Key, open: usize, has_decimal: bool) -> bool {
    if key.name == CLOSE.name {
        open > 0
    } else if key.name == POINT.name {
        !has_decimal
    } else {
        true
    }
}

/// The operators of the menus of the programmer mode: what is shown, the name, and what is typed.
pub type Operators = [(&'static str, &'static str, &'static str)];

/// Those that work on each bit.
pub const BITWISE: &Operators = &[
    ("AND", "AND", "&"),
    ("OR", "OR", "|"),
    ("NOT", "NOT", "~"),
    ("NAND", "NAND", " nand "),
    ("NOR", "NOR", " nor "),
    ("XOR", "XOR", "^"),
];

/// Those that move bits, besides the two on keys.
pub const SHIFTS: &Operators = &[
    ("Rotate left", "Rotate left", " rol "),
    ("Rotate right", "Rotate right", " ror "),
    (
        ">>>  fill with zeros",
        "Shift right, fill with zeros",
        ">>>",
    ),
];

/// Fills a menu with operators. Returns what was pressed.
pub fn operators(ui: &mut Ui, all: &Operators, columns: usize, colors: &Colors) -> Option<Command> {
    let mut command = None;
    let rows = all.len().div_ceil(columns);
    let size = vec2(216.0 / 3.0 * columns.max(2) as f32, 38.0 * rows as f32);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    for (index, (label, name, text)) in all.iter().enumerate() {
        let place = cell(rect, columns, rows, index % columns, index / columns);
        let button = Button::new(Label::Text(label), name);
        if button.show(ui, place, colors).clicked() {
            command = Some(insert(text));
            ui.close();
        }
    }
    command
}

/// What a key becomes after `2nd`.
pub fn second(key: &Key) -> Option<&'static Key> {
    const CUBE: Key = other!(Label::Icon(icons::CUBE), "Cube", edit(Edit::Cube));
    const CUBE_ROOT: Key = other!(
        Label::Icon(icons::CUBE_ROOT),
        "Cube root",
        edit(Edit::Call("cbrt"))
    );
    const NTH_ROOT: Key = other!(
        Label::Icon(icons::NTH_ROOT),
        "Any root",
        edit(Edit::CallWith("root"))
    );
    const TWO_POWER: Key = other!(Label::Icon(icons::TWO_POWER), "Two to a power", name("2^("));
    const LOG_BASE: Key = other!(
        Label::Icon(icons::LOG_BASE),
        "Logarithm to any base",
        edit(Edit::CallWith("log"))
    );
    const E_POWER: Key = other!(Label::Icon(icons::E_POWER), "Power of e", name("e^("));
    const PAIRS: [(Key, Key); 6] = [
        (SQUARE, CUBE),
        (ROOT, CUBE_ROOT),
        (POWER, NTH_ROOT),
        (TEN_POWER, TWO_POWER),
        (LOG, LOG_BASE),
        (LN, E_POWER),
    ];
    static SECONDS: [(Key, Key); 6] = PAIRS;
    let pair = SECONDS.iter().find(|(first, _)| first.name == key.name);
    pair.map(|(_, second)| second)
}

/// The functions of the trigonometry menu: plain, inverse, hyperbolic, and both.
const TRIGONOMETRY: [[(&str, bool); 6]; 4] = [
    [
        ("sin", true),
        ("cos", true),
        ("tan", true),
        ("sec", true),
        ("csc", true),
        ("cot", true),
    ],
    [
        ("asin", true),
        ("acos", true),
        ("atan", true),
        ("asec", false),
        ("acsc", false),
        ("acot", false),
    ],
    [
        ("sinh", true),
        ("cosh", true),
        ("tanh", true),
        ("sech", false),
        ("csch", false),
        ("coth", false),
    ],
    [
        ("asinh", true),
        ("acosh", true),
        ("atanh", true),
        ("asech", false),
        ("acsch", false),
        ("acoth", false),
    ],
];

/// Fills the trigonometry menu. Returns what was pressed.
pub fn trigonometry(
    ui: &mut Ui,
    is_inverse: bool,
    is_hyperbolic: bool,
    colors: &Colors,
) -> Option<Command> {
    let mut command = None;
    let (rect, _) = ui.allocate_exact_size(vec2(216.0, 114.0), Sense::hover());
    for (column, (name, is_on)) in [("Inverse", is_inverse), ("Hyperbolic", is_hyperbolic)]
        .into_iter()
        .enumerate()
    {
        let switch = Button::new(Label::Text(name), name).chosen(is_on);
        if switch
            .show(ui, cell(rect, 2, 3, column, 0), colors)
            .clicked()
        {
            command = Some(Command::Switch {
                is_inverse: is_inverse ^ (column == 0),
                is_hyperbolic: is_hyperbolic ^ (column == 1),
            });
        }
    }
    let names = TRIGONOMETRY[usize::from(is_inverse) + 2 * usize::from(is_hyperbolic)];
    for (i, (name, is_known)) in names.into_iter().enumerate() {
        let button = Button::new(Label::Text(name), name).on(is_known);
        if button
            .show(ui, cell(rect, 3, 3, i % 3, 1 + i / 3), colors)
            .clicked()
        {
            command = Some(edit(Edit::Call(name)));
            ui.close();
        }
    }
    command
}

/// Fills the menu of functions. Returns what was pressed.
pub fn functions(ui: &mut Ui, colors: &Colors) -> Option<Command> {
    let names = ["abs", "floor", "ceil", "sign", "gcd", "lcm", "Next value"];
    let mut command = None;
    let (rect, _) = ui.allocate_exact_size(vec2(216.0, 114.0), Sense::hover());
    for (i, name) in names.into_iter().enumerate() {
        let (label, place) = match i {
            // `mod`, `gcd` and others take two values.
            6 => (Label::Text(",  next value"), cell(rect, 1, 3, 0, 2)),
            _ => (Label::Text(name), cell(rect, 3, 3, i % 3, i / 3)),
        };
        if Button::new(label, name).show(ui, place, colors).clicked() {
            command = Some(match i {
                0..4 => edit(Edit::Call(name)),
                4..6 => edit(Edit::CallWith(name)),
                _ => insert(","),
            });
            ui.close();
        }
    }
    command
}

/// The memory keys.
pub(super) const MEMORY: [Key; 6] = [
    key(Label::Text("MC"), "Memory clear", Kind::Flat, || {
        memory_key(MemoryKey::Clear)
    }),
    key(Label::Text("MR"), "Memory recall", Kind::Flat, || {
        memory_key(MemoryKey::Recall(0))
    }),
    key(Label::Text("M+"), "Memory add", Kind::Flat, || {
        memory_key(MemoryKey::Add(0))
    }),
    key(Label::Text("M−"), "Memory subtract", Kind::Flat, || {
        memory_key(MemoryKey::Subtract(0))
    }),
    key(Label::Text("MS"), "Memory store", Kind::Flat, || {
        memory_key(MemoryKey::Store)
    }),
    key(Label::Menu("", "M"), "Memory list", Kind::Flat, || {
        Command::Open(Panel::Memory)
    }),
];

/// The part of `rect` for one key of a grid.
pub fn cell(rect: Rect, columns: usize, rows: usize, column: usize, row: usize) -> Rect {
    const GAP: f32 = 2.0;
    let size = vec2(
        (rect.width() + GAP) / columns as f32,
        (rect.height() + GAP) / rows as f32,
    );
    let corner = rect.min + vec2(column as f32 * size.x, row as f32 * size.y);
    // Whole points keep the edges sharp.
    let end = corner + size - vec2(GAP, GAP);
    Rect::from_min_max(corner.round(), end.round())
}

/// Divides an area into a Fluent-style D-pad, in left, up, down, right order.
pub(super) fn dpad(rect: Rect) -> [Rect; 4] {
    let side = (0.31 * rect.width()).round();
    let middle = rect.shrink2(vec2(side + 2.0, 0.0));
    [
        rect.with_max_x(rect.left() + side),
        cell(middle, 1, 2, 0, 0),
        cell(middle, 1, 2, 0, 1),
        rect.with_min_x(rect.right() - side),
    ]
}

/// Draws a grid of keys. Returns what was pressed. Keys that are not `on` are dimmed. The key that
/// opens a bracket shows how many are `open`.
pub fn grid<const N: usize>(
    ui: &mut Ui,
    rect: Rect,
    rows: &[[Key; N]],
    is_second: bool,
    is_on: impl Fn(&Key) -> bool,
    open: usize,
    colors: &Colors,
) -> Option<Command> {
    let mut command = None;
    let height = cell(rect, N, rows.len(), 0, 0).height();
    let size = (height * 0.38).clamp(14.0, 24.0).round();
    for (row, keys) in rows.iter().enumerate() {
        for (column, key) in keys.iter().enumerate() {
            let place = cell(rect, N, rows.len(), column, row);
            let other = if is_second { second(key) } else { None };
            let key = other.unwrap_or(key);
            let mut button = Button::of(key).size(size).on(is_on(key));
            if key.name == SECOND.name {
                button = button.chosen(is_second);
            }
            if button.show(ui, place, colors).clicked() {
                command = Some((key.action)());
            }
            if key.name == OPEN.name && open > 0 {
                count(ui, place, open, colors);
            }
        }
    }
    command
}

/// Draws a small number in the upper right corner of a key.
fn count(ui: &Ui, key: Rect, number: usize, colors: &Colors) {
    let font = fonts::text((0.3 * key.height()).clamp(11.0, 15.0).round());
    let corner = key.right_top() + vec2(-5.0, 2.0);
    let painter = ui.painter();
    painter.text(corner, Align2::RIGHT_TOP, number, font, colors.text);
}

/// Draws the memory keys. Returns what was pressed.
pub fn memory(ui: &mut Ui, rect: Rect, session: &Session, colors: &Colors) -> Option<Command> {
    let mut command = None;
    for (column, key) in MEMORY.iter().enumerate() {
        let place = cell(rect, MEMORY.len(), 1, column, 0);
        let is_on = column > 1 || !session.memory().is_empty();
        if Button::of(key)
            .size(13.0)
            .on(is_on)
            .show(ui, place, colors)
            .clicked()
        {
            command = Some((key.action)());
        }
    }
    command
}

/// Anything that can be pressed.
#[derive(Clone, Copy)]
pub struct Button<'a> {
    label: Label<'a>,
    name: &'a str,
    kind: Kind,
    size: f32,
    is_on: bool,
    is_chosen: Option<bool>,
    id: Option<&'a str>,
    /// Small labels at the top. The large one is lower then.
    corners: Option<[Corner<'a>; 2]>,
    /// The size of their text.
    corner_size: f32,
    /// A color for the box, and whether it is filled with it.
    tint: Option<(Color32, bool)>,
    /// The color of the label.
    color: Option<Color32>,
    is_strong: bool,
    /// Whether it is down, if that is not up to the pointer.
    is_down: Option<bool>,
    can_focus: bool,
}

/// A small label and its color.
pub type Corner<'a> = Option<(Label<'a>, Color32)>;

impl<'a> Button<'a> {
    /// A button without a box.
    pub fn new(label: Label<'a>, name: &'a str) -> Self {
        Self {
            label,
            name,
            kind: Kind::Flat,
            size: 15.0,
            is_on: true,
            is_chosen: None,
            id: None,
            corners: None,
            corner_size: 9.0,
            tint: None,
            color: None,
            is_strong: false,
            is_down: None,
            can_focus: true,
        }
    }

    pub(super) fn of(key: &Key) -> Self {
        Self {
            kind: key.kind,
            ..Self::new(key.label, key.name)
        }
    }

    /// Leaves the focus where it is, also when it is pressed.
    pub fn without_focus(self) -> Self {
        Self {
            can_focus: false,
            ..self
        }
    }

    /// Gives it a box.
    pub fn boxed(self) -> Self {
        Self {
            kind: Kind::Digit,
            ..self
        }
    }

    /// Sets the size of the text.
    pub fn size(self, size: f32) -> Self {
        Self { size, ..self }
    }

    /// Keeps the focus on it while its name changes.
    pub fn id(self, id: &'a str) -> Self {
        Self {
            id: Some(id),
            ..self
        }
    }

    /// Makes it one of several choices, without a box.
    pub fn marked(self, is_chosen: bool) -> Self {
        Self {
            is_chosen: Some(is_chosen),
            ..self
        }
    }

    /// Sets whether it can be pressed.
    pub fn on(self, is_on: bool) -> Self {
        Self { is_on, ..self }
    }

    /// Makes it one of several choices.
    pub fn chosen(self, is_chosen: bool) -> Self {
        Self {
            kind: if is_chosen { Kind::Accent } else { Kind::Other },
            is_chosen: Some(is_chosen),
            ..self
        }
    }

    /// Sets how it looks.
    pub fn kind(self, kind: Kind) -> Self {
        Self { kind, ..self }
    }

    /// Adds small labels at the left and the right.
    pub fn corners(self, left: Corner<'a>, right: Corner<'a>, size: f32) -> Self {
        Self {
            corners: Some([left, right]),
            corner_size: size,
            ..self
        }
    }

    /// Gives it a border in a color. While it is active, it is filled with that.
    pub fn tint(self, color: Color32, is_active: bool) -> Self {
        Self {
            tint: Some((color, is_active)),
            color: Some(color),
            is_chosen: Some(is_active),
            ..self
        }
    }

    /// Sets the color of its label.
    pub fn colored(self, color: Color32) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }

    /// Makes its text bolder.
    pub fn strong(self, is_strong: bool) -> Self {
        Self { is_strong, ..self }
    }

    /// Sets whether it is down, in place of the pointer.
    pub fn down(self, is_down: bool) -> Self {
        Self {
            is_down: Some(is_down),
            ..self
        }
    }

    /// Draws it.
    pub fn show(mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Response {
        let sense = if self.is_on && !self.can_focus {
            Sense::CLICK
        } else if self.is_on {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(
            rect,
            ui.scope_id().with(self.id.unwrap_or(self.name)),
            sense,
        );
        response.widget_info(|| match self.is_chosen {
            Some(is_chosen) => WidgetInfo::selected(Role::Button, self.is_on, is_chosen, self.name),
            None => WidgetInfo::labeled(Role::Button, self.is_on, self.name),
        });
        if response.gained_focus() {
            response.scroll_to_me(None);
        }
        let ctx = ui.ctx();
        let is_hovered = self.is_on && response.hovered();
        let hover = ctx.animate_bool_with_time(response.id.with("hover"), is_hovered, 0.08);
        let is_down = self.is_down;
        let is_down = is_down.unwrap_or_else(|| response.is_pointer_button_down_on());
        let down = ctx.animate_bool_with_time(response.id.with("down"), is_down, 0.05);
        let (fill, text) = match self.kind {
            Kind::Digit => (colors.digit, colors.text),
            Kind::Other => (colors.other, colors.text),
            Kind::Accent => (colors.accent, colors.on_accent),
            Kind::Flat => (colors.flat, colors.text),
        };
        let (fill, text) = match (self.tint, self.color) {
            (Some((color, true)), _) => (shades(color, colors.background), contrast(color)),
            (_, Some(color)) if self.kind != Kind::Accent => (fill, color),
            _ => (fill, text),
        };
        if self.kind == Kind::Accent || self.tint.is_some_and(|(_, is_active)| is_active) {
            // The colors of the small labels could not be read on it.
            for (_, color) in self.corners.iter_mut().flatten().flatten() {
                *color = text;
            }
        }
        let fill = (fill[0].lerp_to_gamma(fill[1], hover)).lerp_to_gamma(fill[2], down);
        let edge = match self.kind {
            _ if let Some((color, _)) = self.tint => Stroke::new(1.0, color),
            Kind::Flat => Stroke::NONE,
            _ => Stroke::new(1.0, colors.edge),
        };
        ui.painter().rect(rect, 4.0, fill, edge, StrokeKind::Inside);
        if response.has_focus() {
            let ring = Stroke::new(2.0, colors.text);
            let none = Color32::TRANSPARENT;
            ui.painter().rect(rect, 4.0, none, ring, StrokeKind::Inside);
        }
        let text = if self.is_on {
            text.gamma_multiply(1.0 - 0.3 * down)
        } else {
            colors.off
        };
        let Some(corners) = self.corners else {
            self.draw_label(ui, rect, text);
            return response;
        };
        // At the bottom, but letters such as p stay off the edge if there is room.
        let bottom = rect.bottom() - if rect.height() < 27.0 { 0.0 } else { 1.0 };
        // On a high key, it is nearer to the middle.
        let bottom = bottom - (0.5 * (rect.height() - 44.0)).max(0.0);
        let below = rect.with_max_y(bottom);
        let below = below.with_min_y(bottom - 1.25 * self.size - 1.0);
        self.draw_label(ui, below, text);
        let room = rect.shrink2(vec2(4.0, 1.0));
        let galleys = |size: f32| {
            corners.map(|corner| {
                let (label, color) = corner?;
                let (text, font) = match label {
                    Label::Icon(icon) => (icon, fonts::icon(size)),
                    Label::Text(text) => (text, fonts::text(size)),
                    _ => return None,
                };
                Some(ui.painter().layout_no_wrap(text.into(), font, color))
            })
        };
        let mut both = galleys(self.corner_size);
        if let [Some(left), Some(right)] = &both {
            // On a narrow key, two words get smaller until they fit side by side.
            let part = (room.width() - 2.0) / (left.size().x + right.size().x);
            if part < 1.0 {
                both = galleys(part * self.corner_size);
            }
        }
        for (galley, align) in both.into_iter().zip([Align2::LEFT_TOP, Align2::RIGHT_TOP]) {
            if let Some(galley) = galley {
                let place = align.align_size_within_rect(galley.size(), room);
                // The color is in the text already.
                ui.painter().galley(place.min, galley, Color32::PLACEHOLDER);
            }
        }
        response
    }

    fn draw_label(&self, ui: &Ui, rect: Rect, color: Color32) {
        let painter = ui.painter();
        let font = if self.is_strong {
            fonts::semibold(self.size)
        } else {
            fonts::text(self.size)
        };
        let icon = |icon: &str, x: f32, size: f32| {
            // Icons are sharpest at odd sizes, on whole points.
            let size = (size / 2.0).round() * 2.0 + 1.0;
            let corner = pos2(x - size / 2.0, rect.center().y - size / 2.0).round();
            painter.text(corner, Align2::LEFT_TOP, icon, fonts::icon(size), color);
        };
        match self.label {
            Label::Text(text) => {
                painter.text(rect.center(), Align2::CENTER_CENTER, text, font, color);
            }
            Label::Icon(name) => icon(name, rect.center().x, self.size),
            Label::Menu(name, text) => {
                let galley = painter.layout_no_wrap(text.into(), font, color);
                let before = if name.is_empty() {
                    0.0
                } else {
                    self.size + 6.0
                };
                let after = 3.0 + 0.7 * self.size;
                let size = galley.size();
                let left = rect.center().x - (before + size.x + after) / 2.0;
                icon(name, left + self.size / 2.0, self.size);
                let corner = pos2(left + before, rect.center().y - size.y / 2.0);
                painter.galley(corner, galley, color);
                let end = left + before + size.x + after;
                icon(icons::CHEVRON_DOWN, end - 0.35 * self.size, 0.7 * self.size);
            }
            Label::Item(name, text) => {
                icon(name, rect.left() + 20.0, self.size);
                let place = pos2(rect.left() + 40.0, rect.center().y);
                painter.text(place, Align2::LEFT_CENTER, text, font, color);
            }
            Label::Swatch([r, g, b]) => {
                let fill = Color32::from_rgb(r, g, b);
                painter.rect_filled(rect.shrink(5.0), 3.0, fill);
            }
        }
    }
}
