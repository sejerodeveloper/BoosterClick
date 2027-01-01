//! Exports a project as a standalone game: a copy of the program for the chosen system with the project inside.
use crate::model::App;
use std::{io::{Read, Write}, path::{Path, PathBuf}};

const MAGIC: &[u8; 8] = b"BCLKGAME";
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Target { Windows, Linux, MacArm, MacIntel }
pub const TARGETS: [Target; 4] = [Target::Windows, Target::Linux, Target::MacArm, Target::MacIntel];
impl Target {
    pub fn label(self) -> &'static str { match self { Self::Windows => "Windows (64-bit)", Self::Linux => "Linux (64-bit)", Self::MacArm => "macOS (Apple silicon)", Self::MacIntel => "macOS (Intel)" } }
    /// Name of the file with the player for this system in every release.
    pub fn asset(self) -> &'static str { match self { Self::Windows => "boosterclick-windows-x86_64.exe", Self::Linux => "boosterclick-linux-x86_64", Self::MacArm => "boosterclick-macos-aarch64", Self::MacIntel => "boosterclick-macos-x86_64" } }
    pub fn host() -> Option<Self> { match (std::env::consts::OS, std::env::consts::ARCH) { ("windows", "x86_64") => Some(Self::Windows), ("linux", "x86_64") => Some(Self::Linux), ("macos", "aarch64") => Some(Self::MacArm), ("macos", "x86_64") => Some(Self::MacIntel), _ => None } }
    fn suffix(self) -> &'static str { match self { Self::Windows => "windows.exe", Self::Linux => "linux.zip", Self::MacArm => "macos-arm64.zip", Self::MacIntel => "macos-intel.zip" } }
    /// Checks the header, so a web error page or another system's file is never used as a player.
    fn matches(self, b: &[u8]) -> bool { match self { Self::Windows => b.starts_with(b"MZ"), Self::Linux => b.starts_with(b"\x7fELF"), _ => b.starts_with(&[0xcf, 0xfa, 0xed, 0xfe]) } }
}
/// Project and the font files it uses, so text looks the same on every system.
#[derive(serde::Serialize, serde::Deserialize)]
struct Payload { app: App, fonts: Vec<crate::model::SoundData> }

pub fn pack(app: &App) -> Result<Vec<u8>, String> {
    let mut app = app.clone(); app.collect_garbage();
    let mut names: Vec<String> = app.objects.iter().map(|o| o.text("font")).filter(|f| !f.is_empty()).collect(); names.sort(); names.dedup();
    let fonts = names.iter().flat_map(|n| crate::gfx::font_files(n)).map(|(name, data)| crate::model::SoundData { name, data: std::sync::Arc::new(data) }).collect();
    let json = serde_json::to_vec(&Payload { app, fonts }).map_err(|e| e.to_string())?;
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::default());
    z.write_all(&json).map_err(|e| e.to_string())?; let mut b = z.finish().map_err(|e| e.to_string())?;
    let n = b.len() as u64; b.extend(n.to_le_bytes()); b.extend(MAGIC); Ok(b)
}
/// Reads the project at the end of a program or data file. `None` if it holds none.
/// The mark may be followed by a digital signature added after exporting.
pub fn unpack(b: &[u8]) -> Option<Result<App, String>> {
    // Skipping matches with an impossible size keeps the constant above from being taken for a mark.
    let from = b.len().saturating_sub(64 << 10);
    let (start, end) = (from..b.len().saturating_sub(7)).rev().filter(|i| &b[*i..*i + 8] == MAGIC).find_map(|i| { let e = i.checked_sub(8)?; let n = u64::from_le_bytes(b[e..i].try_into().ok()?) as usize; let s = e.checked_sub(n)?; (n > 2 && b[s] == 0x78).then_some((s, e)) })?;
    let mut json = vec![];
    Some(flate2::read::ZlibDecoder::new(&b[start..end]).read_to_end(&mut json).map_err(|e| e.to_string()).and_then(|_| serde_json::from_slice::<Payload>(&json).map_err(|e| e.to_string())).map(|p| { crate::gfx::embed_fonts(p.fonts.into_iter().map(|f| (f.name, f.data)).collect()); p.app }))
}
/// Project carried by the running program, if it is an exported game.
pub fn embedded() -> Option<Result<App, String>> {
    let exe = std::env::current_exe().ok()?;
    if let Some(d) = exe.parent().and_then(|p| p.parent()) { if let Ok(b) = std::fs::read(d.join("Resources/game.dat")) { return unpack(&b); } }
    unpack(&std::fs::read(exe).ok()?)
}
/// Folder for the files a game reads and writes: next to it if possible, else the user's own data.
pub fn game_dir(name: &str) -> PathBuf {
    let own = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if !cfg!(target_os = "macos") { if let Some(d) = own { let t = d.join(".bclick-write-test"); if std::fs::write(&t, b"").is_ok() { let _ = std::fs::remove_file(t); return d; } } }
    let home = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).map_or_else(std::env::temp_dir, PathBuf::from);
    let d = if cfg!(target_os = "macos") { home.join("Library/Application Support") } else if cfg!(windows) { home } else { home.join(".local/share") }.join(file_name(name));
    let _ = std::fs::create_dir_all(&d); d
}
pub fn file_name(n: &str) -> String { let s: String = n.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect(); let s = s.trim_matches([' ', '.']); if s.is_empty() { "Game".into() } else { s.into() } }

/// Program used as base for a system: this one, one in the `players` folder, or a download.
fn player(t: Target) -> Result<Vec<u8>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if Target::host() == Some(t) { return std::fs::read(exe).map_err(|e| e.to_string()); }
    let version = crate::editor::update::VERSION; let cache = std::env::temp_dir().join("boosterclick-players").join(version.unwrap_or("latest"));
    for d in [exe.with_file_name("players"), cache.clone()] { if let Ok(b) = std::fs::read(d.join(t.asset())) { if t.matches(&b) { return Ok(b); } } }
    let base = "https://github.com/sejerodeveloper/BoosterClick/releases"; let url = match version { Some(v) => format!("{base}/download/v{v}/{}", t.asset()), None => format!("{base}/latest/download/{}", t.asset()) };
    let mut b = vec![]; ureq::get(&url).set("User-Agent", "BoosterClick").timeout(std::time::Duration::from_secs(300)).call().map_err(|e| format!("Could not download the {} player: {e}", t.label()))?.into_reader().take(512 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
    if !t.matches(&b) { return Err(format!("The downloaded {} player is not valid", t.label())); }
    if version.is_some() { let _ = std::fs::create_dir_all(&cache); let _ = std::fs::write(cache.join(t.asset()), &b); }
    Ok(b)
}
pub fn export(app: &App, t: Target, dir: &Path) -> Result<PathBuf, String> { build(app, t, player(t)?, dir) }
/// Puts the icon of the application inside a Windows program.
fn with_icon(exe: Vec<u8>, icon: &crate::model::Image) -> Result<Vec<u8>, String> {
    let i = crate::gfx::resize(icon, 256, 256, true); let picture = image::RgbaImage::from_raw(i.w, i.h, i.px).ok_or("Could not set the icon")?;
    let e = |e: &dyn std::fmt::Display| format!("Could not set the icon: {e}");
    let mut program = editpe::Image::parse(exe).map_err(|x| e(&x))?; let mut resources = program.resource_directory().cloned().unwrap_or_default();
    resources.set_main_icon(image::DynamicImage::ImageRgba8(picture)).map_err(|x| e(&x))?; program.set_resource_directory(resources).map_err(|x| e(&x))?; Ok(program.data().to_vec())
}
/// Joins the player and the project. Linux and macOS go in a ZIP to keep the permission to run.
pub fn build(app: &App, t: Target, mut exe: Vec<u8>, dir: &Path) -> Result<PathBuf, String> {
    let name = file_name(&app.name); let data = pack(app)?; let out = dir.join(format!("{name}-{}", t.suffix()));
    if t == Target::Windows { if let Some(i) = app.images.get(&app.icon) { exe = with_icon(exe, i)?; } exe.extend(data); return std::fs::write(&out, exe).map(|_| out).map_err(|e| e.to_string()); }
    let mut z = zip::ZipWriter::new(std::fs::File::create(&out).map_err(|e| e.to_string())?);
    let mut add = |n: String, mode: u32, b: &[u8]| -> Result<(), String> { z.start_file(n, zip::write::SimpleFileOptions::default().unix_permissions(mode).large_file(b.len() > 1 << 31)).map_err(|e| e.to_string())?; z.write_all(b).map_err(|e| e.to_string()) };
    if t == Target::Linux { exe.extend(data); add(format!("{name}/{name}"), 0o755, &exe)?; }
    else {
        // Data stays outside the program: appending to it would break its signature.
        let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;"); let id: String = name.chars().filter(char::is_ascii_alphanumeric).collect(); let c = format!("{name}.app/Contents");
        let mut icon = String::new();
        if let Some(i) = app.images.get(&app.icon) { let i = crate::gfx::resize(i, 256, 256, true); let mut png = std::io::Cursor::new(vec![]); image::write_buffer_with_format(&mut png, &i.px, 256, 256, image::ColorType::Rgba8, image::ImageFormat::Png).map_err(|e| e.to_string())?; let png = png.into_inner(); let mut b = b"icns".to_vec(); b.extend((png.len() as u32 + 16).to_be_bytes()); b.extend(b"ic08"); b.extend((png.len() as u32 + 8).to_be_bytes()); b.extend(png); add(format!("{c}/Resources/icon.icns"), 0o644, &b)?; icon = "<key>CFBundleIconFile</key><string>icon</string>".into(); }
        let plist = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>CFBundleName</key><string>{0}</string><key>CFBundleExecutable</key><string>game</string><key>CFBundleIdentifier</key><string>game.boosterclick.g{id}</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>{1}</string><key>NSHighResolutionCapable</key><true/>{icon}</dict></plist>\n", x(&name), x(&app.version));
        add(format!("{c}/Info.plist"), 0o644, plist.as_bytes())?; add(format!("{c}/MacOS/game"), 0o755, &exe)?; add(format!("{c}/Resources/game.dat"), 0o644, &data)?;
    }
    z.finish().map_err(|e| e.to_string())?; Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// The test program itself gets an icon and has to keep working.
    #[cfg(windows)]
    #[test] fn a_program_with_an_icon_still_runs() { let exe = with_icon(std::fs::read(std::env::current_exe().unwrap()).unwrap(), &crate::model::Image::filled(32, 32, [200, 30, 30, 255])).unwrap(); let p = std::env::temp_dir().join(format!("bclick-icon-{}.exe", std::process::id())); std::fs::write(&p, exe).unwrap(); assert!(std::process::Command::new(&p).arg("--list").output().unwrap().status.success()); let _ = std::fs::remove_file(p); }
    #[test] fn a_project_survives_inside_the_program() { let a = crate::demo::demo(); let mut b = b"MZ program BCLKGAME".to_vec(); assert!(unpack(&b).is_none()); b.extend(pack(&a).unwrap()); b.extend(b"signature"); let c = unpack(&b).unwrap().unwrap(); assert_eq!((c.name, c.frames), (a.name, a.frames)); }
    #[test] fn packages_keep_the_permission_to_run() { let d = std::env::temp_dir().join(format!("bclick-exp-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let a = crate::demo::demo(); for t in [Target::Linux, Target::MacArm] { let p = build(&a, t, vec![1; 50], &d).unwrap(); let mut z = zip::ZipArchive::new(std::fs::File::open(p).unwrap()).unwrap(); assert!((0..z.len()).any(|i| z.by_index(i).unwrap().unix_mode().unwrap() & 0o111 == 0o111)); } }
}
