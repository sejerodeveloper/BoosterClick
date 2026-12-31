//! Looks for a newer installer in the GitHub releases.
//!
//! Only the installer workflow sets `BOOSTERCLICK_VERSION`, so builds made by
//! hand have no version and never check on their own.
use super::*;
use std::sync::mpsc::{channel, Receiver};

pub const VERSION: Option<&str> = option_env!("BOOSTERCLICK_VERSION");
const API: &str = "https://api.github.com/repos/sejerodeveloper/BoosterClick/releases/latest";
const PAGE: &str = "https://github.com/sejerodeveloper/BoosterClick/releases/latest";
const ASSET: &str = "BoosterClick-Setup.exe";

#[derive(Clone, Debug, PartialEq)] pub struct Release { pub version: String, pub page: String, pub download: String }

#[derive(Default)] pub struct Updater { rx: Option<Receiver<Result<Release, String>>>, pub(crate) found: Option<Release>, message: Option<String>, manual: bool }

fn numbers(v: &str) -> Option<Vec<u64>> { v.trim().trim_start_matches('v').split('.').map(|x| x.parse().ok()).collect() }
/// Whether release `latest` is newer than the running `current`.
pub fn newer(latest: &str, current: &str) -> bool { matches!((numbers(latest), numbers(current)), (Some(a), Some(b)) if a > b) }
/// Reads the answer of the "latest release" endpoint.
pub fn parse(json: &str) -> Result<Release, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().filter(|t| numbers(t).is_some()).ok_or("The latest release has no version number")?;
    // Links are only followed if they point to this project on GitHub.
    let ours = |u: &str| u.starts_with("https://github.com/sejerodeveloper/") && u.to_lowercase().contains("/boosterclick/");
    let page = v["html_url"].as_str().filter(|u| ours(u)).unwrap_or(PAGE);
    let download = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == ASSET).and_then(|a| a["browser_download_url"].as_str()).filter(|u| ours(u)).ok_or("The latest release has no installer yet")?;
    Ok(Release { version: tag.trim_start_matches('v').into(), page: page.into(), download: download.into() })
}
fn fetch() -> Result<Release, String> {
    let r = ureq::get(API).set("User-Agent", "BoosterClick").set("Accept", "application/vnd.github+json").timeout(std::time::Duration::from_secs(10)).call().map_err(|e| e.to_string())?;
    parse(&r.into_string().map_err(|e| e.to_string())?)
}

impl Updater {
    /// Asks GitHub in the background. A `manual` check also reports "up to date" and errors.
    pub fn check(&mut self, ctx: &egui::Context, manual: bool) {
        self.manual |= manual; if self.rx.is_some() { return; }
        let (tx, rx) = channel(); let ctx = ctx.clone(); self.rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(fetch()); ctx.request_repaint(); });
    }
    /// Takes the answer when it arrives. `skipped` is a version the person chose not to see again.
    fn receive(&mut self, current: Option<&str>, skipped: &str) {
        let Some(answer) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.rx = None; let manual = std::mem::take(&mut self.manual);
        match answer {
            Ok(r) if current.map_or(manual, |c| newer(&r.version, c)) => if manual || r.version != skipped { self.found = Some(r); },
            Ok(_) => if manual { self.message = Some(format!("BoosterClick {} is the latest version.", current.unwrap_or_default())); },
            Err(e) => if manual { self.message = Some(format!("Could not check for updates:\n{e}")); },
        }
    }
}

impl Editor {
    pub(crate) fn update_window(&mut self, ctx: &egui::Context) {
        self.updater.receive(VERSION, &self.prefs.skipped_version);
        if let Some(m) = self.updater.message.clone() { egui::Window::new("Updates").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| { ui.label(m); if ui.button("Close").clicked() { self.updater.message = None; } }); }
        let Some(r) = self.updater.found.clone() else { return }; let mut close = false;
        egui::Window::new("Update available").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.strong(format!("BoosterClick {} is available.", r.version));
            ui.label(match VERSION { Some(c) => format!("You have version {c}."), None => "This copy was built by hand, so it has no version number.".into() });
            ui.label("Save your project, then run the downloaded installer: it updates this copy and keeps your settings.");
            ui.horizontal(|ui| {
                if ui.button("Download installer").clicked() { ctx.open_url(egui::OpenUrl::new_tab(&r.download)); self.status = format!("Downloading BoosterClick {} in your browser", r.version); close = true; }
                if ui.button("Release notes").clicked() { ctx.open_url(egui::OpenUrl::new_tab(&r.page)); }
                if ui.button("Skip this version").clicked() { self.prefs.skipped_version = r.version.clone(); self.save_prefs(); close = true; }
                if ui.button("Later").clicked() { close = true; }
            });
        });
        if close { self.updater.found = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn compares_release_numbers() { assert!(newer("v0.1.10", "0.1.9")); assert!(newer("0.2.0", "0.1.99")); assert!(!newer("v0.1.4", "0.1.4")); assert!(!newer("v0.1.3", "0.1.4")); assert!(!newer("nightly", "0.1.4")); }
    #[test] fn reads_the_latest_release() {
        let base = "https://github.com/sejerodeveloper/BoosterClick/releases";
        let json = format!(r#"{{"tag_name":"v0.1.7","html_url":"{base}/tag/v0.1.7","assets":[{{"name":"BoosterClick-Setup.exe","browser_download_url":"{base}/download/v0.1.7/BoosterClick-Setup.exe"}}]}}"#);
        let r = parse(&json).unwrap(); assert_eq!(r.version, "0.1.7"); assert!(r.download.ends_with("v0.1.7/BoosterClick-Setup.exe"));
        assert!(parse(r#"{"tag_name":"v0.1.7","assets":[]}"#).is_err());
        assert!(parse(&json.replace("https://github.com/sejerodeveloper", "https://example.com")).is_err(), "foreign links are refused");
    }
    #[test] fn only_offers_newer_or_wanted_versions() {
        let answer = |current: Option<&str>, skipped: &str, manual: bool| { let (tx, rx) = channel(); tx.send(Ok(Release { version: "0.1.7".into(), page: String::new(), download: String::new() })).unwrap(); let mut u = Updater { rx: Some(rx), manual, ..Default::default() }; u.receive(current, skipped); (u.found.is_some(), u.message.is_some()) };
        assert_eq!(answer(Some("0.1.6"), "", false), (true, false)); assert_eq!(answer(Some("0.1.6"), "0.1.7", false), (false, false)); assert_eq!(answer(Some("0.1.6"), "0.1.7", true), (true, false));
        assert_eq!(answer(Some("0.1.7"), "", false), (false, false)); assert_eq!(answer(Some("0.1.7"), "", true), (false, true)); assert_eq!(answer(None, "", false), (false, false));
    }
}
