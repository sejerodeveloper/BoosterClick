use boosterclick::{catalog::{self, PK}, model::*, runtime::*, expr::Val};
fn it(obj: ObjId, id: &str, p: Vec<Param>) -> Item { Item { obj, id: id.into(), p, not: false } }
fn e(s: &str) -> Param { Param::Expr(s.into()) }
fn ev(conds: Vec<Item>, acts: Vec<Item>) -> Line { Line::Event(Event { conds, acts, ..Default::default() }) }
fn put(a: &mut App, o: ObjId, x: f64, y: f64) { a.frames[0].instances.push(Instance { uid: 0, obj: o, x, y, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); }
fn run(a: App, n: usize) -> Rt { let mut r = Rt::new(a, std::env::temp_dir(), 0, true); assert!(r.errors().is_empty(), "{:?}", r.errors()); for _ in 0..n { r.tick(1000.0 / 60.0, inp()); } r }
fn inp() -> Input { Input { focus: true, ..Default::default() } }
fn always() -> Item { it(SYS_SPECIAL, "always", vec![]) }
fn once() -> Item { it(SYS_SPECIAL, "once", vec![]) }
fn gv(r: &Rt, i: usize) -> Val { r.g.values.get(i).cloned().unwrap_or_default() }
fn set(i: i32, s: &str) -> Item { it(SYS_SPECIAL, "setgv", vec![Param::Choice(i), e(s)]) }
fn add(i: i32, s: &str) -> Item { it(SYS_SPECIAL, "addgv", vec![Param::Choice(i), e(s)]) }

/// Every catalog entry must have an implementation.
#[test] fn every_catalog_entry_is_implemented() {
    let dir = std::env::temp_dir().join(format!("bclick-cat-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap(); let mut missing = std::collections::BTreeSet::new();
    std::thread::scope(|s| { let hs: Vec<_> = catalog::all().iter().filter(|t| !t.is_static()).map(|t| { let dir = dir.clone(); s.spawn(move || {
        let mut a = App::default(); a.frames.push(Frame::default()); a.gvalues.push(("a".into(), 0.0)); a.gstrings.push(("b".into(), String::new()));
        let act = a.new_object("active"); put(&mut a, act, 50.0, 50.0);
        let o = match t.id { "special" => 1, "sound" => 2, "storyboard" => 3, "timer" => 4, "create" => 5, "input" => 6, "player" => 7, k => { let o = a.new_object(k); put(&mut a, o, 100.0, 100.0); o } };
        let mk = |a: &App, x: &catalog::Ace| it(o, &x.id, x.params.iter().map(|k| if *k == PK::Obj { Param::Obj(act) } else { catalog::default_param(k, a) }).collect());
        let mut l = vec![]; for x in &t.conds { l.push(ev(vec![always(), mk(&a, x)], vec![])); if x.trig { l.push(ev(vec![mk(&a, x)], vec![])); } }
        let nm = a.obj_name(o); for x in &t.exprs { let args: Vec<&str> = x.args.split(',').filter(|x| !x.is_empty()).map(|x| if x.contains('$') { "\"1\"" } else { "1" }).collect(); let sys = t.is_system() && t.id != "player"; let mut v = args.iter().map(|s| s.to_string()).collect::<Vec<_>>(); if !sys { v.insert(0, format!("\"{nm}\"")); } l.push(ev(vec![always()], vec![it(SYS_SPECIAL, "setgsi", vec![e("0"), e(&format!("{}({})", x.name, v.join(",")))])])); }
        let mut out = vec![]; a.frames[0].events = l; let mut r = Rt::new(a.clone(), dir.clone(), 0, true); if !r.errors().is_empty() { out.push(format!("{:?}", r.errors())); } for _ in 0..3 { r.tick(16.0, inp()); r.draw(); } out.extend(r.unhandled.iter().map(|u| format!("{u}")));
        // Actions are tested one at a time: some destroy the object or change frame.
        for x in &t.acts { a.frames[0].events = vec![ev(vec![once()], vec![mk(&a, x)])]; let mut r = Rt::new(a.clone(), dir.clone(), 0, true); for _ in 0..3 { r.tick(16.0, inp()); r.draw(); } out.extend(r.unhandled.iter().cloned()); } out }) }).collect(); for h in hs { missing.extend(h.join().unwrap()); } });
    assert!(missing.is_empty(), "not implemented: {missing:#?}");
}
#[test] fn selection_scopes_actions() {
    let mut a = App::default(); let o = a.new_object("active"); for i in 0..3 { put(&mut a, o, 100.0 * i as f64, 50.0); }
    a.frames[0].events = vec![ev(vec![once(), it(o, "x", vec![Param::Cmp(Cmp::Gt, "50".into())])], vec![it(o, "setval", vec![Param::Choice(0), e(&format!("X(\"{}\")", a.obj_name(o)))])])];
    let r = run(a, 2); let v: Vec<i32> = r.insts.iter().map(|i| i.values.first().map_or(0, |v| v.i())).collect(); assert_eq!(v, [0, 100, 200]);
}
#[test] fn negated_condition_filters_instances() {
    let mut a = App::default(); let o = a.new_object("active"); for i in 0..3 { put(&mut a, o, 100.0 * i as f64, 50.0); } let mut c = it(o, "x", vec![Param::Cmp(Cmp::Gt, "50".into())]); c.not = true;
    a.frames[0].events = vec![ev(vec![once(), c], vec![it(o, "destroy", vec![])])]; assert_eq!(run(a, 2).total(), 2);
}
#[test] fn limiters_and_timers() {
    let mut a = App::default(); a.gvalues = (0..5).map(|i| (format!("v{i}"), 0.0)).collect(); let c = |id: &str, n: &str| it(SYS_SPECIAL, id, vec![e(n)]);
    a.frames[0].events = vec![ev(vec![once()], vec![add(0, "1")]), ev(vec![it(SYS_SPECIAL, "oneact", vec![]), it(SYS_SPECIAL, "cmp", vec![e("GlobalValue(4) mod 10"), Param::Cmp(Cmp::Lt, "5".into())])], vec![add(1, "1")]), ev(vec![always(), c("repeat", "3")], vec![add(2, "1")]), ev(vec![it(SYS_TIMER, "every", vec![e("100")])], vec![add(3, "1")]), ev(vec![always()], vec![add(4, "1")])];
    let r = run(a, 60); assert_eq!((gv(&r, 0), gv(&r, 1), gv(&r, 2), gv(&r, 4)), (Val::I(1), Val::I(6), Val::I(3), Val::I(60))); assert!((9..=10).contains(&gv(&r, 3).i()), "{:?}", gv(&r, 3));
}
#[test] fn fast_loops_run_immediately_and_nest() {
    let mut a = App::default(); a.gvalues = vec![("a".into(), 0.0), ("b".into(), 0.0)]; let lp = |n: &str, k: &str| it(SYS_SPECIAL, "startloop", vec![e(n), e(k)]);
    a.frames[0].events = vec![ev(vec![once()], vec![lp("\"i\"", "4"), set(1, "GlobalValue(0)")]), ev(vec![it(SYS_SPECIAL, "loop", vec![e("\"i\"")])], vec![lp("\"j\"", "3")]), ev(vec![it(SYS_SPECIAL, "loop", vec![e("\"j\"")])], vec![add(0, "LoopIndex(\"i\")*LoopIndex(\"j\")")])];
    let r = run(a, 1); assert_eq!((gv(&r, 0), gv(&r, 1)), (Val::I(18), Val::I(18)));
}
#[test] fn infinite_recursion_is_cut() { let mut a = App::default(); a.frames[0].events = vec![ev(vec![it(SYS_SPECIAL, "loop", vec![e("\"i\"")])], vec![it(SYS_SPECIAL, "startloop", vec![e("\"i\""), e("1")])]), ev(vec![once()], vec![it(SYS_SPECIAL, "startloop", vec![e("\"i\""), e("1")])])]; let r = run(a, 1); assert!(r.log.iter().any(|l| l.contains("nested"))); }
#[test] fn or_groups_children() {
    let mut a = App::default(); a.gvalues = (0..4).map(|i| (format!("v{i}"), 0.0)).collect(); let never = it(SYS_SPECIAL, "never", vec![]); let or = it(SYS_SPECIAL, "or", vec![]);
    let child = Line::Event(Event { conds: vec![], acts: vec![add(2, "1")], ..Default::default() });
    a.frames[0].events = vec![ev(vec![never.clone(), or, always()], vec![add(0, "1")]), Line::Group(Group { title: "G".into(), active: false, lines: vec![ev(vec![always()], vec![add(1, "1")])], ..Default::default() }), ev(vec![it(SYS_TIMER, "at", vec![e("100")])], vec![it(SYS_SPECIAL, "groupact", vec![Param::Text("G".into())])]), Line::Event(Event { conds: vec![always()], acts: vec![], children: vec![child.clone()], disabled: false }), Line::Event(Event { conds: vec![never], acts: vec![], children: vec![child], disabled: false })];
    let r = run(a, 20); assert_eq!(gv(&r, 0), Val::I(20)); assert!((13..=15).contains(&gv(&r, 1).i()), "{:?}", gv(&r, 1)); assert_eq!(gv(&r, 2), Val::I(20));
}
#[test] fn ball_bounces_inside_walls() {
    let mut a = App::default(); let o = a.new_object("active"); let mut m = Movement::new("ball"); m.dirs = 1 << 3; m.p.insert("security".into(), 0.0); a.object_mut(o).unwrap().movements = vec![m]; let w = a.new_object("quickback"); { let d = a.object_mut(w).unwrap(); d.props.insert("obstacle".into(), PVal::N(1.0)); d.props.insert("w".into(), PVal::N(20.0)); d.props.insert("h".into(), PVal::N(480.0)); }
    put(&mut a, o, 300.0, 200.0); put(&mut a, w, 0.0, 0.0); put(&mut a, w, 620.0, 0.0);
    a.frames[0].events = vec![ev(vec![it(o, "collideback", vec![])], vec![it(o, "bounce", vec![]), add(0, "1")]), ev(vec![it(o, "leave", vec![Param::Choice(0)])], vec![it(o, "bounce", vec![])]), ev(vec![it(o, "y", vec![Param::Cmp(Cmp::Lt, "20".into())])], vec![it(o, "bounce", vec![])]), ev(vec![it(o, "y", vec![Param::Cmp(Cmp::Gt, "460".into())])], vec![it(o, "bounce", vec![])])];
    let mut r = run(a, 0); for n in 0..1200 { r.tick(16.0, inp()); let x = r.insts[0].x; assert!((30.0..610.0).contains(&x), "step {n}: {x}"); } assert!(gv(&r, 0).i() >= 6, "{:?}", gv(&r, 0));
}
#[test] fn platform_lands_and_jumps() {
    let mut a = App::default(); let o = a.new_object("active"); a.object_mut(o).unwrap().movements = vec![Movement::new("platform")]; let f = a.new_object("quickback"); { let d = a.object_mut(f).unwrap(); d.props.insert("obstacle".into(), PVal::N(1.0)); d.props.insert("w".into(), PVal::N(640.0)); } put(&mut a, o, 100.0, 100.0); put(&mut a, f, 0.0, 400.0);
    let mut r = run(a, 200); let y = r.insts[0].y; assert!((380.0..386.0).contains(&y), "{y}"); let mut i = inp(); i.down.insert("Shift".into()); i.down.insert("Right".into()); let mut top = y; for _ in 0..15 { r.tick(16.0, i.clone()); top = top.min(r.insts[0].y); } assert!(top < y - 20.0, "{top}"); assert!(r.insts[0].x > 110.0); for _ in 0..120 { r.tick(16.0, inp()); } assert!((r.insts[0].y - y).abs() < 1.5, "{}", r.insts[0].y);
}
#[test] fn collision_selects_both_and_destroys() {
    let mut a = App::default(); let b = a.new_object("active"); let t = a.new_object("active"); a.object_mut(b).unwrap().movements = vec![Movement::new("ball")]; a.object_mut(t).unwrap().qualifiers = vec![2]; put(&mut a, b, 100.0, 100.0); put(&mut a, t, 200.0, 100.0); put(&mut a, t, 200.0, 300.0); let q = QUALIFIER_BASE + 2;
    a.frames[0].events = vec![ev(vec![it(b, "collide", vec![Param::Obj(q)])], vec![it(b, "destroy", vec![]), it(q, "destroy", vec![]), it(SYS_PLAYER1, "addscore", vec![e("10")])])]; let r = run(a, 60); assert_eq!((r.total(), r.g.score[0]), (1, 10)); assert_eq!(r.insts.iter().find(|i| i.alive).unwrap().y, 300.0);
}
#[test] fn create_then_act_on_new_only() { let mut a = App::default(); let o = a.new_object("active"); put(&mut a, o, 10.0, 10.0); a.frames[0].events = vec![ev(vec![once()], vec![it(SYS_CREATE, "createat", vec![Param::Obj(o), e("50"), e("60"), e("1")]), it(o, "setx", vec![e(&format!("X(\"{}\")+5", a.obj_name(o)))])])]; let r = run(a, 1); assert_eq!((r.insts[0].x, r.insts[1].x), (10.0, 55.0)); }
#[test] fn frames_globals_and_save_state() {
    let mut a = App::default(); a.gvalues = vec![("v".into(), 3.0)]; let o = a.new_object("active"); a.frames.push(Frame { name: "Two".into(), ..Default::default() }); a.frames[1].instances.push(Instance { uid: 0, obj: o, x: 7.0, y: 8.0, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); a.frames[0].events = vec![ev(vec![always()], vec![add(0, "1"), it(SYS_STORY, "gotoname", vec![e("\"Two\"")])])];
    let mut r = run(a, 3); assert_eq!((r.frame_no, gv(&r, 0)), (1, Val::I(4))); let s = r.save_state().unwrap(); r.insts[0].x = 99.0; r.g.values[0] = Val::I(0); r.load_state(&s).unwrap(); assert_eq!((r.insts[0].x, gv(&r, 0)), (7.0, Val::I(4))); assert!(r.load_state(b"{}").is_err());
}
#[test] fn project_roundtrip_rename_delete() {
    let mut a = App::default(); let o = a.new_object("active"); let b = a.new_object("string"); put(&mut a, o, 1.0, 2.0); put(&mut a, b, 0.0, 0.0); a.frames[0].events = vec![ev(vec![always()], vec![it(b, "settext", vec![e(&format!("Str$(X(\"{}\"))", a.obj_name(o)))]), it(o, "setx", vec![e("5")])])]; assert!(a.rename_object(o, "Héro")); assert!(!a.rename_object(b, "Héro"));
    let p = std::env::temp_dir().join(format!("bclick-rt-{}.bclick", std::process::id())); a.save(&p).unwrap(); let c = App::load(&p).unwrap(); std::fs::remove_file(&p).unwrap(); assert_eq!(a, c); let r = run(c, 1); assert_eq!(r.insts.iter().find(|i| i.obj == b).unwrap().ext.text, "1"); a.delete_object(o); let Line::Event(x) = &a.frames[0].events[0] else { panic!() }; assert_eq!(x.acts.len(), 1);
}
#[test] fn data_extensions() {
    let mut a = App::default(); let ini = a.new_object("ini"); let m = a.new_object("map"); let ar = a.new_object("array"); let pf = a.new_object("pathfind"); for o in [ini, m, ar, pf] { put(&mut a, o, 0.0, 0.0); } a.gstrings = (0..4).map(|i| (format!("s{i}"), String::new())).collect(); let f = format!("bclick-{}.ini", std::process::id()); let sg = |i: i32, s: &str| it(SYS_SPECIAL, "setgs", vec![Param::Choice(i), e(s)]);
    let n = |a: &App, o| a.obj_name(o); let ev1 = vec![it(ini, "setfile", vec![e(&format!("\"{f}\""))]), it(ini, "setgis", vec![e("\"G\""), e("\"k\""), e("\"a=b\\c\"")]), sg(0, &format!("ItemString$(\"{}\",\"g\",\"K\")", n(&a, ini))), it(m, "setn", vec![e("\"z\""), e("4")]), it(m, "addn", vec![e("\"z\""), e("2.5")]), sg(1, &format!("KeyString$(\"{}\",\"z\")", n(&a, m))), it(ar, "write", vec![e("9"), e("3"), e("0"), e("0")]), sg(2, &format!("Str$(ValueAt(\"{}\",3,0,0))", n(&a, ar))), it(pf, "block", vec![e("1"), e("0")]), it(pf, "find", vec![e("0"), e("0"), e("2"), e("0")]), sg(3, &format!("Str$(PathLen(\"{}\"))", n(&a, pf)))];
    a.frames[0].events = vec![ev(vec![once()], ev1)]; let r = run(a, 1); let _ = std::fs::remove_file(std::env::temp_dir().join(f)); assert_eq!(r.g.strings, ["a=b\\c", "6.5", "9", "5"]);
}
#[test] fn drawing_ink_and_layers() {
    let mut a = App::default(); a.frames[0].back = [10, 20, 30]; let b = a.new_object("quickback"); { let d = a.object_mut(b).unwrap(); d.props.insert("color".into(), PVal::C([100, 100, 100])); d.ink = Ink::Add; } put(&mut a, b, 5.0, 5.0); let mut r = run(a, 1); r.draw(); assert_eq!((r.canvas.get(0, 0), r.canvas.get(6, 6)), ([10, 20, 30], [110, 120, 130]));
}
#[test] fn all_movements_stay_finite() {
    std::thread::scope(|s| for (k, _) in catalog::MOVEMENTS { s.spawn(move || { let mut a = App::default(); let o = a.new_object("active"); let mut m = Movement::new(k); m.path = vec![PathNode { dx: 50.0, ..Default::default() }, PathNode { dy: 30.0, ..Default::default() }]; m.p.insert("loop".into(), 1.0); a.object_mut(o).unwrap().movements = vec![m]; put(&mut a, o, 300.0, 200.0); let ph = a.new_object("physics"); put(&mut a, ph, 0.0, 0.0); let mut r = run(a, 0); let mut i = inp(); i.down.insert("Right".into()); i.down.insert("Up".into()); i.mx = 400.0; i.my = 100.0; r.tick(16.0, i.clone()); let early = (r.insts[0].x, r.insts[0].y); for _ in 0..300 { r.tick(16.0, i.clone()); } let t = &r.insts[0]; assert!(t.x.is_finite() && t.y.is_finite(), "{k}"); if !matches!(k, "static" | "drag" | "ph_static" | "spaceship" | "ph_ship") { if matches!(k, "present" | "inout") { assert!(early.0 < 0.0 && (t.x, t.y) == (300.0, 200.0), "{k}: {early:?}"); } else { assert!((t.x, t.y) != (300.0, 200.0), "{k} does not move"); } } }); });
}

#[test] fn demo_plays_to_the_end() {
    let mut r = Rt::new(boosterclick::demo::demo(), std::env::temp_dir(), 0, true); assert!(r.errors().is_empty(), "{:?}", r.errors()); let fly = r.app.find_name("Firefly").unwrap(); let moth = r.app.find_name("Moth").unwrap(); let hero = r.app.find_name("Lamplighter").unwrap();
    for _ in 0..300 { r.tick(16.0, inp()); r.draw(); for i in r.all_of(moth) { let t = &r.insts[i]; assert!((0.0..=640.0).contains(&t.x) && (0.0..=480.0).contains(&t.y), "moth outside: {} {}", t.x, t.y); } } assert!(r.unhandled.is_empty()); let start = r.g.score[0];
    let mut n = 0; while r.frame_no == 0 && n < 400 { let f = r.all_of(fly); if let Some(f) = f.first() { let p = (r.insts[*f].x, r.insts[*f].y); let h = r.all_of(hero)[0]; r.insts[h].x = p.0; r.insts[h].y = p.1; r.g.lives[0] = 3; } r.tick(16.0, inp()); n += 1; } assert_eq!(r.frame_no, 1); assert_eq!(r.g.score[0], 70, "start {start}"); for _ in 0..60 { r.tick(16.0, inp()); } let m = r.insts.iter().find(|i| i.alive).unwrap(); assert!(m.ext.text.contains("70 points"), "{}", m.ext.text);
}
#[test] fn network_messages_arrive() { let mut h = net::Net::host(0).unwrap(); let mut c = net::Net::join("127.0.0.1".into(), h.port()); let mut got = vec![]; for i in 0..400 { for e in h.poll() { if let net::Ev::Msg(_, t) = e { got.push(t); } } for e in c.poll() { if let net::Ev::Open = e { c.send(None, "hello\nñ"); } } if !got.is_empty() || i == 399 { break; } std::thread::sleep(std::time::Duration::from_millis(5)); } assert_eq!(got, ["hello\nñ"]); }


fn click(x: f64, y: f64) -> Input { Input { mx: x, my: y, clicks: vec![(0, false)], ..inp() } }
fn key(k: &str) -> Input { Input { pressed: vec![k.into()], ..inp() } }
fn s(t: &str) -> Param { e(&format!("\"{t}\"")) }

#[test] fn popup_window_pauses_and_answers_buttons() {
    let mut a = App::default(); let w = a.new_object("popwin"); put(&mut a, w, 0.0, 0.0);
    a.frames[0].events = vec![
        ev(vec![always()], vec![add(0, "1")]),
        ev(vec![it(SYS_STORY, "start", vec![])], vec![it(w, "open", vec![])]),
        ev(vec![it(w, "buttonn", vec![e("2")])], vec![set(1, "0")]),
    ];
    let name = a.object(w).unwrap().name.clone(); if let Line::Event(x) = &mut a.frames[0].events[2] { x.acts = vec![set(1, &format!("PopButton(\"{name}\")"))]; }
    let mut r = run(a, 10); let frozen = gv(&r, 0); r.tick(16.0, inp()); assert_eq!(gv(&r, 0), frozen, "the window pauses the game");
    r.draw(); r.tick(16.0, key("Escape")); assert_eq!(gv(&r, 1), Val::I(2), "Escape presses the last button");
    r.tick(16.0, inp()); assert_ne!(gv(&r, 0), frozen, "the game resumes after closing");
}

#[test] fn popup_button_answers_to_the_mouse() {
    let mut a = App::default(); let w = a.new_object("popwin"); put(&mut a, w, 0.0, 0.0);
    a.object_mut(w).unwrap().props.insert("start".into(), PVal::B(true)); a.object_mut(w).unwrap().props.insert("buttons".into(), PVal::L(vec!["Done".into()]));
    a.frames[0].events = vec![ev(vec![it(w, "button", vec![])], vec![add(0, "1")])];
    let mut r = run(a, 2); r.draw(); let (cw, ch) = (r.canvas.w, r.canvas.h);
    // Looks for the button by scanning the window from bottom to top.
    let mut y = ch - 4; while y > 0 && gv(&r, 0) == Val::I(0) { for x in (0..cw).step_by(40) { r.tick(1.0, click(x as f64, y as f64)); if gv(&r, 0) != Val::I(0) { break; } } y -= 12; }
    assert_eq!(gv(&r, 0), Val::I(1));
}

#[test] fn dialogue_types_advances_and_finishes() {
    let mut a = App::default(); let d = a.new_object("dialogue"); put(&mut a, d, 0.0, 0.0);
    a.object_mut(d).unwrap().props.insert("lines".into(), PVal::L(vec!["Ana: Hello".into(), "Ben: Bye".into()]));
    a.frames[0].events = vec![
        ev(vec![it(SYS_STORY, "start", vec![])], vec![it(d, "startdialog", vec![])]),
        ev(vec![it(d, "lineshown", vec![])], vec![add(0, "1")]),
        ev(vec![it(d, "finished", vec![])], vec![add(1, "1")]),
    ];
    let mut r = run(a, 60); assert_eq!(gv(&r, 0), Val::I(1), "first line typed");
    r.draw(); r.tick(16.0, key("Space")); for _ in 0..60 { r.tick(16.0, inp()); } assert_eq!(gv(&r, 0), Val::I(2));
    r.tick(16.0, key("Enter")); assert_eq!(gv(&r, 1), Val::I(1), "finished");
}

#[test] fn inventory_counts_saves_and_loads() {
    let mut a = App::default(); let v = a.new_object("inventory"); put(&mut a, v, 0.0, 0.0); let n = a.object(v).unwrap().name.clone();
    let file = format!("inv-{}.json", std::process::id());
    a.frames[0].events = vec![ev(vec![it(SYS_STORY, "start", vec![])], vec![
        it(v, "add", vec![s("wood"), e("5")]), it(v, "remove", vec![s("wood"), e("2")]), it(v, "add", vec![s("gold"), e("1")]),
        it(v, "save", vec![s(&file)]), it(v, "clear", vec![]), set(0, &format!("ItemCount(\"{n}\")")), it(v, "load", vec![s(&file)]),
        set(1, &format!("ItemQty(\"{n}\",\"wood\")")), set(2, &format!("ItemName$(\"{n}\",2)")),
    ])];
    let r = run(a, 2); assert_eq!(gv(&r, 0), Val::I(0)); assert_eq!(gv(&r, 1), Val::I(3)); assert_eq!(gv(&r, 2), Val::from("wood"));
    let _ = std::fs::remove_file(std::env::temp_dir().join(file));
}

#[test] fn wallpaper_and_screen_effects() {
    let mut a = App::default(); let w = a.new_object("wallpaper"); put(&mut a, w, 0.0, 0.0);
    a.frames[0].events = vec![
        ev(vec![it(SYS_STORY, "start", vec![])], vec![it(w, "setcolor", vec![e("RGB(10,20,30)")]), it(SYS_SPECIAL, "tint", vec![e("RGB(255,0,0)"), e("255")]), it(SYS_SPECIAL, "toast", vec![s("Saved"), e("100")])]),
        ev(vec![it(w, "done", vec![])], vec![add(0, "1")]),
    ];
    let mut r = run(a, 1); assert!(r.wall.applied.is_some()); assert_eq!(gv(&r, 0), Val::I(1)); assert_eq!(r.toasts.len(), 1);
    r.draw(); assert_eq!(r.canvas.get(1, r.canvas.h - 1), [255, 0, 0]);
    for _ in 0..20 { r.tick(16.0, inp()); } assert!(r.toasts.is_empty(), "the toast goes away by itself");
}

#[test] fn scene_background_image() {
    let file = std::env::temp_dir().join(format!("background-{}.png", std::process::id()));
    Image::filled(4, 4, [0, 200, 0, 255]).save_png(&file).unwrap();
    let mut a = App::default();
    a.frames[0].events = vec![ev(vec![it(SYS_STORY, "start", vec![])], vec![it(SYS_SPECIAL, "setbackimg", vec![s(&file.display().to_string()), Param::Choice(0)])])];
    let mut r = run(a, 1); r.draw(); assert_eq!(r.canvas.get(100, 100), [0, 200, 0]); let _ = std::fs::remove_file(file);
}

#[test] fn new_text_functions() {
    let mut a = App::default();
    let cases = [("PadLeft$(\"7\",3,\"0\")", "007"), ("Capitalize$(\"hello world\")", "Hello World"), ("FormatTime$(65000)", "01:05"), ("Thousands$(-1234567)", "-1.234.567"), ("Str$(Wrap(370,0,360))", "10"), ("Str$(Approach(0,10,3))", "3"), ("Str$(Percent(1,4))", "25")];
    a.frames[0].events = vec![ev(vec![it(SYS_STORY, "start", vec![])], cases.iter().enumerate().map(|(i, c)| set(i as i32, c.0)).collect())];
    let r = run(a, 1); for (i, c) in cases.iter().enumerate() { assert_eq!(gv(&r, i).s(), c.1, "{}", c.0); }
}

#[test] fn spanish_projects_are_migrated() {
    let mut a = App::default(); let o = a.new_object("active"); put(&mut a, o, 1.0, 2.0); a.qualifier_names.insert(1, "Malos".into());
    { let d = a.object_mut(o).unwrap(); d.anims[1].name = "Caminando".into(); d.shader = "gris".into(); }
    a.frames[0].events = vec![ev(vec![once()], vec![set(0, "Score(\"Jugador 1\")+Count(\"Grupo.Enemigos\")+Count(\"Grupo.Malos\")+Len(\"Grupo.Armas\")")])];
    let p = std::env::temp_dir().join(format!("bclick-old-{}.bclick", std::process::id())); a.save(&p).unwrap(); let c = App::load(&p).unwrap(); std::fs::remove_file(&p).unwrap();
    let d = c.object(o).unwrap(); assert_eq!((d.anims[1].name.as_str(), d.shader.as_str()), ("Walking", "gray"));
    let Line::Event(x) = &c.frames[0].events[0] else { panic!() }; assert_eq!(x.acts[0].p[1], e("Score(\"Player 1\")+Count(\"Group.Enemies\")+Count(\"Group.Malos\")+Len(\"Grupo.Armas\")"));
}
#[test] fn data_extensions_work_and_stay_inside_their_rules() {
    let dir = std::env::temp_dir().join(format!("bclick-data-{}", std::process::id())); let _ = std::fs::remove_dir_all(&dir); std::fs::create_dir_all(dir.join("in/sub")).unwrap(); std::fs::write(dir.join("in/sub/a.txt"), "hello").unwrap();
    let mut a = App::default(); a.gstrings = (0..6).map(|i| (format!("s{i}"), String::new())).collect();
    let stack = a.new_object("stack"); let table = a.new_object("table"); let dict = a.new_object("dictionary"); let zip = a.new_object("archive"); let pdf = a.new_object("pdfdoc"); let link = a.new_object("opener"); let sch = a.new_object("scheduler");
    for o in [stack, table, dict, zip, pdf, link, sch] { put(&mut a, o, 10.0, 10.0); }
    let (ns, nt, nd) = (a.obj_name(stack), a.obj_name(table), a.obj_name(dict)); let gs = |i: i32, x: String| it(SYS_SPECIAL, "setgsi", vec![e(&i.to_string()), e(&x)]);
    a.frames[0].events = vec![ev(vec![once()], vec![
        it(stack, "p_push", vec![s("one")]), it(stack, "p_push", vec![s("two")]), it(stack, "p_pop", vec![]),
        it(table, "p_addrow", vec![s("name,3")]), it(table, "p_setcell", vec![e("2"), e("2"), s("x,y")]), it(table, "p_save", vec![s("t.csv")]), it(table, "p_clear", vec![]), it(table, "p_load", vec![s("t.csv")]),
        it(dict, "p_setkey", vec![s("lives"), e("3")]), it(dict, "p_save", vec![s("d.json")]), it(dict, "p_clear", vec![]), it(dict, "p_load", vec![s("d.json")]),
        it(zip, "p_zip", vec![s("in"), s("o.zip")]), it(zip, "p_unzip", vec![s("o.zip"), s("out")]),
        it(pdf, "p_line", vec![s("first (line)")]), it(pdf, "p_save", vec![s("r.pdf")]),
        it(link, "p_web", vec![s("file:///etc/passwd")]), it(link, "p_web", vec![s("https://example.com/")]),
        it(sch, "p_after", vec![s("boom"), e("100")]),
    ]), ev(vec![once()], vec![gs(0, format!("Popped$(\"{ns}\")+StackTop$(\"{ns}\")")), gs(1, format!("Cell$(\"{nt}\",2,2)+Cell$(\"{nt}\",1,1)")), gs(2, format!("DictGet$(\"{nd}\",\"lives\")"))]), ev(vec![it(sch, "p_fired", vec![])], vec![gs(3, "\"rang\"".into())])];
    let mut r = Rt::new(a, dir.clone(), 0, true); assert!(r.errors().is_empty(), "{:?}", r.errors()); for _ in 0..20 { r.tick(16.0, inp()); }
    let g: Vec<String> = (0..4).map(|i| r.g.strings.get(i).cloned().unwrap_or_default()).collect(); assert_eq!(g, ["twoone", "x,yname", "3", "rang"], "{:?}", r.log);
    assert_eq!(std::fs::read_to_string(dir.join("out/sub/a.txt")).unwrap(), "hello"); assert!(std::fs::read(dir.join("r.pdf")).unwrap().starts_with(b"%PDF-1.4"));
    assert_eq!(r.effects, ["open https://example.com/"]); let _ = std::fs::remove_dir_all(dir);
}
#[test] fn popups_outside_the_game_answer_their_events() {
    let mut a = App::default(); a.gvalues = vec![("a".into(), 0.0), ("b".into(), 0.0)]; let p = a.new_object("popwin"); put(&mut a, p, 0.0, 0.0);
    a.frames[0].events = vec![ev(vec![once()], vec![it(p, "setmode", vec![Param::Choice(1)]), it(p, "open", vec![])]), ev(vec![it(p, "buttonn", vec![e("2")])], vec![add(0, "1")]), ev(vec![it(p, "closed", vec![])], vec![add(1, "1")]), ev(vec![always()], vec![])];
    let mut r = run(a, 2); let w = r.popup_windows(); assert_eq!(w.len(), 1); assert_eq!(w[0].buttons, ["OK", "Cancel"]);
    r.popup_answer(w[0].inst, Some(1)); r.tick(16.0, inp()); assert_eq!((gv(&r, 0), gv(&r, 1)), (Val::I(1), Val::I(1))); assert!(r.popup_windows().is_empty());
}
#[test] fn joints_particles_and_terrain() {
    use boosterclick::three::{Part3, TERRAIN};
    let mut a = App::default(); a.frames.clear(); a.add_frame3();
    let (hook, ball, fx) = (a.new_object("part3"), a.new_object("part3"), a.new_object("particles3"));
    let f = &mut a.frames[0]; let base = Part3::default(); f.parts.retain(|p| p.uid == 1); f.parts[0].shape = TERRAIN; f.parts[0].size = [40.0, 4.0, 40.0];
    f.parts.push(Part3 { uid: 2, obj: hook, pos: [0.0, 20.0, 0.0], ..base.clone() });
    f.parts.push(Part3 { uid: 3, obj: ball, pos: [0.0, 17.0, 0.0], size: [1.0; 3], anchored: false, ..base.clone() });
    f.parts.push(Part3 { uid: 4, obj: fx, pos: [5.0, 5.0, 5.0], ..base });
    f.events = vec![ev(vec![once()], vec![it(ball, "jrope3", vec![Param::Obj(hook), e("5")])])];
    let r = run(a, 240); let s = r.scene3().unwrap();
    // The ball stays hanging at rope length instead of falling to the ground.
    let b = s.draws.iter().find(|d| d.size.x == 1.0 && d.size.y == 1.0).unwrap(); assert!((b.pos.y - 15.0).abs() < 0.5, "{}", b.pos);
    assert!(s.draws.iter().any(|d| d.shape == 2), "rope is drawn");
    assert!(s.draws.iter().filter(|d| d.material == 5).count() > 20, "particles");
    assert!(s.draws[0].mesh.as_ref().is_some_and(|m| m.len() == 48 * 48 * 48));
}
#[test] fn joints_hold_objects_together() {
    let mut a = App::default(); let j = a.new_object("joint2d"); let (hook, ball, moon) = (a.new_object("active"), a.new_object("active"), a.new_object("active"));
    put(&mut a, j, 0.0, 0.0); put(&mut a, hook, 200.0, 50.0); put(&mut a, ball, 200.0, 90.0); put(&mut a, moon, 260.0, 50.0);
    let phys = a.new_object("physics"); put(&mut a, phys, 0.0, 0.0);
    a.object_mut(ball).unwrap().movements = vec![Movement::new("ph_body")];
    a.frames[0].events = vec![ev(vec![once()], vec![it(j, "p_rope", vec![Param::Obj(ball), Param::Obj(hook), e("80")]), it(j, "p_motor", vec![Param::Obj(moon), Param::Obj(hook), e("90")])])];
    let r = run(a, 300); let at = |o| { let t = r.insts.iter().find(|t| t.alive && t.obj == o).unwrap(); (t.x, t.y) }; let (h, b, m) = (at(hook), at(ball), at(moon));
    let rope = (b.0 - h.0).hypot(b.1 - h.1); assert!((rope - 80.0).abs() < 3.0, "{rope}"); assert!(((m.0 - h.0).hypot(m.1 - h.1) - 60.0).abs() < 1e-6, "{m:?}");
}
#[test] fn database_lua_midi_pdf_and_controls() {
    let dir = std::env::temp_dir().join(format!("bclick-serv-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    // One track: a C for half a second.
    std::fs::write(dir.join("a.mid"), [b"MThd\0\0\0\x06\0\0\0\x01\x01\xe0MTrk\0\0\0\x0d".as_slice(), &[0, 0x90, 60, 100, 0x83, 0x60, 0x80, 60, 0, 0, 0xff, 0x2f, 0]].concat()).unwrap();
    assert!(boosterclick::runtime::services::midi_to_wav(&std::fs::read(dir.join("a.mid")).unwrap()).unwrap().len() > 22050);
    let mut a = App::default(); a.gstrings = (0..6).map(|i| (format!("s{i}"), String::new())).collect();
    let (db, lua, pdf, tabs, cal, grid) = (a.new_object("sqlite"), a.new_object("lua"), a.new_object("pdfdoc"), a.new_object("tabs"), a.new_object("calendar"), a.new_object("datagrid"));
    for o in [db, lua, pdf] { put(&mut a, o, 0.0, 0.0); } put(&mut a, tabs, 10.0, 10.0); put(&mut a, cal, 10.0, 60.0); put(&mut a, grid, 250.0, 60.0);
    let (nd, nl, np, ng) = (a.obj_name(db), a.obj_name(lua), a.obj_name(pdf), a.obj_name(grid)); let gs = |i: i32, x: String| it(SYS_SPECIAL, "setgsi", vec![e(&i.to_string()), e(&x)]);
    a.frames[0].events = vec![ev(vec![once()], vec![
        it(db, "p_open", vec![s(":memory:")]), it(db, "p_exec", vec![s("create table t(name text, n integer)")]), it(db, "p_bind", vec![s("o'neil")]), it(db, "p_exec", vec![s("insert into t values(?, 7)")]), it(db, "p_query", vec![s("select name, n from t")]),
        it(lua, "p_run", vec![s("function double(x) return x * 2 end total = 5")]), it(lua, "p_call", vec![s("double"), e("21")]),
        it(pdf, "p_line", vec![s("hello from a pdf")]), it(pdf, "p_save", vec![s("x.pdf")]), it(pdf, "p_clear", vec![]), it(pdf, "p_read", vec![s("x.pdf")]),
        it(cal, "p_setdate", vec![e("2026"), e("1"), e("31")]), it(cal, "p_next", vec![]), it(grid, "p_addrow", vec![s("ana,10")]), it(tabs, "p_select", vec![e("2")]),
    ]), ev(vec![once()], vec![gs(0, format!("Field$(\"{nd}\",1,1)+Field$(\"{nd}\",2,1)")), gs(1, format!("LuaResult$(\"{nl}\")+LuaGet$(\"{nl}\",\"total\")")), gs(2, format!("PdfLine$(\"{np}\",2)")), gs(3, format!("GridCell$(\"{ng}\",2,1)"))])];
    let mut r = Rt::new(a, dir.clone(), 0, true); assert!(r.errors().is_empty(), "{:?}", r.errors()); for _ in 0..3 { r.tick(16.0, inp()); }
    let g: Vec<String> = (0..4).map(|i| r.g.strings.get(i).cloned().unwrap_or_default()).collect(); assert_eq!(g, ["o'neil7", "425", "hello from a pdf", "10"], "{:?}", r.log);
    let ext = |r: &Rt, o| r.insts.iter().find(|t| t.alive && t.obj == o).unwrap().ext.idx; assert_eq!(ext(&r, cal), [2026, 2, 28]);
    // A click on the second column of the first row of the grid selects it.
    let mut i = inp(); i.mx = 250.0 + 200.0; i.my = 60.0 + 30.0; i.clicks = vec![(0, false)]; r.tick(16.0, i); assert_eq!(ext(&r, grid), [2, 1, 0]);
    // Scripts cannot reach files and cannot loop for ever.
    let mut a = App::default(); let lua = a.new_object("lua"); put(&mut a, lua, 0.0, 0.0);
    a.frames[0].events = vec![ev(vec![once()], vec![it(lua, "p_run", vec![s("os.execute('x')")]), it(lua, "p_run", vec![s("while true do end")])])];
    let r = run(a, 2); assert!(r.log.iter().any(|l| l.contains("os")) && r.log.iter().any(|l| l.contains("too long")), "{:?}", r.log);
    let _ = std::fs::remove_dir_all(dir);
}
