//! Generation VI (X/Y, Omega Ruby/Alpha Sapphire) and VII (Sun/Moon, Ultra Sun/
//! Ultra Moon) saves, as stored decrypted by emulators and save managers.
//!
//! A block table sits at (file size − 0x200): two u64 timestamps, the "BEEF" magic
//! at +0x10, then per block `{u32 length, u16 id, u16 checksum}` from +0x14.
//! Gen VI checksums are CRC-16/CCITT, Gen VII a reflected CRC-16 with inversion
//! (PKHeX `BlockInfo3DS`). Offsets per game follow PKHeX `SaveBlockAccessor*`.
//!
//! Gen VII additionally signs the checksum table with an RSA key ("MemeCrypto").
//! Pokémon Center does not ship that private key, so Gen VII saves are read-only.

use super::pk::{Pk67, PARTY, STORED};
use crate::error::{AppError, Result};
use crate::pokemon::formats::common::{crc16_ccitt, crc16_invert, u16le, u32le, utf16_string};
use crate::pokemon::formats::{blank_stored, SaveFamily, SaveImage, TrainerSummary};
use crate::pokemon::model::{NativePokemon, Pokemon};

const BEEF: u32 = 0x4245_4546;
const SLOTS: usize = 30;

#[derive(Debug, Clone, Copy)]
struct Layout {
    size: usize,
    boxes: usize,
    box_id: usize,
    box_off: usize,
    layout_off: usize,
    status_off: usize,
    ot_name: usize,
    party_off: usize,
    playtime_off: usize,
}

fn layout(f: SaveFamily) -> Layout {
    match f {
        SaveFamily::Gen6OmegaRubyAlphaSapphire => Layout {
            size: 0x76000,
            boxes: 31,
            box_id: 56,
            box_off: 0x33000,
            layout_off: 0x4400,
            status_off: 0x14000,
            ot_name: 0x48,
            party_off: 0x14200,
            playtime_off: 0x1800,
        },
        SaveFamily::Gen7SunMoon => Layout {
            size: 0x6BE00,
            boxes: 32,
            box_id: 14,
            box_off: 0x4E00,
            layout_off: 0x4800,
            status_off: 0x1200,
            ot_name: 0x38,
            party_off: 0x1400,
            playtime_off: 0x40C00,
        },
        SaveFamily::Gen7UltraSunUltraMoon => Layout {
            size: 0x6CC00,
            boxes: 32,
            box_id: 14,
            box_off: 0x5200,
            layout_off: 0x4C00,
            status_off: 0x1400,
            ot_name: 0x38,
            party_off: 0x1600,
            playtime_off: 0x41000,
        },
        _ => Layout {
            size: 0x65600,
            boxes: 31,
            box_id: 53,
            box_off: 0x22600,
            layout_off: 0x4400,
            status_off: 0x14000,
            ot_name: 0x48,
            party_off: 0x14200,
            playtime_off: 0x1800,
        },
    }
}

fn gen7(f: SaveFamily) -> bool {
    matches!(
        f,
        SaveFamily::Gen7SunMoon | SaveFamily::Gen7UltraSunUltraMoon
    )
}

fn family_for_size(len: usize) -> Option<SaveFamily> {
    [
        SaveFamily::Gen6XY,
        SaveFamily::Gen6OmegaRubyAlphaSapphire,
        SaveFamily::Gen7SunMoon,
        SaveFamily::Gen7UltraSunUltraMoon,
    ]
    .into_iter()
    .find(|&f| layout(f).size == len)
}

#[derive(Debug, Clone)]
pub struct Gen67Save {
    bytes: Vec<u8>,
    family: SaveFamily,
    l: Layout,
    warnings: Vec<String>,
}

impl Gen67Save {
    fn table(&self) -> usize {
        self.l.size - 0x200
    }
    fn block_checksum_offset(&self, id: usize) -> usize {
        self.table() + 0x14 + id * 8 + 6
    }
    fn block_len(&self, id: usize) -> usize {
        u32le(&self.bytes, self.table() + 0x14 + id * 8) as usize
    }
    fn crc(&self, data: &[u8]) -> u16 {
        if gen7(self.family) {
            crc16_invert(data)
        } else {
            crc16_ccitt(data)
        }
    }
    fn box_block_valid(&self) -> bool {
        let len = self.block_len(self.l.box_id);
        len == self.l.boxes * SLOTS * STORED
            && self.crc(&self.bytes[self.l.box_off..self.l.box_off + len])
                == u16le(&self.bytes, self.block_checksum_offset(self.l.box_id))
    }

    pub fn parse(bytes: Vec<u8>, family: SaveFamily) -> Result<Self> {
        let mut warnings = Vec::new();
        let family = if layout(family).size == bytes.len() {
            family
        } else if let Some(f) = family_for_size(bytes.len()) {
            if f.generation() != family.generation() {
                return Err(AppError::invalid(format!(
                    "This file looks like a {} save, not {}.",
                    f.label(),
                    family.label()
                )));
            }
            warnings.push(format!(
                "This save is laid out like {}; using that layout.",
                f.label()
            ));
            f
        } else {
            return Err(AppError::unsupported(format!(
                "A {} save must be exactly {} bytes (this one is {}). Encrypted cartridge dumps are not supported; export a decrypted save with an emulator or a save manager such as Checkpoint.",
                family.label(),
                layout(family).size,
                bytes.len()
            )));
        };
        let l = layout(family);
        let s = Self {
            bytes,
            family,
            l,
            warnings: vec![],
        };
        if u32le(&s.bytes, s.table() + 0x10) != BEEF {
            return Err(AppError::corrupt(
                "The save's block table is missing (no BEEF marker). The file may be encrypted or corrupted.",
            ));
        }
        if !s.box_block_valid() {
            return Err(AppError::corrupt(
                "The PC box block checksum does not match. The save may be corrupted.",
            ));
        }
        Ok(Self { warnings, ..s })
    }
}

impl SaveImage for Gen67Save {
    fn family(&self) -> SaveFamily {
        self.family
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    fn trainer(&self) -> TrainerSummary {
        let b = &self.bytes;
        let st = self.l.status_off;
        let pt = self.l.playtime_off;
        TrainerSummary {
            name: utf16_string(&b[st + self.l.ot_name..st + self.l.ot_name + 0x1A]),
            gender: if b[st + 5] == 1 {
                "female".into()
            } else {
                "male".into()
            },
            tid: u16le(b, st),
            sid: u16le(b, st + 2),
            play_time_minutes: u16le(b, pt) as u32 * 60 + b[pt + 2] as u32,
        }
    }
    fn box_count(&self) -> usize {
        self.l.boxes
    }
    fn box_capacity(&self) -> usize {
        SLOTS
    }
    fn box_name(&self, b: usize) -> String {
        let o = self.l.layout_off + b * 0x22;
        let n = utf16_string(&self.bytes[o..o + 0x22]);
        if n.is_empty() {
            format!("Box {}", b + 1)
        } else {
            n
        }
    }
    fn read_box(&self, b: usize, s: usize) -> Result<Option<NativePokemon>> {
        let o = self.l.box_off + (b * SLOTS + s) * STORED;
        let raw = &self.bytes[o..o + STORED];
        let fmt = self.family.native_format();
        let p = Pk67::from_stored(raw, fmt)?;
        Ok((!p.is_empty()).then(|| NativePokemon {
            format: fmt,
            bytes: raw.to_vec(),
        }))
    }
    fn party(&self) -> Vec<(NativePokemon, Pokemon)> {
        let base = self.l.party_off;
        let n = (self.bytes[base + 6 * PARTY] as usize).min(6);
        let fmt = self.family.native_format();
        (0..n)
            .filter_map(|i| {
                let o = base + i * PARTY;
                let full = &self.bytes[o..o + PARTY];
                let p = Pk67::from_stored(full, fmt).ok()?;
                if p.is_empty() {
                    return None;
                }
                Some((
                    NativePokemon {
                        format: fmt,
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
    fn read_only_reason(&self) -> Option<String> {
        gen7(self.family).then(|| {
            "Generation VII saves are cryptographically signed. Pokémon Center can read them but cannot re-sign them, so it never writes to them."
                .to_string()
        })
    }
    fn write_box(&mut self, b: usize, s: usize, mon: Option<&NativePokemon>) -> Result<()> {
        if let Some(r) = self.read_only_reason() {
            return Err(AppError::unsupported(r));
        }
        let o = self.l.box_off + (b * SLOTS + s) * STORED;
        let data = match mon {
            Some(m) => m.bytes.clone(),
            None => blank_stored(self.family.native_format()),
        };
        self.bytes[o..o + STORED].copy_from_slice(&data);
        let len = self.block_len(self.l.box_id);
        let crc = self
            .crc(&self.bytes[self.l.box_off..self.l.box_off + len])
            .to_le_bytes();
        let co = self.block_checksum_offset(self.l.box_id);
        self.bytes[co..co + 2].copy_from_slice(&crc);
        Ok(())
    }
    fn max_diff_bytes(&self) -> usize {
        STORED + 2
    }
    fn clone_image(&self) -> Box<dyn SaveImage> {
        Box::new(self.clone())
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::common::{put_u16le, put_u32le};
    use crate::pokemon::formats::gen67::pk::encrypt67;

    pub fn blank(family: SaveFamily) -> Vec<u8> {
        let l = layout(family);
        let mut b = vec![0u8; l.size];
        let t = l.size - 0x200;
        put_u32le(&mut b, t + 0x10, BEEF);
        let len = l.boxes * SLOTS * STORED;
        put_u32le(&mut b, t + 0x14 + l.box_id * 8, len as u32);
        let blank = encrypt67(&[0u8; STORED]);
        for i in 0..l.boxes * SLOTS {
            let o = l.box_off + i * STORED;
            b[o..o + STORED].copy_from_slice(&blank);
        }
        put_u16le(&mut b, l.status_off, 54321);
        let crc = if gen7(family) {
            crc16_invert(&b[l.box_off..l.box_off + len])
        } else {
            crc16_ccitt(&b[l.box_off..l.box_off + len])
        };
        put_u16le(&mut b, t + 0x14 + l.box_id * 8 + 6, crc);
        b
    }

    /// A blank save with stored-form Pokémon placed from box 1 slot 1 (works for read-only Gen VII too).
    pub fn with_mons(family: SaveFamily, mons: &[Vec<u8>]) -> Vec<u8> {
        let l = layout(family);
        let mut b = blank(family);
        for (i, m) in mons.iter().enumerate() {
            let o = l.box_off + i * STORED;
            b[o..o + STORED].copy_from_slice(m);
        }
        let len = l.boxes * SLOTS * STORED;
        let t = l.size - 0x200;
        let crc = if gen7(family) {
            crc16_invert(&b[l.box_off..l.box_off + len])
        } else {
            crc16_ccitt(&b[l.box_off..l.box_off + len])
        };
        put_u16le(&mut b, t + 0x14 + l.box_id * 8 + 6, crc);
        b
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::blank;
    use super::*;
    use crate::pokemon::formats::gen67::pk::{encrypt67, fixtures::make};
    use crate::pokemon::formats::{EditableSave, SlotRef};
    use crate::pokemon::model::NativeFormat;

    #[test]
    fn gen6_write_and_gen7_read_only() {
        for f in [SaveFamily::Gen6XY, SaveFamily::Gen6OmegaRubyAlphaSapphire] {
            let mut s = EditableSave::open(blank(f), f).unwrap();
            let mon = NativePokemon {
                format: NativeFormat::Pk6,
                bytes: encrypt67(&make(0x1234, 658, "GRENINJA")),
            };
            let slot = SlotRef::Box {
                box_index: 30,
                slot: 29,
            };
            s.write_slot(slot, Some(&mon)).unwrap();
            let re = EditableSave::open(s.bytes().to_vec(), f).unwrap();
            assert_eq!(re.read_slot(slot).unwrap(), Some(mon));
        }
        for f in [SaveFamily::Gen7SunMoon, SaveFamily::Gen7UltraSunUltraMoon] {
            let mut s = EditableSave::open(blank(f), f).unwrap();
            assert!(s.read_only_reason().is_some());
            let mon = NativePokemon {
                format: NativeFormat::Pk7,
                bytes: encrypt67(&make(1, 25, "PIKA")),
            };
            assert!(s
                .write_slot(
                    SlotRef::Box {
                        box_index: 0,
                        slot: 0
                    },
                    Some(&mon)
                )
                .is_err());
        }
        assert!(EditableSave::open(vec![0u8; 1000], SaveFamily::Gen6XY).is_err());
    }
}
