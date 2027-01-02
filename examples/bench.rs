//! Measures the engine and draws the charts of the README: `cargo run --release --example bench`.
use boosterclick::{catalog, model::*, runtime::{Input, Rt}, three::Part3};
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 { v.sort_by(f64::total_cmp); v[v.len() / 2] }
/// Milliseconds of one frame (events, movement, physics and 2D drawing), after warming up.
fn frame_ms(a: App) -> f64 {
    let mut r = Rt::new(a, std::env::temp_dir(), 1, true); for _ in 0..30 { r.tick(16.0, Input::default()); r.draw(); }
    median((0..120).map(|_| { let t = Instant::now(); r.tick(16.0, Input::default()); r.draw(); t.elapsed().as_secs_f64() * 1000.0 }).collect())
}
fn sprites(n: usize) -> App {
    let mut a = App::default(); let o = a.new_object("active"); a.object_mut(o).unwrap().movements = vec![Movement::new("ball")]; a.frames[0].max_objects = 20_000;
    for k in 0..n { a.frames[0].instances.push(Instance { uid: k as u32 + 1, obj: o, x: (k * 37 % 600) as f64 + 20.0, y: (k * 53 % 440) as f64 + 20.0, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); }
    a
}
fn blocks(n: usize) -> App {
    let mut a = App::default(); a.frames.clear(); a.add_frame3(); a.frames[0].max_objects = 20_000; let o = a.new_object("block3");
    for k in 0..n { let pos = [(k % 10) as f32 * 2.2 - 11.0, 1.0 + (k / 100) as f32 * 2.2, -((k / 10 % 10) as f32) * 2.2]; a.frames[0].parts.push(Part3 { uid: k as u32 + 10, obj: o, pos, size: [1.0; 3], anchored: false, ..Default::default() }); }
    a
}
/// A horizontal bar chart as SVG.
fn chart(file: &str, title: &str, unit: &str, bars: &[(String, f64)]) {
    let max = bars.iter().map(|b| b.1).fold(1e-9, f64::max); let h = 56 + bars.len() * 34;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"{h}\" viewBox=\"0 0 640 {h}\" font-family=\"Segoe UI, Helvetica, Arial, sans-serif\"><rect width=\"640\" height=\"{h}\" rx=\"8\" fill=\"#ffffff\" stroke=\"#d0d7de\"/><text x=\"16\" y=\"28\" font-size=\"15\" font-weight=\"600\" fill=\"#1f2328\">{title}</text>");
    for (k, (name, v)) in bars.iter().enumerate() { let y = 44 + k * 34; let w = (v / max * 360.0).max(2.0); s += &format!("<text x=\"156\" y=\"{}\" font-size=\"13\" text-anchor=\"end\" fill=\"#57606a\">{name}</text><rect x=\"166\" y=\"{y}\" width=\"{w:.1}\" height=\"22\" rx=\"4\" fill=\"#3c78dc\"/><text x=\"{:.1}\" y=\"{}\" font-size=\"13\" fill=\"#1f2328\">{} {unit}</text>", y + 16, 174.0 + w, y + 16, if *v >= 100.0 || unit.is_empty() { format!("{v:.0}") } else { format!("{v:.2}") }); }
    std::fs::write(format!("docs/perf/{file}.svg"), s + "</svg>\n").unwrap();
    println!("{title}: {bars:?}");
}
fn main() {
    let run = |counts: &[usize], unit: &str, make: fn(usize) -> App| counts.iter().map(|n| (format!("{n} {unit}"), frame_ms(make(*n)))).collect::<Vec<_>>();
    chart("sprites", "2D: time per frame with moving sprites (60 FPS = 16.7 ms)", "ms", &run(&[100, 500, 1000, 5000], "sprites", sprites));
    chart("physics", "3D: simulation time per frame with falling blocks", "ms", &run(&[50, 200, 500, 1000], "blocks", blocks));
    let t: Vec<&catalog::TypeDef> = catalog::all().iter().filter(|t| !t.is_system()).collect();
    let mut cats: Vec<(String, f64)> = vec![]; for x in &t { match cats.iter_mut().find(|c| c.0 == x.cat) { Some(c) => c.1 += 1.0, None => cats.push((x.cat.into(), 1.0)) } }
    cats.sort_by(|a, b| b.1.total_cmp(&a.1)); 
    let s: Vec<(String, f64)> = cats; chart("extensions", "Object types by category", "", &s);
    let all = catalog::all();
    println!("types {} conditions {} actions {} expressions {}", t.len(), all.iter().map(|t| t.conds.len()).sum::<usize>(), all.iter().map(|t| t.acts.len()).sum::<usize>(), all.iter().map(|t| t.exprs.len()).sum::<usize>());
}
