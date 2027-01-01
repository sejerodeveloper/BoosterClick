//! Object type catalog: properties, conditions, actions and expressions.
use crate::model::*;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq)]
pub enum PK { Expr, Str, Cmp, CmpS, Obj, Key, Zone, Dirs, Pos, Choice(Vec<String>), Anim, Frame, Sound, Val, ValS, Flag, GVal, GStr, Group, Move }
#[derive(Clone, Debug)]
pub struct Ace { pub id: String, pub menu: String, pub label: String, pub params: Vec<PK>, pub trig: bool }
#[derive(Clone, Debug)]
pub struct ExprDef { pub name: String, pub args: String, pub desc: String }
#[derive(Clone, Debug, PartialEq)]
pub enum PropKind { Num, Bool, Text, MultiText, Color, List, Image, Font, Choice(Vec<String>) }
#[derive(Clone, Debug)]
pub struct PropDef { pub key: String, pub label: String, pub kind: PropKind, pub default: PVal }
#[derive(Clone, Debug, Default)]
pub struct TypeDef { pub id: &'static str, pub name: &'static str, pub cat: &'static str, pub flags: Vec<&'static str>, pub desc: &'static str, pub props: Vec<PropDef>, pub conds: Vec<Ace>, pub acts: Vec<Ace>, pub exprs: Vec<ExprDef> }
impl TypeDef {
    pub fn has(&self, f: &str) -> bool { self.flags.contains(&f) }
    pub fn cond(&self, id: &str) -> Option<&Ace> { self.conds.iter().find(|a| a.id == id) }
    pub fn act(&self, id: &str) -> Option<&Ace> { self.acts.iter().find(|a| a.id == id) }
    pub fn is_static(&self) -> bool { self.has("static") }
    pub fn is_system(&self) -> bool { self.has("system") }
}
/// Extensions that depend on external services and are not available.
pub const UNAVAILABLE: &[(&str, &str)] = &[
    ("Video (AVI, DirectShow, QuickTime)", "needs a video decoder"), ("ActiveX, Flash and embedded browser", "retired technologies or ones that require a web engine"),
    ("ODBC / SQLite", "not implemented"), ("FTP and sending email without a mail program", "not implemented"), ("CD audio, MCI and MIDI", "not implemented"), ("Reading PDF files", "not implemented"),
    ("Lua and other languages", "not implemented"), ("Steam, ads and purchases", "require third-party accounts and SDKs"), ("Objects exclusive to Android, iOS and HTML5", "depend on the build system, which was asked to be left for later"),
    ("Physics: ropes, chains, joints and motors", "the current physics engine only handles independent bodies"), ("Touch sensors and accelerometer", "not implemented"), ("Memory and control of other processes", "omitted for safety"),
    ("Data grid, tabs, calendar and docking bar", "not implemented"),
];

fn split_list(s: &str) -> Vec<String> { s.split(';').filter(|x| !x.is_empty()).map(String::from).collect() }
fn choices(s: &str) -> Option<Vec<String>> { let a = s.find('[')?; Some(split_list(&s[a + 1..s.len() - 1])) }
fn pk(s: &str) -> PK {
    match s { "e" => PK::Expr, "s" => PK::Str, "c" => PK::Cmp, "cs" => PK::CmpS, "o" => PK::Obj, "k" => PK::Key, "z" => PK::Zone, "d" => PK::Dirs, "pos" => PK::Pos, "an" => PK::Anim, "fr" => PK::Frame, "sd" => PK::Sound,
        "v" => PK::Val, "vs" => PK::ValS, "fl" => PK::Flag, "gv" => PK::GVal, "gs" => PK::GStr, "g" => PK::Group, "mv" => PK::Move, _ => PK::Choice(choices(s).unwrap_or_else(|| panic!("parameter {s}"))) }
}
fn col(s: &str) -> [u8; 3] { let v: Vec<u8> = s.split(',').map(|x| x.parse().unwrap()).collect(); [v[0], v[1], v[2]] }

fn load() -> Vec<TypeDef> {
    let mut mix: HashMap<&str, TypeDef> = HashMap::new(); let mut out: Vec<TypeDef> = vec![];
    let mut cur: Option<TypeDef> = None;
    fn done<'a>(c: Option<TypeDef>, mix: &mut HashMap<&'a str, TypeDef>, out: &mut Vec<TypeDef>) { if let Some(c) = c { if let Some(m) = c.id.strip_prefix('+') { mix.insert(Box::leak(m.to_string().into_boxed_str()), c); } else { out.push(c); } } }
    for l in include_str!("catalog.def").lines() {
        if l.is_empty() || l.starts_with('#') { continue; }
        if let Some(h) = l.strip_prefix('@') {
            done(cur.take(), &mut mix, &mut out);
            let f: Vec<&'static str> = h.split('|').collect();
            let mut t = TypeDef { id: f[0], name: f[1], cat: f[2], flags: f[3].split(',').filter(|x| !x.is_empty()).collect(), desc: f.get(4).copied().unwrap_or(""), ..Default::default() };
            if let Some(b) = t.flags.first().and_then(|x| x.strip_prefix('=')) { let s = out.iter().find(|x| x.id == b).unwrap().clone(); t.flags = s.flags; t.props = s.props; t.conds = s.conds; t.acts = s.acts; t.exprs = s.exprs; }
            else { for m in t.flags.clone() { if let Some(s) = mix.get(m) { t.conds.extend(s.conds.clone()); t.acts.extend(s.acts.clone()); t.exprs.extend(s.exprs.clone()); } } }
            cur = Some(t); continue;
        }
        let t = cur.as_mut().unwrap(); let (k, r) = l.split_at(2); let f: Vec<&str> = r.split('|').collect();
        match k {
            "P " => {
                let kind = match f[2] { "num" => PropKind::Num, "bool" => PropKind::Bool, "text" => PropKind::Text, "multitext" => PropKind::MultiText, "color" => PropKind::Color, "list" => PropKind::List, "image" => PropKind::Image, "font" => PropKind::Font, c => PropKind::Choice(choices(c).unwrap()) };
                let d = f[3]; let default = match kind { PropKind::Num | PropKind::Choice(_) => PVal::N(d.parse().unwrap()), PropKind::Bool => PVal::B(d == "1"), PropKind::Color => PVal::C(col(d)), PropKind::List => PVal::L(split_list(d)), PropKind::Image => PVal::I(0), _ => PVal::S(d.into()) };
                t.props.push(PropDef { key: f[0].into(), label: f[1].into(), kind, default });
            }
            "C " | "T " | "A " => {
                // The ';' in choices does not separate parameters; commas do.
                let a = Ace { id: f[0].into(), menu: f[1].into(), label: f[2].into(), params: f[3].split(',').filter(|x| !x.is_empty()).map(pk).collect(), trig: k == "T " };
                let list = if k == "A " { &mut t.acts } else { &mut t.conds };
                if let Some(old) = list.iter_mut().find(|x| x.id == a.id) { *old = a } else { list.push(a) }
            }
            "E " => t.exprs.push(ExprDef { name: f[0].into(), args: f[1].into(), desc: f[2].into() }),
            _ => panic!("invalid catalog line: {l}"),
        }
    }
    done(cur, &mut mix, &mut out); out
}
pub fn all() -> &'static [TypeDef] { static C: OnceLock<Vec<TypeDef>> = OnceLock::new(); C.get_or_init(load) }
pub fn find(id: &str) -> Option<&'static TypeDef> { static M: OnceLock<HashMap<&'static str, usize>> = OnceLock::new(); M.get_or_init(|| all().iter().enumerate().map(|(i, t)| (t.id, i)).collect()).get(id).map(|i| &all()[*i]) }
pub fn get(id: &str) -> &'static TypeDef { find(id).unwrap_or_else(|| find("active").unwrap()) }
/// Is this an expression whose first argument is an object name?
pub fn is_object_expr(n: &str) -> bool { static S: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new(); S.get_or_init(|| all().iter().filter(|t| !t.is_system() || t.id == "player").flat_map(|t| t.exprs.iter().map(|e| e.name.as_str())).collect()).contains(n) }

/// (key, label, default value, minimum, maximum)
pub type MP = (&'static str, &'static str, f64, f64, f64);
pub const MOVEMENTS: [(&str, &str); 24] = [("static", "Static"), ("ball", "Bouncing Ball"), ("path", "Path"), ("mouse", "Mouse Controlled"), ("eight", "Eight Directions"), ("car", "Race Car"), ("platform", "Platform"), ("pinball", "Pinball"),
    ("circular", "Circular"), ("drag", "Drag and Drop"), ("invaders", "Invaders"), ("present", "Presentation"), ("polygon", "Regular Polygon"), ("ellipse", "Ellipse"), ("sine", "Sine Wave"), ("spaceship", "Spaceship"), ("vector", "Vector"), ("inout", "In and Out"), ("chase", "Chase Mouse"),
    ("ph_body", "Physics: Free Body"), ("ph_static", "Physics: Fixed"), ("ph_eight", "Physics: Eight Directions"), ("ph_platform", "Physics: Platform"), ("ph_ship", "Physics: Ship")];
pub fn movement_params(kind: &str) -> &'static [MP] {
    const SPD: MP = ("speed", "Speed", 50.0, 0.0, 100.0); const ACC: MP = ("accel", "Acceleration", 50.0, 0.0, 100.0); const DEC: MP = ("decel", "Deceleration", 50.0, 0.0, 100.0);
    const PL: MP = ("player", "Player", 1.0, 1.0, 4.0); const MOV: MP = ("start", "Moving at start", 1.0, 0.0, 1.0); const GR: MP = ("gravity", "Gravity", 40.0, 0.0, 100.0);
    const FR: MP = ("friction", "Friction (%)", 20.0, 0.0, 100.0); const EL: MP = ("elastic", "Elasticity (%)", 50.0, 0.0, 100.0); const MA: MP = ("mass", "Mass", 1.0, 0.01, 1000.0); const GS: MP = ("gscale", "Gravity scale", 1.0, -10.0, 10.0);
    match kind {
        "ball" => &[SPD, ("decel", "Deceleration", 0.0, 0.0, 100.0), MOV, ("angles", "Number of angles (8, 16, 32)", 32.0, 8.0, 32.0), ("randomize", "Randomize bounce (%)", 0.0, 0.0, 100.0), ("security", "Anti-stuck security (%)", 50.0, 0.0, 100.0)],
        "path" => &[SPD, MOV, ("loop", "Loop", 0.0, 0.0, 1.0), ("back", "Reverse at end", 0.0, 0.0, 1.0), ("repos", "Reposition at end", 0.0, 0.0, 1.0)],
        "mouse" => &[PL, ("x1", "Left limit", 0.0, -99999.0, 99999.0), ("y1", "Top limit", 0.0, -99999.0, 99999.0), ("x2", "Right limit", 640.0, -99999.0, 99999.0), ("y2", "Bottom limit", 480.0, -99999.0, 99999.0)],
        "eight" => &[PL, SPD, ACC, DEC, ("start", "Moving at start", 0.0, 0.0, 1.0), ("allowed", "Allowed directions (4 or 8)", 8.0, 4.0, 8.0)],
        "car" => &[PL, SPD, ACC, DEC, ("start", "Moving at start", 0.0, 0.0, 1.0), ("rot", "Rotation speed", 50.0, 0.0, 100.0), ("angles", "Number of angles (4 to 32)", 32.0, 4.0, 32.0), ("reverse", "Allow reverse", 1.0, 0.0, 1.0)],
        "platform" => &[PL, SPD, ACC, DEC, GR, ("jump", "Jump strength", 50.0, 0.0, 100.0), ("jumpctl", "Jump: 0 none, 1 up, 2 button 1, 3 button 2", 2.0, 0.0, 3.0)],
        "pinball" => &[SPD, GR, ("decel", "Deceleration", 5.0, 0.0, 100.0), MOV],
        "circular" => &[("radius", "Radius", 80.0, 0.0, 9999.0), ("angle", "Starting angle", 0.0, 0.0, 360.0), ("avel", "Angular velocity (degrees/s)", 90.0, -3600.0, 3600.0), ("spiral", "Spiral (pixels/s)", 0.0, -9999.0, 9999.0), MOV],
        "drag" => &[("button", "Button: 0 left, 1 middle, 2 right", 0.0, 0.0, 2.0), ("grid", "Snap to grid (0 = off)", 0.0, 0.0, 999.0), ("limit", "Keep inside the frame", 0.0, 0.0, 1.0), ("back", "Return on release", 0.0, 0.0, 1.0)],
        "invaders" => &[("stepx", "Horizontal step", 8.0, 0.0, 999.0), ("stepy", "Drop at edge", 16.0, 0.0, 999.0), ("delay", "Milliseconds per step", 300.0, 10.0, 60000.0), ("x1", "Left limit", 0.0, -99999.0, 99999.0), ("x2", "Right limit", 640.0, -99999.0, 99999.0), ("faster", "Speed-up on each drop (%)", 5.0, 0.0, 90.0), MOV],
        "present" | "inout" => &[("dx", "Relative origin X", -400.0, -99999.0, 99999.0), ("dy", "Relative origin Y", 0.0, -99999.0, 99999.0), ("ms", "Duration (ms)", 800.0, 1.0, 600000.0), ("delay", "Delay (ms)", 0.0, 0.0, 600000.0), ("curve", "Curve (0 linear to 6 back)", 2.0, 0.0, 6.0), MOV],
        "polygon" => &[("sides", "Sides", 4.0, 3.0, 64.0), ("radius", "Radius", 80.0, 1.0, 9999.0), ("pps", "Speed (pixels/s)", 100.0, -9999.0, 9999.0), ("angle", "Starting angle", 0.0, 0.0, 360.0), ("rot", "Rotation (degrees/s)", 0.0, -3600.0, 3600.0), MOV],
        "ellipse" => &[("rx", "Radius X", 100.0, 0.0, 9999.0), ("ry", "Radius Y", 50.0, 0.0, 9999.0), ("angle", "Starting angle", 0.0, 0.0, 360.0), ("avel", "Angular velocity (degrees/s)", 90.0, -3600.0, 3600.0), ("rot", "Tilt", 0.0, 0.0, 360.0), MOV],
        "sine" => &[("pps", "Speed (pixels/s)", 100.0, 0.0, 9999.0), ("angle", "Travel angle", 0.0, 0.0, 360.0), ("amp", "Amplitude", 40.0, 0.0, 9999.0), ("len", "Wavelength", 160.0, 1.0, 9999.0), MOV],
        "spaceship" => &[PL, ("power", "Thrust", 50.0, 0.0, 100.0), ("rot", "Rotation speed", 50.0, 0.0, 100.0), ("gravity", "Gravity", 0.0, 0.0, 100.0), ("angle", "Gravity angle", 270.0, 0.0, 360.0), ("friction", "Braking (%)", 5.0, 0.0, 100.0), ("speed", "Maximum speed", 60.0, 0.0, 250.0)],
        "vector" => &[("pps", "Speed (pixels/s)", 100.0, -9999.0, 9999.0), ("angle", "Angle", 0.0, 0.0, 360.0), ("apps", "Acceleration (pixels/s²)", 0.0, -9999.0, 9999.0), ("gravity", "Gravity (pixels/s²)", 0.0, -9999.0, 9999.0), ("bounce", "Bounce off obstacles", 0.0, 0.0, 1.0), MOV],
        "chase" => &[("pps", "Speed (pixels/s)", 150.0, 0.0, 9999.0), ("dist", "Stopping distance", 4.0, 0.0, 9999.0), MOV],
        "ph_body" => &[MA, EL, FR, GS, ("vx", "Initial X velocity", 0.0, -9999.0, 9999.0), ("vy", "Initial Y velocity", 0.0, -9999.0, 9999.0)],
        "ph_static" => &[EL, FR],
        "ph_eight" => &[PL, MA, EL, FR, ("gscale", "Gravity scale", 0.0, -10.0, 10.0), ("pps", "Speed (pixels/s)", 200.0, 0.0, 9999.0)],
        "ph_platform" => &[PL, MA, ("elastic", "Elasticity (%)", 0.0, 0.0, 100.0), FR, GS, ("pps", "Speed (pixels/s)", 180.0, 0.0, 9999.0), ("jump", "Jump (pixels/s)", 380.0, 0.0, 9999.0)],
        "ph_ship" => &[PL, MA, EL, FR, GS, ("thrust", "Thrust (pixels/s²)", 900.0, 0.0, 99999.0), ("rot", "Rotation speed", 50.0, 0.0, 100.0)],
        _ => &[],
    }
}
pub fn default_param(k: &PK, app: &App) -> Param {
    match k {
        PK::Expr => Param::Expr("0".into()), PK::Str => Param::Expr("\"\"".into()), PK::Cmp => Param::Cmp(Cmp::Eq, "0".into()), PK::CmpS => Param::Cmp(Cmp::Eq, "\"\"".into()),
        PK::Obj => Param::Obj(app.objects.iter().find(|o| !get(&o.kind).is_static()).map_or(0, |o| o.id)), PK::Key => Param::Key("Space".into()), PK::Zone => Param::Zone([0, 0, 100, 100]), PK::Dirs => Param::Dirs(1),
        PK::Pos => Param::Pos { rel: None, x: 0.0, y: 0.0, action_point: false, layer: 0 }, PK::Group => Param::Text(String::new()), _ => Param::Choice(0),
    }
}
pub fn param_text(app: &App, owner: ObjId, k: &PK, p: &Param) -> String {
    let ob = app.object(owner);
    let named = |n: Option<&String>, d: &str, i: i32| match n { Some(n) if !n.is_empty() => n.clone(), _ => format!("{d} {i}") };
    match (k, p) {
        (_, Param::Expr(e)) => e.clone(), (_, Param::Cmp(c, e)) => format!("{} {e}", CMPS.iter().find(|x| x.0 == *c).unwrap().1), (_, Param::Obj(o)) => app.obj_name(*o), (_, Param::Key(s)) => key_label(s), (_, Param::Zone(z)) => format!("({}, {})–({}, {})", z[0], z[1], z[2], z[3]),
        (_, Param::Dirs(d)) => if *d == u32::MAX { "any direction".into() } else { let v: Vec<_> = (0..32).filter(|i| d >> i & 1 == 1).map(|i| dir_label(i)).collect(); v.join(" or ") },
        (_, Param::Pos { rel, x, y, .. }) => match rel { Some(o) => format!("({x}, {y}) from {}", app.obj_name(*o)), None => format!("({x}, {y})") },
        (PK::Choice(c), Param::Choice(i)) => c.get(*i as usize).cloned().unwrap_or_default(),
        (PK::Anim, Param::Choice(i)) => named(ob.and_then(|o| o.anims.get(*i as usize)).map(|a| &a.name), ANIM_NAMES.get(*i as usize).unwrap_or(&"animation"), *i),
        (PK::Frame, Param::Choice(i)) => named(app.frames.get(*i as usize).map(|f| &f.name), "frame", *i + 1), (PK::Sound, Param::Choice(i)) => named(app.sounds.get(*i as usize).map(|s| &s.name), "sound", *i),
        (PK::Val, Param::Choice(i)) => named(ob.and_then(|o| o.values.get(*i as usize)).map(|v| &v.0), "value", *i), (PK::ValS, Param::Choice(i)) => named(ob.and_then(|o| o.strings.get(*i as usize)).map(|v| &v.0), "string", *i), (PK::Flag, Param::Choice(i)) => named(ob.and_then(|o| o.flags.get(*i as usize)).map(|v| &v.0), "flag", *i),
        (PK::GVal, Param::Choice(i)) => named(app.gvalues.get(*i as usize).map(|v| &v.0), "global", *i), (PK::GStr, Param::Choice(i)) => named(app.gstrings.get(*i as usize).map(|v| &v.0), "global string", *i), (PK::Move, Param::Choice(i)) => named(ob.and_then(|o| o.movements.get(*i as usize)).map(|m| &m.name), "movement", *i),
        (_, Param::Text(t)) => format!("“{t}”"), (_, Param::Choice(i)) => i.to_string(), (_, Param::Image(i)) => format!("image {i}"), (_, Param::Color(c)) => format!("{c:?}"),
    }
}
pub fn dir_label(d: u32) -> String { const N: [&str; 8] = ["right", "up-right", "up", "up-left", "left", "down-left", "down", "down-right"]; if d % 4 == 0 { N[(d / 4) as usize].into() } else { format!("dir. {d}") } }
pub fn describe(app: &App, it: &Item, action: bool) -> String {
    let t = get(app.obj_kind(it.obj)); let Some(a) = (if action { t.act(&it.id) } else { t.cond(&it.id) }) else { return format!("({} unavailable)", it.id) };
    // Single pass: a parameter's text may contain braces.
    let mut s = String::new(); let mut r = a.label.as_str();
    while let Some(i) = r.find('{') {
        s += &r[..i]; let j = i + r[i..].find('}').unwrap(); let k = &r[i + 1..j];
        if k == "o" { s += &app.obj_name(it.obj) } else { let n: usize = k.parse().unwrap(); if let (Some(k), Some(p)) = (a.params.get(n), it.p.get(n)) { s += &param_text(app, it.obj, k, p) } }
        r = &r[j + 1..];
    }
    s += r; if it.not { format!("NOT: {s}") } else { s }
}
pub const KEYS: &[(&str, &str)] = &[("Up", "Up"), ("Down", "Down"), ("Left", "Left"), ("Right", "Right"), ("Space", "Space"), ("Enter", "Enter"), ("Escape", "Escape"), ("Tab", "Tab"), ("Backspace", "Backspace"), ("Shift", "Shift"), ("Ctrl", "Control"), ("Alt", "Alt"), ("Insert", "Insert"), ("Delete", "Delete"), ("Home", "Home"), ("End", "End"), ("PageUp", "Page Up"), ("PageDown", "Page Down"),
    ("A", "A"), ("B", "B"), ("C", "C"), ("D", "D"), ("E", "E"), ("F", "F"), ("G", "G"), ("H", "H"), ("I", "I"), ("J", "J"), ("K", "K"), ("L", "L"), ("M", "M"), ("N", "N"), ("O", "O"), ("P", "P"), ("Q", "Q"), ("R", "R"), ("S", "S"), ("T", "T"), ("U", "U"), ("V", "V"), ("W", "W"), ("X", "X"), ("Y", "Y"), ("Z", "Z"),
    ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9"), ("Plus", "+"), ("Minus", "-"), ("Comma", ","), ("Period", "."), ("Slash", "/"),
    ("F1", "F1"), ("F2", "F2"), ("F3", "F3"), ("F4", "F4"), ("F5", "F5"), ("F6", "F6"), ("F7", "F7"), ("F8", "F8"), ("F9", "F9"), ("F10", "F10"), ("F11", "F11"), ("F12", "F12")];
pub fn key_label(k: &str) -> String { KEYS.iter().find(|x| x.0 == k).map_or(k.into(), |x| x.1.into()) }
