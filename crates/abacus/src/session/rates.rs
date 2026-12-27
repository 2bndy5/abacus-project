//! Exchange rates: reading and checking them, and when to get new ones.

use super::{Date, DecimalText, Mode, Quantity, Session, Unit, answer::Job, answer::decimal_form};
use super::{Pair, Shown};
use abacus_cas::{Error, Expr, Limits};
use abacus_units::Rates;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// The longest table that is read, in bytes. Real ones have less than 3 KB.
pub const LONGEST_TABLE: usize = 64 << 10;

/// A shorter table is broken.
const FEWEST: usize = 20;

/// The currency that no table is without.
const DOLLAR: &str = "USD";

/// After so many days, rates are old.
const OLD: u32 = 7;

/// How many seconds to wait after a failure.
const PAUSE: u64 = 3600;

/// How many digits an amount below 1 has.
const SMALL_DIGITS: usize = 4;

/// When something happens. The window tells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    /// The date where the computer is.
    pub day: Date,
    /// The seconds since 1970.
    pub seconds: u64,
}

/// Where rates are from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// The European Central Bank itself. Browsers may not read its table.
    CentralBank,
    /// Passes on the rates of the bank.
    Frankfurter,
}

impl Source {
    /// Those that can be asked. The first one is the default.
    pub const AVAILABLE: &'static [Self] = if cfg!(target_arch = "wasm32") {
        &[Self::Frankfurter]
    } else {
        &[Self::CentralBank, Self::Frankfurter]
    };

    /// The address of its table.
    pub fn url(self) -> &'static str {
        match self {
            Self::CentralBank => "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml",
            Self::Frankfurter => "https://api.frankfurter.dev/v2/providers/ecb/rates",
        }
    }

    /// The name of its server, as a person would write it.
    pub fn host(self) -> &'static str {
        match self {
            Self::CentralBank => "ecb.europa.eu",
            Self::Frankfurter => "api.frankfurter.dev",
        }
    }

    /// What its rates are called.
    pub fn name(self) -> &'static str {
        match self {
            Self::CentralBank => "ECB",
            Self::Frankfurter => "ECB via Frankfurter",
        }
    }

    /// Takes a table apart: its day, and codes with their rates.
    fn read(self, text: &str) -> Option<(Date, Vec<(&str, &str)>)> {
        match self {
            Self::CentralBank => read_xml(text),
            Self::Frankfurter => read_json(text),
        }
    }
}

impl Default for Source {
    fn default() -> Self {
        Self::AVAILABLE[0]
    }
}

/// When to get exchange rates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fetching {
    /// The owner was not asked yet, so never.
    #[default]
    Unasked,
    /// Once a day, while currencies are shown.
    Daily,
    /// When a key is pressed.
    ByHand,
    /// Never.
    Never,
}

/// Which rates were used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatesFrom {
    /// The day they are of.
    pub day: Date,
    /// Who they are from.
    pub source: Source,
}

/// What there is to say about the rates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RatesNote {
    /// The owner has to be asked first.
    Ask,
    /// There are none, but they are coming.
    Getting,
    /// There are none, and they could not be fetched.
    Failed,
    /// There are none before a key is pressed.
    ByHand,
    /// There are none, and the settings do not allow to get them.
    Never,
    /// There are some.
    From {
        /// Those of the shown answer.
        rates: RatesFrom,
        /// Whether they are more than 7 days old.
        is_old: bool,
        /// Whether newer ones could not be fetched.
        has_failed: bool,
    },
}

/// A table that was checked.
#[derive(Clone, Debug, PartialEq)]
pub struct RateTable {
    /// What a conversion needs.
    pub rates: Rates,
    /// Where they are from.
    pub from: RatesFrom,
    /// The same as they were sent, to save them.
    texts: Vec<(String, String)>,
}

impl RateTable {
    /// Checks a table. `None` means that something is wrong with it.
    fn new(source: Source, day: Date, texts: &[(&str, &str)]) -> Option<Self> {
        let is_ours = |code: &str| Quantity::Currency.unit(code).is_some();
        let texts = texts.iter().filter(|(code, _)| is_ours(code));
        let texts: Vec<_> = texts.copied().collect();
        // Counting them finds bad rates and currencies that are there twice. `Rates` skips the euro,
        // which some tables have, too. It must be 1, or the others are not for one euro.
        let euros = texts.iter().filter(|(code, _)| *code == "EUR");
        let mut euros = euros.map(|(_, rate)| rate.parse::<f64>());
        let has_euro = match euros.next() {
            Some(Ok(1.0)) => true,
            Some(_) => return None,
            None => false,
        };
        if euros.next().is_some() {
            return None;
        }
        let rates = Rates::new(texts.iter().copied());
        let has_dollar = Quantity::Currency
            .unit(DOLLAR)
            .is_some_and(|d| rates.has(d));
        if rates.len() + usize::from(has_euro) != texts.len() || rates.len() < FEWEST || !has_dollar
        {
            return None;
        }
        let texts = texts.into_iter();
        Some(Self {
            rates,
            from: RatesFrom { day, source },
            texts: texts
                .map(|(code, rate)| (code.into(), rate.into()))
                .collect(),
        })
    }
}

/// Reads `2026-12-24`.
pub(super) fn read_day(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let mut part = |length: usize| {
        let part = parts.next()?;
        let is_number = part.len() == length && part.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then(|| part.parse::<u16>().ok()).flatten()
    };
    let (year, month, day) = (part(4)?, part(2)?, part(2)?);
    let date = Date::new(year, month.try_into().ok()?, day.try_into().ok()?);
    date.filter(|_| parts.next().is_none())
}

/// Reads the table of the bank. It has a tag `<Cube currency='USD' rate='1.0695'/>` for each
/// currency, inside of `<Cube time='2026-12-24'>`.
fn read_xml(text: &str) -> Option<(Date, Vec<(&str, &str)>)> {
    // Otherwise the rest is missing.
    if !text.trim_end().ends_with("Envelope>") {
        return None;
    }
    let (mut day, mut rates) = (None, Vec::new());
    for tag in text.split('<').filter_map(|tag| tag.strip_prefix("Cube ")) {
        let (tag, _) = tag.split_once('>')?;
        let attribute = |name: &str| {
            let (_, value) = tag.split_once(name)?;
            let value = value.strip_prefix('=')?;
            let quote = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
            value[1..].split_once(quote).map(|(value, _)| value)
        };
        if let Some(time) = attribute("time") {
            if day.is_some() {
                return None;
            }
            day = Some(read_day(time)?);
        } else {
            rates.push((attribute("currency")?, attribute("rate")?));
        }
    }
    Some((day?, rates))
}

/// Reads a list of `{"date":"2026-12-24","base":"EUR","quote":"USD","rate":1.0695}`.
fn read_json(text: &str) -> Option<(Date, Vec<(&str, &str)>)> {
    let list = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut all = Vec::new();
    for object in list.split('}') {
        let Some((_, object)) = object.split_once('{') else {
            // After the last one.
            continue;
        };
        let field = |name: &str| {
            let mut fields = object.split(',').filter_map(|field| field.split_once(':'));
            let (_, value) = fields.find(|(key, _)| unquoted(key.trim()) == Some(name))?;
            Some(value.trim())
        };
        if unquoted(field("base")?)? != "EUR" {
            return None;
        }
        let day = read_day(unquoted(field("date")?)?)?;
        all.push((day, unquoted(field("quote")?)?, field("rate")?));
    }
    // One that has no newer rate must not look like the others.
    let day = all.iter().map(|(day, ..)| *day).max()?;
    let rates = all.into_iter().filter(|(other, ..)| *other == day);
    Some((day, rates.map(|(_, code, rate)| (code, rate)).collect()))
}

fn unquoted(text: &str) -> Option<&str> {
    text.strip_prefix('"')?.strip_suffix('"')
}

/// The rates, and how getting them went.
#[derive(Debug, Default)]
pub(super) struct Exchange {
    pub(super) table: Option<Arc<RateTable>>,
    /// The day when the table was fetched.
    fetched: Option<Date>,
    /// Who could not be reached last, and the second of it.
    failed: Option<(Source, u64)>,
    /// Who was asked and has not answered yet.
    asked: Option<Source>,
}

/// How rates are saved.
#[derive(Serialize, Deserialize)]
struct SavedRates {
    source: Source,
    day: String,
    rates: Vec<(String, String)>,
    fetched: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedExchange {
    table: Option<SavedRates>,
    failed: Option<(Source, u64)>,
}

/// Writes `2026-12-24`.
pub(super) fn write_day(day: Date) -> String {
    format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
}

impl Exchange {
    fn to_text(&self) -> String {
        let table = self.table.as_ref().map(|table| SavedRates {
            source: table.from.source,
            day: write_day(table.from.day),
            rates: table.texts.clone(),
            fetched: self.fetched.map(write_day),
        });
        let failed = self.failed;
        ron::to_string(&SavedExchange { table, failed }).unwrap_or_default()
    }

    fn from_text(text: &str) -> Self {
        let saved: SavedExchange = ron::from_str(text).unwrap_or_default();
        let fetched = saved.table.as_ref().and_then(|table| table.fetched.clone());
        let table = saved.table.and_then(|table| {
            let texts = table.rates.iter();
            let texts: Vec<_> = texts.map(|(code, rate)| (&**code, &**rate)).collect();
            RateTable::new(table.source, read_day(&table.day)?, &texts)
        });
        Self {
            fetched: fetched
                .and_then(|day| read_day(&day))
                .filter(|_| table.is_some()),
            table: table.map(Arc::new),
            failed: saved.failed,
            asked: None,
        }
    }

    /// Whether it is time to ask.
    fn is_due(&self, source: Source, now: Moment) -> bool {
        // Times in the future are from a wrong clock, and count as none.
        let failed = self.failed.filter(|(other, _)| *other == source);
        let has_just_failed = failed
            .and_then(|(_, then)| now.seconds.checked_sub(then))
            .is_some_and(|since| since < PAUSE);
        let is_from_source = (self.table.as_ref()).is_some_and(|table| table.from.source == source);
        let has_succeeded = is_from_source && self.fetched == Some(now.day);
        self.asked.is_none() && !has_just_failed && !has_succeeded
    }

    /// Reads a table, and takes it if it is a good one. Returns whether it is.
    fn take(&mut self, source: Source, text: &str, now: Moment) -> bool {
        if text.len() > LONGEST_TABLE {
            return false;
        }
        let read = source.read(text);
        let table = read.and_then(|(day, texts)| RateTable::new(source, day, &texts));
        let last = now.day.number().saturating_add(1);
        let Some(table) = table.filter(|table| table.from.day.number() <= last) else {
            return false;
        };
        // A saved day that is wrong must not stop it for ever.
        let saved = (self.table.as_ref())
            .map(|table| table.from)
            .filter(|from| from.source == source && from.day.number() <= last);
        if saved.is_some_and(|saved| table.from.day < saved.day) {
            return false;
        }
        self.table = Some(Arc::new(table));
        self.fetched = Some(now.day);
        true
    }
}

/// Whether a pair can only be converted with rates.
pub(super) fn is_money(pair: Pair) -> bool {
    pair.from.quantity() == Quantity::Currency
}

/// How many decimals prices have.
fn decimals(unit: &Unit) -> usize {
    match unit.symbol() {
        "JPY" | "KRW" | "ISK" => 0,
        _ => 2,
    }
}

/// Writes an amount: with two decimals or none, or with a few digits if it is below 1.
pub(super) fn amount(
    value: &Expr,
    unit: &Unit,
    digits: usize,
    limits: &Limits,
) -> Result<DecimalText, Error> {
    let whole = decimal_form(value, digits, limits)?;
    if whole.text.contains("e-") {
        return decimal_form(value, SMALL_DIGITS.min(digits), limits);
    }
    if whole.text.contains('e') {
        return Ok(whole);
    }
    let text = whole.text.trim_start_matches('-');
    let before = text.split('.').next().unwrap_or(text);
    let decimals = decimals(unit);
    let needed = if before == "0" {
        SMALL_DIGITS
    } else {
        before.len() + decimals
    };
    // If the value has less digits than that, this changes nothing.
    let mut amount = decimal_form(value, needed.min(digits), limits)?;
    if needed <= digits {
        if before != "0" && amount.text.contains('e') {
            // 9.7 yen became 1e1.
            let sign = if amount.text.starts_with('-') {
                "-"
            } else {
                ""
            };
            amount.text = format!("{sign}1{}", "0".repeat(before.len()));
        }
        pad(&mut amount, decimals);
    }
    Ok(amount)
}

/// Adds zeros up to so many decimals, but not to a whole amount that is exact.
fn pad(amount: &mut DecimalText, decimals: usize) {
    let after = amount.text.split_once('.').map(|(_, after)| after.len());
    if decimals == 0 || (after.is_none() && !amount.rounded) {
        return;
    }
    if after.is_none() {
        amount.text.push('.');
    }
    let missing = decimals.saturating_sub(after.unwrap_or(0));
    amount.text.extend(std::iter::repeat_n('0', missing));
}

impl Session {
    fn shows_money(&self) -> bool {
        self.mode == Mode::Converter && is_money(self.pair())
    }

    /// What to say about the rates, if currencies are shown.
    pub fn rates_note(&self, now: Moment) -> Option<RatesNote> {
        if !self.shows_money() {
            return None;
        }
        let shown = self.converted().and_then(|converted| converted.rates);
        let table = self.exchange.table.as_ref().map(|table| table.from);
        let rates = shown.or(table);
        let source = self.settings.source;
        let has_failed = (self.exchange.failed).is_some_and(|(other, _)| other == source);
        if self.settings.fetching == Fetching::Unasked {
            return Some(RatesNote::Ask);
        }
        if let Some(rates) = rates {
            let age = now.day.number().saturating_sub(rates.day.number());
            return Some(RatesNote::From {
                rates,
                is_old: age > OLD,
                has_failed,
            });
        }
        Some(match self.settings.fetching {
            Fetching::Never => RatesNote::Never,
            _ if self.is_getting_rates() => RatesNote::Getting,
            _ if has_failed => RatesNote::Failed,
            Fetching::ByHand => RatesNote::ByHand,
            Fetching::Daily | Fetching::Unasked => RatesNote::Getting,
        })
    }

    /// Whether rates were asked for and are still to come.
    pub fn is_getting_rates(&self) -> bool {
        self.exchange.asked.is_some()
    }

    /// The source to ask for rates now, if any. After it, the session waits for
    /// [`Session::finish_rates`].
    pub fn rates_to_get(&mut self, now: Moment) -> Option<Source> {
        let source = self.settings.source;
        let is_daily = self.settings.fetching == Fetching::Daily;
        if !is_daily || !self.shows_money() || !self.exchange.is_due(source, now) {
            return None;
        }
        self.exchange.asked = Some(source);
        Some(source)
    }

    /// The same for the key that gets rates at once.
    pub fn get_rates(&mut self) -> Option<Source> {
        let is_allowed = matches!(self.settings.fetching, Fetching::Daily | Fetching::ByHand);
        if !is_allowed || !self.shows_money() || self.is_getting_rates() {
            return None;
        }
        self.exchange.asked = Some(self.settings.source);
        self.exchange.asked
    }

    /// Takes the answer of a source, which is `None` if there was none. What nobody waits for is
    /// thrown away.
    pub fn finish_rates(&mut self, source: Source, text: Option<&str>, now: Moment) -> Option<Job> {
        self.exchange.asked.take_if(|asked| *asked == source)?;
        if text.is_some_and(|text| self.exchange.take(source, text, now)) {
            self.exchange.failed = None;
            return self.use_rates();
        }
        self.exchange.failed = Some((source, now.seconds));
        None
    }

    /// Forgets what was asked for, if the settings do not allow it any more.
    pub(super) fn check_asked(&mut self) {
        let (source, fetching) = (self.settings.source, self.settings.fetching);
        let is_allowed = !matches!(fetching, Fetching::Never | Fetching::Unasked);
        self.exchange
            .asked
            .take_if(|asked| *asked != source || !is_allowed);
    }

    /// Converts what is not finished with new rates.
    pub(super) fn use_rates(&mut self) -> Option<Job> {
        self.convert_zero();
        let pair = self.wanted_pair().or(self.left_pair);
        if self.is_apart() {
            // A mode with a line of its own is shown. The other line gets them when it is back.
            self.has_missed_rates = true;
            return self.restart_apart();
        }
        if !pair.is_some_and(is_money) || self.is_empty() {
            return None;
        }
        // What is still being calculated has no rates, or old ones.
        let is_final = self.is_working || self.is_done || self.is_recalled;
        if self.is_waiting && is_final {
            return Some(self.job(true));
        }
        if matches!(self.shown, Shown::Mistake(_)) {
            // `=` was pressed too early.
            self.is_working = !self.is_done && !self.is_recalled;
            return Some(self.job(true));
        }
        if self.is_done || self.is_recalled {
            return None;
        }
        self.preview()
    }

    /// Calculates the line of another mode again if that is still under way, since its answer would
    /// have old rates and count as finished.
    fn restart_apart(&mut self) -> Option<Job> {
        let pair = self.job_pair.or(self.left_pair);
        if !self.is_waiting || !pair.is_some_and(is_money) {
            return None;
        }
        let is_final = self.is_working || self.is_done || self.is_recalled;
        if self.job_pair.is_none() {
            return Some(self.job(is_final));
        }
        let shown = std::mem::replace(&mut self.mode, Mode::Converter);
        let job = self.job(is_final);
        self.mode = shown;
        Some(job)
    }

    /// The rates as text, to keep them between runs.
    pub fn rates_to_text(&self) -> String {
        self.exchange.to_text()
    }

    /// Takes what [`Session::rates_to_text`] wrote. If it cannot be read, there are no rates.
    pub fn restore_rates(&mut self, text: &str) {
        self.exchange = Exchange::from_text(text);
        self.convert_zero();
    }
}
