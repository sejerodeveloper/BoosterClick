//! Things asked of the operating system: links, notifications, speech, printing and message boxes.
//! Text written by a game never becomes part of a command line that a shell reads.
use std::process::{Child, Command, Stdio};

/// Change asked for the game window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WindowCmd { Size(f32, f32), Pos(f32, f32), Top(bool), Minimize, Restore, Maximize, Dock(u8, f32) }

fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
}
fn start(c: &mut Command) -> Result<Child, String> { quiet(c).spawn().map_err(|e| e.to_string()) }
/// Waits for the process in the background so it does not linger.
fn detach(c: &mut Command) -> Result<(), String> { let mut child = start(c)?; std::thread::spawn(move || { let _ = child.wait(); }); Ok(()) }
/// Fixed script; the texts travel in environment variables.
fn powershell(script: &str, vars: &[(&str, &str)]) -> Command { let mut c = Command::new("powershell"); c.args(["-NoProfile", "-NonInteractive", "-Command", script]); for (k, v) in vars { c.env(k, v); } c }

pub fn open(target: &str) -> Result<(), String> {
    if cfg!(windows) { detach(Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(target)) }
    else if cfg!(target_os = "macos") { detach(Command::new("open").arg(target)) }
    else { detach(Command::new("xdg-open").arg(target)) }
}
/// Only web and mail addresses: anything else could run a program.
pub fn safe_link(u: &str) -> bool { let l = u.to_ascii_lowercase(); (l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:")) && !u.chars().any(|c| c.is_control() || c == ' ' || c == '"') }
/// Documents that are opened, not executed.
pub fn safe_document(p: &std::path::Path) -> bool { p.is_dir() || p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["txt", "log", "csv", "json", "ini", "pdf", "png", "jpg", "jpeg", "gif", "bmp", "wav", "mp3", "ogg"].contains(&e.to_ascii_lowercase().as_str())) }

pub fn notify(title: &str, body: &str) -> Result<(), String> {
    if cfg!(windows) { detach(&mut powershell("Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $n = New-Object System.Windows.Forms.NotifyIcon; $n.Icon = [System.Drawing.SystemIcons]::Information; $n.Visible = $true; $n.ShowBalloonTip(5000, $env:BC_TITLE, $env:BC_BODY, 'Info'); Start-Sleep -Seconds 6; $n.Dispose()", &[("BC_TITLE", title), ("BC_BODY", body)])) }
    else if cfg!(target_os = "macos") { detach(Command::new("osascript").args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", "--", title, body])) }
    else { detach(Command::new("notify-send").arg("--").args([title, body])) }
}
pub fn speak(text: &str) -> Result<Child, String> {
    if cfg!(windows) { start(&mut powershell("Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak($env:BC_TEXT)", &[("BC_TEXT", text)])) }
    else if cfg!(target_os = "macos") { start(Command::new("say").arg("--").arg(text)) }
    else { start(Command::new("espeak").arg("--").arg(text)) }
}
pub fn print(file: &std::path::Path) -> Result<(), String> {
    if cfg!(windows) { detach(Command::new("notepad").arg("/p").arg(file)) } else { detach(Command::new("lp").arg("--").arg(file)) }
}
