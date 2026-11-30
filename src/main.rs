#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod cli;
mod export;
mod icons;
mod panels;
mod theme;
mod tree;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result {
    // Mode CLI : tout argument => export image sans interface.
    // Ex. : arbor-native --export mon-arbre.json --format jpg --qualite max
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        return match cli::run(&args) {
            Ok(message) => {
                println!("{message}");
                Ok(())
            }
            Err(message) => {
                eprintln!("Erreur : {message}");
                std::process::exit(1);
            }
        };
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Arbor — Éditeur d’arbres")
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([900.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Arbor",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            let mut style = (*cc.egui_ctx.style()).clone();
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.visuals.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(23, 28, 37);
            style.visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(32, 40, 54);
            style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(43, 53, 73);
            style.visuals.selection.bg_fill = egui::Color32::from_rgb(155, 123, 245);
            style.visuals.panel_fill = egui::Color32::from_rgb(23, 28, 37);
            cc.egui_ctx.set_style(style);
            Ok(Box::new(app::ArborApp::new()))
        }),
    )
}
