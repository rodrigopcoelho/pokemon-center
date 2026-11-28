//! PK6 / PK7 (232-byte stored form, 260-byte party form).
//!
//! Layout (decrypted), PKHeX `PK6.cs`/`PK7.cs`:
//! ```text
//! 00 encryption constant (crypt seed + shuffle)  04 sanity  06 checksum (Σu16 08..E8)
//! 08 species 0A item 0C TID 0E SID 10 EXP 14 ability 15 ability number 18 PID
//! 1C nature 1D fateful|gender<<1|form<<3 1E EVs×6 24 contest×6 2B Pokérus 30 ribbons
//! 40 nickname[26] 5A moves×4 62 PP×4 66 PP-ups×4 74 IV32 (bit30 egg, bit31 nicknamed)
//! B0 OT name[26] CA OT friendship D8 egg location DA met location DC ball
//! DD met level|OT gender<<7 DF version E3 language — party: EC level, F0.. stats
//! ```
//! Blocks of 56 bytes at 0x08 are shuffled by ((EC >> 13) & 31) % 24 and XOR-ed with
//! an LCRNG seeded by the encryption constant (party stats too).

use crate::error::{AppError, Result};
use crate::pokemon::data::data;
use crate::pokemon::formats::common::*;
use crate::pokemon::formats::gen45::pk::form_label;
use crate::pokemon::model::*;

pub const STORED: usize = 232;
pub const PARTY: usize = 260;

pub fn decrypt67(bytes: &[u8]) -> Vec<u8> {
    let mut d = bytes.to_vec();
    let ec = u32le(bytes, 0);
    lcrng_crypt(&mut d[8..STORED], ec);
    if d.len() > STORED {
        lcrng_crypt(&mut d[STORED..], ec);
    }
    unshuffle(&mut d[8..STORED], (ec >> 13) & 31, 56);
    d
}

pub fn encrypt67(dec: &[u8]) -> Vec<u8> {
    let mut d = dec.to_vec();
    let ec = u32le(dec, 0);
    shuffle(&mut d[8..STORED], (ec >> 13) & 31, 56);
    lcrng_crypt(&mut d[8..STORED], ec);
    if d.len() > STORED {
        lcrng_crypt(&mut d[STORED..], ec);
    }
    d
}

#[derive(Debug, Clone)]
pub struct Pk67 {
    pub format: NativeFormat,
    dec: Vec<u8>,
}

impl Pk67 {
    pub fn from_stored(bytes: &[u8], format: NativeFormat) -> Result<Self> {
        if bytes.len() < STORED {
            return Err(AppError::corrupt(format!(
                "{} data must be at least 232 bytes.",
                format.as_str()
            )));
        }
        Ok(Self {
            format,
            dec: decrypt67(bytes),
        })
    }

    /// Accept decrypted (PKHeX files) or encrypted input; return the stored form.
    pub fn normalize(bytes: &[u8], format: NativeFormat) -> Result<Vec<u8>> {
        if bytes.len() < STORED {
            return Err(AppError::invalid("Too short for a Gen VI/VII Pokémon."));
        }
        if sum16(&bytes[8..STORED]) == u16le(bytes, 6) && u16le(bytes, 8) != 0 {
            return Ok(encrypt67(&bytes[..STORED]));
        }
        let p = Self::from_stored(bytes, format)?;
        if !p.checksum_valid() {
            return Err(AppError::corrupt(
                "Checksum is invalid (corrupted or edited data).",
            ));
        }
        Ok(bytes[..STORED].to_vec())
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
    pub fn form(&self) -> u8 {
        self.dec[0x1D] >> 3
    }
    pub fn held_item(&self) -> u16 {
        u16le(&self.dec, 0x0A)
    }
    pub fn moves(&self) -> [u16; 4] {
        [0x5A, 0x5C, 0x5E, 0x60].map(|o| u16le(&self.dec, o))
    }

    pub fn to_canonical(&self) -> Pokemon {
        let d = data();
        let b = &self.dec;
        let gen = self.format.generation();
        let species = self.species();
        let pid = u32le(b, 0x18);
        let tid = u16le(b, 0x0C);
        let sid = u16le(b, 0x0E);
        let iv32 = u32le(b, 0x74);
        let is_egg = (iv32 >> 30) & 1 == 1;
        let exp = u32le(b, 0x10);
        let party = b.len() > STORED;
        let ability = b[0x14] as u16;
        let item = self.held_item();
        let version = b[0xDF];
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
                pp: b[0x62 + i],
                pp_ups: b[0x66 + i],
            })
            .collect();
        let ribbons = b[0x30..0x38].iter().map(|x| x.count_ones()).sum::<u32>();
        let origin_gen = version_generation(version);
        Pokemon {
            format: self.format,
            fingerprint: format!(
                "{}:{:08x}:{:08x}:{:08x}",
                self.format.as_str(),
                u32le(b, 0),
                pid,
                u32le(b, 0x0C)
            ),
            species,
            species_name: d.species_name(species),
            types: species_types(species),
            form: form_label(species, self.form()),
            nickname: if is_egg {
                "Egg".into()
            } else {
                utf16_string(&b[0x40..0x5A])
            },
            is_nicknamed: !is_egg && (iv32 >> 31) & 1 == 1,
            is_egg,
            level: if party {
                b[0xEC]
            } else {
                level_from_exp(species, exp)
            },
            exp,
            pid,
            tid,
            sid,
            ot_name: utf16_string(&b[0xB0..0xCA]),
            ot_gender: if b[0xDD] >> 7 == 1 {
                Gender::Female
            } else {
                Gender::Male
            },
            gender: stored_gender((b[0x1D] >> 1) & 3),
            shiny: (tid ^ sid ^ (pid >> 16) as u16 ^ (pid & 0xFFFF) as u16) < 16,
            nature: d.nature_name(b[0x1C]),
            ability: d.ability_name(ability),
            ability_id: ability,
            ability_slot: b[0x15] & 7,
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
                hp: b[0x1E] as u16,
                atk: b[0x1F] as u16,
                def: b[0x20] as u16,
                spe: b[0x21] as u16,
                spa: b[0x22] as u16,
                spd: b[0x23] as u16,
            },
            contest: ContestStats {
                cool: b[0x24],
                beauty: b[0x25],
                cute: b[0x26],
                smart: b[0x27],
                tough: b[0x28],
                sheen: b[0x29],
            },
            stats: party.then(|| Stats {
                hp: u16le(b, 0xF2),
                atk: u16le(b, 0xF4),
                def: u16le(b, 0xF6),
                spe: u16le(b, 0xF8),
                spa: u16le(b, 0xFA),
                spd: u16le(b, 0xFC),
            }),
            friendship: b[0xCA],
            pokerus: b[0x2B],
            met_location: d.location_name(
                if origin_gen >= 6 { origin_gen } else { gen },
                u16le(b, 0xDA),
            ),
            met_level: b[0xDD] & 0x7F,
            ball: ball_name(b[0xDC]),
            origin_game: version_name(version).to_string(),
            origin_game_id: version,
            origin_generation: origin_gen.max(1),
            language: language_name(b[0xE3]).to_string(),
            markings: b[0x2A],
            ribbons: if ribbons > 0 {
                vec![format!(
                    "{ribbons} ribbon{}",
                    if ribbons > 1 { "s" } else { "" }
                )]
            } else {
                vec![]
            },
            fateful_encounter: b[0x1D] & 1 == 1,
            checksum_valid: self.checksum_valid(),
        }
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;

    pub fn make(ec: u32, species: u16, nick: &str) -> Vec<u8> {
        let mut b = vec![0u8; STORED];
        put_u32le(&mut b, 0, ec);
        put_u16le(&mut b, 0x08, species);
        put_u16le(&mut b, 0x0C, 11111);
        put_u16le(&mut b, 0x0E, 22222);
        put_u32le(&mut b, 0x10, 5000);
        b[0x14] = 65;
        put_u32le(&mut b, 0x18, ec ^ 0x5555);
        put_u16le(&mut b, 0x5A, 33);
        b[0x62] = 35;
        b[0xDF] = 24;
        b[0xE3] = 2;
        for (i, u) in nick
            .encode_utf16()
            .chain(std::iter::once(0))
            .enumerate()
            .take(13)
        {
            put_u16le(&mut b, 0x40 + i * 2, u);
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
    fn roundtrip() {
        for ec in [0u32, 0xCAFE_F00D, 0xFFFF_FFFF] {
            let dec = make(ec, 658, "NINJA");
            let enc = encrypt67(&dec);
            let p = Pk67::from_stored(&enc, NativeFormat::Pk6).unwrap();
            assert!(p.checksum_valid());
            assert_eq!(p.to_canonical().nickname, "NINJA");
            assert_eq!(Pk67::normalize(&dec, NativeFormat::Pk6).unwrap(), enc);
        }
        assert!(
            Pk67::from_stored(&encrypt67(&[0u8; STORED]), NativeFormat::Pk7)
                .unwrap()
                .is_empty()
        );
    }
}
