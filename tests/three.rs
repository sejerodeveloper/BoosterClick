use boosterclick::{model::*, runtime::*, three::Part3};
fn it(obj: ObjId, id: &str, p: Vec<Param>) -> Item { Item { obj, id: id.into(), p, not: false } }
fn scene() -> (App, ObjId, ObjId) { let mut a = App::default(); a.frames.clear(); a.add_frame3(); let c = a.new_object("part3"); let hero = a.frames[0].parts[1].obj; (a, hero, c) }
fn run(a: App, n: usize, keys: &[&str]) -> Rt { let mut r = Rt::new(a, std::env::temp_dir(), 0, true); assert!(r.errors().is_empty()); let i = Input { focus: true, down: keys.iter().map(|s| s.to_string()).collect(), ..Default::default() }; for _ in 0..n { r.tick(1000.0 / 60.0, i.clone()); } assert!(r.unhandled.is_empty(), "{:?}", r.unhandled); r }
fn pos(r: &Rt, o: ObjId) -> [f32; 3] { r.insts.iter().find(|i| i.obj == o && i.alive).unwrap().part.as_ref().unwrap().pos }
#[test] fn loose_parts_fall_and_rest_on_the_floor() { let (mut a, _, c) = scene(); a.frames[0].parts.push(Part3 { uid: 9, obj: c, pos: [5.0, 6.0, 0.0], anchored: false, ..Default::default() }); let r = run(a, 240, &[]); let y = pos(&r, c)[1]; assert!((0.95..1.05).contains(&y), "{y}"); }
#[test] fn the_character_walks_jumps_and_stands() { let (a, h, _) = scene(); let p = pos(&run(a.clone(), 60, &["W"]), h); assert!(p[2] < 2.5 && (0.95..1.15).contains(&p[1]), "{p:?}"); assert!(pos(&run(a, 20, &["Space"]), h)[1] > 1.5); }
#[test] fn walls_stop_the_character() { let (mut a, h, c) = scene(); a.frames[0].parts.push(Part3 { uid: 9, obj: c, pos: [0.0, 2.0, 4.0], size: [10.0, 4.0, 1.0], ..Default::default() }); let z = pos(&run(a, 120, &["W"]), h)[2]; assert!(z > 4.9, "{z}"); }
#[test] fn touching_a_coin_destroys_it_and_scores() {
    let (mut a, h, c) = scene(); a.frames[0].parts.push(Part3 { uid: 9, obj: c, pos: [0.0, 1.0, 4.0], solid: false, ..Default::default() }); a.frames[0].parts.push(Part3 { uid: 10, obj: c, pos: [20.0, 1.0, 4.0], solid: false, ..Default::default() });
    a.frames[0].events = vec![Line::Event(Event { conds: vec![it(h, "touch3", vec![Param::Obj(c)])], acts: vec![it(c, "destroy", vec![]), it(SYS_PLAYER1, "addscore", vec![Param::Expr("10".into())])], ..Default::default() })];
    let r = run(a, 90, &["W"]); assert_eq!((r.g.score[0], r.all_of(c).len()), (10, 1));
}
#[test] fn a_saved_game_restores_the_3d_scene() { let (a, h, _) = scene(); let r = run(a.clone(), 60, &["W"]); let b = r.save_state().unwrap(); let mut q = run(a, 1, &[]); q.load_state(&b).unwrap(); assert_eq!(pos(&q, h), pos(&r, h)); q.tick(16.0, Input::default()); }
/// A triangle bound to one bone that rises two units in one second.
fn animated_glb() -> Vec<u8> {
    let mut bin: Vec<u8> = vec![];
    for f in [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0] { bin.extend(f.to_le_bytes()); }
    for _ in 0..3 { bin.extend([0u8, 0, 0, 0]); }
    for _ in 0..3 { for f in [1.0f32, 0.0, 0.0, 0.0] { bin.extend(f.to_le_bytes()); } }
    for f in [0.0f32, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0] { bin.extend(f.to_le_bytes()); }
    let json = r#"{"asset":{"version":"2.0"},"buffers":[{"byteLength":128}],
     "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":12},{"buffer":0,"byteOffset":48,"byteLength":48},{"buffer":0,"byteOffset":96,"byteLength":8},{"buffer":0,"byteOffset":104,"byteLength":24}],
     "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3"},{"bufferView":1,"componentType":5121,"count":3,"type":"VEC4"},{"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"},{"bufferView":3,"componentType":5126,"count":2,"type":"SCALAR"},{"bufferView":4,"componentType":5126,"count":2,"type":"VEC3"}],
     "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}]}],"skins":[{"joints":[1]}],"nodes":[{"mesh":0,"skin":0},{"name":"bone"}],
     "animations":[{"name":"Rise","samplers":[{"input":3,"output":4}],"channels":[{"sampler":0,"target":{"node":1,"path":"translation"}}]}]}"#;
    let mut j = json.as_bytes().to_vec(); while j.len() % 4 != 0 { j.push(b' '); }
    let mut o = b"glTF".to_vec(); for n in [2u32, (28 + j.len() + bin.len()) as u32, j.len() as u32, 0x4E4F534A] { o.extend(n.to_le_bytes()); } o.extend(j); for n in [bin.len() as u32, 0x004E4942] { o.extend(n.to_le_bytes()); } o.extend(bin); o
}
#[test] fn imported_models_and_their_skeletons() {
    use boosterclick::model3d::load;
    let cube = load(b"v 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 0\nvt 0 0\nf 1/1 2/1 3/1 4/1\nf -4 -3 -2\nf 9 9 9\n").unwrap();
    assert_eq!(cube.mesh(0, 0.0).len(), 9 * 8); assert_eq!((cube.extent.x, cube.extent.y), (2.0, 1.0));
    let data = animated_glb(); let a = load(&data).unwrap(); assert_eq!(a.clips.len(), 1); assert_eq!(a.clips[0].name, "Rise");
    let (rest, mid) = (a.mesh(0, 0.0), a.mesh(1, 0.5)); assert!((rest[1] + 0.5).abs() < 1e-5 && (mid[1] - 0.5).abs() < 1e-5, "{} {}", rest[1], mid[1]);
    // Damaged files are refused or trimmed, never a crash.
    for n in (0..data.len()).step_by(7) { let _ = load(&data[..n]); }
    for k in (20..data.len()).step_by(3) { let mut d = data.clone(); d[k] = d[k].wrapping_add(91); let _ = load(&d); }
    assert!(load(b"").is_err());
}
