use std::collections::HashMap;

use tauri::State;

use crate::achievements::retroachievements::{self as ra, RaGameProgress, RaProfile};
use crate::app::state::AppState;
use crate::database::repository as repo;
use crate::error::{AppError, Result};

#[tauri::command]
pub async fn ra_test_connection(state: State<'_, AppState>) -> Result<RaProfile> {
    let s = state.settings().retroachievements;
    ra::test_connection(&state.http, &s).await
}

/// Achievement progress for a library game. Identifies the RA game on first
/// use (by ROM hash, else by title) and caches results for 15 minutes.
#[tauri::command]
pub async fn get_game_achievements(
    state: State<'_, AppState>,
    game_id: String,
    refresh: bool,
) -> Result<Option<RaGameProgress>> {
    if !refresh {
        if let Some(c) = ra::cached(&state.db(), &game_id, 15 * 60)? {
            return Ok(Some(c));
        }
    }
    let s = state.settings().retroachievements;
    let game = repo::get_game(&state.db(), &game_id)?;
    let (ra_id, method) = match game.ra_game_id {
        Some(id) => (id, None),
        None => match ra::identify(&state.http, &state.paths, &s, &game).await? {
            Some(m) => {
                repo::set_ra_game_id(&state.db(), &game_id, Some(m.game_id))?;
                (m.game_id, Some(m.method))
            }
            None => return Ok(None),
        },
    };
    let mut p = ra::fetch_progress(&state.http, &s, ra_id).await?;
    p.match_method = method;
    ra::store(&state.db(), &game_id, &p)?;
    Ok(Some(p))
}

#[tauri::command]
pub async fn get_cached_achievements(
    state: State<'_, AppState>,
) -> Result<HashMap<String, RaGameProgress>> {
    ra::any_cached(&state.db())
}

#[tauri::command]
pub async fn set_ra_game_id(
    state: State<'_, AppState>,
    game_id: String,
    ra_game_id: Option<u32>,
) -> Result<()> {
    if ra_game_id == Some(0) {
        return Err(AppError::invalid("Invalid RetroAchievements game id"));
    }
    let conn = state.db();
    repo::set_ra_game_id(&conn, &game_id, ra_game_id)?;
    conn.execute("DELETE FROM ra_cache WHERE game_id=?1", [&game_id])?;
    Ok(())
}
