//! Library scan: find ROMs under `Games/`, identify them, organize them into
//! the right platform folder, and sync the `games` table.
//!
//! Guarantees: ROM contents are never modified; files are only *moved*, and
//! never onto an existing file. Saves found beside a ROM are moved into
//! `Saves/<Platform>/` only when no save already exists there.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use md5::Md5;
use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::game::Platform;
use super::rom;
use crate::app::paths::Paths;
use crate::database::repository::{self as repo, GameRow};
use crate::error::{Context, Result};
use crate::saves::manager::SAVE_EXTENSIONS;

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub total: usize,
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub moved: Vec<String>,
    pub missing: Vec<String>,
    pub notices: Vec<String>,
}

/// Hash a file in one pass. MD5 (used by RetroAchievements) is only computed
/// for cartridge platforms where RA's hash is the plain file MD5.
fn hash_file(path: &Path, want_md5: bool) -> Result<(String, Option<String>)> {
    let mut f = File::open(path).ctx(|| format!("opening {}", path.display()))?;
    let mut sha = Sha256::new();
    let mut md5 = want_md5.then(Md5::new);
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f
            .read(&mut buf)
            .ctx(|| format!("reading {}", path.display()))?;
        if n == 0 {
            break;
        }
        sha.update(&buf[..n]);
        if let Some(m) = md5.as_mut() {
            m.update(&buf[..n]);
        }
    }
    Ok((
        hex::encode(sha.finalize()),
        md5.map(|m| hex::encode(m.finalize())),
    ))
}

fn mtime(m: &fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn rel(paths: &Paths, p: &Path) -> String {
    p.strip_prefix(&paths.games)
        .unwrap_or(p)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Move a file without overwriting. Falls back to copy+verify+delete across devices.
pub fn safe_move(from: &Path, to: &Path) -> Result<bool> {
    if to.exists() {
        return Ok(false);
    }
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::rename(from, to).is_err() {
        let hash = crate::saves::atomic::sha256_file(from)?;
        fs::copy(from, to).ctx(|| format!("copying {} to {}", from.display(), to.display()))?;
        if crate::saves::atomic::sha256_file(to)? != hash {
            let _ = fs::remove_file(to);
            return Err(crate::error::AppError::corrupt(format!(
                "Copy of {} failed verification",
                from.display()
            )));
        }
        fs::remove_file(from).ctx(|| format!("removing {}", from.display()))?;
    }
    Ok(true)
}

fn collect_roms(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if depth < 3 {
                collect_roms(&p, depth + 1, out);
            }
        } else if rom::rom_platform_for(&p).is_some() {
            out.push(p);
        }
    }
}

fn folder_platform(paths: &Paths, p: &Path) -> Option<Platform> {
    let r = p.strip_prefix(&paths.games).ok()?;
    let mut comps = r.components();
    let first = comps.next()?.as_os_str().to_str()?;
    comps.next()?; // must be inside a folder, not a file at Games/ root
    Platform::from_folder(first)
}

/// Files already in the library: relative path → (size, mtime, sha256, md5).
/// Used to skip re-hashing unchanged ROMs.
pub type KnownFiles = HashMap<String, (i64, i64, String, Option<String>)>;

pub fn known_files(conn: &Connection) -> Result<KnownFiles> {
    Ok(repo::list_game_rows(conn)?
        .into_iter()
        .map(|g| (g.rom_path, (g.size, g.mtime, g.sha256, g.md5)))
        .collect())
}

/// Result of the filesystem phase, ready to be applied to the database.
pub struct PreparedScan {
    rows: Vec<GameRow>,
    report: ScanReport,
}

/// One-shot scan holding `conn` throughout (tests, CLI). The app uses
/// [`known_files`] → [`prepare`] → [`apply`] so the database lock is not held
/// while ROMs are read, moved and hashed.
pub fn scan(conn: &Connection, paths: &Paths, auto_organize: bool) -> Result<ScanReport> {
    let known = known_files(conn)?;
    let prepared = prepare(paths, auto_organize, &known);
    apply(conn, prepared)
}

/// Filesystem phase: find, identify, organize and hash ROMs. No database access.
pub fn prepare(paths: &Paths, auto_organize: bool, known: &KnownFiles) -> PreparedScan {
    let mut report = ScanReport::default();
    let mut rows = Vec::new();
    let mut found = Vec::new();
    collect_roms(&paths.games, 0, &mut found);
    found.sort();

    for mut path in found {
        let ext_platform = rom::rom_platform_for(&path).unwrap_or(Platform::Other);
        let folder = folder_platform(paths, &path);
        let probe_platform = match folder {
            Some(f) if f == ext_platform => f,
            Some(f @ (Platform::GameBoy | Platform::GameBoyColor))
                if matches!(ext_platform, Platform::GameBoy | Platform::GameBoyColor) =>
            {
                f
            }
            _ => ext_platform,
        };
        let id = rom::identify(&path, probe_platform);
        let platform = id.platform;
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let Some(file_name) = path.file_name().map(|n| n.to_os_string()) else {
            continue;
        };
        let hack = super::hacks::match_filename(&stem, platform);

        // ── Organize ────────────────────────────────────────────────
        if auto_organize && folder != Some(platform) {
            let target = paths.games_dir(platform).join(&file_name);
            match safe_move(&path, &target) {
                Ok(true) => {
                    report
                        .moved
                        .push(format!("{} → {}", rel(paths, &path), rel(paths, &target)));
                    move_sidecar_saves(paths, &path, platform, &mut report);
                    path = target;
                }
                Ok(false) => report.notices.push(format!(
                    "{} was not moved: {} already exists.",
                    rel(paths, &path),
                    rel(paths, &target)
                )),
                Err(e) => report.notices.push(format!(
                    "Could not move {}: {}",
                    rel(paths, &path),
                    e.message
                )),
            }
        } else if auto_organize {
            move_sidecar_saves(paths, &path, platform, &mut report);
        }

        // ── Hash (only new or changed files) ────────────────────────
        let meta = match fs::metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                report
                    .notices
                    .push(format!("Skipped {}: {e}", rel(paths, &path)));
                continue;
            }
        };
        let rp = rel(paths, &path);
        let (size, mt) = (meta.len() as i64, mtime(&meta));
        let want_md5 = matches!(
            platform,
            Platform::GameBoy | Platform::GameBoyColor | Platform::GameBoyAdvance
        );
        let (sha, md5) = match known.get(&rp) {
            Some((ks, km, sha, md5)) if *ks == size && *km == mt => (sha.clone(), md5.clone()),
            _ => match hash_file(&path, want_md5) {
                Ok(h) => h,
                Err(e) => {
                    // One unreadable file (permissions, I/O error) must not abort the scan.
                    report
                        .notices
                        .push(format!("Skipped {}: {}", rp, e.message));
                    continue;
                }
            },
        };
        rows.push(GameRow {
            id: sha[..16].to_string(),
            rom_path: rp,
            file_name: file_name.to_string_lossy().into(),
            platform: platform.as_str(),
            size,
            mtime: mt,
            sha256: sha,
            md5,
            header_code: id.header.code.clone().filter(|c| !c.is_empty()),
            header_title: id.header.title.clone().filter(|t| !t.is_empty()),
            catalog_key: id
                .entry
                .map(|e| e.key.to_string())
                .or_else(|| hack.map(|h| h.base_key.to_string())),
            hack_key: hack.map(|h| h.key.to_string()).or_else(|| {
                super::hacks::generic_hack_marker(&stem).then(|| "generic".to_string())
            }),
            overrides_json: None,
            favorite: false,
            completed: false,
            missing: false,
            core_override: None,
            ra_game_id: None,
            last_played: None,
            play_seconds: 0,
            launch_count: 0,
            added_at: repo::now(),
        });

        if platform.has_save_folder() {
            let _ = fs::create_dir_all(paths.saves_dir(platform));
        }
    }
    PreparedScan { rows, report }
}

/// Database phase: apply a prepared scan in a single transaction.
pub fn apply(conn: &Connection, prepared: PreparedScan) -> Result<ScanReport> {
    let PreparedScan { rows, mut report } = prepared;
    let tx = conn.unchecked_transaction()?;
    let mut seen_ids = std::collections::HashSet::new();
    for row in rows {
        let existing = repo::find_game_by_path(&tx, &row.rom_path)?;
        match existing {
            Some(old) if old.sha256 == row.sha256 => {
                let unchanged = old.size == row.size && old.mtime == row.mtime;
                if old.missing
                    || old.catalog_key != row.catalog_key
                    || old.hack_key != row.hack_key
                    || old.platform != row.platform
                    || !unchanged
                {
                    repo::update_game_file(
                        &tx,
                        &GameRow {
                            id: old.id.clone(),
                            ..row.clone()
                        },
                    )?;
                    report.updated.push(row.rom_path.clone());
                }
                seen_ids.insert(old.id);
            }
            Some(old) => {
                // Same path, different content: the file was replaced.
                repo::delete_game(&tx, &old.id)?;
                insert_or_relink(&tx, &row, &mut report, &mut seen_ids)?;
            }
            None => insert_or_relink(&tx, &row, &mut report, &mut seen_ids)?,
        }
    }
    for g in repo::list_game_rows(&tx)? {
        if seen_ids.contains(&g.id) {
            report.total += 1;
        } else if !g.missing {
            repo::set_missing(&tx, &g.id, true)?;
            report.missing.push(g.rom_path.clone());
        }
    }
    tx.commit()?;
    Ok(report)
}

fn insert_or_relink(
    conn: &Connection,
    row: &GameRow,
    report: &mut ScanReport,
    seen: &mut std::collections::HashSet<String>,
) -> Result<()> {
    if let Some(prev) = repo::find_game_by_sha(conn, &row.sha256)? {
        if seen.contains(&prev.id) {
            report.notices.push(format!(
                "{} is a duplicate copy of {} and was ignored.",
                row.rom_path, prev.rom_path
            ));
            return Ok(());
        }
        // Renamed or moved by the user: keep history, favorites and playtime.
        repo::update_game_file(
            conn,
            &GameRow {
                id: prev.id.clone(),
                ..row.clone()
            },
        )?;
        report
            .updated
            .push(format!("{} (was {})", row.rom_path, prev.rom_path));
        seen.insert(prev.id);
    } else {
        repo::insert_game(conn, row)?;
        report.added.push(row.rom_path.clone());
        seen.insert(row.id.clone());
    }
    Ok(())
}

/// Move `<stem>.sav|.srm|.dsv` found next to a ROM into `Saves/<Platform>/`.
fn move_sidecar_saves(paths: &Paths, rom_path: &Path, platform: Platform, report: &mut ScanReport) {
    if !platform.has_save_folder() {
        return;
    }
    let Some(dir) = rom_path.parent() else { return };
    let Some(stem) = rom_path.file_stem().and_then(|s| s.to_str()) else {
        return;
    };
    for ext in SAVE_EXTENSIONS {
        let src = dir.join(format!("{stem}.{ext}"));
        if !src.is_file() {
            continue;
        }
        // RetroArch reads `<stem>.srm`; adopt that name so the emulator finds it.
        let dst = paths.saves_dir(platform).join(format!("{stem}.srm"));
        match safe_move(&src, &dst) {
            Ok(true) => report.moved.push(format!("{} → Saves/{}/{stem}.srm", rel(paths, &src), platform.folder())),
            Ok(false) => report.notices.push(format!(
                "Found {} next to the ROM, but Saves/{}/{stem}.srm already exists. Left it in place.",
                rel(paths, &src),
                platform.folder()
            )),
            Err(e) => report.notices.push(e.message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::schema;

    fn gba(code: &[u8; 4]) -> Vec<u8> {
        let mut rom = vec![0u8; 0x400];
        rom[0xAC..0xB0].copy_from_slice(code);
        rom
    }

    #[test]
    fn scans_organizes_and_tracks_renames() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("PC"));
        paths.ensure_layout().unwrap();
        let conn = schema::open(&paths.db).unwrap();

        // Dropped at the wrong place, with a save next to it.
        fs::write(paths.games.join("Other/my emerald.gba"), gba(b"BPEE")).unwrap();
        fs::write(paths.games.join("Other/my emerald.sav"), b"SAVE").unwrap();
        fs::write(
            paths
                .games_dir(Platform::GameBoyAdvance)
                .join("Pokemon - FireRed Version (USA).gba"),
            [1u8; 64],
        )
        .unwrap();

        let r = scan(&conn, &paths, true).unwrap();
        assert_eq!(r.added.len(), 2, "{r:?}");
        assert_eq!(r.moved.len(), 2, "{r:?}");
        assert!(paths
            .games_dir(Platform::GameBoyAdvance)
            .join("my emerald.gba")
            .exists());
        assert_eq!(
            fs::read(
                paths
                    .saves_dir(Platform::GameBoyAdvance)
                    .join("my emerald.srm")
            )
            .unwrap(),
            b"SAVE"
        );

        let games = repo::list_games(&conn).unwrap();
        let em = games
            .iter()
            .find(|g| g.catalog_key.as_deref() == Some("emerald"))
            .unwrap();
        assert_eq!(em.year, Some(2004));
        assert_eq!(em.region.as_deref(), Some("USA"));
        repo::set_favorite(&conn, &em.id, true).unwrap();

        // Rename keeps identity and favorites.
        fs::rename(
            paths
                .games_dir(Platform::GameBoyAdvance)
                .join("my emerald.gba"),
            paths
                .games_dir(Platform::GameBoyAdvance)
                .join("Emerald.gba"),
        )
        .unwrap();
        scan(&conn, &paths, true).unwrap();
        let g = repo::get_game(&conn, &em.id).unwrap();
        assert_eq!(g.file_name, "Emerald.gba");
        assert!(g.favorite);

        // Removal marks missing, does not delete.
        fs::remove_file(
            paths
                .games_dir(Platform::GameBoyAdvance)
                .join("Emerald.gba"),
        )
        .unwrap();
        let r = scan(&conn, &paths, true).unwrap();
        assert_eq!(r.missing.len(), 1);
        assert!(repo::get_game(&conn, &em.id).unwrap().missing);
    }

    #[test]
    fn never_overwrites_on_organize() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().join("PC"));
        paths.ensure_layout().unwrap();
        let conn = schema::open(&paths.db).unwrap();
        fs::write(
            paths.games_dir(Platform::GameBoyAdvance).join("a.gba"),
            gba(b"BPRE"),
        )
        .unwrap();
        fs::write(paths.games.join("Other/a.gba"), gba(b"BPGE")).unwrap();
        let r = scan(&conn, &paths, true).unwrap();
        assert!(paths.games.join("Other/a.gba").exists());
        assert_eq!(r.notices.len(), 1);
    }
}
