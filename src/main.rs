// En release no abre una consola negra junto a la ventana.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod export;
mod layout;
mod marks;
mod motion;
mod perf;
mod photo;
mod settings;
mod templates;
mod theme;
mod widgets;

/// Logo de la ventana (barra de tareas y Alt+Tab). Lo genera `logos/generar_logo.ps1`.
fn icono() -> eframe::egui::IconData {
    let png = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("assets/logo.png es un PNG válido")
        .into_rgba8();
    let (width, height) = png.dimensions();
    eframe::egui::IconData {
        rgba: png.into_raw(),
        width,
        height,
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Easy Grid")
            .with_inner_size([1200.0, 700.0])
            .with_min_inner_size([1040.0, 600.0])
            .with_maximized(true)
            // sin barra de título de Windows: la barra propia lleva el semáforo
            .with_decorations(false)
            .with_drag_and_drop(true)
            .with_icon(icono()),
        ..Default::default()
    };
    eframe::run_native(
        "Easy Grid",
        options,
        Box::new(|cc| Ok(Box::new(app::EasyGrid::new(cc)))),
    )
}
