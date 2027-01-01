//! Full screen in browsers.

use eframe::egui::Context;
use wasm_bindgen::{JsCast, closure::Closure};

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

/// Asks the browser to show the page in full screen, or no longer. It only agrees within a click or
/// a key, and some never do.
pub fn ask_full_screen(is_on: bool) {
    let Some(document) = document() else {
        return;
    };
    if !is_on {
        // Without full screen, it may not have this method at all.
        if is_full_screen() {
            document.exit_fullscreen();
        }
    } else if let Some(page) = document.document_element() {
        // All of the page, since the hidden text field is beside the canvas. If this fails, mini
        // mode fills the page.
        let _ = page.request_fullscreen();
    }
}

/// Whether the browser shows the page in full screen because it was asked to.
pub fn is_full_screen() -> bool {
    document().is_some_and(|document| document.fullscreen_element().is_some())
}

/// Draws a frame when that changes, also if the page keeps its size.
pub fn watch_full_screen(ctx: &Context) {
    let ctx = ctx.clone();
    let changed = Closure::<dyn FnMut()>::new(move || ctx.request_repaint());
    if let Some(document) = document() {
        document.set_onfullscreenchange(changed.into_js_value().dyn_ref());
    }
}
