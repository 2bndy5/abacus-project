//! Keeps the calculator between runs: its ROM as it was opened, and its state.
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

/// What the state begins with, before the version.
const TAG: &[u8; 4] = b"ABTI";
const VERSION: u8 = 1;
/// The tag, the version, the sum of the ROM and the count.
const HEADER: usize = 21;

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
    /// Something cannot be read or written, and why.
    Failed(String),
}

/// Something to write.
enum Job {
    Replace(Arc<[u8]>),
    Save(Vec<u8>),
    Refuse,
    Remove,
}

/// Leaves out states that would be replaced at once.
fn needed(jobs: Vec<Job>) -> Vec<Job> {
    let mut needed: Vec<Job> = Vec::new();
    for job in jobs {
        let replaces = matches!(job, Job::Save(_) | Job::Replace(_) | Job::Remove);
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
    fn read(state: &[u8]) -> Self {
        let read = || {
            let rest = state.strip_prefix(TAG)?.strip_prefix(&[VERSION])?;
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
    fn file(self, state: &[u8]) -> Vec<u8> {
        let mut file = Vec::with_capacity(HEADER + state.len());
        if let Self::Written { rom, count } = self {
            file.extend(TAG);
            file.push(VERSION);
            file.extend(rom.to_be_bytes());
            file.extend(count.to_be_bytes());
        }
        file.extend(state);
        file
    }
}

/// The state in a file, if it is one for this ROM.
fn state_in(file: &[u8], rom: u64) -> Option<Vec<u8>> {
    let is_ours = matches!(Mark::read(file), Mark::Written { rom: other, .. } if other == rom);
    let state = file.get(HEADER..).filter(|state| !state.is_empty())?;
    is_ours.then(|| state.to_vec())
}

/// Whether there is a state in a file that cannot be used with this ROM.
fn is_lost(file: &[u8], rom: u64) -> bool {
    let has_state = Mark::read(file) == Mark::Unreadable || file.len() > HEADER;
    has_state && state_in(file, rom).is_none()
}

/// Tells ROMs apart. This is the sum FNV-1a.
fn sum(rom: &[u8]) -> u64 {
    rom.iter().fold(0xCBF2_9CE4_8422_2325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
    })
}

#[cfg(not(target_arch = "wasm32"))]
mod files {
    use super::{Event, HEADER, Job, Kept, Mark, is_lost, needed, state_in, sum};
    use crate::files::keep_copy;
    use std::fs::{self, File};
    use std::io::{self, ErrorKind, Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::thread::{self, JoinHandle};

    const ROM: &str = "ti-rom";
    const STATE: &str = "ti-state";

    /// Writes and reads the files, on a thread of its own.
    pub struct Store {
        jobs: Option<Sender<Job>>,
        events: Receiver<Event>,
        thread: Option<JoinHandle<()>>,
    }

    impl Store {
        /// Opens the files beside the saved state of Abacus, and loads what is there.
        pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
            // An empty path fails with a reason, as any other folder that is not there.
            Self::in_folder(eframe::storage_dir("abacus").unwrap_or_default(), wake)
        }

        /// Opens the files in a folder, and loads what is there. `wake` is called after each
        /// event.
        pub fn in_folder(folder: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Self {
            let (jobs, waiting) = channel();
            let (sender, events) = channel();
            let tell = move |event| {
                // Nobody listens any more once the window is closed.
                let _ = sender.send(event);
                wake();
            };
            let thread = thread::Builder::new()
                .name("ti-store".into())
                .spawn(move || Files::new(folder).work(&waiting, &tell));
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
        fn new(folder: PathBuf) -> Self {
            Self {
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
                    match self.follow(job) {
                        Ok(()) => {}
                        Err(Problem::Taken) => {
                            self.is_ours = false;
                            tell(Event::Taken);
                        }
                        Err(Problem::Failed(error)) => tell(Event::Failed(error.to_string())),
                    }
                }
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.folder.join(name)
        }

        fn load(&mut self) -> io::Result<Option<Kept>> {
            let rom = read(&self.path(ROM))?;
            let state = read(&self.path(STATE))?;
            self.known = state.as_deref().map_or(Mark::Missing, Mark::read);
            self.rom = rom.as_deref().map_or(0, sum);
            let is_damaged = state
                .as_deref()
                .is_some_and(|state| is_lost(state, self.rom));
            if is_damaged {
                self.refuse()?;
            }
            let state = state.and_then(|state| state_in(&state, self.rom));
            Ok((rom.is_some() || is_damaged).then_some(Kept {
                rom,
                state,
                is_damaged,
            }))
        }

        /// What the file with the state says now.
        fn mark(&self) -> io::Result<Mark> {
            let file = match File::open(self.path(STATE)) {
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Mark::Missing),
                file => file?,
            };
            let mut header = Vec::new();
            file.take(HEADER as u64).read_to_end(&mut header)?;
            Ok(Mark::read(&header))
        }

        fn follow(&mut self, job: Job) -> Result<(), Problem> {
            // These are not forgotten if something fails. The next write makes up for them.
            match &job {
                Job::Replace(rom) => self.pending = Some(rom.clone()),
                Job::Refuse => self.is_refused = true,
                Job::Save(_) | Job::Remove => {}
            }
            if self.mark()? != self.known {
                return Err(Problem::Taken);
            }
            match job {
                Job::Replace(_) => self.save(&[])?,
                Job::Save(state) => self.save(&state)?,
                Job::Refuse => self.refuse()?,
                Job::Remove => {
                    (self.pending, self.is_refused) = (None, false);
                    for name in [STATE, ROM] {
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
                write(&self.path(ROM), rom)?;
                self.rom = sum(rom);
            }
            let mark = self.known.next(self.rom);
            write(&self.path(STATE), &mark.file(state))?;
            self.pending = None;
            self.known = mark;
            Ok(())
        }

        fn refuse(&mut self) -> io::Result<()> {
            if let Some(bytes) = read(&self.path(STATE))? {
                keep_copy(&self.folder, &bytes, |number| {
                    format!("{STATE}-unread-{number}")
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
