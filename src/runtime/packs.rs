//! Ready-made extensions for games: meters, quests, weather, dice, turns, spawning and camera.
use super::{events::CItem, exprs::read_text, extras::Zone, *};
use crate::expr::noise;

fn weighted(items: &[String]) -> Vec<(String, f64)> { items.iter().filter_map(|s| { let (n, w) = s.split_once('=').unwrap_or((s, "1")); let w = w.trim().parse::<f64>().unwrap_or(1.0); (!n.trim().is_empty() && w > 0.0 && w.is_finite()).then(|| (n.trim().to_string(), w)) }).collect() }
fn need(x: f64, base: f64, growth: f64) -> f64 { (base * (1.0 + growth / 100.0).powf(x - 1.0)).round().clamp(1.0, 1e12) }

impl Rt {
    pub(crate) fn init_pack(&mut self, d: &ObjectDef, t: &mut Inst) {
        let e = &mut t.ext;
        match d.kind.as_str() {
            "healthbar" => { e.max = d.num("max").max(1.0); e.val = d.num("start").clamp(0.0, e.max); }
            "experience" => { e.sel = 1; e.max = need(1.0, d.num("base"), d.num("growth")); }
            "cooldown" => e.max = d.num("ms").max(0.0),
            "combometer" => e.max = d.num("ms").max(1.0),
            "quests" => { e.lines = d.list("quests"); e.on = d.flag("show"); }
            "achievements" => { e.file = d.text("file"); e.lines = if e.file.is_empty() { vec![] } else { read_text(&self.path(&e.file)).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default() }; }
            "daynight" => { e.val = d.num("start").rem_euclid(24.0); e.on = true; }
            "weather" => { e.on = d.flag("start"); e.val = d.num("amount"); e.spd = d.num("wind"); e.mode = d.num("kind") as i32; }
            "turns" => { e.lines = d.list("players"); e.idx[0] = 1; }
            "loot" => e.lines = d.list("items"),
            "spawner" => e.max = d.num("ms").max(20.0),
            "camera" => e.rate = d.num("smooth").clamp(0.0, 99.0),
            _ => self.init_data(d, t),
        }
    }

    pub(crate) fn update_packs(&mut self) {
        let dt = self.dt;
        for i in 0..self.insts.len() {
            if !self.insts[i].alive || self.insts[i].dying { continue; }
            match self.insts[i].kind.id {
                "cooldown" => { let e = &mut self.insts[i].ext; if e.on { e.val -= dt; if e.val <= 0.0 { e.val = 0.0; e.on = false; self.fire_inst(i, "p_ready", Val::I(0)); } } }
                "combometer" => { let e = &mut self.insts[i].ext; if e.sel > 0 { e.val -= dt; if e.val <= 0.0 { e.sel = 0; self.fire_inst(i, "p_broken", Val::I(0)); } } }
                "daynight" => {
                    let len = self.def(i).num("length").max(1.0) * 1000.0; let e = &mut self.insts[i].ext; if !e.on { continue; }
                    let old = e.val; e.val = (old + dt * 24.0 / len).rem_euclid(24.0); let now = e.val;
                    let passed = |h: f64| if now >= old { old < h && now >= h } else { old < h || now >= h };
                    if passed(6.0) { self.fire_inst(i, "p_dawn", Val::I(0)); } if passed(18.0) { self.fire_inst(i, "p_dusk", Val::I(0)); }
                }
                "spawner" => {
                    let e = &mut self.insts[i].ext; if !e.on { continue; }
                    e.acc += dt; if e.acc < e.max { continue; } e.acc = 0.0;
                    let (o, jitter) = (e.idx[0] as ObjId, self.def(i).num("spread")); let t = &self.insts[i]; let (x, y, l) = (t.x, t.y, t.layer);
                    let (dx, dy) = ((rnd(&mut self.rng) - 0.5) * jitter, (rnd(&mut self.rng) - 0.5) * jitter);
                    if self.create(o, x + dx, y + dy, l).is_some() { self.insts[i].ext.sel += 1; self.fire_inst(i, "p_spawned", Val::I(0)); }
                }
                "camera" => {
                    let e = &self.insts[i].ext; if !e.on { continue; }
                    let (o, smooth) = (e.idx[0] as ObjId, e.rate);
                    let Some(k) = self.members(o).iter().flat_map(|m| self.all_of(*m)).next() else { continue };
                    let (tx, ty) = (self.insts[k].x, self.insts[k].y); let (w, h) = (self.canvas.w as f64, self.canvas.h as f64);
                    let (cx, cy) = (self.cam.0 + w / 2.0, self.cam.1 + h / 2.0); let f = 1.0 - (smooth / 100.0).powf(dt / 16.0);
                    self.set_cam(Some(cx + (tx - cx) * f), Some(cy + (ty - cy) * f));
                }
                "data_scheduler" | "scheduler" | "tween" | "stopwatch" => self.update_data(i),
                _ => {}
            }
        }
    }

    /// Head-up displays of the extensions, drawn over the game.
    pub(crate) fn draw_packs(&mut self) {
        let (cw, ch) = (self.canvas.w as f64, self.canvas.h as f64);
        self.draw_joints(); self.draw_services(); self.draw_online();
        for i in 0..self.insts.len() {
            let t = &self.insts[i]; if !t.alive || t.dying || !t.visible { continue; }
            let (x, y, kind) = (t.x, t.y, t.kind.id);
            match kind {
                "healthbar" if self.def(i).flag("show") => {
                    let d = self.def(i); let (w, h) = (d.num("w").clamp(8.0, 2000.0), d.num("h").clamp(4.0, 200.0)); let (color, back) = (d.color("color"), d.color("back"));
                    let k = (self.insts[i].ext.val / self.insts[i].ext.max).clamp(0.0, 1.0);
                    self.panel((x, y, w, h), back, 255, None); if k > 0.0 { self.panel((x, y, (w * k).max(1.0), h), color, 255, None); } self.panel((x, y, w, h), [0; 3], 0, Some([20, 20, 20]));
                }
                "daynight" if self.def(i).flag("tint") => {
                    let h = self.insts[i].ext.val; let light = (((h - 6.0) / 12.0 * std::f64::consts::PI).sin()).max(0.0);
                    let a = ((1.0 - (light * 3.0).min(1.0)) * 140.0) as u8; if a > 0 { self.panel((0.0, 0.0, cw, ch), [10, 20, 70], a, None); }
                }
                "weather" if self.insts[i].ext.on => self.draw_weather(i),
                "quests" if self.insts[i].ext.on && !self.insts[i].ext.lines.is_empty() => {
                    let lines = self.insts[i].ext.lines.clone(); let st = self.insts[i].ext.map.clone(); let s = extras::style(14.0, [255; 3], false, 0, 0); let lh = self.fonts.line_h(&s) + 2.0;
                    let z: Zone = (x, y, 220.0, lh * lines.len() as f64 + 12.0); self.panel(z, [20, 24, 32], 190, None);
                    for (k, q) in lines.iter().enumerate() { let done = st.get(q).map_or(0, |v| v.i()); let (mark, c) = match done { 1 => ("[x]", [140, 230, 150]), 2 => ("[!]", [240, 130, 120]), _ => ("[ ]", [255, 255, 255]) }; self.label(&format!("{mark} {q}"), (x + 8.0, y + 6.0 + k as f64 * lh, 204.0, lh), &extras::style(14.0, c, false, 0, 0)); }
                }
                _ => {}
            }
        }
    }

    /// Particles are a function of time and number, so they need no stored state.
    fn draw_weather(&mut self, i: usize) {
        let e = &self.insts[i].ext; let (n, wind, mode) = ((e.val as usize).min(2000), e.spd, e.mode); let (w, h) = (self.canvas.w as f64, self.canvas.h as f64); let t = self.timer / 1000.0;
        for k in 0..n {
            let (a, b) = (noise(k as f64 * 7.31, 1.5), noise(k as f64 * 3.17, 9.5)); let (r1, r2) = ((a * 977.0).fract(), (b * 613.0).fract());
            let speed = match mode { 1 => 60.0 + r2 * 60.0, 2 => 40.0 + r2 * 50.0, 3 => 0.0, _ => 500.0 + r2 * 300.0 };
            let y = (r2 * h + t * speed).rem_euclid(h + 10.0) - 10.0;
            let sway = if mode == 1 || mode == 2 { (t * 2.0 + r1 * 9.0).sin() * 14.0 } else { 0.0 };
            let x = (r1 * w + t * wind + sway).rem_euclid(w);
            match mode {
                1 => self.panel((x, y, 3.0, 3.0), [250, 250, 255], 220, None),
                2 => self.panel((x, y, 6.0, 4.0), if k % 2 == 0 { [200, 120, 40] } else { [170, 170, 50] }, 230, None),
                3 => { let glow = (((t * 1.5 + r1 * 20.0).sin() + 1.0) * 110.0) as u8; self.panel((r1 * w, r2 * h, 2.0, 2.0), [255, 250, 210], glow, None) }
                _ => self.panel((x, y, 1.0, 11.0), [170, 190, 230], 160, None),
            }
        }
    }

    pub(crate) fn act_pack(&mut self, i: usize, kid: &str, a: &CItem) -> bool {
        if kid == "joint2d" { return self.act_joint(i, a); }
        let p = &a.p; let id = a.id.as_str();
        match (kid, id) {
            ("healthbar", "p_damage" | "p_heal" | "p_set") => {
                let v = self.num(p, 0); let e = &mut self.insts[i].ext; let old = e.val;
                e.val = match id { "p_damage" => old - v, "p_heal" => old + v, _ => v }.clamp(0.0, e.max); let now = e.val;
                if now < old { self.fire_inst(i, "p_damaged", Val::I(0)); if now <= 0.0 { self.fire_inst(i, "p_dead", Val::I(0)); } }
            }
            ("healthbar", "p_setmax") => { let v = self.num(p, 0).max(1.0); let e = &mut self.insts[i].ext; e.max = v; e.val = e.val.min(v); }
            ("experience", "p_gain") => {
                let gain = self.num(p, 0).max(0.0); let d = self.def(i); let (base, growth) = (d.num("base"), d.num("growth")); self.insts[i].ext.val += gain;
                for _ in 0..1000 { let e = &mut self.insts[i].ext; if e.val < e.max { break; } e.val -= e.max; e.sel += 1; e.max = need(e.sel as f64, base, growth); self.fire_inst(i, "p_levelup", Val::I(0)); }
            }
            ("experience", "p_setlevel" | "p_reset") => { let n = if id == "p_reset" { 1 } else { self.int(p, 0).clamp(1, 10_000) }; let d = self.def(i); let (base, growth) = (d.num("base"), d.num("growth")); let e = &mut self.insts[i].ext; e.sel = n; e.val = 0.0; e.max = need(n as f64, base, growth); }
            ("cooldown", "p_use") => if !self.insts[i].ext.on { let e = &mut self.insts[i].ext; e.val = e.max; e.on = e.max > 0.0; self.fire_inst(i, "p_used", Val::I(0)); },
            ("cooldown", "p_reset") => { let e = &mut self.insts[i].ext; e.on = false; e.val = 0.0; }
            ("cooldown", "p_setms") => { let v = self.num(p, 0).max(0.0); self.insts[i].ext.max = v; }
            ("combometer", "p_hit") => { let e = &mut self.insts[i].ext; e.sel += 1; e.val = e.max; e.idx[0] = e.idx[0].max(e.sel); }
            ("combometer", "p_break") => if self.insts[i].ext.sel > 0 { self.insts[i].ext.sel = 0; self.fire_inst(i, "p_broken", Val::I(0)); },
            ("quests", "p_add") => { let q = self.st(p, 0); let e = &mut self.insts[i].ext; if !q.is_empty() && !e.lines.contains(&q) && e.lines.len() < 100 { e.lines.push(q); } }
            ("quests", "p_complete" | "p_fail") => {
                let q = self.st(p, 0); let e = &mut self.insts[i].ext; let v = if id == "p_complete" { 1 } else { 2 };
                if e.lines.contains(&q) && e.map.get(&q).map_or(0, |v| v.i()) != v { e.map.insert(q, Val::I(v)); if v == 1 { self.fire_inst(i, "p_completed", Val::I(0)); let e = &self.insts[i].ext; if e.lines.iter().all(|q| e.map.get(q).is_some_and(|v| v.i() == 1)) { self.fire_inst(i, "p_alldone", Val::I(0)); } } }
            }
            ("quests", "p_clear") => { let e = &mut self.insts[i].ext; e.lines.clear(); e.map.clear(); }
            ("quests", "p_show" | "p_hide") => self.insts[i].ext.on = id == "p_show",
            ("achievements", "p_unlock" | "p_reset") => {
                let name = if id == "p_unlock" { self.st(p, 0).replace(['\r', '\n'], " ") } else { String::new() };
                if id == "p_unlock" { if name.is_empty() || self.insts[i].ext.lines.contains(&name) { return true; } self.insts[i].ext.lines.push(name.clone()); } else { self.insts[i].ext.lines.clear(); }
                let e = &self.insts[i].ext; if !e.file.is_empty() { let r = std::fs::write(self.path(&e.file), e.lines.join("\n")).map_err(|e| e.to_string()); self.fail(i, r); }
                if id == "p_unlock" { self.add_toast(format!("Achievement unlocked: {name}"), 3500.0); self.fire_inst(i, "p_unlocked", Val::I(0)); }
            }
            ("daynight", "p_sethour") => { let v = self.num(p, 0).rem_euclid(24.0); self.insts[i].ext.val = v; }
            ("daynight", "p_pause" | "p_resume") => self.insts[i].ext.on = id == "p_resume",
            ("weather", "p_start" | "p_stop") => self.insts[i].ext.on = id == "p_start",
            ("weather", "p_setamount") => { let v = self.num(p, 0).clamp(0.0, 2000.0); self.insts[i].ext.val = v; }
            ("weather", "p_setwind") => { let v = self.num(p, 0).clamp(-2000.0, 2000.0); self.insts[i].ext.spd = v; }
            ("weather", "p_setkind") => { let v = self.int(p, 0); self.insts[i].ext.mode = v; }
            ("dice", "p_roll") => {
                let (count, sides) = (self.int(p, 0).clamp(1, 100), self.int(p, 1).clamp(2, 1_000_000));
                let v: Vec<f64> = (0..count).map(|_| (rnd(&mut self.rng) * sides as f64).floor() + 1.0).collect(); self.insts[i].ext.data = v; self.fire_inst(i, "p_rolled", Val::I(0));
            }
            ("turns", "p_next") => { let e = &mut self.insts[i].ext; if e.lines.is_empty() { return true; } e.sel += 1; if e.sel as usize >= e.lines.len() { e.sel = 0; e.idx[0] += 1; } self.fire_inst(i, "p_turn", Val::I(0)); }
            ("turns", "p_setturn") => { let s = self.st(p, 0); let e = &mut self.insts[i].ext; if let Some(k) = e.lines.iter().position(|x| *x == s) { e.sel = k as i32; self.fire_inst(i, "p_turn", Val::I(0)); } }
            ("turns", "p_addplayer") => { let s = self.st(p, 0); if !s.is_empty() && self.insts[i].ext.lines.len() < 1000 { self.insts[i].ext.lines.push(s); } }
            ("turns", "p_removeplayer") => { let s = self.st(p, 0); let e = &mut self.insts[i].ext; if let Some(k) = e.lines.iter().position(|x| *x == s) { e.lines.remove(k); if (k as i32) < e.sel { e.sel -= 1; } if e.sel as usize >= e.lines.len() { e.sel = 0; } } }
            ("loot", "p_roll") => {
                let items = weighted(&self.insts[i].ext.lines); let total: f64 = items.iter().map(|x| x.1).sum(); let mut r = rnd(&mut self.rng) * total;
                let Some(win) = items.iter().find(|x| { r -= x.1; r < 0.0 }).or(items.last()).map(|x| x.0.clone()) else { return true };
                self.insts[i].ext.key = win; self.fire_inst(i, "p_rolled", Val::I(0));
            }
            ("loot", "p_additem") => { let (n, w) = (self.st(p, 0), self.num(p, 1)); if !n.is_empty() && self.insts[i].ext.lines.len() < 1000 { self.insts[i].ext.lines.push(format!("{n}={w}")); } }
            ("loot", "p_clear") => self.insts[i].ext.lines.clear(),
            ("spawner", "p_start") => { let o = Self::objp(p, 0); let e = &mut self.insts[i].ext; e.idx[0] = o as i32; e.on = true; e.acc = e.max; }
            ("spawner", "p_stop") => self.insts[i].ext.on = false,
            ("spawner", "p_setms") => { let v = self.num(p, 0).max(20.0); self.insts[i].ext.max = v; }
            ("checkpoint", "p_save") => { let o = Self::objp(p, 0); for k in self.selected(o) { let t = &self.insts[k]; let (key, at) = (t.fixed.to_string(), format!("{};{}", t.x, t.y)); self.insts[i].ext.map.insert(key, Val::S(at)); } }
            ("checkpoint", "p_restore") => { let o = Self::objp(p, 0); for k in self.selected(o) { let Some(v) = self.insts[i].ext.map.get(&self.insts[k].fixed.to_string()) else { continue }; let v = v.s(); if let Some((x, y)) = v.split_once(';') { let (x, y) = (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)); self.insts[k].x = x; self.insts[k].y = y; } } }
            ("camera", "p_follow") => { let o = Self::objp(p, 0); let e = &mut self.insts[i].ext; e.idx[0] = o as i32; e.on = true; }
            ("camera", "p_stop") => self.insts[i].ext.on = false,
            ("camera", "p_setsmooth") => { let v = self.num(p, 0).clamp(0.0, 99.0); self.insts[i].ext.rate = v; }
            _ => return self.act_data(i, kid, a),
        }
        true
    }

    pub(crate) fn test_pack(&mut self, i: usize, c: &CItem) -> Option<bool> {
        let p = &c.p; let kid = self.insts[i].kind.id;
        Some(match (kid, c.id.as_str()) {
            ("healthbar", "p_alive") => self.insts[i].ext.val > 0.0,
            ("healthbar", "p_hp") => { let v = Val::num(self.insts[i].ext.val); self.cmp(p, 0, &v) }
            ("experience", "p_level") => { let v = Val::I(self.insts[i].ext.sel); self.cmp(p, 0, &v) }
            ("cooldown", "p_isready") => !self.insts[i].ext.on,
            ("combometer", "p_count") => { let v = Val::I(self.insts[i].ext.sel); self.cmp(p, 0, &v) }
            ("quests", "p_done" | "p_active") => { let q = self.st(p, 0); let e = &self.insts[i].ext; let v = e.map.get(&q).map_or(0, |v| v.i()); if c.id == "p_done" { v == 1 } else { v == 0 && e.lines.contains(&q) } }
            ("achievements", "p_has") => { let n = self.st(p, 0); self.insts[i].ext.lines.contains(&n) }
            ("daynight", "p_isday") => (6.0..18.0).contains(&self.insts[i].ext.val),
            ("weather", "p_running") => self.insts[i].ext.on,
            ("dice", "p_total") => { let v = Val::num(self.insts[i].ext.data.iter().sum()); self.cmp(p, 0, &v) }
            ("turns", "p_isturn") => { let s = self.st(p, 0); let e = &self.insts[i].ext; e.lines.get(e.sel as usize) == Some(&s) }
            ("loot", "p_got") => { let s = self.st(p, 0); self.insts[i].ext.key == s }
            ("spawner", "p_running") => self.insts[i].ext.on,
            _ => return self.test_data(i, c),
        })
    }

    pub(crate) fn expr_pack(&mut self, i: usize, n: &str, a: &[Val]) -> Option<Val> {
        let e = &self.insts[i].ext; let k = a.first().map_or(0, |v| v.i()); let at = |k: i32| usize::try_from(k - 1).ok().and_then(|k| e.lines.get(k)).cloned().unwrap_or_default();
        Some(match n {
            "HP" => Val::num(e.val), "HPMax" => Val::num(e.max), "HPPercent" => Val::num((e.val * 100.0 / e.max.max(1.0)).round()),
            "Level" => Val::I(e.sel), "XP" => Val::num(e.val), "XPNext" => Val::num(e.max),
            "CooldownLeft" => Val::num(e.val.ceil()), "CooldownPercent" => Val::num(if e.on { ((1.0 - e.val / e.max.max(1.0)) * 100.0).floor() } else { 100.0 }),
            "Combo" => Val::I(e.sel), "BestCombo" => Val::I(e.idx[0]),
            "QuestCount" => Val::I(e.lines.len() as i32), "QuestDone" => Val::I(e.map.values().filter(|v| v.i() == 1).count() as i32), "QuestName$" => Val::S(at(k)),
            "AchievementCount" => Val::I(e.lines.len() as i32), "AchievementName$" => Val::S(at(k)),
            "Hour" => Val::I(e.val as i32), "Minute" => Val::I((e.val.fract() * 60.0) as i32), "ClockText$" => Val::S(format!("{:02}:{:02}", e.val as i32, (e.val.fract() * 60.0) as i32)),
            "DiceTotal" => Val::num(e.data.iter().sum()), "DiceValue" => Val::num(usize::try_from(k - 1).ok().and_then(|k| e.data.get(k)).copied().unwrap_or(0.0)),
            "TurnName$" => Val::S(e.lines.get(e.sel as usize).cloned().unwrap_or_default()), "TurnNumber" => Val::I(e.sel + 1), "RoundNumber" => Val::I(e.idx[0]),
            "LootResult$" => Val::S(e.key.clone()), "Spawned" => Val::I(e.sel),
            _ => return self.expr_data(i, n, a),
        })
    }
}

/// Numbers stored per joint: kind, first instance, second instance, length, strength.
const LINK: usize = 5;
impl Rt {
    fn act_joint(&mut self, i: usize, a: &CItem) -> bool {
        let p = &a.p; let first = |s: &mut Self, k: usize| s.selected(Self::objp(p, k)).first().copied();
        match a.id.as_str() {
            "p_rope" | "p_rod" | "p_spring" => {
                let (Some(x), Some(y)) = (first(self, 0), first(self, 1)) else { return true }; if x == y { return true; }
                let mut len = self.num(p, 2); if len <= 0.0 { len = (self.insts[x].x - self.insts[y].x).hypot(self.insts[x].y - self.insts[y].y); }
                let k = match a.id.as_str() { "p_rope" => 0.0, "p_rod" => 1.0, _ => 2.0 }; let power = if k == 2.0 { self.num(p, 3).max(0.0) } else { 0.0 };
                let link = [k, self.insts[x].fixed as f64, self.insts[y].fixed as f64, len, power]; let d = &mut self.insts[i].ext.data; if d.len() < 500 * LINK { d.extend(link); }
            }
            "p_motor" => {
                let (Some(x), Some(y)) = (first(self, 0), first(self, 1)) else { return true }; if x == y { return true; }
                let (dx, dy) = (self.insts[x].x - self.insts[y].x, self.insts[x].y - self.insts[y].y); let speed = self.num(p, 2);
                // For motors the length is the radius and the fifth number the angle; the speed is kept in the kind.
                let link = [100_000.0 + speed, self.insts[x].fixed as f64, self.insts[y].fixed as f64, dx.hypot(dy).max(1.0), dy.atan2(dx)]; let d = &mut self.insts[i].ext.data; if d.len() < 500 * LINK { d.extend(link); }
            }
            "p_detach" => { let o = Self::objp(p, 0); let gone: Vec<f64> = self.selected(o).iter().map(|k| self.insts[*k].fixed as f64).collect(); let d = &mut self.insts[i].ext.data; *d = d.chunks(LINK).filter(|c| !gone.contains(&c[1]) && !gone.contains(&c[2])).flatten().copied().collect(); }
            "p_clear" => self.insts[i].ext.data.clear(),
            _ => return false,
        }
        true
    }
    fn by_fixed(&self, f: f64) -> Option<usize> { self.insts.iter().position(|t| t.alive && !t.dying && t.fixed as f64 == f) }
    /// Applied after the movements: pulls joined objects back to where their joint allows.
    pub(crate) fn solve_joints(&mut self) {
        let dt = (self.dt / 1000.0).min(0.05); if dt <= 0.0 { return; }
        for i in self.live("joint2d") {
            let data = std::mem::take(&mut self.insts[i].ext.data); let mut keep = Vec::with_capacity(data.len());
            for c in data.chunks_exact(LINK) {
                let (Some(x), Some(y)) = (self.by_fixed(c[1]), self.by_fixed(c[2])) else { continue }; let mut c = [c[0], c[1], c[2], c[3], c[4]];
                if c[0] >= 50_000.0 {
                    c[4] += (c[0] - 100_000.0).to_radians() * dt; let (cx, cy) = (self.insts[y].x, self.insts[y].y);
                    let t = &mut self.insts[x]; t.x = cx + c[3] * c[4].cos(); t.y = cy + c[3] * c[4].sin(); t.mv.vx = 0.0; t.mv.vy = 0.0;
                } else {
                    let weight = |s: &Self, k: usize| { let m = &s.insts[k].mv; if !m.kind.starts_with("ph_") || m.kind == "ph_static" { 0.0 } else { 1.0 / m.get("mass").max(0.01) } };
                    let (wx, wy) = (weight(self, x), weight(self, y)); let (dx, dy) = (self.insts[y].x - self.insts[x].x, self.insts[y].y - self.insts[x].y); let l = dx.hypot(dy);
                    // Without physics on either end, the second object follows the first.
                    let (wx, wy) = if wx + wy == 0.0 { (0.0, 1.0) } else { (wx, wy) };
                    if l > 1e-6 && (c[0] != 0.0 || l > c[3]) {
                        let (nx, ny) = (dx / l, dy / l); let stretch = l - c[3];
                        if c[0] == 2.0 {
                            let rel = (self.insts[y].mv.vx - self.insts[x].mv.vx) * nx + (self.insts[y].mv.vy - self.insts[x].mv.vy) * ny; let pull = (c[4] * stretch + rel * 0.5) * dt;
                            for (k, w, s) in [(x, wx, 1.0), (y, wy, -1.0)] { let m = &mut self.insts[k].mv; m.vx += nx * pull * w * s; m.vy += ny * pull * w * s; }
                        } else {
                            let rel = (self.insts[y].mv.vx - self.insts[x].mv.vx) * nx + (self.insts[y].mv.vy - self.insts[x].mv.vy) * ny; let speed = if c[0] == 1.0 || rel > 0.0 { rel } else { 0.0 };
                            for (k, w, s) in [(x, wx, 1.0), (y, wy, -1.0)] { let share = w / (wx + wy); let t = &mut self.insts[k]; t.x += nx * stretch * share * s; t.y += ny * stretch * share * s; t.mv.vx += nx * speed * share * s; t.mv.vy += ny * speed * share * s; }
                        }
                    }
                }
                keep.extend(c);
            }
            self.insts[i].ext.data = keep;
        }
    }
    /// A line made of small squares.
    fn line(&mut self, ax: f64, ay: f64, bx: f64, by: f64, color: [u8; 3]) {
        let n = ((bx - ax).hypot(by - ay) / 2.0).ceil().clamp(1.0, 600.0) as i32;
        for k in 0..=n { let t = k as f64 / n as f64; self.panel((ax + (bx - ax) * t - 1.0, ay + (by - ay) * t - 1.0, 2.0, 2.0), color, 255, None); }
    }
    pub(crate) fn draw_joints(&mut self) {
        for i in self.live("joint2d") {
            let d = self.def(i); if !d.flag("show") { continue; } let color = d.color("color"); let data = self.insts[i].ext.data.clone();
            for c in data.chunks_exact(LINK) {
                let (Some(x), Some(y)) = (self.by_fixed(c[1]), self.by_fixed(c[2])) else { continue }; let (a, b) = (&self.insts[x], &self.insts[y]); let o = self.origin(a.layer, x);
                let (ax, ay, bx, by) = (a.x - o.0, a.y - o.1, b.x - o.0, b.y - o.1); self.line(ax, ay, bx, by, color);
            }
        }
    }
}
