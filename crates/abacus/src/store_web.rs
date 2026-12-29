//! Keeps an emulated calculator in a database of the browser.

use super::{Event, HP, Job, Kept, MODELS, Mark, Spec, TI, is_lost, needed, state_in, sum};
use crate::files::MOST_COPIES;
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::js_sys::{Promise, Uint8Array};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    DomException, IdbDatabase, IdbObjectStore, IdbOpenDbRequest, IdbRequest, IdbTransaction,
    IdbTransactionMode,
};

const DATABASE: &str = "abacus";
/// Raised when a new emulator gets its own object store.
const DB_VERSION: u32 = 3;
const ROM: &str = "rom";
const STATE: &str = "state";

/// Writes and reads the database, between the frames.
pub struct Store(Rc<Shared>);

struct Shared {
    jobs: RefCell<Vec<Job>>,
    events: RefCell<VecDeque<Event>>,
    /// Away while someone works with it.
    files: RefCell<Option<Files>>,
    wake: Box<dyn Fn()>,
}

impl Shared {
    fn tell(&self, event: Event) {
        self.events.borrow_mut().push_back(event);
        (self.wake)();
    }

    /// Does all jobs, also those that come meanwhile.
    async fn work(&self, mut files: Files) {
        loop {
            let jobs = self.jobs.take();
            if jobs.is_empty() {
                self.files.replace(Some(files));
                return;
            }
            for job in needed(jobs) {
                if !files.is_ours {
                    break;
                }
                let event = match &job {
                    Job::Migrate(_, _) => Event::Migrated,
                    Job::Save(_) => Event::Saved,
                    _ => Event::Wrote,
                };
                match files.follow(job).await {
                    Ok(()) => self.tell(event),
                    Err(Problem::Taken) => {
                        files.is_ours = false;
                        self.tell(Event::Taken);
                    }
                    Err(Problem::Failed(why)) => {
                        let event = match event {
                            Event::Migrated => Event::MigrationFailed(why),
                            Event::Saved => Event::SaveFailed(why),
                            _ => Event::Failed(why),
                        };
                        self.tell(event);
                    }
                }
            }
        }
    }
}

impl Store {
    /// Opens the database, and loads what is there. `wake` is called after each event.
    pub fn new(spec: Spec, wake: impl Fn() + 'static) -> Self {
        let shared = Rc::new(Shared {
            jobs: RefCell::default(),
            events: RefCell::default(),
            files: RefCell::new(None),
            wake: Box::new(wake),
        });
        let store = Self(shared.clone());
        spawn_local(async move {
            let mut files = Files::new(spec);
            shared.tell(match files.load().await {
                Ok(kept) => Event::Loaded(kept),
                Err(why) => {
                    files.is_ours = false;
                    Event::Failed(why)
                }
            });
            shared.work(files).await;
        });
        store
    }

    fn send(&self, job: Job) {
        self.0.jobs.borrow_mut().push(job);
        let files = self.0.files.take();
        if let Some(files) = files {
            let shared = self.0.clone();
            spawn_local(async move { shared.work(files).await });
        }
    }

    /// Writes the ROM of a new calculator. The state of the old one is gone then.
    pub fn replace(&self, rom: Arc<[u8]>) {
        self.send(Job::Replace(rom));
    }

    /// Replaces the ROM and state in one transaction.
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
        self.0.events.borrow_mut().pop_front()
    }

    /// Does nothing: a page cannot wait, and the browser finishes what has begun.
    pub fn finish(&mut self) {}
}

struct Files {
    spec: Spec,
    database: Option<IdbDatabase>,
    _versionchange: Option<Closure<dyn FnMut(web_sys::Event)>>,
    rom: u64,
    /// What is there, as far as this page knows.
    known: Mark,
    /// Whether this page may write.
    is_ours: bool,
    /// A new ROM that is not written yet.
    pending: Option<Arc<[u8]>>,
    /// Whether the state that is there needs a copy before it is replaced.
    is_refused: bool,
}

impl Files {
    fn new(spec: Spec) -> Self {
        Self {
            spec,
            database: None,
            _versionchange: None,
            rom: 0,
            known: Mark::Missing,
            is_ours: true,
            pending: None,
            is_refused: false,
        }
    }
}

/// Why a job was not done.
enum Problem {
    Taken,
    Failed(String),
}

impl From<String> for Problem {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

/// Says why something failed.
fn reason(error: Option<DomException>) -> String {
    error.map_or_else(
        || "The browser does not say why.".into(),
        |error| format!("{}: {}", error.name(), error.message()),
    )
}

fn thrown(error: JsValue) -> String {
    reason(error.dyn_into().ok())
}

/// Waits for the answer to a request.
async fn answer(request: &IdbRequest) -> Result<JsValue, String> {
    let promise = Promise::new(&mut |done, failed| {
        request.set_onsuccess(Some(&done));
        request.set_onerror(Some(&failed));
    });
    match JsFuture::from(promise).await {
        Ok(_) => request.result().map_err(thrown),
        Err(_) => Err(reason(request.error().ok().flatten())),
    }
}

async fn open_database(request: &IdbOpenDbRequest) -> Result<JsValue, String> {
    let promise = Promise::new(&mut |done, failed| {
        request.set_onerror(Some(&failed));
        let is_blocked = Rc::new(Cell::new(false));
        let blocked = is_blocked.clone();
        let opened = request.clone();
        let success = Closure::once(move |_event: web_sys::Event| {
            if blocked.get() {
                if let Ok(database) = opened.result().and_then(|value| {
                    value
                        .dyn_into::<IdbDatabase>()
                        .map_err(|_| JsValue::UNDEFINED)
                }) {
                    database.close();
                }
            } else {
                let result = opened.result().unwrap_or(JsValue::UNDEFINED);
                let _ = done.call1(&JsValue::NULL, &result);
            }
        });
        request.set_onsuccess(Some(success.as_ref().unchecked_ref()));
        success.forget();
        let blocked = Closure::once(move |_event: web_sys::Event| {
            is_blocked.set(true);
            let why = JsValue::from_str("Close other Abacus tabs, then try again.");
            let _ = failed.call1(&JsValue::NULL, &why);
        });
        request.set_onblocked(Some(blocked.as_ref().unchecked_ref()));
        blocked.forget();
    });
    match JsFuture::from(promise).await {
        Ok(_) => request.result().map_err(thrown),
        Err(why) => Err(why.as_string().unwrap_or_else(|| thrown(why))),
    }
}

/// Waits until everything of a transaction is written. This has to be called before its first
/// request, or the end could be missed.
fn end(transaction: &IdbTransaction) -> JsFuture {
    JsFuture::from(Promise::new(&mut |done, failed| {
        transaction.set_oncomplete(Some(&done));
        transaction.set_onabort(Some(&failed));
    }))
}

async fn get(table: &IdbObjectStore, key: &str) -> Result<Option<Vec<u8>>, String> {
    let value = answer(&table.get(&key.into()).map_err(thrown)?).await?;
    Ok((!value.is_undefined()).then(|| Uint8Array::new(&value).to_vec()))
}

async fn put(table: &IdbObjectStore, key: &str, bytes: &[u8]) -> Result<(), String> {
    let value = Uint8Array::from(bytes);
    let request = table.put_with_key(&value, &key.into()).map_err(thrown)?;
    answer(&request).await.map(|_| ())
}

/// Copies the state to the first free name, unless it is there already.
async fn keep_copy(table: &IdbObjectStore, state: &[u8]) -> Result<(), String> {
    for number in 1..=MOST_COPIES {
        let key = format!("{STATE}-unread-{number}");
        match get(table, &key).await? {
            Some(kept) if kept == state => return Ok(()),
            Some(_) => {}
            None => return put(table, &key, state).await,
        }
    }
    Ok(())
}

fn mark(state: Option<&[u8]>, tag: &[u8; 4]) -> Mark {
    state.map_or(Mark::Missing, |s| Mark::read(s, tag))
}

impl Files {
    async fn open(&mut self) -> Result<(), String> {
        let window = web_sys::window().ok_or("There is no window.")?;
        let factory = window.indexed_db().map_err(thrown)?;
        let factory = factory.ok_or("This browser keeps nothing here.")?;
        let request = factory
            .open_with_u32(DATABASE, DB_VERSION)
            .map_err(thrown)?;
        let opened = request.clone();
        let make = Closure::once(move || {
            let database = opened.result().ok();
            if let Some(database) = database.and_then(|result| result.dyn_into().ok()) {
                let database: IdbDatabase = database;
                let names = database.object_store_names();
                for name in [TI.table, HP.table]
                    .into_iter()
                    .chain(MODELS.into_iter().map(|spec| spec.table))
                {
                    if !names.contains(name) {
                        // If this fails, the first transaction does too, and says so.
                        let _ = database.create_object_store(name);
                    }
                }
            }
        });
        request.set_onupgradeneeded(Some(make.as_ref().unchecked_ref()));
        let database = open_database(&request).await?;
        if let Ok(database) = database.dyn_into::<IdbDatabase>() {
            let close = database.clone();
            let versionchange = Closure::<dyn FnMut(web_sys::Event)>::once(move |_| close.close());
            database.set_onversionchange(Some(versionchange.as_ref().unchecked_ref()));
            self._versionchange = Some(versionchange);
            self.database = Some(database);
        }
        Ok(())
    }

    fn begin(&self) -> Result<(IdbTransaction, IdbObjectStore), String> {
        let database = self.database.as_ref().ok_or("There is no database.")?;
        let transaction = database
            .transaction_with_str_and_mode(self.spec.table, IdbTransactionMode::Readwrite)
            .map_err(thrown)?;
        let table = transaction.object_store(self.spec.table).map_err(thrown)?;
        Ok((transaction, table))
    }

    async fn load(&mut self) -> Result<Option<Kept>, String> {
        self.open().await?;
        let (transaction, table) = self.begin()?;
        let end = end(&transaction);
        let rom = get(&table, ROM).await?;
        let state = get(&table, STATE).await?;
        let tag = self.spec.tag;
        self.known = mark(state.as_deref(), tag);
        self.rom = rom.as_deref().map_or(0, sum);
        let is_damaged = state
            .as_deref()
            .is_some_and(|state| is_lost(state, tag, self.rom));
        if let Some(state) = state.as_deref().filter(|_| is_damaged) {
            keep_copy(&table, state).await?;
        }
        end.await.map_err(|_| reason(transaction.error()))?;
        let state = state.and_then(|state| state_in(&state, tag, self.rom));
        Ok((rom.is_some() || is_damaged).then_some(Kept {
            rom,
            state,
            is_damaged,
        }))
    }

    /// Does a job in one transaction, so that no other page can come between.
    async fn follow(&mut self, job: Job) -> Result<(), Problem> {
        // These are not forgotten if something fails. The next write makes up for them.
        match &job {
            Job::Replace(rom) => self.pending = Some(rom.clone()),
            Job::ReplaceWithState(rom, _) => self.pending = Some(rom.clone()),
            Job::Migrate(rom, _) => self.pending = Some(rom.clone()),
            Job::Refuse => self.is_refused = true,
            Job::Save(_) | Job::Remove => {}
        }
        let (transaction, table) = self.begin()?;
        let end = end(&transaction);
        let old = get(&table, STATE).await?;
        let tag = self.spec.tag;
        if mark(old.as_deref(), tag) != self.known {
            return Err(Problem::Taken);
        }
        let is_removed = matches!(job, Job::Remove);
        if let Some(old) = old.filter(|_| self.is_refused && !is_removed) {
            keep_copy(&table, &old).await?;
        }
        let mut known = self.known;
        let state = match job {
            Job::Replace(_) => Some(Vec::new()),
            Job::ReplaceWithState(_, state) => Some(state),
            Job::Migrate(_, state) => Some(state),
            Job::Save(state) => Some(state),
            Job::Refuse => None,
            Job::Remove => {
                self.pending = None;
                for key in [STATE, ROM] {
                    let request = table.delete(&key.into()).map_err(thrown)?;
                    answer(&request).await?;
                }
                known = Mark::Missing;
                None
            }
        };
        if let Some(state) = state {
            let mut sum_of_rom = self.rom;
            if let Some(rom) = &self.pending {
                put(&table, ROM, rom).await?;
                sum_of_rom = sum(rom);
            }
            known = known.next(sum_of_rom);
            put(&table, STATE, &known.file(tag, &state)).await?;
            end.await.map_err(|_| reason(transaction.error()))?;
            self.rom = sum_of_rom;
            self.pending = None;
        } else {
            end.await.map_err(|_| reason(transaction.error()))?;
        }
        self.known = known;
        self.is_refused = false;
        Ok(())
    }
}
