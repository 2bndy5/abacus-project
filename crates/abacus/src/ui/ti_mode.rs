//! What the window needs for the TI calculator: how it runs, its files, and what it asks and says.

use super::theme::Colors;
use super::ti::{self, Picture};
use super::ti_files::{self, Contents, File};
use super::ti_input::TiInput;
use super::{Command, shortcuts, ti_menu};
use crate::ti::store::{Event, Kept, Store};
use crate::ti::{Pace, Ti};
use eframe::egui::{self, Context, Key, Popup, Rect, Ui};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use ti_emu_m68k::CalculatorModel;
use web_time::Instant;

/// The most time that is made up for in one frame, in seconds. A window that was not drawn for a
/// while does not have to catch up.
const MOST: f64 = 0.1;
/// The same while the calculator is off, when frames are rare.
const MOST_OFF: f64 = 2.0;
/// How long a frame may work, so that the window still reacts.
const WORK: Duration = Duration::from_millis(10);
/// How long the state is not written again while the window is in use, in seconds.
const PAUSE: f64 = 5.0;

/// What the menu and the buttons of the TI calculator ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiCommand {
    /// Lets the owner choose a file.
    Pick,
    /// Starts PedroM, the free system.
    Pedrom(CalculatorModel),
    /// Takes the batteries out, after a question.
    Reset,
    /// Removes the calculator, after a question.
    Remove,
    /// Answers the question.
    Answer(bool),
    /// Closes the message.
    CloseMessage,
}

/// Something that cannot be undone.
enum Question {
    Replace(Box<Ti>),
    Reset,
    Remove,
}

impl Question {
    /// The question, and what the button for yes says.
    fn texts(&self) -> [&'static str; 2] {
        match self {
            Self::Replace(_) => [
                "Replace this calculator? Everything in its memory will be lost.",
                "Replace",
            ],
            Self::Reset => [
                "Reset the calculator? Everything that is not in its archive will be lost.",
                "Reset",
            ],
            Self::Remove => [
                "Remove this calculator? Everything in its memory will be lost.",
                "Remove",
            ],
        }
    }
}

/// Whether what was kept is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// Nobody has asked for it yet.
    Closed,
    Loading,
    Ready,
}

/// The TI calculator in the window.
pub struct TiMode {
    ti: Option<Ti>,
    picture: Picture,
    input: TiInput,
    stage: Stage,
    /// Whether to open the owner's own files.
    is_kept: bool,
    store: Option<Store>,
    /// A file that was opened before the kept calculator was there.
    early: Option<Contents>,
    /// The file that Abacus was started with, until the kept calculator is there.
    start: Option<Contents>,
    files: (Sender<File>, Receiver<File>),
    is_picking: bool,
    question: Option<Question>,
    message: Option<String>,
    /// Why nothing is written any more.
    lost: Option<String>,
    /// Whether the last write failed, and what was said about it.
    has_failed: bool,
    told: Option<String>,
    /// The time of this frame, in seconds.
    now: f64,
    /// When the calculator ran last. `None` while it is paused.
    ran_at: Option<f64>,
    /// When its state was written last.
    saved_at: f64,
    had_focus: bool,
}

impl Default for TiMode {
    fn default() -> Self {
        Self {
            ti: None,
            picture: Picture::default(),
            input: TiInput::default(),
            stage: Stage::Closed,
            is_kept: false,
            store: None,
            early: None,
            start: None,
            files: channel(),
            is_picking: false,
            question: None,
            message: None,
            lost: None,
            has_failed: false,
            told: None,
            now: 0.0,
            ran_at: None,
            saved_at: f64::NEG_INFINITY,
            had_focus: true,
        }
    }
}

impl TiMode {
    /// One that keeps the calculator beside the state of Abacus.
    pub fn kept() -> Self {
        Self {
            is_kept: true,
            ..Self::default()
        }
    }

    /// One that keeps the calculator there.
    pub fn with_store(store: Store) -> Self {
        Self {
            store: Some(store),
            ..Self::default()
        }
    }

    /// One with this calculator, which is not kept.
    pub fn with_ti(ti: Ti) -> Self {
        Self {
            ti: Some(ti),
            ..Self::default()
        }
    }

    /// The calculator, if there is one.
    pub fn ti(&self) -> Option<&Ti> {
        self.ti.as_ref()
    }

    /// Everything before drawing: files, input, and the time since the last frame. Returns the
    /// shortcuts of Abacus.
    pub fn update(&mut self, ctx: &Context, rect: Rect, speed: u32) -> Vec<Command> {
        let (now, has_focus) = ctx.input(|input| (input.time, input.raw.focused));
        self.now = now;
        if self.stage == Stage::Closed {
            if self.is_kept {
                let ctx = ctx.clone();
                self.store = Some(Store::new(move || ctx.request_repaint()));
            }
            self.stage = if self.store.is_some() {
                Stage::Loading
            } else {
                Stage::Ready
            };
        }
        ti_files::dropped(ctx, &self.files.0);
        self.receive();
        if self.stage == Stage::Ready
            && let Some(contents) = self.start.take()
        {
            self.go_on_with(contents);
        }
        let escape = |input: &egui::InputState| input.key_pressed(Key::Escape);
        // It is a question, not a key of the calculator.
        let is_asked = self.question.is_some();
        if is_asked && !Popup::is_any_open(ctx) && ctx.input(escape) {
            self.answer(false);
        }

        let was_off = self.ti.as_ref().is_some_and(|ti| ti.pace() == Pace::Off);
        if was_off {
            // First, or a key would seem to be down for all of this time.
            self.run(ctx, MOST_OFF);
        }
        let Some(ti) = &mut self.ti else {
            return shortcuts(ctx);
        };
        if ti.speed() != speed {
            ti.set_speed(speed);
        }
        let is_covered = is_asked || Popup::is_any_open(ctx);
        let commands = self.input.follow(ctx, &ti::places(rect), is_covered, ti);
        if self.had_focus && !has_focus {
            // Nobody tells when a key goes up from now on.
            self.input.let_go(ti);
            self.keep();
        }
        self.had_focus = has_focus;
        self.run(ctx, MOST);
        let is_idle = self
            .ti
            .as_ref()
            .is_some_and(|ti| ti.is_changed() && ti.pace() != Pace::Busy);
        if is_idle && now - self.saved_at >= PAUSE {
            self.keep();
        }
        commands
    }

    /// Runs for the time since the last frame, and asks for the next one.
    fn run(&mut self, ctx: &Context, most: f64) {
        let Some(ti) = &mut self.ti else {
            return;
        };
        let passed = self.now - self.ran_at.unwrap_or(self.now);
        let start = Instant::now();
        ti.run(passed.min(most), || start.elapsed() < WORK);
        self.ran_at = Some(self.now);
        ctx.request_repaint_after(match ti.pace() {
            Pace::Busy => Duration::ZERO,
            Pace::Waiting => Duration::from_millis(50),
            Pace::Off => Duration::from_secs(1),
        });
    }

    /// Stops until the next [`update`](Self::update), with no key down, and writes the state.
    pub fn pause(&mut self) {
        if self.ran_at.take().is_some()
            && let Some(ti) = &mut self.ti
        {
            self.input.let_go(ti);
            self.keep();
        }
    }

    /// Writes the state, if something has changed.
    pub fn keep(&mut self) {
        if let (Some(store), Some(ti), None) = (&self.store, &mut self.ti, &self.lost)
            && (ti.is_changed() || self.has_failed)
        {
            store.save(ti.state());
            ti.set_kept();
            self.has_failed = false;
            self.saved_at = self.now;
        }
    }

    /// Waits until everything is written.
    pub fn finish(&mut self) {
        if let Some(store) = &mut self.store {
            store.finish();
        }
    }

    /// Takes what has come from the files.
    fn receive(&mut self) {
        while let Some(event) = self.store.as_ref().and_then(Store::receive) {
            let is_first = self.stage == Stage::Loading;
            match event {
                Event::Loaded(kept) => {
                    if let Some(kept) = kept {
                        self.go_on(kept);
                    }
                }
                Event::Taken => self.lose(
                    "Abacus is open twice, and the other window has saved the calculator. This \
                     one no longer saves it."
                        .into(),
                ),
                Event::Failed(why) if is_first => {
                    self.lose(format!("The calculator will not be kept. {why}"));
                }
                Event::Failed(why) => {
                    // Once is enough for each reason.
                    if self.told.as_ref() != Some(&why) {
                        self.message = Some(format!("The calculator could not be saved. {why}"));
                        self.told = Some(why);
                    }
                    self.has_failed = true;
                }
            }
            if is_first {
                self.stage = Stage::Ready;
                if let Some(early) = self.early.take() {
                    self.open(early);
                }
            }
        }
        while let Ok(file) = self.files.1.try_recv() {
            match file {
                File::Picked(contents) => {
                    self.is_picking = false;
                    if let Some(contents) = contents {
                        self.open(contents);
                    }
                }
                File::Dropped(contents) => self.open(contents),
            }
        }
    }

    fn lose(&mut self, message: String) {
        self.message = Some(message.clone());
        self.lost = Some(message);
    }

    /// Goes on with what was kept.
    fn go_on(&mut self, kept: Kept) {
        let refuse = |store: &Option<Store>| {
            if let Some(store) = store {
                store.refuse();
            }
        };
        let mut is_damaged = kept.is_damaged;
        let copied = "A copy of its memory is kept.";
        let Some(rom) = kept.rom else {
            self.message = Some(format!(
                "The ROM of the calculator is not there any more. {copied}"
            ));
            return;
        };
        let mut ti = match Ti::open(rom.into()) {
            Ok(ti) => ti,
            Err(why) => {
                let mut message = format!("The ROM that was kept cannot be used. {why}.");
                if kept.state.is_some() {
                    refuse(&self.store);
                    is_damaged = true;
                }
                if is_damaged {
                    message = format!("{message} {copied}");
                }
                self.message = Some(message);
                return;
            }
        };
        if let Some(state) = kept.state
            && ti.load(&state).is_err()
        {
            refuse(&self.store);
            is_damaged = true;
        }
        if is_damaged {
            self.message = Some(
                "The memory of the calculator could not be read, so it starts anew. A copy of it \
                 is kept."
                    .into(),
            );
        }
        self.ti = Some(ti);
    }

    /// Opens a ROM, or says why not. Asks before it replaces another one.
    pub fn open(&mut self, contents: Contents) {
        if self.stage != Stage::Ready {
            self.early = Some(contents);
            return;
        }
        match contents.and_then(|bytes| Ti::open(bytes.into())) {
            Ok(ti) => self.offer(ti),
            Err(why) => self.message = Some(format!("{why}.")),
        }
    }

    /// Opens this file as soon as the kept calculator is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_with(&mut self, contents: Contents) {
        self.start = Some(contents);
    }

    /// Opens a ROM, but goes on with the calculator if that has the same one.
    fn go_on_with(&mut self, contents: Contents) {
        let rom = self.ti.as_ref().map(|ti| &ti.rom()[..]);
        let is_same = contents.as_ref().is_ok_and(|new| rom == Some(new));
        if !is_same {
            self.open(contents);
        }
    }

    fn offer(&mut self, ti: Ti) {
        // What was wrong with the file before does not matter any more.
        self.message.clone_from(&self.lost);
        if self.ti.is_some() {
            self.question = Some(Question::Replace(Box::new(ti)));
        } else {
            self.start(ti);
        }
    }

    fn start(&mut self, ti: Ti) {
        if let Some(store) = &self.store {
            store.replace(ti.rom().clone());
        }
        self.ti = Some(ti);
        self.input = TiInput::default();
        self.ran_at = None;
        self.saved_at = f64::NEG_INFINITY;
    }

    /// Does what was asked for.
    pub fn follow(&mut self, ctx: &Context, command: TiCommand) {
        match command {
            // Old browsers do not tell when their window was closed.
            TiCommand::Pick if self.is_picking && !cfg!(target_arch = "wasm32") => {}
            TiCommand::Pick => {
                self.is_picking = true;
                ti_files::pick(ctx, &self.files.0);
            }
            TiCommand::Pedrom(model) => match Ti::pedrom(model) {
                Ok(ti) => self.offer(ti),
                Err(why) => self.message = Some(format!("{why}.")),
            },
            TiCommand::Reset => self.question = Some(Question::Reset),
            TiCommand::Remove => self.question = Some(Question::Remove),
            TiCommand::Answer(is_yes) => self.answer(is_yes),
            TiCommand::CloseMessage => self.message = None,
        }
    }

    fn answer(&mut self, is_yes: bool) {
        let question = self.question.take().filter(|_| is_yes);
        match question {
            None => {}
            Some(Question::Replace(ti)) => self.start(*ti),
            Some(Question::Reset) => {
                if let Some(Err(why)) = self.ti.as_mut().map(Ti::reset) {
                    self.message = Some(format!("{why}."));
                }
            }
            Some(Question::Remove) => {
                self.ti = None;
                self.ran_at = None;
                if let Some(store) = &self.store {
                    store.remove();
                }
            }
        }
    }

    /// Draws everything below the title. Returns what was pressed there.
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
        let places = ti::places(rect);
        let Some(ti) = &mut self.ti else {
            // Loading takes a moment. A page that goes away at once would only flicker.
            let is_there = self.stage == Stage::Ready;
            let below = rect.with_min_y(rect.top() + ti::HEADER);
            let message = self.message.as_deref();
            return is_there
                .then(|| ti_menu::start(ui, below, message, colors))
                .flatten();
        };
        ti::screen(ui, places.screen, ti, &mut self.picture);
        let pressed = ti::keys(ui, &places, ti, self.input.down(), colors);
        let command = if let Some(question) = &self.question {
            let [text, yes] = question.texts();
            let buttons = [
                (yes, TiCommand::Answer(true)),
                ("Cancel", TiCommand::Answer(false)),
            ];
            ti_menu::card(ui, places.screen, text, &buttons, colors)
        } else {
            if !pressed.is_empty() {
                ti.tap(pressed);
            }
            let text = self.message.as_deref();
            let buttons = [("OK", TiCommand::CloseMessage)];
            text.and_then(|text| ti_menu::card(ui, places.screen, text, &buttons, colors))
        };
        command.map(Command::Ti)
    }
}
