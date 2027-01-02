//! Copying and pasting. Browsers need more than `egui` does for it.

use eframe::egui::Context;

/// Copies a text. Returns whether that worked, as far as the system tells at once.
pub fn copy(ctx: &Context, text: String) -> bool {
    #[cfg(target_arch = "wasm32")]
    if web::clipboard().is_none() {
        return web::copy(text);
    }
    ctx.copy_text(text);
    true
}

/// Whether the app may ask for what was copied.
pub fn can_paste() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web::can_read();
    #[cfg(not(target_arch = "wasm32"))]
    true
}

/// Asks for what was copied. It comes as `Event::Paste`, maybe much later: a browser can ask first.
pub fn paste(ctx: &Context) {
    #[cfg(target_arch = "wasm32")]
    web::read(ctx);
    #[cfg(not(target_arch = "wasm32"))]
    ctx.send_viewport_cmd(eframe::egui::ViewportCommand::RequestPaste);
}

/// Passes on what the browser has answered since the last frame.
#[cfg(target_arch = "wasm32")]
pub fn receive(ctx: &Context) {
    use eframe::egui::Event;
    if let Some(text) = ctx.data_mut(|data| data.remove_temp::<String>(web::id())) {
        ctx.input_mut(|input| input.events.push(Event::Paste(text)));
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use eframe::egui::{Context, Id};
    use wasm_bindgen::{JsCast, closure::Closure};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::js_sys::Reflect;

    /// Where an answer waits for the next frame.
    pub fn id() -> Id {
        Id::unique("pasted")
    }

    /// The clipboard, which browsers only have on a page that came over a secure connection.
    pub fn clipboard() -> Option<web_sys::Clipboard> {
        let window = web_sys::window().filter(web_sys::Window::is_secure_context)?;
        Some(window.navigator().clipboard())
    }

    /// Copies as older pages do, which also works without a secure connection.
    pub fn copy(text: String) -> bool {
        let Some(window) = web_sys::window() else {
            return false;
        };
        let document = window.document();
        let document = document.and_then(|page| page.dyn_into::<web_sys::HtmlDocument>().ok());
        let Some(document) = document else {
            return false;
        };
        let answer = Closure::<dyn FnMut(_)>::new(move |event: web_sys::ClipboardEvent| {
            if let Some(data) = event.clipboard_data() {
                let _ = data.set_data("text/plain", &text);
            }
            // The browser would copy what is selected on the page, and eframe would copy again.
            event.prevent_default();
            event.stop_immediate_propagation();
        });
        let listener = answer.as_ref().unchecked_ref();
        let _ = window.add_event_listener_with_callback_and_bool("copy", listener, true);
        let is_copied = document.exec_command("copy").unwrap_or_default();
        let _ = window.remove_event_listener_with_callback_and_bool("copy", listener, true);
        is_copied
    }

    /// Whether the page may read the clipboard. Older browsers cannot.
    pub fn can_read() -> bool {
        clipboard().is_some_and(|clipboard| {
            Reflect::has(&clipboard, &"readText".into()).unwrap_or_default()
        })
    }

    pub fn read(ctx: &Context) {
        let Some(clipboard) = clipboard().filter(|_| can_read()) else {
            return;
        };
        let (ctx, answer) = (ctx.clone(), clipboard.read_text());
        spawn_local(async move {
            // An error means that the person did not allow it.
            let text = JsFuture::from(answer).await.ok();
            if let Some(text) = text.and_then(|text| text.as_string()) {
                ctx.data_mut(|data| data.insert_temp(id(), text));
                ctx.request_repaint();
            }
        });
    }
}
