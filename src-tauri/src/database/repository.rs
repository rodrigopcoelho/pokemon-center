//! Typed queries. All SQL lives here or in the domain module that owns a table
//! (vault, transfer) so the schema has a single place to audit.

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::error::{AppError, Result};
use crate::library::catalog;
use crate::library::game::{Game, GameOverrides, Platform};

pub fn now() -> String {
    crate::time::now_rfc3339()
}

/// Raw `games` row; resolved into [`Game`] by merging catalog + overrides.
#[derive(Debug, Clone)]
pub struct GameRow {
    pub id: String,
    pub rom_path: String,
    pub file_name: String,
    pub platform: String,
    pub size: i64,
    pub mtime: i64,
    pub sha256: String,
    pub md5: Option<String>,
    pub header_code: Option<String>,
    pub header_title: Option<String>,
    pub catalog_key: Option<String>,
    pub overrides_json: Option<String>,
    pub favorite: bool,
    pub completed: bool,
    pub missing: bool,
    pub core_override: Option<String>,
    pub ra_game_id: Option<u32>,
    pub last_played: Option<String>,
    pub play_seconds: i64,
    pub launch_count: i64,
    pub added_at: String,
    pub hack_key: Option<String>,
}

const GAME_COLS: &str = "id, rom_path, file_name, platform, size, mtime, sha256, md5, header_code, header_title, \
    catalog_key, overrides_json, favorite, completed, missing, core_override, ra_game_id, last_played, \
    play_seconds, launch_count, added_at, hack_key";

fn game_row(r: &Row) -> rusqlite::Result<GameRow> {
    Ok(GameRow {
        id: r.get(0)?,
        rom_path: r.get(1)?,
        file_name: r.get(2)?,
        platform: r.get(3)?,
        size: r.get(4)?,
        mtime: r.get(5)?,
        sha256: r.get(6)?,
        md5: r.get(7)?,
        header_code: r.get(8)?,
        header_title: r.get(9)?,
        catalog_key: r.get(10)?,
        overrides_json: r.get(11)?,
        favorite: r.get(12)?,
        completed: r.get(13)?,
        missing: r.get(14)?,
        core_override: r.get(15)?,
        ra_game_id: r.get(16)?,
        last_played: r.get(17)?,
        play_seconds: r.get(18)?,
        launch_count: r.get(19)?,
        added_at: r.get(20)?,
        hack_key: r.get(21)?,
    })
}

impl GameRow {
    pub fn overrides(&self) -> GameOverrides {
        self.overrides_json
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok())
            .unwrap_or_default()
    }

    pub fn platform(&self) -> Platform {
        Platform::parse(&self.platform).unwrap_or(Platform::Other)
    }

    /// Resolve catalog metadata + manual overrides into the public model.
    pub fn resolve(&self) -> Game {
        use crate::library::hacks::{self, HackSaveFormat};
        let o = self.overrides();
        let detected = self.hack_key.as_deref().and_then(hacks::by_key);
        let is_hack = o.is_hack.unwrap_or(self.hack_key.is_some());
        let key = o
            .catalog_key
            .clone()
            .or_else(|| self.catalog_key.clone())
            .or_else(|| detected.map(|h| h.base_key.to_string()));
        let entry = key.as_deref().and_then(catalog::by_key);
        let stem = std::path::Path::new(&self.file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.file_name)
            .to_string();
        let region = self
            .header_code
            .as_deref()
            .and_then(|c| c.chars().nth(3))
            .and_then(catalog::region_from_code)
            .or_else(|| crate::library::rom::region_from_filename(&stem))
            .map(str::to_string);
        let hack_name = is_hack.then(|| {
            o.hack_title
                .clone()
                .or_else(|| {
                    detected
                        .filter(|_| o.is_hack != Some(false))
                        .map(|h| h.title.to_string())
                })
                .unwrap_or_else(|| stem.clone())
        });
        Game {
            id: self.id.clone(),
            rom_path: self.rom_path.clone(),
            file_name: self.file_name.clone(),
            platform: self.platform(),
            size: self.size as u64,
            catalog_key: key.clone(),
            title: o
                .title
                .clone()
                .or_else(|| hack_name.clone())
                .or_else(|| entry.map(|e| e.title.to_string()))
                .unwrap_or_else(|| stem.clone()),
            year: o.year.or_else(|| {
                if is_hack {
                    None
                } else {
                    entry.map(|e| e.year())
                }
            }),
            release_date: if is_hack {
                None
            } else {
                entry.map(|e| e.release_date.to_string())
            },
            generation: o.generation.or_else(|| entry.map(|e| e.generation)),
            developer: o.developer.clone().or_else(|| {
                if is_hack {
                    Some("Fan-made".into())
                } else {
                    entry.map(|e| e.developer.to_string())
                }
            }),
            region: o.region.clone().or(region),
            version_label: self.header_code.clone(),
            description: o.description.clone().or_else(|| {
                if is_hack {
                    detected
                        .map(|h| h.note.to_string())
                        .or_else(|| entry.map(|e| format!("A ROM hack of {}.", e.title)))
                } else {
                    entry.map(|e| e.description.to_string())
                }
            }),
            header_code: self.header_code.clone(),
            header_title: self.header_title.clone(),
            save_family: entry.and_then(|e| e.save_family),
            accent: entry.map(|e| e.accent.to_string()),
            favorite: self.favorite,
            missing: self.missing,
            identified: entry.is_some(),
            ra_game_id: o.ra_game_id.or(self.ra_game_id),
            md5: self.md5.clone(),
            last_played: self.last_played.clone(),
            play_seconds: self.play_seconds.max(0) as u64,
            launch_count: self.launch_count.max(0) as u32,
            added_at: self.added_at.clone(),
            has_overrides: o != GameOverrides::default(),
            core_override: self.core_override.clone(),
            completed: self.completed,
            base_title: is_hack
                .then(|| entry.map(|e| e.title.to_string()))
                .flatten(),
            hack_save_format: is_hack.then(|| {
                detected
                    .filter(|_| o.is_hack != Some(false))
                    .map(|h| h.save_format)
                    .unwrap_or(HackSaveFormat::Unknown)
            }),
            hack_transfers: is_hack && o.hack_transfers.unwrap_or(false),
            hack: hack_name,
        }
    }
}

pub fn list_game_rows(conn: &Connection) -> Result<Vec<GameRow>> {
    let mut stmt = conn.prepare(&format!("SELECT {GAME_COLS} FROM games ORDER BY file_name"))?;
    let rows = stmt
        .query_map([], game_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn list_games(conn: &Connection) -> Result<Vec<Game>> {
    Ok(list_game_rows(conn)?.iter().map(GameRow::resolve).collect())
}

pub fn get_game_row(conn: &Connection, id: &str) -> Result<GameRow> {
    conn.query_row(
        &format!("SELECT {GAME_COLS} FROM games WHERE id = ?1"),
        [id],
        game_row,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found(format!("No game with id {id}")))
}

pub fn get_game(conn: &Connection, id: &str) -> Result<Game> {
    Ok(get_game_row(conn, id)?.resolve())
}

pub fn find_game_by_path(conn: &Connection, rom_path: &str) -> Result<Option<GameRow>> {
    Ok(conn
        .query_row(
            &format!("SELECT {GAME_COLS} FROM games WHERE rom_path = ?1"),
            [rom_path],
            game_row,
        )
        .optional()?)
}

pub fn find_game_by_sha(conn: &Connection, sha: &str) -> Result<Option<GameRow>> {
    Ok(conn
        .query_row(
            &format!("SELECT {GAME_COLS} FROM games WHERE sha256 = ?1"),
            [sha],
            game_row,
        )
        .optional()?)
}

pub fn insert_game(conn: &Connection, g: &GameRow) -> Result<()> {
    conn.execute(
        "INSERT INTO games (id, rom_path, file_name, platform, size, mtime, sha256, md5, header_code, header_title, catalog_key, added_at, hack_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![g.id, g.rom_path, g.file_name, g.platform, g.size, g.mtime, g.sha256, g.md5, g.header_code, g.header_title, g.catalog_key, g.added_at, g.hack_key],
    )?;
    Ok(())
}

pub fn update_game_file(conn: &Connection, g: &GameRow) -> Result<()> {
    conn.execute(
        "UPDATE games SET rom_path=?2, file_name=?3, platform=?4, size=?5, mtime=?6, sha256=?7, md5=?8,
            header_code=?9, header_title=?10, catalog_key=?11, hack_key=?12, missing=0 WHERE id=?1",
        params![g.id, g.rom_path, g.file_name, g.platform, g.size, g.mtime, g.sha256, g.md5, g.header_code, g.header_title, g.catalog_key, g.hack_key],
    )?;
    Ok(())
}

pub fn set_missing(conn: &Connection, id: &str, missing: bool) -> Result<()> {
    conn.execute(
        "UPDATE games SET missing=?2 WHERE id=?1",
        params![id, missing],
    )?;
    Ok(())
}

pub fn set_favorite(conn: &Connection, id: &str, favorite: bool) -> Result<()> {
    conn.execute(
        "UPDATE games SET favorite=?2 WHERE id=?1",
        params![id, favorite],
    )?;
    Ok(())
}

pub fn set_completed(conn: &Connection, id: &str, completed: bool) -> Result<()> {
    conn.execute(
        "UPDATE games SET completed=?2 WHERE id=?1",
        params![id, completed],
    )?;
    Ok(())
}

pub fn set_overrides(conn: &Connection, id: &str, o: &GameOverrides) -> Result<()> {
    let json = if *o == GameOverrides::default() {
        None
    } else {
        Some(serde_json::to_string(o)?)
    };
    let n = conn.execute(
        "UPDATE games SET overrides_json=?2 WHERE id=?1",
        params![id, json],
    )?;
    if n == 0 {
        return Err(AppError::not_found("Game not found"));
    }
    Ok(())
}

pub fn set_core_override(conn: &Connection, id: &str, core: Option<&str>) -> Result<()> {
    conn.execute(
        "UPDATE games SET core_override=?2 WHERE id=?1",
        params![id, core],
    )?;
    Ok(())
}

pub fn set_ra_game_id(conn: &Connection, id: &str, ra: Option<u32>) -> Result<()> {
    conn.execute(
        "UPDATE games SET ra_game_id=?2 WHERE id=?1",
        params![id, ra],
    )?;
    Ok(())
}

pub fn delete_game(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM games WHERE id=?1", [id])?;
    Ok(())
}

// ── Play sessions ────────────────────────────────────────────────────

pub fn start_session(conn: &Connection, game_id: &str) -> Result<i64> {
    let t = now();
    conn.execute(
        "INSERT INTO play_sessions (game_id, started_at) VALUES (?1, ?2)",
        params![game_id, t],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE games SET last_played=?2, launch_count=launch_count+1 WHERE id=?1",
        params![game_id, t],
    )?;
    Ok(id)
}

pub fn end_session(
    conn: &Connection,
    session_id: i64,
    seconds: u64,
    exit_code: Option<i32>,
    error: Option<&str>,
) -> Result<()> {
    conn.execute(
        "UPDATE play_sessions SET ended_at=?2, seconds=?3, exit_code=?4, error=?5 WHERE id=?1",
        params![session_id, now(), seconds as i64, exit_code, error],
    )?;
    conn.execute(
        "UPDATE games SET play_seconds = play_seconds + ?2 WHERE id = (SELECT game_id FROM play_sessions WHERE id=?1)",
        params![session_id, seconds as i64],
    )?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySession {
    pub id: i64,
    pub game_id: String,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub seconds: Option<i64>,
    pub exit_code: Option<i32>,
    pub error: Option<String>,
}

pub fn recent_sessions(
    conn: &Connection,
    game_id: Option<&str>,
    limit: u32,
) -> Result<Vec<PlaySession>> {
    let mut stmt = conn.prepare(
        "SELECT id, game_id, started_at, ended_at, seconds, exit_code, error FROM play_sessions
         WHERE (?1 IS NULL OR game_id = ?1) ORDER BY started_at DESC LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![game_id, limit], |r| {
            Ok(PlaySession {
                id: r.get(0)?,
                game_id: r.get(1)?,
                started_at: r.get(2)?,
                ended_at: r.get(3)?,
                seconds: r.get(4)?,
                exit_code: r.get(5)?,
                error: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
