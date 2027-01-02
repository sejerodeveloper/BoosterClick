//! Parenting, cameras and the ready-made 3D objects, simulated without a window.
use boosterclick::{look, model::*, runtime::{Input, Rt}, three::*};

fn input(keys: &[&str]) -> Input { Input { down: keys.iter().map(|k| k.to_string()).collect(), ..Default::default() } }
/// A 3D frame with a floor and the character at z = 8.
fn world() -> App { let mut a = App::default(); a.frames.clear(); a.add_frame3(); a }
fn put(a: &mut App, kind: &str, f: impl FnOnce(&mut Part3)) -> ObjId {
    let o = a.new_object(kind); let uid = a.frames[0].parts.iter().map(|p| p.uid).max().unwrap() + 1;
    let mut p = Part3 { uid, obj: o, name: format!("{kind} {uid}"), ..look::defaults(kind) }; f(&mut p); a.frames[0].parts.push(p); o
}
fn run(a: App, frames: usize, keys: &[&str]) -> Rt { let mut r = Rt::new(a, std::env::temp_dir(), 0, true); for _ in 0..frames { r.tick(16.0, input(keys)); r.draw(); } r }
fn part(r: &Rt, o: ObjId) -> Part3 { r.insts.iter().find(|i| i.obj == o && i.alive).and_then(|i| i.part.clone()).unwrap() }
fn hero(r: &Rt) -> Part3 { let o = r.app.objects.iter().find(|o| o.kind == "player3").unwrap().id; part(r, o) }

#[test] fn children_follow_their_parent() {
    let mut a = world(); let hat = put(&mut a, "block3", |p| { p.pos = [0.0, 2.6, 8.0]; p.size = [0.5; 3]; p.parent = 2; });
    let r = run(a, 60, &["W"]); let (h, c) = (hero(&r), part(&r, hat));
    assert!(h.pos[2] < 5.0, "the character did not walk: {:?}", h.pos);
    assert!((c.pos[2] - h.pos[2]).abs() < 0.05 && (c.pos[1] - h.pos[1] - 1.6).abs() < 0.1, "{:?} {:?}", h.pos, c.pos);
}
#[test] fn collectibles_give_points_and_doors_open() {
    let mut a = world(); let coin = put(&mut a, "pickup3", |p| p.pos = [0.0, 1.0, 5.0]); let door = put(&mut a, "door3", |p| p.pos = [0.0, 2.0, 1.0]);
    let r = run(a, 60, &["W"]);
    assert_eq!(r.g.score[0], 10, "not collected"); assert!(!r.insts.iter().any(|i| i.obj == coin && i.alive));
    assert!(part(&r, door).pos[1] > 4.0, "the door stayed shut: {:?}", part(&r, door).pos);
}
#[test] fn jump_pads_and_teleporters_move_the_character() {
    let mut a = world(); put(&mut a, "jumppad3", |p| p.pos = [0.0, 0.15, 8.0]);
    let r = run(a, 30, &[]); assert!(hero(&r).pos[1] > 3.0, "{:?}", hero(&r).pos);
    let mut a = world(); let exit = put(&mut a, "block3", |p| p.pos = [20.0, 1.0, -20.0]); let name = a.obj_name(exit); let tp = put(&mut a, "teleport3", |p| p.pos = [0.0, 0.25, 8.0]); a.object_mut(tp).unwrap().props.insert("dest".into(), PVal::S(name));
    let r = run(a, 10, &[]); assert!(hero(&r).pos[0] > 19.0, "{:?}", hero(&r).pos);
}
#[test] fn the_camera_object_changes_the_view() {
    let r = run(world(), 20, &[]); let third = r.scene3().unwrap().cam;
    let mut a = world(); let c = put(&mut a, "camera3", |_| {}); let d = a.object_mut(c).unwrap(); d.props.insert("mode".into(), PVal::N(2.0)); d.props.insert("smooth".into(), PVal::N(0.0));
    let top = run(a, 20, &[]).scene3().unwrap().cam;
    assert!(top.eye.y > third.eye.y + 5.0 && (top.eye.x - top.at.x).abs() < 0.1, "{third:?} {top:?}");
}
#[test] fn water_slows_the_fall_and_checkpoints_are_remembered() {
    let mut a = world(); a.frames[0].parts[1].pos = [0.0, 9.0, 8.0]; put(&mut a, "water3", |p| { p.pos = [0.0, 5.0, 8.0]; p.size = [8.0, 10.0, 8.0]; });
    let y = hero(&run(a, 40, &[])).pos[1]; assert!(y > 6.0, "fell through the water as through air: {y}");
    let mut a = world(); put(&mut a, "checkpoint3", |p| p.pos = [0.0, 1.5, 4.0]); put(&mut a, "hazard3", |p| p.pos = [0.0, 0.1, -2.0]);
    let r = run(a, 100, &["W"]); assert!(hero(&r).pos[2] > -1.0, "{:?}", hero(&r).pos); assert_eq!(r.g.lives[0], 2);
}
#[test] fn every_character_style_and_new_shape_draws() {
    let a = world(); let d = a.objects.iter().find(|o| o.kind == "player3").unwrap();
    for style in 0..6 { for hat in 0..8 { let p = a.frames[0].parts[1].clone(); let l = look::Look { style, hat, back: hat % 6, ..look::Look::of(d) }; assert!(!look::character(&p, &l, 1.0, 0.8).is_empty()); } }
    for s in 0..SHAPES.len() { let m = mesh(s); assert!(!m.is_empty() && m.iter().all(|v| v.is_finite()), "shape {s}"); }
}
