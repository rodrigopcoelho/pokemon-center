//! Gen I / Gen II Pokémon ("PK1"/"PK2").
//!
//! Stored form used throughout Pokémon Center (a single PC list entry):
//! * PK1 (56 bytes): `[species index][33-byte struct][11-byte OT][11-byte nickname]`
//! * PK2 (55 bytes): `[list species (0xFD = egg)][32-byte struct][11-byte OT][11-byte nickname]`
//!
//! Struct layouts (big-endian words), see PKHeX `PK1.cs`/`PK2.cs` and pret:
//! PK1: 00 species, 01 HP, 03 box level, 04 status, 05/06 types, 07 catch rate,
//!      08 moves×4, 0C OT ID, 0E EXP(24), 11 stat exp×5, 1B DVs, 1D PP×4.
//!      Party adds 21 level, 22 max HP, 24 Atk, 26 Def, 28 Spe, 2A Spc.
//! PK2: 00 species, 01 item, 02 moves×4, 06 OT ID, 08 EXP(24), 0B stat exp×5,
//!      15 DVs, 17 PP×4, 1B friendship, 1C Pokérus, 1D caught data, 1F level.
//!      Party adds 20 status, 22 HP, 24 max HP, 26 Atk, 28 Def, 2A Spe, 2C SpA, 2E SpD.

use crate::error::{AppError, Result};
use crate::pokemon::data::data;
use crate::pokemon::formats::common::{species_types, u16be};
use crate::pokemon::model::*;

use super::text::{decode, decode_gen1};

pub const PK1_SIZE: usize = 56;
pub const PK2_SIZE: usize = 55;
pub const STRUCT1: usize = 33;
pub const STRUCT2: usize = 32;
pub const NAME_LEN: usize = 11;
pub const EGG_MARKER: u8 = 0xFD;

fn exp24(b: &[u8], o: usize) -> u32 {
    ((b[o] as u32) << 16) | ((b[o + 1] as u32) << 8) | b[o + 2] as u32
}

/// DV-derived individual values (0–15), HP derived from the parity bits.
fn dvs(dv: u16) -> Stats {
    let atk = dv >> 12;
    let def = (dv >> 8) & 0xF;
    let spe = (dv >> 4) & 0xF;
    let spc = dv & 0xF;
    let hp = ((atk & 1) << 3) | ((def & 1) << 2) | ((spe & 1) << 1) | (spc & 1);
    Stats {
        hp,
        atk,
        def,
        spa: spc,
        spd: spc,
        spe,
    }
}

/// Gen II shininess (also how Gen I Pokémon appear once traded forward).
fn dv_shiny(dv: u16) -> bool {
    let atk = dv >> 12;
    let def = (dv >> 8) & 0xF;
    let spe = (dv >> 4) & 0xF;
    let spc = dv & 0xF;
    def == 10 && spe == 10 && spc == 10 && matches!(atk, 2 | 3 | 6 | 7 | 10 | 11 | 14 | 15)
}

/// Gen II gender from the Attack DV and the species' ratio.
fn dv_gender(species: u16, dv: u16) -> Gender {
    let rate = data().species(species).map(|s| s.gender_rate).unwrap_or(-1);
    let atk = dv >> 12;
    let threshold = match rate {
        -1 => return Gender::Genderless,
        0 => return Gender::Male,
        8 => return Gender::Female,
        1 => 1,
        2 => 3,
        4 => 7,
        6 => 11,
        _ => 7,
    };
    if atk <= threshold {
        Gender::Female
    } else {
        Gender::Male
    }
}

fn unown_letter(dv: u16) -> String {
    let atk = (dv >> 12) & 0xF;
    let def = (dv >> 8) & 0xF;
    let spe = (dv >> 4) & 0xF;
    let spc = dv & 0xF;
    let v = ((atk & 6) << 5) | ((def & 6) << 3) | ((spe & 6) << 1) | ((spc & 6) >> 1);
    ((b'A' + (v / 10).min(25) as u8) as char).to_string()
}

fn name_fingerprint(raw: &[u8]) -> String {
    raw.iter()
        .take_while(|&&b| b != 0x50)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn moves(d: &crate::pokemon::data::PokeData, ids: &[u8], pp: &[u8]) -> Vec<MoveSlot> {
    ids.iter()
        .zip(pp)
        .filter(|(&m, _)| m != 0)
        .map(|(&m, &p)| MoveSlot {
            id: m as u16,
            name: d.move_name(m as u16),
            move_type: d
                .moves
                .get(&(m as u16))
                .map(|x| x.move_type.clone())
                .unwrap_or_default(),
            pp: p & 0x3F,
            pp_ups: p >> 6,
        })
        .collect()
}

fn stat_exp(b: &[u8], o: usize) -> Stats {
    let spc = u16be(b, o + 8);
    Stats {
        hp: u16be(b, o),
        atk: u16be(b, o + 2),
        def: u16be(b, o + 4),
        spe: u16be(b, o + 6),
        spa: spc,
        spd: spc,
    }
}

/// Decode a PK1 stored entry; `party_tail` holds the 11 party-only bytes when known.
pub fn decode_pk1(bytes: &[u8], party_tail: Option<&[u8]>) -> Result<Pokemon> {
    if bytes.len() != PK1_SIZE {
        return Err(AppError::corrupt("PK1 entry must be 56 bytes."));
    }
    let d = data();
    let s = &bytes[1..1 + STRUCT1];
    let ot = &bytes[1 + STRUCT1..1 + STRUCT1 + NAME_LEN];
    let nick = &bytes[1 + STRUCT1 + NAME_LEN..];
    let species = d.gen1_to_national(s[0]);
    let species_name = d.species_name(species);
    let dv = u16be(s, 0x1B);
    let tid = u16be(s, 0x0C);
    let nickname = decode_gen1(nick);
    let stats = party_tail.map(|t| {
        let spc = u16be(t, 9);
        Stats {
            hp: u16be(t, 1),
            atk: u16be(t, 3),
            def: u16be(t, 5),
            spe: u16be(t, 7),
            spa: spc,
            spd: spc,
        }
    });
    Ok(Pokemon {
        format: NativeFormat::Pk1,
        fingerprint: format!("pk1:{tid:05}:{dv:04x}:{}", name_fingerprint(ot)),
        species,
        types: species_types(species),
        is_nicknamed: !nickname.eq_ignore_ascii_case(&species_name),
        species_name,
        nickname,
        level: party_tail.map(|t| t[0]).unwrap_or(s[0x03]).max(1),
        exp: exp24(s, 0x0E),
        tid,
        ot_name: decode_gen1(ot),
        ot_gender: Gender::Male,
        gender: dv_gender(species, dv),
        shiny: dv_shiny(dv),
        nature: "—".into(),
        ability: "—".into(),
        moves: moves(d, &s[0x08..0x0C], &s[0x1D..0x21]),
        ivs: dvs(dv),
        evs: stat_exp(s, 0x11),
        stats,
        met_location: "—".into(),
        ball: "—".into(),
        origin_game: "Red / Blue / Yellow".into(),
        origin_generation: 1,
        language: "English".into(),
        checksum_valid: species != 0,
        ..Default::default()
    })
}

/// Decode a PK2 stored entry; `party_tail` holds the 16 party-only bytes when known.
pub fn decode_pk2(bytes: &[u8], party_tail: Option<&[u8]>) -> Result<Pokemon> {
    if bytes.len() != PK2_SIZE {
        return Err(AppError::corrupt("PK2 entry must be 55 bytes."));
    }
    let d = data();
    let is_egg = bytes[0] == EGG_MARKER;
    let s = &bytes[1..1 + STRUCT2];
    let ot = &bytes[1 + STRUCT2..1 + STRUCT2 + NAME_LEN];
    let nick = &bytes[1 + STRUCT2 + NAME_LEN..];
    let species = s[0] as u16;
    let species_name = d.species_name(species);
    let dv = u16be(s, 0x15);
    let tid = u16be(s, 0x06);
    let caught = u16be(s, 0x1D);
    let item = s[1] as u16;
    let nickname = if is_egg {
        "Egg".to_string()
    } else {
        decode(nick)
    };
    let stats = party_tail.map(|t| Stats {
        hp: u16be(t, 4),
        atk: u16be(t, 6),
        def: u16be(t, 8),
        spe: u16be(t, 10),
        spa: u16be(t, 12),
        spd: u16be(t, 14),
    });
    let has_caught = caught != 0;
    Ok(Pokemon {
        format: NativeFormat::Pk2,
        fingerprint: format!("pk2:{tid:05}:{dv:04x}:{}", name_fingerprint(ot)),
        species,
        types: species_types(species),
        form: (species == 201).then(|| unown_letter(dv)),
        is_nicknamed: !is_egg && !nickname.eq_ignore_ascii_case(&species_name),
        species_name,
        nickname,
        is_egg,
        level: s[0x1F].max(1),
        exp: exp24(s, 0x08),
        tid,
        ot_name: decode(ot),
        ot_gender: if has_caught && (caught >> 7) & 1 == 1 {
            Gender::Female
        } else {
            Gender::Male
        },
        gender: dv_gender(species, dv),
        shiny: dv_shiny(dv),
        nature: "—".into(),
        ability: "—".into(),
        held_item: (item != 0).then(|| Item {
            id: item,
            name: d.item_name(2, item),
        }),
        moves: moves(d, &s[0x02..0x06], &s[0x17..0x1B]),
        ivs: dvs(dv),
        evs: stat_exp(s, 0x0B),
        stats,
        friendship: s[0x1B],
        pokerus: s[0x1C],
        met_location: if has_caught {
            d.location_name(2, caught & 0x7F)
        } else {
            "—".into()
        },
        met_level: if has_caught {
            ((caught >> 8) & 0x3F) as u8
        } else {
            0
        },
        ball: "—".into(),
        origin_game: if has_caught {
            "Crystal".into()
        } else {
            "Gold / Silver / Crystal".into()
        },
        origin_generation: 2,
        language: "English".into(),
        checksum_valid: species != 0 && species <= 251,
        ..Default::default()
    })
}

/// Convert a PKHeX `.pk1`/`.pk2` list file (international, party form) to our stored entry.
pub fn from_pkhex_list(bytes: &[u8], format: NativeFormat) -> Result<Vec<u8>> {
    let (party, stored) = match format {
        NativeFormat::Pk1 => (44, STRUCT1),
        NativeFormat::Pk2 => (48, STRUCT2),
        _ => return Err(AppError::invalid("Not a Gen I/II format")),
    };
    let expected = 3 + party + 2 * NAME_LEN;
    if bytes.len() != expected || bytes[0] != 1 {
        return Err(AppError::invalid(format!(
            "Expected a {expected}-byte international {} file (Japanese files are not supported yet).",
            format.as_str()
        )));
    }
    let mut out = vec![bytes[1]];
    out.extend_from_slice(&bytes[3..3 + stored]);
    out.extend_from_slice(&bytes[3 + party..3 + party + 2 * NAME_LEN]);
    Ok(out)
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::gen12::text::encode;

    pub fn pk1(species_national: u16, dv: u16, tid: u16, nick: &str, ot: &str) -> Vec<u8> {
        let idx = data().national_to_gen1(species_national);
        let mut s = vec![0u8; STRUCT1];
        s[0] = idx;
        s[0x03] = 12;
        s[0x08] = 33;
        s[0x0C..0x0E].copy_from_slice(&tid.to_be_bytes());
        s[0x0F] = 0x07;
        s[0x10] = 0xD0;
        s[0x1B..0x1D].copy_from_slice(&dv.to_be_bytes());
        s[0x1D] = 35;
        let mut out = vec![idx];
        out.extend(s);
        out.extend(encode(ot, NAME_LEN));
        out.extend(encode(nick, NAME_LEN));
        out
    }

    pub fn pk2(species: u16, dv: u16, tid: u16, nick: &str, ot: &str, egg: bool) -> Vec<u8> {
        let mut s = vec![0u8; STRUCT2];
        s[0] = species as u8;
        s[0x02] = 33;
        s[0x06..0x08].copy_from_slice(&tid.to_be_bytes());
        s[0x15..0x17].copy_from_slice(&dv.to_be_bytes());
        s[0x17] = 35;
        s[0x1F] = 9;
        let mut out = vec![if egg { EGG_MARKER } else { species as u8 }];
        out.extend(s);
        out.extend(encode(ot, NAME_LEN));
        out.extend(encode(nick, NAME_LEN));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn decodes_pk1_and_pk2() {
        let p = decode_pk1(&pk1(6, 0xAAAA, 4242, "CHARIZARD", "RED"), None).unwrap();
        assert_eq!(p.species, 6);
        assert_eq!(p.ot_name, "RED");
        assert!(p.shiny, "DVs 10/10/10/10 are shiny under Gen II rules");
        assert_eq!(p.moves[0].name, "Tackle");
        let p = decode_pk2(&pk2(25, 0x1234, 1, "PIKA", "GOLD", false), None).unwrap();
        assert_eq!(p.species_name, "Pikachu");
        assert!(p.is_nicknamed);
        assert!(
            decode_pk2(&pk2(25, 0, 1, "", "GOLD", true), None)
                .unwrap()
                .is_egg
        );
    }
}
