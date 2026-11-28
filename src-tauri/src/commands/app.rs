use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::State;

use crate::app::config::{EmulatorConfig, Settings};
use crate::app::paths::{self, Paths};
use crate::app::state::AppState;
use crate::error::{AppError, Result};
use crate::pokemon::data::{data, SpeciesInfo};
use crate::pokemon::formats::{capabilities, FormatCapability};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub os: String,
    pub paths: Paths,
    pub first_run: bool,
    pub notices: Vec<String>,
}

#[tauri::command]
pub async fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo> {
    let notices = std::mem::take(
        &mut *state
            .startup_notices
            .lock()
            .unwrap_or_else(|p| p.into_inner()),
    );
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        paths: state.paths.clone(),
        first_run: state.first_run,
        notices,
    })
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<Settings> {
    Ok(state.settings())
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings> {
    let mut s = settings;
    s.version = crate::app::config::SETTINGS_VERSION;
    if !["light", "dark", "system"].contains(&s.general.theme.as_str()) {
        return Err(AppError::invalid("Unknown theme"));
    }
    s.save(&state.paths.settings_file)?;
    *state.settings.write().unwrap_or_else(|p| p.into_inner()) = s.clone();
    Ok(s)
}

#[tauri::command]
pub async fn get_emulator_config(state: State<'_, AppState>) -> Result<EmulatorConfig> {
    Ok(state.emulator_config())
}

#[tauri::command]
pub async fn save_emulator_config(
    state: State<'_, AppState>,
    config: EmulatorConfig,
) -> Result<EmulatorConfig> {
    let mut c = config;
    c.retroarch_path = c.retroarch_path.filter(|p| !p.trim().is_empty());
    c.cores_dir = c.cores_dir.filter(|p| !p.trim().is_empty());
    if let Some(dir) = &c.cores_dir {
        if !Path::new(dir).is_dir() {
            return Err(AppError::invalid(format!(
                "Core directory {dir} does not exist."
            )));
        }
    }
    c.save(&state.paths.emulator_config_file)?;
    *state.emulator.write().unwrap_or_else(|p| p.into_inner()) = c.clone();
    Ok(c)
}

/// Change where the Pokémon Center folder lives (applies after restart).
#[tauri::command]
pub async fn set_library_location(path: Option<String>) -> Result<String> {
    match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => {
            let root = Path::new(&p).to_path_buf();
            Paths::new(root.clone()).ensure_layout()?;
            paths::set_custom_root(Some(&root))?;
            Ok(format!("Library location set to {}. Restart Pokémon Center to use it. Existing data was not moved.", root.display()))
        }
        None => {
            paths::set_custom_root(None)?;
            Ok(format!(
                "Library location reset to {}. Restart to apply.",
                paths::default_root().display()
            ))
        }
    }
}

#[tauri::command]
pub async fn get_species_list() -> Result<Vec<SpeciesInfo>> {
    Ok(data().species.clone())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageItem {
    pub label: String,
    pub path: String,
    pub bytes: u64,
    pub files: u64,
}

fn dir_size(p: &Path) -> (u64, u64) {
    let mut bytes = 0;
    let mut files = 0;
    if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            let path = e.path();
            if path.is_dir() {
                let (b, f) = dir_size(&path);
                bytes += b;
                files += f;
            } else if let Ok(m) = e.metadata() {
                bytes += m.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub capabilities: Vec<FormatCapability>,
    pub storage: Vec<StorageItem>,
    pub log_tail: Vec<String>,
    pub database_version: u32,
    pub retroarch_running: bool,
    pub counts: serde_json::Value,
}

#[tauri::command]
pub async fn get_diagnostics(state: State<'_, AppState>) -> Result<Diagnostics> {
    let p = &state.paths;
    let storage = [
        ("Games", &p.games),
        ("Saves", &p.saves),
        ("Vault", &p.vault),
        ("Backups", &p.backups),
        ("Artwork", &p.artwork),
        ("Database & metadata", &p.data),
    ]
    .into_iter()
    .map(|(label, path)| {
        let (bytes, files) = dir_size(path);
        StorageItem {
            label: label.into(),
            path: path.to_string_lossy().into(),
            bytes,
            files,
        }
    })
    .collect();
    let log = std::fs::read_to_string(p.logs.join("pokemon-center.log")).unwrap_or_default();
    let mut tail: Vec<String> = log.lines().rev().take(200).map(str::to_string).collect();
    tail.reverse();
    let conn = state.db();
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
    let counts = serde_json::json!({
        "games": count("SELECT COUNT(*) FROM games WHERE missing=0"),
        "vaultPokemon": count("SELECT COUNT(*) FROM vault_pokemon"),
        "backups": count("SELECT COUNT(*) FROM backups"),
        "transfers": count("SELECT COUNT(*) FROM transfers WHERE status='committed'"),
        "playSessions": count("SELECT COUNT(*) FROM play_sessions"),
    });
    let database_version: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    Ok(Diagnostics {
        capabilities: capabilities(),
        storage,
        log_tail: tail,
        database_version,
        retroarch_running: crate::emulator::retroarch::any_retroarch_running(),
        counts,
    })
}

/// Online integrity check of the SQLite database.
#[tauri::command]
pub async fn check_database(state: State<'_, AppState>) -> Result<String> {
    let conn = state.db();
    let r: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    Ok(r)
}

/// Snapshot the database into Data/backups/database/.
#[tauri::command]
pub async fn backup_database(state: State<'_, AppState>) -> Result<String> {
    let dir = state.paths.backups.join("database");
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(format!(
        "pokemon-center-{}.db",
        crate::time::Utc::now().compact()
    ));
    let conn = state.db();
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy()])?;
    Ok(dest.to_string_lossy().into())
}

// ── Opening folders, files and links (validated in Rust) ─────────────
//
// The web view has no opener/filesystem permissions of its own. These commands
// only open locations inside the Pokémon Center folder (plus the emulator save
// folders it reads) and a fixed allowlist of websites.

fn emulator_dirs() -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return vec![];
    };
    [
        ".local/share/azahar-emu",
        ".local/share/citra-emu",
        ".local/share/lime3ds-emu",
        ".var/app/org.azahar_emu.Azahar",
        ".var/app/org.citra_emu.citra",
        ".var/app/io.github.lime3ds.Lime3DS",
        "Library/Application Support/Azahar",
        "Library/Application Support/Citra",
    ]
    .iter()
    .map(|d| home.join(d))
    .collect()
}

/// Resolve a user-supplied path and accept it only inside allowed roots.
fn allowed_path(state: &AppState, path: &str, allow_emulators: bool) -> Result<PathBuf> {
    let p = Path::new(path)
        .canonicalize()
        .map_err(|_| AppError::not_found(format!("{path} does not exist.")))?;
    let root = state
        .paths
        .root
        .canonicalize()
        .unwrap_or_else(|_| state.paths.root.clone());
    let ok = p.starts_with(&root)
        || (allow_emulators
            && emulator_dirs()
                .iter()
                .any(|d| d.canonicalize().map(|d| p.starts_with(d)).unwrap_or(false)));
    if !ok {
        return Err(AppError::new(
            "forbidden",
            "Only locations inside the Pokémon Center folder can be opened.",
        ));
    }
    Ok(p)
}

#[tauri::command]
pub async fn open_folder(state: State<'_, AppState>, path: String) -> Result<()> {
    let p = allowed_path(&state, &path, false)?;
    if !p.is_dir() {
        return Err(AppError::invalid("Not a folder."));
    }
    tauri_plugin_opener::open_path(p, None::<&str>)
        .map_err(|e| AppError::new("open", e.to_string()))
}

#[tauri::command]
pub async fn reveal_path(state: State<'_, AppState>, path: String) -> Result<()> {
    let p = allowed_path(&state, &path, true)?;
    tauri_plugin_opener::reveal_item_in_dir(p).map_err(|e| AppError::new("open", e.to_string()))
}

const EXTERNAL_HOSTS: [&str; 2] = ["retroachievements.org", "www.retroachievements.org"];

#[tauri::command]
pub async fn open_external(url: String) -> Result<()> {
    let parsed = reqwest::Url::parse(&url).map_err(|_| AppError::invalid("Invalid link."))?;
    if parsed.scheme() != "https"
        || !parsed
            .host_str()
            .map(|h| EXTERNAL_HOSTS.contains(&h))
            .unwrap_or(false)
    {
        return Err(AppError::new("forbidden", "This link is not allowed."));
    }
    tauri_plugin_opener::open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| AppError::new("open", e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_outside_the_library_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let state = AppState::init_at(tmp.path().join("Pokemon Center")).unwrap();
        assert!(allowed_path(&state, &state.paths.games.to_string_lossy(), false).is_ok());
        let outside = tmp.path().join("elsewhere");
        std::fs::create_dir_all(&outside).unwrap();
        assert_eq!(
            allowed_path(&state, &outside.to_string_lossy(), false)
                .unwrap_err()
                .code,
            "forbidden"
        );
        let sneaky = state.paths.games.join("../../elsewhere");
        assert_eq!(
            allowed_path(&state, &sneaky.to_string_lossy(), false)
                .unwrap_err()
                .code,
            "forbidden"
        );
    }
}
