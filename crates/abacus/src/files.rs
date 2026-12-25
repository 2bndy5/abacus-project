//! Taking care of the file with the state.

use std::{collections::HashMap, fs, io, path::Path};

/// More copies than this are not kept.
pub(crate) const MOST_COPIES: usize = 20;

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
    let folder = file.parent().unwrap_or(Path::new(""));
    keep_copy(folder, &bytes, |number| format!("app-unread-{number}.ron"))
}

/// Writes something to the first free name of a folder, unless it is there already.
///
/// # Errors
///
/// When it cannot be written.
pub(crate) fn keep_copy(
    folder: &Path,
    bytes: &[u8],
    name: impl Fn(usize) -> String,
) -> io::Result<()> {
    for number in 1..=MOST_COPIES {
        let copy = folder.join(name(number));
        match fs::read(&copy) {
            Ok(kept) if kept == bytes => return Ok(()),
            Ok(_) => {}
            Err(_) => return fs::write(copy, bytes),
        }
    }
    Ok(())
}
