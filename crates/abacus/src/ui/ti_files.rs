//! Lets the owner choose or drop a file with a ROM.

use crate::ti::Ti;
use eframe::egui::Context;
use std::sync::mpsc::Sender;

/// What a file has in it, or why it cannot be read.
pub type Contents = Result<Vec<u8>, String>;

/// A file from the owner.
pub enum File {
    /// The choice in the system's window. `None` if it was closed without one.
    Picked(Option<Contents>),
    /// It was dropped on the window.
    Dropped(Contents),
}

#[cfg(not(target_arch = "wasm32"))]
const KIND: &str = "ROM of a TI calculator";
#[cfg(not(target_arch = "wasm32"))]
const ENDINGS: [&str; 6] = ["rom", "89u", "9xu", "v2u", "tib", "bin"];
#[cfg(not(target_arch = "wasm32"))]
const KIND_HP: &str = "ROM of an HP calculator";
#[cfg(not(target_arch = "wasm32"))]
const ENDINGS_HP: [&str; 3] = ["rom", "bin", "zip"];

/// Reads a file, but not much more than a ROM can have.
#[cfg(not(target_arch = "wasm32"))]
pub fn read(path: &std::path::Path) -> Contents {
    use std::io::Read;

    let read = || {
        let mut bytes = Vec::new();
        // One more tells that it is too large.
        let most = Ti::MOST as u64 + 1;
        std::fs::File::open(path)?
            .take(most)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    read().map_err(|error: std::io::Error| format!("This file cannot be read: {error}"))
}

/// Shows the system's window for choosing a file. The answer comes through the channel, and wakes
/// the window.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick(ctx: &Context, files: &Sender<File>) {
    pick_filtered(ctx, files, KIND, &ENDINGS);
}

/// Shows the system's window for choosing an HP ROM or zip archive.
#[cfg(not(target_arch = "wasm32"))]
pub fn pick_hp(ctx: &Context, files: &Sender<File>) {
    pick_filtered(ctx, files, KIND_HP, &ENDINGS_HP);
}

#[cfg(not(target_arch = "wasm32"))]
fn pick_filtered(
    ctx: &Context,
    files: &Sender<File>,
    kind: &'static str,
    endings: &'static [&'static str],
) {
    let (ctx, sender) = (ctx.clone(), files.clone());
    let choose = move || {
        let dialog = rfd::FileDialog::new().add_filter(kind, endings);
        let path = dialog.add_filter("All files", &["*"]).pick_file();
        // Nobody listens any more once the window is closed.
        let _ = sender.send(File::Picked(path.map(|path| read(&path))));
        ctx.request_repaint();
    };
    if cfg!(target_os = "macos") {
        // There, only the first thread may show windows.
        choose();
        return;
    }
    let thread = std::thread::Builder::new().name("choose-file".into());
    if let Err(error) = thread.spawn(choose) {
        let _ = files.send(File::Picked(Some(Err(error.to_string()))));
    }
}

/// Reads the last file that was dropped in this frame.
#[cfg(not(target_arch = "wasm32"))]
pub fn dropped(ctx: &Context, files: &Sender<File>) {
    let file = ctx.input(|input| input.raw.dropped_files.last().cloned());
    if let Some(file) = file {
        let _ = files.send(File::Dropped(read(file.path())));
    }
}

/// Why a file in a browser is not read, if it is far too large.
#[cfg(target_arch = "wasm32")]
fn check(file: &web_sys::File) -> Result<(), String> {
    if file.size() > Ti::MOST as f64 {
        return Err(Ti::TOO_LARGE.into());
    }
    Ok(())
}

/// Shows the browser's window for choosing a file. The answer comes through the channel, and wakes
/// the window.
#[cfg(target_arch = "wasm32")]
pub fn pick(ctx: &Context, files: &Sender<File>) {
    pick_web(ctx, files);
}

/// Shows the browser's window for choosing an HP ROM or zip archive.
#[cfg(target_arch = "wasm32")]
pub fn pick_hp(ctx: &Context, files: &Sender<File>) {
    pick_web(ctx, files);
}

#[cfg(target_arch = "wasm32")]
fn pick_web(ctx: &Context, files: &Sender<File>) {
    let (ctx, sender) = (ctx.clone(), files.clone());
    // Without a filter, since phones would not let such files be chosen: they do not know them.
    let choice = rfd::AsyncFileDialog::new().pick_file();
    wasm_bindgen_futures::spawn_local(async move {
        let contents = match choice.await {
            Some(file) => Some(match check(file.inner()) {
                Ok(()) => Ok(file.read().await),
                Err(reason) => Err(reason),
            }),
            None => None,
        };
        // Nobody listens any more once the page is closed.
        let _ = sender.send(File::Picked(contents));
        ctx.request_repaint();
    });
}

/// Reads the last file that was dropped in this frame.
#[cfg(target_arch = "wasm32")]
pub fn dropped(ctx: &Context, files: &Sender<File>) {
    let file = ctx.input(|input| input.raw.dropped_files.last().cloned());
    let Some(file) = file else {
        return;
    };
    let (ctx, sender) = (ctx.clone(), files.clone());
    wasm_bindgen_futures::spawn_local(async move {
        let contents = match file.web_file().map_or(Ok(()), check) {
            Ok(()) => file.bytes_async().await,
            Err(reason) => Err(reason),
        };
        let _ = sender.send(File::Dropped(contents));
        ctx.request_repaint();
    });
}
