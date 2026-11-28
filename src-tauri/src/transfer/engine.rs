//! Transfer engine: plan (pure, in memory) → preview, or plan → execute.
//!
//! Execution order (see ARCHITECTURE.md §7):
//! 1. plan + verify new save images in memory (every other slot byte-identical)
//! 2. verified backups of every touched save
//! 3. journal (PREPARED)
//! 4. BEGIN db tx: vault insert/delete + history row
//! 5. atomic write destination, then source; re-hash each from disk
//! 6. journal (FILES_WRITTEN) → COMMIT → journal (COMMITTED)
//!
//! Any failure: restore written files from memory, rollback, journal ROLLED_BACK.

use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::compatibility::{self, Check, Context};
use super::transaction::{insert_record, Journal, JournalFile, JournalState, TransferRecord};
use crate::app::paths::Paths;
use crate::database::repository::now;
use crate::error::{AppError, Context as _, Result};
use crate::pokemon::formats::{decode_native, EditableSave, SaveFamily, SlotRef};
use crate::pokemon::model::{NativePokemon, Pokemon};
use crate::saves::atomic::{atomic_write, sha256_file, sha256_hex};
use crate::saves::backup::{self, BackupReason};
use crate::vault::storage;

/// A save file participating in a transfer, resolved by the command layer.
#[derive(Debug, Clone)]
pub struct SaveTarget {
    pub game_id: String,
    pub title: String,
    pub family: SaveFamily,
    pub path: PathBuf,
    pub has_save_states: bool,
    /// ROM hack name when the game is a hack.
    pub hack: Option<String>,
    /// Set by the caller when this save must not be written (e.g. an unverified hack).
    pub read_only: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Side {
    Save {
        target: SaveTarget,
        slot: Option<SlotRef>,
    },
    Vault {
        pokemon_id: Option<String>,
        box_id: Option<i64>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferPreview {
    pub allowed: bool,
    pub pokemon: Pokemon,
    pub kind: String,
    pub source_label: String,
    pub dest_label: String,
    pub checks: Vec<Check>,
    pub blockers: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferOutcome {
    pub transfer_id: String,
    pub dest_label: String,
    pub vault_id: Option<String>,
}

struct SaveEdit {
    target: SaveTarget,
    before: Vec<u8>,
    after: EditableSave,
    slot: SlotRef,
}

struct Plan {
    native: NativePokemon,
    pokemon: Pokemon,
    kind: &'static str,
    source_label: String,
    dest_label: String,
    src_edit: Option<SaveEdit>,
    dst_edit: Option<SaveEdit>,
    vault_remove: Option<String>,
    vault_insert: Option<Option<i64>>,
    source_game_id: Option<String>,
    dest_game_id: Option<String>,
    source_label_for_vault: String,
    checks: Vec<Check>,
    warnings: Vec<String>,
}

fn load_save(t: &SaveTarget) -> Result<(Vec<u8>, EditableSave)> {
    let bytes = fs::read(&t.path).ctx(|| format!("reading {}", t.path.display()))?;
    let save = EditableSave::open(bytes.clone(), t.family)?;
    Ok((bytes, save))
}

/// The new image must parse, contain exactly the intended change, and leave every
/// other Pokémon untouched. Comparison is by content per box, so it also holds for
/// Gen I/II packed lists where later entries shift after a removal.
fn verify_image(edit: &SaveEdit, expected: Option<&NativePokemon>) -> Result<()> {
    let old = EditableSave::open(edit.before.clone(), edit.target.family)?;
    let new = EditableSave::open(edit.after.bytes().to_vec(), edit.target.family).map_err(|e| {
        AppError::unsafe_op(format!("The modified save would not load: {}", e.message))
    })?;
    let SlotRef::Box {
        box_index: tb,
        slot: ts,
    } = edit.slot
    else {
        return Err(AppError::unsafe_op("Only PC box slots can be changed."));
    };
    let (boxes, cap) = new.box_layout();
    let contents = |save: &EditableSave, b: usize| -> Result<Vec<(usize, Vec<u8>)>> {
        let mut v = Vec::new();
        for s in 0..cap {
            if let Some(m) = save.read_slot(SlotRef::Box {
                box_index: b,
                slot: s,
            })? {
                v.push((s, m.bytes));
            }
        }
        Ok(v)
    };
    for b in 0..boxes {
        let before = contents(&old, b)?;
        let after = contents(&new, b)?;
        let mut want: Vec<Vec<u8>> = before.iter().map(|(_, m)| m.clone()).collect();
        if b == tb {
            let pos = before
                .iter()
                .position(|(s, _)| *s >= ts)
                .unwrap_or(before.len());
            match expected {
                None => {
                    if before.get(pos).map(|(s, _)| *s) != Some(ts) {
                        return Err(AppError::unsafe_op(
                            "Verification failed: the source slot was already empty.",
                        ));
                    }
                    want.remove(pos);
                }
                Some(m) => want.insert(pos, m.bytes.clone()),
            }
        }
        let got: Vec<Vec<u8>> = after.iter().map(|(_, m)| m.clone()).collect();
        if got != want {
            return Err(AppError::unsafe_op(if b == tb {
                "Verification failed: the box would not contain exactly the intended change."
            } else {
                "Verification failed: another Pokémon in the save would change."
            }));
        }
    }
    if let Some(m) = expected {
        if new.read_slot(edit.slot)?.as_ref() != Some(m) {
            return Err(AppError::unsafe_op(
                "Verification failed: the target slot does not hold the expected data.",
            ));
        }
    }
    for i in 0..6 {
        let r = SlotRef::Party { index: i };
        if new.read_slot(r)? != old.read_slot(r)? {
            return Err(AppError::unsafe_op(
                "Verification failed: the party would change.",
            ));
        }
    }
    let diff = edit
        .before
        .iter()
        .zip(edit.after.bytes())
        .filter(|(a, b)| a != b)
        .count();
    let max = new.max_diff_bytes();
    if diff > max || edit.before.len() != edit.after.bytes().len() {
        return Err(AppError::unsafe_op(format!(
            "Verification failed: {diff} bytes would change (maximum {max})."
        )));
    }
    Ok(())
}

fn save_label(t: &SaveTarget, slot: Option<SlotRef>, save: &EditableSave) -> String {
    let names = save.box_names();
    match slot {
        Some(s) => format!("{} · {}", t.title, s.describe(&names)),
        None => t.title.clone(),
    }
}

fn plan(conn: &Connection, source: &Side, dest: &Side, expected_fingerprint: &str) -> Result<Plan> {
    if let (Side::Save { target: a, .. }, Side::Save { target: b, .. }) = (source, dest) {
        if a.game_id == b.game_id || a.path == b.path {
            return Err(AppError::invalid(
                "Source and destination are the same save. Use the in-game PC to reorganize boxes.",
            ));
        }
    }
    if matches!((source, dest), (Side::Vault { .. }, Side::Vault { .. })) {
        return Err(AppError::invalid(
            "Use the Vault screen to move Pokémon between Vault boxes.",
        ));
    }

    let mut warnings = Vec::new();
    let mut src_block: Option<String> = None;
    let mut dst_block: Option<String> = None;
    // ── Source ─────────────────────────────────────────────────────
    let (native, src_edit, vault_remove, source_label, source_family, source_slot, source_game_id) =
        match source {
            Side::Save { target, slot } => {
                let slot =
                    slot.ok_or_else(|| AppError::invalid("Choose which Pokémon to transfer."))?;
                let (before, save) = load_save(target)?;
                let native = save.read_slot(slot)?.ok_or_else(|| {
                    AppError::conflict("That slot is empty now. Reload the save and try again.")
                })?;
                let label = save_label(target, Some(slot), &save);
                let mut after = save.clone();
                src_block = target.read_only.clone().or_else(|| save.read_only_reason());
                if src_block.is_none() && matches!(slot, SlotRef::Box { .. }) {
                    if let Err(e) = after.write_slot(slot, None) {
                        src_block = Some(e.message);
                    }
                }
                if target.has_save_states {
                    warnings.push(format!(
                    "{} has emulator save states. Loading a state made before this transfer would bring the old save back into the game.",
                    target.title
                ));
                }
                (
                    native,
                    Some(SaveEdit {
                        target: target.clone(),
                        before,
                        after,
                        slot,
                    }),
                    None,
                    label,
                    Some(target.family),
                    Some(slot),
                    Some(target.game_id.clone()),
                )
            }
            Side::Vault { pokemon_id, .. } => {
                let id = pokemon_id
                    .as_deref()
                    .ok_or_else(|| AppError::invalid("Choose which Pokémon to transfer."))?;
                let (v, native) = storage::get(conn, id)?;
                (
                    native,
                    None,
                    Some(id.to_string()),
                    format!("Pokémon Vault · Box {} slot {}", v.box_id, v.slot + 1),
                    None,
                    None,
                    None,
                )
            }
        };
    let pokemon = decode_native(&native)?;
    if pokemon.fingerprint != expected_fingerprint {
        return Err(AppError::conflict(
            "The selected Pokémon has changed since it was loaded. Reload and try again.",
        ));
    }

    // ── Destination ────────────────────────────────────────────────
    let (dst_edit, vault_insert, dest_label, dest_family, dest_format, dest_game_id) = match dest {
        Side::Save { target, slot } => {
            let (before, save) = load_save(target)?;
            dst_block = target.read_only.clone().or_else(|| save.read_only_reason());
            let slot = match slot {
                Some(s) => {
                    if save.read_slot(*s)?.is_some() {
                        return Err(AppError::conflict(
                            "The chosen destination slot is occupied.",
                        ));
                    }
                    *s
                }
                None => match save.first_empty_slot() {
                    Some(s) => s,
                    None if dst_block.is_some() => SlotRef::Box {
                        box_index: 0,
                        slot: 0,
                    },
                    None => {
                        return Err(AppError::conflict(format!(
                            "Every PC box in {} is full (or not yet usable).",
                            target.title
                        )))
                    }
                },
            };
            if save.all_fingerprints().contains(&pokemon.fingerprint) {
                return Err(AppError::conflict(format!(
                    "This Pokémon already exists in {}. Pokémon can only exist in one place.",
                    target.title
                )));
            }
            let label = save_label(target, Some(slot), &save);
            let fmt = save.native_format();
            let mut after = save;
            if fmt == native.format && dst_block.is_none() {
                if let Err(e) = after.write_slot(slot, Some(&native)) {
                    dst_block = Some(e.message);
                }
            }
            if target.has_save_states {
                warnings.push(format!(
                    "{} has emulator save states. Loading a state made before this transfer would remove the Pokémon from the game again.",
                    target.title
                ));
            }
            (
                Some(SaveEdit {
                    target: target.clone(),
                    before,
                    after,
                    slot,
                }),
                None,
                label,
                Some(target.family),
                fmt,
                Some(target.game_id.clone()),
            )
        }
        Side::Vault { box_id, .. } => {
            if storage::fingerprint_exists(conn, &pokemon.fingerprint)? {
                return Err(AppError::conflict("This Pokémon is already in the Vault."));
            }
            (
                None,
                Some(*box_id),
                "Pokémon Vault".to_string(),
                None,
                native.format,
                None,
            )
        }
    };

    let hack_of = |side: &Side| match side {
        Side::Save { target, .. } => target.hack.clone(),
        Side::Vault { .. } => None,
    };
    let mut checks = compatibility::evaluate(
        &native,
        &Context {
            source_family,
            source_slot,
            dest_family,
            dest_format,
            source_hack: hack_of(source),
            dest_hack: hack_of(dest),
        },
    );
    if let Some(r) = src_block {
        checks.push(Check::fail("Source save", r));
    }
    if let Some(r) = dst_block {
        checks.push(Check::fail("Destination save", r));
    }
    let kind = match (source, dest) {
        (Side::Save { .. }, Side::Vault { .. }) => "save_to_vault",
        (Side::Vault { .. }, Side::Save { .. }) => "vault_to_save",
        _ => "save_to_save",
    };
    Ok(Plan {
        source_label_for_vault: source_label.clone(),
        native,
        pokemon,
        kind,
        source_label,
        dest_label,
        src_edit,
        dst_edit,
        vault_remove,
        vault_insert,
        source_game_id,
        dest_game_id,
        checks,
        warnings,
    })
}

pub fn preview(
    conn: &Connection,
    source: &Side,
    dest: &Side,
    expected_fingerprint: &str,
) -> Result<TransferPreview> {
    let p = plan(conn, source, dest, expected_fingerprint)?;
    let mut blockers = compatibility::blockers(&p.checks);
    if blockers.is_empty() {
        for (edit, expected) in [(&p.src_edit, None), (&p.dst_edit, Some(&p.native))] {
            if let Some(e) = edit {
                if let Err(err) = verify_image(e, expected) {
                    blockers.push(err.message);
                }
            }
        }
    }
    let mut warnings = p.warnings.clone();
    warnings.extend(
        p.checks
            .iter()
            .filter(|c| !c.ok && !c.blocking)
            .map(|c| format!("{}: {}", c.label, c.detail)),
    );
    Ok(TransferPreview {
        allowed: blockers.is_empty(),
        pokemon: p.pokemon,
        kind: p.kind.to_string(),
        source_label: p.source_label,
        dest_label: p.dest_label,
        checks: p.checks,
        blockers,
        warnings,
    })
}

/// Hook for tests to inject failures at precise points.
#[derive(Default)]
pub struct FaultInjection {
    pub fail_after_dest_write: bool,
    pub fail_before_commit: bool,
}

pub fn execute(
    conn: &mut Connection,
    paths: &Paths,
    source: &Side,
    dest: &Side,
    expected_fingerprint: &str,
) -> Result<TransferOutcome> {
    execute_with(
        conn,
        paths,
        source,
        dest,
        expected_fingerprint,
        &FaultInjection::default(),
    )
}

pub fn execute_with(
    conn: &mut Connection,
    paths: &Paths,
    source: &Side,
    dest: &Side,
    expected_fingerprint: &str,
    faults: &FaultInjection,
) -> Result<TransferOutcome> {
    let p = plan(conn, source, dest, expected_fingerprint)?;
    let blockers = compatibility::blockers(&p.checks);
    if !blockers.is_empty() {
        return Err(AppError::new("blocked", blockers.join(" ")));
    }
    if let Some(e) = &p.src_edit {
        verify_image(e, None)?;
    }
    if let Some(e) = &p.dst_edit {
        verify_image(e, Some(&p.native))?;
    }

    let txid = uuid::Uuid::new_v4().to_string();
    let edits: Vec<&SaveEdit> = [p.dst_edit.as_ref(), p.src_edit.as_ref()]
        .into_iter()
        .flatten()
        .collect();

    // ── Backups + journal ──────────────────────────────────────────
    let mut journal = Journal {
        id: txid.clone(),
        created_at: now(),
        state: JournalState::Prepared,
        kind: p.kind.into(),
        fingerprint: p.pokemon.fingerprint.clone(),
        files: vec![],
    };
    for e in &edits {
        let b = backup::create_backup(
            conn,
            paths,
            Some(&e.target.game_id),
            &e.target.path,
            BackupReason::PreTransfer,
            Some(&txid),
        )?;
        let before_sha = sha256_hex(&e.before);
        if b.sha256 != before_sha {
            return Err(AppError::conflict(format!(
                "{} changed while preparing the transfer. Nothing was modified.",
                e.target.title
            )));
        }
        journal.files.push(JournalFile {
            path: e.target.path.clone(),
            before_sha,
            after_sha: sha256_hex(e.after.bytes()),
            backup_path: PathBuf::from(b.backup_path),
        });
    }
    journal.write(&paths.vault_transfers)?;

    // ── Transaction ────────────────────────────────────────────────
    let record = TransferRecord {
        id: txid.clone(),
        created_at: journal.created_at.clone(),
        completed_at: Some(now()),
        status: "committed".into(),
        kind: p.kind.into(),
        fingerprint: p.pokemon.fingerprint.clone(),
        species: p.pokemon.species,
        nickname: p.pokemon.nickname.clone(),
        source_label: p.source_label.clone(),
        dest_label: p.dest_label.clone(),
        source_game_id: p.source_game_id.clone(),
        dest_game_id: p.dest_game_id.clone(),
        error: None,
    };

    let mut written: Vec<usize> = Vec::new();
    let result = (|| -> Result<Option<String>> {
        let tx = conn.transaction()?;
        let mut vault_id = None;
        if let Some(id) = &p.vault_remove {
            storage::remove(&tx, id)?;
        }
        if let Some(box_id) = p.vault_insert {
            let src_label = p.source_label_for_vault.clone();
            let v = storage::insert(
                &tx,
                &p.native,
                box_id,
                p.source_game_id.as_deref(),
                Some(&src_label),
            )?;
            vault_id = Some(v.id);
        }
        insert_record(&tx, &record)?;

        for (i, e) in edits.iter().enumerate() {
            // Re-check the file right before replacing it.
            if sha256_file(&e.target.path)? != journal.files[i].before_sha {
                return Err(AppError::conflict(format!(
                    "{} was modified during the transfer.",
                    e.target.title
                )));
            }
            atomic_write(&e.target.path, e.after.bytes())?;
            written.push(i);
            if sha256_file(&e.target.path)? != journal.files[i].after_sha {
                return Err(AppError::corrupt(format!(
                    "{} did not verify after writing.",
                    e.target.title
                )));
            }
            if i == 0 && faults.fail_after_dest_write {
                return Err(AppError::new(
                    "injected",
                    "Injected failure after destination write",
                ));
            }
        }
        journal.set_state(&paths.vault_transfers, JournalState::FilesWritten)?;
        if faults.fail_before_commit {
            return Err(AppError::new("injected", "Injected failure before commit"));
        }
        tx.commit()?;
        Ok(vault_id)
    })();

    match result {
        Ok(vault_id) => {
            let _ = journal.set_state(&paths.vault_transfers, JournalState::Committed);
            log::info!(
                "transfer {txid} committed: {} {} → {}",
                p.pokemon.nickname,
                p.source_label,
                p.dest_label
            );
            Ok(TransferOutcome {
                transfer_id: txid,
                dest_label: p.dest_label,
                vault_id,
            })
        }
        Err(err) => {
            let mut restore_errors = Vec::new();
            for &i in &written {
                let e = edits[i];
                if let Err(re) = atomic_write(&e.target.path, &e.before).and_then(|_| {
                    if sha256_file(&e.target.path)? == journal.files[i].before_sha {
                        Ok(())
                    } else {
                        Err(AppError::corrupt("restore verification failed"))
                    }
                }) {
                    restore_errors.push(format!("{}: {}", e.target.title, re.message));
                }
            }
            if restore_errors.is_empty() {
                let _ = journal.set_state(&paths.vault_transfers, JournalState::RolledBack);
                let _ = insert_record(
                    conn,
                    &TransferRecord {
                        status: "rolled_back".into(),
                        error: Some(err.message.clone()),
                        ..record
                    },
                );
                log::warn!("transfer {txid} rolled back: {}", err.message);
                Err(AppError::new(
                    err.code,
                    format!("{} Nothing was changed.", err.message),
                ))
            } else {
                let _ = journal.set_state(&paths.vault_transfers, JournalState::NeedsAttention);
                let _ = insert_record(
                    conn,
                    &TransferRecord {
                        status: "failed".into(),
                        error: Some(err.message.clone()),
                        ..record
                    },
                );
                log::error!(
                    "transfer {txid} failed and could not be fully restored: {restore_errors:?}"
                );
                Err(AppError::corrupt(format!(
                    "{} Restoring failed for: {}. Pre-transfer backups are in Data/backups (transfer {}).",
                    err.message,
                    restore_errors.join("; "),
                    &txid[..8]
                )))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema;
    use crate::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};
    use crate::pokemon::formats::gen3::save::fixtures::blank_save;
    use crate::pokemon::formats::gen3::save::{Gen3Game, Gen3Save};
    use crate::transfer::transaction;
    use crate::vault::boxes;

    struct Env {
        _tmp: tempfile::TempDir,
        paths: Paths,
        conn: Connection,
        emerald: SaveTarget,
        firered: SaveTarget,
        mon: [u8; 80],
    }

    fn env() -> Env {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("Pokemon Center"));
        paths.ensure_layout().unwrap();
        let conn = schema::open(&paths.db).unwrap();
        boxes::ensure_default(&conn).unwrap();
        let mon = make(&MonSpec {
            pid: 0x0BAD_F00D,
            nickname: "SPARKY",
            ..Default::default()
        });
        let mut em = Gen3Save::parse(blank_save(Gen3Game::Emerald, 9, Some(8)), None).unwrap();
        em.set_box_slot(2, 5, Some(&mon)).unwrap();
        let em_path = paths.saves.join("Game Boy Advance/Emerald.srm");
        fs::write(&em_path, em.bytes()).unwrap();
        let fr_path = paths.saves.join("Game Boy Advance/FireRed.srm");
        fs::write(&fr_path, blank_save(Gen3Game::FireRedLeafGreen, 3, None)).unwrap();
        let t = |id: &str, title: &str, fam, path: PathBuf| SaveTarget {
            game_id: id.into(),
            title: title.into(),
            family: fam,
            path,
            has_save_states: false,
            hack: None,
            read_only: None,
        };
        Env {
            emerald: t("em", "Pokémon Emerald", SaveFamily::Gen3Emerald, em_path),
            firered: t(
                "fr",
                "Pokémon FireRed",
                SaveFamily::Gen3FireRedLeafGreen,
                fr_path,
            ),
            paths,
            conn,
            _tmp: tmp,
            mon,
        }
    }

    fn fp(mon: &[u8; 80]) -> String {
        crate::pokemon::formats::gen3::pk3::Pk3::from_bytes(mon)
            .unwrap()
            .fingerprint()
    }

    fn count_in(path: &std::path::Path, family: SaveFamily, fingerprint: &str) -> usize {
        let s = EditableSave::open(fs::read(path).unwrap(), family).unwrap();
        s.all_fingerprints()
            .iter()
            .filter(|f| *f == fingerprint)
            .count()
    }

    fn src_slot() -> Option<SlotRef> {
        Some(SlotRef::Box {
            box_index: 2,
            slot: 5,
        })
    }

    #[test]
    fn save_to_vault_moves_exactly_once() {
        let mut e = env();
        let f = fp(&e.mon);
        let src = Side::Save {
            target: e.emerald.clone(),
            slot: src_slot(),
        };
        let dst = Side::Vault {
            pokemon_id: None,
            box_id: None,
        };
        let pv = preview(&e.conn, &src, &dst, &f).unwrap();
        assert!(pv.allowed, "{:?}", pv.blockers);
        let out = execute(&mut e.conn, &e.paths, &src, &dst, &f).unwrap();
        assert_eq!(count_in(&e.emerald.path, SaveFamily::Gen3Emerald, &f), 0);
        let (v, native) = storage::get(&e.conn, out.vault_id.as_deref().unwrap()).unwrap();
        assert_eq!(native.bytes, e.mon.to_vec(), "bytes preserved verbatim");
        assert_eq!(v.pokemon.nickname, "SPARKY");
        assert_eq!(
            transaction::list_records(&e.conn, 10).unwrap()[0].status,
            "committed"
        );
        // Repeating is impossible: the slot is empty now.
        assert_eq!(
            execute(&mut e.conn, &e.paths, &src, &dst, &f)
                .unwrap_err()
                .code,
            "conflict"
        );
    }

    #[test]
    fn vault_to_save_and_save_to_save_roundtrip() {
        let mut e = env();
        let f = fp(&e.mon);
        let out = execute(
            &mut e.conn,
            &e.paths,
            &Side::Save {
                target: e.emerald.clone(),
                slot: src_slot(),
            },
            &Side::Vault {
                pokemon_id: None,
                box_id: None,
            },
            &f,
        )
        .unwrap();
        let vid = out.vault_id.unwrap();
        execute(
            &mut e.conn,
            &e.paths,
            &Side::Vault {
                pokemon_id: Some(vid.clone()),
                box_id: None,
            },
            &Side::Save {
                target: e.firered.clone(),
                slot: None,
            },
            &f,
        )
        .unwrap();
        assert!(storage::get(&e.conn, &vid).is_err());
        assert_eq!(
            count_in(&e.firered.path, SaveFamily::Gen3FireRedLeafGreen, &f),
            1
        );
        // FireRed → Emerald directly.
        let fr = EditableSave::open(
            fs::read(&e.firered.path).unwrap(),
            SaveFamily::Gen3FireRedLeafGreen,
        )
        .unwrap();
        let slot = fr.find_fingerprint(&f).unwrap();
        execute(
            &mut e.conn,
            &e.paths,
            &Side::Save {
                target: e.firered.clone(),
                slot: Some(slot),
            },
            &Side::Save {
                target: e.emerald.clone(),
                slot: None,
            },
            &f,
        )
        .unwrap();
        assert_eq!(
            count_in(&e.firered.path, SaveFamily::Gen3FireRedLeafGreen, &f),
            0
        );
        assert_eq!(count_in(&e.emerald.path, SaveFamily::Gen3Emerald, &f), 1);
        // Each executed transfer left verified backups.
        assert!(backup::list_backups(&e.conn, Some("em")).unwrap().len() >= 2);
    }

    #[test]
    fn failure_after_partial_write_rolls_everything_back() {
        let mut e = env();
        let f = fp(&e.mon);
        let em_before = fs::read(&e.emerald.path).unwrap();
        let fr_before = fs::read(&e.firered.path).unwrap();
        for faults in [
            FaultInjection {
                fail_after_dest_write: true,
                ..Default::default()
            },
            FaultInjection {
                fail_before_commit: true,
                ..Default::default()
            },
        ] {
            let err = execute_with(
                &mut e.conn,
                &e.paths,
                &Side::Save {
                    target: e.emerald.clone(),
                    slot: src_slot(),
                },
                &Side::Save {
                    target: e.firered.clone(),
                    slot: None,
                },
                &f,
                &faults,
            )
            .unwrap_err();
            assert_eq!(err.code, "injected");
            assert_eq!(fs::read(&e.emerald.path).unwrap(), em_before);
            assert_eq!(fs::read(&e.firered.path).unwrap(), fr_before);
        }
        let recs = transaction::list_records(&e.conn, 10).unwrap();
        assert!(recs.iter().all(|r| r.status == "rolled_back"));
    }

    #[test]
    fn crash_recovery_restores_uncommitted_files() {
        let mut e = env();
        let f = fp(&e.mon);
        let em_before = fs::read(&e.emerald.path).unwrap();
        // Simulate a crash: files written, DB never committed, journal left behind.
        let _ = execute_with(
            &mut e.conn,
            &e.paths,
            &Side::Save {
                target: e.emerald.clone(),
                slot: src_slot(),
            },
            &Side::Vault {
                pokemon_id: None,
                box_id: None,
            },
            &f,
            &FaultInjection {
                fail_before_commit: true,
                ..Default::default()
            },
        );
        // Undo the in-process rollback to emulate a power cut before it ran.
        let j: Journal = serde_json::from_slice(
            &fs::read(
                fs::read_dir(&e.paths.vault_transfers)
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap()
                    .path(),
            )
            .unwrap(),
        )
        .unwrap();
        let mut after = EditableSave::open(em_before.clone(), SaveFamily::Gen3Emerald).unwrap();
        after.write_slot(src_slot().unwrap(), None).unwrap();
        fs::write(&e.emerald.path, after.bytes()).unwrap();
        let mut j2 = j.clone();
        j2.state = JournalState::FilesWritten;
        j2.write(&e.paths.vault_transfers).unwrap();
        e.conn.execute("DELETE FROM transfers", []).unwrap();

        let notices = transaction::recover(&e.conn, &e.paths.vault_transfers).unwrap();
        assert_eq!(notices.len(), 1, "{notices:?}");
        assert_eq!(fs::read(&e.emerald.path).unwrap(), em_before);
        assert!(storage::list(&e.conn, None).unwrap().is_empty());
        assert!(
            transaction::recover(&e.conn, &e.paths.vault_transfers)
                .unwrap()
                .is_empty(),
            "idempotent"
        );
    }

    #[test]
    fn refuses_stale_selection_duplicates_and_same_save() {
        let mut e = env();
        let f = fp(&e.mon);
        let src = Side::Save {
            target: e.emerald.clone(),
            slot: src_slot(),
        };
        assert_eq!(
            preview(
                &e.conn,
                &src,
                &Side::Vault {
                    pokemon_id: None,
                    box_id: None
                },
                "pk3:0:0"
            )
            .unwrap_err()
            .code,
            "conflict"
        );
        assert_eq!(
            preview(
                &e.conn,
                &src,
                &Side::Save {
                    target: e.emerald.clone(),
                    slot: None
                },
                &f
            )
            .unwrap_err()
            .code,
            "invalid"
        );
        // Put a copy of the same Pokémon into FireRed (as if duplicated externally) → refused.
        let mut fr = Gen3Save::parse(fs::read(&e.firered.path).unwrap(), None).unwrap();
        fr.set_box_slot(0, 0, Some(&e.mon)).unwrap();
        fs::write(&e.firered.path, fr.bytes()).unwrap();
        assert_eq!(
            preview(
                &e.conn,
                &src,
                &Side::Save {
                    target: e.firered.clone(),
                    slot: None
                },
                &f
            )
            .unwrap_err()
            .code,
            "conflict"
        );
        let _ = &mut e.conn;
    }
}
