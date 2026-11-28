//! Primitives shared by several generations: byte access, checksums, the
//! Gen IV–VII block shuffle + LCRNG stream cipher, UTF-16 strings and labels.

use std::sync::OnceLock;

use crate::pokemon::data::data;
use crate::pokemon::model::Gender;

#[inline]
pub fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
#[inline]
pub fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
#[inline]
pub fn u16be(b: &[u8], o: usize) -> u16 {
    u16::from_be_bytes([b[o], b[o + 1]])
}
#[inline]
pub fn put_u16le(b: &mut [u8], o: usize, v: u16) {
    b[o..o + 2].copy_from_slice(&v.to_le_bytes());
}
#[inline]
pub fn put_u32le(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// CRC-16/CCITT-FALSE (poly 0x1021, init 0xFFFF). Gen IV, V and VI blocks.
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut top: u8 = 0xFF;
    let mut bot: u8 = 0xFF;
    for &b in data {
        let mut x = b ^ top;
        x ^= x >> 4;
        top = bot ^ (x >> 3) ^ (x << 4);
        bot = x ^ (x << 5);
    }
    ((top as u16) << 8) | bot as u16
}

fn crc16_table() -> &'static [u16; 256] {
    static T: OnceLock<[u16; 256]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0u16; 256];
        for (i, e) in t.iter_mut().enumerate() {
            let mut c = i as u16;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    (c >> 1) ^ 0xA001
                } else {
                    c >> 1
                };
            }
            *e = c;
        }
        t
    })
}

/// Reflected CRC-16 (poly 0xA001) with init 0xFFFF and final inversion. Gen VII blocks.
pub fn crc16_invert(data: &[u8]) -> u16 {
    let t = crc16_table();
    let mut chk: u16 = 0xFFFF;
    for &b in data {
        chk = t[((b as u16 ^ chk) & 0xFF) as usize] ^ (chk >> 8);
    }
    !chk
}

/// Sum of little-endian u16 words (PK4–PK7 checksum).
pub fn sum16(data: &[u8]) -> u16 {
    data.chunks_exact(2).fold(0u16, |a, c| {
        a.wrapping_add(u16::from_le_bytes([c[0], c[1]]))
    })
}

/// XOR a buffer with the Gen IV–VII LCRNG keystream.
pub fn lcrng_crypt(data: &mut [u8], mut seed: u32) {
    for w in data.chunks_exact_mut(2) {
        seed = seed.wrapping_mul(0x41C6_4E6D).wrapping_add(0x6073);
        let x = (seed >> 16) as u16;
        let v = u16::from_le_bytes([w[0], w[1]]) ^ x;
        w.copy_from_slice(&v.to_le_bytes());
    }
}

/// For each shuffle value, the encrypted position of decrypted blocks A, B, C, D.
const BLOCK_POSITION: [u8; 96] = [
    0, 1, 2, 3, 0, 1, 3, 2, 0, 2, 1, 3, 0, 3, 1, 2, 0, 2, 3, 1, 0, 3, 2, 1, //
    1, 0, 2, 3, 1, 0, 3, 2, 2, 0, 1, 3, 3, 0, 1, 2, 2, 0, 3, 1, 3, 0, 2, 1, //
    1, 2, 0, 3, 1, 3, 0, 2, 2, 1, 0, 3, 3, 1, 0, 2, 2, 3, 0, 1, 3, 2, 0, 1, //
    1, 2, 3, 0, 1, 3, 2, 0, 2, 1, 3, 0, 3, 1, 2, 0, 2, 3, 1, 0, 3, 2, 1, 0, //
];

fn positions(sv: u32) -> &'static [u8] {
    let sv = (sv % 24) as usize;
    &BLOCK_POSITION[sv * 4..sv * 4 + 4]
}

/// Reorder 4 equally-sized blocks from stored (shuffled) order to A,B,C,D order.
pub fn unshuffle(data: &mut [u8], sv: u32, block: usize) {
    let src = data.to_vec();
    for (i, &p) in positions(sv).iter().enumerate() {
        let p = p as usize;
        data[i * block..(i + 1) * block].copy_from_slice(&src[p * block..(p + 1) * block]);
    }
}

/// Inverse of [`unshuffle`].
pub fn shuffle(data: &mut [u8], sv: u32, block: usize) {
    let src = data.to_vec();
    for (i, &p) in positions(sv).iter().enumerate() {
        let p = p as usize;
        data[p * block..(p + 1) * block].copy_from_slice(&src[i * block..(i + 1) * block]);
    }
}

/// Decode a UTF-16LE game string (Gen V+), stopping at 0x0000 or 0xFFFF.
pub fn utf16_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0 && u != 0xFFFF)
        .map(|u| match u {
            // Gen VI/VII private-use gender glyphs.
            0xE08E => '♂' as u16,
            0xE08F => '♀' as u16,
            _ => u,
        })
        .collect();
    String::from_utf16_lossy(&units).trim_end().to_string()
}

pub fn ball_name(id: u8) -> String {
    const BALLS: [&str; 27] = [
        "—",
        "Master Ball",
        "Ultra Ball",
        "Great Ball",
        "Poké Ball",
        "Safari Ball",
        "Net Ball",
        "Dive Ball",
        "Nest Ball",
        "Repeat Ball",
        "Timer Ball",
        "Luxury Ball",
        "Premier Ball",
        "Dusk Ball",
        "Heal Ball",
        "Quick Ball",
        "Cherish Ball",
        "Fast Ball",
        "Level Ball",
        "Lure Ball",
        "Heavy Ball",
        "Love Ball",
        "Friend Ball",
        "Moon Ball",
        "Sport Ball",
        "Dream Ball",
        "Beast Ball",
    ];
    BALLS
        .get(id as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("Ball #{id}"))
}

/// Game-of-origin names for the version IDs used from Gen III onward.
pub fn version_name(id: u8) -> &'static str {
    match id {
        1 => "Sapphire",
        2 => "Ruby",
        3 => "Emerald",
        4 => "FireRed",
        5 => "LeafGreen",
        7 => "HeartGold",
        8 => "SoulSilver",
        10 => "Diamond",
        11 => "Pearl",
        12 => "Platinum",
        15 => "Colosseum / XD",
        20 => "White",
        21 => "Black",
        22 => "White 2",
        23 => "Black 2",
        24 => "X",
        25 => "Y",
        26 => "Alpha Sapphire",
        27 => "Omega Ruby",
        30 => "Sun",
        31 => "Moon",
        32 => "Ultra Sun",
        33 => "Ultra Moon",
        34 => "Pokémon GO",
        35 => "Red (Virtual Console)",
        36 => "Green (Virtual Console)",
        37 => "Blue (Virtual Console)",
        38 => "Yellow (Virtual Console)",
        39 => "Gold (Virtual Console)",
        40 => "Silver (Virtual Console)",
        41 => "Crystal (Virtual Console)",
        _ => "Unknown",
    }
}

/// Generation a version ID belongs to.
pub fn version_generation(id: u8) -> u8 {
    match id {
        1..=5 | 15 => 3,
        7 | 8 | 10..=12 => 4,
        20..=23 => 5,
        24..=27 => 6,
        30..=33 => 7,
        35..=38 => 1,
        39..=41 => 2,
        _ => 0,
    }
}

pub fn language_name(id: u8) -> &'static str {
    match id {
        1 => "Japanese",
        2 => "English",
        3 => "French",
        4 => "Italian",
        5 => "German",
        7 => "Spanish",
        8 => "Korean",
        9 => "Chinese (Simplified)",
        10 => "Chinese (Traditional)",
        _ => "Unknown",
    }
}

/// Gender stored as 0 = male, 1 = female, 2 = genderless (Gen IV+).
pub fn stored_gender(v: u8) -> Gender {
    match v {
        0 => Gender::Male,
        1 => Gender::Female,
        _ => Gender::Genderless,
    }
}

/// Gen III–V style gender from the PID's low byte and the species' ratio.
pub fn gender_from_pid(species: u16, pid: u32) -> Gender {
    let rate = data().species(species).map(|s| s.gender_rate).unwrap_or(-1);
    let threshold: i32 = match rate {
        -1 => return Gender::Genderless,
        0 => return Gender::Male,
        8 => return Gender::Female,
        1 => 31,
        2 => 63,
        4 => 127,
        6 => 191,
        7 => 225,
        r => (r as i32) * 32 - 1,
    };
    if ((pid & 0xFF) as i32) < threshold {
        Gender::Female
    } else {
        Gender::Male
    }
}

pub fn species_types(species: u16) -> Vec<String> {
    data()
        .species(species)
        .map(|s| s.types.clone())
        .unwrap_or_default()
}

pub fn level_from_exp(species: u16, exp: u32) -> u8 {
    let d = data();
    d.species(species)
        .map(|s| d.level_for_exp(s.growth_rate, exp))
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crcs_match_reference_vectors() {
        // CRC-16/CCITT-FALSE("123456789") = 0x29B1
        assert_eq!(crc16_ccitt(b"123456789"), 0x29B1);
        // CRC-16/ARC with init 0xFFFF ("MODBUS") = 0x4B37; inverted = 0xB4C8
        assert_eq!(crc16_invert(b"123456789"), !0x4B37u16);
    }

    #[test]
    fn shuffle_roundtrip_all_orders() {
        for sv in 0..32 {
            let orig: Vec<u8> = (0..128u8).collect();
            let mut d = orig.clone();
            shuffle(&mut d, sv, 32);
            unshuffle(&mut d, sv, 32);
            assert_eq!(d, orig);
        }
    }

    #[test]
    fn lcrng_is_an_involution() {
        let orig: Vec<u8> = (0..128u8).collect();
        let mut d = orig.clone();
        lcrng_crypt(&mut d, 0xDEADBEEF);
        assert_ne!(d, orig);
        lcrng_crypt(&mut d, 0xDEADBEEF);
        assert_eq!(d, orig);
    }
}
