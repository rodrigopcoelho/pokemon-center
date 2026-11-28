use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, State};

use crate::app::state::AppState;
use crate::database::repository as repo;
use crate::emulator::retroarch;
use crate::error::{AppError, Result};
use crate::pokemon::formats::{ParsedSave, SlotRef};
use crate::pokemon::pokedex::{self, Collection};
use crate::saves::manager;
use crate::transfer::engine::{self, SaveTarget, Side, TransferOutcome, TransferPreview};
use crate::transfer::transaction::{self, TransferRecord};
use crate::vault::boxes::{self, VaultBox};
use crate::vault::storage::{self, ImportResult, VaultPokemon};

#[tauri::command]
pub async fn get_collection(state: State<'_, AppState>) -> Result<Collection> {
    pokedex::build(&state.db(), &state.paths)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveContents {
    pub game_id: String,
    pub title: String,
    pub save_path: String,
    pub has_save_states: bool,
    pub save: ParsedSave,
}

#[tauri::command]
pub async fn get_save_contents(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<SaveContents> {
    save_contents(&state, game_id)
}

pub fn save_contents(state: &AppState, game_id: String) -> Result<SaveContents> {
    let game = repo::get_game(&state.db(), &game_id)?;
    match pokedex::load_game_save(&state.paths, &game) {
        Ok((save, path)) => Ok(SaveContents {
            game_id,
            title: game.title.clone(),
            save_path: path,
            has_save_states: !manager::list_states(&state.paths, &game).is_empty(),
            save,
        }),
        Err(s) => Err(AppError::new(s.status, s.message.unwrap_or_default())),
    }
}

// ── Vault ────────────────────────────────────────────────────────────

#[tauri::command]
pub async fn list_vault_boxes(state: State<'_, AppState>) -> Result<Vec<VaultBox>> {
    let conn = state.db();
    boxes::ensure_default(&conn)?;
    boxes::list(&conn)
}

#[tauri::command]
pub async fn list_vault_pokemon(
    state: State<'_, AppState>,
    box_id: Option<i64>,
) -> Result<Vec<VaultPokemon>> {
    storage::list(&state.db(), box_id)
}

#[tauri::command]
pub async fn create_vault_box(state: State<'_, AppState>, name: String) -> Result<VaultBox> {
    boxes::create(&state.db(), &name)
}

#[tauri::command]
pub async fn rename_vault_box(state: State<'_, AppState>, id: i64, name: String) -> Result<()> {
    boxes::rename(&state.db(), id, &name)
}

#[tauri::command]
pub async fn delete_vault_box(state: State<'_, AppState>, id: i64) -> Result<()> {
    boxes::delete_empty(&state.db(), id)
}

#[tauri::command]
pub async fn move_vault_pokemon(
    state: State<'_, AppState>,
    id: String,
    box_id: i64,
    slot: i64,
) -> Result<()> {
    let _w = state.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    storage::move_to(&mut state.db(), &id, box_id, slot)
}

#[tauri::command]
pub async fn export_vault_pokemon(state: State<'_, AppState>, id: String) -> Result<String> {
    let dir = state.paths.vault_pokemon.join("Exported");
    let p = storage::export(&state.db(), &dir, &id)?;
    Ok(p.to_string_lossy().into())
}

/// Import every `.pk3` in `Vault/Pokemon/` (or the given files). Imported files
/// are moved to `Vault/Pokemon/Imported/` so they are not offered again.
#[tauri::command]
pub async fn import_vault_pokemon(
    app: AppHandle,
    state: State<'_, AppState>,
    files: Option<Vec<String>>,
) -> Result<ImportResult> {
    let _w = state.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let from_folder = files.is_none();
    let list: Vec<PathBuf> = match files {
        Some(f) => f.into_iter().map(PathBuf::from).collect(),
        None => std::fs::read_dir(&state.paths.vault_pokemon)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| crate::pokemon::model::NativeFormat::parse(e).is_some())
                        .unwrap_or(false)
            })
            .collect(),
    };
    let paths = state.paths.clone();
    let mut conn = state.db();
    let lookup_conn = rusqlite::Connection::open(&paths.db)?;
    let known = |fp: &str| {
        pokedex::locate_in_saves(&lookup_conn, &paths, fp)
            .ok()
            .flatten()
    };
    let result = storage::import_files(&mut conn, &list, &known)?;
    if from_folder && !result.imported.is_empty() {
        let done = paths.vault_pokemon.join("Imported");
        for f in &list {
            if let Some(name) = f.file_name() {
                let _ = crate::library::scanner::safe_move(f, &done.join(name));
            }
        }
    }
    let _ = app.emit("collection-changed", ());
    Ok(result)
}

// ── Transfers ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EndpointDto {
    #[serde(rename_all = "camelCase")]
    Save {
        game_id: String,
        slot: Option<SlotRef>,
    },
    #[serde(rename_all = "camelCase")]
    Vault {
        pokemon_id: Option<String>,
        box_id: Option<i64>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRequest {
    pub source: EndpointDto,
    pub destination: EndpointDto,
    pub fingerprint: String,
}

pub fn resolve(state: &AppState, e: &EndpointDto) -> Result<Side> {
    Ok(match e {
        EndpointDto::Vault { pokemon_id, box_id } => Side::Vault {
            pokemon_id: pokemon_id.clone(),
            box_id: *box_id,
        },
        EndpointDto::Save { game_id, slot } => {
            let game = repo::get_game(&state.db(), game_id)?;
            let family = game.save_family.ok_or_else(|| {
                AppError::unsupported(format!(
                    "Transfers for {} are not supported yet.",
                    game.title
                ))
            })?;
            let save = manager::find_save(&state.paths, &game).ok_or_else(|| {
                AppError::not_found(format!(
                    "{} has no save file yet. Save in-game first.",
                    game.title
                ))
            })?;
            Side::Save {
                target: SaveTarget {
                    game_id: game.id.clone(),
                    title: game.title.clone(),
                    family,
                    path: PathBuf::from(save.path),
                    has_save_states: !manager::list_states(&state.paths, &game).is_empty(),
                    hack: game.hack.clone(),
                    read_only: crate::library::hacks::save_write_block(&game),
                },
                slot: *slot,
            }
        }
    })
}

#[tauri::command]
pub async fn preview_transfer(
    state: State<'_, AppState>,
    request: TransferRequest,
) -> Result<TransferPreview> {
    let src = resolve(&state, &request.source)?;
    let dst = resolve(&state, &request.destination)?;
    let mut p = engine::preview(&state.db(), &src, &dst, &request.fingerprint)?;
    if state.running_game().is_some() || retroarch::any_retroarch_running() {
        p.allowed = false;
        p.blockers.push("RetroArch is running. Close the game first — the emulator would overwrite the save when it exits.".into());
    }
    Ok(p)
}

#[tauri::command]
pub async fn execute_transfer(
    app: AppHandle,
    state: State<'_, AppState>,
    request: TransferRequest,
) -> Result<TransferOutcome> {
    if state.running_game().is_some() || retroarch::any_retroarch_running() {
        return Err(AppError::unsafe_op("RetroArch is running. Close the game first — the emulator would overwrite the save when it exits."));
    }
    let _w = state.write_lock.lock().unwrap_or_else(|p| p.into_inner());
    let src = resolve(&state, &request.source)?;
    let dst = resolve(&state, &request.destination)?;
    let out = engine::execute(
        &mut state.db(),
        &state.paths,
        &src,
        &dst,
        &request.fingerprint,
    )?;
    let _ = app.emit("collection-changed", ());
    Ok(out)
}

#[tauri::command]
pub async fn list_transfers(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> Result<Vec<TransferRecord>> {
    transaction::list_records(&state.db(), limit.unwrap_or(100))
}
