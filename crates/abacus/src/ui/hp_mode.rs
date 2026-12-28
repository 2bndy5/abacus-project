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

/// A ROM waiting for the user to choose between matching models.
struct Ambiguous {
    rom: Arc<[u8]>,
    models: Vec<HpModel>,
}

/// The HP calculator mode state.
pub struct HpMode {
    hp: Option<Hp>,
    picture: Picture,
    input: HpInput,
    stage: Stage,
    is_kept: bool,
    store: Option<Store>,
    early: Option<Contents>,
    files: (Sender<File>, Receiver<File>),
    downloads: (
        Sender<(HpModel, Result<Vec<u8>, String>)>,
        Receiver<(HpModel, Result<Vec<u8>, String>)>,
    ),
    is_picking: bool,
    is_downloading: bool,
    ambiguous: Option<Ambiguous>,
    question: Option<Question>,
    message: Option<String>,
    lost: Option<String>,
    has_failed: bool,
    told: Option<String>,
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
            store: None,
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
        Self {
            hp: Some(hp),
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
        self.hp.as_ref().map(Hp::model)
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
        let commands = self.input.follow(ctx, &hp::places(rect, hp.model()), is_covered, hp);
        if self.had_focus && !has_focus {
            self.input.let_go(hp);
            self.keep();
        }
        self.had_focus = has_focus;
        self.run(ctx, MOST);
        let is_idle = self
            .hp
            .as_ref()
            .is_some_and(|hp| hp.is_changed() && hp.pace() != Pace::Busy);
        if is_idle && now - self.saved_at >= PAUSE {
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
        if self.ran_at.take().is_some()
            && let Some(hp) = &mut self.hp
        {
            self.input.let_go(hp);
            self.keep();
        }
    }

    /// Writes state to disk/IndexedDB if changed.
    pub fn keep(&mut self) {
        if let (Some(store), Some(hp), None) = (&self.store, &mut self.hp, &self.lost)
            && (hp.is_changed() || self.has_failed)
        {
            store.save(hp.state());
            hp.set_kept();
            self.has_failed = false;
            self.saved_at = self.now;
        }
    }

    /// Waits for pending writes to finish.
    pub fn finish(&mut self) {
        if let Some(store) = &mut self.store {
            store.finish();
        }
    }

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
                    "This file is not a supported HP ROM (48SX, 48GX, 38G, 49G, 39G or 40G).".into(),
                );
            }
            Identity::Exact { models: [one], .. } => match Hp::open(*one, rom.into()) {
                Ok(hp) => self.offer(hp),
                Err(why) => self.message = Some(format!("{why}.")),
            },
            Identity::Exact { models, .. } => {
                self.ambiguous = Some(Ambiguous {
                    rom: rom.into(),
                    models: models.to_vec(),
                });
            }
            Identity::Fits(models) if models.len() == 1 => {
                match Hp::open(models[0], rom.into()) {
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
        if self.hp.is_some() {
            self.question = Some(Question::Replace(Box::new(hp)));
        } else {
            self.start(hp);
        }
    }

    fn start(&mut self, hp: Hp) {
        if let Some(store) = &self.store {
            store.replace(hp.rom().clone());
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
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_download(&mut self, ctx: &Context, model: HpModel) {
        if self.is_downloading {
            return;
        }
        self.is_downloading = true;
        self.message = Some(format!("Downloading {} ROM from hpcalc.org…", model.title()));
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
                self.start(*hp);
                Some(Some(model))
            }
            Some(Question::Reset) => {
                if let Some(hp) = self.hp.as_mut() {
                    hp.reset();
                }
                None
            }
            Some(Question::Remove) => {
                self.hp = None;
                self.ran_at = None;
                if let Some(store) = &self.store {
                    store.remove();
                }
                Some(None)
            }
            Some(Question::Download(model)) => {
                self.start_download(ctx, model);
                None
            }
        }
    }

    /// Draws the HP calculator (or start page when no ROM is loaded).
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, colors: &Colors) -> Option<Command> {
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
        hp::screen(ui, places.screen, hp, &mut self.picture);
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
