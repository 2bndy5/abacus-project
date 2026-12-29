//! Keeps the HP calculator between runs, delegating to [`crate::store`].

use super::HpModel;
use crate::store::{self, HP, HP38G, HP39G, HP40G, HP48GX, HP48SX, HP49G, Spec};
pub use crate::store::{Event, Kept};
use std::sync::Arc;

/// Writes and reads the HP calculator's files.
pub struct Store(store::Store);

impl Store {
    /// Opens the HP files beside the saved state of Abacus, and loads what is there.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::new(HP, wake))
    }

    /// Opens the files for `model`.
    pub fn new_model(model: HpModel, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::new(spec(model), wake))
    }

    /// Opens the HP files in a folder, and loads what is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_folder(folder: std::path::PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::in_folder(HP, folder, wake))
    }

    /// Opens model-specific files in a folder, and loads what is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn model_in_folder(
        model: HpModel,
        folder: std::path::PathBuf,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self(store::Store::in_folder(spec(model), folder, wake))
    }

    /// Writes the ROM of a new calculator. The state of the old one is gone then.
    pub fn replace(&self, rom: Arc<[u8]>) {
        self.0.replace(rom);
    }

    /// Replaces the ROM and state together.
    pub fn replace_with_state(&self, rom: Arc<[u8]>, state: Vec<u8>) {
        self.0.replace_with_state(rom, state);
    }

    /// Migrates a ROM and state and reports when both are written.
    pub fn migrate(&self, rom: Arc<[u8]>, state: Vec<u8>) {
        self.0.migrate(rom, state);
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

fn spec(model: HpModel) -> Spec {
    match model {
        HpModel::Hp48sx => HP48SX,
        HpModel::Hp48gx => HP48GX,
        HpModel::Hp38g => HP38G,
        HpModel::Hp49g => HP49G,
        HpModel::Hp39g => HP39G,
        HpModel::Hp40g => HP40G,
    }
}
