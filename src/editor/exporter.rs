//! "Export game" window.
use super::*;
use crate::export::{self, Target, TARGETS};
type Report = (Target, Result<PathBuf, String>);
#[derive(Default)] pub struct Exporter { pub open: bool, on: [bool; 4], ready: bool, rx: Option<std::sync::mpsc::Receiver<Report>>, left: usize, out: Vec<Report> }
impl Editor {
    pub(crate) fn show_export(&mut self) { self.exporter.open = true; }
    pub(crate) fn export_window(&mut self, ctx: &egui::Context) {
        let x = &mut self.exporter; if !x.ready { x.ready = true; x.on = TARGETS.map(|t| Some(t) == Target::host()); }
        while let Some(r) = x.rx.as_ref().and_then(|r| r.try_recv().ok()) { x.left -= 1; x.out.push(r); } if x.left == 0 { x.rx = None; }
        let (mut open, mut start) = (x.open, false);
        egui::Window::new("Export game").open(&mut open).collapsible(false).resizable(false).default_pos([420.0, 200.0]).show(ctx, |ui| {
            ui.label("Creates a game that runs without BoosterClick."); for (t, on) in TARGETS.iter().zip(&mut x.on) { ui.checkbox(on, t.label()); }
            ui.weak("The first export for another system downloads its player.\nFiles opened by events are not included: copy them next to the game.");
            if ui.add_enabled(x.left == 0 && x.on.contains(&true), egui::Button::new("Export…")).clicked() { start = true; }
            if x.left > 0 { ui.horizontal(|ui| { ui.spinner(); ui.label("Exporting…"); }); }
            for (t, r) in &x.out { match r { Ok(p) => { ui.label(format!("✔ {}: {}", t.label(), p.display())); } Err(e) => { ui.colored_label(ui.visuals().error_fg_color, format!("{}: {e}", t.label())); } } }
        });
        x.open = open;
        if start { if let Some(dir) = rfd::FileDialog::new().pick_folder() { let (tx, rx) = std::sync::mpsc::channel(); let l: Vec<Target> = TARGETS.iter().zip(x.on).filter(|t| t.1).map(|t| *t.0).collect(); x.left = l.len(); x.out.clear(); x.rx = Some(rx); let (a, c) = (self.app.clone(), ctx.clone()); std::thread::spawn(move || for t in l { let _ = tx.send((t, export::export(&a, t, &dir))); c.request_repaint(); }); } }
    }
}
