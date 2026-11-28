//! libretro core knowledge and discovery.

use std::fs;
use std::path::Path;

use serde::Serialize;

use crate::library::game::Platform;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownCore {
    pub id: &'static str,
    pub name: &'static str,
    pub platforms: &'static [Platform],
}

use Platform::*;

/// In order of recommendation per platform.
pub static KNOWN_CORES: &[KnownCore] = &[
    KnownCore {
        id: "mgba_libretro",
        name: "mGBA",
        platforms: &[GameBoyAdvance, GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "gambatte_libretro",
        name: "Gambatte",
        platforms: &[GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "sameboy_libretro",
        name: "SameBoy",
        platforms: &[GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "gearboy_libretro",
        name: "Gearboy",
        platforms: &[GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "tgbdual_libretro",
        name: "TGB Dual",
        platforms: &[GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "vbam_libretro",
        name: "VBA-M",
        platforms: &[GameBoyAdvance, GameBoy, GameBoyColor],
    },
    KnownCore {
        id: "vba_next_libretro",
        name: "VBA Next",
        platforms: &[GameBoyAdvance],
    },
    KnownCore {
        id: "gpsp_libretro",
        name: "gpSP",
        platforms: &[GameBoyAdvance],
    },
    KnownCore {
        id: "melondsds_libretro",
        name: "melonDS DS",
        platforms: &[NintendoDs],
    },
    KnownCore {
        id: "melonds_libretro",
        name: "melonDS",
        platforms: &[NintendoDs],
    },
    KnownCore {
        id: "desmume_libretro",
        name: "DeSmuME",
        platforms: &[NintendoDs],
    },
    KnownCore {
        id: "desmume2015_libretro",
        name: "DeSmuME 2015",
        platforms: &[NintendoDs],
    },
    KnownCore {
        id: "citra_libretro",
        name: "Citra",
        platforms: &[Nintendo3ds],
    },
];

/// Recommended order for a platform: GB/GBC prefer Gambatte, GBA prefers mGBA.
pub fn recommended_for(platform: Platform) -> Vec<&'static KnownCore> {
    let mut v: Vec<&KnownCore> = KNOWN_CORES
        .iter()
        .filter(|c| c.platforms.contains(&platform))
        .collect();
    if matches!(platform, GameBoy | GameBoyColor) {
        v.sort_by_key(|c| if c.id == "gambatte_libretro" { 0 } else { 1 });
    }
    v
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledCore {
    pub id: String,
    pub name: String,
    pub path: String,
    pub platforms: Vec<Platform>,
}

pub fn core_extension() -> &'static str {
    if cfg!(target_os = "macos") {
        "dylib"
    } else if cfg!(target_os = "windows") {
        "dll"
    } else {
        "so"
    }
}

pub fn list_installed(dir: Option<&str>) -> Vec<InstalledCore> {
    let Some(dir) = dir else { return vec![] };
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let ext = core_extension();
    let mut out: Vec<InstalledCore> = rd
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some(ext) {
                return None;
            }
            let id = p.file_stem()?.to_string_lossy().into_owned();
            let known = KNOWN_CORES.iter().find(|k| k.id == id);
            Some(InstalledCore {
                name: known
                    .map(|k| k.name.to_string())
                    .unwrap_or_else(|| id.trim_end_matches("_libretro").to_string()),
                platforms: known.map(|k| k.platforms.to_vec()).unwrap_or_default(),
                path: p.to_string_lossy().into(),
                id,
            })
        })
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Pick a core: explicit preference (if installed), else the best installed recommendation.
pub fn choose<'a>(
    platform: Platform,
    installed: &'a [InstalledCore],
    preference: Option<&str>,
) -> Option<&'a InstalledCore> {
    if let Some(pref) = preference {
        if let Some(c) = installed.iter().find(|c| c.id == pref) {
            return Some(c);
        }
    }
    recommended_for(platform)
        .iter()
        .find_map(|k| installed.iter().find(|c| c.id == k.id))
}

pub fn core_exists(path: &str) -> bool {
    Path::new(path).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chooses_preferred_then_recommended() {
        let tmp = tempfile::tempdir().unwrap();
        for id in ["vbam_libretro", "mgba_libretro", "gambatte_libretro"] {
            fs::write(tmp.path().join(format!("{id}.{}", core_extension())), b"").unwrap();
        }
        let installed = list_installed(tmp.path().to_str());
        assert_eq!(installed.len(), 3);
        assert_eq!(
            choose(GameBoyAdvance, &installed, None).unwrap().id,
            "mgba_libretro"
        );
        assert_eq!(
            choose(GameBoy, &installed, None).unwrap().id,
            "gambatte_libretro"
        );
        assert_eq!(
            choose(GameBoyAdvance, &installed, Some("vbam_libretro"))
                .unwrap()
                .id,
            "vbam_libretro"
        );
        assert!(choose(NintendoDs, &installed, None).is_none());
    }
}
