//! Databases, Lua scripts, MIDI music, file transfer, email, PDF text and the grid, tabs and calendar controls.
use super::{events::CItem, exprs::read_text, extras::style, *};
use chrono::{Datelike, NaiveDate};
use std::sync::{atomic::{AtomicU32, Ordering}, mpsc::Receiver, Arc};

const MAX_ROWS: usize = 10_000;

#[derive(Default)]
pub struct Table { pub names: Vec<String>, pub rows: Vec<Vec<String>>, params: Vec<rusqlite::types::Value>, changes: usize, last_id: i64 }
struct Script { lua: mlua::Lua, steps: Arc<AtomicU32> }
/// Open databases, script engines and transfers in progress, by instance number.
#[derive(Default)]
pub struct Services { db: HashMap<i32, (Option<rusqlite::Connection>, Table)>, lua: HashMap<i32, Script>, jobs: Vec<(i32, Receiver<Result<(), String>>)>, pub(super) online: super::online::Online }

fn cell(v: rusqlite::types::ValueRef) -> String { use rusqlite::types::ValueRef as V; match v { V::Null => String::new(), V::Integer(n) => n.to_string(), V::Real(n) => n.to_string(), V::Text(t) => String::from_utf8_lossy(t).into_owned(), V::Blob(b) => format!("({} bytes)", b.len()) } }
fn query(c: &rusqlite::Connection, sql: &str, t: &mut Table) -> rusqlite::Result<()> {
    let params = std::mem::take(&mut t.params); let mut s = c.prepare(sql)?; t.names = s.column_names().into_iter().map(String::from).collect(); t.rows.clear();
    let n = s.column_count(); let mut rows = s.query(rusqlite::params_from_iter(params))?;
    while let Some(r) = rows.next()? { if t.rows.len() >= MAX_ROWS { break; } t.rows.push((0..n).map(|k| r.get_ref(k).map(cell)).collect::<rusqlite::Result<_>>()?); }
    drop(rows); drop(s); t.changes = c.changes() as usize; t.last_id = c.last_insert_rowid(); Ok(())
}
/// Lua with no access to files or programs, with limits on memory and on how long it runs.
fn script() -> mlua::Result<Script> {
    use mlua::{HookTriggers, Lua, LuaOptions, StdLib, VmState};
    let lua = Lua::new_with(StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8, LuaOptions::default())?;
    for name in ["dofile", "loadfile", "load", "require"] { lua.globals().set(name, mlua::Value::Nil)?; }
    lua.set_memory_limit(64 << 20)?;
    let steps = Arc::new(AtomicU32::new(0)); let count = steps.clone();
    lua.set_hook(HookTriggers::new().every_nth_instruction(10_000), move |_, _| if count.fetch_add(1, Ordering::Relaxed) > 2_000 { Err(mlua::Error::runtime("The script ran for too long")) } else { Ok(VmState::Continue) })?;
    Ok(Script { lua, steps })
}
fn lua_text(v: mlua::Value) -> String { match v { mlua::Value::Nil => String::new(), mlua::Value::String(s) => s.to_string_lossy(), v => v.to_string().unwrap_or_default() } }

/// Plays a MIDI file with a simple synthesizer: returns it as a WAV.
pub fn midi_to_wav(data: &[u8]) -> Result<Vec<u8>, String> {
    use midly::{MetaMessage, MidiMessage, Timing, TrackEventKind as K};
    const RATE: f64 = 22050.0; const LIMIT: f64 = 600.0;
    let smf = midly::Smf::parse(data).map_err(|e| e.to_string())?;
    let mut events: Vec<(u64, TrackEventKind)> = vec![];
    for track in &smf.tracks { let mut at = 0u64; for e in track { at += e.delta.as_int() as u64; events.push((at, e.kind)); if events.len() > 500_000 { return Err("The MIDI file is too large".into()); } } }
    events.sort_by_key(|e| e.0);
    use midly::TrackEventKind;
    let (mut tempo, mut last, mut time) = (500_000.0, 0u64, 0.0f64); let mut open: HashMap<(u8, u8), (f64, u8)> = HashMap::new(); let mut notes = vec![];
    for (tick, kind) in events {
        let per_tick = match smf.header.timing { Timing::Metrical(t) => tempo / 1e6 / t.as_int().max(1) as f64, Timing::Timecode(fps, sub) => 1.0 / (fps.as_f32() as f64 * sub.max(1) as f64) };
        time += (tick - last) as f64 * per_tick; last = tick; if time > LIMIT { break; }
        match kind {
            K::Meta(MetaMessage::Tempo(t)) => tempo = t.as_int() as f64,
            K::Midi { channel, message } => { let ch = channel.as_int(); match message {
                MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => { open.insert((ch, key.as_int()), (time, vel.as_int())); }
                MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => if let Some((from, vel)) = open.remove(&(ch, key.as_int())) { if notes.len() < 50_000 { notes.push((from, time, key.as_int(), vel, ch)); } }
                _ => {}
            } }
            _ => {}
        }
    }
    if notes.is_empty() { return Err("The MIDI file has no notes".into()); }
    let end = notes.iter().map(|n| n.1).fold(0.0, f64::max).min(LIMIT) + 0.3;
    let mut mix = vec![0.0f32; (end * RATE) as usize]; let mut work = 0usize;
    for (from, to, key, vel, ch) in notes {
        let (start, drum) = ((from * RATE) as usize, ch == 9); let len = if drum { 0.12 } else { (to - from).clamp(0.02, 20.0) }; let freq = 440.0 * 2f64.powf((key as f64 - 69.0) / 12.0); let gain = vel as f32 / 127.0 * 0.18;
        let n = ((len + 0.08) * RATE) as usize; work += n; if work > 200_000_000 { break; }
        let mut noise = 0x2545_F491u32 ^ key as u32;
        for k in 0..n { let Some(s) = mix.get_mut(start + k) else { break }; let t = k as f64 / RATE;
            let wave = if drum { noise ^= noise << 13; noise ^= noise >> 17; noise ^= noise << 5; (noise as f32 / u32::MAX as f32 * 2.0 - 1.0) * (1.0 - (t / (len + 0.08)) as f32) } else { let p = (t * freq).fract() * std::f64::consts::TAU; (p.sin() + 0.35 * (2.0 * p).sin() + 0.15 * (3.0 * p).sin()) as f32 };
            let env = (t / 0.008).min(1.0) * (1.0 - ((t - len) / 0.08).clamp(0.0, 1.0)) * (1.0 - 0.4 * (t / (len + 0.5)).min(1.0)); *s += wave * gain * env as f32; }
    }
    let size = mix.len() as u32 * 2; let mut w = b"RIFF".to_vec(); w.extend((36 + size).to_le_bytes()); w.extend(b"WAVEfmt "); for v in [16u32, 0x0001_0001, RATE as u32, RATE as u32 * 2, 0x0010_0002] { w.extend(v.to_le_bytes()); } w.extend(b"data"); w.extend(size.to_le_bytes());
    for s in mix { w.extend(((s.clamp(-1.0, 1.0) * 32000.0) as i16).to_le_bytes()); } Ok(w)
}

fn ftp(host: String, port: u16, user: String, pass: String, remote: String, local: std::path::PathBuf, upload: bool) -> Result<(), String> {
    use std::net::ToSocketAddrs; let e = |e: &dyn std::fmt::Display| e.to_string();
    let addr = (host.as_str(), port).to_socket_addrs().map_err(|x| e(&x))?.next().ok_or("Unknown server")?;
    let mut s = suppaftp::FtpStream::connect_timeout(addr, std::time::Duration::from_secs(20)).map_err(|x| e(&x))?;
    s.get_ref().set_read_timeout(Some(std::time::Duration::from_secs(60))).map_err(|x| e(&x))?;
    s.login(user, pass).map_err(|x| e(&x))?; s.transfer_type(suppaftp::types::FileType::Binary).map_err(|x| e(&x))?;
    if upload { s.put_file(&remote, &mut std::fs::File::open(local).map_err(|x| e(&x))?).map_err(|x| e(&x))?; } else { let b = s.retr_as_buffer(&remote).map_err(|x| e(&x))?; std::fs::write(local, b.into_inner()).map_err(|x| e(&x))?; }
    let _ = s.quit(); Ok(())
}
/// Sends through the server of the sender, always encrypted.
fn send_mail(host: String, port: u16, user: String, pass: String, from: String, to: String, subject: String, body: String) -> Result<(), String> {
    use lettre::{transport::smtp::authentication::Credentials, Message, SmtpTransport, Transport};
    let message = Message::builder().from(from.parse().map_err(|_| "The sender address is not valid")?).to(to.parse().map_err(|_| "The recipient address is not valid")?).subject(subject).body(body).map_err(|e| e.to_string())?;
    let relay = if port == 465 { SmtpTransport::relay(&host) } else { SmtpTransport::starttls_relay(&host) }.map_err(|e| e.to_string())?;
    relay.port(port).credentials(Credentials::new(user, pass)).timeout(Some(std::time::Duration::from_secs(60))).build().send(&message).map(|_| ()).map_err(|e| e.to_string())
}

fn days_in(y: i32, m: u32) -> u32 { let (y2, m2) = if m == 12 { (y + 1, 1) } else { (y, m + 1) }; NaiveDate::from_ymd_opt(y2, m2, 1).and_then(|d| d.pred_opt()).map_or(30, |d| d.day()) }

impl Rt {
    pub(crate) fn init_service(&mut self, d: &ObjectDef, t: &mut Inst) {
        let e = &mut t.ext;
        match d.kind.as_str() {
            "tabs" => { e.on = true; e.lines = d.list("tabs"); e.sel = 1; }
            "calendar" => { e.on = true; let now = chrono::Local::now(); e.idx = [now.year(), now.month() as i32, now.day() as i32]; }
            "datagrid" => { e.on = true; e.lines.clear(); }
            _ => {}
        }
    }

    pub(crate) fn update_services(&mut self) {
        let mut done = vec![]; self.services.jobs.retain(|(id, r)| match r.try_recv() { Ok(x) => { done.push((*id, x)); false } Err(std::sync::mpsc::TryRecvError::Empty) => true, Err(_) => false });
        for (id, r) in done { if let Some(i) = self.insts.iter().position(|t| t.alive && t.fixed == id) { self.served(i, r); } }
        self.update_online();
        // Clicks on the tabs, calendar and grid.
        if !self.input.clicks.iter().any(|c| c.0 == 0) { return; }
        for i in (0..self.insts.len()).rev() {
            let t = &self.insts[i]; if !t.alive || t.dying || !t.visible || !matches!(t.kind.id, "tabs" | "calendar" | "datagrid") { continue; }
            let d = self.def(i); let o = self.origin(t.layer, i); let (x, y) = (self.input.mx + o.0 - t.x, self.input.my + o.1 - t.y); let (w, h) = (d.num("w").max(40.0), d.num("h").max(16.0));
            if x < 0.0 || y < 0.0 || x >= w || y >= h { continue; }
            match t.kind.id {
                "tabs" => { let n = t.ext.lines.len(); if n > 0 { self.choose(i, (x / (w / n as f64)) as i32 + 1); } }
                "calendar" => { let (cw, ch) = (w / 7.0, h / 8.0); let [yy, mm, _] = t.ext.idx;
                    if y < ch { if x < cw { self.month(i, -1); } else if x >= w - cw { self.month(i, 1); } }
                    else if y >= ch * 2.0 { let first = NaiveDate::from_ymd_opt(yy, mm as u32, 1).map_or(0, |d| d.weekday().num_days_from_monday() as i32); let day = ((y - ch * 2.0) / ch) as i32 * 7 + (x / cw) as i32 - first + 1; if day >= 1 && day <= days_in(yy, mm as u32) as i32 { self.insts[i].ext.idx[2] = day; self.fire_inst(i, "p_changed", Val::I(0)); } } }
                _ => { let rh = d.num("rowh").clamp(12.0, 80.0); let cols = d.list("columns").len().max(1); if y >= rh { let row = ((y - rh) / rh) as usize + t.ext.off.1.max(0.0) as usize; if row < t.ext.lines.len() { let e = &mut self.insts[i].ext; e.idx = [(x / (w / cols as f64)) as i32 + 1, row as i32 + 1, 0]; self.fire_inst(i, "p_changed", Val::I(0)); } } }
            }
            self.input.clicks.retain(|c| c.0 != 0); break;
        }
    }
    pub(super) fn served(&mut self, i: usize, r: Result<(), String>) { match r { Ok(()) => { self.insts[i].ext.err.clear(); self.fire_inst(i, "p_ok", Val::I(0)); } Err(e) => self.fail(i, Err(e)) } }
    fn choose(&mut self, i: usize, n: i32) { let max = self.insts[i].ext.lines.len() as i32; if n >= 1 && n <= max && n != self.insts[i].ext.sel { self.insts[i].ext.sel = n; self.fire_inst(i, "p_changed", Val::I(0)); } }
    fn month(&mut self, i: usize, step: i32) { let [y, m, d] = self.insts[i].ext.idx; let all = (y * 12 + m - 1 + step).clamp(12, 9999 * 12); let (y, m) = (all / 12, all % 12 + 1); self.insts[i].ext.idx = [y, m, d.min(days_in(y, m as u32) as i32)]; self.fire_inst(i, "p_changed", Val::I(0)); }

    pub(crate) fn draw_services(&mut self) {
        for i in 0..self.insts.len() {
            let t = &self.insts[i]; if !t.alive || t.dying || !t.visible || !matches!(t.kind.id, "tabs" | "calendar" | "datagrid") { continue; }
            let d = self.def(i); let o = self.origin(t.layer, i); let (x, y) = (t.x - o.0, t.y - o.1); let (w, h) = (d.num("w").max(40.0), d.num("h").max(16.0)); let size = d.num("size").clamp(8.0, 40.0); let ink = [30, 30, 30]; let accent = d.color("accent");
            match t.kind.id {
                "tabs" => { let names = t.ext.lines.clone(); let sel = t.ext.sel; let tw = w / names.len().max(1) as f64; for (k, n) in names.iter().enumerate() { let on = k as i32 + 1 == sel; let z = (x + k as f64 * tw, y, tw, h); self.panel(z, if on { [255; 3] } else { [210, 210, 215] }, 255, Some([140, 140, 150])); if on { self.panel((z.0, y, tw, 3.0), accent, 255, None); } self.label(n, z, &style(size, ink, on, 1, 1)); } }
                "calendar" => { let [yy, mm, day] = t.ext.idx; let (cw, ch) = (w / 7.0, h / 8.0); let first = NaiveDate::from_ymd_opt(yy, mm as u32, 1); self.panel((x, y, w, h), [255; 3], 255, Some([140, 140, 150])); self.panel((x, y, w, ch), accent, 255, None);
                    self.label("<", (x, y, cw, ch), &style(size, [255; 3], true, 1, 1)); self.label(">", (x + w - cw, y, cw, ch), &style(size, [255; 3], true, 1, 1)); let title = first.map_or_else(String::new, |d| d.format("%B %Y").to_string()); self.label(&title, (x + cw, y, w - cw * 2.0, ch), &style(size, [255; 3], true, 1, 1));
                    for (k, n) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() { self.label(n, (x + k as f64 * cw, y + ch, cw, ch), &style(size, [110, 110, 120], true, 1, 1)); }
                    let skip = first.map_or(0, |d| d.weekday().num_days_from_monday()); for n in 1..=days_in(yy, mm as u32) { let k = (n + skip - 1) as f64; let z = (x + (k % 7.0) * cw, y + ch * (2.0 + (k / 7.0).floor()), cw, ch); let on = n as i32 == day; if on { self.panel(z, accent, 255, None); } self.label(&n.to_string(), z, &style(size, if on { [255; 3] } else { ink }, on, 1, 1)); } }
                _ => { let cols = d.list("columns"); let rh = d.num("rowh").clamp(12.0, 80.0); let cw = w / cols.len().max(1) as f64; let [sc, sr, _] = t.ext.idx; let first = t.ext.off.1.max(0.0) as usize; let shown = ((h - rh) / rh).max(0.0) as usize; let rows: Vec<Vec<String>> = t.ext.lines.iter().skip(first).take(shown).map(|l| serde_json::from_str(l).unwrap_or_default()).collect();
                    self.panel((x, y, w, h), [255; 3], 255, Some([140, 140, 150]));
                    for (c, n) in cols.iter().enumerate() { let z = (x + c as f64 * cw, y, cw, rh); self.panel(z, [220, 222, 230], 255, Some([140, 140, 150])); self.label(n, z, &style(size, ink, true, 1, 1)); }
                    for (r, row) in rows.iter().enumerate() { let ry = y + rh * (r + 1) as f64; if (r + first) as i32 + 1 == sr { self.panel((x + 1.0, ry, w - 2.0, rh), accent, 70, None); } for c in 0..cols.len() { let z = (x + c as f64 * cw, ry, cw, rh); self.panel(z, [255; 3], 0, Some([215, 215, 220])); if (r + first) as i32 + 1 == sr && c as i32 + 1 == sc { self.panel(z, accent, 60, Some(accent)); } if let Some(v) = row.get(c) { self.label(v, (z.0 + 4.0, ry, cw - 8.0, rh), &style(size, ink, false, 0, 1)); } } } }
            }
        }
    }

    pub(crate) fn act_service(&mut self, i: usize, kid: &str, a: &CItem) -> bool {
        let p = &a.p; let id = a.id.as_str(); let key = self.insts[i].fixed;
        match (kid, id) {
            ("sqlite", "p_open") => { let f = self.st(p, 0); let r = if f.trim().is_empty() { Err("Missing file name".to_string()) } else { let c = if f == ":memory:" { rusqlite::Connection::open_in_memory() } else { rusqlite::Connection::open(self.path(&f)) }; c.map_err(|e| e.to_string()) }; match r { Ok(c) => { self.services.db.entry(key).or_default().0 = Some(c); self.served(i, Ok(())); } Err(e) => self.served(i, Err(e)) } }
            ("sqlite", "p_bind") => { let v = self.val(p, 0); let t = &mut self.services.db.entry(key).or_default().1; if t.params.len() < 100 { t.params.push(match v { Val::I(n) => (n as i64).into(), Val::F(n) => n.into(), Val::S(s) => s.into() }); } }
            ("sqlite", "p_exec" | "p_query") => { let sql = self.st(p, 0); let (c, t) = self.services.db.entry(key).or_default(); let r = match c { Some(c) => if id == "p_exec" && t.params.is_empty() { c.execute_batch(&sql).map(|_| { t.changes = c.changes() as usize; t.last_id = c.last_insert_rowid(); }) } else { query(c, &sql, t) }.map_err(|e| e.to_string()), None => Err("Open a database first".into()) }; self.served(i, r); }
            ("sqlite", "p_close") => { self.services.db.remove(&key); }
            ("lua", "p_run" | "p_runfile" | "p_set" | "p_call") => {
                let first = self.st(p, 0); let arg = if matches!(id, "p_set" | "p_call") { Some(self.val(p, 1)) } else { None };
                let code = if id == "p_runfile" { match read_text(&self.path(&first)) { Ok(c) => c, Err(e) => { self.served(i, Err(e)); return true; } } } else { first.clone() };
                if !self.services.lua.contains_key(&key) { match script() { Ok(s) => { self.services.lua.insert(key, s); } Err(e) => { self.served(i, Err(e.to_string())); return true; } } }
                let s = &self.services.lua[&key]; s.steps.store(0, Ordering::Relaxed);
                let value = |v: &Val| -> mlua::Result<mlua::Value> { Ok(match v { Val::I(n) => mlua::Value::Integer((*n).into()), Val::F(n) => mlua::Value::Number(*n), Val::S(t) => mlua::Value::String(s.lua.create_string(t)?) }) };
                let r: mlua::Result<Option<String>> = (|| Ok(match (id, &arg) {
                    ("p_set", Some(v)) => { s.lua.globals().set(first.as_str(), value(v)?)?; None }
                    ("p_call", Some(v)) => Some(lua_text(s.lua.globals().get::<mlua::Function>(first.as_str())?.call(value(v)?)?)),
                    _ if code.starts_with('\x1b') => return Err(mlua::Error::runtime("Compiled Lua is not accepted")),
                    _ => Some(lua_text(s.lua.load(code.as_str()).eval()?)),
                }))();
                match r { Ok(v) => { if let Some(v) = v { self.insts[i].ext.text = v; self.served(i, Ok(())); } } Err(e) => self.served(i, Err(e.to_string())) }
            }
            ("midi", "p_play" | "p_loop") => { let f = self.st(p, 0); let r = std::fs::read(self.path(&f)).map_err(|e| e.to_string()).and_then(|b| midi_to_wav(&b)).and_then(|w| self.sound.play(&f, std::sync::Arc::new(w), 32, if id == "p_loop" { 0 } else { 1 })); self.served(i, r); }
            ("midi", "p_stop") => self.sound.stop(32),
            ("ftp", "p_download" | "p_upload") => {
                let (x, y) = (self.st(p, 0), self.st(p, 1)); let upload = id == "p_upload"; let (local, remote) = if upload { (x, y) } else { (y, x) }; let d = self.def(i);
                let (host, port, user, pass, local) = (d.text("host"), d.num("port") as u16, d.text("user"), d.text("password"), self.path(&local));
                if host.is_empty() || remote.is_empty() { self.served(i, Err("Missing server or file name".into())); } else if self.headless { self.effects.push(format!("ftp {id} {remote}")); } else if self.services.jobs.len() < 16 { let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = tx.send(ftp(host, port, user, pass, remote, local, upload)); }); self.services.jobs.push((key, rx)); }
            }
            ("email", "p_send") => {
                let (to, subject, body) = (self.st(p, 0), self.st(p, 1), self.st(p, 2)); let d = self.def(i); let (host, port, user, pass, from) = (d.text("host"), d.num("port") as u16, d.text("user"), d.text("password"), d.text("from"));
                if host.is_empty() || to.is_empty() { self.served(i, Err("Missing server or recipient".into())); } else if self.headless { self.effects.push(format!("mail {to}: {subject}")); } else if self.services.jobs.len() < 4 { let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || { let _ = tx.send(send_mail(host, port, user, pass, from, to, subject, body)); }); self.services.jobs.push((key, rx)); }
            }
            ("pdfdoc", "p_read") => { let f = self.st(p, 0); let path = self.path(&f); let r = if std::fs::metadata(&path).is_ok_and(|m| m.len() <= 32 << 20) { std::panic::catch_unwind(|| pdf_extract::extract_text(&path).map_err(|e| e.to_string())).unwrap_or_else(|_| Err("This PDF could not be read".into())) } else { Err("Missing file, or larger than 32 MB".into()) }; match r { Ok(t) => { self.insts[i].ext.lines = t.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect(); self.served(i, Ok(())); } Err(e) => self.served(i, Err(e)) } }
            ("tabs", "p_select") => { let n = self.int(p, 0); self.choose(i, n); }
            ("calendar", "p_next" | "p_prev") => self.month(i, if id == "p_next" { 1 } else { -1 }),
            ("calendar", "p_setdate") => { let (y, m, d) = (self.int(p, 0), self.int(p, 1), self.int(p, 2)); if (1..=9999).contains(&y) && NaiveDate::from_ymd_opt(y, m as u32, d as u32).is_some() { self.insts[i].ext.idx = [y, m, d]; } }
            ("datagrid", "p_addrow") => { let v = self.st(p, 0); let row = super::data::parse_csv(&v).into_iter().next().unwrap_or_default(); if self.insts[i].ext.lines.len() < MAX_ROWS { self.insts[i].ext.lines.push(serde_json::to_string(&row).unwrap_or_default()); } }
            ("datagrid", "p_load") => { let f = self.st(p, 0); match read_text(&self.path(&f)) { Ok(s) => { self.insts[i].ext.lines = super::data::parse_csv(&s).iter().take(MAX_ROWS).map(|r| serde_json::to_string(r).unwrap_or_default()).collect(); } Err(e) => self.served(i, Err(e)) } }
            ("datagrid", "p_clear") => { let e = &mut self.insts[i].ext; e.lines.clear(); e.idx = [0; 3]; e.off.1 = 0.0; }
            ("datagrid", "p_scroll") => { let n = self.int(p, 0); let max = self.insts[i].ext.lines.len().saturating_sub(1) as f64; let e = &mut self.insts[i].ext; e.off.1 = (n as f64 - 1.0).clamp(0.0, max); }
            _ => return self.act_online(i, kid, a),
        }
        true
    }

    pub(crate) fn test_service(&mut self, i: usize, c: &CItem) -> Option<bool> {
        Some(match (self.insts[i].kind.id, c.id.as_str()) {
            ("tabs", "p_tab") => { let n = self.cmp(&c.p, 0, &Val::I(self.insts[i].ext.sel)); n }
            ("midi", "p_playing") => self.sound.playing(32),
            _ => return self.test_online(i, c),
        })
    }

    pub(crate) fn expr_service(&mut self, i: usize, n: &str, a: &[Val]) -> Option<Val> {
        let k = a.first().map_or(0, |v| v.i()); let at = |k: i32| usize::try_from(k - 1).ok(); let key = self.insts[i].fixed; let e = &self.insts[i].ext;
        let grid_cell = |c: i32, r: i32| -> String { at(r).and_then(|r| e.lines.get(r)).and_then(|l| serde_json::from_str::<Vec<String>>(l).ok()).and_then(|row| at(c).and_then(|c| row.get(c).cloned())).unwrap_or_default() };
        let table = self.services.db.get(&key).map(|d| &d.1);
        let second = a.get(1).map_or(0, |v| v.i());
        Some(match n {
            "Field$" => Val::S(table.and_then(|t| t.rows.get(at(second)?)?.get(at(k)?).cloned()).unwrap_or_default()), "FieldName$" => Val::S(table.and_then(|t| t.names.get(at(k)?).cloned()).unwrap_or_default()),
            "ResultRows" => Val::I(table.map_or(0, |t| t.rows.len() as i32)), "ResultColumns" => Val::I(table.map_or(0, |t| t.names.len() as i32)), "Changes" => Val::I(table.map_or(0, |t| t.changes as i32)), "LastId" => Val::num(table.map_or(0.0, |t| t.last_id as f64)),
            "LuaResult$" => Val::S(e.text.clone()),
            "LuaGet$" => { let name = a.first().map_or_else(String::new, |v| v.s()); Val::S(self.services.lua.get(&key).and_then(|s| s.lua.globals().raw_get::<mlua::Value>(name).ok()).map_or_else(String::new, lua_text)) }
            "Tab" => Val::I(e.sel), "TabName$" => Val::S(at(k).and_then(|k| e.lines.get(k).cloned()).unwrap_or_default()),
            "CalYear" => Val::I(e.idx[0]), "CalMonth" => Val::I(e.idx[1]), "CalDay" => Val::I(e.idx[2]), "CalDate$" => Val::S(format!("{:04}-{:02}-{:02}", e.idx[0], e.idx[1], e.idx[2])),
            "GridCell$" => Val::S(grid_cell(k, second)), "GridRows" => Val::I(e.lines.len() as i32), "SelColumn" => Val::I(e.idx[0]), "SelRow" => Val::I(e.idx[1]),
            _ => return self.expr_online(i, n, a),
        })
    }
}
