//! Starts the calculator.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    use eframe::egui::ViewportBuilder;

    if let Some(folder) = eframe::storage_dir("abacus") {
        // The calculator is still useful if this fails.
        let _ = abacus::files::keep_damaged(&folder.join("app.ron"));
    }

    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_app_id("abacus")
            .with_icon(icon())
            .with_inner_size([340.0, 580.0])
            .with_min_inner_size(abacus::ui::SMALLEST),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let start = |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, _> {
        // The first argument is the program itself.
        let start = abacus::start::Start::read(std::env::args_os().skip(1));
        Ok(Box::new(abacus::ui::App::new(cc).starting(start)))
    };
    eframe::run_native("Abacus", options, Box::new(start))
}

#[cfg(not(target_arch = "wasm32"))]
fn icon() -> eframe::egui::IconData {
    const SIZE: u32 = 64;
    eframe::egui::IconData {
        rgba: abacus::logo::draw(SIZE as i32),
        width: SIZE,
        height: SIZE,
    }
}

/// Fills the page's canvas called `abacus`.
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    let window = web_sys::window();
    // Fingers are not as fine as a mouse.
    let fingers = window
        .as_ref()
        .and_then(|window| window.match_media("(pointer: coarse)").ok()?);
    let is_touch = fingers.is_some_and(|query| query.matches());
    let page = window.and_then(|window| window.document());
    let canvas = page.and_then(|page| page.get_element_by_id("abacus"));
    let Some(canvas) = canvas.and_then(|canvas| canvas.dyn_into().ok()) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let start = move |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, _> {
            let app = abacus::ui::App::new(cc);
            Ok(Box::new(if is_touch { app.for_touch() } else { app }))
        };
        let runner = eframe::WebRunner::new();
        // The browser's console shows what went wrong.
        let _ = runner
            .start(canvas, eframe::WebOptions::default(), Box::new(start))
            .await;
        // A phone would correct names such as `asin`.
        let page = web_sys::window().and_then(|window| window.document());
        let field = page.and_then(|page| page.query_selector("#abacus ~ input").ok()?);
        if let Some(field) = field {
            for (name, value) in [
                ("autocorrect", "off"),
                ("autocomplete", "off"),
                ("spellcheck", "false"),
            ] {
                let _ = field.set_attribute(name, value);
            }
        }
    });
}
