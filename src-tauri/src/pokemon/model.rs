//! Canonical, generation-independent Pokémon representation.
//!
//! This is what the UI, Pokédex and search work with. It is *derived* from
//! native bytes (e.g. a PK3) and is never written back to a game directly:
//! the native bytes travel alongside it (see [`NativePokemon`]).

use serde::{Deserialize, Serialize};

/// Native per-generation storage formats. Each value stores exactly what the
/// games keep for a PC-box Pokémon, so same-format transfers are lossless.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum NativeFormat {
    /// Gen I list entry: species byte + 33-byte box struct + 11-byte OT + 11-byte nickname (56 bytes).
    Pk1,
    /// Gen II list entry: species-list byte (0xFD = egg) + 32-byte struct + OT + nickname (55 bytes).
    Pk2,
    /// Gen III box structure (80 bytes, encrypted as stored in-game).
    #[default]
    Pk3,
    /// Gen IV box structure (136 bytes, encrypted).
    Pk4,
    /// Gen V box structure (136 bytes, encrypted).
    Pk5,
    /// Gen VI box structure (232 bytes, encrypted).
    Pk6,
    /// Gen VII box structure (232 bytes, encrypted).
    Pk7,
}

impl NativeFormat {
    pub const ALL: [NativeFormat; 7] = [
        NativeFormat::Pk1,
        NativeFormat::Pk2,
        NativeFormat::Pk3,
        NativeFormat::Pk4,
        NativeFormat::Pk5,
        NativeFormat::Pk6,
        NativeFormat::Pk7,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            NativeFormat::Pk1 => "pk1",
            NativeFormat::Pk2 => "pk2",
            NativeFormat::Pk3 => "pk3",
            NativeFormat::Pk4 => "pk4",
            NativeFormat::Pk5 => "pk5",
            NativeFormat::Pk6 => "pk6",
            NativeFormat::Pk7 => "pk7",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.as_str().eq_ignore_ascii_case(s))
    }
    pub fn generation(&self) -> u8 {
        match self {
            NativeFormat::Pk1 => 1,
            NativeFormat::Pk2 => 2,
            NativeFormat::Pk3 => 3,
            NativeFormat::Pk4 => 4,
            NativeFormat::Pk5 => 5,
            NativeFormat::Pk6 => 6,
            NativeFormat::Pk7 => 7,
        }
    }
    /// Size in bytes of the stored (box) form.
    pub fn stored_size(&self) -> usize {
        match self {
            NativeFormat::Pk1 => 56,
            NativeFormat::Pk2 => 55,
            NativeFormat::Pk3 => 80,
            NativeFormat::Pk4 | NativeFormat::Pk5 => 136,
            NativeFormat::Pk6 | NativeFormat::Pk7 => 232,
        }
    }
}

/// Native, lossless game data. Same-format transfers move these bytes verbatim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePokemon {
    pub format: NativeFormat,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Gender {
    Male,
    Female,
    #[default]
    Genderless,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Stats {
    pub hp: u16,
    pub atk: u16,
    pub def: u16,
    pub spa: u16,
    pub spd: u16,
    pub spe: u16,
}

impl Stats {
    pub fn total(&self) -> u32 {
        [self.hp, self.atk, self.def, self.spa, self.spd, self.spe]
            .iter()
            .map(|&v| v as u32)
            .sum()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContestStats {
    pub cool: u8,
    pub beauty: u8,
    pub cute: u8,
    pub smart: u8,
    pub tough: u8,
    pub sheen: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MoveSlot {
    pub id: u16,
    pub name: String,
    pub move_type: String,
    pub pp: u8,
    pub pp_ups: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Item {
    pub id: u16,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pokemon {
    pub format: NativeFormat,
    /// `format:pid:otid` — stable identity used to detect duplicates.
    pub fingerprint: String,
    pub species: u16,
    pub species_name: String,
    pub types: Vec<String>,
    pub form: Option<String>,
    pub nickname: String,
    pub is_nicknamed: bool,
    pub is_egg: bool,
    pub level: u8,
    pub exp: u32,
    pub pid: u32,
    pub tid: u16,
    pub sid: u16,
    pub ot_name: String,
    pub ot_gender: Gender,
    pub gender: Gender,
    pub shiny: bool,
    pub nature: String,
    pub ability: String,
    pub ability_id: u16,
    pub ability_slot: u8,
    pub held_item: Option<Item>,
    pub moves: Vec<MoveSlot>,
    pub ivs: Stats,
    pub evs: Stats,
    pub contest: ContestStats,
    pub stats: Option<Stats>,
    pub friendship: u8,
    pub pokerus: u8,
    pub met_location: String,
    pub met_level: u8,
    pub ball: String,
    pub origin_game: String,
    pub origin_game_id: u8,
    pub origin_generation: u8,
    pub language: String,
    pub markings: u8,
    pub ribbons: Vec<String>,
    pub fateful_encounter: bool,
    pub checksum_valid: bool,
}
