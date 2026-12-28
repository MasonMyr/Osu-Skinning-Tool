#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod lang;
mod app;
mod archive;
mod catalog;
mod compose;
mod online;
mod preview;
mod report;
mod settings;
mod skin;
mod sound;
mod theme;

fn main() -> eframe::Result {
    lang::load();
    let icon = image::load_from_memory(include_bytes!("../assets/icon.png")).expect("bundled icon").to_rgba8();
    let icon = egui::IconData { width: icon.width(), height: icon.height(), rgba: icon.into_raw() };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_icon(icon).with_inner_size([1360.0, 840.0]).with_min_inner_size([1180.0, 640.0]).with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(concat!("OST: osu! Skinning Tool ", env!("CARGO_PKG_VERSION")), options, Box::new(|cc| Ok(Box::new(app::App::new(&cc.egui_ctx)))))
}
