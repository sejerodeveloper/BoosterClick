//! Ready-made extensions for data, time, documents and the system.
use super::{events::CItem, exprs::read_text, *};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX: usize = 100_000;
fn ease(c: i32, t: f64) -> f64 { let t = t.clamp(0.0, 1.0); match c { 1 => t * t, 2 => t * (2.0 - t), 3 => t * t * (3.0 - 2.0 * t), 4 => if t < 1.0 { 1.0 - (-6.0 * t).exp2() * (t * 12.0).cos() } else { 1.0 }, 5 => { let t2 = 1.0 - t; 1.0 - (t2 * t2 * (t * 9.0).cos().abs()) } _ => t } }
/// Comma separated values with quotes.
pub fn parse_csv(s: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut quoted) = (vec![], vec![], String::new(), false); let mut it = s.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        match c { '"' if quoted && it.peek() == Some(&'"') => { cell.push('"'); it.next(); } '"' if quoted => quoted = false, '"' if cell.is_empty() => quoted = true, ',' if !quoted => row.push(std::mem::take(&mut cell)), '\r' if !quoted => {} '\n' if !quoted => { row.push(std::mem::take(&mut cell)); rows.push(std::mem::take(&mut row)); } c => cell.push(c) }
    }
    if !cell.is_empty() || !row.is_empty() { row.push(cell); rows.push(row); } rows
}
pub fn write_csv(rows: &[Vec<String>]) -> String { rows.iter().map(|r| r.iter().map(|c| if c.contains([',', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() }).collect::<Vec<_>>().join(",") + "\r\n").collect() }
/// "a.b.0.c" inside a document.
fn json_at<'a>(v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> { path.split('.').filter(|k| !k.is_empty()).try_fold(v, |v, k| match v { serde_json::Value::Array(a) => a.get(k.parse::<usize>().ok()?), _ => v.get(k) }) }
/// A small PDF with plain text in Helvetica, 52 lines per page.
pub fn pdf(title: &str, lines: &[String]) -> Vec<u8> {
    let text = |s: &str| -> Vec<u8> { let mut o = vec![]; for c in s.chars().take(95) { match c { '(' | ')' | '\\' => { o.push(b'\\'); o.push(c as u8); } c if (' '..='~').contains(&c) || ('\u{a0}'..='\u{ff}').contains(&c) => o.push(c as u32 as u8), _ => o.push(b'?') } } o };
    let pages: Vec<&[String]> = if lines.is_empty() { vec![&[]] } else { lines.chunks(52).collect() };
    let mut objects: Vec<Vec<u8>> = vec![b"<</Type/Catalog/Pages 2 0 R>>".to_vec(), format!("<</Type/Pages/Count {}/Kids[{}]>>", pages.len(), (0..pages.len()).map(|k| format!("{} 0 R ", 4 + k * 2)).collect::<String>()).into_bytes(), b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".to_vec()];
    for (k, page) in pages.iter().enumerate() {
        let mut s = b"BT /F1 18 Tf 50 790 Td (".to_vec(); if k == 0 { s.extend(text(title)); } s.extend(b") Tj /F1 11 Tf 0 -28 Td 14 TL\n"); for l in page.iter() { s.push(b'('); s.extend(text(l)); s.extend(b") Tj T*\n"); } s.extend(b"ET");
        objects.push(format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Resources<</Font<</F1 3 0 R>>>>/Contents {} 0 R>>", 5 + k * 2).into_bytes());
        let mut o = format!("<</Length {}>>stream\n", s.len()).into_bytes(); o.extend(s); o.extend(b"\nendstream"); objects.push(o);
    }
    let mut b = b"%PDF-1.4\n".to_vec(); let mut at = vec![];
    for (k, o) in objects.iter().enumerate() { at.push(b.len()); b.extend(format!("{} 0 obj\n", k + 1).into_bytes()); b.extend(o); b.extend(b"\nendobj\n"); }
    let x = b.len(); b.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).into_bytes()); for a in at { b.extend(format!("{a:010} 00000 n \n").into_bytes()); }
    b.extend(format!("trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF", objects.len() + 1).into_bytes()); b
}
/// Compresses a file or a folder.
pub fn zip_pack(from: &Path, to: &Path) -> Result<usize, String> {
    fn walk(root: &Path, p: &Path, skip: &Path, out: &mut Vec<PathBuf>, depth: u32) -> std::io::Result<()> { if depth > 32 || out.len() > 20_000 || p == skip { return Ok(()); } if p.is_dir() { for e in std::fs::read_dir(p)? { let e = e?; if !e.file_type()?.is_symlink() { walk(root, &e.path(), skip, out, depth + 1)?; } } } else if p.starts_with(root) { out.push(p.to_path_buf()); } Ok(()) }
    let err = |e: &dyn std::fmt::Display| e.to_string(); let mut files = vec![]; if !from.exists() { return Err("There is nothing to compress".into()); } walk(from, from, to, &mut files, 0).map_err(|e| err(&e))?;
    let base = if from.is_dir() { from } else { from.parent().unwrap_or(from) };
    let mut z = zip::ZipWriter::new(std::fs::File::create(to).map_err(|e| err(&e))?); let mut total = 0u64;
    for f in &files { let name = f.strip_prefix(base).unwrap_or(f).to_string_lossy().replace('\\', "/"); total += std::fs::metadata(f).map_err(|e| err(&e))?.len(); if total > 1 << 30 { return Err("More than 1 GB to compress".into()); } z.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| err(&e))?; std::io::copy(&mut std::fs::File::open(f).map_err(|e| err(&e))?, &mut z).map_err(|e| err(&e))?; }
    z.finish().map_err(|e| err(&e))?; Ok(files.len())
}
/// Extracts inside `to`: entries that try to leave the folder are refused.
pub fn zip_unpack(from: &Path, to: &Path) -> Result<usize, String> {
    let err = |e: &dyn std::fmt::Display| e.to_string(); let mut z = zip::ZipArchive::new(std::fs::File::open(from).map_err(|e| err(&e))?).map_err(|e| err(&e))?; let mut left = 1u64 << 30; let mut n = 0;
    for k in 0..z.len().min(20_000) {
        let f = z.by_index(k).map_err(|e| err(&e))?; let Some(rel) = f.enclosed_name() else { return Err("The archive has an unsafe file name".into()) }; let dest = to.join(rel);
        if f.is_dir() { std::fs::create_dir_all(&dest).map_err(|e| err(&e))?; continue; }
        if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|e| err(&e))?; }
        let copied = std::io::copy(&mut f.take(left + 1), &mut std::fs::File::create(&dest).map_err(|e| err(&e))?).map_err(|e| err(&e))?; if copied > left { return Err("The archive is larger than 1 GB".into()); } left -= copied; n += 1;
    }
    Ok(n)
}

impl Rt {
    pub(crate) fn init_data(&mut self, d: &ObjectDef, t: &mut Inst) {
        self.init_service(d, t);
        let e = &mut t.ext;
        match d.kind.as_str() {
            "statemachine" => { e.text = d.text("first"); e.key = e.text.clone(); }
            "translator" => { e.lines = d.list("texts"); e.text = d.text("lang"); }
            "stopwatch" => e.on = d.flag("start"),
            "joint2d" => e.on = true,
            "windowctl" | "sysinfo" | "stack" | "queue" | "set" | "dictionary" | "table" | "jsondoc" | "stats" => {}
            "pdfdoc" => e.text = d.text("title"),
            _ => {}
        }
    }

    pub(crate) fn update_data(&mut self, i: usize) {
        let dt = self.dt;
        match self.insts[i].kind.id {
            "stopwatch" => if self.insts[i].ext.on { self.insts[i].ext.val += dt; },
            "scheduler" => {
                // map: name → "time left;repeat period"
                let names: Vec<String> = self.insts[i].ext.map.keys().cloned().collect();
                for n in names {
                    let Some(v) = self.insts[i].ext.map.get(&n).map(Val::s) else { continue }; let Some((left, every)) = v.split_once(';') else { continue };
                    let (mut left, every) = (left.parse::<f64>().unwrap_or(0.0) - dt, every.parse::<f64>().unwrap_or(0.0));
                    let fire = left <= 0.0; if fire && every <= 0.0 { self.insts[i].ext.map.remove(&n); } else { if fire { left += every; } self.insts[i].ext.map.insert(n.clone(), Val::S(format!("{left};{every}"))); }
                    if fire { self.insts[i].ext.key = n; self.fire_inst(i, "p_fired", Val::I(0)); }
                }
            }
            "tween" => {
                // map: name → "from;to;elapsed;duration;curve"
                let names: Vec<String> = self.insts[i].ext.map.keys().cloned().collect();
                for n in names {
                    let Some(v) = self.insts[i].ext.map.get(&n).map(Val::s) else { continue }; let mut p: Vec<f64> = v.split(';').map(|x| x.parse().unwrap_or(0.0)).collect(); if p.len() != 5 || p[2] >= p[3] { continue; }
                    p[2] = (p[2] + dt).min(p[3]); let done = p[2] >= p[3];
                    self.insts[i].ext.map.insert(n.clone(), Val::S(p.iter().map(f64::to_string).collect::<Vec<_>>().join(";")));
                    if done { self.insts[i].ext.key = n; self.fire_inst(i, "p_done", Val::I(0)); }
                }
            }
            _ => {}
        }
    }

    fn tween_value(&self, i: usize, name: &str) -> f64 { let Some(v) = self.insts[i].ext.map.get(name) else { return 0.0 }; let p: Vec<f64> = v.s().split(';').map(|x| x.parse().unwrap_or(0.0)).collect(); if p.len() != 5 { return 0.0; } p[0] + (p[1] - p[0]) * ease(p[4] as i32, if p[3] > 0.0 { p[2] / p[3] } else { 1.0 }) }
    fn file_arg(&mut self, i: usize, c: &[super::events::CP], k: usize) -> Option<PathBuf> { let s = self.st(c, k); if s.trim().is_empty() { self.fail(i, Err("Missing file name".into())); None } else { Some(self.path(&s)) } }
    /// Records a result: `p_done` on success and `error` otherwise.
    fn outcome(&mut self, i: usize, r: Result<(), String>) { match r { Ok(()) => { self.insts[i].ext.err.clear(); if self.insts[i].kind.cond("p_ok").is_some() { self.fire_inst(i, "p_ok", Val::I(0)); } } Err(e) => self.fail(i, Err(e)) } }
    /// Effects outside the game are only noted when there is no window, as in tests.
    fn outside(&mut self, what: String, f: impl FnOnce() -> Result<(), String>) -> Result<(), String> { if self.headless { self.effects.push(what); Ok(()) } else { f() } }

    pub(crate) fn act_data(&mut self, i: usize, kid: &str, a: &CItem) -> bool {
        let p = &a.p; let id = a.id.as_str();
        match (kid, id) {
            ("stack" | "queue", "p_push") => { let v = self.val(p, 0).s(); if self.insts[i].ext.lines.len() < MAX { self.insts[i].ext.lines.push(v); } }
            ("stack" | "queue", "p_pop") => { let e = &mut self.insts[i].ext; if e.lines.is_empty() { return true; } e.key = if kid == "stack" { e.lines.pop().unwrap_or_default() } else { e.lines.remove(0) }; }
            ("stack" | "queue" | "set" | "table" | "pdfdoc" | "stats" | "printer", "p_clear") => { let e = &mut self.insts[i].ext; e.lines.clear(); e.data.clear(); }
            ("set", "p_add") => { let v = self.val(p, 0).s(); let e = &mut self.insts[i].ext; if e.lines.len() < MAX && !e.lines.contains(&v) { e.lines.push(v); } }
            ("set", "p_remove") => { let v = self.val(p, 0).s(); self.insts[i].ext.lines.retain(|x| *x != v); }
            ("dictionary", "p_setkey") => { let (k, v) = (self.st(p, 0), self.val(p, 1)); if self.insts[i].ext.map.len() < MAX { self.insts[i].ext.map.insert(k, v); } }
            ("dictionary", "p_delkey") => { let k = self.st(p, 0); self.insts[i].ext.map.remove(&k); }
            ("dictionary", "p_clear") => self.insts[i].ext.map.clear(),
            ("dictionary", "p_save") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let m: serde_json::Map<String, serde_json::Value> = self.insts[i].ext.map.iter().map(|(k, v)| (k.clone(), match v { Val::I(n) => (*n).into(), Val::F(n) => (*n).into(), Val::S(s) => s.clone().into() })).collect(); let r = serde_json::to_vec_pretty(&m).map_err(|e| e.to_string()).and_then(|b| std::fs::write(f, b).map_err(|e| e.to_string())); self.outcome(i, r); }
            ("dictionary", "p_load") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = read_text(&f).and_then(|s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&s).map_err(|e| e.to_string())).map(|m| { self.insts[i].ext.map = m.into_iter().map(|(k, v)| (k, match v { serde_json::Value::Number(n) => Val::num(n.as_f64().unwrap_or(0.0)), serde_json::Value::String(s) => Val::S(s), v => Val::S(v.to_string()) })).collect(); }); self.outcome(i, r); }
            ("statemachine", "p_goto") => { let s = self.st(p, 0); let e = &mut self.insts[i].ext; if s != e.text { e.key = std::mem::replace(&mut e.text, s); e.val = self.timer; self.fire_inst(i, "p_entered", Val::I(0)); } }
            ("table", "p_load") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = read_text(&f).map(|s| { self.insts[i].ext.lines = parse_csv(&s).iter().map(|r| serde_json::to_string(r).unwrap_or_default()).collect(); }); self.outcome(i, r); }
            ("table", "p_save") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = std::fs::write(f, write_csv(&self.rows(i))).map_err(|e| e.to_string()); self.outcome(i, r); }
            ("table", "p_setcell") => { let (col, row, v) = (self.int(p, 0), self.int(p, 1), self.val(p, 2).s()); if (1..=256).contains(&col) && (1..=MAX as i32).contains(&row) { let (col, row) = (col as usize - 1, row as usize - 1); let l = &mut self.insts[i].ext.lines; if l.len() <= row { l.resize(row + 1, "[]".into()); } let mut r: Vec<String> = serde_json::from_str(&l[row]).unwrap_or_default(); if r.len() <= col { r.resize(col + 1, String::new()); } r[col] = v; l[row] = serde_json::to_string(&r).unwrap_or_default(); } }
            ("table", "p_addrow") => { let v = self.st(p, 0); let row = parse_csv(&v).into_iter().next().unwrap_or_default(); if self.insts[i].ext.lines.len() < MAX { self.insts[i].ext.lines.push(serde_json::to_string(&row).unwrap_or_default()); } }
            ("table", "p_delrow") => { let n = self.int(p, 0); if n > 0 && (n as usize) <= self.insts[i].ext.lines.len() { self.insts[i].ext.lines.remove(n as usize - 1); } }
            ("jsondoc", "p_parse") => { let s = self.st(p, 0); let r = serde_json::from_str::<serde_json::Value>(&s).map_err(|e| e.to_string()).map(|_| self.insts[i].ext.text = s); self.outcome(i, r); }
            ("jsondoc", "p_load") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = read_text(&f).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).map_err(|e| e.to_string()).map(|_| self.insts[i].ext.text = s)); self.outcome(i, r); }
            ("stats", "p_sample") => { let v = self.num(p, 0); let d = &mut self.insts[i].ext.data; if v.is_finite() && d.len() < MAX { d.push(v); } }
            ("translator", "p_setlang") => { let s = self.st(p, 0); self.insts[i].ext.text = s; }
            ("translator", "p_load") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = read_text(&f).map(|s| self.insts[i].ext.lines = s.lines().filter(|l| l.contains('=')).map(String::from).collect()); self.outcome(i, r); }
            ("stopwatch", "p_start" | "p_stop") => self.insts[i].ext.on = id == "p_start",
            ("stopwatch", "p_reset") => { let e = &mut self.insts[i].ext; e.val = 0.0; e.data.clear(); }
            ("stopwatch", "p_lap") => { let e = &mut self.insts[i].ext; if e.data.len() < MAX { e.data.push(e.val); } }
            ("scheduler", "p_after" | "p_every") => { let (name, ms) = (self.st(p, 0), self.num(p, 1).max(1.0)); if self.insts[i].ext.map.len() < 1000 { let every = if id == "p_every" { ms } else { 0.0 }; self.insts[i].ext.map.insert(name, Val::S(format!("{ms};{every}"))); } }
            ("scheduler", "p_cancel") => { let n = self.st(p, 0); self.insts[i].ext.map.remove(&n); }
            ("scheduler", "p_cancelall") => self.insts[i].ext.map.clear(),
            ("tween", "p_tween") => { let (name, from, to, ms, curve) = (self.st(p, 0), self.num(p, 1), self.num(p, 2), self.num(p, 3).max(1.0), self.int(p, 4)); if self.insts[i].ext.map.len() < 1000 { self.insts[i].ext.map.insert(name, Val::S(format!("{from};{to};0;{ms};{curve}"))); } }
            ("tween", "p_cancel") => { let n = self.st(p, 0); self.insts[i].ext.map.remove(&n); }
            ("clipboard", "p_copy") => { let s = self.st(p, 0); self.insts[i].ext.text = s.clone(); let r = self.outside(format!("clipboard {s}"), || arboard::Clipboard::new().and_then(|mut c| c.set_text(s)).map_err(|e| e.to_string())); self.outcome(i, r); }
            ("clipboard", "p_paste") => if !self.headless { match arboard::Clipboard::new().and_then(|mut c| c.get_text()) { Ok(s) => self.insts[i].ext.text = s, Err(e) => self.fail(i, Err(e.to_string())) } },
            ("opener", "p_web") => { let u = self.st(p, 0); let r = if os::safe_link(&u) { self.outside(format!("open {u}"), || os::open(&u)) } else { Err("Only http, https and mailto addresses can be opened".into()) }; self.outcome(i, r); }
            ("opener", "p_mail") => { let (to, s, b) = (self.st(p, 0), self.st(p, 1), self.st(p, 2)); let enc = |v: &str| crate::expr::pure("UrlEncode$", &[Val::S(v.into())]).map_or_else(String::new, |v| v.s()); let u = format!("mailto:{}?subject={}&body={}", enc(&to).replace("%40", "@"), enc(&s), enc(&b)); let r = self.outside(format!("open {u}"), || os::open(&u)); self.outcome(i, r); }
            ("opener", "p_file") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = if !f.exists() { Err("The file does not exist".into()) } else if !os::safe_document(&f) { Err("That kind of file is not opened, for safety".into()) } else { self.outside(format!("open {}", f.display()), || os::open(&f.to_string_lossy())) }; self.outcome(i, r); }
            ("notifier", "p_notify") => { let (t, b) = (self.st(p, 0), self.st(p, 1)); let r = self.outside(format!("notify {t}: {b}"), || os::notify(&t, &b)); self.outcome(i, r); }
            ("speech", "p_say") => { let s: String = self.st(p, 0).chars().take(2000).collect(); if let Some(mut c) = self.voice.take() { let _ = c.kill(); let _ = c.wait(); } if self.headless { self.effects.push(format!("say {s}")); } else { match os::speak(&s) { Ok(c) => self.voice = Some(c), Err(e) => self.fail(i, Err(e)) } } }
            ("speech", "p_hush") => if let Some(mut c) = self.voice.take() { let _ = c.kill(); let _ = c.wait(); },
            ("windowctl", "p_title") => self.title = Some(self.st(p, 0)),
            ("windowctl", "p_full" | "p_windowed") => self.want_full = Some(id == "p_full"),
            ("windowctl", "p_size") => { let (w, h) = (self.num(p, 0).clamp(64.0, 8192.0), self.num(p, 1).clamp(64.0, 8192.0)); self.window.push(os::WindowCmd::Size(w as f32, h as f32)); }
            ("windowctl", "p_pos") => { let (x, y) = (self.num(p, 0), self.num(p, 1)); self.window.push(os::WindowCmd::Pos(x as f32, y as f32)); }
            ("windowctl", "p_dock") => { let (edge, t) = (self.int(p, 0).clamp(0, 3) as u8, self.num(p, 1).clamp(32.0, 2000.0)); self.window.push(os::WindowCmd::Dock(edge, t as f32)); }
            ("windowctl", "p_top" | "p_notop") => self.window.push(os::WindowCmd::Top(id == "p_top")),
            ("windowctl", "p_min") => self.window.push(os::WindowCmd::Minimize), ("windowctl", "p_max") => self.window.push(os::WindowCmd::Maximize), ("windowctl", "p_restore") => self.window.push(os::WindowCmd::Restore),
            ("folder", "p_list") => { let (dir, ext) = (self.st(p, 0), self.st(p, 1).trim_start_matches('.').to_ascii_lowercase()); let r = std::fs::read_dir(self.path(&dir)).map_err(|e| e.to_string()).map(|d| { let mut v: Vec<String> = d.flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| ext.is_empty() || n.to_ascii_lowercase().ends_with(&format!(".{ext}"))).take(MAX).collect(); v.sort(); self.insts[i].ext.lines = v; }); self.outcome(i, r); }
            ("folder", "p_make") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let r = std::fs::create_dir_all(f).map_err(|e| e.to_string()); self.outcome(i, r); }
            ("archive", "p_zip" | "p_unzip") => { let Some(from) = self.file_arg(i, p, 0) else { return true }; let Some(to) = self.file_arg(i, p, 1) else { return true }; let r = if id == "p_zip" { zip_pack(&from, &to) } else { zip_unpack(&from, &to) }; let r = r.map(|n| self.insts[i].ext.sel = n as i32); self.outcome(i, r); }
            ("pdfdoc" | "printer", "p_line") => { let s = self.st(p, 0); let l = &mut self.insts[i].ext.lines; for x in s.split('\n') { if l.len() < MAX { l.push(x.trim_end_matches('\r').into()); } } }
            ("pdfdoc", "p_title") => { let s = self.st(p, 0); self.insts[i].ext.text = s; }
            ("pdfdoc", "p_save") => { let Some(f) = self.file_arg(i, p, 0) else { return true }; let e = &self.insts[i].ext; let r = std::fs::write(f, pdf(&e.text, &e.lines)).map_err(|e| e.to_string()); self.outcome(i, r); }
            ("printer", "p_print") => { let body = self.insts[i].ext.lines.join("\r\n"); let f = std::env::temp_dir().join(format!("boosterclick-print-{}.txt", std::process::id())); let r = self.outside(format!("print {body}"), || std::fs::File::create(&f).and_then(|mut w| w.write_all(body.as_bytes())).map_err(|e| e.to_string()).and_then(|_| os::print(&f))); self.outcome(i, r); }
            _ => return self.act_service(i, kid, a),
        }
        true
    }

    fn rows(&self, i: usize) -> Vec<Vec<String>> { self.insts[i].ext.lines.iter().map(|l| serde_json::from_str(l).unwrap_or_default()).collect() }

    pub(crate) fn test_data(&mut self, i: usize, c: &CItem) -> Option<bool> {
        let p = &c.p; let kid = self.insts[i].kind.id;
        Some(match (kid, c.id.as_str()) {
            ("stack" | "queue", "p_empty") => self.insts[i].ext.lines.is_empty(),
            ("set", "p_has") => { let v = self.val(p, 0).s(); self.insts[i].ext.lines.contains(&v) }
            ("dictionary", "p_haskey") => { let k = self.st(p, 0); self.insts[i].ext.map.contains_key(&k) }
            ("statemachine", "p_is") => { let s = self.st(p, 0); self.insts[i].ext.text == s }
            ("scheduler" | "tween", "p_is") => { let s = self.st(p, 0); self.insts[i].ext.key == s }
            ("scheduler", "p_pending") => { let s = self.st(p, 0); self.insts[i].ext.map.contains_key(&s) }
            ("stopwatch", "p_running") => self.insts[i].ext.on,
            ("folder", "p_exists") => { let s = self.st(p, 0); !s.is_empty() && self.path(&s).is_dir() }
            _ => return self.test_service(i, c),
        })
    }

    pub(crate) fn expr_data(&mut self, i: usize, n: &str, a: &[Val]) -> Option<Val> {
        if let Some(v) = self.expr_service(i, n, a) { return Some(v); }
        let k = a.first().map_or(0, |v| v.i()); let s = a.first().map_or_else(String::new, |v| v.s()); let e = &self.insts[i].ext;
        let at = |k: i32| usize::try_from(k - 1).ok().and_then(|k| e.lines.get(k)).cloned().unwrap_or_default();
        let count = e.lines.len() as i32;
        let stat = |f: fn(&[f64]) -> f64| Val::num(if e.data.is_empty() { 0.0 } else { f(&e.data) });
        Some(match n {
            "StackTop$" => Val::S(e.lines.last().cloned().unwrap_or_default()), "QueueFront$" => Val::S(e.lines.first().cloned().unwrap_or_default()), "Popped$" => Val::S(e.key.clone()), "StackSize" | "QueueSize" | "SetSize" => Val::I(count), "SetItem$" => Val::S(at(k)),
            "DictGet$" => Val::S(e.map.get(&s).map_or_else(String::new, Val::s)), "DictValue" => e.map.get(&s).map_or(Val::I(0), |v| match v { Val::S(t) => Val::parse(t), v => v.clone() }), "DictCount" => Val::I(e.map.len() as i32), "DictKey$" => Val::S(usize::try_from(k - 1).ok().and_then(|k| e.map.keys().nth(k)).cloned().unwrap_or_default()),
            "State$" => Val::S(e.text.clone()), "PreviousState$" => Val::S(e.key.clone()), "StateTime" => Val::num((self.timer - e.val).floor()),
            "Cell$" => { let row = a.get(1).map_or(0, |v| v.i()); let r = self.rows(i); Val::S(usize::try_from(row - 1).ok().and_then(|y| r.get(y)).and_then(|r| usize::try_from(k - 1).ok().and_then(|x| r.get(x))).cloned().unwrap_or_default()) }
            "RowCount" => Val::I(count), "ColumnCount" => Val::I(self.rows(i).iter().map(Vec::len).max().unwrap_or(0) as i32),
            "FindRow" => { let want = a.get(1).map_or_else(String::new, |v| v.s()); let col = usize::try_from(k - 1).ok(); Val::I(col.and_then(|c| self.rows(i).iter().position(|r| r.get(c) == Some(&want))).map_or(0, |y| y as i32 + 1)) }
            "Json$" => Val::S(serde_json::from_str::<serde_json::Value>(&e.text).ok().as_ref().and_then(|v| json_at(v, &s)).map_or_else(String::new, |v| v.as_str().map_or_else(|| v.to_string(), String::from))),
            "JsonCount" => Val::I(serde_json::from_str::<serde_json::Value>(&e.text).ok().as_ref().and_then(|v| json_at(v, &s)).map_or(0, |v| v.as_array().map_or_else(|| v.as_object().map_or(0, |o| o.len()), Vec::len) as i32)),
            "Samples" => Val::I(e.data.len() as i32), "SampleSum" => stat(|d| d.iter().sum()), "Mean" => stat(|d| d.iter().sum::<f64>() / d.len() as f64), "Lowest" => stat(|d| d.iter().copied().fold(f64::INFINITY, f64::min)), "Highest" => stat(|d| d.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
            "MiddleValue" => stat(|d| { let mut v = d.to_vec(); v.sort_by(f64::total_cmp); (v[(v.len() - 1) / 2] + v[v.len() / 2]) / 2.0 }), "StdDev" => stat(|d| { let m = d.iter().sum::<f64>() / d.len() as f64; (d.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / d.len() as f64).sqrt() }),
            "Tr$" => { let key = format!("{}.{s}=", e.text); Val::S(e.lines.iter().find_map(|l| l.strip_prefix(&key)).map_or(s.clone(), String::from)) } "Language$" => Val::S(e.text.clone()),
            "StopwatchMs" => Val::num(e.val.floor()), "LapCount" => Val::I(e.data.len() as i32), "LapMs" => Val::num(usize::try_from(k - 1).ok().and_then(|k| e.data.get(k)).copied().unwrap_or(0.0).floor()),
            "FiredName$" | "DoneTween$" => Val::S(e.key.clone()), "TweenValue" => Val::F(self.tween_value(i, &s)),
            "ClipText$" => Val::S(e.text.clone()),
            "OSName$" => Val::S(std::env::consts::OS.into()), "Arch$" => Val::S(std::env::consts::ARCH.into()), "UserName$" => Val::S(std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()), "CPUCount" => Val::I(std::thread::available_parallelism().map_or(1, |n| n.get() as i32)), "HomePath$" => Val::S(std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default()),
            "PdfLine$" => Val::S(at(k)), "FoundCount" => Val::I(count), "FoundName$" => Val::S(at(k)), "ZipCount" => Val::I(e.sel), "LineTotal" => Val::I(count),
            "LastError$" => Val::S(e.err.clone()),
            _ => return None,
        })
    }
}
