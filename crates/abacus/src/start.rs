//! What to begin with: a mode or a ROM from the command line, or a mode from the address of the page.

use crate::session::Mode;
use std::ffi::OsString;
use std::path::PathBuf;

/// The names of the modes. They are in bookmarks and scripts of others, so they cannot change.
const NAMES: [(&str, Mode); 9] = [
    ("standard", Mode::Standard),
    ("scientific", Mode::Scientific),
    ("graphing", Mode::Graphing),
    ("programmer", Mode::Programmer),
    ("converter", Mode::Converter),
    ("ti-calc", Mode::TiCalculator),
    ("hp-calc", Mode::HpCalculator),
    ("date", Mode::Date),
    ("repl", Mode::Repl),
];

/// The mode with this name. Capital letters do not matter.
pub fn mode(name: &str) -> Option<Mode> {
    let found = NAMES
        .iter()
        .find(|(text, _)| text.eq_ignore_ascii_case(name));
    found.map(|&(_, mode)| mode)
}

/// The name of a mode in addresses and on the command line.
pub fn name(mode: Mode) -> &'static str {
    let found = NAMES.iter().find(|&&(_, other)| other == mode);
    found.map_or("", |(name, _)| name)
}

/// What the command line asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Start {
    /// The mode, if not the one from last time.
    pub mode: Option<Mode>,
    /// A file with a ROM for the TI calculator.
    pub rom: Option<PathBuf>,
}

impl Start {
    /// Reads the arguments, without the name of the program. What is not a mode is a file, and that
    /// belongs to the TI calculator. There are no options, so those are left out.
    pub fn read(arguments: impl IntoIterator<Item = OsString>) -> Self {
        let mut start = Self::default();
        for argument in arguments {
            let text = argument.to_string_lossy();
            if text.is_empty() || text.starts_with('-') {
                continue;
            }
            match mode(&text) {
                Some(mode) => start.mode = Some(mode),
                None => start.rom = Some(argument.into()),
            }
        }
        if start.rom.is_some() {
            start.mode = Some(Mode::TiCalculator);
        }
        start
    }
}

/// What has to be done so that the address and the mode agree again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The address was changed, so change to this mode.
    Go(Mode),
    /// The mode was changed, so this is the end of the address now, from `#` on.
    Write(String),
}

/// Compares the address of the page with the mode.
#[derive(Clone, Debug, Default)]
pub struct Address {
    /// The end of the address when it was compared last, from `#` on.
    hash: String,
    mode: Option<Mode>,
}

impl Address {
    /// Says what to do if one of the two has changed since the last time.
    pub fn follow(&mut self, hash: &str, now: Mode) -> Option<Step> {
        let before = self.mode.replace(now);
        if hash != self.hash {
            self.hash = hash.into();
            let asked = hash.strip_prefix('#').and_then(mode);
            return asked.filter(|&asked| asked != now).map(Step::Go);
        }
        if before.is_none_or(|before| before == now) {
            return None;
        }
        let new = format!("#{}", name(now));
        if new == self.hash {
            return None;
        }
        self.hash.clone_from(&new);
        Some(Step::Write(new))
    }
}
