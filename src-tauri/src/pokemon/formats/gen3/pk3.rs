//! Generation III Pokémon structure (PK3).
//!
//! Layout reference: pret/pokeemerald `include/pokemon.h` (`struct BoxPokemon`).
//!
//! ```text
//! 0x00 u32 personality (PID)      0x14 u8[7] OT name
//! 0x04 u32 OT ID (TID | SID<<16)  0x1B u8   markings
//! 0x08 u8[10] nickname            0x1C u16  checksum (sum of decrypted u16s)
//! 0x12 u8 language                0x1E u16  unknown
//! 0x13 u8 flags: b0 bad egg, b1 has species, b2 use egg name
//! 0x20 u8[48] four 12-byte substructures, XOR-encrypted with PID^OTID and
//!      shuffled according to PID % 24.
//! ```
//! Party Pokémon append 20 bytes (status, level, mail, HP, stats).

use crate::pokemon::data::data;
use crate::pokemon::model::*;

use super::text;

pub const BOX_SIZE: usize = 80;
pub const PARTY_SIZE: usize = 100;
const DATA_OFFSET: usize = 0x20;
const SUB_SIZE: usize = 12;

// Substructure kinds.
const G: usize = 0; // Growth
const A: usize = 1; // Attacks
const E: usize = 2; // EVs & Condition
const M: usize = 3; // Miscellaneous

/// For each PID % 24, the substructure kind stored at positions 0..4.
const ORDERS: [[usize; 4]; 24] = [
    [G, A, E, M],
    [G, A, M, E],
    [G, E, A, M],
    [G, E, M, A],
    [G, M, A, E],
    [G, M, E, A],
    [A, G, E, M],
    [A, G, M, E],
    [A, E, G, M],
    [A, E, M, G],
    [A, M, G, E],
    [A, M, E, G],
    [E, G, A, M],
    [E, G, M, A],
    [E, A, G, M],
    [E, A, M, G],
    [E, M, G, A],
    [E, M, A, G],
    [M, G, A, E],
    [M, G, E, A],
    [M, A, G, E],
    [M, A, E, G],
    [M, E, G, A],
    [M, E, A, G],
];

pub const BALLS: [&str; 13] = [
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
];

pub fn origin_game_name(id: u8) -> &'static str {
    match id {
        1 => "Sapphire",
        2 => "Ruby",
        3 => "Emerald",
        4 => "FireRed",
        5 => "LeafGreen",
        15 => "Colosseum / XD",
        0 => "Colosseum Bonus Disc",
        _ => "Unknown",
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
        _ => "Unknown",
    }
}

#[inline]
fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
#[inline]
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

/// A decoded PK3. `raw` is always the exact 80 bytes as stored in the save.
#[derive(Debug, Clone)]
pub struct Pk3 {
    raw: [u8; BOX_SIZE],
    /// Decrypted substructures in canonical G, A, E, M order.
    dec: [u8; 48],
    party: Option<[u8; 20]>,
}

impl Pk3 {
    /// Parse 80 (box) or 100 (party) bytes.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != BOX_SIZE && bytes.len() != PARTY_SIZE {
            return None;
        }
        let mut raw = [0u8; BOX_SIZE];
        raw.copy_from_slice(&bytes[..BOX_SIZE]);
        let party = (bytes.len() == PARTY_SIZE).then(|| {
            let mut p = [0u8; 20];
            p.copy_from_slice(&bytes[BOX_SIZE..]);
            p
        });
        let pid = u32le(&raw, 0);
        let key = pid ^ u32le(&raw, 4);
        let mut shuffled = [0u8; 48];
        for i in (0..48).step_by(4) {
            let v = u32le(&raw, DATA_OFFSET + i) ^ key;
            shuffled[i..i + 4].copy_from_slice(&v.to_le_bytes());
        }
        let order = ORDERS[(pid % 24) as usize];
        let mut dec = [0u8; 48];
        for (pos, &kind) in order.iter().enumerate() {
            dec[kind * SUB_SIZE..(kind + 1) * SUB_SIZE]
                .copy_from_slice(&shuffled[pos * SUB_SIZE..(pos + 1) * SUB_SIZE]);
        }
        Some(Self { raw, dec, party })
    }

    /// Build the encrypted 80-byte form from plaintext header + canonical-order
    /// substructures. Used for imports of decrypted files and by fixtures;
    /// transfers never re-encode.
    pub fn encrypt(header: &[u8; 32], dec: &[u8; 48]) -> [u8; BOX_SIZE] {
        let mut raw = [0u8; BOX_SIZE];
        raw[..32].copy_from_slice(header);
        let pid = u32le(header, 0);
        let key = pid ^ u32le(header, 4);
        let sum = dec.chunks(2).fold(0u16, |a, c| {
            a.wrapping_add(u16::from_le_bytes([c[0], c[1]]))
        });
        raw[0x1C..0x1E].copy_from_slice(&sum.to_le_bytes());
        let order = ORDERS[(pid % 24) as usize];
        let mut shuffled = [0u8; 48];
        for (pos, &kind) in order.iter().enumerate() {
            shuffled[pos * SUB_SIZE..(pos + 1) * SUB_SIZE]
                .copy_from_slice(&dec[kind * SUB_SIZE..(kind + 1) * SUB_SIZE]);
        }
        for i in (0..48).step_by(4) {
            let v = u32le(&shuffled, i) ^ key;
            raw[DATA_OFFSET + i..DATA_OFFSET + i + 4].copy_from_slice(&v.to_le_bytes());
        }
        raw
    }

    /// The 48 decrypted substructure bytes in canonical G, A, E, M order.
    pub fn decrypted_substructures(&self) -> &[u8; 48] {
        &self.dec
    }

    pub fn raw(&self) -> &[u8; BOX_SIZE] {
        &self.raw
    }
    pub fn party_bytes(&self) -> Option<&[u8; 20]> {
        self.party.as_ref()
    }

    // ── Header ────────────────────────────────────────────────────────
    pub fn pid(&self) -> u32 {
        u32le(&self.raw, 0)
    }
    pub fn otid(&self) -> u32 {
        u32le(&self.raw, 4)
    }
    pub fn tid(&self) -> u16 {
        u16le(&self.raw, 4)
    }
    pub fn sid(&self) -> u16 {
        u16le(&self.raw, 6)
    }
    pub fn nickname_raw(&self) -> &[u8] {
        &self.raw[0x08..0x12]
    }
    pub fn language(&self) -> u8 {
        self.raw[0x12]
    }
    pub fn flags(&self) -> u8 {
        self.raw[0x13]
    }
    pub fn is_bad_egg(&self) -> bool {
        self.flags() & 0x01 != 0
    }
    pub fn has_species_flag(&self) -> bool {
        self.flags() & 0x02 != 0
    }
    pub fn ot_name_raw(&self) -> &[u8] {
        &self.raw[0x14..0x1B]
    }
    pub fn markings(&self) -> u8 {
        self.raw[0x1B]
    }
    pub fn stored_checksum(&self) -> u16 {
        u16le(&self.raw, 0x1C)
    }
    pub fn computed_checksum(&self) -> u16 {
        self.dec.chunks(2).fold(0u16, |a, c| {
            a.wrapping_add(u16::from_le_bytes([c[0], c[1]]))
        })
    }
    pub fn checksum_valid(&self) -> bool {
        self.stored_checksum() == self.computed_checksum()
    }

    // ── Growth ────────────────────────────────────────────────────────
    fn sub(&self, kind: usize) -> &[u8] {
        &self.dec[kind * SUB_SIZE..(kind + 1) * SUB_SIZE]
    }
    pub fn species_internal(&self) -> u16 {
        u16le(self.sub(G), 0)
    }
    pub fn held_item(&self) -> u16 {
        u16le(self.sub(G), 2)
    }
    pub fn exp(&self) -> u32 {
        u32le(self.sub(G), 4)
    }
    pub fn pp_bonuses(&self) -> u8 {
        self.sub(G)[8]
    }
    pub fn friendship(&self) -> u8 {
        self.sub(G)[9]
    }

    // ── Attacks ───────────────────────────────────────────────────────
    pub fn moves(&self) -> [u16; 4] {
        let a = self.sub(A);
        [u16le(a, 0), u16le(a, 2), u16le(a, 4), u16le(a, 6)]
    }
    pub fn pp(&self) -> [u8; 4] {
        let a = self.sub(A);
        [a[8], a[9], a[10], a[11]]
    }

    // ── EVs & condition ───────────────────────────────────────────────
    pub fn evs(&self) -> Stats {
        let e = self.sub(E);
        Stats {
            hp: e[0] as u16,
            atk: e[1] as u16,
            def: e[2] as u16,
            spe: e[3] as u16,
            spa: e[4] as u16,
            spd: e[5] as u16,
        }
    }
    pub fn contest(&self) -> ContestStats {
        let e = self.sub(E);
        ContestStats {
            cool: e[6],
            beauty: e[7],
            cute: e[8],
            smart: e[9],
            tough: e[10],
            sheen: e[11],
        }
    }

    // ── Misc ──────────────────────────────────────────────────────────
    pub fn pokerus(&self) -> u8 {
        self.sub(M)[0]
    }
    pub fn met_location(&self) -> u8 {
        self.sub(M)[1]
    }
    fn origins(&self) -> u16 {
        u16le(self.sub(M), 2)
    }
    pub fn met_level(&self) -> u8 {
        (self.origins() & 0x7F) as u8
    }
    pub fn origin_game(&self) -> u8 {
        ((self.origins() >> 7) & 0xF) as u8
    }
    pub fn ball(&self) -> u8 {
        ((self.origins() >> 11) & 0xF) as u8
    }
    pub fn ot_female(&self) -> bool {
        self.origins() >> 15 == 1
    }
    fn iv_word(&self) -> u32 {
        u32le(self.sub(M), 4)
    }
    pub fn ivs(&self) -> Stats {
        let w = self.iv_word();
        let iv = |shift: u32| ((w >> shift) & 0x1F) as u16;
        Stats {
            hp: iv(0),
            atk: iv(5),
            def: iv(10),
            spe: iv(15),
            spa: iv(20),
            spd: iv(25),
        }
    }
    pub fn is_egg(&self) -> bool {
        self.iv_word() >> 30 & 1 == 1
    }
    pub fn ability_bit(&self) -> u8 {
        (self.iv_word() >> 31) as u8
    }
    pub fn ribbon_word(&self) -> u32 {
        u32le(self.sub(M), 8)
    }
    /// "Fateful encounter" / obedience bit (bit 31 of the ribbon word).
    pub fn fateful_encounter(&self) -> bool {
        self.ribbon_word() >> 31 == 1
    }

    // ── Party ─────────────────────────────────────────────────────────
    pub fn party_level(&self) -> Option<u8> {
        self.party.map(|p| p[4])
    }
    pub fn party_stats(&self) -> Option<Stats> {
        self.party.map(|p| Stats {
            hp: u16le(&p, 8),
            atk: u16le(&p, 10),
            def: u16le(&p, 12),
            spe: u16le(&p, 14),
            spa: u16le(&p, 16),
            spd: u16le(&p, 18),
        })
    }

    // ── Derived ───────────────────────────────────────────────────────
    /// An empty slot: the game treats species 0 as "no Pokémon".
    pub fn is_empty_slot(bytes: &[u8]) -> bool {
        bytes.iter().all(|&b| b == 0)
            || Pk3::from_bytes(&bytes[..BOX_SIZE])
                .map(|p| p.species_internal() == 0 && !p.is_bad_egg())
                .unwrap_or(true)
    }

    pub fn national_species(&self) -> u16 {
        data().gen3_to_national(self.species_internal())
    }

    pub fn is_shiny(&self) -> bool {
        let pid = self.pid();
        (self.tid() ^ self.sid() ^ (pid >> 16) as u16 ^ (pid & 0xFFFF) as u16) < 8
    }

    pub fn nature_index(&self) -> u8 {
        (self.pid() % 25) as u8
    }

    pub fn gender(&self) -> Gender {
        let rate = data()
            .species(self.national_species())
            .map(|s| s.gender_rate)
            .unwrap_or(-1);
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
        if ((self.pid() & 0xFF) as i32) < threshold {
            Gender::Female
        } else {
            Gender::Male
        }
    }

    pub fn unown_form(&self) -> char {
        let p = self.pid();
        let v = (((p >> 24) & 3) << 6) | (((p >> 16) & 3) << 4) | (((p >> 8) & 3) << 2) | (p & 3);
        let i = (v % 28) as u8;
        match i {
            0..=25 => (b'A' + i) as char,
            26 => '!',
            _ => '?',
        }
    }

    pub fn ability_id(&self) -> u16 {
        let s = data().species(self.national_species());
        let abilities = s.map(|s| s.gen3_abilities.clone()).unwrap_or_default();
        let slot = self.ability_bit() as usize;
        match (abilities.first().copied(), abilities.get(1).copied()) {
            (Some(_), Some(b)) if slot == 1 && b != 0 => b,
            (Some(a), _) => a,
            _ => 0,
        }
    }

    pub fn ribbons(&self) -> Vec<String> {
        let w = self.ribbon_word();
        let mut out = Vec::new();
        let ranks = ["", "", "Super ", "Hyper ", "Master "];
        for (i, cat) in ["Cool", "Beauty", "Cute", "Smart", "Tough"]
            .iter()
            .enumerate()
        {
            let rank = ((w >> (i * 3)) & 7) as usize;
            for prefix in ranks.iter().take(rank.min(4) + 1).skip(1) {
                out.push(format!("{prefix}{cat} Ribbon"));
            }
        }
        let named = [
            (15, "Champion"),
            (16, "Winning"),
            (17, "Victory"),
            (18, "Artist"),
            (19, "Effort"),
            (20, "Marine"),
            (21, "Land"),
            (22, "Sky"),
            (23, "Country"),
            (24, "National"),
            (25, "Earth"),
            (26, "World"),
        ];
        for (bit, name) in named {
            if (w >> bit) & 1 == 1 {
                out.push(format!("{name} Ribbon"));
            }
        }
        out
    }

    pub fn fingerprint(&self) -> String {
        format!("pk3:{:08x}:{:08x}", self.pid(), self.otid())
    }

    /// Convert to the canonical model.
    pub fn to_canonical(&self) -> Pokemon {
        let d = data();
        let dex = self.national_species();
        let species = d.species(dex);
        let japanese = self.language() == 1;
        let is_egg = self.is_egg();
        let species_name = d.species_name(dex);
        let nickname = if is_egg {
            "Egg".to_string()
        } else {
            text::decode(self.nickname_raw(), japanese)
        };
        let is_nicknamed =
            !is_egg && !nickname.eq_ignore_ascii_case(&species_name) && !nickname.is_empty();
        let level = self.party_level().unwrap_or_else(|| {
            species
                .map(|s| d.level_for_exp(s.growth_rate, self.exp()))
                .unwrap_or(1)
        });
        let pp = self.pp();
        let bonuses = self.pp_bonuses();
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
                pp: pp[i],
                pp_ups: (bonuses >> (i * 2)) & 3,
            })
            .collect();
        let item = self.held_item();
        let ability_id = self.ability_id();
        Pokemon {
            format: NativeFormat::Pk3,
            fingerprint: self.fingerprint(),
            species: dex,
            species_name,
            types: species.map(|s| s.types.clone()).unwrap_or_default(),
            form: (dex == 201).then(|| self.unown_form().to_string()),
            nickname,
            is_nicknamed,
            is_egg,
            level,
            exp: self.exp(),
            pid: self.pid(),
            tid: self.tid(),
            sid: self.sid(),
            ot_name: text::decode(self.ot_name_raw(), japanese),
            ot_gender: if self.ot_female() {
                Gender::Female
            } else {
                Gender::Male
            },
            gender: self.gender(),
            shiny: self.is_shiny(),
            nature: d.nature_name(self.nature_index()),
            ability: d.ability_name(ability_id),
            ability_id,
            ability_slot: self.ability_bit(),
            held_item: (item != 0).then(|| Item {
                id: item,
                name: d.item_name(3, item),
            }),
            moves,
            ivs: self.ivs(),
            evs: self.evs(),
            contest: self.contest(),
            stats: self.party_stats(),
            friendship: self.friendship(),
            pokerus: self.pokerus(),
            met_location: d.gen3_location(self.met_location() as u16),
            met_level: self.met_level(),
            ball: BALLS
                .get(self.ball() as usize)
                .copied()
                .unwrap_or("—")
                .to_string(),
            origin_game: origin_game_name(self.origin_game()).to_string(),
            origin_game_id: self.origin_game(),
            origin_generation: 3,
            language: language_name(self.language()).to_string(),
            markings: self.markings(),
            ribbons: self.ribbons(),
            fateful_encounter: self.fateful_encounter(),
            checksum_valid: self.checksum_valid(),
        }
    }
}

#[cfg(any(test, feature = "testkit"))]
pub mod fixtures {
    use super::*;
    use crate::pokemon::formats::gen3::text::encode;

    pub struct MonSpec<'a> {
        pub pid: u32,
        pub tid: u16,
        pub sid: u16,
        pub species_internal: u16,
        pub nickname: &'a str,
        pub ot: &'a str,
        pub exp: u32,
        pub moves: [u16; 4],
        pub item: u16,
        pub ivs: u32,
        pub ribbons: u32,
        pub origin_game: u8,
    }

    impl Default for MonSpec<'_> {
        fn default() -> Self {
            Self {
                pid: 0x1234_5678,
                tid: 12345,
                sid: 54321,
                species_internal: 25,
                nickname: "PIKACHU",
                ot: "ASH",
                exp: 1000,
                moves: [84, 45, 0, 0],
                item: 0,
                ivs: 0x1FFF_FFFF & 0x2108_4210, // some IVs
                ribbons: 0,
                origin_game: 3,
            }
        }
    }

    pub fn make(spec: &MonSpec) -> [u8; BOX_SIZE] {
        let mut h = [0u8; 32];
        h[0..4].copy_from_slice(&spec.pid.to_le_bytes());
        h[4..6].copy_from_slice(&spec.tid.to_le_bytes());
        h[6..8].copy_from_slice(&spec.sid.to_le_bytes());
        h[8..18].copy_from_slice(&encode(spec.nickname, 10));
        h[0x12] = 2; // English
        h[0x13] = 0x02; // has species
        h[0x14..0x1B].copy_from_slice(&encode(spec.ot, 7));
        let mut d = [0u8; 48];
        d[0..2].copy_from_slice(&spec.species_internal.to_le_bytes());
        d[2..4].copy_from_slice(&spec.item.to_le_bytes());
        d[4..8].copy_from_slice(&spec.exp.to_le_bytes());
        d[9] = 70;
        for (i, m) in spec.moves.iter().enumerate() {
            d[12 + i * 2..14 + i * 2].copy_from_slice(&m.to_le_bytes());
            d[20 + i] = if *m != 0 { 20 } else { 0 };
        }
        d[24] = 4; // HP EVs
        let origins: u16 = 5 | ((spec.origin_game as u16) << 7) | (4 << 11);
        d[36] = 0;
        d[37] = 16; // met location
        d[38..40].copy_from_slice(&origins.to_le_bytes());
        d[40..44].copy_from_slice(&spec.ivs.to_le_bytes());
        d[44..48].copy_from_slice(&spec.ribbons.to_le_bytes());
        Pk3::encrypt(&h, &d)
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn decrypts_and_reads_fields_for_every_order() {
        for k in 0..24u32 {
            let spec = MonSpec {
                pid: 0xABCD_0000 + k * 25 + k,
                ..Default::default()
            };
            let raw = make(&spec);
            let pk = Pk3::from_bytes(&raw).unwrap();
            assert!(pk.checksum_valid(), "order {}", spec.pid % 24);
            assert_eq!(pk.species_internal(), 25);
            assert_eq!(pk.national_species(), 25);
            assert_eq!(pk.exp(), 1000);
            assert_eq!(pk.moves(), [84, 45, 0, 0]);
            assert_eq!(pk.tid(), 12345);
            assert_eq!(pk.sid(), 54321);
            assert_eq!(pk.raw(), &raw);
            assert_eq!(pk.met_level(), 5);
            assert_eq!(pk.origin_game(), 3);
            assert_eq!(pk.ball(), 4);
        }
    }

    #[test]
    fn canonical_conversion() {
        let raw = make(&MonSpec {
            species_internal: 280,
            nickname: "BLAZE",
            ..Default::default()
        });
        let p = Pk3::from_bytes(&raw).unwrap().to_canonical();
        assert_eq!(p.species, 255); // Torchic
        assert_eq!(p.species_name, "Torchic");
        assert_eq!(p.nickname, "BLAZE");
        assert!(p.is_nicknamed);
        assert_eq!(p.ot_name, "ASH");
        assert_eq!(p.moves.len(), 2);
        assert_eq!(p.moves[0].name, "Thunder Shock");
        assert_eq!(p.ball, "Poké Ball");
        assert_eq!(p.origin_game, "Emerald");
        assert_eq!(p.evs.hp, 4);
    }

    #[test]
    fn tampered_data_fails_checksum() {
        let mut raw = make(&MonSpec::default());
        raw[0x30] ^= 0x01;
        assert!(!Pk3::from_bytes(&raw).unwrap().checksum_valid());
    }

    #[test]
    fn shiny_and_nature() {
        // PID halves xor TID/SID to 0 → shiny.
        let tid = 0x1111u16;
        let sid = 0x2222u16;
        let pid = ((0x1111u32 ^ 0x2222 ^ 0x0001) << 16) | 0x0001;
        let raw = make(&MonSpec {
            pid,
            tid,
            sid,
            ..Default::default()
        });
        let pk = Pk3::from_bytes(&raw).unwrap();
        assert!(pk.is_shiny());
        assert_eq!(pk.nature_index(), (pid % 25) as u8);
    }

    #[test]
    fn empty_slot_detection() {
        assert!(Pk3::is_empty_slot(&[0u8; 80]));
        assert!(!Pk3::is_empty_slot(&make(&MonSpec::default())));
    }
}
