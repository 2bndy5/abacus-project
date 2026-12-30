//! What the window needs for the HP calculator: lifecycle, storage, downloads and cards.

use super::hp::{self, Picture};
use super::hp_input::HpInput;
use super::theme::Colors;
use super::ti_files::{self, Contents, File};
use super::{Command, hp_menu, shortcuts};
use crate::hp::roms::{self, Identity};
use crate::hp::store::{Event, Kept, Store};
use crate::hp::{Hp, HpModel, Pace};
use eframe::egui::{self, Context, Key, Popup, Rect, Ui};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use web_time::Instant;

fn index(model: HpModel) -> usize {
    HpModel::ALL
        .iter()
        .position(|candidate| *candidate == model)
        .unwrap_or(0)
}

const MOST: f64 = 0.1;
const MOST_OFF: f64 = 2.0;
const WORK: Duration = Duration::from_millis(10);
const PAUSE: f64 = 5.0;

/// What the menu and cards of the HP calculator ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HpCommand {
    /// Opens the system file picker for a ROM or zip archive.
    Pick,
    /// Asks confirmation before downloading an official ROM from hpcalc.org.
    AskDownload(HpModel),
    /// Starts the confirmed download.
    Download(HpModel),
    /// Picks a model when a ROM file fits more than one model.
    ChooseModel(HpModel),
    /// Resets the calculator hardware, after confirmation.
    Reset,
    /// Removes the calculator, after confirmation.
    Remove,
    /// Answers a confirmation question.
    Answer(bool),
    /// Dismisses the message card.
    CloseMessage,
    /// Shows another supported model.
    Select(HpModel),
}

enum Question {
    Replace(Box<Hp>),
    Reset,
    Remove,
    Download(HpModel),
}

impl Question {
    fn texts(&self) -> [String; 2] {
        match self {
            Self::Replace(hp) => [
                format!(
                    "Replace this calculator with {}? Its memory will be lost.",
                    hp.model()
                ),
                "Replace".into(),
            ],
            Self::Reset => [
                "Reset the calculator? Unsaved state may be lost.".into(),
                "Reset".into(),
            ],
            Self::Remove => [
                "Remove this calculator? Everything in its memory will be lost.".into(),
                "Remove".into(),
            ],
            Self::Download(model) => [
                format!(
                    "Download the official {} ROM from hpcalc.org?",
                    model.title()
                ),
                "Download".into(),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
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

/// A ROM waiting for the user to choose between matching models.
struct Ambiguous {
    rom: Arc<[u8]>,
    models: Vec<HpModel>,
}

type Download = (
    Sender<(HpModel, Result<Vec<u8>, String>)>,
    Receiver<(HpModel, Result<Vec<u8>, String>)>,
);

/// The HP calculator mode state.
pub struct HpMode {
    hp: Option<Hp>,
    picture: Picture,
    input: HpInput,
    stage: Stage,
    is_kept: bool,
    slots: [Slot; HpModel::ALL.len()],
    store: Option<Store>,
    legacy: Option<Kept>,
    is_legacy_loaded: bool,
    selected: HpModel,
    early: Option<Contents>,
    files: (Sender<File>, Receiver<File>),
    downloads: Download,
    is_picking: bool,
    is_downloading: bool,
    ambiguous: Option<Ambiguous>,
    question: Option<Question>,
    message: Option<String>,
    lost: Option<String>,
    has_failed: bool,
    told: Option<String>,
    lost_slots: [Option<String>; HpModel::ALL.len()],
    /// A legacy migration waiting for ROM and state writes to complete.
    migration: Option<(usize, u8)>,
    remembered_model: Option<HpModel>,
    now: f64,
    ran_at: Option<f64>,
    saved_at: f64,
    had_focus: bool,
}

impl Default for HpMode {
    fn default() -> Self {
        Self {
            hp: None,
            picture: Picture::default(),
            input: HpInput::default(),
            stage: Stage::Closed,
            is_kept: false,
            slots: std::array::from_fn(|_| Slot::default()),
            store: None,
            legacy: None,
            is_legacy_loaded: false,
            selected: HpModel::Hp48gx,
            early: None,
            files: channel(),
            downloads: channel(),
            is_picking: false,
            is_downloading: false,
            ambiguous: None,
            question: None,
            message: None,
            lost: None,
            has_failed: false,
            told: None,
            lost_slots: std::array::from_fn(|_| None),
            migration: None,
            remembered_model: None,
            now: 0.0,
            ran_at: None,
            saved_at: f64::NEG_INFINITY,
            had_focus: true,
        }
    }
}

impl HpMode {
    /// A mode backed by Abacus's persistent storage.
    pub fn kept() -> Self {
        Self {
            is_kept: true,
            ..Self::default()
        }
    }

    /// A mode backed by a custom store (for tests).
    pub fn with_store(store: Store) -> Self {
        Self {
            store: Some(store),
            ..Self::default()
        }
    }

    /// A mode started with an already-opened calculator (for tests).
    pub fn with_hp(hp: Hp) -> Self {
        let selected = hp.model();
        Self {
            hp: Some(hp),
            selected,
            stage: Stage::Ready,
            ..Self::default()
        }
    }

    /// The running calculator, if any.
    pub fn hp(&self) -> Option<&Hp> {
        self.hp.as_ref()
    }

    /// The model currently loaded (or chosen).
    pub fn model(&self) -> Option<HpModel> {
        Some(self.selected)
    }

    /// Runs before drawing: storage events, dropped files, input and simulation time.
    pub fn update(
        &mut self,
        ctx: &Context,
        rect: Rect,
        speed: u32,
        remembered_model: Option<HpModel>,
    ) -> Vec<Command> {
        self.remembered_model = remembered_model;
        if self.stage == Stage::Closed {
            self.selected = remembered_model.unwrap_or(self.selected);
        }
        let (now, has_focus) = ctx.input(|input| (input.time, input.raw.focused));
        self.now = now;
        if self.stage == Stage::Closed {
            if self.is_kept {
                let wake = ctx.clone();
                self.store = Some(Store::new(move || wake.request_repaint()));
                for (slot, model) in self.slots.iter_mut().zip(HpModel::ALL) {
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
        let escape = |input: &egui::InputState| input.key_pressed(Key::Escape);
        let is_asked = self.question.is_some() || self.ambiguous.is_some();
        if is_asked && !Popup::is_any_open(ctx) && ctx.input(escape) {
            self.answer(ctx, false);
            self.ambiguous = None;
        }
        let was_off = self.hp.as_ref().is_some_and(|hp| hp.pace() == Pace::Off);
        if was_off {
            self.run(ctx, MOST_OFF);
        }
        let Some(hp) = &mut self.hp else {
            return shortcuts(ctx);
        };
        if hp.speed() != speed {
            hp.set_speed(speed);
        }
        let is_covered = is_asked || Popup::is_any_open(ctx);
        let commands = self
            .input
            .follow(ctx, &hp::places(rect, hp.model()), is_covered, hp);
        if self.had_focus && !has_focus {
            self.input.let_go(hp);
            self.keep();
        }
        self.had_focus = has_focus;
        self.run(ctx, MOST);
        let is_idle = self
            .hp
            .as_ref()
            .is_some_and(|hp| self.should_keep(hp.is_changed(), hp.pace()));
        if is_idle {
            self.keep();
        }
        commands
    }

    fn run(&mut self, ctx: &Context, most: f64) {
        let Some(hp) = &mut self.hp else {
            return;
        };
        let passed = self.now - self.ran_at.unwrap_or(self.now);
        let start = Instant::now();
        hp.run(passed.min(most), || start.elapsed() < WORK);
        self.ran_at = Some(self.now);
        if let Some(why) = hp.halted()
            && self.message.is_none()
        {
            self.message = Some(format!("The calculator stopped. {why}."));
        }
        ctx.request_repaint_after(match hp.pace() {
            Pace::Busy => Duration::ZERO,
            Pace::Waiting => Duration::from_millis(50),
            Pace::Off => Duration::from_secs(1),
        });
    }

    /// Pauses emulation and saves state if changed.
    pub fn pause(&mut self) {
        if self.ran_at.take().is_some() {
            if let Some(hp) = &mut self.hp {
                self.input.let_go(hp);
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

    /// Writes state to disk/IndexedDB if changed.
    pub fn keep(&mut self) {
        self.snapshot(false);
    }

    /// Waits for pending writes to finish.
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

    fn receive(&mut self) {
        for at in 0..HpModel::ALL.len() {
            loop {
                let event = self.slots[at].store.as_ref().and_then(Store::receive);
                let Some(event) = event else {
                    break;
                };
                self.follow_event(event, Some(at));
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
        while let Ok((model, result)) = self.downloads.1.try_recv() {
            self.is_downloading = false;
            match result {
                Ok(rom) => match Hp::open(model, rom.into()) {
                    Ok(hp) => self.offer(hp),
                    Err(why) => self.message = Some(format!("{why}.")),
                },
                Err(why) => self.message = Some(format!("{why}.")),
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
        let Some(rom) = kept.rom.as_ref() else {
            self.legacy = None;
            return;
        };
        let identity = roms::identify(rom);
        let model = self
            .remembered_model
            .filter(|model| identity.models().contains(model))
            .or_else(|| identity.models().first().copied());
        let Some(model) = model else {
            self.message = Some("The ROM that was kept cannot be used.".into());
            self.legacy = None;
            return;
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

    fn legacy_model(&self) -> Option<HpModel> {
        let rom = self.legacy.as_ref()?.rom.as_ref()?;
        let identity = roms::identify(rom);
        self.remembered_model
            .filter(|model| identity.models().contains(model))
            .or_else(|| identity.models().first().copied())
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
            .hp
            .as_ref()
            .is_some_and(|hp| hp.model() == self.selected)
        {
            return;
        }
        self.hp = None;
        let at = index(self.selected);
        let Some(snapshot) = self.slots[at].snapshot.as_ref() else {
            return;
        };
        let rom = snapshot.rom.clone();
        let state: Option<Vec<u8>> = snapshot.state.clone();
        let is_damaged = snapshot.is_damaged;
        let mut hp = match Hp::open(self.selected, rom) {
            Ok(hp) => hp,
            Err(why) => {
                self.message = Some(format!("The ROM that was kept cannot be used. {why}."));
                return;
            }
        };
        let mut bad_state = is_damaged;
        if let Some(state) = state
            && hp.load(&state).is_err()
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
            store.replace_with_state(hp.rom().clone(), hp.state());
        }
        self.hp = Some(hp);
        self.input = HpInput::default();
        self.picture = Picture::default();
        self.ran_at = None;
    }

    fn snapshot(&mut self, force: bool) {
        let Some(hp) = &mut self.hp else {
            return;
        };
        let at = index(hp.model());
        let save_failed = if self.is_kept {
            self.slots[at].save_failed
        } else {
            self.has_failed
        };
        if !force && !hp.is_changed() && !save_failed {
            return;
        }
        let state = hp.state();
        self.slots[at].snapshot = Some(Snapshot {
            rom: hp.rom().clone(),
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
            hp.set_kept();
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
        let identity = roms::identify(&rom);
        let model = self
            .remembered_model
            .filter(|m| identity.models().contains(m))
            .or_else(|| identity.models().first().copied());
        let Some(model) = model else {
            self.message = Some("The ROM that was kept cannot be used.".into());
            return;
        };
        let mut hp = match Hp::open(model, rom.into()) {
            Ok(hp) => hp,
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
            && hp.load(&state).is_err()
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
        self.selected = hp.model();
        self.slots[index(hp.model())].snapshot = Some(Snapshot {
            rom: hp.rom().clone(),
            state: Some(hp.state()),
            is_damaged: false,
        });
        self.hp = Some(hp);
    }

    /// Opens a ROM file or zip archive, identifying its model or asking when ambiguous.
    pub fn open(&mut self, contents: Contents) {
        if self.stage != Stage::Ready {
            self.early = Some(contents);
            return;
        }
        let rom = match contents.and_then(|bytes| roms::unpack_if_zip(bytes, None)) {
            Ok(rom) => rom,
            Err(why) => {
                self.message = Some(format!("{why}."));
                return;
            }
        };
        let identity = roms::identify(&rom);
        match identity {
            Identity::Unknown => {
                self.message = Some(
                    "This file is not a supported HP ROM (48SX, 48GX, 38G, 49G or 39G/40G).".into(),
                );
            }
            Identity::Exact { models: [one], .. } => match Hp::open(*one, rom.into()) {
                Ok(hp) => self.offer(hp),
                Err(why) => self.message = Some(format!("{why}.")),
            },
            Identity::Exact {
                models: [HpModel::Hp39g, HpModel::Hp40g],
                ..
            } => match Hp::open(HpModel::Hp39g, rom.into()) {
                Ok(hp) => self.offer(hp),
                Err(why) => self.message = Some(format!("{why}.")),
            },
            Identity::Exact { models, .. } => {
                self.ambiguous = Some(Ambiguous {
                    rom: rom.into(),
                    models: models.to_vec(),
                });
            }
            Identity::Fits(models) if models.len() == 1 => match Hp::open(models[0], rom.into()) {
                Ok(hp) => self.offer(hp),
                Err(why) => self.message = Some(format!("{why}.")),
            },
            Identity::Fits(models)
                if matches!(models.as_slice(), [HpModel::Hp39g, HpModel::Hp40g]) =>
            {
                match Hp::open(HpModel::Hp39g, rom.into()) {
                    Ok(hp) => self.offer(hp),
                    Err(why) => self.message = Some(format!("{why}.")),
                }
            }
            Identity::Fits(models) => {
                self.ambiguous = Some(Ambiguous {
                    rom: rom.into(),
                    models,
                });
            }
        }
    }

    fn offer(&mut self, hp: Hp) {
        self.message.clone_from(&self.lost);
        self.ambiguous = None;
        let model = hp.model();
        let has_model = self.slots[index(model)].snapshot.is_some()
            || self
                .hp
                .as_ref()
                .is_some_and(|current| current.model() == model)
            || self.lost_slots[index(model)].is_some();
        let is_loading = self.is_kept && !self.slots[index(model)].is_loaded;
        if has_model || is_loading || !self.is_kept && self.hp.is_some() {
            self.question = Some(Question::Replace(Box::new(hp)));
        } else {
            self.start(hp);
        }
    }

    fn start(&mut self, hp: Hp) {
        self.snapshot(true);
        self.hp = None;
        self.selected = hp.model();
        let at = index(self.selected);
        let rom = hp.rom().clone();
        let state = hp.state();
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
            store.replace_with_state(hp.rom().clone(), state);
        }
        self.hp = Some(hp);
        self.input = HpInput::default();
        self.picture = Picture::default();
        self.ran_at = None;
        self.saved_at = f64::NEG_INFINITY;
    }

    /// Executes an HP command. Returns the chosen model if a new calculator was started or removed.
    pub fn follow(&mut self, ctx: &Context, command: HpCommand) -> Option<Option<HpModel>> {
        match command {
            HpCommand::Pick if self.is_picking && !cfg!(target_arch = "wasm32") => {}
            HpCommand::Pick => {
                self.is_picking = true;
                ti_files::pick_hp(ctx, &self.files.0);
            }
            HpCommand::AskDownload(model) => {
                self.question = Some(Question::Download(model));
            }
            HpCommand::Download(model) => {
                self.question = None;
                self.start_download(ctx, model);
            }
            HpCommand::ChooseModel(model) => {
                if let Some(ambiguous) = self.ambiguous.take() {
                    match Hp::open(model, ambiguous.rom) {
                        Ok(hp) => {
                            self.offer(hp);
                            return self.question.is_none().then_some(Some(model));
                        }
                        Err(why) => self.message = Some(format!("{why}.")),
                    }
                }
            }
            HpCommand::Reset => self.question = Some(Question::Reset),
            HpCommand::Remove => self.question = Some(Question::Remove),
            HpCommand::Answer(is_yes) => return self.answer(ctx, is_yes),
            HpCommand::CloseMessage => self.message = None,
            HpCommand::Select(model) => {
                self.pause();
                self.hp = None;
                self.selected = model;
                self.question = None;
                self.ambiguous = None;
                self.activate();
                return Some(Some(model));
            }
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_download(&mut self, ctx: &Context, model: HpModel) {
        if self.is_downloading {
            return;
        }
        self.is_downloading = true;
        self.message = Some(format!(
            "Downloading {} ROM from hpcalc.org…",
            model.title()
        ));
        let (sender, ctx) = (self.downloads.0.clone(), ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("hp-download".into())
            .spawn(move || {
                let result = roms::download(model);
                let _ = sender.send((model, result));
                ctx.request_repaint();
            });
        if let Err(error) = spawned {
            self.is_downloading = false;
            self.message = Some(format!("Could not start download: {error}."));
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn start_download(&mut self, _ctx: &Context, _model: HpModel) {}

    fn answer(&mut self, ctx: &Context, is_yes: bool) -> Option<Option<HpModel>> {
        let question = self.question.take().filter(|_| is_yes);
        match question {
            None => None,
            Some(Question::Replace(hp)) => {
                let model = hp.model();
                if self.is_kept && !self.slots[index(model)].is_loaded {
                    self.question = Some(Question::Replace(hp));
                    None
                } else {
                    self.start(*hp);
                    Some(Some(model))
                }
            }
            Some(Question::Reset) => {
                if let Some(hp) = self.hp.as_mut() {
                    hp.reset();
                }
                None
            }
            Some(Question::Remove) => {
                let model = self.selected;
                self.hp = None;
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
                Some(Some(model))
            }
            Some(Question::Download(model)) => {
                self.start_download(ctx, model);
                None
            }
        }
    }

    /// Draws the HP calculator (or start page when no ROM is loaded).
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors, lcd: bool) -> Option<Command> {
        let Some(hp) = &mut self.hp else {
            let is_there = self.stage == Stage::Ready;
            let below = rect.with_min_y(rect.top() + hp::HEADER);
            if let Some(ambiguous) = &self.ambiguous {
                let buttons: Vec<(&str, HpCommand)> = ambiguous
                    .models
                    .iter()
                    .map(|&m| (m.title(), HpCommand::ChooseModel(m)))
                    .collect();
                let area = below.shrink2(eframe::egui::vec2(12.0, 20.0));
                let card = area.with_max_y((area.top() + 140.0).min(area.bottom()));
                return hp_menu::card(
                    ui,
                    card,
                    "Which calculator is this ROM for?",
                    &buttons,
                    colors,
                )
                .map(Command::Hp);
            }
            if let Some(question @ Question::Replace(_)) = &self.question {
                let [text, yes] = question.texts();
                let buttons = [
                    (yes.as_str(), HpCommand::Answer(true)),
                    ("Cancel", HpCommand::Answer(false)),
                ];
                return hp_menu::card(ui, below, &text, &buttons, colors).map(Command::Hp);
            }
            let confirm = match &self.question {
                Some(Question::Download(model)) => Some(*model),
                _ => None,
            };
            return is_there
                .then(|| {
                    hp_menu::start(
                        ui,
                        below,
                        self.message.as_deref(),
                        self.is_downloading,
                        confirm,
                        colors,
                    )
                })
                .flatten();
        };
        let places = hp::places(rect, hp.model());
        hp::screen(ui, places.screen, hp, &mut self.picture, lcd, colors);
        let pressed = hp::keys(ui, &places, hp, &self.input.down(), colors);
        let command = if let Some(ambiguous) = &self.ambiguous {
            let buttons: Vec<(&str, HpCommand)> = ambiguous
                .models
                .iter()
                .map(|&m| (m.title(), HpCommand::ChooseModel(m)))
                .collect();
            hp_menu::card(
                ui,
                places.screen,
                "Which calculator is this ROM for?",
                &buttons,
                colors,
            )
        } else if let Some(question) = &self.question {
            let [text, yes] = question.texts();
            let buttons = [
                (yes.as_str(), HpCommand::Answer(true)),
                ("Cancel", HpCommand::Answer(false)),
            ];
            hp_menu::card(ui, places.screen, &text, &buttons, colors)
        } else {
            if let Some(key) = pressed {
                hp.tap(key);
            }
            let text = self.message.as_deref();
            if self.is_downloading {
                text.and_then(|text| hp_menu::card(ui, places.screen, text, &[], colors))
            } else {
                let buttons = [("OK", HpCommand::CloseMessage)];
                text.and_then(|text| hp_menu::card(ui, places.screen, text, &buttons, colors))
            }
        };
        command.map(Command::Hp)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn switching_snapshots_and_unloads_the_previous_model() {
        let first_rom: Arc<[u8]> = vec![0; HpModel::Hp48gx.core().rom_bytes()].into();
        let mut mode = HpMode::with_hp(Hp::open(HpModel::Hp48gx, first_rom).unwrap());
        mode.hp.as_mut().unwrap().run(0.001, || true);
        let first_cycles = mode.hp.as_ref().unwrap().cycles();
        mode.ran_at = Some(0.0);

        let ctx = Context::default();
        mode.follow(&ctx, HpCommand::Select(HpModel::Hp49g));
        assert!(mode.hp.is_none());
        let first_state = mode.slots[index(HpModel::Hp48gx)]
            .snapshot
            .as_ref()
            .unwrap()
            .state
            .clone();

        let second_rom: Arc<[u8]> = vec![0; HpModel::Hp49g.core().rom_bytes()].into();
        mode.start(Hp::open(HpModel::Hp49g, second_rom).unwrap());
        mode.hp.as_mut().unwrap().run(0.001, || true);
        mode.ran_at = Some(0.0);
        mode.follow(&ctx, HpCommand::Select(HpModel::Hp48gx));
        assert_eq!(
            mode.slots[index(HpModel::Hp48gx)]
                .snapshot
                .as_ref()
                .unwrap()
                .state,
            first_state
        );
        assert_eq!(mode.hp.as_ref().unwrap().cycles(), first_cycles);
    }

    #[test]
    fn a_legacy_rom_moves_to_its_model_slot() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let hp = Hp::open(HpModel::Hp48sx, rom.clone()).unwrap();
        let mut mode = HpMode::kept();
        mode.selected = HpModel::Hp48gx;
        mode.slots[index(HpModel::Hp48sx)].is_loaded = true;
        mode.legacy = Some(Kept {
            rom: Some(rom.to_vec()),
            state: Some(hp.state()),
            is_damaged: false,
        });
        mode.migrate_legacy();
        mode.is_legacy_loaded = true;
        mode.activate();

        assert_eq!(mode.selected, HpModel::Hp48sx);
        assert_eq!(mode.hp.as_ref().unwrap().model(), HpModel::Hp48sx);
        assert!(mode.slots[index(HpModel::Hp48sx)].snapshot.is_some());
        assert!(mode.legacy.is_some());
    }

    #[test]
    fn migration_waits_for_writes_and_keeps_legacy_on_failure() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let mut mode = HpMode::kept();
        let at = index(HpModel::Hp48sx);
        mode.slots[at].is_loaded = true;
        mode.legacy = Some(Kept {
            rom: Some(rom.to_vec()),
            state: Some(vec![1, 2, 3]),
            is_damaged: false,
        });
        mode.slots[at].snapshot = Some(Snapshot {
            rom: rom.clone(),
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
            rom: Some(rom.to_vec()),
            state: Some(vec![1, 2, 3]),
            is_damaged: false,
        });
        mode.migration = Some((at, 1));
        mode.follow_event(Event::MigrationFailed("disk full".into()), Some(at));
        assert!(mode.legacy.is_some());
        assert!(mode.migration.is_none());
        assert!(mode.lost_slots[at].is_none());
        assert!(mode.slots[at].migration_failed);

        mode.slots[at].snapshot = Some(Snapshot {
            rom: rom.clone(),
            state: Some(vec![4, 5, 6]),
            is_damaged: false,
        });
        mode.now = mode.slots[at].migration_retry_at;
        mode.migrate_legacy();
        assert_eq!(
            mode.slots[at].snapshot.as_ref().unwrap().state,
            Some(vec![4, 5, 6])
        );
    }

    #[test]
    fn a_failed_save_is_retried_while_idle() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let hp = Hp::open(HpModel::Hp48sx, rom).unwrap();
        let mut mode = HpMode::with_hp(hp);
        mode.is_kept = true;
        mode.hp.as_mut().unwrap().set_kept();
        mode.slots[index(HpModel::Hp48sx)].save_failed = true;
        mode.now = PAUSE;
        mode.saved_at = 0.0;

        assert!(mode.should_keep(false, Pace::Off));
    }

    #[test]
    fn another_models_save_does_not_clear_a_failed_slot() {
        let mut mode = HpMode::kept();
        let first = index(HpModel::Hp48gx);
        let second = index(HpModel::Hp49g);
        mode.slots[first].save_failed = true;

        mode.follow_event(Event::Saved, Some(second));

        assert!(mode.slots[first].save_failed);
        mode.follow_event(Event::Saved, Some(first));
        assert!(!mode.slots[first].save_failed);
    }

    #[test]
    fn a_removed_models_late_save_failure_does_not_retry() {
        let mut mode = HpMode::kept();
        let at = index(HpModel::Hp48gx);
        mode.follow_event(Event::SaveFailed("too late".into()), Some(at));
        assert!(!mode.slots[at].save_failed);
        assert_eq!(mode.told, None);
    }

    #[test]
    fn a_lost_slot_has_no_retry_deadline() {
        let mut mode = HpMode::kept();
        let at = index(HpModel::Hp48gx);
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
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let mut mode = HpMode::kept();
        mode.selected = HpModel::Hp48sx;
        mode.legacy = Some(Kept {
            rom: Some(rom.to_vec()),
            state: Some(vec![1, 2, 3]),
            is_damaged: false,
        });
        mode.question = Some(Question::Remove);
        mode.answer(&Context::default(), true);
        assert!(mode.legacy.is_none());

        mode.selected = HpModel::Hp49g;
        mode.legacy = Some(Kept {
            rom: Some(rom.to_vec()),
            state: Some(vec![1, 2, 3]),
            is_damaged: false,
        });
        mode.question = Some(Question::Remove);
        mode.answer(&Context::default(), true);
        assert!(mode.legacy.is_some());
    }

    #[test]
    fn a_rom_only_destination_does_not_complete_migration() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let mut mode = HpMode::kept();
        let at = index(HpModel::Hp48sx);
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom: rom.clone(),
            state: None,
            is_damaged: false,
        });
        mode.legacy = Some(Kept {
            rom: Some(rom.to_vec()),
            state: Some(vec![1, 2, 3]),
            is_damaged: false,
        });

        mode.migrate_legacy();

        assert!(mode.legacy.is_some());
    }

    #[test]
    fn the_shared_39g_40g_rom_does_not_ask() {
        let mut mode = HpMode {
            stage: Stage::Ready,
            ..Default::default()
        };
        mode.open(Ok(vec![0; 2 * 1024 * 1024]));

        assert!(mode.ambiguous.is_none());
        assert_eq!(mode.hp.as_ref().unwrap().model(), HpModel::Hp39g);
    }

    #[test]
    fn an_import_waits_for_the_models_saved_state() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp49g.core().rom_bytes()].into();
        let mut mode = HpMode {
            stage: Stage::Ready,
            is_kept: true,
            ..Default::default()
        };
        mode.offer(Hp::open(HpModel::Hp49g, rom).unwrap());

        assert!(matches!(mode.question, Some(Question::Replace(_))));
        mode.answer(&Context::default(), true);
        assert!(matches!(mode.question, Some(Question::Replace(_))));
        assert!(mode.hp.is_none());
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
            "abacus-hp-switch-store-{}-{number}",
            std::process::id()
        ));
        let store = Store::in_folder(folder.clone(), || {});
        let mut mode = HpMode::with_store(store);
        let rom = Arc::from(vec![0; HpModel::Hp48gx.core().rom_bytes()]);
        mode.start(Hp::open(HpModel::Hp48gx, rom).unwrap());
        let rom = Arc::from(vec![0; HpModel::Hp49g.core().rom_bytes()]);
        mode.start(Hp::open(HpModel::Hp49g, rom).unwrap());
        mode.follow(&Context::default(), HpCommand::Select(HpModel::Hp48gx));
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
        let mut hp = Hp::open(HpModel::Hp48gx, kept.rom.unwrap().into()).unwrap();
        assert_eq!(hp.model(), HpModel::Hp48gx);
        assert!(hp.load(&kept.state.unwrap()).is_ok());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_kept_calculator_waits_for_legacy_loading() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let at = index(HpModel::Hp48sx);
        let mut mode = HpMode {
            stage: Stage::Ready,
            is_kept: true,
            selected: HpModel::Hp48sx,
            ..Default::default()
        };
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom,
            state: None,
            is_damaged: false,
        });
        let ctx = Context::default();

        mode.update(&ctx, Rect::NOTHING, 1, None);
        assert!(mode.hp.is_none());
        mode.is_legacy_loaded = true;
        mode.update(&ctx, Rect::NOTHING, 1, None);
        assert_eq!(mode.hp.as_ref().unwrap().model(), HpModel::Hp48sx);
    }

    #[test]
    fn selection_waits_for_the_migration_write() {
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48sx.core().rom_bytes()].into();
        let hp = Hp::open(HpModel::Hp48sx, rom.clone()).unwrap();
        let mut mode = HpMode::kept();
        let at = index(HpModel::Hp48sx);
        let state = hp.state();
        mode.selected = HpModel::Hp48gx;
        mode.slots[at].is_loaded = true;
        mode.slots[at].snapshot = Some(Snapshot {
            rom,
            state: Some(state.clone()),
            is_damaged: false,
        });
        mode.migration = Some((at, 1));

        mode.follow(&Context::default(), HpCommand::Select(HpModel::Hp48sx));
        assert!(mode.hp.is_none());
        mode.is_legacy_loaded = true;
        mode.follow_event(Event::Migrated, Some(at));
        mode.activate();
        assert_eq!(mode.hp.as_ref().unwrap().state(), state);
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
            std::env::temp_dir().join(format!("abacus-hp-retry-{}-{number}", std::process::id()));
        let store = Store::model_in_folder(HpModel::Hp48gx, folder.clone(), || {});
        let start = Instant::now();
        loop {
            if matches!(store.receive(), Some(Event::Loaded(None))) {
                break;
            }
            assert!(start.elapsed() < StdDuration::from_secs(10));
            std::thread::sleep(StdDuration::from_millis(1));
        }
        let rom: Arc<[u8]> = vec![0; HpModel::Hp48gx.core().rom_bytes()].into();
        store.replace_with_state(rom.clone(), vec![0]);
        loop {
            if matches!(store.receive(), Some(Event::Wrote)) {
                break;
            }
            std::thread::sleep(StdDuration::from_millis(1));
        }
        let at = index(HpModel::Hp48gx);
        let mut mode = HpMode::kept();
        mode.slots[at].store = Some(store);
        mode.slots[at].snapshot = Some(Snapshot {
            rom,
            state: Some(vec![1, 2, 3]),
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
}
