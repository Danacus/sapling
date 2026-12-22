//! What both speech tests need and cannot ask Tauri for.

use std::path::PathBuf;

/// Tauri's app-data directory for `app.sapling.desktop`; `SAPLING_APP_DATA`
/// overrides it.
pub fn app_data_dir() -> Option<PathBuf> {
    const IDENTIFIER: &str = "app.sapling.desktop";

    if let Some(overridden) = std::env::var_os("SAPLING_APP_DATA") {
        return Some(PathBuf::from(overridden));
    }
    if cfg!(target_os = "windows") {
        return std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join(IDENTIFIER));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if cfg!(target_os = "macos") {
        return Some(home.join("Library/Application Support").join(IDENTIFIER));
    }
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    Some(data.join(IDENTIFIER))
}
