//! Original sample project: "Firefly Harvest".
use crate::{gfx, model::*};
fn e(s: &str) -> Param { Param::Expr(s.into()) }
fn it(obj: ObjId, id: &str, p: Vec<Param>) -> Item { Item { obj, id: id.into(), p, not: false } }
fn ev(conds: Vec<Item>, acts: Vec<Item>) -> Line { Line::Event(Event { conds, acts, ..Default::default() }) }
fn note(t: &str) -> Line { Line::Comment { text: t.into(), back: [255, 236, 190], fore: [70, 50, 20] } }
fn blob(n: u32, body: [u8; 4], glow: [u8; 4], eye: bool) -> Image { let mut i = Image::new(n, n); let f = n as f64; gfx::ellipse(&mut i, 0.0, 0.0, f, f, glow, None); gfx::ellipse(&mut i, f * 0.12, f * 0.12, f * 0.76, f * 0.76, body, None); if eye { for x in [0.36, 0.56] { gfx::ellipse(&mut i, f * x, f * 0.34, f * 0.12, f * 0.18, [20, 25, 40, 255], None); } } i.hot = (n as i32 / 2, n as i32 / 2); i.act = i.hot; i }
fn set_image(a: &mut App, o: ObjId, frames: Vec<Image>, speed: i32) { let ids: Vec<ImgId> = frames.into_iter().map(|i| a.add_image(i)).collect(); a.object_mut(o).unwrap().anims[0].dirs.insert(0, AnimDir { min_speed: speed, max_speed: speed, frames: ids, ..Default::default() }); }
pub fn demo() -> App {
    let mut a = App { name: "Firefly Harvest".into(), author: "BoosterClick".into(), ..Default::default() }; a.frames[0].name = "Night meadow".into(); a.frames[0].back = [16, 22, 44];
    let put = |a: &mut App, f: usize, o: ObjId, x: f64, y: f64| { let uid = a.frames[f].instances.iter().map(|i| i.uid + 1).max().unwrap_or(1); a.frames[f].instances.push(Instance { uid, obj: o, x, y, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); };
    let sky = a.new_object("quickback"); { let o = a.object_mut(sky).unwrap(); o.name = "Sky".into(); for (k, v) in [("w", PVal::N(640.0)), ("h", PVal::N(480.0)), ("fill", PVal::N(3.0)), ("color", PVal::C([18, 24, 58])), ("color2", PVal::C([46, 92, 96]))] { o.props.insert(k.into(), v); } }
    let hill = a.new_object("quickback"); { let o = a.object_mut(hill).unwrap(); o.name = "Hill".into(); for (k, v) in [("shape", PVal::N(1.0)), ("w", PVal::N(460.0)), ("h", PVal::N(160.0)), ("color", PVal::C([28, 60, 58]))] { o.props.insert(k.into(), v); } }
    let hero = a.new_object("active"); set_image(&mut a, hero, vec![blob(36, [240, 150, 90, 255], [120, 60, 50, 255], true)], 0); { let o = a.object_mut(hero).unwrap(); o.name = "Lamplighter".into(); let mut m = Movement::new("eight"); m.p.insert("speed".into(), 40.0); m.p.insert("accel".into(), 60.0); o.movements = vec![m]; }
    let fly = a.new_object("active"); set_image(&mut a, fly, vec![blob(16, [250, 240, 140, 255], [120, 130, 60, 255], false), blob(16, [255, 255, 220, 255], [190, 190, 90, 255], false)], 12); { let o = a.object_mut(fly).unwrap(); o.name = "Firefly".into(); o.qualifiers = vec![5]; let mut m = Movement::new("ellipse"); m.p.insert("rx".into(), 26.0); m.p.insert("ry".into(), 14.0); o.movements = vec![m]; }
    let moth = a.new_object("active"); set_image(&mut a, moth, vec![blob(30, [130, 90, 170, 255], [60, 40, 90, 255], true)], 0); { let o = a.object_mut(moth).unwrap(); o.name = "Moth".into(); o.qualifiers = vec![2]; let mut m = Movement::new("ball"); m.dirs = 0x11111111 << 2; m.p.insert("speed".into(), 22.0); o.movements = vec![m]; }
    let spark = a.new_object("particles"); { let o = a.object_mut(spark).unwrap(); o.name = "Sparks".into(); for (k, v) in [("rate", 0.0), ("spread", 360.0), ("plife", 500.0)] { o.props.insert(k.into(), PVal::N(v)); } o.props.insert("color".into(), PVal::C([255, 245, 170])); }
    let score = a.new_object("score"); { let o = a.object_mut(score).unwrap(); o.name = "Score".into(); o.props.insert("color".into(), PVal::C([250, 240, 190])); }
    let lives = a.new_object("lives"); let ic = a.add_image(blob(20, [240, 150, 90, 255], [120, 60, 50, 255], true)); { let o = a.object_mut(lives).unwrap(); o.name = "Lanterns".into(); o.props.insert("image".into(), PVal::I(ic)); }
    let help = a.new_object("string"); { let o = a.object_mut(help).unwrap(); o.name = "Help".into(); o.props.insert("paras".into(), PVal::L(vec!["Arrow keys: move. Collect the fireflies and avoid the moths.".into()])); o.props.insert("w".into(), PVal::N(600.0)); o.props.insert("color".into(), PVal::C([170, 200, 200])); }
    put(&mut a, 0, sky, 0.0, 0.0); put(&mut a, 0, hill, -60.0, 380.0); put(&mut a, 0, hill, 300.0, 400.0); for (x, y) in [(100.0, 110.0), (240.0, 90.0), (400.0, 130.0), (540.0, 200.0), (120.0, 330.0), (300.0, 380.0), (500.0, 350.0)] { put(&mut a, 0, fly, x, y); }
    put(&mut a, 0, moth, 80.0, 220.0); put(&mut a, 0, moth, 560.0, 100.0); put(&mut a, 0, hero, 320.0, 240.0); put(&mut a, 0, spark, 0.0, -50.0); put(&mut a, 0, score, 506.0, 10.0); put(&mut a, 0, lives, 12.0, 12.0); put(&mut a, 0, help, 20.0, 452.0);
    let edge = |o: ObjId, k: &str, c: Cmp, v: &str| it(o, k, vec![Param::Cmp(c, v.into())]); let or = it(SYS_SPECIAL, "or", vec![]);
    a.frames[0].events = vec![
        note("Collecting fireflies"), ev(vec![it(hero, "collide", vec![Param::Obj(fly)])], vec![it(spark, "setpos", vec![Param::Pos { rel: Some(fly), x: 0.0, y: 0.0, action_point: false, layer: 0 }]), it(spark, "burst", vec![e("30")]), it(fly, "destroy", vec![]), it(SYS_PLAYER1, "addscore", vec![e("10")])]),
        ev(vec![it(fly, "nomore", vec![]), it(SYS_SPECIAL, "oneact", vec![])], vec![it(SYS_STORY, "next", vec![])]),
        Line::Group(Group { title: "Moths".into(), active: true, open: true, password: String::new(), lines: vec![
            ev(vec![edge(moth, "x", Cmp::Lt, "16"), or.clone(), edge(moth, "x", Cmp::Gt, "FrameWidth()-16"), or.clone(), edge(moth, "y", Cmp::Lt, "16"), or, edge(moth, "y", Cmp::Gt, "FrameHeight()-16")], vec![it(moth, "setx", vec![e("Range(X(\"Moth\"),16,FrameWidth()-16)")]), it(moth, "sety", vec![e("Range(Y(\"Moth\"),16,FrameHeight()-16)")]), it(moth, "bounce", vec![])]),
            ev(vec![it(hero, "collide", vec![Param::Obj(moth)])], vec![it(SYS_PLAYER1, "sublives", vec![e("1")]), it(hero, "flash", vec![e("80")]), it(SYS_TIMER, "after", vec![e("\"calm\""), e("900")])]), ev(vec![it(SYS_TIMER, "event", vec![e("\"calm\"")])], vec![it(hero, "show", vec![])]),
        ] }),
        note("Boundaries and ending"), ev(vec![it(SYS_SPECIAL, "always", vec![])], vec![it(hero, "setx", vec![e("Range(X(\"Lamplighter\"),18,FrameWidth()-18)")]), it(hero, "sety", vec![e("Range(Y(\"Lamplighter\"),18,FrameHeight()-18)")])]), ev(vec![it(SYS_PLAYER1, "nolives", vec![])], vec![it(SYS_STORY, "goto", vec![Param::Choice(1)])]),
    ];
    let msg = a.new_object("string"); { let o = a.object_mut(msg).unwrap(); o.name = "Result".into(); for (k, v) in [("w", 600.0), ("h", 160.0), ("size", 30.0), ("halign", 1.0), ("valign", 1.0)] { o.props.insert(k.into(), PVal::N(v)); } o.props.insert("color".into(), PVal::C([250, 240, 190])); }
    a.frames.push(Frame { name: "Dawn".into(), back: [70, 60, 96], fade_in: Transition { kind: "fade".into(), ms: 600, color: [16, 22, 44] }, ..Default::default() }); put(&mut a, 1, msg, 20.0, 150.0);
    a.frames[1].events = vec![ev(vec![it(SYS_STORY, "start", vec![])], vec![it(msg, "settext", vec![e("\"You gathered \"+Str$(Score(\"Player 1\"))+\" points of light\"+NewLine$()+\"Press Space to play again\"")])]), ev(vec![it(SYS_INPUT, "keydown", vec![Param::Key("Space".into())])], vec![it(SYS_STORY, "restartapp", vec![])])]; a
}

/// Adds a 3D frame that shows off terrain, textures, ropes, particles, lights and imported models.
pub fn space3(a: &mut App) {
    use crate::three::{Part3, MODEL, TERRAIN};
    a.add_frame3();
    let named = |a: &mut App, kind: &str, name: &str| { let o = a.new_object(kind); let n = a.unique_name(name); a.rename_object(o, &n); (o, n) };
    let (hook, ball, sparks, crates, tree, trunk, gem, lamp) = (named(a, "part3", "Hook"), named(a, "part3", "Wrecking ball"), named(a, "particles3", "Sparks"), named(a, "part3", "Crate"), named(a, "part3", "Tree top"), named(a, "part3", "Trunk"), named(a, "part3", "Gem"), named(a, "light3", "Lamp"));
    let mut picture = Image::filled(32, 32, [172, 112, 62, 255]);
    for y in 0..32usize { for x in 0..32usize { if x < 3 || y < 3 || x > 28 || y > 28 || x.abs_diff(y) < 3 { let k = (y * 32 + x) * 4; picture.px[k..k + 4].copy_from_slice(&[116, 70, 38, 255]); } } }
    let wood = a.add_image(picture);
    let crystal = "v -1 0 0\nv 0 0 1\nv 1 0 0\nv 0 0 -1\nv 0 1.6 0\nv 0 -1.6 0\nf 1 2 5\nf 2 3 5\nf 3 4 5\nf 4 1 5\nf 2 1 6\nf 3 2 6\nf 4 3 6\nf 1 4 6\n";
    a.models.push(SoundData { name: "Crystal".into(), data: std::sync::Arc::new(crystal.as_bytes().to_vec()) });
    let model = a.models.len() as u32;
    let f = a.frames.last_mut().unwrap();
    let base = Part3::default();
    // The terrain takes the place of the flat floor.
    f.parts[0] = Part3 { shape: TERRAIN, size: [90.0, 5.0, 90.0], pos: [0.0, -2.6, 0.0], seed: 7, ..f.parts[0].clone() };
    f.parts[1].pos = [0.0, 1.6, 7.0];
    let mut uid = 2;
    let mut put = |(obj, name): &(ObjId, String), p: Part3| { uid += 1; f.parts.push(Part3 { uid, obj: *obj, name: name.clone(), ..p }); };
    put(&hook, Part3 { pos: [-6.0, 9.0, 0.0], size: [1.0; 3], color: [60, 60, 70], ..base.clone() });
    put(&ball, Part3 { pos: [-2.5, 9.0, 0.0], size: [1.8; 3], shape: 1, anchored: false, color: [200, 50, 60], ..base.clone() });
    put(&sparks, Part3 { pos: [6.0, 1.0, -2.0], size: [0.6; 3], shape: 1, material: 5, color: [255, 160, 50], ..base.clone() });
    for (x, y, z) in [(2.5, 1.0, 0.0), (4.6, 1.0, 0.4), (3.5, 3.0, 0.2)] { put(&crates, Part3 { pos: [x, y, z], size: [2.0; 3], texture: wood, tile: 2.0, ..base.clone() }); }
    for (x, z) in [(-11.0, -8.0), (-7.0, -12.0), (9.0, -10.0), (13.0, -3.0), (-13.0, 2.0)] {
        put(&trunk, Part3 { pos: [x, 1.5, z], size: [0.8, 4.0, 0.8], shape: 2, color: [110, 78, 50], ..base.clone() });
        put(&tree, Part3 { pos: [x, 4.8, z], size: [3.6, 4.2, 3.6], shape: 4, color: [52, 120, 70], ..base.clone() });
    }
    put(&gem, Part3 { pos: [0.0, 3.4, -4.0], size: [1.6, 2.6, 1.6], shape: MODEL, model, color: [70, 220, 235], material: 5, ..base.clone() });
    put(&lamp, Part3 { pos: [6.0, 3.0, -2.0], size: [0.4; 3], shape: 1, color: [255, 170, 80], ..base });
    let (swing, orb) = (ball.0, hook.0);
    f.events.push(ev(vec![it(SYS_SPECIAL, "once", vec![])], vec![it(swing, "jrope3", vec![Param::Obj(orb), e("5")])]));
    // The extensions of the 3D category: water, people, collectibles, a door and more.
    let add = |a: &mut App, kind: &str, name: &str, at: [f32; 3], props: &[(&str, PVal)], change: &dyn Fn(&mut Part3)| {
        let (o, n) = named(a, kind, name); for (k, v) in props { a.object_mut(o).unwrap().props.insert((*k).into(), v.clone()); }
        let parts = &mut a.frames.last_mut().unwrap().parts; let uid = parts.iter().map(|p| p.uid).max().unwrap_or(0) + 1; let mut p = Part3 { uid, obj: o, name: n, pos: at, ..crate::look::defaults(kind) }; change(&mut p); parts.push(p);
    };
    let n = PVal::N;
    add(a, "sky3", "Afternoon", [0.0, 12.0, 0.0], &[("hour", n(15.5)), ("clouds", n(0.55))], &|_| {});
    add(a, "water3", "Pond", [-9.0, -0.9, 9.0], &[], &|p| p.size = [9.0, 1.0, 8.0]);
    add(a, "npc3", "Knight", [-4.5, 1.2, 3.0], &[("look", n(4.0)), ("behaviour", n(0.0))], &|p| { p.color = [170, 40, 50]; p.rot = [0.0, 165.0, 0.0]; });
    add(a, "npc3", "Cat", [-2.2, 1.2, 4.5], &[("look", n(2.0)), ("behaviour", n(0.0))], &|p| { p.color = [235, 150, 60]; p.rot = [0.0, 180.0, 0.0]; p.size = [0.9, 1.7, 0.9]; });
    add(a, "npc3", "Alien", [3.0, 1.2, 4.5], &[("look", n(5.0)), ("behaviour", n(0.0))], &|p| { p.color = [90, 70, 170]; p.rot = [0.0, 180.0, 0.0]; });
    add(a, "npc3", "Person", [5.2, 1.2, 3.2], &[("look", n(1.0)), ("behaviour", n(0.0)), ("hat", n(3.0))], &|p| { p.color = [60, 150, 110]; p.rot = [0.0, 195.0, 0.0]; });
    for x in [-1.6, 0.0, 1.6] { add(a, "pickup3", "Coin", [x, 1.5, 1.5], &[], &|_| {}); }
    add(a, "door3", "Gate", [10.0, 2.0, 2.0], &[], &|p| p.rot = [0.0, 60.0, 0.0]);
    add(a, "jumppad3", "Pad", [7.5, 0.4, 7.0], &[], &|_| {});
    add(a, "teleport3", "Portal", [-6.5, 0.6, -3.0], &[], &|_| {});
    add(a, "label3", "Sign", [0.0, 6.0, -4.0], &[("text", PVal::S("Booster 3D".into()))], &|p| p.color = [255, 236, 150]);
}
