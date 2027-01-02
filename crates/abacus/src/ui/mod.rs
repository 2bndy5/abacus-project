//! The window.

mod about;
mod clipboard;
mod complete;
mod curves;
mod dates;
mod display;
mod fonts;
mod graph;
mod grid;
mod handles;
mod hp;
mod hp_input;
mod hp_menu;
mod hp_mode;
pub mod keypad;
#[cfg(target_arch = "wasm32")]
mod page;
mod panel;
mod repl;
mod settings;
mod shade;
mod theme;
mod ti;
mod ti_files;
mod ti_input;
mod ti_menu;
mod ti_mode;
mod ti_wide;
mod units;
mod words;

use crate::fetch::{Fetch, Offline, Online};
use crate::hp::store::Store as HpStore;
use crate::hp::{Hp, HpModel};
use crate::session::{
    self, Action, Area, Base, Date, DateField, DatesAction, Edit, Entry, Fetching, Form,
    GraphAction, GraphJob, Job, Line, MemoryJob, MemoryKey, Mode, Moment, Part, Place, RatesNote,
    Session, Settings, Size, Source, Worker,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::start::Start;
use crate::start::{Address, Step};
use crate::ti::Ti;
use crate::ti::store::Store;
use crate::today;
use abacus_cas::AngleUnit;
use abacus_icons::icons;
use complete::Complete;
use eframe::egui::{
    self, Align2, Context, Event, FocusDirection, Key, Modifiers, Popup, PopupCloseBehavior,
    Rangef, Rect, Response, Stroke, Ui, Vec2, ViewportCommand, WindowLevel, pos2, vec2,
};
pub use hp_mode::HpCommand;
use hp_mode::HpMode;
use keypad::{Button, Label, cell};
pub use panel::Panel;
use repl::Repl;
use std::collections::VecDeque;
use std::time::Duration;
use theme::Colors;
pub use ti_mode::TiCommand;
use ti_mode::TiMode;

/// Where the state is saved.
const STORAGE: &str = "abacus";
/// Where a state is kept that could not be read as a whole, with a number after it.
const STORAGE_UNREAD: &str = "abacus-unread";
/// Where the size to go back to is saved, in mini mode.
const STORAGE_SIZE: &str = "abacus-size";
/// Where the exchange rates are saved.
const STORAGE_RATES: &str = "abacus-rates";
/// How often to look whether it is time for new exchange rates.
const LOOK: Duration = Duration::from_secs(3600);
/// How long a calculation may take before the window says so, in seconds.
const SLOW: f64 = 0.15;
/// The space around everything.
const MARGIN: f32 = 4.0;
/// From this width on, the lists are beside the keys.
const WIDE: f32 = 600.0;
/// From this width on, a window that is too low for everything has the keys beside the line.
const BESIDE: f32 = 500.0;
/// The heights of the title, the line, and in programmer mode the notes and the row of tools.
const HEADER: f32 = 40.0;
const LINE: f32 = 32.0;
const NOTES: f32 = 28.0;
const TOOLS: f32 = 30.0;
/// The least height of the answer in programmer mode, and in the converter.
const LEAST_ANSWER: f32 = 36.0;
const LEAST_CONVERTED: f32 = 34.0;
/// The smallest useful window.
pub const SMALLEST: Vec2 = vec2(300.0, 460.0);
/// The window in mini mode, and how far it can shrink.
const MINI: [Vec2; 2] = [vec2(300.0, 240.0), vec2(220.0, 200.0)];
/// From this height on, it has the keys of standard mode.
const WITH_KEYS: f32 = 420.0;

/// What a key or a menu asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Something that changes the calculation or the settings.
    Act(Action),
    /// Switches between the first and second functions.
    Second,
    /// Sets the switches of the trigonometry menu.
    Switch {
        /// Whether it lists inverse functions.
        is_inverse: bool,
        /// Whether it lists hyperbolic functions.
        is_hyperbolic: bool,
    },
    /// Shows the bits in place of the keys of programmer mode, or the keys again.
    Bits(bool),
    /// Opens a list, or closes it if it covers the keys.
    Open(Panel),
    /// Shows the names of the user in place of the lines of the REPL, or hides them.
    Names,
    /// Opens the settings.
    Settings,
    /// Opens the about page.
    About,
    /// Closes what covers the keys.
    Close,
    /// Switches mini mode on or off.
    Mini,
    /// Shows the keys of graphing mode, or hides them.
    Keypad,
    /// Starts typing in a field.
    Field(Field),
    /// Ends that, or else clears the line.
    Leave,
    /// Copies the selection, or else the answer.
    Copy,
    /// Copies the selection and removes it.
    Cut,
    /// Asks for what was copied, to type it.
    Paste,
    /// Shows that this is possible, or hides it again.
    OfferPaste(bool),
    /// Copies the answer.
    CopyAnswer,
    /// Copies a text.
    CopyText(String),
    /// Something for the TI calculator.
    Ti(TiCommand),
    /// Something for the HP calculator.
    Hp(HpCommand),
    /// Writes the date of today in a field.
    Today(DateField),
    /// Gets new exchange rates.
    GetRates,
    /// Completes the name in the REPL. Moves the focus if there is none to complete.
    Accept,
    /// Chooses another name, or else goes to another line of the REPL.
    Choose {
        /// Whether that is the next one.
        is_next: bool,
    },
}

/// A field beside the lines of a graph, or in a form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The start of the range of a curve.
    From,
    /// Its end.
    To,
    /// The first edge of the area.
    First,
    /// The second one.
    Second,
    /// A date.
    Date(DateField),
    /// A part of the time that is added to a date.
    Amount(Part),
}

/// What must be there before a command can be followed.
enum WaitsFor {
    Nothing,
    /// The answer to `=`.
    Finished,
    /// The answer of the line, also while it is only a preview.
    Answer,
}

impl Command {
    fn waits_for(&self) -> WaitsFor {
        match self {
            Self::Copy
            | Self::CopyAnswer
            | Self::Act(Action::Memory(
                MemoryKey::Store | MemoryKey::Add(_) | MemoryKey::Subtract(_),
            )) => WaitsFor::Answer,
            // The text field changes the line as it is.
            Self::Act(Action::Edit(Edit::Select { .. } | Edit::Write { .. })) => WaitsFor::Nothing,
            Self::Act(
                Action::Edit(_)
                | Action::Equals
                | Action::EqualsSign
                | Action::UseName(_)
                | Action::ForgetName(_)
                | Action::Angle(_)
                | Action::Memory(_)
                | Action::Recall(_)
                | Action::Step(_)
                // What was typed before it belongs to the mode that was on then.
                | Action::Mode(_)
                | Action::Quantity(_)
                | Action::From(_)
                | Action::To(_)
                | Action::Swap
                | Action::Base(_)
                | Action::Size(_)
                | Action::Signed(_)
                | Action::Flip(_),
            )
            | Self::Accept
            | Self::Cut
            | Self::Choose { .. }
            | Self::Mini => WaitsFor::Finished,
            _ => WaitsFor::Nothing,
        }
    }
}

/// How the window was before mini mode, which shows the REPL.
#[derive(Clone, Copy)]
struct Before {
    size: Vec2,
    mode: Mode,
}

/// What the window shows, apart from the calculation.
#[derive(Default)]
struct View {
    is_second: bool,
    is_inverse: bool,
    is_hyperbolic: bool,
    is_wide: bool,
    /// Whether the line has the place of the title.
    is_untitled: bool,
    /// Whether programmer mode shows bits in place of keys.
    is_bits: bool,
    /// Whether graphing mode shows its keys.
    is_keypad: bool,
    /// What the pointer is dragging in the graph.
    dragged: Option<graph::Dragged>,
    /// The place on a curve that it is at.
    pointed: Option<Place>,
    panel: Panel,
    /// Whether the list covers the keys.
    is_open: bool,
    /// Whether the REPL shows the names of the user.
    has_names: bool,
    is_settings: bool,
    is_about: bool,
    /// What to go back to after mini mode, while it is on.
    before: Option<Before>,
    /// Whether fingers were used last, not a mouse.
    is_touch: bool,
    /// Whether a finger asked for the on-screen keyboard.
    is_typing: bool,
    /// Whether a finger touched the line, and nothing was typed since.
    has_handle: bool,
    /// Whether the bar offers to paste without a selection.
    offers_paste: bool,
    repl: Repl,
    complete: Complete,
    /// The size of the page in a browser, at the usual scale. Without one, it is a window.
    page: Option<Vec2>,
    /// The part of its height that is not behind the keyboard of a phone.
    visible: Option<Rangef>,
    /// Whether the browser shows the page in full screen.
    is_full_screen: bool,
    /// Whether the browser tells when that changes.
    #[cfg(target_arch = "wasm32")]
    is_watching: bool,
}

/// The calculator's window.
pub struct App {
    session: Session,
    worker: Worker<Job>,
    memory_worker: Worker<MemoryJob>,
    /// A state that could not be read as a whole, until it is kept elsewhere.
    unread: Option<String>,
    /// One for each kind of job, so that none waits for another.
    graph_workers: [Worker<GraphJob>; GraphJob::KINDS],
    /// When `=` was pressed, while its answer is not there.
    working_since: Option<f64>,
    /// Since when the answer of the line has been missing.
    waiting_since: Option<f64>,
    /// What was typed, but must wait for the next frame.
    late_events: Vec<Event>,
    renames: u64,
    answer_area: Rect,
    view: View,
    /// What is typed in a field, instead of the line.
    field: Option<(Field, Line)>,
    /// What was pressed or typed while an answer was about to come.
    held: VecDeque<Command>,
    /// How many entries had left the full history when `held` was last looked at.
    trimmed: usize,
    ti: TiMode,
    hp: HpMode,
    address: Address,
    /// Tests have a time of their own.
    now: Option<Moment>,
    /// How exchange rates are fetched. Only [`App::new`] goes online.
    network: Box<dyn Fetch>,
    /// The day where the calendar of a date is.
    calendar: Date,
}

impl App {
    /// Prepares the window, with what was saved last time.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            ti: TiMode::kept(),
            hp: HpMode::kept(),
            network: Box::new(Online::new()),
            ..Self::with_storage(&cc.egui_ctx, cc.storage)
        }
    }

    /// Prepares the window with what is in a storage.
    pub fn with_storage(ctx: &Context, storage: Option<&dyn eframe::Storage>) -> Self {
        let saved = storage.and_then(|storage| storage.get_string(STORAGE));
        let read = saved.as_deref().map(Session::read);
        let (mut session, is_whole) = read.unwrap_or((Session::default(), true));
        if let Some(rates) = storage.and_then(|storage| storage.get_string(STORAGE_RATES)) {
            session.restore_rates(&rates);
        }
        // It was closed in mini mode.
        let size = storage.and_then(|storage| storage.get_string(STORAGE_SIZE));
        if let Some((width, height)) = size.as_deref().and_then(|size| size.split_once(' '))
            && let (Ok(width), Ok(height)) = (width.parse(), height.parse())
        {
            let size = vec2(width, height);
            if size.is_finite() {
                resize(ctx, size.max(SMALLEST));
            }
        }
        Self {
            unread: saved.filter(|_| !is_whole),
            ..Self::with_session(ctx, session)
        }
    }

    /// Prepares the window for a session.
    pub fn with_session(ctx: &Context, mut session: Session) -> Self {
        session.act(Action::Dates(DatesAction::Today(today::today())));
        fonts::install(ctx);
        let wake = || {
            let ctx = ctx.clone();
            move || ctx.request_repaint()
        };
        Self {
            worker: Worker::new(wake()),
            memory_worker: Worker::new(wake()),
            unread: None,
            graph_workers: std::array::from_fn(|_| Worker::new(wake())),
            working_since: None,
            waiting_since: None,
            late_events: Vec::new(),
            renames: session.renames(),
            session,
            answer_area: Rect::NOTHING,
            view: View::default(),
            field: None,
            held: VecDeque::new(),
            trimmed: 0,
            ti: TiMode::default(),
            hp: HpMode::default(),
            address: Address::default(),
            now: None,
            network: Box::new(Offline),
            calendar: Date::MIN,
        }
    }

    /// Takes another day for today.
    #[must_use]
    pub fn with_today(mut self, date: Date) -> Self {
        // At noon.
        let start = Date::new(1970, 1, 1).unwrap_or(Date::MIN);
        let days = date.number().saturating_sub(start.number());
        self.set_now(Moment {
            day: date,
            seconds: u64::from(days) * 86_400 + 43_200,
        });
        self.session.act(Action::Dates(DatesAction::Today(date)));
        self
    }

    /// Takes another time for now.
    pub fn set_now(&mut self, now: Moment) {
        self.now = Some(now);
    }

    /// Gets exchange rates in another way than not at all.
    #[must_use]
    pub fn with_fetch(mut self, network: Box<dyn Fetch>) -> Self {
        self.network = network;
        self
    }

    fn now(&self) -> Moment {
        self.now.unwrap_or_else(today::now)
    }

    /// Asks for exchange rates if it is time for that. The settings cover the currencies.
    fn look_for_rates(&mut self, ctx: &Context) {
        if self.view.is_settings
            || self.view.is_about
            || self.session.rates_note(self.now()).is_none()
        {
            return;
        }
        if let Some(source) = self.session.rates_to_get(self.now()) {
            self.fetch(ctx, source);
        }
        if self.session.settings().fetching == Fetching::Daily {
            ctx.request_repaint_after(LOOK);
        }
    }

    fn fetch(&mut self, ctx: &Context, source: Source) {
        let ctx = ctx.clone();
        self.network
            .start(source, Box::new(move || ctx.request_repaint()));
    }

    /// Prepares for a device that is used with fingers, before the first touch tells.
    #[must_use]
    pub fn for_touch(mut self) -> Self {
        self.view.is_touch = true;
        self
    }

    /// Begins with what the command line asks for.
    #[cfg(not(target_arch = "wasm32"))]
    #[must_use]
    pub fn starting(mut self, start: Start) -> Self {
        if let Some(mode) = start.mode {
            self.session.act(Action::Mode(mode));
        }
        if let Some(rom) = start.rom {
            self.ti.start_with(ti_files::read(&rom));
        }
        self
    }

    /// Changes the mode if the address of the page, from `#` on, was changed. If the mode was
    /// changed instead, returns the new end of the address.
    pub fn follow_address(&mut self, ctx: &Context, hash: &str) -> Option<String> {
        let mode = self.full_mode();
        match self.address.follow(hash, mode)? {
            Step::Go(mode) => {
                // They would hide it.
                (self.view.is_settings, self.view.is_about) = (false, false);
                self.catch_up(ctx, vec![Command::Act(Action::Mode(mode))]);
                None
            }
            Step::Write(hash) => Some(hash),
        }
    }

    /// Starts with a TI calculator that is not kept.
    #[must_use]
    pub fn with_ti(mut self, ti: Ti) -> Self {
        self.ti = TiMode::with_ti(ti);
        self
    }

    /// Keeps the TI calculator there.
    #[must_use]
    pub fn with_ti_store(mut self, store: Store) -> Self {
        self.ti = TiMode::with_store(store);
        self
    }

    /// Opens a file with a ROM for the TI calculator. Asks before it replaces another one.
    pub fn open_ti(&mut self, bytes: Vec<u8>) {
        self.ti.open(Ok(bytes));
    }

    /// The TI calculator.
    pub fn ti(&self) -> Option<&Ti> {
        self.ti.ti()
    }

    /// Starts with an HP calculator that is not kept.
    #[must_use]
    pub fn with_hp(mut self, hp: Hp) -> Self {
        self.hp = HpMode::with_hp(hp);
        self
    }

    /// Keeps the HP calculator there.
    #[must_use]
    pub fn with_hp_store(mut self, store: HpStore) -> Self {
        self.hp = HpMode::with_store(store);
        self
    }

    /// Opens a file with a ROM or zip archive for the HP calculator.
    pub fn open_hp(&mut self, bytes: Vec<u8>) {
        self.hp.open(Ok(bytes));
    }

    /// The HP calculator.
    pub fn hp(&self) -> Option<&Hp> {
        self.hp.hp()
    }

    /// The state of the calculator.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Where the answer was drawn last.
    pub fn answer_area(&self) -> Rect {
        self.answer_area
    }

    /// Does what a key would do.
    pub fn act(&mut self, ctx: &Context, action: Action) {
        if let Some(job) = self.session.act(action) {
            self.worker.send(job);
        } else if !self.session.is_calculating() {
            // The line was cleared, for example.
            self.worker.stop();
        }
        self.receive(ctx);
        ctx.request_repaint();
    }

    /// Does what was asked, in order. After `=`, the rest waits for the answer, or it would join
    /// the finished line. Once the window says that it is working, new input goes to that line,
    /// unless some is waiting already.
    fn catch_up(&mut self, ctx: &Context, new: Vec<Command>) {
        let now = ctx.input(|input| input.time);
        self.move_held();
        for command in new {
            if command == Command::Act(Action::Edit(Edit::Clear)) {
                self.held.clear();
                self.follow(ctx, command);
                continue;
            }
            let is_slow = self.working_since.is_some_and(|since| now - since >= SLOW);
            let is_held = match command.waits_for() {
                WaitsFor::Nothing => false,
                WaitsFor::Finished => {
                    !self.held.is_empty() || self.session.is_working() && !is_slow
                }
                WaitsFor::Answer => !self.held.is_empty() || self.session.is_waiting(),
            };
            let is_held = is_held || self.waits_for_memory(&command);
            if is_held {
                self.held.push_back(command);
            } else {
                self.follow(ctx, command);
            }
        }
        loop {
            self.move_held();
            let Some(command) = self.held.pop_front() else {
                break;
            };
            let is_held = match command.waits_for() {
                WaitsFor::Nothing => false,
                WaitsFor::Finished => self.session.is_working(),
                WaitsFor::Answer => self.session.is_waiting(),
            };
            let is_held = is_held || self.waits_for_memory(&command);
            if is_held {
                self.held.push_front(command);
                break;
            }
            self.follow(ctx, command);
        }
    }

    /// Lets a click that is held still mean its own entry after a full history has moved.
    fn move_held(&mut self) {
        let trimmed = self.session.trimmed();
        let moved = trimmed - std::mem::replace(&mut self.trimmed, trimmed);
        if moved > 0 {
            self.held.retain_mut(|command| match command {
                Command::Act(Action::Recall(index)) => {
                    let place = index.checked_sub(moved);
                    *index = place.unwrap_or_default();
                    place.is_some()
                }
                _ => true,
            });
        }
    }

    /// Whether a memory key has to wait, since something is still being added.
    fn waits_for_memory(&self, command: &Command) -> bool {
        matches!(command, Command::Act(Action::Memory(_))) && self.session.is_adding()
    }

    fn follow(&mut self, ctx: &Context, command: Command) {
        let view = &mut self.view;
        if matches!(&command, Command::Act(action) if !matches!(action, Action::Edit(Edit::Select { .. })))
        {
            view.has_handle = false;
        }
        if matches!(command, Command::Act(_)) {
            view.offers_paste = false;
        }
        match command {
            // There is nothing left to clear. On a page, Escape also ends full screen.
            Command::Act(Action::Edit(Edit::Clear))
                if view.page.is_some()
                    && view.before.is_some()
                    && self.session.line().text().is_empty() =>
            {
                self.follow(ctx, Command::Mini);
            }
            Command::Act(Action::Mode(mode)) if let Some(before) = &mut view.before => {
                before.mode = mode;
            }
            Command::Act(Action::Edit(edit)) if self.field.is_some() => self.edit_field(ctx, &edit),
            Command::Act(Action::Equals) if self.field.is_some() => self.set_field(ctx, None),
            // Mini mode only has the REPL.
            Command::Act(Action::Recall(index))
                if view.before.is_some()
                    && matches!(self.session.history().get(index), Some(Entry::Word(_))) =>
            {
                self.follow(ctx, Command::Mini);
                self.follow(ctx, Command::Act(Action::Recall(index)));
            }
            Command::Act(action) => {
                if ends_typing(&action) {
                    self.set_field(ctx, None);
                }
                if matches!(
                    action,
                    Action::Edit(Edit::Complete(_) | Edit::CompleteOwn { .. })
                ) {
                    display::end_composition(ctx);
                }
                let view = &mut self.view;
                // Choosing something from a list shows the keys again.
                if let Action::Recall(_) | Action::Memory(MemoryKey::Recall(_)) = action {
                    view.is_open = false;
                }
                let is_end = matches!(action, Action::Equals | Action::EqualsSign)
                    && !self.session.line().text().contains('=');
                if matches!(action, Action::UseName(_)) {
                    view.has_names = false;
                }
                if view.before.is_none()
                    && self.session.mode() == Mode::Repl
                    && matches!(action, Action::UseName(_) | Action::ForgetName(_))
                {
                    // Typing goes on.
                    ctx.memory_mut(|memory| memory.request_focus(display::line_id()));
                }
                self.act(ctx, action);
                // The answer appears where the names are. They stay for a definition, which may
                // need them.
                if is_end && !self.session.line().text().contains('=') {
                    self.view.has_names = false;
                }
            }
            Command::Accept => match view.complete.accepted(&self.session) {
                Some(edit) => self.follow(ctx, Command::Act(Action::Edit(edit))),
                None => ctx.memory_mut(|memory| memory.move_focus(FocusDirection::Next)),
            },
            Command::Choose { is_next } => {
                if !view.complete.choose(&self.session, is_next) {
                    let step = if is_next {
                        session::Step::Newer
                    } else {
                        session::Step::Older
                    };
                    self.follow(ctx, Command::Act(Action::Step(step)));
                }
            }
            Command::Keypad => view.is_keypad ^= true,
            Command::Field(field @ (Field::Date(_) | Field::Amount(_))) => {
                let dates = self.session.dates();
                let text = match field {
                    Field::Date(field) => dates.text(field),
                    Field::Amount(part) => dates.amount(part).into(),
                    _ => return,
                };
                // Typing replaces what is there.
                let mut line = Line::new(&text);
                line.edit(&Edit::Select {
                    anchor: 0,
                    cursor: text.len(),
                });
                self.set_field(ctx, Some((field, line)));
                // There are no keys of ours for it. A phone opens its keyboard only if the field is
                // there before the touch is over, not a frame later.
                self.view.is_typing = true;
                ctx.request_discard("a field was opened");
            }
            Command::Today(field) => {
                let date = self.now().day;
                // It may be another day than at the start. The other date on the screen stays.
                let dates = self.session.dates();
                if date != dates.today() && dates.form() == Form::Difference {
                    let others = [DateField::From, DateField::To].into_iter();
                    let others = others.filter(|other| *other != field);
                    let kept = others.filter_map(|other| Some((other, dates.date(other)?)));
                    for (other, date) in kept.collect::<Vec<_>>() {
                        self.act(ctx, Action::Dates(DatesAction::Set(other, date)));
                    }
                }
                for action in [DatesAction::Today(date), DatesAction::Set(field, date)] {
                    self.act(ctx, Action::Dates(action));
                }
            }
            Command::GetRates => {
                if let Some(source) = self.session.get_rates() {
                    self.fetch(ctx, source);
                }
            }
            Command::Field(field) => {
                let graph = self.session.graph();
                let range = graph.lines()[graph.chosen()].range();
                let edges = graph.area().map_or(["", ""], Area::edges);
                let text = match field {
                    Field::From => &range[0],
                    Field::To => &range[1],
                    Field::First => edges[0],
                    _ => edges[1],
                };
                let line = Line::new(text);
                self.set_field(ctx, Some((field, line)));
            }
            Command::Leave if self.field.is_some() => self.set_field(ctx, None),
            // A point under the pointer is not in the way.
            Command::Leave
                if self.session.graph().is_pinned()
                    || self.session.graph().asked().is_some() && view.pointed.is_none() =>
            {
                self.act(ctx, Action::Graph(GraphAction::Pin(false)));
            }
            Command::Leave if ctx.memory(|memory| memory.focused()) == Some(graph::id()) => {
                ctx.memory_mut(|memory| memory.request_focus(display::line_id()));
            }
            Command::Leave => self.act(ctx, Action::Edit(Edit::Clear)),
            Command::Copy => self.copy(ctx),
            Command::Cut => {
                // What could not be copied is not removed either.
                if let Some(text) = self.selected()
                    && clipboard::copy(ctx, text.into())
                {
                    self.follow(ctx, Command::Act(Action::Edit(Edit::Delete)));
                }
            }
            Command::Paste => {
                view.offers_paste = false;
                clipboard::paste(ctx);
            }
            Command::OfferPaste(is_offered) => {
                view.offers_paste = is_offered && clipboard::can_paste();
            }
            Command::CopyAnswer => {
                if let Some(text) = self.session.copy() {
                    clipboard::copy(ctx, text);
                }
            }
            Command::CopyText(text) => {
                clipboard::copy(ctx, text);
            }
            Command::Ti(command) => {
                if let Some(model) = self.ti.follow(ctx, command) {
                    let settings = Settings {
                        ti_model: Some(crate::ti::model_id(model).into()),
                        ..self.session.settings().clone()
                    };
                    self.act(ctx, Action::Change(settings));
                }
            }
            Command::Hp(command) => {
                if let Some(model) = self.hp.follow(ctx, command) {
                    let settings = Settings {
                        hp_model: model.map(|model| model.id().into()),
                        ..self.session.settings().clone()
                    };
                    self.act(ctx, Action::Change(settings));
                }
            }
            Command::Second => view.is_second ^= true,
            Command::Switch {
                is_inverse,
                is_hyperbolic,
            } => (view.is_inverse, view.is_hyperbolic) = (is_inverse, is_hyperbolic),
            Command::Bits(is_bits) => (view.is_bits, view.is_open) = (is_bits, false),
            Command::Open(panel) => {
                view.is_open = !view.is_wide && !(view.is_open && view.panel == panel);
                view.panel = panel;
            }
            Command::Names => view.has_names ^= true,
            Command::Settings => {
                (view.is_settings, view.is_about) = (true, false);
            }
            Command::About => {
                (view.is_settings, view.is_about) = (false, true);
            }
            Command::Close if view.is_settings => view.is_settings = false,
            Command::Close if view.is_about => view.is_about = false,
            Command::Close => (view.is_open, view.has_names) = (false, false),
            Command::Mini => {
                self.set_field(ctx, None);
                let view = &mut self.view;
                (view.is_open, view.is_settings, view.is_about) = (false, false, false);
                let (mode, level) = if let Some(before) = view.before.take() {
                    resize(ctx, before.size);
                    (before.mode, WindowLevel::Normal)
                } else {
                    view.before = Some(Before {
                        size: ctx.content_rect().size(),
                        mode: self.session.mode(),
                    });
                    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(MINI[1]));
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(MINI[0]));
                    #[cfg(target_arch = "wasm32")]
                    page::ask_full_screen(true);
                    (Mode::Repl, WindowLevel::AlwaysOnTop)
                };
                self.act(ctx, Action::Mode(mode));
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
            }
        }
        ctx.request_repaint();
    }

    /// The mode apart from mini mode.
    fn full_mode(&self) -> Mode {
        let before = self.view.before.as_ref();
        before.map_or(self.session.mode(), |before| before.mode)
    }

    /// Starts or ends typing in a field.
    fn set_field(&mut self, ctx: &Context, field: Option<(Field, Line)>) {
        if self.field.is_none() && field.is_none() {
            return;
        }
        self.field = field;
        display::forget_undo(ctx);
        let line = display::line_id();
        ctx.memory_mut(|memory| {
            if self.has_line() {
                memory.request_focus(line);
            } else {
                memory.surrender_focus(line);
            }
        });
    }

    /// Whether there is something to type in. A form has nothing until a field is chosen.
    fn has_line(&self) -> bool {
        self.session.mode() != Mode::Date || self.field.is_some()
    }

    fn edit_field(&mut self, ctx: &Context, edit: &Edit) {
        let Some((field, line)) = &mut self.field else {
            return;
        };
        line.edit(edit);
        let (field, text) = (*field, line.text().to_string());
        let form = match field {
            Field::Date(field) => Some(DatesAction::Write(field, text.clone())),
            Field::Amount(part) => Some(DatesAction::Amount(part, text.clone())),
            _ => None,
        };
        if let Some(action) = form {
            self.act(ctx, Action::Dates(action));
            return;
        }
        let graph = self.session.graph();
        let chosen = graph.chosen();
        let [from, to] = graph.lines()[chosen].range().clone();
        // While it is no number, nothing changes.
        self.act(
            ctx,
            Action::Graph(match field {
                Field::From => GraphAction::Range(chosen, [text, to]),
                Field::To => GraphAction::Range(chosen, [from, text]),
                Field::First => GraphAction::Edge(0, text),
                _ => GraphAction::Edge(1, text),
            }),
        );
    }

    fn receive(&mut self, ctx: &Context) {
        while let Some((source, text)) = self.network.take() {
            let job = self
                .session
                .finish_rates(source, text.as_deref(), self.now());
            if let Some(job) = job {
                self.worker.send(job);
            }
        }
        while let Some(outcome) = self.worker.receive() {
            self.session.finish(outcome);
        }
        while let Some(outcome) = self.memory_worker.receive() {
            self.session.finish_memory(outcome);
        }
        for worker in &self.graph_workers {
            while let Some(outcome) = worker.receive() {
                self.session.finish_graph(outcome);
            }
        }
        for job in self.session.graph_jobs() {
            self.graph_workers[job.kind()].send(job);
        }
        let now = ctx.input(|input| input.time);
        let since = |is_so: bool, since: Option<f64>| is_so.then(|| since.unwrap_or(now));
        self.working_since = since(self.session.is_working(), self.working_since);
        self.waiting_since = since(self.session.is_waiting(), self.waiting_since);
    }

    /// Turns what was typed into actions, before the text field sees it. Returns those that must wait
    /// for the text field: only it knows what the keyboard of a phone composes.
    fn type_keys(&mut self, ctx: &Context, earlier: Vec<Event>) -> Vec<Command> {
        let line = display::line_id();
        let focused = ctx.memory(|memory| memory.focused());
        let is_settings = self.view.is_settings || self.view.is_about;
        if !self.has_line() {
            ctx.memory_mut(|memory| memory.surrender_focus(line));
        } else if focused.is_none() && !is_settings {
            ctx.memory_mut(|memory| memory.request_focus(line));
        }
        let is_on_key = focused.is_some_and(|id| id != line);
        let is_on_graph = focused == Some(graph::id());
        let view = *self.session.graph().view();
        let is_menu = Popup::is_any_open(ctx);
        let is_covered = is_settings || self.view.is_open || self.view.has_names;
        let mode = self.session.mode();
        let has_list = mode == Mode::Repl && self.view.complete.is_open();
        // The text field keeps this key from moving the focus.
        let has_tab = mode == Mode::Repl && focused == Some(line) && !is_menu && !is_settings;
        let mut is_back = false;
        let (mut commands, mut late) = (Vec::new(), Vec::new());
        let mut is_late = false;
        let late_events = &mut self.late_events;
        ctx.input_mut(|input| {
            input.events.splice(0..0, earlier);
            input.events.retain_mut(|event| {
                // The text field would see this before the late commands are done.
                let is_early = matches!(event, Event::Ime(_)) && !late.is_empty();
                let is_typed = matches!(
                    event,
                    Event::Ime(_)
                        | Event::Text(_)
                        | Event::Key { .. }
                        | Event::Paste(_)
                        | Event::Copy
                        | Event::Cut
                );
                if is_early || is_typed && !late_events.is_empty() {
                    late_events.push(event.clone());
                    return false;
                }
                let command = match event {
                    // A menu closes itself.
                    Event::Key {
                        key: Key::Escape, ..
                    } if is_menu => None,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if is_covered => Some(Command::Close),
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if mode == Mode::Graphing => Some(Command::Leave),
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if mode == Mode::Date => Some(Command::Act(Action::Equals)),
                    _ if is_settings => None,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } if has_list => Some(Command::Act(Action::CloseSuggestions)),
                    Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } if has_tab && modifiers.is_none() => Some(Command::Accept),
                    Event::Key {
                        key: Key::Tab,
                        pressed: true,
                        modifiers,
                        ..
                    } if has_tab && modifiers.shift_only() => {
                        is_back = true;
                        return false;
                    }
                    Event::Text(text) if is_on_graph && matches!(&**text, "+" | "-" | "−") => {
                        Some(graph::zoom(view, text == "+"))
                    }
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if is_on_graph && graph::key(*key, *modifiers, view).is_some() => {
                        graph::key(*key, *modifiers, view)
                    }
                    // Space presses the key that has the focus.
                    Event::Text(text) if is_on_key && text == " " => return false,
                    Event::Text(text) => Some(typed(text, mode)),
                    Event::Paste(text) => {
                        Some(Command::Act(Action::Edit(Edit::Insert(text.clone()))))
                    }
                    Event::Copy => Some(Command::Copy),
                    Event::Cut => Some(Command::Cut),
                    // They choose from a menu, or another key.
                    Event::Key {
                        key: Key::ArrowUp | Key::ArrowDown,
                        ..
                    } if is_menu || is_on_key => None,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        ..
                    } if is_on_key => None,
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => shortcut(*key, *modifiers, mode),
                    _ => None,
                };
                is_late |= matches!(event, Event::Ime(_));
                let mut is_left = command.is_none();
                let mut command = command;
                // A phone can send the sign as a word, or at the end of one. The text field gets
                // the rest.
                if let Event::Ime(egui::ImeEvent::Commit(text)) = event
                    && !is_settings
                    && mode != Mode::Graphing
                    && text.ends_with('=')
                {
                    text.pop();
                    command = Some(typed("=", mode));
                    is_left = true;
                }
                if is_late {
                    late.extend(command);
                } else {
                    commands.extend(command);
                }
                is_left
            });
        });
        if !self.late_events.is_empty() {
            ctx.request_repaint();
        }
        if is_back {
            ctx.memory_mut(|memory| memory.move_focus(FocusDirection::Previous));
        }
        let is_edit = |command: &Command| matches!(command, Command::Act(Action::Edit(_)));
        if is_on_graph && commands.iter().chain(&late).any(is_edit) {
            // The rest of it goes there too.
            ctx.memory_mut(|memory| memory.request_focus(line));
        }
        self.catch_up(ctx, commands);
        late
    }

    /// Hands the input to the calculator, and lets it run.
    fn use_ti(&mut self, ctx: &Context, rect: Rect) {
        let line = display::line_id();
        ctx.memory_mut(|memory| memory.surrender_focus(line));
        let settings = self.session.settings();
        let remembered = settings
            .ti_model
            .as_deref()
            .and_then(crate::ti::model_from_id);
        let commands = self.ti.update(ctx, rect, settings, remembered);
        let model = self.ti.model();
        if settings.ti_model.as_deref() != Some(crate::ti::model_id(model)) {
            let settings = Settings {
                ti_model: Some(crate::ti::model_id(model).into()),
                ..settings.clone()
            };
            self.act(ctx, Action::Change(settings));
        }
        self.catch_up(ctx, commands);
    }

    /// Hands the input to the HP calculator, and lets it run.
    fn use_hp(&mut self, ctx: &Context, rect: Rect) {
        let line = display::line_id();
        ctx.memory_mut(|memory| memory.surrender_focus(line));
        let settings = self.session.settings();
        let remembered = settings.hp_model.as_deref().and_then(HpModel::from_id);
        let speed = settings.hp_speed;
        let commands = self.hp.update(ctx, rect, speed, remembered);
        if let Some(model) = self.hp.model()
            && settings.hp_model.as_deref() != Some(model.id())
        {
            let settings = Settings {
                hp_model: Some(model.id().into()),
                ..settings.clone()
            };
            self.act(ctx, Action::Change(settings));
        }
        self.catch_up(ctx, commands);
    }

    /// Shows the handles of the line, if a finger touched it, and the bar of a selection. Returns
    /// what was done with them.
    fn handle(&self, ctx: &Context, colors: &Colors) -> Option<Command> {
        let view = &self.view;
        let is_covered = view.is_settings || view.is_about || Popup::is_any_open(ctx);
        let is_wanted = view.is_touch && view.is_typing && view.has_handle;
        if !is_wanted || is_covered || self.field.is_some() || !self.has_line() {
            return None;
        }
        let line = self.session.line();
        let moved = handles::show(ctx, line, view.offers_paste, colors);
        // There is nothing to select.
        let is_long = line.text().is_empty()
            && (ctx.read_response(display::line_id())).is_some_and(|line| line.long_touched());
        let moved = moved.or(is_long.then_some(Command::OfferPaste(true)));
        let mut room = ctx.content_rect();
        if let Some(visible) = view.visible {
            let scale = ctx.zoom_factor();
            let visible =
                Rect::everything_below(visible.min / scale).with_max_y(visible.max / scale);
            room = room.intersect(visible);
        }
        let room = room.shrink(MARGIN);
        let pressed = handles::bar(ctx, line, room, view.offers_paste, colors);
        moved.or(pressed)
    }

    /// The line always has the focus, for which a phone would always show its keyboard, over our
    /// keys. With fingers, only touching the line shows it, and touching anything else hides it.
    fn hide_keyboard(&mut self, ctx: &Context) {
        let (is_pressed, is_finger, is_moved) = ctx.input(|input| {
            let has = |is: fn(&Event) -> bool| input.events.iter().any(is);
            (
                input.pointer.any_pressed(),
                input.any_touches() || has(|event| matches!(event, Event::Touch { .. })),
                has(|event| matches!(event, Event::PointerMoved(_))),
            )
        });
        let view = &mut self.view;
        // Browsers press the pointer before they tell of a finger. Only a mouse moves without one.
        if is_finger || is_moved {
            view.is_touch = is_finger;
        }
        // The list of the REPL is there with the keyboard or without it.
        let pressed = ctx.input(|input| input.pointer.interact_pos());
        let is_on_list = self.session.mode() == Mode::Repl
            && pressed.is_some_and(|at| view.repl.has(at) || view.complete.has(at))
            && !handles::is_held(ctx);
        if is_pressed && !is_on_list {
            let line = ctx.read_response(display::line_id());
            let is_on_line = |line: Response| line.is_pointer_button_down_on() || line.clicked();
            view.is_typing = line.is_some_and(is_on_line) || handles::is_held(ctx);
            view.has_handle = view.is_typing;
            view.offers_paste &= handles::is_held(ctx);
            ctx.request_repaint();
        }
        if view.is_touch && !view.is_typing {
            ctx.output_mut(|output| output.ime = None);
        }
    }

    /// The selected part of the line or the field.
    fn selected(&self) -> Option<&str> {
        let line = match &self.field {
            Some((_, line)) => line,
            None => self.session.line(),
        };
        let (anchor, cursor) = line.selection();
        let selected = &line.text()[anchor.min(cursor)..anchor.max(cursor)];
        Some(selected).filter(|text| !text.is_empty())
    }

    fn copy(&self, ctx: &Context) {
        let text = self.selected().map(str::to_string);
        let is_graph = self.session.mode() == Mode::Graphing;
        let asked = self.session.graph().asked().filter(|_| is_graph);
        let point = asked.map(|asked| {
            let [x, y] = asked.point.each_ref().map(graph::plain);
            format!("({x}, {y})")
        });
        let text = text.or(point);
        if let Some(text) = text.or_else(|| self.session.copy()) {
            clipboard::copy(ctx, text);
        }
    }
}

/// Whether something ends typing in a field.
fn ends_typing(action: &Action) -> bool {
    use GraphAction::{Add, Area, Choose, Derivative, Edge, Other, Remove};
    match action {
        Action::Graph(action) => matches!(
            action,
            Add | Area(_) | Choose(_) | Derivative(_) | Edge(..) | Other(_) | Remove(_)
        ),
        _ => true,
    }
}

/// Whether a window has no room for the keys below the line, but beside it.
fn is_low(inside: Rect) -> bool {
    inside.width() >= BESIDE && inside.height() + 2.0 * MARGIN < SMALLEST.y
}

/// Takes a row as high as those of the keys from the top of their place.
fn above_keys(rect: Rect, rows: usize) -> (Rect, Rect) {
    rect.split_top_bottom_at_y(rect.top() + (rect.height() / (rows + 1) as f32).round())
}

/// How much larger a page is drawn in mini mode: the smaller side has about 300 points, which are 8
/// lines. In steps, so that the letters are not drawn anew for each pixel.
fn scale(page: Vec2) -> f32 {
    ((page.min_elem() / 30.0).floor() / 10.0).max(1.0)
}

/// Gives the window its full size.
fn resize(ctx: &Context, size: Vec2) {
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(SMALLEST));
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
}

/// What a typed character does.
fn typed(text: &str, mode: Mode) -> Command {
    if mode == Mode::Date {
        return Command::Act(Action::Edit(Edit::Insert(text.into())));
    }
    Command::Act(match text {
        "=" if mode != Mode::Graphing => Action::EqualsSign,
        "@" if mode != Mode::Programmer => Action::Edit(Edit::Call("√")),
        "(" => Action::Edit(Edit::Open),
        // The REPL explains one without a partner.
        ")" if mode != Mode::Repl => Action::Edit(Edit::Close),
        _ => Action::Edit(Edit::Insert(text.replace('*', "×").replace('/', "÷"))),
    })
}

/// The shortcuts in this frame's input, if there is no line.
fn shortcuts(ctx: &Context) -> Vec<Command> {
    ctx.input(|input| {
        let commands = input.events.iter().filter_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => shortcut(*key, *modifiers, Mode::TiCalculator),
            _ => None,
        });
        commands.collect()
    })
}

/// Whether the mode has a memory and a history.
fn has_lists(mode: Mode) -> bool {
    !matches!(
        mode,
        Mode::Graphing | Mode::TiCalculator | Mode::HpCalculator | Mode::Date
    )
}

/// What a key without a character does.
fn shortcut(key: Key, modifiers: Modifiers, mode: Mode) -> Option<Command> {
    let has_lists = has_lists(mode);
    let action = if modifiers.command_only() && has_lists {
        match key {
            Key::M => Action::Memory(MemoryKey::Store),
            Key::R => Action::Memory(MemoryKey::Recall(0)),
            Key::P => Action::Memory(MemoryKey::Add(0)),
            Key::Q => Action::Memory(MemoryKey::Subtract(0)),
            Key::L => Action::Memory(MemoryKey::Clear),
            // They are there already. The text field would take it for Backspace.
            Key::H if mode == Mode::Repl => return Some(Command::Close),
            Key::H => return Some(Command::Open(Panel::History)),
            _ => return None,
        }
    } else if modifiers.alt && !modifiers.ctrl && !modifiers.shift {
        let digits = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
            Key::Num8,
            Key::Num9,
        ];
        let index = digits.iter().position(|&digit| digit == key)?;
        Action::Mode(MODES[index])
    } else if matches!(mode, Mode::TiCalculator | Mode::HpCalculator) {
        return None;
    } else if modifiers.is_none() {
        match key {
            Key::Enter => Action::Equals,
            Key::Escape => Action::Edit(Edit::Clear),
            Key::Backspace => Action::Edit(Edit::Backspace),
            Key::Delete => Action::Edit(Edit::Delete),
            _ if mode == Mode::Date => return None,
            Key::ArrowUp | Key::ArrowDown if mode == Mode::Repl => {
                let is_next = key == Key::ArrowDown;
                return Some(Command::Choose { is_next });
            }
            Key::F9 => Action::Edit(Edit::Negate),
            _ if mode == Mode::Programmer => match key {
                Key::F5 => Action::Base(Base::Hex),
                Key::F6 => Action::Base(Base::Decimal),
                Key::F7 => Action::Base(Base::Octal),
                Key::F8 => Action::Base(Base::Binary),
                Key::F12 => Action::Size(Size::Bits64),
                Key::F2 => Action::Size(Size::Bits32),
                Key::F3 => Action::Size(Size::Bits16),
                Key::F4 => Action::Size(Size::Bits8),
                _ => return None,
            },
            // They do not show the angle unit.
            _ if matches!(mode, Mode::Converter | Mode::Graphing) => return None,
            Key::F3 => Action::Angle(AngleUnit::Degrees),
            Key::F4 => Action::Angle(AngleUnit::Radians),
            Key::F5 => Action::Angle(AngleUnit::Gradians),
            _ => return None,
        }
    } else {
        return None;
    };
    Some(Command::Act(action))
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let colors = theme::apply(&ctx, self.session.settings());
        self.receive(&ctx);
        #[cfg(target_arch = "wasm32")]
        clipboard::receive(&ctx);
        let window = ui.max_rect();
        let inside = window.shrink(MARGIN);
        let mut late = Vec::new();
        let earlier = std::mem::take(&mut self.late_events);
        if self.session.mode() == Mode::TiCalculator
            && !self.view.is_settings
            && !self.view.is_about
        {
            self.hp.pause();
            self.hp.maintain(&ctx);
            self.use_ti(&ctx, inside);
        } else if self.session.mode() == Mode::HpCalculator
            && !self.view.is_settings
            && !self.view.is_about
        {
            self.ti.pause();
            self.ti.maintain(&ctx);
            self.use_hp(&ctx, inside);
        } else {
            self.ti.pause();
            self.hp.pause();
            self.ti.maintain(&ctx);
            self.hp.maintain(&ctx);
            late = self.type_keys(&ctx, earlier);
        }

        ui.painter().rect_filled(window, 0.0, colors.background);
        let mut commands = self.draw(ui, inside, &colors);
        commands.extend(late);
        commands.extend(self.handle(&ctx, &colors));
        self.hide_keyboard(&ctx);
        self.catch_up(&ctx, commands);
        self.set_scale(&ctx);
        if let Some(job) = self.session.memory_job() {
            self.memory_worker.send(job);
        }
        self.look_for_rates(&ctx);

        // Nothing else would draw the window when it is time to say that it is working.
        let now = ctx.input(|input| input.time);
        if let Some(since) = self.waiting_since
            && now - since < SLOW
        {
            ctx.request_repaint_after(Duration::from_secs_f64(since + SLOW - now));
        }
    }

    /// Without a frame, this is all that happens.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        #[cfg(target_arch = "wasm32")]
        {
            self.use_address(ctx);
            self.use_page(ctx);
            self.use_viewport(ctx);
        }
        self.ti.maintain(ctx);
        self.hp.maintain(ctx);
        if ctx.input(|input| input.viewport().visible()) == Some(false) {
            self.ti.pause();
            self.hp.pause();
        }
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.ti.finish();
        self.hp.finish();
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.ti.keep();
        self.hp.keep();
        if let Some(text) = self.unread.take() {
            let mut keys = (1..=20).map(|number| format!("{STORAGE_UNREAD}-{number}"));
            let free = keys.find(|key| storage.get_string(key).is_none_or(|kept| kept == text));
            if let Some(key) = free {
                storage.set_string(&key, text);
            }
        }
        let mode = self.full_mode();
        storage.set_string(STORAGE, self.session.to_text_in(mode));
        let size = self.view.before.map(|before| before.size);
        let size = size.map(|size| format!("{} {}", size.x, size.y));
        storage.set_string(STORAGE_SIZE, size.unwrap_or_default());
        storage.set_string(STORAGE_RATES, self.session.rates_to_text());
    }

    /// The session saves what matters itself.
    fn persist_egui_memory(&self) -> bool {
        false
    }
}

impl App {
    /// Says how large the page is in a browser, in points at the usual scale.
    pub fn set_page(&mut self, size: Vec2) {
        self.view.page = Some(size);
    }

    /// Says whether the browser shows the page in full screen. Returns whether that has to end, as
    /// it is only for mini mode.
    pub fn set_full_screen(&mut self, ctx: &Context, is_full: bool) -> bool {
        let was_full = std::mem::replace(&mut self.view.is_full_screen, is_full);
        if was_full && !is_full && self.view.before.is_some() {
            self.catch_up(ctx, vec![Command::Mini]);
        }
        is_full && self.view.before.is_none()
    }

    /// Makes everything larger in mini mode on a page. In a window, the scale belongs to the user.
    fn set_scale(&self, ctx: &Context) {
        let Some(page) = self.view.page else {
            return;
        };
        let height = self.view.visible.map_or(page.y, Rangef::span);
        let scale = match self.view.before {
            Some(_) => scale(vec2(page.x, height)),
            None => 1.0,
        };
        if scale != ctx.zoom_factor() {
            ctx.set_zoom_factor(scale);
            ctx.request_discard("another scale");
        }
    }

    /// Says which part of the height is not behind the keyboard of a phone, in points at the usual
    /// scale.
    pub fn set_visible(&mut self, visible: Option<Rangef>) {
        /// The REPL needs so much for the title, the input and its preview.
        const LEAST: f32 = 100.0;
        self.view.visible = visible.filter(|visible| visible.span() >= LEAST);
    }

    /// Looks how large the page is, and whether it is in full screen.
    #[cfg(target_arch = "wasm32")]
    fn use_page(&mut self, ctx: &Context) {
        self.set_page(ctx.content_rect().size() * ctx.zoom_factor());
        if self.set_full_screen(ctx, page::is_full_screen()) {
            page::ask_full_screen(false);
        }
    }

    /// Looks which part of the page is not behind the keyboard of a phone. The page itself keeps
    /// its size then.
    #[cfg(target_arch = "wasm32")]
    fn use_viewport(&mut self, ctx: &Context) {
        use wasm_bindgen::{JsCast, closure::Closure};
        let viewport = web_sys::window().and_then(|window| window.visual_viewport());
        let Some(viewport) = viewport else {
            return;
        };
        if !self.view.is_watching {
            self.view.is_watching = true;
            page::watch_full_screen(ctx);
            let ctx = ctx.clone();
            let changed = Closure::<dyn FnMut()>::new(move || ctx.request_repaint());
            let changed = changed.into_js_value();
            viewport.set_onresize(changed.dyn_ref());
            viewport.set_onscroll(changed.dyn_ref());
        }
        // Zooming the page with two fingers also shows less of it.
        let is_zoomed = (viewport.scale() - 1.0).abs() > 0.01;
        let [top, height] = [viewport.offset_top(), viewport.height()].map(|size| size as f32);
        let page = ctx.content_rect().size() * ctx.zoom_factor();
        let is_whole = top < 1.0 && top + height > page.y - 1.0;
        let visible = (!is_zoomed && !is_whole).then(|| Rangef::new(top, top + height));
        self.set_visible(visible);
    }

    /// Keeps the address of the page and the mode the same. eframe draws a frame when the address
    /// changes.
    #[cfg(target_arch = "wasm32")]
    fn use_address(&mut self, ctx: &Context) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let hash = window.location().hash().unwrap_or_default();
        if let Some(hash) = self.follow_address(ctx, &hash)
            && let Ok(history) = window.history()
        {
            // The button for going back leaves the page, not only the mode. The app also works if
            // the browser refuses this.
            let nothing = wasm_bindgen::JsValue::NULL;
            let _ = history.replace_state_with_url(&nothing, "", Some(&hash));
        }
    }

    /// Draws everything. Returns what was pressed.
    fn draw(&mut self, ui: &mut Ui, mut rect: Rect, colors: &Colors) -> Vec<Command> {
        let mut commands = Vec::new();
        if self.session.mode() != Mode::Repl {
            self.view.repl.leave();
            self.view.complete.leave();
        }
        // The button that closes it is gone in all of these.
        self.view.has_names &= self.session.mode() == Mode::Repl
            && self.view.before.is_none()
            && !self.session.own().is_empty();
        if self.view.is_about {
            let (header, below) = rect.split_top_bottom_at_y(rect.top() + 40.0);
            let back = Button::new(Label::Icon(icons::BACK), "Back");
            if back
                .show(ui, square(header.left_center()), colors)
                .clicked()
            {
                commands.push(Command::Close);
            }
            title(ui, header, "About", colors);
            about::show(ui, below, colors);
            return commands;
        }
        if self.view.is_settings {
            let (header, below) = rect.split_top_bottom_at_y(rect.top() + 40.0);
            let back = Button::new(Label::Icon(icons::BACK), "Back");
            if back
                .show(ui, square(header.left_center()), colors)
                .clicked()
            {
                commands.push(Command::Close);
            }
            title(ui, header, "Settings", colors);
            commands.extend(settings::show(ui, below, self.session.settings(), colors));
            return commands;
        }

        self.view.is_wide = rect.width() >= WIDE;
        self.view.is_untitled = false;
        if self.session.mode() == Mode::Graphing {
            self.view.is_open = false;
            let (header, below) = rect.split_top_bottom_at_y(rect.top() + 40.0);
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.graphing(ui, below, colors));
            return commands;
        }
        if self.session.mode() == Mode::TiCalculator {
            self.view.is_open = false;
            // The page without a calculator has the whole width.
            let header = match self.ti.ti() {
                Some(ti) => {
                    let page = self.session.settings().ti_page;
                    ti::places(rect, ti.model(), page).header
                }
                None => rect.with_max_y(rect.top() + ti::HEADER),
            };
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.ti.draw(ui, rect, colors, self.session.settings()));
            return commands;
        }
        if self.session.mode() == Mode::HpCalculator {
            self.view.is_open = false;
            let header = match self.hp.hp() {
                Some(hp) => hp::places(rect, hp.model()).header,
                None => rect.with_max_y(rect.top() + hp::HEADER),
            };
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.hp.draw(ui, rect, colors, self.session.settings().lcd));
            return commands;
        }
        if self.session.mode() == Mode::Date {
            self.view.is_open = false;
            let (header, below) = rect.split_top_bottom_at_y(rect.top() + HEADER);
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.dates(ui, below, is_low(rect), colors));
            return commands;
        }
        if self.session.mode() == Mode::Repl {
            self.view.is_open = false;
            if let Some(visible) = self.view.visible {
                let scale = ui.ctx().zoom_factor();
                let visible = Rangef::new(visible.min / scale, visible.max / scale);
                let visible = visible.shrink(MARGIN);
                rect = rect.intersect(Rect::everything_below(visible.min).with_max_y(visible.max));
            }
            let (header, below) = rect.split_top_bottom_at_y(rect.top() + HEADER);
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.repl(ui, below, colors));
            return commands;
        }
        let mut side = None;
        if is_low(rect) {
            // The lists have no room of their own here.
            self.view.is_wide = false;
            let width = (rect.width() * 0.42).max(230.0).round();
            let (left, right) = rect.split_left_right_at_x(rect.left() + width);
            rect = left;
            let right = right.with_min_x(right.left() + 8.0);
            if self.view.is_open {
                // A list there does not run into the line.
                ui.painter().rect_filled(right, 4.0, colors.panel);
            }
            side = Some(right);
        }
        if self.view.is_wide {
            self.view.is_open = false;
            let width = (rect.width() * 0.4).clamp(240.0, 340.0);
            let (left, right) = rect.split_left_right_at_x(rect.right() - width);
            rect = left;
            let right = right.with_min_x(right.left() + 8.0);
            let (tabs, list) = right.split_top_bottom_at_y(right.top() + 40.0);
            commands.extend(panel::tabs(
                ui,
                tabs,
                self.view.panel,
                self.session.mode(),
                colors,
            ));
            commands.extend(panel::show(
                ui,
                list,
                self.view.panel,
                &self.session,
                colors,
            ));
        }

        let is_programmer = self.session.mode() == Mode::Programmer;
        let whole = HEADER + LINE + LEAST_ANSWER + NOTES + words::BASES + TOOLS;
        self.view.is_untitled = is_programmer && side.is_some() && rect.height() < whole;
        let mut top = rect.top();
        let mut take = |height: f32| {
            let part = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
            top += height;
            part
        };
        let header = take(HEADER);
        let line = if self.view.is_untitled {
            // Between the menu and the buttons.
            let place = header.with_min_x(header.left() + 38.0);
            place.with_max_x(header.right() - 36.0 * 2.0 - 6.0)
        } else {
            take(LINE).shrink2(vec2(10.0, 0.0))
        };
        if is_programmer {
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.edit_line(ui, line, colors));
            let below = rect.with_min_y(line.bottom().max(header.bottom()));
            commands.extend(self.programmer(ui, below, side, colors));
            return commands;
        }
        if self.session.mode() == Mode::Converter {
            commands.extend(self.header(ui, header, colors));
            commands.extend(self.edit_line(ui, line, colors));
            let below = rect.with_min_y(line.bottom());
            commands.extend(self.converter(ui, below, side, colors));
            return commands;
        }
        let height = match side {
            Some(_) => rect.bottom() - line.bottom() - 32.0,
            None => (rect.height() * 0.24).clamp(84.0, 220.0),
        };
        self.answer_area = take(height).shrink2(vec2(10.0, 2.0));
        let memory = take(32.0);
        let is_scientific = self.session.mode() == Mode::Scientific;
        let (functions, keys) = match side {
            Some(side) if is_scientific => {
                let (functions, keys) = above_keys(side, keypad::SCIENTIFIC.len());
                (Some(functions), keys)
            }
            Some(side) => (None, side),
            None => {
                let functions = is_scientific.then(|| take(32.0));
                let keys = Rect::from_min_max(pos2(rect.left(), top + 2.0), rect.max);
                (functions, keys)
            }
        };

        commands.extend(self.header(ui, header, colors));
        commands.extend(self.edit_line(ui, line, colors));
        let is_slow = self.is_slow(ui);
        display::answer(ui, self.answer_area, &self.session, is_slow, colors);
        commands.extend(self.copy_menu(ui, colors));
        commands.extend(keypad::memory(ui, memory, &self.session, colors));
        if self.view.is_open {
            let place = keys.with_min_y(functions.unwrap_or(keys).top());
            commands.extend(panel::show(
                ui,
                place,
                self.view.panel,
                &self.session,
                colors,
            ));
            return commands;
        }
        if let Some(functions) = functions {
            commands.extend(self.functions(ui, functions, colors));
        }
        let is_second = self.view.is_second;
        let open = self.session.open_brackets();
        commands.extend(if is_scientific {
            keypad::grid(
                ui,
                keys,
                &keypad::SCIENTIFIC,
                is_second,
                |key| keypad::is_on(key, &self.session),
                open,
                colors,
            )
        } else {
            keypad::grid(
                ui,
                keys,
                &keypad::STANDARD,
                false,
                |key| keypad::is_on(key, &self.session),
                open,
                colors,
            )
        });
        commands
    }

    /// Everything below the title of the REPL.
    fn repl(&mut self, ui: &mut Ui, mut rect: Rect, colors: &Colors) -> Vec<Command> {
        let mut commands = Vec::new();
        let height = ui.ctx().content_rect().height();
        if self.view.before.is_some() && self.view.page.is_none() && height >= WITH_KEYS {
            let height = (rect.height() * 0.55).min(320.0).round();
            let (above, keys) = rect.split_top_bottom_at_y(rect.bottom() - height);
            rect = above;
            commands.extend(keypad::grid(
                ui,
                keys,
                &keypad::STANDARD,
                false,
                |key| keypad::is_on(key, &self.session),
                self.session.open_brackets(),
                colors,
            ));
        }
        // On a phone on its side, the list gives way to the preview.
        let least = (rect.height() - LINE).clamp(0.0, 28.0);
        let height = (rect.height() / 4.0).min(64.0).max(least).round();
        let (rest, below) = rect.split_top_bottom_at_y(rect.bottom() - height);
        let (list, line) = rest.split_top_bottom_at_y(rest.bottom() - LINE);
        let edge = Stroke::new(1.0, colors.edge);
        let lines = list.with_max_y((list.bottom() - 6.0).max(list.top()));
        commands.extend(if self.view.has_names {
            panel::show(ui, lines, Panel::Names, &self.session, colors)
        } else {
            self.view.repl.list(ui, lines, &self.session, colors)
        });
        ui.painter().hline(rect.x_range(), list.bottom(), edge);
        let prompt = line.left_center() + vec2(12.0, 0.0);
        let font = fonts::semibold(20.0);
        let painter = ui.painter();
        let prompt = painter.text(prompt, Align2::LEFT_CENTER, ">", font, colors.dim);
        let line = line
            .with_min_x(prompt.right() + 8.0)
            .with_max_x(line.right() - 12.0);
        commands.extend(self.edit_line(ui, line, colors));
        let is_touch = self.view.is_touch;
        let names = &mut self.view.complete;
        // Half of a list that is so low has no room for names.
        let share = if self.view.before.is_some() { 1.0 } else { 0.5 };
        commands.extend(names.show(ui, list, share, &self.session, is_touch, colors));
        self.answer_area = below.shrink2(vec2(12.0, 2.0));
        let is_slow = self.is_slow(ui);
        display::answer(ui, self.answer_area, &self.session, is_slow, colors);
        if !self.session.line().text().is_empty() {
            commands.extend(self.copy_menu(ui, colors));
        }
        commands
    }

    /// Everything below the title of the date calculator.
    fn dates(&mut self, ui: &mut Ui, rect: Rect, is_low: bool, colors: &Colors) -> Vec<Command> {
        let mut forms = dates::Forms {
            session: &self.session,
            active: self.field.as_ref(),
            at: &mut self.calendar,
            colors,
        };
        let (mut commands, answer) = forms.show(ui, rect, is_low);
        self.answer_area = answer;
        commands.extend(self.copy_menu(ui, colors));
        let has_focus = ui.memory(|memory| memory.has_focus(display::line_id()));
        if self.field.is_some() && !has_focus {
            // Something else was pressed. A new field comes after this.
            commands.insert(0, Command::Act(Action::Equals));
        }
        commands
    }

    fn edit_line(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        if self.renames != self.session.renames() {
            self.renames = self.session.renames();
            display::forget_undo(ui.ctx());
        }
        display::line(ui, rect, &self.session, colors).map(Command::Act)
    }

    /// Whether the answer of the line takes long.
    fn is_slow(&self, ui: &Ui) -> bool {
        let now = ui.input(|input| input.time);
        self.waiting_since.is_some_and(|since| now - since >= SLOW)
    }

    /// Everything below the line in the converter. The keys may have a place beside it.
    fn converter(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        side: Option<Rect>,
        colors: &Colors,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut top = rect.top();
        let mut take = |height: f32| {
            let part = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
            top += height;
            part
        };
        // Everything fits the smallest window. In taller ones, the list grows first.
        let room = rect.height() - 60.0;
        let (height, rows) = if side.is_some() {
            let rows = ((room - LEAST_CONVERTED) / units::ROW).floor();
            let rows = rows.clamp(1.0, 7.0);
            (
                (room - rows * units::ROW).clamp(LEAST_CONVERTED, 100.0),
                rows,
            )
        } else {
            let height = (0.1 * (rect.height() - 380.0) + 46.0).clamp(46.0, 100.0);
            let rows = ((room - height - 180.0) / units::ROW).floor();
            (height, rows.clamp(3.0, 7.0))
        };
        let from = take(30.0);
        self.answer_area = take(height).shrink2(vec2(10.0, 1.0));
        let to = take(30.0);
        // The day of the rates takes the place of a row.
        let note = self.session.rates_note(self.now());
        let row = note.map(|_| take(units::ROW));
        let list = take((rows - note.map_or(0.0, |_| 1.0)) * units::ROW);
        let below = Rect::from_min_max(pos2(rect.left(), top + 2.0), rect.max);
        let keys = side.unwrap_or(below);

        let is_slow = self.is_slow(ui);
        let session = &self.session;
        if note == Some(RatesNote::Ask) && !self.view.is_open {
            let place = from.with_max_y(list.bottom());
            commands.extend(units::question(ui, place, session.settings(), colors));
            let open = session.open_brackets();
            let keys = keypad::grid(
                ui,
                keys,
                &keypad::CONVERTER,
                false,
                |key| keypad::is_on(key, session),
                open,
                colors,
            );
            commands.extend(keys);
            return commands;
        }
        commands.extend(units::from(ui, from, session, colors));
        let (command, beside) = units::to(ui, to, session, colors);
        commands.extend(command);
        display::converted(ui, self.answer_area, beside, session, is_slow, colors);
        commands.extend(self.copy_menu(ui, colors));
        if self.view.is_open {
            let place = side.unwrap_or(below.with_min_y(list.top()));
            commands.extend(panel::show(ui, place, self.view.panel, session, colors));
            return commands;
        }
        if let (Some(note), Some(row)) = (note, row) {
            commands.extend(units::rates(ui, row, list, (note, session), colors));
        }
        if matches!(note, None | Some(RatesNote::From { .. })) {
            commands.extend(units::list(ui, list, session, is_slow, colors));
        }
        let open = self.session.open_brackets();
        let keys = keypad::grid(
            ui,
            keys,
            &keypad::CONVERTER,
            false,
            |key| keypad::is_on(key, &self.session),
            open,
            colors,
        );
        commands.extend(keys);
        commands
    }

    /// Everything below the line in programmer mode. The keys may have a place beside it.
    fn programmer(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        side: Option<Rect>,
        colors: &Colors,
    ) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut top = rect.top();
        let mut take = |height: f32| {
            let part = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
            top += height;
            part
        };
        // Everything fits the smallest window. In taller ones, keys and answer grow.
        let height = match side {
            Some(_) => rect.height() - NOTES - words::BASES - TOOLS,
            None => 0.15 * (rect.height() - 380.0) + LEAST_ANSWER,
        };
        let height = height.clamp(LEAST_ANSWER, 140.0);
        self.answer_area = take(height).shrink2(vec2(10.0, 1.0));
        let notes = take(NOTES).shrink2(vec2(10.0, 0.0));
        let (bases, tools) = (take(words::BASES), take(TOOLS));
        let (menus, keys) = match side {
            Some(side) => above_keys(side, keypad::PROGRAMMER.len()),
            None => {
                let menus = take(30.0);
                let keys = Rect::from_min_max(pos2(rect.left(), top + 2.0), rect.max);
                (menus, keys)
            }
        };

        words::answer(ui, self.answer_area, notes, &self.session, colors);
        commands.extend(self.copy_menu(ui, colors));
        commands.extend(words::bases(ui, bases, &self.session, colors));
        commands.extend(words::tools(
            ui,
            tools,
            &self.session,
            self.view.is_bits,
            colors,
        ));
        if self.view.is_open {
            let place = keys.with_min_y(menus.top());
            let panel = self.view.panel;
            commands.extend(panel::show(ui, place, panel, &self.session, colors));
            return commands;
        }
        commands.extend(words::menus(ui, menus, colors));
        if self.view.is_bits {
            commands.extend(words::bits(ui, keys, &self.session, colors));
            return commands;
        }
        let base = self.session.words().base();
        let is_on =
            |key: &keypad::Key| keypad::is_in_base(key, base) && keypad::is_on(key, &self.session);
        let open = self.session.open_brackets();
        let keys = keypad::grid(ui, keys, &keypad::PROGRAMMER, false, is_on, open, colors);
        commands.extend(keys);
        commands
    }

    /// Lets a right-click on the answer copy it.
    fn copy_menu(&self, ui: &Ui, colors: &Colors) -> Option<Command> {
        self.session.copy()?;
        // Without the focus, which would be a stop for the Tab key.
        let id = ui.scope_id().with("copy the answer");
        let response = ui.interact(self.answer_area, id, egui::Sense::CLICK);
        copy_menu(&response, colors).then_some(Command::CopyAnswer)
    }

    fn header(&self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        let mut command = None;
        // Without room for a title, all are below each other.
        let is_upright = rect.height() > rect.width();
        let mut right = rect.right();
        let mut below = rect.top() + 17.0;
        let mut next = || {
            if is_upright {
                below += 36.0;
                square(pos2(rect.left(), below))
            } else {
                right -= 36.0;
                square(pos2(right, rect.center().y))
            }
        };
        let mut switch = |ui: &mut Ui, icon, name, is_on: Option<bool>| {
            let place = next();
            let button = Button::new(Label::Icon(icon), name);
            let button = is_on.map_or(button, |is_on| button.marked(is_on));
            if is_on == Some(true) {
                ui.painter().rect_filled(place, 4.0, colors.flat[1]);
            }
            button.show(ui, place, colors).clicked()
        };
        let mode = self.session.mode();
        if mode == Mode::Graphing {
            if switch(ui, icons::SHOW_EVERYTHING, "Show everything", None) {
                command = Some(Command::Act(Action::Graph(GraphAction::Everything)));
            }
            let is_keypad = Some(self.view.is_keypad);
            if switch(ui, icons::KEYPAD, "Keypad", is_keypad) {
                command = Some(Command::Keypad);
            }
        }
        let mut button = |ui: &mut Ui, icon, name| switch(ui, icon, name, None);
        if self.view.before.is_some() {
            if button(ui, icons::BACK_TO_FULL_VIEW, "Back to full view") {
                command = Some(Command::Mini);
            }
            return self.repl_angle(ui, next(), colors).or(command);
        }
        let has_list = has_lists(mode) && mode != Mode::Repl;
        if !self.view.is_wide && has_list && button(ui, icons::HISTORY, "History") {
            command = Some(Command::Open(Panel::History));
        }
        // A page in a browser cannot stay on top, but it can be read from far away.
        let (icon, name) = if self.view.page.is_some() {
            (icons::FULL_SCREEN, "Mini mode")
        } else {
            (icons::KEEP_ON_TOP, "Keep on top")
        };
        if button(ui, icon, name) {
            command = Some(Command::Mini);
        }
        if mode == Mode::TiCalculator && self.ti.ti().is_some() {
            command = ti_menu::more(ui, next(), self.session.settings(), colors).or(command);
        }
        if mode == Mode::HpCalculator && self.hp.hp().is_some() {
            command = hp_menu::more(ui, next(), self.session.settings(), colors).or(command);
        }
        if mode == Mode::Converter {
            let place = rect.with_min_x(rect.left() + 38.0).with_max_x(right);
            command = units::quantity(ui, place, &self.session, colors).or(command);
        } else if mode == Mode::Date {
            let place = rect.with_min_x(rect.left() + 38.0).with_max_x(right);
            command = dates::form(ui, place, &self.session, colors).or(command);
        } else if mode == Mode::TiCalculator {
            if !is_upright {
                let place = rect.with_min_x(rect.left() + 38.0).with_max_x(right);
                command = ti_menu::model(ui, place, self.ti.model(), colors).or(command);
            }
        } else if mode == Mode::HpCalculator {
            if !is_upright {
                let place = rect.with_min_x(rect.left() + 38.0).with_max_x(right);
                command = hp_menu::model(
                    ui,
                    place,
                    self.hp.model().unwrap_or(HpModel::Hp48gx),
                    colors,
                )
                .or(command);
            }
        } else if !self.view.is_untitled {
            if mode == Mode::Repl {
                command = self.repl_angle(ui, next(), colors).or(command);
                if !self.session.own().is_empty() {
                    // The angle unit needs more room than an icon.
                    let place = next().translate(vec2(-16.0, 0.0));
                    let is_on = self.view.has_names;
                    if is_on {
                        ui.painter().rect_filled(place, 4.0, colors.flat[1]);
                    }
                    let button = Button::new(Label::Text("x="), "Names").size(15.0);
                    if button.marked(is_on).show(ui, place, colors).clicked() {
                        command = Some(Command::Names);
                    }
                }
            }
            title(ui, rect, mode_name(mode), colors);
        }

        let menu = Button::new(Label::Icon(icons::MENU), "Menu");
        let place = if is_upright {
            rect.left_top() + vec2(0.0, 17.0)
        } else {
            rect.left_center()
        };
        let menu = menu.show(ui, square(place), colors);
        Popup::from_toggle_button_response(&menu).show(|ui| {
            let size = vec2(200.0, item_height(ui, MODES.len() + 2));
            let modes = MODES.map(|mode| ("", mode_name(mode), Command::Act(Action::Mode(mode))));
            let settings = (icons::SETTINGS, "Settings", Command::Settings);
            let about = (icons::ABOUT, "About", Command::About);
            for (icon, name, item) in modes.into_iter().chain([settings, about]) {
                let (place, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let button = Button::new(Label::Item(icon, name), name);
                if button.show(ui, place, colors).clicked() {
                    command = Some(item);
                    ui.close();
                }
                if name == mode_name(mode) {
                    mark(ui, place, colors);
                }
            }
        });
        command
    }

    /// The same in the title of the REPL, at the place of an icon.
    fn repl_angle(&self, ui: &mut Ui, place: Rect, colors: &Colors) -> Option<Command> {
        // Its text is wider than an icon.
        self.angle_unit(ui, place.with_min_x(place.left() - 16.0), colors)
    }

    /// The key for the angle unit.
    fn angle_unit(&self, ui: &mut Ui, place: Rect, colors: &Colors) -> Option<Command> {
        let (label, name, next) = match self.session.angle() {
            AngleUnit::Degrees => ("DEG", "Angle unit: degrees", AngleUnit::Radians),
            AngleUnit::Radians => ("RAD", "Angle unit: radians", AngleUnit::Gradians),
            AngleUnit::Gradians => ("GRAD", "Angle unit: gradians", AngleUnit::Degrees),
        };
        let button = Button::new(Label::Text(label), name).size(13.0);
        let is_pressed = button.show(ui, place, colors).clicked();
        is_pressed.then_some(Command::Act(Action::Angle(next)))
    }

    /// The row above the scientific keys.
    fn functions(&self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        let command = self.angle_unit(ui, cell(rect, 5, 1, 0, 0), colors);
        let place = |column| cell(rect, 5, 1, column, 0).union(cell(rect, 5, 1, column + 1, 0));
        self.function_menus(ui, [place(1), place(3)], colors)
            .or(command)
    }

    /// The menus of functions.
    fn function_menus(&self, ui: &mut Ui, places: [Rect; 2], colors: &Colors) -> Option<Command> {
        let menu = |ui: &mut Ui, place: Rect, icon, name| {
            // In a small window, only the text fits.
            let icon = if place.width() < 112.0 { "" } else { icon };
            let button = Button::new(Label::Menu(icon, name), name).size(13.0);
            button.show(ui, place, colors)
        };
        let button = menu(ui, places[0], icons::TRIGONOMETRY, "Trigonometry");
        let popup = Popup::from_toggle_button_response(&button);
        let popup = popup.close_behavior(PopupCloseBehavior::CloseOnClickOutside);
        let (is_inverse, is_hyperbolic) = (self.view.is_inverse, self.view.is_hyperbolic);
        let pressed = popup.show(|ui| keypad::trigonometry(ui, is_inverse, is_hyperbolic, colors));
        let command = pressed.and_then(|pressed| pressed.inner);
        let button = menu(ui, places[1], icons::FUNCTION, "Functions");
        let popup = Popup::from_toggle_button_response(&button);
        let pressed = popup.show(|ui| keypad::functions(ui, colors));
        pressed.and_then(|pressed| pressed.inner).or(command)
    }
}

/// The modes in the order of the menu, and of Alt with a digit.
const MODES: [Mode; 9] = [
    Mode::Standard,
    Mode::Scientific,
    Mode::Graphing,
    Mode::Programmer,
    Mode::Date,
    Mode::Converter,
    Mode::TiCalculator,
    Mode::HpCalculator,
    Mode::Repl,
];

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Standard => "Standard",
        Mode::Scientific => "Scientific",
        Mode::Graphing => "Graphing",
        Mode::Programmer => "Programmer",
        Mode::Date => "Date",
        Mode::Converter => "Converter",
        Mode::TiCalculator => "TI calculator",
        Mode::HpCalculator => "HP calculator",
        Mode::Repl => "REPL",
    }
}

/// Opens a menu with "Copy" on a right-click or a long press. Returns whether that was chosen.
fn copy_menu(response: &Response, colors: &Colors) -> bool {
    let popup = Popup::context_menu(response);
    let pressed = popup.show(|ui| {
        let (place, _) = ui.allocate_exact_size(vec2(120.0, 34.0), egui::Sense::hover());
        let button = Button::new(Label::Text("Copy"), "Copy");
        let is_pressed = button.show(ui, place, colors).clicked();
        if is_pressed {
            ui.close();
        }
        is_pressed
    });
    pressed.is_some_and(|pressed| pressed.inner)
}

/// Marks the chosen line of a menu.
fn mark(ui: &Ui, place: Rect, colors: &Colors) {
    let mark = place.left_center() + vec2(5.0, 0.0);
    let mark = Rect::from_center_size(mark, vec2(3.0, 16.0));
    ui.painter().rect_filled(mark, 1.5, colors.accent[0]);
}

/// The height of each item of a menu, so that all fit into a low window.
fn item_height(ui: &Ui, count: usize) -> f32 {
    let room = ui.ctx().content_rect().height() - 24.0;
    let between = ui.spacing().item_spacing.y;
    (room / count as f32 - between).floor().clamp(20.0, 36.0)
}

/// The place of a button in the header, from the middle of its left edge.
fn square(left: egui::Pos2) -> Rect {
    Rect::from_min_size(left - vec2(0.0, 17.0), vec2(34.0, 34.0))
}

fn title(ui: &Ui, rect: Rect, text: &str, colors: &Colors) {
    let place = rect.left_center() + vec2(44.0, 0.0);
    let font = fonts::semibold(19.0);
    ui.painter()
        .text(place, Align2::LEFT_CENTER, text, font, colors.text);
}
