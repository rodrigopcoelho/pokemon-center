//! Build a sandbox library with synthetic data for development / screenshots:
//!
//!   cargo run --example make_demo --features testkit -- /tmp/pc-demo
//!   POKEMON_CENTER_ROOT=/tmp/pc-demo npm run tauri dev
//!
//! "ROMs" are header-only stubs (zero-filled apart from the cartridge code), not
//! games; they exist so identification and the library UI can be exercised.
//! Saves are structurally valid Generation III saves with generated Pokémon.

use std::fs;
use std::path::PathBuf;

use pokemon_center_lib::app::paths::Paths;
use pokemon_center_lib::pokemon::data::data;
use pokemon_center_lib::pokemon::formats::common::{put_u16le, sum16};
use pokemon_center_lib::pokemon::formats::gen12::pk::fixtures::pk2;
use pokemon_center_lib::pokemon::formats::gen12::save::fixtures::gen2_save;
use pokemon_center_lib::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};
use pokemon_center_lib::pokemon::formats::gen3::save::{fixtures::blank_save, Gen3Game, Gen3Save};
use pokemon_center_lib::pokemon::formats::gen45::pk::{encrypt45, fixtures::make as make45};
use pokemon_center_lib::pokemon::formats::gen45::text::encode_gen4;
use pokemon_center_lib::pokemon::formats::gen45::{save4, save5};
use pokemon_center_lib::pokemon::formats::gen67::pk::{encrypt67, fixtures::make as make67};
use pokemon_center_lib::pokemon::formats::gen67::save::fixtures as save67;
use pokemon_center_lib::pokemon::formats::{EditableSave, SaveFamily, SlotRef};
use pokemon_center_lib::pokemon::model::{NativeFormat, NativePokemon};

fn gba_stub(code: &[u8; 4], title: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[0xA0..0xA0 + title.len()].copy_from_slice(title);
    rom[0xAC..0xB0].copy_from_slice(code);
    rom
}

fn gb_stub(title: &[u8], cgb: u8) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[0x134..0x134 + title.len()].copy_from_slice(title);
    rom[0x143] = cgb;
    rom
}

fn nds_stub(code: &[u8; 4], title: &[u8]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[..title.len()].copy_from_slice(title);
    rom[0x0C..0x10].copy_from_slice(code);
    rom
}

fn ctr_stub(product: &str) -> Vec<u8> {
    let mut rom = vec![0u8; 0x4200];
    rom[0x4150..0x4150 + product.len()].copy_from_slice(product.as_bytes());
    rom
}

fn put_all(family: SaveFamily, bytes: Vec<u8>, mons: Vec<NativePokemon>) -> Vec<u8> {
    let mut s = EditableSave::open(bytes, family).unwrap();
    for m in mons {
        let slot = s.first_empty_slot().unwrap();
        s.write_slot(slot, Some(&m)).unwrap();
    }
    s.bytes().to_vec()
}

fn pk4(pid: u32, species: u16, nick: &str) -> NativePokemon {
    let mut d = make45(4, pid, species, "");
    d[0x48..0x5E].copy_from_slice(&encode_gen4(nick, 11));
    d[0x68..0x78].copy_from_slice(&encode_gen4("Lucas", 8));
    let c = sum16(&d[8..136]);
    put_u16le(&mut d, 6, c);
    NativePokemon {
        format: NativeFormat::Pk4,
        bytes: encrypt45(&d),
    }
}

fn shiny_pid(tid: u16, sid: u16, low: u16) -> u32 {
    let high = tid ^ sid ^ low;
    ((high as u32) << 16) | low as u32
}

fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: make_demo <root dir>"),
    );
    let paths = Paths::new(root.clone());
    paths.ensure_layout().unwrap();
    let gba = paths.games.join("Game Boy Advance");
    fs::write(
        gba.join("Pokemon - Emerald Version (USA, Europe).gba"),
        gba_stub(b"BPEE", b"POKEMON EMER"),
    )
    .unwrap();
    fs::write(
        gba.join("Pokemon - FireRed Version (USA).gba"),
        gba_stub(b"BPRE", b"POKEMON FIRE"),
    )
    .unwrap();
    fs::write(
        paths
            .games
            .join("Other/Pokemon - Ruby Version (USA, Europe).gba"),
        gba_stub(b"AXVE", b"POKEMON RUBY"),
    )
    .unwrap();
    fs::write(
        paths
            .games
            .join("Game Boy/Pokemon - Red Version (USA, Europe).gb"),
        gb_stub(b"POKEMON RED", 0),
    )
    .unwrap();
    fs::write(
        paths
            .games
            .join("Game Boy/Pokemon - Crystal Version (USA).gbc"),
        gb_stub(b"PM_CRYSTAL", 0xC0),
    )
    .unwrap();
    fs::write(
        paths
            .games
            .join("Nintendo DS/Pokemon - Platinum Version (USA).nds"),
        nds_stub(b"CPUE", b"POKEMON PL"),
    )
    .unwrap();

    let (tid, sid) = (24601u16, 1337u16);
    // Species are given as national dex numbers and converted to Gen III internal indices.
    let mon =
        |pid: u32, national: u16, nick: &'static str, exp: u32, moves: [u16; 4], item: u16| {
            MonSpec {
                pid,
                tid,
                sid,
                species_internal: data().national_to_gen3(national),
                nickname: nick,
                ot: "MAY",
                exp,
                moves,
                item,
                ivs: 0x2D6B_5AD6,
                ribbons: 0,
                origin_game: 3,
            }
        };
    let mut em = Gen3Save::parse(blank_save(Gen3Game::Emerald, 42, Some(41)), None).unwrap();
    let emerald_mons = [
        mon(
            0x0000_1A2B,
            254,
            "SCEPTILE",
            140_000,
            [348, 202, 21, 182],
            0,
        ), // Sceptile
        mon(
            0x0102_0304,
            282,
            "GARDEVOIR",
            120_000,
            [94, 85, 104, 347],
            197,
        ), // Gardevoir holding an item
        mon(0x5544_3322, 25, "SPARKY", 9_000, [84, 98, 86, 21], 0), // Pikachu
        mon(0x7788_9900, 25, "VOLT", 4_000, [84, 45, 0, 0], 0),     // another Pikachu
        mon(
            shiny_pid(tid, sid, 0x4242),
            384,
            "RAYQUAZA",
            250_000,
            [200, 242, 337, 349],
            0,
        ), // shiny Rayquaza
        mon(0x1111_2222, 296, "MAKUHITA", 2_000, [33, 116, 0, 0], 0),
        mon(0x3333_4444, 263, "ZIGZAGOON", 1_200, [33, 39, 0, 0], 0),
        mon(0x6666_7777, 278, "WINGULL", 3_100, [45, 55, 0, 0], 0),
        mon(0x9999_AAAA, 129, "MAGIKARP", 900, [150, 33, 0, 0], 0),
        mon(0xBBBB_CCCC, 359, "ABSOL", 50_000, [10, 43, 163, 0], 0),
    ];
    for (i, m) in emerald_mons.iter().enumerate() {
        em.set_box_slot(i / 30, i % 30, Some(&make(m))).unwrap();
    }
    fs::write(
        paths
            .saves
            .join("Game Boy Advance/Pokemon - Emerald Version (USA, Europe).srm"),
        em.bytes(),
    )
    .unwrap();

    let mut fr = Gen3Save::parse(blank_save(Gen3Game::FireRedLeafGreen, 7, None), None).unwrap();
    let ash = |pid, species, nick, exp, moves| MonSpec {
        tid: 11111,
        sid: 22222,
        ot: "RED",
        origin_game: 4,
        ..mon(pid, species, nick, exp, moves, 0)
    };
    for (i, m) in [
        ash(0x0A0B_0C0D, 6, "CHARIZARD", 200_000, [53, 17, 19, 83]),
        ash(0x0E0F_1011, 143, "SNORLAX", 180_000, [156, 34, 89, 7]),
        ash(0x1213_1415, 131, "LAPRAS", 90_000, [57, 58, 109, 85]),
        ash(0x1617_1819, 1, "BULBASAUR", 500, [33, 45, 0, 0]),
    ]
    .iter()
    .enumerate()
    {
        fr.set_box_slot(0, i, Some(&make(m))).unwrap();
    }
    fs::write(
        paths
            .saves
            .join("Game Boy Advance/Pokemon - FireRed Version (USA).srm"),
        fr.bytes(),
    )
    .unwrap();
    // ── Other generations ────────────────────────────────────────────
    fs::write(
        paths
            .games
            .join("Nintendo DS/Pokemon - Black Version (USA, Europe).nds"),
        nds_stub(b"IRBO", b"POKEMON B"),
    )
    .unwrap();
    fs::write(
        paths.games.join("Nintendo 3DS/Pokemon X (USA).3ds"),
        ctr_stub("CTR-P-EKJA"),
    )
    .unwrap();
    fs::write(
        paths.games.join("Nintendo 3DS/Pokemon Sun (USA).3ds"),
        ctr_stub("CTR-P-BNDA"),
    )
    .unwrap();
    let crystal = put_all(
        SaveFamily::Gen2Crystal,
        gen2_save(true),
        vec![
            NativePokemon {
                format: NativeFormat::Pk2,
                bytes: pk2(245, 0xAAAA, 777, "SUICUNE", "GOLD", false),
            },
            NativePokemon {
                format: NativeFormat::Pk2,
                bytes: pk2(158, 0x1234, 777, "TOTO", "GOLD", false),
            },
            NativePokemon {
                format: NativeFormat::Pk2,
                bytes: pk2(175, 0x4321, 777, "", "GOLD", true),
            },
        ],
    );
    fs::write(
        paths
            .saves
            .join("Game Boy Color/Pokemon - Crystal Version (USA).srm"),
        crystal,
    )
    .unwrap();
    let pt = put_all(
        SaveFamily::Gen4Platinum,
        save4::fixtures::blank(SaveFamily::Gen4Platinum),
        vec![
            pk4(0x1111_0001, 487, "GIRATINA"),
            pk4(0x2222_0002, 448, "LUCARIO"),
            pk4(0x3333_0003, 393, "PIPLUP"),
        ],
    );
    fs::write(
        paths
            .saves
            .join("Nintendo DS/Pokemon - Platinum Version (USA).sav"),
        pt,
    )
    .unwrap();
    let bw = put_all(
        SaveFamily::Gen5BlackWhite,
        save5::fixtures::blank(SaveFamily::Gen5BlackWhite),
        vec![
            NativePokemon {
                format: NativeFormat::Pk5,
                bytes: encrypt45(&make45(5, 0x4444_0004, 643, "Reshiram")),
            },
            NativePokemon {
                format: NativeFormat::Pk5,
                bytes: encrypt45(&make45(5, 0x5555_0005, 571, "Zoroark")),
            },
        ],
    );
    fs::write(
        paths
            .saves
            .join("Nintendo DS/Pokemon - Black Version (USA, Europe).sav"),
        bw,
    )
    .unwrap();
    let x = put_all(
        SaveFamily::Gen6XY,
        save67::blank(SaveFamily::Gen6XY),
        vec![
            NativePokemon {
                format: NativeFormat::Pk6,
                bytes: encrypt67(&make67(0x6666_0006, 658, "Greninja")),
            },
            NativePokemon {
                format: NativeFormat::Pk6,
                bytes: encrypt67(&make67(0x7777_0007, 716, "Xerneas")),
            },
        ],
    );
    fs::write(paths.saves.join("Nintendo 3DS/Pokemon X (USA).sav"), x).unwrap();
    let sun = save67::with_mons(
        SaveFamily::Gen7SunMoon,
        &[
            encrypt67(&make67(0x8888_0008, 791, "Solgaleo")),
            encrypt67(&make67(0x9999_0009, 25, "Pikachu")),
        ],
    );
    fs::write(paths.saves.join("Nintendo 3DS/Pokemon Sun (USA).sav"), sun).unwrap();

    // ── ROM hacks (stubs carry their base game's header) ────────────
    // Real hacks differ from their base ROM; give the stubs distinct content too.
    let mut rr = gba_stub(b"BPRE", b"POKEMON FIRE");
    rr[0x1FF] = 0x52;
    fs::write(gba.join("Pokemon Radical Red v4.1.gba"), rr).unwrap();
    let mut kz = gba_stub(b"BPEE", b"POKEMON EMER");
    kz[0x1FF] = 0x4B;
    fs::write(gba.join("Pokemon Emerald Kaizo.gba"), kz).unwrap();
    let mut kaizo = Gen3Save::parse(blank_save(Gen3Game::Emerald, 5, None), None).unwrap();
    kaizo
        .set_box_slot(
            0,
            0,
            Some(&make(&mon(
                0x0ABC_DEF0,
                376,
                "METAGROSS",
                200_000,
                [309, 428 % 354, 89, 94],
                0,
            ))),
        )
        .unwrap();
    fs::write(
        paths
            .saves
            .join("Game Boy Advance/Pokemon Emerald Kaizo.srm"),
        kaizo.bytes(),
    )
    .unwrap();
    let _ = SlotRef::Party { index: 0 };
    println!("Demo library created at {}", root.display());
}
