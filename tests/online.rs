//! The online extensions against a server on this computer, and video through FFmpeg when it is installed.
use boosterclick::{model::*, runtime::{Input, Rt}};
use std::{io::{Read, Write}, net::TcpListener, sync::mpsc, time::Duration};

fn it(obj: ObjId, id: &str, p: &[&str]) -> Item { Item { obj, id: id.into(), p: p.iter().map(|s| Param::Expr(format!("\"{}\"", s.replace('"', "\"\"")))).collect(), not: false } }
fn start(acts: Vec<Item>) -> Line { Line::Event(Event { conds: vec![Item { obj: SYS_SPECIAL, id: "once".into(), p: vec![], not: false }], acts, ..Default::default() }) }
fn app(kind: &str) -> (App, ObjId) { let mut a = App::default(); let o = a.new_object(kind); a.frames[0].instances.push(Instance { uid: 1, obj: o, x: 10.0, y: 10.0, layer: 0, angle: 0.0, sx: 1.0, sy: 1.0, locked: false }); (a, o) }
fn run(a: App, dir: std::path::PathBuf, done: impl Fn(&Rt) -> bool) -> Rt { let mut r = Rt::new(a, dir, 0, true); for _ in 0..500 { r.tick(16.0, Input::default()); r.draw(); if done(&r) { break; } std::thread::sleep(Duration::from_millis(10)); } r }
/// Answers one request and hands back what arrived.
fn serve(body: &'static str) -> (String, mpsc::Receiver<String>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap(); let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port()); let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || { let (mut s, _) = l.accept().unwrap(); s.set_read_timeout(Some(Duration::from_millis(300))).unwrap(); let mut got = Vec::new(); let mut b = [0; 4096]; while let Ok(n) = s.read(&mut b) { if n == 0 { break; } got.extend(&b[..n]); } let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()); let _ = tx.send(String::from_utf8_lossy(&got).into_owned()); });
    (url, rx)
}

#[test] fn web_api_sends_the_key_and_reads_the_answer() {
    let (url, got) = serve(r#"{"weather":{"city":"Rosario","list":[3,4]}}"#); let (mut a, o) = app("webapi"); a.object_mut(o).unwrap().props.insert("url".into(), PVal::S(url));
    a.frames[0].events = vec![start(vec![it(o, "ol_key", &["secret123"]), it(o, "api_get", &["now"])])];
    let mut r = run(a, std::env::temp_dir(), |r| !r.insts[0].ext.err.is_empty() || got.try_recv().is_ok());
    for _ in 0..20 { r.tick(16.0, Input::default()); std::thread::sleep(Duration::from_millis(5)); }
    assert!(r.insts[0].ext.err.is_empty(), "{}", r.insts[0].ext.err);
}
#[test] fn the_key_travels_in_the_header_and_cloud_changes_need_a_filter() {
    let (url, got) = serve("[]"); let (mut a, o) = app("webapi"); a.object_mut(o).unwrap().props.insert("url".into(), PVal::S(url));
    a.frames[0].events = vec![start(vec![it(o, "ol_key", &["secret123"]), it(o, "api_post", &["scores", "{\"a\":1}"])])];
    let _r = run(a, std::env::temp_dir(), |_| false);
    let sent = got.recv_timeout(Duration::from_secs(5)).unwrap(); assert!(sent.starts_with("POST /scores"), "{sent}"); assert!(sent.contains("Authorization: Bearer secret123"), "{sent}"); assert!(sent.ends_with("{\"a\":1}"), "{sent}");
    let (a, o) = app("supabase"); let mut a = a; a.frames[0].events = vec![start(vec![it(o, "db_delete", &["scores", ""])])];
    let r = run(a, std::env::temp_dir(), |r| !r.insts[0].ext.err.is_empty()); assert!(r.insts[0].ext.err.contains("Missing"), "{}", r.insts[0].ext.err);
}
#[test] fn without_keys_nothing_is_sent() {
    for (kind, act) in [("steam", "st_profile"), ("mercadopago", "pay_check"), ("stripe", "pay_check"), ("firebase", "db_get"), ("ads", "ad_load")] {
        let (mut a, o) = app(kind); a.frames[0].events = vec![start(vec![it(o, act, &["x"])])];
        let r = run(a, std::env::temp_dir(), |r| !r.insts[0].ext.err.is_empty()); assert!(r.insts[0].ext.err.contains("Missing"), "{kind}: {}", r.insts[0].ext.err); assert!(r.effects.is_empty(), "{:?}", r.effects);
    }
}
#[test] fn video_frames_reach_the_screen() {
    if std::process::Command::new("ffmpeg").arg("-version").output().is_err() { return; }
    let dir = std::env::temp_dir().join(format!("bclick-video-{}", std::process::id())); std::fs::create_dir_all(&dir).unwrap();
    let made = std::process::Command::new("ffmpeg").args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=red:s=64x48:d=1", "-pix_fmt", "yuv420p"]).arg(dir.join("red.mp4")).status().unwrap(); assert!(made.success());
    let (mut a, o) = app("video"); a.frames[0].events = vec![start(vec![it(o, "v_play", &["red.mp4"])])];
    let red = |r: &Rt| { let c = r.canvas.get(100, 60); c[0] > 200 && c[1] < 60 };
    let r = run(a, dir.clone(), red); assert!(red(&r), "{:?} {}", r.canvas.get(100, 60), r.insts[0].ext.err);
    std::fs::remove_dir_all(dir).ok();
}
