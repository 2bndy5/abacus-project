//! The files that keep the TI calculator.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::ti::store::{Event, Kept, Store};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A folder of its own, which goes away at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NUMBER: AtomicUsize = AtomicUsize::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("abacus-ti-store-{}-{number}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        Self(folder)
    }

    fn open(&self) -> Store {
        Store::in_folder(self.0.clone(), || {})
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.0.join(name)).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn next(store: &Store) -> Event {
    let start = Instant::now();
    loop {
        if let Some(event) = store.receive() {
            return event;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "nothing came");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn loaded(store: &Store) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    match next(store) {
        Event::Loaded(kept) => kept.map(|Kept { rom, state, .. }| (rom.unwrap(), state)),
        other => panic!("{other:?}"),
    }
}

/// Opens it, loads, does something, and waits until that is written.
fn with(folder: &Folder, does: impl FnOnce(&Store)) {
    let mut store = folder.open();
    loaded(&store);
    does(&store);
    store.finish();
    while let Some(event) = store.receive() {
        assert!(matches!(event, Event::Wrote | Event::Saved));
    }
}

#[test]
fn writes_report_completion() {
    let folder = Folder::new();
    let mut store = folder.open();
    loaded(&store);
    store.replace(b"rom".as_slice().into());
    assert_eq!(next(&store), Event::Wrote);
    store.save(b"state".to_vec());
    assert_eq!(next(&store), Event::Saved);
    store.remove();
    assert_eq!(next(&store), Event::Wrote);
    store.finish();
}

#[test]
fn a_calculator_comes_back() {
    let folder = Folder::new();
    assert_eq!(loaded(&folder.open()), None);
    with(&folder, |store| store.replace(b"rom".as_slice().into()));
    assert_eq!(loaded(&folder.open()), Some((b"rom".to_vec(), None)));
    with(&folder, |store| store.save(b"state".to_vec()));
    let kept = Some((b"rom".to_vec(), Some(b"state".to_vec())));
    assert_eq!(loaded(&folder.open()), kept);
    assert_eq!(folder.names(), ["ti-rom", "ti-state"]);
    assert_eq!(folder.read("ti-rom"), b"rom");
    with(&folder, Store::remove);
    assert_eq!(loaded(&folder.open()), None);
    assert!(folder.names().is_empty());
}

#[test]
fn rom_and_state_are_replaced_as_one_job() {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace_with_state(b"rom".as_slice().into(), b"state".to_vec())
    });
    assert_eq!(
        loaded(&folder.open()),
        Some((b"rom".to_vec(), Some(b"state".to_vec())))
    );
}

#[test]
fn migration_has_its_own_completion_event() {
    let folder = Folder::new();
    let mut store = folder.open();
    loaded(&store);
    store.migrate(b"rom".as_slice().into(), b"state".to_vec());
    assert_eq!(next(&store), Event::Migrated);
    store.finish();
}

#[test]
fn models_keep_independent_files() {
    let folder = Folder::new();
    for model in abacus::ti::MODELS {
        let mut store = Store::model_in_folder(model, folder.0.clone(), || {});
        loaded(&store);
        store.replace(b"rom".as_slice().into());
        store.finish();
    }
    assert_eq!(
        folder.names(),
        [
            "ti-89-rom",
            "ti-89-state",
            "ti-89ti-rom",
            "ti-89ti-state",
            "ti-92plus-rom",
            "ti-92plus-state",
            "ti-v200-rom",
            "ti-v200-state"
        ]
    );
}

#[test]
fn a_state_only_belongs_to_its_rom() {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace(b"old".as_slice().into());
        store.save(b"state".to_vec());
    });
    // As if the program had stopped between the two files.
    fs::write(folder.0.join("ti-rom"), b"new").unwrap();
    assert_eq!(loaded(&folder.open()), Some((b"new".to_vec(), None)));
    with(&folder, |store| store.save(b"newer".to_vec()));
    let kept = Some((b"new".to_vec(), Some(b"newer".to_vec())));
    assert_eq!(loaded(&folder.open()), kept);
    with(&folder, |store| store.replace(b"other".as_slice().into()));
    assert_eq!(loaded(&folder.open()), Some((b"other".to_vec(), None)));
}

#[test]
fn the_window_that_wrote_last_goes_on() {
    let folder = Folder::new();
    with(&folder, |store| store.replace(b"rom".as_slice().into()));
    let mut first = folder.open();
    loaded(&first);
    let mut second = folder.open();
    loaded(&second);
    first.save(b"first".to_vec());
    first.finish();
    // The second has not written yet, but it loaded what is no longer there.
    second.save(b"second".to_vec());
    assert!(matches!(next(&second), Event::Taken));
    second.save(b"second".to_vec());
    second.replace(b"other".as_slice().into());
    second.remove();
    second.finish();
    let kept = Some((b"rom".to_vec(), Some(b"first".to_vec())));
    assert_eq!(loaded(&folder.open()), kept);
}

#[test]
fn two_new_windows_do_not_mix() {
    let folder = Folder::new();
    let (mut first, mut second) = (folder.open(), folder.open());
    loaded(&first);
    loaded(&second);
    first.replace(b"first".as_slice().into());
    first.finish();
    second.replace(b"second".as_slice().into());
    second.finish();
    assert!(matches!(next(&second), Event::Taken));
    assert_eq!(loaded(&folder.open()), Some((b"first".to_vec(), None)));
}

#[test]
fn unreadable_states_are_kept() {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace(b"rom".as_slice().into());
        store.save(b"state".to_vec());
    });
    let whole = folder.read("ti-state");
    let mut newer = whole.clone();
    newer[4] = 2;
    let damaged = [
        &whole[..10],
        b"something else, and longer than the header",
        &newer,
    ];
    for (number, bytes) in (1..).zip(damaged) {
        fs::write(folder.0.join("ti-state"), bytes).unwrap();
        for _ in 0..2 {
            assert_eq!(loaded(&folder.open()), Some((b"rom".to_vec(), None)));
        }
        assert_eq!(folder.read(&format!("ti-state-unread-{number}")), bytes);
        assert_eq!(folder.names().len(), 2 + number);
    }
    // It can be written again.
    with(&folder, |store| store.save(b"state".to_vec()));
    let mut store = folder.open();
    assert!(loaded(&store).unwrap().1.is_some());
    // The emulator could not use it.
    store.refuse();
    store.save(b"fresh".to_vec());
    store.finish();
    let kept = folder.read("ti-state-unread-4");
    assert!(kept.ends_with(b"state"));
    assert!(folder.read("ti-state").ends_with(b"fresh"));
}

#[test]
fn a_stopped_write_changes_nothing() {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace(b"rom".as_slice().into());
        store.save(b"state".to_vec());
    });
    fs::write(folder.0.join("ti-state.new"), b"hal").unwrap();
    let kept = Some((b"rom".to_vec(), Some(b"state".to_vec())));
    assert_eq!(loaded(&folder.open()), kept);
    with(&folder, |store| store.save(b"state 2".to_vec()));
    assert_eq!(folder.names(), ["ti-rom", "ti-state"]);
}

#[test]
fn failures_are_told() {
    let folder = Folder::new();
    fs::create_dir_all(&folder.0).unwrap();
    fs::write(folder.0.join("file"), b"").unwrap();
    let store = Store::in_folder(folder.0.join("file"), || {});
    store.replace(b"rom".as_slice().into());
    // Some systems already tell when it is opened.
    while !matches!(next(&store), Event::Failed(why) if !why.is_empty()) {}
}

/// A file that is there but cannot be read may be fine again tomorrow.
#[test]
fn what_cannot_be_read_is_not_replaced() {
    for name in ["ti-rom", "ti-state"] {
        let folder = Folder::new();
        with(&folder, |store| store.replace(b"rom".as_slice().into()));
        // A folder cannot be read as a file.
        fs::remove_file(folder.0.join(name)).unwrap();
        fs::create_dir(folder.0.join(name)).unwrap();
        let mut store = folder.open();
        assert!(matches!(next(&store), Event::Failed(_)), "{name}");
        store.replace(b"other".as_slice().into());
        store.save(b"state".to_vec());
        store.remove();
        store.finish();
        assert!(folder.0.join(name).is_dir());
        assert_eq!(folder.names(), ["ti-rom", "ti-state"]);
    }
}

#[test]
fn only_the_newest_state_is_written() {
    let folder = Folder::new();
    with(&folder, |store| store.replace(b"rom".as_slice().into()));
    with(&folder, |store| {
        for number in 0..200_u8 {
            store.save(vec![number; 4 << 20]);
        }
    });
    let (_, state) = loaded(&folder.open()).unwrap();
    assert_eq!(state.unwrap(), vec![199; 4 << 20]);
    // The header has a count of the writes: 1 for the ROM, and then the states.
    let header = folder.read("ti-state");
    let count = u64::from_be_bytes(header[13..21].try_into().unwrap());
    assert!((2..100).contains(&count), "{count}");
}

/// A state without its ROM would later run with the old one.
#[test]
fn a_state_waits_for_its_rom() {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace(b"old".as_slice().into());
        store.save(b"old state".to_vec());
    });
    let mut store = folder.open();
    loaded(&store);
    let blocked = folder.0.join("ti-rom.new");
    fs::create_dir(&blocked).unwrap();
    store.replace(b"new".as_slice().into());
    assert!(matches!(next(&store), Event::Failed(_)));
    store.save(b"new state".to_vec());
    assert!(matches!(next(&store), Event::SaveFailed(_)));
    let kept = |folder: &Folder| loaded(&folder.open()).unwrap();
    assert_eq!(kept(&folder).0, b"old");
    assert_eq!(kept(&folder).1.unwrap(), b"old state");
    fs::remove_dir(&blocked).unwrap();
    store.save(b"newer state".to_vec());
    store.finish();
    assert_eq!(kept(&folder).0, b"new");
    assert_eq!(kept(&folder).1.unwrap(), b"newer state");
}

#[test]
fn damage_is_told() {
    let folder = Folder::new();
    let is_damaged = || match next(&folder.open()) {
        Event::Loaded(kept) => kept.unwrap().is_damaged,
        other => panic!("{other:?}"),
    };
    with(&folder, |store| store.replace(b"rom".as_slice().into()));
    // It was closed before the first state.
    assert!(!is_damaged());
    with(&folder, |store| store.save(b"state".to_vec()));
    assert!(!is_damaged());
    fs::write(folder.0.join("ti-state"), b"something").unwrap();
    assert!(is_damaged());
}

/// A calculator that was used.
fn used() -> Folder {
    let folder = Folder::new();
    with(&folder, |store| {
        store.replace(b"old".as_slice().into());
        store.save(b"old state".to_vec());
    });
    folder
}

/// A folder in the place of the file cannot be read. This puts one there for a while.
fn while_unreadable(folder: &Folder, name: &str, does: impl FnOnce()) {
    let (file, aside) = (folder.0.join(name), folder.0.join("aside"));
    fs::rename(&file, &aside).unwrap();
    fs::create_dir(&file).unwrap();
    does();
    fs::remove_dir(&file).unwrap();
    fs::rename(&aside, &file).unwrap();
}

/// Something else may have the state open just when another ROM is opened.
#[test]
fn a_new_rom_is_not_forgotten() {
    let folder = used();
    let mut store = folder.open();
    loaded(&store);
    while_unreadable(&folder, "ti-state", || {
        store.replace(b"new".as_slice().into());
        assert!(matches!(next(&store), Event::Failed(_)));
    });
    store.save(b"new state".to_vec());
    store.finish();
    while let Some(event) = store.receive() {
        assert!(matches!(event, Event::Wrote | Event::Saved));
    }
    let kept = Some((b"new".to_vec(), Some(b"new state".to_vec())));
    assert_eq!(loaded(&folder.open()), kept);
}

/// The memory may be worth much, whatever has happened to the ROM.
#[test]
fn a_state_without_its_rom_is_kept() {
    for is_missing in [false, true] {
        let folder = used();
        let whole = folder.read("ti-state");
        let rom = folder.0.join("ti-rom");
        if is_missing {
            fs::remove_file(&rom).unwrap();
        } else {
            fs::write(&rom, b"olt").unwrap();
        }
        let mut store = folder.open();
        let kept = Kept {
            rom: (!is_missing).then(|| b"olt".to_vec()),
            state: None,
            is_damaged: true,
        };
        assert_eq!(next(&store), Event::Loaded(Some(kept)));
        store.replace(b"old".as_slice().into());
        store.save(b"fresh".to_vec());
        store.finish();
        assert_eq!(folder.read("ti-state-unread-1"), whole);
        assert!(folder.read("ti-state").ends_with(b"fresh"));
        assert_eq!(folder.names(), ["ti-rom", "ti-state", "ti-state-unread-1"]);
    }
}

/// A full disk must not cost the only copy.
#[test]
fn a_refused_state_stays_until_it_is_copied() {
    let folder = used();
    let whole = folder.read("ti-state");
    let mut store = folder.open();
    loaded(&store);
    // A folder there cannot be written as a file.
    let blocked = folder.0.join("ti-state-unread-1");
    fs::create_dir(&blocked).unwrap();
    store.refuse();
    assert!(matches!(next(&store), Event::Failed(_)));
    store.save(b"fresh".to_vec());
    assert!(matches!(next(&store), Event::SaveFailed(_)));
    assert_eq!(folder.read("ti-state"), whole);
    fs::remove_dir(&blocked).unwrap();
    store.save(b"fresher".to_vec());
    store.finish();
    assert_eq!(folder.read("ti-state-unread-1"), whole);
    assert!(folder.read("ti-state").ends_with(b"fresher"));
}

#[test]
fn a_state_that_cannot_be_opened_is_refused_later() {
    let folder = used();
    let whole = folder.read("ti-state");
    let mut store = folder.open();
    loaded(&store);
    while_unreadable(&folder, "ti-state", || {
        store.refuse();
        assert!(matches!(next(&store), Event::Failed(_)));
    });
    store.save(b"fresh".to_vec());
    store.finish();
    assert_eq!(folder.read("ti-state-unread-1"), whole);
}
