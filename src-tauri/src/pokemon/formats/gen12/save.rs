//! Gen I (Red/Blue/Yellow) and Gen II (Gold/Silver/Crystal) international saves.
//!
//! Both are 32 KiB SRAM images whose PC boxes are *packed lists*:
//! `[count][species…, 0xFF][structs…][OT names…][nicknames…]`. Removing a Pokémon
//! shifts the following entries; adding one appends it.
//!
//! Gen I (pret/pokered `ram/sram.asm`, PKHeX `SAV1`):
//! * Main data 0x2598..0x3523 is checksummed (complement of the byte sum) at 0x3523.
//! * The *current* box lives in main data at 0x30C0 and is authoritative for that box
//!   (the game loads it from there). Boxes 1–6 are at 0x4000 + n·0x462 and 7–12 at
//!   0x6000, each bank with an all-boxes checksum and six per-box checksums.
//! * Bit 7 of 0x284C says whether the banked boxes were ever initialized.
//!
//! Gen II (pret/pokecrystal `engine/menus/save.asm`, PKHeX `SAV2`):
//! * Banked boxes (0x4000 / 0x6000, stride 0x450) are authoritative; on load the game
//!   copies the current box from its bank. The current-box copy in main data is
//!   outside the checksummed range and is kept in sync for consistency.

use super::pk::{decode_pk1, decode_pk2, NAME_LEN, STRUCT1, STRUCT2};
use super::text::{decode, decode_gen1};
use crate::error::{AppError, Result};
use crate::pokemon::formats::common::u16be;
use crate::pokemon::formats::{SaveFamily, SaveImage, TrainerSummary};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

pub const SRAM_SIZE: usize = 0x8000;
const BOX_CAPACITY: usize = 20;

/// A packed Gen I/II list in a byte buffer.
#[derive(Clone, Copy)]
struct ListLayout {
    capacity: usize,
    struct_size: usize,
}

impl ListLayout {
    fn size(&self) -> usize {
        1 + (self.capacity + 1) + self.capacity * (self.struct_size + 2 * NAME_LEN)
    }
    fn species(&self, i: usize) -> usize {
        1 + i
    }
    fn data(&self, i: usize) -> usize {
        2 + self.capacity + i * self.struct_size
    }
    fn ot(&self, i: usize) -> usize {
        2 + self.capacity + self.capacity * self.struct_size + i * NAME_LEN
    }
    fn nick(&self, i: usize) -> usize {
        self.ot(self.capacity) + i * NAME_LEN
    }

    fn count(&self, list: &[u8]) -> Option<usize> {
        let n = list[0] as usize;
        (n <= self.capacity).then_some(n)
    }

    /// Stored entry `[species][struct][ot][nick]` for index i.
    fn entry(&self, list: &[u8], i: usize) -> Vec<u8> {
        let mut out = vec![list[self.species(i)]];
        out.extend_from_slice(&list[self.data(i)..self.data(i) + self.struct_size]);
        out.extend_from_slice(&list[self.ot(i)..self.ot(i) + NAME_LEN]);
        out.extend_from_slice(&list[self.nick(i)..self.nick(i) + NAME_LEN]);
        out
    }

    fn put(&self, list: &mut [u8], i: usize, e: &[u8]) {
        list[self.species(i)] = e[0];
        list[self.data(i)..self.data(i) + self.struct_size]
            .copy_from_slice(&e[1..1 + self.struct_size]);
        let o = 1 + self.struct_size;
        list[self.ot(i)..self.ot(i) + NAME_LEN].copy_from_slice(&e[o..o + NAME_LEN]);
        list[self.nick(i)..self.nick(i) + NAME_LEN]
            .copy_from_slice(&e[o + NAME_LEN..o + 2 * NAME_LEN]);
    }

    fn clear(&self, list: &mut [u8], i: usize) {
        list[self.species(i)] = 0xFF;
        list[self.data(i)..self.data(i) + self.struct_size].fill(0);
        list[self.ot(i)..self.ot(i) + NAME_LEN].fill(0x50);
        list[self.nick(i)..self.nick(i) + NAME_LEN].fill(0x50);
    }

    /// Remove index i (shifting) or append; returns an error on overflow / bad index.
    fn edit(&self, list: &mut [u8], s: usize, mon: Option<&[u8]>) -> Result<()> {
        let n = self
            .count(list)
            .ok_or_else(|| AppError::corrupt("Box list count is invalid."))?;
        match mon {
            None => {
                if s >= n {
                    return Err(AppError::conflict("That slot is already empty."));
                }
                for i in s..n - 1 {
                    let e = self.entry(list, i + 1);
                    self.put(list, i, &e);
                }
                self.clear(list, n - 1);
                list[0] = (n - 1) as u8;
                list[self.species(n - 1)] = 0xFF;
            }
            Some(e) => {
                if s != n {
                    return Err(AppError::invalid(
                        "New Pokémon are always added at the end of a Gen I/II box.",
                    ));
                }
                if n >= self.capacity {
                    return Err(AppError::conflict("That box is full."));
                }
                self.put(list, n, e);
                list[0] = (n + 1) as u8;
                list[self.species(n + 1)] = 0xFF;
            }
        }
        Ok(())
    }
}

fn byte_checksum(data: &[u8]) -> u8 {
    !data.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

fn bits(data: &[u8], count: usize) -> Vec<u16> {
    (0..count)
        .filter(|&i| (data[i / 8] >> (i % 8)) & 1 == 1)
        .map(|i| i as u16 + 1)
        .collect()
}

// ── Gen I ─────────────────────────────────────────────────────────────

const G1_MAIN_START: usize = 0x2598;
const G1_CHECKSUM: usize = 0x3523;
const G1_CURRENT_BOX_INDEX: usize = 0x284C;
const G1_PARTY: usize = 0x2F2C;
const G1_CURRENT_BOX: usize = 0x30C0;
const G1_BOX: ListLayout = ListLayout {
    capacity: BOX_CAPACITY,
    struct_size: STRUCT1,
};
const G1_PARTY_LIST: ListLayout = ListLayout {
    capacity: 6,
    struct_size: 44,
};
const G1_BANK_BOXES: usize = 6;

#[derive(Debug, Clone)]
pub struct Gen1Save {
    bytes: Vec<u8>,
    warnings: Vec<String>,
}

impl Gen1Save {
    pub fn parse(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() < SRAM_SIZE {
            return Err(AppError::unsupported(format!(
                "Save is {} bytes; Generation I saves are 32 KiB.",
                bytes.len()
            )));
        }
        let mut warnings = Vec::new();
        if bytes[G1_CHECKSUM] != byte_checksum(&bytes[G1_MAIN_START..G1_CHECKSUM]) {
            return Err(AppError::corrupt(
                "The Generation I save checksum does not match. The save may be corrupted, Japanese (not supported yet) or from a ROM hack that changed the save layout.",
            ));
        }
        let s = Self {
            bytes,
            warnings: vec![],
        };
        let party = &s.bytes[G1_PARTY..G1_PARTY + G1_PARTY_LIST.size()];
        let party_ok = G1_PARTY_LIST
            .count(party)
            .map(|n| party[G1_PARTY_LIST.species(n)] == 0xFF)
            .unwrap_or(false);
        if !party_ok
            || matches!(s.bytes[G1_MAIN_START], 0x00 | 0x50 | 0xFF)
            || s.current_box() >= 12
        {
            return Err(AppError::corrupt(
                "This does not look like a Generation I save (no trainer or party data).",
            ));
        }
        if G1_BOX.count(s.current_box_list()).is_none() {
            return Err(AppError::corrupt("The current PC box is corrupted."));
        }
        if !s.boxes_initialized() {
            warnings.push(
                "Only the current PC box is in use: the game has not set up its other boxes yet. Change boxes once in-game to use them."
                    .into(),
            );
        }
        Ok(Self { warnings, ..s })
    }

    fn current_box(&self) -> usize {
        (self.bytes[G1_CURRENT_BOX_INDEX] & 0x7F) as usize
    }
    fn boxes_initialized(&self) -> bool {
        self.bytes[G1_CURRENT_BOX_INDEX] & 0x80 != 0
    }
    fn bank_offset(b: usize) -> usize {
        if b < G1_BANK_BOXES {
            0x4000 + b * G1_BOX.size()
        } else {
            0x6000 + (b - G1_BANK_BOXES) * G1_BOX.size()
        }
    }
    fn current_box_list(&self) -> &[u8] {
        &self.bytes[G1_CURRENT_BOX..G1_CURRENT_BOX + G1_BOX.size()]
    }
    /// The authoritative list for a box, or None if it is uninitialized.
    fn list_offset(&self, b: usize) -> Option<usize> {
        if b == self.current_box() {
            Some(G1_CURRENT_BOX)
        } else if self.boxes_initialized() {
            Some(Self::bank_offset(b))
        } else {
            None
        }
    }
    fn fix_bank_checksums(&mut self, bank: usize) {
        let base = if bank == 0 { 0x4000 } else { 0x6000 };
        let len = G1_BANK_BOXES * G1_BOX.size();
        self.bytes[base + len] = byte_checksum(&self.bytes[base..base + len]);
        for i in 0..G1_BANK_BOXES {
            let o = base + i * G1_BOX.size();
            self.bytes[base + len + 1 + i] = byte_checksum(&self.bytes[o..o + G1_BOX.size()]);
        }
    }
}

impl SaveImage for Gen1Save {
    fn family(&self) -> SaveFamily {
        SaveFamily::Gen1
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn trainer(&self) -> TrainerSummary {
        let pt = 0x2CED;
        TrainerSummary {
            name: decode_gen1(&self.bytes[G1_MAIN_START..G1_MAIN_START + NAME_LEN]),
            gender: "male".into(),
            tid: u16be(&self.bytes, 0x2605),
            sid: 0,
            play_time_minutes: self.bytes[pt] as u32 * 60 + self.bytes[pt + 2] as u32,
        }
    }
    fn box_count(&self) -> usize {
        12
    }
    fn box_capacity(&self) -> usize {
        BOX_CAPACITY
    }
    fn box_name(&self, b: usize) -> String {
        format!("BOX {}", b + 1)
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        let Some(o) = self.list_offset(b) else {
            return Ok(None);
        };
        let list = &self.bytes[o..o + G1_BOX.size()];
        let n = G1_BOX.count(list).unwrap_or(0);
        Ok((s < n).then(|| NativePokemon {
            format: NativeFormat::Pk1,
            bytes: G1_BOX.entry(list, s),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        let list = &self.bytes[G1_PARTY..G1_PARTY + G1_PARTY_LIST.size()];
        let n = G1_PARTY_LIST.count(list).unwrap_or(0);
        (0..n)
            .filter_map(|i| {
                let full = G1_PARTY_LIST.entry(list, i);
                let mut stored = full[..1 + STRUCT1].to_vec();
                stored.extend_from_slice(&full[1 + 44..]);
                let p = decode_pk1(&stored, Some(&full[1 + STRUCT1..1 + 44])).ok()?;
                Some((
                    NativePokemon {
                        format: NativeFormat::Pk1,
                        bytes: stored,
                    },
                    p,
                ))
            })
            .collect()
    }
    fn pokedex(&self) -> (Vec<u16>, Vec<u16>) {
        (
            bits(&self.bytes[0x25A3..], 151),
            bits(&self.bytes[0x25B6..], 151),
        )
    }
    fn warnings(&self) -> Vec<String> {
        self.warnings.clone()
    }
    fn box_writable(&self, b: usize) -> std::result::Result<(), String> {
        if self.list_offset(b).is_none() {
            return Err(format!(
                "BOX {} has never been initialized by the game. Change boxes once in-game and save, then try again.",
                b + 1
            ));
        }
        Ok(())
    }
    fn is_list_storage(&self) -> bool {
        true
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()> {
        let o = self
            .list_offset(b)
            .ok_or_else(|| AppError::unsupported("Box not initialized"))?;
        let size = G1_BOX.size();
        let mut list = self.bytes[o..o + size].to_vec();
        G1_BOX.edit(&mut list, s, mon.map(|m| m.bytes.as_slice()))?;
        self.bytes[o..o + size].copy_from_slice(&list);
        if o == G1_CURRENT_BOX {
            self.bytes[G1_CHECKSUM] = byte_checksum(&self.bytes[G1_MAIN_START..G1_CHECKSUM]);
            if self.boxes_initialized() {
                // Mirror into the box's bank slot, as the game does when changing box.
                let bo = Self::bank_offset(b);
                self.bytes[bo..bo + size].copy_from_slice(&list);
            }
        }
        if self.boxes_initialized() {
            self.fix_bank_checksums(if b < G1_BANK_BOXES { 0 } else { 1 });
        }
        Ok(())
    }
    fn max_diff_bytes(&self) -> usize {
        2 * G1_BOX.size() + 16
    }
    fn clone_image(&self) -> Box<dyn SaveImage> {
        Box::new(self.clone())
    }
}

// ── Gen II ────────────────────────────────────────────────────────────

const G2_BOX: ListLayout = ListLayout {
    capacity: BOX_CAPACITY,
    struct_size: STRUCT2,
};
const G2_PARTY_LIST: ListLayout = ListLayout {
    capacity: 6,
    struct_size: 48,
};
const G2_TRAINER: usize = 0x2009;

#[derive(Debug, Clone, Copy)]
struct G2Offsets {
    time_played: usize,
    current_box_index: usize,
    box_names: usize,
    party: usize,
    dex_caught: usize,
    dex_seen: usize,
    current_box: usize,
    gender: Option<usize>,
    checksum_end: usize,
    checksum: usize,
    checksum2: usize,
}

const G2_GS: G2Offsets = G2Offsets {
    time_played: 0x2053,
    current_box_index: 0x2724,
    box_names: 0x2727,
    party: 0x288A,
    dex_caught: 0x2A4C,
    dex_seen: 0x2A6C,
    current_box: 0x2D6C,
    gender: None,
    checksum_end: 0x2D68,
    checksum: 0x2D69,
    checksum2: 0x7E6D,
};

const G2_C: G2Offsets = G2Offsets {
    time_played: 0x2052,
    current_box_index: 0x2700,
    box_names: 0x2703,
    party: 0x2865,
    dex_caught: 0x2A27,
    dex_seen: 0x2A47,
    current_box: 0x2D10,
    gender: Some(0x3E3D),
    checksum_end: 0x2B82,
    checksum: 0x2D0D,
    checksum2: 0x1F0D,
};

#[derive(Debug, Clone)]
pub struct Gen2Save {
    bytes: Vec<u8>,
    family: SaveFamily,
    ofs: G2Offsets,
    warnings: Vec<String>,
}

impl Gen2Save {
    fn checksum(bytes: &[u8], o: &G2Offsets) -> u16 {
        bytes[G2_TRAINER..=o.checksum_end]
            .iter()
            .fold(0u16, |a, &b| a.wrapping_add(b as u16))
    }

    fn valid_with(bytes: &[u8], o: &G2Offsets) -> (bool, bool) {
        let c = Self::checksum(bytes, o);
        (
            u16::from_le_bytes([bytes[o.checksum], bytes[o.checksum + 1]]) == c,
            u16::from_le_bytes([bytes[o.checksum2], bytes[o.checksum2 + 1]]) == c,
        )
    }

    pub fn parse(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        if bytes.len() < SRAM_SIZE {
            return Err(AppError::unsupported(format!(
                "Save is {} bytes; Generation II saves are 32 KiB.",
                bytes.len()
            )));
        }
        let mut warnings = Vec::new();
        let (expected, other, other_family) = match family {
            SaveFamily::Gen2Crystal => (G2_C, G2_GS, SaveFamily::Gen2GoldSilver),
            _ => (G2_GS, G2_C, SaveFamily::Gen2Crystal),
        };
        let (ofs, family) = match Self::valid_with(&bytes, &expected) {
            (true, _) => (expected, family),
            (false, true) => {
                warnings.push("The main save copy is damaged; the game would load its backup copy.".into());
                (expected, family)
            }
            _ if Self::valid_with(&bytes, &other).0 => {
                warnings.push(format!("This save is laid out like {}; using that layout.", other_family.label()));
                (other, other_family)
            }
            _ => {
                return Err(AppError::corrupt(
                    "The Generation II save checksum does not match. The save may be corrupted, Japanese/Korean (not supported yet) or from a ROM hack that changed the save layout.",
                ))
            }
        };
        // A checksum over zeroed or blank memory also "matches"; require a sane structure.
        let party = &bytes[ofs.party..ofs.party + G2_PARTY_LIST.size()];
        let sane = G2_PARTY_LIST
            .count(party)
            .map(|n| party[G2_PARTY_LIST.species(n)] == 0xFF)
            .unwrap_or(false)
            && (bytes[ofs.current_box_index] as usize) < 14
            && !matches!(bytes[G2_TRAINER + 2], 0x00 | 0x50 | 0xFF);
        if !sane {
            return Err(AppError::corrupt(
                "This does not look like a Generation II save (no trainer or party data).",
            ));
        }
        Ok(Self {
            bytes,
            family,
            ofs,
            warnings,
        })
    }

    fn bank_offset(b: usize) -> usize {
        let stride = G2_BOX.size() + 2;
        if b < 7 {
            0x4000 + b * stride
        } else {
            0x6000 + (b - 7) * stride
        }
    }
    fn current_box(&self) -> usize {
        self.bytes[self.ofs.current_box_index] as usize
    }
    fn list(&self, b: usize) -> &[u8] {
        let o = Self::bank_offset(b);
        &self.bytes[o..o + G2_BOX.size()]
    }
}

impl SaveImage for Gen2Save {
    fn family(&self) -> SaveFamily {
        self.family
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn trainer(&self) -> TrainerSummary {
        let t = self.ofs.time_played;
        TrainerSummary {
            name: decode(&self.bytes[G2_TRAINER + 2..G2_TRAINER + 2 + NAME_LEN]),
            gender: match self.ofs.gender.map(|g| self.bytes[g]) {
                Some(1) => "female".into(),
                _ => "male".into(),
            },
            tid: u16be(&self.bytes, G2_TRAINER),
            sid: 0,
            play_time_minutes: u16be(&self.bytes, t) as u32 * 60 + self.bytes[t + 2] as u32,
        }
    }
    fn box_count(&self) -> usize {
        14
    }
    fn box_capacity(&self) -> usize {
        BOX_CAPACITY
    }
    fn box_name(&self, b: usize) -> String {
        let o = self.ofs.box_names + b * 9;
        let n = decode(&self.bytes[o..o + 9]);
        if n.is_empty() {
            format!("BOX{}", b + 1)
        } else {
            n
        }
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        let list = self.list(b);
        let n = G2_BOX.count(list).unwrap_or(0);
        Ok((s < n).then(|| NativePokemon {
            format: NativeFormat::Pk2,
            bytes: G2_BOX.entry(list, s),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        let o = self.ofs.party;
        let list = &self.bytes[o..o + G2_PARTY_LIST.size()];
        let n = G2_PARTY_LIST.count(list).unwrap_or(0);
        (0..n)
            .filter_map(|i| {
                let full = G2_PARTY_LIST.entry(list, i);
                let mut stored = full[..1 + STRUCT2].to_vec();
                stored.extend_from_slice(&full[1 + 48..]);
                let p = decode_pk2(&stored, Some(&full[1 + STRUCT2..1 + 48])).ok()?;
                Some((
                    NativePokemon {
                        format: NativeFormat::Pk2,
                        bytes: stored,
                    },
                    p,
                ))
            })
            .collect()
    }
    fn pokedex(&self) -> (Vec<u16>, Vec<u16>) {
        (
            bits(&self.bytes[self.ofs.dex_caught..], 251),
            bits(&self.bytes[self.ofs.dex_seen..], 251),
        )
    }
    fn warnings(&self) -> Vec<String> {
        self.warnings.clone()
    }
    fn box_writable(&self, b: usize) -> std::result::Result<(), String> {
        if G2_BOX.count(self.list(b)).is_none() {
            return Err(format!(
                "{} is not initialized in this save.",
                self.box_name(b)
            ));
        }
        Ok(())
    }
    fn is_list_storage(&self) -> bool {
        true
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()> {
        let o = Self::bank_offset(b);
        let size = G2_BOX.size();
        let mut list = self.bytes[o..o + size].to_vec();
        G2_BOX.edit(&mut list, s, mon.map(|m| m.bytes.as_slice()))?;
        self.bytes[o..o + size].copy_from_slice(&list);
        if b == self.current_box() {
            let c = self.ofs.current_box;
            self.bytes[c..c + size].copy_from_slice(&list);
        }
        Ok(())
    }
    fn max_diff_bytes(&self) -> usize {
        2 * G2_BOX.size()
    }
    fn clone_image(&self) -> Box<dyn SaveImage> {
        Box::new(self.clone())
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::gen12::text::encode;

    fn empty_list(layout: ListLayout) -> Vec<u8> {
        let mut l = vec![0u8; layout.size()];
        l[0] = 0;
        for i in 0..=layout.capacity {
            l[layout.species(i)] = 0xFF;
        }
        l
    }

    pub fn gen1_save(initialized: bool) -> Vec<u8> {
        let mut b = vec![0u8; SRAM_SIZE];
        b[G1_MAIN_START..G1_MAIN_START + NAME_LEN].copy_from_slice(&encode("RED", NAME_LEN));
        b[0x2605..0x2607].copy_from_slice(&4242u16.to_be_bytes());
        b[G1_CURRENT_BOX_INDEX] = if initialized { 0x80 } else { 0 };
        let party = empty_list(G1_PARTY_LIST);
        b[G1_PARTY..G1_PARTY + party.len()].copy_from_slice(&party);
        let bx = empty_list(G1_BOX);
        b[G1_CURRENT_BOX..G1_CURRENT_BOX + bx.len()].copy_from_slice(&bx);
        if initialized {
            for i in 0..12 {
                let o = Gen1Save::bank_offset(i);
                b[o..o + bx.len()].copy_from_slice(&bx);
            }
        }
        b[G1_CHECKSUM] = byte_checksum(&b[G1_MAIN_START..G1_CHECKSUM]);
        b
    }

    pub fn gen2_save(crystal: bool) -> Vec<u8> {
        let o = if crystal { G2_C } else { G2_GS };
        let mut b = vec![0u8; SRAM_SIZE];
        b[G2_TRAINER..G2_TRAINER + 2].copy_from_slice(&777u16.to_be_bytes());
        b[G2_TRAINER + 2..G2_TRAINER + 2 + NAME_LEN].copy_from_slice(&encode("GOLD", NAME_LEN));
        let party = empty_list(G2_PARTY_LIST);
        b[o.party..o.party + party.len()].copy_from_slice(&party);
        let bx = empty_list(G2_BOX);
        for i in 0..14 {
            let off = Gen2Save::bank_offset(i);
            b[off..off + bx.len()].copy_from_slice(&bx);
        }
        b[o.current_box..o.current_box + bx.len()].copy_from_slice(&bx);
        let c = Gen2Save::checksum(&b, &o);
        b[o.checksum..o.checksum + 2].copy_from_slice(&c.to_le_bytes());
        b[o.checksum2..o.checksum2 + 2].copy_from_slice(&c.to_le_bytes());
        b
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::pokemon::formats::gen12::pk::fixtures::{pk1, pk2};
    use crate::pokemon::formats::{EditableSave, SlotRef};

    fn nm(format: NativeFormat, bytes: Vec<u8>) -> NativePokemon {
        NativePokemon { format, bytes }
    }

    #[test]
    fn gen1_list_insert_remove_and_checksums() {
        let mut s = EditableSave::open(gen1_save(true), SaveFamily::Gen1).unwrap();
        let a = nm(NativeFormat::Pk1, pk1(25, 0x1111, 1, "A", "RED"));
        let b = nm(NativeFormat::Pk1, pk1(6, 0x2222, 1, "B", "RED"));
        let c = nm(NativeFormat::Pk1, pk1(1, 0x3333, 1, "C", "RED"));
        for (i, m) in [&a, &b, &c].iter().enumerate() {
            let slot = s.first_empty_slot().unwrap();
            assert_eq!(
                slot,
                SlotRef::Box {
                    box_index: 0,
                    slot: i
                }
            );
            s.write_slot(slot, Some(m)).unwrap();
        }
        // Box 3 (not current) via its bank.
        s.write_slot(
            SlotRef::Box {
                box_index: 2,
                slot: 0,
            },
            Some(&a),
        )
        .unwrap();
        s.write_slot(
            SlotRef::Box {
                box_index: 0,
                slot: 1,
            },
            None,
        )
        .unwrap();
        let re = EditableSave::open(s.bytes().to_vec(), SaveFamily::Gen1).unwrap();
        assert_eq!(
            re.read_slot(SlotRef::Box {
                box_index: 0,
                slot: 0
            })
            .unwrap(),
            Some(a.clone())
        );
        assert_eq!(
            re.read_slot(SlotRef::Box {
                box_index: 0,
                slot: 1
            })
            .unwrap(),
            Some(c),
            "shifted"
        );
        assert_eq!(
            re.read_slot(SlotRef::Box {
                box_index: 0,
                slot: 2
            })
            .unwrap(),
            None
        );
        assert_eq!(
            re.read_slot(SlotRef::Box {
                box_index: 2,
                slot: 0
            })
            .unwrap(),
            Some(a)
        );
        // Bank checksums are consistent.
        let bytes = re.bytes();
        let len = 6 * G1_BOX.size();
        assert_eq!(
            bytes[0x4000 + len],
            byte_checksum(&bytes[0x4000..0x4000 + len])
        );
    }

    #[test]
    fn gen1_uninitialized_boxes_are_protected() {
        let mut s = EditableSave::open(gen1_save(false), SaveFamily::Gen1).unwrap();
        let a = nm(NativeFormat::Pk1, pk1(25, 0x1111, 1, "A", "RED"));
        assert!(s
            .write_slot(
                SlotRef::Box {
                    box_index: 3,
                    slot: 0
                },
                Some(&a)
            )
            .is_err());
        s.write_slot(
            SlotRef::Box {
                box_index: 0,
                slot: 0,
            },
            Some(&a),
        )
        .unwrap();
        assert!(EditableSave::open(s.bytes().to_vec(), SaveFamily::Gen1).is_ok());
    }

    #[test]
    fn gen2_both_layouts() {
        for (crystal, fam) in [
            (false, SaveFamily::Gen2GoldSilver),
            (true, SaveFamily::Gen2Crystal),
        ] {
            let mut s = EditableSave::open(gen2_save(crystal), fam).unwrap();
            assert_eq!(s.summarize().trainer.name, "GOLD");
            let egg = nm(NativeFormat::Pk2, pk2(175, 0x4321, 777, "", "GOLD", true));
            s.write_slot(
                SlotRef::Box {
                    box_index: 9,
                    slot: 0,
                },
                Some(&egg),
            )
            .unwrap();
            let re = EditableSave::open(s.bytes().to_vec(), fam).unwrap();
            let p = re.summarize();
            assert!(p.boxes[9].slots[0].as_ref().unwrap().pokemon.is_egg);
        }
        assert!(Gen2Save::parse(vec![0; SRAM_SIZE], SaveFamily::Gen2Crystal).is_err());
    }
}
