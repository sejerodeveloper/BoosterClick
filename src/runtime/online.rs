//! Extensions that work with the user's own accounts: Steam, payments, cloud databases, ads, any web API, and
//! video through FFmpeg.
use super::{events::{CItem, CP}, extras::style, *};
use serde_json::{json, Value};
use std::{io::Read, process::{Child, Command, Stdio}, sync::mpsc::{channel, sync_channel, Receiver}, time::Duration};

const LIMIT: u64 = 8 << 20;
const FPS: f64 = 24.0;

/// What a request brought back.
#[derive(Default)]
pub struct Reply { text: String, json: Value, items: Vec<String>, count: Option<usize>, image: Option<Image>, link: String, trig: Option<&'static str> }
#[derive(Default)]
pub struct State { reply: Reply, session: String }
struct Video { child: Child, frames: Receiver<Vec<u8>>, sound: Option<Receiver<Vec<u8>>>, frame: Option<Image>, due: f64, paused: bool, looped: bool, file: PathBuf }
impl Drop for Video { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
/// Keys, requests in progress and what they returned, by instance number.
#[derive(Default)]
pub struct Online { keys: Option<crate::keys::Keys>, jobs: Vec<(i32, Receiver<Result<Reply, String>>)>, states: HashMap<i32, State>, videos: HashMap<i32, Video> }

struct Request { method: &'static str, url: String, headers: Vec<(String, String)>, body: Option<(&'static str, String)> }
fn local(url: &str) -> bool { ["http://127.0.0.1", "http://localhost"].iter().any(|p| url.strip_prefix(p).is_some_and(|r| r.is_empty() || r.starts_with([':', '/']))) }
fn encode(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn form(f: &[(&str, &str)]) -> String { f.iter().map(|(k, v)| format!("{}={}", encode(k), encode(v))).collect::<Vec<_>>().join("&") }
/// A path of a web address: each part encoded, without ways to climb out of it.
fn route(p: &str) -> String { p.split('/').filter(|x| !x.is_empty() && *x != "." && *x != "..").map(encode).collect::<Vec<_>>().join("/") }
/// Sends a request and reads the answer. Redirects are not followed, so a key never goes to another server.
fn send(r: &Request) -> Result<String, String> {
    if !(r.url.starts_with("https://") || local(&r.url)) { return Err("The address must start with https://".into()); }
    let agent = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(30)).build();
    let mut q = agent.request(r.method, &r.url); for (k, v) in &r.headers { q = q.set(k, v); }
    let sent = match &r.body { Some((kind, body)) => q.set("Content-Type", kind).send_string(body), None => q.call() };
    let (status, response) = match sent { Ok(x) => (x.status(), x), Err(ureq::Error::Status(c, x)) => (c, x), Err(ureq::Error::Transport(t)) => return Err(format!("Cannot reach the server: {}", t.kind())) };
    let mut text = String::new(); response.into_reader().take(LIMIT).read_to_string(&mut text).map_err(|e| e.to_string())?;
    if (200..300).contains(&status) { Ok(text) } else { Err(format!("The server answered {status}: {}", text.chars().take(300).collect::<String>())) }
}
fn reply(text: String) -> Reply { Reply { json: serde_json::from_str(&text).unwrap_or(Value::Null), text, ..Default::default() } }
fn plain(v: &Value) -> String { match v { Value::Null => String::new(), Value::String(s) => s.clone(), v => v.to_string() } }
/// A value inside an answer, as in "data.items.0.name".
fn field(v: &Value, path: &str) -> String { plain(path.split('.').filter(|x| !x.is_empty()).fold(v, |v, k| match k.parse::<usize>() { Ok(i) if v.is_array() => &v[i], _ => &v[k] })) }
fn list(v: &Value) -> Vec<String> { match v { Value::Array(a) => a.iter().take(10_000).map(plain).collect(), Value::Object(o) => o.values().take(10_000).map(plain).collect(), _ => vec![] } }
fn cents(price: f64) -> Result<i64, String> { if price > 0.0 && price < 1e9 { Ok((price * 100.0).round() as i64) } else { Err("The price must be more than zero".into()) } }

/// Starts FFmpeg decoding a file to raw frames of the given size, and its sound to a WAV.
fn play(ffmpeg: &str, file: &std::path::Path, w: u32, h: u32, sound: bool) -> Result<(Child, Receiver<Vec<u8>>, Option<Receiver<Vec<u8>>>), String> {
    let ff = || { let mut c = Command::new(ffmpeg); c.args(["-nostdin", "-loglevel", "error", "-protocol_whitelist", "file,pipe", "-i"]).arg(file).stdin(Stdio::null()).stderr(Stdio::null()); #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } c };
    let mut child = ff().args(["-an", "-vf", &format!("scale={w}:{h},fps={FPS}"), "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"]).stdout(Stdio::piped()).spawn().map_err(|e| format!("FFmpeg could not start (install it or set its path in Tools > API keys): {e}"))?;
    let mut out = child.stdout.take().ok_or("No video")?; let (tx, frames) = sync_channel(4);
    std::thread::spawn(move || loop { let mut b = vec![0; (w * h * 4) as usize]; if out.read_exact(&mut b).is_err() || tx.send(b).is_err() { break; } });
    let audio = sound.then(|| { let (tx, rx) = channel(); let mut c = ff(); c.args(["-vn", "-ac", "2", "-ar", "22050", "-t", "900", "-f", "wav", "pipe:1"]).stdout(Stdio::piped()); std::thread::spawn(move || { if let Ok(o) = c.output() { if o.stdout.len() > 100 { let _ = tx.send(o.stdout); } } }); rx });
    Ok((child, frames, audio))
}

impl Rt {
    /// A setting of the user's: what an event gave, or what is saved on this computer.
    fn key(&mut self, name: &str) -> Result<String, String> {
        let headless = self.headless; let keys = self.services.online.keys.get_or_insert_with(|| if headless { Default::default() } else { crate::keys::load() });
        keys.get(name).cloned().ok_or_else(|| { let what = crate::keys::FIELDS.iter().find(|f| f.0 == name).map_or(name, |f| f.1); format!("Missing: {what}. Add it in Tools > API keys, or in boosterclick-keys.json next to the game") })
    }
    /// Runs requests on another thread; the object hears about it when they finish.
    fn ask(&mut self, i: usize, url: &str, work: impl FnOnce() -> Result<Reply, String> + Send + 'static) {
        // Tests run without a window: they only talk to this computer.
        if self.headless && !local(url) { self.effects.push(format!("request {url}")); return; }
        if self.services.online.jobs.len() >= 8 { return self.served(i, Err("Too many requests at once".into())); }
        let (tx, rx) = channel(); std::thread::spawn(move || { let _ = tx.send(work()); }); self.services.online.jobs.push((self.insts[i].fixed, rx));
    }
    fn simple(&mut self, i: usize, r: Request, then: impl FnOnce(&mut Reply) + Send + 'static) { let url = r.url.clone(); self.ask(i, &url, move || { let mut a = reply(send(&r)?); then(&mut a); Ok(a) }); }

    pub(crate) fn update_online(&mut self) {
        let mut done = vec![]; self.services.online.jobs.retain(|(id, r)| match r.try_recv() { Ok(x) => { done.push((*id, x)); false } Err(std::sync::mpsc::TryRecvError::Empty) => true, Err(_) => false });
        for (id, r) in done {
            let Some(i) = self.insts.iter().position(|t| t.alive && t.fixed == id) else { continue };
            match r {
                Ok(a) => { let trig = a.trig; let state = self.services.online.states.entry(id).or_default(); if let Some(s) = a.json.get("id").and_then(Value::as_str) { state.session = s.into(); } state.reply = a; self.served(i, Ok(())); if let Some(t) = trig { self.fire_inst(i, t, Val::I(0)); } }
                Err(e) => self.served(i, Err(e)),
            }
        }
        self.update_video();
        // Clicks on an ad open its link.
        let click = self.input.clicks.iter().any(|c| c.0 == 0); if !click { return; }
        for i in (0..self.insts.len()).rev() {
            let t = &self.insts[i]; if !t.alive || t.dying || !t.visible || t.kind.id != "ads" { continue; }
            let d = self.def(i); let o = self.origin(t.layer, i); let (x, y) = (self.input.mx + o.0 - t.x, self.input.my + o.1 - t.y);
            let Some(link) = self.services.online.states.get(&t.fixed).filter(|s| s.reply.image.is_some()).map(|s| s.reply.link.clone()) else { continue };
            if x < 0.0 || y < 0.0 || x >= d.num("w") || y >= d.num("h") { continue; }
            self.open_link(&link); self.fire_inst(i, "ad_clicked", Val::I(0)); self.input.clicks.retain(|c| c.0 != 0); break;
        }
    }
    /// Only web pages are opened: the address comes from a server.
    fn open_link(&mut self, link: &str) { if !(link.starts_with("https://") || link.starts_with("http://")) { return; } if self.headless { self.effects.push(format!("open {link}")); } else if let Err(e) = super::os::open(link) { self.log.push(e); } }

    fn update_video(&mut self) {
        let ids: Vec<i32> = self.services.online.videos.keys().copied().collect();
        for id in ids {
            let Some(i) = self.insts.iter().position(|t| t.alive && !t.dying && t.fixed == id) else { self.services.online.videos.remove(&id); self.sound.stop(video_channel(id)); continue };
            let d = self.def(i); let (w, h) = video_size(&d); let dt = self.dt; let Some(v) = self.services.online.videos.get_mut(&id) else { continue };
            if let Some(wav) = v.sound.as_ref().and_then(|r| r.try_recv().ok()) { v.sound = None; let _ = self.sound.play(&format!("video{id}"), std::sync::Arc::new(wav), video_channel(id), 1); }
            if v.paused { continue; }
            v.due += dt; let mut ended = false;
            // The first frame is shown as soon as it arrives.
            while v.due >= 1000.0 / FPS || v.frame.is_none() {
                match v.frames.try_recv() { Ok(px) => { v.frame = Some(Image { w, h, px, ..Image::new(1, 1) }); v.due = (v.due - 1000.0 / FPS).max(0.0); } Err(std::sync::mpsc::TryRecvError::Empty) => { v.due = v.due.min(1000.0 / FPS); break; } Err(_) => { ended = true; break; } }
            }
            if ended {
                let (looped, file, had) = (v.looped, v.file.clone(), v.frame.is_some()); self.services.online.videos.remove(&id);
                if !had { self.served(i, Err("This video could not be played".into())); } else { self.fire_inst(i, "v_end", Val::I(0)); if looped && self.insts[i].alive { self.start_video(i, file, true); } }
            }
        }
    }
    fn start_video(&mut self, i: usize, file: PathBuf, looped: bool) {
        let id = self.insts[i].fixed; let d = self.def(i); let (w, h) = video_size(&d); self.services.online.videos.remove(&id); self.sound.stop(video_channel(id));
        if !file.is_file() { return self.served(i, Err("Missing video file".into())); }
        let ffmpeg = self.key("ffmpeg.path").unwrap_or_else(|_| "ffmpeg".into());
        match play(&ffmpeg, &file, w, h, d.flag("sound") && !self.headless) {
            Ok((child, frames, sound)) => { self.services.online.videos.insert(id, Video { child, frames, sound, frame: None, due: 0.0, paused: false, looped, file }); }
            Err(e) => self.served(i, Err(e)),
        }
    }

    pub(crate) fn draw_online(&mut self) {
        for i in 0..self.insts.len() {
            let t = &self.insts[i]; if !t.alive || t.dying || !t.visible || !matches!(t.kind.id, "ads" | "video") { continue; }
            let d = self.def(i); let o = self.origin(t.layer, i); let (x, y) = (t.x - o.0, t.y - o.1); let id = t.fixed;
            if t.kind.id == "video" {
                let (w, h) = video_size(&d);
                match self.services.online.videos.get(&id).and_then(|v| v.frame.as_ref()) { Some(f) => self.canvas.image(f, x, y, 1.0, 1.0, 0.0, false, &Default::default()), None => self.panel((x, y, w as f64, h as f64), [15, 15, 20], 255, None) }
            } else {
                let (w, h) = (d.num("w").max(16.0), d.num("h").max(16.0)); let Some(s) = self.services.online.states.get(&id) else { continue }; let Some(im) = &s.reply.image else { continue };
                self.canvas.image(im, x, y, w / im.w as f64, h / im.h as f64, 0.0, true, &Default::default());
                let title = field(&s.reply.json, "title"); self.panel((x, y + h - 18.0, w, 18.0), [0, 0, 0], 150, None); self.label(&format!("Ad · {title}"), (x + 4.0, y + h - 18.0, w - 8.0, 18.0), &style(12.0, [255; 3], false, 0, 1));
            }
        }
    }

    pub(crate) fn act_online(&mut self, i: usize, kid: &str, a: &CItem) -> bool {
        if !matches!(kid, "steam" | "mercadopago" | "stripe" | "supabase" | "firebase" | "ads" | "webapi" | "video") { return false; }
        let p = &a.p; let id = a.id.as_str(); let key = self.insts[i].fixed;
        match (kid, id) {
            ("video", "v_play" | "v_loop") => { let f = self.st(p, 0); let path = self.path(&f); self.start_video(i, path, id == "v_loop"); }
            ("video", "v_pause") => if let Some(v) = self.services.online.videos.get_mut(&key) { v.paused = !v.paused; if v.paused { self.sound.stop(video_channel(key)); } },
            ("video", "v_stop") => { self.services.online.videos.remove(&key); self.sound.stop(video_channel(key)); }
            ("ads", "ad_hide") => { self.services.online.states.remove(&key); }
            ("mercadopago" | "stripe", "pay_open") => { let link = self.services.online.states.get(&key).map_or_else(String::new, |s| s.reply.link.clone()); if link.is_empty() { self.served(i, Err("Create a payment first".into())); } else { self.open_link(&link); } }
            (_, "ol_key") => { let (name, value) = (kid_key(kid), self.st(p, 0)); self.key(name).ok(); if let Some(k) = &mut self.services.online.keys { k.insert(name.into(), value); } }
            _ => { let r = self.request_for(i, kid, id, p); if let Err(e) = r { self.served(i, Err(e)); } }
        }
        true
    }
    /// Builds and sends the request behind an action.
    fn request_for(&mut self, i: usize, kid: &str, id: &str, p: &[CP]) -> Result<(), String> {
        let texts: Vec<String> = (0..p.len()).map(|k| self.st(p, k)).collect(); let t = |k: usize| texts.get(k).cloned().unwrap_or_default();
        let price = if id == "pay_create" { self.num(p, 1) } else { 0.0 };
        let d = self.def(i); let key = self.insts[i].fixed; let get = |url: String, headers: Vec<(String, String)>| Request { method: "GET", url, headers, body: None };
        let bearer = |k: &str| ("Authorization".to_string(), format!("Bearer {k}"));
        match (kid, id) {
            ("steam", _) => {
                const API: &str = "https://api.steampowered.com";
                if id == "st_players" { self.simple(i, get(format!("{API}/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={}", encode(&t(0))), vec![]), |a| a.count = a.json["response"]["player_count"].as_u64().map(|n| n as usize)); return Ok(()); }
                if id == "st_unlock" {
                    let k = self.key("steam.publisher")?; let body = form(&[("key", &k), ("steamid", &t(0)), ("appid", &t(1)), ("count", "1"), ("name[0]", &t(2)), ("value[0]", "1")]);
                    self.simple(i, Request { method: "POST", url: "https://partner.steam-api.com/ISteamUserStats/SetUserStatsForGame/v1/".into(), headers: vec![], body: Some(("application/x-www-form-urlencoded", body)) }, |_| {}); return Ok(());
                }
                let k = encode(&self.key("steam.key")?); let user = encode(&t(0));
                match id {
                    "st_profile" => self.simple(i, get(format!("{API}/ISteamUser/GetPlayerSummaries/v2/?key={k}&steamids={user}"), vec![]), |a| a.items = a.json["response"]["players"].as_array().into_iter().flatten().map(|x| plain(&x["personaname"])).collect()),
                    "st_achievements" => self.simple(i, get(format!("{API}/ISteamUserStats/GetPlayerAchievements/v1/?key={k}&steamid={user}&appid={}", encode(&t(1))), vec![]), |a| a.items = a.json["playerstats"]["achievements"].as_array().into_iter().flatten().filter(|x| x["achieved"] == 1).map(|x| plain(&x["apiname"])).collect()),
                    _ => self.simple(i, get(format!("{API}/IPlayerService/GetOwnedGames/v1/?key={k}&steamid={user}&include_appinfo=1"), vec![]), |a| a.items = a.json["response"]["games"].as_array().into_iter().flatten().map(|x| plain(&x["name"])).collect()),
                }
            }
            ("mercadopago", "pay_create") => {
                let k = self.key("mercadopago.token")?; cents(price)?;
                let body = json!({ "items": [{ "title": t(0), "quantity": 1, "unit_price": price, "currency_id": d.text("currency") }], "external_reference": t(2) }).to_string();
                self.simple(i, Request { method: "POST", url: "https://api.mercadopago.com/checkout/preferences".into(), headers: vec![bearer(&k)], body: Some(("application/json", body)) }, |a| a.link = field(&a.json, "init_point"));
            }
            ("mercadopago", "pay_check") => {
                let k = self.key("mercadopago.token")?;
                self.simple(i, get(format!("https://api.mercadopago.com/v1/payments/search?external_reference={}", encode(&t(0))), vec![bearer(&k)]), |a| if a.json["results"].as_array().is_some_and(|r| r.iter().any(|x| x["status"] == "approved")) { a.trig = Some("pay_done"); });
            }
            ("stripe", "pay_create") => {
                let k = self.key("stripe.key")?; let amount = cents(price)?.to_string(); let currency = d.text("currency").to_lowercase();
                let body = form(&[("mode", "payment"), ("success_url", &d.text("success")), ("line_items[0][quantity]", "1"), ("line_items[0][price_data][currency]", &currency), ("line_items[0][price_data][unit_amount]", &amount), ("line_items[0][price_data][product_data][name]", &t(0)), ("client_reference_id", &t(2))]);
                self.simple(i, Request { method: "POST", url: "https://api.stripe.com/v1/checkout/sessions".into(), headers: vec![bearer(&k)], body: Some(("application/x-www-form-urlencoded", body)) }, |a| a.link = field(&a.json, "url"));
            }
            ("stripe", "pay_check") => {
                let k = self.key("stripe.key")?; let session = match t(0) { s if s.is_empty() => self.services.online.states.get(&key).map_or_else(String::new, |s| s.session.clone()), s => s }; if session.is_empty() { return Err("Create a payment first".into()); }
                self.simple(i, get(format!("https://api.stripe.com/v1/checkout/sessions/{}", encode(&session)), vec![bearer(&k)]), |a| if a.json["payment_status"] == "paid" { a.trig = Some("pay_done"); });
            }
            ("supabase", _) => {
                let base = self.key("supabase.url")?; let k = self.key("supabase.key")?; let mut url = format!("{}/rest/v1/{}", base.trim_end_matches('/'), route(&t(0)));
                let headers = vec![("apikey".to_string(), k.clone()), bearer(&k), ("Prefer".to_string(), "return=representation".to_string())];
                let (method, query, body) = match id { "db_select" => ("GET", t(1), None), "db_insert" => ("POST", String::new(), Some(t(1))), "db_update" => ("PATCH", t(1), Some(t(2))), _ => ("DELETE", t(1), None) };
                if !query.is_empty() { url = format!("{url}?{query}"); }
                // Without a filter these would change the whole table.
                if matches!(method, "PATCH" | "DELETE") && query.is_empty() { return Err("A filter is needed, as in id=eq.5".into()); }
                self.simple(i, Request { method, url, headers, body: body.map(|b| ("application/json", b)) }, |a| { a.items = list(&a.json); a.count = Some(a.items.len()); });
            }
            ("firebase", _) => {
                let base = self.key("firebase.url")?; let mut url = format!("{}/{}.json", base.trim_end_matches('/'), route(&t(0))); if let Ok(k) = self.key("firebase.key") { url = format!("{url}?auth={}", encode(&k)); }
                let method = match id { "db_get" => "GET", "db_set" => "PUT", "db_push" => "POST", _ => "DELETE" }; let body = matches!(id, "db_set" | "db_push").then(|| ("application/json", t(1)));
                self.simple(i, Request { method, url, headers: vec![], body }, |a| a.items = list(&a.json));
            }
            ("webapi", _) => {
                let base = d.text("url"); if base.is_empty() { return Err("Set the base address of the API in the object".into()); }
                let url = format!("{}/{}", base.trim_end_matches('/'), t(0).trim_start_matches('/'));
                let mut headers = vec![]; let header = d.text("header"); if !header.is_empty() { let k = self.key("api.key")?; headers.push((header, format!("{}{k}", d.text("prefix")))); }
                let (method, body) = match id { "api_get" => ("GET", None), "api_post" => ("POST", Some(t(1))), "api_put" => ("PUT", Some(t(1))), _ => ("DELETE", None) };
                self.simple(i, Request { method, url, headers, body: body.map(|b| ("application/json", b)) }, |a| a.items = list(&a.json));
            }
            ("ads", "ad_load") => {
                let url = self.key("ads.url")?; let headers = self.key("ads.key").map(|k| vec![bearer(&k)]).unwrap_or_default(); let first = url.clone();
                self.ask(i, &first, move || {
                    let mut a = reply(send(&get(url, headers))?); let picture = field(&a.json, "image"); a.link = field(&a.json, "link");
                    if !(picture.starts_with("https://") || local(&picture)) { return Err("The ad has no picture with an https address".into()); }
                    let mut bytes = vec![]; ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build().get(&picture).call().map_err(|_| "The picture of the ad could not be downloaded")?.into_reader().take(LIMIT).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?; let mut limits = image::Limits::default(); limits.max_image_width = Some(4096); limits.max_image_height = Some(4096); reader.limits(limits);
                    let im = reader.decode().map_err(|e| e.to_string())?.to_rgba8(); a.image = Some(Image { w: im.width(), h: im.height(), px: im.into_raw(), ..Image::new(1, 1) }); a.trig = Some("ad_shown"); Ok(a)
                });
            }
            _ => return Err(format!("Unknown action {id}")),
        }
        Ok(())
    }

    pub(crate) fn test_online(&mut self, i: usize, c: &CItem) -> Option<bool> {
        let key = self.insts[i].fixed;
        Some(match c.id.as_str() {
            "ol_busy" => self.services.online.jobs.iter().any(|j| j.0 == key),
            "v_playing" => self.services.online.videos.get(&key).is_some_and(|v| !v.paused),
            _ => return None,
        })
    }
    pub(crate) fn expr_online(&mut self, i: usize, n: &str, a: &[Val]) -> Option<Val> {
        let s = self.services.online.states.get(&self.insts[i].fixed); let r = s.map(|s| &s.reply);
        Some(match n {
            "ApiResponse$" => Val::S(r.map_or_else(String::new, |r| r.text.clone())),
            "ApiField$" => Val::S(r.map_or_else(String::new, |r| field(&r.json, &a.first().map_or_else(String::new, |v| v.s())))),
            "ApiItem$" => Val::S(r.and_then(|r| r.items.get(usize::try_from(a.first()?.i() - 1).ok()?)).cloned().unwrap_or_default()),
            "ApiCount" => Val::I(r.map_or(0, |r| r.count.unwrap_or(r.items.len()) as i32)),
            "ApiLink$" => Val::S(r.map_or_else(String::new, |r| r.link.clone())),
            "ApiError$" => Val::S(self.insts[i].ext.err.clone()),
            _ => return None,
        })
    }
}
/// Which setting the "use this key" action of an object fills.
fn kid_key(kid: &str) -> &'static str { match kid { "steam" => "steam.key", "mercadopago" => "mercadopago.token", "stripe" => "stripe.key", "supabase" => "supabase.key", "firebase" => "firebase.key", "ads" => "ads.key", _ => "api.key" } }
fn video_size(d: &ObjectDef) -> (u32, u32) { (d.num("w").clamp(16.0, 1920.0) as u32, d.num("h").clamp(16.0, 1080.0) as u32) }
fn video_channel(id: i32) -> i32 { 24 + id.rem_euclid(7) }
