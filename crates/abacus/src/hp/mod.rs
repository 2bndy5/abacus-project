//! A real HP Saturn calculator, without a window.

pub mod keys;
pub mod roms;
pub mod store;

use saturnus_core::io::Key;
use saturnus_core::{Framebuffer, Machine, Model};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;

/// How often [`Hp::run`] asks whether to go on, in seconds of the calculator's time.
const SLICE: f64 = 0.002;
/// How long a typed key is down and then up, in seconds.
const DOWN: f64 = 0.06;
const UP: f64 = 0.05;
/// How long a typed key waits for a calculator that is busy, in seconds.
const PATIENCE: f64 = 1.0;
/// How many typed keys can wait.
const MOST_TYPED: usize = 500;
/// From this long on, work is worth keeping, in seconds.
const LONG_WORK: f64 = 0.5;
/// How long the window stays quick after a key, in seconds.
const AFTER_KEY: f64 = 0.5;
/// How long a sleeping calculator with its display off counts as busy, in seconds.
const BLANK: f64 = 1.0;

/// The HP Saturn calculator models that Abacus shows (all 131×64 LCD models).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HpModel {
    /// HP 48GX (4 MHz, 512 KB ROM, 128 KB RAM).
    Hp48gx,
    /// HP 48SX (2 MHz, 256 KB ROM, 32 KB RAM).
    Hp48sx,
    /// HP 38G (4 MHz, 512 KB ROM, 32 KB RAM).
    Hp38g,
    /// HP 49G (4 MHz, 2 MB flash, 512 KB RAM).
    Hp49g,
    /// HP 39G (4 MHz, 1 MB ROM, 256 KB RAM).
    Hp39g,
    /// HP 40G (4 MHz, 1 MB ROM, 256 KB RAM).
    Hp40g,
}

impl HpModel {
    /// Every supported model, in the order menus list them.
    pub const ALL: [HpModel; 6] = [
        Self::Hp48gx,
        Self::Hp48sx,
        Self::Hp38g,
        Self::Hp49g,
        Self::Hp39g,
        Self::Hp40g,
    ];

    /// One menu entry for the indistinguishable 39G and 40G ROMs.
    pub const MENU: [HpModel; 5] = [
        Self::Hp48gx,
        Self::Hp48sx,
        Self::Hp38g,
        Self::Hp49g,
        Self::Hp39g,
    ];

    /// The corresponding `saturnus-core` model.
    pub const fn core(self) -> Model {
        match self {
            Self::Hp48sx => Model::Hp48sx,
            Self::Hp48gx => Model::Hp48gx,
            Self::Hp38g => Model::Hp38g,
            Self::Hp49g => Model::Hp49g,
            Self::Hp39g => Model::Hp39g,
            Self::Hp40g => Model::Hp40g,
        }
    }

    /// Converts from a `saturnus-core` model, if Abacus supports it.
    pub const fn from_core(model: Model) -> Option<Self> {
        Some(match model {
            Model::Hp48sx => Self::Hp48sx,
            Model::Hp48gx => Self::Hp48gx,
            Model::Hp38g => Self::Hp38g,
            Model::Hp49g => Self::Hp49g,
            Model::Hp39g => Self::Hp39g,
            Model::Hp40g => Self::Hp40g,
            _ => return None,
        })
    }

    /// Short id used in saved settings, such as `"48gx"`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Hp48sx => "48sx",
            Self::Hp48gx => "48gx",
            Self::Hp38g => "38g",
            Self::Hp49g => "49g",
            Self::Hp39g => "39g",
            Self::Hp40g => "40g",
        }
    }

    /// Parses a short id from saved settings.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|model| model.id().eq_ignore_ascii_case(id))
    }

    /// Display name for titles and menus.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Hp48sx => "HP 48SX",
            Self::Hp48gx => "HP 48GX",
            Self::Hp38g => "HP 38G",
            Self::Hp49g => "HP 49G",
            Self::Hp39g | Self::Hp40g => "HP 39G/40G",
        }
    }

    /// Whether this model has a single shift key instead of left and right shifts.
    pub const fn is_single_shift(self) -> bool {
        matches!(self, Self::Hp38g | Self::Hp39g | Self::Hp40g)
    }

    /// Whether this model uses the HP 49G keyboard matrix (49G, 39G, 40G).
    pub const fn is_49_family(self) -> bool {
        matches!(self, Self::Hp49g | Self::Hp39g | Self::Hp40g)
    }

    /// Nominal CPU clock rate in Hz.
    pub fn clock_hz(self) -> u32 {
        self.core().clock_hz()
    }
}

impl std::fmt::Display for HpModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.title())
    }
}

/// Which modifier is active on the calculator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    /// Left shift (or the single SHIFT key on the 38G/39G/40G).
    Left,
    /// Right shift (48SX, 48GX, 49G).
    Right,
    /// Alpha entry mode.
    Alpha,
}

/// How often the window has to be drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// It works, or a key was just pressed.
    Busy,
    /// It waits for a key.
    Waiting,
    /// Its display is switched off.
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Needs {
    Anything,
    Exactly(Option<Shift>),
}

#[derive(Clone, Copy, Debug)]
struct Typed {
    key: Key,
    needs: Needs,
}

#[derive(Clone, Copy, Debug)]
enum Typing {
    Ready { since: u64 },
    Down(Key, u64),
    Up(u64),
}

/// A running HP Saturn calculator with its ROM.
pub struct Hp {
    machine: Machine,
    model: HpModel,
    rom: Arc<[u8]>,
    speed: u32,
    /// Cycles asked for but not run yet, less than one.
    rest: f64,
    held: HashSet<Key>,
    typed: VecDeque<Typed>,
    typing: Typing,
    ends: u8,
    is_prepared: bool,
    is_changed: bool,
    awake_since: Option<u64>,
    blank_since: Option<u64>,
    key_at: Option<u64>,
    halted: Option<String>,
    /// Cached framebuffer, refreshed after running or loading state.
    framebuffer: Framebuffer,
}

/// Capitalizes the first letter of an emulator error for display.
fn reason(error: impl std::fmt::Display) -> String {
    let text = error.to_string();
    let mut characters = text.chars();
    let first = characters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(characters).collect()
}

impl Hp {
    /// The largest file looked at (covers a 4 MB unpacked 49G ROM and zipped archives).
    pub const MOST: usize = 8 << 20;
    /// What is said about a larger file.
    pub const TOO_LARGE: &str = "This file is too large";

    /// Starts a calculator with this model and ROM.
    ///
    /// # Errors
    ///
    /// The reason for the owner, if the ROM cannot be used with `model`.
    pub fn open(model: HpModel, rom: Arc<[u8]>) -> Result<Self, String> {
        if rom.len() > Self::MOST {
            return Err(Self::TOO_LARGE.into());
        }
        let machine = Machine::new(model.core(), &rom).map_err(reason)?;
        let framebuffer = machine.framebuffer();
        Ok(Self {
            machine,
            model,
            rom,
            speed: 1,
            rest: 0.0,
            held: HashSet::new(),
            typed: VecDeque::new(),
            typing: Typing::Ready { since: 0 },
            ends: 0,
            is_prepared: false,
            is_changed: true,
            awake_since: None,
            blank_since: None,
            key_at: None,
            halted: None,
            framebuffer,
        })
    }

    /// The ROM as it was opened.
    pub fn rom(&self) -> &Arc<[u8]> {
        &self.rom
    }

    /// Which calculator it is.
    pub fn model(&self) -> HpModel {
        self.model
    }

    /// The current display: pixels, annunciators and contrast.
    pub fn screen(&self) -> &Framebuffer {
        &self.framebuffer
    }

    /// Total CPU cycles elapsed.
    pub fn cycles(&self) -> u64 {
        self.machine.cycles()
    }

    /// Why the CPU halted, if it hit an invalid opcode.
    pub fn halted(&self) -> Option<&str> {
        self.halted.as_deref()
    }

    /// Everything in it, to go on later.
    pub fn state(&self) -> Vec<u8> {
        self.machine.save_state()
    }

    /// Goes on from a saved state. No key is down then, and the speed stays.
    ///
    /// # Errors
    ///
    /// The reason, if the state cannot be used. Nothing changes then.
    pub fn load(&mut self, state: &[u8]) -> Result<(), String> {
        self.machine.load_state(state).map_err(reason)?;
        self.machine.release_all_keys();
        self.settle();
        self.is_changed = false;
        self.framebuffer = self.machine.framebuffer();
        Ok(())
    }

    /// Resets the calculator hardware.
    pub fn reset(&mut self) {
        self.machine.reset();
        self.machine.release_all_keys();
        self.settle();
        self.is_changed = true;
        self.framebuffer = self.machine.framebuffer();
    }

    fn settle(&mut self) {
        self.held.clear();
        self.typed.clear();
        self.typing = Typing::Ready {
            since: self.cycles(),
        };
        (self.ends, self.is_prepared) = (0, false);
        (self.awake_since, self.blank_since, self.key_at) = (None, None, None);
        self.halted = None;
    }

    /// Makes the CPU this many times as fast as the real one.
    pub fn set_speed(&mut self, times: u32) {
        self.speed = times.clamp(1, 10);
    }

    /// How many times as fast as the real one the CPU is.
    pub fn speed(&self) -> u32 {
        self.speed
    }

    fn cycles_for(&self, seconds: f64) -> u64 {
        (seconds * f64::from(self.model.clock_hz())) as u64
    }

    fn is_past(&self, since: u64, seconds: f64) -> bool {
        self.cycles().saturating_sub(since) >= self.cycles_for(seconds)
    }

    /// Runs for some seconds of wall time scaled by speed, until `go_on` says no.
    pub fn run(&mut self, seconds: f64, mut go_on: impl FnMut() -> bool) {
        if self.halted.is_some() {
            return;
        }
        let rate = f64::from(self.model.clock_hz()) * f64::from(self.speed);
        let wanted = seconds.max(0.0) * rate + self.rest;
        let mut left = wanted as u64;
        self.rest = wanted.fract();
        let slice = self.cycles_for(SLICE).max(1);
        while left > 0 {
            self.type_next();
            let part = left.min(slice);
            let before = self.machine.cycles();
            if let Err(halt) = self.machine.run_cycles(part) {
                self.halted = Some(reason(halt));
                break;
            }
            let ran = self.machine.cycles().saturating_sub(before).max(part);
            left = left.saturating_sub(ran);
            self.framebuffer = self.machine.framebuffer();
            self.watch();
            if !go_on() {
                break;
            }
        }
        self.framebuffer = self.machine.framebuffer();
    }

    fn watch(&mut self) {
        let now = self.cycles();
        if self.machine.is_shutdown() {
            self.awake_since = None;
        } else {
            let since = *self.awake_since.get_or_insert(now);
            self.is_changed |= self.is_past(since, LONG_WORK);
        }
        let is_blank = !self.machine.display_on();
        self.blank_since = is_blank.then(|| self.blank_since.unwrap_or(now));
    }

    /// How busy the calculator is.
    pub fn pace(&self) -> Pace {
        if self.halted.is_some() {
            return Pace::Off;
        }
        let is_key_new = self.key_at.is_some_and(|at| !self.is_past(at, AFTER_KEY));
        if self.is_typing() || is_key_new || !self.held.is_empty() || !self.machine.is_shutdown() {
            return Pace::Busy;
        }
        match self.blank_since {
            Some(since) if self.is_past(since, BLANK) => Pace::Off,
            _ => Pace::Waiting,
        }
    }

    /// Whether something worth keeping has happened since the last [`set_kept`](Self::set_kept).
    pub fn is_changed(&self) -> bool {
        self.is_changed
    }

    /// Notes that its state was kept.
    pub fn set_kept(&mut self) {
        self.is_changed = false;
        if self.awake_since.is_some() {
            self.awake_since = Some(self.cycles());
        }
    }

    fn note_key(&mut self) {
        self.is_changed = true;
        self.key_at = Some(self.cycles());
    }

    fn has_to_wait(&mut self, keys: &HashSet<Key>) -> bool {
        if keys.contains(&Key::On) && !self.machine.is_shutdown() {
            self.typed.clear();
            (self.ends, self.is_prepared) = (0, false);
            return false;
        }
        self.is_typing()
    }

    /// Makes these the keys that are held down.
    pub fn hold(&mut self, keys: HashSet<Key>) {
        if keys == self.held {
            return;
        }
        self.note_key();
        let added: Vec<Key> = keys.difference(&self.held).copied().collect();
        let removed: Vec<Key> = self.held.difference(&keys).copied().collect();
        if self.has_to_wait(&keys) {
            for key in added {
                self.enqueue(key, Needs::Anything);
            }
        } else {
            for key in added {
                let _ = self.machine.key_down(key);
            }
        }
        for key in removed {
            let _ = self.machine.key_up(key);
        }
        self.held = keys;
        self.framebuffer = self.machine.framebuffer();
    }

    /// The keys currently held down.
    pub fn held(&self) -> &HashSet<Key> {
        &self.held
    }

    /// Presses and releases a single key (waiting behind typed text).
    pub fn tap(&mut self, key: Key) {
        if !self.model.core().has_key(key) {
            return;
        }
        self.note_key();
        self.enqueue(key, Needs::Anything);
    }

    /// Types a character using the model's keyboard. Returns `false` if no key has it or the queue
    /// is full.
    pub fn type_character(&mut self, character: char) -> bool {
        keys::key_for(self.model, character).is_some_and(|(key, shift)| self.type_key(key, shift))
    }

    /// Taps a key with this shift state, or none.
    pub fn type_key(&mut self, key: Key, shift: Option<Shift>) -> bool {
        if !self.model.core().has_key(key) {
            return false;
        }
        self.note_key();
        self.enqueue(key, Needs::Exactly(shift))
    }

    fn enqueue(&mut self, key: Key, needs: Needs) -> bool {
        let has_room = self.typed.len() < MOST_TYPED;
        if has_room {
            if !self.is_typing() {
                self.typing = Typing::Ready {
                    since: self.cycles(),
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

    /// Which modifier is active: one that is physically held, or what the hardware annunciators
    /// show.
    pub fn active(&self) -> Option<Shift> {
        if self.held.contains(&Key::LeftShift) || self.held.contains(&Key::Shift) {
            return Some(Shift::Left);
        }
        if self.held.contains(&Key::RightShift) {
            return Some(Shift::Right);
        }
        if self.held.contains(&Key::Alpha) {
            return Some(Shift::Alpha);
        }
        let ann = self.framebuffer.annunciators;
        if ann.left_shift {
            Some(Shift::Left)
        } else if ann.right_shift {
            Some(Shift::Right)
        } else if ann.alpha {
            Some(Shift::Alpha)
        } else {
            None
        }
    }

    fn shift_key(&self, shift: Shift) -> Key {
        match shift {
            Shift::Left if self.model.is_single_shift() => Key::Shift,
            Shift::Left => Key::LeftShift,
            Shift::Right => Key::RightShift,
            Shift::Alpha => Key::Alpha,
        }
    }

    fn type_next(&mut self) {
        let now = self.cycles();
        match self.typing {
            Typing::Down(key, until) if now >= until => {
                if !self.held.contains(&key) {
                    let _ = self.machine.key_up(key);
                }
                self.typing = Typing::Up(now + self.cycles_for(UP));
            }
            Typing::Up(until) if now >= until => {
                self.typing = Typing::Ready { since: now };
            }
            Typing::Ready { since } => {
                let Some(&next) = self.typed.front() else {
                    return;
                };
                let busy = self.framebuffer.annunciators.busy;
                if (!self.machine.is_shutdown() || busy) && !self.is_past(since, PATIENCE) {
                    return;
                }
                let key = self.next_key(next);
                self.key_at = Some(now);
                let _ = self.machine.key_down(key);
                self.typing = Typing::Down(key, now + self.cycles_for(DOWN));
            }
            _ => {}
        }
    }

    fn next_key(&mut self, next: Typed) -> Key {
        let held_modifier = self.held.contains(&Key::LeftShift)
            || self.held.contains(&Key::RightShift)
            || self.held.contains(&Key::Shift)
            || self.held.contains(&Key::Alpha);
        if let Needs::Exactly(needed) = next.needs
            && !held_modifier
        {
            let active = self.active();
            if active != needed {
                match (active, needed) {
                    (Some(active), _) if self.ends < 3 => {
                        self.ends += 1;
                        return self.shift_key(active);
                    }
                    (None, Some(needed)) if !self.is_prepared => {
                        self.is_prepared = true;
                        return self.shift_key(needed);
                    }
                    _ => {}
                }
            }
        }
        (self.ends, self.is_prepared) = (0, false);
        self.typed.pop_front();
        next.key
    }
}
