//! Write-ahead journal for transfers and crash recovery.
//!
//! A journal is written to `Vault/Transfers/<id>.json` *before* any save file
//! is modified and records, for each touched save, the hashes before and after
//! and the verified backup. The database commit (vault change + history row)
//! is the commit point. On start-up, any journal without a committed DB row is
//! rolled back by restoring files whose hash equals their "after" hash.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::database::repository::now;
use crate::error::{AppError, Result};
use crate::saves::atomic::{atomic_write, sha256_file, sha256_hex};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JournalState {
    Prepared,
    FilesWritten,
    Committed,
    RolledBack,
    NeedsAttention,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalFile {
    pub path: PathBuf,
    pub before_sha: String,
    pub after_sha: String,
    pub backup_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Journal {
    pub id: String,
    pub created_at: String,
    pub state: JournalState,
    pub kind: String,
    pub fingerprint: String,
    pub files: Vec<JournalFile>,
}

impl Journal {
    pub fn path(dir: &Path, id: &str) -> PathBuf {
        dir.join(format!("{id}.json"))
    }

    pub fn write(&self, dir: &Path) -> Result<()> {
        atomic_write(
            &Self::path(dir, &self.id),
            &serde_json::to_vec_pretty(self)?,
        )
    }

    pub fn set_state(&mut self, dir: &Path, state: JournalState) -> Result<()> {
        self.state = state;
        self.write(dir)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord {
    pub id: String,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub status: String,
    pub kind: String,
    pub fingerprint: String,
    pub species: u16,
    pub nickname: String,
    pub source_label: String,
    pub dest_label: String,
    pub source_game_id: Option<String>,
    pub dest_game_id: Option<String>,
    pub error: Option<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn insert_record(conn: &Connection, r: &TransferRecord) -> Result<()> {
    conn.execute(
        "INSERT INTO transfers (id, created_at, completed_at, status, kind, fingerprint, species, nickname,
            source_label, dest_label, source_game_id, dest_game_id, error)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            r.id, r.created_at, r.completed_at, r.status, r.kind, r.fingerprint, r.species, r.nickname,
            r.source_label, r.dest_label, r.source_game_id, r.dest_game_id, r.error
        ],
    )?;
    Ok(())
}

pub fn list_records(conn: &Connection, limit: u32) -> Result<Vec<TransferRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, created_at, completed_at, status, kind, fingerprint, species, nickname, source_label, dest_label,
                source_game_id, dest_game_id, error
         FROM transfers ORDER BY created_at DESC LIMIT ?1",
    )?;
    let rows = stmt
        .query_map([limit], |r| {
            Ok(TransferRecord {
                id: r.get(0)?,
                created_at: r.get(1)?,
                completed_at: r.get(2)?,
                status: r.get(3)?,
                kind: r.get(4)?,
                fingerprint: r.get(5)?,
                species: r.get(6)?,
                nickname: r.get(7)?,
                source_label: r.get(8)?,
                dest_label: r.get(9)?,
                source_game_id: r.get(10)?,
                dest_game_id: r.get(11)?,
                error: r.get(12)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn committed_in_db(conn: &Connection, id: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT status FROM transfers WHERE id=?1", [id], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .map(|s| s == "committed")
        .unwrap_or(false))
}

/// Restore a file to its pre-transfer state from its verified backup.
fn restore_file(f: &JournalFile) -> Result<()> {
    let bytes = fs::read(&f.backup_path)?;
    if sha256_hex(&bytes) != f.before_sha {
        return Err(AppError::corrupt(format!(
            "Backup {} does not match the recorded hash",
            f.backup_path.display()
        )));
    }
    atomic_write(&f.path, &bytes)?;
    if sha256_file(&f.path)? != f.before_sha {
        return Err(AppError::corrupt(format!(
            "{} could not be restored",
            f.path.display()
        )));
    }
    Ok(())
}

/// Resolve every unfinished journal. Returns human-readable notices.
pub fn recover(conn: &Connection, dir: &Path) -> Result<Vec<String>> {
    let mut notices = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return Ok(notices);
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("json") {
            continue;
        }
        let Ok(mut j) = serde_json::from_slice::<Journal>(&fs::read(&p)?) else {
            continue;
        };
        if matches!(j.state, JournalState::Committed | JournalState::RolledBack) {
            continue;
        }
        if committed_in_db(conn, &j.id)? {
            j.set_state(dir, JournalState::Committed)?;
            continue;
        }
        let mut attention = Vec::new();
        for f in &j.files {
            let current = if f.path.exists() {
                Some(sha256_file(&f.path)?)
            } else {
                None
            };
            match current.as_deref() {
                Some(h) if h == f.before_sha => {}
                Some(h) if h == f.after_sha => {
                    if let Err(err) = restore_file(f) {
                        attention.push(format!("{}: {}", f.path.display(), err.message));
                    }
                }
                _ => attention.push(format!(
                    "{} changed since the interrupted transfer; it was left untouched. Its pre-transfer backup is {}",
                    f.path.display(),
                    f.backup_path.display()
                )),
            }
        }
        if attention.is_empty() {
            j.set_state(dir, JournalState::RolledBack)?;
            notices.push(format!(
                "An interrupted transfer ({}) was safely rolled back. Your saves are unchanged.",
                &j.id[..8]
            ));
            let _ = conn.execute(
                "UPDATE transfers SET status='rolled_back', error='Interrupted; rolled back on startup', completed_at=?2 WHERE id=?1",
                params![j.id, now()],
            );
        } else {
            j.set_state(dir, JournalState::NeedsAttention)?;
            notices.push(format!(
                "Transfer {} needs attention: {}",
                &j.id[..8],
                attention.join("; ")
            ));
        }
    }
    Ok(notices)
}
