//! ROM hacks: fan-made modifications of an official game.
//!
//! A hack runs on the same hardware as its base game, so it launches with the
//! same emulator core. Its *save* may or may not keep the base game's layout:
//! many modern hacks (CFRU, pokeemerald-expansion, Polished Crystal…) change the
//! save format, add species or expand the PC. Pokémon Center therefore:
//!
//! * reads a hack's save with the base game's parser on a best-effort basis;
//! * never writes to a hack's save unless (a) the hack is not known to change the
//!   save format, (b) the save passes a strict base-format check, and (c) the user
//!   explicitly enabled transfers for that game.

use serde::{Deserialize, Serialize};

use super::catalog::{self, normalize};
use super::game::{Game, Platform};
use crate::pokemon::formats::ParsedSave;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum HackSaveFormat {
    /// Not known: verified at runtime against the base layout.
    Unknown,
    /// Known to change the save format: always read-only.
    Modified,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HackEntry {
    pub key: &'static str,
    pub title: &'static str,
    pub base_key: &'static str,
    pub save_format: HackSaveFormat,
    #[serde(skip)]
    pub keywords: &'static [&'static str],
    pub note: &'static str,
}

use HackSaveFormat::*;

macro_rules! hack {
    ($key:literal, $title:literal, $base:literal, $fmt:expr, [$($k:literal),*], $note:literal) => {
        HackEntry { key: $key, title: $title, base_key: $base, save_format: $fmt, keywords: &[$($k),*], note: $note }
    };
}

/// Well-known hacks. Matching is by file name only; anything else can be marked
/// as a hack by hand from the game's Setup tab.
pub static HACKS: &[HackEntry] = &[
    // Game Boy / Game Boy Color
    hack!(
        "brown",
        "Pokémon Brown",
        "red",
        Unknown,
        ["pokemon brown", "brown version"],
        "A new region built on Pokémon Red."
    ),
    hack!(
        "crystalclear",
        "Pokémon Crystal Clear",
        "crystal",
        Unknown,
        ["crystal clear"],
        "Open-world take on Crystal."
    ),
    hack!(
        "polishedcrystal",
        "Pokémon Polished Crystal",
        "crystal",
        Modified,
        ["polished crystal", "polishedcrystal"],
        "Heavily expanded Crystal with its own save format."
    ),
    hack!(
        "prism",
        "Pokémon Prism",
        "crystal",
        Modified,
        ["pokemon prism"],
        "Expanded Crystal-engine hack with its own save format."
    ),
    // Game Boy Advance
    hack!(
        "radicalred",
        "Pokémon Radical Red",
        "firered",
        Modified,
        ["radical red", "radicalred"],
        "Difficulty hack on the CFRU engine (expanded save format)."
    ),
    hack!(
        "unbound",
        "Pokémon Unbound",
        "firered",
        Modified,
        ["unbound"],
        "New region on the CFRU engine (expanded save format)."
    ),
    hack!(
        "gaia",
        "Pokémon Gaia",
        "firered",
        Unknown,
        ["pokemon gaia", "gaia"],
        "A new region built on FireRed."
    ),
    hack!(
        "darkrising",
        "Pokémon Dark Rising",
        "firered",
        Unknown,
        ["dark rising"],
        "Story-driven FireRed hack."
    ),
    hack!(
        "clover",
        "Pokémon Clover",
        "firered",
        Unknown,
        ["pokemon clover", "clover"],
        "Fakémon hack built on FireRed."
    ),
    hack!(
        "emeraldkaizo",
        "Pokémon Emerald Kaizo",
        "emerald",
        Unknown,
        ["emerald kaizo", "kaizo"],
        "Extreme-difficulty Emerald."
    ),
    hack!(
        "inclementemerald",
        "Pokémon Inclement Emerald",
        "emerald",
        Modified,
        ["inclement emerald"],
        "Difficulty hack on pokeemerald-expansion."
    ),
    hack!(
        "emeraldrogue",
        "Pokémon Emerald Rogue",
        "emerald",
        Modified,
        ["emerald rogue"],
        "Roguelike Emerald on pokeemerald-expansion."
    ),
    hack!(
        "eliteredux",
        "Pokémon Elite Redux",
        "emerald",
        Modified,
        ["elite redux"],
        "Competitive Emerald on pokeemerald-expansion."
    ),
    hack!(
        "glazed",
        "Pokémon Glazed",
        "emerald",
        Unknown,
        ["pokemon glazed", "glazed"],
        "Two-region Emerald hack."
    ),
    hack!(
        "lightplatinum",
        "Pokémon Light Platinum",
        "ruby",
        Unknown,
        ["light platinum"],
        "New region built on Ruby."
    ),
    // Nintendo DS
    hack!(
        "renegadeplatinum",
        "Pokémon Renegade Platinum",
        "platinum",
        Unknown,
        ["renegade platinum"],
        "Enhanced Platinum."
    ),
    hack!(
        "sacredgold",
        "Pokémon Sacred Gold",
        "heartgold",
        Unknown,
        ["sacred gold"],
        "Enhanced HeartGold."
    ),
    hack!(
        "stormsilver",
        "Pokémon Storm Silver",
        "soulsilver",
        Unknown,
        ["storm silver"],
        "Enhanced SoulSilver."
    ),
    hack!(
        "blazeblack",
        "Pokémon Blaze Black",
        "black",
        Unknown,
        ["blaze black"],
        "Enhanced Black."
    ),
    hack!(
        "voltwhite",
        "Pokémon Volt White",
        "white",
        Unknown,
        ["volt white"],
        "Enhanced White."
    ),
    hack!(
        "blazeblack2",
        "Pokémon Blaze Black 2",
        "black2",
        Unknown,
        ["blaze black 2", "blaze black2"],
        "Enhanced Black 2."
    ),
    hack!(
        "voltwhite2",
        "Pokémon Volt White 2",
        "white2",
        Unknown,
        ["volt white 2", "volt white2"],
        "Enhanced White 2."
    ),
];

pub fn by_key(key: &str) -> Option<&'static HackEntry> {
    HACKS.iter().find(|h| h.key == key)
}

/// Generic markers that a file is *some* hack even if we don't know which.
fn looks_like_hack(norm: &str) -> bool {
    [" hack ", " romhack ", " rom hack ", " beta ", " patched "]
        .iter()
        .any(|m| norm.contains(m))
}

/// Identify a known hack by file name within its base platform.
pub fn match_filename(file_stem: &str, platform: Platform) -> Option<&'static HackEntry> {
    let norm = format!(" {} ", normalize(file_stem));
    let mut best: Option<(&HackEntry, usize)> = None;
    for h in HACKS {
        let Some(base) = catalog::by_key(h.base_key) else {
            continue;
        };
        let same_platform = base.platform == platform
            || matches!(
                (base.platform, platform),
                (Platform::GameBoy, Platform::GameBoyColor)
                    | (Platform::GameBoyColor, Platform::GameBoy)
            );
        if !same_platform {
            continue;
        }
        for kw in h.keywords {
            if norm.contains(&format!(" {kw} ")) && best.map(|(_, l)| kw.len() > l).unwrap_or(true)
            {
                best = Some((h, kw.len()));
            }
        }
    }
    best.map(|(h, _)| h)
}

/// "generic" when the name says it is a hack but no catalog entry matches.
pub fn generic_hack_marker(file_stem: &str) -> bool {
    looks_like_hack(&format!(" {} ", normalize(file_stem)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HackSaveCheck {
    /// True when the save is indistinguishable from the base game's format.
    pub matches_base_format: bool,
    pub detail: String,
}

/// Strict base-format check on a hack's save: every Pokémon must decode with a
/// valid checksum and stay within what the base game can contain.
pub fn check_save(game: &Game, parsed: &ParsedSave) -> HackSaveCheck {
    if game.hack_save_format == Some(HackSaveFormat::Modified) {
        return HackSaveCheck {
            matches_base_format: false,
            detail: "This hack is known to change the save format. Its save is shown read-only."
                .into(),
        };
    }
    let Some(family) = game.save_family else {
        return HackSaveCheck {
            matches_base_format: false,
            detail: "The base game's saves are not supported.".into(),
        };
    };
    let lim = family.limits();
    let mons: Vec<_> = parsed.all_mons().collect();
    let bad: Vec<String> = mons
        .iter()
        .filter(|m| {
            let p = &m.pokemon;
            !p.checksum_valid
                || p.species == 0
                || p.species > lim.max_species
                || p.moves.iter().any(|mv| mv.id == 0 || mv.id > lim.max_move)
                || p.held_item
                    .as_ref()
                    .map(|i| i.id > lim.max_item && lim.max_item > 0)
                    .unwrap_or(false)
        })
        .map(|m| m.location_label.clone())
        .collect();
    if !bad.is_empty() {
        return HackSaveCheck {
            matches_base_format: false,
            detail: format!(
                "{} Pokémon don't fit the base game's format (e.g. {}). This hack changes the data, so its save stays read-only.",
                bad.len(),
                bad.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
            ),
        };
    }
    HackSaveCheck {
        matches_base_format: true,
        detail: format!("All {} Pokémon match the base game's format.", mons.len()),
    }
}

/// Why a game's save must not be written (None = writable). Only hacks are
/// restricted here; format-level restrictions (Gen VII) live in the parsers.
pub fn save_write_block(game: &Game) -> Option<String> {
    let name = game.hack.as_ref()?;
    if game.hack_save_format == Some(HackSaveFormat::Modified) {
        return Some(format!(
            "{name} is known to change the save format, so Pokémon Center never writes to its save."
        ));
    }
    if !game.hack_transfers {
        return Some(format!(
            "Transfers are off for the ROM hack {name}. Enable them in the game's Setup tab after its save passes the format check."
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_known_hacks_on_the_right_platform() {
        let m = |s, p| match_filename(s, p).map(|h| h.key);
        assert_eq!(
            m("Pokemon Radical Red v4.1", Platform::GameBoyAdvance),
            Some("radicalred")
        );
        assert_eq!(
            m("Pokemon - Blaze Black 2 (Redux)", Platform::NintendoDs),
            Some("blazeblack2")
        );
        assert_eq!(
            m("Pokemon - Blaze Black (USA)", Platform::NintendoDs),
            Some("blazeblack")
        );
        assert_eq!(
            m("polishedcrystal-3.0.0", Platform::GameBoyColor),
            Some("polishedcrystal")
        );
        assert_eq!(
            m(
                "Pokemon - Emerald Version (USA, Europe)",
                Platform::GameBoyAdvance
            ),
            None
        );
        assert_eq!(m("Radical Red", Platform::NintendoDs), None);
        assert!(generic_hack_marker("Pokemon FireRed [Hack] Something"));
        assert!(HACKS.iter().all(|h| catalog::by_key(h.base_key).is_some()));
    }
}
