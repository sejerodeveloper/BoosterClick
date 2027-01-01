//! Popup windows, toasts, dialogues, inventory, wallpaper and effects.
use super::{events::CItem, *};

/// Screen effects in progress.
#[derive(Default)]
pub(crate) struct Fx { shake: (f64, f64, f64), flash: ([u8; 3], f64, f64), tint: Option<([u8; 3], u8)> }

pub(super) type Zone = (f64, f64, f64, f64);
struct PopLayout { frame: Zone, title_h: f64, body_h: f64, buttons: Vec<Zone> }
const WHITE: [u8; 3] = [255; 3];

fn inside(z: Zone, x: f64, y: f64) -> bool { x >= z.0 && y >= z.1 && x < z.0 + z.2 && y < z.1 + z.3 }
pub(super) fn style<'a>(size: f64, color: [u8; 3], bold: bool, h: i32, v: i32) -> TextStyle<'a> { TextStyle { font: "", size, bold, italic: false, color, h, v } }
/// "Name: text" → (name, text).
fn split_line(s: &str) -> (&str, &str) { match s.split_once(':') { Some((n, t)) if n.chars().count() <= 32 => (n.trim(), t.trim_start()), _ => ("", s) } }
fn parse_items(l: &[String]) -> BTreeMap<String, Val> {
    l.iter().filter_map(|s| { let (n, q) = s.split_once('=').unwrap_or((s, "1")); let n = n.trim(); (!n.is_empty()).then(|| (n.to_string(), Val::I(q.trim().parse().unwrap_or(1)))) }).filter(|x| x.1.i() > 0).collect()
}

impl Rt {
    pub(crate) fn init_extra(&mut self, d: &ObjectDef, t: &mut Inst) {
        let e = &mut t.ext;
        match d.kind.as_str() {
            "popwin" => { e.group = d.text("title"); e.text = d.text("text"); e.lines = d.list("buttons"); e.on = d.flag("start"); e.mode = d.num("mode") as i32; e.idx[0] = d.num("icon") as i32; }
            "dialogue" => { e.lines = d.list("lines"); e.rate = d.num("speed"); e.on = d.flag("start") && !e.lines.is_empty(); }
            "inventory" => e.map = parse_items(&d.list("items")),
            "wallpaper" => self.wall.keep |= d.flag("keep"),
            _ => self.init_pack(d, t),
        }
    }

    pub(super) fn live(&self, kind: &str) -> Vec<usize> { (0..self.insts.len()).filter(|i| { let t = &self.insts[*i]; t.alive && !t.dying && t.kind.id == kind && t.ext.on }).collect() }

    pub fn add_toast(&mut self, text: String, ms: f64) { if self.toasts.len() >= 6 { self.toasts.remove(0); } self.toasts.push((text, ms.clamp(200.0, 600_000.0))); }

    fn pop_layout(&mut self, i: usize) -> PopLayout {
        let d = self.def(i); let (cw, ch) = (self.canvas.w as f64, self.canvas.h as f64);
        let size = d.num("size").clamp(8.0, 64.0); let w = d.num("w").clamp(120.0, 4096.0).min(cw - 8.0).max(80.0);
        let st = style(size, WHITE, false, 0, 0); let lh = self.fonts.line_h(&st);
        let text = self.insts[i].ext.text.clone(); let n = self.insts[i].ext.lines.len();
        let title_h = lh + 10.0;
        let body_h = self.fonts.wrap(&text, w - 28.0, &st).len() as f64 * lh + 24.0;
        let row_h = if n == 0 { 0.0 } else { lh + 22.0 };
        let h = title_h + body_h + row_h;
        let m = 12.0;
        let (x, y) = match d.num("position") as i32 { 1 => ((cw - w) / 2.0, m), 2 => ((cw - w) / 2.0, ch - h - m), 3 => (cw - w - m, m), 4 => (cw - w - m, ch - h - m), _ => ((cw - w) / 2.0, (ch - h) / 2.0) };
        let (x, y) = (x.max(0.0).floor(), y.max(0.0).floor());
        let bw = ((w - 16.0) / n.max(1) as f64 - 8.0).min(130.0);
        let total = n as f64 * (bw + 8.0) - 8.0;
        let buttons = (0..n).map(|k| (x + w - 12.0 - total + k as f64 * (bw + 8.0), y + title_h + body_h, bw, lh + 12.0)).collect();
        PopLayout { frame: (x, y, w, h), title_h, body_h, buttons }
    }

    fn press_button(&mut self, i: usize, k: usize) {
        self.insts[i].ext.sel = k as i32 + 1; self.insts[i].ext.key = self.insts[i].ext.lines.get(k).cloned().unwrap_or_default(); self.insts[i].ext.on = false;
        self.fire_inst(i, "button", Val::I(0)); self.fire_inst(i, "buttonn", Val::I(k as i32 + 1)); self.fire_inst(i, "closed", Val::I(0));
    }
    fn open_popup(&mut self, i: usize) { let e = &mut self.insts[i].ext; e.on = true; e.acc = 0.0; e.sel = 0; e.key.clear(); e.status = 0; e.dialog = None; }
    fn close_popup(&mut self, i: usize) { if self.insts[i].ext.on { self.insts[i].ext.on = false; self.insts[i].ext.dialog = None; self.fire_inst(i, "closed", Val::I(0)); } }

    /// Windows outside the game: answers them and opens system boxes. True if one of them pauses the game.
    fn outside_popups(&mut self, pops: &[usize]) -> bool {
        let mut paused = false;
        for &i in pops {
            if !self.insts[i].ext.on || self.insts[i].ext.mode == 0 { continue; }
            if self.insts[i].ext.mode == 2 {
                if let Some(Ok(k)) = self.insts[i].ext.dialog.as_ref().map(|r| r.try_recv()) { self.insts[i].ext.status = k as i32 + 1; self.insts[i].ext.dialog = None; }
                else if self.insts[i].ext.dialog.is_none() && self.insts[i].ext.status == 0 && !self.headless { let e = &self.insts[i].ext; let r = message_box(e.group.clone(), e.text.clone(), &e.lines, e.idx[0]); self.insts[i].ext.dialog = Some(r); }
            }
            let answer = std::mem::take(&mut self.insts[i].ext.status);
            if answer > 0 { self.press_button(i, answer as usize - 1); } else if answer < 0 { self.close_popup(i); } else { paused |= self.def(i).flag("pause"); }
        }
        paused
    }
    /// Popups shown in their own window: index, identifier, title, message, buttons and icon.
    pub fn popup_windows(&self) -> Vec<PopWindow> { self.live("popwin").into_iter().filter(|i| self.insts[*i].ext.mode == 1).map(|i| { let t = &self.insts[i]; let d = self.def(i); PopWindow { inst: i, id: t.fixed, title: t.ext.group.clone(), text: t.ext.text.clone(), buttons: t.ext.lines.clone(), icon: t.ext.idx[0], width: d.num("w").clamp(220.0, 1200.0) as f32, size: d.num("size").clamp(8.0, 64.0) as f32, back: d.color("back"), color: d.color("color"), accent: d.color("accent") } }).collect() }
    /// The player chose button `k` (from 0) of a popup, or closed it with `None`.
    pub fn popup_answer(&mut self, i: usize, k: Option<usize>) { if let Some(t) = self.insts.get_mut(i) { if t.alive && t.kind.id == "popwin" && t.ext.on { t.ext.status = k.map_or(-1, |k| k as i32 + 1); } } }

    fn dialog_show(&mut self, i: usize, line: usize) { let e = &mut self.insts[i].ext; e.on = line < e.lines.len(); e.sel = line as i32; e.val = 0.0; e.fired = false; }
    fn dialog_next(&mut self, i: usize) {
        if !self.insts[i].ext.on { return; }
        let next = self.insts[i].ext.sel as usize + 1;
        if next >= self.insts[i].ext.lines.len() { self.insts[i].ext.on = false; self.fire_inst(i, "finished", Val::I(0)); } else { self.dialog_show(i, next); }
    }
    fn dialog_len(&self, i: usize) -> f64 { let e = &self.insts[i].ext; e.lines.get(e.sel as usize).map_or(0, |l| split_line(l).1.chars().count()) as f64 }

    /// Handles toasts, windows and dialogues before events. Returns true if the game is paused.
    pub(crate) fn overlays(&mut self) -> bool {
        let dt = self.dt;
        self.toasts.iter_mut().for_each(|t| t.1 -= dt); self.toasts.retain(|t| t.1 > 0.0);
        if self.fx.shake.1 > 0.0 { self.fx.shake.1 -= dt; } if self.fx.flash.1 > 0.0 { self.fx.flash.1 -= dt; }

        let pops = self.live("popwin");
        for &i in &pops {
            let limit = self.def(i).num("autoclose");
            if limit > 0.0 { self.insts[i].ext.acc += dt; if self.insts[i].ext.acc >= limit { self.close_popup(i); } }
        }
        let outside = self.outside_popups(&pops);
        // Only the last window opened receives mouse and keyboard input.
        if let Some(&i) = pops.iter().rfind(|i| self.insts[**i].ext.mode == 0) {
            if self.insts[i].ext.on {
                let l = self.pop_layout(i); let (mx, my) = (self.input.mx, self.input.my);
                let click = self.input.clicks.iter().any(|c| c.0 == 0);
                let mut choice = if click { l.buttons.iter().position(|b| inside(*b, mx, my)) } else { None };
                let n = l.buttons.len();
                let modal = self.def(i).flag("pause");
                if choice.is_none() && modal && n > 0 { if self.input.pressed.iter().any(|k| k == "Enter") { choice = Some(0); } else if self.input.pressed.iter().any(|k| k == "Escape") { choice = Some(n - 1); } }
                if modal || (click && inside(l.frame, mx, my)) { self.input.clicks.clear(); }
                if modal { self.input.pressed.clear(); }
                if let Some(k) = choice { self.press_button(i, k); }
                if modal { return true; }
            }
        }
        if outside { return true; }

        let mut paused = false;
        for i in self.live("dialogue") {
            let len = self.dialog_len(i); let rate = self.insts[i].ext.rate;
            let e = &mut self.insts[i].ext;
            e.val = if rate <= 0.0 { len } else { (e.val + rate * dt / 1000.0).min(len) };
            let d = self.def(i);
            if d.flag("advance") {
                let click = self.input.clicks.iter().any(|c| c.0 == 0);
                let key = self.input.pressed.iter().any(|k| k == "Space" || k == "Enter");
                if click || key {
                    if self.insts[i].ext.val < len { self.insts[i].ext.val = len; } else { self.dialog_next(i); }
                    self.input.clicks.retain(|c| c.0 != 0); self.input.pressed.retain(|k| k != "Space" && k != "Enter");
                }
            }
            if self.insts[i].ext.on && !self.insts[i].ext.fired && self.insts[i].ext.val >= self.dialog_len(i) { self.insts[i].ext.fired = true; self.fire_inst(i, "lineshown", Val::I(0)); }
            paused |= d.flag("pause") && self.insts[i].ext.on;
        }
        paused
    }

    pub(super) fn panel(&mut self, z: Zone, fill: [u8; 3], alpha: u8, border: Option<[u8; 3]>) {
        let (x, y, w, h) = (z.0 as i32, z.1 as i32, z.2 as i32, z.3 as i32); let p = Paint::default();
        self.canvas.rect(x, y, x + w, y + h, [fill[0], fill[1], fill[2], alpha], &p);
        if let Some(c) = border { let c = [c[0], c[1], c[2], 255]; self.canvas.rect(x, y, x + w, y + 1, c, &p); self.canvas.rect(x, y + h - 1, x + w, y + h, c, &p); self.canvas.rect(x, y, x + 1, y + h, c, &p); self.canvas.rect(x + w - 1, y, x + w, y + h, c, &p); }
    }
    pub(super) fn label(&mut self, t: &str, z: Zone, s: &TextStyle) {
        if z.2 < 1.0 || z.3 < 1.0 || t.is_empty() { return; }
        let mut im = Image::new((z.2 as u32).clamp(1, 4096), (z.3 as u32).clamp(1, 4096));
        self.fonts.draw(&mut im, t, 0.0, 0.0, z.2, z.3, s);
        self.canvas.image(&im, z.0.floor(), z.1.floor(), 1.0, 1.0, 0.0, false, &Paint::default());
    }

    /// Draws the effects and then whatever goes on top of the game.
    pub(crate) fn draw_overlays(&mut self) {
        let (cw, ch) = (self.canvas.w, self.canvas.h);
        if let Some((c, a)) = self.fx.tint { self.panel((0.0, 0.0, cw as f64, ch as f64), c, a, None); }
        let (c, left, total) = self.fx.flash;
        if left > 0.0 { self.panel((0.0, 0.0, cw as f64, ch as f64), c, (255.0 * (left / total.max(1.0)).clamp(0.0, 1.0)) as u8, None); }
        let (amp, left, total) = self.fx.shake;
        if left > 0.0 {
            let k = amp * (left / total.max(1.0)).clamp(0.0, 1.0);
            let (dx, dy) = (((self.timer * 0.11).sin() * k).round() as i32, ((self.timer * 0.17).cos() * k).round() as i32);
            if (dx, dy) != (0, 0) {
                let old = self.canvas.px.clone();
                for y in 0..ch { for x in 0..cw { let (u, v) = ((x + dx).clamp(0, cw - 1), (y + dy).clamp(0, ch - 1)); let (a, b) = (((y * cw + x) * 4) as usize, ((v * cw + u) * 4) as usize); self.canvas.px[a..a + 4].copy_from_slice(&old[b..b + 4]); } }
            }
        }

        self.draw_packs();
        for i in self.live("dialogue") {
            let d = self.def(i); let size = d.num("size").clamp(8.0, 64.0); let h = d.num("h").clamp(48.0, 2000.0).min(ch as f64 - 8.0);
            let y = match d.num("position") as i32 { 1 => 8.0, 2 => (ch as f64 - h) / 2.0, _ => ch as f64 - h - 8.0 };
            let z = (8.0, y, cw as f64 - 16.0, h);
            let (back, color, accent) = (d.color("back"), d.color("color"), d.color("accent"));
            self.panel(z, back, 235, Some(accent));
            let e = &self.insts[i].ext; let line = e.lines.get(e.sel as usize).cloned().unwrap_or_default(); let shown = e.val as usize; let full = self.dialog_len(i);
            let (name, text) = split_line(&line);
            let mut top = y + 10.0;
            if !name.is_empty() { let s = style(size, accent, true, 0, 0); let lh = self.fonts.line_h(&s); self.label(name, (z.0 + 14.0, top, z.2 - 28.0, lh), &s); top += lh + 2.0; }
            let part: String = text.chars().take(shown).collect();
            self.label(&part, (z.0 + 14.0, top, z.2 - 28.0, y + h - top - 8.0), &style(size, color, false, 0, 0));
            if d.flag("advance") && shown as f64 >= full { self.panel((z.0 + z.2 - 22.0, y + h - 18.0, 10.0, 10.0), accent, 255, None); }
        }

        for i in self.live("popwin") {
            if self.insts[i].ext.mode != 0 { continue; }
            let d = self.def(i); let l = self.pop_layout(i); let (x, y, w, h) = l.frame;
            let size = d.num("size").clamp(8.0, 64.0); let (back, color, accent) = (d.color("back"), d.color("color"), d.color("accent"));
            if d.flag("dim") { self.panel((0.0, 0.0, cw as f64, ch as f64), [0; 3], 110, None); }
            self.panel((x + 5.0, y + 5.0, w, h), [0; 3], 70, None);
            self.panel(l.frame, back, 255, Some(accent));
            self.panel((x, y, w, l.title_h), accent, 255, None);
            let title = self.insts[i].ext.group.clone(); let text = self.insts[i].ext.text.clone(); let names = self.insts[i].ext.lines.clone();
            self.label(&title, (x + 10.0, y, w - 20.0, l.title_h), &style(size, WHITE, true, 0, 1));
            self.label(&text, (x + 14.0, y + l.title_h + 12.0, w - 28.0, l.body_h - 12.0), &style(size, color, false, 0, 0));
            for (b, n) in l.buttons.iter().zip(&names) {
                let hot = inside(*b, self.input.mx, self.input.my);
                self.panel(*b, if hot { [229, 241, 251] } else { [225, 225, 225] }, 255, Some(if hot { [0, 120, 215] } else { [150, 150, 150] }));
                self.label(n, *b, &style(size, [20, 20, 20], false, 1, 1));
            }
        }

        let mut y = 12.0;
        let toasts: Vec<(String, f64)> = self.toasts.clone();
        for (t, left) in toasts {
            let w = 280f64.min(cw as f64 - 16.0); let s = style(15.0, WHITE, false, 0, 0);
            let h = self.fonts.wrap(&t, w - 28.0, &s).len() as f64 * self.fonts.line_h(&s) + 18.0;
            let z = (cw as f64 - w - 12.0, y, w, h);
            let a = (left / 300.0).clamp(0.0, 1.0);
            self.panel(z, [40, 44, 52], (230.0 * a) as u8, None);
            self.panel((z.0, z.1, 4.0, h), [80, 160, 255], (255.0 * a) as u8, None);
            if a > 0.5 { self.label(&t, (z.0 + 14.0, y + 9.0, w - 28.0, h - 12.0), &s); }
            y += h + 8.0;
        }
    }

    pub(crate) fn act_screen(&mut self, p: &[super::events::CP], id: &str) {
        match id {
            "toast" => { let (t, ms) = (self.st(p, 0), self.num(p, 1)); self.add_toast(t, ms); }
            "shake" => { let (a, ms) = (self.num(p, 0).clamp(0.0, 100.0), self.num(p, 1).max(0.0)); self.fx.shake = (a, ms, ms); }
            "flashscreen" => { let (c, ms) = (rgb(self.int(p, 0)), self.num(p, 1).max(0.0)); self.fx.flash = (c, ms, ms); }
            "tint" => { let (c, a) = (rgb(self.int(p, 0)), self.int(p, 1).clamp(0, 255) as u8); self.fx.tint = Some((c, a)); }
            "untint" => self.fx.tint = None,
            "clearbackimg" => self.backs.retain(|b| !b.scene),
            "setbackimg" => {
                let (file, mode) = (self.st(p, 0), self.int(p, 1));
                match Image::from_file(&self.path(&file)) {
                    Ok(im) => {
                        self.backs.retain(|b| !b.scene);
                        let (iw, ih) = (im.w as f64, im.h as f64); let (fw, fh) = (self.fw, self.fh); let img = Arc::new(im);
                        let spots: Vec<(f64, f64, f64, f64)> = match mode {
                            1 => { let (nx, ny) = (((fw / iw).ceil() as usize).clamp(1, 256), ((fh / ih).ceil() as usize).clamp(1, 256)); (0..ny).flat_map(|y| (0..nx).map(move |x| (x as f64 * iw, y as f64 * ih, 1.0, 1.0))).collect() }
                            2 => vec![(((fw - iw) / 2.0).floor(), ((fh - ih) / 2.0).floor(), 1.0, 1.0)],
                            _ => vec![(0.0, 0.0, fw / iw, fh / ih)],
                        };
                        for (k, (x, y, sx, sy)) in spots.into_iter().enumerate() { self.backs.insert(k, Back { img: img.clone(), x, y, sx, sy, angle: 0.0, layer: 0, obstacle: Obstacle::None, ink: Ink::Normal, blend: 0, rgb: [255; 3], shader: Shader::None, sp: 0.5, fine: false, created: false, scene: true }); }
                    }
                    Err(e) => self.log.push(format!("Frame background: {e}")),
                }
            }
            _ => {}
        }
    }

    fn wall_result(&mut self, i: usize, r: Result<(), String>) {
        match r { Ok(()) => { self.insts[i].ext.err.clear(); self.fire_inst(i, "done", Val::I(0)); } Err(e) => self.fail(i, Err(e)) }
    }

    pub(crate) fn act_extra(&mut self, i: usize, kid: &str, a: &CItem) -> bool {
        let p = &a.p;
        match (kid, a.id.as_str()) {
            ("popwin", "open") => self.open_popup(i),
            ("popwin", "openwith") => { let (t, m) = (self.st(p, 0), self.st(p, 1)); self.insts[i].ext.group = t; self.insts[i].ext.text = m; self.open_popup(i); }
            ("popwin", "close") => self.close_popup(i),
            ("popwin", "setmode") => self.insts[i].ext.mode = self.int(p, 0).clamp(0, 2),
            ("popwin", "seticon") => self.insts[i].ext.idx[0] = self.int(p, 0).clamp(0, 3),
            ("popwin", "settitle") => { let s = self.st(p, 0); self.insts[i].ext.group = s; }
            ("popwin", "settext") => { let s = self.st(p, 0); self.insts[i].ext.text = s; }
            ("popwin", "addbutton") => { let s = self.st(p, 0); if self.insts[i].ext.lines.len() < 6 { self.insts[i].ext.lines.push(s); } }
            ("popwin", "clearbuttons") => self.insts[i].ext.lines.clear(),
            ("popwin", "toast") => { let (t, ms) = (self.st(p, 0), self.num(p, 1)); self.add_toast(t, ms); }

            ("wallpaper", "setfile") => { let f = self.st(p, 0); let f = self.path(&f); let s = self.def(i).num("style") as i32; let r = self.wall.set_file(&f, s); self.wall_result(i, r); }
            ("wallpaper", "setimage") => { let d = self.def(i); let r = match self.app.images.get(&d.img("image")).cloned() { Some(im) => self.wall.set_image(&im, d.num("style") as i32), None => Err("The object has no image of its own".into()) }; self.wall_result(i, r); }
            ("wallpaper", "setscreen") => { let mut im = Image::new(self.canvas.w as u32, self.canvas.h as u32); im.px.copy_from_slice(&self.canvas.px); im.px.chunks_exact_mut(4).for_each(|p| p[3] = 255); let s = self.def(i).num("style") as i32; let r = self.wall.set_image(&im, s); self.wall_result(i, r); }
            ("wallpaper", "setcolor") => { let c = rgb(self.int(p, 0)); let im = Image::filled(64, 64, [c[0], c[1], c[2], 255]); let r = self.wall.set_image(&im, 2); self.wall_result(i, r); }
            ("wallpaper", "restore") => { let r = self.wall.restore(); self.fail(i, r); }

            ("dialogue", "startdialog") => self.dialog_show(i, 0),
            ("dialogue", "startat") => { let n = self.int(p, 0).max(1) as usize - 1; self.dialog_show(i, n); }
            ("dialogue", "say") => { let line = format!("{}: {}", self.st(p, 0), self.st(p, 1)); let e = &mut self.insts[i].ext; let open = e.on; e.lines.push(line); if !open { let n = e.lines.len() - 1; self.dialog_show(i, n); } }
            ("dialogue", "next") => self.dialog_next(i),
            ("dialogue", "close") => self.insts[i].ext.on = false,
            ("dialogue", "clearlines") => { let e = &mut self.insts[i].ext; e.lines.clear(); e.on = false; e.sel = 0; }
            ("dialogue", "setspeed") => { let v = self.num(p, 0).clamp(0.0, 10_000.0); self.insts[i].ext.rate = v; }

            ("inventory", "add" | "remove" | "setqty") => {
                let (n, q) = (self.st(p, 0), self.int(p, 1)); if n.is_empty() { return true; }
                let m = &mut self.insts[i].ext.map; let old = m.get(&n).map_or(0, |v| v.i());
                let new = match a.id.as_str() { "add" => old.saturating_add(q), "remove" => old.saturating_sub(q), _ => q }.max(0);
                if new == old { return true; }
                if new == 0 { m.remove(&n); } else { m.insert(n, Val::I(new)); }
                self.fire_inst(i, "changed", Val::I(0));
            }
            ("inventory", "clear") => if !self.insts[i].ext.map.is_empty() { self.insts[i].ext.map.clear(); self.fire_inst(i, "changed", Val::I(0)); },
            ("inventory", "save") => { let f = self.st(p, 0); let r = if f.trim().is_empty() { Err("Missing file name".into()) } else { let m: BTreeMap<&String, i32> = self.insts[i].ext.map.iter().map(|(k, v)| (k, v.i())).collect(); serde_json::to_vec_pretty(&m).map_err(|e| e.to_string()).and_then(|b| std::fs::write(self.path(&f), b).map_err(|e| e.to_string())) }; self.fail(i, r); }
            ("inventory", "load") => { let f = self.st(p, 0); match std::fs::read(self.path(&f)).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<BTreeMap<String, i32>>(&b).map_err(|e| e.to_string())) { Ok(m) => { self.insts[i].ext.map = m.into_iter().filter(|x| x.1 > 0).map(|(k, v)| (k, Val::I(v))).collect(); self.fire_inst(i, "changed", Val::I(0)); } Err(e) => self.fail(i, Err(e)) } }
            _ => return self.act_pack(i, kid, a) || self.act3(i, a),
        }
        true
    }

    pub(crate) fn test_extra(&mut self, i: usize, c: &CItem) -> Option<bool> {
        let p = &c.p; let kid = self.insts[i].kind.id;
        Some(match (kid, c.id.as_str()) {
            ("popwin" | "dialogue", "isopen") => self.insts[i].ext.on,
            ("dialogue", "cmpline") => { let v = Val::I(self.insts[i].ext.sel + 1); self.cmp(p, 0, &v) }
            ("inventory", "has") => { let (n, q) = (self.st(p, 0), self.int(p, 1)); self.insts[i].ext.map.get(&n).map_or(0, |v| v.i()) >= q }
            ("inventory", "empty") => self.insts[i].ext.map.is_empty(),
            _ => return self.test_pack(i, c).or_else(|| self.test3(i, c)),
        })
    }

    pub(crate) fn expr_extra(&mut self, i: usize, kid: &str, n: &str, a: &[Val]) -> Option<Val> {
        let s = |k: usize| a.get(k).map_or(String::new(), |v| v.s());
        if let Some(v) = self.expr3(i, n) { return Some(v); }
        let e = &self.insts[i].ext;
        let line = || e.lines.get(e.sel as usize).map_or("", |l| l.as_str());
        Some(match (kid, n) {
            ("popwin", "PopButton") => Val::I(e.sel), ("popwin", "PopButtonText$") => Val::S(e.key.clone()), ("popwin", "PopTitle$") => Val::S(e.group.clone()), ("popwin", "PopText$") => Val::S(e.text.clone()),
            ("wallpaper", "WallpaperFile$") => Val::S(self.wall.current()), ("wallpaper", "WallError$") => Val::S(e.err.clone()),
            ("dialogue", "DialogLine") => Val::I(e.sel + 1), ("dialogue", "DialogCount") => Val::I(e.lines.len() as i32), ("dialogue", "DialogName$") => Val::S(split_line(line()).0.into()), ("dialogue", "DialogText$") => Val::S(split_line(line()).1.into()),
            ("inventory", "ItemQty") => Val::I(e.map.get(&s(0)).map_or(0, |v| v.i())), ("inventory", "ItemCount") => Val::I(e.map.len() as i32), ("inventory", "ItemName$") => Val::S(a.first().map(|v| v.i()).filter(|k| *k > 0).and_then(|k| e.map.keys().nth(k as usize - 1)).cloned().unwrap_or_default()),
            _ => return self.expr_pack(i, n, a),
        })
    }
}

pub struct PopWindow { pub inst: usize, pub id: i32, pub title: String, pub text: String, pub buttons: Vec<String>, pub icon: i32, pub width: f32, pub size: f32, pub back: [u8; 3], pub color: [u8; 3], pub accent: [u8; 3] }
/// Message box of the operating system, in its own thread. Sends back the chosen button (from 0).
/// System boxes have fixed button sets, so at most three buttons are offered.
fn message_box(title: String, text: String, buttons: &[String], icon: i32) -> std::sync::mpsc::Receiver<usize> {
    use rfd::{MessageButtons as B, MessageDialog, MessageDialogResult as R, MessageLevel as L};
    let n = buttons.len().clamp(1, 3);
    let yes = buttons.first().is_some_and(|b| ["yes", "si", "sí"].contains(&b.to_lowercase().as_str()));
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let kind = match n { 1 => B::Ok, 2 if yes => B::YesNo, 2 => B::OkCancel, _ => B::YesNoCancel };
        let level = match icon { 1 => L::Warning, 2 => L::Error, _ => L::Info };
        let k = match MessageDialog::new().set_title(title).set_description(text).set_buttons(kind).set_level(level).show() { R::Yes | R::Ok => 0, R::No => 1, _ => n - 1 };
        let _ = tx.send(k);
    });
    rx
}
