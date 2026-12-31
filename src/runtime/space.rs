//! Physics, character, camera and events of 3D frames.
use super::{events::CItem, *};
use crate::three::*;
use rapier3d::{control::{CharacterAutostep, CharacterLength, KinematicCharacterController}, prelude::{ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, RigidBodyBuilder, RigidBodyHandle}, math::Pose};
pub struct Body { rb: RigidBodyHandle, co: ColliderHandle, start: Part3, vy: f32, ground: bool, walk: f32, swing: f32, t: f32 }
pub struct Space { world: PhysicsWorld, map: HashMap<i32, Body>, touch: HashSet<(i32, i32)>, yaw: f32, pitch: f32, dist: f32, mouse: (f64, f64), pub cam: Cam }
impl Space { pub(crate) fn forget(&mut self, id: i32) { if let Some(b) = self.map.remove(&id) { self.world.remove_body(b.rb); } } }
impl Rt {
    fn space(&mut self) -> &mut Space { let g = self.frame().gravity as f32; self.space.get_or_insert_with(|| { let mut world = PhysicsWorld::new(); world.gravity = Vec3::new(0.0, -g, 0.0); Box::new(Space { world, map: HashMap::new(), touch: HashSet::new(), yaw: 0.0, pitch: 0.35, dist: 9.0, mouse: (0.0, 0.0), cam: Cam { eye: Vec3::new(12.0, 10.0, 18.0), at: Vec3::ZERO } }) }) }
    /// Gives an instance its part and its physics body, replacing the previous one.
    pub(crate) fn set_part(&mut self, i: usize, p: Part3) {
        let d = self.def(i); let id = self.insts[i].fixed; let kind = self.insts[i].kind.id; let moving = d.num("motion") != 0.0; let s = self.space(); let old = s.map.remove(&id); if let Some(b) = &old { s.world.remove_body(b.rb); }
        let h = (Vec3::from(p.size) / 2.0).max(Vec3::splat(0.01)); let pose = Pose::from_parts(p.pos.into(), p.quat()); let user = kind == "player3";
        let hull = |k: usize| { let v: Vec<Vec3> = mesh(k).chunks(6).map(|v| Vec3::new(v[0], v[1], v[2]) * h * 2.0).collect(); ColliderBuilder::convex_hull(&v).unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z)) };
        let c = if user { let r = h.x.min(h.z).min(h.y * 0.9); ColliderBuilder::capsule_y(h.y - r, r) } else { match p.shape { 1 if h.x == h.y && h.y == h.z => ColliderBuilder::ball(h.x), 2 if h.x == h.z => ColliderBuilder::cylinder(h.y, h.x), k @ 1..=4 => hull(k), _ => ColliderBuilder::cuboid(h.x, h.y, h.z) } };
        let b = if user || (p.anchored && moving) { RigidBodyBuilder::kinematic_position_based() } else if p.anchored || kind == "light3" { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic().ccd_enabled(true) };
        let (rb, co) = s.world.insert(b.pose(pose), c.restitution(p.bounce).friction(0.7).sensor(!p.solid || kind == "light3"));
        let keep = old.map(|b| (b.start, b.vy)); let (start, vy) = keep.unwrap_or((p.clone(), 0.0)); s.map.insert(id, Body { rb, co, start, vy, ground: false, walk: 0.0, swing: 0.0, t: 0.0 }); self.insts[i].part = Some(p);
    }
    pub(crate) fn new_part(&self, o: ObjId) -> Part3 { let mut l = self.app.frames.iter().flat_map(|f| &f.parts); l.find(|p| p.obj == o).cloned().unwrap_or(Part3 { obj: o, ..Default::default() }) }
    fn parts(&self) -> Vec<usize> { self.everything().into_iter().filter(|i| self.insts[*i].part.is_some()).collect() }
    pub(crate) fn step3(&mut self) {
        if self.space.is_none() { return; } let dt = (self.dt / 1000.0) as f32; let list = self.parts(); let alive: HashSet<i32> = list.iter().map(|i| self.insts[*i].fixed).collect();
        { let s = self.space.as_mut().unwrap(); let gone: Vec<i32> = s.map.keys().filter(|k| !alive.contains(k)).copied().collect(); for k in gone { let b = s.map.remove(&k).unwrap(); s.world.remove_body(b.rb); } }
        let hero = list.iter().copied().find(|i| self.insts[*i].kind.id == "player3"); let (m, joy) = ((self.input.mx, self.input.my), self.joy(0)); let ignore = self.ignore[0]; let held = |s: &Self, k: &str| !ignore && s.input.down.contains(k);
        let axis = |a: bool, b: bool| a as i32 as f32 - b as i32 as f32; let mut ix = axis(held(self, "D") || joy & 8 != 0, held(self, "A") || joy & 4 != 0); let mut iz = axis(held(self, "S") || joy & 2 != 0, held(self, "W") || joy & 1 != 0); let mut jump = held(self, "Space") || joy & 16 != 0;
        if ignore { (ix, iz, jump) = (0.0, 0.0, false); }
        { let (drag, wheel) = (self.input.buttons[2], self.input.wheel as f32); let s = self.space.as_mut().unwrap(); if drag { s.yaw -= (m.0 - s.mouse.0) as f32 * 0.008; s.pitch = (s.pitch + (m.1 - s.mouse.1) as f32 * 0.008).clamp(-0.5, 1.5); } s.mouse = m; s.dist = (s.dist * (1.0 - wheel.clamp(-3.0, 3.0) * 0.1)).clamp(2.0, 60.0); }
        for &i in &list {
            let d = self.def(i); let id = self.insts[i].fixed; let user = self.insts[i].kind.id == "player3"; let target = hero.and_then(|h| self.insts[h].part.as_ref()).map(|p| Vec3::from(p.pos)); let p = self.insts[i].part.as_mut().unwrap(); let s = self.space.as_mut().unwrap(); let g = s.world.gravity.y; let Some(b) = s.map.get_mut(&id) else { continue }; b.t += dt; let mut q = p.quat(); let pos = Vec3::from(p.pos);
            if user && Some(i) == hero {
                let go = Quat::from_rotation_y(s.yaw) * Vec3::new(ix, 0.0, iz).normalize_or_zero(); let sp = d.num("speed") as f32; if go != Vec3::ZERO { q = q.slerp(Quat::from_rotation_y((-go.x).atan2(-go.z)), (dt * 12.0).min(1.0)); b.walk += dt * sp * 1.4; }
                b.swing += (if go == Vec3::ZERO { 0.0 } else { 0.8 } - b.swing) * (dt * 10.0).min(1.0); if b.ground && jump { b.vy = d.num("jump") as f32; b.ground = false; } b.vy += g * dt;
                let ctl = KinematicCharacterController { autostep: Some(CharacterAutostep { max_height: CharacterLength::Absolute(0.5), min_width: CharacterLength::Absolute(0.2), include_dynamic_bodies: false }), snap_to_ground: (b.vy <= 0.0).then_some(CharacterLength::Absolute(0.3)), max_slope_climb_angle: 0.9, ..Default::default() };
                let w = &s.world; let shape = w.colliders[b.co].shape(); let f = QueryFilter::default().exclude_rigid_body(b.rb).exclude_sensors(); let qp = w.broad_phase.as_query_pipeline(w.narrow_phase.query_dispatcher(), &w.bodies, &w.colliders, f);
                let mut hits = vec![]; let r = ctl.move_shape(dt, &qp, shape, &Pose::from_parts(pos, Quat::IDENTITY), (go * sp + Vec3::Y * b.vy) * dt, |c| hits.push(c.handle)); let push: Vec<_> = hits.iter().filter_map(|h| w.colliders[*h].parent()).collect();
                if b.vy > 0.0 && r.translation.y < b.vy * dt * 0.5 { b.vy = 0.0; } b.ground = r.grounded && b.vy <= 0.0; if b.ground { b.vy = 0.0; } p.pos = (pos + r.translation).to_array(); p.set_quat(q);
                for h in push { let rb = &mut s.world.bodies[h]; if rb.is_dynamic() && go != Vec3::ZERO { let k = rb.mass().min(20.0) * 0.4; rb.apply_impulse(go * k, true); } }
            } else {
                let (sp, dist) = (d.num("mspeed") as f32, d.num("mdist") as f32);
                match d.num("motion") as i32 { 1 => p.set_quat(Quat::from_rotation_y((sp * dt * 60.0).to_radians()) * q), 2 => { let a = Vec3::from(b.start.pos); let axis = b.start.quat() * Vec3::X; p.pos = (a + axis * dist * (b.t * sp / dist.max(0.1)).sin()).to_array(); } 3 => if let Some(t) = target { let v = t - pos; let v = Vec3::new(v.x, 0.0, v.z); let l = v.length(); if l < dist && l > 0.1 { let f = v / l; p.set_quat(Quat::from_rotation_y((-f.x).atan2(-f.z))); if p.anchored { p.pos = (pos + f * (sp * dt).min(l)).to_array(); } else { let rb = &mut s.world.bodies[b.rb]; let y = rb.linvel().y; rb.set_linvel(Vec3::new(f.x * sp, y, f.z * sp), true); } } }, _ => continue }
            }
            let rb = &mut s.world.bodies[b.rb]; if rb.is_kinematic() { rb.set_next_kinematic_position(Pose::from_parts(p.pos.into(), p.quat())); }
        }
        { let s = self.space.as_mut().unwrap(); if dt > 0.0 { s.world.integration_parameters.dt = dt; s.world.step(); } for &i in &list { let t = &mut self.insts[i]; if let Some(b) = s.map.get(&t.fixed) { let rb = &s.world.bodies[b.rb]; if rb.is_dynamic() { let q = rb.position(); let p = t.part.as_mut().unwrap(); p.pos = q.translation.to_array(); p.set_quat(q.rotation); } } } }
        if let Some(h) = hero { let d = self.def(h); let at = Vec3::from(self.insts[h].part.as_ref().unwrap().pos) + Vec3::Y * 0.6; let first = d.flag("first"); let s = self.space.as_mut().unwrap(); let back = Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(-s.pitch) * Vec3::Z; s.cam = if first { Cam { eye: at, at: at - back } } else { Cam { eye: at + back * s.dist, at } }; if !first && s.cam.eye.y < 0.3 && at.y > 0.3 { s.cam.eye.y = 0.3; } }
        for &i in &list { if self.insts[i].part.as_ref().unwrap().pos[1] < -60.0 { if self.insts[i].kind.id == "player3" { self.respawn(i); } self.fire_inst(i, "fell3", Val::I(0)); } }
        let pairs = self.prog.pairs3.clone(); for (a, b) in pairs.iter() { for i in self.all_of(*a) { for o in self.all_of(*b) { if i == o { continue; } let (x, y) = (self.insts[i].fixed, self.insts[o].fixed); let key = (x.min(y), x.max(y)); let near = self.near3(i, o); let s = self.space.as_mut().unwrap(); if !near { s.touch.remove(&key); } else if s.touch.insert(key) { self.fire(Trig { obj: self.insts[i].obj, id: "touch3", inst: Some(i), other: Some(o), ..Trig::default() }); if self.insts[i].dying { break; } } } } }
    }
    fn near3(&self, i: usize, o: usize) -> bool { let Some(s) = &self.space else { return false }; let (Some(a), Some(b)) = (s.map.get(&self.insts[i].fixed), s.map.get(&self.insts[o].fixed)) else { return false }; if self.insts[i].dying || self.insts[o].dying { return false; } let (a, b) = (&s.world.colliders[a.co], &s.world.colliders[b.co]); rapier3d::parry::query::distance(a.position(), a.shape(), b.position(), b.shape()).is_ok_and(|d| d.distance < 0.06) }
    fn respawn(&mut self, i: usize) { let id = self.insts[i].fixed; if let Some(b) = self.space().map.get_mut(&id) { b.vy = 0.0; let p = b.start.clone(); self.set_part(i, p); } }
    /// Instance under a point of the window.
    pub(crate) fn hit3(&self, i: usize, x: f64, y: f64) -> bool { let Some(s) = &self.space else { return false }; let (w, h) = (self.canvas.w as f32, self.canvas.h as f32); let (o, d) = s.cam.ray(x as f32 / w, y as f32 / h, w / h); let hero = self.insts[i].kind.id == "player3"; self.parts().into_iter().filter(|k| self.insts[*k].visible && (hero || self.insts[*k].kind.id != "player3")).filter_map(|k| Some((k, self.insts[k].part.as_ref()?.ray(o, d)?))).min_by(|a, b| a.1.total_cmp(&b.1)).is_some_and(|k| k.0 == i) }
    pub fn scene3(&self) -> Option<Scene> {
        let f = self.frame(); if !f.three { return None; } let cam = self.space.as_ref().map_or(Cam { eye: Vec3::new(12.0, 10.0, 18.0), at: Vec3::ZERO }, |s| s.cam); let mut s = Scene { cam, sky: self.back, fog: f.fog as f32, draws: vec![], lights: vec![] };
        for i in self.parts() { let t = &self.insts[i]; if !t.visible { continue; } let p = t.part.as_ref().unwrap(); match t.kind.id { "light3" => s.lights.push(Light { pos: p.pos.into(), color: Vec3::from(p.color.map(|c| c as f32 / 255.0)), range: self.def(i).num("range") as f32 }), "player3" => if !self.def(i).flag("first") { let b = self.space.as_ref().and_then(|s| s.map.get(&t.fixed)); s.draws.extend(person(p, b.map_or(0.0, |b| b.walk), b.map_or(0.0, |b| b.swing))) }, _ => s.draws.push(p.draw()) } } Some(s)
    }
    pub(crate) fn act3(&mut self, i: usize, a: &CItem) -> bool {
        let Some(mut p) = self.insts[i].part.clone() else { return false }; let c = &a.p; let v = |s: &mut Self| Vec3::new(s.num(c, 0) as f32, s.num(c, 1) as f32, s.num(c, 2) as f32); let id = self.insts[i].fixed;
        match a.id.as_str() {
            "setpos3" => p.pos = v(self).to_array(), "move3" => p.pos = (Vec3::from(p.pos) + v(self)).to_array(), "setrot3" => p.rot = v(self).to_array(), "setsize3" => p.size = v(self).max(Vec3::splat(0.05)).to_array(),
            "setcolor3" | "setalpha3" | "setmat3" => { match a.id.as_str() { "setcolor3" => p.color = rgb(self.int(c, 0)), "setalpha3" => p.alpha = 1.0 - (self.num(c, 0) as f32 / 100.0).clamp(0.0, 1.0), _ => p.material = self.int(c, 0) as usize } self.insts[i].part = Some(p); return true; }
            "anchor3" => p.anchored = true, "unanchor3" => p.anchored = false, "solid3" => p.solid = true, "ghost3" => p.solid = false, "respawn3" => { self.respawn(i); return true; }
            "setvel3" | "impulse3" => { let f = v(self); let hero = self.insts[i].kind.id == "player3"; let set = a.id == "setvel3"; let s = self.space(); if let Some(b) = s.map.get_mut(&id) { if hero { b.vy = if set { f.y } else { b.vy + f.y }; b.ground = false; } else { let rb = &mut s.world.bodies[b.rb]; if set { rb.set_linvel(f, true); } else { let m = rb.mass(); rb.apply_impulse(f * m, true); } } } return true; }
            "look3" => { let o = Self::objp(c, 0); let Some(t) = self.selected(o).first().and_then(|k| self.insts[*k].part.as_ref()).map(|q| Vec3::from(q.pos) - Vec3::from(p.pos)) else { return true }; p.set_quat(Quat::from_rotation_y((-t.x).atan2(-t.z))); } _ => return false,
        }
        self.set_part(i, p); true
    }
    pub(crate) fn test3(&mut self, i: usize, c: &CItem) -> Option<bool> { let p = self.insts[i].part.clone()?; let id = self.insts[i].fixed; Some(match c.id.as_str() { "x3" => self.cmp(&c.p, 0, &Val::F(p.pos[0] as f64)), "y3" => self.cmp(&c.p, 0, &Val::F(p.pos[1] as f64)), "z3" => self.cmp(&c.p, 0, &Val::F(p.pos[2] as f64)), "ground3" => self.space().map.get(&id).is_some_and(|b| b.ground), "istouch3" => { let o = Self::objp(&c.p, 0); self.all_of(o).into_iter().any(|k| k != i && self.near3(i, k)) } "near3" => { let d = self.num(&c.p, 0) as f32; let o = Self::objp(&c.p, 1); self.all_of(o).into_iter().any(|k| k != i && self.insts[k].part.as_ref().is_some_and(|q| Vec3::from(q.pos).distance(p.pos.into()) < d)) } _ => return None }) }
    pub(crate) fn expr3(&self, i: usize, n: &str) -> Option<Val> { let p = self.insts[i].part.as_ref()?; Some(Val::F(match n { "X3" => p.pos[0], "Y3" => p.pos[1], "Z3" => p.pos[2], "RotX3" => p.rot[0], "RotY3" => p.rot[1], "RotZ3" => p.rot[2], "Speed3" => { let s = self.space.as_ref()?; s.world.bodies[s.map.get(&self.insts[i].fixed)?.rb].linvel().length() } _ => return None } as f64)) }
}
