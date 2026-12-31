//! What the window needs for the TI calculator: how it runs, its files, and what it asks and says.

use super::theme::Colors;
use super::ti::{self, Picture};
use super::ti_files::{self, Contents, File};
use super::ti_input::TiInput;
use super::{Command, shortcuts, ti_menu, ti_wide};
use crate::session::{Action, Settings};
use crate::ti::store::{Event, Kept, Store};
use crate::ti::{MODELS, Pace, Ti};
use eframe::egui::{self, Context, Key, Popup, Rect, Ui};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use ti_emu_m68k::CalculatorModel;
use web_time::Instant;

fn index(model: CalculatorModel) -> usize {
    // Only models that are there can be opened.
    MODELS
        .iter()
        .position(|&other| other == model)
        .unwrap_or_default()
}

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
    /// Shows another supported model.
    Select(CalculatorModel),
}

/// Something that cannot be undone.
enum Question {
    Replace(Box<Ti>),
    Reset,
    Remove,
}

impl Question {
    /// The question, and what the button for yes says.
    fn texts(&self) -> [String; 2] {
        let [text, yes] = match self {
            // It may not be the one that is shown.
            Self::Replace(ti) => {
                let model = ti.model();
                return [
                    format!("Replace the {model}? Everything in its memory will be lost."),
                    "Replace".into(),
                ];
            }
            Self::Reset => [
                "Reset the calculator? Everything that is not in its archive will be lost.",
                "Reset",
            ],
            Self::Remove => [
                "Remove this calculator? Everything in its memory will be lost.",
                "Remove",
            ],
        };
        [text.into(), yes.into()]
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

struct Snapshot {
    rom: Arc<[u8]>,
    state: Option<Vec<u8>>,
    is_damaged: bool,
}

#[derive(Default)]
struct Slot {
    snapshot: Option<Snapshot>,
    store: Option<Store>,
    is_loaded: bool,
    migration_failed: bool,
    migration_retry_at: f64,
    save_failed: bool,
    save_pending: bool,
    save_retry_at: f64,
}

/// The TI calculator in the window.
pub struct TiMode {
    ti: Option<Ti>,
    picture: Picture,
    input: TiInput,
    stage: Stage,
    /// Whether to open the owner's own files.
    is_kept: bool,
    slots: [Slot; MODELS.len()],
    store: Option<Store>,
    legacy: Option<Kept>,
    is_legacy_loaded: bool,
    selected: CalculatorModel,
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
    /// Storage-loss state for each model slot.
    lost_slots: [Option<String>; MODELS.len()],
    /// A legacy migration waiting for ROM and state writes to complete.
    migration: Option<(usize, u8)>,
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
            slots: std::array::from_fn(|_| Slot::default()),
            store: None,
            legacy: None,
            is_legacy_loaded: false,
            selected: MODELS[0],
            early: None,
            start: None,
            files: channel(),
            is_picking: false,
            question: None,
            message: None,
            lost: None,
            has_failed: false,
            told: None,
            lost_slots: std::array::from_fn(|_| None),
            migration: None,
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
        let selected = ti.model();
        Self {
            ti: Some(ti),
            selected,
            ..Self::default()
        }
    }

    /// The calculator, if there is one.
    pub fn ti(&self) -> Option<&Ti> {
        self.ti.as_ref()
    }

    /// The selected model, even when its ROM is not loaded.
    pub fn model(&self) -> CalculatorModel {
        self.selected
    }

    /// Everything before drawing: files, input, and the time since the last frame. Returns the
    /// shortcuts of Abacus.
    pub fn update(
        &mut self,
        ctx: &Context,
        rect: Rect,
        settings: &Settings,
        remembered_model: Option<CalculatorModel>,
    ) -> Vec<Command> {
        if self.stage == Stage::Closed {
            self.selected = remembered_model.unwrap_or(self.selected);
        }
        let (now, has_focus) = ctx.input(|input| (input.time, input.raw.focused));
        self.now = now;
        if self.stage == Stage::Closed {
            if self.is_kept {
                let wake = ctx.clone();
                self.store = Some(Store::new(move || wake.request_repaint()));
                for (slot, model) in self.slots.iter_mut().zip(MODELS) {
                    let ctx = ctx.clone();
                    slot.store = Some(Store::new_model(model, move || ctx.request_repaint()));
                }
            }
            self.stage = if self.store.is_some() {
                Stage::Loading
            } else {
                Stage::Ready
            };
        }
        ti_files::dropped(ctx, &self.files.0);
        self.maintain(ctx);
        if self.is_legacy_loaded {
            self.activate();
        }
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
        if ti.speed() != settings.ti_speed {
            ti.set_speed(settings.ti_speed);
        }
        let places = ti::places(rect, ti.model(), settings.ti_page);
        let is_covered = is_asked || Popup::is_any_open(ctx);
        let commands = self.input.follow(ctx, &places, is_covered, ti);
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
            .is_some_and(|ti| self.should_keep(ti.is_changed(), ti.pace()));
        if is_idle {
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
        if self.ran_at.take().is_some() {
            if let Some(ti) = &mut self.ti {
                self.input.let_go(ti);
            }
            self.snapshot(true);
        }
    }

    /// Processes storage work and retries without running the calculator.
    pub fn maintain(&mut self, ctx: &Context) {
        self.now = ctx.input(|input| input.time);
        self.receive();
        self.retry_failed_saves();
        self.request_retries(ctx);
    }

    /// Writes the state, if something has changed.
    pub fn keep(&mut self) {
        self.snapshot(false);
    }

    /// Waits until everything is written.
    pub fn finish(&mut self) {
        if let Some(store) = &mut self.store {
            store.finish();
        }
        for slot in &mut self.slots {
            if let Some(store) = &mut slot.store {
                store.finish();
            }
        }
    }

    /// Takes what has come from the files.
    fn receive(&mut self) {
        for index in 0..MODELS.len() {
            loop {
                let event = self.slots[index].store.as_ref().and_then(Store::receive);
                let Some(event) = event else {
                    break;
                };
                self.follow_event(event, Some(index));
            }
        }
        loop {
            let event = self.store.as_ref().and_then(Store::receive);
            let Some(event) = event else {
                break;
            };
            self.follow_event(event, None);
        }
        self.migrate_legacy();
        if self.is_ready() {
            self.stage = Stage::Ready;
            if let Some(early) = self.early.take() {
                self.open(early);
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

    fn follow_event(&mut self, event: Event, at: Option<usize>) {
        let is_first = at.map_or(!self.is_legacy_loaded, |at| !self.slots[at].is_loaded);
        match event {
            Event::Loaded(kept) => {
                if self.is_kept {
                    if let Some(at) = at {
                        self.slots[at].is_loaded = true;
                        if let Some(kept) = kept {
                            self.load_slot(at, kept);
                        }
                    } else {
                        self.is_legacy_loaded = true;
                        self.legacy = kept;
                    }
                } else {
                    self.is_legacy_loaded = true;
                    if let Some(kept) = kept {
                        self.go_on(kept);
                    }
                }
            }
            Event::Taken => {
                let message = "Abacus is open twice, and another window has saved this calculator. This one no \
                 longer saves it.";
                if let Some(at) = at {
                    if self.migration.is_some_and(|(migration, _)| migration == at) {
                        self.migration = None;
                    }
                    self.slots[at].migration_failed = false;
                    self.slots[at].save_failed = false;
                    self.slots[at].save_pending = false;
                    self.lost_slots[at] = Some(message.into());
                    self.message = Some(message.into());
                } else {
                    self.lose(message.into());
                }
            }
            Event::Failed(why) if is_first => {
                if let Some(at) = at {
                    if self.migration.is_some_and(|(migration, _)| migration == at) {
                        self.migration = None;
                    }
                    self.slots[at].is_loaded = true;
                    let message = format!("A calculator will not be kept. {why}");
                    self.lost_slots[at] = Some(message.clone());
                    self.lose(message);
                } else {
                    self.is_legacy_loaded = true;
                    self.lose(format!("A calculator will not be kept. {why}"));
                }
            }
            Event::Migrated => {
                if let (Some(at), Some((migrated, remaining))) = (at, self.migration.as_mut())
                    && *migrated == at
                {
                    *remaining = remaining.saturating_sub(1);
                    if *remaining == 0 {
                        self.slots[at].migration_failed = false;
                        self.slots[at].save_failed = false;
                        self.slots[at].save_pending = false;
                        self.legacy = None;
                        self.migration = None;
                        if let Some(store) = &self.store {
                            store.remove();
                        }
                    }
                }
            }
            Event::MigrationFailed(why) => {
                if let Some(at) = at {
                    self.migration = None;
                    self.slots[at].migration_failed = true;
                    self.slots[at].migration_retry_at = self.now + PAUSE;
                }
                if self.told.as_ref() != Some(&why) {
                    self.message = Some(format!("The calculator could not be saved. {why}"));
                    self.told = Some(why);
                }
            }
            Event::Wrote => {}
            Event::Saved => {
                if let Some(at) = at {
                    self.slots[at].save_failed = false;
                    self.slots[at].save_pending = false;
                } else {
                    self.has_failed = false;
                }
                self.saved_at = self.now;
            }
            Event::SaveFailed(why) => {
                if let Some(at) = at {
                    if self.slots[at].snapshot.is_some() {
                        self.slots[at].save_failed = true;
                        self.slots[at].save_pending = false;
                        self.slots[at].save_retry_at = self.now + PAUSE;
                    } else {
                        return;
                    }
                } else {
                    self.has_failed = true;
                }
                if self.told.as_ref() != Some(&why) {
                    self.message = Some(format!("The calculator could not be saved. {why}"));
                    self.told = Some(why);
                }
            }
            Event::Failed(why) => {
                if at.is_none() {
                    self.has_failed = true;
                }
                if self.told.as_ref() != Some(&why) {
                    self.message = Some(format!("The calculator could not be saved. {why}"));
                    self.told = Some(why);
                }
            }
        }
    }

    fn is_ready(&self) -> bool {
        if self.is_kept {
            self.is_legacy_loaded && self.slots[index(self.selected)].is_loaded
        } else {
            self.is_legacy_loaded || self.store.is_none()
        }
    }

    fn load_slot(&mut self, at: usize, kept: Kept) {
        let Some(rom) = kept.rom else {
            self.message = Some("The ROM of the calculator is not there any more.".into());
            return;
        };
        self.slots[at].snapshot = Some(Snapshot {
            rom: rom.into(),
            state: kept.state,
            is_damaged: kept.is_damaged,
        });
    }

    fn migrate_legacy(&mut self) {
        if self.migration.is_some() {
            return;
        }
        let Some(kept) = self.legacy.as_ref() else {
            return;
        };
        let Some(rom) = kept.rom.as_deref() else {
            self.legacy = None;
            return;
        };
        let model = match Ti::open(Arc::from(rom)) {
            Ok(ti) => ti.model(),
            Err(why) => {
                self.message = Some(format!("The ROM that was kept cannot be used. {why}."));
                self.legacy = None;
                return;
            }
        };
        let at = index(model);
        if !self.slots[at].is_loaded || self.lost_slots[at].is_some() {
            return;
        }
        if self.slots[at].migration_failed && self.now < self.slots[at].migration_retry_at {
            return;
        }
        let Some(legacy) = self.legacy.clone() else {
            return;
        };
        let Some(rom) = legacy.rom.clone() else {
            return;
        };
        let rom: Arc<[u8]> = rom.into();
        let snapshot = self.slots[at].snapshot.as_ref();
        let is_complete = snapshot.is_some_and(|snapshot| {
            snapshot.rom.as_ref() == rom.as_ref() && snapshot.state == legacy.state
        });
        if is_complete && !self.slots[at].migration_failed {
            self.legacy = None;
            if let Some(store) = &self.store {
                store.remove();
            }
        } else {
            let (rom, state) = if self.slots[at].migration_failed {
                let Some(snapshot) = self.slots[at].snapshot.as_ref() else {
                    return;
                };
                (snapshot.rom.clone(), snapshot.state.clone())
            } else if self.slots[at].snapshot.is_none()
                || snapshot.is_some_and(|snapshot| {
                    snapshot.rom.as_ref() == rom.as_ref()
                        && snapshot.state.is_none()
                        && legacy.state.is_some()
                })
            {
                (rom, legacy.state.clone())
            } else {
                return;
            };
            if let Some(store) = &self.slots[at].store {
                store.migrate(rom.clone(), state.clone().unwrap_or_default());
                self.migration = Some((at, 1));
                self.slots[at].migration_failed = false;
            }
            self.slots[at].snapshot = Some(Snapshot {
                rom,
                state,
                is_damaged: legacy.is_damaged,
            });
            if self.slots[index(self.selected)].snapshot.is_none() {
                self.selected = model;
            }
        }
    }

    fn legacy_model(&self) -> Option<CalculatorModel> {
        let rom = self.legacy.as_ref()?.rom.as_ref()?;
        Ti::open(Arc::from(rom.as_slice()))
            .ok()
            .map(|ti| ti.model())
    }

    fn activate(&mut self) {
        if self.is_kept && !self.is_legacy_loaded {
            return;
        }
        if self
            .migration
            .is_some_and(|(at, _)| at == index(self.selected))
        {
            return;
        }
        if self
            .ti
            .as_ref()
            .is_some_and(|ti| ti.model() == self.selected)
        {
            return;
        }
        self.ti = None;
        let at = index(self.selected);
        let Some(snapshot) = self.slots[at].snapshot.as_ref() else {
            return;
        };
        let rom = snapshot.rom.clone();
        let state: Option<Vec<u8>> = snapshot.state.clone();
        let is_damaged = snapshot.is_damaged;
        // A bare system may not say which model it is for.
        let mut ti = match Ti::open_as(rom, self.selected) {
            Ok(ti) if ti.model() == self.selected => ti,
            Ok(_) => {
                self.message = Some("The ROM that was kept is for another model.".into());
                return;
            }
            Err(why) => {
                self.message = Some(format!("The ROM that was kept cannot be used. {why}."));
                return;
            }
        };
        let mut bad_state = is_damaged;
        if let Some(state) = state
            && ti.load(&state).is_err()
        {
            if let Some(store) = &self.slots[at].store {
                store.refuse();
            }
            bad_state = true;
        }
        if bad_state {
            self.message = Some(
                "The memory of the calculator could not be read, so it starts anew. A copy of it \
                 is kept."
                    .into(),
            );
        }
        if !self.is_kept
            && self.lost.is_none()
            && let Some(store) = &self.store
        {
            store.replace_with_state(ti.rom().clone(), ti.state());
        }
        self.ti = Some(ti);
        self.input = TiInput::default();
        self.picture = Picture::default();
        self.ran_at = None;
    }

    fn snapshot(&mut self, force: bool) {
        let Some(ti) = &mut self.ti else {
            return;
        };
        let at = index(ti.model());
        let save_failed = if self.is_kept {
            self.slots[at].save_failed
        } else {
            self.has_failed
        };
        if !force && !ti.is_changed() && !save_failed {
            return;
        }
        let state = ti.state();
        self.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(state.clone()),
            is_damaged: false,
        });
        let store = if self.is_kept {
            self.slots[at].store.as_ref()
        } else {
            self.store.as_ref()
        };
        let is_lost = if self.is_kept {
            self.lost_slots[at].is_some()
        } else {
            self.lost.is_some()
        };
        if let (Some(store), false) = (store, is_lost) {
            store.save(state);
            ti.set_kept();
            self.saved_at = self.now;
            if self.is_kept {
                self.slots[at].save_pending = true;
            } else {
                self.has_failed = false;
            }
        }
    }

    fn should_keep(&self, is_changed: bool, pace: Pace) -> bool {
        let has_failed = if self.is_kept {
            self.slots[index(self.selected)].save_failed
                && !self.slots[index(self.selected)].save_pending
        } else {
            self.has_failed
        };
        (is_changed || has_failed) && pace != Pace::Busy && self.now - self.saved_at >= PAUSE
    }

    fn retry_failed_saves(&mut self) {
        if !self.is_kept {
            return;
        }
        for slot in &mut self.slots {
            if !slot.save_failed || slot.save_pending || self.now < slot.save_retry_at {
                continue;
            }
            let Some((store, snapshot)) = slot.store.as_ref().zip(slot.snapshot.as_ref()) else {
                continue;
            };
            let Some(state) = snapshot.state.as_ref() else {
                continue;
            };
            store.save(state.clone());
            slot.save_pending = true;
        }
    }

    fn request_retries(&self, ctx: &Context) {
        if let Some(next) = self.next_retry_at() {
            ctx.request_repaint_after(Duration::from_secs_f64((next - self.now).max(0.0)));
        }
    }

    fn next_retry_at(&self) -> Option<f64> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(at, slot)| {
                let save = (slot.snapshot.is_some() && slot.save_failed && !slot.save_pending)
                    .then_some(slot.save_retry_at);
                let migration = (self.legacy.is_some()
                    && slot.migration_failed
                    && self.lost_slots[at].is_none())
                .then_some(slot.migration_retry_at);
                save.into_iter().chain(migration).min_by(f64::total_cmp)
            })
            .reduce(f64::min)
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
        let mut ti = match Ti::open_as(rom.into(), self.unnamed()) {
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
        self.selected = ti.model();
        let model = ti.model();
        self.slots[index(model)].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(ti.state()),
            is_damaged: false,
        });
        self.ti = Some(ti);
    }

    /// The model of a ROM that does not name one. Only the systems for the TI-89 and the Voyage 200
    /// can lack the name.
    fn unnamed(&self) -> CalculatorModel {
        if self.selected == CalculatorModel::TiV200 {
            CalculatorModel::TiV200
        } else {
            CalculatorModel::Ti89
        }
    }

    /// Opens a ROM, or says why not. Asks before it replaces another one.
    pub fn open(&mut self, contents: Contents) {
        if self.stage != Stage::Ready {
            self.early = Some(contents);
            return;
        }
        match contents.and_then(|bytes| Ti::open_as(bytes.into(), self.unnamed())) {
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
        let model = ti.model();
        let has_model = self.slots[index(model)].snapshot.is_some()
            || self
                .ti
                .as_ref()
                .is_some_and(|current| current.model() == model)
            || self.lost_slots[index(model)].is_some();
        let is_loading = self.is_kept && !self.slots[index(model)].is_loaded;
        if has_model || is_loading || !self.is_kept && self.ti.is_some() {
            self.question = Some(Question::Replace(Box::new(ti)));
        } else {
            self.start(ti);
        }
    }

    fn start(&mut self, ti: Ti) {
        self.snapshot(true);
        self.ti = None;
        self.selected = ti.model();
        let at = index(self.selected);
        let rom = ti.rom().clone();
        let state = ti.state();
        self.slots[at].snapshot = Some(Snapshot {
            rom: rom.clone(),
            state: Some(state.clone()),
            is_damaged: false,
        });
        let store = if self.is_kept {
            self.slots[at].store.as_ref()
        } else {
            self.store.as_ref()
        };
        if let Some(store) = store {
            store.replace_with_state(ti.rom().clone(), state);
        }
        self.ti = Some(ti);
        self.input = TiInput::default();
        self.picture = Picture::default();
        self.ran_at = None;
        self.saved_at = f64::NEG_INFINITY;
    }

    /// Does what was asked for.
    pub fn follow(&mut self, ctx: &Context, command: TiCommand) -> Option<CalculatorModel> {
        let before = self.selected;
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
            TiCommand::Select(model) => {
                self.pause();
                self.ti = None;
                self.selected = model;
                self.question = None;
                self.activate();
            }
        }
        (before != self.selected).then_some(self.selected)
    }

    fn answer(&mut self, is_yes: bool) {
        let question = self.question.take().filter(|_| is_yes);
        match question {
            None => {}
            Some(Question::Replace(ti)) => {
                let model = ti.model();
                if self.is_kept && !self.slots[index(model)].is_loaded {
                    self.question = Some(Question::Replace(ti));
                } else {
                    self.start(*ti);
                }
            }
            Some(Question::Reset) => {
                if let Some(Err(why)) = self.ti.as_mut().map(Ti::reset) {
                    self.message = Some(format!("{why}."));
                }
            }
            Some(Question::Remove) => {
                let model = self.selected;
                self.ti = None;
                self.ran_at = None;
                let at = index(model);
                self.slots[at].snapshot = None;
                self.slots[at].save_failed = false;
                self.slots[at].save_pending = false;
                self.slots[at].migration_failed = false;
                if self.migration.is_some_and(|(migration, _)| migration == at) {
                    self.migration = None;
                }
                if self
                    .legacy_model()
                    .is_some_and(|legacy| index(legacy) == at)
                {
                    self.legacy = None;
                    if let Some(store) = &self.store {
                        store.remove();
                    }
                }
                let store = if self.is_kept {
                    self.slots[at].store.as_ref()
                } else {
                    self.store.as_ref()
                };
                if let Some(store) = store {
                    store.remove();
                }
            }
        }
    }

    /// Draws everything below the title. Returns what was pressed there.
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        colors: &Colors,
        settings: &Settings,
    ) -> Option<Command> {
        let Some(ti) = &mut self.ti else {
            // Loading takes a moment. A page that goes away at once would only flicker.
            let is_there = self.stage == Stage::Ready;
            let below = rect.with_min_y(rect.top() + ti::HEADER);
            let message = self.message.as_deref();
            if let Some(question @ Question::Replace(_)) = &self.question {
                let [text, yes] = question.texts();
                let buttons = [
                    (&*yes, TiCommand::Answer(true)),
                    ("Cancel", TiCommand::Answer(false)),
                ];
                return ti_menu::card(ui, below, &text, &buttons, colors).map(Command::Ti);
            }
            return is_there
                .then(|| ti_menu::start(ui, below, message, colors))
                .flatten();
        };
        let places = ti::places(rect, ti.model(), settings.ti_page);
        ti::screen(
            ui,
            places.screen,
            ti,
            &mut self.picture,
            settings.lcd,
            colors,
        );
        let pressed = ti::keys(ui, &places, ti, self.input.down(), colors);
        let page = places
            .switch
            .and_then(|place| ti_wide::switch(ui, place, settings.ti_page, colors));
        let command = if let Some(question) = &self.question {
            let [text, yes] = question.texts();
            let buttons = [
                (&*yes, TiCommand::Answer(true)),
                ("Cancel", TiCommand::Answer(false)),
            ];
            ti_menu::card(ui, places.screen, &text, &buttons, colors)
        } else {
            if !pressed.is_empty() {
                ti.tap(pressed);
            }
            let text = self.message.as_deref();
            let buttons = [("OK", TiCommand::CloseMessage)];
            text.and_then(|text| ti_menu::card(ui, places.screen, text, &buttons, colors))
        };
        let page = page.map(|ti_page| {
            let settings = settings.clone();
            Command::Act(Action::Change(Settings {
                ti_page,
                ..settings
            }))
        });
        command.map(Command::Ti).or(page)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn switching_snapshots_and_unloads_the_previous_model() {
        let mut mode = TiMode::with_ti(Ti::pedrom(CalculatorModel::Ti89).unwrap());
        mode.ti.as_mut().unwrap().run(0.01, || true);
        let first_clock = mode.ti.as_ref().unwrap().clock();
        mode.ran_at = Some(0.0);

        let ctx = Context::default();
        mode.follow(&ctx, TiCommand::Select(CalculatorModel::Ti89Ti));
        assert!(mode.ti.is_none());
        let first_state = mode.slots[index(CalculatorModel::Ti89)]
            .snapshot
            .as_ref()
            .unwrap()
            .state
            .clone();

        mode.start(Ti::pedrom(CalculatorModel::Ti89Ti).unwrap());
        mode.ti.as_mut().unwrap().run(0.02, || true);
        mode.ran_at = Some(0.0);
        mode.follow(&ctx, TiCommand::Select(CalculatorModel::Ti89));
        assert_eq!(
            mode.slots[index(CalculatorModel::Ti89)]
                .snapshot
                .as_ref()
                .unwrap()
                .state,
            first_state
        );
        assert_eq!(mode.ti.as_ref().unwrap().clock(), first_clock);
    }

    /// PedroM for the Voyage 200 does not say which model it is for.
    #[test]
    fn a_kept_pedrom_stays_a_voyage_200() {
        for model in MODELS {
            let mut ti = Ti::pedrom(model).unwrap();
            ti.run(0.1, || true);
            let kept = Kept {
                rom: Some(ti.rom().to_vec()),
                state: Some(ti.state()),
                is_damaged: false,
            };
            let mut mode = TiMode::kept();
            mode.selected = model;
            mode.is_legacy_loaded = true;
            mode.follow_event(Event::Loaded(Some(kept)), Some(index(model)));
            mode.activate();
            assert_eq!(mode.message, None, "{model}");
            let there = mode.ti.as_ref().unwrap();
            assert_eq!(there.model(), model);
            assert_eq!(there.clock(), ti.clock());
        }
    }

    #[test]
    fn a_file_without_a_name_is_for_the_voyage_200_if_that_is_chosen() {
        for has_ti89 in [false, true] {
            let mut mode = TiMode {
                stage: Stage::Ready,
                ..Default::default()
            };
            if has_ti89 {
                mode.start(Ti::pedrom(CalculatorModel::Ti89).unwrap());
            }
            mode.follow(
                &Context::default(),
                TiCommand::Select(CalculatorModel::TiV200),
            );
            let rom = Ti::pedrom(CalculatorModel::TiV200).unwrap().rom().to_vec();
            mode.open(Ok(rom.clone()));
            assert!(mode.question.is_none(), "{has_ti89}");
            let there = mode.ti.as_ref().unwrap();
            assert_eq!(there.model(), CalculatorModel::TiV200);

            // Which calculator would be lost is not a secret.
            mode.open(Ok(rom));
            let text = &mode.question.as_ref().unwrap().texts()[0];
            assert!(text.contains("Voyage 200"), "{text}");
        }
        // A TI-89 stays what it is taken for elsewhere.
        for model in [CalculatorModel::Ti89Ti, CalculatorModel::Ti92Plus] {
            let mut mode = TiMode {
                stage: Stage::Ready,
                selected: model,
                ..Default::default()
            };
            let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
            mode.open(Ok(ti.rom().to_vec()));
            assert_eq!(mode.ti.as_ref().unwrap().model(), CalculatorModel::Ti89);
        }
    }

    #[test]
    fn a_legacy_rom_moves_to_its_model_slot() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let kept = Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        };
        let mut mode = TiMode::kept();
        mode.selected = CalculatorModel::Ti89Ti;
        mode.slots[index(CalculatorModel::Ti89)].is_loaded = true;
        mode.legacy = Some(kept);
        mode.migrate_legacy();
        mode.is_legacy_loaded = true;
        mode.activate();

        assert_eq!(mode.selected, CalculatorModel::Ti89);
        assert_eq!(mode.ti.as_ref().unwrap().model(), CalculatorModel::Ti89);
        assert!(mode.slots[index(CalculatorModel::Ti89)].snapshot.is_some());
        assert!(mode.legacy.is_some());
    }

    #[test]
    fn an_import_waits_for_the_models_saved_state() {
        let mut mode = TiMode {
            stage: Stage::Ready,
            is_kept: true,
            ..Default::default()
        };
        mode.offer(Ti::pedrom(CalculatorModel::Ti89Ti).unwrap());

        assert!(matches!(mode.question, Some(Question::Replace(_))));
        mode.answer(true);
        assert!(matches!(mode.question, Some(Question::Replace(_))));
        assert!(mode.ti.is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn shared_store_switch_replaces_rom_and_state_together() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Instant;

        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!(
            "abacus-ti-switch-store-{}-{number}",
            std::process::id()
        ));
        let store = Store::in_folder(folder.clone(), || {});
        let mut mode = TiMode::with_store(store);
        mode.start(Ti::pedrom(CalculatorModel::Ti89).unwrap());
        mode.start(Ti::pedrom(CalculatorModel::Ti89Ti).unwrap());
        mode.follow(
            &Context::default(),
            TiCommand::Select(CalculatorModel::Ti89),
        );
        mode.finish();

        let store = Store::in_folder(folder.clone(), || {});
        let start = Instant::now();
        let kept = loop {
            if let Some(Event::Loaded(kept)) = store.receive() {
                break kept.unwrap();
            }
            assert!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        let mut ti = Ti::open(kept.rom.unwrap().into()).unwrap();
        assert_eq!(ti.model(), CalculatorModel::Ti89);
        assert!(ti.load(&kept.state.unwrap()).is_ok());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_kept_calculator_waits_for_legacy_loading() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let at = index(CalculatorModel::Ti89);
        let mut mode = TiMode {
            stage: Stage::Ready,
            is_kept: true,
            selected: CalculatorModel::Ti89,
            ..Default::default()
        };
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: None,
            is_damaged: false,
        });
        let ctx = Context::default();

        mode.update(&ctx, Rect::NOTHING, &Settings::default(), None);
        assert!(mode.ti.is_none());
        mode.is_legacy_loaded = true;
        mode.update(&ctx, Rect::NOTHING, &Settings::default(), None);
        assert_eq!(mode.ti.as_ref().unwrap().model(), CalculatorModel::Ti89);
    }

    #[test]
    fn selection_waits_for_the_migration_write() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let state = ti.state();
        let mut mode = TiMode::kept();
        let at = index(CalculatorModel::Ti89);
        mode.selected = CalculatorModel::Ti89Ti;
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(state.clone()),
            is_damaged: false,
        });
        mode.migration = Some((at, 1));

        mode.follow(
            &Context::default(),
            TiCommand::Select(CalculatorModel::Ti89),
        );
        assert!(mode.ti.is_none());
        mode.is_legacy_loaded = true;
        mode.follow_event(Event::Migrated, Some(at));
        mode.activate();
        assert_eq!(mode.ti.as_ref().unwrap().state(), state);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn an_inactive_failed_save_is_retried() {
        use std::fs;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{Duration as StdDuration, Instant};

        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder =
            std::env::temp_dir().join(format!("abacus-ti-retry-{}-{number}", std::process::id()));
        let store = Store::model_in_folder(CalculatorModel::Ti89, folder.clone(), || {});
        let start = Instant::now();
        loop {
            if matches!(store.receive(), Some(Event::Loaded(None))) {
                break;
            }
            assert!(start.elapsed() < StdDuration::from_secs(10));
            std::thread::sleep(StdDuration::from_millis(1));
        }
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        store.replace_with_state(ti.rom().clone(), ti.state());
        loop {
            if matches!(store.receive(), Some(Event::Wrote)) {
                break;
            }
            std::thread::sleep(StdDuration::from_millis(1));
        }
        let at = index(CalculatorModel::Ti89);
        let mut mode = TiMode::kept();
        mode.slots[at].store = Some(store);
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(ti.state()),
            is_damaged: false,
        });
        mode.slots[at].save_failed = true;
        mode.slots[at].save_retry_at = 0.0;
        mode.retry_failed_saves();
        let start = Instant::now();
        loop {
            if matches!(
                mode.slots[at].store.as_ref().and_then(Store::receive),
                Some(Event::Saved)
            ) {
                break;
            }
            assert!(start.elapsed() < StdDuration::from_secs(10));
            std::thread::sleep(StdDuration::from_millis(1));
        }
        assert!(mode.slots[at].save_pending);
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn migration_waits_for_writes_and_keeps_legacy_on_failure() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let mut mode = TiMode::kept();
        let at = index(CalculatorModel::Ti89);
        mode.slots[at].is_loaded = true;
        mode.legacy = Some(Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        });
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(vec![0, 1]),
            is_damaged: false,
        });
        mode.migration = Some((at, 1));

        mode.follow_event(Event::Wrote, Some(at));
        assert!(mode.legacy.is_some());
        mode.follow_event(Event::SaveFailed("old save failed".into()), Some(at));
        assert!(mode.migration.is_some());
        assert!(mode.slots[at].save_failed);
        mode.follow_event(Event::Migrated, Some(at));
        assert!(mode.legacy.is_none());
        assert!(!mode.has_failed);

        mode.legacy = Some(Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        });
        mode.migration = Some((at, 1));
        mode.follow_event(Event::MigrationFailed("disk full".into()), Some(at));
        assert!(mode.legacy.is_some());
        assert!(mode.migration.is_none());
        assert!(mode.lost_slots[at].is_none());
        assert!(mode.slots[at].migration_failed);

        let newer = vec![7, 8, 9];
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: Some(newer.clone()),
            is_damaged: false,
        });
        mode.now = mode.slots[at].migration_retry_at;
        mode.migrate_legacy();
        assert_eq!(mode.slots[at].snapshot.as_ref().unwrap().state, Some(newer));
    }

    #[test]
    fn a_failed_save_is_retried_while_idle() {
        let mut ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        ti.run(5.0, || true);
        ti.set_kept();
        let mut mode = TiMode::with_ti(ti);
        mode.is_kept = true;
        mode.slots[index(CalculatorModel::Ti89)].save_failed = true;
        mode.now = PAUSE;
        mode.saved_at = 0.0;

        assert!(mode.should_keep(false, Pace::Waiting));
    }

    #[test]
    fn another_models_save_does_not_clear_a_failed_slot() {
        let mut mode = TiMode::kept();
        let first = index(CalculatorModel::Ti89);
        let second = index(CalculatorModel::Ti89Ti);
        mode.slots[first].save_failed = true;

        mode.follow_event(Event::Saved, Some(second));

        assert!(mode.slots[first].save_failed);
        mode.follow_event(Event::Saved, Some(first));
        assert!(!mode.slots[first].save_failed);
    }

    #[test]
    fn a_removed_models_late_save_failure_does_not_retry() {
        let mut mode = TiMode::kept();
        let at = index(CalculatorModel::Ti89);
        mode.follow_event(Event::SaveFailed("too late".into()), Some(at));
        assert!(!mode.slots[at].save_failed);
        assert_eq!(mode.told, None);
    }

    #[test]
    fn a_lost_slot_has_no_retry_deadline() {
        let mut mode = TiMode::kept();
        let at = index(CalculatorModel::Ti89);
        mode.slots[at].migration_failed = true;
        mode.slots[at].migration_retry_at = 1.0;
        mode.legacy = Some(Kept {
            rom: None,
            state: None,
            is_damaged: false,
        });
        mode.lost_slots[at] = Some("taken".into());
        assert_eq!(mode.next_retry_at(), None);
    }

    #[test]
    fn removing_a_model_discards_only_its_legacy_state() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let mut mode = TiMode::kept();
        mode.selected = CalculatorModel::Ti89;
        mode.legacy = Some(Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        });
        mode.question = Some(Question::Remove);
        mode.answer(true);
        assert!(mode.legacy.is_none());

        mode.selected = CalculatorModel::Ti89Ti;
        mode.legacy = Some(Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        });
        mode.question = Some(Question::Remove);
        mode.answer(true);
        assert!(mode.legacy.is_some());
    }

    #[test]
    fn a_rom_only_destination_does_not_complete_migration() {
        let ti = Ti::pedrom(CalculatorModel::Ti89).unwrap();
        let mut mode = TiMode::kept();
        let at = index(CalculatorModel::Ti89);
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom: ti.rom().clone(),
            state: None,
            is_damaged: false,
        });
        mode.legacy = Some(Kept {
            rom: Some(ti.rom().to_vec()),
            state: Some(ti.state()),
            is_damaged: false,
        });

        mode.migrate_legacy();

        assert!(mode.legacy.is_some());
    }
}
