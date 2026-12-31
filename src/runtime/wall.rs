//! Desktop wallpaper: changes it, remembers the original and restores it.
use crate::model::Image;
use std::path::{Path, PathBuf};

/// Previous desktop state: file and fit values.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved { pub file: String, pub style: String, pub tile: String }

/// Registry values (WallpaperStyle, TileWallpaper) for each catalog fit option.
pub fn style_values(style: i32) -> (&'static str, &'static str) { match style { 1 => ("6", "0"), 2 => ("2", "0"), 3 => ("0", "1"), 4 => ("0", "0"), _ => ("10", "0") } }

pub struct Wall {
    headless: bool,
    /// If true, it is not restored on exit.
    pub keep: bool,
    saved: Option<Saved>,
    /// Last file applied (also in headless tests).
    pub applied: Option<PathBuf>,
    count: u32,
}

fn folder() -> PathBuf { std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("BoosterClick") }
fn backup() -> PathBuf { folder().join("fondo_original.txt") }
fn read_backup() -> Option<Saved> { let t = std::fs::read_to_string(backup()).ok()?; let mut l = t.lines(); Some(Saved { file: l.next().unwrap_or("").into(), style: l.next()?.into(), tile: l.next()?.into() }) }

impl Wall {
    pub fn new(headless: bool) -> Self { Self { headless, keep: false, saved: None, applied: None, count: 0 } }

    /// Sets `file` as wallpaper. The first time, it saves the previous one.
    pub fn set_file(&mut self, file: &Path, style: i32) -> Result<(), String> {
        let im = Image::from_file(file)?;
        self.set_image(&im, style)
    }

    /// Keeps its own copy of the image so the wallpaper does not depend on the project.
    pub fn set_image(&mut self, im: &Image, style: i32) -> Result<(), String> {
        self.count += 1;
        if self.headless { self.applied = Some(PathBuf::from(format!("test-{}x{}-{}.png", im.w, im.h, self.count))); return Ok(()); }
        if !cfg!(windows) { return Err("Changing the wallpaper is only available on Windows".into()); }
        let dir = folder(); std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // If a backup remains from a run that closed badly, that is still the original.
        if self.saved.is_none() {
            let s = match read_backup() { Some(s) => s, None => { let s = sys::current()?; std::fs::write(backup(), format!("{}\n{}\n{}\n", s.file, s.style, s.tile)).map_err(|e| e.to_string())?; s } };
            self.saved = Some(s);
        }
        // The name alternates so Windows notices the change.
        let path = dir.join(format!("wallpaper_{}.png", self.count % 2));
        im.save_png(&path)?;
        let (st, tile) = style_values(style);
        sys::apply(&path.display().to_string(), st, tile)?;
        self.applied = Some(path);
        Ok(())
    }

    /// Goes back to the wallpaper from before the first change.
    pub fn restore(&mut self) -> Result<(), String> {
        self.applied = None;
        if self.headless { return Ok(()); }
        let Some(s) = self.saved.take().or_else(read_backup) else { return Ok(()) };
        sys::apply(&s.file, &s.style, &s.tile)?;
        let _ = std::fs::remove_file(backup());
        Ok(())
    }

    /// Called when the application ends.
    pub fn finish(&mut self) {
        if self.saved.is_none() { return; }
        if self.keep { self.saved = None; let _ = std::fs::remove_file(backup()); } else { let _ = self.restore(); }
    }

    pub fn current(&self) -> String {
        if let Some(p) = &self.applied { return p.display().to_string(); }
        if self.headless { String::new() } else { sys::current().map_or(String::new(), |s| s.file) }
    }
}
impl Drop for Wall { fn drop(&mut self) { self.finish(); } }

#[cfg(windows)]
mod sys {
    use super::Saved;
    use winreg::{enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE}, RegKey};
    #[link(name = "user32")]
    extern "system" { fn SystemParametersInfoW(action: u32, param: u32, data: *mut core::ffi::c_void, flags: u32) -> i32; }
    const SET: u32 = 0x0014; const GET: u32 = 0x0073; const SAVE_AND_NOTIFY: u32 = 3;
    const KEY: &str = "Control Panel\\Desktop";
    pub fn current() -> Result<Saved, String> {
        let mut buf = [0u16; 1024];
        // SAFETY: the buffer has the size declared in `param`.
        let ok = unsafe { SystemParametersInfoW(GET, buf.len() as u32, buf.as_mut_ptr().cast(), 0) };
        if ok == 0 { return Err("Windows did not report the current wallpaper".into()); }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_READ).map_err(|e| e.to_string())?;
        Ok(Saved { file: String::from_utf16_lossy(&buf[..end]), style: k.get_value("WallpaperStyle").unwrap_or_else(|_| "10".into()), tile: k.get_value("TileWallpaper").unwrap_or_else(|_| "0".into()) })
    }
    pub fn apply(file: &str, style: &str, tile: &str) -> Result<(), String> {
        let k = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(KEY, KEY_WRITE).map_err(|e| e.to_string())?;
        k.set_value("WallpaperStyle", &style).map_err(|e| e.to_string())?;
        k.set_value("TileWallpaper", &tile).map_err(|e| e.to_string())?;
        let mut w: Vec<u16> = file.encode_utf16().chain([0]).collect();
        // SAFETY: zero-terminated UTF-16 string, alive during the call.
        let ok = unsafe { SystemParametersInfoW(SET, 0, w.as_mut_ptr().cast(), SAVE_AND_NOTIFY) };
        if ok == 0 { Err("Windows rejected the wallpaper change".into()) } else { Ok(()) }
    }
}
#[cfg(not(windows))]
mod sys {
    use super::Saved;
    pub fn current() -> Result<Saved, String> { Err("Only available on Windows".into()) }
    pub fn apply(_: &str, _: &str, _: &str) -> Result<(), String> { Err("Only available on Windows".into()) }
}
