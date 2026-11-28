//! PK4 / PK5 (136-byte stored form, 236/220-byte party form).
//!
//! Layout (decrypted), PKHeX `PK4.cs`/`PK5.cs`:
//! ```text
//! 00 PID  04 sanity  06 checksum (Σu16 of 08..88; also the crypt seed)
//! 08 species 0A item 0C TID 0E SID 10 EXP 14 friendship 15 ability 16 markings 17 language
//! 18 EVs×6 (HP Atk Def Spe SpA SpD) 1E contest×6 24 ribbons
//! 28 moves×4 30 PP×4 34 PP-ups×4 38 IV32 (bit30 egg, bit31 nicknamed) 3C ribbons
//! 40 fateful|gender<<1|form<<3  41 nature (PK5) / shiny leaf (PK4)  42 hidden ability (PK5)
//! 44/46 egg/met location (Pt/HGSS)  48 nickname[22]  5F version  60 ribbons
//! 68 OT name[16]  78 dates  7E egg location  80 met location  82 Pokérus  83 ball
//! 84 met level|OT gender<<7  86 HGSS ball  — party: 8C level, 90.. stats
//! ```
//! Blocks of 32 bytes at 0x08 are shuffled by ((PID >> 13) & 31) % 24 and XOR-ed
//! with an LCRNG seeded by the checksum; party stats use the PID as seed.

use crate::error::{AppError, Result};
use crate::pokemon::data::data;
use crate::pokemon::formats::common::*;
use crate::pokemon::model::*;

use super::text::decode_gen4;

pub const STORED: usize = 136;

pub fn decrypt45(bytes: &[u8]) -> Vec<u8> {
    let mut d = bytes.to_vec();
    let pid = u32le(bytes, 0);
    let chk = u16le(bytes, 6) as u32;
    lcrng_crypt(&mut d[8..STORED], chk);
    if d.len() > STORED {
        lcrng_crypt(&mut d[STORED..], pid);
    }
    unshuffle(&mut d[8..STORED], (pid >> 13) & 31, 32);
    d
}

pub fn encrypt45(dec: &[u8]) -> Vec<u8> {
    let mut d = dec.to_vec();
    let pid = u32le(dec, 0);
    let chk = u16le(dec, 6) as u32;
    shuffle(&mut d[8..STORED], (pid >> 13) & 31, 32);
    lcrng_crypt(&mut d[8..STORED], chk);
    if d.len() > STORED {
        lcrng_crypt(&mut d[STORED..], pid);
    }
    d
}

/// A decoded PK4/PK5. `stored` keeps the exact encrypted 136 bytes.
#[derive(Debug, Clone)]
pub struct Pk45 {
    pub format: NativeFormat,
    stored: Vec<u8>,
    dec: Vec<u8>,
}

impl Pk45 {
    pub fn from_stored(bytes: &[u8], format: NativeFormat) -> Result<Self> {
        if bytes.len() < STORED {
            return Err(AppError::corrupt(format!(
                "{} data must be at least 136 bytes.",
                format.as_str()
            )));
        }
        let dec = decrypt45(bytes);
        Ok(Self {
            format,
            stored: bytes[..STORED].to_vec(),
            dec,
        })
    }

    /// Accept decrypted (PKHeX files) or encrypted input; return the stored form.
    pub fn normalize(bytes: &[u8], format: NativeFormat) -> Result<Vec<u8>> {
        if bytes.len() < STORED {
            return Err(AppError::invalid("Too short for a Gen IV/V Pokémon."));
        }
        if sum16(&bytes[8..STORED]) == u16le(bytes, 6) && u16le(bytes, 8) != 0 {
            return Ok(encrypt45(&bytes[..STORED]));
        }
        let p = Self::from_stored(bytes, format)?;
        if !p.checksum_valid() {
            return Err(AppError::corrupt(
                "Checksum is invalid (corrupted or edited data).",
            ));
        }
        Ok(bytes[..STORED].to_vec())
    }

    pub fn stored(&self) -> &[u8] {
        &self.stored
    }
    pub fn decrypted(&self) -> &[u8] {
        &self.dec
    }
    pub fn species(&self) -> u16 {
        u16le(&self.dec, 0x08)
    }
    pub fn is_empty(&self) -> bool {
        self.species() == 0
    }
    pub fn checksum_valid(&self) -> bool {
        sum16(&self.dec[8..STORED]) == u16le(&self.dec, 6)
    }
    pub fn moves(&self) -> [u16; 4] {
        [0x28, 0x2A, 0x2C, 0x2E].map(|o| u16le(&self.dec, o))
    }
    pub fn held_item(&self) -> u16 {
        u16le(&self.dec, 0x0A)
    }
    pub fn form(&self) -> u8 {
        self.dec[0x40] >> 3
    }

    pub fn to_canonical(&self) -> Pokemon {
        let d = data();
        let b = &self.dec;
        let gen = self.format.generation();
        let species = self.species();
        let pid = u32le(b, 0);
        let tid = u16le(b, 0x0C);
        let sid = u16le(b, 0x0E);
        let iv32 = u32le(b, 0x38);
        let is_egg = (iv32 >> 30) & 1 == 1;
        let (nick, ot) = if gen == 4 {
            (decode_gen4(&b[0x48..0x5E]), decode_gen4(&b[0x68..0x78]))
        } else {
            (utf16_string(&b[0x48..0x5E]), utf16_string(&b[0x68..0x78]))
        };
        let species_name = d.species_name(species);
        let exp = u32le(b, 0x10);
        let party = b.len() > STORED;
        let nature = if gen == 5 { b[0x41] } else { (pid % 25) as u8 };
        let ability = b[0x15] as u16;
        let met = if gen == 4 && u16le(b, 0x46) != 0 {
            u16le(b, 0x46)
        } else {
            u16le(b, 0x80)
        };
        let ball = if gen == 4 && b[0x86] != 0 {
            b[0x86]
        } else {
            b[0x83]
        };
        let item = self.held_item();
        let form = self.form();
        let pp_ups = [b[0x34], b[0x35], b[0x36], b[0x37]];
        let moves = self
            .moves()
            .iter()
            .enumerate()
            .filter(|(_, &m)| m != 0)
            .map(|(i, &m)| MoveSlot {
                id: m,
                name: d.move_name(m),
                move_type: d
                    .moves
                    .get(&m)
                    .map(|x| x.move_type.clone())
                    .unwrap_or_default(),
                pp: b[0x30 + i],
                pp_ups: pp_ups[i],
            })
            .collect();
        let ribbons = (u32le(b, 0x24) & 0x0FFF_FFFF).count_ones()
            + u32le(b, 0x3C).count_ones()
            + (u32le(b, 0x60) & 0x000F_FFFF).count_ones();
        let version = b[0x5F];
        Pokemon {
            format: self.format,
            fingerprint: format!(
                "{}:{:08x}:{:08x}",
                self.format.as_str(),
                pid,
                u32le(b, 0x0C)
            ),
            species,
            species_name: species_name.clone(),
            types: species_types(species),
            form: form_label(species, form),
            nickname: if is_egg { "Egg".into() } else { nick },
            is_nicknamed: !is_egg && (iv32 >> 31) & 1 == 1,
            is_egg,
            level: if party {
                b[0x8C]
            } else {
                level_from_exp(species, exp)
            },
            exp,
            pid,
            tid,
            sid,
            ot_name: ot,
            ot_gender: if b[0x84] >> 7 == 1 {
                Gender::Female
            } else {
                Gender::Male
            },
            gender: stored_gender((b[0x40] >> 1) & 3),
            shiny: (tid ^ sid ^ (pid >> 16) as u16 ^ (pid & 0xFFFF) as u16) < 8,
            nature: d.nature_name(nature),
            ability: d.ability_name(ability),
            ability_id: ability,
            ability_slot: if gen == 5 && b[0x42] & 1 == 1 {
                2
            } else {
                (pid & 1) as u8
            },
            held_item: (item != 0).then(|| Item {
                id: item,
                name: d.item_name(gen, item),
            }),
            moves,
            ivs: Stats {
                hp: (iv32 & 31) as u16,
                atk: ((iv32 >> 5) & 31) as u16,
                def: ((iv32 >> 10) & 31) as u16,
                spe: ((iv32 >> 15) & 31) as u16,
                spa: ((iv32 >> 20) & 31) as u16,
                spd: ((iv32 >> 25) & 31) as u16,
            },
            evs: Stats {
                hp: b[0x18] as u16,
                atk: b[0x19] as u16,
                def: b[0x1A] as u16,
                spe: b[0x1B] as u16,
                spa: b[0x1C] as u16,
                spd: b[0x1D] as u16,
            },
            contest: ContestStats {
                cool: b[0x1E],
                beauty: b[0x1F],
                cute: b[0x20],
                smart: b[0x21],
                tough: b[0x22],
                sheen: b[0x23],
            },
            stats: party.then(|| Stats {
                hp: u16le(b, 0x90),
                atk: u16le(b, 0x92),
                def: u16le(b, 0x94),
                spe: u16le(b, 0x96),
                spa: u16le(b, 0x98),
                spd: u16le(b, 0x9A),
            }),
            friendship: b[0x14],
            pokerus: b[0x82],
            met_location: d.location_name(gen, met),
            met_level: b[0x84] & 0x7F,
            ball: ball_name(ball),
            origin_game: version_name(version).to_string(),
            origin_game_id: version,
            origin_generation: version_generation(version).max(1),
            language: language_name(b[0x17]).to_string(),
            markings: b[0x16],
            ribbons: if ribbons > 0 {
                vec![format!(
                    "{ribbons} ribbon{}",
                    if ribbons > 1 { "s" } else { "" }
                )]
            } else {
                vec![]
            },
            fateful_encounter: b[0x40] & 1 == 1,
            checksum_valid: self.checksum_valid(),
        }
    }
}

pub fn form_label(species: u16, form: u8) -> Option<String> {
    if species == 201 {
        return Some(match form {
            0..=25 => ((b'A' + form) as char).to_string(),
            26 => "!".into(),
            _ => "?".into(),
        });
    }
    (form != 0).then(|| format!("Form {form}"))
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;

    /// A decrypted PK5 (UTF-16 strings) or PK4 (Gen IV strings left blank).
    pub fn make(gen: u8, pid: u32, species: u16, nick: &str) -> Vec<u8> {
        let mut b = vec![0u8; STORED];
        put_u32le(&mut b, 0, pid);
        put_u16le(&mut b, 0x08, species);
        put_u16le(&mut b, 0x0C, 12345);
        put_u16le(&mut b, 0x0E, 54321);
        put_u32le(&mut b, 0x10, 1000);
        b[0x15] = 9;
        b[0x17] = 2;
        put_u16le(&mut b, 0x28, 33);
        b[0x30] = 35;
        b[0x5F] = if gen == 5 { 21 } else { 12 };
        if gen == 5 {
            for (i, u) in nick
                .encode_utf16()
                .chain(std::iter::once(0xFFFF))
                .enumerate()
                .take(11)
            {
                put_u16le(&mut b, 0x48 + i * 2, u);
            }
        }
        let c = sum16(&b[8..STORED]);
        put_u16le(&mut b, 6, c);
        b
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::make;
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        for pid in [0u32, 0x1234_5678, 0xFFFF_FFFF, 0x0002_E000] {
            let dec = make(5, pid, 494, "VICTINI");
            let enc = encrypt45(&dec);
            assert_ne!(enc, dec);
            let p = Pk45::from_stored(&enc, NativeFormat::Pk5).unwrap();
            assert!(p.checksum_valid());
            let c = p.to_canonical();
            assert_eq!(c.species, 494);
            assert_eq!(c.nickname, "VICTINI");
            assert_eq!(Pk45::normalize(&dec, NativeFormat::Pk5).unwrap(), enc);
            assert_eq!(Pk45::normalize(&enc, NativeFormat::Pk5).unwrap(), enc);
        }
    }

    #[test]
    fn blank_slot_is_empty() {
        let blank = encrypt45(&[0u8; STORED]);
        assert!(Pk45::from_stored(&blank, NativeFormat::Pk4)
            .unwrap()
            .is_empty());
    }
}
