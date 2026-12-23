// GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
// KitDoctor: MIDI trigger diagnostics for electronic drums.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod analysis;
mod app;
mod chart;
mod design;
mod drummap;
#[cfg(not(target_arch = "wasm32"))]
mod midi_in;
mod model;
#[cfg(not(target_arch = "wasm32"))]
mod profiles;
#[cfg(not(target_arch = "wasm32"))]
mod report;

// winit resolves monitor IDs during AppKit launch. On all supported macOS
// versions (12+), ColorSync provides both display UUID conversions.
#[cfg(target_os = "macos")]
#[link(name = "ColorSync", kind = "framework")]
unsafe extern "C" {}

// wasm-bindgen calls start_demo after the page has mounted its canvas.
#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    // Overlap file reads and driver enumeration with window and OpenGL creation.
    let smoke = std::env::args_os().any(|a| a == "--smoke-test");
    let ports = midi_in::scan();
    let faces = std::thread::spawn(design::fonts);
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("KitDoctor")
            .with_inner_size(if std::env::args_os().any(|a| a == "--compact") {
                [900., 600.]
            } else {
                [1220., 800.]
            })
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    eframe::run_native(
        "KitDoctor",
        options,
        Box::new(move |cc| {
            cc.egui_ctx
                .set_fonts(faces.join().unwrap_or_else(|_| design::fonts()));
            Ok(Box::new(app::KitApp::new(cc, ports)))
        }),
    )?;
    if smoke {
        std::process::exit(1);
    }
    Ok(())
}
