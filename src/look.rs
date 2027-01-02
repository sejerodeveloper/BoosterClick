//! How the 3D objects look: customisable characters, defaults of every kind and their drawing.
use crate::{model::{App, ObjectDef}, three::*};

pub const STYLES: [&str; 8] = ["Booster robot", "Person", "Cat", "Slime", "Knight", "Alien", "Only my parts", "Imported model"];

/// Appearance of a character or an NPC, taken from the properties of its object.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub style: i32, pub accent: [u8; 3], pub skin: [u8; 3], pub hat: i32, pub back: i32 }
impl Look {
    pub fn of(d: &ObjectDef) -> Self { Self { style: d.num("look") as i32, accent: d.color("accent"), skin: d.color("skin"), hat: d.num("hat") as i32, back: d.num("pack") as i32 } }
}

/// The shape a part of this kind starts with.
pub fn shape_of(kind: &str) -> usize {
    match kind { "sphere3" => 1, "cylinder3" => 2, "wedge3" => 3, "cone3" => 4, "terrain3" => TERRAIN, "pyramid3" => 7, "torus3" => 8, "capsule3" => 9, "stairs3" => 10, _ => 0 }
}
/// A new part of a kind: its size, colour and behaviour before the user changes it.
pub fn defaults(kind: &str) -> Part3 {
    let shape = shape_of(kind);
    let p = Part3 { shape, ..Default::default() };
    let small = |color: [u8; 3]| Part3 { size: [0.6; 3], shape: 1, material: 5, color, solid: false, ..p.clone() };
    match kind {
        "player3" => Part3 { size: [1.0, 2.0, 1.0], color: [40, 110, 200], ..p },
        "npc3" => Part3 { size: [1.0, 2.0, 1.0], color: [200, 90, 60], ..p },
        "light3" => Part3 { pos: [0.0, 4.0, 0.0], color: [255, 230, 170], size: [0.4; 3], ..small([0; 3]) },
        "particles3" => small([255, 150, 40]),
        "camera3" => Part3 { pos: [10.0, 8.0, 14.0], ..small([60, 60, 70]) },
        "sky3" => Part3 { pos: [0.0, 8.0, 0.0], ..small([255, 240, 215]) },
        "label3" => Part3 { pos: [0.0, 3.0, 0.0], ..small([255, 255, 255]) },
        "pickup3" => Part3 { size: [0.9, 0.3, 0.9], shape: 8, rot: [90.0, 0.0, 0.0], material: 10, color: [255, 205, 60], solid: false, ..p },
        "jumppad3" => Part3 { pos: [0.0, 0.15, 0.0], size: [2.4, 0.3, 2.4], shape: 2, material: 5, color: [255, 120, 40], ..p },
        "teleport3" => Part3 { pos: [0.0, 0.25, 0.0], size: [2.4, 0.5, 2.4], shape: 8, material: 5, color: [170, 90, 255], solid: false, ..p },
        "checkpoint3" => Part3 { pos: [0.0, 1.5, 0.0], size: [0.3, 3.0, 0.3], shape: 2, color: [230, 230, 235], solid: false, ..p },
        "hazard3" => Part3 { pos: [0.0, 0.1, 0.0], size: [4.0, 0.2, 4.0], material: 12, color: [200, 50, 20], ..p },
        "zone3" => Part3 { size: [4.0; 3], color: [80, 200, 255], alpha: 0.2, solid: false, ..p },
        "door3" => Part3 { pos: [0.0, 2.0, 0.0], size: [3.0, 4.0, 0.5], material: 4, color: [120, 130, 150], ..p },
        "water3" => Part3 { pos: [0.0, 0.5, 0.0], size: [12.0, 1.0, 12.0], material: WATER, color: [40, 130, 190], alpha: 0.6, solid: false, ..p },
        "terrain3" => Part3 { pos: [0.0, 0.0, 0.0], size: [60.0, 8.0, 60.0], color: [98, 142, 82], material: 3, ..p },
        _ => p,
    }
}

/// Builds the pieces of a character inside the box of its part. Positions and sizes are fractions of the box;
/// it faces -Z.
struct Rig<'a> { p: &'a Part3, q: Quat, s: Vec3, out: Vec<Draw> }
const BOX: usize = 0;
const BALL: usize = 1;
const TUBE: usize = 2;
const CONE: usize = 4;
const RING: usize = 8;
impl Rig<'_> {
    fn draw(&self, shape: usize, at: Vec3, rot: Quat, size: Vec3, color: [u8; 3], material: usize) -> Draw { Draw { shape, pos: Vec3::from(self.p.pos) + self.q * (at * self.s), rot, size: size * self.s, color, alpha: self.p.alpha, material, mesh: None, texture: None, tile: 4.0 } }
    fn at(&mut self, shape: usize, at: [f32; 3], size: [f32; 3], color: [u8; 3], material: usize) { let d = self.draw(shape, at.into(), self.q, size.into(), color, material); self.out.push(d); }
    /// A piece turned around its own centre.
    fn tilted(&mut self, shape: usize, at: [f32; 3], size: [f32; 3], x: f32, z: f32, color: [u8; 3]) { let r = self.q * Quat::from_rotation_z(z) * Quat::from_rotation_x(x); let d = self.draw(shape, at.into(), r, size.into(), color, 0); self.out.push(d); }
    /// A piece that hangs from a joint and swings around it.
    fn hang(&mut self, shape: usize, joint: Vec3, angle: f32, down: f32, forward: f32, size: [f32; 3], color: [u8; 3]) { let r = self.q * Quat::from_rotation_x(angle); let mut d = self.draw(shape, joint, r, size.into(), color, 0); d.pos += r * (Vec3::new(0.0, -down, -forward) * self.s); self.out.push(d); }
    /// Two arms and two legs that walk.
    fn limbs(&mut self, a: f32, arm: [u8; 3], hand: [u8; 3], leg: [u8; 3], foot: [u8; 3], thick: f32) {
        for side in [-1.0f32, 1.0] {
            let (sh, hip) = (Vec3::new(side * 0.4, 0.08, 0.0), Vec3::new(side * 0.17, -0.15, 0.0));
            self.hang(BALL, sh, -side * a, 0.0, 0.0, [0.2 * thick, 0.09, 0.2 * thick], arm); self.hang(TUBE, sh, -side * a, 0.1, 0.0, [0.14 * thick, 0.18, 0.14 * thick], arm); self.hang(BALL, sh, -side * a, 0.21, 0.0, [0.22, 0.1, 0.22], hand);
            self.hang(TUBE, hip, side * a, 0.12, 0.0, [0.19 * thick, 0.23, 0.19 * thick], leg); self.hang(BALL, hip, side * a, 0.28, 0.05, [0.3, 0.12, 0.42], foot);
        }
    }
    fn eyes(&mut self, y: f32, z: f32, gap: f32, size: f32, color: [u8; 3], material: usize) { for x in [-gap, gap] { self.at(BALL, [x, y, z], [size, size * 0.6, size * 0.6], color, material); } }
}

/// The character in a pose: `walk` is the phase of the steps and `swing` how much the limbs move. The body
/// takes the colour of the part.
pub fn character(p: &Part3, look: &Look, walk: f32, swing: f32) -> Vec<Draw> {
    let mut r = Rig { p, q: p.quat(), s: Vec3::from(p.size), out: vec![] };
    let (white, dark, metal, glow, orange, gold) = ([232, 236, 242], [25, 32, 48], [140, 148, 165], [90, 240, 255], [255, 140, 40], [240, 190, 60]);
    let (body, accent, skin) = (p.color, look.accent, look.skin);
    let a = walk.sin() * swing;
    // Accessory and back item that each style wears when none is chosen.
    let (mut hat, mut back) = (look.hat, look.back);
    match look.style {
        0 => {
            r.at(TUBE, [0.0, -0.02, 0.0], [0.58, 0.2, 0.48], body, 0); r.at(BALL, [0.0, 0.08, 0.0], [0.58, 0.11, 0.48], body, 0); r.at(BALL, [0.0, -0.12, 0.0], [0.58, 0.11, 0.48], body, 0);
            r.at(BALL, [0.0, 0.01, -0.22], [0.2, 0.08, 0.1], white, 0); r.at(BALL, [0.0, 0.29, 0.0], [0.76, 0.31, 0.68], white, 0); r.at(BALL, [0.0, 0.295, -0.2], [0.58, 0.17, 0.34], dark, 0);
            r.eyes(0.3, -0.37, 0.12, 0.11, glow, 5);
            r.limbs(a, metal, white, metal, accent, 0.9);
            if hat == 0 { r.at(TUBE, [0.0, 0.455, 0.0], [0.05, 0.06, 0.05], metal, 0); r.at(BALL, [0.0, 0.5, 0.0], [0.14, 0.07, 0.14], orange, 5); }
            if back == 0 { back = 2; }
        }
        1 => {
            r.at(BOX, [0.0, -0.01, 0.0], [0.56, 0.26, 0.34], body, 15); r.at(BOX, [0.0, -0.16, 0.0], [0.54, 0.06, 0.33], dark, 0);
            r.at(TUBE, [0.0, 0.14, 0.0], [0.18, 0.06, 0.18], skin, 0); r.at(BALL, [0.0, 0.3, 0.0], [0.56, 0.27, 0.54], skin, 0);
            r.at(BALL, [0.0, 0.37, 0.05], [0.62, 0.17, 0.56], [90, 55, 35], 0); r.at(BALL, [0.0, 0.3, 0.17], [0.55, 0.22, 0.3], [90, 55, 35], 0);
            r.eyes(0.3, -0.27, 0.11, 0.09, dark, 0); r.at(BOX, [0.0, 0.225, -0.255], [0.14, 0.012, 0.03], [150, 70, 70], 0);
            r.limbs(a, body, skin, accent, dark, 1.0);
        }
        2 => {
            r.at(BALL, [0.0, -0.06, 0.0], [0.56, 0.34, 0.48], body, 15); r.at(BALL, [0.0, -0.07, -0.16], [0.34, 0.24, 0.24], white, 0);
            r.at(BALL, [0.0, 0.25, 0.0], [0.74, 0.3, 0.6], body, 15); r.at(BALL, [0.0, 0.2, -0.27], [0.34, 0.11, 0.18], white, 0); r.at(BALL, [0.0, 0.22, -0.37], [0.08, 0.035, 0.05], [220, 110, 120], 0);
            r.eyes(0.29, -0.26, 0.15, 0.13, [140, 230, 90], 5); r.eyes(0.29, -0.3, 0.15, 0.05, dark, 0);
            for (k, y) in [(0.0, -0.14), (1.0, -0.06), (2.0, 0.03), (3.0, 0.11)] { r.at(BALL, [(walk * 0.6).sin() * 0.03 * k, y, 0.3 + k * 0.06], [0.16, 0.08, 0.16], if k == 3.0 { white } else { body }, 15); }
            r.limbs(a, body, white, body, white, 1.1);
            if hat == 0 { hat = 6; }
        }
        3 => {
            let squash = (walk * 2.0).sin() * swing * 0.06;
            r.at(BALL, [0.0, -0.17 + squash / 2.0, 0.0], [1.0 - squash, 0.66 + squash, 1.0 - squash], body, 9); r.at(BALL, [0.0, -0.22, 0.0], [0.5, 0.28, 0.5], accent, 5);
            r.eyes(-0.04 + squash, -0.45, 0.17, 0.15, white, 0); r.eyes(-0.04 + squash, -0.5, 0.17, 0.07, dark, 0);
        }
        4 => {
            r.at(BOX, [0.0, -0.01, 0.0], [0.62, 0.27, 0.42], metal, 4); r.at(BOX, [0.0, -0.03, -0.215], [0.2, 0.26, 0.02], body, 15); r.at(BOX, [0.0, -0.16, 0.0], [0.6, 0.06, 0.4], gold, 10);
            r.at(TUBE, [0.0, 0.29, 0.0], [0.6, 0.25, 0.58], metal, 4); r.at(BALL, [0.0, 0.4, 0.0], [0.6, 0.12, 0.58], metal, 4); r.at(BOX, [0.0, 0.31, -0.285], [0.42, 0.035, 0.03], dark, 0); r.at(BOX, [0.0, 0.26, -0.29], [0.06, 0.13, 0.03], dark, 0);
            r.at(BALL, [0.0, 0.5, 0.05], [0.14, 0.14, 0.42], body, 15);
            r.limbs(a, metal, metal, metal, [90, 96, 110], 1.25);
            r.at(TUBE, [-0.56, -0.07 - a * 0.03, -0.1], [0.12, 0.34, 0.34], body, 4); r.at(BOX, [0.54, 0.05, -0.3 + a * 0.1], [0.07, 0.42, 0.05], white, 4); r.at(BOX, [0.54, -0.16, -0.3 + a * 0.1], [0.24, 0.025, 0.07], gold, 10);
            if back == 0 { back = 4; }
        }
        5 => {
            r.at(CONE, [0.0, -0.05, 0.0], [0.5, 0.34, 0.4], accent, 0); r.at(BALL, [0.0, 0.07, 0.0], [0.36, 0.14, 0.3], body, 0);
            r.at(BALL, [0.0, 0.29, 0.0], [0.86, 0.36, 0.68], skin, 0); r.tilted(BALL, [-0.16, 0.28, -0.31], [0.24, 0.16, 0.08], 0.0, 0.5, dark); r.tilted(BALL, [0.16, 0.28, -0.31], [0.24, 0.16, 0.08], 0.0, -0.5, dark);
            r.limbs(a, skin, skin, body, accent, 0.7);
            if hat == 0 { r.tilted(TUBE, [-0.16, 0.5, 0.0], [0.03, 0.12, 0.03], 0.0, 0.35, skin); r.tilted(TUBE, [0.16, 0.5, 0.0], [0.03, 0.12, 0.03], 0.0, -0.35, skin); r.at(BALL, [-0.19, 0.57, 0.0], [0.1, 0.05, 0.1], glow, 5); r.at(BALL, [0.19, 0.57, 0.0], [0.1, 0.05, 0.1], glow, 5); }
        }
        _ => {}
    }
    match hat {
        2 => { r.at(BALL, [0.0, 0.43, 0.0], [0.66, 0.14, 0.64], accent, 15); r.at(BOX, [0.0, 0.42, -0.38], [0.44, 0.02, 0.26], accent, 15); }
        3 => { r.at(TUBE, [0.0, 0.44, 0.0], [0.8, 0.025, 0.8], dark, 0); r.at(TUBE, [0.0, 0.53, 0.0], [0.5, 0.18, 0.5], dark, 0); r.at(TUBE, [0.0, 0.47, 0.0], [0.52, 0.04, 0.52], accent, 0); }
        4 => { r.at(TUBE, [0.0, 0.45, 0.0], [0.5, 0.06, 0.5], gold, 10); for i in 0..6 { let t = i as f32 * std::f32::consts::TAU / 6.0; r.at(CONE, [t.cos() * 0.2, 0.52, t.sin() * 0.2], [0.13, 0.09, 0.13], gold, 10); } }
        5 => for x in [-1.0f32, 1.0] { r.tilted(CONE, [x * 0.24, 0.46, 0.0], [0.16, 0.16, 0.16], 0.0, -x * 0.5, white) },
        6 => for x in [-1.0f32, 1.0] { r.tilted(CONE, [x * 0.22, 0.43, 0.0], [0.28, 0.15, 0.14], 0.0, -x * 0.35, body) },
        7 => r.at(RING, [0.0, 0.54, 0.0], [0.66, 0.05, 0.66], [255, 230, 120], 5),
        _ => {}
    }
    match back {
        2 => for x in [-0.14, 0.14] { r.at(TUBE, [x, -0.01, 0.31], [0.2, 0.2, 0.2], metal, 4); r.at(BALL, [x, 0.09, 0.31], [0.2, 0.08, 0.2], orange, 0); r.at(CONE, [x, -0.14, 0.31], [0.17, 0.07, 0.17], dark, 0); if swing > 0.4 { r.at(BALL, [x, -0.2, 0.31], [0.1, 0.08 + (walk * 3.0).sin().abs() * 0.04, 0.1], orange, 5); } },
        3 => { r.at(BOX, [0.0, 0.0, 0.3], [0.46, 0.22, 0.24], accent, 15); r.at(BOX, [0.0, -0.05, 0.43], [0.3, 0.08, 0.06], body, 15); }
        4 => r.tilted(BOX, [0.0, -0.08, 0.3 + swing * 0.12], [0.6, 0.42, 0.03], -0.15 - swing * 0.6, 0.0, accent),
        5 => for x in [-1.0f32, 1.0] { let flap = (walk * 1.5).sin() * swing * 0.3; r.tilted(BALL, [x * 0.5, 0.08 + flap * 0.05, 0.28], [0.62, 0.14, 0.05], 0.0, x * (0.45 + flap), white); r.tilted(BALL, [x * 0.44, -0.03 + flap * 0.04, 0.29], [0.46, 0.1, 0.04], 0.0, x * (0.1 + flap), white); },
        _ => {}
    }
    r.out
}

/// What changes from one moment to the next in the drawing of an object.
#[derive(Clone, Copy, Default)] pub struct Pose3 { pub walk: f32, pub swing: f32, pub time: f32 }

/// Adds what an object shows to the scene. `editing` also shows what is invisible when the game runs.
pub fn add(scene: &mut Scene, app: &App, p: &Part3, d: &ObjectDef, pose: Pose3, editing: bool) {
    let rgb = |c: [u8; 3]| Vec3::from(c.map(|c| c as f32 / 255.0));
    let texture = (p.texture != 0).then(|| app.images.get(&p.texture).cloned()).flatten();
    let model = || (p.model as usize).checked_sub(1).and_then(|k| app.models.get(k)).and_then(|m| crate::model3d::asset(&m.data));
    match d.kind.as_str() {
        "light3" => { scene.lights.push(Light { pos: p.pos.into(), color: rgb(p.color), range: d.num("range") as f32 }); scene.draws.push(p.draw()); }
        "sky3" => { scene.env = Env { clouds: d.num("clouds") as f32, ambient: d.num("ambient") as f32, shadows: d.flag("shadows"), time: scene.env.time, ..Env::at_hour(d.num("hour") as f32, p.color) }; if editing { scene.draws.push(p.draw()); } }
        "camera3" => if editing { scene.draws.push(Draw { shape: 0, material: 0, color: [50, 52, 60], ..p.draw() }); let q = p.quat(); scene.draws.push(Draw { shape: CONE, pos: Vec3::from(p.pos) + q * Vec3::new(0.0, 0.0, -p.size[2] * 0.75), rot: q * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), color: [90, 190, 255], ..p.draw() }); },
        "label3" if !editing => {}
        "zone3" => if editing || d.flag("show") { scene.draws.push(p.draw()); },
        "player3" | "npc3" => {
            let look = Look::of(d);
            // The first person camera does not see its own body.
            if look.style == 6 && !editing { return; }
            if !editing && d.kind == "player3" && d.flag("first") { return; }
            if look.style == 7 { if let Some(a) = model() { let mut x = p.draw(); x.shape = MODEL; let clip = if pose.swing > 0.2 { p.clip.max(1) } else { p.clip }; x.mesh = Some(a.mesh(clip, pose.time * p.speed)); x.texture = texture.or_else(|| a.texture.clone()); scene.draws.push(x); return; } }
            if look.style == 6 { scene.draws.push(Draw { alpha: 0.25, shape: 9, ..p.draw() }); return; }
            scene.draws.extend(character(p, &look, pose.walk, pose.swing));
        }
        kind => {
            let mut x = Draw { texture, ..p.draw() };
            if p.shape == MODEL { match model() { Some(a) => { x.mesh = Some(a.mesh(p.clip, pose.time * p.speed)); if x.texture.is_none() { x.texture = a.texture.clone(); } } None => x.shape = 0 } }
            // Collectibles turn and float on their own.
            if kind == "pickup3" && !editing && d.flag("spin") { x.rot = Quat::from_rotation_y(pose.time * 2.5) * x.rot; x.pos.y += (pose.time * 3.0).sin() * 0.15; }
            let base = (x.pos, x.color);
            scene.draws.push(x);
            if kind == "checkpoint3" { scene.draws.push(Draw { shape: BOX, pos: base.0 + p.quat() * Vec3::new(0.55, p.size[1] * 0.35, 0.0), rot: p.quat(), size: Vec3::new(0.9, 0.55, 0.06), color: if pose.swing > 0.5 { [80, 220, 100] } else { [230, 70, 60] }, alpha: 1.0, material: 15, mesh: None, texture: None, tile: 1.0 }); }
        }
    }
}
