//! The line that is being typed.

use super::{Mistake, bases};
use abacus_cas::{Builtin, Constant, Radix};
use std::ops::Range;

/// A line of text with a cursor. The text between `anchor` and `cursor` is selected. Both are
/// positions in bytes, always between two characters.
#[derive(Clone, Debug, Default)]
pub struct Line {
    text: String,
    anchor: usize,
    cursor: usize,
    /// Whether the last edit was [`Edit::Select`].
    is_moved: bool,
    /// What the letters before the cursor replaced, which a completed function goes around.
    replaced: Option<Replaced>,
}

/// A part of a line that the user selected, and then typed letters over.
#[derive(Clone, Debug)]
struct Replaced {
    /// The line before that.
    text: String,
    range: Range<usize>,
}

impl Replaced {
    /// Where the letters are in the new line, if nothing else has changed.
    fn letters(&self, line: &str) -> Option<Range<usize>> {
        let (before, after) = (&self.text[..self.range.start], &self.text[self.range.end..]);
        let letters = line.strip_prefix(before)?.strip_suffix(after)?;
        let is_word = letters.starts_with(|c: char| c.is_ascii_alphabetic())
            && letters
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_');
        is_word.then(|| before.len()..before.len() + letters.len())
    }
}

impl PartialEq for Line {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.selection() == other.selection()
    }
}

impl Eq for Line {}

/// A change to a [`Line`]. All but the last two replace what is selected, or act on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Types text. Line breaks and tabs become spaces.
    Insert(String),
    /// Types a name, with `×` in between if it would join a name or number before it.
    Name(String),
    /// Types an opening bracket, or puts brackets around what the user selected.
    Open,
    /// Types a closing bracket, if one is open. Pasted text is inserted instead, and stays as it is.
    Close,
    /// Puts a function around the selection, or around the item before the cursor. Without one, it
    /// types the name and an opening bracket.
    Call(&'static str),
    /// The same for a function of two values, which takes the item before the cursor as the first.
    CallWith(&'static str),
    /// Puts a constant or a function in place of the letters before the cursor. A function gets its
    /// bracket, around the number, name, function call, bracket or root that follows.
    Complete(&'static str),
    /// The same for a name of the user, which takes as many values. A variable takes none.
    CompleteOwn {
        /// The name.
        name: String,
        /// How many values it takes.
        takes: usize,
    },
    /// Puts a function of the user around the selection or the item before the cursor.
    CallOwn {
        /// The name.
        name: String,
        /// How many values it takes.
        takes: usize,
    },
    /// Squares the item before the cursor.
    Square,
    /// Cubes the item before the cursor.
    Cube,
    /// Turns the item before the cursor into one divided by it.
    Reciprocal,
    /// Changes the sign of the item before the cursor.
    Negate,
    /// Starts the exponent of the number before the cursor, as in `2e3`.
    Exponent,
    /// Removes the character before the cursor.
    Backspace,
    /// Removes the character after the cursor.
    Delete,
    /// Removes the item before the cursor.
    ClearEntry,
    /// Removes everything.
    Clear,
    /// Moves the cursor.
    Select {
        /// Where the selection starts.
        anchor: usize,
        /// Where the cursor goes.
        cursor: usize,
    },
    /// Replaces the whole line.
    Write {
        /// The new text.
        text: String,
        /// Where the selection starts.
        anchor: usize,
        /// Where the cursor goes.
        cursor: usize,
    },
}

impl Edit {
    /// Whether this types nothing but spaces.
    pub(super) fn is_space(&self) -> bool {
        matches!(self, Self::Insert(text) if text.trim().is_empty())
    }

    /// Whether this adds a closing bracket, and nothing else.
    fn is_closing(&self) -> bool {
        matches!(self, Self::Close) || matches!(self, Self::Insert(text) if text == ")")
    }
}

impl Line {
    /// A line with the cursor at its end.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.into(),
            anchor: text.len(),
            cursor: text.len(),
            is_moved: false,
            replaced: None,
        }
    }

    /// The text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the selection starts and where the cursor is. Either may be first.
    pub fn selection(&self) -> (usize, usize) {
        (self.anchor, self.cursor)
    }

    /// Whether the user selected something. The word that a phone composes is selected too, but not
    /// by the user.
    pub fn is_chosen(&self) -> bool {
        self.is_moved && self.anchor != self.cursor
    }

    /// The number, name, function call or pair of brackets at a place, or a single sign.
    pub fn item_at(&self, at: usize) -> Option<Range<usize>> {
        let tokens = tokens(&self.text);
        let after = tokens.partition_point(|(_, range)| range.start <= at);
        let Some((kind, touched)) = tokens.get(after.saturating_sub(1)) else {
            return self.word_at(at);
        };
        let first = match kind {
            Kind::Name | Kind::Root => Some(touched.start),
            Kind::Open => Some(touched.start),
            Kind::Close => {
                let mut closed = 0_usize;
                let open = tokens[..after].iter().rfind(|(kind, _)| {
                    match kind {
                        Kind::Close => closed += 1,
                        Kind::Open => closed = closed.saturating_sub(1),
                        _ => {}
                    }
                    closed == 0
                });
                open.map(|(_, range)| range.start)
            }
            _ => None,
        };
        let item = first.and_then(|start| {
            let (length, is_group) = item_at_start(&self.text[start..])?;
            let mut before = tokens.iter();
            let function = before.find(|(kind, range)| {
                is_group && matches!(kind, Kind::Name | Kind::Root) && range.end == start
            });
            Some(function.map_or(start, |(_, range)| range.start)..start + length)
        });
        Some(item.unwrap_or(touched.clone()))
    }

    /// The letters and digits at a place that stand together, or a single sign.
    pub fn word_at(&self, at: usize) -> Option<Range<usize>> {
        let at = self.text.floor_char_boundary(at);
        // Next to a space or the end, it is what stands before.
        let touched = self.text[at..]
            .chars()
            .next()
            .filter(|c| !c.is_whitespace());
        let end = at + touched.map_or(0, char::len_utf8);
        let before = self.text[..end].trim_end();
        let before = if before.is_empty() {
            &self.text
        } else {
            before
        };
        let (start, last) = before.char_indices().next_back()?;
        let is_part = |c: char| c.is_alphanumeric() || c == '_' || c == '.';
        if !is_part(last) {
            return Some(start..before.len());
        }
        let rest = &self.text[before.len()..];
        let start = before.trim_end_matches(is_part).len();
        Some(start..before.len() + count(rest, is_part))
    }

    /// How many brackets are open at the cursor, without those that are closed after it.
    pub fn open_brackets(&self) -> usize {
        let selected = self.selected();
        let open = open_brackets(&self.text[..selected.start]);
        open.saturating_sub(count_brackets(&self.text[selected.end..]).0)
    }

    /// Whether the number at the cursor already has a decimal point.
    pub fn operand_has_decimal(&self) -> bool {
        let selected = self.selected();
        let mut remaining = self.text.clone();
        remaining.replace_range(selected.clone(), "");
        let at = selected.start;
        tokens(&remaining).into_iter().any(|(kind, range)| {
            kind == Kind::Number
                && range.start <= at
                && at <= range.end
                && remaining[range].contains('.')
        })
    }

    /// The bracket that was just closed with this edit, with the function it belongs to.
    pub(super) fn closed_by(&self, edit: &Edit) -> Option<Range<usize>> {
        if !edit.is_closing() {
            return None;
        }
        let items = Items::before(self);
        let first = items.atom(items.tokens.len())?;
        Some(items.tokens[first].1.start..self.cursor)
    }

    /// The letters before the cursor that may become a name, if there are at least two. While a
    /// phone composes a word, it is selected, so the end of the selection counts as the cursor.
    pub fn letters(&self) -> Option<&str> {
        let end = self.selected().end;
        let name = self.name_ending_at(end).filter(|name| name.len() >= 2)?;
        let rest = &self.text[end..];
        let rest = &rest[..count(rest, |c| c.is_ascii_alphanumeric() || c == '_')];
        let is_inside = rest.starts_with(|c: char| !c.is_ascii_digit());
        // In `tasin(60)`, the `ta` was typed before a name that was there. `asin` is one name.
        let is_before = is_known(rest) && !is_known(&format!("{name}{rest}"));
        (!is_inside || is_before).then_some(name)
    }

    /// Whether the letters before the cursor belong to the end of a line such as `1000 to hex`.
    pub(super) fn is_after_to(&self) -> bool {
        let end = self.selected().end;
        let letters = self.letters().map_or(0, str::len);
        let before = &self.text[..end - letters];
        // A `to` that begins the line is a name of the user's own.
        let converts = bases::before_to(before).is_some_and(|end| !before[..end].trim().is_empty());
        self.text[end..].trim().is_empty() && converts
    }

    /// The name that ends at the cursor.
    pub(super) fn name_before(&self) -> Option<&str> {
        self.name_ending_at(self.selected().start)
    }

    fn name_ending_at(&self, end: usize) -> Option<&str> {
        let last = tokens(&self.text[..end]).pop();
        let (_, range) = last.filter(|(kind, range)| {
            matches!(kind, Kind::Name | Kind::Constant) && range.end == end
        })?;
        let name = &self.text[range];
        name.is_ascii().then_some(name)
    }

    /// A function's name as it has to be written there. `sin` after `e` would be another name.
    fn name_at(&self, name: &str, start: usize) -> String {
        let joins = name.is_ascii() && self.name_ending_at(start).is_some();
        let times = if joins { "×" } else { "" };
        format!("{times}{name}")
    }

    /// Whether the cursor is after a number and `e`, so that digits go into its exponent.
    pub(super) fn is_in_exponent(&self) -> bool {
        let before = &self.text[..self.selected().start];
        let number = before.strip_suffix('e').and_then(|text| tokens(text).pop());
        number.is_some_and(|(kind, range)| {
            matches!(kind, Kind::Number)
                && range.end + 1 == before.len()
                && !before[range].contains('e')
        })
    }

    fn selected(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    /// Changes the line.
    pub fn edit(&mut self, edit: &Edit) {
        let selected = self.selected();
        let is_chosen = self.is_chosen();
        // The text field of a phone writes the whole line, so only comparing shows what was typed.
        let is_select = matches!(edit, Edit::Select { .. });
        let replaced = self.replaced.take();
        let begun = (is_chosen && !is_select).then(|| Replaced {
            text: self.text.clone(),
            range: selected.clone(),
        });
        self.change(edit, selected, is_chosen, replaced.as_ref());
        self.is_moved = is_select;
        self.replaced = begun.or(replaced).filter(|replaced| {
            let letters = replaced.letters(&self.text);
            // At the end of a word, a phone moves the cursor behind it.
            let is_behind = letters.is_some_and(|letters| self.selected().end == letters.end);
            is_behind && !matches!(edit, Edit::Complete(_) | Edit::CompleteOwn { .. })
        });
    }

    fn change(
        &mut self,
        edit: &Edit,
        selected: Range<usize>,
        is_chosen: bool,
        replaced: Option<&Replaced>,
    ) {
        match edit {
            Edit::Open if is_chosen => self.wrap(selected, "(", ")"),
            Edit::Open => self.replace(selected, "("),
            // It would have no partner.
            Edit::Close if self.open_brackets() == 0 => {}
            Edit::Close => self.replace(selected, ")"),
            Edit::Insert(text) => self.replace(selected, &text.replace(['\r', '\n', '\t'], " ")),
            Edit::Name(name) => {
                let before = self.text[..selected.start].chars().next_back();
                let joins = before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                let times = if joins { "×" } else { "" };
                self.replace(selected, &format!("{times}{name}"));
                let after = self.text[self.cursor..].chars().next();
                let joins = after.is_some_and(|c| c.is_ascii_alphanumeric() || "_(".contains(c));
                if joins && name.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_') {
                    // `m1` before `5` would be another name, and before `(` a function.
                    self.text.insert(self.cursor, '×');
                }
            }
            Edit::Call(name) => self.call(name),
            Edit::CallWith(name) => self.call_with(name),
            Edit::CallOwn { name, takes } if *takes > 1 => self.call_with(name),
            Edit::CallOwn { name, .. } => self.call(name),
            Edit::Complete(name) => {
                let function = Builtin::ALL.iter().find(|one| one.name() == *name);
                let others = usize::from(is_base(name));
                let takes = function.map_or(others, |function| {
                    let takes_two = function.forms().iter().all(|form| form.contains(','));
                    if takes_two { 2 } else { 1 }
                });
                let takes = if self.is_after_to() { 0 } else { takes };
                self.complete(name, takes, replaced);
            }
            Edit::CompleteOwn { name, takes } => self.complete(name, *takes, replaced),
            Edit::Square => self.raise("^2"),
            Edit::Cube => self.raise("^3"),
            Edit::Reciprocal => self.raise("^(-1)"),
            Edit::Negate => self.negate(),
            Edit::Exponent => {
                let items = Items::before(self);
                if let Some(((Kind::Number, number), before)) = items.tokens.split_last()
                    && number.end == self.cursor
                    && !self.text[number.clone()].contains(['e', 'E'])
                    // There, it would be a digit.
                    && with_prefix(&self.text[number.clone()]).is_none()
                    && !is_after_base(before, &self.text)
                {
                    self.replace(self.cursor..self.cursor, "e");
                }
            }
            Edit::Backspace if selected.is_empty() => {
                let before = self.text[..self.cursor].chars().next_back();
                let start = self.cursor - before.map_or(0, char::len_utf8);
                self.replace(start..self.cursor, "");
            }
            Edit::Delete if selected.is_empty() => {
                let after = self.text[self.cursor..].chars().next();
                let end = self.cursor + after.map_or(0, char::len_utf8);
                self.replace(self.cursor..end, "");
            }
            Edit::Backspace | Edit::Delete => self.replace(selected, ""),
            Edit::ClearEntry if selected.is_empty() => {
                let items = Items::before(self);
                if let Some(first) = items.atom(items.tokens.len()) {
                    let first = first - usize::from(items.is_negated(first));
                    let start = items.tokens[first].1.start;
                    self.replace(start..items.end().max(self.cursor), "");
                }
            }
            Edit::ClearEntry => self.replace(selected, ""),
            Edit::Clear => *self = Self::default(),
            Edit::Select { anchor, cursor } => self.select(*anchor, *cursor),
            Edit::Write {
                text,
                anchor,
                cursor,
            } => {
                self.text.clone_from(text);
                self.select(*anchor, *cursor);
            }
        }
    }

    /// Moves the cursor to the nearest places between characters at or before those given.
    fn select(&mut self, anchor: usize, cursor: usize) {
        self.anchor = self.text.floor_char_boundary(anchor);
        self.cursor = self.text.floor_char_boundary(cursor);
    }

    /// Moves the cursor to what is wrong. Nothing is selected, or typing would remove it.
    pub(super) fn go_to(&mut self, mistake: &Mistake) {
        if let Some(span) = &mistake.span {
            self.select(span.end, span.end);
        }
    }

    /// Replaces part of the text. The cursor goes to the end of the new text, or stays with what
    /// follows it.
    fn replace(&mut self, range: Range<usize>, new: &str) {
        let end = range.start + new.len();
        let after = self.cursor.max(range.end) - range.end;
        self.text.replace_range(range, new);
        self.anchor = end + after;
        self.cursor = end + after;
    }

    fn wrap(&mut self, range: Range<usize>, before: &str, after: &str) {
        let new = format!("{before}{}{after}", &self.text[range.clone()]);
        self.replace(range, &new);
    }

    /// Puts brackets around the selection, so that it counts as one item.
    fn group_selection(&mut self) {
        let selected = self.selected();
        if !selected.is_empty() {
            self.wrap(selected, "(", ")");
        }
    }

    fn raise(&mut self, power: &str) {
        self.group_selection();
        if let Some((item, is_simple)) = Items::before(self).power() {
            let (before, after) = if is_simple { ("", "") } else { ("(", ")") };
            self.wrap(item, before, &format!("{after}{power}"));
        }
    }

    fn call(&mut self, name: &str) {
        let selected = self.selected();
        if !selected.is_empty() {
            let name = self.name_at(name, selected.start);
            self.wrap(selected, &format!("{name}("), ")");
            return;
        }
        let items = Items::before(self);
        // The name of a function is no value without its bracket.
        let is_function =
            matches!(items.tokens.last(), Some((Kind::Name, _))) && items.after == Some(Kind::Open);
        let Some((item, _)) = items.power().filter(|_| !is_function) else {
            let name = self.name_at(name, selected.start);
            self.replace(selected, &format!("{name}("));
            return;
        };
        let name = &self.name_at(name, item.start);
        if items.ends_with_group(item.start) {
            // It has its brackets already.
            self.wrap(item, name, "");
        } else {
            self.wrap(item, &format!("{name}("), ")");
        }
    }

    /// Puts a function of several values around the first one.
    fn call_with(&mut self, name: &str) {
        let selected = self.selected();
        let start = |line: &Self, at| format!("{}(", line.name_at(name, at));
        if !selected.is_empty() {
            self.wrap(selected.clone(), &start(self, selected.start), ",");
        } else if let Some((item, _)) = Items::before(self).power() {
            self.wrap(item.clone(), &start(self, item.start), ",");
        } else {
            self.replace(selected.clone(), &start(self, selected.start));
        }
    }

    fn complete(&mut self, name: &str, takes: usize, replaced: Option<&Replaced>) {
        let Some(letters) = self.letters().map(str::len) else {
            return;
        };
        let end = self.selected().end;
        let range = end - letters..end;
        // From here on, the cursor is after what was replaced.
        self.select(end, end);
        if takes == 0 {
            let joins =
                self.text[end..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '(');
            let times = if joins { "×" } else { "" };
            self.replace(range, &format!("{name}{times}"));
            return;
        }
        let takes_two = takes > 1;
        let close = if takes_two { ',' } else { ')' };
        let replaced =
            replaced.filter(|replaced| replaced.letters(&self.text) == Some(range.clone()));
        if let Some(Replaced { text, range: old }) = replaced {
            let item = &text[old.clone()];
            // It may have its brackets already, and both values.
            let new = match item_at_start(item) {
                Some((length, true))
                    if length == item.len() && (!takes_two || has_two_values(item)) =>
                {
                    format!("{name}{item}")
                }
                _ => format!("{name}({item}{close}"),
            };
            self.replace(range, &new);
            return;
        }
        let rest = self.text[end..].trim_start();
        if rest.starts_with('(') || item_at_start(rest).is_some() {
            let spaces = self.text.len() - end - rest.len();
            self.text.replace_range(end..end + spaces, "");
        }
        match item_at_start(&self.text[end..]) {
            // It has its brackets already.
            Some((length, true)) => {
                self.replace(range, name);
                self.select(self.cursor + length, self.cursor + length);
            }
            Some((length, false)) => {
                let item = &self.text[end..end + length];
                let new = format!("{name}({item}{close}");
                self.select(end + length, end + length);
                self.replace(range.start..end + length, &new);
            }
            None if self.text[end..].starts_with('(') => {
                self.replace(range, name);
                self.select(self.cursor + 1, self.cursor + 1);
            }
            None => self.replace(range, &format!("{name}(")),
        }
    }

    fn negate(&mut self) {
        self.group_selection();
        let items = Items::before(self);
        let count = items.tokens.len();
        let Some(first) = items.atom(count) else {
            if count > 0 && items.is_negated(count) {
                let minus = items.tokens[count - 1].1.clone();
                self.replace(minus, "");
            } else {
                self.replace(self.cursor..self.cursor, "-");
            }
            return;
        };
        let item = items.tokens[first].1.start..items.end();
        let before = first.checked_sub(1).map(|i| items.tokens[i].0);
        let after = items.after;
        if items.is_negated(first) {
            let minus = items.tokens[first - 1].1.clone();
            let new = self.text[minus.end..item.end].to_string();
            self.replace(minus.start..item.end, &new);
        } else if let Some(inner) = items.negated_group(first) {
            let new = self.text[inner].to_string();
            // Without brackets, it might join its neighbors.
            let alone = !before.is_some_and(Kind::ends_value) && !after.is_some_and(Kind::is_value);
            let new = if alone { new } else { format!("({new})") };
            self.replace(item, &new);
        } else if let Some(sign) = items.sign_of_percentage(first, &self.text) {
            // `200+10%` adds 10% of 200, but `200+(-10%)` would only add -0.1.
            let new = if self.text[sign.clone()].starts_with('+') {
                "-"
            } else {
                "+"
            };
            self.replace(sign, new);
        } else if matches!(before, None | Some(Kind::Open | Kind::Comma))
            && !matches!(after, Some(Kind::Caret | Kind::Postfix))
        {
            self.wrap(item, "-", "");
        } else {
            self.wrap(item, "(-", ")");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Number,
    /// A variable or a function.
    Name,
    /// `pi`, `π`, `e` or `θ`.
    Constant,
    Open,
    Close,
    Comma,
    Caret,
    Minus,
    Root,
    /// `!` or `%`.
    Postfix,
    Other,
}

impl Kind {
    fn ends_value(self) -> bool {
        use Kind::*;
        matches!(self, Number | Name | Constant | Close | Postfix)
    }

    fn is_value(self) -> bool {
        use Kind::*;
        matches!(self, Number | Name | Constant | Open)
    }
}

/// The parts of a line up to the cursor, or to the end of the number or name it is in.
struct Items {
    text: String,
    tokens: Vec<(Kind, Range<usize>)>,
    /// What comes next.
    after: Option<Kind>,
}

impl Items {
    fn before(line: &Line) -> Self {
        let mut tokens = tokens(&line.text);
        let count = tokens.partition_point(|(_, range)| range.start < line.cursor);
        let after = tokens.get(count).map(|(kind, _)| *kind);
        tokens.truncate(count);
        Self {
            text: line.text.clone(),
            tokens,
            after,
        }
    }

    fn kind(&self, index: usize) -> Kind {
        self.tokens[index].0
    }

    fn end(&self) -> usize {
        self.tokens.last().map_or(0, |(_, range)| range.end)
    }

    /// The first token of the number, name, bracket or function call that ends before `end`, with
    /// any roots before it and any `!` and `%` after it.
    fn atom(&self, mut end: usize) -> Option<usize> {
        while end > 0 && self.kind(end - 1) == Kind::Postfix {
            end -= 1;
        }
        let last = end.checked_sub(1)?;
        let mut first = match self.kind(last) {
            Kind::Number | Kind::Name | Kind::Constant => last,
            Kind::Close => {
                let mut open = 0;
                let first = (0..=last).rev().find(|i| {
                    match self.kind(*i) {
                        Kind::Close => open += 1,
                        Kind::Open => open -= 1,
                        _ => {}
                    }
                    open == 0
                })?;
                // A space may stand after the name of a function. `x (2)` is a product.
                let is_call = first > 0
                    && self.kind(first - 1) == Kind::Name
                    && (self.tokens[first - 1].1.end == self.tokens[first].1.start
                        || is_function(&self.text[self.tokens[first - 1].1.clone()]));
                first - usize::from(is_call)
            }
            _ => return None,
        };
        while first > 0 && self.kind(first - 1) == Kind::Root {
            first -= 1;
        }
        Some(first)
    }

    /// Whether the token before `first` is a minus sign that changes a sign, not a subtraction.
    fn is_negated(&self, first: usize) -> bool {
        first > 0
            && self.kind(first - 1) == Kind::Minus
            && (first == 1 || !self.kind(first - 2).ends_value())
    }

    /// The sign that adds or subtracts the percentage from `first` to the end.
    fn sign_of_percentage(&self, first: usize, text: &str) -> Option<Range<usize>> {
        let is_value = |token: &(Kind, Range<usize>)| token.0.ends_value();
        let is_added = first > 1 && is_value(&self.tokens[first - 2]);
        let sign = self.tokens.get(first.checked_sub(1)?)?.1.clone();
        let last = self.tokens.last()?.1.clone();
        let is_sign = ["+", "-", "−"].contains(&&text[sign.clone()]);
        (is_added && is_sign && text[last] == *"%").then_some(sign)
    }

    /// The item at the end, with any powers and minus sign it has. Also says whether `^` can follow
    /// it directly.
    fn power(&self) -> Option<(Range<usize>, bool)> {
        let mut first = self.atom(self.tokens.len())?;
        let mut is_simple = true;
        loop {
            let sign = usize::from(self.is_negated(first));
            let is_exponent = first > sign && self.kind(first - sign - 1) == Kind::Caret;
            if is_exponent && let Some(base) = self.atom(first - sign - 1) {
                (first, is_simple) = (base, false);
                continue;
            }
            is_simple &= sign == 0;
            return Some((self.tokens[first - sign].1.start..self.end(), is_simple));
        }
    }

    /// Whether everything from there on is one pair of brackets.
    fn ends_with_group(&self, start: usize) -> bool {
        let count = self.tokens.len();
        let first = self.atom(count).map(|first| &self.tokens[first]);
        first.is_some_and(|(kind, range)| *kind == Kind::Open && range.start == start)
            && self.kind(count - 1) == Kind::Close
    }

    /// The `3` in a `(-3)` that is everything from `first` on.
    fn negated_group(&self, first: usize) -> Option<Range<usize>> {
        let last = self.tokens.len() - 1;
        let is_group = self.kind(first) == Kind::Open && self.kind(last) == Kind::Close;
        let is_negated = is_group && self.kind(first + 1) == Kind::Minus;
        (is_negated && self.atom(last) == Some(first + 2))
            .then(|| self.tokens[first + 2].1.start..self.tokens[last - 1].1.end)
    }
}

/// How many brackets are still open at the end.
pub(super) fn open_brackets(text: &str) -> usize {
    count_brackets(text).1
}

/// Whether the app has a constant or a function of that name.
pub(super) fn is_known(name: &str) -> bool {
    name == "ans" || Constant::ALL.iter().any(|one| one.name() == name) || is_function(name)
}

fn is_function(name: &str) -> bool {
    Builtin::ALL.iter().any(|one| one.name() == name) || is_base(name)
}

/// Whether digits of another base follow in brackets, as in `hex(FF)`.
fn is_base(name: &str) -> bool {
    Radix::ALL.iter().any(|one| one.name() == name)
}

/// Whether the first bracket closes with the last token.
pub(super) fn ends_with_first_bracket(tokens: &[(Kind, Range<usize>)]) -> bool {
    let mut open = 0_usize;
    let close = tokens.iter().position(|(kind, _)| {
        match kind {
            Kind::Open => open += 1,
            Kind::Close => open = open.saturating_sub(1),
            _ => {}
        }
        open == 0
    });
    close.is_some_and(|close| close + 1 == tokens.len())
}

/// Whether a pair of brackets has a comma that belongs to itself.
fn has_two_values(group: &str) -> bool {
    let mut depth = 0_usize;
    group.chars().any(|c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ',' && depth == 1
    })
}

/// The length of the number, name, function call or closed pair of brackets that the text starts
/// with, with any roots before it. Also says whether it is just the brackets.
fn item_at_start(text: &str) -> Option<(usize, bool)> {
    let tokens = tokens(text);
    if tokens.first()?.1.start > 0 {
        return None;
    }
    let first = tokens.iter().position(|(kind, _)| *kind != Kind::Root)?;
    let (kind, range) = &tokens[first];
    let is_function = is_function(&text[range.clone()]);
    // Only the bracket of a function may come after spaces. `x (2)` is a product.
    let is_call = *kind == Kind::Name
        && tokens.get(first + 1).is_some_and(|(next, open)| {
            *next == Kind::Open && (is_function || open.start == range.end)
        });
    let length = match kind {
        Kind::Open | Kind::Name if is_call || *kind == Kind::Open => {
            let mut open = 0_usize;
            let brackets = first + usize::from(is_call);
            let close = tokens[brackets..].iter().find(|(kind, _)| {
                match kind {
                    Kind::Open => open += 1,
                    Kind::Close => open -= 1,
                    _ => {}
                }
                open == 0
            })?;
            close.1.end
        }
        Kind::Number | Kind::Constant => range.end,
        // The name of a function is no value without its bracket.
        Kind::Name if !is_function => range.end,
        _ => return None,
    };
    Some((length, first == 0 && tokens[0].0 == Kind::Open))
}

/// How many brackets close one from before the text, and how many are still open at its end.
fn count_brackets(text: &str) -> (usize, usize) {
    let tokens = tokens(text);
    let kinds = tokens.iter().map(|(kind, _)| kind);
    kinds.fold((0, 0), |(closed, open), kind| match kind {
        Kind::Open => (closed, open + 1),
        Kind::Close if open == 0 => (closed + 1, 0),
        Kind::Close => (closed, open - 1),
        _ => (closed, open),
    })
}

/// The names in a line, and where they are.
pub(super) fn names(text: &str) -> Vec<(&str, Range<usize>)> {
    let names = tokens(text).into_iter();
    let names = names.filter(|(kind, _)| *kind == Kind::Name);
    names
        .map(|(_, range)| (&text[range.clone()], range))
        .collect()
}

/// Splits text the way the library does, but accepts anything. Spaces are left out.
pub(super) fn tokens(text: &str) -> Vec<(Kind, Range<usize>)> {
    let mut tokens = Vec::new();
    let mut start = 0;
    while let Some(first) = text[start..].chars().next() {
        let rest = &text[start..];
        let is_in_base = is_after_base(&tokens, text);
        let (kind, length) = match first {
            _ if let Some(length) = is_in_base.then(|| digits(rest)).flatten() => {
                (Kind::Number, length)
            }
            '0'..='9' if let Some(length) = with_prefix(rest) => (Kind::Number, length),
            '0'..='9' | '.' => (Kind::Number, number(rest)),
            'a'..='z' | 'A'..='Z' => {
                let length = count(rest, |c| c.is_ascii_alphanumeric() || c == '_');
                match &rest[..length] {
                    "pi" | "e" => (Kind::Constant, length),
                    _ => (Kind::Name, length),
                }
            }
            _ => {
                let kind = match first {
                    'π' | 'θ' => Kind::Constant,
                    '(' => Kind::Open,
                    ')' => Kind::Close,
                    ',' => Kind::Comma,
                    '^' => Kind::Caret,
                    '-' | '−' => Kind::Minus,
                    '√' => Kind::Root,
                    '!' | '%' => Kind::Postfix,
                    _ => Kind::Other,
                };
                (kind, first.len_utf8())
            }
        };
        if !first.is_whitespace() {
            tokens.push((kind, start..start + length));
        }
        start += length;
    }
    tokens
}

/// Whether the last tokens are the start of `hex(FF)`.
fn is_after_base(tokens: &[(Kind, Range<usize>)], text: &str) -> bool {
    matches!(tokens, [.., (Kind::Name, name), (Kind::Open, _)] if is_base(&text[name.clone()]))
}

/// The length of what is in the brackets of `hex(FF)`, if it could be a number. The rest may still
/// have to be typed.
fn digits(text: &str) -> Option<usize> {
    // Each space would look through all that follow.
    if text.starts_with(char::is_whitespace) {
        return None;
    }
    let is_part = |c: char| is_in_name(c) || c == '.' || c.is_whitespace();
    let end = count(text, is_part);
    let length = text[..end].trim_end().len();
    let is_whole = text[end..].is_empty() || text[end..].starts_with(')');
    (is_whole && length > 0).then_some(length)
}

/// The length of a number such as `0xFF`. In `0x+1`, there is none.
fn with_prefix(text: &str) -> Option<usize> {
    let (prefix, rest) = text.split_at_checked(2)?;
    let mut all = Radix::ALL.iter();
    let length = count(rest, is_in_name);
    let is_one = length > 0 && all.any(|one| prefix.eq_ignore_ascii_case(one.prefix()));
    is_one.then_some(2 + length)
}

fn is_in_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn count(text: &str, belongs: impl Fn(char) -> bool) -> usize {
    text.find(|c| !belongs(c)).unwrap_or(text.len())
}

fn number(text: &str) -> usize {
    let mut length = count(text, |c| c.is_ascii_digit() || c == '.');
    if let Some(rest) = text[length..].strip_prefix(['e', 'E']) {
        let sign = usize::from(rest.starts_with(['+', '-']));
        let digits = count(&rest[sign..], |c| c.is_ascii_digit());
        if digits > 0 {
            length += 1 + sign + digits;
        }
    }
    length
}
