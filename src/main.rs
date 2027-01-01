#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod app;
mod audio;

fn main() {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([900.0, 680.0])
            .with_min_inner_size([720.0, 520.0]),
        persist_window: false,
        ..Default::default()
    };
    if let Err(error) = eframe::run_native(
        "hitEmu",
        options,
        Box::new(|creation_context| Ok(Box::new(app::EmulatorApp::new(creation_context)))),
    ) {
        #[cfg(debug_assertions)]
        eprintln!("hitEmu could not start: {error}");
        #[cfg(all(target_os = "windows", not(debug_assertions)))]
        let _ = rfd::MessageDialog::new()
            .set_title("hitEmu could not start")
            .set_description(error.to_string())
            .set_level(rfd::MessageLevel::Error)
            .show();
        #[cfg(not(all(target_os = "windows", not(debug_assertions))))]
        let _ = error;
    }
}
