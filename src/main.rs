#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod convert;
mod engine;
mod programmer;
mod real;
mod theme;
mod update;

fn main() -> eframe::Result {
    let icon = eframe::egui::IconData {
        rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
        width: 256,
        height: 256,
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_app_id("calcurust")
            .with_icon(icon)
            .with_inner_size([360.0, 600.0])
            .with_min_inner_size([320.0, 480.0]),
        // Attendre l'écran à chaque image bloquait la fenêtre et retardait clics et frappes.
        // Windows compose déjà les fenêtres sans déchirure.
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: false, ..Default::default() },
        ..Default::default()
    };
    eframe::run_native("Calcurust", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
