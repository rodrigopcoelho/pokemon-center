//! Embedded, factual Pokémon reference data (generated from PokeAPI CSVs by
//! `scripts/gen_pokedata.py`). Loaded once, lazily.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

static RAW: &str = include_str!("../../data/pokedata.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeciesInfo {
    pub dex: u16,
    pub name: String,
    pub gen: u8,
    pub types: Vec<String>,
    /// Female chance in eighths; -1 = genderless.
    pub gender_rate: i8,
    pub growth_rate: u8,
    pub legendary: bool,
    pub mythical: bool,
    /// Ability IDs for Gen III ability slot 0 and 1 (0 = none).
    #[serde(default)]
    pub gen3_abilities: Vec<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoveInfo {
    pub name: String,
    #[serde(rename = "type")]
    pub move_type: String,
    pub pp: u8,
    pub gen: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemInfo {
    pub name: String,
    pub key: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawData {
    species: Vec<SpeciesInfo>,
    moves: HashMap<u16, MoveInfo>,
    abilities: HashMap<u16, String>,
    items_by_gen: HashMap<u8, HashMap<u16, ItemInfo>>,
    natures: Vec<String>,
    growth: HashMap<u8, Vec<u32>>,
    gen3_internal_to_national: Vec<u16>,
    gen1_internal_to_national: Vec<u16>,
    locations_by_gen: HashMap<u8, HashMap<u16, String>>,
}

pub struct PokeData {
    pub species: Vec<SpeciesInfo>,
    pub moves: HashMap<u16, MoveInfo>,
    pub abilities: HashMap<u16, String>,
    items_by_gen: HashMap<u8, HashMap<u16, ItemInfo>>,
    pub natures: Vec<String>,
    growth: HashMap<u8, Vec<u32>>,
    gen3_internal_to_national: Vec<u16>,
    national_to_gen3_internal: Vec<u16>,
    gen1_internal_to_national: Vec<u16>,
    national_to_gen1_internal: Vec<u8>,
    locations_by_gen: HashMap<u8, HashMap<u16, String>>,
}

pub const NATIONAL_DEX_MAX: u16 = 1025;

pub fn data() -> &'static PokeData {
    static DATA: OnceLock<PokeData> = OnceLock::new();
    DATA.get_or_init(|| {
        let raw: RawData = serde_json::from_str(RAW).expect("embedded pokedata.json is valid");
        let mut n2i = vec![0u16; 387];
        for (internal, &dex) in raw.gen3_internal_to_national.iter().enumerate() {
            if dex != 0 && (dex as usize) < n2i.len() {
                n2i[dex as usize] = internal as u16;
            }
        }
        let mut n2g1 = vec![0u8; 152];
        for (internal, &dex) in raw.gen1_internal_to_national.iter().enumerate() {
            if dex != 0 && (dex as usize) < n2g1.len() {
                n2g1[dex as usize] = internal as u8;
            }
        }
        PokeData {
            species: raw.species,
            moves: raw.moves,
            abilities: raw.abilities,
            items_by_gen: raw.items_by_gen,
            natures: raw.natures,
            growth: raw.growth,
            gen3_internal_to_national: raw.gen3_internal_to_national,
            national_to_gen3_internal: n2i,
            gen1_internal_to_national: raw.gen1_internal_to_national,
            national_to_gen1_internal: n2g1,
            locations_by_gen: raw.locations_by_gen,
        }
    })
}

impl PokeData {
    pub fn species(&self, dex: u16) -> Option<&SpeciesInfo> {
        if dex == 0 {
            return None;
        }
        self.species.get(dex as usize - 1).filter(|s| s.dex == dex)
    }

    pub fn species_name(&self, dex: u16) -> String {
        self.species(dex)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| format!("#{dex}"))
    }

    pub fn move_name(&self, id: u16) -> String {
        self.moves
            .get(&id)
            .map(|m| m.name.clone())
            .unwrap_or_else(|| format!("Move #{id}"))
    }

    pub fn ability_name(&self, id: u16) -> String {
        self.abilities
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "—".into())
    }

    pub fn nature_name(&self, idx: u8) -> String {
        self.natures
            .get(idx as usize)
            .cloned()
            .unwrap_or_else(|| "?".into())
    }

    /// Gen III internal species index → national dex. 0 if unknown/unused.
    pub fn gen3_to_national(&self, internal: u16) -> u16 {
        self.gen3_internal_to_national
            .get(internal as usize)
            .copied()
            .unwrap_or(0)
    }

    pub fn national_to_gen3(&self, dex: u16) -> u16 {
        self.national_to_gen3_internal
            .get(dex as usize)
            .copied()
            .unwrap_or(0)
    }

    /// Gen I internal species index (Red/Blue order) → national dex. 0 if invalid.
    pub fn gen1_to_national(&self, internal: u8) -> u16 {
        self.gen1_internal_to_national
            .get(internal as usize)
            .copied()
            .unwrap_or(0)
    }

    pub fn national_to_gen1(&self, dex: u16) -> u8 {
        self.national_to_gen1_internal
            .get(dex as usize)
            .copied()
            .unwrap_or(0)
    }

    /// Held item by its in-game index for a generation (2..=7).
    pub fn item(&self, generation: u8, index: u16) -> Option<&ItemInfo> {
        self.items_by_gen.get(&generation)?.get(&index)
    }

    pub fn item_name(&self, generation: u8, index: u16) -> String {
        self.item(generation, index)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("Item #{index}"))
    }

    /// Met location name for a generation's location index.
    pub fn location_name(&self, generation: u8, idx: u16) -> String {
        if generation == 3 {
            match idx {
                0xFE => return "In-game trade".into(),
                0xFF => return "Fateful encounter".into(),
                0xFD => return "Gift / special".into(),
                _ => {}
            }
        }
        if generation == 2 && idx == 126 {
            return "Event / gift".into();
        }
        if generation >= 6 && (30000..30100).contains(&idx) {
            return "Transferred from an older game".into();
        }
        if generation >= 4 {
            match idx {
                0 => return "—".into(),
                2000..=2999 => return "Link trade / gift".into(),
                3000..=3999 => return "Event".into(),
                30001 => return "Poké Transfer".into(),
                30002 => return "Pokémon Bank".into(),
                40000..=49999 => return "Link trade / gift".into(),
                60000..=u16::MAX => return "Event".into(),
                _ => {}
            }
        }
        self.locations_by_gen
            .get(&generation)
            .and_then(|m| m.get(&idx))
            .cloned()
            .unwrap_or_else(|| format!("Location #{idx}"))
    }

    pub fn gen3_location(&self, idx: u16) -> String {
        self.location_name(3, idx)
    }

    /// Level reached for a given experience total and growth rate (1..=100).
    pub fn level_for_exp(&self, growth_rate: u8, exp: u32) -> u8 {
        let Some(table) = self.growth.get(&growth_rate) else {
            return 1;
        };
        let mut level = 1u8;
        for (i, &needed) in table.iter().enumerate() {
            if exp >= needed {
                level = (i + 1) as u8;
            } else {
                break;
            }
        }
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_maps_gen3_indices() {
        let d = data();
        assert_eq!(d.species.len(), NATIONAL_DEX_MAX as usize);
        assert_eq!(d.species(25).unwrap().name, "Pikachu");
        // Hoenn block is re-ordered internally in Gen III.
        assert_eq!(d.gen3_to_national(277), 252); // Treecko
        assert_eq!(d.gen3_to_national(411), 358); // Chimecho
        assert_eq!(d.national_to_gen3(252), 277);
        assert_eq!(d.gen3_to_national(260), 0); // unused placeholder
        assert_eq!(d.nature_name(0), "Hardy");
        assert_eq!(d.nature_name(24), "Quirky");
    }

    #[test]
    fn level_from_exp() {
        let d = data();
        let medium_fast = 2; // PokeAPI growth_rate id for "medium" (n^3)
        assert_eq!(d.level_for_exp(medium_fast, 0), 1);
        assert_eq!(d.level_for_exp(medium_fast, 125), 5);
        assert_eq!(d.level_for_exp(medium_fast, 124), 4);
        assert_eq!(d.level_for_exp(medium_fast, 1_000_000), 100);
    }
}
