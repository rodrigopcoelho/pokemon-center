//! Generation V saves: Black/White, Black 2/White 2.
//!
//! 512 KiB, single copy. Each data block has a CRC-16/CCITT stored right after it
//! *and* mirrored in a checksum table, whose own CRC sits at its end
//! (PKHeX `SaveBlockAccessor5BW/B2W2`, `BlockInfoNDS`).
//! Box n: 0x400 + n·0x1000, 30 × 136 bytes; CRC at +0xFF2; mirror at table + 2(n+1).

use super::pk::{Pk45, STORED};
use crate::error::{AppError, Result};
use crate::pokemon::formats::common::{crc16_ccitt, u16le, utf16_string};
use crate::pokemon::formats::{blank_stored, SaveFamily, SaveImage, TrainerSummary};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

pub const SAVE_SIZE: usize = 0x80000;
const BOXES: usize = 24;
const SLOTS: usize = 30;
const BOX_LEN: usize = SLOTS * STORED; // 0xFF0
const PARTY: usize = 0x18E00;
const PARTY_SIZE: usize = 220;
const TRAINER: usize = 0x19400;

#[derive(Debug, Clone, Copy)]
struct Table {
    offset: usize,
    len: usize,
    chk: usize,
}

fn table(f: SaveFamily) -> Table {
    match f {
        SaveFamily::Gen5Black2White2 => Table {
            offset: 0x25F00,
            len: 0x94,
            chk: 0x25FA2,
        },
        _ => Table {
            offset: 0x23F00,
            len: 0x8C,
            chk: 0x23F9A,
        },
    }
}

fn box_base(b: usize) -> usize {
    0x400 + b * 0x1000
}

#[derive(Debug, Clone)]
pub struct Gen5Save {
    bytes: Vec<u8>,
    family: SaveFamily,
    t: Table,
    warnings: Vec<String>,
}

impl Gen5Save {
    fn table_valid(bytes: &[u8], t: Table) -> bool {
        crc16_ccitt(&bytes[t.offset..t.offset + t.len]) == u16le(bytes, t.chk)
    }

    pub fn parse(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        if bytes.len() < SAVE_SIZE {
            return Err(AppError::unsupported(format!(
                "Save is {} bytes; Generation V saves are 512 KiB.",
                bytes.len()
            )));
        }
        let mut warnings = Vec::new();
        let other = if family == SaveFamily::Gen5Black2White2 {
            SaveFamily::Gen5BlackWhite
        } else {
            SaveFamily::Gen5Black2White2
        };
        let family = if Self::table_valid(&bytes, table(family)) {
            family
        } else if Self::table_valid(&bytes, table(other)) {
            warnings.push(format!(
                "This save is laid out like {}; using that layout.",
                other.label()
            ));
            other
        } else {
            return Err(AppError::corrupt(
                "The Generation V checksum table does not match. The save may be corrupted, from a different game, or from a ROM hack with a modified save layout.",
            ));
        };
        let t = table(family);
        let bad: Vec<String> = (0..BOXES)
            .filter(|&b| {
                crc16_ccitt(&bytes[box_base(b)..box_base(b) + BOX_LEN])
                    != u16le(&bytes, box_base(b) + 0xFF2)
            })
            .map(|b| (b + 1).to_string())
            .collect();
        if !bad.is_empty() {
            return Err(AppError::corrupt(format!(
                "PC box checksums do not match (boxes {}).",
                bad.join(", ")
            )));
        }
        Ok(Self {
            bytes,
            family,
            t,
            warnings,
        })
    }
}

impl SaveImage for Gen5Save {
    fn family(&self) -> SaveFamily {
        self.family
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn trainer(&self) -> TrainerSummary {
        let b = &self.bytes;
        TrainerSummary {
            name: utf16_string(&b[TRAINER + 4..TRAINER + 0x14]),
            gender: if b[TRAINER + 0x21] == 1 {
                "female".into()
            } else {
                "male".into()
            },
            tid: u16le(b, TRAINER + 0x14),
            sid: u16le(b, TRAINER + 0x16),
            play_time_minutes: u16le(b, TRAINER + 0x24) as u32 * 60 + b[TRAINER + 0x26] as u32,
        }
    }
    fn box_count(&self) -> usize {
        BOXES
    }
    fn box_capacity(&self) -> usize {
        SLOTS
    }
    fn box_name(&self, b: usize) -> String {
        let o = 4 + 0x28 * b;
        let n = utf16_string(&self.bytes[o..o + 0x14]);
        if n.is_empty() {
            format!("Box {}", b + 1)
        } else {
            n
        }
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        let o = box_base(b) + s * STORED;
        let raw = &self.bytes[o..o + STORED];
        let p = Pk45::from_stored(raw, NativeFormat::Pk5)?;
        Ok((!p.is_empty()).then(|| NativePokemon {
            format: NativeFormat::Pk5,
            bytes: raw.to_vec(),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        let n = (self.bytes[PARTY + 4] as usize).min(6);
        (0..n)
            .filter_map(|i| {
                let o = PARTY + 8 + i * PARTY_SIZE;
                let full = &self.bytes[o..o + PARTY_SIZE];
                let p = Pk45::from_stored(full, NativeFormat::Pk5).ok()?;
                if p.is_empty() {
                    return None;
                }
                Some((
                    NativePokemon {
                        format: NativeFormat::Pk5,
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
        let base = box_base(b);
        let o = base + s * STORED;
        let data = match mon {
            Some(m) => m.bytes.clone(),
            None => blank_stored(NativeFormat::Pk5),
        };
        self.bytes[o..o + STORED].copy_from_slice(&data);
        let crc = crc16_ccitt(&self.bytes[base..base + BOX_LEN]).to_le_bytes();
        self.bytes[base + 0xFF2..base + 0xFF4].copy_from_slice(&crc);
        let mirror = self.t.offset + 2 * (b + 1);
        self.bytes[mirror..mirror + 2].copy_from_slice(&crc);
        let tcrc =
            crc16_ccitt(&self.bytes[self.t.offset..self.t.offset + self.t.len]).to_le_bytes();
        self.bytes[self.t.chk..self.t.chk + 2].copy_from_slice(&tcrc);
        Ok(())
    }
    fn max_diff_bytes(&self) -> usize {
        STORED + 6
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

    pub fn blank(family: SaveFamily) -> Vec<u8> {
        let t = table(family);
        let mut b = vec![0u8; SAVE_SIZE];
        let blank = encrypt45(&[0u8; STORED]);
        for bx in 0..BOXES {
            for s in 0..SLOTS {
                let o = box_base(bx) + s * STORED;
                b[o..o + STORED].copy_from_slice(&blank);
            }
            let crc = crc16_ccitt(&b[box_base(bx)..box_base(bx) + BOX_LEN]);
            put_u16le(&mut b, box_base(bx) + 0xFF2, crc);
            put_u16le(&mut b, t.offset + 2 * (bx + 1), crc);
        }
        put_u16le(&mut b, TRAINER + 0x14, 31337);
        let tcrc = crc16_ccitt(&b[t.offset..t.offset + t.len]);
        put_u16le(&mut b, t.chk, tcrc);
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
    fn write_read_and_checksums() {
        for f in [SaveFamily::Gen5BlackWhite, SaveFamily::Gen5Black2White2] {
            let mut s = EditableSave::open(blank(f), f).unwrap();
            assert_eq!(s.summarize().trainer.tid, 31337);
            let mon = NativePokemon {
                format: NativeFormat::Pk5,
                bytes: encrypt45(&make(5, 0x10203040, 571, "ZORO")),
            };
            let slot = SlotRef::Box {
                box_index: 23,
                slot: 0,
            };
            assert_eq!(
                s.first_empty_slot(),
                Some(SlotRef::Box {
                    box_index: 0,
                    slot: 0
                })
            );
            s.write_slot(slot, Some(&mon)).unwrap();
            let re = EditableSave::open(s.bytes().to_vec(), f).unwrap();
            assert_eq!(
                re.summarize().boxes[23].slots[0]
                    .as_ref()
                    .unwrap()
                    .pokemon
                    .nickname,
                "ZORO"
            );
        }
    }
}
