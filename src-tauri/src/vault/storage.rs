//! Vault Pokémon storage. Native bytes are stored verbatim; the canonical
//! JSON column is a search/display snapshot that is always re-derivable.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use super::boxes::{self, SLOTS_PER_BOX};
use crate::database::repository::now;
use crate::error::{AppError, Context, Result};
use crate::pokemon::formats::decode_native;
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultPokemon {
    pub id: String,
    pub box_id: i64,
    pub slot: i64,
    pub pokemon: Pokemon,
    pub source_game_id: Option<String>,
    pub source_label: Option<String>,
    pub added_at: String,
}

type Row = (
    String,
    i64,
    i64,
    String,
    Vec<u8>,
    Option<String>,
    Option<String>,
    String,
);

fn to_model(r: Row) -> Result<(VaultPokemon, NativePokemon)> {
    let (id, box_id, slot, format, raw, sgid, slabel, added) = r;
    let format = NativeFormat::parse(&format)
        .ok_or_else(|| AppError::corrupt(format!("Unknown format {format}")))?;
    let native = NativePokemon { format, bytes: raw };
    let pokemon = decode_native(&native)?;
    Ok((
        VaultPokemon {
            id,
            box_id,
            slot,
            pokemon,
            source_game_id: sgid,
            source_label: slabel,
            added_at: added,
        },
        native,
    ))
}

const COLS: &str = "id, box_id, slot, format, raw, source_game_id, source_label, added_at";

fn map(r: &rusqlite::Row) -> rusqlite::Result<Row> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
    ))
}

pub fn list(conn: &Connection, box_id: Option<i64>) -> Result<Vec<VaultPokemon>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLS} FROM vault_pokemon WHERE (?1 IS NULL OR box_id=?1) ORDER BY box_id, slot"
    ))?;
    let rows = stmt
        .query_map(params![box_id], map)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|r| to_model(r).map(|(v, _)| v))
        .collect()
}

pub fn get(conn: &Connection, id: &str) -> Result<(VaultPokemon, NativePokemon)> {
    let row = conn
        .query_row(
            &format!("SELECT {COLS} FROM vault_pokemon WHERE id=?1"),
            [id],
            map,
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("That Pokémon is no longer in the Vault."))?;
    to_model(row)
}

pub fn fingerprint_exists(conn: &Connection, fp: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM vault_pokemon WHERE fingerprint=?1",
            [fp],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// Insert inside a caller-owned transaction (transfers commit atomically).
pub fn insert(
    conn: &Connection,
    native: &NativePokemon,
    preferred_box: Option<i64>,
    source_game_id: Option<&str>,
    source_label: Option<&str>,
) -> Result<VaultPokemon> {
    let p = decode_native(native)?;
    if fingerprint_exists(conn, &p.fingerprint)? {
        return Err(AppError::conflict(format!(
            "{} (OT {}, ID {:05}) is already in the Vault. Pokémon can only exist in one place.",
            p.nickname, p.ot_name, p.tid
        )));
    }
    let (box_id, slot) = boxes::free_slot(conn, preferred_box)?;
    let id = uuid::Uuid::new_v4().to_string();
    let added = now();
    conn.execute(
        &format!("INSERT INTO vault_pokemon ({COLS}, fingerprint, species, nickname, level, shiny, canonical_json)
                  VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)"),
        params![
            id, box_id, slot, native.format.as_str(), native.bytes, source_game_id, source_label, added,
            p.fingerprint, p.species, p.nickname, p.level, p.shiny, serde_json::to_string(&p)?
        ],
    )?;
    Ok(VaultPokemon {
        id,
        box_id,
        slot,
        pokemon: p,
        source_game_id: source_game_id.map(str::to_string),
        source_label: source_label.map(str::to_string),
        added_at: added,
    })
}

pub fn remove(conn: &Connection, id: &str) -> Result<()> {
    if conn.execute("DELETE FROM vault_pokemon WHERE id=?1", [id])? != 1 {
        return Err(AppError::not_found(
            "That Pokémon is no longer in the Vault.",
        ));
    }
    Ok(())
}

/// Move within the vault. If the target slot is occupied the two Pokémon swap.
pub fn move_to(conn: &mut Connection, id: &str, box_id: i64, slot: i64) -> Result<()> {
    if !(0..SLOTS_PER_BOX).contains(&slot) || !boxes::exists(conn, box_id)? {
        return Err(AppError::invalid("Invalid destination slot."));
    }
    let tx = conn.transaction()?;
    let (from_box, from_slot): (i64, i64) = tx
        .query_row(
            "SELECT box_id, slot FROM vault_pokemon WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("Pokémon not found"))?;
    let occupant: Option<String> = tx
        .query_row(
            "SELECT id FROM vault_pokemon WHERE box_id=?1 AND slot=?2",
            params![box_id, slot],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(other) = occupant.filter(|o| o != id) {
        tx.execute("UPDATE vault_pokemon SET slot=-1 WHERE id=?1", [id])?;
        tx.execute(
            "UPDATE vault_pokemon SET box_id=?2, slot=?3 WHERE id=?1",
            params![other, from_box, from_slot],
        )?;
    }
    tx.execute(
        "UPDATE vault_pokemon SET box_id=?2, slot=?3 WHERE id=?1",
        params![id, box_id, slot],
    )?;
    tx.commit()?;
    Ok(())
}

fn safe_file_name(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Export a copy of a vault Pokémon as a `.pk3` file (a backup; it stays in the Vault).
pub fn export(conn: &Connection, dir: &Path, id: &str) -> Result<PathBuf> {
    let (v, native) = get(conn, id)?;
    let name = format!(
        "{:04} - {} - {}.{}",
        v.pokemon.species,
        safe_file_name(&v.pokemon.nickname),
        v.pokemon.fingerprint.replace(':', "-"),
        native.format.as_str()
    );
    let path = dir.join(name);
    crate::saves::atomic::atomic_write(&path, &crate::pokemon::formats::export_bytes(&native)?)?;
    Ok(path)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: Vec<String>,
    pub skipped: Vec<String>,
}

/// The native format implied by a file extension (`.pk1` … `.pk7`).
pub fn format_for_path(path: &Path) -> Option<NativeFormat> {
    path.extension()
        .and_then(|e| e.to_str())
        .and_then(NativeFormat::parse)
}

/// Import `.pk1`–`.pk7` files (PKHeX decrypted files or our exports). `known_elsewhere` reports fingerprints present in any
/// library save; those are refused so an import can never create a duplicate.
pub fn import_files(
    conn: &mut Connection,
    files: &[PathBuf],
    known_elsewhere: &dyn Fn(&str) -> Option<String>,
) -> Result<ImportResult> {
    let mut res = ImportResult {
        imported: vec![],
        skipped: vec![],
    };
    for f in files {
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let outcome = (|| -> Result<String> {
            let bytes = fs::read(f).ctx(|| format!("reading {}", f.display()))?;
            let format =
                format_for_path(f).ok_or_else(|| AppError::invalid("Not a .pk1–.pk7 file."))?;
            let native = crate::pokemon::formats::normalize_import(format, &bytes)?;
            let p = decode_native(&native)?;
            if let Some(loc) = known_elsewhere(&p.fingerprint) {
                return Err(AppError::conflict(format!(
                    "{} already lives in {loc}.",
                    p.nickname
                )));
            }
            let tx = conn.transaction()?;
            let v = insert(
                &tx,
                &native,
                None,
                None,
                Some(&format!("Imported from {name}")),
            )?;
            tx.commit()?;
            Ok(format!(
                "{} ({})",
                v.pokemon.nickname, v.pokemon.species_name
            ))
        })();
        match outcome {
            Ok(s) => res.imported.push(s),
            Err(e) => res.skipped.push(format!("{name}: {}", e.message)),
        }
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema;
    use crate::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};

    fn setup() -> (tempfile::TempDir, Connection) {
        let tmp = tempfile::tempdir().unwrap();
        let conn = schema::open(&tmp.path().join("v.db")).unwrap();
        boxes::ensure_default(&conn).unwrap();
        (tmp, conn)
    }

    fn native(pid: u32) -> NativePokemon {
        NativePokemon {
            format: NativeFormat::Pk3,
            bytes: make(&MonSpec {
                pid,
                ..Default::default()
            })
            .to_vec(),
        }
    }

    #[test]
    fn insert_rejects_duplicates_and_preserves_bytes() {
        let (_t, conn) = setup();
        let n = native(42);
        let v = insert(&conn, &n, None, Some("g"), Some("Emerald")).unwrap();
        assert_eq!(get(&conn, &v.id).unwrap().1, n);
        assert_eq!(
            insert(&conn, &n, None, None, None).unwrap_err().code,
            "conflict"
        );
    }

    #[test]
    fn fills_boxes_and_creates_new_ones() {
        let (_t, conn) = setup();
        for pid in 0..31u32 {
            insert(&conn, &native(1000 + pid), None, None, None).unwrap();
        }
        let b = boxes::list(&conn).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].count, 30);
        assert_eq!(b[1].count, 1);
    }

    #[test]
    fn move_swaps() {
        let (_t, mut conn) = setup();
        let a = insert(&conn, &native(1), None, None, None).unwrap();
        let b = insert(&conn, &native(2), None, None, None).unwrap();
        move_to(&mut conn, &a.id, b.box_id, b.slot).unwrap();
        assert_eq!(get(&conn, &a.id).unwrap().0.slot, 1);
        assert_eq!(get(&conn, &b.id).unwrap().0.slot, 0);
    }

    #[test]
    fn export_then_import_is_refused_as_duplicate() {
        let (t, mut conn) = setup();
        let v = insert(&conn, &native(7), None, None, None).unwrap();
        let path = export(&conn, t.path(), &v.id).unwrap();
        let r = import_files(&mut conn, std::slice::from_ref(&path), &|_| None).unwrap();
        assert!(r.imported.is_empty());
        remove(&conn, &v.id).unwrap();
        let r = import_files(&mut conn, std::slice::from_ref(&path), &|_| {
            Some("Emerald".into())
        })
        .unwrap();
        assert!(r.imported.is_empty(), "present in a save");
        let r = import_files(&mut conn, &[path], &|_| None).unwrap();
        assert_eq!(r.imported.len(), 1);
    }
}
