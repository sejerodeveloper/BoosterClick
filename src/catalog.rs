//! Catálogo de tipos de objeto: propiedades, condiciones, acciones y expresiones.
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
/// Extensiones que dependen de servicios externos y no están disponibles.
pub const UNAVAILABLE: &[(&str, &str)] = &[
    ("Vídeo (AVI, DirectShow, QuickTime)", "necesita un decodificador de vídeo"), ("ActiveX, Flash y navegador incrustado", "tecnologías retiradas o que requieren un motor web"),
    ("Impresión", "sin implementar"), ("ODBC / SQLite", "sin implementar"), ("FTP y correo", "sin implementar"), ("CD de audio, MCI y MIDI", "sin implementar"), ("Archivos ZIP / PDF", "sin implementar"),
    ("Lua y otros lenguajes", "sin implementar"), ("Steam, publicidad y compras", "requieren cuentas y SDK de terceros"), ("Objetos exclusivos de Android, iOS y HTML5", "dependen del sistema de compilación, que se pidió dejar para después"),
    ("Física: cuerdas, cadenas, uniones y motores", "el motor físico actual solo resuelve cuerpos sueltos"), ("Sensores táctiles y acelerómetro", "sin implementar"), ("Memoria y control de procesos ajenos", "omitido por seguridad"),
    ("Rejilla de datos, pestañas, calendario y barra acoplable", "sin implementar"),
];

fn split_list(s: &str) -> Vec<String> { s.split(';').filter(|x| !x.is_empty()).map(String::from).collect() }
fn choices(s: &str) -> Option<Vec<String>> { let a = s.find('[')?; Some(split_list(&s[a + 1..s.len() - 1])) }
fn pk(s: &str) -> PK {
    match s { "e" => PK::Expr, "s" => PK::Str, "c" => PK::Cmp, "cs" => PK::CmpS, "o" => PK::Obj, "k" => PK::Key, "z" => PK::Zone, "d" => PK::Dirs, "pos" => PK::Pos, "an" => PK::Anim, "fr" => PK::Frame, "sd" => PK::Sound,
        "v" => PK::Val, "vs" => PK::ValS, "fl" => PK::Flag, "gv" => PK::GVal, "gs" => PK::GStr, "g" => PK::Group, "mv" => PK::Move, _ => PK::Choice(choices(s).unwrap_or_else(|| panic!("parámetro {s}"))) }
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
                // Los «;» de las opciones no separan parámetros; las comas sí.
                let a = Ace { id: f[0].into(), menu: f[1].into(), label: f[2].into(), params: f[3].split(',').filter(|x| !x.is_empty()).map(pk).collect(), trig: k == "T " };
                let list = if k == "A " { &mut t.acts } else { &mut t.conds };
                if let Some(old) = list.iter_mut().find(|x| x.id == a.id) { *old = a } else { list.push(a) }
            }
            "E " => t.exprs.push(ExprDef { name: f[0].into(), args: f[1].into(), desc: f[2].into() }),
            _ => panic!("línea de catálogo no válida: {l}"),
        }
    }
    done(cur, &mut mix, &mut out); out
}
pub fn all() -> &'static [TypeDef] { static C: OnceLock<Vec<TypeDef>> = OnceLock::new(); C.get_or_init(load) }
pub fn find(id: &str) -> Option<&'static TypeDef> { static M: OnceLock<HashMap<&'static str, usize>> = OnceLock::new(); M.get_or_init(|| all().iter().enumerate().map(|(i, t)| (t.id, i)).collect()).get(id).map(|i| &all()[*i]) }
pub fn get(id: &str) -> &'static TypeDef { find(id).unwrap_or_else(|| find("active").unwrap()) }
/// ¿Es una expresión cuyo primer argumento es el nombre de un objeto?
pub fn is_object_expr(n: &str) -> bool { static S: OnceLock<std::collections::HashSet<&'static str>> = OnceLock::new(); S.get_or_init(|| all().iter().filter(|t| !t.is_system() || t.id == "player").flat_map(|t| t.exprs.iter().map(|e| e.name.as_str())).collect()).contains(n) }

/// (clave, etiqueta, valor por defecto, mínimo, máximo)
pub type MP = (&'static str, &'static str, f64, f64, f64);
pub const MOVEMENTS: [(&str, &str); 24] = [("static", "Estático"), ("ball", "Bola que rebota"), ("path", "Camino"), ("mouse", "Controlado por ratón"), ("eight", "Ocho direcciones"), ("car", "Coche de carreras"), ("platform", "Plataformas"), ("pinball", "Pinball"),
    ("circular", "Circular"), ("drag", "Arrastrar y soltar"), ("invaders", "Invasores"), ("present", "Presentación"), ("polygon", "Polígono regular"), ("ellipse", "Elipse"), ("sine", "Onda senoidal"), ("spaceship", "Nave espacial"), ("vector", "Vector"), ("inout", "Entrada y salida"), ("chase", "Perseguir al ratón"),
    ("ph_body", "Física: cuerpo libre"), ("ph_static", "Física: fijo"), ("ph_eight", "Física: ocho direcciones"), ("ph_platform", "Física: plataformas"), ("ph_ship", "Física: nave")];
pub fn movement_params(kind: &str) -> &'static [MP] {
    const SPD: MP = ("speed", "Velocidad", 50.0, 0.0, 100.0); const ACC: MP = ("accel", "Aceleración", 50.0, 0.0, 100.0); const DEC: MP = ("decel", "Deceleración", 50.0, 0.0, 100.0);
    const PL: MP = ("player", "Jugador", 1.0, 1.0, 4.0); const MOV: MP = ("start", "En marcha al empezar", 1.0, 0.0, 1.0); const GR: MP = ("gravity", "Gravedad", 40.0, 0.0, 100.0);
    const FR: MP = ("friction", "Fricción (%)", 20.0, 0.0, 100.0); const EL: MP = ("elastic", "Elasticidad (%)", 50.0, 0.0, 100.0); const MA: MP = ("mass", "Masa", 1.0, 0.01, 1000.0); const GS: MP = ("gscale", "Escala de gravedad", 1.0, -10.0, 10.0);
    match kind {
        "ball" => &[SPD, ("decel", "Deceleración", 0.0, 0.0, 100.0), MOV, ("angles", "Número de ángulos (8, 16, 32)", 32.0, 8.0, 32.0), ("randomize", "Rebote al azar (%)", 0.0, 0.0, 100.0), ("security", "Seguridad antibloqueo (%)", 50.0, 0.0, 100.0)],
        "path" => &[SPD, MOV, ("loop", "Repetir", 0.0, 0.0, 1.0), ("back", "Invertir al final", 0.0, 0.0, 1.0), ("repos", "Volver al inicio al terminar", 0.0, 0.0, 1.0)],
        "mouse" => &[PL, ("x1", "Límite izquierdo", 0.0, -99999.0, 99999.0), ("y1", "Límite superior", 0.0, -99999.0, 99999.0), ("x2", "Límite derecho", 640.0, -99999.0, 99999.0), ("y2", "Límite inferior", 480.0, -99999.0, 99999.0)],
        "eight" => &[PL, SPD, ACC, DEC, ("start", "En marcha al empezar", 0.0, 0.0, 1.0), ("allowed", "Direcciones permitidas (4 u 8)", 8.0, 4.0, 8.0)],
        "car" => &[PL, SPD, ACC, DEC, ("start", "En marcha al empezar", 0.0, 0.0, 1.0), ("rot", "Velocidad de giro", 50.0, 0.0, 100.0), ("angles", "Número de ángulos (4 a 32)", 32.0, 4.0, 32.0), ("reverse", "Permitir marcha atrás", 1.0, 0.0, 1.0)],
        "platform" => &[PL, SPD, ACC, DEC, GR, ("jump", "Fuerza de salto", 50.0, 0.0, 100.0), ("jumpctl", "Salto: 0 no, 1 arriba, 2 botón 1, 3 botón 2", 2.0, 0.0, 3.0)],
        "pinball" => &[SPD, GR, ("decel", "Deceleración", 5.0, 0.0, 100.0), MOV],
        "circular" => &[("radius", "Radio", 80.0, 0.0, 9999.0), ("angle", "Ángulo inicial", 0.0, 0.0, 360.0), ("avel", "Velocidad angular (grados/s)", 90.0, -3600.0, 3600.0), ("spiral", "Espiral (píxeles/s)", 0.0, -9999.0, 9999.0), MOV],
        "drag" => &[("button", "Botón: 0 izq., 1 centro, 2 der.", 0.0, 0.0, 2.0), ("grid", "Ajustar a cuadrícula (0 no)", 0.0, 0.0, 999.0), ("limit", "Mantener dentro de la escena", 0.0, 0.0, 1.0), ("back", "Volver al soltar", 0.0, 0.0, 1.0)],
        "invaders" => &[("stepx", "Paso horizontal", 8.0, 0.0, 999.0), ("stepy", "Bajada en el borde", 16.0, 0.0, 999.0), ("delay", "Milisegundos por paso", 300.0, 10.0, 60000.0), ("x1", "Límite izquierdo", 0.0, -99999.0, 99999.0), ("x2", "Límite derecho", 640.0, -99999.0, 99999.0), ("faster", "Aceleración en cada bajada (%)", 5.0, 0.0, 90.0), MOV],
        "present" | "inout" => &[("dx", "Origen X relativo", -400.0, -99999.0, 99999.0), ("dy", "Origen Y relativo", 0.0, -99999.0, 99999.0), ("ms", "Duración (ms)", 800.0, 1.0, 600000.0), ("delay", "Espera (ms)", 0.0, 0.0, 600000.0), ("curve", "Curva (0 lineal a 6 retroceso)", 2.0, 0.0, 6.0), MOV],
        "polygon" => &[("sides", "Lados", 4.0, 3.0, 64.0), ("radius", "Radio", 80.0, 1.0, 9999.0), ("pps", "Velocidad (píxeles/s)", 100.0, -9999.0, 9999.0), ("angle", "Ángulo inicial", 0.0, 0.0, 360.0), ("rot", "Giro (grados/s)", 0.0, -3600.0, 3600.0), MOV],
        "ellipse" => &[("rx", "Radio X", 100.0, 0.0, 9999.0), ("ry", "Radio Y", 50.0, 0.0, 9999.0), ("angle", "Ángulo inicial", 0.0, 0.0, 360.0), ("avel", "Velocidad angular (grados/s)", 90.0, -3600.0, 3600.0), ("rot", "Inclinación", 0.0, 0.0, 360.0), MOV],
        "sine" => &[("pps", "Velocidad (píxeles/s)", 100.0, 0.0, 9999.0), ("angle", "Ángulo de avance", 0.0, 0.0, 360.0), ("amp", "Amplitud", 40.0, 0.0, 9999.0), ("len", "Longitud de onda", 160.0, 1.0, 9999.0), MOV],
        "spaceship" => &[PL, ("power", "Impulso", 50.0, 0.0, 100.0), ("rot", "Velocidad de giro", 50.0, 0.0, 100.0), ("gravity", "Gravedad", 0.0, 0.0, 100.0), ("angle", "Ángulo de gravedad", 270.0, 0.0, 360.0), ("friction", "Frenado (%)", 5.0, 0.0, 100.0), ("speed", "Velocidad máxima", 60.0, 0.0, 250.0)],
        "vector" => &[("pps", "Velocidad (píxeles/s)", 100.0, -9999.0, 9999.0), ("angle", "Ángulo", 0.0, 0.0, 360.0), ("apps", "Aceleración (píxeles/s²)", 0.0, -9999.0, 9999.0), ("gravity", "Gravedad (píxeles/s²)", 0.0, -9999.0, 9999.0), ("bounce", "Rebotar en los obstáculos", 0.0, 0.0, 1.0), MOV],
        "chase" => &[("pps", "Velocidad (píxeles/s)", 150.0, 0.0, 9999.0), ("dist", "Distancia de parada", 4.0, 0.0, 9999.0), MOV],
        "ph_body" => &[MA, EL, FR, GS, ("vx", "Velocidad X inicial", 0.0, -9999.0, 9999.0), ("vy", "Velocidad Y inicial", 0.0, -9999.0, 9999.0)],
        "ph_static" => &[EL, FR],
        "ph_eight" => &[PL, MA, EL, FR, ("gscale", "Escala de gravedad", 0.0, -10.0, 10.0), ("pps", "Velocidad (píxeles/s)", 200.0, 0.0, 9999.0)],
        "ph_platform" => &[PL, MA, ("elastic", "Elasticidad (%)", 0.0, 0.0, 100.0), FR, GS, ("pps", "Velocidad (píxeles/s)", 180.0, 0.0, 9999.0), ("jump", "Salto (píxeles/s)", 380.0, 0.0, 9999.0)],
        "ph_ship" => &[PL, MA, EL, FR, GS, ("thrust", "Empuje (píxeles/s²)", 900.0, 0.0, 99999.0), ("rot", "Velocidad de giro", 50.0, 0.0, 100.0)],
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
        (_, Param::Dirs(d)) => if *d == u32::MAX { "cualquier dirección".into() } else { let v: Vec<_> = (0..32).filter(|i| d >> i & 1 == 1).map(|i| dir_label(i)).collect(); v.join(" o ") },
        (_, Param::Pos { rel, x, y, .. }) => match rel { Some(o) => format!("({x}, {y}) desde {}", app.obj_name(*o)), None => format!("({x}, {y})") },
        (PK::Choice(c), Param::Choice(i)) => c.get(*i as usize).cloned().unwrap_or_default(),
        (PK::Anim, Param::Choice(i)) => named(ob.and_then(|o| o.anims.get(*i as usize)).map(|a| &a.name), ANIM_NAMES.get(*i as usize).unwrap_or(&"animación"), *i),
        (PK::Frame, Param::Choice(i)) => named(app.frames.get(*i as usize).map(|f| &f.name), "escena", *i + 1), (PK::Sound, Param::Choice(i)) => named(app.sounds.get(*i as usize).map(|s| &s.name), "sonido", *i),
        (PK::Val, Param::Choice(i)) => named(ob.and_then(|o| o.values.get(*i as usize)).map(|v| &v.0), "valor", *i), (PK::ValS, Param::Choice(i)) => named(ob.and_then(|o| o.strings.get(*i as usize)).map(|v| &v.0), "texto", *i), (PK::Flag, Param::Choice(i)) => named(ob.and_then(|o| o.flags.get(*i as usize)).map(|v| &v.0), "marca", *i),
        (PK::GVal, Param::Choice(i)) => named(app.gvalues.get(*i as usize).map(|v| &v.0), "global", *i), (PK::GStr, Param::Choice(i)) => named(app.gstrings.get(*i as usize).map(|v| &v.0), "texto global", *i), (PK::Move, Param::Choice(i)) => named(ob.and_then(|o| o.movements.get(*i as usize)).map(|m| &m.name), "movimiento", *i),
        (_, Param::Text(t)) => format!("«{t}»"), (_, Param::Choice(i)) => i.to_string(), (_, Param::Image(i)) => format!("imagen {i}"), (_, Param::Color(c)) => format!("{c:?}"),
    }
}
pub fn dir_label(d: u32) -> String { const N: [&str; 8] = ["derecha", "arriba-derecha", "arriba", "arriba-izquierda", "izquierda", "abajo-izquierda", "abajo", "abajo-derecha"]; if d % 4 == 0 { N[(d / 4) as usize].into() } else { format!("dir. {d}") } }
pub fn describe(app: &App, it: &Item, action: bool) -> String {
    let t = get(app.obj_kind(it.obj)); let Some(a) = (if action { t.act(&it.id) } else { t.cond(&it.id) }) else { return format!("({} no disponible)", it.id) };
    // Una sola pasada: el texto de un parámetro puede contener llaves.
    let mut s = String::new(); let mut r = a.label.as_str();
    while let Some(i) = r.find('{') {
        s += &r[..i]; let j = i + r[i..].find('}').unwrap(); let k = &r[i + 1..j];
        if k == "o" { s += &app.obj_name(it.obj) } else { let n: usize = k.parse().unwrap(); if let (Some(k), Some(p)) = (a.params.get(n), it.p.get(n)) { s += &param_text(app, it.obj, k, p) } }
        r = &r[j + 1..];
    }
    s += r; if it.not { format!("NO: {s}") } else { s }
}
pub const KEYS: &[(&str, &str)] = &[("Up", "Arriba"), ("Down", "Abajo"), ("Left", "Izquierda"), ("Right", "Derecha"), ("Space", "Espacio"), ("Enter", "Entrar"), ("Escape", "Escape"), ("Tab", "Tabulador"), ("Backspace", "Retroceso"), ("Shift", "Mayús"), ("Ctrl", "Control"), ("Alt", "Alt"), ("Insert", "Insertar"), ("Delete", "Suprimir"), ("Home", "Inicio"), ("End", "Fin"), ("PageUp", "Re Pág"), ("PageDown", "Av Pág"),
    ("A", "A"), ("B", "B"), ("C", "C"), ("D", "D"), ("E", "E"), ("F", "F"), ("G", "G"), ("H", "H"), ("I", "I"), ("J", "J"), ("K", "K"), ("L", "L"), ("M", "M"), ("N", "N"), ("O", "O"), ("P", "P"), ("Q", "Q"), ("R", "R"), ("S", "S"), ("T", "T"), ("U", "U"), ("V", "V"), ("W", "W"), ("X", "X"), ("Y", "Y"), ("Z", "Z"),
    ("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4"), ("5", "5"), ("6", "6"), ("7", "7"), ("8", "8"), ("9", "9"), ("Plus", "+"), ("Minus", "-"), ("Comma", ","), ("Period", "."), ("Slash", "/"),
    ("F1", "F1"), ("F2", "F2"), ("F3", "F3"), ("F4", "F4"), ("F5", "F5"), ("F6", "F6"), ("F7", "F7"), ("F8", "F8"), ("F9", "F9"), ("F10", "F10"), ("F11", "F11"), ("F12", "F12")];
pub fn key_label(k: &str) -> String { KEYS.iter().find(|x| x.0 == k).map_or(k.into(), |x| x.1.into()) }
