//! The user-data directory layout under `~/Documents/Pokemon Center/`.
//!
//! Nothing personal is ever written anywhere else (except an optional
//! one-line bootstrap file recording a custom library location).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Context, Result};
use crate::library::game::Platform;

pub const ROOT_DIR_NAME: &str = "Pokemon Center";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paths {
    pub root: PathBuf,
    pub games: PathBuf,
    pub saves: PathBuf,
    pub vault: PathBuf,
    pub vault_pokemon: PathBuf,
    pub vault_transfers: PathBuf,
    pub data: PathBuf,
    pub db: PathBuf,
    pub metadata: PathBuf,
    pub backups: PathBuf,
    pub logs: PathBuf,
    pub artwork: PathBuf,
    pub artwork_games: PathBuf,
    pub artwork_pokemon: PathBuf,
    pub artwork_avatars: PathBuf,
    pub settings_dir: PathBuf,
    pub settings_file: PathBuf,
    pub emulator_config_file: PathBuf,
    pub retroarch_append_cfg: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Bootstrap {
    root: PathBuf,
}

fn bootstrap_file() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pokemon-center").join("location.json"))
}

/// Default root: `<Documents>/Pokemon Center`, honouring a custom location if set.
/// `POKEMON_CENTER_ROOT` overrides everything (development and testing).
pub fn resolve_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("POKEMON_CENTER_ROOT").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(f) = bootstrap_file() {
        if let Ok(text) = fs::read_to_string(&f) {
            if let Ok(b) = serde_json::from_str::<Bootstrap>(&text) {
                return b.root;
            }
        }
    }
    default_root()
}

pub fn default_root() -> PathBuf {
    dirs::document_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Documents")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join(ROOT_DIR_NAME)
}

/// Persist a custom library location (takes effect on next launch).
pub fn set_custom_root(root: Option<&Path>) -> Result<()> {
    let Some(f) = bootstrap_file() else {
        return Ok(());
    };
    match root {
        Some(r) => {
            fs::create_dir_all(f.parent().unwrap()).ctx(|| "creating config directory")?;
            fs::write(
                &f,
                serde_json::to_vec_pretty(&Bootstrap {
                    root: r.to_path_buf(),
                })?,
            )
            .ctx(|| "writing location.json")?;
        }
        None => {
            let _ = fs::remove_file(&f);
        }
    }
    Ok(())
}

impl Paths {
    pub fn new(root: PathBuf) -> Self {
        let data = root.join("Data");
        let vault = root.join("Vault");
        let artwork = root.join("Artwork");
        let settings_dir = root.join("Settings");
        Self {
            games: root.join("Games"),
            saves: root.join("Saves"),
            vault_pokemon: vault.join("Pokemon"),
            vault_transfers: vault.join("Transfers"),
            vault,
            db: data.join("pokemon-center.db"),
            metadata: data.join("metadata"),
            backups: data.join("backups"),
            logs: data.join("logs"),
            data,
            artwork_games: artwork.join("Games"),
            artwork_pokemon: artwork.join("Pokemon"),
            artwork_avatars: artwork.join("Avatars"),
            artwork,
            settings_file: settings_dir.join("settings.json"),
            emulator_config_file: settings_dir.join("emulator-config.json"),
            retroarch_append_cfg: settings_dir.join("retroarch-append.cfg"),
            settings_dir,
            root,
        }
    }

    pub fn games_dir(&self, p: Platform) -> PathBuf {
        self.games.join(p.folder())
    }

    pub fn saves_dir(&self, p: Platform) -> PathBuf {
        self.saves.join(p.save_folder())
    }

    /// Create the full directory structure. Idempotent; returns created dirs.
    pub fn ensure_layout(&self) -> Result<Vec<PathBuf>> {
        let mut dirs: Vec<PathBuf> = vec![
            self.root.clone(),
            self.games.clone(),
            self.saves.clone(),
            self.vault.clone(),
            self.vault_pokemon.clone(),
            self.vault_transfers.clone(),
            self.data.clone(),
            self.metadata.clone(),
            self.backups.clone(),
            self.logs.clone(),
            self.artwork.clone(),
            self.artwork_games.clone(),
            self.artwork_pokemon.clone(),
            self.artwork_avatars.clone(),
            self.settings_dir.clone(),
        ];
        for p in Platform::ALL {
            dirs.push(self.games_dir(p));
        }
        for p in Platform::ALL.into_iter().filter(|p| p.has_save_folder()) {
            dirs.push(self.saves_dir(p));
        }
        let mut created = Vec::new();
        for d in dirs {
            if !d.exists() {
                fs::create_dir_all(&d).ctx(|| format!("creating {}", d.display()))?;
                created.push(d);
            }
        }
        Ok(created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_documented_layout() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::new(tmp.path().join(ROOT_DIR_NAME));
        let created = p.ensure_layout().unwrap();
        assert!(!created.is_empty());
        for rel in [
            "Games/Game Boy",
            "Games/Game Boy Color",
            "Games/Game Boy Advance",
            "Games/Nintendo DS",
            "Games/Nintendo 3DS",
            "Games/Nintendo Switch",
            "Games/Other",
            "Saves/Game Boy",
            "Saves/Game Boy Advance",
            "Saves/Nintendo 3DS",
            "Saves/Other",
            "Vault/Pokemon",
            "Vault/Transfers",
            "Data/metadata",
            "Data/backups",
            "Artwork/Games",
            "Artwork/Pokemon",
            "Artwork/Avatars",
            "Settings",
        ] {
            assert!(p.root.join(rel).is_dir(), "{rel} missing");
        }
        assert!(p.ensure_layout().unwrap().is_empty(), "idempotent");
    }
}
