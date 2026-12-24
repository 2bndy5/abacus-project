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
        Ok(Box::new(abacus::ui::App::new(cc)))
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

    let page = web_sys::window().and_then(|window| window.document());
    let canvas = page.and_then(|page| page.get_element_by_id("abacus"));
    let Some(canvas) = canvas.and_then(|canvas| canvas.dyn_into().ok()) else {
        return;
    };
    wasm_bindgen_futures::spawn_local(async move {
        let start = |cc: &eframe::CreationContext<'_>| -> Result<Box<dyn eframe::App>, _> {
            Ok(Box::new(abacus::ui::App::new(cc)))
        };
        let runner = eframe::WebRunner::new();
        // The browser's console shows what went wrong.
        let _ = runner
            .start(canvas, eframe::WebOptions::default(), Box::new(start))
            .await;
    });
}
