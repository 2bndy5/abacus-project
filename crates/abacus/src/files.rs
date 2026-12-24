//! Taking care of the file with the state.

use std::{collections::HashMap, fs, io, path::Path};

/// More copies than this are not kept.
const MOST: usize = 20;

/// Copies a file that cannot be read at all to another name beside it. Otherwise, it would be taken
/// for empty and be replaced.
///
/// # Errors
///
/// When the copy cannot be written.
pub fn keep_damaged(file: &Path) -> io::Result<()> {
    let Ok(bytes) = fs::read(file) else {
        return Ok(());
    };
    let text = std::str::from_utf8(&bytes).ok();
    let is_whole = text.is_some_and(|text| ron::from_str::<HashMap<String, String>>(text).is_ok());
    if is_whole || bytes.is_empty() {
        return Ok(());
    }
    for number in 1..=MOST {
        let copy = file.with_file_name(format!("app-unread-{number}.ron"));
        match fs::read(&copy) {
            Ok(kept) if kept == bytes => return Ok(()),
            Ok(_) => {}
            Err(_) => return fs::write(copy, bytes),
        }
    }
    Ok(())
}
