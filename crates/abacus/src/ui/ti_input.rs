//! Turns fingers, the mouse and the keyboard into keys of the TI calculator.

use super::ti::Places;
use super::{Command, shortcut};
use crate::session::Mode;
use crate::ti::{Ti, keys::is_wide};
use eframe::egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase,
};
use ti_emu_m68k::{KeyMask, Modifier};

/// What the computer's Shift key is used for, while it is down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shift {
    #[default]
    Up,
    /// Nothing yet. If it goes up like this, it was the calculator's own key.
    Alone,
    /// It made a character, or belongs to a shortcut.
    Used,
    /// It holds the calculator's key, since another key came with it.
    Held,
}

/// Everything that is down.
#[derive(Default)]
pub struct TiInput {
    fingers: Vec<((TouchDeviceId, TouchId), KeyMask, Pos2)>,
    mouse: Option<(KeyMask, Pos2)>,
    keys: Vec<(Key, KeyMask)>,
    shift: Shift,
    /// Whether the next text is only there because its key is still down.
    is_repeated: bool,
}

impl TiInput {
    /// Follows what has happened since the last frame, in order. Returns the shortcuts of Abacus.
    /// While something covers the keys, nothing reaches the calculator.
    pub fn follow(
        &mut self,
        ctx: &Context,
        places: &Places,
        is_covered: bool,
        ti: &mut Ti,
    ) -> Vec<Command> {
        let is_on_key = ctx.memory(|memory| memory.focused()).is_some();
        let (events, modifiers) = ctx.input(|input| (input.events.clone(), input.modifiers));
        if is_covered {
            self.let_go(ti);
            // It was used for what covers the keys.
            self.shift = if modifiers.shift {
                Shift::Used
            } else {
                Shift::Up
            };
            return Vec::new();
        }
        // Another page, or a window that turned, can have moved a key away.
        let is_there = |key, pos| key_at(places, pos) == key;
        self.fingers.retain(|&(_, key, pos)| is_there(key, pos));
        self.mouse = self.mouse.filter(|&(key, pos)| is_there(key, pos));
        ti.hold(self.down());
        let mut commands = Vec::new();
        for event in events {
            commands.extend(self.event(event, places, is_on_key, ti));
            ti.hold(self.down());
        }
        if !modifiers.shift && self.shift != Shift::Up {
            // It went up unseen, as when another window came to the front.
            self.shift = Shift::Up;
            ti.hold(self.down());
        }
        commands
    }

    /// Lets go of everything.
    pub fn let_go(&mut self, ti: &mut Ti) {
        *self = Self::default();
        ti.hold(KeyMask::empty());
    }

    /// The keys that are down.
    pub fn down(&self) -> KeyMask {
        let fingers = self.fingers.iter().map(|&(_, key, _)| key);
        let keys = self.keys.iter().map(|&(_, key)| key);
        let shift = if self.shift == Shift::Held {
            KeyMask::SHIFT
        } else {
            KeyMask::empty()
        };
        fingers.chain(keys).fold(
            self.mouse.map_or(KeyMask::empty(), |(key, _)| key) | shift,
            |all, key| all | key,
        )
    }

    fn event(
        &mut self,
        event: Event,
        places: &Places,
        is_on_key: bool,
        ti: &mut Ti,
    ) -> Option<Command> {
        match event {
            Event::Touch {
                device_id,
                id,
                phase,
                pos,
                ..
            } => {
                self.use_shift();
                // Browsers and systems also move the mouse to the first finger.
                self.mouse = None;
                let id = (device_id, id);
                let is_new = phase == TouchPhase::Start;
                let is_there = |key| key_at(places, pos) == key;
                self.fingers.retain_mut(|(other, key, place)| {
                    if *other != id {
                        return true;
                    }
                    *place = pos;
                    phase == TouchPhase::Move && is_there(*key)
                });
                if is_new {
                    self.fingers.push((id, key_at(places, pos), pos));
                }
            }
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                ..
            } => {
                self.use_shift();
                let is_down = pressed && self.fingers.is_empty();
                self.mouse = is_down.then(|| (key_at(places, pos), pos));
            }
            Event::PointerMoved(pos) => {
                let is_there = |&(key, _): &(KeyMask, _)| key_at(places, pos) == key;
                self.mouse = self.mouse.filter(is_there).map(|(key, _)| (key, pos));
            }
            Event::ModifiersChanged(modifiers) => {
                if !modifiers.shift {
                    if self.shift == Shift::Alone {
                        ti.tap(KeyMask::SHIFT);
                    }
                    self.shift = Shift::Up;
                } else if self.shift == Shift::Up {
                    self.shift = Shift::Alone;
                }
                if modifiers.ctrl || modifiers.alt || modifiers.command {
                    self.use_shift();
                }
            }
            Event::PointerGone => self.mouse = None,
            // Space presses the key that has the focus.
            Event::Text(text) if is_on_key && text == " " => {}
            Event::Text(text) => {
                self.use_shift();
                ti.hold(self.down());
                if !self.is_repeated {
                    for character in text.chars() {
                        ti.type_character(character);
                    }
                }
            }
            Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } => {
                self.is_repeated = repeat;
                if !repeat {
                    return self.press(key, modifiers, is_on_key, ti);
                }
            }
            Event::Key { key, .. } => {
                self.is_repeated = false;
                self.keys.retain(|&(other, _)| other != key);
            }
            _ => {}
        }
        None
    }

    /// Notes that Shift was not pressed for itself.
    fn use_shift(&mut self) {
        if self.shift != Shift::Up {
            self.shift = Shift::Used;
        }
    }

    fn press(
        &mut self,
        key: Key,
        modifiers: Modifiers,
        is_on_key: bool,
        ti: &mut Ti,
    ) -> Option<Command> {
        if modifiers.ctrl || modifiers.alt || modifiers.command {
            self.use_shift();
            return shortcut(key, modifiers, Mode::TiCalculator);
        }
        if matches!(key, Key::ShiftLeft | Key::ShiftRight) {
            return None;
        }
        if key == Key::Tab || is_on_key && matches!(key, Key::Enter | Key::Space) {
            self.use_shift();
            return None;
        }
        let is_wide = is_wide(ti.model());
        if let Some((key, modifier)) = with_modifier(key, is_wide) {
            self.use_shift();
            ti.type_key(key, Some(modifier));
        } else if let Some(mask) = named(key, is_wide) {
            if modifiers.shift {
                self.shift = Shift::Held;
                ti.hold(self.down());
            }
            self.keys.push((key, mask));
        }
        None
    }
}

/// The calculator's key at a place, or none.
fn key_at(places: &Places, pos: Pos2) -> KeyMask {
    let key = places.keys.iter().find(|(_, place)| place.contains(pos));
    key.map_or(KeyMask::empty(), |(key, _)| key.mask)
}

/// The calculator's key for one that needs a modifier there.
fn with_modifier(key: Key, is_wide: bool) -> Option<(KeyMask, Modifier)> {
    Some(match key {
        Key::Home if is_wide => (KeyMask::Q, Modifier::Diamond),
        Key::F6 if !is_wide => (KeyMask::F1, Modifier::Second),
        Key::F7 if !is_wide => (KeyMask::F2, Modifier::Second),
        Key::F8 if !is_wide => (KeyMask::F3, Modifier::Second),
        _ => return None,
    })
}

/// The calculator's key for one that types no character.
fn named(key: Key, is_wide: bool) -> Option<KeyMask> {
    Some(match key {
        Key::Enter => KeyMask::ENTER,
        Key::Escape => KeyMask::ESC,
        Key::Backspace => KeyMask::BACKSPACE,
        Key::ArrowLeft => KeyMask::LEFT,
        Key::ArrowRight => KeyMask::RIGHT,
        Key::ArrowUp => KeyMask::UP,
        Key::ArrowDown => KeyMask::DOWN,
        Key::Delete => KeyMask::CLEAR,
        Key::Home => KeyMask::HOME,
        Key::End => KeyMask::ON,
        Key::F1 => KeyMask::F1,
        Key::F2 => KeyMask::F2,
        Key::F3 => KeyMask::F3,
        Key::F4 => KeyMask::F4,
        Key::F5 => KeyMask::F5,
        Key::F6 if is_wide => KeyMask::F6,
        Key::F7 if is_wide => KeyMask::F7,
        Key::F8 if is_wide => KeyMask::F8,
        Key::PageUp => KeyMask::SECOND,
        Key::PageDown => KeyMask::DIAMOND,
        Key::Insert if is_wide => KeyMask::HAND,
        Key::Insert => KeyMask::ALPHA,
        _ => return None,
    })
}
