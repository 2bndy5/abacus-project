//! Keeps the TI calculator between runs, delegating to [`crate::store`].

use crate::store::{self, Spec, TI, TI89, TI89TI, TI92PLUS, TIV200};
pub use crate::store::{Event, Kept};
use std::sync::Arc;
use ti_emu_m68k::CalculatorModel;

/// Writes and reads the TI calculator's files.
pub struct Store(store::Store);

impl Store {
    /// Opens the TI files beside the saved state of Abacus, and loads what is there.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::new(TI, wake))
    }

    /// Opens the files for `model`.
    pub fn new_model(model: CalculatorModel, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::new(spec(model), wake))
    }

    /// Opens the TI files in a folder, and loads what is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_folder(folder: std::path::PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self(store::Store::in_folder(TI, folder, wake))
    }

    /// Opens model-specific files in a folder, and loads what is there.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn model_in_folder(
        model: CalculatorModel,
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

fn spec(model: CalculatorModel) -> Spec {
    match model {
        CalculatorModel::Ti89Ti => TI89TI,
        CalculatorModel::Ti92Plus => TI92PLUS,
        CalculatorModel::TiV200 => TIV200,
        _ => TI89,
    }
}
