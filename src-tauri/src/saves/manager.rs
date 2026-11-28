//! Save discovery. RetroArch writes `<rom stem>.srm` (and `.state*`) into the
//! directories we configure: `Saves/<Platform>/`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::app::paths::Paths;
use crate::library::game::Game;

pub const SAVE_EXTENSIONS: [&str; 3] = ["srm", "sav", "dsv"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFileInfo {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub modified: Option<String>,
}

fn info(p: &Path) -> Option<SaveFileInfo> {
    let m = fs::metadata(p).ok()?;
    if !m.is_file() {
        return None;
    }
    Some(SaveFileInfo {
        path: p.to_string_lossy().into(),
        file_name: p.file_name()?.to_string_lossy().into(),
        size: m.len(),
        modified: m
            .modified()
            .ok()
            .map(|t| crate::time::Utc::from_system(t).rfc3339()),
    })
}

pub fn rom_stem(game: &Game) -> String {
    Path::new(&game.file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| game.file_name.clone())
}

/// The path RetroArch will use for this game's battery save.
pub fn primary_save_path(paths: &Paths, game: &Game) -> PathBuf {
    paths
        .saves_dir(game.platform)
        .join(format!("{}.srm", rom_stem(game)))
}

/// The game's save file, preferring RetroArch's `.srm`. 3DS games also accept a
/// decrypted `main` (as exported by emulators / Checkpoint) next to the ROM name,
/// and are looked up in Citra / Azahar / Lime3DS data folders by title ID.
pub fn find_save(paths: &Paths, game: &Game) -> Option<SaveFileInfo> {
    let dir = paths.saves_dir(game.platform);
    let stem = rom_stem(game);
    if let Some(s) = SAVE_EXTENSIONS
        .iter()
        .find_map(|ext| info(&dir.join(format!("{stem}.{ext}"))))
    {
        return Some(s);
    }
    if game.platform == crate::library::game::Platform::Nintendo3ds {
        if let Some(s) =
            info(&dir.join(format!("{stem}.main"))).or_else(|| info(&dir.join(&stem).join("main")))
        {
            return Some(s);
        }
        let tid = game
            .catalog_key
            .as_deref()
            .and_then(crate::library::catalog::title_id_3ds)?;
        return emulator_3ds_saves(tid).into_iter().find_map(|p| info(&p));
    }
    None
}

/// Candidate `main` save paths for a 3DS title in common emulator data folders.
pub fn emulator_3ds_saves(title_id_low: u32) -> Vec<PathBuf> {
    let Some(home) = dirs::home_dir() else {
        return vec![];
    };
    let roots = [
        home.join(".local/share/azahar-emu/sdmc"),
        home.join(".var/app/org.azahar_emu.Azahar/data/azahar-emu/sdmc"),
        home.join(".local/share/citra-emu/sdmc"),
        home.join(".var/app/org.citra_emu.citra/data/citra-emu/sdmc"),
        home.join(".local/share/lime3ds-emu/sdmc"),
        home.join(".var/app/io.github.lime3ds.Lime3DS/data/lime3ds-emu/sdmc"),
        home.join("Library/Application Support/Azahar/sdmc"),
        home.join("Library/Application Support/Citra/sdmc"),
    ];
    let zero = "00000000000000000000000000000000";
    roots
        .iter()
        .map(|r| {
            r.join("Nintendo 3DS")
                .join(zero)
                .join(zero)
                .join("title/00040000")
                .join(format!("{title_id_low:08x}"))
                .join("data/00000001/main")
        })
        .collect()
}

/// RetroArch save states for this game (`.state`, `.state1`…, `.state.auto`).
pub fn list_states(paths: &Paths, game: &Game) -> Vec<SaveFileInfo> {
    let dir = paths.saves_dir(game.platform);
    let prefix = format!("{}.state", rom_stem(game));
    let Ok(rd) = fs::read_dir(&dir) else {
        return vec![];
    };
    let mut out: Vec<SaveFileInfo> = rd
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(&prefix) && !n.ends_with(".png")
        })
        .filter_map(|e| info(&e.path()))
        .collect();
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::game::Platform;

    fn game() -> Game {
        serde_json::from_value(serde_json::json!({
            "id": "x", "romPath": "Game Boy Advance/Emerald.gba", "fileName": "Emerald.gba",
            "platform": "gameBoyAdvance", "size": 1, "catalogKey": null, "title": "E", "year": null,
            "releaseDate": null, "generation": null, "developer": null, "region": null, "versionLabel": null,
            "description": null, "headerCode": null, "headerTitle": null, "saveFamily": null, "accent": null,
            "favorite": false, "missing": false, "identified": false, "raGameId": null, "md5": null,
            "lastPlayed": null, "playSeconds": 0, "launchCount": 0, "addedAt": "", "hasOverrides": false,
            "coreOverride": null, "completed": false
        }))
        .unwrap()
    }

    #[test]
    fn finds_srm_then_sav_and_states() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths::new(tmp.path().to_path_buf());
        paths.ensure_layout().unwrap();
        let g = game();
        assert!(find_save(&paths, &g).is_none());
        let dir = paths.saves_dir(Platform::GameBoyAdvance);
        fs::write(dir.join("Emerald.sav"), b"a").unwrap();
        assert_eq!(find_save(&paths, &g).unwrap().file_name, "Emerald.sav");
        fs::write(dir.join("Emerald.srm"), b"b").unwrap();
        assert_eq!(find_save(&paths, &g).unwrap().file_name, "Emerald.srm");
        fs::write(dir.join("Emerald.state"), b"s").unwrap();
        fs::write(dir.join("Emerald.state1"), b"s").unwrap();
        fs::write(dir.join("Emerald.state1.png"), b"p").unwrap();
        assert_eq!(list_states(&paths, &g).len(), 2);
    }
}
