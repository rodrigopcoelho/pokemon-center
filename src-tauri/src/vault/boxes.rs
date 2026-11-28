//! Vault boxes (30 slots each, like the in-game PC).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::database::repository::now;
use crate::error::{AppError, Result};

pub const SLOTS_PER_BOX: i64 = 30;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultBox {
    pub id: i64,
    pub name: String,
    pub position: i64,
    pub count: i64,
    pub capacity: i64,
}

pub fn list(conn: &Connection) -> Result<Vec<VaultBox>> {
    let mut stmt = conn.prepare(
        "SELECT b.id, b.name, b.position, (SELECT COUNT(*) FROM vault_pokemon p WHERE p.box_id = b.id)
         FROM vault_boxes b ORDER BY b.position, b.id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VaultBox {
                id: r.get(0)?,
                name: r.get(1)?,
                position: r.get(2)?,
                count: r.get(3)?,
                capacity: SLOTS_PER_BOX,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn validate_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 24 {
        return Err(AppError::invalid("Box names must be 1–24 characters."));
    }
    Ok(n.to_string())
}

pub fn create(conn: &Connection, name: &str) -> Result<VaultBox> {
    let name = validate_name(name)?;
    let pos: i64 = conn.query_row(
        "SELECT COALESCE(MAX(position), -1) + 1 FROM vault_boxes",
        [],
        |r| r.get(0),
    )?;
    conn.execute(
        "INSERT INTO vault_boxes (name, position, created_at) VALUES (?1, ?2, ?3)",
        params![name, pos, now()],
    )?;
    Ok(VaultBox {
        id: conn.last_insert_rowid(),
        name,
        position: pos,
        count: 0,
        capacity: SLOTS_PER_BOX,
    })
}

pub fn ensure_default(conn: &Connection) -> Result<()> {
    let n: i64 = conn.query_row("SELECT COUNT(*) FROM vault_boxes", [], |r| r.get(0))?;
    if n == 0 {
        create(conn, "Box 1")?;
    }
    Ok(())
}

pub fn rename(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let name = validate_name(name)?;
    if conn.execute(
        "UPDATE vault_boxes SET name=?2 WHERE id=?1",
        params![id, name],
    )? == 0
    {
        return Err(AppError::not_found("Box not found"));
    }
    Ok(())
}

pub fn delete_empty(conn: &Connection, id: i64) -> Result<()> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM vault_pokemon WHERE box_id=?1",
        [id],
        |r| r.get(0),
    )?;
    if count > 0 {
        return Err(AppError::conflict(
            "Only empty boxes can be deleted. Move its Pokémon first.",
        ));
    }
    let total: i64 = conn.query_row("SELECT COUNT(*) FROM vault_boxes", [], |r| r.get(0))?;
    if total <= 1 {
        return Err(AppError::conflict("The Vault needs at least one box."));
    }
    conn.execute("DELETE FROM vault_boxes WHERE id=?1", [id])?;
    Ok(())
}

pub fn exists(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM vault_boxes WHERE id=?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}

/// First free (box, slot), preferring `preferred` box; creates a new box when all are full.
pub fn free_slot(conn: &Connection, preferred: Option<i64>) -> Result<(i64, i64)> {
    let boxes = list(conn)?;
    let ordered = preferred
        .and_then(|p| boxes.iter().find(|b| b.id == p))
        .into_iter()
        .chain(boxes.iter().filter(|b| Some(b.id) != preferred));
    for b in ordered {
        if b.count < SLOTS_PER_BOX {
            let used: Vec<i64> = conn
                .prepare("SELECT slot FROM vault_pokemon WHERE box_id=?1")?
                .query_map([b.id], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            if let Some(s) = (0..SLOTS_PER_BOX).find(|s| !used.contains(s)) {
                return Ok((b.id, s));
            }
        }
    }
    let nb = create(conn, &format!("Box {}", boxes.len() + 1))?;
    Ok((nb.id, 0))
}
