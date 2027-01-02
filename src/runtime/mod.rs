//! Runtime engine. `tick` advances one step and `draw` composes the image.
mod acts; mod events; mod exprs; pub mod extras; mod space; mod packs; pub mod data; pub mod os; pub mod services; pub mod online; pub mod wall; pub mod moves; pub mod sound; pub mod net;
use crate::{catalog::{self, TypeDef}, expr::*, gfx::*, model::*};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::{rc::Rc, sync::Arc, path::PathBuf};
pub use events::{Program, Trig};
pub use moves::Mv;

pub type Sel = HashMap<ObjId, Vec<usize>>;

#[derive(Clone, Default)]
pub struct Input { pub down: HashSet<String>, pub pressed: Vec<String>, pub mx: f64, pub my: f64, pub buttons: [bool; 3], pub clicks: Vec<(usize, bool)>, pub wheel: f64, pub focus: bool, pub dropped: Vec<String>, pub menu: Vec<String>, pub pads: Vec<Pad> }
#[derive(Clone, Default)]
pub struct Pad { pub name: String, pub axes: [f64; 4], pub held: [bool; 16], pub pressed: [bool; 16] }

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ext {
    pub on: bool, pub text: String, pub val: f64, pub min: f64, pub max: f64, pub sel: i32, pub color: Option<[u8; 3]>, pub color2: Option<[u8; 3]>, pub w: f64, pub h: f64,
    pub lines: Vec<String>, pub data: Vec<f64>, pub map: BTreeMap<String, Val>, pub idx: [i32; 3], pub dim: [usize; 3], pub file: String, pub group: String, pub item: String, pub key: String,
    pub surf: Option<Image>, pub parts: Vec<Part>, pub grid: Vec<bool>, pub path: Vec<(i32, i32)>, pub tweens: Vec<Tween>, pub acc: f64, pub rate: f64, pub ang: f64, pub spd: f64, pub mode: i32, pub fired: bool, pub font: Option<(String, f64)>, pub rng: u64, pub status: i32, pub err: String, pub off: (f64, f64), pub focus: bool, pub enabled: bool,
    #[serde(skip)] pub sub: Option<Box<Rt>>, #[serde(skip)] pub http: Option<std::sync::mpsc::Receiver<Result<(i32, String), String>>>, #[serde(skip)] pub net: Option<Box<net::Net>>, #[serde(skip)] pub want_focus: bool, #[serde(skip)] pub dialog: Option<std::sync::mpsc::Receiver<usize>>,
}
#[derive(Clone, Serialize, Deserialize)] pub struct Part { pub x: f64, pub y: f64, pub vx: f64, pub vy: f64, pub life: f64 }
#[derive(Clone, Serialize, Deserialize)] pub struct Tween { pub target: i32, pub from: (f64, f64), pub to: (f64, f64), pub t: f64, pub ms: f64, pub curve: i32 }

fn active() -> &'static TypeDef { catalog::get("active") }
#[derive(Serialize, Deserialize)]
pub struct Inst {
    pub obj: ObjId, pub fixed: i32, pub alive: bool, pub dying: bool, #[serde(skip, default = "active")] pub kind: &'static TypeDef,
    pub x: f64, pub y: f64, pub layer: usize, pub z: i64, pub visible: bool, pub flash: f64, pub flash_t: f64, pub ink: Ink, pub blend: i32, pub rgb: [u8; 3], pub shader: String, pub shader_p: f64, pub sx: f64, pub sy: f64, pub angle: f64,
    pub values: Vec<Val>, pub strings: Vec<String>, pub flags: u32, pub dir: i32, pub mv: Mv, pub ext: Ext,
    pub anim: usize, pub forced: bool, pub frame: usize, pub frame_forced: bool, pub anim_speed: Option<i32>, pub anim_dir: Option<i32>, pub anim_acc: f64, pub anim_on: bool, pub anim_done: bool, pub loops: i32,
    #[serde(default)] pub part: Option<crate::three::Part3>, pub fade: f64, pub inframe: bool, #[serde(skip)] pub cache: Option<Arc<Image>>, #[serde(skip)] pub custom: Option<Arc<Image>>,
}
pub struct Back { pub img: Arc<Image>, pub x: f64, pub y: f64, pub sx: f64, pub sy: f64, pub angle: f64, pub layer: usize, pub obstacle: Obstacle, pub ink: Ink, pub blend: i32, pub rgb: [u8; 3], pub shader: Shader, pub sp: f64, pub fine: bool, pub created: bool, pub scene: bool }
#[derive(Default, Serialize, Deserialize)]
pub struct Globals { pub values: Vec<Val>, pub strings: Vec<String>, pub score: [i32; 4], pub lives: [i32; 4], pub names: [String; 4], pub keys: Vec<Vec<String>>, pub shared: BTreeMap<String, Val>, pub objects: HashMap<ObjId, (Vec<Val>, Vec<String>, u32, Ext)> }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Go { Frame(usize), Restart, RestartApp, End }
pub struct RLayer { pub visible: bool, pub cx: f64, pub cy: f64, pub ox: f64, pub oy: f64, pub blend: i32, pub ink: Ink, pub wrap: (bool, bool), pub name: String }
struct Trans { kind: String, t: f64, ms: f64, old: Vec<u8>, out: bool, then: Option<Go>, color: [u8; 3] }
pub struct Timed { pub name: String, pub at: f64, pub every: f64, pub left: i32 }
#[derive(Clone, Default)] pub struct Prof { pub hits: u64, pub us: f64 }

pub struct Rt {
    pub app: Rc<App>, pub dir: PathBuf, pub frame_no: usize, pub g: Globals, pub insts: Vec<Inst>, pub by_obj: HashMap<ObjId, Vec<usize>>, pub backs: Vec<Back>, pub layers: Vec<RLayer>,
    pub(crate) prog: Rc<Program>, pub(crate) names: Rc<HashMap<String, ObjId>>, pub(crate) quals: HashMap<ObjId, Vec<ObjId>>, pub sel: Sel, pub(crate) cur: Option<(usize, usize)>, pub(crate) trig: Option<Trig>, pub(crate) depth: usize,
    pub(crate) st: Vec<events::EvState>, pub groups: Vec<bool>, pub(crate) loops: HashMap<String, (i32, bool)>, pub timed: Vec<Timed>,
    pub timer: f64, pub dt: f64, pub idle: f64, pub cam: (f64, f64), pub fw: f64, pub fh: f64, pub back: [u8; 3], pub fps: u32, pub paused: bool, pub resumed: bool, pub ended: bool, pub input: Input, pub(crate) ignore: [bool; 4], last_joy: [u8; 4],
    pub(crate) go: Option<Go>, trans: Option<Trans>, pub canvas: Canvas, pub fonts: Fonts, pub sound: sound::Mixer, pub title: Option<String>, pub want_full: Option<bool>, pub hide_mouse: bool, pub menu_state: HashMap<String, (bool, bool)>, pub popup: Option<(usize, f64, f64)>, pub question: Option<usize>,
    contacts: HashSet<(i32, i32)>, pub(crate) col_prev: Option<(usize, f64, f64)>, next_fixed: i32, next_z: i64, free: Vec<usize>, freed: Vec<usize>, pub(crate) rng: u64, had_lives: [bool; 4], pub log: Vec<String>, pub unhandled: BTreeSet<String>, pub headless: bool, nest: usize, pub prof: Vec<Prof>, pub profiling: bool, pub(crate) last_key: String, pub(crate) dropped: String, had_focus: bool, pub(crate) load: Option<Vec<u8>>, pub(crate) shots: Vec<(usize, PathBuf, Option<[i32; 4]>)>,
    /// Changes asked for the window, outside effects noted when headless and the speaking process.
    pub window: Vec<os::WindowCmd>, pub(crate) services: services::Services, pub effects: Vec<String>, pub(crate) voice: Option<std::process::Child>,
    pub toasts: Vec<(String, f64)>, pub space: Option<Box<space::Space>>, pub(crate) fx: extras::Fx, pub wall: wall::Wall,
}
pub(crate) fn rnd(s: &mut u64) -> f64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s >> 11) as f64 / (1u64 << 53) as f64 }
pub(crate) fn seed(n: i32) -> u64 { (n as u32 as u64).wrapping_add(1).wrapping_mul(0x9E3779B97F4A7C15) | 1 }
pub fn rand01(s: &mut u64) -> f64 { rnd(s) }
fn auto_seed() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1 }

impl Rt {
    pub fn new(app: App, dir: PathBuf, frame: usize, headless: bool) -> Self { let mut r = Self::build(Rc::new(app), dir, headless, 0); r.start(frame); r }
    fn build(app: Rc<App>, dir: PathBuf, headless: bool, nest: usize) -> Self {
        let mut names: HashMap<String, ObjId> = app.objects.iter().map(|o| (o.name.clone(), o.id)).collect();
        for i in 1..=10 { names.entry(system_name(i)).or_insert(i); } for q in 0..NUM_QUALIFIERS { names.entry(qualifier_name(&app, q)).or_insert(QUALIFIER_BASE + q); }
        let mut quals: HashMap<ObjId, Vec<ObjId>> = HashMap::new(); for o in &app.objects { for q in &o.qualifiers { quals.entry(QUALIFIER_BASE + q).or_default().push(o.id); } }
        let mut r = Self { dir, frame_no: 0, g: Globals::default(), insts: vec![], by_obj: HashMap::new(), backs: vec![], layers: vec![], prog: Rc::new(Program::default()), names: Rc::new(names), quals, sel: Sel::new(), cur: None, trig: None, depth: 0, st: vec![], groups: vec![], loops: HashMap::new(), timed: vec![],
            timer: 0.0, dt: 16.0, idle: 0.0, cam: (0.0, 0.0), fw: 0.0, fh: 0.0, back: [255; 3], fps: app.fps.clamp(1, 1000), paused: false, resumed: false, ended: false, input: Input { focus: true, ..Default::default() }, ignore: [false; 4], last_joy: [0; 4], go: None, trans: None, canvas: Canvas::new(app.w as i32, app.h as i32), fonts: Fonts::new(), sound: sound::Mixer::new(headless), title: None, want_full: None, hide_mouse: false, menu_state: HashMap::new(), popup: None, question: None,
            contacts: HashSet::new(), col_prev: None, next_fixed: 1, next_z: 0, free: vec![], freed: vec![], rng: auto_seed(), had_lives: [true; 4], log: vec![], unhandled: BTreeSet::new(), headless, nest, prof: vec![], profiling: false, last_key: String::new(), dropped: String::new(), had_focus: true, load: None, shots: vec![], window: vec![], services: Default::default(), effects: vec![], voice: None, toasts: vec![], space: None, fx: Default::default(), wall: wall::Wall::new(headless), app };
        r.init_globals(); r
    }
    fn init_globals(&mut self) {
        let a = &self.app; let shared = std::mem::take(&mut self.g.shared);
        self.g = Globals { values: a.gvalues.iter().map(|v| Val::num(v.1)).collect(), strings: a.gstrings.iter().map(|v| v.1.clone()).collect(), score: [a.score; 4], lives: [a.lives; 4], names: std::array::from_fn(|i| format!("Player {}", i + 1)), keys: a.players.iter().map(|p| p.keys.clone()).collect(), shared, objects: HashMap::new() };
    }
    pub fn frame(&self) -> &Frame { &self.app.frames[self.frame_no] }
    pub fn def(&self, i: usize) -> Rc<ObjectDef> { let id = self.insts[i].obj; self.prog.defs.get(&id).cloned().unwrap_or_default() }
    pub fn path(&self, s: &str) -> PathBuf { let p = if cfg!(windows) { PathBuf::from(s) } else { PathBuf::from(s.replace('\\', "/")) }; if p.is_absolute() { p } else { self.dir.join(p) } }

    pub fn start(&mut self, n: usize) {
        self.store_globals(); let n = n.min(self.app.frames.len() - 1); self.frame_no = n; let app = self.app.clone(); let f = &app.frames[n];
        self.space = None; self.services = Default::default(); self.insts.clear(); self.by_obj.clear(); self.backs.clear(); self.sel.clear(); self.loops.clear(); self.timed.clear(); self.contacts.clear(); self.free.clear(); self.freed.clear(); self.cur = None; self.trig = None; self.col_prev = None; self.popup = None; self.question = None; self.next_z = 0; self.toasts.clear(); self.fx = Default::default();
        self.prog = Rc::new(Program::compile(&app, n)); self.st = vec![Default::default(); self.prog.evs.len()]; self.groups = self.prog.groups.iter().map(|g| g.1).collect(); self.prof = vec![Prof::default(); self.prog.evs.len()];
        self.timer = 0.0; self.cam = (0.0, 0.0); self.fw = f.w as f64; self.fh = f.h as f64; self.back = f.back; self.paused = false; self.go = None; self.ignore = [false; 4]; self.had_lives = self.g.lives.map(|l| l > 0);
        if f.seed >= 0 { self.rng = seed(f.seed); }
        if !app.sounds_over_frames { self.sound.stop_all(); }
        self.layers = f.layers.iter().map(|l| RLayer { visible: l.visible, cx: l.cx, cy: l.cy, ox: 0.0, oy: 0.0, blend: l.blend, ink: l.ink, wrap: (l.wrap_h, l.wrap_v), name: l.name.clone() }).collect();
        let mut place = f.instances.clone();
        if f.include_frame > 0 && f.include_frame as usize != n + 1 { if let Some(o) = app.frames.get(f.include_frame as usize - 1) { place.extend(o.instances.iter().cloned()); } }
        for i in &place { let Some(d) = self.prog.defs.get(&i.obj).cloned() else { continue }; if catalog::get(&d.kind).is_static() { self.add_static(&d, i); } else if d.create_at_start { if let Some(k) = self.create(i.obj, i.x, i.y, i.layer) { let t = &mut self.insts[k]; t.sx = i.sx; t.sy = i.sy; t.angle = i.angle; } } }
        for p in &f.parts { if self.prog.defs.get(&p.obj).is_some_and(|d| d.create_at_start) { if let Some(k) = self.create(p.obj, 0.0, 0.0, 0) { let id = self.insts[k].fixed; if let Some(s) = &mut self.space { s.forget(id); } self.set_part(k, p.clone()); } } }
        self.link_parents();
        self.fire_sys(SYS_STORY, "start");
        for q in 0..self.insts.len() { if self.insts[q].kind.id == "question" && self.def(q).flag("atstart") { self.question = Some(q); } }
        if f.fade_in.kind != "none" && self.nest == 0 { let mut old = vec![0; self.canvas.px.len()]; old.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[f.fade_in.color[0], f.fade_in.color[1], f.fade_in.color[2], 255])); self.trans = Some(Trans { kind: f.fade_in.kind.clone(), t: 0.0, ms: f.fade_in.ms.max(1) as f64, old, out: false, then: None, color: f.fade_in.color }); }
    }
    fn store_globals(&mut self) { for i in 0..self.insts.len() { if self.insts[i].alive && (self.def(i).global || self.def(i).flag("global")) { let t = &self.insts[i]; let mut e = t.ext.clone_data(); e.surf = None; self.g.objects.insert(t.obj, (t.values.clone(), t.strings.clone(), t.flags, e)); } } }
    fn add_static(&mut self, d: &ObjectDef, i: &Instance) { let img = self.static_image(d); self.backs.push(Back { img, x: i.x, y: i.y, sx: i.sx, sy: i.sy, angle: i.angle, layer: i.layer, obstacle: OBSTACLES[(d.num("obstacle") as usize).min(3)].0, ink: d.ink, blend: d.blend, rgb: d.rgb, shader: shader(&d.shader), sp: d.shader_p, fine: d.fine, created: false, scene: false }); }
    pub fn static_image(&self, d: &ObjectDef) -> Arc<Image> { static_image(&self.app, d) }

    pub fn create(&mut self, obj: ObjId, x: f64, y: f64, layer: usize) -> Option<usize> {
        let d = self.prog.defs.get(&obj)?.clone(); let kind = catalog::get(&d.kind); if kind.is_static() { return None; }
        if self.by_obj.values().map(Vec::len).sum::<usize>() >= self.frame().max_objects as usize { return None; }
        let mut t = Inst { obj, fixed: self.next_fixed, alive: true, dying: false, kind, x, y, layer: layer.min(self.layers.len() - 1), z: self.next_z, visible: d.visible, flash: 0.0, flash_t: 0.0, ink: d.ink, blend: d.blend, rgb: d.rgb, shader: d.shader.clone(), shader_p: d.shader_p, sx: 1.0, sy: 1.0, angle: 0.0,
            values: d.values.iter().map(|v| Val::num(v.1)).collect(), strings: d.strings.iter().map(|v| v.1.clone()).collect(), flags: d.flags.iter().enumerate().fold(0, |a, (i, f)| a | (f.1 as u32) << (i & 31)), dir: 0, mv: Mv::default(), ext: Ext { enabled: true, ..Default::default() },
            anim: 0, forced: false, frame: 0, frame_forced: false, anim_speed: None, anim_dir: None, anim_acc: 0.0, anim_on: true, anim_done: false, loops: 0, part: None, fade: if d.fade_in.kind == "none" { 0.0 } else { -1.0 }, inframe: true, cache: None, custom: None };
        self.next_fixed += 1; self.next_z += 1;
        self.init_ext(&d, &mut t);
        if d.global || d.flag("global") { if let Some(g) = self.g.objects.get(&obj) { t.values = g.0.clone(); t.strings = g.1.clone(); t.flags = g.2; let mut e = g.3.clone_data(); e.enabled = true; if e.surf.is_none() { e.surf = t.ext.surf.take(); } t.ext = e; } }
        if d.anims.get(3).is_some_and(|a| a.dirs.values().any(|d| !d.frames.is_empty())) { t.anim = 3; t.forced = true; }
        let k = match self.free.pop() { Some(k) => { self.insts[k] = t; k } None => { self.insts.push(t); self.insts.len() - 1 } };
        self.by_obj.entry(obj).or_default().push(k); if kind.has("three") { let p = self.new_part(obj); self.set_part(k, p); } self.set_movement(k, 0); let (w, h) = (self.fw, self.fh); let b = self.bbox(k); self.insts[k].inframe = !(b.2 <= 0.0 || b.3 <= 0.0 || b.0 >= w || b.1 >= h);
        Some(k)
    }
    fn init_ext(&mut self, d: &ObjectDef, t: &mut Inst) {
        let e = &mut t.ext; e.w = d.num("w"); e.h = d.num("h"); e.on = d.flag("on"); e.rng = auto_seed() ^ (t.fixed as u64) << 20;
        match d.kind.as_str() {
            "string" => { e.lines = d.list("paras"); e.text = e.lines.first().cloned().unwrap_or_default(); }
            "counter" | "slider" => { e.min = d.num("min"); e.max = d.num("max"); e.val = d.num("init").clamp(e.min.min(e.max), e.max.max(e.min)); }
            "question" => { e.text = d.text("question"); e.lines = d.list("answers"); } "richtext" | "panel" | "button" | "edit" => { e.text = d.text("text"); e.lines = d.list("options"); }
            "array" => { e.dim = [d.num("w").clamp(1.0, 4096.0) as usize, d.num("h").clamp(1.0, 4096.0) as usize, d.num("d").clamp(1.0, 256.0) as usize]; let n = e.dim.iter().product::<usize>().min(4_000_000); if d.flag("textual") { e.lines = vec![String::new(); n]; } else { e.data = vec![0.0; n]; } }
            "ini" => e.file = d.text("file"), "hiscore" => { e.file = d.text("file"); let p = self.path(&e.file); if let Ok(v) = std::fs::read(p).map_err(|_| ()).and_then(|b| serde_json::from_slice::<Vec<(String, f64)>>(&b).map_err(|_| ())) { e.lines = v.iter().map(|x| x.0.clone()).collect(); e.data = v.iter().map(|x| x.1).collect(); } }
            "registry" => e.key = d.text("key"), "parser" => { e.text = d.text("text"); e.group = d.text("delims"); }
            "clock" => { e.on = matches!(d.num("mode") as i32, 3 | 4); e.max = d.num("secs") * 1000.0; } "random" => if d.num("seed") != 0.0 { e.rng = seed(d.num("seed") as i32); }
            "list" | "combo" => { e.lines = d.list("lines"); if d.flag("sort") { e.lines.sort(); } e.data = vec![0.0; e.lines.len()]; } "tree" | "popup" => e.lines = d.list("lines"),
            "surface" => { let c = d.color("back"); e.surf = Some(Image::filled((e.w as u32).clamp(1, 8192), (e.h as u32).clamp(1, 8192), [c[0], c[1], c[2], if d.flag("opaque") { 255 } else { 0 }])); }
            "particles" => { e.rate = d.num("rate"); e.ang = d.num("pangle"); e.spd = d.num("pspeed"); } "lens" => { e.mode = d.num("mode") as i32; e.val = d.num("amount"); }
            "pathfind" => { e.dim = [d.num("w").clamp(1.0, 2000.0) as usize, d.num("h").clamp(1.0, 2000.0) as usize, 1]; e.grid = vec![false; e.dim[0] * e.dim[1]]; } "physics" => { e.off = (d.num("gx"), d.num("gy")); e.val = d.num("damp"); } "magnet" | "fan" => e.val = d.num("force"),
            "subapp" => if self.nest < 3 { let mut s = Rt::build(self.app.clone(), self.dir.clone(), self.headless, self.nest + 1); s.canvas = Canvas::new((e.w as i32).clamp(1, 4096), (e.h as i32).clamp(1, 4096)); if d.flag("share") { s.g = self.g.clone(); } s.start((d.num("frame") as usize).saturating_sub(1)); e.sub = Some(Box::new(s)); }, _ => {}
        }
        self.init_extra(d, t);
        if d.kind == "picture" { t.custom = self.app.images.get(&d.img("image")).cloned(); }
    }
    pub(crate) fn destroy(&mut self, i: usize) {
        if !self.insts[i].alive || self.insts[i].dying { return; } let d = self.def(i); self.insts[i].dying = true;
        if d.anims.get(4).is_some_and(|a| a.dirs.values().any(|d| !d.frames.is_empty())) { let t = &mut self.insts[i]; t.anim = 4; t.frame = 0; t.loops = 0; t.anim_done = false; t.forced = true; t.anim_on = true; t.frame_forced = false; t.mv.moving = false; t.mv.kind = "static".into(); }
        else if d.fade_out.kind != "none" { self.insts[i].fade = 1.0; self.insts[i].mv.kind = "static".into(); } else { self.freed.push(i); }
        // It leaves the selection lists, but the current selection can still read it.
        if let Some(v) = self.by_obj.get_mut(&self.insts[i].obj) { v.retain(|k| *k != i); }
        if self.question == Some(i) { self.question = None; } if self.popup.is_some_and(|p| p.0 == i) { self.popup = None; }
    }
    pub fn members(&self, o: ObjId) -> Vec<ObjId> { if is_qualifier(o) { self.quals.get(&o).cloned().unwrap_or_default() } else { vec![o] } }
    pub fn all_of(&self, o: ObjId) -> Vec<usize> { if is_qualifier(o) { self.members(o).iter().flat_map(|m| self.by_obj.get(m).into_iter().flatten().copied()).collect() } else { self.by_obj.get(&o).cloned().unwrap_or_default() } }
    pub(crate) fn is_a(&self, i: usize, o: ObjId) -> bool { self.insts[i].obj == o || (is_qualifier(o) && self.quals.get(&o).is_some_and(|q| q.contains(&self.insts[i].obj))) }

    /// Current image of an object (with its hot spot).
    pub fn image_of(&mut self, i: usize) -> Arc<Image> {
        if let Some(c) = &self.insts[i].custom { return c.clone(); } let kind = self.insts[i].kind.id;
        if kind == "active" { let d = self.def(i); let t = &self.insts[i]; if let Some(id) = anim_dir(&d, t.anim, t.anim_dir.unwrap_or(t.dir)).and_then(|a| a.frames.get(t.frame.min(a.frames.len().max(1) - 1)).copied()) { if let Some(im) = self.app.images.get(&id) { return im.clone(); } } return empty(); }
        if let Some(c) = &self.insts[i].cache { return c.clone(); }
        let im = Arc::new(self.render(i)); self.insts[i].cache = Some(im.clone()); im
    }
    pub(crate) fn dirty(&mut self, i: usize) { self.insts[i].cache = None; }
    fn render(&mut self, i: usize) -> Image {
        let d = self.def(i); let k = self.insts[i].kind; let e = &self.insts[i].ext; if k.has("hiddenext") { return Image::new(1, 1); }
        if let ("surface", Some(s)) = (k.id, &e.surf) { return s.clone(); }
        let (w, h) = (e.w.clamp(1.0, 4096.0), e.h.clamp(1.0, 4096.0)); let mut im = Image::new(w as u32, h as u32); if k.has("control") { return im; }
        let (fname, fsize) = e.font.clone().unwrap_or((d.text("font"), d.num("size"))); let color = e.color.unwrap_or(d.color("color")); let c2 = e.color2.unwrap_or(d.color("color2"));
        let st = TextStyle { font: &fname, size: fsize.max(1.0), bold: d.flag("bold"), italic: d.flag("italic"), color, h: d.num("halign") as i32, v: d.num("valign") as i32 };
        match k.id {
            "string" => { let t = e.text.clone(); self.fonts.draw(&mut im, &t, 0.0, 0.0, w, h, &st); }
            "counter" => { let (v, mn, mx) = (e.val, e.min, e.max); match d.num("mode") as i32 {
                0 => {} 2 | 3 => { let vert = d.num("mode") == 2.0; let mut r = if mx > mn { ((v - mn) / (mx - mn)).clamp(0.0, 1.0) } else { 0.0 }; let inv = d.flag("inverse"); let (iw, ih) = (im.w as i32, im.h as i32); let n = if vert { ih } else { iw }; r *= n as f64;
                    for y in 0..ih { for x in 0..iw { let p = if vert { ih - 1 - y } else { x }; let q = if inv { n - 1 - p } else { p }; if (q as f64) < r { let t = p as f64 / n as f64; im.set(x, y, [mix(color[0], c2[0], t), mix(color[1], c2[1], t), mix(color[2], c2[2], t), 255]); } } } }
                _ => { let dc = d.num("decimals") as i32; let t = pad_num(v, d.num("digits") as usize, dc); self.fonts.draw(&mut im, &t, 0.0, 0.0, w, h, &TextStyle { h: 2, v: 1, ..st }); } } }
            "score" | "lives" => { let p = (d.num("player") as usize).clamp(1, 4) - 1; if k.id == "lives" && d.num("mode") == 0.0 { if let Some(ic) = self.app.images.get(&d.img("image")).cloned() { let s = (h / ic.h as f64).min(1.0); let ic = resize(&ic, (ic.w as f64 * s) as u32, (ic.h as f64 * s) as u32, true); let n = self.g.lives[p].clamp(0, 200); for q in 0..n { let (cx, cy) = (q * (ic.w as i32 + 2), 0); for y in 0..ic.h as i32 { for x in 0..ic.w as i32 { im.set(cx + x, cy + y, ic.get(x, y)); } } } } }
                else { let v = if k.id == "score" { self.g.score[p] } else { self.g.lives[p] }; self.fonts.draw(&mut im, &pad_num(v as f64, d.num("digits") as usize, -1), 0.0, 0.0, w, h, &TextStyle { h: 2, v: 1, ..st }); } }
            "question" => if self.question == Some(i) { let c = d.color("back"); let (q, a) = (e.text.clone(), e.lines.clone()); rect(&mut im, 0, 0, w as i32, h as i32, [c[0], c[1], c[2], 255]); self.fonts.draw(&mut im, &q, 8.0, 4.0, w - 16.0, h, &st); for (n, r) in a.iter().enumerate() { let (y0, rh) = answer_row(h, a.len(), n); rect(&mut im, 8, y0 as i32, w as i32 - 16, rh as i32 - 4, [255, 255, 255, 255]); self.fonts.draw(&mut im, r.trim_start_matches('*'), 14.0, y0, w - 28.0, rh - 4.0, &TextStyle { v: 1, ..st }); } }
            "richtext" => { if d.flag("opaque") { let c = d.color("back"); rect(&mut im, 0, 0, w as i32, h as i32, [c[0], c[1], c[2], 255]); } let (t, s) = (e.text.clone(), e.sel.max(0) as usize); self.rich(&mut im, &t, s, w, h, &st); }
            "panel" => { let c = e.color2.unwrap_or(d.color("back")); let b = d.color("bcolor"); let r = d.num("radius"); let mode = d.num("border") as i32; let op = d.flag("opaque"); let t = e.text.clone();
                for y in 0..im.h as i32 { for x in 0..im.w as i32 { let (px, py) = (x as f64 + 0.5, y as f64 + 0.5); let q = |ins: f64| { let r = (r - ins).max(0.0); let (cx, cy) = (px.clamp(ins + r, (w - ins - r).max(ins + r)), py.clamp(ins + r, (h - ins - r).max(ins + r))); (px - cx).hypot(py - cy) <= r.max(0.5) && px > ins && py > ins && px < w - ins && py < h - ins };
                    if !q(0.0) { continue; } let bw = match mode { 0 => 0.0, 1 => 1.0, _ => 2.0 }; if mode > 0 && !q(bw) { let light = (px + py * w / h < w) == (mode == 2); im.set(x, y, if mode == 1 { [b[0], b[1], b[2], 255] } else if light { [mix(b[0], 255, 0.7), mix(b[1], 255, 0.7), mix(b[2], 255, 0.7), 255] } else { [b[0], b[1], b[2], 255] }); } else if op { im.set(x, y, [c[0], c[1], c[2], 255]); } } }
                self.fonts.draw(&mut im, &t, 6.0, 4.0, w - 12.0, h - 8.0, &st); }
            "clock" => { let now = chrono::Local::now(); let ms = |v: f64| { let s = (v / 1000.0) as i64; format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }; let mode = d.num("mode") as i32;
                if mode == 2 { use chrono::Timelike; let r = w.min(h) / 2.0; let (cx, cy) = (w / 2.0, h / 2.0); let c = [color[0], color[1], color[2], 255]; ellipse(&mut im, cx - r, cy - r, r * 2.0, r * 2.0, c, Some(2.0)); for (a, l, t) in [((now.hour() % 12) as f64 / 12.0 + now.minute() as f64 / 720.0, 0.5, 3.0), (now.minute() as f64 / 60.0, 0.75, 2.0), (now.second() as f64 / 60.0, 0.85, 1.0)] { let q = a * std::f64::consts::TAU; line(&mut im, cx, cy, cx + q.sin() * r * l, cy - q.cos() * r * l, c, t); } }
                else { let t = match mode { 0 => now.format("%H:%M:%S").to_string(), 1 => now.format("%d/%m/%Y").to_string(), 3 => ms(e.val), 4 => ms((e.max - e.val).max(0.0) + 999.0), _ => String::new() }; self.fonts.draw(&mut im, &t, 0.0, 0.0, w, h, &TextStyle { h: 1, v: 1, ..st }); } }
            "hiscore" => { let rows: Vec<_> = e.lines.iter().cloned().zip(e.data.clone()).collect(); let lh = self.fonts.line_h(&st); for (n, (a, b)) in rows.iter().enumerate().take(d.num("count") as usize) { let y = n as f64 * lh; self.fonts.draw(&mut im, &format!("{}. {a}", n + 1), 0.0, y, w * 0.7, lh, &st); self.fonts.draw(&mut im, &Val::num(*b).to_string(), w * 0.7, y, w * 0.3, lh, &TextStyle { h: 2, ..st }); } }
            "subapp" => if let Some(s) = &self.insts[i].ext.sub { if im.px.len() == s.canvas.px.len() { im.px.copy_from_slice(&s.canvas.px); } },
            _ => {}
        }
        im
    }
    /// Simple markup: *bold*, _italic_, {red} or {#rrggbb}, and {} to go back.
    fn rich(&mut self, im: &mut Image, t: &str, skip: usize, w: f64, h: f64, st: &TextStyle) {
        let lh = self.fonts.line_h(st); let mut y = 2.0; let (mut b, mut it, mut col) = (st.bold, st.italic, st.color);
        for (n, l) in t.replace('\r', "").split('\n').enumerate() { let mut x = 4.0; let mut word = String::new(); let mut cs = l.chars().chain([' ', '\0']).peekable();
            while let Some(c) = cs.next() {
                if !matches!(c, '*' | '_' | '{' | ' ' | '\0') { word.push(c); continue; }
                if c == ' ' { word.push(' '); }
                if !word.is_empty() { let s = TextStyle { bold: b, italic: it, color: col, h: 0, v: 0, ..*st }; let ww = self.fonts.measure(&word, &s).0; if x + ww > w - 4.0 && x > 4.0 { x = 4.0; if n >= skip { y += lh; } } if n >= skip && y < h { self.fonts.draw(im, &word, x, y, f64::MAX, lh, &s); } x += ww; word.clear(); }
                match c { '*' => b = !b, '_' => it = !it, '{' => { let n: String = cs.by_ref().take_while(|c| *c != '}').collect(); col = match n.as_str() { "red" | "rojo" => [200, 40, 40], "green" | "verde" => [30, 140, 60], "blue" | "azul" => [40, 80, 200], "gray" | "grey" | "gris" => [120; 3], h if h.len() == 7 && h.starts_with('#') => i32::from_str_radix(&h[1..], 16).map_or(st.color, |v| [(v >> 16) as u8, (v >> 8) as u8, v as u8]), _ => st.color }; } _ => {} }
            }
            if n >= skip { y += lh; }
        }
    }
    pub fn bbox(&mut self, i: usize) -> (f64, f64, f64, f64) { let im = self.image_of(i); let t = &self.insts[i]; bounds(&im, t.x, t.y, t.sx, t.sy, t.angle) }
    pub(crate) fn overlap(&mut self, a: usize, b: usize) -> bool {
        if a == b || self.insts[b].dying || !self.insts[b].alive { return false; }
        let (p, q) = (self.bbox(a), self.bbox(b)); let r = (p.0.max(q.0), p.1.max(q.1), p.2.min(q.2), p.3.min(q.3)); if r.0 >= r.2 || r.1 >= r.3 { return false; }
        let fine = |s: &Self, i: usize| s.def(i).fine && matches!(s.insts[i].kind.id, "active" | "picture" | "surface"); let (fa, fb) = (fine(self, a), fine(self, b)); if !fa && !fb { return true; }
        let (ia, ib) = (self.image_of(a), self.image_of(b)); let (ta, tb) = (&self.insts[a], &self.insts[b]);
        for y in r.1.floor() as i32..r.3.ceil() as i32 { for x in r.0.floor() as i32..r.2.ceil() as i32 { if (!fa || sample(&ia, ta.x, ta.y, ta.sx, ta.sy, ta.angle, x, y)[3] > 64) && (!fb || sample(&ib, tb.x, tb.y, tb.sx, tb.sy, tb.angle, x, y)[3] > 64) { return true; } } }
        false
    }
    pub fn hit(&mut self, i: usize, x: f64, y: f64) -> bool {
        if self.insts[i].part.is_some() { return self.hit3(i, x, y); }
        let (x, y) = { let t = &self.insts[i]; let s = self.origin(t.layer, i); (x + s.0, y + s.1) }; let b = self.bbox(i); if x < b.0 || y < b.1 || x >= b.2 || y >= b.3 { return false; }
        if !self.def(i).fine || !matches!(self.insts[i].kind.id, "active" | "picture") { return true; } let im = self.image_of(i); let t = &self.insts[i]; sample(&im, t.x, t.y, t.sx, t.sy, t.angle, x.floor() as i32, y.floor() as i32)[3] > 0
    }
    /// Offset from screen to frame coordinates for an object.
    pub fn origin(&self, layer: usize, i: usize) -> (f64, f64) { if !self.prog.defs.get(&self.insts[i].obj).map_or(true, |d| d.follow_frame) { return (0.0, 0.0); } self.layer_origin(layer) }
    fn layer_origin(&self, l: usize) -> (f64, f64) { let l = &self.layers[l]; ((self.cam.0 * l.cx).floor() - l.ox, (self.cam.1 * l.cy).floor() - l.oy) }
    pub(crate) fn obstacle_at(&self, x: i32, y: i32, f: &dyn Fn(Obstacle) -> bool) -> bool {
        self.backs.iter().any(|b| { if !f(b.obstacle) { return false; } let l = &self.layers[b.layer.min(self.layers.len() - 1)]; if !l.visible || l.cx != 1.0 || l.cy != 1.0 { return false; } let r = bounds(&b.img, b.x, b.y, b.sx, b.sy, b.angle); let (p, q) = (x as f64 + 0.5, y as f64 + 0.5); p >= r.0 && p < r.2 && q >= r.1 && q < r.3 && (!b.fine || sample(&b.img, b.x, b.y, b.sx, b.sy, b.angle, x, y)[3] > 64) })
    }
    pub(crate) fn overlap_back(&mut self, i: usize, f: &dyn Fn(Obstacle) -> bool) -> bool {
        let r = self.bbox(i); let near: Vec<usize> = self.backs.iter().enumerate().filter(|(_, b)| { if !f(b.obstacle) { return false; } let l = &self.layers[b.layer.min(self.layers.len() - 1)]; let q = bounds(&b.img, b.x, b.y, b.sx, b.sy, b.angle); l.visible && l.cx == 1.0 && l.cy == 1.0 && r.0 < q.2 && r.1 < q.3 && q.0 < r.2 && q.1 < r.3 }).map(|x| x.0).collect();
        if near.is_empty() { return false; } let im = self.image_of(i); let fine = self.def(i).fine && self.insts[i].kind.id == "active"; let t = &self.insts[i];
        near.iter().any(|b| { let b = &self.backs[*b]; let q = bounds(&b.img, b.x, b.y, b.sx, b.sy, b.angle); if !fine && !b.fine { return true; }
            (r.1.max(q.1).floor() as i32..r.3.min(q.3).ceil() as i32).any(|y| (r.0.max(q.0).floor() as i32..r.2.min(q.2).ceil() as i32).any(|x| (!fine || sample(&im, t.x, t.y, t.sx, t.sy, t.angle, x, y)[3] > 64) && (!b.fine || sample(&b.img, b.x, b.y, b.sx, b.sy, b.angle, x, y)[3] > 64))) })
    }
    pub fn mouse(&self) -> (f64, f64) { (self.input.mx + self.cam.0.floor(), self.input.my + self.cam.1.floor()) }
    pub fn set_cam(&mut self, cx: Option<f64>, cy: Option<f64>) {
        let f = self.frame(); let vw = if f.vw < 0 { f64::MAX } else { self.fw.max(f.vw as f64) }; let vh = if f.vh < 0 { f64::MAX } else { self.fh.max(f.vh as f64) }; let (w, h) = (self.canvas.w as f64, self.canvas.h as f64);
        if let Some(x) = cx { self.cam.0 = (x - w / 2.0).clamp(0.0, (vw - w).max(0.0)); } if let Some(y) = cy { self.cam.1 = (y - h / 2.0).clamp(0.0, (vh - h).max(0.0)); }
    }
    /// Control keys of a player: up, down, left, right and four buttons.
    pub(crate) fn joy(&self, p: usize) -> u8 {
        let p = p.min(3); if self.ignore[p] { return 0; } let mut m = 0; let dev = self.app.players[p].device;
        if dev == 0 { for (i, k) in self.g.keys[p].iter().enumerate().take(8) { if self.input.down.contains(k) { m |= 1 << i; } } }
        else if let Some(g) = self.input.pads.get(dev as usize - 1) { if g.axes[1] > 0.4 || g.held[12] { m |= 1 } if g.axes[1] < -0.4 || g.held[13] { m |= 2 } if g.axes[0] < -0.4 || g.held[14] { m |= 4 } if g.axes[0] > 0.4 || g.held[15] { m |= 8 } for b in 0..4 { if g.held[b] { m |= 16 << b } } }
        m
    }

    pub fn tick(&mut self, dt: f64, input: Input) {
        if self.ended { return; } let dt = dt.clamp(0.0, 250.0); self.dt = dt;
        if !input.pressed.is_empty() || !input.clicks.is_empty() || input.mx != self.input.mx || input.my != self.input.my { self.idle = 0.0 } else { self.idle += dt }
        self.input = input;
        if let Some(t) = &mut self.trans { t.t += dt; if t.t < t.ms { return; } let t = self.trans.take().unwrap(); if let Some(g) = t.then { self.apply_go(g); return; } }
        if self.paused { if self.nest == 0 && !self.input.pressed.is_empty() { self.paused = false; self.resumed = true; } else { return; } }
        let blocked = self.overlays(); if self.after() { return; } if blocked { self.reap(); return; }
        if let Some(q) = self.question { self.answer(q); if self.question.is_some() && self.def(q).flag("pause") { return; } }
        self.timer += dt; self.triggers(); if self.after() { return; }
        self.update_ext(); self.update_packs(); self.update_services(); self.move_all(); self.solve_joints(); self.step3(); if self.after() { return; }
        self.run_list(); self.resumed = false; self.after_events();
        self.animate(); self.reap(); self.after();
    }
    fn after_events(&mut self) { for p in 0..4 { let h = self.g.lives[p] > 0; if self.had_lives[p] && !h { self.fire_sys(SYS_PLAYER1 + p as u32, "nolives"); } self.had_lives[p] = h; } }
    fn after(&mut self) -> bool {
        if let Some(b) = self.load.take() { if let Err(e) = self.load_state(&b) { self.log.push(format!("Load game: {e}")); return false; } return true; }
        let Some(g) = self.go.take() else { return false };
        self.fire_sys(SYS_STORY, "end"); if g == Go::End { self.fire_sys(SYS_STORY, "endapp"); } self.go = None; let f = self.frame().fade_out.clone();
        if f.kind != "none" && self.nest == 0 && !self.headless { self.draw(); self.trans = Some(Trans { kind: f.kind, t: 0.0, ms: f.ms.max(1) as f64, old: self.canvas.px.clone(), out: true, then: Some(g), color: f.color }); } else { self.apply_go(g); } true
    }
    fn apply_go(&mut self, g: Go) { match g { Go::Frame(n) => if n < self.app.frames.len() { self.start(n) } else { self.fire_sys(SYS_STORY, "endapp"); self.ended = true; self.sound.stop_all(); self.wall.finish(); }, Go::Restart => self.start(self.frame_no), Go::RestartApp => { self.insts.clear(); self.init_globals(); self.start(0) } Go::End => { self.ended = true; self.sound.stop_all(); self.wall.finish(); } } }
    fn answer(&mut self, q: usize) {
        if !self.input.clicks.iter().any(|c| c.0 == 0) { return; } let o = self.origin(self.insts[q].layer, q); let (x, y) = (self.input.mx + o.0 - self.insts[q].x, self.input.my + o.1 - self.insts[q].y); let e = &self.insts[q].ext; let (w, h, a) = (e.w, e.h, e.lines.clone());
        for n in 0..a.len() { let (y0, rh) = answer_row(h, a.len(), n); if x >= 8.0 && x < w - 8.0 && y >= y0 && y < y0 + rh - 4.0 { self.question = None; self.input.clicks.clear(); self.insts[q].ext.sel = n as i32 + 1; self.dirty(q); self.fire_inst(q, "answer", Val::I(n as i32 + 1)); self.fire_inst(q, if a[n].starts_with('*') { "correct" } else { "wrong" }, Val::I(0)); return; } }
    }
    fn triggers(&mut self) {
        let inp = self.input.clone();
        if inp.focus != self.had_focus { self.had_focus = inp.focus; if self.app.mute_unfocused { self.sound.mute(!inp.focus); } self.fire_sys(SYS_SPECIAL, if inp.focus { "gotfocus" } else { "lostfocus" }); }
        for k in &inp.pressed { self.last_key = k.clone(); self.fire(Trig { obj: SYS_INPUT, id: "keydown", val: Val::S(k.clone()), ..Trig::default() }); self.fire_sys(SYS_INPUT, "anykey"); }
        for (b, dbl) in &inp.clicks { if *dbl { self.fire(Trig { obj: SYS_INPUT, id: "dblclick", ch: *b as i32, ..Trig::default() }); } for id in ["click", "clickzone", "clickobj"] { self.fire(Trig { obj: SYS_INPUT, id, ch: *b as i32, ..Trig::default() }); } if *b == 0 { for i in 0..self.insts.len() { if self.insts[i].alive && self.insts[i].kind.id == "panel" && self.insts[i].visible && self.hit(i, inp.mx, inp.my) { self.fire_inst(i, "clicked", Val::I(0)); } } } }
        if inp.wheel > 0.0 { self.fire_sys(SYS_INPUT, "wheelup") } else if inp.wheel < 0.0 { self.fire_sys(SYS_INPUT, "wheeldown") }
        for f in &inp.dropped { self.dropped = f.clone(); self.fire_sys(SYS_SPECIAL, "dropped"); } for m in &inp.menu { self.fire(Trig { obj: SYS_SPECIAL, id: "menu", val: Val::S(m.clone()), ..Trig::default() }); }
        for p in 0..4 { let j = self.joy(p); let n = j & !self.last_joy[p]; self.last_joy[p] = j; for b in 0..8 { if n >> b & 1 == 1 { self.fire(Trig { obj: SYS_PLAYER1 + p as u32, id: "joydown", ch: b, ..Trig::default() }); } } }
        for (p, g) in inp.pads.iter().enumerate() { for b in 0..16 { if g.pressed[b] { for i in 0..self.insts.len() { if self.insts[i].alive && self.insts[i].kind.id == "gamepad" { self.fire(Trig { obj: self.insts[i].obj, id: "down", inst: Some(i), ch: b as i32, val: Val::I(p as i32 + 1), ..Trig::default() }); } } } } }
        let now = self.timer; let mut due = vec![]; self.timed.retain_mut(|t| { let mut n = 0; while t.at <= now && t.left != 0 && n < 100 { due.push(t.name.clone()); n += 1; if t.left > 0 { t.left -= 1; } t.at += t.every.max(1.0); } t.left != 0 });
        for n in due { self.fire(Trig { obj: SYS_TIMER, id: "event", val: Val::S(n), ..Trig::default() }); }
    }
    pub(crate) fn touch(&mut self, i: usize) {
        if self.insts[i].dying { return; } let me = self.insts[i].fixed; let pairs = self.prog.pairs.clone();
        for (a, b) in pairs.iter() { for (mine, other) in [(*a, *b), (*b, *a)] { if !self.is_a(i, mine) { continue; }
            for o in self.all_of(other) { if o == i { continue; } let key = (me.min(self.insts[o].fixed), me.max(self.insts[o].fixed)); if self.overlap(i, o) { if self.contacts.insert(key) { self.fire(Trig { obj: self.insts[i].obj, id: "collide", inst: Some(i), other: Some(o), ..Trig::default() }); if self.insts[i].dying { return; } } } else { self.contacts.remove(&key); } } if a == b { break; } } }
        if self.prog.back_objs.iter().any(|o| self.is_a(i, *o)) { let f = |o: Obstacle| matches!(o, Obstacle::Solid | Obstacle::Platform); let key = (me, 0); if self.overlap_back(i, &f) { if self.contacts.insert(key) { self.fire_inst(i, "collideback", Val::I(0)); } } else { self.contacts.remove(&key); } }
    }
    /// Tras rebotar o detenerse, el contacto debe poder dispararse otra vez.
    pub(crate) fn forget_contacts(&mut self, i: usize) { let f = self.insts[i].fixed; self.contacts.retain(|c| c.0 != f && c.1 != f); }
    fn animate(&mut self) {
        let dt = self.dt; let (fw, fh) = (self.fw, self.fh); let views = (self.canvas.w as f64, self.canvas.h as f64);
        for i in 0..self.insts.len() {
            if !self.insts[i].alive { continue; } let d = self.def(i); let t = &mut self.insts[i];
            if t.flash > 0.0 { t.flash_t += dt; if t.flash_t >= t.flash { t.flash_t %= t.flash; t.visible = !t.visible; } }
            if t.fade < 0.0 { t.fade = (t.fade + dt / d.fade_in.ms.max(1) as f64).min(0.0); } else if t.dying && d.fade_out.kind != "none" && t.fade > 0.0 { t.fade -= dt / d.fade_out.ms.max(1) as f64; if t.fade <= 0.0 { t.fade = 0.0001; self.freed.push(i); continue; } }
            let mut ended = None;
            if t.kind.id == "active" {
                let has = |a: usize| d.anims.get(a).is_some_and(|a| a.dirs.values().any(|d| !d.frames.is_empty()));
                if !t.forced { let v = t.mv.speed; let w = if t.mv.climbing && has(9) { 9 } else if t.mv.jumping && t.mv.vy < 0.0 && has(7) { 7 } else if t.mv.airborne && has(8) { 8 } else if t.mv.crouch && has(10) { 10 } else if v > 0.0 && t.mv.moving { if v > 75.0 && has(2) { 2 } else if has(1) { 1 } else if has(2) { 2 } else { 0 } } else { 0 }; if w != t.anim { t.anim = w; t.anim_done = false; t.loops = 0; if !t.frame_forced { t.frame = 0; } } }
                if let Some(a) = anim_dir(&d, t.anim, t.anim_dir.unwrap_or(t.dir)) { let n = a.frames.len(); if t.frame >= n && n > 0 && !t.frame_forced { t.frame = 0; }
                    if t.anim_on && !t.frame_forced && !t.anim_done && n > 0 { let sp = t.anim_speed.unwrap_or(a.min_speed + ((a.max_speed - a.min_speed) as f64 * (t.mv.speed / 100.0).clamp(0.0, 1.0)) as i32); t.anim_acc += sp as f64 * if self.app.machine_independent { dt * 0.06 } else { 1.0 };
                        while t.anim_acc >= 100.0 { t.anim_acc -= 100.0; if t.frame + 1 < n { t.frame += 1; } else { t.loops += 1; if a.repeat > 0 && t.loops >= a.repeat || matches!(t.anim, 3 | 4 | 6) { t.anim_done = true; ended = Some(t.anim); break; } t.frame = a.back_to.min(n - 1); } } } }
                else if t.forced { ended = Some(t.anim); t.anim_done = true; }
            }
            if let Some(a) = ended { if a == 4 && self.insts[i].dying { self.freed.push(i); continue; } self.fire_inst(i, "animend", Val::I(a as i32)); if matches!(a, 3 | 6) && self.insts[i].anim == a { self.insts[i].forced = false; self.insts[i].anim_done = false; } }
            if self.insts[i].dying { continue; }
            let k = self.insts[i].kind; if k.has("hiddenext") || !d.follow_frame { continue; }
            let b = self.bbox(i); let inside = !(b.2 <= 0.0 || b.3 <= 0.0 || b.0 >= fw || b.1 >= fh); if inside != self.insts[i].inframe { self.insts[i].inframe = inside; let side = if b.3 <= 0.0 { 1 } else if b.1 >= fh { 2 } else if b.2 <= 0.0 { 3 } else if b.0 >= fw { 4 } else { let m = [b.1.abs(), (fh - b.3).abs(), b.0.abs(), (fw - b.2).abs()]; (0..4).min_by(|x, y| m[*x].total_cmp(&m[*y])).unwrap() as i32 + 1 }; self.fire(Trig { obj: self.insts[i].obj, id: if inside { "enter" } else { "leave" }, inst: Some(i), ch: side, ..Trig::default() }); }
            if d.destroy_far && (b.2 < -views.0 || b.3 < -views.1 || b.0 > fw + views.0 || b.1 > fh + views.1) { self.destroy(i); }
        }
    }
    fn reap(&mut self) { self.sel.clear(); let f = std::mem::take(&mut self.freed); for i in f { if self.insts[i].alive { self.insts[i].alive = false; let x = self.insts[i].fixed; self.contacts.retain(|c| c.0 != x && c.1 != x); self.insts[i].ext = Ext::default(); self.free.push(i); } } }
    fn update_ext(&mut self) {
        let dt = self.dt; let mut subs = vec![];
        for i in 0..self.insts.len() { if !self.insts[i].alive || self.insts[i].dying { continue; } let d = self.def(i); match self.insts[i].kind.id {
            "clock" => { self.insts[i].cache = None; let e = &mut self.insts[i].ext; if e.on { e.val += dt; if d.num("mode") == 4.0 && e.val >= e.max && !e.fired { e.fired = true; e.on = false; e.val = e.max; self.fire_inst(i, "countend", Val::I(0)); } } }
            "score" | "lives" => self.insts[i].cache = None,
            "particles" => { let s = dt / 1000.0; let (g, life, spread) = (d.num("pgrav"), d.num("plife").max(1.0), d.num("spread")); let t = &mut self.insts[i]; let e = &mut t.ext; if e.on { e.acc += e.rate * s; } let n = (e.acc.floor().max(0.0) as usize).min(20000usize.saturating_sub(e.parts.len())); e.acc -= e.acc.floor();
                for p in &mut e.parts { p.life += dt; p.vy += g * s; p.x += p.vx * s; p.y += p.vy * s; } e.parts.retain(|p| p.life < life);
                for _ in 0..n { let a = (e.ang + (rnd(&mut e.rng) - 0.5) * spread).to_radians(); let v = e.spd * (0.6 + 0.8 * rnd(&mut e.rng)); e.parts.push(Part { x: t.x, y: t.y, vx: a.cos() * v, vy: -a.sin() * v, life: 0.0 }); } }
            "easing" => { let mut tw = std::mem::take(&mut self.insts[i].ext.tweens); let mut fin = 0; tw.retain_mut(|w| { w.t += dt; let k = moves::ease(w.curve, (w.t / w.ms).min(1.0)); if let Some(t) = self.insts.iter_mut().find(|t| t.alive && !t.dying && t.fixed == w.target) { t.x = w.from.0 + (w.to.0 - w.from.0) * k; t.y = w.from.1 + (w.to.1 - w.from.1) * k; } else { return false; } if w.t >= w.ms { fin += 1; false } else { true } }); self.insts[i].ext.tweens = tw; for _ in 0..fin { self.fire_inst(i, "finished", Val::I(0)); } }
            "download" => { let r = self.insts[i].ext.http.as_ref().and_then(|h| h.try_recv().ok()); if let Some(r) = r { self.insts[i].ext.http = None; match r { Ok((c, t)) => { self.insts[i].ext.status = c; self.insts[i].ext.text = t; self.fire_inst(i, "done", Val::I(0)); } Err(e) => { self.insts[i].ext.err = e; self.fire_inst(i, "failed", Val::I(0)); } } } }
            "net" => if let Some(mut n) = self.insts[i].ext.net.take() { let ev = n.poll(); self.insts[i].ext.net = Some(n); for e in ev { match e { net::Ev::Open => self.fire_inst(i, "connected", Val::I(0)), net::Ev::Closed => self.fire_inst(i, "closed", Val::I(0)), net::Ev::Error(s) => self.insts[i].ext.err = s, net::Ev::Msg(from, t) => { self.insts[i].ext.text = t; self.insts[i].ext.sel = from as i32; self.fire_inst(i, "message", Val::I(0)); } } } },
            "subapp" => subs.push((i, d)), _ => {}
        } }
        for (i, d) in subs { let Some(mut s) = self.insts[i].ext.sub.take() else { continue }; if !s.ended { let share = d.flag("share"); if share { std::mem::swap(&mut s.g, &mut self.g); } let o = self.origin(self.insts[i].layer, i); let mut inp = self.input.clone(); inp.mx += o.0 - self.insts[i].x; inp.my += o.1 - self.insts[i].y; if inp.mx < 0.0 || inp.my < 0.0 || inp.mx >= s.canvas.w as f64 || inp.my >= s.canvas.h as f64 { inp.clicks.clear(); } s.tick(dt, inp); s.draw(); if share { std::mem::swap(&mut s.g, &mut self.g); } if s.ended { self.fire_inst(i, "ended", Val::I(0)); } } self.insts[i].cache = None; if self.insts[i].ext.sub.is_none() { self.insts[i].ext.sub = Some(s); } }
    }
    pub fn draw(&mut self) {
        if !self.frame().keep_display { self.canvas.clear(self.back); if self.frame().three { self.canvas.px.chunks_exact_mut(4).for_each(|p| p[3] = 0); } } let mut order: Vec<usize> = (0..self.insts.len()).filter(|i| { let t = &self.insts[*i]; t.alive && t.visible && !t.kind.has("hiddenext") && !t.kind.has("control") }).collect(); order.sort_by_key(|i| (self.insts[*i].layer, self.insts[*i].z)); let smooth_all = self.app.antialias;
        for l in 0..self.layers.len() {
            if !self.layers[l].visible { continue; } let (ox, oy) = self.layer_origin(l); let la = 1.0 - self.layers[l].blend.clamp(0, 255) as f64 / 255.0; let link = self.layers[l].ink; let wrap = self.layers[l].wrap; let (cw, ch) = (self.canvas.w as f64, self.canvas.h as f64);
            for b in &self.backs { if b.layer != l { continue; } let p = Paint { ink: if b.ink == Ink::Normal { link } else { b.ink }, alpha: la * (1.0 - b.blend.clamp(0, 255) as f64 / 255.0), rgb: b.rgb, shader: b.shader, sp: b.sp };
                let xs = tiles(b.x - ox, self.fw, cw, wrap.0, b.img.w as f64 * b.sx.abs()); let ys = tiles(b.y - oy, self.fh, ch, wrap.1, b.img.h as f64 * b.sy.abs()); for y in &ys { for x in &xs { self.canvas.image(&b.img, *x, *y, b.sx, b.sy, b.angle, smooth_all, &p); } } }
            let on: Vec<usize> = order.iter().copied().filter(|i| self.insts[*i].layer == l).collect(); for i in on {
                let d = self.def(i); let (ox, oy) = self.origin(l, i); let t = &self.insts[i]; let fade = if t.fade < 0.0 { 1.0 + t.fade } else if t.fade > 0.0 { t.fade } else { 1.0 }; let p = Paint { ink: if t.ink == Ink::Normal { link } else { t.ink }, alpha: la * fade * (1.0 - t.blend.clamp(0, 255) as f64 / 255.0), rgb: t.rgb, shader: shader(&t.shader), sp: t.shader_p };
                match t.kind.id { "particles" => { let (c, e, sz, lf) = (t.ext.color.unwrap_or(d.color("color")), d.color("color2"), d.num("psize"), d.num("plife").max(1.0)); for q in &t.ext.parts { let k = q.life / lf; let s = (sz * (1.0 - k * 0.5)).max(1.0); let (x, y) = ((q.x - ox - s / 2.0) as i32, (q.y - oy - s / 2.0) as i32); self.canvas.rect(x, y, x + s.ceil() as i32, y + s.ceil() as i32, [mix(c[0], e[0], k), mix(c[1], e[1], k), mix(c[2], e[2], k), ((1.0 - k) * 255.0) as u8], &p); } }
                    "lens" => { let (x, y, w, h, m, a) = ((t.x - ox) as i32, (t.y - oy) as i32, t.ext.w as i32, t.ext.h as i32, t.ext.mode, t.ext.val); lens(&mut self.canvas, x, y, w, h, m, a, d.num("wave").max(1.0), self.timer / 1000.0 * d.num("wspeed")); } "mover" | "magnet" | "fan" => {}
                    _ => { let (x, y, sx, sy, an, aa) = (t.x - ox, t.y - oy, t.sx, t.sy, t.angle, d.antialias || smooth_all); let off = t.ext.off; let pic = t.kind.id == "picture"; let im = self.image_of(i); if pic { let e = &self.insts[i].ext; let kx = if e.w > 0.0 { e.w / im.w as f64 } else { 1.0 }; let ky = if e.h > 0.0 { e.h / im.h as f64 } else { 1.0 }; self.canvas.image(&im, x + off.0, y + off.1, sx * kx, sy * ky, an, aa, &p); } else { self.canvas.image(&im, x, y, sx, sy, an, aa, &p); } } }
            }
        }
        self.draw_labels3();
        self.draw_overlays();
        if let Some(t) = &self.trans { let k = (t.t / t.ms).clamp(0.0, 1.0); let mut out = vec![]; let to; let b = if t.out { to = { let mut v = t.old.clone(); v.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[t.color[0], t.color[1], t.color[2], 255])); v }; &to } else { &self.canvas.px }; transition(&t.kind, &t.old, b, self.canvas.w, self.canvas.h, k, &mut out); self.canvas.px = out; }
        for (i, p, z) in std::mem::take(&mut self.shots) { let z = z.unwrap_or([0, 0, self.canvas.w, self.canvas.h]); let (x0, y0, x1, y1) = (z[0].clamp(0, self.canvas.w), z[1].clamp(0, self.canvas.h), z[2].clamp(0, self.canvas.w), z[3].clamp(0, self.canvas.h)); if x1 > x0 && y1 > y0 { let mut im = Image::new((x1 - x0) as u32, (y1 - y0) as u32); for y in y0..y1 { for x in x0..x1 { let c = self.canvas.get(x, y); im.set(x - x0, y - y0, [c[0], c[1], c[2], 255]); } } match im.save_png(&p) { Ok(_) => if self.insts[i].alive { self.fire_inst(i, "done", Val::I(0)) }, Err(e) => self.log.push(format!("Screenshot: {e}")) } } }
    }
    pub fn save_state(&self) -> Result<Vec<u8>, String> { let ins: Vec<&Inst> = self.insts.iter().filter(|i| i.alive && !i.dying).collect(); serde_json::to_vec(&(self.frame_no, &self.g, ins, self.timer, self.cam, &self.groups, self.rng)).map_err(|e| e.to_string()) }
    pub fn load_state(&mut self, b: &[u8]) -> Result<(), String> {
        let (n, g, ins, timer, cam, groups, rng): (usize, Globals, Vec<Inst>, f64, (f64, f64), Vec<bool>, u64) = serde_json::from_slice(b).map_err(|e| e.to_string())?; if n >= self.app.frames.len() { return Err("The saved game belongs to a different version of the project".into()); }
        self.start(n); self.trans = None; self.space = None; self.g = g; for (i, n) in self.g.names.iter_mut().enumerate() { if *n == format!("Jugador {}", i + 1) { *n = format!("Player {}", i + 1); } } while self.g.keys.len() < 4 { self.g.keys.push(PlayerCtl::default().keys); } self.insts.clear(); self.by_obj.clear(); self.contacts.clear(); self.free.clear();
        for mut i in ins { let Some(d) = self.prog.defs.get(&i.obj).cloned() else { continue }; i.kind = catalog::get(&d.kind); i.layer = i.layer.min(self.layers.len() - 1); self.next_fixed = self.next_fixed.max(i.fixed + 1); self.next_z = self.next_z.max(i.z + 1); if d.kind == "picture" { i.custom = self.app.images.get(&d.img("image")).cloned(); } if d.kind == "subapp" { let mut e = std::mem::take(&mut i.ext); self.init_ext(&d, &mut i); std::mem::swap(&mut e.sub, &mut i.ext.sub); i.ext = e; } self.by_obj.entry(i.obj).or_default().push(self.insts.len()); let p = i.part.clone(); self.insts.push(i); if let Some(p) = p { let k = self.insts.len() - 1; self.set_part(k, p); } }
        self.timer = timer; self.cam = cam; if groups.len() == self.groups.len() { self.groups = groups; } self.rng = rng | 1; Ok(())
    }
}
impl Clone for Ext { fn clone(&self) -> Self { self.clone_data() } }
impl Clone for Globals { fn clone(&self) -> Self { Globals { values: self.values.clone(), strings: self.strings.clone(), score: self.score, lives: self.lives, names: self.names.clone(), keys: self.keys.clone(), shared: self.shared.clone(), objects: self.objects.clone() } } }
impl Ext { fn clone_data(&self) -> Ext { Ext { on: self.on, text: self.text.clone(), val: self.val, min: self.min, max: self.max, sel: self.sel, color: self.color, color2: self.color2, w: self.w, h: self.h, lines: self.lines.clone(), data: self.data.clone(), map: self.map.clone(), idx: self.idx, dim: self.dim, file: self.file.clone(), group: self.group.clone(), item: self.item.clone(), key: self.key.clone(), surf: self.surf.clone(), rate: self.rate, ang: self.ang, spd: self.spd, mode: self.mode, font: self.font.clone(), rng: self.rng, enabled: self.enabled, off: self.off, grid: self.grid.clone(), path: self.path.clone(), ..Default::default() } } }
fn tiles(x: f64, size: f64, view: f64, wrap: bool, w: f64) -> Vec<f64> { if !wrap || size < 1.0 { return vec![x]; } let mut v = vec![]; let mut p = x.rem_euclid(size) - size; while p < view + w { if p + w > -w { v.push(p); } p += size; } v }
fn answer_row(h: f64, n: usize, i: usize) -> (f64, f64) { let top = h * 0.3; let r = (h - top - 4.0) / n.max(1) as f64; (top + r * i as f64, r) }
fn mix(a: u8, b: u8, t: f64) -> u8 { (a as f64 + (b as f64 - a as f64) * t.clamp(0.0, 1.0)) as u8 }
fn pad_num(v: f64, digits: usize, dec: i32) -> String { let s = if dec >= 0 { format!("{:.*}", dec.min(15) as usize, v.abs()) } else { Val::num(v.abs()).to_string() }; let n = s.split('.').next().unwrap_or("").len(); format!("{}{}{s}", if v < 0.0 { "-" } else { "" }, "0".repeat(digits.min(64).saturating_sub(n))) }
fn empty() -> Arc<Image> { static E: std::sync::OnceLock<Arc<Image>> = std::sync::OnceLock::new(); E.get_or_init(|| Arc::new(Image::new(1, 1))).clone() }
/// Direction with images closest to the requested one.
pub fn anim_dir(d: &ObjectDef, a: usize, dir: i32) -> Option<&AnimDir> { let f = |a: usize| d.anims.get(a).and_then(|a| a.dirs.iter().filter(|x| !x.1.frames.is_empty()).min_by_key(|x| { let q = (*x.0 as i32 - dir).rem_euclid(32); q.min(32 - q) }).map(|x| x.1)); f(a).or_else(|| if matches!(a, 3 | 4) { None } else { f(0) }) }
pub fn static_image(app: &App, d: &ObjectDef) -> Arc<Image> {
    if d.kind == "backdrop" { return app.images.get(&d.img("image")).cloned().unwrap_or_else(empty); }
    let (w, h) = (d.num("w").clamp(1.0, 16384.0), d.num("h").clamp(1.0, 16384.0)); let mut im = Image::new(w as u32, h as u32); let (a, b, bc) = (d.color("color"), d.color("color2"), d.color("bcolor")); let bw = d.num("border"); let tex = app.images.get(&d.img("image")).cloned(); let shape = d.num("shape") as i32;
    if shape == 2 { line(&mut im, 0.0, 0.0, w, h, [bc[0], bc[1], bc[2], 255], bw.max(1.0)); return Arc::new(im); }
    for y in 0..im.h as i32 { for x in 0..im.w as i32 {
        let inside = |i: f64| if shape == 1 { let (rx, ry) = (w / 2.0 - i, h / 2.0 - i); rx > 0.0 && ry > 0.0 && ((x as f64 + 0.5 - w / 2.0) / rx).powi(2) + ((y as f64 + 0.5 - h / 2.0) / ry).powi(2) <= 1.0 } else { let (x, y) = (x as f64, y as f64); x >= i && y >= i && x < w - i && y < h - i };
        if !inside(0.0) { continue; } if bw > 0.0 && !inside(bw) { im.set(x, y, [bc[0], bc[1], bc[2], 255]); continue; }
        let g = |t: f64| [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t), 255];
        match d.num("fill") as i32 { 1 => im.set(x, y, [a[0], a[1], a[2], 255]), 2 => im.set(x, y, g(x as f64 / w)), 3 => im.set(x, y, g(y as f64 / h)), 4 => if let Some(t) = &tex { im.set(x, y, t.get(x % t.w as i32, y % t.h as i32)); }, _ => {} }
    } }
    Arc::new(im)
}
fn lens(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, mode: i32, amt: f64, wave: f64, ph: f64) {
    let src = Canvas { w: c.w, h: c.h, px: c.px.clone() }; let tau = std::f64::consts::TAU; let s = |x: f64, y: f64| src.get((x as i32).clamp(0, src.w - 1), (y as i32).clamp(0, src.h - 1));
    for v in y.max(0)..(y.saturating_add(h)).min(c.h) { for u in x.max(0)..(x.saturating_add(w)).min(c.w) { let (fu, fv) = (u as f64, v as f64);
        let q = match mode { 0 => s(fu + (fv / wave * tau + ph).sin() * amt, fv), 1 => s(fu, fv + (fu / wave * tau + ph).sin() * amt),
            2 => { let (cx, cy) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0); let z = 1.0 + amt.max(0.0) / 10.0; if ((fu - cx) / (w as f64 / 2.0)).powi(2) + ((fv - cy) / (h as f64 / 2.0)).powi(2) > 1.0 { continue; } s(cx + (fu - cx) / z, cy + (fv - cy) / z) }
            3 => { let n = (amt as i32).max(1); s((x + (u - x) / n * n) as f64, (y + (v - y) / n * n) as f64) }
            4 => { let r = (amt as i32).clamp(0, 12); let mut a = [0u32; 3]; let mut n = 0; for j in -r..=r { for i in -r..=r { let p = s((u + i) as f64, (v + j) as f64); for k in 0..3 { a[k] += p[k] as u32; } n += 1; } } a.map(|t| (t / n) as u8) }
            _ => { let d = fv - y as f64; let p = s(fu + (fv / wave * tau + ph).sin() * amt * (0.3 + d / h.max(1) as f64), y as f64 - d); [mix(p[0], 40, 0.25), mix(p[1], 90, 0.25), mix(p[2], 140, 0.25)] } };
        c.blend(u, v, [q[0], q[1], q[2], 255], &Paint::default()); } }
}
