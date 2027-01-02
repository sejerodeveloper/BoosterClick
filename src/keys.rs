//! The user's own API keys for the online extensions. They live on this computer, never inside a project or an
//! exported game, so sharing either does not share the keys.
use std::{collections::BTreeMap, path::PathBuf};

pub type Keys = BTreeMap<String, String>;
/// Name of each setting, what it is and whether it is secret.
pub const FIELDS: [(&str, &str, bool); 12] = [
    ("steam.key", "Steam Web API key", true), ("steam.publisher", "Steam publisher key (only to unlock achievements)", true),
    ("mercadopago.token", "Mercado Pago access token", true), ("stripe.key", "Stripe secret key", true),
    ("supabase.url", "Supabase project URL", false), ("supabase.key", "Supabase API key", true),
    ("firebase.url", "Firebase Realtime Database URL", false), ("firebase.key", "Firebase auth token", true),
    ("ads.url", "Address of your ad server", false), ("ads.key", "Ad server key", true),
    ("api.key", "Key for the Web API object", true), ("ffmpeg.path", "FFmpeg program (for video), if it is not installed system-wide", false),
];
const NEAR_GAME: &str = "boosterclick-keys.json";

fn user_file() -> Option<PathBuf> { Some(PathBuf::from(std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME"))?).join("BoosterClick").join("api-keys.json")) }
fn read(p: PathBuf) -> Keys { std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
/// The keys saved by this user, and over them those of a file next to the game.
pub fn load() -> Keys {
    let mut k = user_file().map(read).unwrap_or_default();
    if let Some(dir) = std::env::current_exe().ok().as_deref().and_then(std::path::Path::parent) { k.extend(read(dir.join(NEAR_GAME))); }
    k.retain(|_, v| !v.trim().is_empty()); k
}
pub fn saved() -> Keys { user_file().map(read).unwrap_or_default() }
pub fn save(k: &Keys) -> Result<(), String> {
    let p = user_file().ok_or("There is no user folder")?; if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(|e| e.to_string())?; }
    let mut k = k.clone(); k.retain(|_, v| !v.trim().is_empty());
    std::fs::write(&p, serde_json::to_vec_pretty(&k).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // Only this user may read it.
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)); }
    Ok(())
}
