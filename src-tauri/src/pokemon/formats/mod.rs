//! Save-format registry. One sub-module per generation / game family.
//!
//! Every supported layout implements [`SaveImage`]. Adding a generation means:
//! implement a parser + slot writer, add [`SaveFamily`] variants, route them in
//! [`EditableSave::open`] and [`decode_native`], add tests, and only then flip
//! its row in [`capabilities`].

pub mod common;
pub mod gen12;
pub mod gen3;
pub mod gen45;
pub mod gen67;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

/// The save layout family a game uses.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum SaveFamily {
    Gen1,
    Gen2GoldSilver,
    Gen2Crystal,
    Gen3RubySapphire,
    Gen3Emerald,
    Gen3FireRedLeafGreen,
    Gen4DiamondPearl,
    Gen4Platinum,
    Gen4HeartGoldSoulSilver,
    Gen5BlackWhite,
    Gen5Black2White2,
    Gen6XY,
    Gen6OmegaRubyAlphaSapphire,
    Gen7SunMoon,
    Gen7UltraSunUltraMoon,
}

/// Upper bounds of what exists in a game (used by transfer validation).
#[derive(Debug, Clone, Copy)]
pub struct GameLimits {
    pub max_species: u16,
    pub max_move: u16,
    pub max_item: u16,
}

impl SaveFamily {
    pub fn native_format(&self) -> NativeFormat {
        use SaveFamily::*;
        match self {
            Gen1 => NativeFormat::Pk1,
            Gen2GoldSilver | Gen2Crystal => NativeFormat::Pk2,
            Gen3RubySapphire | Gen3Emerald | Gen3FireRedLeafGreen => NativeFormat::Pk3,
            Gen4DiamondPearl | Gen4Platinum | Gen4HeartGoldSoulSilver => NativeFormat::Pk4,
            Gen5BlackWhite | Gen5Black2White2 => NativeFormat::Pk5,
            Gen6XY | Gen6OmegaRubyAlphaSapphire => NativeFormat::Pk6,
            Gen7SunMoon | Gen7UltraSunUltraMoon => NativeFormat::Pk7,
        }
    }

    pub fn generation(&self) -> u8 {
        self.native_format().generation()
    }

    pub fn label(&self) -> &'static str {
        use SaveFamily::*;
        match self {
            Gen1 => "Red / Green / Blue / Yellow",
            Gen2GoldSilver => "Gold / Silver",
            Gen2Crystal => "Crystal",
            Gen3RubySapphire => "Ruby / Sapphire",
            Gen3Emerald => "Emerald",
            Gen3FireRedLeafGreen => "FireRed / LeafGreen",
            Gen4DiamondPearl => "Diamond / Pearl",
            Gen4Platinum => "Platinum",
            Gen4HeartGoldSoulSilver => "HeartGold / SoulSilver",
            Gen5BlackWhite => "Black / White",
            Gen5Black2White2 => "Black 2 / White 2",
            Gen6XY => "X / Y",
            Gen6OmegaRubyAlphaSapphire => "Omega Ruby / Alpha Sapphire",
            Gen7SunMoon => "Sun / Moon",
            Gen7UltraSunUltraMoon => "Ultra Sun / Ultra Moon",
        }
    }

    pub fn limits(&self) -> GameLimits {
        use SaveFamily::*;
        let (max_species, max_move, max_item) = match self {
            Gen1 => (151, 165, 0),
            Gen2GoldSilver | Gen2Crystal => (251, 251, 255),
            Gen3RubySapphire | Gen3Emerald | Gen3FireRedLeafGreen => (386, 354, 376),
            Gen4DiamondPearl => (493, 467, 464),
            Gen4Platinum => (493, 467, 467),
            Gen4HeartGoldSoulSilver => (493, 467, 536),
            Gen5BlackWhite => (649, 559, 632),
            Gen5Black2White2 => (649, 559, 638),
            Gen6XY => (721, 617, 717),
            Gen6OmegaRubyAlphaSapphire => (721, 621, 775),
            Gen7SunMoon => (802, 719, 920),
            Gen7UltraSunUltraMoon => (807, 728, 959),
        };
        GameLimits {
            max_species,
            max_move,
            max_item,
        }
    }

    /// Pokédex size the in-game dex counts against (0 when not read).
    pub fn regional_dex_total(&self) -> usize {
        match self.generation() {
            1 => 151,
            2 => 251,
            3 => 386,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SlotRef {
    #[serde(rename_all = "camelCase")]
    Party { index: usize },
    #[serde(rename_all = "camelCase")]
    Box { box_index: usize, slot: usize },
}

impl SlotRef {
    pub fn describe(&self, box_names: &[String]) -> String {
        match self {
            SlotRef::Party { index } => format!("Party slot {}", index + 1),
            SlotRef::Box { box_index, slot } => format!(
                "{} · slot {}",
                box_names
                    .get(*box_index)
                    .cloned()
                    .unwrap_or_else(|| format!("Box {}", box_index + 1)),
                slot + 1
            ),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMon {
    pub location: SlotRef,
    pub location_label: String,
    pub pokemon: Pokemon,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBox {
    pub index: usize,
    pub name: String,
    pub slots: Vec<Option<SaveMon>>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TrainerSummary {
    pub name: String,
    pub gender: String,
    pub tid: u16,
    pub sid: u16,
    pub play_time_minutes: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedSave {
    pub family: SaveFamily,
    pub layout: String,
    pub trainer: TrainerSummary,
    pub party: Vec<SaveMon>,
    pub boxes: Vec<SaveBox>,
    pub pokedex_owned: Vec<u16>,
    pub pokedex_seen: Vec<u16>,
    pub warnings: Vec<String>,
    /// Why this save cannot be written (None = transfers allowed).
    pub read_only: Option<String>,
}

impl ParsedSave {
    pub fn all_mons(&self) -> impl Iterator<Item = &SaveMon> {
        self.party
            .iter()
            .chain(self.boxes.iter().flat_map(|b| b.slots.iter().flatten()))
    }
}

/// One generation's save layout. Implementations are pure in-memory images;
/// persistence (backups, atomic writes, journaling) is the transfer engine's job.
pub trait SaveImage: std::fmt::Debug + Send + Sync {
    fn family(&self) -> SaveFamily;
    fn bytes(&self) -> &[u8];
    fn layout(&self) -> String {
        self.family().label().to_string()
    }
    fn trainer(&self) -> TrainerSummary;
    fn box_count(&self) -> usize;
    fn box_capacity(&self) -> usize;
    fn box_name(&self, b: usize) -> String;
    /// Stored-form Pokémon in a PC slot.
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>>;
    /// Party members: stored form (for identity) and decoded party form (with stats).
    fn party(&self) -> Vec<(NativePokemon, Pokemon)>;
    fn pokedex(&self) -> (Vec<u16>, Vec<u16>) {
        (vec![], vec![])
    }
    fn warnings(&self) -> Vec<String>;
    /// Some(reason) when this save must never be written.
    fn read_only_reason(&self) -> Option<String> {
        None
    }
    /// Err(reason) when a specific box cannot be written.
    fn box_writable(&self, _b: usize) -> std::result::Result<(), String> {
        Ok(())
    }
    /// Gen I/II store boxes as packed lists: removing shifts later entries and
    /// insertion always appends.
    fn is_list_storage(&self) -> bool {
        false
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()>;
    /// Upper bound of bytes a single slot write may change (slot + checksums + flags).
    fn max_diff_bytes(&self) -> usize;
    fn clone_image(&self) -> Box<dyn SaveImage>;
}

/// An editable save image of any supported generation.
#[derive(Debug)]
pub struct EditableSave {
    inner: Box<dyn SaveImage>,
}

impl Clone for EditableSave {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone_image(),
        }
    }
}

impl EditableSave {
    pub fn open(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        use SaveFamily::*;
        let inner: Box<dyn SaveImage> = match family {
            Gen1 => Box::new(gen12::save::Gen1Save::parse(bytes)?),
            Gen2GoldSilver | Gen2Crystal => Box::new(gen12::save::Gen2Save::parse(bytes, family)?),
            Gen3RubySapphire | Gen3Emerald | Gen3FireRedLeafGreen => {
                Box::new(gen3::save::Gen3Image::parse(bytes, family)?)
            }
            Gen4DiamondPearl | Gen4Platinum | Gen4HeartGoldSoulSilver => {
                Box::new(gen45::save4::Gen4Save::parse(bytes, family)?)
            }
            Gen5BlackWhite | Gen5Black2White2 => {
                Box::new(gen45::save5::Gen5Save::parse(bytes, family)?)
            }
            Gen6XY | Gen6OmegaRubyAlphaSapphire | Gen7SunMoon | Gen7UltraSunUltraMoon => {
                Box::new(gen67::save::Gen67Save::parse(bytes, family)?)
            }
        };
        Ok(Self { inner })
    }

    pub fn family(&self) -> SaveFamily {
        self.inner.family()
    }
    pub fn native_format(&self) -> NativeFormat {
        self.inner.family().native_format()
    }
    pub fn bytes(&self) -> &[u8] {
        self.inner.bytes()
    }
    pub fn box_layout(&self) -> (usize, usize) {
        (self.inner.box_count(), self.inner.box_capacity())
    }
    pub fn box_names(&self) -> Vec<String> {
        (0..self.inner.box_count())
            .map(|b| self.inner.box_name(b))
            .collect()
    }
    pub fn is_list_storage(&self) -> bool {
        self.inner.is_list_storage()
    }
    pub fn max_diff_bytes(&self) -> usize {
        self.inner.max_diff_bytes()
    }
    pub fn read_only_reason(&self) -> Option<String> {
        self.inner.read_only_reason()
    }

    pub fn read_slot(&self, slot: SlotRef) -> Result<Option<NativePokemon>> {
        match slot {
            SlotRef::Box { box_index, slot } => {
                let (boxes, cap) = self.box_layout();
                if box_index >= boxes || slot >= cap {
                    return Err(AppError::invalid(format!(
                        "Box {} slot {} does not exist.",
                        box_index + 1,
                        slot + 1
                    )));
                }
                self.inner.read_box(box_index, slot)
            }
            SlotRef::Party { index } => {
                Ok(self.inner.party().into_iter().nth(index).map(|(n, _)| n))
            }
        }
    }

    pub fn write_slot(&mut self, slot: SlotRef, mon: Option<&NativePokemon>) -> Result<()> {
        if let Some(reason) = self.inner.read_only_reason() {
            return Err(AppError::unsupported(reason));
        }
        let SlotRef::Box { box_index, slot } = slot else {
            return Err(AppError::unsupported(
                "Party Pokémon cannot be transferred directly. Deposit it in a PC box in-game first.",
            ));
        };
        if let Some(m) = mon {
            let expected = self.native_format();
            if m.format != expected {
                return Err(AppError::unsupported(format!(
                    "A {} Pokémon cannot be written into a Generation {} save without a conversion.",
                    m.format.as_str(),
                    expected.generation()
                )));
            }
            if m.bytes.len() != expected.stored_size() {
                return Err(AppError::corrupt("Pokémon data has the wrong size."));
            }
        }
        self.inner
            .box_writable(box_index)
            .map_err(AppError::unsupported)?;
        let (boxes, cap) = self.box_layout();
        if box_index >= boxes || slot >= cap {
            return Err(AppError::invalid("That box slot does not exist."));
        }
        self.inner.write_box(box_index, slot, mon)
    }

    /// Where a new Pokémon would go: first writable box with room.
    pub fn first_empty_slot(&self) -> Option<SlotRef> {
        let (boxes, cap) = self.box_layout();
        for b in 0..boxes {
            if self.inner.box_writable(b).is_err() {
                continue;
            }
            if self.inner.is_list_storage() {
                let count = (0..cap)
                    .take_while(|&s| matches!(self.inner.read_box(b, s), Ok(Some(_))))
                    .count();
                if count < cap {
                    return Some(SlotRef::Box {
                        box_index: b,
                        slot: count,
                    });
                }
            } else if let Some(s) =
                (0..cap).find(|&s| matches!(self.inner.read_box(b, s), Ok(None)))
            {
                return Some(SlotRef::Box {
                    box_index: b,
                    slot: s,
                });
            }
        }
        None
    }

    /// Every slot holding a Pokémon: PC boxes first, then the party.
    pub fn occupied_slots(&self) -> Vec<(SlotRef, NativePokemon)> {
        let (boxes, cap) = self.box_layout();
        let mut out = Vec::new();
        for b in 0..boxes {
            for s in 0..cap {
                if let Ok(Some(m)) = self.inner.read_box(b, s) {
                    out.push((
                        SlotRef::Box {
                            box_index: b,
                            slot: s,
                        },
                        m,
                    ));
                }
            }
        }
        for (i, (n, _)) in self.inner.party().into_iter().enumerate() {
            out.push((SlotRef::Party { index: i }, n));
        }
        out
    }

    pub fn all_fingerprints(&self) -> Vec<String> {
        self.occupied_slots()
            .iter()
            .filter_map(|(_, m)| decode_native(m).ok())
            .map(|p| p.fingerprint)
            .collect()
    }

    pub fn find_fingerprint(&self, fingerprint: &str) -> Option<SlotRef> {
        self.occupied_slots()
            .into_iter()
            .find(|(_, m)| {
                decode_native(m)
                    .map(|p| p.fingerprint == fingerprint)
                    .unwrap_or(false)
            })
            .map(|(r, _)| r)
    }

    pub fn summarize(&self) -> ParsedSave {
        let names = self.box_names();
        let party = self
            .inner
            .party()
            .into_iter()
            .enumerate()
            .map(|(i, (_, p))| {
                let loc = SlotRef::Party { index: i };
                SaveMon {
                    location: loc,
                    location_label: loc.describe(&names),
                    pokemon: p,
                }
            })
            .collect();
        let (boxes, cap) = self.box_layout();
        let boxes = (0..boxes)
            .map(|b| SaveBox {
                index: b,
                name: names[b].clone(),
                slots: (0..cap)
                    .map(|s| {
                        let n = self.inner.read_box(b, s).ok().flatten()?;
                        let pokemon = decode_native(&n).ok()?;
                        let loc = SlotRef::Box {
                            box_index: b,
                            slot: s,
                        };
                        Some(SaveMon {
                            location: loc,
                            location_label: loc.describe(&names),
                            pokemon,
                        })
                    })
                    .collect(),
            })
            .collect();
        let (owned, seen) = self.inner.pokedex();
        ParsedSave {
            family: self.family(),
            layout: self.inner.layout(),
            trainer: self.inner.trainer(),
            party,
            boxes,
            pokedex_owned: owned,
            pokedex_seen: seen,
            warnings: self.inner.warnings(),
            read_only: self.inner.read_only_reason(),
        }
    }
}

pub fn parse_save(bytes: Vec<u8>, family: SaveFamily) -> Result<ParsedSave> {
    Ok(EditableSave::open(bytes, family)?.summarize())
}

/// Decode a single stored-form Pokémon into the canonical model.
pub fn decode_native(mon: &NativePokemon) -> Result<Pokemon> {
    match mon.format {
        NativeFormat::Pk1 => gen12::pk::decode_pk1(&mon.bytes, None),
        NativeFormat::Pk2 => gen12::pk::decode_pk2(&mon.bytes, None),
        NativeFormat::Pk3 => gen3::pk3::Pk3::from_bytes(&mon.bytes)
            .map(|p| p.to_canonical())
            .ok_or_else(|| AppError::corrupt("PK3 data must be 80 or 100 bytes.")),
        NativeFormat::Pk4 | NativeFormat::Pk5 => {
            gen45::pk::Pk45::from_stored(&mon.bytes, mon.format).map(|p| p.to_canonical())
        }
        NativeFormat::Pk6 | NativeFormat::Pk7 => {
            gen67::pk::Pk67::from_stored(&mon.bytes, mon.format).map(|p| p.to_canonical())
        }
    }
}

/// Turn an imported file (PKHeX-style decrypted, or already encrypted) into
/// our stored form, validating its checksum.
pub fn normalize_import(format: NativeFormat, bytes: &[u8]) -> Result<NativePokemon> {
    let stored = match format {
        NativeFormat::Pk1 | NativeFormat::Pk2 => {
            if bytes.len() == format.stored_size() {
                bytes.to_vec()
            } else {
                gen12::pk::from_pkhex_list(bytes, format)?
            }
        }
        NativeFormat::Pk3 => {
            if bytes.len() != 80 && bytes.len() != 100 {
                return Err(AppError::invalid(format!(
                    "{} bytes is not a PK3 (expected 80 or 100).",
                    bytes.len()
                )));
            }
            let as_stored = gen3::pk3::Pk3::from_bytes(&bytes[..80]);
            if as_stored
                .as_ref()
                .map(|p| p.checksum_valid() && p.species_internal() != 0)
                .unwrap_or(false)
            {
                bytes[..80].to_vec()
            } else {
                let mut header = [0u8; 32];
                header.copy_from_slice(&bytes[..32]);
                let mut dec = [0u8; 48];
                dec.copy_from_slice(&bytes[32..80]);
                if common::sum16(&dec) != common::u16le(bytes, 0x1C) {
                    return Err(AppError::corrupt(
                        "PK3 checksum is invalid (corrupted or edited data).",
                    ));
                }
                gen3::pk3::Pk3::encrypt(&header, &dec).to_vec()
            }
        }
        NativeFormat::Pk4 | NativeFormat::Pk5 => gen45::pk::Pk45::normalize(bytes, format)?,
        NativeFormat::Pk6 | NativeFormat::Pk7 => gen67::pk::Pk67::normalize(bytes, format)?,
    };
    let native = NativePokemon {
        format,
        bytes: stored,
    };
    let p = decode_native(&native)?;
    if !p.checksum_valid || p.species == 0 {
        return Err(AppError::corrupt(
            "The Pokémon data is invalid or corrupted.",
        ));
    }
    if format == NativeFormat::Pk3
        && gen3::pk3::Pk3::from_bytes(&native.bytes)
            .map(|p| p.is_bad_egg())
            .unwrap_or(true)
    {
        return Err(AppError::invalid("This is a Bad Egg."));
    }
    Ok(native)
}

/// Export form compatible with PKHeX: decrypted for Gen III+, our list entry for Gen I/II.
pub fn export_bytes(mon: &NativePokemon) -> Result<Vec<u8>> {
    Ok(match mon.format {
        NativeFormat::Pk1 | NativeFormat::Pk2 => mon.bytes.clone(),
        NativeFormat::Pk3 => {
            let p = gen3::pk3::Pk3::from_bytes(&mon.bytes)
                .ok_or_else(|| AppError::corrupt("bad PK3"))?;
            let mut out = mon.bytes[..32].to_vec();
            out.extend_from_slice(p.decrypted_substructures());
            out
        }
        NativeFormat::Pk4 | NativeFormat::Pk5 => gen45::pk::decrypt45(&mon.bytes),
        NativeFormat::Pk6 | NativeFormat::Pk7 => gen67::pk::decrypt67(&mon.bytes),
    })
}

/// Bytes the games store for an empty slot of this format (encrypted blank).
pub fn blank_stored(format: NativeFormat) -> Vec<u8> {
    match format {
        NativeFormat::Pk4 | NativeFormat::Pk5 => gen45::pk::encrypt45(&[0u8; 136]),
        NativeFormat::Pk6 | NativeFormat::Pk7 => gen67::pk::encrypt67(&[0u8; 232]),
        f => vec![0u8; f.stored_size()],
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormatCapability {
    pub generation: u8,
    pub games: String,
    pub platform: String,
    pub read: bool,
    pub write: bool,
    pub transfer: bool,
    pub notes: String,
}

/// What is genuinely implemented. Rendered in Settings → Advanced.
pub fn capabilities() -> Vec<FormatCapability> {
    let row = |generation, games: &str, platform: &str, read, write, transfer, notes: &str| {
        FormatCapability {
            generation,
            games: games.into(),
            platform: platform.into(),
            read,
            write,
            transfer,
            notes: notes.into(),
        }
    };
    vec![
        row(1, "Red, Blue, Yellow (international)", "Game Boy", true, true, true,
            "Party and 12 PC boxes. Boxes the game has never initialized can't receive Pokémon until you change box once in-game. Japanese saves are not supported yet."),
        row(2, "Gold, Silver, Crystal (international)", "Game Boy Color", true, true, true,
            "Party and 14 PC boxes. Japanese and Korean saves are not supported yet."),
        row(3, "Ruby, Sapphire, Emerald, FireRed, LeafGreen", "Game Boy Advance", true, true, true,
            "Party and all 14 PC boxes."),
        row(4, "Diamond, Pearl, Platinum, HeartGold, SoulSilver", "Nintendo DS", true, true, true,
            "Party and 18 PC boxes; the newest valid save partition is used."),
        row(5, "Black, White, Black 2, White 2", "Nintendo DS", true, true, true,
            "Party and 24 PC boxes."),
        row(6, "X, Y, Omega Ruby, Alpha Sapphire", "Nintendo 3DS", true, true, true,
            "Party and 31 PC boxes. Use decrypted saves (emulator saves or a save manager such as Checkpoint)."),
        row(7, "Sun, Moon, Ultra Sun, Ultra Moon", "Nintendo 3DS", true, false, false,
            "Read-only: Gen VII saves carry a cryptographic signature that can only be produced with a private key Pokémon Center does not include."),
        row(8, "Sword, Shield, BDSP, Legends: Arceus", "Nintendo Switch", false, false, false, "Out of scope (no RetroArch support)."),
    ]
}
