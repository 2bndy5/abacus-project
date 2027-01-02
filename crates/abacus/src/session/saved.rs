//! What is kept between runs, as text.

use super::{
    Answer, Base, DecimalText, Entry, Exact, ExactEntry, Graph, Kind, Known, Meaning, Mode, Own,
    Pair, Plane, Quantity, RatesFrom, Session, Settings, Size, Source, Value, WordEntry,
    answer::written,
    memory::Stored,
    names,
    rates::{read_day, write_day},
};
use abacus_cas::{AngleUnit, Expr, Limits, parse};
use ron::value::RawValue;
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

/// Raised when an older Abacus could misread the file. The first version had no programmer mode, the
/// second no converter, the third no graph, the fourth no TI calculator, the fifth no dates,
/// the sixth no currencies, the seventh no HP calculator, the eighth no LCD setting, the ninth no
/// pages of the wide TI models, the tenth no REPL, and the eleventh no names of the user.
const VERSION: u32 = 12;

/// Taking factors out of a root is by far the slowest step. In a saved value, this was done.
const ALREADY_TIDY: Limits = Limits {
    root_factor: 100,
    ..Limits::DEFAULT
};

/// What is written.
#[derive(Serialize)]
struct File {
    version: u32,
    mode: Mode,
    angle: Unit,
    settings: Settings,
    history: Vec<SavedLine>,
    memory: Vec<SavedAnswer>,
    memory_numbers: Vec<u32>,
    words: SavedWords,
    word_numbers: Vec<u32>,
    units: SavedUnits,
    graph: SavedGraph,
    names: Vec<SavedName>,
    /// The history may not have its line any more.
    ans: Option<SavedValue>,
    word_ans: Option<String>,
}

/// A part of a file as text, so that one that cannot be read does not cost the others.
type Part = Option<Box<RawValue>>;

/// What is read. The first versions had fewer parts.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Parts {
    #[serde(deserialize_with = "present")]
    version: Part,
    #[serde(deserialize_with = "present")]
    mode: Part,
    #[serde(deserialize_with = "present")]
    angle: Part,
    #[serde(deserialize_with = "present")]
    settings: Part,
    #[serde(deserialize_with = "present")]
    history: Part,
    #[serde(deserialize_with = "present")]
    memory: Part,
    #[serde(deserialize_with = "present")]
    memory_numbers: Part,
    #[serde(deserialize_with = "present")]
    words: Part,
    #[serde(deserialize_with = "present")]
    word_numbers: Part,
    #[serde(deserialize_with = "present")]
    units: Part,
    #[serde(deserialize_with = "present")]
    graph: Part,
    #[serde(deserialize_with = "present")]
    names: Part,
    #[serde(deserialize_with = "present")]
    ans: Part,
    #[serde(deserialize_with = "present")]
    word_ans: Part,
}

/// Reads a part that is there. The file does not say `Some`.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Part, D::Error> {
    Box::<RawValue>::deserialize(deserializer).map(Some)
}

/// Reads parts, and notes whether all of them could be read.
struct Reader {
    is_whole: bool,
}

impl Reader {
    fn note<T>(&mut self, read: Option<T>) -> Option<T> {
        self.is_whole &= read.is_some();
        read
    }

    fn part<T: DeserializeOwned>(&mut self, part: Part) -> Option<T> {
        self.note(part.and_then(|part| part.into_rust().ok()))
    }

    /// The same for a part that older files do not have.
    fn newer_part<T: DeserializeOwned + Default>(&mut self, part: Part) -> T {
        match part {
            Some(part) => self.part(Some(part)).unwrap_or_default(),
            None => T::default(),
        }
    }

    /// Reads the value of `ans`. Older files do not have it, but the history may.
    fn ans<S: DeserializeOwned, T>(
        &mut self,
        part: Part,
        read: impl FnOnce(S) -> Option<T>,
        of_history: Option<T>,
    ) -> Option<T> {
        if part.is_none() {
            return of_history;
        }
        match self.part::<Option<S>>(part) {
            Some(Some(saved)) => self.note(read(saved)).or(of_history),
            // There was none yet.
            Some(None) => None,
            None => of_history,
        }
    }

    /// Reads a list, and leaves out what cannot be read.
    fn list<T>(&mut self, part: Part, mut read: impl FnMut(&RawValue) -> Option<T>) -> Vec<T> {
        let entries: Vec<Box<RawValue>> = self.part(part).unwrap_or_default();
        let entries = entries.iter().map(|entry| self.note(read(entry)));
        entries.collect::<Vec<_>>().into_iter().flatten().collect()
    }
}

#[derive(Default, Serialize, Deserialize)]
struct SavedGraph {
    lines: Vec<SavedCurve>,
    chosen: usize,
    view: Option<SavedView>,
    area: Option<SavedArea>,
}

#[derive(Serialize, Deserialize)]
struct SavedCurve {
    line: String,
    color: usize,
    is_shown: bool,
    range: (String, String),
}

/// Lists instead of pairs, so that views of another kind can be saved the same way.
#[derive(Serialize, Deserialize)]
struct SavedView {
    kind: String,
    center: Vec<f64>,
    scale: Vec<f64>,
    size: Vec<f64>,
}

#[derive(Serialize, Deserialize)]
struct SavedArea {
    curve: usize,
    against: Option<usize>,
    edges: (String, String),
}

/// How the converter was left. Quantities without a pair have their first one.
#[derive(Default, Serialize, Deserialize)]
struct SavedUnits {
    quantity: String,
    pairs: Vec<SavedPair>,
}

/// The names of a quantity and the symbols of its units.
#[derive(Serialize, Deserialize)]
struct SavedPair {
    quantity: String,
    from: String,
    to: String,
}

#[derive(Serialize, Deserialize)]
enum SavedLine {
    Exact(Box<SavedEntry>),
    Word(SavedWordEntry),
}

/// How programmer mode was left. Numbers that are not cut are saved as text.
#[derive(Default, Serialize, Deserialize)]
struct SavedWords {
    kind: SavedKind,
    memory: Vec<String>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct SavedKind {
    base: u32,
    bits: u32,
    signed: bool,
}

/// The answer is calculated again.
#[derive(Serialize, Deserialize)]
struct SavedWordEntry {
    line: String,
    kind: SavedKind,
    known: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct SavedEntry {
    line: String,
    known: Vec<(String, SavedValue)>,
    answer: SavedAnswer,
    /// Its units in the converter, and the answer in the second one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    converted: Option<(SavedPair, SavedAnswer)>,
    /// The day of its exchange rates, and where they are from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rates: Option<(String, Source)>,
}

/// A name of the user.
#[derive(Serialize, Deserialize)]
enum SavedName {
    Value {
        name: String,
        answer: SavedAnswer,
    },
    Function {
        name: String,
        parameters: Vec<String>,
        body: String,
    },
}

/// Exact values are saved the way the library writes them, with angles in radians.
#[derive(Serialize, Deserialize)]
struct SavedValue {
    exact: String,
    is_decimal: bool,
}

#[derive(Serialize, Deserialize)]
struct SavedAnswer {
    value: SavedValue,
    angle: Unit,
    /// The number, and whether it was rounded.
    decimal: Option<(String, bool)>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Unit {
    Degrees,
    Radians,
    Gradians,
}

impl From<AngleUnit> for Unit {
    fn from(unit: AngleUnit) -> Self {
        match unit {
            AngleUnit::Degrees => Self::Degrees,
            AngleUnit::Radians => Self::Radians,
            AngleUnit::Gradians => Self::Gradians,
        }
    }
}

impl From<Unit> for AngleUnit {
    fn from(unit: Unit) -> Self {
        match unit {
            Unit::Degrees => Self::Degrees,
            Unit::Radians => Self::Radians,
            Unit::Gradians => Self::Gradians,
        }
    }
}

impl Default for SavedKind {
    fn default() -> Self {
        Self::new(Base::default(), Kind::default())
    }
}

impl SavedKind {
    fn new(base: Base, kind: Kind) -> Self {
        Self {
            base: base.radix(),
            bits: kind.size.bits(),
            signed: kind.signed,
        }
    }

    fn read(self) -> Option<(Base, Kind)> {
        let base = Base::ALL.into_iter().find(|base| base.radix() == self.base);
        let size = Size::ALL.into_iter().find(|size| size.bits() == self.bits);
        let signed = self.signed;
        Some((
            base?,
            Kind {
                size: size?,
                signed,
            },
        ))
    }
}

fn read_exact(text: &str) -> Option<Exact> {
    text.parse::<i128>().ok().map(Exact::from)
}

fn read_quantity(name: &str) -> Option<Quantity> {
    let mut all = Quantity::ALL.into_iter();
    all.find(|quantity| quantity.name() == name)
}

/// The kind of view that there is so far.
const PLANE: &str = "plane";

impl SavedGraph {
    fn new(graph: &Graph) -> Self {
        let view = graph.view();
        Self {
            lines: (graph.saved_lines())
                .map(|(line, color, is_shown, [from, to])| SavedCurve {
                    line: line.into(),
                    color,
                    is_shown,
                    range: (from.clone(), to.clone()),
                })
                .collect(),
            chosen: graph.chosen(),
            view: Some(SavedView {
                kind: PLANE.into(),
                center: view.center.into(),
                scale: view.scale.into(),
                size: view.size.into(),
            }),
            area: graph.area().map(|area| {
                let [from, to] = area.edges().map(String::from);
                SavedArea {
                    curve: area.curve,
                    against: area.against,
                    edges: (from, to),
                }
            }),
        }
    }

    fn read(self) -> Graph {
        let mut graph = Graph::default();
        for line in self.lines {
            let (from, to) = line.range;
            graph.restore(&line.line, line.color, line.is_shown, [from, to]);
        }
        let area = self.area.map(|area| {
            let (from, to) = area.edges;
            (area.curve, area.against, [from, to])
        });
        graph.restore_rest(self.chosen, self.view.and_then(SavedView::read), area);
        graph
    }
}

impl SavedView {
    fn read(self) -> Option<Plane> {
        if self.kind != PLANE {
            return None;
        }
        Some(Plane {
            center: self.center.try_into().ok()?,
            scale: self.scale.try_into().ok()?,
            size: self.size.try_into().ok()?,
        })
    }
}

impl SavedPair {
    fn new(pair: Pair) -> Self {
        Self {
            quantity: pair.from.quantity().name().into(),
            from: pair.from.symbol().into(),
            to: pair.to.symbol().into(),
        }
    }

    fn read(&self) -> Option<Pair> {
        let quantity = read_quantity(&self.quantity)?;
        let (from, to) = (quantity.unit(&self.from)?, quantity.unit(&self.to)?);
        (from != to).then_some(Pair { from, to })
    }
}

impl SavedWordEntry {
    fn new(entry: &WordEntry) -> Self {
        let known = entry.known.iter();
        Self {
            line: entry.line.clone(),
            kind: SavedKind::new(entry.base, entry.kind),
            known: known
                .map(|(name, value)| (name.clone(), value.to_string()))
                .collect(),
        }
    }

    fn read(self) -> Option<WordEntry> {
        let (base, kind) = self.kind.read()?;
        let known = self.known.into_iter();
        let known = known.map(|(name, value)| Some((name, read_exact(&value)?)));
        let known = known.collect::<Option<Vec<_>>>()?;
        let names = known.iter();
        let names: Vec<_> = names
            .map(|(name, value)| abacus_words::Known {
                name,
                value: *value,
            })
            .collect();
        let answer = abacus_words::calculate(&self.line, base, kind, &names).ok()?;
        Some(WordEntry {
            line: self.line,
            base,
            kind,
            known,
            answer,
        })
    }
}

impl SavedLine {
    fn new(entry: &Entry) -> Self {
        match entry {
            Entry::Exact(entry) => Self::Exact(Box::new(SavedEntry::new(entry))),
            Entry::Word(entry) => Self::Word(SavedWordEntry::new(entry)),
        }
    }

    fn read(self) -> Option<Entry> {
        match self {
            Self::Exact(entry) => entry.read().map(Entry::Exact),
            Self::Word(entry) => entry.read().map(Entry::Word),
        }
    }
}

impl SavedValue {
    fn new(value: &Value) -> Self {
        Self {
            exact: value.expr.to_string(),
            is_decimal: value.is_decimal,
        }
    }

    fn read(&self) -> Option<Value> {
        let typed = parse(&self.exact, &Limits::DEFAULT).ok()?;
        let tidy = |limits| {
            let angle = AngleUnit::Radians;
            typed.tidy(&abacus_cas::Settings { angle, limits }).ok()
        };
        // It was tidy when it was written, and it still is if it reads the same.
        let quick = tidy(ALREADY_TIDY).filter(|expr: &Expr| expr.to_string() == self.exact);
        Some(Value {
            expr: quick.or_else(|| tidy(Limits::DEFAULT))?,
            is_decimal: self.is_decimal,
        })
    }
}

impl SavedAnswer {
    fn new(answer: &Answer) -> Self {
        let decimal = answer.decimal.as_ref();
        Self {
            value: SavedValue::new(&answer.value()),
            angle: answer.angle.into(),
            decimal: decimal.map(|decimal| (decimal.text.clone(), decimal.rounded)),
        }
    }

    fn read(self) -> Option<Answer> {
        let value = self.value.read()?;
        let decimal = match self.decimal {
            Some((text, rounded)) => {
                let is_number = text.contains(|c: char| c.is_ascii_digit())
                    && text
                        .chars()
                        .all(|c| c.is_ascii_digit() || ".e-".contains(c));
                Some(is_number.then_some(DecimalText { text, rounded })?)
            }
            None => None,
        };
        written(value, self.angle.into(), decimal, &ALREADY_TIDY).ok()
    }
}

impl SavedName {
    fn new(own: &Own) -> Self {
        let name = own.name.clone();
        match &own.meaning {
            Meaning::Value(answer) => Self::Value {
                name,
                answer: SavedAnswer::new(answer),
            },
            Meaning::Function { parameters, body } => Self::Function {
                name,
                parameters: parameters.clone(),
                body: body.clone(),
            },
        }
    }

    /// A name that the user could have given.
    fn read(self) -> Option<Own> {
        let (name, meaning) = match self {
            Self::Value { name, answer } => (name, Meaning::Value(answer.read()?)),
            Self::Function {
                name,
                parameters,
                body,
            } => (name, Meaning::Function { parameters, body }),
        };
        Some(Own { name, meaning }).filter(names::can_be)
    }
}

impl SavedEntry {
    fn new(entry: &ExactEntry) -> Self {
        let known = entry.known.iter();
        Self {
            line: entry.line.clone(),
            known: known
                .map(|known| (known.name.clone(), SavedValue::new(&known.value)))
                .collect(),
            answer: SavedAnswer::new(&entry.answer),
            converted: (entry.converted.as_ref())
                .map(|converted| (SavedPair::new(converted.0), SavedAnswer::new(&converted.1))),
            rates: (entry.rates).map(|rates| (write_day(rates.day), rates.source)),
        }
    }

    fn read(self) -> Option<ExactEntry> {
        let known = self.known.into_iter().map(|(name, value)| {
            let value = value.read()?;
            Some(Known { name, value })
        });
        let converted = match self.converted {
            Some((pair, answer)) => Some(Box::new((pair.read()?, answer.read()?))),
            None => None,
        };
        let rates = match self.rates {
            Some((day, source)) => Some(RatesFrom {
                day: read_day(&day)?,
                source,
            }),
            None => None,
        };
        Some(ExactEntry {
            line: self.line,
            known: known.collect::<Option<_>>()?,
            answer: self.answer.read()?,
            converted,
            rates,
        })
    }
}

impl Session {
    /// Everything that is kept between runs, as text.
    pub fn to_text(&self) -> String {
        self.to_text_in(self.mode)
    }

    /// The same, but it will start in another mode.
    pub fn to_text_in(&self, mode: Mode) -> String {
        let file = File {
            version: VERSION,
            mode,
            angle: self.angle.into(),
            settings: self.settings.clone(),
            history: self.history.iter().map(SavedLine::new).collect(),
            memory: self.memory().iter().map(SavedAnswer::new).collect(),
            memory_numbers: self.memory.numbers().to_vec(),
            words: SavedWords {
                kind: SavedKind::new(self.words.base, self.words.kind),
                memory: (self.words.memory().iter()).map(Exact::to_string).collect(),
            },
            word_numbers: self.words.memory.numbers().to_vec(),
            units: SavedUnits {
                quantity: self.units.quantity.name().into(),
                pairs: self.units.pairs.map(SavedPair::new).into(),
            },
            graph: SavedGraph::new(&self.graph),
            names: self.own.iter().map(SavedName::new).collect(),
            ans: self.latest.as_ref().map(SavedValue::new),
            word_ans: self.words.latest.as_ref().map(Exact::to_string),
        };
        ron::to_string(&file).unwrap_or_default()
    }

    /// Reads what [`Session::to_text`] wrote, as far as possible.
    pub fn from_text(text: &str) -> Self {
        Self::read(text).0
    }

    /// The same. Also says whether everything could be read.
    pub fn read(text: &str) -> (Self, bool) {
        let mut reader = Reader { is_whole: true };
        let parts = reader.note(ron::from_str::<Parts>(text).ok());
        let Some(parts) = parts else {
            return (Self::default(), false);
        };
        let version: u32 = reader.part(parts.version).unwrap_or(VERSION);
        reader.is_whole &= version <= VERSION;

        let settings: Settings = reader.part(parts.settings).unwrap_or_default();
        let settings = settings.in_range();
        let history = reader.list(parts.history, |entry| {
            // The first version had only one kind of them.
            if version == 1 {
                let entry: SavedEntry = entry.into_rust().ok()?;
                return entry.read().map(Entry::Exact);
            }
            entry.into_rust::<SavedLine>().ok()?.read()
        });
        let latest = history.iter().rev().find_map(|entry| match entry {
            // A formula is no answer to go on from.
            Entry::Exact(entry) if names::defines_function(&entry.line) => None,
            Entry::Exact(entry) => Some(entry.answer.value()),
            Entry::Word(_) => None,
        });
        let latest_word = history.iter().rev().find_map(|entry| match entry {
            Entry::Exact(_) => None,
            Entry::Word(entry) => Some(entry.answer.word.exact()),
        });
        let latest = reader.ans(parts.ans, |value: SavedValue| value.read(), latest);
        let latest_word = reader.ans(
            parts.word_ans,
            |text: String| read_exact(&text),
            latest_word,
        );
        let memory = reader.list(parts.memory, |answer| {
            answer.into_rust::<SavedAnswer>().ok()?.read()
        });
        let numbers = reader.newer_part(parts.memory_numbers);
        let mut own: Vec<Own> = Vec::new();
        if parts.names.is_some() {
            for one in reader.list(parts.names, |name| {
                name.into_rust::<SavedName>().ok()?.read()
            }) {
                let is_new = own.iter().all(|other| other.name != one.name);
                own.extend(reader.note(is_new.then_some(one)));
            }
        }
        let angle = reader
            .part(parts.angle)
            .map_or(AngleUnit::Degrees, Unit::into);
        let mut session = Self {
            // Scientific mode can do everything that standard mode can.
            exact_mode: Mode::Scientific,
            angle,
            history,
            memory: Stored::new(memory, numbers),
            latest,
            own,
            graph: reader.newer_part::<SavedGraph>(parts.graph).read(),
            ..Self::default()
        };
        let mode = reader.part(parts.mode).unwrap_or(Mode::Standard);
        session.set_mode(settings.start_mode.unwrap_or(mode));
        session.settings = settings;
        let units: SavedUnits = reader.newer_part(parts.units);
        for pair in &units.pairs {
            if let Some(pair) = reader.note(pair.read()) {
                session.units.set(pair);
            }
        }
        let quantity = read_quantity(&units.quantity);
        session.units.quantity = quantity.unwrap_or(Quantity::Length);
        session.convert_zero();
        let words: SavedWords = reader.newer_part(parts.words);
        let numbers = reader.newer_part(parts.word_numbers);
        if let Some((base, kind)) = reader.note(words.kind.read()) {
            (session.words.base, session.words.kind) = (base, kind);
        }
        let memory = words.memory.iter();
        let memory = memory.filter_map(|text| reader.note(read_exact(text)));
        session.words.memory = Stored::new(memory.collect(), numbers);
        session.words.set_latest(latest_word);
        session.trim_history();
        session.forget_known();
        (session, reader.is_whole)
    }
}
