//! Theme, icons and shared widgets.
use super::*;
use egui::{pos2, vec2, CornerRadius, Rect, Stroke, StrokeKind};
pub const TEAL: Color32 = Color32::from_rgb(52, 178, 166); pub const AMBER: Color32 = Color32::from_rgb(242, 176, 74);
/// Selection and focus color of the editor.
pub const ACCENT: Color32 = Color32::from_rgb(0, 120, 215);
pub const TITLE: Color32 = Color32::from_rgb(153, 180, 209); pub const CHECK: Color32 = Color32::from_rgb(30, 165, 55);
pub fn theme(ctx: &egui::Context, dark: bool) {
    let rgb = Color32::from_rgb; let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let (panel, window, field, faint, button, border, hover, active, select, text) = if dark { (rgb(43, 45, 49), rgb(48, 51, 56), rgb(30, 31, 34), rgb(54, 57, 63), rgb(62, 65, 71), rgb(88, 92, 100), rgb(74, 82, 96), rgb(52, 92, 135), rgb(38, 90, 140), rgb(222, 224, 228)) } else { (rgb(240, 240, 240), rgb(245, 245, 245), Color32::WHITE, rgb(232, 236, 243), rgb(225, 225, 225), rgb(173, 173, 173), rgb(229, 241, 251), rgb(204, 228, 247), rgb(204, 232, 255), rgb(20, 20, 20)) };
    v.panel_fill = panel; v.window_fill = window; v.extreme_bg_color = field; v.faint_bg_color = faint; v.window_stroke = Stroke::new(1.0_f32, border);
    v.widgets.noninteractive.fg_stroke.color = text; v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, if dark { border } else { rgb(204, 204, 204) });
    for (w, fill, line) in [(&mut v.widgets.inactive, button, border), (&mut v.widgets.hovered, hover, ACCENT), (&mut v.widgets.active, active, ACCENT), (&mut v.widgets.open, active, ACCENT)] { w.weak_bg_fill = fill; w.bg_fill = fill; w.bg_stroke = Stroke::new(1.0_f32, line); w.fg_stroke.color = text; w.corner_radius = CornerRadius::same(2); w.expansion = 0.0; }
    v.selection.bg_fill = select; v.selection.stroke = Stroke::new(1.0_f32, if dark { Color32::WHITE } else { rgb(10, 40, 80) }); v.hyperlink_color = if dark { rgb(110, 180, 255) } else { rgb(0, 84, 180) };
    v.window_corner_radius = CornerRadius::same(4); v.menu_corner_radius = CornerRadius::same(2); ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light }); ctx.set_visuals(v);
    ctx.all_styles_mut(|s| { s.spacing.item_spacing = vec2(5.0, 4.0); s.spacing.button_padding = vec2(7.0, 2.0); for (k, f) in s.text_styles.iter_mut() { if matches!(k, egui::TextStyle::Body | egui::TextStyle::Button) { f.size = 13.0; } } });
}
pub fn title(ui: &mut egui::Ui, t: &str) { title_bar(ui, t, false); }
/// Blue-gray caption of a docked panel. Returns true when its close button is clicked.
pub fn title_bar(ui: &mut egui::Ui, t: &str, closable: bool) -> bool {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), egui::Sense::hover()); let dark = ui.visuals().dark_mode; ui.painter().rect_filled(r, 0.0, if dark { Color32::from_rgb(58, 76, 102) } else { TITLE });
    let ink = if dark { Color32::WHITE } else { Color32::BLACK }; ui.painter().text(r.left_center() + vec2(6.0, 0.0), egui::Align2::LEFT_CENTER, t, egui::FontId::proportional(13.0), ink);
    if !closable { return false; } let q = Rect::from_center_size(r.right_center() - vec2(12.0, 0.0), vec2(16.0, 16.0)); let resp = ui.interact(q, ui.id().with(("close", t)), egui::Sense::click()).on_hover_text("Close"); if resp.hovered() { ui.painter().rect_filled(q, 2.0, Color32::from_white_alpha(120)); }
    let c = q.center(); for d in [vec2(3.5, 3.5), vec2(3.5, -3.5)] { ui.painter().line_segment([c - d, c + d], Stroke::new(1.3_f32, ink)); } resp.clicked()
}
/// Square toolbar button with a vector icon.
pub fn tool_button(ui: &mut egui::Ui, icon: &str, tip: &str, enabled: bool, on: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(26.0, 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let v = ui.visuals(); if on { ui.painter().rect(r, 2.0, v.widgets.active.weak_bg_fill, Stroke::new(1.0_f32, ACCENT), StrokeKind::Inside); } else if enabled && resp.hovered() { ui.painter().rect(r, 2.0, v.widgets.hovered.weak_bg_fill, Stroke::new(1.0_f32, ACCENT), StrokeKind::Inside); }
    tool_icon(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), icon, enabled, v.dark_mode); resp.on_hover_text(tip).on_disabled_hover_text(tip)
}
/// Icons of the toolbars and property tabs, drawn so they stay sharp at any scale.
pub fn tool_icon(p: &egui::Painter, r: Rect, name: &str, enabled: bool, dark: bool) {
    let rgb = Color32::from_rgb; let fade = |c: Color32| if enabled { c } else { Color32::from_gray(150).gamma_multiply(0.7) };
    let ink = fade(if dark { rgb(215, 220, 228) } else { rgb(55, 62, 74) }); let blue = fade(rgb(40, 125, 210)); let green = fade(rgb(35, 160, 65)); let red = fade(rgb(205, 60, 50)); let gold = fade(rgb(232, 176, 50)); let paper = fade(Color32::WHITE);
    let w = r.width(); let at = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * w); let s = |c: Color32| Stroke::new(1.5_f32, c);
    let bx = |a: f32, b: f32, c: f32, d: f32| Rect::from_min_max(at(a, b), at(c, d)); let ln = |a: f32, b: f32, c: f32, d: f32, col: Color32| { p.line_segment([at(a, b), at(c, d)], s(col)); };
    let fill = |q: Rect, col: Color32| { p.rect_filled(q, 1.0, col); }; let frame = |q: Rect, col: Color32| { p.rect_stroke(q, 1.0, s(col), StrokeKind::Middle); };
    let poly = |v: Vec<(f32, f32)>, col: Color32| { p.add(egui::Shape::convex_polygon(v.into_iter().map(|(x, y)| at(x, y)).collect(), col, Stroke::NONE)); };
    let page = |x: f32, y: f32| { fill(bx(x, y, x + 0.55, y + 0.68), paper); frame(bx(x, y, x + 0.55, y + 0.68), ink); };
    match name {
        "new" => { page(0.22, 0.14); ln(0.72, 0.62, 0.72, 0.98, green); ln(0.54, 0.8, 0.9, 0.8, green); }
        "open" => { poly(vec![(0.08, 0.22), (0.38, 0.22), (0.48, 0.34), (0.08, 0.34)], gold); fill(bx(0.08, 0.32, 0.82, 0.8), gold); poly(vec![(0.2, 0.46), (0.98, 0.46), (0.82, 0.82), (0.08, 0.82)], fade(rgb(250, 212, 110))); }
        "save" => { fill(bx(0.12, 0.12, 0.88, 0.88), blue); fill(bx(0.28, 0.12, 0.72, 0.4), paper); fill(bx(0.24, 0.54, 0.76, 0.88), paper); ln(0.34, 0.66, 0.66, 0.66, ink); ln(0.34, 0.76, 0.66, 0.76, ink); }
        "cut" => { ln(0.3, 0.12, 0.66, 0.68, ink); ln(0.7, 0.12, 0.34, 0.68, ink); p.circle_stroke(at(0.27, 0.78), w * 0.13, s(red)); p.circle_stroke(at(0.73, 0.78), w * 0.13, s(red)); }
        "copy" => { page(0.12, 0.08); page(0.34, 0.26); }
        "paste" => { fill(bx(0.14, 0.16, 0.76, 0.9), gold); fill(bx(0.3, 0.08, 0.6, 0.24), ink); page(0.38, 0.34); }
        "undo" | "redo" => { let m = |x: f32| if name == "redo" { 1.0 - x } else { x }; let pts = [(0.82, 0.78), (0.82, 0.55), (0.72, 0.42), (0.55, 0.36), (0.3, 0.36)]; for q in pts.windows(2) { ln(m(q[0].0), q[0].1, m(q[1].0), q[1].1, blue); } poly(if name == "redo" { vec![(m(0.1), 0.36), (m(0.38), 0.56), (m(0.38), 0.16)] } else { vec![(0.1, 0.36), (0.38, 0.16), (0.38, 0.56)] }, blue); }
        "back" => { poly(vec![(0.12, 0.5), (0.48, 0.2), (0.48, 0.8)], green); fill(bx(0.46, 0.4, 0.88, 0.6), green); }
        "forward" => { poly(vec![(0.88, 0.5), (0.52, 0.8), (0.52, 0.2)], green); fill(bx(0.12, 0.4, 0.54, 0.6), green); }
        "prev" => poly(vec![(0.25, 0.5), (0.68, 0.18), (0.68, 0.82)], ink), "next" => poly(vec![(0.75, 0.5), (0.32, 0.82), (0.32, 0.18)], ink),
        "story" => for (x, y) in [(0.1, 0.14), (0.56, 0.14), (0.1, 0.56), (0.56, 0.56)] { fill(bx(x, y, x + 0.34, y + 0.3), blue); frame(bx(x, y, x + 0.34, y + 0.3), ink); },
        "frame" => { fill(bx(0.08, 0.14, 0.92, 0.86), paper); frame(bx(0.08, 0.14, 0.92, 0.86), ink); fill(bx(0.08, 0.14, 0.92, 0.28), blue); poly(vec![(0.2, 0.76), (0.42, 0.44), (0.64, 0.76)], green); p.circle_filled(at(0.7, 0.45), w * 0.09, gold); }
        "events" => { fill(bx(0.1, 0.12, 0.9, 0.88), paper); frame(bx(0.1, 0.12, 0.9, 0.88), ink); for y in [0.37, 0.62] { ln(0.1, y, 0.9, y, ink); } ln(0.46, 0.12, 0.46, 0.88, ink); for (x, y) in [(0.55, 0.24), (0.68, 0.5), (0.55, 0.74)] { ln(x, y, x + 0.07, y + 0.07, green); ln(x + 0.07, y + 0.07, x + 0.2, y - 0.08, green); } }
        "list" => for y in [0.24, 0.5, 0.76] { p.circle_filled(at(0.18, y), w * 0.08, blue); ln(0.34, y, 0.9, y, ink); },
        "global" => { p.circle_stroke(at(0.5, 0.5), w * 0.38, s(blue)); ln(0.12, 0.5, 0.88, 0.5, blue); ln(0.5, 0.12, 0.5, 0.88, blue); ln(0.24, 0.24, 0.76, 0.24, blue); ln(0.24, 0.76, 0.76, 0.76, blue); }
        "run" => { poly(vec![(0.06, 0.16), (0.52, 0.5), (0.06, 0.84)], green); poly(vec![(0.46, 0.16), (0.94, 0.5), (0.46, 0.84)], green); }
        "runframe" => poly(vec![(0.2, 0.12), (0.86, 0.5), (0.2, 0.88)], green), "stop" => fill(bx(0.2, 0.2, 0.8, 0.8), red),
        "debug" => { p.circle_filled(at(0.5, 0.58), w * 0.24, red); p.circle_filled(at(0.5, 0.28), w * 0.12, ink); for y in [0.42, 0.58, 0.74] { ln(0.08, y - 0.06, 0.28, y, ink); ln(0.72, y, 0.92, y - 0.06, ink); } ln(0.5, 0.36, 0.5, 0.82, ink); }
        "layers" => for (y, c) in [(0.62, gold), (0.42, green), (0.22, blue)] { poly(vec![(0.5, y - 0.14), (0.94, y + 0.06), (0.5, y + 0.26), (0.06, y + 0.06)], c); },
        "library" => { for (x, c) in [(0.1, red), (0.34, blue), (0.58, green)] { fill(bx(x, 0.16, x + 0.2, 0.86), c); } ln(0.06, 0.88, 0.94, 0.88, ink); }
        "grid" => { for t in [0.14, 0.38, 0.62, 0.86] { ln(t, 0.14, t, 0.86, ink); ln(0.14, t, 0.86, t, ink); } }
        "snap" => { ln(0.2, 0.2, 0.2, 0.56, red); ln(0.8, 0.2, 0.8, 0.56, red); for q in [(0.2, 0.56, 0.3, 0.76), (0.3, 0.76, 0.5, 0.84), (0.5, 0.84, 0.7, 0.76), (0.7, 0.76, 0.8, 0.56)] { ln(q.0, q.1, q.2, q.3, red); } ln(0.1, 0.2, 0.3, 0.2, ink); ln(0.7, 0.2, 0.9, 0.2, ink); }
        "find" => { p.circle_stroke(at(0.42, 0.42), w * 0.26, s(blue)); ln(0.6, 0.6, 0.9, 0.9, ink); }
        "window" => { frame(bx(0.1, 0.16, 0.9, 0.84), ink); fill(bx(0.1, 0.16, 0.9, 0.32), blue); }
        "settings" | "runtime" => { for a in 0..8 { let t = a as f32 * std::f32::consts::FRAC_PI_4; ln(0.5 + t.cos() * 0.24, 0.5 + t.sin() * 0.24, 0.5 + t.cos() * 0.42, 0.5 + t.sin() * 0.42, if name == "runtime" { blue } else { ink }); } p.circle_stroke(at(0.5, 0.5), w * 0.22, s(if name == "runtime" { blue } else { ink })); }
        "values" => { p.text(r.center(), egui::Align2::CENTER_CENTER, "x=", egui::FontId::proportional(w * 0.72), ink); }
        "players" => { frame(bx(0.06, 0.3, 0.94, 0.74), ink); ln(0.18, 0.52, 0.42, 0.52, ink); ln(0.3, 0.4, 0.3, 0.64, ink); p.circle_filled(at(0.7, 0.52), w * 0.08, red); }
        "about" => { p.circle_filled(at(0.5, 0.5), w * 0.4, blue); p.text(r.center(), egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(w * 0.66), paper); }
        "appearance" => { p.circle_filled(at(0.5, 0.5), w * 0.4, fade(rgb(222, 196, 150))); for (x, y, c) in [(0.34, 0.34, red), (0.62, 0.3, blue), (0.72, 0.56, green), (0.34, 0.66, gold)] { p.circle_filled(at(x, y), w * 0.09, c); } }
        "movement" => { ln(0.5, 0.12, 0.5, 0.88, blue); ln(0.12, 0.5, 0.88, 0.5, blue); for v in [vec![(0.5, 0.0), (0.64, 0.2), (0.36, 0.2)], vec![(0.5, 1.0), (0.36, 0.8), (0.64, 0.8)], vec![(0.0, 0.5), (0.2, 0.36), (0.2, 0.64)], vec![(1.0, 0.5), (0.8, 0.64), (0.8, 0.36)]] { poly(v, blue); } }
        _ => frame(bx(0.2, 0.2, 0.8, 0.8), ink),
    }
}
pub fn icon() -> egui::IconData { let mut i = Image::new(64, 64); crate::gfx::ellipse(&mut i, 2.0, 2.0, 60.0, 60.0, [52, 178, 166, 255], None); for (y, w) in [(16, 30), (28, 22), (40, 30)] { crate::gfx::rect(&mut i, 18, y, w, 8, [24, 32, 40, 255]); } crate::gfx::ellipse(&mut i, 42.0, 26.0, 12.0, 12.0, [242, 176, 74, 255], None); egui::IconData { rgba: i.px, width: 64, height: 64 } }
pub fn color_image(i: &Image) -> egui::ColorImage { egui::ColorImage::from_rgba_unmultiplied([i.w as usize, i.h as usize], &i.px) }
pub fn checker(p: &egui::Painter, r: Rect, s: f32) { p.rect_filled(r, 0.0, Color32::from_gray(150)); let (nx, ny) = (((r.width() / s).ceil() as i32).min(400), ((r.height() / s).ceil() as i32).min(400)); for y in 0..ny { for x in 0..nx { if (x + y) % 2 == 0 { p.rect_filled(Rect::from_min_size(r.min + vec2(x as f32 * s, y as f32 * s), vec2(s, s)).intersect(r), 0.0, Color32::from_gray(185)); } } } }
pub fn cat_color(c: &str) -> Color32 { match c { "Games" => TEAL, "Interface" => Color32::from_rgb(98, 140, 220), "Data" => Color32::from_rgb(200, 130, 200), "Graphics" => AMBER, "Files" => Color32::from_rgb(150, 160, 110), "Physics" => Color32::from_rgb(220, 110, 90), "Network" => Color32::from_rgb(90, 180, 220), "Input" => Color32::from_rgb(170, 140, 230), _ => Color32::from_rgb(130, 150, 160) } }
/// Vector icon of an object type.
pub fn type_icon(p: &egui::Painter, r: Rect, k: &catalog::TypeDef) {
    let c = cat_color(k.cat); p.rect_filled(r, r.width() * 0.2, c.gamma_multiply(0.28)); let w = r.width(); let at = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * w); let s = Stroke::new((w / 14.0).max(1.0), c); let bx = |a: f32, b: f32, d: f32, e: f32| Rect::from_min_max(at(a, b), at(d, e)); let ln = |a, b, d, e| { p.line_segment([at(a, b), at(d, e)], s); };
    match k.id {
        "active" => { p.add(egui::Shape::convex_polygon(vec![at(0.5, 0.18), at(0.82, 0.5), at(0.5, 0.82), at(0.18, 0.5)], c, Stroke::NONE)); } "special" => { for a in 0..3 { let t = a as f32 * std::f32::consts::PI / 3.0; let (x, y) = (t.cos() * 0.3, t.sin() * 0.3); ln(0.5 - x, 0.5 - y, 0.5 + x, 0.5 + y); } } "sound" => { p.add(egui::Shape::convex_polygon(vec![at(0.2, 0.4), at(0.5, 0.2), at(0.5, 0.8), at(0.2, 0.6)], c, Stroke::NONE)); ln(0.62, 0.35, 0.62, 0.65); ln(0.76, 0.25, 0.76, 0.75); } "storyboard" => for i in 0..3 { let o = i as f32 * 0.14; p.rect_stroke(bx(0.18 + o, 0.2 + o, 0.54 + o, 0.5 + o), 1.0, s, StrokeKind::Middle); }, "timer" | "clock" => { p.circle_stroke(at(0.5, 0.5), w * 0.31, s); ln(0.5, 0.5, 0.5, 0.28); ln(0.5, 0.5, 0.66, 0.56); } "create" => { ln(0.5, 0.2, 0.5, 0.8); ln(0.2, 0.5, 0.8, 0.5); } "input" => { p.rect_stroke(bx(0.32, 0.18, 0.68, 0.82), w * 0.17, s, StrokeKind::Middle); ln(0.5, 0.18, 0.5, 0.42); } "player" | "gamepad" => { p.rect_stroke(bx(0.14, 0.34, 0.86, 0.7), w * 0.16, s, StrokeKind::Middle); ln(0.24, 0.52, 0.42, 0.52); ln(0.33, 0.43, 0.33, 0.61); p.circle_filled(at(0.68, 0.52), w * 0.06, c); }
        "string" | "richtext" | "edit" => { ln(0.25, 0.26, 0.75, 0.26); ln(0.5, 0.26, 0.5, 0.78); } "counter" | "score" | "hiscore" | "slider" => for (i, h) in [0.35, 0.55, 0.22].iter().enumerate() { let x = 0.24 + i as f32 * 0.2; p.rect_filled(bx(x, *h, x + 0.13, 0.8), 0.0, c); }, "lives" => { p.circle_filled(at(0.38, 0.4), w * 0.15, c); p.circle_filled(at(0.62, 0.4), w * 0.15, c); p.add(egui::Shape::convex_polygon(vec![at(0.25, 0.48), at(0.75, 0.48), at(0.5, 0.8)], c, Stroke::NONE)); } "backdrop" | "quickback" | "picture" | "surface" => { p.rect_stroke(bx(0.17, 0.22, 0.83, 0.78), 2.0, s, StrokeKind::Middle); p.add(egui::Shape::convex_polygon(vec![at(0.24, 0.72), at(0.45, 0.42), at(0.66, 0.72)], c, Stroke::NONE)); }
        "array" | "pathfind" => for i in 0..9 { let (x, y) = (0.2 + (i % 3) as f32 * 0.22, 0.2 + (i / 3) as f32 * 0.22); p.rect_filled(bx(x, y, x + 0.16, y + 0.16), 1.0, if i % 2 == 0 { c } else { c.gamma_multiply(0.5) }); }, "list" | "combo" | "tree" | "popup" | "ini" => for i in 0..3 { let y = 0.3 + i as f32 * 0.2; let x = if k.id == "tree" { 0.2 + i as f32 * 0.1 } else { 0.24 }; p.circle_filled(at(x, y), w * 0.045, c); ln(x + 0.12, y, 0.8, y); }, "button" | "panel" | "dialog" => { p.rect_stroke(bx(0.15, 0.32, 0.85, 0.68), 3.0, s, StrokeKind::Middle); ln(0.32, 0.5, 0.68, 0.5); } "particles" => for (x, y, q) in [(0.5, 0.7, 0.09), (0.35, 0.5, 0.06), (0.65, 0.45, 0.06), (0.45, 0.28, 0.045), (0.72, 0.24, 0.035)] { p.circle_filled(at(x, y), w * q, c); },
        _ => { let t: String = k.name.trim_start_matches("Booster").chars().take(2).collect(); p.text(r.center(), egui::Align2::CENTER_CENTER, t, egui::FontId::proportional(w * 0.5), c); }
    }
}
impl Editor {
    pub(crate) fn texture(&mut self, ctx: &egui::Context, i: ImgId) -> Option<egui::TextureHandle> { let im = self.app.images.get(&i)?; if let Some((a, t)) = self.tex.get(&i) { if Arc::ptr_eq(a, im) { return Some(t.clone()); } } let t = ctx.load_texture(format!("img{i}"), color_image(im), egui::TextureOptions::NEAREST); self.tex.insert(i, (im.clone(), t.clone())); Some(t) }
    /// Texture showing how an object looks in the editor.
    pub(crate) fn thumb(&mut self, ctx: &egui::Context, o: ObjId) -> Option<(egui::TextureHandle, Vec2)> {
        let d = self.app.object(o)?; if let Some((c, t, s)) = self.thumbs.get(&o) { if c == d { return Some((t.clone(), *s)); } }
        if d.kind == "active" { let i = d.first_image()?; let t = self.texture(ctx, i)?; let s = t.size_vec2(); return Some((t, s)); }
        let k = catalog::get(&d.kind); if k.has("hiddenext") || k.has("control") || matches!(k.id, "mover" | "magnet" | "fan" | "lens" | "particles" | "subapp") { return None; } let d = d.clone();
        let im = if k.is_static() { crate::runtime::static_image(&self.app, &d) } else { let mut a = App { images: self.app.images.clone(), ..Default::default() }; let mut c = d.clone(); c.behaviours.clear(); if c.kind == "picture" && self.app.images.get(&c.img("image")).is_none() { return None; } a.objects.push(c); a.frames[0].instances.push(Instance { uid: 1, obj: o, x: 0.0, y: 0.0, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); let mut r = crate::runtime::Rt::new(a, self.dir(), 0, true); if r.insts.is_empty() { return None; } if d.kind == "question" { r.question = Some(0); } r.image_of(0) };
        let t = ctx.load_texture(format!("obj{o}"), color_image(&im), egui::TextureOptions::NEAREST); let s = t.size_vec2(); self.thumbs.insert(o, (d, t.clone(), s)); Some((t, s))
    }
    pub(crate) fn paint_icon(&mut self, ui: &egui::Ui, o: ObjId, r: Rect) { if o >= FIRST_USER && !is_qualifier(o) && matches!(self.kind_of(o).id, "active" | "backdrop" | "quickback" | "picture") { if let Some((t, s)) = self.thumb(ui.ctx(), o) { let k = (r.width() / s.x).min(r.height() / s.y).min(2.0); ui.painter().image(t.id(), Rect::from_center_size(r.center(), s * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); return; } } type_icon(ui.painter(), r, self.kind_of(o)); if is_qualifier(o) { ui.painter().rect_stroke(r, 2.0, Stroke::new(1.5_f32, AMBER), StrokeKind::Inside); } }
    pub(crate) fn obj_icon(&mut self, ui: &mut egui::Ui, o: ObjId, s: f32) -> egui::Response { let (r, q) = ui.allocate_exact_size(vec2(s, s), egui::Sense::hover()); self.paint_icon(ui, o, r); q }
}
