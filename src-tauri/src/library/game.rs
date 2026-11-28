//! Game library domain types.

use serde::{Deserialize, Serialize};

use crate::pokemon::formats::SaveFamily;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    NintendoDs,
    Nintendo3ds,
    NintendoSwitch,
    Other,
}

impl Platform {
    pub const ALL: [Platform; 7] = [
        Platform::GameBoy,
        Platform::GameBoyColor,
        Platform::GameBoyAdvance,
        Platform::NintendoDs,
        Platform::Nintendo3ds,
        Platform::NintendoSwitch,
        Platform::Other,
    ];

    pub fn folder(&self) -> &'static str {
        match self {
            Platform::GameBoy => "Game Boy",
            Platform::GameBoyColor => "Game Boy Color",
            Platform::GameBoyAdvance => "Game Boy Advance",
            Platform::NintendoDs => "Nintendo DS",
            Platform::Nintendo3ds => "Nintendo 3DS",
            Platform::NintendoSwitch => "Nintendo Switch",
            Platform::Other => "Other",
        }
    }

    /// Switch titles are not emulated through RetroArch, so they get no save folder.
    pub fn has_save_folder(&self) -> bool {
        !matches!(self, Platform::NintendoSwitch)
    }

    pub fn save_folder(&self) -> &'static str {
        self.folder()
    }

    pub fn label(&self) -> &'static str {
        self.folder()
    }

    pub fn short(&self) -> &'static str {
        match self {
            Platform::GameBoy => "GB",
            Platform::GameBoyColor => "GBC",
            Platform::GameBoyAdvance => "GBA",
            Platform::NintendoDs => "NDS",
            Platform::Nintendo3ds => "3DS",
            Platform::NintendoSwitch => "Switch",
            Platform::Other => "Other",
        }
    }

    /// libretro-thumbnails system directory name.
    pub fn libretro_system(&self) -> Option<&'static str> {
        match self {
            Platform::GameBoy => Some("Nintendo - Game Boy"),
            Platform::GameBoyColor => Some("Nintendo - Game Boy Color"),
            Platform::GameBoyAdvance => Some("Nintendo - Game Boy Advance"),
            Platform::NintendoDs => Some("Nintendo - Nintendo DS"),
            Platform::Nintendo3ds => Some("Nintendo - Nintendo 3DS"),
            _ => None,
        }
    }

    pub fn from_extension(ext: &str) -> Option<Platform> {
        match ext.to_ascii_lowercase().as_str() {
            "gb" => Some(Platform::GameBoy),
            "gbc" => Some(Platform::GameBoyColor),
            "gba" => Some(Platform::GameBoyAdvance),
            "nds" => Some(Platform::NintendoDs),
            "3ds" | "cia" | "cci" | "cxi" | "app" => Some(Platform::Nintendo3ds),
            "nsp" | "xci" | "nsz" | "xcz" => Some(Platform::NintendoSwitch),
            _ => None,
        }
    }

    pub fn from_folder(name: &str) -> Option<Platform> {
        Platform::ALL
            .into_iter()
            .find(|p| p.folder().eq_ignore_ascii_case(name))
    }

    pub fn parse(s: &str) -> Option<Platform> {
        serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
    }

    pub fn as_str(&self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default()
    }
}

/// A game in the library (DB row + resolved metadata).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub rom_path: String,
    pub file_name: String,
    pub platform: Platform,
    pub size: u64,
    pub catalog_key: Option<String>,
    pub title: String,
    pub year: Option<u16>,
    pub release_date: Option<String>,
    pub generation: Option<u8>,
    pub developer: Option<String>,
    pub region: Option<String>,
    pub version_label: Option<String>,
    pub description: Option<String>,
    pub header_code: Option<String>,
    pub header_title: Option<String>,
    pub save_family: Option<SaveFamily>,
    pub accent: Option<String>,
    pub favorite: bool,
    pub missing: bool,
    pub identified: bool,
    pub ra_game_id: Option<u32>,
    pub md5: Option<String>,
    pub last_played: Option<String>,
    pub play_seconds: u64,
    pub launch_count: u32,
    pub added_at: String,
    pub has_overrides: bool,
    pub core_override: Option<String>,
    pub completed: bool,
    /// ROM hack name (None for official games).
    #[serde(default)]
    pub hack: Option<String>,
    /// Title of the official game a hack is built on.
    #[serde(default)]
    pub base_title: Option<String>,
    #[serde(default)]
    pub hack_save_format: Option<crate::library::hacks::HackSaveFormat>,
    /// User opted in to transfers for this hack's save.
    #[serde(default)]
    pub hack_transfers: bool,
}

/// Fields the user may override manually when identification fails.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GameOverrides {
    pub catalog_key: Option<String>,
    pub title: Option<String>,
    pub year: Option<u16>,
    pub generation: Option<u8>,
    pub developer: Option<String>,
    pub region: Option<String>,
    pub description: Option<String>,
    pub ra_game_id: Option<u32>,
    /// Force (true) or clear (false) ROM hack status; None = automatic.
    pub is_hack: Option<bool>,
    pub hack_title: Option<String>,
    /// Opt-in to transfers for a hack whose save passed the base-format check.
    pub hack_transfers: Option<bool>,
}
