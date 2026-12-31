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
