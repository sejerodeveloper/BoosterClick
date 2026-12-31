//! Event compilation and evaluation.
use super::*;

#[derive(Debug)] pub enum CP { E(Ast), C(Cmp, Ast), R(Param) }
#[derive(Debug)] pub struct CItem { pub obj: ObjId, pub kind: &'static TypeDef, pub id: String, pub p: Vec<CP>, pub not: bool, pub trig: bool }
#[derive(Debug)] pub struct CEvent { pub branches: Vec<Vec<CItem>>, pub logical: bool, pub acts: Vec<CItem>, pub groups: Vec<usize>, pub children: Vec<usize>, pub label: String }
#[derive(Default)] pub struct Program { pub evs: Vec<CEvent>, pub top: Vec<usize>, pub index: HashMap<String, Vec<usize>>, pub groups: Vec<(String, bool)>, pub defs: HashMap<ObjId, Rc<ObjectDef>>, pub pairs: Rc<Vec<(ObjId, ObjId)>>, pub pairs3: Rc<Vec<(ObjId, ObjId)>>, pub back_objs: Vec<ObjId>, pub errors: Vec<String> }
#[derive(Clone, Default)] pub struct EvState { pub done: bool, pub prev: bool, pub count: i32, pub last: Option<f64>, pub every: HashMap<usize, f64>, pub at: HashSet<usize> }
#[derive(Clone)] pub struct Trig { pub obj: ObjId, pub id: &'static str, pub inst: Option<usize>, pub other: Option<usize>, pub val: Val, pub ch: i32 }
impl Default for Trig { fn default() -> Self { Self { obj: 0, id: "", inst: None, other: None, val: Val::I(0), ch: 0 } } }
const LIMITS: [&str; 4] = ["once", "oneact", "repeat", "every"];

impl Program {
    pub fn compile(app: &App, frame: usize) -> Self {
        let mut p = Self { defs: app.objects.iter().map(|o| (o.id, Rc::new(o.clone()))).collect(), ..Default::default() }; let f = &app.frames[frame];
        let mut top = vec![]; p.lines(app, &f.events, &[], &mut top, "Frame", false);
        if f.include_frame > 0 && f.include_frame as usize != frame + 1 { if let Some(o) = app.frames.get(f.include_frame as usize - 1) { p.lines(app, &o.events, &[], &mut top, "Included frame", false); } }
        if f.global_events { p.lines(app, &app.gevents, &[], &mut top, "Global", false); }
        for o in &app.objects { for b in &o.behaviours { p.lines(app, &b.events, &[], &mut top, &format!("{} / {}", o.name, b.name), false); } }
        p.top = top; let mut pairs = vec![]; let mut pairs3 = vec![];
        for (i, e) in p.evs.iter().enumerate() { for b in &e.branches { for (n, c) in b.iter().enumerate() { if c.trig && n == 0 { let v = p.index.entry(c.id.clone()).or_default(); if v.last() != Some(&i) { v.push(i); } }
            if c.id == "touch3" { if let Some(CP::R(Param::Obj(o))) = c.p.first() { if !pairs3.contains(&(c.obj, *o)) { pairs3.push((c.obj, *o)); } } } if c.id == "collide" { if let Some(CP::R(Param::Obj(o))) = c.p.first() { if !pairs.contains(&(c.obj, *o)) && !pairs.contains(&(*o, c.obj)) { pairs.push((c.obj, *o)); } } } if c.id == "collideback" && !p.back_objs.contains(&c.obj) { p.back_objs.push(c.obj); } } } }
        p.pairs = Rc::new(pairs); p.pairs3 = Rc::new(pairs3); p
    }
    fn lines(&mut self, app: &App, ls: &[Line], groups: &[usize], out: &mut Vec<usize>, path: &str, child: bool) {
        for (n, l) in ls.iter().enumerate() { let label = format!("{path} · {}", n + 1); match l {
            Line::Comment { .. } => {}
            Line::Group(g) => { let id = self.groups.len(); self.groups.push((g.title.clone(), g.active)); let mut v = groups.to_vec(); v.push(id); self.lines(app, &g.lines, &v, out, &format!("{path} · {}", g.title), child); }
            Line::Event(e) => { if e.disabled { continue; } let mut br = vec![vec![]]; let mut logical = false; for c in &e.conds { if c.obj == SYS_SPECIAL && (c.id == "or" || c.id == "orl") { logical |= c.id == "orl"; br.push(vec![]); } else { br.last_mut().unwrap().push(self.item(app, c, false, &label)); } }
                br.retain(|b| !b.is_empty()); let acts = e.acts.iter().map(|a| self.item(app, a, true, &label)).collect(); if br.is_empty() && !child { continue; } let id = self.evs.len(); self.evs.push(CEvent { branches: br, logical, acts, groups: groups.to_vec(), children: vec![], label: label.clone() }); let mut ch = vec![]; self.lines(app, &e.children, groups, &mut ch, &label, true); self.evs[id].children = ch; out.push(id); }
        } }
    }
    fn item(&mut self, app: &App, it: &Item, act: bool, label: &str) -> CItem {
        let kind = catalog::get(app.obj_kind(it.obj)); let ace = if act { kind.act(&it.id) } else { kind.cond(&it.id) }; if ace.is_none() { self.errors.push(format!("{label}: \"{}\" does not exist in {}", it.id, kind.name)); }
        let mut ast = |s: &str| crate::expr::parse(s).unwrap_or_else(|e| { self.errors.push(format!("{label}: {s}: {e}")); Ast::Lit(Val::I(0)) });
        let mut p: Vec<CP> = it.p.iter().map(|p| match p { Param::Expr(e) => CP::E(ast(e)), Param::Cmp(c, e) => CP::C(*c, ast(e)), o => CP::R(o.clone()) }).collect();
        if let Some(a) = ace { while p.len() < a.params.len() { p.push(match catalog::default_param(&a.params[p.len()], app) { Param::Expr(e) => CP::E(crate::expr::parse(&e).unwrap()), Param::Cmp(c, e) => CP::C(c, crate::expr::parse(&e).unwrap()), o => CP::R(o) }); } }
        CItem { obj: it.obj, kind, id: it.id.clone(), p, not: it.not, trig: ace.is_some_and(|a| a.trig) && !act }
    }
}

impl Rt {
    pub fn errors(&self) -> &[String] { &self.prog.errors }
    pub fn event_label(&self, i: usize) -> &str { self.prog.evs.get(i).map_or("", |e| &e.label) }
    pub(crate) fn num(&mut self, p: &[CP], i: usize) -> f64 { self.val(p, i).f() }
    pub(crate) fn int(&mut self, p: &[CP], i: usize) -> i32 { self.val(p, i).i() }
    pub(crate) fn st(&mut self, p: &[CP], i: usize) -> String { self.val(p, i).s() }
    pub(crate) fn val(&mut self, p: &[CP], i: usize) -> Val { match p.get(i) { Some(CP::E(a)) | Some(CP::C(_, a)) => eval(a, self), Some(CP::R(Param::Choice(c))) => Val::I(*c), _ => Val::I(0) } }
    pub(crate) fn cmp(&mut self, p: &[CP], i: usize, v: &Val) -> bool { match p.get(i) { Some(CP::C(c, a)) => { let r = eval(a, self); v.cmp(*c, &r) } _ => false } }
    pub(crate) fn objp(p: &[CP], i: usize) -> ObjId { match p.get(i) { Some(CP::R(Param::Obj(o))) => *o, _ => 0 } }
    pub(crate) fn zone(p: &[CP], i: usize) -> [f64; 4] { match p.get(i) { Some(CP::R(Param::Zone(z))) => [z[0].min(z[2]) as f64, z[1].min(z[3]) as f64, z[0].max(z[2]) as f64, z[1].max(z[3]) as f64], _ => [0.0; 4] } }
    pub(crate) fn group_ids(&self, p: &[CP], i: usize) -> Vec<usize> { match p.get(i) { Some(CP::R(Param::Text(t))) => self.prog.groups.iter().enumerate().filter(|g| g.1.0 == *t).map(|g| g.0).collect(), _ => vec![] } }

    pub fn selected(&self, o: ObjId) -> Vec<usize> { let v: Vec<usize> = self.members(o).iter().flat_map(|m| match self.sel.get(m) { Some(v) => v.clone(), None => self.all_of(*m) }).collect(); v }
    pub(crate) fn set_sel(&mut self, o: ObjId, l: Vec<usize>) { for m in self.members(o) { let v = l.iter().copied().filter(|i| self.insts[*i].obj == m).collect(); self.sel.insert(m, v); } }
    pub(crate) fn fire_sys(&mut self, obj: ObjId, id: &'static str) { self.fire(Trig { obj, id, ..Default::default() }); }
    pub(crate) fn fire_inst(&mut self, i: usize, id: &'static str, val: Val) { self.fire(Trig { obj: self.insts[i].obj, id, inst: Some(i), ch: val.i(), val, ..Default::default() }); }
    pub fn control_event(&mut self, i: usize, id: &'static str) { self.fire_inst(i, id, Val::I(0)); }
    pub fn menu_choice(&mut self, i: usize, n: i32) { self.fire_inst(i, "chosenn", Val::I(n)); }
    /// Runs right away the events that start with this triggered condition.
    pub(crate) fn fire(&mut self, t: Trig) {
        let prog = self.prog.clone(); let Some(l) = prog.index.get(t.id) else { return }; if self.depth > 60 { if self.log.last().map(String::as_str) != Some(DEEP) { self.log.push(DEEP.into()); } return; }
        self.depth += 1; let s = (std::mem::take(&mut self.sel), self.cur.take(), self.trig.replace(t.clone()));
        for e in l { self.sel.clear(); self.cur = None; self.event(*e, true); }
        self.sel = s.0; self.cur = s.1; self.trig = s.2; self.depth -= 1;
    }
    pub(crate) fn run_list(&mut self) { let prog = self.prog.clone(); for e in &prog.top { self.sel.clear(); self.cur = None; self.event(*e, false); } self.sel.clear(); }

    fn event(&mut self, n: usize, fired: bool) {
        let prog = self.prog.clone(); let ev = &prog.evs[n]; if ev.groups.iter().any(|g| !self.groups[*g]) { return; }
        let t0 = self.profiling.then(std::time::Instant::now); let base = self.sel.clone(); let mut acc: Option<Sel> = None; 
        if ev.branches.is_empty() { acc = Some(base.clone()); }
        for (b, conds) in ev.branches.iter().enumerate() {
            let is_trig = conds[0].trig; if fired { if !is_trig && ev.branches.iter().any(|x| x[0].trig) || !is_trig { continue; } } else if is_trig { continue; }
            self.sel = base.clone(); let mut ok = true;
            for (k, c) in conds.iter().enumerate() { if c.obj == SYS_SPECIAL && LIMITS.contains(&c.id.as_str()) { continue; } let r = if c.trig { if k == 0 && fired { self.trigger(c) } else { false } } else { self.cond(n, b * 1000 + k, c) }; if !r { ok = false; break; } }
            // Limiters are checked last: they depend on the rest being true.
            if ok { for c in conds.iter().filter(|c| c.obj == SYS_SPECIAL && LIMITS.contains(&c.id.as_str())) { if !(self.limit(n, c) != c.not) { ok = false; break; } } } else if !is_trig { self.st[n].prev = false; }
            if ok { let s = std::mem::take(&mut self.sel); acc = Some(match acc { None => s, Some(mut a) => { if ev.logical { a.clear(); } else { for (o, l) in s { let all = self.all_of(o); let v = a.entry(o).or_insert_with(|| { let _ = &all; vec![] }); for i in l { if !v.contains(&i) { v.push(i); } } } } a } }); }
        }

        if let Some(mut s) = acc { if ev.logical && ev.branches.len() > 1 { s.clear(); } self.sel = s; if self.profiling { self.prof[n].hits += 1; } self.actions(&ev.acts); for c in &ev.children { let keep = self.sel.clone(); self.event(*c, false); self.sel = keep; } }
        if let Some(t) = t0 { if let Some(p) = self.prof.get_mut(n) { p.us += t.elapsed().as_secs_f64() * 1e6; } }
    }
    fn limit(&mut self, n: usize, c: &CItem) -> bool {
        let v = self.num(&c.p, 0); let now = self.timer; let s = &mut self.st[n];
        match c.id.as_str() { "once" => !std::mem::replace(&mut s.done, true), "oneact" => !std::mem::replace(&mut s.prev, true), "repeat" => { s.count += 1; s.count <= v as i32 } _ => if s.last.map_or(true, |l| now - l >= v) { s.last = Some(now); true } else { false } }
    }
    fn actions(&mut self, acts: &[CItem]) {
        for a in acts {
            if a.kind.is_system() { if !self.act_sys(a) { self.unhandled.insert(format!("A {}.{}", a.kind.id, a.id)); } continue; }
            if a.id == "foreach" { let name = self.st(&a.p, 0); for i in self.selected(a.obj) { if !self.insts[i].dying { self.fire(Trig { obj: self.insts[i].obj, id: "foreach", inst: Some(i), val: Val::S(name.clone()), ..Default::default() }); } } continue; }
            for (k, i) in self.selected(a.obj).into_iter().enumerate() { if !self.insts[i].alive || self.insts[i].dying { continue; } self.cur = Some((i, k)); if !self.act_inst(i, a) { self.unhandled.insert(format!("A {}.{}", self.insts[i].kind.id, a.id)); } }
            self.cur = None;
        }
    }
    fn trigger(&mut self, c: &CItem) -> bool {
        let Some(t) = self.trig.clone() else { return false }; if t.id != c.id { return false; } let p = &c.p;
        if c.kind.is_system() {
            if c.obj != t.obj { return false; }
            return match t.id { "loop" | "event" | "menu" => { let s = self.st(p, 0); s.eq_ignore_ascii_case(&t.val.s()) } "keydown" => matches!(p.first(), Some(CP::R(Param::Key(k))) if *k == t.val.s()), "joydown" | "click" | "dblclick" => self.int(p, 0) == t.ch, "groupstart" => self.group_ids(p, 0).contains(&(t.ch as usize)),
                "clickzone" => { let z = Self::zone(p, 1); let m = self.mouse(); self.int(p, 0) == t.ch && m.0 >= z[0] && m.0 < z[2] && m.1 >= z[1] && m.1 < z[3] }
                "clickobj" => { if self.int(p, 0) != t.ch { return false; } let o = Self::objp(p, 1); let l = self.over(o); let r = !l.is_empty(); self.set_sel(o, l); r } _ => true };
        }
        let Some(mut i) = t.inst else { return false };
        if t.id == "collide" || t.id == "touch3" { let o = Self::objp(p, 0); let Some(mut j) = t.other else { return false }; if !(self.is_a(i, c.obj) && self.is_a(j, o)) { std::mem::swap(&mut i, &mut j); if !(self.is_a(i, c.obj) && self.is_a(j, o)) { return false; } } if self.insts[i].obj == self.insts[j].obj { self.set_sel(c.obj, vec![i, j]); } else { self.set_sel(o, vec![j]); if is_qualifier(c.obj) || is_qualifier(o) { for m in self.members(c.obj) { if m != self.insts[j].obj { self.sel.insert(m, vec![]); } } let ob = self.insts[i].obj; self.sel.insert(ob, vec![i]); } else { self.set_sel(c.obj, vec![i]); } } return true; }
        if !self.is_a(i, c.obj) { return false; } self.set_sel(c.obj, vec![i]); self.cur = Some((i, 0));
        let r = match t.id { "foreach" | "eachkey" | "pathnamed" => self.st(p, 0).eq_ignore_ascii_case(&t.val.s()), "leave" | "enter" => { let s = self.int(p, 0); s == 0 || s == t.ch } "animend" => self.int(p, 0) == t.ch, "answer" => self.cmp(p, 0, &t.val), "chosenn" | "buttonn" => self.int(p, 0) == t.ch, "down" => self.int(p, 0) == t.val.i() && self.int(p, 1) == t.ch, _ => true };
        self.cur = None; r
    }
    pub(crate) fn over(&mut self, o: ObjId) -> Vec<usize> { let (x, y) = (self.input.mx, self.input.my); self.selected(o).into_iter().filter(|i| self.insts[*i].visible && !self.insts[*i].dying && self.hit(*i, x, y)).collect() }
    fn in_zone(&self, i: usize, z: &[f64; 4]) -> bool { let t = &self.insts[i]; t.x >= z[0] && t.x < z[2] && t.y >= z[1] && t.y < z[3] }

    fn cond(&mut self, ev: usize, slot: usize, c: &CItem) -> bool {
        if c.kind.is_system() { return match self.cond_sys(ev, slot, c) { Some(r) => r != c.not, None => { self.unhandled.insert(format!("C {}.{}", c.kind.id, c.id)); false } }; }
        let p = &c.p; let o = c.obj;
        match c.id.as_str() {
            "count" => { let n = Val::I(self.all_of(o).len() as i32); return self.cmp(p, 0, &n) != c.not; } "nomore" => return self.all_of(o).is_empty() != c.not,
            "countzone" => { let z = Self::zone(p, 0); let n = self.all_of(o).iter().filter(|i| self.in_zone(**i, &z)).count() as i32; return self.cmp(p, 1, &Val::I(n)) != c.not; }
            "pickrandom" => { let l = self.selected(o); if l.is_empty() { return false; } let k = l[(rnd(&mut self.rng) * l.len() as f64) as usize]; self.set_sel(o, vec![k]); return true; }
            "pickclosest" => { let (x, y) = (self.num(p, 0), self.num(p, 1)); let l = self.selected(o); let d = |i: &usize| (self.insts[*i].x - x).hypot(self.insts[*i].y - y); let Some(k) = l.iter().copied().min_by(|a, b| d(a).total_cmp(&d(b))) else { return false }; self.set_sel(o, vec![k]); return true; }
            "overlap" => { let b = Self::objp(p, 0); let (l, r) = (self.selected(o), self.selected(b)); let (mut hl, mut hr) = (vec![], vec![]); for i in l { let mut any = false; for j in &r { if self.overlap(i, *j) { any = true; if !hr.contains(j) { hr.push(*j); } } } if any != c.not { hl.push(i); } } let ok = !hl.is_empty(); if !c.not && o != b { self.set_sel(b, hr); } self.set_sel(o, hl); return ok; } _ => {}
        }
        let mut keep = vec![]; for (k, i) in self.selected(o).into_iter().enumerate() { if self.insts[i].dying { continue; } self.cur = Some((i, k)); match self.test(i, c) { Some(r) => if r != c.not { keep.push(i) }, None => { self.unhandled.insert(format!("C {}.{}", self.insts[i].kind.id, c.id)); } } }
        self.cur = None; let ok = !keep.is_empty(); self.set_sel(o, keep); ok
    }
    fn test(&mut self, i: usize, c: &CItem) -> Option<bool> {
        let p = &c.p; let kid = self.insts[i].kind.id;
        Some(match (kid, c.id.as_str()) {
            (_, "x") => { let v = Val::num(self.insts[i].x); self.cmp(p, 0, &v) } (_, "y") => { let v = Val::num(self.insts[i].y); self.cmp(p, 0, &v) } (_, "inzone") => self.in_zone(i, &Self::zone(p, 0)),
            (_, "outframe") | (_, "inframe") => { let b = self.bbox(i); let out = b.2 <= 0.0 || b.3 <= 0.0 || b.0 >= self.fw || b.1 >= self.fh; out == (c.id == "outframe") }
            (_, "near") => { let d = self.num(p, 0); let t = &self.insts[i]; let (x, y) = (t.x - self.cam.0, t.y - self.cam.1); x < d || y < d || x > self.canvas.w as f64 - d || y > self.canvas.h as f64 - d }
            (_, "visible") => self.insts[i].visible, (_, "hidden") => !self.insts[i].visible, (_, "pickfixed") => self.int(p, 0) == self.insts[i].fixed, (_, "pickexpr") => { let v = self.val(p, 0); self.cmp(p, 1, &v) }
            (_, "cmpval") => { let n = self.int(p, 0) as usize; let v = self.insts[i].values.get(n).cloned().unwrap_or_default(); self.cmp(p, 1, &v) } (_, "cmpstr") => { let n = self.int(p, 0) as usize; let v = Val::S(self.insts[i].strings.get(n).cloned().unwrap_or_default()); self.cmp(p, 1, &v) }
            (_, "flagon") => self.insts[i].flags >> (self.int(p, 0) & 31) & 1 == 1, (_, "flagoff") => self.insts[i].flags >> (self.int(p, 0) & 31) & 1 == 0,
            (_, "overlapback") => self.overlap_back(i, &|o| matches!(o, Obstacle::Solid | Obstacle::Platform)), (_, "stopped") => !self.insts[i].mv.active(), (_, "moving") => self.insts[i].mv.active(), (_, "cmpspeed") => { let v = Val::num(self.insts[i].mv.speed.round()); self.cmp(p, 0, &v) }
            (_, "cmpdir") => matches!(p.first(), Some(CP::R(Param::Dirs(d))) if d >> (self.insts[i].dir & 31) & 1 == 1), (_, "cmpmove") => { let v = Val::I(self.insts[i].mv.idx as i32); self.cmp(p, 0, &v) }
            ("active", "animplay") => self.int(p, 0) as usize == self.insts[i].anim && !self.insts[i].anim_done, ("active", "cmpframe") => { let v = Val::I(self.insts[i].frame as i32); self.cmp(p, 0, &v) }
            ("string", "cmppara") => { let v = Val::I(self.insts[i].ext.sel + 1); self.cmp(p, 0, &v) } ("string", "cmptext") => { let v = Val::S(self.insts[i].ext.text.clone()); self.cmp(p, 0, &v) } ("counter" | "slider", "cmp") => { let v = Val::num(self.insts[i].ext.val); self.cmp(p, 0, &v) }
            ("richtext", "contains") | ("parser", "has") => { let s = self.st(p, 0); self.insts[i].ext.text.contains(&s) }
            ("subapp", "paused") => self.insts[i].ext.sub.as_ref().is_some_and(|s| s.paused), ("subapp", "cmpframe") => { let v = Val::I(self.insts[i].ext.sub.as_ref().map_or(0, |s| s.frame_no as i32 + 1)); self.cmp(p, 0, &v) }
            ("array", "atend") => { let a = (self.int(p, 0) as usize).min(2); let b = self.def(i).flag("base1") as i32; let e = &self.insts[i].ext; e.idx[a] >= e.dim[a] as i32 - 1 + b }
            ("map", "haskey") => { let s = self.st(p, 0); self.insts[i].ext.map.contains_key(&s) } ("map", "empty") => self.insts[i].ext.map.is_empty(), ("shared", "has") => { let s = self.st(p, 0); self.g.shared.contains_key(&s) }
            ("ini", "hasitem") => { let (g, k) = (self.st(p, 0), self.st(p, 1)); self.ini_get(i, &g, &k).is_some() } ("ini", "hasgroup") => { let g = self.st(p, 0); self.ini_read(i).iter().any(|x| x.0.eq_ignore_ascii_case(&g)) }
            ("file", "exists") => { let s = self.st(p, 0); self.path(&s).is_file() } ("file", "isdir") => { let s = self.st(p, 0); self.path(&s).is_dir() }
            ("clock", "running") => self.insts[i].ext.on, ("clock", "cmphour") => { use chrono::Timelike; self.cmp(p, 0, &Val::I(chrono::Local::now().hour() as i32)) }
            ("hiscore", "qualifies") => { let v = self.num(p, 0); let n = self.def(i).num("count") as usize; let e = &self.insts[i].ext; e.data.len() < n || e.data.last().is_some_and(|l| v > *l) }
            ("registry", "has") => { let s = self.st(p, 0); self.reg_get(i, &s).is_some() }
            ("button", "checked") => self.insts[i].ext.on, (_, "enabled") => self.insts[i].ext.enabled, ("button", "option") => { let v = Val::I(self.insts[i].ext.sel + 1); self.cmp(p, 0, &v) } ("edit", "focused") => self.insts[i].ext.focus, ("edit", "isnum") => self.insts[i].ext.text.trim().parse::<f64>().is_ok(), ("list" | "combo", "issel") => self.int(p, 0) == self.insts[i].ext.sel,
            ("panel", "hover") => { let (x, y) = (self.input.mx, self.input.my); self.hit(i, x, y) } ("picture", "loaded") => self.insts[i].custom.is_some(), ("particles", "emitting") => self.insts[i].ext.on,
            ("layerobj", "lvisible") => { let n = self.int(p, 0); self.layers.get((n - 1) as usize).is_some_and(|l| l.visible) } ("pathfind", "found") => !self.insts[i].ext.path.is_empty(), ("pathfind", "blocked") => { let (x, y) = (self.int(p, 0), self.int(p, 1)); self.cell(i, x, y).map_or(true, |k| self.insts[i].ext.grid[k]) }
            ("gamepad", "connected") => { let n = self.int(p, 0); self.input.pads.get((n - 1) as usize).is_some() } ("gamepad", "held") => { let (n, b) = (self.int(p, 0), self.int(p, 1)); self.input.pads.get((n - 1) as usize).is_some_and(|g| g.held[(b as usize).min(15)]) }
            ("download", "busy") => self.insts[i].ext.http.is_some(), ("net", "online") => self.insts[i].ext.net.as_ref().is_some_and(|n| n.peers() > 0), _ => return self.test_extra(i, c),
        })
    }
    fn cond_sys(&mut self, ev: usize, slot: usize, c: &CItem) -> Option<bool> {
        let p = &c.p; let pl = (c.obj.wrapping_sub(SYS_PLAYER1) as usize).min(3);
        Some(match (c.kind.id, c.id.as_str()) {
            ("special", "always") => true, ("special", "never") => false, ("special", "cmp" | "cmps") => { let v = self.val(p, 0); self.cmp(p, 1, &v) } ("special", "cmpgv") => { let n = self.int(p, 0) as usize; let v = self.g.values.get(n).cloned().unwrap_or_default(); self.cmp(p, 1, &v) } ("special", "cmpgs") => { let n = self.int(p, 0) as usize; let v = Val::S(self.g.strings.get(n).cloned().unwrap_or_default()); self.cmp(p, 1, &v) }
            ("special", "chance") => { let (a, b) = (self.num(p, 0), self.num(p, 1)); rnd(&mut self.rng) * b < a } ("special", "groupon") => self.group_ids(p, 0).iter().any(|g| self.groups[*g]), ("special", "focus") => self.input.focus, ("special", "fullscreen") => self.want_full.unwrap_or(self.app.fullscreen),
            ("special", "obstacleat") => { let (x, y) = (self.int(p, 0), self.int(p, 1)); self.obstacle_at(x, y, &|o| matches!(o, Obstacle::Solid | Obstacle::Platform)) } ("special", "ladderat") => { let (x, y) = (self.int(p, 0), self.int(p, 1)); self.obstacle_at(x, y, &|o| o == Obstacle::Ladder) }
            ("sound", "playing") => { let n = self.int(p, 0) as usize; self.app.sounds.get(n).is_some_and(|s| self.sound.name_playing(&s.name)) } ("sound", "chplaying") => { let n = self.int(p, 0); self.sound.playing(n) } ("sound", "chpaused") => { let n = self.int(p, 0); self.sound.paused(n) } ("sound", "anyplaying") => self.sound.any(), ("storyboard", "ispaused") => self.resumed,
            ("timer", "every") => { let v = self.num(p, 0).max(1.0); let now = self.timer; let l = self.st[ev].every.entry(slot).or_insert(0.0); if now - *l >= v { *l += ((now - *l) / v).floor() * v; true } else { false } }
            ("timer", "at") => { let v = self.num(p, 0); if self.timer < v { self.st[ev].at.remove(&slot); false } else { self.st[ev].at.insert(slot) } } ("timer", "greater") => self.timer > self.num(p, 0), ("timer", "less") => self.timer < self.num(p, 0), ("timer", "away") => self.idle >= self.num(p, 0),
            ("create", "total") => { let n = self.total(); self.cmp(p, 0, &Val::I(n)) } ("create", "nomoreall") => { let z = Self::zone(p, 0); !self.everything().iter().any(|i| self.in_zone(*i, &z)) } ("create", "countzoneall") => { let z = Self::zone(p, 0); let n = self.everything().iter().filter(|i| self.in_zone(**i, &z)).count() as i32; self.cmp(p, 1, &Val::I(n)) }
            ("create", "pickall") => { self.sel.clear(); true } ("create", "pickanyrandom") => { let l = self.everything(); if l.is_empty() { return Some(false); } let k = l[(rnd(&mut self.rng) * l.len() as f64) as usize]; self.pick_only(&[k]); true } ("create", "pickid") => { let v = self.int(p, 0); let l: Vec<_> = self.everything().into_iter().filter(|i| self.insts[*i].fixed == v).collect(); self.pick_only(&l); !l.is_empty() }
            ("create", "pickline") => { let (a, b, x, y) = (self.num(p, 0), self.num(p, 1), self.num(p, 2), self.num(p, 3)); let mut l = vec![]; for i in self.everything() { let r = self.bbox(i); if seg_box(a, b, x, y, r) { l.push(i); } } self.pick_only(&l); !l.is_empty() }
            ("input", "keyheld") => matches!(p.first(), Some(CP::R(Param::Key(k))) if self.input.down.contains(k)), ("input", "held") => self.input.buttons[(self.int(p, 0) as usize).min(2)], ("input", "over") => { let o = Self::objp(p, 0); let l = self.over(o); if c.not { return Some(!l.is_empty()); } let r = !l.is_empty(); self.set_sel(o, l); r } ("input", "inzone") => { let z = Self::zone(p, 0); let m = self.mouse(); m.0 >= z[0] && m.0 < z[2] && m.1 >= z[1] && m.1 < z[3] } ("input", "ptrvisible") => !self.hide_mouse,
            ("player", "joyheld") => self.joy(pl) >> (self.int(p, 0) & 7) & 1 == 1, ("player", "score") => { let v = Val::I(self.g.score[pl]); self.cmp(p, 0, &v) } ("player", "lives") => { let v = Val::I(self.g.lives[pl]); self.cmp(p, 0, &v) } _ => return None,
        })
    }
    pub(crate) fn everything(&self) -> Vec<usize> { (0..self.insts.len()).filter(|i| self.insts[*i].alive && !self.insts[*i].dying).collect() }
    pub fn total(&self) -> i32 { self.by_obj.values().map(Vec::len).sum::<usize>() as i32 }
    fn pick_only(&mut self, l: &[usize]) { let ids: Vec<ObjId> = self.by_obj.keys().copied().collect(); for o in ids { let v = l.iter().copied().filter(|i| self.insts[*i].obj == o).collect(); self.sel.insert(o, v); } }
}
const DEEP: &str = "Too many nested events: an endless loop was stopped";
fn seg_box(x0: f64, y0: f64, x1: f64, y1: f64, r: (f64, f64, f64, f64)) -> bool { let (mut a, mut b) = (0.0f64, 1.0f64); for (p, d, lo, hi) in [(x0, x1 - x0, r.0, r.2), (y0, y1 - y0, r.1, r.3)] { if d == 0.0 { if p < lo || p > hi { return false; } } else { let (t, u) = ((lo - p) / d, (hi - p) / d); a = a.max(t.min(u)); b = b.min(t.max(u)); } } a <= b }

