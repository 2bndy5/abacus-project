//! Keeps the HP calculator between runs, delegating to [`crate::store`].

pub use crate::store::{Event, Kept};
use crate::store::{self, HP};
use std::sync::Arc;

/// Writes and reads the HP calculator's files.
pub struct Store(store::Store);

impl Store {
    /// Opens the HP files beside the saved state of Abacus, and loads what is there.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::new(HP, wake))
    }

    /// Opens the HP files in a folder, and loads what is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_folder(
        folder: std::path::PathBuf,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self(store::Store::in_folder(HP, folder, wake))
    }

    /// Writes the ROM of a new calculator. The state of the old one is gone then.
    pub fn replace(&self, rom: Arc<[u8]>) {
        self.0.replace(rom);
    }

    /// Writes the state of the calculator.
    pub fn save(&self, state: Vec<u8>) {
        self.0.save(state);
    }

    /// Keeps the state that is there under another name, since it cannot be used.
    pub fn refuse(&self) {
        self.0.refuse();
    }

    /// Removes the ROM and the state.
    pub fn remove(&self) {
        self.0.remove();
    }

    /// What has happened since the last time.
    pub fn receive(&self) -> Option<Event> {
        self.0.receive()
    }

    /// Waits until everything is written. Nothing more can be written after this.
    pub fn finish(&mut self) {
        self.0.finish();
    }
}
