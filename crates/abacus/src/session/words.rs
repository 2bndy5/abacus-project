//! The state of programmer mode. It calculates at once, since that takes microseconds.

use super::{Edit, Line, MemoryKey, Mistake, memory::Stored};
use abacus_words::{Answer, Base, Exact, Kind, Known, Size, calculate, repaired, rewrite};
use std::ops::Range;

/// A finished line of programmer mode.
#[derive(Clone, Debug, PartialEq)]
pub struct WordEntry {
    /// The text.
    pub line: String,
    /// The base of its numbers.
    pub base: Base,
    /// The size and sign it was calculated with.
    pub kind: Kind,
    /// The values of the names it uses, such as `ans`.
    pub known: Vec<(String, Exact)>,
    /// The answer.
    pub answer: Answer,
}

impl WordEntry {
    /// The answer as it can be typed in the REPL: its value, and not its bits.
    pub fn to_type(&self) -> String {
        let value = self.answer.word.exact();
        let sign = if value.is_negative() { "-" } else { "" };
        let value = Exact::new(false, value.magnitude());
        format!("{sign}{}{}", self.base.prefix(), value.to_text(self.base))
    }
}

/// What stands below the line in programmer mode.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum WordShown {
    /// Nothing.
    #[default]
    Nothing,
    /// The answer so far, while typing.
    Preview(Answer),
    /// The answer after `=`.
    Final(Answer),
    /// What is wrong, after `=`.
    Mistake(Mistake),
}

/// The state of programmer mode.
#[derive(Default)]
pub struct Words {
    pub(super) line: Line,
    shown: WordShown,
    /// The bracket that was just closed. Its value is shown until something else happens.
    pub(super) closed: Option<Range<usize>>,
    /// Whether the line is finished, so that typing starts the next one.
    pub(super) is_done: bool,
    /// Whether the line was begun right after an answer. A typed `and` can go on from that.
    is_after_answer: bool,
    pub(super) base: Base,
    pub(super) kind: Kind,
    /// The latest answer.
    pub(super) latest: Option<Exact>,
    /// What `ans` and recalled memory stand for in the line.
    known: Vec<(String, Exact)>,
    /// They are never cut, only when a line uses them.
    pub(super) memory: Stored<Exact>,
    /// A number that was a mistake until the base changed: as it was typed, and as it is now.
    repaired: Option<(String, String)>,
    /// How often older lines lost their meaning.
    pub(super) renames: u64,
}

impl Words {
    /// The base that numbers are typed and shown in.
    pub fn base(&self) -> Base {
        self.base
    }

    /// The size and sign of words.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// What stands below the line.
    pub fn shown(&self) -> &WordShown {
        &self.shown
    }

    /// The stored values, newest first.
    pub fn memory(&self) -> &[Exact] {
        self.memory.values()
    }

    /// The name of a stored value, such as `m1`. It never changes.
    pub fn memory_name(&self, index: usize) -> Option<String> {
        self.memory.name(index)
    }

    /// The answer of the line.
    pub fn answer(&self) -> Option<&Answer> {
        match &self.shown {
            WordShown::Preview(answer) | WordShown::Final(answer) => Some(answer),
            WordShown::Nothing | WordShown::Mistake(_) => None,
        }
    }

    /// A number that was a mistake until the base changed, as it was typed. Its value may be another
    /// one now.
    pub fn repaired(&self) -> Option<&str> {
        self.repaired.as_ref().map(|(old, _)| old.as_str())
    }

    pub(super) fn set_base(&mut self, base: Base) {
        if base == self.base {
            return;
        }
        let old = self.line.text();
        let line = rewrite(old, self.base, base, self.kind);
        self.repaired = match self.repaired.take() {
            Some((typed, now)) => {
                let index = runs(old).position(|run| old[run] == now);
                let run = index.and_then(|index| runs(&line).nth(index));
                run.map(|run| (typed, line[run].to_string()))
            }
            None => repaired((old, self.base), (&line, base), self.kind)
                .map(|(typed, now)| (old[typed].to_string(), line[now].to_string())),
        };
        self.line = Line::new(&line);
        self.closed = None;
        self.base = base;
        // Undo would bring back numbers of the old base.
        self.renames += 1;
        self.refresh();
    }

    pub(super) fn set_size(&mut self, size: Size) {
        self.kind.size = size;
        self.refresh();
    }

    pub(super) fn set_signed(&mut self, signed: bool) {
        self.kind.signed = signed;
        self.refresh();
    }

    /// Changes one bit of the answer. The new value starts a line.
    pub(super) fn flip(&mut self, bit: u32) {
        let word = match self.answer() {
            Some(answer) => answer.word,
            None if self.is_empty() => abacus_words::Word::from_bits(0, self.kind),
            None => return,
        };
        if bit >= self.kind.size.bits() {
            return;
        }
        self.line = Line::new(&word.flip(bit).to_text(self.base));
        self.closed = None;
        self.repaired = None;
        self.forget_known();
        self.preview();
    }

    /// Finishes the line. Returns it if it has an answer.
    pub(super) fn equals(&mut self) -> Option<WordEntry> {
        if self.is_done || self.is_empty() {
            return None;
        }
        self.closed = None;
        self.show(true);
        let answer = match &self.shown {
            WordShown::Final(answer) => answer,
            WordShown::Mistake(mistake) => {
                self.line.go_to(mistake);
                return None;
            }
            _ => return None,
        };
        self.is_done = true;
        self.latest = Some(answer.word.exact());
        let line = self.line.text();
        let is_used = |(name, _): &&(String, Exact)| runs(line).any(|run| line[run] == *name);
        Some(WordEntry {
            line: line.into(),
            base: self.base,
            kind: self.kind,
            known: self.known.iter().filter(is_used).cloned().collect(),
            answer: answer.clone(),
        })
    }

    pub(super) fn recall(&mut self, entry: WordEntry) {
        if entry.base != self.base {
            self.renames += 1;
        }
        self.line = Line::new(&entry.line);
        self.closed = None;
        self.repaired = None;
        self.base = entry.base;
        self.kind = entry.kind;
        self.set_known(entry.known);
        self.shown = WordShown::Final(entry.answer);
        self.is_done = false;
    }

    pub(super) fn use_memory(&mut self, key: MemoryKey) {
        let answer = self.answer().map(|answer| answer.word.exact());
        match key {
            MemoryKey::Store => {
                if let Some(answer) = answer {
                    self.memory.store(answer);
                }
            }
            MemoryKey::Add(index) => self.add_to_memory(index, answer),
            MemoryKey::Subtract(index) => {
                let negative = |exact: Exact| Exact::new(!exact.is_negative(), exact.magnitude());
                self.add_to_memory(index, answer.map(negative));
            }
            MemoryKey::Recall(index) => {
                let Some(value) = self.memory().get(index).copied() else {
                    return;
                };
                if self.is_done {
                    self.line = Line::default();
                    self.repaired = None;
                    self.forget_known();
                    self.is_done = false;
                }
                if let Some(name) = self.name_for(index, value) {
                    self.edit(&Edit::Name(name));
                }
            }
            MemoryKey::Forget(index) => self.memory.forget(index),
            MemoryKey::Clear => self.memory.clear(),
        }
    }

    /// Adds a value to a stored one, or stores it if there is none.
    fn add_to_memory(&mut self, index: usize, value: Option<Exact>) {
        let Some(value) = value else { return };
        match self.memory.get_mut(index) {
            // Not even the longest life is enough to add up more than fits.
            Some(stored) => *stored = stored.checked_add(value).unwrap_or(*stored),
            None => self.memory.store(value),
        }
    }

    /// A name for a stored value in this line.
    fn name_for(&mut self, index: usize, value: Exact) -> Option<String> {
        let line = self.line.text();
        let is_known = |name: &str| {
            let mut known = self.known.iter();
            known.any(|(known, meaning)| known == name && *meaning == value)
        };
        let name = self.memory.free_name(index, |name| {
            is_known(name) || !runs(line).any(|run| &line[run] == name)
        })?;
        if !is_known(&name) {
            let mut known = self.known.clone();
            known.retain(|(known, _)| *known != name);
            known.push((name.clone(), value));
            self.set_known(known);
        }
        Some(name)
    }

    /// From here on, only `ans` has a value: the latest answer.
    fn forget_known(&mut self) {
        let ans = self.latest.map(|value| ("ans".to_string(), value));
        self.set_known(ans.into_iter().collect());
    }

    pub(super) fn set_known(&mut self, known: Vec<(String, Exact)>) {
        if !self.known.iter().all(|old| known.contains(old)) {
            self.renames += 1;
        }
        self.known = known;
    }

    pub(super) fn set_latest(&mut self, latest: Option<Exact>) {
        self.latest = latest;
        self.forget_known();
    }

    fn is_empty(&self) -> bool {
        self.line.text().trim().is_empty()
    }

    pub(super) fn edit(&mut self, edit: &Edit) {
        let before = self.line.clone();
        if self.is_done {
            // Neither can start a line.
            if edit.is_space() || *edit == Edit::Close {
                return;
            }
            self.start_line(edit);
        }
        match edit {
            Edit::Insert(text) => {
                let (anchor, cursor) = self.line.selection();
                let left = self.line.text()[..anchor.min(cursor)].to_string();
                let is_name = self.known.iter().any(|(name, _)| *name == left[run(&left)]);
                if is_name && text.starts_with(|c: char| c.is_ascii_digit()) {
                    // `ans2` would be another name.
                    self.line.edit(&Edit::Insert("×".into()));
                }
                let joined = join_groups(text, self.base);
                let text = joined.as_deref().unwrap_or(text);
                let text = match text.strip_prefix(' ') {
                    Some(rest) if left.ends_with(' ') && !rest.is_empty() => rest,
                    _ => text,
                };
                self.line.edit(&Edit::Insert(text.into()));
            }
            Edit::Negate => negate(&mut self.line),
            Edit::ClearEntry => clear_entry(&mut self.line),
            Edit::Backspace => backspace(&mut self.line),
            Edit::Name(name) => self.insert_name(name),
            Edit::Open
            | Edit::Close
            | Edit::Delete
            | Edit::Clear
            | Edit::Select { .. }
            | Edit::Write { .. } => self.line.edit(edit),
            // They belong to the other modes.
            Edit::Call(_)
            | Edit::CallWith(_)
            | Edit::Complete(_)
            | Edit::CompleteOwn { .. }
            | Edit::CallOwn { .. }
            | Edit::Square
            | Edit::Cube
            | Edit::Reciprocal
            | Edit::Exponent => {}
        }
        write_words(&mut self.line);
        self.go_on_from_answer();
        if self.line == before {
            return;
        }
        self.is_done = false;
        let had_closed = self.closed.take().is_some();
        self.closed = self.line.closed_by(edit);
        if self.line.text() != before.text() || had_closed {
            let line = self.line.text();
            let is_there = |(_, now): &(String, String)| runs(line).any(|run| line[run] == *now);
            self.repaired = self.repaired.take().filter(is_there);
            self.preview();
        }
    }

    /// Writes a name, apart from words such as `and` on either side.
    fn insert_name(&mut self, name: &str) {
        let place = selected(&self.line);
        let text = self.line.text();
        let is_word_before = is_sign(&text[run(&text[..place.start])]);
        let after = &text[place.end..];
        let length = after.find(|c| !is_in_run(c)).unwrap_or(after.len());
        let is_word_after = is_sign(&after[..length]);
        if !is_word_before && !is_word_after {
            self.line.edit(&Edit::Name(name.into()));
            return;
        }
        if is_word_before {
            self.line.edit(&Edit::Insert(" ".into()));
        }
        if is_word_after {
            self.line.edit(&Edit::Insert(" ".into()));
            let (_, cursor) = self.line.selection();
            let cursor = cursor - 1;
            self.line.edit(&Edit::Select {
                anchor: cursor,
                cursor,
            });
        }
        self.line.edit(&Edit::Name(name.into()));
    }

    /// Puts `ans` before a word such as `and` that was typed right after an answer, as soon as the
    /// word is complete.
    fn go_on_from_answer(&mut self) {
        if !self.is_after_answer {
            return;
        }
        let text = self.line.text();
        let word = text.find(|c| !is_in_run(c)).map(|end| &text[..end]);
        let Some(word) = word else {
            // It is empty or still being typed.
            self.is_after_answer = !text.is_empty();
            return;
        };
        if is_sign(word) && !word.eq_ignore_ascii_case("not") {
            let (anchor, cursor) = self.line.selection();
            self.line.edit(&Edit::Write {
                text: format!("ans {text}"),
                anchor: anchor + 4,
                cursor: cursor + 4,
            });
        }
        self.is_after_answer = false;
    }

    /// Makes room for the next line, unless the edit repairs the finished one.
    fn start_line(&mut self, edit: &Edit) {
        let start = match edit {
            Edit::Open | Edit::Negate if self.line.is_chosen() => return,
            Edit::Insert(text) => {
                let text = text.trim_start();
                let signs = "+-−×*·÷/%&|^<>";
                let first = text.split(|c: char| !c.is_ascii_alphanumeric()).next();
                let is_word = first.is_some_and(|word| is_sign(word) && word != "not");
                let continues = text.starts_with(|c| signs.contains(c)) || is_word;
                match (continues, is_word) {
                    (true, true) => "ans ",
                    (true, false) => "ans",
                    (false, _) => "",
                }
            }
            Edit::Negate => "ans",
            Edit::Name(_) | Edit::Open | Edit::ClearEntry | Edit::Clear => "",
            _ => return,
        };
        self.line = Line::new(start);
        self.is_after_answer = start.is_empty() && matches!(edit, Edit::Insert(_) | Edit::Open);
        self.repaired = None;
        self.forget_known();
    }

    fn preview(&mut self) {
        self.is_done = false;
        if self.is_empty() {
            self.forget_known();
        }
        self.show(false);
    }

    /// Calculates again after the base or the kind changed.
    fn refresh(&mut self) {
        let was_mistake = matches!(self.shown, WordShown::Mistake(_));
        let is_final = self.is_done || matches!(self.shown, WordShown::Final(_));
        self.show(is_final || was_mistake);
        if let (false, WordShown::Final(answer)) = (is_final, &self.shown) {
            self.shown = WordShown::Preview(answer.clone());
        }
        if let (true, WordShown::Final(answer)) = (self.is_done, &self.shown) {
            // The next line goes on from what is on the screen.
            self.latest = Some(answer.word.exact());
        }
    }

    fn show(&mut self, is_final: bool) {
        if self.is_empty() {
            self.shown = WordShown::Nothing;
            return;
        }
        let known = self.known.iter();
        let known: Vec<_> = known
            .map(|(name, value)| Known {
                name,
                value: *value,
            })
            .collect();
        let line = self.line.text();
        let line = self.closed.clone().map_or(line, |closed| &line[closed]);
        self.shown = match calculate(line, self.base, self.kind, &known) {
            Ok(answer) if is_final => WordShown::Final(answer),
            Ok(answer) => WordShown::Preview(answer),
            Err(mistake) if is_final => WordShown::Mistake(Mistake {
                message: mistake.message,
                span: mistake.span,
            }),
            Err(_) => WordShown::Nothing,
        };
    }
}

/// Joins digits that were copied in groups, as the window shows them: `1111 0000`.
fn join_groups(text: &str, base: Base) -> Option<String> {
    let (size, radix) = match base {
        Base::Binary => (4, 2),
        Base::Octal => (3, 8),
        Base::Decimal => (3, 10),
        Base::Hex => (4, 16),
    };
    let digits = text.trim();
    let digits = digits.strip_prefix(['-', '−']).unwrap_or(digits);
    let mut groups = digits.split(' ');
    let is_group = |group: &str| group.chars().all(|c| c.is_digit(radix));
    let is_first = groups
        .next()
        .is_some_and(|first| (1..=size).contains(&first.len()) && is_group(first));
    let mut rest = groups.peekable();
    let is_grouped = is_first && rest.peek().is_some();
    let is_grouped = is_grouped && rest.all(|group| group.len() == size && is_group(group));
    is_grouped.then(|| text.trim().replace(' ', ""))
}

fn is_sign(word: &str) -> bool {
    let words = ["and", "or", "xor", "nand", "nor", "rol", "ror", "not"];
    words.iter().any(|sign| word.eq_ignore_ascii_case(sign))
}

fn is_in_run(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The number, name or word at the end of a text. It may be empty.
fn run(text: &str) -> Range<usize> {
    text.trim_end_matches(is_in_run).len()..text.len()
}

/// The numbers, names and words of a line.
fn runs(line: &str) -> impl Iterator<Item = Range<usize>> {
    let mut end = 0;
    std::iter::from_fn(move || {
        let start = end + line[end..].find(is_in_run)?;
        let rest = &line[start..];
        end = start + rest.find(|c| !is_in_run(c)).unwrap_or(rest.len());
        Some(start..end)
    })
}

/// Where the number, name or bracket at the end of a text starts.
fn item(text: &str) -> Option<usize> {
    let text = text.trim_end();
    if text.ends_with(')') {
        let mut open = 0;
        let start = text.char_indices().rev().find(|(_, c)| {
            match c {
                ')' => open += 1,
                '(' => open -= 1,
                _ => {}
            }
            open == 0
        });
        return start.map(|(start, _)| start);
    }
    let run = run(text);
    (!run.is_empty() && !is_sign(&text[run.clone()])).then_some(run.start)
}

/// Where the minus sign at the end of a text is, unless it subtracts.
fn sign(text: &str) -> Option<usize> {
    let text = text.trim_end();
    let before = text.strip_suffix(['-', '−'])?;
    let subtracts = before.trim_end().ends_with(')') || item(before).is_some();
    (!subtracts).then_some(before.len())
}

/// The part of the line that keys act on: up to the cursor, or to the end of what it is in.
fn reach(line: &Line) -> usize {
    let (_, cursor) = line.selection();
    let rest = &line.text()[cursor..];
    if run(&line.text()[..cursor]).is_empty() {
        return cursor;
    }
    cursor + rest.find(|c| !is_in_run(c)).unwrap_or(rest.len())
}

/// Replaces a part and puts the cursor after it.
fn replace(line: &mut Line, range: Range<usize>, new: &str) {
    let text = line.text();
    let cursor = range.start + new.len();
    let text = format!("{}{new}{}", &text[..range.start], &text[range.end..]);
    line.edit(&Edit::Write {
        text,
        anchor: cursor,
        cursor,
    });
}

fn selected(line: &Line) -> Range<usize> {
    let (anchor, cursor) = line.selection();
    anchor.min(cursor)..anchor.max(cursor)
}

fn negate(line: &mut Line) {
    let selection = selected(line);
    if !selection.is_empty() {
        let group = format!("({})", &line.text()[selection.clone()]);
        replace(line, selection, &group);
    }
    let end = reach(line);
    let text = line.text()[..end].to_string();
    let Some(start) = item(&text) else {
        match sign(&text) {
            Some(minus) => replace(line, minus..end, ""),
            None => replace(line, end..end, "-"),
        }
        return;
    };
    let before = &text[..start];
    let whole = text[start..].trim_end();
    if let Some(minus) = sign(before) {
        replace(line, minus..end, whole);
        return;
    }
    let inner = whole
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    let inner = inner.and_then(|text| text.trim_start().strip_prefix(['-', '−']));
    if let Some(inner) = inner.filter(|inner| item(inner) == Some(0)) {
        // Without brackets, it might join the word before it.
        let space = if before.ends_with(is_in_run) { " " } else { "" };
        replace(line, start..end, &format!("{space}{inner}"));
    } else if before.trim_end().is_empty() || before.trim_end().ends_with('(') {
        replace(line, start..end, &format!("-{whole}"));
    } else {
        replace(line, start..end, &format!("(-{whole})"));
    }
}

fn clear_entry(line: &mut Line) {
    let selection = selected(line);
    if !selection.is_empty() {
        replace(line, selection, "");
        return;
    }
    let end = reach(line);
    let text = &line.text()[..end];
    if let Some(start) = item(text) {
        let start = sign(&text[..start]).unwrap_or(start);
        replace(line, start..end, "");
    }
}

/// Removes a character, or a whole word such as `and`.
fn backspace(line: &mut Line) {
    let selection = selected(line);
    let text = &line.text()[..selection.end];
    let word = run(text.trim_end());
    if !selection.is_empty() || !is_sign(&text[word.clone()]) {
        line.edit(&Edit::Backspace);
        return;
    }
    let start = if text[word.clone()].eq_ignore_ascii_case("not") {
        word.start
    } else {
        text[..word.start].trim_end().len()
    };
    replace(line, start..selection.end, "");
}

/// Writes `&`, `|`, `^` and `~` as words, so that `^` is not taken for a power.
fn write_words(line: &mut Line) {
    let old = line.text();
    if !old.contains(['&', '|', '^', '~']) {
        return;
    }
    let (mut anchor, mut cursor) = line.selection();
    let (old_anchor, old_cursor) = (anchor, cursor);
    let mut text = String::new();
    let mut rest = old.char_indices().peekable();
    while let Some((place, c)) = rest.next() {
        let word = match c {
            '&' => "and",
            '|' => "or",
            '^' => "xor",
            '~' => "not",
            c => {
                text.push(c);
                ""
            }
        };
        if !word.is_empty() {
            if !text.is_empty() && !text.ends_with([' ', '(']) {
                text.push(' ');
            }
            text.push_str(word);
            if rest.peek().is_none_or(|(_, next)| *next != ' ') {
                text.push(' ');
            }
        }
        let end = place + c.len_utf8();
        if end == old_anchor {
            anchor = text.len();
        }
        if end == old_cursor {
            cursor = text.len();
        }
    }
    line.edit(&Edit::Write {
        text,
        anchor,
        cursor,
    });
}
