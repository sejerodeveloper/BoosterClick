//! Physics, character, camera and events of 3D frames.
use super::{events::CItem, *};
use crate::three::*;
use rapier3d::{control::{CharacterAutostep, CharacterLength, KinematicCharacterController}, prelude::{ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, RigidBodyBuilder, RigidBodyHandle}, math::Pose, dynamics::{GenericJoint, ImpulseJointHandle}, prelude::{FixedJointBuilder, RevoluteJointBuilder, RopeJointBuilder, SpringJointBuilder}};
struct Link { a: i32, b: i32, data: GenericJoint, made: Option<ImpulseJointHandle>, line: bool }
struct Bit { pos: Vec3, vel: Vec3, life: f32 }
pub struct Body { rb: RigidBodyHandle, co: ColliderHandle, start: Part3, vy: f32, ground: bool, walk: f32, swing: f32, t: f32 }
pub struct Space { links: Vec<Link>, bits: HashMap<i32, (Vec<Bit>, f32)>, world: PhysicsWorld, map: HashMap<i32, Body>, touch: HashSet<(i32, i32)>, yaw: f32, pitch: f32, dist: f32, mouse: (f64, f64), pub cam: Cam }
impl Space { pub(crate) fn forget(&mut self, id: i32) { if let Some(b) = self.map.remove(&id) { self.world.remove_body(b.rb); } } }
impl Rt {
    fn space(&mut self) -> &mut Space { let g = self.frame().gravity as f32; self.space.get_or_insert_with(|| { let mut world = PhysicsWorld::new(); world.gravity = Vec3::new(0.0, -g, 0.0); Box::new(Space { links: vec![], bits: HashMap::new(), world, map: HashMap::new(), touch: HashSet::new(), yaw: 0.0, pitch: 0.35, dist: 9.0, mouse: (0.0, 0.0), cam: Cam { eye: Vec3::new(12.0, 10.0, 18.0), at: Vec3::ZERO } }) }) }
    /// Gives an instance its part and its physics body, replacing the previous one.
    pub(crate) fn set_part(&mut self, i: usize, p: Part3) {
        let d = self.def(i); let id = self.insts[i].fixed; let kind = self.insts[i].kind.id; let moving = d.num("motion") != 0.0; let s = self.space(); let old = s.map.remove(&id); if let Some(b) = &old { s.world.remove_body(b.rb); }
        let h = (Vec3::from(p.size) / 2.0).max(Vec3::splat(0.01)); let pose = Pose::from_parts(p.pos.into(), p.quat()); let user = kind == "player3";
        let hull = |k: usize| { let v: Vec<Vec3> = mesh(k).chunks(6).map(|v| Vec3::new(v[0], v[1], v[2]) * h * 2.0).collect(); ColliderBuilder::convex_hull(&v).unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z)) };
        let still = kind == "light3" || kind == "particles3"; let solid_mesh = match p.shape { TERRAIN if !still && !user => Some(terrain(p.seed, p.hills)), MODEL if !still && !user && p.anchored && !moving => self.model3(&p).map(|a| a.mesh(0, 0.0)), _ => None }; let s = self.space(); let c = if let Some(m) = solid_mesh { let v: Vec<Vec3> = m.chunks(8).map(|v| Vec3::new(v[0], v[1], v[2]) * h * 2.0).collect(); let t: Vec<[u32; 3]> = (0..v.len() as u32 / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(); ColliderBuilder::trimesh(v, t).unwrap_or_else(|_| ColliderBuilder::cuboid(h.x, h.y, h.z)) } else if user { let r = h.x.min(h.z).min(h.y * 0.9); ColliderBuilder::capsule_y(h.y - r, r) } else { match p.shape { 1 if h.x == h.y && h.y == h.z => ColliderBuilder::ball(h.x), 2 if h.x == h.z => ColliderBuilder::cylinder(h.y, h.x), k @ 1..=4 => hull(k), _ => ColliderBuilder::cuboid(h.x, h.y, h.z) } };
        let p_anchored = p.anchored || p.shape == TERRAIN; let b = if user || (p_anchored && moving) { RigidBodyBuilder::kinematic_position_based() } else if p_anchored || still { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic().ccd_enabled(true) };
        let (rb, co) = s.world.insert(b.pose(pose), c.restitution(p.bounce).friction(0.7).sensor(!p.solid || still));
        let keep = old.map(|b| (b.start, b.vy)); let (start, vy) = keep.unwrap_or((p.clone(), 0.0)); s.map.insert(id, Body { rb, co, start, vy, ground: false, walk: 0.0, swing: 0.0, t: 0.0 }); self.insts[i].part = Some(p);
    }
    fn model3(&self, p: &Part3) -> Option<std::sync::Arc<crate::model3d::Asset>> { crate::model3d::asset(&self.app.models.get((p.model as usize).checked_sub(1)?)?.data) }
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
        for &i in &list { if self.insts[i].kind.id == "particles3" { self.emit3(i, dt); } }
        { let s = self.space.as_mut().unwrap(); s.bits.retain(|k, _| alive.contains(k)); s.links.retain(|l| alive.contains(&l.a) && alive.contains(&l.b));
          // Replacing a body drops its joints, so they are made again here.
          for l in &mut s.links { if l.made.is_some_and(|h| s.world.impulse_joints.get(h).is_some()) { continue; } if let (Some(a), Some(b)) = (s.map.get(&l.a), s.map.get(&l.b)) { l.made = Some(s.world.insert_impulse_joint(a.rb, b.rb, l.data)); } } }
        { let s = self.space.as_mut().unwrap(); if dt > 0.0 { s.world.integration_parameters.dt = dt; s.world.step(); } for &i in &list { let t = &mut self.insts[i]; if let Some(b) = s.map.get(&t.fixed) { let rb = &s.world.bodies[b.rb]; if rb.is_dynamic() { let q = rb.position(); let p = t.part.as_mut().unwrap(); p.pos = q.translation.to_array(); p.set_quat(q.rotation); } } } }
        if let Some(h) = hero { let d = self.def(h); let at = Vec3::from(self.insts[h].part.as_ref().unwrap().pos) + Vec3::Y * 0.6; let first = d.flag("first"); let s = self.space.as_mut().unwrap(); let back = Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(-s.pitch) * Vec3::Z; s.cam = if first { Cam { eye: at, at: at - back } } else { Cam { eye: at + back * s.dist, at } }; if !first && s.cam.eye.y < 0.3 && at.y > 0.3 { s.cam.eye.y = 0.3; } }
        for &i in &list { if self.insts[i].part.as_ref().unwrap().pos[1] < -60.0 { if self.insts[i].kind.id == "player3" { self.respawn(i); } self.fire_inst(i, "fell3", Val::I(0)); } }
        let pairs = self.prog.pairs3.clone(); for (a, b) in pairs.iter() { for i in self.all_of(*a) { for o in self.all_of(*b) { if i == o { continue; } let (x, y) = (self.insts[i].fixed, self.insts[o].fixed); let key = (x.min(y), x.max(y)); let near = self.near3(i, o); let s = self.space.as_mut().unwrap(); if !near { s.touch.remove(&key); } else if s.touch.insert(key) { self.fire(Trig { obj: self.insts[i].obj, id: "touch3", inst: Some(i), other: Some(o), ..Trig::default() }); if self.insts[i].dying { break; } } } } }
    }
    fn emit3(&mut self, i: usize, dt: f32) {
        let d = self.def(i); let id = self.insts[i].fixed; let Some(p) = self.insts[i].part.clone() else { return };
        let (rate, life, speed, spread, fall) = (d.num("rate") as f32, d.num("life") as f32 / 1000.0, d.num("speed") as f32, d.num("spread") as f32, d.num("gravity") as f32);
        let on = if self.insts[i].ext.fired { self.insts[i].ext.on } else { d.flag("on") }; let burst = std::mem::take(&mut self.insts[i].ext.sel).max(0) as usize;
        let mut acc = self.space().bits.get(&id).map_or(0.0, |b| b.1) + if on { rate * dt } else { 0.0 }; let n = (acc as usize + burst).min(500); acc = acc.fract();
        let mut new = Vec::with_capacity(n); for _ in 0..n { let mut r = || rnd(&mut self.rng) as f32 - 0.5; let side = Vec3::new(r(), r(), r()) * spread / 45.0; let off = Vec3::new(r(), r(), r()) * Vec3::from(p.size); let up = (p.quat() * Vec3::Y + side).normalize_or_zero(); new.push(Bit { pos: Vec3::from(p.pos) + off, vel: up * speed * (1.0 + r() * 0.4), life }); }
        let e = self.space().bits.entry(id).or_default(); e.1 = acc; for b in e.0.iter_mut() { b.life -= dt; b.vel.y -= fall * dt; b.pos += b.vel * dt; } e.0.retain(|b| b.life > 0.0); e.0.extend(new); let extra = e.0.len().saturating_sub(500); e.0.drain(..extra);
    }
    /// Joins the selected part with the first part of another object.
    fn link3(&mut self, i: usize, o: ObjId, kind: &str, a: f32, b: f32) {
        let Some(k) = self.selected(o).into_iter().find(|k| *k != i && self.insts[*k].part.is_some()) else { return };
        let (p, q) = (self.insts[i].part.clone().unwrap(), self.insts[k].part.clone().unwrap());
        // The other object is the fixed end and this one hangs from it.
        let (pq, pp) = (q.quat().inverse(), Vec3::from(p.pos) - Vec3::from(q.pos));
        let data: GenericJoint = match kind {
            "jrope3" => RopeJointBuilder::new(a.max(0.1)).build().into(),
            "jspring3" => SpringJointBuilder::new(a.max(0.0), b.max(0.0), b.max(0.0) * 0.1 + 0.5).build().into(),
            "jmotor3" => RevoluteJointBuilder::new(pq * Vec3::Y).local_anchor2(p.quat().inverse() * -pp).motor_velocity(a.to_radians(), 10_000.0).build().into(),
            _ => FixedJointBuilder::new().local_frame1(Pose::from_parts(pq * pp, pq * p.quat())).build().into(),
        };
        let (x, y) = (self.insts[k].fixed, self.insts[i].fixed);
        let s = self.space(); if s.links.len() < 2000 { s.links.push(Link { a: x, b: y, data, made: None, line: matches!(kind, "jrope3" | "jspring3") }); }
    }
    fn unlink3(&mut self, i: usize) { let id = self.insts[i].fixed; let s = self.space(); for l in s.links.iter().filter(|l| l.a == id || l.b == id) { if let Some(h) = l.made { s.world.impulse_joints.remove(h, true); } } s.links.retain(|l| l.a != id && l.b != id); }
    fn near3(&self, i: usize, o: usize) -> bool { let Some(s) = &self.space else { return false }; let (Some(a), Some(b)) = (s.map.get(&self.insts[i].fixed), s.map.get(&self.insts[o].fixed)) else { return false }; if self.insts[i].dying || self.insts[o].dying { return false; } let (a, b) = (&s.world.colliders[a.co], &s.world.colliders[b.co]); rapier3d::parry::query::distance(a.position(), a.shape(), b.position(), b.shape()).is_ok_and(|d| d.distance < 0.06) }
    fn respawn(&mut self, i: usize) { let id = self.insts[i].fixed; if let Some(b) = self.space().map.get_mut(&id) { b.vy = 0.0; let p = b.start.clone(); self.set_part(i, p); } }
    /// Instance under a point of the window.
    pub(crate) fn hit3(&self, i: usize, x: f64, y: f64) -> bool { let Some(s) = &self.space else { return false }; let (w, h) = (self.canvas.w as f32, self.canvas.h as f32); let (o, d) = s.cam.ray(x as f32 / w, y as f32 / h, w / h); let hero = self.insts[i].kind.id == "player3"; self.parts().into_iter().filter(|k| self.insts[*k].visible && (hero || self.insts[*k].kind.id != "player3")).filter_map(|k| Some((k, self.insts[k].part.as_ref()?.ray(o, d)?))).min_by(|a, b| a.1.total_cmp(&b.1)).is_some_and(|k| k.0 == i) }
    pub fn scene3(&self) -> Option<Scene> {
        let f = self.frame(); if !f.three { return None; } let tex = |p: &Part3| if p.texture == 0 { None } else { self.app.images.get(&p.texture).cloned() }; let cam = self.space.as_ref().map_or(Cam { eye: Vec3::new(12.0, 10.0, 18.0), at: Vec3::ZERO }, |s| s.cam); let mut s = Scene { cam, sky: self.back, fog: f.fog as f32, draws: vec![], lights: vec![] };
        for i in self.parts() { let t = &self.insts[i]; if !t.visible { continue; } let p = t.part.as_ref().unwrap(); match t.kind.id { "light3" => s.lights.push(Light { pos: p.pos.into(), color: Vec3::from(p.color.map(|c| c as f32 / 255.0)), range: self.def(i).num("range") as f32 }), "player3" => if !self.def(i).flag("first") { let b = self.space.as_ref().and_then(|s| s.map.get(&t.fixed)); s.draws.extend(person(p, b.map_or(0.0, |b| b.walk), b.map_or(0.0, |b| b.swing))) }, "particles3" => if let Some((bits, _)) = self.space.as_ref().and_then(|s| s.bits.get(&t.fixed)) { let size = self.def(i).num("psize") as f32; let base = p.draw(); s.draws.extend(bits.iter().map(|b| Draw { shape: 0, pos: b.pos, size: Vec3::splat(size), material: 5, mesh: None, ..base.clone() })) }, _ => { let mut d = Draw { texture: tex(p), ..p.draw() }; if p.shape == MODEL { if let Some(a) = self.model3(p) { let time = self.space.as_ref().and_then(|s| s.map.get(&t.fixed)).map_or(0.0, |b| b.t); d.mesh = Some(a.mesh(p.clip, time * p.speed)); if d.texture.is_none() { d.texture = a.texture.clone(); } } else { d.shape = 0; } } s.draws.push(d) } } } if let Some(sp) = &self.space { for l in sp.links.iter().filter(|l| l.line) { if let (Some(a), Some(b)) = (sp.map.get(&l.a), sp.map.get(&l.b)) { let (a, b) = (sp.world.bodies[a.rb].translation(), sp.world.bodies[b.rb].translation()); let v = b - a; if v.length() > 0.01 { s.draws.push(Draw { shape: 2, pos: a + v / 2.0, rot: Quat::from_rotation_arc(Vec3::Y, v.normalize()), size: Vec3::new(0.12, v.length(), 0.12), color: [60, 50, 40], alpha: 1.0, material: 0, mesh: None, texture: None, tile: 1.0 }); } } } } Some(s)
    }
    pub(crate) fn act3(&mut self, i: usize, a: &CItem) -> bool {
        let Some(mut p) = self.insts[i].part.clone() else { return false }; let c = &a.p; let v = |s: &mut Self| Vec3::new(s.num(c, 0) as f32, s.num(c, 1) as f32, s.num(c, 2) as f32); let id = self.insts[i].fixed;
        match a.id.as_str() {
            "setpos3" => p.pos = v(self).to_array(), "move3" => p.pos = (Vec3::from(p.pos) + v(self)).to_array(), "setrot3" => p.rot = v(self).to_array(), "setsize3" => p.size = v(self).max(Vec3::splat(0.05)).to_array(),
            "setcolor3" | "setalpha3" | "setmat3" => { match a.id.as_str() { "setcolor3" => p.color = rgb(self.int(c, 0)), "setalpha3" => p.alpha = 1.0 - (self.num(c, 0) as f32 / 100.0).clamp(0.0, 1.0), _ => p.material = self.int(c, 0) as usize } self.insts[i].part = Some(p); return true; }
            "anchor3" => p.anchored = true, "unanchor3" => p.anchored = false, "solid3" => p.solid = true, "ghost3" => p.solid = false, "respawn3" => { self.respawn(i); return true; }
            "setvel3" | "impulse3" => { let f = v(self); let hero = self.insts[i].kind.id == "player3"; let set = a.id == "setvel3"; let s = self.space(); if let Some(b) = s.map.get_mut(&id) { if hero { b.vy = if set { f.y } else { b.vy + f.y }; b.ground = false; } else { let rb = &mut s.world.bodies[b.rb]; if set { rb.set_linvel(f, true); } else { let m = rb.mass(); rb.apply_impulse(f * m, true); } } } return true; }
            "jrope3" | "jspring3" | "jmotor3" | "jweld3" => { let o = Self::objp(c, 0); let (x, y) = match a.id.as_str() { "jweld3" => (0.0, 0.0), "jspring3" => (self.num(c, 1) as f32, self.num(c, 2) as f32), _ => (self.num(c, 1) as f32, 0.0) }; let k = a.id.clone(); self.link3(i, o, &k, x, y); return true; }
            "jfree3" => { self.unlink3(i); return true; }
            "playanim3" => { let n = self.st(c, 0); let Some(a) = self.model3(&p) else { return true }; p.clip = a.clips.iter().position(|x| x.name.eq_ignore_ascii_case(&n)).map(|k| k as u32 + 1).or_else(|| n.parse().ok().filter(|k| (1..=a.clips.len() as u32).contains(k))).unwrap_or(p.clip); self.insts[i].part = Some(p); return true; }
            "stopanim3" => { p.clip = 0; self.insts[i].part = Some(p); return true; }
            "animspeed3" => { p.speed = (self.num(c, 0) as f32 / 100.0).clamp(-10.0, 10.0); self.insts[i].part = Some(p); return true; }
            "emit3" | "emitoff3" => { let e = &mut self.insts[i].ext; e.fired = true; e.on = a.id == "emit3"; return true; }
            "burst3" => { let n = self.int(c, 0).clamp(0, 500); self.insts[i].ext.sel += n; return true; }
            "settex3" => { let n = self.st(c, 0); p.texture = self.app.objects.iter().find(|o| o.name == n).and_then(|o| o.anims.first()?.dirs.values().next()?.frames.first().copied()).unwrap_or(0); self.insts[i].part = Some(p); return true; }
            "look3" => { let o = Self::objp(c, 0); let Some(t) = self.selected(o).first().and_then(|k| self.insts[*k].part.as_ref()).map(|q| Vec3::from(q.pos) - Vec3::from(p.pos)) else { return true }; p.set_quat(Quat::from_rotation_y((-t.x).atan2(-t.z))); } _ => return false,
        }
        self.set_part(i, p); true
    }
    pub(crate) fn test3(&mut self, i: usize, c: &CItem) -> Option<bool> { let p = self.insts[i].part.clone()?; let id = self.insts[i].fixed; Some(match c.id.as_str() { "x3" => self.cmp(&c.p, 0, &Val::F(p.pos[0] as f64)), "y3" => self.cmp(&c.p, 0, &Val::F(p.pos[1] as f64)), "z3" => self.cmp(&c.p, 0, &Val::F(p.pos[2] as f64)), "ground3" => self.space().map.get(&id).is_some_and(|b| b.ground), "istouch3" => { let o = Self::objp(&c.p, 0); self.all_of(o).into_iter().any(|k| k != i && self.near3(i, k)) } "near3" => { let d = self.num(&c.p, 0) as f32; let o = Self::objp(&c.p, 1); self.all_of(o).into_iter().any(|k| k != i && self.insts[k].part.as_ref().is_some_and(|q| Vec3::from(q.pos).distance(p.pos.into()) < d)) } _ => return None }) }
    pub(crate) fn expr3(&self, i: usize, n: &str) -> Option<Val> { let p = self.insts[i].part.as_ref()?; Some(Val::F(match n { "X3" => p.pos[0], "Y3" => p.pos[1], "Z3" => p.pos[2], "RotX3" => p.rot[0], "RotY3" => p.rot[1], "RotZ3" => p.rot[2], "Speed3" => { let s = self.space.as_ref()?; s.world.bodies[s.map.get(&self.insts[i].fixed)?.rb].linvel().length() } _ => return None } as f64)) }
}
