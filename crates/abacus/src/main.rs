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

/// An equals sign on a blue square with round corners.
#[cfg(not(target_arch = "wasm32"))]
fn icon() -> eframe::egui::IconData {
    const SIZE: i32 = 64;
    const RADIUS: i32 = 12;
    let mut rgba = Vec::new();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let to_corner = |at: i32| (RADIUS - at).max(at - (SIZE - 1 - RADIUS)).max(0);
            let distance = f64::from(to_corner(x).pow(2) + to_corner(y).pow(2)).sqrt();
            let cover = (f64::from(RADIUS) + 0.5 - distance).clamp(0.0, 1.0);
            let is_sign = (14..50).contains(&x) && ((21..28).contains(&y) || (36..43).contains(&y));
            let color = if is_sign { [255; 3] } else { [0, 95, 184] };
            rgba.extend(color);
            rgba.push((255.0 * cover) as u8);
        }
    }
    eframe::egui::IconData {
        rgba,
        width: SIZE as u32,
        height: SIZE as u32,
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
    });
}
