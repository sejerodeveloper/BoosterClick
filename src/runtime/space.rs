//! Physics, character, camera and events of 3D frames.
use super::{events::CItem, *};
use crate::{look, three::*};
use crate::three::Env;
use rapier3d::{control::{CharacterAutostep, CharacterLength, KinematicCharacterController}, prelude::{ColliderBuilder, ColliderHandle, PhysicsWorld, QueryFilter, RigidBodyBuilder, RigidBodyHandle}, math::Pose, dynamics::{GenericJoint, ImpulseJointHandle}, prelude::{FixedJointBuilder, RevoluteJointBuilder, RopeJointBuilder, SpringJointBuilder}};
struct Link { a: i32, b: i32, data: GenericJoint, made: Option<ImpulseJointHandle>, line: bool }
struct Bit { pos: Vec3, vel: Vec3, life: f32 }
/// `parent`: instance this one is attached to and its pose relative to it. `over`: properties changed by events.
pub struct Body { rb: RigidBodyHandle, co: ColliderHandle, start: Part3, vy: f32, ground: bool, walk: f32, swing: f32, t: f32, parent: Option<(i32, Vec3, Quat)>, over: HashMap<&'static str, f32>, jumps: i32, held: bool, timer: f32, wander: Vec3 }
pub struct Space { links: Vec<Link>, bits: HashMap<i32, (Vec<Bit>, f32)>, world: PhysicsWorld, map: HashMap<i32, Body>, touch: HashSet<(i32, i32)>, yaw: f32, pitch: f32, zoom: f32, mouse: (f64, f64), pub cam: Cam, used_cam: Option<i32>, cam_look: Option<i32>, shake: (f32, f32), time: f32, cooldown: f32, first: bool }
impl Space { pub(crate) fn forget(&mut self, id: i32) { if let Some(b) = self.map.remove(&id) { self.world.remove_body(b.rb); } } }
impl Rt {
    fn space(&mut self) -> &mut Space { let g = self.frame().gravity as f32; self.space.get_or_insert_with(|| { let mut world = PhysicsWorld::new(); world.gravity = Vec3::new(0.0, -g, 0.0); Box::new(Space { links: vec![], bits: HashMap::new(), world, map: HashMap::new(), touch: HashSet::new(), yaw: 0.0, pitch: 0.35, zoom: 1.0, mouse: (0.0, 0.0), cam: Cam::new(Vec3::new(12.0, 10.0, 18.0), Vec3::ZERO), used_cam: None, cam_look: None, shake: (0.0, 0.0), time: 0.0, cooldown: 0.0, first: false }) }) }
    /// Gives an instance its part and its physics body, replacing the previous one.
    pub(crate) fn set_part(&mut self, i: usize, p: Part3) {
        let d = self.def(i); let id = self.insts[i].fixed; let kind = self.insts[i].kind.id; let moving = d.num("motion") != 0.0; let s = self.space(); let old = s.map.remove(&id); if let Some(b) = &old { s.world.remove_body(b.rb); }
        let h = (Vec3::from(p.size) / 2.0).max(Vec3::splat(0.01)); let pose = Pose::from_parts(p.pos.into(), p.quat()); let user = kind == "player3"; let person = user || kind == "npc3";
        let verts = |k: usize| -> Vec<Vec3> { mesh(k).chunks(6).map(|v| Vec3::new(v[0], v[1], v[2]) * h * 2.0).collect() };
        let tris = |v: Vec<Vec3>| { let t: Vec<[u32; 3]> = (0..v.len() as u32 / 3).map(|k| [k * 3, k * 3 + 1, k * 3 + 2]).collect(); ColliderBuilder::trimesh(v, t).unwrap_or_else(|_| ColliderBuilder::cuboid(h.x, h.y, h.z)) };
        let still = matches!(kind, "light3" | "particles3" | "camera3" | "sky3" | "label3"); let solid_mesh = match p.shape { TERRAIN if !still && !person => Some(terrain(p.seed, p.hills)), MODEL if !still && !person && p.anchored && !moving => self.model3(&p).map(|a| a.mesh(0, 0.0)), _ => None }; let s = self.space();
        let c = if let Some(m) = solid_mesh { tris(m.chunks(8).map(|v| Vec3::new(v[0], v[1], v[2]) * h * 2.0).collect()) } else if person { let r = h.x.min(h.z).min(h.y * 0.9); ColliderBuilder::capsule_y(h.y - r, r) } else { match p.shape { 1 if h.x == h.y && h.y == h.z => ColliderBuilder::ball(h.x), 2 if h.x == h.z => ColliderBuilder::cylinder(h.y, h.x), 8 | 10 => tris(verts(p.shape)), k @ (1..=4 | 7 | 9) => ColliderBuilder::convex_hull(&verts(k)).unwrap_or_else(|| ColliderBuilder::cuboid(h.x, h.y, h.z)), _ => ColliderBuilder::cuboid(h.x, h.y, h.z) } };
        let attached = old.as_ref().is_some_and(|b| b.parent.is_some()); let moved = person || kind == "door3" || attached;
        let p_anchored = p.anchored || p.shape == TERRAIN; let b = if moved || (p_anchored && moving) { RigidBodyBuilder::kinematic_position_based() } else if p_anchored || still { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic().ccd_enabled(true) };
        let (rb, co) = s.world.insert(b.pose(pose), c.restitution(p.bounce).friction(0.7).sensor(!p.solid || still));
        let body = match old { Some(o) => Body { rb, co, ..o }, None => Body { rb, co, start: p.clone(), vy: 0.0, ground: false, walk: 0.0, swing: 0.0, t: 0.0, parent: None, over: HashMap::new(), jumps: 0, held: false, timer: 0.0, wander: Vec3::ZERO } }; s.map.insert(id, body); self.insts[i].part = Some(p);
    }
    fn model3(&self, p: &Part3) -> Option<std::sync::Arc<crate::model3d::Asset>> { crate::model3d::asset(&self.app.models.get((p.model as usize).checked_sub(1)?)?.data) }
    pub(crate) fn new_part(&self, o: ObjId) -> Part3 { let mut l = self.app.frames.iter().flat_map(|f| &f.parts); l.find(|p| p.obj == o).map(|p| Part3 { parent: 0, ..p.clone() }).unwrap_or_else(|| Part3 { obj: o, ..look::defaults(self.app.obj_kind(o)) }) }
    fn parts(&self) -> Vec<usize> { self.everything().into_iter().filter(|i| self.insts[*i].part.is_some()).collect() }
    /// A property of a 3D object, unless an event has changed it.
    fn prop3(&self, i: usize, k: &str) -> f32 { self.space.as_ref().and_then(|s| s.map.get(&self.insts[i].fixed)).and_then(|b| b.over.get(k).copied()).unwrap_or_else(|| self.def(i).num(k) as f32) }
    fn set_over(&mut self, i: usize, k: &'static str, v: f32) { let id = self.insts[i].fixed; if let Some(b) = self.space().map.get_mut(&id) { b.over.insert(k, v); } }
    fn body3(&mut self, i: usize) -> Option<&mut Body> { let id = self.insts[i].fixed; self.space.as_mut()?.map.get_mut(&id) }
    fn pos3(&self, i: usize) -> Vec3 { Vec3::from(self.insts[i].part.as_ref().map_or([0.0; 3], |p| p.pos)) }
    /// Attaches instance `child` to `parent` where both are now; a cycle is ignored.
    fn attach3(&mut self, child: usize, parent: usize) {
        let (a, b) = (self.insts[child].fixed, self.insts[parent].fixed); let Some(s) = &self.space else { return };
        let mut up = Some(b); for _ in 0..64 { let Some(k) = up else { break }; if k == a { return; } up = s.map.get(&k).and_then(|x| x.parent.map(|p| p.0)); }
        let (Some(c), Some(p)) = (self.insts[child].part.clone(), self.insts[parent].part.clone()) else { return };
        let inv = p.quat().inverse(); let rel = (b, inv * (Vec3::from(c.pos) - Vec3::from(p.pos)), inv * c.quat());
        if let Some(x) = self.body3(child) { x.parent = Some(rel); }
        // A new body that moves with its parent; pieces of a character do not get in its way.
        let mut c = c; if matches!(self.insts[parent].kind.id, "player3" | "npc3") { c.solid = false; } self.set_part(child, c);
    }
    fn detach3(&mut self, i: usize) { let had = self.body3(i).is_some_and(|b| b.parent.take().is_some()); if had { let p = self.insts[i].part.clone().unwrap(); self.set_part(i, p); } }
    /// Joins the parts that the frame declares as children.
    pub(crate) fn link_parents(&mut self) {
        let list = self.parts(); for &i in &list { let up = self.insts[i].part.as_ref().unwrap().parent; if up == 0 { continue; } if let Some(&k) = list.iter().find(|k| **k != i && self.insts[**k].part.as_ref().unwrap().uid == up) { self.attach3(i, k); } }
    }
    /// Moves every child to its place relative to its parent, parents first.
    fn follow_parents(&mut self, list: &[usize]) {
        let by_id: HashMap<i32, usize> = list.iter().map(|i| (self.insts[*i].fixed, *i)).collect();
        let Some(s) = &self.space else { return };
        let depth = |id: i32| { let (mut k, mut n) = (id, 0); while n < 64 { match s.map.get(&k).and_then(|b| b.parent) { Some(p) => { k = p.0; n += 1; } None => break } } n };
        let mut kids: Vec<(usize, i32, usize)> = list.iter().filter_map(|i| { let id = self.insts[*i].fixed; let d = depth(id); (d > 0).then_some((d, id, *i)) }).collect(); kids.sort();
        let mut orphans = vec![];
        for (_, id, i) in kids {
            let Some((up, off, rot)) = self.space.as_ref().and_then(|s| s.map.get(&id)?.parent) else { continue };
            let Some(parent) = by_id.get(&up).and_then(|k| self.insts[*k].part.clone()) else { orphans.push(i); continue };
            let (pos, q) = (Vec3::from(parent.pos) + parent.quat() * off, parent.quat() * rot);
            let p = self.insts[i].part.as_mut().unwrap(); p.pos = pos.to_array(); p.set_quat(q); let pose = Pose::from_parts(pos, q);
            let s = self.space.as_mut().unwrap(); if let Some(b) = s.map.get(&id) { let rb = &mut s.world.bodies[b.rb]; rb.set_position(pose, false); rb.set_next_kinematic_position(pose); }
        }
        // What was attached to a destroyed object goes with it.
        for i in orphans { self.destroy(i); }
    }
    /// Moves a person (the character or an NPC) for one frame.
    fn walk3(&mut self, i: usize, go: Vec3, speed: f32, jump: bool, fly: f32, turn: bool, dt: f32) {
        let pos = self.pos3(i); let (jspeed, extra, flying, swimming) = (self.prop3(i, "jump"), self.prop3(i, "jumps") as i32, self.prop3(i, "fly") != 0.0, self.swimming(pos));
        let id = self.insts[i].fixed; let p = self.insts[i].part.as_mut().unwrap(); let s = self.space.as_mut().unwrap(); let g = s.world.gravity.y; let Some(b) = s.map.get_mut(&id) else { return }; let mut q = p.quat();
        if go != Vec3::ZERO { if turn { q = q.slerp(Quat::from_rotation_y((-go.x).atan2(-go.z)), (dt * 12.0).min(1.0)); } b.walk += dt * speed * 1.4; }
        b.swing += (if go == Vec3::ZERO { 0.0 } else { 0.8 } - b.swing) * (dt * 10.0).min(1.0);
        let pressed = jump && !b.held; b.held = jump; if b.ground { b.jumps = 0; }
        if flying { b.vy = fly * speed; } else if swimming { b.vy += (if jump { 3.0 - b.vy } else { -1.5 - b.vy }) * (dt * 4.0).min(1.0); } else {
            if jump && b.ground && jspeed > 0.0 { b.vy = jspeed; b.ground = false; } else if pressed && b.jumps < extra && jspeed > 0.0 { b.vy = jspeed; b.jumps += 1; } b.vy += g * dt; }
        let ctl = KinematicCharacterController { autostep: Some(CharacterAutostep { max_height: CharacterLength::Absolute(0.5), min_width: CharacterLength::Absolute(0.2), include_dynamic_bodies: false }), snap_to_ground: (b.vy <= 0.0 && !flying).then_some(CharacterLength::Absolute(0.3)), max_slope_climb_angle: 0.9, ..Default::default() };
        let w = &s.world; let shape = w.colliders[b.co].shape(); let f = QueryFilter::default().exclude_rigid_body(b.rb).exclude_sensors(); let qp = w.broad_phase.as_query_pipeline(w.narrow_phase.query_dispatcher(), &w.bodies, &w.colliders, f);
        let mut hits = vec![]; let r = ctl.move_shape(dt, &qp, shape, &Pose::from_parts(pos, Quat::IDENTITY), (go * speed + Vec3::Y * b.vy) * dt, |c| hits.push(c.handle)); let push: Vec<_> = hits.iter().filter_map(|h| w.colliders[*h].parent()).collect();
        if b.vy > 0.0 && r.translation.y < b.vy * dt * 0.5 { b.vy = 0.0; } b.ground = r.grounded && b.vy <= 0.0; if b.ground { b.vy = 0.0; } p.pos = (pos + r.translation).to_array(); p.set_quat(q);
        for h in push { let rb = &mut s.world.bodies[h]; if rb.is_dynamic() && go != Vec3::ZERO { let k = rb.mass().min(20.0) * 0.4; rb.apply_impulse(go * k, true); } }
        let rb = &mut s.world.bodies[b.rb]; rb.set_next_kinematic_position(Pose::from_parts(p.pos.into(), p.quat()));
    }
    fn swimming(&self, at: Vec3) -> bool { self.parts().into_iter().any(|k| self.insts[k].kind.id == "water3" && self.def(k).flag("swim") && self.insts[k].part.as_ref().is_some_and(|w| { let d = w.quat().inverse() * (at - Vec3::from(w.pos)); let h = Vec3::from(w.size) / 2.0; d.x.abs() <= h.x && d.z.abs() <= h.z && d.y <= h.y + 0.4 && d.y >= -h.y })) }
    pub(crate) fn step3(&mut self) {
        if self.space.is_none() { return; } let dt = (self.dt / 1000.0) as f32; let list = self.parts(); let alive: HashSet<i32> = list.iter().map(|i| self.insts[*i].fixed).collect();
        { let s = self.space.as_mut().unwrap(); s.time += dt; s.cooldown -= dt; let gone: Vec<i32> = s.map.keys().filter(|k| !alive.contains(k)).copied().collect(); for k in gone { let b = s.map.remove(&k).unwrap(); s.world.remove_body(b.rb); } }
        let hero = list.iter().copied().find(|i| self.insts[*i].kind.id == "player3"); let (m, joy) = ((self.input.mx, self.input.my), self.joy(0)); let ignore = self.ignore[0];
        let held = |s: &Self, k: &str| !ignore && s.input.down.contains(k);
        let axis = |a: bool, b: bool| a as i32 as f32 - b as i32 as f32;
        let ix = axis(held(self, "D") || held(self, "Right") || (!ignore && joy & 8 != 0), held(self, "A") || held(self, "Left") || (!ignore && joy & 4 != 0));
        let iz = axis(held(self, "S") || held(self, "Down") || (!ignore && joy & 2 != 0), held(self, "W") || held(self, "Up") || (!ignore && joy & 1 != 0));
        let jump = held(self, "Space") || (!ignore && joy & 16 != 0); let running = held(self, "Shift"); let sink = held(self, "Ctrl") || held(self, "C");
        let cam = self.camera_part(&list);
        { let (sens, zoomable) = cam.map_or((1.0, true), |c| (self.prop3(c, "sens"), self.prop3(c, "zoom") != 0.0)); let (drag, wheel) = (self.input.buttons[2], self.input.wheel as f32); let s = self.space.as_mut().unwrap(); if drag { s.yaw -= (m.0 - s.mouse.0) as f32 * 0.008 * sens; s.pitch = (s.pitch + (m.1 - s.mouse.1) as f32 * 0.008 * sens).clamp(-1.5, 1.5); } s.mouse = m; if zoomable { s.zoom = (s.zoom * (1.0 - wheel.clamp(-3.0, 3.0) * 0.1)).clamp(0.25, 6.0); } }
        if let Some(h) = hero {
            let control = self.def(h).num("controls") as i32; let mut speed = self.prop3(h, "speed"); if running { speed *= self.prop3(h, "run").max(0.0); }
            let yaw = self.space.as_ref().unwrap().yaw; let mode = cam.map_or(0, |c| self.prop3(c, "mode") as i32);
            let yaw = match mode { 2 | 3 => 0.0, 4 => std::f32::consts::FRAC_PI_4, _ => yaw };
            let (go, jump, turn) = match control {
                1 => { let p = self.insts[h].part.as_mut().unwrap(); let q = Quat::from_rotation_y(-ix * dt * 2.8) * p.quat(); p.set_quat(q); (q * Vec3::Z * iz, jump, false) }
                2 => (Vec3::new(ix, 0.0, 0.0), jump || iz < 0.0, true),
                3 => (Vec3::ZERO, false, false),
                _ => (Quat::from_rotation_y(yaw) * Vec3::new(ix, 0.0, iz).normalize_or_zero(), jump, true),
            };
            self.walk3(h, go, speed, jump, axis(jump, sink), turn, dt);
        }
        let target = hero.map(|h| self.pos3(h));
        for &i in &list {
            let kind = self.insts[i].kind.id; let id = self.insts[i].fixed;
            if self.space.as_ref().unwrap().map.get(&id).is_none_or(|b| b.parent.is_some()) { if let Some(b) = self.body3(i) { b.t += dt; } continue; }
            if let Some(b) = self.body3(i) { b.t += dt; }
            match kind {
                "player3" => {}
                "npc3" => {
                    let (act, sp, range) = (self.prop3(i, "behaviour") as i32, self.prop3(i, "speed"), self.prop3(i, "range")); let pos = self.pos3(i);
                    let to = target.map(|t| Vec3::new(t.x - pos.x, 0.0, t.z - pos.z));
                    let go = match act {
                        1 => { let r = (rnd(&mut self.rng) as f32, rnd(&mut self.rng) as f32); let home = self.body3(i).map_or(pos, |b| Vec3::from(b.start.pos)); let Some(b) = self.body3(i) else { continue }; b.timer -= dt; if b.timer <= 0.0 { b.timer = 1.5 + r.0 * 2.5; let away = Vec3::new(home.x - pos.x, 0.0, home.z - pos.z); b.wander = if away.length() > range { away.normalize() } else if r.1 < 0.25 { Vec3::ZERO } else { Quat::from_rotation_y(r.1 * std::f32::consts::TAU * 1.33) * Vec3::Z }; } b.wander }
                        2 => to.filter(|v| v.length() < range && v.length() > 1.8).map_or(Vec3::ZERO, |v| v.normalize()),
                        3 => to.filter(|v| v.length() < range && v.length() > 0.01).map_or(Vec3::ZERO, |v| -v.normalize()),
                        _ => Vec3::ZERO,
                    };
                    self.walk3(i, go, sp, false, 0.0, true, dt);
                }
                "door3" => {
                    let (rise, near, sp) = (self.prop3(i, "rise"), self.prop3(i, "near"), self.prop3(i, "speed")); let forced = self.prop3(i, "open");
                    let Some(b) = self.body3(i) else { continue }; let base = Vec3::from(b.start.pos);
                    let open = forced > 0.0 || (forced == 0.0 && target.is_some_and(|t| t.distance(base) < near));
                    let was = b.held; b.held = open; b.swing = (b.swing + if open { dt } else { -dt } * sp / rise.abs().max(0.1)).clamp(0.0, 1.0); let y = base.y + rise * b.swing;
                    let p = self.insts[i].part.as_mut().unwrap(); p.pos = [base.x, y, base.z]; let pose = Pose::from_parts(p.pos.into(), p.quat());
                    let s = self.space.as_mut().unwrap(); if let Some(b) = s.map.get(&id) { s.world.bodies[b.rb].set_next_kinematic_position(pose); }
                    if open != was { self.fire_inst(i, if open { "dr_open" } else { "dr_close" }, Val::I(0)); }
                }
                _ => {
                    let d = self.def(i); let (motion, sp, dist) = (d.num("motion") as i32, d.num("mspeed") as f32, d.num("mdist") as f32); if motion == 0 { continue; }
                    let mut p = self.insts[i].part.clone().unwrap(); let q = p.quat(); let pos = Vec3::from(p.pos); let s = self.space.as_mut().unwrap(); let Some(b) = s.map.get_mut(&id) else { continue };
                    match motion { 1 => p.set_quat(Quat::from_rotation_y((sp * dt * 60.0).to_radians()) * q), 2 => { let a = Vec3::from(b.start.pos); let axis = b.start.quat() * Vec3::X; p.pos = (a + axis * dist * (b.t * sp / dist.max(0.1)).sin()).to_array(); } 3 => if let Some(t) = target { let v = t - pos; let v = Vec3::new(v.x, 0.0, v.z); let l = v.length(); if l < dist && l > 0.1 { let f = v / l; p.set_quat(Quat::from_rotation_y((-f.x).atan2(-f.z))); if p.anchored { p.pos = (pos + f * (sp * dt).min(l)).to_array(); } else { let rb = &mut s.world.bodies[b.rb]; let y = rb.linvel().y; rb.set_linvel(Vec3::new(f.x * sp, y, f.z * sp), true); } } }, _ => {} }
                    let rb = &mut s.world.bodies[b.rb]; if rb.is_kinematic() { rb.set_next_kinematic_position(Pose::from_parts(p.pos.into(), p.quat())); }
                    self.insts[i].part = Some(p);
                }
            }
        }
        for &i in &list { if self.insts[i].kind.id == "particles3" { self.emit3(i, dt); } }
        { let s = self.space.as_mut().unwrap(); s.bits.retain(|k, _| alive.contains(k)); s.links.retain(|l| alive.contains(&l.a) && alive.contains(&l.b));
          // Replacing a body drops its joints, so they are made again here.
          for l in &mut s.links { if l.made.is_some_and(|h| s.world.impulse_joints.get(h).is_some()) { continue; } if let (Some(a), Some(b)) = (s.map.get(&l.a), s.map.get(&l.b)) { l.made = Some(s.world.insert_impulse_joint(a.rb, b.rb, l.data)); } } }
        { let s = self.space.as_mut().unwrap(); if dt > 0.0 { s.world.integration_parameters.dt = dt; s.world.step(); } for &i in &list { let t = &mut self.insts[i]; if let Some(b) = s.map.get(&t.fixed) { let rb = &s.world.bodies[b.rb]; if rb.is_dynamic() { let q = rb.position(); let p = t.part.as_mut().unwrap(); p.pos = q.translation.to_array(); p.set_quat(q.rotation); } } } }
        self.follow_parents(&list);
        if let Some(h) = hero { self.gadgets3(h, &list, dt); }
        self.camera3(hero, cam, dt);
        for &i in &list { if self.insts[i].part.as_ref().unwrap().pos[1] < -60.0 { if self.insts[i].kind.id == "player3" { self.respawn(i); } self.fire_inst(i, "fell3", Val::I(0)); } }
        let pairs = self.prog.pairs3.clone(); for (a, b) in pairs.iter() { for i in self.all_of(*a) { for o in self.all_of(*b) { if i == o { continue; } let (x, y) = (self.insts[i].fixed, self.insts[o].fixed); let key = (x.min(y), x.max(y)); let near = self.near3(i, o); let s = self.space.as_mut().unwrap(); if !near { s.touch.remove(&key); } else if s.touch.insert(key) { self.fire(Trig { obj: self.insts[i].obj, id: "touch3", inst: Some(i), other: Some(o), ..Trig::default() }); if self.insts[i].dying { break; } } } } }
    }
    /// What collectibles, pads, portals, dangers and flags do when the character reaches them.
    fn gadgets3(&mut self, h: usize, list: &[usize], dt: f32) {
        for &i in list {
            let kind = self.insts[i].kind.id; if !matches!(kind, "pickup3" | "jumppad3" | "teleport3" | "hazard3" | "checkpoint3") || self.insts[i].dying { continue; }
            if kind == "pickup3" { let Some(b) = self.body3(i) else { continue }; if b.timer > 0.0 { b.timer -= dt; if b.timer <= 0.0 { self.insts[i].visible = true; } continue; } }
            if !self.near3(h, i) { if let Some(b) = self.body3(i) { b.held = false; } continue; }
            let was = self.body3(i).is_some_and(|b| std::mem::replace(&mut b.held, true));
            match kind {
                "pickup3" => { if !self.insts[i].visible { continue; } let (points, again) = (self.prop3(i, "points") as i32, self.prop3(i, "respawn")); self.g.score[0] = self.g.score[0].saturating_add(points); self.fire_inst(i, "pk_taken", Val::I(0)); if again > 0.0 { self.insts[i].visible = false; if let Some(b) = self.body3(i) { b.timer = again; b.held = false; } } else { self.destroy(i); } }
                "jumppad3" => { let power = self.prop3(i, "power"); if let Some(b) = self.body3(h) { b.vy = power; b.ground = false; b.jumps = 0; } if !was { self.fire_inst(i, "jp_used", Val::I(0)); } }
                "teleport3" => {
                    if was || self.space.as_ref().is_some_and(|s| s.cooldown > 0.0) { continue; }
                    let dest = self.def(i).text("dest"); let named = |o: ObjId| self.app.obj_name(o) == dest; let Some(k) = list.iter().copied().find(|k| *k != i && (named(self.insts[*k].obj) || self.insts[*k].part.as_ref().is_some_and(|p| p.name == dest))) else { continue };
                    let (to, up) = (self.pos3(k), self.insts[h].part.as_ref().unwrap().size[1] / 2.0 + self.insts[k].part.as_ref().unwrap().size[1] / 2.0 + 0.05);
                    let mut p = self.insts[h].part.clone().unwrap(); p.pos = (to + Vec3::Y * up).to_array(); self.set_part(h, p); if let Some(s) = &mut self.space { s.cooldown = 1.0; } self.fire_inst(i, "tp_used", Val::I(0));
                }
                "hazard3" => { if self.def(i).flag("hurt") { self.g.lives[0] = (self.g.lives[0] - 1).max(0); } self.fire_inst(i, "hz_hit", Val::I(0)); self.respawn(h); }
                "checkpoint3" => { if self.body3(i).is_some_and(|b| b.swing < 0.5) { let at = self.pos3(i) + Vec3::Y * 0.2; let rot = self.insts[h].part.as_ref().unwrap().rot; if let Some(b) = self.body3(h) { b.start.pos = [at.x, at.y, at.z + 1.2]; b.start.rot = rot; } if let Some(b) = self.body3(i) { b.swing = 1.0; } self.fire_inst(i, "cp_reached", Val::I(0)); } }
                _ => {}
            }
        }
    }
    /// The camera object in use: the one chosen by events, or the first active one.
    fn camera_part(&self, list: &[usize]) -> Option<usize> {
        let chosen = self.space.as_ref().and_then(|s| s.used_cam);
        list.iter().copied().find(|i| Some(self.insts[*i].fixed) == chosen).or_else(|| list.iter().copied().find(|i| self.insts[*i].kind.id == "camera3" && self.def(*i).flag("active")))
    }
    fn camera3(&mut self, hero: Option<usize>, cam: Option<usize>, dt: f32) {
        let set = |k: &str, or: f32| cam.map_or(or, |c| self.prop3(c, k));
        let mode = set("mode", 0.0) as i32; let (dist, height, fov) = (set("dist", 9.0), set("height", 0.6), set("fov", 60.0)); let (smooth, shoulder) = (set("smooth", 0.0), set("shoulder", 0.0)); let (low, high) = (set("minpitch", -30.0).to_radians(), set("maxpitch", 85.0).to_radians()); let collide = set("collide", 0.0) != 0.0;
        let own = cam.and_then(|c| self.insts[c].part.clone());
        let look = self.space.as_ref().and_then(|s| s.cam_look).and_then(|id| self.insts.iter().position(|t| t.alive && t.fixed == id)).map(|k| self.pos3(k));
        let hero_at = hero.map(|h| self.pos3(h) + Vec3::Y * height);
        // Without a character or a camera, the view stays where it is.
        if hero_at.is_none() && own.is_none() { return; }
        let first = mode == 1 || hero.is_some_and(|h| self.def(h).flag("first"));
        let hero_q = hero.and_then(|h| self.insts[h].part.as_ref()).map(|p| p.quat());
        let tank = hero.is_some_and(|h| self.def(h).num("controls") as i32 == 1);
        let s = self.space.as_mut().unwrap(); s.pitch = s.pitch.clamp(low.min(high), high.max(low)); s.first = first && mode != 5;
        let at = look.or(hero_at).or_else(|| own.as_ref().map(|p| Vec3::from(p.pos) + p.quat() * Vec3::NEG_Z * 10.0)).unwrap_or(Vec3::ZERO);
        let orbit = |yaw: f32, pitch: f32| Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch) * Vec3::Z;
        // With tank controls the camera stays behind the character.
        let yaw = match hero_q { Some(q) if tank => { let f = q * Vec3::NEG_Z; (-f.x).atan2(-f.z) + s.yaw } _ => s.yaw };
        if mode == 6 { s.yaw += dt * 0.35; }
        let reach = dist * s.zoom;
        let (mut eye, at, fov) = if first && mode != 5 { let back = orbit(yaw, s.pitch); (at, at - back, fov) } else { match mode {
            2 => (at + Vec3::new(0.0, reach.max(1.0) * 1.6, 0.001), at, fov),
            3 => (at + Vec3::new(0.0, 0.0, reach * 1.4), at, fov),
            4 => (at + orbit(std::f32::consts::FRAC_PI_4, 0.62) * reach * 3.0, at, 30.0),
            5 => (own.as_ref().map_or(Vec3::new(12.0, 10.0, 18.0), |p| Vec3::from(p.pos)), at, fov),
            _ => { let side = Quat::from_rotation_y(yaw) * Vec3::X * shoulder; let mut back = orbit(yaw, s.pitch); let mut far = reach;
                if collide { let body = hero.and_then(|h| s.map.get(&self.insts[h].fixed)).map(|b| b.rb); let mut f = QueryFilter::only_fixed().exclude_sensors(); if let Some(b) = body { f = f.exclude_rigid_body(b); } let w = &s.world; let qp = w.broad_phase.as_query_pipeline(w.narrow_phase.query_dispatcher(), &w.bodies, &w.colliders, f); if let Some((_, t)) = qp.cast_ray(&rapier3d::geometry::Ray::new(at + side, back), far, true) { far = (t - 0.3).max(0.6); } }
                back *= far; (at + side + back, at + side, fov) }
        } };
        if mode != 5 && !first && eye.y < 0.3 && at.y > 0.3 { eye.y = 0.3; }
        let k = if smooth > 0.0 && !first { 1.0 - smooth.clamp(0.0, 0.98).powf(dt * 60.0) } else { 1.0 };
        let mut new = Cam { eye: s.cam.eye.lerp(eye, k), at: s.cam.at.lerp(at, k), fov };
        if s.shake.1 > 0.0 { s.shake.1 -= dt; let t = s.time * 47.0; let off = Vec3::new(t.sin(), (t * 1.7).sin(), (t * 2.3).sin()) * s.shake.0; new.eye += off; new.at += off; }
        s.cam = new;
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
        let f = self.frame(); if !f.three { return None; } let sp = self.space.as_deref(); let cam = sp.map_or(Cam::new(Vec3::new(12.0, 10.0, 18.0), Vec3::ZERO), |s| s.cam); let time = sp.map_or(0.0, |s| s.time); let mut s = Scene { cam, sky: self.back, fog: f.fog as f32, draws: vec![], lights: vec![], env: Env { time, ..Default::default() } };
        for i in self.parts() {
            let t = &self.insts[i]; if !t.visible { continue; } let p = t.part.as_ref().unwrap(); let b = sp.and_then(|s| s.map.get(&t.fixed));
            if t.kind.id == "particles3" { if let Some((bits, _)) = sp.and_then(|s| s.bits.get(&t.fixed)) { let size = self.def(i).num("psize") as f32; let base = p.draw(); s.draws.extend(bits.iter().map(|b| Draw { shape: 0, pos: b.pos, size: Vec3::splat(size), material: 5, mesh: None, ..base.clone() })) } continue; }
            if t.kind.id == "player3" && sp.is_some_and(|s| s.first) { continue; }
            let d = self.def(i); let mut owned;
            let def = match b.filter(|b| !b.over.is_empty()) { Some(b) => { owned = (*d).clone(); for (k, v) in &b.over { owned.props.insert((*k).into(), PVal::N(*v as f64)); } &owned } None => &*d };
            look::add(&mut s, &self.app, p, def, look::Pose3 { walk: b.map_or(0.0, |b| b.walk), swing: b.map_or(0.0, |b| b.swing), time: if t.kind.id == "pickup3" { time } else { b.map_or(0.0, |b| b.t) } }, false);
        }
        if let Some(sp) = sp { for l in sp.links.iter().filter(|l| l.line) { if let (Some(a), Some(b)) = (sp.map.get(&l.a), sp.map.get(&l.b)) { let (a, b) = (sp.world.bodies[a.rb].translation(), sp.world.bodies[b.rb].translation()); let v = b - a; if v.length() > 0.01 { s.draws.push(Draw { shape: 2, pos: a + v / 2.0, rot: Quat::from_rotation_arc(Vec3::Y, v.normalize()), size: Vec3::new(0.12, v.length(), 0.12), color: [60, 50, 40], alpha: 1.0, material: 0, mesh: None, texture: None, tile: 1.0 }); } } } }
        Some(s)
    }
    /// Floating texts of the scene, drawn over it where their point appears.
    pub(crate) fn draw_labels3(&mut self) {
        let Some(cam) = self.space.as_ref().map(|s| s.cam) else { return }; let (w, h) = (self.canvas.w as f32, self.canvas.h as f32);
        for i in self.parts() {
            if self.insts[i].kind.id != "label3" || !self.insts[i].visible { continue; } let d = self.def(i); let pos = self.pos3(i);
            let Some((x, y)) = cam.project(pos, w / h) else { continue }; let text = match self.insts[i].ext.text.as_str() { "" => d.text("text"), t => t.to_string() };
            let k = (12.0 / cam.eye.distance(pos).max(1.0)).clamp(0.4, 1.6) as f64; let st = crate::gfx::TextStyle { font: "", size: d.num("size").max(6.0) * k, bold: true, italic: false, color: self.insts[i].part.as_ref().unwrap().color, h: 1, v: 1 };
            let (x, y) = ((x * w) as f64 - 200.0, (y * h) as f64 - 40.0);
            // The shadow first, then the text, on a picture that is laid over the view.
            let mut im = crate::model::Image::new(400, 80);
            self.fonts.draw(&mut im, &text, 2.0, 2.0, 400.0, 80.0, &crate::gfx::TextStyle { color: [10, 10, 20], ..st });
            self.fonts.draw(&mut im, &text, 0.0, 0.0, 400.0, 80.0, &st);
            self.canvas.image(&im, x, y, 1.0, 1.0, 0.0, true, &Default::default());
        }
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
            "attach3" => { let o = Self::objp(c, 0); if let Some(k) = self.selected(o).into_iter().find(|k| *k != i && self.insts[*k].part.is_some()) { self.attach3(i, k); } return true; }
            "detach3" => { self.detach3(i); return true; }
            "cam_use" => { let s = self.space(); s.used_cam = Some(id); s.cam_look = None; return true; }
            "cam_mode" => { let v = self.int(c, 0) as f32; self.set_over(i, "mode", v); return true; }
            "cam_dist" => { let v = self.num(c, 0) as f32; self.set_over(i, "dist", v.clamp(0.0, 500.0)); return true; }
            "cam_fov" => { let v = self.num(c, 0) as f32; self.set_over(i, "fov", v); return true; }
            "cam_shake" => { let v = (self.num(c, 0) as f32, self.num(c, 1) as f32 / 1000.0); self.space().shake = v; return true; }
            "cam_look" => { let o = Self::objp(c, 0); let t = self.selected(o).first().map(|k| self.insts[*k].fixed); self.space().cam_look = t; return true; }
            "pl_look" => { let v = self.int(c, 0) as f32; self.set_over(i, "look", v); return true; }
            "pl_speed" => { let v = self.num(c, 0) as f32; self.set_over(i, "speed", v); return true; }
            "pl_jump" => { let v = self.num(c, 0) as f32; self.set_over(i, "jump", v); return true; }
            "pl_fly" => { let v = self.int(c, 0) as f32; self.set_over(i, "fly", v); return true; }
            "npc_mode" => { let v = self.int(c, 0) as f32; self.set_over(i, "behaviour", v); return true; }
            "dr_open_a" => { self.set_over(i, "open", 1.0); return true; }
            "dr_close_a" => { self.set_over(i, "open", -1.0); return true; }
            "dr_auto" => { self.set_over(i, "open", 0.0); return true; }
            "lb_set" => { let v = self.st(c, 0); self.insts[i].ext.text = v; return true; }
            "sky_hour" => { let v = self.num(c, 0) as f32; self.set_over(i, "hour", v); return true; }
            "playanim3" => { let n = self.st(c, 0); let Some(a) = self.model3(&p) else { return true }; p.clip = a.clips.iter().position(|x| x.name.eq_ignore_ascii_case(&n)).map(|k| k as u32 + 1).or_else(|| n.parse().ok().filter(|k| (1..=a.clips.len() as u32).contains(k))).unwrap_or(p.clip); self.insts[i].part = Some(p); return true; }
            "stopanim3" => { p.clip = 0; self.insts[i].part = Some(p); return true; }
            "animspeed3" => { p.speed = (self.num(c, 0) as f32 / 100.0).clamp(-10.0, 10.0); self.insts[i].part = Some(p); return true; }
            "emit3" | "emitoff3" => { let e = &mut self.insts[i].ext; e.fired = true; e.on = a.id == "emit3"; return true; }
            "burst3" => { let n = self.int(c, 0).clamp(0, 500); self.insts[i].ext.sel += n; return true; }
            "settex3" => { let n = self.st(c, 0); p.texture = self.app.objects.iter().find(|o| o.name == n).and_then(|o| o.anims.first()?.dirs.values().next()?.frames.first().copied()).unwrap_or(0); self.insts[i].part = Some(p); return true; }
            "look3" => { let o = Self::objp(c, 0); let Some(t) = self.selected(o).first().and_then(|k| self.insts[*k].part.as_ref()).map(|q| Vec3::from(q.pos) - Vec3::from(p.pos)) else { return true }; p.set_quat(Quat::from_rotation_y((-t.x).atan2(-t.z))); } _ => return false,
        }
        self.set_part(i, p);
        // Moving a child changes its place inside its parent.
        if matches!(a.id.as_str(), "setpos3" | "move3" | "setrot3" | "look3") { let up = self.body3(i).and_then(|b| b.parent.map(|p| p.0)); if let Some(k) = up.and_then(|id| self.parts().into_iter().find(|k| self.insts[*k].fixed == id)) { let (q, p) = (self.insts[i].part.clone().unwrap(), self.insts[k].part.clone().unwrap()); let inv = p.quat().inverse(); let rel = (self.insts[k].fixed, inv * (Vec3::from(q.pos) - Vec3::from(p.pos)), inv * q.quat()); if let Some(b) = self.body3(i) { b.parent = Some(rel); } } }
        true
    }
    pub(crate) fn test3(&mut self, i: usize, c: &CItem) -> Option<bool> { let p = self.insts[i].part.clone()?; let id = self.insts[i].fixed; Some(match c.id.as_str() { "x3" => self.cmp(&c.p, 0, &Val::F(p.pos[0] as f64)), "y3" => self.cmp(&c.p, 0, &Val::F(p.pos[1] as f64)), "z3" => self.cmp(&c.p, 0, &Val::F(p.pos[2] as f64)), "ground3" => self.space().map.get(&id).is_some_and(|b| b.ground), "attached3" => self.space().map.get(&id).is_some_and(|b| b.parent.is_some()), "istouch3" => { let o = Self::objp(&c.p, 0); self.all_of(o).into_iter().any(|k| k != i && self.near3(i, k)) } "near3" => { let d = self.num(&c.p, 0) as f32; let o = Self::objp(&c.p, 1); self.all_of(o).into_iter().any(|k| k != i && self.insts[k].part.as_ref().is_some_and(|q| Vec3::from(q.pos).distance(p.pos.into()) < d)) } _ => return None }) }
    pub(crate) fn expr3(&self, i: usize, n: &str) -> Option<Val> { let p = self.insts[i].part.as_ref()?; Some(Val::F(match n { "X3" => p.pos[0], "Y3" => p.pos[1], "Z3" => p.pos[2], "RotX3" => p.rot[0], "RotY3" => p.rot[1], "RotZ3" => p.rot[2], "Speed3" => { let s = self.space.as_ref()?; s.world.bodies[s.map.get(&self.insts[i].fixed)?.rb].linvel().length() } _ => return None } as f64)) }
}
