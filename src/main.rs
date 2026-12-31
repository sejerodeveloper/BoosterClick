#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() -> eframe::Result {
    if let Some(game) = boosterclick::export::embedded() { return boosterclick::editor::play(game); }
    let args: Vec<String> = std::env::args().skip(1).collect();
    // boosterclick --export project.bclick windows|linux|mac-arm|mac-intel folder
    if let [cmd, project, system, dir] = &args[..] { if cmd == "--export" {
        use boosterclick::export::{export, Target}; let t = match system.as_str() { "windows" => Target::Windows, "linux" => Target::Linux, "mac-arm" => Target::MacArm, _ => Target::MacIntel };
        match boosterclick::model::App::load(project.as_ref()).and_then(|a| export(&a, t, dir.as_ref())) { Ok(p) => println!("{}", p.display()), Err(e) => { eprintln!("{e}"); std::process::exit(1) } } return Ok(());
    } }
    let shot = args.iter().position(|a| a == "--screenshots" || a == "--capturas").and_then(|i| args.get(i + 1)).map(std::path::PathBuf::from); let file = if shot.is_some() { None } else { args.first().map(std::path::PathBuf::from) };
    let o = eframe::NativeOptions { viewport: eframe::egui::ViewportBuilder::default().with_title("BoosterClick").with_inner_size([1360.0, 840.0]).with_min_inner_size([900.0, 560.0]).with_icon(boosterclick::editor::icon()), depth_buffer: 24, ..Default::default() };
    eframe::run_native("BoosterClick", o, Box::new(move |cc| Ok(Box::new(boosterclick::editor::Editor::new(cc, file, shot)))))
}
