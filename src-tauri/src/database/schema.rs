//! Versioned SQLite schema. Migrations are append-only: never edit a shipped
//! migration, add a new one. The applied version lives in `PRAGMA user_version`.

use rusqlite::Connection;

use crate::error::Result;

const MIGRATIONS: &[&str] = &[
    // v1 — initial schema
    r#"
    CREATE TABLE games (
        id              TEXT PRIMARY KEY,          -- first 16 hex chars of the ROM's SHA-256
        rom_path        TEXT NOT NULL UNIQUE,      -- relative to Games/
        file_name       TEXT NOT NULL,
        platform        TEXT NOT NULL,
        size            INTEGER NOT NULL,
        mtime           INTEGER NOT NULL,
        sha256          TEXT NOT NULL,
        md5             TEXT,
        header_code     TEXT,
        header_title    TEXT,
        catalog_key     TEXT,
        overrides_json  TEXT,
        favorite        INTEGER NOT NULL DEFAULT 0,
        completed       INTEGER NOT NULL DEFAULT 0,
        missing         INTEGER NOT NULL DEFAULT 0,
        core_override   TEXT,
        ra_game_id      INTEGER,
        last_played     TEXT,
        play_seconds    INTEGER NOT NULL DEFAULT 0,
        launch_count    INTEGER NOT NULL DEFAULT 0,
        added_at        TEXT NOT NULL
    );

    CREATE TABLE play_sessions (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        game_id     TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
        started_at  TEXT NOT NULL,
        ended_at    TEXT,
        seconds     INTEGER,
        exit_code   INTEGER,
        error       TEXT
    );

    CREATE TABLE backups (
        id           TEXT PRIMARY KEY,
        game_id      TEXT,
        save_path    TEXT NOT NULL,                -- absolute path of the save that was backed up
        backup_path  TEXT NOT NULL,                -- absolute path of the copy
        sha256       TEXT NOT NULL,
        size         INTEGER NOT NULL,
        reason       TEXT NOT NULL,                -- manual | pre-launch | pre-transfer | pre-restore | organize
        automatic    INTEGER NOT NULL,
        transfer_id  TEXT,
        created_at   TEXT NOT NULL
    );
    CREATE INDEX backups_game ON backups(game_id, created_at);

    CREATE TABLE vault_boxes (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        name        TEXT NOT NULL,
        position    INTEGER NOT NULL,
        created_at  TEXT NOT NULL
    );

    CREATE TABLE vault_pokemon (
        id              TEXT PRIMARY KEY,
        box_id          INTEGER NOT NULL REFERENCES vault_boxes(id),
        slot            INTEGER NOT NULL,
        format          TEXT NOT NULL,
        raw             BLOB NOT NULL,             -- native bytes, verbatim
        fingerprint     TEXT NOT NULL UNIQUE,
        species         INTEGER NOT NULL,
        nickname        TEXT NOT NULL,
        level           INTEGER NOT NULL,
        shiny           INTEGER NOT NULL,
        canonical_json  TEXT NOT NULL,
        source_game_id  TEXT,
        source_label    TEXT,
        added_at        TEXT NOT NULL,
        UNIQUE (box_id, slot)
    );

    CREATE TABLE transfers (
        id              TEXT PRIMARY KEY,
        created_at      TEXT NOT NULL,
        completed_at    TEXT,
        status          TEXT NOT NULL,             -- committed | rolled_back | failed
        kind            TEXT NOT NULL,             -- save_to_vault | vault_to_save | save_to_save
        fingerprint     TEXT NOT NULL,
        species         INTEGER NOT NULL,
        nickname        TEXT NOT NULL,
        source_label    TEXT NOT NULL,
        dest_label      TEXT NOT NULL,
        source_game_id  TEXT,
        dest_game_id    TEXT,
        details_json    TEXT,
        error           TEXT
    );

    CREATE TABLE collection_log (
        fingerprint     TEXT PRIMARY KEY,
        species         INTEGER NOT NULL,
        nickname        TEXT NOT NULL,
        shiny           INTEGER NOT NULL,
        first_seen_at   TEXT NOT NULL,
        last_seen_at    TEXT NOT NULL,
        last_location   TEXT NOT NULL
    );

    CREATE TABLE ra_cache (
        game_id     TEXT PRIMARY KEY,
        fetched_at  TEXT NOT NULL,
        json        TEXT NOT NULL
    );
    "#,
    // v2 — ROM hacks: detected hack identity per game.
    r#"
    ALTER TABLE games ADD COLUMN hack_key TEXT;
    "#,
];

pub fn migrate(conn: &mut Connection) -> Result<u32> {
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "synchronous", "FULL")?;
    let current: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let version = i as u32 + 1;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
        log::info!("database migrated to v{version}");
    }
    Ok(MIGRATIONS.len() as u32)
}

pub fn open(path: &std::path::Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_idempotently() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("t.db");
        let c = open(&p).unwrap();
        let v: u32 = c
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v as usize, MIGRATIONS.len());
        drop(c);
        open(&p).unwrap();
    }
}
