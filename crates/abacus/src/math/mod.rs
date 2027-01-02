//! Drawing answers as math, with real fractions and roots.
//!
//! The layout follows the text of the answer, so what is drawn is also what gets copied.

#[cfg(test)]
mod tests;

use abacus_cas::{Builtin, Constant, ProductOp, Rational, Sign, Typed, TypedView};

/// Tells how wide a text is at a size.
pub type Width<'a> = &'a dyn Fn(&str, f32) -> f32;

/// Math as things to draw. Positions count from the top left corner.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// The width and height.
    pub size: (f32, f32),
    /// What to draw.
    pub items: Vec<Item>,
}

/// A thing to draw.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A piece of text.
    Text {
        /// The text.
        text: String,
        /// The left side.
        x: f32,
        /// The baseline.
        y: f32,
        /// The text size.
        size: f32,
    },
    /// A line through some points.
    Line {
        /// The points.
        points: Vec<(f32, f32)>,
        /// How thick the line is.
        width: f32,
    },
}

// These are parts of the text size.
/// How far digits and capitals rise.
const ASCENT: f32 = 0.74;
/// How far brackets and some letters go down.
const DESCENT: f32 = 0.2;
/// The height of minus signs and fraction bars above the baseline.
const AXIS: f32 = 0.29;
const LINE: f32 = 0.065;
/// The space around `+`.
const SPACE: f32 = 0.22;
/// The space between names that are multiplied.
const THIN_SPACE: f32 = 0.12;
const FRACTION: f32 = 0.85;
const POWER: f32 = 0.65;
const SMALLEST: f32 = 0.55;

/// Arranges an answer at a text size. Nothing gets smaller than 55% of it.
pub fn layout(typed: &Typed, size: f32, width: Width<'_>) -> Layout {
    let drawing = Drawing {
        width,
        smallest: size * SMALLEST,
    };
    let part = drawing.draw(typed, size);
    let (ascent, descent) = (part.ascent, part.descent);
    let mut items = part.items;
    shift(&mut items, 0.0, ascent);
    Layout {
        size: (part.width, ascent + descent),
        items,
    }
}

/// Puts commas between groups of three digits, and uses a real minus sign.
pub fn group_digits(number: &str) -> String {
    let (sign, number) = match number.strip_prefix('-') {
        Some(rest) => ("−", rest),
        None => ("", number),
    };
    let digits = number.find(|c: char| !c.is_ascii_digit());
    let (whole, rest) = number.split_at(digits.unwrap_or(number.len()));
    let mut grouped = String::from(sign);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped + &rest.replace('-', "−")
}

/// Writes a number in less room, if `fits` says that it needs to. Digits that are left out leave a
/// `…`. If whole digits have no room, or if hardly any digit would be left, it gets an exponent.
pub fn shorten(number: &str, fits: impl Fn(&str) -> bool) -> String {
    let full = group_digits(number);
    if fits(&full) {
        return full;
    }
    let is_rounded = number.contains('…');
    let number = number.replace('…', "");
    let (sign, number) = match number.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", number.as_str()),
    };
    let (digits, exponent) = number.split_once('e').unwrap_or((number, "0"));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let all = format!("{whole}{fraction}");
    let leading = all.len() - all.trim_start_matches('0').len();
    if exponent == "0" {
        for count in (1..fraction.len()).rev() {
            if whole.len() + count < leading + 4 {
                break;
            }
            let short = group_digits(&format!("{sign}{whole}.{}…", &fraction[..count]));
            if fits(&short) {
                return short;
            }
        }
    }
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let exponent = exponent + whole.len() as i64 - 1 - leading as i64;
    let digits = all.trim_matches('0');
    let write = |count: usize| {
        let (first, rest) = digits[..count].split_at(1);
        let point = if rest.is_empty() { "" } else { "." };
        let is_cut = is_rounded || count < digits.len();
        let mark = if is_cut { "…" } else { "" };
        group_digits(&format!("{sign}{first}{point}{rest}{mark}e{exponent}"))
    };
    let mut lengths = (1..=digits.len()).rev().map(write);
    let shortest = if digits.is_empty() { full } else { write(1) };
    lengths.find(|short| fits(short)).unwrap_or(shortest)
}

/// Something drawn around a baseline at height 0, starting at the left at 0.
#[derive(Default)]
struct Part {
    width: f32,
    ascent: f32,
    descent: f32,
    items: Vec<Item>,
}

fn shift(items: &mut [Item], right: f32, down: f32) {
    for item in items {
        match item {
            Item::Text { x, y, .. } => {
                *x += right;
                *y += down;
            }
            Item::Line { points, .. } => {
                for (x, y) in points {
                    *x += right;
                    *y += down;
                }
            }
        }
    }
}

impl Part {
    /// Adds another part, with its left side at `x` and its baseline `up` above this one.
    fn place(&mut self, mut part: Self, x: f32, up: f32) {
        shift(&mut part.items, x, -up);
        self.width = self.width.max(x + part.width);
        self.ascent = self.ascent.max(part.ascent + up);
        self.descent = self.descent.max(part.descent - up);
        self.items.append(&mut part.items);
    }

    /// Adds another part at the right.
    fn push(&mut self, part: Self) {
        self.place(part, self.width, 0.0);
    }

    fn space(&mut self, width: f32) {
        self.width += width;
    }

    fn line(&mut self, points: Vec<(f32, f32)>, width: f32) {
        self.items.push(Item::Line { points, width });
    }
}

struct Drawing<'a> {
    width: Width<'a>,
    smallest: f32,
}

/// What is inside brackets, or the thing itself.
fn inside(typed: &Typed) -> &Typed {
    match typed.view() {
        TypedView::Group(inner) => inner,
        _ => typed,
    }
}

/// The 3 in an exponent of `1/3`.
fn root_degree(exponent: &Typed) -> Option<&Rational> {
    let TypedView::Product(factors) = inside(exponent).view() else {
        return None;
    };
    match factors.as_slice() {
        [(ProductOp::Times, one), (ProductOp::Divide, degree)] => {
            match (one.view(), degree.view()) {
                (TypedView::Number(one), TypedView::Number(degree)) if one.is_one() => Some(degree),
                _ => None,
            }
        }
        _ => None,
    }
}

fn starts_with_digit(typed: &Typed) -> bool {
    match typed.view() {
        TypedView::Number(_) => true,
        TypedView::Factorial(inner) | TypedView::Percent(inner) => starts_with_digit(inner),
        TypedView::Power(base, exponent) => {
            root_degree(exponent).is_none() && starts_with_digit(base)
        }
        _ => false,
    }
}

impl Drawing<'_> {
    fn smaller(&self, size: f32, part: f32) -> f32 {
        (size * part).max(self.smallest)
    }

    fn text(&self, text: &str, size: f32) -> Part {
        let goes_down = text.contains(['(', ')', ',', 'g', 'j', 'p', 'q', 'y', '_']);
        Part {
            width: (self.width)(text, size),
            ascent: ASCENT * size,
            descent: if goes_down {
                DESCENT * size
            } else {
                0.02 * size
            },
            items: vec![Item::Text {
                text: text.into(),
                x: 0.0,
                y: 0.0,
                size,
            }],
        }
    }

    fn draw(&self, typed: &Typed, size: f32) -> Part {
        match typed.view() {
            TypedView::Number(value) => self.number(value, size),
            TypedView::Constant(Constant::Pi) => self.text("π", size),
            TypedView::Constant(Constant::E) => self.text("e", size),
            TypedView::Variable(name) => self.text(name, size),
            TypedView::Group(inner) => self.brackets(self.draw(inner, size), size),
            TypedView::Negate(inner) => self.negate(self.draw(inner, size), size),
            TypedView::Sum(terms) => self.sum(terms, size),
            TypedView::Product(factors) => self.product(factors, size),
            TypedView::Power(base, exponent) => match root_degree(exponent) {
                Some(degree) => self.root(self.draw(inside(base), size), degree, size),
                None => self.power(base, exponent, size),
            },
            TypedView::Factorial(inner) => self.followed_by(inner, "!", size),
            TypedView::Percent(inner) => self.followed_by(inner, "%", size),
            TypedView::Call(function, args) => self.call(*function, args, size),
            TypedView::Apply(name, args) => self.named(name, args, size),
        }
    }

    fn number(&self, value: &Rational, size: f32) -> Part {
        self.text(&group_digits(&value.to_string()), size)
    }

    fn followed_by(&self, inner: &Typed, sign: &str, size: f32) -> Part {
        let mut part = self.draw(inner, size);
        part.push(self.text(sign, size));
        part
    }

    fn negate(&self, inner: Part, size: f32) -> Part {
        let mut part = self.text("−", size);
        part.push(inner);
        part
    }

    fn sum(&self, terms: &[(Sign, Typed)], size: f32) -> Part {
        let mut part = Part::default();
        for (index, (sign, term)) in terms.iter().enumerate() {
            let sign = match sign {
                Sign::Plus => "+",
                Sign::Minus => "−",
            };
            if index > 0 {
                part.space(SPACE * size);
                part.push(self.text(sign, size));
                part.space(SPACE * size);
            }
            part.push(self.draw(term, size));
        }
        part
    }

    fn product(&self, factors: &[(ProductOp, Typed)], size: f32) -> Part {
        // `-x/3` is drawn with its minus sign beside the bar.
        let mut above = Vec::new();
        let mut below = Vec::new();
        let mut is_negative = false;
        for (index, (operator, factor)) in factors.iter().enumerate() {
            let factor = match factor.view() {
                TypedView::Negate(inner) if index == 0 => {
                    is_negative = true;
                    inner
                }
                _ => factor,
            };
            match operator {
                ProductOp::Times => above.push(factor),
                ProductOp::Divide => below.push(factor),
            }
        }
        let part = if below.is_empty() {
            self.multiplied(&above, size)
        } else {
            let small = self.smaller(size, FRACTION);
            let above = self.multiplied(&above, small);
            self.fraction(above, self.multiplied(&below, small), size)
        };
        if is_negative {
            self.negate(part, size)
        } else {
            part
        }
    }

    fn multiplied(&self, factors: &[&Typed], size: f32) -> Part {
        if let [only] = factors {
            return self.draw(inside(only), size);
        }
        let mut part = Part::default();
        let mut previous: Option<&Typed> = None;
        for factor in factors {
            let is_number = |typed: &Typed| matches!(typed.view(), TypedView::Number(_));
            let is_group = matches!(factor.view(), TypedView::Group(_));
            match previous {
                None => {}
                Some(_) if starts_with_digit(factor) => {
                    part.space(SPACE * size);
                    part.push(self.text("×", size));
                    part.space(SPACE * size);
                }
                // `x(y + 1)` would look like a function.
                Some(before) if is_group && matches!(before.view(), TypedView::Variable(_)) => {
                    part.space(THIN_SPACE * size);
                    part.push(self.text("·", size));
                    part.space(THIN_SPACE * size);
                }
                Some(before) if is_number(before) => part.space(0.04 * size),
                Some(_) => part.space(THIN_SPACE * size),
            }
            part.push(self.draw(factor, size));
            previous = Some(factor);
        }
        part
    }

    fn fraction(&self, above: Part, below: Part, size: f32) -> Part {
        let (axis, line, gap) = (AXIS * size, LINE * size, 0.13 * size);
        let side = 0.08 * size;
        let bar = above.width.max(below.width) + 2.0 * side;
        let mut part = Part::default();
        part.space(side);
        let left = side + (bar - above.width) / 2.0;
        let up = axis + line / 2.0 + gap + above.descent;
        part.place(above, left, up);
        let left = side + (bar - below.width) / 2.0;
        let down = below.ascent + gap + line / 2.0 - axis;
        part.place(below, left, -down);
        part.line(vec![(side, -axis), (side + bar, -axis)], line);
        part.width = bar + 2.0 * side;
        part
    }

    fn power(&self, base: &Typed, exponent: &Typed, size: f32) -> Part {
        let mut part = self.draw(base, size);
        let exponent = self.draw(inside(exponent), self.smaller(size, POWER));
        // Its lowest point is a little above the middle of what it stands on.
        let up = (part.ascent - 0.32 * size) + exponent.descent;
        part.place(exponent, part.width + 0.04 * size, up);
        part
    }

    fn root(&self, inner: Part, degree: &Rational, size: f32) -> Part {
        let line = LINE * size;
        let top = inner.ascent.max(ASCENT * size) + 0.12 * size + line / 2.0;
        let bottom = inner.descent.max(0.02 * size) - line / 2.0;
        let mut part = Part::default();
        if degree.to_i64() != Some(2) {
            let index = self.number(degree, self.smaller(size, SMALLEST));
            // It sits in the bend of the hook.
            let up = 0.42 * size;
            part.place(index, 0.0, up);
            part.space(-0.16 * size);
            part.width = part.width.max(0.0);
        }
        let left = part.width;
        let hook = [(0.02, 0.24), (0.12, 0.3)].map(|(x, y)| (left + x * size, -y * size));
        let bend = (left + 0.27 * size, bottom);
        let start = left + 0.46 * size;
        let end = start + inner.width + 0.12 * size;
        part.place(inner, start + 0.06 * size, 0.0);
        part.line(
            vec![hook[0], hook[1], bend, (start, -top), (end, -top)],
            line,
        );
        part.ascent = part.ascent.max(top + line / 2.0);
        part.descent = part.descent.max(bottom + line / 2.0);
        part.width = end + 0.06 * size;
        part
    }

    fn call(&self, function: Builtin, args: &[Typed], size: f32) -> Part {
        let first = |size| {
            args.first()
                .map(|arg| self.draw(arg, size))
                .unwrap_or_default()
        };
        let square = |top, bottom| self.between(first(size), Bracket::Square { top, bottom }, size);
        match (function, args) {
            (Builtin::Sqrt, _) => self.root(first(size), &Rational::from(2), size),
            (Builtin::Cbrt, _) => self.root(first(size), &Rational::from(3), size),
            (Builtin::Root, [_, degree]) if let TypedView::Number(degree) = degree.view() => {
                self.root(first(size), degree, size)
            }
            (Builtin::Abs, _) => square(false, false),
            (Builtin::Floor, _) => square(false, true),
            (Builtin::Ceil, _) => square(true, false),
            _ => self.named(function.name(), args, size),
        }
    }

    /// Draws a function as its name and brackets.
    fn named(&self, name: &str, args: &[Typed], size: f32) -> Part {
        let mut inner = Part::default();
        for (index, arg) in args.iter().enumerate() {
            if index > 0 {
                inner.push(self.text(",", size));
                inner.space(SPACE * size);
            }
            inner.push(self.draw(arg, size));
        }
        let mut part = self.text(name, size);
        part.push(self.brackets(inner, size));
        part
    }

    fn brackets(&self, inner: Part, size: f32) -> Part {
        if inner.ascent <= (ASCENT + 0.12) * size && inner.descent <= (DESCENT + 0.02) * size {
            let mut part = self.text("(", size);
            part.push(inner);
            part.push(self.text(")", size));
            return part;
        }
        self.between(inner, Bracket::Round, size)
    }

    /// Draws a pair of brackets as tall as what they hold.
    fn between(&self, inner: Part, bracket: Bracket, size: f32) -> Part {
        let line = LINE * size;
        let top = inner.ascent.max(ASCENT * size) + 0.06 * size;
        let bottom = inner.descent.max(0.06 * size) + 0.04 * size;
        let height = top + bottom;
        let (gap, depth) = match bracket {
            Bracket::Round => (0.06 * size, (0.08 * height).clamp(0.2 * size, 0.4 * size)),
            Bracket::Square { .. } => (0.12 * size, 0.2 * size),
        };
        let shape = |outer: f32, inward: f32| -> Vec<(f32, f32)> {
            let tip = outer + inward * depth;
            match bracket {
                Bracket::Round => {
                    let steps = (0..=12).map(|step| step as f32 / 12.0);
                    steps
                        .map(|t| {
                            // Flat in the middle, and bent toward the ends.
                            let bend = (2.0 * t - 1.0).abs().powf(2.2);
                            (outer + inward * depth * bend, -top + height * t)
                        })
                        .collect()
                }
                Bracket::Square {
                    top: up,
                    bottom: down,
                } => {
                    let mut points = vec![(outer, -top), (outer, bottom)];
                    if up {
                        points.insert(0, (tip, -top));
                    }
                    if down {
                        points.push((tip, bottom));
                    }
                    points
                }
            }
        };
        let left = line + 0.04 * size;
        let inner_left = match bracket {
            Bracket::Round => left + depth + gap,
            Bracket::Square { .. } => left + gap + line,
        };
        let right = 2.0 * inner_left + inner.width - left;
        let mut part = Part::default();
        part.line(shape(left, 1.0), line);
        part.place(inner, inner_left, 0.0);
        part.line(shape(right, -1.0), line);
        part.ascent = top + line / 2.0;
        part.descent = bottom + line / 2.0;
        part.width = right + left + 0.04 * size;
        part
    }
}

#[derive(Clone, Copy)]
enum Bracket {
    Round,
    /// Straight, with feet at the top or bottom.
    Square {
        top: bool,
        bottom: bool,
    },
}
