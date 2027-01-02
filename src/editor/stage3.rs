//! 3D frame editor: view, tools, explorer and part properties.
use super::*;
use crate::{look, three::*};
use crate::three::Env;
use egui::{vec2, DragValue, Sense, Stroke};
#[derive(Clone, Copy, PartialEq)] enum Tool { Select, Move, Scale, Rotate }
pub struct Stage3 { pub hud: bool, at: Vec3, yaw: f32, pitch: f32, dist: f32, sel: Option<u32>, tool: Tool, snap: f32, drag: Option<(usize, Part3, egui::Pos2)> }
impl Default for Stage3 { fn default() -> Self { Self { hud: false, at: Vec3::ZERO, yaw: 0.6, pitch: 0.5, dist: 28.0, sel: None, tool: Tool::Move, snap: 0.5, drag: None } } }
const AXES: [(Vec3, Color32); 3] = [(Vec3::X, Color32::from_rgb(230, 60, 60)), (Vec3::Y, Color32::from_rgb(70, 200, 70)), (Vec3::Z, Color32::from_rgb(70, 120, 255))];
impl Editor {
    /// Aims the 3D view for the documentation screenshots.
    pub(crate) fn stage3_view(&mut self, select: Option<ObjId>) { let sel = self.fr().parts.iter().find(|p| Some(p.obj) == select).map(|p| p.uid); self.s3 = Stage3 { sel, at: Vec3::new(0.0, 2.0, 0.0), yaw: 0.35, pitch: 0.38, dist: 25.0, ..Default::default() }; if let Some(o) = select { self.target = Target::Object(o); self.ptab = 0; } }
    pub(crate) fn delete3(&mut self) { if let Some(u) = self.s3.sel.take() { let parts = &mut self.fr().parts; let up = parts.iter().find(|p| p.uid == u).map_or(0, |p| p.parent); parts.retain(|p| p.uid != u); for p in parts.iter_mut().filter(|p| p.parent == u) { p.parent = up; } } }
    fn next3(&mut self) -> u32 { self.fr().parts.iter().map(|p| p.uid + 1).max().unwrap_or(1) }
    /// Copies the selected part together with everything attached to it.
    pub(crate) fn duplicate3(&mut self) {
        let Some(root) = self.s3.sel else { return }; let mut next = self.next3(); let family = family(&self.fr().parts, root); let Some(width) = self.fr().parts.iter().find(|p| p.uid == root).map(|p| p.size[0]) else { return };
        let copies: std::collections::HashMap<u32, u32> = family.iter().map(|u| { let n = next; next += 1; (*u, n) }).collect();
        let new: Vec<Part3> = self.fr().parts.iter().filter(|p| copies.contains_key(&p.uid)).map(|p| { let mut c = p.clone(); c.uid = copies[&p.uid]; c.parent = copies.get(&p.parent).copied().unwrap_or(p.parent); c.pos[0] += width; c }).collect();
        self.fr().parts.extend(new); self.s3.sel = copies.get(&root).copied();
    }
    /// Places a new 3D object of a kind in front of the view.
    pub(crate) fn insert3(&mut self, kind: &str) {
        if !self.app.frames[self.frame].three { self.app.add_frame3(); self.set_frame(self.app.frames.len() - 1); }
        self.s3.hud = false; self.tab = Tab::Stage;
        if kind == "model3d" { self.import3(); return; }
        // Parts share one object per kind, so the event sheet stays short.
        let name = crate::catalog::get(kind).name.trim_end_matches(" (3D)").to_string(); let obj = match self.app.objects.iter().find(|o| o.kind == kind && o.name.starts_with(&name)) { Some(o) => o.id, None => { let o = self.app.new_object(kind); let n = self.app.unique_name(&name); self.app.rename_object(o, &n); o } };
        let uid = self.next3(); let d = look::defaults(kind); let mut p = Part3 { uid, obj, name: format!("{name} {uid}"), ..d };
        if p.shape == TERRAIN { p.seed = uid; }
        p.pos[0] += self.s3.at.x.round(); p.pos[2] += self.s3.at.z.round(); self.fr().parts.push(p); self.s3.sel = Some(uid); self.target = Target::Object(obj); self.ptab = 0;
    }
    /// Adds an OBJ or GLB file to the project and places it.
    fn import3(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("3D models", &["obj", "glb"]).pick_file() else { return };
        let data = match std::fs::read(&path) { Ok(b) if b.len() <= 64 << 20 => std::sync::Arc::new(b), Ok(_) => { self.dlg.error = Some("The model is larger than 64 MB".into()); return } Err(e) => { self.dlg.error = Some(e.to_string()); return } };
        let a = match crate::model3d::load(&data) { Ok(a) => a, Err(e) => { self.dlg.error = Some(e); return } };
        let stem: String = path.file_stem().unwrap_or_default().to_string_lossy().replace('"', "'");
        self.app.models.push(SoundData { name: stem.clone(), data }); let model = self.app.models.len() as u32;
        let obj = self.app.new_object("part3"); let n = self.app.unique_name(&stem); self.app.rename_object(obj, &n);
        let uid = self.next3(); let size = (a.extent * (4.0 / a.extent.max_element())).max(Vec3::splat(0.05));
        let p = Part3 { uid, obj, name: n, shape: MODEL, model, size: size.to_array(), color: [255; 3], clip: u32::from(!a.clips.is_empty()), pos: [self.s3.at.x.round(), size.y / 2.0, self.s3.at.z.round()], ..Default::default() };
        self.fr().parts.push(p); self.s3.sel = Some(uid); self.target = Target::Object(obj);
    }
    pub(crate) fn stage3_ui(&mut self, ui: &mut egui::Ui) {
        let before = self.s3.sel.and_then(|u| self.app.frames[self.frame].parts.iter().find(|p| p.uid == u)).cloned();
        ui.horizontal_wrapped(|ui| { for (t, n) in [(Tool::Select, "Select"), (Tool::Move, "Move"), (Tool::Scale, "Scale"), (Tool::Rotate, "Rotate")] { ui.selectable_value(&mut self.s3.tool, t, n); } ui.label("Snap"); ui.add(DragValue::new(&mut self.s3.snap).range(0.0..=10.0).speed(0.1)); ui.separator(); if ui.button("+ 3D object…").on_hover_text("Shapes, characters, cameras, doors, water and the rest of the 3D extensions").clicked() { self.dlg.open_new("3D"); } if ui.button("Interface (2D)").on_hover_text("Place texts, counters and buttons over the 3D scene").clicked() { self.s3.hud = true; } });
        egui::SidePanel::right("explorer3").default_width(230.0).show_inside(ui, |ui| self.explorer3(ui));
        let (r, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag()); let ctx = ui.ctx().clone(); let aspect = r.width() / r.height().max(1.0); let (delta, scroll) = ctx.input(|i| (i.pointer.delta(), i.smooth_scroll_delta.y));
        let s = &mut self.s3; let turn = Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(-s.pitch); if resp.dragged_by(egui::PointerButton::Secondary) { s.yaw -= delta.x * 0.006; s.pitch = (s.pitch + delta.y * 0.006).clamp(-1.5, 1.5); } if resp.dragged_by(egui::PointerButton::Middle) { s.at += turn * Vec3::new(-delta.x, delta.y, 0.0) * s.dist * 0.0015; } if resp.hovered() { s.dist = (s.dist * (1.0 - scroll * 0.002)).clamp(1.0, 300.0); }
        if resp.hovered() && !ctx.wants_keyboard_input() { let k = |k: Key| ctx.input(|i| i.key_down(k) && !i.modifiers.ctrl) as i32 as f32; let v = Vec3::new(k(Key::D) - k(Key::A), k(Key::E) - k(Key::Q), k(Key::S) - k(Key::W)); if v != Vec3::ZERO { s.at += turn * v * s.dist * 0.012; ctx.request_repaint(); } }
        let cam = Cam::new(s.at + Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(-s.pitch) * Vec3::Z * s.dist, s.at); let to = |p: Vec3| cam.project(p, aspect).map(|q| r.min + vec2(q.0 * r.width(), q.1 * r.height()));
        let fr = &self.app.frames[self.frame]; let mut sc = Scene { cam, sky: fr.back, fog: 0.0, draws: vec![], lights: vec![], env: Env::default() }; for p in &fr.parts { if let Some(d) = self.app.object(p.obj) { look::add(&mut sc, &self.app, p, d, Default::default(), true); } } let parts = fr.parts.clone(); paint(ui, r, sc);
        let pt = ui.painter().with_clip_rect(r); let sel = parts.iter().find(|p| Some(p.uid) == self.s3.sel); let mut handles = vec![];
        if let Some(p) = sel { let (q, h) = (p.quat(), Vec3::from(p.size) / 2.0); let c = |i: usize| Vec3::from(p.pos) + q * (h * Vec3::new((i & 1) as f32 * 2.0 - 1.0, (i >> 1 & 1) as f32 * 2.0 - 1.0, (i >> 2) as f32 * 2.0 - 1.0)); for a in 0..8 { for b in [1, 2, 4] { if a & b == 0 { if let (Some(x), Some(y)) = (to(c(a)), to(c(a | b))) { pt.line_segment([x, y], Stroke::new(1.5_f32, ui::ACCENT)); } } } }
            if self.s3.tool != Tool::Select { for (k, (a, col)) in AXES.iter().enumerate() { let dir = if self.s3.tool == Tool::Move { *a } else { q * *a }; let len = h[k] + self.s3.dist * 0.09; let o = Vec3::from(p.pos); if let (Some(x), Some(y)) = (to(o), to(o + dir * len)) { pt.line_segment([x, y], Stroke::new(3.0_f32, *col)); if self.s3.tool == Tool::Scale { pt.rect_filled(egui::Rect::from_center_size(y, vec2(12.0, 12.0)), 1.0, *col); } else { pt.circle_filled(y, 7.0, *col); } handles.push((y, (y - x) / len)); } } } }
        let press = ctx.input(|i| i.pointer.press_origin()); if resp.drag_started_by(egui::PointerButton::Primary) { if let (Some(p), Some(o)) = (sel, press) { if let Some(k) = handles.iter().position(|h| h.0.distance(o) < 12.0) { self.s3.drag = Some((k, p.clone(), o)); } } }
        if let (Some((k, p0, o)), Some(m)) = (self.s3.drag.clone(), ctx.pointer_latest_pos()) { if let Some((_, u)) = handles.get(k) { let d = m - o; let mut v = d.dot(*u) / u.length_sq().max(1.0); let (sn, tool) = (self.s3.snap, self.s3.tool); if tool == Tool::Rotate { v = ((d.x - d.y) * 0.5 / 15.0).round() * 15.0; } else if sn > 0.0 { v = (v / sn).round() * sn; } if let Some(p) = self.fr().parts.iter_mut().find(|p| p.uid == p0.uid) { match tool { Tool::Move => p.pos[k] = p0.pos[k] + v, Tool::Scale => { let e = (p0.size[k] + v).max(0.1); p.size[k] = e; p.pos = (Vec3::from(p0.pos) + p0.quat() * AXES[k].0 * (e - p0.size[k]) / 2.0).to_array(); } _ => p.set_quat(p0.quat() * Quat::from_axis_angle(AXES[k].0, v.to_radians())) } } } }
        if !ctx.input(|i| i.pointer.any_down()) { self.s3.drag = None; }
        if resp.clicked() { if let Some(m) = resp.interact_pointer_pos() { let (o, d) = cam.ray((m.x - r.left()) / r.width(), (m.y - r.top()) / r.height(), aspect); let hit = parts.iter().filter_map(|p| p.ray(o, d).map(|t| (t, p))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1); self.s3.sel = hit.map(|p| p.uid); self.target = hit.map_or(Target::Frame, |p| Target::Object(p.obj)); } }
        pt.text(r.left_bottom() + vec2(8.0, -6.0), egui::Align2::LEFT_BOTTOM, "Right drag: turn · Middle drag: pan · Wheel: zoom · WASD/QE: move · Ctrl+D: duplicate · Del: delete", egui::FontId::proportional(12.0), Color32::WHITE);
        self.carry3(before);
    }
    /// Takes what is attached to a part along when it is moved or turned.
    fn carry3(&mut self, before: Option<Part3>) {
        let Some(old) = before else { return }; let parts = &mut self.app.frames[self.frame].parts;
        let Some(new) = parts.iter().find(|p| p.uid == old.uid).cloned() else { return }; if new.pos == old.pos && new.rot == old.rot { return; }
        let family = family(parts, old.uid); let turn = new.quat() * old.quat().inverse();
        for p in parts.iter_mut().filter(|p| p.uid != old.uid && family.contains(&p.uid)) { p.pos = (Vec3::from(new.pos) + turn * (Vec3::from(p.pos) - Vec3::from(old.pos))).to_array(); let q = turn * p.quat(); p.set_quat(q); }
    }
    fn explorer3(&mut self, ui: &mut egui::Ui) {
        ui::title(ui, "Explorer"); let l = tree(&self.fr().parts); let h = ui.available_height() * 0.45;
        egui::ScrollArea::vertical().id_salt("ex3").max_height(h).auto_shrink([false, false]).show(ui, |ui| for (u, o, n, depth) in l { ui.horizontal(|ui| { ui.add_space(depth as f32 * 14.0); if ui.selectable_label(self.s3.sel == Some(u), n).clicked() { self.s3.sel = Some(u); self.target = Target::Object(o); } }); });
        ui::title(ui, "Part"); let textures: Vec<(u32, String)> = self.app.objects.iter().filter_map(|o| Some((*o.anims.first()?.dirs.values().next()?.frames.first()?, o.name.clone()))).collect(); let s = self.s3.sel; let clips: Vec<String> = self.app.frames[self.frame].parts.iter().find(|p| Some(p.uid) == s && p.shape == MODEL).and_then(|p| crate::model3d::asset(&self.app.models.get((p.model as usize).checked_sub(1)?)?.data)).map_or_else(Vec::new, |a| a.clips.iter().map(|c| c.name.clone()).collect()); let f = self.frame; let mut own = None; let others: Vec<(u32, String)> = s.map_or_else(Vec::new, |u| { let family = family(&self.app.frames[f].parts, u); self.app.frames[f].parts.iter().filter(|p| !family.contains(&p.uid)).map(|p| (p.uid, p.name.clone())).collect() }); let Some(p) = self.app.frames[f].parts.iter_mut().find(|p| Some(p.uid) == s) else { ui.weak("Select a part, or add one from the toolbar."); return };
        egui::ScrollArea::vertical().id_salt("pp3").show(ui, |ui| { ui.text_edit_singleline(&mut p.name); for (n, v, st) in [("Position", &mut p.pos, 0.1), ("Rotation", &mut p.rot, 1.0), ("Size", &mut p.size, 0.1)] { ui.label(n); ui.horizontal(|ui| for x in v.iter_mut() { ui.add(DragValue::new(x).speed(st).max_decimals(2)); }); } p.size = p.size.map(|x| x.max(0.05));
            ui.horizontal(|ui| { ui.label("Color"); ui.color_edit_button_srgb(&mut p.color); }); if p.shape == TERRAIN { ui.add(egui::Slider::new(&mut p.seed, 0..=999).text("Terrain seed")); ui.add(egui::Slider::new(&mut p.hills, 0.5..=16.0).text("Hills")); }
            egui::ComboBox::from_label("Shape").selected_text(SHAPES[p.shape.min(SHAPES.len() - 1)]).show_ui(ui, |ui| for (i, n) in SHAPES.iter().enumerate().filter(|s| s.0 != MODEL) { ui.selectable_value(&mut p.shape, i, *n); });
            if p.shape == MODEL && !clips.is_empty() { egui::ComboBox::from_label("Animation").selected_text((p.clip as usize).checked_sub(1).and_then(|k| clips.get(k)).map_or("None", |c| c.as_str())).show_ui(ui, |ui| { ui.selectable_value(&mut p.clip, 0, "None"); for (k, n) in clips.iter().enumerate() { ui.selectable_value(&mut p.clip, k as u32 + 1, n); } }); ui.add(egui::Slider::new(&mut p.speed, 0.0..=4.0).text("Speed")); } egui::ComboBox::from_label("Material").selected_text(MATERIALS[p.material.min(MATERIALS.len() - 1)]).show_ui(ui, |ui| for (i, n) in MATERIALS.iter().enumerate() { ui.selectable_value(&mut p.material, i, *n); });
            egui::ComboBox::from_label("Texture").selected_text(textures.iter().find(|t| t.0 == p.texture).map_or("None", |t| &t.1)).show_ui(ui, |ui| { ui.selectable_value(&mut p.texture, 0, "None"); for (id, n) in &textures { ui.selectable_value(&mut p.texture, *id, n); } });
            if p.texture != 0 { ui.add(egui::Slider::new(&mut p.tile, 0.25..=32.0).logarithmic(true).text("Texture size (m)")); }
            let mut t = (1.0 - p.alpha) * 100.0; if ui.add(egui::Slider::new(&mut t, 0.0..=100.0).text("Transparency")).changed() { p.alpha = 1.0 - t / 100.0; } ui.add(egui::Slider::new(&mut p.bounce, 0.0..=1.0).text("Bounce")); ui.checkbox(&mut p.anchored, "Anchored").on_hover_text("Off: it falls and can be pushed"); ui.checkbox(&mut p.solid, "Solid");
            egui::ComboBox::from_label("Attached to").selected_text(others.iter().find(|o| o.0 == p.parent).map_or("Nothing", |o| &o.1)).show_ui(ui, |ui| { ui.selectable_value(&mut p.parent, 0, "Nothing"); for (u, n) in &others { ui.selectable_value(&mut p.parent, *u, n); } }).response.on_hover_text("A child moves and turns with its parent, as if glued to it");
            if ui.button("Use its own object in events").on_hover_text("Separates this part so events can refer only to it").clicked() { own = Some((p.uid, p.obj, p.name.clone())); } });
        if let Some((u, o, n)) = own { if let Some(k) = self.app.clone_object(o) { let n = self.app.unique_name(&n); self.app.rename_object(k, &n); if let Some(p) = self.fr().parts.iter_mut().find(|p| p.uid == u) { p.obj = k; } self.target = Target::Object(k); self.status = format!("Events can now use “{n}”"); } }
    }
}
/// A part and everything attached to it, directly or through other children.
fn family(parts: &[Part3], root: u32) -> Vec<u32> { let mut v = vec![root]; let mut k = 0; while k < v.len() { let up = v[k]; for p in parts { if p.parent == up && !v.contains(&p.uid) { v.push(p.uid); } } k += 1; } v }
/// Parts in the order of the explorer: children under their parent, with their depth.
fn tree(parts: &[Part3]) -> Vec<(u32, u32, String, usize)> {
    fn add(parts: &[Part3], p: &Part3, depth: usize, out: &mut Vec<(u32, u32, String, usize)>) { if out.iter().any(|o| o.0 == p.uid) { return; } out.push((p.uid, p.obj, p.name.clone(), depth)); for c in parts.iter().filter(|c| c.parent == p.uid) { add(parts, c, depth + 1, out); } }
    let mut out = vec![]; for p in parts.iter().filter(|p| !parts.iter().any(|q| q.uid == p.parent)) { add(parts, p, 0, &mut out); } for p in parts { add(parts, p, 0, &mut out); } out
}
