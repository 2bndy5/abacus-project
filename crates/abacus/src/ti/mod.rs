//! A real TI calculator, without a window.

pub mod keys;
pub mod store;

use std::collections::VecDeque;
use std::sync::Arc;
use ti_emu_m68k::{Calculator, CalculatorModel, DisplayBuffer, KeyMask, Modifier, RomImage};

/// How often [`Ti::run`] asks whether to go on, in seconds of the calculator's time.
const SLICE: f64 = 0.002;
/// How long a typed key is down and then up, in seconds. TI's system loses alpha if the next key
/// comes sooner.
const DOWN: f64 = 0.06;
const UP: f64 = 0.05;
/// How long a typed key waits for a calculator that never sleeps, in seconds.
const PATIENCE: f64 = 1.0;
/// How many typed keys can wait.
const MOST_TYPED: usize = 500;
/// How many keys may be pressed to end a modifier. Alpha needs two. PedroM shows 2nd for as long as
/// capitals are locked, so an even number leaves it off.
const MOST_ENDS: u8 = 4;
/// From this long on, work is worth keeping, in seconds. A blinking cursor takes much less.
const LONG_WORK: f64 = 0.5;
/// How long the window stays quick after a key, in seconds.
const AFTER_KEY: f64 = 0.5;
/// How long a sleeping calculator with a blank screen counts as busy, in seconds.
const BLANK: f64 = 1.0;

const PEDROM_TI89: &[u8] = include_bytes!("../../assets/pedrom/pedrom89.tib");
const PEDROM_TITANIUM: &[u8] = include_bytes!("../../assets/pedrom/pedrom89ti.tib");
const PEDROM_TI92_PLUS: &[u8] = include_bytes!("../../assets/pedrom/pedrom9x.tib");
const PEDROM_V200: &[u8] = include_bytes!("../../assets/pedrom/pedromv2.tib");

/// The TI calculator models Abacus supports, in menu order.
pub const MODELS: [CalculatorModel; 4] = [
    CalculatorModel::Ti89,
    CalculatorModel::Ti89Ti,
    CalculatorModel::Ti92Plus,
    CalculatorModel::TiV200,
];

/// A stable name for a supported TI model.
pub const fn model_id(model: CalculatorModel) -> &'static str {
    match model {
        CalculatorModel::Ti89Ti => "ti-89ti",
        CalculatorModel::Ti92Plus => "ti-92plus",
        CalculatorModel::TiV200 => "ti-v200",
        _ => "ti-89",
    }
}

/// The TI model saved under `id`, if supported.
pub fn model_from_id(id: &str) -> Option<CalculatorModel> {
    MODELS
        .into_iter()
        .find(|model| model_id(*model).eq_ignore_ascii_case(id))
}

/// The keys that change what the next key does.
const MODIFIERS: [(KeyMask, Modifier); 5] = [
    (KeyMask::SECOND, Modifier::Second),
    (KeyMask::DIAMOND, Modifier::Diamond),
    (KeyMask::SHIFT, Modifier::Shift),
    (KeyMask::ALPHA, Modifier::Alpha),
    (KeyMask::HAND, Modifier::Hand),
];

/// How often the window has to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// It works, or a key was just pressed.
    Busy,
    /// It waits for a key.
    Waiting,
    /// It is switched off.
    Off,
}

/// What a typed key needs before it is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    /// Whatever is active is meant.
    Anything,
    /// This modifier, or none.
    Exactly(Option<Modifier>),
    /// The same, for a key that is held and not only tapped.
    Held,
}

#[derive(Clone, Copy, Debug)]
struct Typed {
    key: KeyMask,
    needs: Needs,
}

/// What the typing does, with the time in clocks when that ends.
#[derive(Clone, Copy, Debug)]
enum Typing {
    Ready { since: u64 },
    Down(KeyMask, u64),
    Up(u64),
}

/// A calculator with its ROM.
pub struct Ti {
    calculator: Calculator,
    rom: Arc<[u8]>,
    speed: u32,
    /// Clocks that were asked for but not run yet, less than one.
    rest: f64,
    held: KeyMask,
    typed: VecDeque<Typed>,
    typing: Typing,
    /// How many keys were pressed to end a modifier, and whether the wanted one was pressed.
    ends: u8,
    is_prepared: bool,
    /// Whether a key was pressed since it works. TI's system remembers one, and drops the next.
    is_ahead: bool,
    is_changed: bool,
    /// Since when it has not slept.
    awake_since: Option<u64>,
    blank_since: Option<u64>,
    key_at: Option<u64>,
}

/// Makes the reason of the emulator a sentence of the window.
fn reason(error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    let mut characters = text.chars();
    let first = characters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(characters).collect()
}

impl Ti {
    /// The largest file that is looked at.
    pub const MOST: usize = 8 << 20;
    /// What is said about a larger one.
    pub const TOO_LARGE: &str = "This file is too large";

    /// Switches on a calculator with this ROM. One that does not name its model is taken for a
    /// TI-89.
    ///
    /// # Errors
    ///
    /// The reason for the owner, if the ROM cannot be used.
    pub fn open(rom: Arc<[u8]>) -> Result<Self, String> {
        Self::open_as(rom, CalculatorModel::Ti89)
    }

    /// Switches on a calculator with this ROM, which is for `model` if it does not name another.
    ///
    /// # Errors
    ///
    /// The reason for the owner, if the ROM cannot be used.
    pub fn open_as(rom: Arc<[u8]>, model: CalculatorModel) -> Result<Self, String> {
        if rom.len() > Self::MOST {
            return Err(Self::TOO_LARGE.into());
        }
        let image = RomImage::from_bytes(&rom).map_err(reason)?;
        let model = image.model().unwrap_or(model);
        Self::start(rom, image, model)
    }

    /// Switches on a calculator with PedroM, the free system that comes with Abacus.
    ///
    /// # Errors
    ///
    /// For models that are not in [`MODELS`].
    pub fn pedrom(model: CalculatorModel) -> Result<Self, String> {
        let rom = match model {
            CalculatorModel::Ti89Ti => PEDROM_TITANIUM,
            CalculatorModel::Ti92Plus => PEDROM_TI92_PLUS,
            CalculatorModel::TiV200 => PEDROM_V200,
            _ => PEDROM_TI89,
        };
        let image = RomImage::from_bytes(rom).map_err(reason)?;
        Self::start(rom.into(), image, model)
    }

    fn start(rom: Arc<[u8]>, image: RomImage, model: CalculatorModel) -> Result<Self, String> {
        if !MODELS.contains(&model) {
            return Err(format!("Abacus cannot show the {model} yet"));
        }
        Ok(Self {
            calculator: Calculator::with_model(image, model).map_err(reason)?,
            rom,
            speed: 1,
            rest: 0.0,
            held: KeyMask::empty(),
            typed: VecDeque::new(),
            typing: Typing::Ready { since: 0 },
            ends: 0,
            is_prepared: false,
            is_ahead: false,
            is_changed: true,
            awake_since: None,
            blank_since: None,
            key_at: None,
        })
    }

    /// The ROM as it was opened.
    pub fn rom(&self) -> &Arc<[u8]> {
        &self.rom
    }

    /// Which calculator it is.
    pub fn model(&self) -> CalculatorModel {
        self.calculator.model()
    }

    /// What its screen shows.
    pub fn screen(&self) -> &DisplayBuffer {
        self.calculator.display()
    }

    /// Its time since it was made, in clocks.
    pub fn clock(&self) -> u64 {
        self.calculator.clock()
    }

    /// Everything in it, to go on later.
    pub fn state(&self) -> Vec<u8> {
        self.calculator.save_state()
    }

    /// Goes on from a state. No key is down then, and the speed stays.
    ///
    /// # Errors
    ///
    /// The reason, if the state cannot be used. Nothing changes then.
    pub fn load(&mut self, state: &[u8]) -> Result<(), String> {
        self.calculator.load_state(state).map_err(reason)?;
        self.calculator.release(KeyMask::all());
        self.settle();
        self.is_changed = false;
        Ok(())
    }

    /// Takes the batteries out and puts them back.
    ///
    /// # Errors
    ///
    /// The reason, if there is no system in it any more. Nothing changes then.
    pub fn reset(&mut self) -> Result<(), String> {
        self.calculator.reset().map_err(reason)?;
        self.settle();
        self.is_changed = true;
        Ok(())
    }

    /// Forgets what belongs to the time before.
    fn settle(&mut self) {
        self.set_speed(self.speed);
        self.held = KeyMask::empty();
        self.typed.clear();
        self.typing = Typing::Ready {
            since: self.clock(),
        };
        (self.ends, self.is_prepared, self.is_ahead) = (0, false, false);
        (self.awake_since, self.blank_since, self.key_at) = (None, None, None);
    }

    /// Makes the CPU this many times as fast as the real one.
    pub fn set_speed(&mut self, times: u32) {
        self.speed = times.clamp(1, 10);
        let clocks = self.model().clocks_per_second();
        let clocks = clocks.saturating_mul(self.speed.into());
        self.calculator.set_clock_speed(clocks);
    }

    /// How many times as fast as the real one the CPU is.
    pub fn speed(&self) -> u32 {
        self.speed
    }

    fn clocks(&self, seconds: f64) -> u64 {
        // A cast of a number out of range gives the nearest one.
        (seconds * self.model().clocks_per_second() as f64) as u64
    }

    /// Whether so many seconds have passed since then.
    fn is_past(&self, since: u64, seconds: f64) -> bool {
        self.clock().saturating_sub(since) >= self.clocks(seconds)
    }

    /// Runs for some seconds, until `go_on` says no. It is asked after each small part.
    pub fn run(&mut self, seconds: f64, mut go_on: impl FnMut() -> bool) {
        let wanted = seconds.max(0.0) * self.model().clocks_per_second() as f64 + self.rest;
        let mut left = wanted as u64;
        self.rest = wanted.fract();
        let slice = self.clocks(SLICE);
        while left > 0 {
            self.type_next();
            let part = left.min(slice);
            self.calculator.run(part);
            left -= part;
            self.watch();
            if !go_on() {
                break;
            }
        }
    }

    /// Notes what it is doing.
    fn watch(&mut self) {
        let now = self.clock();
        if self.calculator.is_asleep() {
            self.awake_since = None;
            self.is_ahead = false;
        } else {
            let since = *self.awake_since.get_or_insert(now);
            self.is_changed |= self.is_past(since, LONG_WORK);
        }
        let is_blank = self.screen().pixels().iter().all(|&pixel| pixel == 0);
        self.blank_since = is_blank.then(|| self.blank_since.unwrap_or(now));
    }

    /// How busy it is.
    pub fn pace(&self) -> Pace {
        let is_key_new = self.key_at.is_some_and(|at| !self.is_past(at, AFTER_KEY));
        if self.is_typing() || is_key_new || !self.held.is_empty() || !self.calculator.is_asleep() {
            return Pace::Busy;
        }
        match self.blank_since {
            Some(since) if self.is_past(since, BLANK) => Pace::Off,
            _ => Pace::Waiting,
        }
    }

    /// Whether something has happened since the last [`set_kept`](Self::set_kept) that is worth
    /// keeping. Waiting is not.
    pub fn is_changed(&self) -> bool {
        self.is_changed
    }

    /// Notes that its state was kept.
    pub fn set_kept(&mut self) {
        self.is_changed = false;
        if self.awake_since.is_some() {
            self.awake_since = Some(self.clock());
        }
    }

    fn note_key(&mut self) {
        self.is_changed = true;
        self.key_at = Some(self.clock());
    }

    /// Presses keys now.
    fn press(&mut self, keys: KeyMask) -> bool {
        self.is_ahead |= !keys.is_empty() && self.calculator.is_busy();
        self.calculator.press(keys)
    }

    /// Whether new keys have to wait behind typed text. ON does not while it works, since it stops
    /// that. The text is gone then.
    fn has_to_wait(&mut self, keys: KeyMask) -> bool {
        if keys.contains(KeyMask::ON) && !self.calculator.is_asleep() {
            self.typed.clear();
            (self.ends, self.is_prepared) = (0, false);
            return false;
        }
        self.is_typing()
    }

    /// Makes these the keys that are down. Keys wait behind typed text.
    pub fn hold(&mut self, keys: KeyMask) {
        if keys == self.held {
            return;
        }
        self.note_key();
        let new = keys & !self.held;
        if self.has_to_wait(new) {
            for key in new.iter() {
                self.enqueue(key, Needs::Held);
            }
        } else {
            self.press(new);
        }
        self.calculator.release(self.held & !keys);
        self.held = keys;
    }

    /// The keys that are down.
    pub fn held(&self) -> KeyMask {
        self.held
    }

    /// The held keys that the calculator has. Others still wait behind typed text.
    fn down(&self) -> KeyMask {
        // The same key can also wait as text, while it is down.
        let held = |typed: &&Typed| matches!(typed.needs, Needs::Held);
        let waiting = self.typed.iter().filter(held).map(|typed| typed.key);
        self.held & !waiting.fold(KeyMask::empty(), |all, key| all | key)
    }

    /// Presses keys and lets them go. They wait behind typed text.
    pub fn tap(&mut self, keys: KeyMask) {
        self.note_key();
        if self.has_to_wait(keys) {
            for key in keys.iter() {
                self.enqueue(key, Needs::Anything);
            }
        } else if self.press(keys & !self.held) {
            self.calculator.release(keys & !self.held);
        }
    }

    /// Types a character once those before it are through. Returns `false` if no key has it, or if
    /// too many wait.
    pub fn type_character(&mut self, character: char) -> bool {
        keys::key_for(self.model(), character)
            .is_some_and(|(key, modifier)| self.type_key(key, modifier))
    }

    /// Taps a key with this modifier, or with none. It waits as typed characters do. Returns
    /// `false` if too many wait.
    pub fn type_key(&mut self, key: KeyMask, modifier: Option<Modifier>) -> bool {
        self.note_key();
        self.enqueue(key, Needs::Exactly(modifier))
    }

    fn enqueue(&mut self, key: KeyMask, needs: Needs) -> bool {
        let has_room = self.typed.len() < MOST_TYPED;
        if has_room {
            if !self.is_typing() {
                self.typing = Typing::Ready {
                    since: self.clock(),
                };
            }
            self.typed.push_back(Typed { key, needs });
        }
        has_room
    }

    /// Whether typed keys are still under way.
    pub fn is_typing(&self) -> bool {
        !self.typed.is_empty() || !matches!(self.typing, Typing::Ready { .. })
    }

    /// Which modifier is active: one that is held, or what the system shows.
    pub fn active(&self) -> Option<Modifier> {
        let held = MODIFIERS.iter().find(|(key, _)| self.held.contains(*key));
        held.map(|&(_, modifier)| modifier)
            .or_else(|| self.calculator.modifier())
    }

    /// Goes on with typed keys, one step at a time.
    fn type_next(&mut self) {
        let now = self.clock();
        match self.typing {
            Typing::Down(key, until) if now >= until => {
                if !self.down().contains(key) {
                    self.calculator.release(key);
                }
                self.typing = Typing::Up(now + self.clocks(UP));
            }
            Typing::Up(until) if now >= until => self.typing = Typing::Ready { since: now },
            Typing::Ready { since } => {
                let Some(&next) = self.typed.front() else {
                    return;
                };
                // While it works, it would miss the key or its modifier. A game may never sleep.
                if !self.calculator.is_asleep()
                    && (!self.is_past(since, PATIENCE) || self.would_miss(next))
                {
                    return;
                }
                let key = self.next_key(next);
                self.key_at = Some(now);
                self.press(key);
                self.typing = Typing::Down(key, now + self.clocks(DOWN));
            }
            _ => {}
        }
    }

    /// Whether TI's system would drop this key, since it works. A program that asks for keys itself
    /// gets the one that is not dropped.
    fn would_miss(&self, next: Typed) -> bool {
        let is_plain = !matches!(next.needs, Needs::Exactly(Some(_)));
        self.calculator.is_busy() && (self.is_ahead || !is_plain)
    }

    /// The key that brings the calculator closer to the next typed one, or that itself.
    fn next_key(&mut self, next: Typed) -> KeyMask {
        let down = self.down();
        let is_held = MODIFIERS.iter().any(|(key, _)| down.contains(*key));
        if let Needs::Exactly(needed) = next.needs
            && !is_held
        {
            let active = self.calculator.modifier();
            let is_right = active == needed
                || matches!(
                    (needed, active),
                    (Some(Modifier::Alpha), Some(Modifier::AlphaLock))
                        | (Some(Modifier::Shift), Some(Modifier::CapitalLock))
                );
            // Both locks end with alpha too. PedroM takes the hand for alpha where there is none.
            let alpha = if keys::is_wide(self.model()) {
                KeyMask::HAND
            } else {
                KeyMask::ALPHA
            };
            let key_of = |modifier: Modifier| match modifier {
                Modifier::Second => KeyMask::SECOND,
                Modifier::Diamond => KeyMask::DIAMOND,
                Modifier::Shift => KeyMask::SHIFT,
                Modifier::Hand => KeyMask::HAND,
                Modifier::Alpha | Modifier::AlphaLock | Modifier::CapitalLock => alpha,
            };
            match (active, needed) {
                _ if is_right => {}
                (Some(active), _) if self.ends < MOST_ENDS => {
                    self.ends += 1;
                    return key_of(active);
                }
                // Once is enough for a system that does not show it.
                (None, Some(needed)) if !self.is_prepared => {
                    self.is_prepared = true;
                    return key_of(needed);
                }
                _ => {}
            }
        }
        (self.ends, self.is_prepared) = (0, false);
        self.typed.pop_front();
        next.key
    }
}
