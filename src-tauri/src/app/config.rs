//! `Settings/settings.json` and `Settings/emulator-config.json`.
//!
//! Both are versioned and tolerant: unknown/missing fields fall back to
//! defaults so older files keep loading after upgrades.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::error::{Context, Result};
use crate::saves::atomic::atomic_write_private;

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GeneralSettings {
    /// "light" | "dark" | "system"
    pub theme: String,
    pub language: String,
    pub trainer_name: String,
    pub auto_detect_roms: bool,
    pub auto_organize: bool,
    pub auto_metadata: bool,
    pub reduce_motion: bool,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            theme: "light".into(),
            language: "en".into(),
            trainer_name: String::new(),
            auto_detect_roms: true,
            auto_organize: true,
            auto_metadata: true,
            reduce_motion: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RetroAchievementsSettings {
    pub username: String,
    /// Web API key from retroachievements.org/settings. Stored locally only.
    pub api_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct DataSettings {
    /// Automatic backups kept per game (manual / transfer backups are never pruned).
    pub automatic_backups_per_game: u32,
    pub backup_before_launch: bool,
}

impl Default for DataSettings {
    fn default() -> Self {
        Self {
            automatic_backups_per_game: 20,
            backup_before_launch: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvancedSettings {
    pub experimental: bool,
    pub verbose_logs: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub version: u32,
    pub general: GeneralSettings,
    pub retroachievements: RetroAchievementsSettings,
    pub data: DataSettings,
    pub advanced: AdvancedSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            general: Default::default(),
            retroachievements: Default::default(),
            data: Default::default(),
            advanced: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EmulatorConfig {
    pub version: u32,
    /// Explicit executable (or `flatpak:org.libretro.RetroArch`). None = auto-detect.
    pub retroarch_path: Option<String>,
    /// Explicit core directory. None = derived from the detected install.
    pub cores_dir: Option<String>,
    /// Preferred core per platform, e.g. `"gameBoyAdvance" -> "mgba_libretro"`.
    pub core_by_platform: HashMap<String, String>,
    /// Point RetroArch's save/state directories at `Pokemon Center/Saves/<Platform>`.
    pub centralize_saves: bool,
    pub fullscreen: bool,
}

impl Default for EmulatorConfig {
    fn default() -> Self {
        Self {
            version: 1,
            retroarch_path: None,
            cores_dir: None,
            core_by_platform: HashMap::new(),
            centralize_saves: true,
            fullscreen: true,
        }
    }
}

fn load_json<T: DeserializeOwned + Default + Serialize>(path: &Path) -> Result<T> {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<T>(&bytes) {
            Ok(v) => Ok(v),
            Err(e) => {
                // Never discard a user's settings silently: keep the broken file aside.
                let aside = path
                    .with_extension(format!("broken-{}.json", crate::time::Utc::now().compact()));
                let _ = fs::copy(path, &aside);
                log::warn!(
                    "{} is invalid ({e}); copied to {} and using defaults",
                    path.display(),
                    aside.display()
                );
                Ok(T::default())
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let v = T::default();
            save_json(path, &v)?;
            Ok(v)
        }
        Err(e) => Err(e).ctx(|| format!("reading {}", path.display())),
    }
}

fn save_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(value)?;
    // settings.json holds the RetroAchievements API key: owner-only from creation.
    atomic_write_private(path, &bytes)
}

impl Settings {
    pub fn load(path: &Path) -> Result<Self> {
        load_json(path)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        save_json(path, self)
    }
}

impl EmulatorConfig {
    pub fn load(path: &Path) -> Result<Self> {
        load_json(path)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        save_json(path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_defaults_and_roundtrips() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        let s = Settings::load(&p).unwrap();
        assert!(p.exists());
        assert_eq!(s, Settings::default());
        let mut s2 = s.clone();
        s2.general.trainer_name = "Red".into();
        s2.save(&p).unwrap();
        assert_eq!(Settings::load(&p).unwrap().general.trainer_name, "Red");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&p).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn tolerates_partial_and_broken_files() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("settings.json");
        fs::write(&p, r#"{"general":{"theme":"dark"}}"#).unwrap();
        let s = Settings::load(&p).unwrap();
        assert_eq!(s.general.theme, "dark");
        assert!(s.general.auto_detect_roms);
        fs::write(&p, "{ not json").unwrap();
        assert_eq!(Settings::load(&p).unwrap(), Settings::default());
        assert!(fs::read_dir(tmp.path()).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains("broken")));
    }
}
