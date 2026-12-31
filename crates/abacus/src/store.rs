//! Keeps an emulated calculator between runs: its ROM as it was opened, and its state.
//!
//! The state is written often and is worth the most. So it is never replaced by something that is
//! not whole, or by the older state of a second window.

use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
pub use files::Store;
#[cfg(target_arch = "wasm32")]
pub use web::Store;

#[cfg(target_arch = "wasm32")]
#[path = "store_web.rs"]
mod web;

const VERSION: u8 = 1;
/// The tag, the version, the sum of the ROM and the count.
const HEADER: usize = 21;

/// Where a calculator keeps its ROM and state, and how it marks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// Four-byte tag at the start of the state file.
    pub tag: &'static [u8; 4],
    /// File name for the ROM on desktop.
    pub rom_file: &'static str,
    /// File name for the state on desktop.
    pub state_file: &'static str,
    /// Object store name in IndexedDB on the web.
    pub table: &'static str,
    /// Thread name on desktop.
    pub thread_name: &'static str,
}

/// Storage layout for the TI calculator.
pub const TI: Spec = Spec {
    tag: b"ABTI",
    rom_file: "ti-rom",
    state_file: "ti-state",
    table: "ti",
    thread_name: "ti-store",
};

/// Storage layout for the TI-89 model.
pub const TI89: Spec = Spec {
    tag: b"ABTI",
    rom_file: "ti-89-rom",
    state_file: "ti-89-state",
    table: "ti-89",
    thread_name: "ti-89-store",
};

/// Storage layout for the TI-89 Titanium model.
pub const TI89TI: Spec = Spec {
    tag: b"ABTI",
    rom_file: "ti-89ti-rom",
    state_file: "ti-89ti-state",
    table: "ti-89ti",
    thread_name: "ti-89ti-store",
};

/// Storage layout for the TI-92 Plus model.
pub const TI92PLUS: Spec = Spec {
    tag: b"ABTI",
    rom_file: "ti-92plus-rom",
    state_file: "ti-92plus-state",
    table: "ti-92plus",
    thread_name: "ti-92plus-store",
};

/// Storage layout for the Voyage 200 model.
pub const TIV200: Spec = Spec {
    tag: b"ABTI",
    rom_file: "ti-v200-rom",
    state_file: "ti-v200-state",
    table: "ti-v200",
    thread_name: "ti-v200-store",
};

/// Storage layout for the HP calculator.
pub const HP: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-rom",
    state_file: "hp-state",
    table: "hp",
    thread_name: "hp-store",
};

/// Storage layout for the HP 48SX model.
pub const HP48SX: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-48sx-rom",
    state_file: "hp-48sx-state",
    table: "hp-48sx",
    thread_name: "hp-48sx-store",
};

/// Storage layout for the HP 48GX model.
pub const HP48GX: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-48gx-rom",
    state_file: "hp-48gx-state",
    table: "hp-48gx",
    thread_name: "hp-48gx-store",
};

/// Storage layout for the HP 38G model.
pub const HP38G: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-38g-rom",
    state_file: "hp-38g-state",
    table: "hp-38g",
    thread_name: "hp-38g-store",
};

/// Storage layout for the HP 49G model.
pub const HP49G: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-49g-rom",
    state_file: "hp-49g-state",
    table: "hp-49g",
    thread_name: "hp-49g-store",
};

/// Storage layout for the HP 39G model.
pub const HP39G: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-39g-rom",
    state_file: "hp-39g-state",
    table: "hp-39g",
    thread_name: "hp-39g-store",
};

/// Storage layout for the HP 40G model.
pub const HP40G: Spec = Spec {
    tag: b"ABHP",
    rom_file: "hp-40g-rom",
    state_file: "hp-40g-state",
    table: "hp-40g",
    thread_name: "hp-40g-store",
};

/// Every per-model emulator table.
#[cfg(target_arch = "wasm32")]
pub const MODELS: [Spec; 10] = [
    TI89, TI89TI, TI92PLUS, TIV200, HP48SX, HP48GX, HP38G, HP49G, HP39G, HP40G,
];

/// What was kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// The ROM as it was opened. `None` if only its state is there.
    pub rom: Option<Vec<u8>>,
    /// The state of a calculator with this ROM.
    pub state: Option<Vec<u8>>,
    /// Whether there was a state that cannot be read, or not with this ROM. A copy of it is kept.
    pub is_damaged: bool,
}

/// What has happened to the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// What was there. `None` if nothing is kept yet. This comes first, and once.
    Loaded(Option<Kept>),
    /// Another window has written since. This one no longer writes.
    Taken,
    /// A legacy calculator's ROM and state were written together.
    Migrated,
    /// Something cannot be read or written, and why.
    Failed(String),
    /// A legacy migration could not be written, and why.
    MigrationFailed(String),
    /// A queued write or removal finished successfully.
    Wrote,
    /// A calculator state write finished successfully.
    Saved,
    /// A calculator state could not be written, and why.
    SaveFailed(String),
}

/// Something to write.
enum Job {
    Replace(Arc<[u8]>),
    ReplaceWithState(Arc<[u8]>, Vec<u8>),
    Migrate(Arc<[u8]>, Vec<u8>),
    Save(Vec<u8>),
    Refuse,
    Remove,
}

/// Leaves out states that would be replaced at once.
fn needed(jobs: Vec<Job>) -> Vec<Job> {
    let mut needed: Vec<Job> = Vec::new();
    for job in jobs {
        let replaces = matches!(
            job,
            Job::Save(_)
                | Job::Replace(_)
                | Job::ReplaceWithState(_, _)
                | Job::Migrate(_, _)
                | Job::Remove
        );
        if replaces && matches!(needed.last(), Some(Job::Save(_))) {
            needed.pop();
        }
        needed.push(job);
    }
    needed
}

/// What a file with a state says about itself. Each write counts one more, so that a window
/// notices when another one has written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Missing,
    Unreadable,
    Written { rom: u64, count: u64 },
}

impl Mark {
    fn read(state: &[u8], tag: &[u8; 4]) -> Self {
        let read = || {
            let rest = state.strip_prefix(tag)?.strip_prefix(&[VERSION])?;
            let (rom, rest) = rest.split_first_chunk()?;
            let (count, _) = rest.split_first_chunk()?;
            Some((u64::from_be_bytes(*rom), u64::from_be_bytes(*count)))
        };
        read().map_or(Self::Unreadable, |(rom, count)| Self::Written {
            rom,
            count,
        })
    }

    /// The mark of the next write.
    fn next(self, rom: u64) -> Self {
        let count = match self {
            Self::Written { count, .. } => count.wrapping_add(1),
            _ => 1,
        };
        Self::Written { rom, count }
    }

    /// A state with this mark. Without one, it only says which ROM is there.
    fn file(self, tag: &[u8; 4], state: &[u8]) -> Vec<u8> {
        let mut file = Vec::with_capacity(HEADER + state.len());
        if let Self::Written { rom, count } = self {
            file.extend(tag);
            file.push(VERSION);
            file.extend(rom.to_be_bytes());
            file.extend(count.to_be_bytes());
        }
        file.extend(state);
        file
    }
}

/// The state in a file, if it is one for this ROM.
fn state_in(file: &[u8], tag: &[u8; 4], rom: u64) -> Option<Vec<u8>> {
    let is_ours = matches!(Mark::read(file, tag), Mark::Written { rom: other, .. } if other == rom);
    let state = file.get(HEADER..).filter(|state| !state.is_empty())?;
    is_ours.then(|| state.to_vec())
}

/// Whether there is a state in a file that cannot be used with this ROM.
fn is_lost(file: &[u8], tag: &[u8; 4], rom: u64) -> bool {
    let has_state = Mark::read(file, tag) == Mark::Unreadable || file.len() > HEADER;
    has_state && state_in(file, tag, rom).is_none()
}

/// Tells ROMs apart. This is the sum FNV-1a.
fn sum(rom: &[u8]) -> u64 {
    rom.iter().fold(0xCBF2_9CE4_8422_2325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::{Event, HEADER, Job, Kept, Mark, Spec, is_lost, needed, state_in, sum};
    use crate::files::keep_copy;
    use std::fs::{self, File};
    use std::io::{self, ErrorKind, Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread::{self, JoinHandle};

    /// Writes and reads the files, on a thread of its own.
    pub struct Store {
        jobs: Option<Sender<Job>>,
        events: Receiver<Event>,
        thread: Option<JoinHandle<()>>,
    }

    impl Store {
        /// Opens the files beside the saved state of Abacus, and loads what is there.
        pub fn new(spec: Spec, wake: impl Fn() + Send + Sync + 'static) -> Self {
            // An empty path fails with a reason, as any other folder that is not there.
            Self::in_folder(
                spec,
                eframe::storage_dir("abacus").unwrap_or_default(),
                wake,
            )
        }

        /// Opens the files in a folder, and loads what is there. `wake` is called after each
        /// event.
        pub fn in_folder(
            spec: Spec,
            folder: PathBuf,
            wake: impl Fn() + Send + Sync + 'static,
        ) -> Self {
            let (jobs, waiting) = channel();
            let (sender, events) = channel();
            let tell = move |event| {
                // Nobody listens any more once the window is closed.
                let _ = sender.send(event);
                wake();
            };
            let thread = thread::Builder::new()
                .name(spec.thread_name.into())
                .spawn(move || Files::new(spec, folder).work(&waiting, &tell));
            let (thread, events) = match thread {
                Ok(thread) => (Some(thread), events),
                Err(error) => {
                    let (sender, events) = channel();
                    // The other end is right here.
                    let _ = sender.send(Event::Failed(error.to_string()));
                    (None, events)
                }
            };
            Self {
                jobs: Some(jobs),
                events,
                thread,
            }
        }

        fn send(&self, job: Job) {
            if let Some(jobs) = &self.jobs {
                // The thread only ends before this if it could not be started.
                let _ = jobs.send(job);
            }
        }

        /// Writes the ROM of a new calculator. The state of the old one is gone then.
        pub fn replace(&self, rom: Arc<[u8]>) {
            self.send(Job::Replace(rom));
        }

        /// Replaces the ROM and state together.
        pub fn replace_with_state(&self, rom: Arc<[u8]>, state: Vec<u8>) {
            self.send(Job::ReplaceWithState(rom, state));
        }

        /// Migrates a ROM and state and reports a dedicated completion event.
        pub fn migrate(&self, rom: Arc<[u8]>, state: Vec<u8>) {
            self.send(Job::Migrate(rom, state));
        }

        /// Writes the state of the calculator.
        pub fn save(&self, state: Vec<u8>) {
            self.send(Job::Save(state));
        }

        /// Keeps the state that is there under another name, since it cannot be used.
        pub fn refuse(&self) {
            self.send(Job::Refuse);
        }

        /// Removes the ROM and the state.
        pub fn remove(&self) {
            self.send(Job::Remove);
        }

        /// What has happened since the last time.
        pub fn receive(&self) -> Option<Event> {
            self.events.try_recv().ok()
        }

        /// Waits until everything is written. Nothing more can be written after this.
        pub fn finish(&mut self) {
            self.jobs = None;
            if let Some(thread) = self.thread.take() {
                // A fault there has nothing to do with the window.
                let _ = thread.join();
            }
        }
    }

    struct Files {
        spec: Spec,
        folder: PathBuf,
        rom: u64,
        /// What is there, as far as this window knows.
        known: Mark,
        /// Whether this window may write.
        is_ours: bool,
        /// A new ROM that is not written yet. No state is written before it.
        pending: Option<Arc<[u8]>>,
        /// Whether the state that is there needs a copy before it is replaced.
        is_refused: bool,
    }

    /// Why a job was not done.
    enum Problem {
        Taken,
        Failed(io::Error),
    }

    impl From<io::Error> for Problem {
        fn from(error: io::Error) -> Self {
            Self::Failed(error)
        }
    }

    impl Files {
        fn new(spec: Spec, folder: PathBuf) -> Self {
            Self {
                spec,
                folder,
                rom: 0,
                known: Mark::Missing,
                is_ours: true,
                pending: None,
                is_refused: false,
            }
        }

        fn work(mut self, waiting: &Receiver<Job>, tell: &dyn Fn(Event)) {
            tell(match self.load() {
                Ok(kept) => Event::Loaded(kept),
                Err(error) => {
                    self.is_ours = false;
                    Event::Failed(error.to_string())
                }
            });
            while let Ok(job) = waiting.recv() {
                let jobs = std::iter::once(job).chain(waiting.try_iter());
                for job in needed(jobs.collect()) {
                    if !self.is_ours {
                        break;
                    }
                    let event = match &job {
                        Job::Migrate(_, _) => Event::Migrated,
                        Job::Save(_) => Event::Saved,
                        _ => Event::Wrote,
                    };
                    match self.follow(job) {
                        Ok(()) => tell(event),
                        Err(Problem::Taken) => {
                            self.is_ours = false;
                            tell(Event::Taken);
                        }
                        Err(Problem::Failed(error)) => {
                            let event = match event {
                                Event::Migrated => Event::MigrationFailed(error.to_string()),
                                Event::Saved => Event::SaveFailed(error.to_string()),
                                _ => Event::Failed(error.to_string()),
                            };
                            tell(event);
                        }
                    }
                }
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.folder.join(name)
        }

        fn load(&mut self) -> io::Result<Option<Kept>> {
            let rom = read(&self.path(self.spec.rom_file))?;
            let state = read(&self.path(self.spec.state_file))?;
            let tag = self.spec.tag;
            self.known = state
                .as_deref()
                .map_or(Mark::Missing, |s| Mark::read(s, tag));
            self.rom = rom.as_deref().map_or(0, sum);
            let is_damaged = state
                .as_deref()
                .is_some_and(|state| is_lost(state, tag, self.rom));
            if is_damaged {
                self.refuse()?;
            }
            let state = state.and_then(|state| state_in(&state, tag, self.rom));
            Ok((rom.is_some() || is_damaged).then_some(Kept {
                rom,
                state,
                is_damaged,
            }))
        }

        /// What the file with the state says now.
        fn mark(&self) -> io::Result<Mark> {
            let file = match File::open(self.path(self.spec.state_file)) {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Mark::Missing),
                file => file?,
            };
            let mut header = Vec::new();
            file.take(HEADER as u64).read_to_end(&mut header)?;
            Ok(Mark::read(&header, self.spec.tag))
        }

        fn follow(&mut self, job: Job) -> Result<(), Problem> {
            // These are not forgotten if something fails. The next write makes up for them.
            match &job {
                Job::Replace(rom) => self.pending = Some(rom.clone()),
                Job::ReplaceWithState(rom, _) => self.pending = Some(rom.clone()),
                Job::Migrate(rom, _) => self.pending = Some(rom.clone()),
                Job::Refuse => self.is_refused = true,
                Job::Save(_) | Job::Remove => {}
            }
            if self.mark()? != self.known {
                return Err(Problem::Taken);
            }
            match job {
                Job::Replace(_) => self.save(&[])?,
                Job::ReplaceWithState(_, state) => self.save(&state)?,
                Job::Migrate(_, state) => self.save(&state)?,
                Job::Save(state) => self.save(&state)?,
                Job::Refuse => self.refuse()?,
                Job::Remove => {
                    (self.pending, self.is_refused) = (None, false);
                    for name in [self.spec.state_file, self.spec.rom_file] {
                        match fs::remove_file(self.path(name)) {
                            Err(error) if error.kind() != ErrorKind::NotFound => Err(error)?,
                            _ => {}
                        }
                        self.known = Mark::Missing;
                    }
                }
            }
            Ok(())
        }

        fn save(&mut self, state: &[u8]) -> io::Result<()> {
            if self.is_refused {
                self.refuse()?;
            }
            if let Some(rom) = &self.pending {
                fs::create_dir_all(&self.folder)?;
                // If it stops after this, the state is one for another ROM.
                write(&self.path(self.spec.rom_file), rom)?;
                self.rom = sum(rom);
            }
            let mark = self.known.next(self.rom);
            write(
                &self.path(self.spec.state_file),
                &mark.file(self.spec.tag, state),
            )?;
            self.pending = None;
            self.known = mark;
            Ok(())
        }

        fn refuse(&mut self) -> io::Result<()> {
            let state_file = self.spec.state_file;
            if let Some(bytes) = read(&self.path(state_file))? {
                keep_copy(&self.folder, &bytes, |number| {
                    format!("{state_file}-unread-{number}")
                })?;
            }
            self.is_refused = false;
            Ok(())
        }
    }

    /// Reads a file, if there is one.
    fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
        match fs::read(path) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            bytes => bytes.map(Some),
        }
    }

    /// Writes a file beside the old one first, so that there is always a whole one.
    fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let new = path.with_extension("new");
        let written = File::create(&new).and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        });
        let written = written.and_then(|()| fs::rename(&new, path));
        if written.is_err() {
            // It would only take up space.
            let _ = fs::remove_file(&new);
        }
        written
    }
}
