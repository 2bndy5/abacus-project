//! Everything the calculator remembers, and how keys change it.

mod answer;
mod bases;
mod complete;
mod dates;
mod graph;
mod graph_work;
mod line;
mod memory;
mod names;
mod rates;
mod saved;
mod units;
mod words;
mod worker;

pub use abacus_dates::Date;
pub use abacus_plot::{Found, Look, Measured, Number, Plane, Refused, Slope, Special, TooMany};
pub use abacus_units::{Quantity, Unit};
pub use abacus_words::{Answer as WordAnswer, Base, Exact, Kind, Note, Size, Word};
pub use answer::{Job, Known, Outcome, Value, calculate};
pub use complete::Suggestion;
pub use dates::{DateField, Dates, DatesAction, DatesAnswer, Form, Part};
pub use graph::{Area, Asked, CURVES, Graph, GraphAction, GraphLine, Place, read_number};
pub use graph_work::{GraphJob, GraphOutcome};
pub use line::{Edit, Line};
pub use memory::{MemoryJob, MemoryOutcome};
pub use names::{Meaning, Own};
pub use rates::{Fetching, LONGEST_TABLE, Moment, RateTable, RatesFrom, RatesNote, Source};
pub use units::{Converted, Pair};
pub use words::{WordEntry, WordShown, Words};
pub use worker::{Work, Worker};

use abacus_cas::{AngleUnit, Expr, Limits, Typed};
use memory::{Addition, Stored};
use rates::{Exchange, is_money};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::ops::{Range, RangeInclusive};
use units::Units;

/// How many digits decimals can have.
pub const DIGITS: RangeInclusive<usize> = 6..=50;

/// How many entries the history can have.
pub const HISTORY: RangeInclusive<usize> = 0..=1000;

/// How many times as fast as the real one a TI calculator can be.
pub const TI_SPEEDS: [u32; 4] = [1, 2, 5, 10];

/// How many times as fast as the real one an HP calculator can be.
pub const HP_SPEEDS: [u32; 4] = [1, 2, 5, 10];

/// Which keys there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// The four operations and a few more.
    #[default]
    Standard,
    /// Functions and powers too.
    Scientific,
    /// Whole numbers of a fixed size, in several bases.
    Programmer,
    /// Calculations with a unit, shown in other units.
    Converter,
    /// Curves in the plane.
    Graphing,
    /// A real calculator, which has everything of its own.
    TiCalculator,
    /// A real HP Saturn calculator, which has everything of its own.
    HpCalculator,
    /// The time between dates, in a form.
    Date,
    /// The finished lines, with the next one below them.
    Repl,
}

/// Which colors the window has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    /// The same as other windows.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// A page of keys of the TI-92 Plus and the Voyage 200.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TiPage {
    /// The digits and functions.
    #[default]
    Numbers,
    /// The typewriter keyboard.
    Letters,
}

/// What the owner can choose.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Which colors the window has.
    pub theme: Theme,
    /// Whether emulator screens use their classic LCD decoration.
    pub lcd: bool,
    /// The color of the equals key, in red, green and blue.
    pub accent: [u8; 3],
    /// The mode at the start. `None` is the one used last.
    pub start_mode: Option<Mode>,
    /// How many digits decimals have, within [`DIGITS`].
    pub digits: usize,
    /// How many entries the history keeps, within [`HISTORY`].
    pub history_limit: usize,
    /// Whether the REPL shows a list of names that complete what is typed.
    pub suggests: bool,
    /// How many times as fast as the real one the TI calculator is, one of [`TI_SPEEDS`].
    pub ti_speed: u32,
    /// How many times as fast as the real one the HP calculator is, one of [`HP_SPEEDS`].
    pub hp_speed: u32,
    /// The keys that a wide TI model shows, where there is no room for all.
    pub ti_page: TiPage,
    /// The last selected TI model id.
    pub ti_model: Option<String>,
    /// The last selected HP model id, used when a ROM size fits more than one model.
    pub hp_model: Option<String>,
    /// When to get exchange rates.
    pub fetching: Fetching,
    /// Where to get them.
    pub source: Source,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            lcd: false,
            accent: [0, 95, 184],
            start_mode: None,
            digits: 16,
            history_limit: 200,
            suggests: true,
            ti_speed: 1,
            hp_speed: 1,
            ti_page: TiPage::Numbers,
            ti_model: None,
            hp_model: None,
            fetching: Fetching::Unasked,
            source: Source::default(),
        }
    }
}

impl Settings {
    fn in_range(self) -> Self {
        Self {
            digits: self.digits.clamp(*DIGITS.start(), *DIGITS.end()),
            history_limit: self.history_limit.min(*HISTORY.end()),
            ti_speed: if TI_SPEEDS.contains(&self.ti_speed) {
                self.ti_speed
            } else {
                1
            },
            hp_speed: if HP_SPEEDS.contains(&self.hp_speed) {
                self.hp_speed
            } else {
                1
            },
            // A file can come from another system.
            source: if Source::AVAILABLE.contains(&self.source) {
                self.source
            } else {
                Source::default()
            },
            ..self
        }
    }
}

/// A memory key. The numbers count from the newest value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryKey {
    /// Adds the answer as a new value.
    Store,
    /// Types a value.
    Recall(usize),
    /// Adds the answer to a value.
    Add(usize),
    /// Subtracts the answer from a value.
    Subtract(usize),
    /// Removes a value.
    Forget(usize),
    /// Removes all.
    Clear,
}

/// Which finished line of the REPL comes back to its input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The one before.
    Older,
    /// The next one. After the newest comes what was being typed.
    Newer,
    /// The one at a place in [`Session::pairs`].
    To(usize),
}

/// A key, or a choice in a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Changes the line.
    Edit(Edit),
    /// Finishes the calculation.
    Equals,
    /// The `=` of a keyboard. In the REPL, it is typed where it gives something a name. Everywhere
    /// else it finishes the calculation.
    EqualsSign,
    /// Types a name of the user, or puts the function around the item before the cursor.
    UseName(String),
    /// Removes a name of the user.
    ForgetName(String),
    /// Closes the suggestions until something is typed.
    CloseSuggestions,
    /// Sets the unit of angles for what is typed next.
    Angle(AngleUnit),
    /// Changes the mode. Programmer mode has its own line, answer and memory.
    Mode(Mode),
    /// Sets the base of programmer mode, and writes its line in it.
    Base(Base),
    /// Sets the size of words.
    Size(Size),
    /// Sets whether words can be negative.
    Signed(bool),
    /// Changes one bit of the answer in programmer mode, counted from the lowest.
    Flip(u32),
    /// Chooses what the converter converts. Each quantity remembers its units.
    Quantity(Quantity),
    /// Chooses the unit of the line. That of the answer swaps both.
    From(&'static Unit),
    /// Chooses the unit of the answer. That of the line swaps both.
    To(&'static Unit),
    /// Exchanges the units.
    Swap,
    /// Changes the settings.
    Change(Settings),
    /// Does something with the memory.
    Memory(MemoryKey),
    /// Brings back an entry of the history, counted from the oldest.
    Recall(usize),
    /// Goes through the finished lines of the REPL. Does nothing in other modes.
    Step(Step),
    /// Removes an entry of the history.
    Forget(usize),
    /// Removes the whole history.
    ClearHistory,
    /// Changes the graph.
    Graph(GraphAction),
    /// Changes the forms of the date calculator.
    Dates(DatesAction),
}

/// An answer in its exact and decimal forms.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    /// The exact value. Its angles are in radians.
    pub expr: Expr,
    /// The unit of angles that the exact form is written in.
    pub angle: AngleUnit,
    /// The exact form as text. Left out when it is very long.
    pub exact: Option<String>,
    /// The same, taken apart for drawing.
    pub drawn: Option<Typed>,
    /// The decimal form. Left out when there is none, as for `2x`.
    pub decimal: Option<DecimalText>,
    /// Whether the decimal form is the main one.
    pub decimal_first: bool,
}

impl Answer {
    /// The main form, as text that can be typed back.
    pub fn text(&self) -> Option<&String> {
        let decimal = self.decimal.as_ref().map(|decimal| &decimal.text);
        if self.decimal_first {
            decimal.or(self.exact.as_ref())
        } else {
            self.exact.as_ref().or(decimal)
        }
    }

    /// The main form as it is shown, with `…` if it was rounded.
    fn marked_text(&self) -> String {
        let decimal = self.decimal.as_ref().map(DecimalText::marked);
        let exact = self.exact.clone();
        let (first, second) = if self.decimal_first {
            (decimal, exact)
        } else {
            (exact, decimal)
        };
        first.or(second).unwrap_or_default()
    }

    /// The exact value.
    pub fn value(&self) -> Value {
        Value {
            expr: self.expr.clone(),
            is_decimal: self.decimal_first,
        }
    }
}

/// A finished line.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// One of standard or scientific mode.
    Exact(ExactEntry),
    /// One of programmer mode.
    Word(WordEntry),
}

impl Entry {
    /// The text of the line.
    pub fn line(&self) -> &str {
        match self {
            Self::Exact(entry) => &entry.line,
            Self::Word(entry) => &entry.line,
        }
    }

    /// Whether both are the same calculation.
    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Exact(a), Self::Exact(b)) => a.is_same(b),
            (Self::Word(a), Self::Word(b)) => a == b,
            _ => false,
        }
    }
}

/// A finished line that the REPL shows.
#[derive(Clone, Copy, Debug)]
pub enum Listed<'a> {
    /// One of its own, or of standard or scientific mode.
    Exact(&'a ExactEntry),
    /// One of programmer mode, which can only be opened there.
    Word(&'a WordEntry),
}

impl<'a> Listed<'a> {
    /// The text of the line.
    pub fn line(self) -> &'a str {
        match self {
            Self::Exact(entry) => &entry.line,
            Self::Word(entry) => &entry.line,
        }
    }

    /// The line, if it can be brought back to the REPL.
    pub fn exact(self) -> Option<&'a ExactEntry> {
        match self {
            Self::Exact(entry) => Some(entry),
            Self::Word(_) => None,
        }
    }
}

/// A finished line of standard or scientific mode.
#[derive(Clone, Debug, PartialEq)]
pub struct ExactEntry {
    /// The text.
    pub line: String,
    /// The values of the names it uses, such as `ans`.
    pub known: Vec<Known>,
    /// The answer.
    pub answer: Answer,
    /// The units of the converter, and the answer in the second one.
    pub converted: Option<Box<(Pair, Answer)>>,
    /// The rates that were used, if these are currencies.
    pub rates: Option<RatesFrom>,
}

impl ExactEntry {
    fn is_same(&self, other: &Self) -> bool {
        // The unit of the answer makes no difference, but that of the line does.
        let from = |entry: &Self| entry.converted.as_ref().map(|converted| converted.0.from);
        self.line == other.line
            && self.known == other.known
            && self.answer.angle == other.answer.angle
            && from(self) == from(other)
            && self.rates == other.rates
            // A function of the user may have changed since.
            && self.answer.expr == other.answer.expr
    }

    /// Whether the REPL shows it. It has no place for units.
    fn is_pair(&self) -> bool {
        self.converted.is_none()
    }
}

/// A decimal number as text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecimalText {
    /// The number.
    pub text: String,
    /// Whether it differs from the exact value.
    pub rounded: bool,
}

impl DecimalText {
    /// The number, with `…` after its digits if it was rounded.
    pub fn marked(&self) -> String {
        let end = self.text.find('e').unwrap_or(self.text.len());
        let (digits, exponent) = self.text.split_at(end);
        let mark = if self.rounded { "…" } else { "" };
        format!("{digits}{mark}{exponent}")
    }
}

/// Why a line has no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    /// What is wrong, in plain words.
    pub message: String,
    /// Which part of the line is wrong, in bytes. It is empty when something is missing there.
    pub span: Option<Range<usize>>,
}

/// What stands below the line.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Shown {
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

/// Where the input of the REPL is among the finished lines.
struct Stepped {
    /// The place in [`Session::pairs`].
    place: usize,
    /// Whether that line was removed. The next one has its place then.
    is_gone: bool,
    draft: Draft,
}

/// What was in the input before.
struct Draft {
    line: Line,
    known: Vec<Known>,
    shown: Shown,
    angle: AngleUnit,
    line_angle: AngleUnit,
    is_done: bool,
    is_recalled: bool,
}

/// The state of the calculator.
pub struct Session {
    line: Line,
    shown: Shown,
    /// Whether the line is finished, so that typing starts the next one.
    is_done: bool,
    is_working: bool,
    /// Where the cursor was when `=` was pressed.
    asked_at: (usize, usize),
    /// Whether the outcome of the newest job is still to come.
    is_waiting: bool,
    /// The part of the line that was just closed with a bracket. Its value is shown until something
    /// else happens.
    closed: Option<Range<usize>>,
    /// The number of the newest job.
    newest: u64,
    /// The latest answer.
    latest: Option<Value>,
    /// What `ans` and recalled memory stand for in the line.
    known: Vec<Known>,
    /// The names of the user, the newest first.
    own: Vec<Own>,
    /// Those that the newest job needs.
    job_own: Vec<Own>,
    /// Those that the finished line was calculated with.
    finished_own: Vec<Own>,
    /// How often a name lost its value.
    renames: u64,
    angle: AngleUnit,
    /// The unit the line was finished with.
    line_angle: AngleUnit,
    mode: Mode,
    /// The mode to go back to for a line that is not of programmer mode.
    exact_mode: Mode,
    words: Words,
    units: Units,
    graph: Graph,
    dates: Dates,
    /// Whether the line is finished, but typing changes it: it came from the history, or its
    /// cursor was moved.
    is_recalled: bool,
    /// The units that the newest job was sent with.
    job_pair: Option<Pair>,
    /// The units of a line that is being finished after the converter was left.
    left_pair: Option<Pair>,
    /// Whether rates came while another line was shown.
    has_missed_rates: bool,
    /// The latest answer in other units.
    converted: Option<Converted>,
    /// The same for 0, which an empty line stands for.
    zero: Option<Converted>,
    exchange: Exchange,
    settings: Settings,
    /// The oldest is first.
    history: Vec<Entry>,
    /// The latest finished line, also if no history is kept.
    finished: Option<ExactEntry>,
    stepped: Option<Stepped>,
    /// Whether the line was typed in last, which opens the suggestions.
    is_typing: bool,
    /// How often the finished lines changed.
    revision: u64,
    trimmed: usize,
    /// The newest is first.
    memory: Stored<Answer>,
    /// What is still to be added to it. The oldest is first.
    additions: VecDeque<Addition>,
    /// Where the sum goes that is being calculated.
    adding_to: Option<usize>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            line: Line::default(),
            shown: Shown::Nothing,
            is_done: false,
            is_working: false,
            asked_at: (0, 0),
            is_waiting: false,
            closed: None,
            newest: 0,
            latest: None,
            known: Vec::new(),
            is_typing: false,
            own: Vec::new(),
            job_own: Vec::new(),
            finished_own: Vec::new(),
            renames: 0,
            angle: AngleUnit::Degrees,
            line_angle: AngleUnit::Degrees,
            mode: Mode::Standard,
            exact_mode: Mode::Standard,
            words: Words::default(),
            units: Units::default(),
            graph: Graph::default(),
            dates: Dates::default(),
            is_recalled: false,
            job_pair: None,
            left_pair: None,
            has_missed_rates: false,
            converted: None,
            zero: None,
            exchange: Exchange::default(),
            settings: Settings::default(),
            history: Vec::new(),
            finished: None,
            stepped: None,
            revision: 0,
            trimmed: 0,
            memory: Stored::default(),
            additions: VecDeque::new(),
            adding_to: None,
        }
    }
}

/// Whether a mode has a line of its own, or none.
fn is_apart(mode: Mode) -> bool {
    matches!(
        mode,
        Mode::Programmer | Mode::Graphing | Mode::TiCalculator | Mode::HpCalculator | Mode::Date
    )
}

impl Session {
    /// The line of the mode that is on.
    pub fn line(&self) -> &Line {
        match self.mode {
            Mode::Programmer => &self.words.line,
            Mode::Graphing => self.graph.line(),
            Mode::Date => &self.dates.line,
            _ => &self.line,
        }
    }

    /// The graph.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// What has to be worked out for the graph since the last time. Give the outcomes to
    /// [`Session::finish_graph`]. Outside of graphing mode there is nothing to do.
    pub fn graph_jobs(&mut self) -> Vec<GraphJob> {
        if self.is_graphing() {
            self.graph.jobs()
        } else {
            Vec::new()
        }
    }

    /// Takes the outcome of a job for the graph. What does not fit any more is ignored.
    pub fn finish_graph(&mut self, outcome: GraphOutcome) {
        self.graph.finish(outcome);
    }

    /// The state of programmer mode.
    pub fn words(&self) -> &Words {
        &self.words
    }

    /// The forms of the date calculator.
    pub fn dates(&self) -> &Dates {
        &self.dates
    }

    fn is_programmer(&self) -> bool {
        self.mode == Mode::Programmer
    }

    fn is_graphing(&self) -> bool {
        self.mode == Mode::Graphing
    }

    /// Whether the mode has a line of its own.
    fn is_apart(&self) -> bool {
        is_apart(self.mode)
    }

    /// What stands below the line in standard and scientific mode.
    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    /// Whether `=` was pressed and the answer is not there yet.
    pub fn is_working(&self) -> bool {
        self.is_working && !self.is_apart()
    }

    /// Whether the outcome of a job is still to come.
    pub fn is_waiting(&self) -> bool {
        self.is_waiting && !self.is_apart()
    }

    /// Whether a job is under way whose outcome is of use, also if it is for another mode than the
    /// one that is shown.
    pub fn is_calculating(&self) -> bool {
        self.is_waiting
    }

    /// How many brackets the next key could close.
    pub fn open_brackets(&self) -> usize {
        let is_done = match self.mode {
            Mode::Programmer => self.words.is_done,
            Mode::Graphing => false,
            _ => self.is_done,
        };
        // After an answer, the next key starts another line.
        if is_done {
            0
        } else {
            self.line().open_brackets()
        }
    }

    /// Whether the current input number already has a decimal point.
    pub fn operand_has_decimal(&self) -> bool {
        let is_done = match self.mode {
            Mode::Programmer => self.words.is_done,
            Mode::Graphing => false,
            _ => self.is_done,
        };
        !is_done && self.line().operand_has_decimal()
    }

    /// The part of the line whose value is shown in place of the answer, after a bracket was closed.
    pub fn closed(&self) -> Option<Range<usize>> {
        match self.mode {
            Mode::Programmer => self.words.closed.clone(),
            Mode::Graphing | Mode::Converter => None,
            _ => self.closed.clone(),
        }
    }

    /// The unit of angles.
    pub fn angle(&self) -> AngleUnit {
        self.angle
    }

    /// The mode.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The finished lines that the REPL shows, oldest first, with their place in the history. The
    /// latest one is there even if no history is kept.
    pub fn pairs(&self) -> Vec<(Option<usize>, Listed<'_>)> {
        let entries = self.history.iter().enumerate();
        let kept = entries.map(|(index, entry)| match entry {
            Entry::Exact(entry) => (Some(index), Listed::Exact(entry)),
            Entry::Word(entry) => (Some(index), Listed::Word(entry)),
        });
        let has_history = self.settings.history_limit > 0;
        let latest = self.finished.iter().filter(|_| !has_history);
        let entries = kept.chain(latest.map(|entry| (None, Listed::Exact(entry))));
        let is_pair = |entry: Listed<'_>| entry.exact().is_none_or(ExactEntry::is_pair);
        entries.filter(|(_, entry)| is_pair(*entry)).collect()
    }

    /// Changes whenever [`Session::pairs`] does.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// How many of the oldest entries had to leave the full history so far. The places of the
    /// others moved by as many.
    pub fn trimmed(&self) -> usize {
        self.trimmed
    }

    /// Which of [`Session::pairs`] was brought back to the input.
    pub fn stepped(&self) -> Option<usize> {
        let at = self.stepped.as_ref().filter(|at| !at.is_gone)?;
        Some(at.place)
    }

    /// The finished lines, oldest first.
    pub fn history(&self) -> &[Entry] {
        &self.history
    }

    /// The units of the converter.
    pub fn pair(&self) -> Pair {
        self.units.pair()
    }

    /// The answer in other units, in the converter. An empty line counts as 0.
    pub fn converted(&self) -> Option<&Converted> {
        let has_answer = matches!(self.shown, Shown::Preview(_) | Shown::Final(_));
        let converted = if self.line.text().trim().is_empty() {
            self.zero.as_ref()
        } else {
            self.converted.as_ref().filter(|_| has_answer)
        };
        converted.filter(|converted| Some(converted.pair) == self.wanted_pair())
    }

    /// The units that a job needs in this mode.
    fn wanted_pair(&self) -> Option<Pair> {
        (self.mode == Mode::Converter).then(|| self.pair())
    }

    /// The latest one of standard and scientific mode.
    pub fn exact_mode(&self) -> Mode {
        self.exact_mode
    }

    /// The stored values of standard and scientific mode, newest first.
    pub fn memory(&self) -> &[Answer] {
        self.memory.values()
    }

    /// The variables and functions of the user, the newest first.
    pub fn own(&self) -> &[Own] {
        &self.own
    }

    /// The name of a stored value, such as `m1`. It never changes.
    pub fn memory_name(&self, index: usize) -> Option<String> {
        self.memory.name(index)
    }

    /// The answer of the line as it is now.
    fn answer(&self) -> Option<&Answer> {
        match &self.shown {
            // That of an older line may still be there.
            _ if self.is_waiting => None,
            Shown::Final(answer) | Shown::Preview(answer) => Some(answer),
            Shown::Nothing | Shown::Mistake(_) => None,
        }
    }

    /// Whether the line defines a function, so that its answer is a formula and not a value.
    pub fn has_formula(&self) -> bool {
        // The REPL shows a finished line in its list.
        let finished = self.finished.as_ref().filter(|_| self.is_empty());
        names::defines_function(finished.map_or(self.line.text(), |entry| &entry.line))
    }

    /// The answer as a value for the memory.
    fn value_to_store(&self) -> Option<&Answer> {
        self.main_answer().filter(|_| !self.has_formula())
    }

    /// The answer as it is shown: in the converter, the converted one.
    fn main_answer(&self) -> Option<&Answer> {
        let answer = self.answer()?;
        if self.mode != Mode::Converter || self.has_formula() {
            return Some(answer);
        }
        self.converted().map(|converted| &converted.answer)
    }

    /// The main form of the answer, as text that can be typed back.
    pub fn copy(&self) -> Option<String> {
        if self.is_programmer() {
            let answer = self.words.answer()?;
            return Some(answer.word.to_code(self.words.base));
        }
        if self.mode == Mode::Date {
            return self.dates.answer().ok().map(|answer| answer.main);
        }
        if self.is_apart() {
            return None;
        }
        self.main_answer()?.text().cloned()
    }

    /// Does what a key or a menu says. Returns a job if something must be calculated. Give its
    /// outcome to [`Session::finish`].
    pub fn act(&mut self, action: Action) -> Option<Job> {
        let before = self.line.clone();
        let edit = match &action {
            Action::Edit(edit) => Some(edit.clone()),
            _ => None,
        };
        let job = self.act_on(action);
        self.is_typing = match edit {
            Some(Edit::Insert(_) | Edit::Backspace | Edit::Write { .. }) => {
                self.line.text() != before.text()
            }
            // When a phone finished a word, it is not selected any more.
            Some(Edit::Select { .. }) => {
                let (anchor, cursor) = before.selection();
                let end = anchor.max(cursor);
                self.is_typing && self.line.selection() == (end, end)
            }
            _ => false,
        };
        job
    }

    /// What can complete the name that is being typed in the REPL, the best first.
    pub fn suggestions(&self) -> Vec<Suggestion> {
        if self.mode != Mode::Repl || !self.is_typing {
            return Vec::new();
        }
        complete::suggestions(&self.line, &self.known, &self.own, |known| {
            let pairs = self.pairs().into_iter().rev();
            let mut answers = pairs.filter_map(|(_, entry)| Some(&entry.exact()?.answer));
            let answer = answers.find(|answer| answer.value() == known.value)?;
            Some(answer.marked_text()).filter(|text| !text.is_empty())
        })
    }

    fn act_on(&mut self, action: Action) -> Option<Job> {
        match action {
            Action::CloseSuggestions => None,
            Action::Edit(_) | Action::Equals | Action::EqualsSign | Action::Memory(_)
                if matches!(self.mode, Mode::TiCalculator | Mode::Date) =>
            {
                None
            }
            Action::EqualsSign => {
                let is_sign = self.mode == Mode::Repl
                    && !self.is_done
                    && !self.is_working
                    && names::can_define(&self.line, &self.own);
                if is_sign {
                    self.edit(&Edit::Insert("=".into()))
                } else {
                    self.act_on(Action::Equals)
                }
            }
            Action::UseName(_) if self.is_apart() => None,
            Action::UseName(name) => {
                let own = self.own.iter().find(|own| own.name == name)?;
                let edit = match own.takes() {
                    0 => Edit::Name(name),
                    takes => Edit::CallOwn { name, takes },
                };
                self.edit(&edit)
            }
            Action::ForgetName(name) => {
                let is_open = !self.is_done && !self.is_working && !self.is_empty();
                let needs = names::reached(self.line.text(), &self.own);
                self.own.retain(|own| own.name != name);
                if is_open && needs.iter().any(|own| own.name == name) {
                    return self.preview();
                }
                None
            }
            Action::Edit(edit) if self.is_programmer() => {
                self.words.edit(&edit);
                None
            }
            Action::Equals if self.is_programmer() => {
                if let Some(entry) = self.words.equals() {
                    self.push(Entry::Word(entry));
                }
                None
            }
            Action::Memory(key) if self.is_programmer() => {
                self.words.use_memory(key);
                None
            }
            Action::Edit(edit) if self.is_graphing() => {
                self.graph.edit(&edit);
                None
            }
            Action::Equals if self.is_graphing() => {
                self.graph.enter();
                None
            }
            Action::Memory(_) if self.is_graphing() => None,
            Action::Dates(action) => {
                self.dates.act(action);
                None
            }
            Action::Graph(action) => {
                let before = self.graph.chosen_id();
                self.graph.act(action);
                if self.graph.chosen_id() != before {
                    // Undo must not bring back another line.
                    self.renames += 1;
                }
                None
            }
            Action::Base(base) => {
                self.words.set_base(base);
                None
            }
            Action::Size(size) => {
                self.words.set_size(size);
                None
            }
            Action::Signed(signed) => {
                self.words.set_signed(signed);
                None
            }
            Action::Flip(bit) => {
                self.words.flip(bit);
                None
            }
            Action::Edit(edit) => self.edit(&edit),
            Action::Equals => {
                if self.is_done || self.is_working || self.line.text().trim().is_empty() {
                    return None;
                }
                self.line_angle = self.angle;
                self.is_working = true;
                self.asked_at = self.line.selection();
                self.is_recalled = false;
                self.closed = None;
                Some(self.job(true))
            }
            Action::Angle(angle) => {
                self.angle = angle;
                if let Some(at) = &mut self.stepped {
                    at.draft.angle = angle;
                }
                if self.is_done || self.is_working {
                    return None;
                }
                self.preview()
            }
            Action::Mode(mode) => {
                self.set_mode(mode);
                self.convert()
            }
            Action::Quantity(quantity) => {
                self.units.quantity = quantity;
                self.convert()
            }
            Action::From(unit) => {
                self.units.set_from(unit);
                self.convert()
            }
            Action::To(unit) => {
                self.units.set_to(unit);
                self.convert()
            }
            Action::Swap => {
                self.units.swap();
                self.convert()
            }
            Action::Change(settings) => {
                let digits = self.settings.digits;
                let before = self.pairs().len();
                self.settings = settings.in_range();
                self.check_asked();
                self.trim_history();
                self.revision += 1;
                self.follow_pairs(0..before.saturating_sub(self.pairs().len()));
                if self.settings.digits == digits {
                    return None;
                }
                self.convert_zero();
                if self.is_empty() {
                    None
                } else if self.is_done || self.is_working {
                    Some(self.job(true))
                } else {
                    self.preview()
                }
            }
            Action::Memory(key) => self.use_memory(key),
            Action::Recall(index) => {
                let entry = match self.history.get(index)?.clone() {
                    Entry::Exact(entry) => entry,
                    Entry::Word(entry) => {
                        self.set_mode(Mode::Programmer);
                        self.words.recall(entry);
                        return None;
                    }
                };
                if let Some(converted) = &entry.converted {
                    self.units.set(converted.0);
                    self.set_mode(Mode::Converter);
                } else if !matches!(self.mode, Mode::Standard | Mode::Scientific | Mode::Repl) {
                    self.set_mode(self.exact_mode);
                }
                if self.mode == Mode::Repl {
                    let place = self.pairs().iter().position(|(at, _)| *at == Some(index))?;
                    return self.step(Step::To(place));
                }
                self.recall(entry)
            }
            Action::Step(step) => self.step(step),
            Action::Forget(index) => {
                if index < self.history.len() {
                    let is_exact = |entry: &Entry| matches!(entry, Entry::Exact(_));
                    if self.history.iter().rposition(is_exact) == Some(index) {
                        self.forget_finished();
                    }
                    let place = self.pairs().iter().position(|(at, _)| *at == Some(index));
                    self.history.remove(index);
                    self.revision += 1;
                    if let Some(place) = place {
                        self.follow_pairs(place..place + 1);
                    }
                }
                None
            }
            Action::ClearHistory => {
                self.revision += 1;
                self.follow_pairs(0..self.pairs().len());
                self.history.clear();
                self.forget_finished();
                None
            }
        }
    }

    /// Lets go of the finished line, which left the history.
    fn forget_finished(&mut self) {
        if self.is_empty() && self.has_formula() {
            // Nothing else would tell that the answer is a formula.
            self.shown = Shown::Nothing;
        }
        if let Some(entry) = &self.finished
            && names::defines_function(&entry.line)
            && let Some(Stepped { draft, .. }) = &mut self.stepped
            && draft.line.text().trim().is_empty()
        {
            // The same for the empty line that comes back after an older one.
            draft.shown = Shown::Nothing;
        }
        self.finished = None;
    }

    /// Brings back a finished line with its answer.
    fn recall(&mut self, entry: ExactEntry) -> Option<Job> {
        self.line = Line::new(&entry.line);
        self.closed = None;
        self.angle = entry.answer.angle;
        self.line_angle = self.angle;
        // The names of the user have today's values.
        let (mut known, old): (Vec<_>, Vec<_>) =
            (entry.known.into_iter()).partition(|known| names::is_of_line(&known.name));
        if let Some(value) = &self.latest
            && !known.iter().any(|known| known.name == "ans")
        {
            known.push(Known {
                name: "ans".into(),
                value: value.clone(),
            });
        }
        self.set_known(known);
        self.is_done = false;
        if !old.is_empty() || self.needs_own(&entry.line) {
            // The old answer may not be the one of today.
            self.shown = Shown::Nothing;
            self.converted = None;
            self.convert_zero();
            return self.preview();
        }
        self.shown = Shown::Final(entry.answer);
        self.is_recalled = true;
        self.left_pair = None;
        self.is_done = false;
        self.is_working = false;
        self.is_waiting = false;
        self.newest += 1;
        // The other units follow.
        self.converted = entry.converted.map(|converted| {
            let (pair, answer) = *converted;
            Converted {
                pair,
                answer,
                others: Vec::new(),
                rates: entry.rates,
            }
        });
        self.job_pair = None;
        let pair = self.wanted_pair().filter(|pair| is_money(*pair));
        if pair.is_some_and(|pair| !self.has_rates(pair)) {
            // It stays as it was.
            self.job_pair = pair;
            self.convert_zero();
            return None;
        }
        self.convert()
    }

    /// Whether the answer of a line can change with the names of the user.
    fn needs_own(&self, line: &str) -> bool {
        names::used(line).iter().any(|(name, span)| {
            let is_call = line[span.end..].trim_start().starts_with('(') && !line::is_known(name);
            // It may have been a function.
            is_call || self.own.iter().any(|own| own.name == *name)
        })
    }

    /// Brings back another line in the REPL.
    fn step(&mut self, step: Step) -> Option<Job> {
        if self.mode != Mode::Repl {
            return None;
        }
        let pairs = self.pairs();
        // Those of programmer mode are passed over, since an arrow key should not change the mode.
        let is_exact = |place: &usize| {
            let entry = pairs.get(*place);
            entry.is_some_and(|(_, entry)| entry.exact().is_some())
        };
        let older = |end: usize| (0..end).rev().find(is_exact);
        let at = self.stepped.as_ref();
        let place = match (step, at) {
            (Step::To(place), _) => place,
            (Step::Older, None) => older(pairs.len())?,
            (Step::Older, Some(at)) => older(at.place)?,
            (Step::Newer, None) => return None,
            (Step::Newer, Some(at)) => {
                let start = at.place + usize::from(!at.is_gone);
                (start..pairs.len()).find(is_exact).unwrap_or(pairs.len())
            }
        };
        let entry = pairs.get(place).and_then(|(_, entry)| entry.exact());
        let Some(entry) = entry.cloned() else {
            return match step {
                Step::Newer => self.back_to_draft(),
                _ => None,
            };
        };
        let draft = match self.stepped.take() {
            Some(stepped) => stepped.draft,
            None => Draft {
                line: self.line.clone(),
                known: self.known.clone(),
                shown: self.shown.clone(),
                angle: self.angle,
                line_angle: self.line_angle,
                is_done: self.is_done,
                is_recalled: self.is_recalled,
            },
        };
        self.stepped = Some(Stepped {
            place,
            is_gone: false,
            draft,
        });
        self.recall(entry)
    }

    /// Forgets what was typed before the first step. The angle unit from then is back, since that
    /// of an old line belongs only to it.
    fn end_steps(&mut self) {
        if let Some(at) = self.stepped.take() {
            self.angle = at.draft.angle;
        }
    }

    /// Goes on with what was typed before the first step.
    fn back_to_draft(&mut self) -> Option<Job> {
        let draft = self.stepped.take()?.draft;
        self.line = draft.line;
        self.set_known(draft.known);
        self.angle = draft.angle;
        self.line_angle = draft.line_angle;
        self.is_done = draft.is_done;
        self.is_recalled = draft.is_recalled;
        self.closed = None;
        self.newest += 1;
        self.is_waiting = false;
        self.shown = draft.shown;
        // The answer of an unfinished line may not have been there yet.
        match self.shown {
            Shown::Preview(_) | Shown::Nothing => self.preview(),
            Shown::Final(_) | Shown::Mistake(_) => None,
        }
    }

    /// Keeps the place of the line that was brought back, after others were removed.
    fn follow_pairs(&mut self, removed: Range<usize>) {
        let Some(at) = &mut self.stepped else {
            return;
        };
        if at.place >= removed.end {
            at.place -= removed.len();
        } else if at.place >= removed.start {
            at.is_gone = true;
            at.place = removed.start;
        }
    }

    fn set_mode(&mut self, mode: Mode) {
        if mode != self.mode {
            self.stepped = None;
        }
        if mode != self.mode && (is_apart(mode) || is_apart(self.mode)) {
            // Undo must not bring back a line of the other mode.
            self.renames += 1;
        }
        if matches!(mode, Mode::Standard | Mode::Scientific) {
            self.exact_mode = mode;
        }
        let was_repl = std::mem::replace(&mut self.mode, mode) == Mode::Repl;
        if mode == Mode::Repl {
            self.empty_line();
            self.go_on();
        } else if was_repl && self.is_done && self.is_empty() {
            self.bring_back();
        }
    }

    /// The REPL shows a finished line in its list, so the next one can be typed. An operator still
    /// goes on from the answer.
    fn empty_line(&mut self) {
        if !self.is_done || self.is_empty() {
            return;
        }
        if !self.finished.as_ref().is_some_and(ExactEntry::is_pair) {
            // The list does not have it. It can be finished once more.
            (self.is_done, self.is_recalled) = (false, true);
            return;
        }
        self.line = Line::default();
        self.forget_known();
        // Only a change of the digits can still be under way.
        self.newest += 1;
        self.is_waiting = false;
    }

    /// Lets an operator go on from the pair above an empty line, also after a restart.
    fn go_on(&mut self) {
        if self.is_done || self.is_working || !self.is_empty() {
            return;
        }
        let latest = self.history.iter().rev().find_map(|entry| match entry {
            Entry::Exact(entry) => Some(entry),
            Entry::Word(_) => None,
        });
        if let Some(entry) = latest
            .or(self.finished.as_ref())
            .filter(|entry| entry.is_pair())
        {
            let entry = entry.clone();
            self.shown = Shown::Final(entry.answer.clone());
            if self.finished.as_ref() != Some(&entry) {
                self.finished_own.clear();
            }
            self.finished = Some(entry);
            self.is_done = true;
        }
    }

    /// The other modes show a finished line until the next one is typed.
    fn bring_back(&mut self) {
        let Some(entry) = self.finished.clone() else {
            self.is_done = false;
            self.preview();
            return;
        };
        self.line = Line::new(&entry.line);
        self.line_angle = entry.answer.angle;
        let known = entry.known.into_iter();
        self.set_known(
            known
                .filter(|known| names::is_of_line(&known.name))
                .collect(),
        );
        self.shown = Shown::Final(entry.answer);
    }

    fn is_empty(&self) -> bool {
        self.line.text().trim().is_empty()
    }

    /// Calculates the line again if the converter needs other units than before, or none.
    fn convert(&mut self) -> Option<Job> {
        self.convert_zero();
        if self.is_apart() || self.is_empty() {
            return None;
        }
        let wanted = self.wanted_pair();
        if self.is_working && wanted.is_none() {
            // The line keeps its units in the history.
            if self.left_pair.is_some() || self.job_pair.is_none() {
                return None;
            }
            self.left_pair = self.job_pair;
        } else if wanted == self.job_pair && self.left_pair.is_none() {
            if self.has_missed_rates {
                return self.use_rates();
            }
            return None;
        } else {
            self.left_pair = None;
        }
        let answer = self.answer().filter(|_| self.closed.is_none()).cloned();
        let is_final = self.is_done || self.is_working || self.is_recalled;
        if !is_final && !matches!(self.shown, Shown::Preview(_)) {
            return self.preview();
        }
        let mut job = self.job(is_final);
        if answer.is_some() {
            (job.answer, job.has_new_digits) = (answer, false);
        }
        Some(job)
    }

    fn convert_zero(&mut self) {
        self.zero = self.wanted_pair().and_then(|pair| {
            let (zero, digits) = (Expr::integer(0), self.settings.digits);
            let table = self.exchange.table.as_deref();
            units::convert(&zero, pair, table, self.angle, digits, &Limits::DEFAULT).ok()
        });
    }

    /// Whether a pair of currencies can be converted.
    fn has_rates(&self, pair: Pair) -> bool {
        let table = self.exchange.table.as_ref();
        table.is_some_and(|table| table.rates.has(pair.from) && table.rates.has(pair.to))
    }

    fn use_memory(&mut self, key: MemoryKey) -> Option<Job> {
        match key {
            MemoryKey::Store => {
                if let Some(answer) = self.value_to_store() {
                    self.memory.store(answer.clone());
                }
            }
            MemoryKey::Add(index) => self.add_to_memory(index, false),
            MemoryKey::Subtract(index) => self.add_to_memory(index, true),
            MemoryKey::Recall(index) => {
                let value = self.memory().get(index)?.value();
                if self.is_done {
                    self.line = Line::default();
                    self.forget_known();
                    self.is_done = false;
                }
                let name = self.name_for(index, value)?;
                return self.edit(&Edit::Name(name));
            }
            MemoryKey::Forget(index) => self.memory.forget(index),
            MemoryKey::Clear => self.memory.clear(),
        }
        None
    }

    /// Adds the answer to a stored value later, or stores it if there is none.
    fn add_to_memory(&mut self, index: usize, is_subtracted: bool) {
        let Some(answer) = self.value_to_store() else {
            return;
        };
        let addition = Addition {
            index,
            is_subtracted,
            value: answer.value(),
            angle: answer.angle,
            digits: self.settings.digits,
        };
        self.additions.push_back(addition);
    }

    /// Whether something is still to be added to the memory. Other memory keys should wait then.
    pub fn is_adding(&self) -> bool {
        self.adding_to.is_some() || !self.additions.is_empty()
    }

    /// The next sum for the memory, unless one is being calculated. Give its outcome to
    /// [`Session::finish_memory`].
    pub fn memory_job(&mut self) -> Option<MemoryJob> {
        if self.adding_to.is_some() {
            return None;
        }
        let addition = self.additions.pop_front()?;
        self.adding_to = Some(addition.index);
        Some(MemoryJob {
            stored: self.memory().get(addition.index).map(Answer::value),
            addition,
        })
    }

    /// Takes a sum. One past the limits changes nothing.
    pub fn finish_memory(&mut self, outcome: MemoryOutcome) {
        let (Some(index), Some(sum)) = (self.adding_to.take(), outcome.0) else {
            return;
        };
        match self.memory.get_mut(index) {
            Some(stored) => *stored = sum,
            None => self.memory.store(sum),
        }
    }

    /// A name for a stored value in this line.
    fn name_for(&mut self, index: usize, value: Value) -> Option<String> {
        let in_line = line::names(self.line.text());
        let is_known = |name: &str| {
            let mut known = self.known.iter();
            known.any(|known| known.name == name && known.value == value)
        };
        let name = self.memory.free_name(index, |name| {
            is_known(name) || !in_line.iter().any(|(used, _)| *used == name)
        })?;
        if !is_known(&name) {
            let mut known = self.known.clone();
            known.retain(|known| known.name != name);
            known.push(Known {
                name: name.clone(),
                value,
            });
            self.set_known(known);
        }
        Some(name)
    }

    /// From here on, only `ans` has a value: the latest answer.
    fn forget_known(&mut self) {
        let ans = self.latest.iter().map(|value| Known {
            name: "ans".into(),
            value: value.clone(),
        });
        self.set_known(ans.collect());
    }

    fn set_known(&mut self, known: Vec<Known>) {
        if !self.known.iter().all(|old| known.contains(old)) {
            self.renames += 1;
        }
        self.known = known;
    }

    /// Changes whenever a name lost its value or got another. Lines from before must not come
    /// back then, or they would get another answer.
    pub fn renames(&self) -> u64 {
        self.renames + self.words.renames
    }

    fn trim_history(&mut self) {
        let extra = (self.history.len()).saturating_sub(self.settings.history_limit);
        self.history.drain(..extra);
        self.trimmed += extra;
    }

    /// Adds a finished line to the history, unless it is there already as the newest.
    fn push(&mut self, entry: Entry) {
        if self.history.last().is_some_and(|last| last.is_same(&entry)) {
            self.history.pop();
        }
        self.history.push(entry);
        self.revision += 1;
        self.trim_history();
    }

    /// Puts the finished line into the history. If it is not new, only its own entry changes, if
    /// that is still the newest.
    fn remember(&mut self, answer: &Answer, is_new: bool) {
        let line = self.line.text().to_string();
        let known = if names::defines_function(&line) {
            Vec::new()
        } else {
            let names = names::used(&line);
            let is_used = |known: &Known| names.iter().any(|(name, _)| *name == known.name);
            let known = self.known.iter().cloned().chain(self.old_values());
            let own = self.job_own.iter().filter_map(|own| match &own.meaning {
                Meaning::Value(answer) => Some(Known {
                    name: own.name.clone(),
                    value: answer.value(),
                }),
                Meaning::Function { .. } => None,
            });
            let mut all: Vec<Known> = Vec::new();
            for one in known.chain(own).filter(is_used) {
                if !all.iter().any(|known| known.name == one.name) {
                    all.push(one);
                }
            }
            all
        };
        let answer = answer.clone();
        let converted = self.converted.as_ref();
        let entry = ExactEntry {
            line,
            known,
            answer,
            converted: converted
                .map(|converted| Box::new((converted.pair, converted.answer.clone()))),
            rates: converted.and_then(|converted| converted.rates),
        };
        if is_new || (self.finished.as_ref()).is_some_and(|last| last.is_same(&entry)) {
            self.finished = Some(entry.clone());
        }
        self.revision += 1;
        let entry = Entry::Exact(entry);
        if is_new || self.history.last().is_some_and(|last| last.is_same(&entry)) {
            self.push(entry);
        }
    }

    fn edit(&mut self, edit: &Edit) -> Option<Job> {
        let before = self.line.clone();
        if *edit == Edit::Clear {
            self.end_steps();
        }
        if self.is_done {
            // Neither can start a line.
            if edit.is_space() || *edit == Edit::Close {
                return None;
            }
            self.start_line(edit);
            if before.text().is_empty() && matches!(edit, Edit::Clear | Edit::ClearEntry) {
                // Nothing goes on from the answer any more.
                self.is_done = false;
                return self.preview();
            }
        }
        if let Edit::Insert(text) = edit
            && text.starts_with(|c: char| c.is_ascii_digit() || c == '.')
            && !(self.line.is_in_exponent() && !text.starts_with('.'))
            && let Some(name) = self.line.name_before()
            && (matches!(name, "e" | "pi") || self.known.iter().any(|known| known.name == name))
        {
            // `ans2` would be another name.
            self.line.edit(&Edit::Insert("×".into()));
        }
        let is_start = "to".starts_with(self.line.text().trim());
        self.line.edit(edit);
        if is_start && matches!(edit, Edit::Insert(_) | Edit::Write { .. }) {
            self.convert_latest();
        }
        if self.line == before {
            return None;
        }
        self.is_recalled |= self.is_done;
        self.is_done = false;
        let had_closed = self.closed.take().is_some();
        // Brackets in a formula have names without a value.
        let is_definition = self.line.text().contains('=');
        self.closed = self.line.closed_by(edit).filter(|_| !is_definition);
        if self.line.text() == before.text() && !had_closed {
            return None;
        }
        self.preview()
    }

    /// Puts `ans` before `to hex`, as soon as it can be told from `to = 5`.
    fn convert_latest(&mut self) {
        let text = self.line.text();
        let is_name = self.own.iter().any(|own| own.name == "to");
        let base = text.trim_start().strip_prefix("to ").map(str::trim);
        let is_base = base.is_some_and(bases::starts_name);
        if !is_base || is_name || self.latest.is_none() {
            return;
        }
        let space = if text.starts_with(' ') { "" } else { " " };
        let before = format!("ans{space}");
        let (anchor, cursor) = self.line.selection();
        self.line.edit(&Edit::Write {
            text: format!("{before}{text}"),
            anchor: anchor + before.len(),
            cursor: cursor + before.len(),
        });
        // An older line may have been there, with the answer before it.
        self.forget_known();
    }

    /// Makes room for the next line, unless the edit repairs the finished one.
    fn start_line(&mut self, edit: &Edit) {
        let start = match edit {
            Edit::Open
            | Edit::Call(_)
            | Edit::CallWith(_)
            | Edit::CallOwn { .. }
            | Edit::Square
            | Edit::Cube
            | Edit::Reciprocal
            | Edit::Negate
                if self.line.is_chosen() =>
            {
                return;
            }
            Edit::Insert(text) => {
                let continues = ['+', '-', '−', '*', '×', '·', '/', '÷', '^', '!', '%'];
                if text.trim_start().starts_with(continues) {
                    "ans"
                } else {
                    ""
                }
            }
            Edit::Call(_)
            | Edit::Square
            | Edit::Cube
            | Edit::Reciprocal
            | Edit::Negate
            | Edit::CallWith(_) => "ans",
            Edit::Name(_)
            | Edit::CallOwn { .. }
            | Edit::Open
            | Edit::Close
            | Edit::ClearEntry
            | Edit::Clear => "",
            Edit::Complete(_)
            | Edit::CompleteOwn { .. }
            | Edit::Exponent
            | Edit::Backspace
            | Edit::Delete
            | Edit::Select { .. }
            | Edit::Write { .. } => return,
        };
        // A function that was just defined is no answer.
        let start = if self.latest.is_none() { "" } else { start };
        self.line = Line::new(start);
        self.forget_known();
    }

    fn preview(&mut self) -> Option<Job> {
        self.is_working = false;
        self.is_recalled = false;
        self.left_pair = None;
        if self.line.text().trim().is_empty() {
            self.newest += 1;
            self.is_waiting = false;
            self.shown = Shown::Nothing;
            self.forget_known();
            return None;
        }
        // An older preview stays for the moment that the new one takes, to avoid flicker.
        if !matches!(self.shown, Shown::Preview(_)) {
            self.shown = Shown::Nothing;
        }
        self.line_angle = self.angle;
        Some(self.job(false))
    }

    fn job(&mut self, is_final: bool) -> Job {
        let line = self.line.text();
        // Not `self.closed()`, which is about the line of programmer mode there.
        let closed = self.closed.clone();
        let closed = closed.filter(|_| !is_final && self.mode != Mode::Converter);
        let line = closed.map_or(line, |closed| &line[closed]).to_string();
        self.newest += 1;
        self.is_waiting = true;
        self.has_missed_rates = false;
        self.job_pair = self.wanted_pair();
        let known = self.known.iter().cloned().chain(self.old_values());
        let known: Vec<_> = known.collect();
        self.job_own = if self.is_done {
            // It keeps what it was calculated with.
            let old = self.finished_own.iter();
            let is_new = |own: &&Own| !self.finished_own.iter().any(|old| old.name == own.name);
            let all: Vec<_> = old.chain(self.own.iter().filter(is_new)).cloned().collect();
            names::reached(&line, &all)
        } else {
            names::reached(&line, &self.own)
        };
        // A finished line keeps its value, whatever its names stand for by now.
        let answer = match &self.shown {
            _ if !self.is_done => None,
            Shown::Final(answer) => Some(answer),
            _ => self.finished.as_ref().map(|entry| &entry.answer),
        };
        let answer = answer.cloned();
        Job {
            id: self.newest,
            line,
            known,
            own: self.job_own.clone(),
            angle: self.line_angle,
            digits: self.settings.digits,
            has_new_digits: answer.is_some(),
            answer,
            pair: self.job_pair.or(self.left_pair),
            must_convert: self.job_pair.is_some(),
            table: self.exchange.table.clone(),
            is_final,
        }
    }

    /// The values that the names of the user had in a finished line, also after a restart.
    fn old_values(&self) -> impl Iterator<Item = Known> {
        let finished = self.finished.as_ref().filter(|_| self.is_done);
        let known = finished
            .map(|entry| entry.known.clone())
            .unwrap_or_default();
        let known = known.into_iter();
        known.filter(|known| !names::is_of_line(&known.name))
    }

    /// Gives a name its meaning, in place of an older one.
    fn define(&mut self, own: Own) {
        self.own.retain(|old| old.name != own.name);
        self.own.insert(0, own);
    }

    /// Takes the outcome of a job. All but the newest are ignored.
    pub fn finish(&mut self, outcome: Outcome) {
        if outcome.id != self.newest {
            return;
        }
        self.is_waiting = false;
        let is_new = self.is_working;
        // A recalled line stays as it is when only its units change.
        let is_final = is_new || self.is_done || self.is_recalled;
        self.is_working = false;
        self.left_pair = None;
        self.converted = outcome.converted;
        self.shown = match outcome.result {
            Ok(answer) if is_final && !is_new && !self.is_done => Shown::Final(answer),
            Ok(answer) if is_final => {
                if !names::defines_function(self.line.text()) {
                    self.latest = Some(answer.value());
                }
                self.remember(&answer, is_new);
                self.is_done = true;
                if is_new {
                    self.finished_own = std::mem::take(&mut self.job_own);
                    if let Some(own) = outcome.defined {
                        self.define(own);
                    }
                }
                Shown::Final(answer)
            }
            Ok(answer) => Shown::Preview(answer),
            Err(mistake) if is_final => {
                // One that was moved meanwhile is where the line is being repaired.
                if is_new && self.line.selection() == self.asked_at {
                    self.line.go_to(&mistake);
                }
                Shown::Mistake(mistake)
            }
            Err(_) => Shown::Nothing,
        };
        if self.is_done {
            self.end_steps();
        }
        if is_new && self.mode == Mode::Repl {
            self.empty_line();
        }
    }
}
