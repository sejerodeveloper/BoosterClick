//! Data model of a BoosterClick project (.bclick format, JSON).
use base64::Engine;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::sync::Arc;

pub type ObjId = u32;
pub type ImgId = u32;

pub const SYS_SPECIAL: ObjId = 1;
pub const SYS_SOUND: ObjId = 2;
pub const SYS_STORY: ObjId = 3;
pub const SYS_TIMER: ObjId = 4;
pub const SYS_CREATE: ObjId = 5;
pub const SYS_INPUT: ObjId = 6;
pub const SYS_PLAYER1: ObjId = 7; // 7..=10
pub const FIRST_USER: ObjId = 100;
pub const QUALIFIER_BASE: ObjId = 1_000_000;
pub const NUM_QUALIFIERS: u32 = 100;

pub fn is_qualifier(o: ObjId) -> bool { o >= QUALIFIER_BASE }

pub fn system_type(o: ObjId) -> Option<&'static str> {
    Some(match o {
        SYS_SPECIAL => "special", SYS_SOUND => "sound", SYS_STORY => "storyboard", SYS_TIMER => "timer",
        SYS_CREATE => "create", SYS_INPUT => "input", 7..=10 => "player", _ => return None,
    })
}
pub fn system_name(o: ObjId) -> String {
    match o {
        SYS_SPECIAL => "Special".into(), SYS_SOUND => "Sound".into(), SYS_STORY => "Storyboard".into(),
        SYS_TIMER => "Timer".into(), SYS_CREATE => "Create objects".into(), SYS_INPUT => "Mouse & keyboard".into(),
        7..=10 => format!("Player {}", o - 6), _ => "?".into(),
    }
}
pub fn qualifier_name(app: &App, q: u32) -> String {
    if let Some(n) = app.qualifier_names.get(&q) { return format!("Group.{n}"); }
    match QUALIFIER_NAMES.get(q as usize) { Some(n) => format!("Group.{n}"), None => format!("Group.{q}") }
}
const QUALIFIER_NAMES: [&str; 12] = ["Player", "Allies", "Enemies", "Neutrals", "Projectiles", "Bonus", "Obstacles", "Doors", "Vehicles", "Weapons", "Interface", "Effects"];
// Default names written by the Spanish build; only used to migrate old projects.
const OLD_QUALIFIER_NAMES: [&str; 12] = ["Jugador", "Aliados", "Enemigos", "Neutrales", "Proyectiles", "Bonus", "Obstáculos", "Puertas", "Vehículos", "Armas", "Interfaz", "Efectos"];
const OLD_ANIM_NAMES: [&str; 12] = ["Detenido", "Caminando", "Corriendo", "Apareciendo", "Desapareciendo", "Rebotando", "Disparando", "Saltando", "Cayendo", "Trepando", "Agachándose", "Levantándose"];

#[derive(Clone, Debug, PartialEq)]
pub struct Image { pub w: u32, pub h: u32, pub px: Vec<u8>, pub hot: (i32, i32), pub act: (i32, i32) }
impl Image {
    pub fn new(w: u32, h: u32) -> Self { let (w, h) = (w.max(1), h.max(1)); Self { w, h, px: vec![0; (w * h * 4) as usize], hot: (0, 0), act: (0, 0) } }
    pub fn filled(w: u32, h: u32, c: [u8; 4]) -> Self { let mut i = Self::new(w, h); i.px.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&c)); i }
    #[inline] pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return [0; 4]; }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
    #[inline] pub fn set(&mut self, x: i32, y: i32, c: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w as usize + x as usize) * 4;
        self.px[i..i + 4].copy_from_slice(&c);
    }
    pub fn from_file(p: &std::path::Path) -> Result<Self, String> {
        let r = image::open(p).map_err(|e| e.to_string())?.to_rgba8();
        Ok(Self { w: r.width(), h: r.height(), px: r.into_raw(), hot: (0, 0), act: (0, 0) })
    }
    pub fn save_png(&self, p: &std::path::Path) -> Result<(), String> {
        image::save_buffer(p, &self.px, self.w, self.h, image::ColorType::Rgba8).map_err(|e| e.to_string())
    }
}
#[derive(Serialize, Deserialize)]
struct ImageRepr { png: String, hot: (i32, i32), act: (i32, i32) }
impl Serialize for Image {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut buf = std::io::Cursor::new(Vec::new());
        image::write_buffer_with_format(&mut buf, &self.px, self.w, self.h, image::ColorType::Rgba8, image::ImageFormat::Png).map_err(serde::ser::Error::custom)?;
        ImageRepr { png: base64::engine::general_purpose::STANDARD.encode(buf.into_inner()), hot: self.hot, act: self.act }.serialize(s)
    }
}
impl<'de> Deserialize<'de> for Image {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let r = ImageRepr::deserialize(d)?;
        let b = base64::engine::general_purpose::STANDARD.decode(r.png).map_err(serde::de::Error::custom)?;
        let i = image::load_from_memory(&b).map_err(serde::de::Error::custom)?.to_rgba8();
        Ok(Image { w: i.width(), h: i.height(), px: i.into_raw(), hot: r.hot, act: r.act })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SoundData {
    pub name: String,
    #[serde(with = "b64")] pub data: Arc<Vec<u8>>,
}
mod b64 {
    use super::*;
    pub fn serialize<S: Serializer>(d: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> { s.serialize_str(&base64::engine::general_purpose::STANDARD.encode(&**d)) }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Arc::new(base64::engine::general_purpose::STANDARD.decode(s).map_err(serde::de::Error::custom)?))
    }
}

/// Value of an object property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PVal { B(bool), N(f64), S(String), C([u8; 3]), L(Vec<String>), I(ImgId) }

pub const ANIM_NAMES: [&str; 12] = ["Stopped", "Walking", "Running", "Appearing", "Disappearing", "Bouncing", "Shooting", "Jumping", "Falling", "Climbing", "Crouching", "Standing up"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnimDir { pub min_speed: i32, pub max_speed: i32, pub repeat: i32, /** 0 = loop forever */ pub back_to: usize, pub frames: Vec<ImgId> }
impl Default for AnimDir { fn default() -> Self { Self { min_speed: 50, max_speed: 50, repeat: 0, back_to: 0, frames: vec![] } } }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Animation { pub name: String, pub dirs: BTreeMap<u8, AnimDir> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Movement { pub name: String, pub kind: String, pub p: BTreeMap<String, f64>, pub dirs: u32, pub path: Vec<PathNode> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct PathNode { pub dx: f64, pub dy: f64, pub speed: f64, pub pause: f64, pub name: String }
impl Default for Movement { fn default() -> Self { Self::new("static") } }
impl Movement {
    pub fn new(kind: &str) -> Self {
        let mut m = Self { name: "Movement 1".into(), kind: kind.into(), p: BTreeMap::new(), dirs: 1, path: vec![] };
        for (k, _, d, ..) in crate::catalog::movement_params(kind) { m.p.insert(k.to_string(), *d); }
        m
    }
    pub fn get(&self, k: &str) -> f64 {
        self.p.get(k).copied().unwrap_or_else(|| crate::catalog::movement_params(&self.kind).iter().find(|x| x.0 == k).map_or(0.0, |x| x.2))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Ink { #[default] Normal, SemiTransparent, Invert, Xor, And, Or, Add, Subtract, Mono }
pub const INKS: [(Ink, &str); 9] = [(Ink::Normal, "None"), (Ink::SemiTransparent, "Semi-transparent"), (Ink::Invert, "Inverted"), (Ink::Xor, "XOR"), (Ink::And, "AND"), (Ink::Or, "OR"), (Ink::Add, "Add"), (Ink::Subtract, "Subtract"), (Ink::Mono, "Monochrome")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Obstacle { #[default] None, Solid, Platform, Ladder }
pub const OBSTACLES: [(Obstacle, &str); 4] = [(Obstacle::None, "None"), (Obstacle::Solid, "Obstacle"), (Obstacle::Platform, "Platform"), (Obstacle::Ladder, "Ladder")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transition { pub kind: String, pub ms: u32, pub color: [u8; 3] }
impl Default for Transition { fn default() -> Self { Self { kind: "none".into(), ms: 500, color: [0, 0, 0] } } }
pub const TRANSITIONS: [(&str, &str); 12] = [("none", "None"), ("fade", "Fade"), ("mosaic", "Mosaic"), ("door", "Door"), ("bands", "Bands"), ("line", "Wipe"), ("square", "Box"), ("cells", "Random cells"), ("zigzag", "Zigzag"), ("push", "Push"), ("zoom", "Zoom"), ("turn", "Spin")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ObjectDef {
    pub id: ObjId, pub name: String, pub kind: String,
    pub props: BTreeMap<String, PVal>,
    pub anims: Vec<Animation>, pub movements: Vec<Movement>,
    pub values: Vec<(String, f64)>, pub strings: Vec<(String, String)>, pub flags: Vec<(String, bool)>,
    pub qualifiers: Vec<u32>, pub behaviours: Vec<Behaviour>,
    pub visible: bool, pub ink: Ink, pub blend: i32, pub rgb: [u8; 3], pub antialias: bool, pub transparent: bool,
    pub shader: String, pub shader_p: f64,
    pub follow_frame: bool, pub destroy_far: bool, pub inactive_far: bool, pub fine: bool, pub create_at_start: bool,
    pub global: bool, pub save_background: bool, pub fade_in: Transition, pub fade_out: Transition, pub folder: String,
}
impl Default for ObjectDef {
    fn default() -> Self {
        Self { id: 0, name: String::new(), kind: "active".into(), props: BTreeMap::new(), anims: vec![], movements: vec![Movement { name: "Movement 1".into(), kind: "static".into(), p: BTreeMap::new(), dirs: 1, path: vec![] }],
            values: vec![], strings: vec![], flags: vec![], qualifiers: vec![], behaviours: vec![], visible: true, ink: Ink::Normal, blend: 0, rgb: [255; 3], antialias: false, transparent: true,
            shader: String::new(), shader_p: 0.5, follow_frame: true, destroy_far: false, inactive_far: false, fine: true, create_at_start: true, global: false, save_background: true,
            fade_in: Default::default(), fade_out: Default::default(), folder: String::new() }
    }
}
impl ObjectDef {
    /// A property, or the default of its type for projects saved before it existed.
    fn prop(&self, k: &str) -> Option<&PVal> { self.props.get(k).or_else(|| crate::catalog::find(&self.kind)?.props.iter().find(|p| p.key == k).map(|p| &p.default)) }
    pub fn num(&self, k: &str) -> f64 { match self.prop(k) { Some(PVal::N(v)) => *v, Some(PVal::B(b)) => *b as i32 as f64, _ => 0.0 } }
    pub fn flag(&self, k: &str) -> bool { self.num(k) != 0.0 }
    pub fn text(&self, k: &str) -> String { match self.prop(k) { Some(PVal::S(s)) => s.clone(), _ => String::new() } }
    pub fn color(&self, k: &str) -> [u8; 3] { match self.prop(k) { Some(PVal::C(c)) => *c, _ => [0; 3] } }
    pub fn list(&self, k: &str) -> Vec<String> { match self.props.get(k) { Some(PVal::L(l)) => l.clone(), _ => vec![] } }
    pub fn img(&self, k: &str) -> ImgId { match self.props.get(k) { Some(PVal::I(i)) => *i, _ => 0 } }
    pub fn first_image(&self) -> Option<ImgId> {
        self.anims.iter().flat_map(|a| a.dirs.values()).flat_map(|d| d.frames.first()).next().copied().or_else(|| self.props.values().find_map(|p| if let PVal::I(i) = p { (*i != 0).then_some(*i) } else { None }))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Behaviour { pub name: String, pub events: Vec<Line> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance { pub uid: u32, pub obj: ObjId, pub x: f64, pub y: f64, pub layer: usize, #[serde(default)] pub angle: f64, #[serde(default = "one")] pub sx: f64, #[serde(default = "one")] pub sy: f64, #[serde(default)] pub locked: bool }
fn one() -> f64 { 1.0 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer { pub name: String, pub visible: bool, pub locked: bool, pub cx: f64, pub cy: f64, pub wrap_h: bool, pub wrap_v: bool, pub ink: Ink, pub blend: i32, pub editor_visible: bool, pub save_background: bool }
impl Default for Layer { fn default() -> Self { Self { name: "Layer 1".into(), visible: true, locked: false, cx: 1.0, cy: 1.0, wrap_h: false, wrap_v: false, ink: Ink::Normal, blend: 0, editor_visible: true, save_background: false } } }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Cmp { #[default] Eq, Ne, Le, Lt, Ge, Gt }
pub const CMPS: [(Cmp, &str, &str); 6] = [(Cmp::Eq, "=", "Equal"), (Cmp::Ne, "<>", "Different"), (Cmp::Le, "<=", "Less than or equal"), (Cmp::Lt, "<", "Less"), (Cmp::Ge, ">=", "Greater than or equal"), (Cmp::Gt, ">", "Greater")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Param {
    Expr(String), Cmp(Cmp, String), Obj(ObjId), Choice(i32), Key(String), Zone([i32; 4]), Dirs(u32),
    Pos { rel: Option<ObjId>, x: f64, y: f64, action_point: bool, layer: usize },
    Image(ImgId), Text(String), Color([u8; 3]),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item { pub obj: ObjId, pub id: String, #[serde(default)] pub p: Vec<Param>, #[serde(default)] pub not: bool }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Event { pub conds: Vec<Item>, pub acts: Vec<Item>, #[serde(default)] pub children: Vec<Line>, #[serde(default)] pub disabled: bool }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Group { pub title: String, pub active: bool, pub open: bool, pub password: String, pub lines: Vec<Line> }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Line { Event(Event), Comment { text: String, back: [u8; 3], fore: [u8; 3] }, Group(Group) }

/// Visits every condition and action in a list of events.
pub fn for_items(lines: &mut Vec<Line>, f: &mut dyn FnMut(&mut Item)) {
    for l in lines { match l {
        Line::Event(e) => { e.conds.iter_mut().for_each(&mut *f); e.acts.iter_mut().for_each(&mut *f); for_items(&mut e.children, f); }
        Line::Group(g) => for_items(&mut g.lines, f), _ => {}
    } }
}
pub fn retain_items(lines: &mut Vec<Line>, keep: &dyn Fn(&Item) -> bool) {
    lines.retain_mut(|l| match l {
        Line::Event(e) => {
            let had = !e.conds.is_empty();
            e.conds.retain(|i| keep(i)); e.acts.retain(|i| keep(i)); retain_items(&mut e.children, keep);
            !(had && e.conds.is_empty())
        }
        Line::Group(g) => { retain_items(&mut g.lines, keep); true } _ => true,
    });
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub name: String, pub w: u32, pub h: u32, pub vw: i32, pub vh: i32, pub back: [u8; 3], pub password: String,
    pub layers: Vec<Layer>, pub instances: Vec<Instance>, pub events: Vec<Line>,
    pub fade_in: Transition, pub fade_out: Transition, pub seed: i32, pub max_objects: u32, pub global_events: bool,
    pub title_in_caption: bool, pub timer_moves: bool, pub move_base: u32, pub outside_collisions: bool, pub keep_display: bool, pub include_frame: i32, pub hidden_columns: Vec<ObjId>,
    pub three: bool, pub parts: Vec<crate::three::Part3>, pub gravity: f64, pub fog: f64,
}
impl Default for Frame {
    fn default() -> Self {
        Self { name: "Frame 1".into(), w: 640, h: 480, vw: 0, vh: 0, back: [255; 3], password: String::new(), layers: vec![Layer::default()], instances: vec![], events: vec![],
            fade_in: Default::default(), fade_out: Default::default(), seed: -1, max_objects: 1000, global_events: true, title_in_caption: false, timer_moves: false, move_base: 60, outside_collisions: true, keep_display: false, include_frame: 0, hidden_columns: vec![], three: false, parts: vec![], gravity: 20.0, fog: 250.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerCtl { pub device: i32, pub keys: Vec<String> }
impl Default for PlayerCtl { fn default() -> Self { Self { device: 0, keys: ["Up", "Down", "Left", "Right", "Shift", "Ctrl", "Space", "Enter"].map(String::from).to_vec() } } }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct App {
    pub format: u32, pub name: String, pub w: u32, pub h: u32, pub fps: u32,
    pub border: [u8; 3], pub heading: bool, pub resizable: bool, pub maximized: bool, pub no_minimize: bool, pub no_maximize: bool, pub disable_close: bool, pub fullscreen: bool, pub menu_bar: bool,
    pub fit_inside: bool, pub resize_display: bool, pub antialias: bool, pub vsync: bool, pub machine_independent: bool, pub run_minimized: bool, pub multi_samples: bool, pub sounds_over_frames: bool, pub mute_unfocused: bool,
    pub score: i32, pub lives: i32, pub players: Vec<PlayerCtl>,
    pub gvalues: Vec<(String, f64)>, pub gstrings: Vec<(String, String)>, pub gevents: Vec<Line>,
    pub author: String, pub copyright: String, pub description: String, pub company: String, pub version: String, pub language: String, pub about: String, pub help_file: String, pub command_line: String,
    pub debugger: bool, pub profiler: bool, pub menu: Vec<MenuItem>, pub icon: ImgId,
    pub qualifier_names: BTreeMap<u32, String>,
    pub objects: Vec<ObjectDef>, pub frames: Vec<Frame>, pub images: BTreeMap<ImgId, Arc<Image>>, pub sounds: Vec<SoundData>, pub binaries: Vec<SoundData>,
    /// Imported 3D models. Parts refer to them by position, counting from 1.
    pub models: Vec<SoundData>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct MenuItem { pub text: String, pub level: u32, pub shortcut: String, pub checked: bool, pub disabled: bool }
impl Default for App {
    fn default() -> Self {
        Self { format: 1, name: "Application 1".into(), w: 640, h: 480, fps: 60, border: [0; 3], heading: true, resizable: true, maximized: false, no_minimize: false, no_maximize: false, disable_close: false, fullscreen: false, menu_bar: false,
            fit_inside: true, resize_display: true, antialias: false, vsync: true, machine_independent: false, run_minimized: false, multi_samples: true, sounds_over_frames: false, mute_unfocused: false,
            score: 0, lives: 3, players: vec![PlayerCtl::default(); 4], gvalues: vec![], gstrings: vec![], gevents: vec![],
            author: String::new(), copyright: String::new(), description: String::new(), company: String::new(), version: "1.0.0.0".into(), language: "English".into(), about: String::new(), help_file: String::new(), command_line: String::new(),
            debugger: true, profiler: false, menu: vec![], icon: 0, qualifier_names: BTreeMap::new(), objects: vec![], frames: vec![Frame::default()], images: BTreeMap::new(), sounds: vec![], binaries: vec![], models: vec![] }
    }
}
impl App {
    /// Adds a frame with a floor and a character ready to play.
    pub fn add_frame3(&mut self) {
        let get = |a: &mut Self, k: &str| match a.objects.iter().find(|o| o.kind == k) { Some(o) => o.id, None => a.new_object(k) };
        let (floor, hero) = (self.new_object("part3"), get(self, "player3")); let n = self.unique_name("Ground"); self.rename_object(floor, &n);
        let p = crate::three::Part3::default(); let parts = vec![crate::three::Part3 { uid: 1, obj: floor, name: n, pos: [0.0, -0.5, 0.0], size: [80.0, 1.0, 80.0], color: [98, 142, 82], material: 3, ..p.clone() }, crate::three::Part3 { uid: 2, obj: hero, name: "Booster".into(), pos: [0.0, 1.0, 8.0], size: [1.0, 2.0, 1.0], color: [40, 110, 200], ..p }];
        self.frames.push(Frame { name: format!("3D Frame {}", self.frames.len() + 1), w: self.w, h: self.h, three: true, back: [140, 190, 235], parts, ..Default::default() });
    }
    pub fn object(&self, id: ObjId) -> Option<&ObjectDef> { self.objects.iter().find(|o| o.id == id) }
    pub fn object_mut(&mut self, id: ObjId) -> Option<&mut ObjectDef> { self.objects.iter_mut().find(|o| o.id == id) }
    pub fn add_image(&mut self, i: Image) -> ImgId { let id = self.images.keys().last().map_or(1, |k| k + 1); self.images.insert(id, Arc::new(i)); id }
    pub fn obj_name(&self, id: ObjId) -> String {
        if is_qualifier(id) { qualifier_name(self, id - QUALIFIER_BASE) } else if id < FIRST_USER { system_name(id) } else { self.object(id).map_or("(deleted)".into(), |o| o.name.clone()) }
    }
    /// Catalog type; qualifiers use the type of their first member.
    pub fn obj_kind(&self, id: ObjId) -> &str {
        if is_qualifier(id) { let q = id - QUALIFIER_BASE; return self.objects.iter().find(|o| o.qualifiers.contains(&q)).map_or("active", |o| &o.kind); }
        system_type(id).unwrap_or_else(|| self.object(id).map_or("", |o| &o.kind))
    }
    pub fn find_name(&self, n: &str) -> Option<ObjId> {
        if let Some(o) = self.objects.iter().find(|o| o.name == n) { return Some(o.id); }
        (1..=10).find(|i| system_name(*i) == n).or_else(|| (0..NUM_QUALIFIERS).find(|q| qualifier_name(self, *q) == n).map(|q| q + QUALIFIER_BASE))
    }
    pub fn unique_name(&self, base: &str) -> String {
        if self.find_name(base).is_none() { return base.into(); }
        let stem = base.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        (2..).map(|n| format!("{stem} {n}")).find(|n| self.find_name(n).is_none()).unwrap()
    }
    pub fn new_object(&mut self, kind: &str) -> ObjId {
        let id = self.objects.iter().map(|o| o.id + 1).max().unwrap_or(FIRST_USER).max(FIRST_USER);
        let t = crate::catalog::get(kind);
        let mut o = ObjectDef { id, name: self.unique_name(t.name), kind: kind.into(), ..Default::default() };
        for p in &t.props { o.props.insert(p.key.clone(), p.default.clone()); }
        if kind == "active" {
            let img = self.add_image(default_sprite());
            o.anims = ANIM_NAMES.iter().map(|n| Animation { name: n.to_string(), dirs: BTreeMap::new() }).collect();
            o.anims[0].dirs.insert(0, AnimDir { frames: vec![img], ..Default::default() });
        } else if let Some((k, _)) = o.props.iter().find(|(_, v)| matches!(v, PVal::I(_))) {
            let k = k.clone(); let img = self.add_image(default_backdrop()); o.props.insert(k, PVal::I(img));
        }
        if t.has("nofollow") { o.follow_frame = false; }
        self.objects.push(o); id
    }
    pub fn clone_object(&mut self, id: ObjId) -> Option<ObjId> {
        let mut o = self.object(id)?.clone();
        o.id = self.objects.iter().map(|o| o.id + 1).max().unwrap_or(FIRST_USER);
        o.name = self.unique_name(&o.name); let n = o.id; self.objects.push(o); Some(n)
    }
    pub fn all_lines(&mut self, f: &mut dyn FnMut(&mut Vec<Line>)) {
        f(&mut self.gevents);
        for fr in &mut self.frames { f(&mut fr.events); }
        for o in &mut self.objects { for b in &mut o.behaviours { f(&mut b.events); } }
    }
    pub fn rename_object(&mut self, id: ObjId, new: &str) -> bool {
        let new = new.trim().replace('"', "'");
        if new.is_empty() || self.find_name(&new).is_some_and(|o| o != id) { return false; }
        let old = self.obj_name(id);
        if let Some(o) = self.object_mut(id) { o.name = new.clone(); }
        self.all_lines(&mut |ls| for_items(ls, &mut |it| for p in &mut it.p { if let Param::Expr(e) | Param::Cmp(_, e) = p { *e = crate::expr::rename_object(e, &old, &new); } }));
        true
    }
    pub fn delete_object(&mut self, id: ObjId) {
        self.objects.retain(|o| o.id != id);
        for f in &mut self.frames { f.instances.retain(|i| i.obj != id); f.parts.retain(|p| p.obj != id); }
        self.all_lines(&mut |ls| retain_items(ls, &|it| it.obj != id && !it.p.iter().any(|p| matches!(p, Param::Obj(o) if *o == id))));
    }
    /// Removes images that nothing uses.
    pub fn collect_garbage(&mut self) {
        let mut used = std::collections::BTreeSet::from([self.icon]);
        for o in &self.objects {
            for a in &o.anims { for d in a.dirs.values() { used.extend(&d.frames); } }
            for p in o.props.values() { if let PVal::I(i) = p { used.insert(*i); } }
        }
        self.all_lines(&mut |ls| for_items(ls, &mut |it| for p in &it.p { if let Param::Image(i) = p { used.insert(*i); } }));
        for f in &self.frames { used.extend(f.parts.iter().map(|p| p.texture)); }
        self.images.retain(|k, _| used.contains(k));
        // The places are kept so the numbers of the other models do not change.
        let models: std::collections::BTreeSet<u32> = self.frames.iter().flat_map(|f| f.parts.iter().map(|p| p.model)).collect();
        for (k, m) in self.models.iter_mut().enumerate() { if !models.contains(&(k as u32 + 1)) { m.data = Default::default(); } }
    }
    pub fn save(&self, p: &std::path::Path) -> Result<(), String> {
        let mut c = self.clone(); c.collect_garbage();
        let s = serde_json::to_vec(&c).map_err(|e| e.to_string())?;
        // Atomic write: a failure halfway through does not destroy the previous project.
        let tmp = p.with_extension("bclick.tmp");
        std::fs::write(&tmp, s).and_then(|_| std::fs::rename(&tmp, p)).map_err(|e| e.to_string())
    }
    pub fn load(p: &std::path::Path) -> Result<Self, String> {
        let mut a: Self = serde_json::from_slice(&std::fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        if a.format > 1 { return Err("The project was made with a newer version of BoosterClick".into()); }
        if a.frames.is_empty() { a.frames.push(Frame::default()); }
        for f in &mut a.frames { if f.layers.is_empty() { f.layers.push(Layer::default()); } let n = f.layers.len(); for i in &mut f.instances { i.layer = i.layer.min(n - 1); } }
        a.players.resize(4, PlayerCtl::default());
        for pl in &mut a.players { let d = PlayerCtl::default().keys; while pl.keys.len() < 8 { pl.keys.push(d[pl.keys.len()].clone()); } }
        a.migrate_spanish();
        Ok(a)
    }
    /// Projects saved by the Spanish build: translates default animation and shader names, and the
    /// system object and qualifier names that expressions refer to. Safe to run on any project.
    fn migrate_spanish(&mut self) {
        for o in &mut self.objects {
            for (i, an) in o.anims.iter_mut().enumerate().take(ANIM_NAMES.len()) { if an.name == OLD_ANIM_NAMES[i] { an.name = ANIM_NAMES[i].into(); } }
            if let Some(id) = crate::gfx::shader_id(&o.shader) { o.shader = id.into(); }
        }
        let mut names = BTreeMap::new();
        for i in SYS_PLAYER1..SYS_PLAYER1 + 4 { names.insert(format!("Jugador {}", i - 6), system_name(i)); }
        for q in 0..NUM_QUALIFIERS {
            let old = match self.qualifier_names.get(&q) { Some(n) => n.clone(), None => OLD_QUALIFIER_NAMES.get(q as usize).map_or_else(|| q.to_string(), |n| n.to_string()) };
            names.entry(format!("Grupo.{old}")).or_insert_with(|| qualifier_name(self, q));
        }
        // An object that really has one of the old names keeps its references.
        for o in &self.objects { names.remove(&o.name); }
        self.all_lines(&mut |ls| for_items(ls, &mut |it| for p in &mut it.p { if let Param::Expr(e) | Param::Cmp(_, e) = p { if e.contains("Jugador ") || e.contains("Grupo.") { *e = crate::expr::map_object_names(e, &|n| names.get(n).cloned()); } } }));
    }
}
pub fn default_sprite() -> Image {
    let mut i = Image::new(32, 32); i.hot = (16, 16); i.act = (16, 16);
    for y in 0..32 { for x in 0..32 {
        let (dx, dy) = ((x as f64 - 15.5).abs(), (y as f64 - 15.5).abs());
        if dx + dy < 15.5 { i.set(x, y, if dx + dy > 13.0 { [20, 70, 80, 255] } else if x + y < 28 { [80, 210, 190, 255] } else { [30, 150, 150, 255] }); }
    } }
    i
}
pub fn default_backdrop() -> Image {
    let mut i = Image::new(64, 64);
    for y in 0..64 { for x in 0..64 { i.set(x, y, if x % 32 == 0 || y % 16 == 0 { [70, 60, 90, 255] } else { [150, 130, 180, 255] }); } }
    i
}
