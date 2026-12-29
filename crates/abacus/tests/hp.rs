//! The HP Saturn calculator mode: models, keys, ROM identification, zips and storage.
#![allow(missing_docs, clippy::unwrap_used, clippy::panic)]

use abacus::hp::keys::{all, key_for};
use abacus::hp::roms::{Identity, KNOWN, identify, known_for, sha256_hex, unpack_if_zip};
use abacus::hp::store::{Event, Kept, Store};
use abacus::hp::{HpModel, Shift};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

#[test]
fn every_model_round_trips_and_has_a_known_rom() {
    let mut ids = HashSet::new();
    for model in HpModel::ALL {
        assert!(ids.insert(model.id()));
        assert_eq!(HpModel::from_id(model.id()), Some(model));
        assert_eq!(HpModel::from_id(&model.id().to_uppercase()), Some(model));
        assert_eq!(HpModel::from_core(model.core()), Some(model));
        let known = known_for(model);
        assert!(known.models.contains(&model));
        assert!(known.url.starts_with("https://www.hpcalc.org/") && known.url.ends_with(".zip"));
        assert!(known.page.starts_with("https://www.hpcalc.org/details/"));
        assert!(model.core().accepts_rom_len(known.size));
    }
    assert_eq!(HpModel::from_id("41c"), None);
}

#[test]
fn every_layout_covers_exactly_the_models_hardware_keys() {
    for model in HpModel::ALL {
        let keys = all(model);
        let mapped: HashSet<_> = keys.iter().map(|key| key.key).collect();
        let hardware: HashSet<_> = model.core().keys().collect();
        assert_eq!(mapped.len(), keys.len(), "{model}: duplicate key in layout");
        assert_eq!(mapped, hardware, "{model}: layout does not match matrix");
        let names: HashSet<_> = keys.iter().map(|key| key.name()).collect();
        assert_eq!(names.len(), keys.len(), "{model}: duplicate key name");
        for active in [
            None,
            Some(Shift::Left),
            Some(Shift::Right),
            Some(Shift::Alpha),
        ] {
            for key in &keys {
                let shown = key.shown(active);
                assert!(!shown.name.is_empty(), "{model}: empty name for {key:?}");
            }
        }
    }
}

#[test]
fn typing_maps_digits_operators_letters_and_space() {
    for model in HpModel::ALL {
        for ch in "0123456789+-*/.".chars() {
            assert!(key_for(model, ch).is_some(), "{model} missing '{ch}'");
        }
        for ch in 'a'..='z' {
            assert!(key_for(model, ch).is_some(), "{model} missing '{ch}'");
        }
        assert!(key_for(model, ' ').is_some(), "{model} missing space");
        if matches!(model, HpModel::Hp39g | HpModel::Hp40g) {
            for ch in ['θ', ':', ';'] {
                assert!(key_for(model, ch).is_some(), "{model} missing '{ch}'");
            }
        }
    }
}

#[test]
fn sha256_matches_standard_vectors() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    for known in KNOWN {
        assert_eq!(known.sha256.len(), 64);
        assert!(known.sha256.chars().all(|c| c.is_ascii_hexdigit()));
    }
}

#[test]
fn identify_distinguishes_sizes_and_nibble_encodings() {
    const KB: usize = 1024;
    assert_eq!(
        identify(&vec![0u8; 256 * KB]),
        Identity::Fits(vec![HpModel::Hp48sx])
    );
    assert_eq!(
        identify(&vec![0u8; 512 * KB]),
        Identity::Fits(vec![HpModel::Hp48gx, HpModel::Hp38g])
    );
    assert_eq!(
        identify(&vec![0u8; 1024 * KB]),
        Identity::Fits(vec![HpModel::Hp39g, HpModel::Hp40g])
    );
    // 2 MB all-nibble = unpacked 39G/40G.
    assert_eq!(
        identify(&vec![0x0A; 2048 * KB]),
        Identity::Fits(vec![HpModel::Hp39g, HpModel::Hp40g])
    );
    // 2 MB with byte >= 16 = packed 49G flash.
    let mut packed_49 = vec![0x0A; 2048 * KB];
    packed_49[12] = 0xFE;
    assert_eq!(identify(&packed_49), Identity::Fits(vec![HpModel::Hp49g]));
    // 4 MB all-nibble = unpacked 49G.
    assert_eq!(
        identify(&vec![0x05; 4096 * KB]),
        Identity::Fits(vec![HpModel::Hp49g])
    );
    // 4 MB non-nibble = unknown.
    let mut bad_4m = vec![0x05; 4096 * KB];
    bad_4m[0] = 0xFF;
    assert_eq!(identify(&bad_4m), Identity::Unknown);
    assert_eq!(identify(&[0u8; 100]), Identity::Unknown);
    assert_eq!(identify(&[]), Identity::Unknown);
}

/// Builds a minimal single-file ZIP archive (method 0 = stored, method 8 = deflated).
fn make_zip(name: &str, data: &[u8], method: u16) -> Vec<u8> {
    let payload = if method == 8 {
        miniz_oxide::deflate::compress_to_vec(data, 1)
    } else {
        data.to_vec()
    };
    let name_bytes = name.as_bytes();
    let mut zip = Vec::new();
    // Local file header.
    zip.extend(b"PK\x03\x04");
    zip.extend(20u16.to_le_bytes()); // version
    zip.extend(0u16.to_le_bytes()); // flags
    zip.extend(method.to_le_bytes());
    zip.extend(0u32.to_le_bytes()); // mod time/date
    zip.extend(0u32.to_le_bytes()); // crc
    zip.extend((payload.len() as u32).to_le_bytes());
    zip.extend((data.len() as u32).to_le_bytes());
    zip.extend((name_bytes.len() as u16).to_le_bytes());
    zip.extend(0u16.to_le_bytes()); // extra len
    zip.extend(name_bytes);
    zip.extend(&payload);
    let cd_offset = zip.len() as u32;
    // Central directory header.
    zip.extend(b"PK\x01\x02");
    zip.extend(20u16.to_le_bytes()); // made by
    zip.extend(20u16.to_le_bytes()); // needed
    zip.extend(0u16.to_le_bytes()); // flags
    zip.extend(method.to_le_bytes());
    zip.extend(0u32.to_le_bytes()); // mod time/date
    zip.extend(0u32.to_le_bytes()); // crc
    zip.extend((payload.len() as u32).to_le_bytes());
    zip.extend((data.len() as u32).to_le_bytes());
    zip.extend((name_bytes.len() as u16).to_le_bytes());
    zip.extend(0u16.to_le_bytes()); // extra
    zip.extend(0u16.to_le_bytes()); // comment
    zip.extend(0u16.to_le_bytes()); // disk
    zip.extend(0u16.to_le_bytes()); // internal attrs
    zip.extend(0u32.to_le_bytes()); // external attrs
    zip.extend(0u32.to_le_bytes()); // local offset
    zip.extend(name_bytes);
    let cd_size = (zip.len() as u32) - cd_offset;
    // End of central directory.
    zip.extend(b"PK\x05\x06");
    zip.extend(0u16.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    zip.extend(1u16.to_le_bytes());
    zip.extend(1u16.to_le_bytes());
    zip.extend(cd_size.to_le_bytes());
    zip.extend(cd_offset.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    zip
}

#[test]
fn unpack_handles_stored_deflated_raw_and_bad_zips() {
    let rom = vec![0x42u8; 256 * 1024];
    // Raw passes through untouched.
    assert_eq!(unpack_if_zip(rom.clone(), None).unwrap(), rom);
    // Stored and deflated extract properly.
    for method in [0, 8] {
        let zip = make_zip("sxrom-j", &rom, method);
        assert_eq!(unpack_if_zip(zip.clone(), Some("SXROM-J")).unwrap(), rom);
        assert_eq!(unpack_if_zip(zip, None).unwrap(), rom);
    }
    // Unrelated zip returns an error.
    let junk_zip = make_zip("readme.txt", b"hello world", 0);
    assert!(unpack_if_zip(junk_zip, None).is_err());
    // Truncated zip returns an error without panicking.
    assert!(unpack_if_zip(b"PK\x03\x04broken".to_vec(), None).is_err());
}

#[test]
fn hp_store_uses_its_own_files() {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let folder: PathBuf =
        std::env::temp_dir().join(format!("abacus-hp-store-{}-{number}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);

    let next = |store: &Store| {
        let start = Instant::now();
        loop {
            if let Some(event) = store.receive() {
                return event;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    {
        let mut store = Store::in_folder(folder.clone(), || {});
        assert_eq!(next(&store), Event::Loaded(None));
        store.replace(b"hp-rom-bytes".as_slice().into());
        assert_eq!(next(&store), Event::Wrote);
        store.save(b"hp-state-bytes".to_vec());
        assert_eq!(next(&store), Event::Wrote);
        store.finish();
    }
    let mut names: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["hp-rom", "hp-state"]);

    let store = Store::in_folder(folder.clone(), || {});
    assert_eq!(
        next(&store),
        Event::Loaded(Some(Kept {
            rom: Some(b"hp-rom-bytes".to_vec()),
            state: Some(b"hp-state-bytes".to_vec()),
            is_damaged: false,
        }))
    );
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn hp_models_keep_independent_files() {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let folder = std::env::temp_dir().join(format!(
        "abacus-hp-model-store-{}-{number}",
        std::process::id()
    ));
    let next = |store: &Store| {
        let start = Instant::now();
        loop {
            if let Some(event) = store.receive() {
                return event;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    for model in [HpModel::Hp48gx, HpModel::Hp49g] {
        let mut store = Store::model_in_folder(model, folder.clone(), || {});
        assert_eq!(next(&store), Event::Loaded(None));
        store.replace(b"rom".as_slice().into());
        store.finish();
    }
    let mut names: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["hp-48gx-rom", "hp-48gx-state", "hp-49g-rom", "hp-49g-state"]
    );
    let _ = fs::remove_dir_all(folder);
}
