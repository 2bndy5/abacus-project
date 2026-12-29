//! Turns fingers, the mouse and the keyboard into keys of the HP calculator.

use super::hp::Places;
use super::{Command, shortcut};
use crate::hp::{Hp, HpModel, Shift};
use crate::session::Mode;
use eframe::egui::{
    Context, Event, Key as EguiKey, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId,
    TouchPhase,
};
use saturnus_core::io::Key;
use std::collections::HashSet;

/// Everything that is currently pressed down.
#[derive(Default)]
pub struct HpInput {
    fingers: Vec<((TouchDeviceId, TouchId), Option<Key>)>,
    mouse: Option<Key>,
    keys: Vec<(EguiKey, Key)>,
    is_repeated: bool,
}

impl HpInput {
    /// Processes input events for this frame and returns Abacus shortcuts.
    pub fn follow(
        &mut self,
        ctx: &Context,
        places: &Places,
        is_covered: bool,
        hp: &mut Hp,
    ) -> Vec<Command> {
        let is_on_key = ctx.memory(|memory| memory.focused()).is_some();
        let events = ctx.input(|input| input.events.clone());
        if is_covered {
            self.let_go(hp);
            return Vec::new();
        }
        let mut commands = Vec::new();
        for event in events {
            commands.extend(self.event(event, places, is_on_key, hp));
            hp.hold(self.down());
        }
        commands
    }

    /// Releases every held key.
    pub fn let_go(&mut self, hp: &mut Hp) {
        *self = Self::default();
        hp.hold(HashSet::new());
    }

    /// The set of calculator keys currently down.
    pub fn down(&self) -> HashSet<Key> {
        let mut set = HashSet::new();
        for &(_, key) in &self.fingers {
            if let Some(key) = key {
                set.insert(key);
            }
        }
        if let Some(key) = self.mouse {
            set.insert(key);
        }
        for &(_, key) in &self.keys {
            set.insert(key);
        }
        set
    }

    fn event(
        &mut self,
        event: Event,
        places: &Places,
        is_on_key: bool,
        hp: &mut Hp,
    ) -> Option<Command> {
        match event {
            Event::Touch {
                device_id,
                id,
                phase,
                pos,
                ..
            } => {
                self.mouse = None;
                let id = (device_id, id);
                let is_new = phase == TouchPhase::Start;
                let hit = key_at(places, pos);
                self.fingers
                    .retain(|&(other, key)| other != id || phase == TouchPhase::Move && key == hit);
                if is_new {
                    self.fingers.push((id, hit));
                }
            }
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                ..
            } => {
                let is_down = pressed && self.fingers.is_empty();
                self.mouse = is_down.then(|| key_at(places, pos)).flatten();
            }
            Event::PointerMoved(pos) if self.mouse != key_at(places, pos) => {
                self.mouse = None;
            }
            Event::PointerGone => self.mouse = None,
            Event::Text(text) if is_on_key && text == " " => {}
            Event::Text(text) => {
                if !self.is_repeated {
                    for character in text.chars() {
                        hp.type_character(character);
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
                    return self.press(key, modifiers, is_on_key, hp);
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

    fn press(
        &mut self,
        key: EguiKey,
        modifiers: Modifiers,
        is_on_key: bool,
        hp: &mut Hp,
    ) -> Option<Command> {
        if modifiers.ctrl || modifiers.alt || modifiers.command {
            return shortcut(key, modifiers, Mode::HpCalculator);
        }
        if key == EguiKey::Tab || is_on_key && matches!(key, EguiKey::Enter | EguiKey::Space) {
            return None;
        }
        if let Some(hp_key) = named(hp.model(), key) {
            self.keys.push((key, hp_key));
        } else if key == EguiKey::F6 {
            hp.type_key(Key::F, None);
        } else if key == EguiKey::PageUp {
            hp.type_key(
                if hp.model().is_single_shift() {
                    Key::Shift
                } else {
                    Key::LeftShift
                },
                Some(Shift::Left),
            );
        }
        None
    }
}

fn key_at(places: &Places, pos: Pos2) -> Option<Key> {
    places
        .keys
        .iter()
        .find(|(_, place)| place.contains(pos))
        .map(|(key, _)| key.key)
}

fn named(model: HpModel, key: EguiKey) -> Option<Key> {
    let key = match key {
        EguiKey::Enter => Key::Enter,
        EguiKey::Escape => Key::On,
        EguiKey::Backspace => {
            if model.core().has_key(Key::Backspace) {
                Key::Backspace
            } else {
                Key::Del
            }
        }
        EguiKey::Delete => Key::Del,
        EguiKey::ArrowLeft => Key::Left,
        EguiKey::ArrowRight => Key::Right,
        EguiKey::ArrowUp => Key::Up,
        EguiKey::ArrowDown => Key::Down,
        EguiKey::Home => Key::Home,
        EguiKey::End => Key::On,
        EguiKey::F1 => Key::A,
        EguiKey::F2 => Key::B,
        EguiKey::F3 => Key::C,
        EguiKey::F4 => Key::D,
        EguiKey::F5 => Key::E,
        EguiKey::F6 => Key::F,
        EguiKey::PageUp if model.is_single_shift() => Key::Shift,
        EguiKey::PageUp => Key::LeftShift,
        EguiKey::PageDown => Key::RightShift,
        EguiKey::Insert => Key::Alpha,
        _ => return None,
    };
    model.core().has_key(key).then_some(key)
}
