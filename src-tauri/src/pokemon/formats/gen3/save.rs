//! Generation III save file (Ruby, Sapphire, Emerald, FireRed, LeafGreen).
//!
//! Reference: pret/pokeemerald `include/save.h`, `src/save.c`, `include/global.h`
//! and the pokefirered / pokeruby equivalents.
//!
//! * 128 KiB flash. Two save slots of 14 sectors (4 KiB each) at 0x0000 and 0xE000.
//! * Sector footer: 0xFF4 id (u16), 0xFF6 checksum (u16), 0xFF8 signature
//!   0x08012025 (u32), 0xFFC save counter (u32). Sectors are rotated, so they are
//!   located by id, not by position.
//! * The active slot is the valid one with the most recent counter.
//! * Sector 0 = SaveBlock2 (trainer, Pokédex), 1–4 = SaveBlock1 (party, items),
//!   5–13 = PokemonStorage (PC boxes; 8 × 3968 + 2000 = 33 744 bytes).
//!
//! Writes only ever touch PC storage sectors (5–13), whose sizes are identical in
//! all five games, and recompute their checksums exactly as the game does.

use serde::Serialize;

use super::pk3::{Pk3, BOX_SIZE, PARTY_SIZE};
use super::text;
use crate::error::{AppError, Result};

pub const SAVE_SIZE: usize = 0x20000;
const SLOT_SIZE: usize = 0xE000;
const SECTOR_SIZE: usize = 0x1000;
const SECTOR_DATA: usize = 3968;
const SECTORS: usize = 14;
const SIGNATURE: u32 = 0x0801_2025;
const OFF_ID: usize = 0xFF4;
const OFF_CHECKSUM: usize = 0xFF6;
const OFF_SIGNATURE: usize = 0xFF8;
const OFF_COUNTER: usize = 0xFFC;

const STORAGE_FIRST_SECTOR: usize = 5;
pub const STORAGE_SIZE: usize = 0x83D0;
const STORAGE_BOXES_OFFSET: usize = 4;
const STORAGE_NAMES_OFFSET: usize = 0x8344;
const BOX_NAME_LEN: usize = 9;
pub const BOX_COUNT: usize = 14;
pub const SLOTS_PER_BOX: usize = 30;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Gen3Game {
    RubySapphire,
    Emerald,
    FireRedLeafGreen,
}

impl Gen3Game {
    pub fn label(&self) -> &'static str {
        match self {
            Gen3Game::RubySapphire => "Ruby / Sapphire",
            Gen3Game::Emerald => "Emerald",
            Gen3Game::FireRedLeafGreen => "FireRed / LeafGreen",
        }
    }
    /// Offset of `playerPartyCount` in SaveBlock1 (sector 1).
    fn party_count_offset(&self) -> usize {
        match self {
            Gen3Game::FireRedLeafGreen => 0x34,
            _ => 0x234,
        }
    }
    /// Checksummed byte counts for sectors 0..=4 (sizes of SaveBlock2 / SaveBlock1 chunks).
    fn small_sector_sizes(&self) -> [usize; 5] {
        match self {
            Gen3Game::Emerald => [
                0xF2C,
                SECTOR_DATA,
                SECTOR_DATA,
                SECTOR_DATA,
                0x3D88 - 3 * SECTOR_DATA,
            ],
            Gen3Game::FireRedLeafGreen => [
                0xF24,
                SECTOR_DATA,
                SECTOR_DATA,
                SECTOR_DATA,
                0x3D68 - 3 * SECTOR_DATA,
            ],
            Gen3Game::RubySapphire => [
                0x890,
                SECTOR_DATA,
                SECTOR_DATA,
                SECTOR_DATA,
                0x3AC0 - 3 * SECTOR_DATA,
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainerInfo {
    pub name: String,
    pub gender: String,
    pub tid: u16,
    pub sid: u16,
    pub play_hours: u16,
    pub play_minutes: u8,
    pub play_seconds: u8,
}

/// Game-compatible Gen III checksum: sum of u32 words, folded to 16 bits.
pub fn sector_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    for w in data.chunks_exact(4) {
        sum = sum.wrapping_add(u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    }
    ((sum >> 16) as u16).wrapping_add(sum as u16)
}

fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn storage_sector_size(id: usize) -> usize {
    if id == 13 {
        STORAGE_SIZE - 8 * SECTOR_DATA
    } else {
        SECTOR_DATA
    }
}

#[derive(Debug)]
struct SlotInfo {
    sectors: [usize; SECTORS],
    counter: u32,
    problems: Vec<String>,
}

fn small_sector_ok(id: usize, data: &[u8], stored: u16) -> bool {
    let games = [
        Gen3Game::Emerald,
        Gen3Game::FireRedLeafGreen,
        Gen3Game::RubySapphire,
    ];
    if games
        .iter()
        .any(|g| sector_checksum(&data[..g.small_sector_sizes()[id]]) == stored)
    {
        return true;
    }
    // Sectors 0 and 4 hold the end of a struct whose size differs between
    // revisions; accept any 4-byte-aligned length that reproduces the checksum.
    // Sectors 1-3 are always full and must match exactly.
    (id == 0 || id == 4)
        && (64..=SECTOR_DATA / 4).any(|n| sector_checksum(&data[..n * 4]) == stored)
}

fn inspect_slot(bytes: &[u8], slot: usize) -> Option<SlotInfo> {
    let base = slot * SLOT_SIZE;
    let mut sectors = [usize::MAX; SECTORS];
    let mut counter = None;
    let mut problems = Vec::new();
    let mut any_signature = false;
    for pos in 0..SECTORS {
        let off = base + pos * SECTOR_SIZE;
        let sector = &bytes[off..off + SECTOR_SIZE];
        if u32_at(sector, OFF_SIGNATURE) != SIGNATURE {
            problems.push(format!("sector at position {pos} has no valid signature"));
            continue;
        }
        any_signature = true;
        let id = u16_at(sector, OFF_ID) as usize;
        if id >= SECTORS {
            problems.push(format!("sector at position {pos} has invalid id {id}"));
            continue;
        }
        if sectors[id] != usize::MAX {
            problems.push(format!("sector id {id} appears twice"));
            continue;
        }
        sectors[id] = off;
        let c = u32_at(sector, OFF_COUNTER);
        match counter {
            None => counter = Some(c),
            Some(prev) if prev != c => {
                problems.push("sectors have mismatched save counters".into())
            }
            _ => {}
        }
        let stored = u16_at(sector, OFF_CHECKSUM);
        let ok = if id >= STORAGE_FIRST_SECTOR {
            sector_checksum(&sector[..storage_sector_size(id)]) == stored
        } else {
            small_sector_ok(id, sector, stored)
        };
        if !ok {
            problems.push(format!("sector {id} checksum mismatch"));
        }
    }
    if !any_signature {
        return None;
    }
    if sectors.contains(&usize::MAX) {
        problems.push("not all 14 sectors are present".into());
    }
    Some(SlotInfo {
        sectors,
        counter: counter.unwrap_or(0),
        problems,
    })
}

/// A parsed, editable Gen III save image.
#[derive(Debug, Clone)]
pub struct Gen3Save {
    bytes: Vec<u8>,
    sectors: [usize; SECTORS],
    game: Gen3Game,
    counter: u32,
    pub warnings: Vec<String>,
}

impl Gen3Save {
    pub fn parse(bytes: Vec<u8>, hint: Option<Gen3Game>) -> Result<Self> {
        if bytes.len() < SAVE_SIZE {
            return Err(AppError::unsupported(format!(
                "Save is {} bytes; Generation III saves are 128 KiB ({} bytes).",
                bytes.len(),
                SAVE_SIZE
            )));
        }
        let mut warnings = Vec::new();
        if bytes.len() > SAVE_SIZE {
            warnings.push(format!(
                "File has {} extra trailing bytes (e.g. RTC data); they are preserved untouched.",
                bytes.len() - SAVE_SIZE
            ));
        }
        let a = inspect_slot(&bytes, 0);
        let b = inspect_slot(&bytes, 1);
        let valid =
            |s: &Option<SlotInfo>| s.as_ref().map(|s| s.problems.is_empty()).unwrap_or(false);
        let chosen = match (valid(&a), valid(&b)) {
            (true, true) => {
                let (ca, cb) = (a.as_ref().unwrap().counter, b.as_ref().unwrap().counter);
                // Wrapping comparison, as the counter can roll over.
                if (cb.wrapping_sub(ca) as i32) > 0 {
                    b.unwrap()
                } else {
                    a.unwrap()
                }
            }
            (true, false) => {
                if let Some(s) = &b {
                    warnings.push(format!(
                        "Backup save slot is damaged ({}); using the main slot.",
                        s.problems.join(", ")
                    ));
                }
                a.unwrap()
            }
            (false, true) => {
                if let Some(s) = &a {
                    warnings.push(format!(
                        "Backup save slot is damaged ({}); using the main slot.",
                        s.problems.join(", ")
                    ));
                }
                b.unwrap()
            }
            (false, false) => {
                let detail = [a, b]
                    .into_iter()
                    .flatten()
                    .flat_map(|s| s.problems)
                    .take(4)
                    .collect::<Vec<_>>()
                    .join("; ");
                return Err(AppError::corrupt(if detail.is_empty() {
                    "This does not look like a Generation III save (no save sectors found). It may be a new, never-saved game.".into()
                } else {
                    format!("No intact save slot found: {detail}")
                }));
            }
        };

        let mut save = Self {
            bytes,
            sectors: chosen.sectors,
            game: Gen3Game::Emerald,
            counter: chosen.counter,
            warnings,
        };
        save.game = save.detect_game(hint);
        Ok(save)
    }

    fn sector(&self, id: usize) -> &[u8] {
        &self.bytes[self.sectors[id]..self.sectors[id] + SECTOR_SIZE]
    }

    fn party_count_plausible(&self, game: Gen3Game) -> bool {
        let n = u32_at(self.sector(1), game.party_count_offset());
        (1..=6).contains(&n)
    }

    fn detect_game(&mut self, hint: Option<Gen3Game>) -> Gen3Game {
        let code = u32_at(self.sector(0), 0xAC);
        let from_save = match code {
            0 => Gen3Game::RubySapphire,
            1 => Gen3Game::FireRedLeafGreen,
            _ => Gen3Game::Emerald,
        };
        let candidate = hint.unwrap_or(from_save);
        if self.party_count_plausible(candidate) {
            if hint.is_some()
                && hint != Some(from_save)
                && self.party_count_plausible(from_save)
                && candidate.party_count_offset() != from_save.party_count_offset()
            {
                self.warnings.push(format!(
                    "Save layout looks like {}, but the ROM says {}.",
                    from_save.label(),
                    candidate.label()
                ));
            }
            return candidate;
        }
        for g in [
            from_save,
            Gen3Game::Emerald,
            Gen3Game::FireRedLeafGreen,
            Gen3Game::RubySapphire,
        ] {
            if self.party_count_plausible(g) {
                if hint.is_some() {
                    self.warnings.push(format!(
                        "Save layout matches {} rather than the expected {}.",
                        g.label(),
                        candidate.label()
                    ));
                }
                return g;
            }
        }
        candidate
    }

    pub fn game(&self) -> Gen3Game {
        self.game
    }
    pub fn counter(&self) -> u32 {
        self.counter
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    pub fn trainer(&self) -> TrainerInfo {
        let s = self.sector(0);
        TrainerInfo {
            name: text::decode(&s[0..8], false),
            gender: if s[8] == 1 {
                "female".into()
            } else {
                "male".into()
            },
            tid: u16_at(s, 0x0A),
            sid: u16_at(s, 0x0C),
            play_hours: u16_at(s, 0x0E),
            play_minutes: s[0x10],
            play_seconds: s[0x11],
        }
    }

    fn dex_flags(&self, offset: usize) -> Vec<u16> {
        let s = self.sector(0);
        (0..386u16)
            .filter(|&i| (s[offset + (i as usize) / 8] >> (i % 8)) & 1 == 1)
            .map(|i| i + 1)
            .collect()
    }
    /// National dex numbers registered as caught.
    pub fn pokedex_owned(&self) -> Vec<u16> {
        self.dex_flags(0x28)
    }
    pub fn pokedex_seen(&self) -> Vec<u16> {
        self.dex_flags(0x5C)
    }

    pub fn party(&self) -> Vec<Pk3> {
        let s = self.sector(1);
        let off = self.game.party_count_offset();
        let n = (u32_at(s, off) as usize).min(6);
        (0..n)
            .filter_map(|i| {
                let o = off + 4 + i * PARTY_SIZE;
                Pk3::from_bytes(&s[o..o + PARTY_SIZE])
            })
            .filter(|p| p.species_internal() != 0)
            .collect()
    }

    fn storage_to_file(&self, storage_offset: usize) -> (usize, usize) {
        let id = STORAGE_FIRST_SECTOR + storage_offset / SECTOR_DATA;
        (id, self.sectors[id] + storage_offset % SECTOR_DATA)
    }

    fn read_storage(&self, offset: usize, len: usize) -> Vec<u8> {
        (offset..offset + len)
            .map(|o| self.bytes[self.storage_to_file(o).1])
            .collect()
    }

    pub fn current_box(&self) -> u8 {
        self.read_storage(0, 1)[0]
    }

    pub fn box_names(&self) -> Vec<String> {
        (0..BOX_COUNT)
            .map(|b| {
                let raw = self.read_storage(STORAGE_NAMES_OFFSET + b * BOX_NAME_LEN, BOX_NAME_LEN);
                let name = text::decode(&raw, false);
                if name.is_empty() {
                    format!("BOX {}", b + 1)
                } else {
                    name
                }
            })
            .collect()
    }

    fn slot_offset(box_idx: usize, slot: usize) -> Result<usize> {
        if box_idx >= BOX_COUNT || slot >= SLOTS_PER_BOX {
            return Err(AppError::invalid(format!(
                "Box {} slot {} does not exist.",
                box_idx + 1,
                slot + 1
            )));
        }
        Ok(STORAGE_BOXES_OFFSET + (box_idx * SLOTS_PER_BOX + slot) * BOX_SIZE)
    }

    pub fn box_slot_raw(&self, box_idx: usize, slot: usize) -> Result<[u8; BOX_SIZE]> {
        let raw = self.read_storage(Self::slot_offset(box_idx, slot)?, BOX_SIZE);
        let mut out = [0u8; BOX_SIZE];
        out.copy_from_slice(&raw);
        Ok(out)
    }

    /// The Pokémon in a box slot, or `None` if the slot is empty.
    pub fn box_slot(&self, box_idx: usize, slot: usize) -> Result<Option<Pk3>> {
        let raw = self.box_slot_raw(box_idx, slot)?;
        if Pk3::is_empty_slot(&raw) {
            return Ok(None);
        }
        Ok(Pk3::from_bytes(&raw))
    }

    pub fn first_empty_slot(&self) -> Option<(usize, usize)> {
        (0..BOX_COUNT)
            .flat_map(|b| (0..SLOTS_PER_BOX).map(move |s| (b, s)))
            .find(|&(b, s)| matches!(self.box_slot(b, s), Ok(None)))
    }

    /// Write a PK3 (or clear with `None`) into a PC slot and fix the checksums of
    /// every sector touched. Pure in-memory; callers persist via `bytes()`.
    pub fn set_box_slot(
        &mut self,
        box_idx: usize,
        slot: usize,
        mon: Option<&[u8; BOX_SIZE]>,
    ) -> Result<()> {
        let base = Self::slot_offset(box_idx, slot)?;
        let zero = [0u8; BOX_SIZE];
        let src = mon.unwrap_or(&zero);
        let mut touched = Vec::new();
        for (i, &byte) in src.iter().enumerate() {
            let (id, file_off) = self.storage_to_file(base + i);
            self.bytes[file_off] = byte;
            if !touched.contains(&id) {
                touched.push(id);
            }
        }
        for id in touched {
            let start = self.sectors[id];
            let sum = sector_checksum(&self.bytes[start..start + storage_sector_size(id)]);
            self.bytes[start + OFF_CHECKSUM..start + OFF_CHECKSUM + 2]
                .copy_from_slice(&sum.to_le_bytes());
        }
        Ok(())
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::gen3::text::encode;

    /// Build a synthetic but structurally faithful save.
    #[allow(clippy::needless_range_loop)]
    pub fn blank_save(game: Gen3Game, counter_a: u32, counter_b: Option<u32>) -> Vec<u8> {
        let mut bytes = vec![0xFFu8; SAVE_SIZE];
        let sizes = game.small_sector_sizes();
        for (slot, counter, rotation) in [(0usize, Some(counter_a), 3usize), (1, counter_b, 9)] {
            let Some(counter) = counter else { continue };
            for id in 0..SECTORS {
                let pos = (id + rotation) % SECTORS;
                let off = slot * SLOT_SIZE + pos * SECTOR_SIZE;
                let sector = &mut bytes[off..off + SECTOR_SIZE];
                sector.fill(0);
                if id == 0 {
                    sector[0..8].copy_from_slice(&encode("MAY", 8));
                    sector[8] = 1;
                    sector[0x0A..0x0C].copy_from_slice(&4242u16.to_le_bytes());
                    sector[0x0C..0x0E].copy_from_slice(&777u16.to_le_bytes());
                    sector[0x0E..0x10].copy_from_slice(&12u16.to_le_bytes());
                    let code: u32 = match game {
                        Gen3Game::RubySapphire => 0,
                        Gen3Game::FireRedLeafGreen => 1,
                        Gen3Game::Emerald => 0xDEAD_BEEF,
                    };
                    sector[0xAC..0xB0].copy_from_slice(&code.to_le_bytes());
                    sector[0x28] = 0b0000_0001; // owns Bulbasaur
                }
                if id == 1 {
                    let o = game.party_count_offset();
                    sector[o..o + 4].copy_from_slice(&1u32.to_le_bytes());
                    let mon =
                        crate::pokemon::formats::gen3::pk3::fixtures::make(&Default::default());
                    sector[o + 4..o + 4 + BOX_SIZE].copy_from_slice(&mon);
                    sector[o + 4 + BOX_SIZE + 4] = 12; // level
                }
                let size = if id >= STORAGE_FIRST_SECTOR {
                    storage_sector_size(id)
                } else {
                    sizes[id]
                };
                let sum = sector_checksum(&sector[..size]);
                sector[OFF_ID..OFF_ID + 2].copy_from_slice(&(id as u16).to_le_bytes());
                sector[OFF_CHECKSUM..OFF_CHECKSUM + 2].copy_from_slice(&sum.to_le_bytes());
                sector[OFF_SIGNATURE..OFF_SIGNATURE + 4].copy_from_slice(&SIGNATURE.to_le_bytes());
                sector[OFF_COUNTER..OFF_COUNTER + 4].copy_from_slice(&counter.to_le_bytes());
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};

    #[test]
    fn parses_blank_saves_for_each_game() {
        for game in [
            Gen3Game::Emerald,
            Gen3Game::FireRedLeafGreen,
            Gen3Game::RubySapphire,
        ] {
            let s = Gen3Save::parse(blank_save(game, 10, Some(9)), None).unwrap();
            assert_eq!(s.game(), game);
            assert_eq!(s.counter(), 10);
            let t = s.trainer();
            assert_eq!(t.name, "MAY");
            assert_eq!(t.tid, 4242);
            assert_eq!(t.gender, "female");
            assert_eq!(s.party().len(), 1);
            assert_eq!(s.party()[0].party_level(), Some(12));
            assert_eq!(s.pokedex_owned(), vec![1]);
            assert_eq!(s.box_names()[0], "BOX 1");
            assert!(s.first_empty_slot() == Some((0, 0)));
        }
    }

    #[test]
    fn picks_most_recent_slot_with_wraparound() {
        let s = Gen3Save::parse(blank_save(Gen3Game::Emerald, 3, Some(7)), None).unwrap();
        assert_eq!(s.counter(), 7);
        let s = Gen3Save::parse(blank_save(Gen3Game::Emerald, 0, Some(u32::MAX)), None).unwrap();
        assert_eq!(s.counter(), 0);
    }

    #[test]
    fn tolerates_one_empty_slot_but_rejects_garbage() {
        assert!(Gen3Save::parse(blank_save(Gen3Game::Emerald, 1, None), None).is_ok());
        assert!(Gen3Save::parse(vec![0xFF; SAVE_SIZE], None).is_err());
        assert!(Gen3Save::parse(vec![0; 1000], None).is_err());
    }

    #[test]
    fn write_slot_roundtrip_including_sector_straddle() {
        let mut s = Gen3Save::parse(blank_save(Gen3Game::Emerald, 5, Some(4)), None).unwrap();
        let mon = make(&MonSpec {
            pid: 0xCAFEBABE,
            ..Default::default()
        });
        // Box 2 slot 20 (index 49) straddles sectors 5 and 6.
        for (b, sl) in [(0, 0), (1, 19), (13, 29)] {
            s.set_box_slot(b, sl, Some(&mon)).unwrap();
        }
        let reparsed = Gen3Save::parse(s.bytes().to_vec(), None).unwrap();
        assert_eq!(
            reparsed.counter(),
            5,
            "still the active slot after rewriting"
        );
        for (b, sl) in [(0, 0), (1, 19), (13, 29)] {
            let pk = reparsed.box_slot(b, sl).unwrap().expect("mon present");
            assert_eq!(pk.raw(), &mon);
            assert!(pk.checksum_valid());
        }
        assert!(reparsed.box_slot(0, 1).unwrap().is_none());
        let mut cleared = reparsed.clone();
        cleared.set_box_slot(1, 19, None).unwrap();
        let again = Gen3Save::parse(cleared.bytes().to_vec(), None).unwrap();
        assert!(again.box_slot(1, 19).unwrap().is_none());
        assert!(again.box_slot(13, 29).unwrap().is_some());
    }

    #[test]
    fn preserves_trailing_bytes() {
        let mut bytes = blank_save(Gen3Game::FireRedLeafGreen, 2, None);
        bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        let mut s = Gen3Save::parse(bytes, None).unwrap();
        s.set_box_slot(0, 0, Some(&make(&Default::default())))
            .unwrap();
        assert_eq!(
            &s.bytes()[SAVE_SIZE..],
            &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]
        );
    }

    #[test]
    fn detects_corruption() {
        let mut bytes = blank_save(Gen3Game::Emerald, 5, None);
        bytes[3 * SECTOR_SIZE + 10] ^= 0xFF; // sector 0 lives at position 3 in slot A
        assert!(Gen3Save::parse(bytes, None).is_err());
    }
}

// ── SaveImage adapter ─────────────────────────────────────────────────

use crate::pokemon::formats::{SaveFamily, SaveImage, TrainerSummary};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

/// [`Gen3Save`] behind the generation-independent [`SaveImage`] interface.
#[derive(Debug, Clone)]
pub struct Gen3Image {
    save: Gen3Save,
    family: SaveFamily,
}

impl Gen3Image {
    pub fn parse(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        let hint = match family {
            SaveFamily::Gen3RubySapphire => Gen3Game::RubySapphire,
            SaveFamily::Gen3FireRedLeafGreen => Gen3Game::FireRedLeafGreen,
            _ => Gen3Game::Emerald,
        };
        Ok(Self {
            save: Gen3Save::parse(bytes, Some(hint))?,
            family,
        })
    }
}

impl SaveImage for Gen3Image {
    fn family(&self) -> SaveFamily {
        self.family
    }
    fn bytes(&self) -> &[u8] {
        self.save.bytes()
    }
    fn layout(&self) -> String {
        self.save.game().label().to_string()
    }
    fn trainer(&self) -> TrainerSummary {
        let t = self.save.trainer();
        TrainerSummary {
            name: t.name,
            gender: t.gender,
            tid: t.tid,
            sid: t.sid,
            play_time_minutes: t.play_hours as u32 * 60 + t.play_minutes as u32,
        }
    }
    fn box_count(&self) -> usize {
        BOX_COUNT
    }
    fn box_capacity(&self) -> usize {
        SLOTS_PER_BOX
    }
    fn box_name(&self, b: usize) -> String {
        self.save
            .box_names()
            .get(b)
            .cloned()
            .unwrap_or_else(|| format!("BOX {}", b + 1))
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        Ok(self.save.box_slot(b, s)?.map(|p| NativePokemon {
            format: NativeFormat::Pk3,
            bytes: p.raw().to_vec(),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        self.save
            .party()
            .into_iter()
            .map(|p| {
                (
                    NativePokemon {
                        format: NativeFormat::Pk3,
                        bytes: p.raw().to_vec(),
                    },
                    p.to_canonical(),
                )
            })
            .collect()
    }
    fn pokedex(&self) -> (Vec<u16>, Vec<u16>) {
        (self.save.pokedex_owned(), self.save.pokedex_seen())
    }
    fn warnings(&self) -> Vec<String> {
        self.save.warnings.clone()
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()> {
        let raw = match mon {
            None => None,
            Some(m) => {
                let mut a = [0u8; BOX_SIZE];
                a.copy_from_slice(&m.bytes);
                Some(a)
            }
        };
        self.save.set_box_slot(b, s, raw.as_ref())
    }
    fn max_diff_bytes(&self) -> usize {
        BOX_SIZE + 4
    }
    fn clone_image(&self) -> Box<dyn SaveImage> {
        Box::new(self.clone())
    }
}
