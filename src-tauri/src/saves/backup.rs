//! Save backups: verified copies recorded in the database.
//!
//! Layout: `Data/backups/<game-id>/<UTC timestamp>_<reason>_<file name>`.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::atomic::{atomic_write, sha256_file, sha256_hex, verified_copy};
use crate::app::paths::Paths;
use crate::database::repository::now;
use crate::error::{AppError, Context, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub game_id: Option<String>,
    pub save_path: String,
    pub backup_path: String,
    pub sha256: String,
    pub size: u64,
    pub reason: String,
    pub automatic: bool,
    pub transfer_id: Option<String>,
    pub created_at: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupReason {
    Manual,
    PreLaunch,
    PreTransfer,
    PreRestore,
    PreImport,
}

impl BackupReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            BackupReason::Manual => "manual",
            BackupReason::PreLaunch => "pre-launch",
            BackupReason::PreTransfer => "pre-transfer",
            BackupReason::PreRestore => "pre-restore",
            BackupReason::PreImport => "pre-import",
        }
    }
    /// Only automatic launch backups are pruned; everything else is kept until the user deletes it.
    pub fn automatic(&self) -> bool {
        matches!(self, BackupReason::PreLaunch)
    }
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<BackupRecord> {
    let backup_path: String = r.get(3)?;
    Ok(BackupRecord {
        id: r.get(0)?,
        game_id: r.get(1)?,
        save_path: r.get(2)?,
        exists: Path::new(&backup_path).exists(),
        backup_path,
        sha256: r.get(4)?,
        size: r.get::<_, i64>(5)? as u64,
        reason: r.get(6)?,
        automatic: r.get(7)?,
        transfer_id: r.get(8)?,
        created_at: r.get(9)?,
    })
}

const COLS: &str =
    "id, game_id, save_path, backup_path, sha256, size, reason, automatic, transfer_id, created_at";

pub fn create_backup(
    conn: &Connection,
    paths: &Paths,
    game_id: Option<&str>,
    save_path: &Path,
    reason: BackupReason,
    transfer_id: Option<&str>,
) -> Result<BackupRecord> {
    if !save_path.is_file() {
        return Err(AppError::not_found(format!(
            "Save file {} does not exist",
            save_path.display()
        )));
    }
    let id = uuid::Uuid::new_v4().to_string();
    let dir = paths.backups.join(game_id.unwrap_or("unassigned"));
    let stamp = crate::time::Utc::now().compact_millis();
    let name = save_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("save");
    let dest = dir.join(format!("{stamp}_{}_{}", reason.as_str(), name));
    let sha = verified_copy(save_path, &dest)?;
    let size = fs::metadata(&dest)?.len();
    let rec = BackupRecord {
        id,
        game_id: game_id.map(str::to_string),
        save_path: save_path.to_string_lossy().into(),
        backup_path: dest.to_string_lossy().into(),
        sha256: sha,
        size,
        reason: reason.as_str().into(),
        automatic: reason.automatic(),
        transfer_id: transfer_id.map(str::to_string),
        created_at: now(),
        exists: true,
    };
    conn.execute(
        &format!("INSERT INTO backups ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"),
        params![
            rec.id,
            rec.game_id,
            rec.save_path,
            rec.backup_path,
            rec.sha256,
            rec.size as i64,
            rec.reason,
            rec.automatic,
            rec.transfer_id,
            rec.created_at
        ],
    )?;
    log::info!(
        "backup {} of {} ({})",
        rec.id,
        save_path.display(),
        reason.as_str()
    );
    Ok(rec)
}

pub fn get_backup(conn: &Connection, id: &str) -> Result<BackupRecord> {
    conn.query_row(
        &format!("SELECT {COLS} FROM backups WHERE id=?1"),
        [id],
        row,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Backup not found"))
}

pub fn list_backups(conn: &Connection, game_id: Option<&str>) -> Result<Vec<BackupRecord>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM backups WHERE (?1 IS NULL OR game_id=?1) ORDER BY created_at DESC"
    ))?;
    let rows = stmt
        .query_map(params![game_id], row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// Read a backup's bytes, verifying they still match the recorded hash.
pub fn read_verified(rec: &BackupRecord) -> Result<Vec<u8>> {
    let bytes = fs::read(&rec.backup_path).ctx(|| format!("reading backup {}", rec.backup_path))?;
    if sha256_hex(&bytes) != rec.sha256 {
        return Err(AppError::corrupt(format!(
            "Backup {} no longer matches its recorded checksum; it will not be restored.",
            rec.backup_path
        )));
    }
    Ok(bytes)
}

/// Restore a backup over its original save. The current save (if any) is
/// backed up first, so a restore can itself be undone.
pub fn restore_backup(
    conn: &Connection,
    paths: &Paths,
    id: &str,
    target: Option<&Path>,
) -> Result<Option<BackupRecord>> {
    let rec = get_backup(conn, id)?;
    let bytes = read_verified(&rec)?;
    let target: PathBuf = target
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(&rec.save_path));
    let safety = if target.exists() {
        Some(create_backup(
            conn,
            paths,
            rec.game_id.as_deref(),
            &target,
            BackupReason::PreRestore,
            None,
        )?)
    } else {
        None
    };
    atomic_write(&target, &bytes)?;
    if sha256_file(&target)? != rec.sha256 {
        return Err(AppError::corrupt(
            "Restored save failed verification. The pre-restore backup is kept.",
        ));
    }
    log::info!("restored backup {} to {}", rec.id, target.display());
    Ok(safety)
}

pub fn delete_backup(conn: &Connection, id: &str) -> Result<()> {
    let rec = get_backup(conn, id)?;
    if Path::new(&rec.backup_path).exists() {
        fs::remove_file(&rec.backup_path).ctx(|| format!("deleting {}", rec.backup_path))?;
    }
    conn.execute("DELETE FROM backups WHERE id=?1", [id])?;
    Ok(())
}

/// SHA-256 of the newest backup recorded for a game, if any.
pub fn latest_sha(conn: &Connection, game_id: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT sha256 FROM backups WHERE game_id=?1 ORDER BY created_at DESC LIMIT 1",
            [game_id],
            |r| r.get(0),
        )
        .optional()?)
}

/// Keep only the newest `keep` automatic backups for a game.
pub fn prune_automatic(conn: &Connection, game_id: &str, keep: u32) -> Result<usize> {
    let old: Vec<BackupRecord> = list_backups(conn, Some(game_id))?
        .into_iter()
        .filter(|b| b.automatic)
        .skip(keep as usize)
        .collect();
    for b in &old {
        delete_backup(conn, &b.id)?;
    }
    Ok(old.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema;

    #[test]
    fn backup_restore_and_prune() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("PC"));
        paths.ensure_layout().unwrap();
        let conn = schema::open(&paths.db).unwrap();
        let save = paths.saves.join("Game Boy Advance/e.srm");
        fs::write(&save, b"v1").unwrap();
        let b1 =
            create_backup(&conn, &paths, Some("g"), &save, BackupReason::Manual, None).unwrap();
        fs::write(&save, b"v2").unwrap();
        let safety = restore_backup(&conn, &paths, &b1.id, None)
            .unwrap()
            .unwrap();
        assert_eq!(fs::read(&save).unwrap(), b"v1");
        assert_eq!(fs::read(&safety.backup_path).unwrap(), b"v2");

        for _ in 0..4 {
            create_backup(
                &conn,
                &paths,
                Some("g"),
                &save,
                BackupReason::PreLaunch,
                None,
            )
            .unwrap();
        }
        assert_eq!(prune_automatic(&conn, "g", 2).unwrap(), 2);
        assert_eq!(list_backups(&conn, Some("g")).unwrap().len(), 4); // manual + pre-restore + 2 automatic
    }

    #[test]
    fn refuses_tampered_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("PC"));
        paths.ensure_layout().unwrap();
        let conn = schema::open(&paths.db).unwrap();
        let save = paths.saves.join("Other/x.sav");
        fs::write(&save, b"good").unwrap();
        let b = create_backup(&conn, &paths, None, &save, BackupReason::Manual, None).unwrap();
        fs::write(&b.backup_path, b"evil").unwrap();
        assert_eq!(
            restore_backup(&conn, &paths, &b.id, None).unwrap_err().code,
            "corrupt"
        );
        assert_eq!(fs::read(&save).unwrap(), b"good");
    }
}
