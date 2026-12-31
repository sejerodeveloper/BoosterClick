#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect(); let shot = args.iter().position(|a| a == "--screenshots" || a == "--capturas").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from); let file = if shot.is_some() { None } else { args.first().map(std::path::PathBuf::from) };
    let o = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_title("BoosterClick").with_inner_size([1360.0, 840.0]).with_min_inner_size([900.0, 560.0]).with_icon(boosterclick::editor::icon()), ..Default::default() };
    eframe::run_native("BoosterClick", o, Box::new(move |cc| Ok(Box::new(boosterclick::editor::Editor::new(cc, file, shot)))))
}
