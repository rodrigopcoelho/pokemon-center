//! Data-integrity scenarios for transfers, backups and the launcher.
//! Everything runs on disposable synthetic saves in temporary folders.

use std::fs;
use std::path::PathBuf;

use pokemon_center_lib::app::paths::Paths;
use pokemon_center_lib::database::schema;
use pokemon_center_lib::pokemon::formats::gen3::pk3::{
    fixtures::{make, MonSpec},
    Pk3,
};
use pokemon_center_lib::pokemon::formats::gen3::save::{fixtures::blank_save, Gen3Game, Gen3Save};
use pokemon_center_lib::pokemon::formats::{EditableSave, SaveFamily, SlotRef};
use pokemon_center_lib::pokemon::model::{NativeFormat, NativePokemon};
use pokemon_center_lib::transfer::engine::{self, FaultInjection, SaveTarget, Side};
use pokemon_center_lib::transfer::transaction::{self, Journal, JournalState};
use pokemon_center_lib::vault::{boxes, storage};
use rusqlite::Connection;

struct Env {
    _tmp: tempfile::TempDir,
    paths: Paths,
    conn: Connection,
    src: SaveTarget,
    dst: SaveTarget,
    fp: String,
}

const SLOT: SlotRef = SlotRef::Box {
    box_index: 1,
    slot: 4,
};

fn target(id: &str, family: SaveFamily, path: PathBuf) -> SaveTarget {
    SaveTarget {
        game_id: id.into(),
        title: id.into(),
        family,
        path,
        has_save_states: false,
        hack: None,
        read_only: None,
    }
}

/// Source (Emerald) and destination (FireRed) live in different folders so one
/// can be made unwritable independently.
fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("Pokemon Center"));
    paths.ensure_layout().unwrap();
    let conn = schema::open(&paths.db).unwrap();
    boxes::ensure_default(&conn).unwrap();
    let mon = make(&MonSpec {
        pid: 0x1357_9BDF,
        ..Default::default()
    });
    let mut em = Gen3Save::parse(blank_save(Gen3Game::Emerald, 4, Some(3)), None).unwrap();
    em.set_box_slot(1, 4, Some(&mon)).unwrap();
    let src_dir = paths.saves.join("src");
    let dst_dir = paths.saves.join("dst");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();
    fs::write(src_dir.join("em.srm"), em.bytes()).unwrap();
    fs::write(
        dst_dir.join("fr.srm"),
        blank_save(Gen3Game::FireRedLeafGreen, 2, None),
    )
    .unwrap();
    Env {
        src: target("em", SaveFamily::Gen3Emerald, src_dir.join("em.srm")),
        dst: target(
            "fr",
            SaveFamily::Gen3FireRedLeafGreen,
            dst_dir.join("fr.srm"),
        ),
        fp: Pk3::from_bytes(&mon).unwrap().fingerprint(),
        paths,
        conn,
        _tmp: tmp,
    }
}

fn snapshot(e: &Env) -> (Vec<u8>, Vec<u8>, usize) {
    (
        fs::read(&e.src.path).unwrap(),
        fs::read(&e.dst.path).unwrap(),
        storage::list(&e.conn, None).unwrap().len(),
    )
}

fn count_everywhere(e: &Env) -> usize {
    let in_save = |t: &SaveTarget| {
        EditableSave::open(fs::read(&t.path).unwrap(), t.family)
            .unwrap()
            .all_fingerprints()
            .iter()
            .filter(|f| **f == e.fp)
            .count()
    };
    in_save(&e.src)
        + in_save(&e.dst)
        + storage::list(&e.conn, None)
            .unwrap()
            .iter()
            .filter(|v| v.pokemon.fingerprint == e.fp)
            .count()
}

fn s2s(e: &Env) -> (Side, Side) {
    (
        Side::Save {
            target: e.src.clone(),
            slot: Some(SLOT),
        },
        Side::Save {
            target: e.dst.clone(),
            slot: None,
        },
    )
}

#[cfg(unix)]
fn set_writable(dir: &std::path::Path, writable: bool) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        dir,
        fs::Permissions::from_mode(if writable { 0o755 } else { 0o555 }),
    )
    .unwrap();
}

#[test]
fn scenario_1_success_moves_exactly_once() {
    let mut e = env();
    let (s, d) = s2s(&e);
    engine::execute(&mut e.conn, &e.paths, &s, &d, &e.fp).unwrap();
    assert_eq!(count_everywhere(&e), 1);
    assert!(
        EditableSave::open(fs::read(&e.dst.path).unwrap(), e.dst.family)
            .unwrap()
            .find_fingerprint(&e.fp)
            .is_some()
    );
}

#[test]
fn scenario_2_invalid_destination_is_refused_untouched() {
    let mut e = env();
    let mut bad = fs::read(&e.dst.path).unwrap();
    for b in bad.iter_mut().take(0x20000) {
        *b ^= 0x5A;
    }
    fs::write(&e.dst.path, &bad).unwrap();
    let before = snapshot(&e);
    let (s, d) = s2s(&e);
    assert!(engine::preview(&e.conn, &s, &d, &e.fp).is_err());
    assert!(engine::execute(&mut e.conn, &e.paths, &s, &d, &e.fp).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn scenario_3_invalid_source_is_refused_untouched() {
    let mut e = env();
    fs::write(&e.src.path, vec![0xFFu8; 0x20000]).unwrap();
    let before = snapshot(&e);
    let (s, _) = s2s(&e);
    let vault = Side::Vault {
        pokemon_id: None,
        box_id: None,
    };
    assert!(engine::execute(&mut e.conn, &e.paths, &s, &vault, &e.fp).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn scenario_4_and_10_crash_after_destination_write_recovers_both_files() {
    let mut e = env();
    let before = snapshot(&e);
    let (s, d) = s2s(&e);
    // Let the engine fail before commit, then re-create the on-disk state a
    // power cut would have left: destination written, source written, no commit.
    let _ = engine::execute_with(
        &mut e.conn,
        &e.paths,
        &s,
        &d,
        &e.fp,
        &FaultInjection {
            fail_before_commit: true,
            ..Default::default()
        },
    );
    let journal_path = fs::read_dir(&e.paths.vault_transfers)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut j: Journal = serde_json::from_slice(&fs::read(&journal_path).unwrap()).unwrap();
    let mut src_after = EditableSave::open(before.0.clone(), e.src.family).unwrap();
    src_after.write_slot(SLOT, None).unwrap();
    let mut dst_after = EditableSave::open(before.1.clone(), e.dst.family).unwrap();
    let mon = NativePokemon {
        format: NativeFormat::Pk3,
        bytes: make(&MonSpec {
            pid: 0x1357_9BDF,
            ..Default::default()
        })
        .to_vec(),
    };
    dst_after
        .write_slot(dst_after.first_empty_slot().unwrap(), Some(&mon))
        .unwrap();
    fs::write(&e.src.path, src_after.bytes()).unwrap();
    fs::write(&e.dst.path, dst_after.bytes()).unwrap();
    j.state = JournalState::FilesWritten;
    j.write(&e.paths.vault_transfers).unwrap();
    e.conn.execute("DELETE FROM transfers", []).unwrap();
    assert_eq!(
        count_everywhere(&e),
        1,
        "mid-transfer state still has exactly one copy"
    );

    let notices = transaction::recover(&e.conn, &e.paths.vault_transfers).unwrap();
    assert_eq!(notices.len(), 1);
    assert_eq!(snapshot(&e), before, "both saves restored");
}

#[cfg(unix)]
#[test]
fn scenario_5_6_9_unwritable_destination_changes_nothing() {
    if unsafe_is_root() {
        return; // permission tests are meaningless as root
    }
    let mut e = env();
    let before = snapshot(&e);
    let dst_dir = e.dst.path.parent().unwrap().to_path_buf();
    set_writable(&dst_dir, false);
    let (s, d) = s2s(&e);
    let r = engine::execute(&mut e.conn, &e.paths, &s, &d, &e.fp);
    set_writable(&dst_dir, true);
    assert!(r.is_err());
    assert_eq!(snapshot(&e), before);
    assert_eq!(count_everywhere(&e), 1);
    assert_eq!(
        transaction::list_records(&e.conn, 5).unwrap()[0].status,
        "rolled_back"
    );
}

#[cfg(unix)]
#[test]
fn scenario_9_source_write_fails_after_destination_written_restores_destination() {
    if unsafe_is_root() {
        return;
    }
    let mut e = env();
    let before = snapshot(&e);
    let src_dir = e.src.path.parent().unwrap().to_path_buf();
    // Destination is written first; the source folder refuses the write afterwards.
    set_writable(&src_dir, false);
    let (s, d) = s2s(&e);
    let r = engine::execute(&mut e.conn, &e.paths, &s, &d, &e.fp);
    set_writable(&src_dir, true);
    assert!(r.is_err());
    assert_eq!(
        snapshot(&e),
        before,
        "destination rolled back, source untouched"
    );
    assert_eq!(count_everywhere(&e), 1);
}

#[test]
fn scenario_7_existing_pokemon_is_refused() {
    let mut e = env();
    let mut fr = Gen3Save::parse(fs::read(&e.dst.path).unwrap(), None).unwrap();
    fr.set_box_slot(
        0,
        0,
        Some(&make(&MonSpec {
            pid: 0x1357_9BDF,
            ..Default::default()
        })),
    )
    .unwrap();
    fs::write(&e.dst.path, fr.bytes()).unwrap();
    let before = snapshot(&e);
    let (s, d) = s2s(&e);
    assert_eq!(
        engine::execute(&mut e.conn, &e.paths, &s, &d, &e.fp)
            .unwrap_err()
            .code,
        "conflict"
    );
    assert_eq!(snapshot(&e), before);
}

#[test]
fn scenario_8_database_failure_writes_nothing() {
    let mut e = env();
    e.conn.execute_batch("DROP TABLE transfers;").unwrap();
    let before = snapshot(&e);
    let (s, _) = s2s(&e);
    let vault = Side::Vault {
        pokemon_id: None,
        box_id: None,
    };
    assert!(engine::execute(&mut e.conn, &e.paths, &s, &vault, &e.fp).is_err());
    assert_eq!(snapshot(&e), before);
}

#[test]
fn stress_round_trips_never_duplicate() {
    let mut e = env();
    let vault = Side::Vault {
        pokemon_id: None,
        box_id: None,
    };
    for i in 0..25 {
        // Emerald → Vault → FireRed → Vault → Emerald …
        let (from, to) = if i % 2 == 0 {
            (&e.src, &e.dst)
        } else {
            (&e.dst, &e.src)
        };
        let slot = EditableSave::open(fs::read(&from.path).unwrap(), from.family)
            .unwrap()
            .find_fingerprint(&e.fp)
            .unwrap();
        let out = engine::execute(
            &mut e.conn,
            &e.paths,
            &Side::Save {
                target: from.clone(),
                slot: Some(slot),
            },
            &vault,
            &e.fp,
        )
        .unwrap();
        assert_eq!(count_everywhere(&e), 1);
        let back = Side::Vault {
            pokemon_id: out.vault_id,
            box_id: None,
        };
        engine::execute(
            &mut e.conn,
            &e.paths,
            &back,
            &Side::Save {
                target: to.clone(),
                slot: None,
            },
            &e.fp,
        )
        .unwrap();
        assert_eq!(count_everywhere(&e), 1, "round {i}");
    }
    assert!(transaction::list_records(&e.conn, 100)
        .unwrap()
        .iter()
        .all(|r| r.status == "committed"));
    let leftovers = fs::read_dir(e.src.path.parent().unwrap())
        .unwrap()
        .filter(|x| {
            x.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".tmp-")
        })
        .count();
    assert_eq!(leftovers, 0, "no temporary files left behind");
}

#[cfg(unix)]
#[test]
fn launcher_passes_arguments_without_a_shell() {
    use pokemon_center_lib::app::config::EmulatorConfig;
    use pokemon_center_lib::emulator::{cores::core_extension, launcher};
    use pokemon_center_lib::library::game::Game;
    use std::os::unix::fs::PermissionsExt;

    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("Pokemon Center"));
    paths.ensure_layout().unwrap();
    // A fake "RetroArch" that records each argument on its own line.
    let bin = tmp.path().join("fake-retroarch");
    let out = tmp.path().join("args.txt");
    fs::write(
        &bin,
        format!(
            "#!/bin/sh\nfor a in \"$@\"; do echo \"$a\" >> '{}'; done\n",
            out.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    let cores = tmp.path().join("cores");
    fs::create_dir_all(&cores).unwrap();
    fs::write(
        cores.join(format!("mgba_libretro.{}", core_extension())),
        b"",
    )
    .unwrap();
    // A ROM name with shell metacharacters must arrive as one literal argument.
    let rom_name = "Pokémon $(rm -rf ~); `x` & 'quotes'.gba";
    fs::write(
        paths.games.join("Game Boy Advance").join(rom_name),
        [0u8; 16],
    )
    .unwrap();
    let game: Game = serde_json::from_value(serde_json::json!({
        "id": "g", "romPath": format!("Game Boy Advance/{rom_name}"), "fileName": rom_name, "platform": "gameBoyAdvance",
        "size": 16, "catalogKey": null, "title": "T", "year": null, "releaseDate": null, "generation": null,
        "developer": null, "region": null, "versionLabel": null, "description": null, "headerCode": null,
        "headerTitle": null, "saveFamily": null, "accent": null, "favorite": false, "missing": false,
        "identified": false, "raGameId": null, "md5": null, "lastPlayed": null, "playSeconds": 0, "launchCount": 0,
        "addedAt": "", "hasOverrides": false, "coreOverride": null, "completed": false
    }))
    .unwrap();
    let cfg = EmulatorConfig {
        retroarch_path: Some(bin.to_string_lossy().into()),
        cores_dir: Some(cores.to_string_lossy().into()),
        ..Default::default()
    };
    let chk = launcher::check(&paths, &cfg, &game);
    assert!(chk.ready, "{:?}", chk.problems);
    let append = launcher::write_append_config(&paths, &cfg, game.platform).unwrap();
    let (program, args) = launcher::build_args(&chk, append.as_deref(), true).unwrap();
    let mut child = launcher::spawn_process(&program, &args, &paths.logs.join("ra.log")).unwrap();
    assert!(child.wait().unwrap().success());
    let got: Vec<String> = fs::read_to_string(&out)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(
        got.last().unwrap(),
        &paths
            .games
            .join("Game Boy Advance")
            .join(rom_name)
            .to_string_lossy()
    );
    assert!(got.contains(&"--appendconfig".to_string()) && got.contains(&"-L".to_string()));
    assert!(tmp.path().exists(), "nothing was executed by a shell");
}

#[cfg(unix)]
fn unsafe_is_root() -> bool {
    std::env::var("USER").map(|u| u == "root").unwrap_or(false)
}

#[test]
fn scanner_is_stable_and_skips_unreadable_files() {
    use pokemon_center_lib::library::scanner;
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths::new(tmp.path().join("Pokemon Center"));
    paths.ensure_layout().unwrap();
    let conn = schema::open(&paths.db).unwrap();
    for i in 0..120u32 {
        let mut rom = vec![0u8; 0x400];
        rom[0xAC..0xB0].copy_from_slice(b"BPEE");
        rom[0x200..0x204].copy_from_slice(&i.to_le_bytes());
        fs::write(paths.games.join(format!("Game Boy Advance/r{i}.gba")), rom).unwrap();
    }
    let first = scanner::scan(&conn, &paths, true).unwrap();
    assert_eq!(first.added.len(), 120);
    for _ in 0..30 {
        let r = scanner::scan(&conn, &paths, true).unwrap();
        assert_eq!(
            (r.total, r.added.len(), r.updated.len(), r.missing.len()),
            (120, 0, 0, 0)
        );
    }
    #[cfg(unix)]
    if !unsafe_is_root() {
        use std::os::unix::fs::PermissionsExt;
        let locked = paths.games.join("Game Boy Advance/locked.gba");
        fs::write(&locked, [1u8; 64]).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let r = scanner::scan(&conn, &paths, true).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(r.total, 120, "the rest of the library is still scanned");
        assert!(r.notices.iter().any(|n| n.contains("locked.gba")));
    }
}
