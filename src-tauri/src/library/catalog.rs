//! Catalog of mainline Pokémon games used to identify ROMs.
//!
//! Facts only (titles, original Japanese release dates, header codes).
//! Descriptions are original one-line summaries written for this project.

use serde::Serialize;

use super::game::Platform;
use crate::pokemon::formats::SaveFamily;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub key: &'static str,
    pub title: &'static str,
    pub release_date: &'static str,
    pub generation: u8,
    pub platform: Platform,
    pub developer: &'static str,
    pub description: &'static str,
    #[serde(skip)]
    pub save_family: Option<SaveFamily>,
    pub accent: &'static str,
    /// GB/GBC cartridge header title prefixes.
    #[serde(skip)]
    pub gb_titles: &'static [&'static str],
    /// GBA / NDS / 3DS game-code prefixes (3 chars; the 4th is the region).
    #[serde(skip)]
    pub codes: &'static [&'static str],
    /// Filename phrases (normalized: lowercase, alphanumerics and single spaces).
    #[serde(skip)]
    pub keywords: &'static [&'static str],
    /// Prefix of the No-Intro / libretro-thumbnails name.
    #[serde(skip)]
    pub thumb_prefix: &'static str,
}

impl CatalogEntry {
    pub fn year(&self) -> u16 {
        self.release_date[..4].parse().unwrap_or(0)
    }
}

macro_rules! game {
    ($key:literal, $title:literal, $date:literal, $gen:literal, $plat:ident, $dev:literal, $fam:expr, $accent:literal,
     gb: [$($gb:literal),*], codes: [$($c:literal),*], kw: [$($k:literal),*], thumb: $thumb:literal, $desc:literal) => {
        CatalogEntry {
            key: $key, title: $title, release_date: $date, generation: $gen, platform: Platform::$plat,
            developer: $dev, description: $desc, save_family: $fam, accent: $accent,
            gb_titles: &[$($gb),*], codes: &[$($c),*], keywords: &[$($k),*], thumb_prefix: $thumb,
        }
    };
}

use SaveFamily::*;

pub static CATALOG: &[CatalogEntry] = &[
    // ── Generation I ──────────────────────────────────────────────────
    game!("red", "Pokémon Red", "1996-02-27", 1, GameBoy, "Game Freak", Some(Gen1), "#E3350D",
        gb: ["POKEMON RED"], codes: [], kw: ["red"], thumb: "Pokemon - Red Version",
        "The journey that started it all: leave Pallet Town, earn eight badges and fill the first Pokédex."),
    game!("green", "Pokémon Green", "1996-02-27", 1, GameBoy, "Game Freak", Some(Gen1), "#3FA34D",
        gb: ["POKEMON GREEN"], codes: [], kw: ["green", "midori"], thumb: "Pocket Monsters - Midori",
        "The original Japanese companion to Red, with its own set of version-exclusive Pokémon."),
    game!("blue", "Pokémon Blue", "1996-10-15", 1, GameBoy, "Game Freak", Some(Gen1), "#3B6FD8",
        gb: ["POKEMON BLUE"], codes: [], kw: ["blue", "ao"], thumb: "Pokemon - Blue Version",
        "Kanto's adventure with refreshed artwork and a different roster of wild Pokémon."),
    game!("yellow", "Pokémon Yellow", "1998-09-12", 1, GameBoy, "Game Freak", Some(Gen1), "#F5C518",
        gb: ["POKEMON YELLOW"], codes: [], kw: ["yellow", "pikachu edition"], thumb: "Pokemon - Yellow Version",
        "A Kanto journey alongside a Pikachu that follows you everywhere."),
    // ── Generation II ─────────────────────────────────────────────────
    game!("gold", "Pokémon Gold", "1999-11-21", 2, GameBoyColor, "Game Freak", Some(Gen2GoldSilver), "#C9A227",
        gb: ["POKEMON_GLD", "POKEMON GOLD"], codes: [], kw: ["gold"], thumb: "Pokemon - Gold Version",
        "Explore Johto and return to Kanto, with day and night, breeding and 100 new Pokémon."),
    game!("silver", "Pokémon Silver", "1999-11-21", 2, GameBoyColor, "Game Freak", Some(Gen2GoldSilver), "#9AA6B2",
        gb: ["POKEMON_SLV", "POKEMON SILVER"], codes: [], kw: ["silver"], thumb: "Pokemon - Silver Version",
        "Johto's twin adventure, where Lugia waits beneath the Whirl Islands."),
    game!("crystal", "Pokémon Crystal", "2000-12-14", 2, GameBoyColor, "Game Freak", Some(Gen2Crystal), "#5DBBE0",
        gb: ["PM_CRYSTAL", "POKEMON CRYSTAL"], codes: [], kw: ["crystal"], thumb: "Pokemon - Crystal Version",
        "The definitive Johto story, featuring Suicune and animated battle sprites."),
    // ── Generation III ────────────────────────────────────────────────
    game!("ruby", "Pokémon Ruby", "2002-11-21", 3, GameBoyAdvance, "Game Freak", Some(Gen3RubySapphire), "#C0182B",
        gb: [], codes: ["AXV"], kw: ["ruby"], thumb: "Pokemon - Ruby Version",
        "A tropical Hoenn adventure introducing abilities, natures and double battles."),
    game!("sapphire", "Pokémon Sapphire", "2002-11-21", 3, GameBoyAdvance, "Game Freak", Some(Gen3RubySapphire), "#2457B8",
        gb: [], codes: ["AXP"], kw: ["sapphire"], thumb: "Pokemon - Sapphire Version",
        "Hoenn's ocean-bound twin, where Team Aqua seeks to awaken Kyogre."),
    game!("firered", "Pokémon FireRed", "2004-01-29", 3, GameBoyAdvance, "Game Freak", Some(Gen3FireRedLeafGreen), "#E25822",
        gb: [], codes: ["BPR"], kw: ["firered", "fire red"], thumb: "Pokemon - FireRed Version",
        "Kanto reimagined for the Game Boy Advance, with the Sevii Islands to explore."),
    game!("leafgreen", "Pokémon LeafGreen", "2004-01-29", 3, GameBoyAdvance, "Game Freak", Some(Gen3FireRedLeafGreen), "#5DAE3C",
        gb: [], codes: ["BPG"], kw: ["leafgreen", "leaf green"], thumb: "Pokemon - LeafGreen Version",
        "FireRed's companion remake, with its own version-exclusive Kanto Pokémon."),
    game!("emerald", "Pokémon Emerald", "2004-09-16", 3, GameBoyAdvance, "Game Freak", Some(Gen3Emerald), "#1E9E62",
        gb: [], codes: ["BPE"], kw: ["emerald"], thumb: "Pokemon - Emerald Version",
        "Hoenn's definitive edition, home of the Battle Frontier and Rayquaza's story."),
    // ── Generation IV ─────────────────────────────────────────────────
    game!("diamond", "Pokémon Diamond", "2006-09-28", 4, NintendoDs, "Game Freak", Some(Gen4DiamondPearl), "#6F9FD8",
        gb: [], codes: ["ADA"], kw: ["diamond"], thumb: "Pokemon - Diamond Version",
        "Journey through Sinnoh, where the physical/special split reshaped battling."),
    game!("pearl", "Pokémon Pearl", "2006-09-28", 4, NintendoDs, "Game Freak", Some(Gen4DiamondPearl), "#D59BBE",
        gb: [], codes: ["APA"], kw: ["pearl"], thumb: "Pokemon - Pearl Version",
        "Sinnoh's twin adventure, with Palkia at the summit of Mt. Coronet."),
    game!("platinum", "Pokémon Platinum", "2008-09-13", 4, NintendoDs, "Game Freak", Some(Gen4Platinum), "#8A8C98",
        gb: [], codes: ["CPU"], kw: ["platinum"], thumb: "Pokemon - Platinum Version",
        "Sinnoh expanded, including a journey into the Distortion World."),
    game!("heartgold", "Pokémon HeartGold", "2009-09-12", 4, NintendoDs, "Game Freak", Some(Gen4HeartGoldSoulSilver), "#D4A017",
        gb: [], codes: ["IPK"], kw: ["heartgold", "heart gold"], thumb: "Pokemon - HeartGold Version",
        "Johto lovingly remade, with your lead Pokémon walking behind you."),
    game!("soulsilver", "Pokémon SoulSilver", "2009-09-12", 4, NintendoDs, "Game Freak", Some(Gen4HeartGoldSoulSilver), "#AEBBC7",
        gb: [], codes: ["IPG"], kw: ["soulsilver", "soul silver"], thumb: "Pokemon - SoulSilver Version",
        "HeartGold's twin remake, crowned by an encounter with Lugia."),
    // ── Generation V ──────────────────────────────────────────────────
    game!("black2", "Pokémon Black 2", "2012-06-23", 5, NintendoDs, "Game Freak", Some(Gen5Black2White2), "#2E3A4F",
        gb: [], codes: ["IRE"], kw: ["black 2", "black version 2", "black2"], thumb: "Pokemon - Black Version 2",
        "A sequel set two years later in a changed Unova."),
    game!("white2", "Pokémon White 2", "2012-06-23", 5, NintendoDs, "Game Freak", Some(Gen5Black2White2), "#C9CED6",
        gb: [], codes: ["IRD"], kw: ["white 2", "white version 2", "white2"], thumb: "Pokemon - White Version 2",
        "The companion sequel, with new areas and the Pokémon World Tournament."),
    game!("black", "Pokémon Black", "2010-09-18", 5, NintendoDs, "Game Freak", Some(Gen5BlackWhite), "#2B2B2B",
        gb: [], codes: ["IRB"], kw: ["black"], thumb: "Pokemon - Black Version",
        "Unova's story of truth and ideals, featuring an all-new cast of Pokémon."),
    game!("white", "Pokémon White", "2010-09-18", 5, NintendoDs, "Game Freak", Some(Gen5BlackWhite), "#D8D8D8",
        gb: [], codes: ["IRA"], kw: ["white"], thumb: "Pokemon - White Version",
        "Unova's twin journey, with White Forest and Reshiram."),
    // ── Generation VI ─────────────────────────────────────────────────
    game!("omegaruby", "Pokémon Omega Ruby", "2014-11-21", 6, Nintendo3ds, "Game Freak", Some(Gen6OmegaRubyAlphaSapphire), "#B22222",
        gb: [], codes: ["ECR"], kw: ["omega ruby"], thumb: "Pokemon Omega Ruby",
        "Hoenn rebuilt in 3D, with Primal Groudon and the Delta Episode."),
    game!("alphasapphire", "Pokémon Alpha Sapphire", "2014-11-21", 6, Nintendo3ds, "Game Freak", Some(Gen6OmegaRubyAlphaSapphire), "#1E50A2",
        gb: [], codes: ["ECL"], kw: ["alpha sapphire"], thumb: "Pokemon Alpha Sapphire",
        "Omega Ruby's twin, centred on Primal Kyogre."),
    game!("x", "Pokémon X", "2013-10-12", 6, Nintendo3ds, "Game Freak", Some(Gen6XY), "#1F5FBF",
        gb: [], codes: ["EKJ"], kw: ["pokemon x", "x"], thumb: "Pokemon X",
        "Kalos in full 3D, introducing Mega Evolution and the Fairy type."),
    game!("y", "Pokémon Y", "2013-10-12", 6, Nintendo3ds, "Game Freak", Some(Gen6XY), "#C1272D",
        gb: [], codes: ["EK2"], kw: ["pokemon y", "y"], thumb: "Pokemon Y",
        "Kalos' twin journey, with Yveltal as its legend."),
    // ── Generation VII ────────────────────────────────────────────────
    game!("ultrasun", "Pokémon Ultra Sun", "2017-11-17", 7, Nintendo3ds, "Game Freak", Some(Gen7UltraSunUltraMoon), "#E67E22",
        gb: [], codes: ["A2A"], kw: ["ultra sun"], thumb: "Pokemon Ultra Sun",
        "An alternate Alola tale with Ultra Wormholes and the Rainbow Rocket finale."),
    game!("ultramoon", "Pokémon Ultra Moon", "2017-11-17", 7, Nintendo3ds, "Game Freak", Some(Gen7UltraSunUltraMoon), "#8E44AD",
        gb: [], codes: ["A2B"], kw: ["ultra moon"], thumb: "Pokemon Ultra Moon",
        "Ultra Sun's twin, following Dawn Wings Necrozma."),
    game!("sun", "Pokémon Sun", "2016-11-18", 7, Nintendo3ds, "Game Freak", Some(Gen7SunMoon), "#F39C12",
        gb: [], codes: ["BND"], kw: ["sun"], thumb: "Pokemon Sun",
        "Island trials across Alola, with Z-Moves and regional forms."),
    game!("moon", "Pokémon Moon", "2016-11-18", 7, Nintendo3ds, "Game Freak", Some(Gen7SunMoon), "#6C3FB5",
        gb: [], codes: ["BNE"], kw: ["moon"], thumb: "Pokemon Moon",
        "Alola's twin adventure under the light of Lunala."),
    // ── Switch ────────────────────────────────────────────────────────
    game!("letsgopikachu", "Pokémon: Let's Go, Pikachu!", "2018-11-16", 7, NintendoSwitch, "Game Freak", None, "#F7C531",
        gb: [], codes: [], kw: ["lets go pikachu"], thumb: "",
        "A Kanto adventure inspired by Yellow, built for Switch."),
    game!("letsgoeevee", "Pokémon: Let's Go, Eevee!", "2018-11-16", 7, NintendoSwitch, "Game Freak", None, "#B07A47",
        gb: [], codes: [], kw: ["lets go eevee"], thumb: "",
        "Let's Go's twin, with a partner Eevee."),
    game!("sword", "Pokémon Sword", "2019-11-15", 8, NintendoSwitch, "Game Freak", None, "#00A1E9",
        gb: [], codes: [], kw: ["sword"], thumb: "",
        "Galar's stadium Gym Challenge and Dynamax battles."),
    game!("shield", "Pokémon Shield", "2019-11-15", 8, NintendoSwitch, "Game Freak", None, "#E4007F",
        gb: [], codes: [], kw: ["shield"], thumb: "",
        "Sword's twin journey through Galar."),
    game!("brilliantdiamond", "Pokémon Brilliant Diamond", "2021-11-19", 8, NintendoSwitch, "ILCA", None, "#4A90D9",
        gb: [], codes: [], kw: ["brilliant diamond"], thumb: "",
        "A faithful remake of Sinnoh's original adventure."),
    game!("shiningpearl", "Pokémon Shining Pearl", "2021-11-19", 8, NintendoSwitch, "ILCA", None, "#E58FB8",
        gb: [], codes: [], kw: ["shining pearl"], thumb: "",
        "Brilliant Diamond's twin remake."),
    game!("legendsarceus", "Pokémon Legends: Arceus", "2022-01-28", 8, NintendoSwitch, "Game Freak", None, "#5C7C8A",
        gb: [], codes: [], kw: ["legends arceus"], thumb: "",
        "Survey the ancient Hisui region and complete its first Pokédex."),
    game!("scarlet", "Pokémon Scarlet", "2022-11-18", 9, NintendoSwitch, "Game Freak", None, "#E8432F",
        gb: [], codes: [], kw: ["scarlet"], thumb: "",
        "An open-world journey across Paldea."),
    game!("violet", "Pokémon Violet", "2022-11-18", 9, NintendoSwitch, "Game Freak", None, "#7B3FA0",
        gb: [], codes: [], kw: ["violet"], thumb: "",
        "Scarlet's twin, with futuristic Paradox Pokémon."),
    game!("legendsza", "Pokémon Legends: Z-A", "2025-10-16", 9, NintendoSwitch, "Game Freak", None, "#3CB371",
        gb: [], codes: [], kw: ["legends z a", "legends za"], thumb: "",
        "An urban redevelopment story set in Lumiose City."),
];

/// 3DS title ID low word, used to find saves in Citra/Azahar/Lime3DS folders.
pub fn title_id_3ds(key: &str) -> Option<u32> {
    Some(match key {
        "x" => 0x0005_5D00,
        "y" => 0x0005_5E00,
        "omegaruby" => 0x0011_C400,
        "alphasapphire" => 0x0011_C500,
        "sun" => 0x0016_4800,
        "moon" => 0x0017_5E00,
        "ultrasun" => 0x001B_5000,
        "ultramoon" => 0x001B_5100,
        _ => return None,
    })
}

pub fn by_key(key: &str) -> Option<&'static CatalogEntry> {
    CATALOG.iter().find(|e| e.key == key)
}

pub fn region_from_code(c: char) -> Option<&'static str> {
    Some(match c {
        'E' => "USA",
        'P' => "Europe",
        'J' => "Japan",
        'D' => "Germany",
        'F' => "France",
        'I' => "Italy",
        'S' => "Spain",
        'K' => "Korea",
        'O' => "International",
        'A' => "World",
        _ => return None,
    })
}

/// Lowercase, strip accents/punctuation, collapse whitespace.
pub fn normalize(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        let ch = match ch {
            'é' | 'É' | 'è' | 'ê' => 'e',
            c => c,
        };
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if ch == '\'' || ch == '’' {
            // "Let's" -> "lets"
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

/// Identify by filename within a platform. Only entries for the same platform
/// are considered, and longer keywords win ("omega ruby" before "ruby").
pub fn match_filename(file_stem: &str, platform: Platform) -> Option<&'static CatalogEntry> {
    let norm = format!(" {} ", normalize(file_stem));
    // Strip bracketed tags first: "(USA, Europe)" etc. are already flattened, which is fine.
    let mut best: Option<(&CatalogEntry, usize)> = None;
    for e in CATALOG
        .iter()
        .filter(|e| e.platform == platform || compatible_platform(e.platform, platform))
    {
        for kw in e.keywords {
            let needle = format!(" {kw} ");
            if norm.contains(&needle) && best.map(|(_, l)| kw.len() > l).unwrap_or(true) {
                best = Some((e, kw.len()));
            }
        }
    }
    best.map(|(e, _)| e)
}

/// GB games may sit in the GBC folder and vice versa (Yellow / Gen II are dual-mode).
fn compatible_platform(entry: Platform, actual: Platform) -> bool {
    matches!(
        (entry, actual),
        (Platform::GameBoy, Platform::GameBoyColor) | (Platform::GameBoyColor, Platform::GameBoy)
    )
}

pub fn match_gb_title(title: &str) -> Option<&'static CatalogEntry> {
    let t = title.trim().to_ascii_uppercase();
    CATALOG
        .iter()
        .find(|e| e.gb_titles.iter().any(|p| t.starts_with(p)))
}

pub fn match_code(code: &str) -> Option<(&'static CatalogEntry, Option<&'static str>)> {
    if code.len() < 3 {
        return None;
    }
    let prefix = &code[..3];
    CATALOG
        .iter()
        .find(|e| e.codes.contains(&prefix))
        .map(|e| (e, code.chars().nth(3).and_then(region_from_code)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_matching_prefers_specific() {
        let m = |s, p| match_filename(s, p).map(|e| e.key);
        assert_eq!(
            m(
                "Pokemon - Emerald Version (USA, Europe)",
                Platform::GameBoyAdvance
            ),
            Some("emerald")
        );
        assert_eq!(
            m("Pokemon Omega Ruby (USA)", Platform::Nintendo3ds),
            Some("omegaruby")
        );
        assert_eq!(
            m(
                "Pokemon - Ruby Version (USA, Europe) (Rev 2)",
                Platform::GameBoyAdvance
            ),
            Some("ruby")
        );
        assert_eq!(
            m(
                "Pokemon - Black Version 2 (USA, Europe)",
                Platform::NintendoDs
            ),
            Some("black2")
        );
        assert_eq!(
            m(
                "Pokemon - Black Version (USA, Europe)",
                Platform::NintendoDs
            ),
            Some("black")
        );
        assert_eq!(
            m("pokemon_fire_red", Platform::GameBoyAdvance),
            Some("firered")
        );
        assert_eq!(
            m("Pokémon Let's Go, Pikachu!", Platform::NintendoSwitch),
            Some("letsgopikachu")
        );
        assert_eq!(
            m("Pokemon Ultra Sun", Platform::Nintendo3ds),
            Some("ultrasun")
        );
        assert_eq!(
            m("Pokemon - Crystal Version", Platform::GameBoy),
            Some("crystal")
        );
        // A Game Boy ROM never matches a 3DS title.
        assert_eq!(m("Sun", Platform::GameBoy), None);
    }

    #[test]
    fn header_matching() {
        assert_eq!(match_gb_title("POKEMON_GLDAAUE").unwrap().key, "gold");
        assert_eq!(match_gb_title("PM_CRYSTAL").unwrap().key, "crystal");
        let (e, r) = match_code("BPEE").unwrap();
        assert_eq!((e.key, r), ("emerald", Some("USA")));
        assert_eq!(match_code("IRBO").unwrap().0.key, "black");
        assert_eq!(by_key("firered").unwrap().year(), 2004);
    }
}
