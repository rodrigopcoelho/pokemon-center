//! Generation IV saves: Diamond/Pearl, Platinum, HeartGold/SoulSilver.
//!
//! 512 KiB; two partitions of 0x40000. Each partition holds a *General* block
//! (trainer, party) and a *Storage* block (PC boxes). Each block ends in a footer
//! with save counters (major at end−0x14, minor at end−0x10) and a CRC-16/CCITT of
//! the block minus the footer stored in its last two bytes. The newest valid copy of
//! each block is used independently (PKHeX `SAV4`, `SAV4BlockDetection`).
//!
//! HGSS only re-saves boxes flagged in a "content changed" bitfield; we set all
//! 18 flags after editing so the game rewrites every box on its next save.

use super::pk::{Pk45, STORED};
use super::text::decode_gen4;
use crate::error::{AppError, Result};
use crate::pokemon::formats::common::{crc16_ccitt, put_u32le, u16le, u32le};
use crate::pokemon::formats::{blank_stored, SaveFamily, SaveImage, TrainerSummary};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

const PARTITION: usize = 0x40000;
pub const SAVE_SIZE: usize = 0x80000;
const PARTY_SIZE: usize = 236;
const BOXES: usize = 18;
const SLOTS: usize = 30;

#[derive(Debug, Clone, Copy)]
struct Layout {
    general_size: usize,
    storage_start: usize,
    storage_size: usize,
    footer: usize,
    trainer: usize,
    party: usize,
    hgss: bool,
}

fn layout(f: SaveFamily) -> Layout {
    match f {
        SaveFamily::Gen4Platinum => Layout {
            general_size: 0xCF2C,
            storage_start: 0xCF2C,
            storage_size: 0x121E4,
            footer: 0x14,
            trainer: 0x68,
            party: 0xA0,
            hgss: false,
        },
        SaveFamily::Gen4HeartGoldSoulSilver => Layout {
            general_size: 0xF628,
            storage_start: 0xF700,
            storage_size: 0x12310,
            footer: 0x10,
            trainer: 0x64,
            party: 0x98,
            hgss: true,
        },
        _ => Layout {
            general_size: 0xC100,
            storage_start: 0xC100,
            storage_size: 0x121E0,
            footer: 0x14,
            trainer: 0x64,
            party: 0x98,
            hgss: false,
        },
    }
}

fn block_valid(bytes: &[u8], start: usize, size: usize, footer: usize) -> bool {
    let b = &bytes[start..start + size];
    u32le(b, size - 0x14) != 0xFFFF_FFFF && crc16_ccitt(&b[..size - footer]) == u16le(b, size - 2)
}

/// PKHeX's counter comparison: returns true when copy 2 is newer.
fn second_is_newer(bytes: &[u8], start: usize, size: usize) -> bool {
    let cmp = |a: u32, b: u32| -> Option<bool> {
        if a == u32::MAX && b != u32::MAX - 1 {
            return Some(true);
        }
        if b == u32::MAX && a != u32::MAX - 1 {
            return Some(false);
        }
        if a == b {
            None
        } else {
            Some(b > a)
        }
    };
    let o1 = start + size - 0x14;
    let o2 = o1 + PARTITION;
    cmp(u32le(bytes, o1), u32le(bytes, o2))
        .or_else(|| cmp(u32le(bytes, o1 + 4), u32le(bytes, o2 + 4)))
        .unwrap_or(false)
}

fn pick(
    bytes: &[u8],
    start: usize,
    size: usize,
    footer: usize,
    what: &str,
    warnings: &mut Vec<String>,
) -> Result<usize> {
    let v1 = block_valid(bytes, start, size, footer);
    let v2 = block_valid(bytes, start + PARTITION, size, footer);
    let newer2 = second_is_newer(bytes, start, size);
    Ok(match (v1, v2) {
        (true, true) => {
            if newer2 {
                start + PARTITION
            } else {
                start
            }
        }
        (true, false) => {
            if newer2 {
                warnings.push(format!("The newest {what} block is damaged; using the previous save."));
            }
            start
        }
        (false, true) => {
            if !newer2 {
                warnings.push(format!("The newest {what} block is damaged; using the previous save."));
            }
            start + PARTITION
        }
        (false, false) => {
            return Err(AppError::corrupt(format!(
                "No intact {what} block found. The save may be corrupted, from a different game, or from a ROM hack with a modified save layout."
            )))
        }
    })
}

#[derive(Debug, Clone)]
pub struct Gen4Save {
    bytes: Vec<u8>,
    family: SaveFamily,
    l: Layout,
    general: usize,
    storage: usize,
    warnings: Vec<String>,
}

impl Gen4Save {
    pub fn parse(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        if bytes.len() < SAVE_SIZE {
            return Err(AppError::unsupported(format!(
                "Save is {} bytes; Generation IV saves are 512 KiB.",
                bytes.len()
            )));
        }
        let mut warnings = Vec::new();
        if bytes.len() > SAVE_SIZE {
            warnings.push(format!(
                "File has {} extra trailing bytes (emulator footer); they are preserved untouched.",
                bytes.len() - SAVE_SIZE
            ));
        }
        // Use the expected layout, falling back to another Gen IV layout that validates.
        let order = [
            family,
            SaveFamily::Gen4DiamondPearl,
            SaveFamily::Gen4Platinum,
            SaveFamily::Gen4HeartGoldSoulSilver,
        ];
        let mut last_err = None;
        for f in order {
            let l = layout(f);
            let mut w = warnings.clone();
            let general = match pick(&bytes, 0, l.general_size, l.footer, "general", &mut w) {
                Ok(g) => g,
                Err(e) => {
                    last_err = Some(e);
                    continue;
                }
            };
            let storage = match pick(
                &bytes,
                l.storage_start,
                l.storage_size,
                l.footer,
                "PC storage",
                &mut w,
            ) {
                Ok(s) => s,
                Err(e) => {
                    last_err = Some(e);
                    continue;
                }
            };
            if f != family {
                w.push(format!(
                    "This save is laid out like {}; using that layout.",
                    f.label()
                ));
            }
            return Ok(Self {
                bytes,
                family: f,
                l,
                general,
                storage,
                warnings: w,
            });
        }
        Err(last_err.unwrap_or_else(|| AppError::corrupt("Not a Generation IV save.")))
    }

    fn box_offset(&self, b: usize, s: usize) -> usize {
        let base = if self.l.hgss {
            b * 0x1000
        } else {
            4 + b * (SLOTS * STORED)
        };
        self.storage + base + s * STORED
    }

    fn names_offset(&self) -> usize {
        self.storage
            + if self.l.hgss {
                0x12008
            } else {
                4 + BOXES * SLOTS * STORED
            }
    }

    fn fix_storage_checksum(&mut self) {
        let (s, size) = (self.storage, self.l.storage_size);
        let crc = crc16_ccitt(&self.bytes[s..s + size - self.l.footer]);
        self.bytes[s + size - 2..s + size].copy_from_slice(&crc.to_le_bytes());
    }
}

impl SaveImage for Gen4Save {
    fn family(&self) -> SaveFamily {
        self.family
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn trainer(&self) -> TrainerSummary {
        let t = self.general + self.l.trainer;
        let b = &self.bytes;
        TrainerSummary {
            name: decode_gen4(&b[t..t + 16]),
            gender: if b[t + 0x18] == 1 {
                "female".into()
            } else {
                "male".into()
            },
            tid: u16le(b, t + 0x10),
            sid: u16le(b, t + 0x12),
            play_time_minutes: u16le(b, t + 0x22) as u32 * 60 + b[t + 0x24] as u32,
        }
    }
    fn box_count(&self) -> usize {
        BOXES
    }
    fn box_capacity(&self) -> usize {
        SLOTS
    }
    fn box_name(&self, b: usize) -> String {
        let o = self.names_offset() + b * 40;
        let n = decode_gen4(&self.bytes[o..o + 40]);
        if n.is_empty() {
            format!("Box {}", b + 1)
        } else {
            n
        }
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        let o = self.box_offset(b, s);
        let raw = &self.bytes[o..o + STORED];
        let p = Pk45::from_stored(raw, NativeFormat::Pk4)?;
        Ok((!p.is_empty()).then(|| NativePokemon {
            format: NativeFormat::Pk4,
            bytes: raw.to_vec(),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        let base = self.general + self.l.party;
        let n = (self.bytes[base - 4] as usize).min(6);
        (0..n)
            .filter_map(|i| {
                let o = base + i * PARTY_SIZE;
                let full = &self.bytes[o..o + PARTY_SIZE];
                let p = Pk45::from_stored(full, NativeFormat::Pk4).ok()?;
                if p.is_empty() {
                    return None;
                }
                Some((
                    NativePokemon {
                        format: NativeFormat::Pk4,
                        bytes: full[..STORED].to_vec(),
                    },
                    p.to_canonical(),
                ))
            })
            .collect()
    }
    fn warnings(&self) -> Vec<String> {
        self.warnings.clone()
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()> {
        let o = self.box_offset(b, s);
        let data = match mon {
            Some(m) => m.bytes.clone(),
            None => blank_stored(NativeFormat::Pk4),
        };
        self.bytes[o..o + STORED].copy_from_slice(&data);
        if self.l.hgss {
            put_u32le(&mut self.bytes, self.storage + 0x12004, 0x3_FFFF);
        }
        self.fix_storage_checksum();
        Ok(())
    }
    fn max_diff_bytes(&self) -> usize {
        STORED + 4 + 2
    }
    fn clone_image(&self) -> Box<dyn SaveImage> {
        Box::new(self.clone())
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::common::put_u16le;
    use crate::pokemon::formats::gen45::pk::encrypt45;

    /// Two partitions; partition 2 is newer. Boxes hold blank (encrypted-zero) slots.
    pub fn blank(family: SaveFamily) -> Vec<u8> {
        let l = layout(family);
        let mut b = vec![0xFFu8; SAVE_SIZE];
        for (part, counter) in [(0usize, 5u32), (PARTITION, 6)] {
            for (start, size) in [(0, l.general_size), (l.storage_start, l.storage_size)] {
                let s = part + start;
                b[s..s + size].fill(0);
                put_u32le(&mut b, s + size - 0x14, counter);
                put_u32le(&mut b, s + size - 0x10, 0);
            }
            b[part + l.party - 4] = 0;
            let blank = encrypt45(&[0u8; STORED]);
            for bx in 0..BOXES {
                for sl in 0..SLOTS {
                    let base = if l.hgss {
                        bx * 0x1000
                    } else {
                        4 + bx * SLOTS * STORED
                    };
                    let o = part + l.storage_start + base + sl * STORED;
                    b[o..o + STORED].copy_from_slice(&blank);
                }
            }
            put_u16le(&mut b, part + l.trainer + 0x10, 4242);
            for (start, size) in [(0, l.general_size), (l.storage_start, l.storage_size)] {
                let s = part + start;
                let crc = crc16_ccitt(&b[s..s + size - l.footer]);
                b[s + size - 2..s + size].copy_from_slice(&crc.to_le_bytes());
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::blank;
    use super::*;
    use crate::pokemon::formats::gen45::pk::{encrypt45, fixtures::make};
    use crate::pokemon::formats::{EditableSave, SlotRef};

    #[test]
    fn write_read_all_layouts() {
        for f in [
            SaveFamily::Gen4DiamondPearl,
            SaveFamily::Gen4Platinum,
            SaveFamily::Gen4HeartGoldSoulSilver,
        ] {
            let mut s = EditableSave::open(blank(f), f).unwrap();
            assert_eq!(s.summarize().trainer.tid, 4242);
            assert_eq!(s.family(), f);
            let mon = NativePokemon {
                format: NativeFormat::Pk4,
                bytes: encrypt45(&make(4, 0xABCDEF01, 448, "")),
            };
            let slot = SlotRef::Box {
                box_index: 17,
                slot: 29,
            };
            s.write_slot(slot, Some(&mon)).unwrap();
            let re = EditableSave::open(s.bytes().to_vec(), f).unwrap();
            assert_eq!(re.read_slot(slot).unwrap(), Some(mon));
            let mut cleared = re.clone();
            cleared.write_slot(slot, None).unwrap();
            let re2 = EditableSave::open(cleared.bytes().to_vec(), f).unwrap();
            assert_eq!(re2.read_slot(slot).unwrap(), None);
            // The edit went into the newest partition (2).
            assert_eq!(&re2.bytes()[..PARTITION], &blank(f)[..PARTITION]);
        }
    }
}
