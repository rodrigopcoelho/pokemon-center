use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app::state::AppState;
use crate::database::repository::{self as repo, PlaySession};
use crate::emulator::cores::{self, InstalledCore, KnownCore, KNOWN_CORES};
use crate::emulator::launcher::{self, LaunchCheck};
use crate::emulator::retroarch::{self, RetroArchInstall};
use crate::error::{AppError, Result};
use crate::library::catalog::{CatalogEntry, CATALOG};
use crate::library::game::{Game, GameOverrides};
use crate::library::hacks::{self, HackEntry, HackSaveCheck, HACKS};
use crate::library::scanner::{self, ScanReport};
use crate::pokemon::formats::TrainerSummary;
use crate::pokemon::pokedex;
use crate::saves::atomic::atomic_write;
use crate::saves::backup::{self, BackupReason, BackupRecord};
use crate::saves::manager::{self, SaveFileInfo};

pub fn run_scan(state: &AppState) -> Result<ScanReport> {
    let _guard = state.scan_lock.lock().unwrap_or_else(|p| p.into_inner());
    let auto = state.settings().general.auto_organize;
    // Hold the database lock only briefly: reading/moving/hashing ROMs can take
    // seconds on a large library and must not block the UI.
    let known = scanner::known_files(&state.db())?;
    let prepared = scanner::prepare(&state.paths, auto, &known);
    let report = scanner::apply(&state.db(), prepared)?;
    log::info!(
        "scan: {} games, +{} added, {} updated, {} moved, {} missing",
        report.total,
        report.added.len(),
        report.updated.len(),
        report.moved.len(),
        report.missing.len()
    );
    Ok(report)
}

#[tauri::command]
pub async fn rescan_library(app: AppHandle) -> Result<ScanReport> {
    let report = tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let r = run_scan(&state);
        if let Ok(rep) = &r {
            let _ = app.emit("library-changed", rep.clone());
        }
        r
    })
    .await
    .map_err(|e| AppError::new("internal", e.to_string()))??;
    Ok(report)
}

#[tauri::command]
pub async fn list_games(state: State<'_, AppState>) -> Result<Vec<Game>> {
    repo::list_games(&state.db())
}

#[tauri::command]
pub async fn list_catalog() -> Result<Vec<CatalogEntry>> {
    Ok(CATALOG.to_vec())
}

#[tauri::command]
pub async fn list_hack_catalog() -> Result<Vec<HackEntry>> {
    Ok(HACKS.to_vec())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSummary {
    pub layout: String,
    pub trainer: TrainerSummary,
    pub party_count: usize,
    pub box_count: usize,
    pub pokemon_count: usize,
    pub dex_owned: usize,
    pub dex_seen: usize,
    pub dex_total: usize,
    pub warnings: Vec<String>,
    /// Why Pokémon Center will not write this save (None = transfers allowed).
    pub read_only: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameDetail {
    pub game: Game,
    pub save: Option<SaveFileInfo>,
    pub expected_save_path: String,
    pub states: Vec<SaveFileInfo>,
    pub save_summary: Option<SaveSummary>,
    pub save_error: Option<String>,
    pub save_support: String,
    pub sessions: Vec<PlaySession>,
    pub launch: LaunchCheck,
    pub running: bool,
    /// ROM hacks only: does the save match the base game's format?
    pub hack_check: Option<HackSaveCheck>,
}

#[tauri::command]
pub async fn get_game_detail(state: State<'_, AppState>, id: String) -> Result<GameDetail> {
    game_detail(&state, &id)
}

pub fn game_detail(state: &AppState, id: &str) -> Result<GameDetail> {
    let id = id.to_string();
    let game = repo::get_game(&state.db(), &id)?;
    let save = manager::find_save(&state.paths, &game);
    let states = manager::list_states(&state.paths, &game);
    let mut hack_check = None;
    let (save_summary, save_error) = if save.is_some() {
        match pokedex::load_game_save(&state.paths, &game) {
            Ok((p, _)) => {
                if game.hack.is_some() {
                    hack_check = Some(hacks::check_save(&game, &p));
                }
                let read_only = p
                    .read_only
                    .clone()
                    .or_else(|| hacks::save_write_block(&game));
                let party = p.party.len();
                let boxed: usize = p
                    .boxes
                    .iter()
                    .map(|b| b.slots.iter().flatten().count())
                    .sum();
                (
                    Some(SaveSummary {
                        layout: p.layout.clone(),
                        trainer: p.trainer.clone(),
                        party_count: party,
                        box_count: boxed,
                        pokemon_count: party + boxed,
                        dex_owned: p.pokedex_owned.len(),
                        dex_seen: p.pokedex_seen.len(),
                        dex_total: game
                            .save_family
                            .map(|f| f.regional_dex_total())
                            .unwrap_or(0),
                        warnings: p.warnings,
                        read_only,
                    }),
                    None,
                )
            }
            Err(s) if s.status == "unsupported" => (None, None),
            Err(s) => {
                if game.hack.is_some() {
                    hack_check = Some(HackSaveCheck {
                        matches_base_format: false,
                        detail: "The save could not be read with the base game's layout, so this hack changes the save format.".into(),
                    });
                }
                (None, s.message)
            }
        }
    } else {
        (None, None)
    };
    let save_support = match game.save_family {
        Some(_) => "supported".to_string(),
        None => "unsupported".to_string(),
    };
    let sessions = repo::recent_sessions(&state.db(), Some(&id), 10)?;
    let launch = launcher::check(&state.paths, &state.emulator_config(), &game);
    let running = state
        .running_game()
        .map(|r| r.game_id == id)
        .unwrap_or(false);
    Ok(GameDetail {
        expected_save_path: manager::primary_save_path(&state.paths, &game)
            .to_string_lossy()
            .into(),
        game,
        save,
        states,
        save_summary,
        save_error,
        save_support,
        sessions,
        launch,
        running,
        hack_check,
    })
}

#[tauri::command]
pub async fn set_favorite(state: State<'_, AppState>, id: String, favorite: bool) -> Result<()> {
    repo::set_favorite(&state.db(), &id, favorite)
}

#[tauri::command]
pub async fn set_completed(state: State<'_, AppState>, id: String, completed: bool) -> Result<()> {
    repo::set_completed(&state.db(), &id, completed)
}

#[tauri::command]
pub async fn set_game_overrides(
    state: State<'_, AppState>,
    id: String,
    overrides: GameOverrides,
) -> Result<Game> {
    if let Some(k) = &overrides.catalog_key {
        if crate::library::catalog::by_key(k).is_none() {
            return Err(AppError::invalid("Unknown game"));
        }
    }
    let existing = repo::get_game_row(&state.db(), &id)?.overrides();
    let mut o = overrides;
    // Metadata edits keep ROM hack options; an all-empty request resets everything.
    if o != GameOverrides::default() {
        o.is_hack = o.is_hack.or(existing.is_hack);
        o.hack_title = o.hack_title.or(existing.hack_title);
        o.hack_transfers = o.hack_transfers.or(existing.hack_transfers);
    }
    apply_overrides(&state, &id, o)
}

/// ROM hack options for a game, merged into its existing overrides.
#[tauri::command]
pub async fn set_hack_options(
    state: State<'_, AppState>,
    id: String,
    is_hack: Option<bool>,
    hack_title: Option<String>,
    hack_transfers: bool,
) -> Result<Game> {
    let mut o = repo::get_game_row(&state.db(), &id)?.overrides();
    o.is_hack = is_hack;
    o.hack_title = hack_title.filter(|t| !t.trim().is_empty());
    o.hack_transfers = hack_transfers.then_some(true);
    apply_overrides(&state, &id, o)
}

fn apply_overrides(state: &AppState, id: &str, overrides: GameOverrides) -> Result<Game> {
    if overrides.hack_transfers == Some(true) {
        // Opting in is only possible when the save passes the strict base-format check.
        let mut preview = repo::get_game_row(&state.db(), id)?;
        preview.overrides_json = Some(serde_json::to_string(&overrides)?);
        let game = preview.resolve();
        if game.hack.is_none() {
            return Err(AppError::invalid("Only ROM hacks have this option."));
        }
        let (parsed, _) = pokedex::load_game_save(&state.paths, &game).map_err(|s| {
            AppError::unsafe_op(format!(
                "Transfers can't be enabled: {}",
                s.message
                    .unwrap_or_else(|| "the save could not be read".into())
            ))
        })?;
        let check = hacks::check_save(&game, &parsed);
        if !check.matches_base_format {
            return Err(AppError::unsafe_op(format!(
                "Transfers can't be enabled: {}",
                check.detail
            )));
        }
    }
    let conn = state.db();
    repo::set_overrides(&conn, id, &overrides)?;
    conn.execute("DELETE FROM ra_cache WHERE game_id=?1", [id])?;
    repo::get_game(&conn, id)
}

#[tauri::command]
pub async fn set_game_core(
    state: State<'_, AppState>,
    id: String,
    core: Option<String>,
) -> Result<()> {
    repo::set_core_override(&state.db(), &id, core.as_deref().filter(|c| !c.is_empty()))
}

// ── Emulator ─────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmulatorStatus {
    pub installs: Vec<RetroArchInstall>,
    pub active: Option<RetroArchInstall>,
    pub cores: Vec<InstalledCore>,
    pub known_cores: Vec<KnownCore>,
    pub running_game_id: Option<String>,
    pub guidance: Vec<String>,
}

#[tauri::command]
pub async fn get_emulator_status(state: State<'_, AppState>) -> Result<EmulatorStatus> {
    emulator_status(&state)
}

pub fn emulator_status(state: &AppState) -> Result<EmulatorStatus> {
    let cfg = state.emulator_config();
    let active = retroarch::resolve(&cfg);
    Ok(EmulatorStatus {
        installs: retroarch::detect_all(&cfg),
        cores: cores::list_installed(active.as_ref().and_then(|a| a.cores_dir.as_deref())),
        guidance: if active.is_none() {
            retroarch::install_guidance()
        } else {
            vec![]
        },
        active,
        known_cores: KNOWN_CORES.to_vec(),
        running_game_id: state.running_game().map(|r| r.game_id),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningInfo {
    pub game_id: String,
    pub seconds: u64,
}

#[tauri::command]
pub async fn launch_game(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<RunningInfo> {
    let r = launcher::launch(&app, &state, &id)?;
    let _ = app.emit("game-started", &id);
    Ok(RunningInfo {
        game_id: r.game_id,
        seconds: 0,
    })
}

#[tauri::command]
pub async fn get_running_game(state: State<'_, AppState>) -> Result<Option<RunningInfo>> {
    Ok(state.running_game().map(|r| RunningInfo {
        game_id: r.game_id,
        seconds: r.started.elapsed().as_secs(),
    }))
}

#[tauri::command]
pub async fn recent_sessions(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<PlaySession>> {
    repo::recent_sessions(&state.db(), None, limit.unwrap_or(20))
}

// ── Saves & backups ──────────────────────────────────────────────────

#[tauri::command]
pub async fn list_backups(
    state: State<'_, AppState>,
    game_id: Option<String>,
) -> Result<Vec<BackupRecord>> {
    backup::list_backups(&state.db(), game_id.as_deref())
}

#[tauri::command]
pub async fn create_backup(state: State<'_, AppState>, game_id: String) -> Result<BackupRecord> {
    let conn = state.db();
    let game = repo::get_game(&conn, &game_id)?;
    let save = manager::find_save(&state.paths, &game)
        .ok_or_else(|| AppError::not_found("This game has no save file yet."))?;
    backup::create_backup(
        &conn,
        &state.paths,
        Some(&game_id),
        Path::new(&save.path),
        BackupReason::Manual,
        None,
    )
}

fn ensure_not_running(state: &AppState) -> Result<()> {
    if state.running_game().is_some() || retroarch::any_retroarch_running() {
        return Err(AppError::unsafe_op(
            "RetroArch is running. Close it first: the emulator writes its in-memory save on exit and would overwrite this change.",
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<BackupRecord>> {
    ensure_not_running(&state)?;
    let _w = state.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let r = backup::restore_backup(&state.db(), &state.paths, &id, None)?;
    let _ = app.emit("saves-changed", ());
    Ok(r)
}

#[tauri::command]
pub async fn delete_backup(state: State<'_, AppState>, id: String) -> Result<()> {
    backup::delete_backup(&state.db(), &id)
}

/// Copy an external save file in as this game's save. An existing save is backed up first.
#[tauri::command]
pub async fn import_save_file(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
    path: String,
) -> Result<SaveFileInfo> {
    ensure_not_running(&state)?;
    let _w = state.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let conn = state.db();
    let game = repo::get_game(&conn, &game_id)?;
    // Only regular files of save-file size: never block on a device/FIFO or load a huge file.
    const MAX_SAVE: u64 = 16 << 20;
    let meta = std::fs::metadata(&path)
        .map_err(|e| AppError::new("io", format!("Could not read {path}: {e}")))?;
    if !meta.is_file() || meta.len() > MAX_SAVE {
        return Err(AppError::invalid(
            "This is not a save file (expected a regular file up to 16 MiB).",
        ));
    }
    let bytes = std::fs::read(&path)
        .map_err(|e| AppError::new("io", format!("Could not read {path}: {e}")))?;
    if let Some(fam) = game.save_family {
        crate::pokemon::formats::parse_save(bytes.clone(), fam).map_err(|e| {
            AppError::invalid(format!(
                "This file is not a valid {} save: {}",
                game.title, e.message
            ))
        })?;
    }
    let target = match manager::find_save(&state.paths, &game) {
        Some(existing) => {
            backup::create_backup(
                &conn,
                &state.paths,
                Some(&game_id),
                Path::new(&existing.path),
                BackupReason::PreImport,
                None,
            )?;
            std::path::PathBuf::from(existing.path)
        }
        None => manager::primary_save_path(&state.paths, &game),
    };
    atomic_write(&target, &bytes)?;
    let _ = app.emit("saves-changed", ());
    manager::find_save(&state.paths, &game).ok_or_else(|| AppError::new("io", "Save import failed"))
}
