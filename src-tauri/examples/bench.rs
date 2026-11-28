//! Reproducible performance benchmark on synthetic data (never real saves).
//!
//!   cargo run --release --example bench --features testkit
//!
//! Builds a throw-away library in a temp dir: many ROM stubs, full saves of every
//! writable generation, a large Vault, then times the operations the UI triggers.

use std::fs;
use std::time::Instant;

use pokemon_center_lib::app::state::AppState;
use pokemon_center_lib::commands::library::run_scan;
use pokemon_center_lib::database::repository as repo;
use pokemon_center_lib::pokemon::data::data;
use pokemon_center_lib::pokemon::formats::gen12::pk::fixtures::pk2;
use pokemon_center_lib::pokemon::formats::gen12::save::fixtures::gen2_save;
use pokemon_center_lib::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};
use pokemon_center_lib::pokemon::formats::gen3::save::{fixtures::blank_save, Gen3Game, Gen3Save};
use pokemon_center_lib::pokemon::formats::gen45::pk::{encrypt45, fixtures::make as make45};
use pokemon_center_lib::pokemon::formats::gen45::{save4, save5};
use pokemon_center_lib::pokemon::formats::gen67::pk::{encrypt67, fixtures::make as make67};
use pokemon_center_lib::pokemon::formats::gen67::save::fixtures as save67;
use pokemon_center_lib::pokemon::formats::{EditableSave, SaveFamily, SlotRef};
use pokemon_center_lib::pokemon::model::{NativeFormat, NativePokemon};
use pokemon_center_lib::pokemon::pokedex;
use pokemon_center_lib::transfer::engine::{self, SaveTarget, Side};
use pokemon_center_lib::vault::{boxes, storage};

fn time<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    println!("{label:<52} {:>9.2} ms", t.elapsed().as_secs_f64() * 1000.0);
    r
}

fn fill(family: SaveFamily, bytes: Vec<u8>, mut gen: impl FnMut(u32) -> NativePokemon) -> Vec<u8> {
    let mut s = EditableSave::open(bytes, family).unwrap();
    let mut i = 0;
    while let Some(slot) = s.first_empty_slot() {
        s.write_slot(slot, Some(&gen(i))).unwrap();
        i += 1;
    }
    s.bytes().to_vec()
}

fn gba(code: &[u8; 4], salt: u32) -> Vec<u8> {
    let mut rom = vec![0u8; 0x4000];
    rom[0xAC..0xB0].copy_from_slice(code);
    rom[0x200..0x204].copy_from_slice(&salt.to_le_bytes());
    rom
}

fn main() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("Pokemon Center");
    let state = time("init (layout, settings, migrations)", || {
        AppState::init_at(root.clone()).unwrap()
    });
    let p = state.paths.clone();

    // 300 ROMs (distinct content), 40 of them 4 MiB to make hashing visible.
    for i in 0..300u32 {
        let mut rom = gba(if i % 2 == 0 { b"BPEE" } else { b"BPRE" }, i);
        if i < 40 {
            rom.resize(4 << 20, (i & 0xFF) as u8);
        }
        fs::write(
            p.games.join(format!("Game Boy Advance/rom-{i:03}.gba")),
            rom,
        )
        .unwrap();
    }
    // Full saves for one game per writable generation.
    let d = data();
    let em = {
        let mut s = Gen3Save::parse(blank_save(Gen3Game::Emerald, 1, None), None).unwrap();
        for b in 0..14 {
            for sl in 0..30 {
                let n = (b * 30 + sl) as u32;
                let spec = MonSpec {
                    pid: 0x1000_0000 + n,
                    species_internal: d.national_to_gen3(1 + (n % 386) as u16),
                    ..Default::default()
                };
                s.set_box_slot(b, sl, Some(&make(&spec))).unwrap();
            }
        }
        s.bytes().to_vec()
    };
    fs::write(p.saves.join("Game Boy Advance/rom-000.srm"), &em).unwrap();
    let gs = fill(SaveFamily::Gen2Crystal, gen2_save(true), |i| {
        NativePokemon {
            format: NativeFormat::Pk2,
            bytes: pk2(1 + (i % 251) as u16, i as u16, 777, "MON", "GOLD", false),
        }
    });
    let pt = fill(
        SaveFamily::Gen4Platinum,
        save4::fixtures::blank(SaveFamily::Gen4Platinum),
        |i| NativePokemon {
            format: NativeFormat::Pk4,
            bytes: encrypt45(&make45(4, 0x2000_0000 + i, 1 + (i % 493) as u16, "")),
        },
    );
    let bw = fill(
        SaveFamily::Gen5BlackWhite,
        save5::fixtures::blank(SaveFamily::Gen5BlackWhite),
        |i| NativePokemon {
            format: NativeFormat::Pk5,
            bytes: encrypt45(&make45(5, 0x3000_0000 + i, 1 + (i % 649) as u16, "Mon")),
        },
    );
    let xy = fill(SaveFamily::Gen6XY, save67::blank(SaveFamily::Gen6XY), |i| {
        NativePokemon {
            format: NativeFormat::Pk6,
            bytes: encrypt67(&make67(0x4000_0000 + i, 1 + (i % 721) as u16, "Mon")),
        }
    });
    println!(
        "synthetic data: 300 ROMs (40 × 4 MiB), saves with 420 / 280 / 540 / 720 / 930 Pokémon"
    );

    for (label, fam, bytes) in [
        (
            "parse Gen II save (280 Pokémon)",
            SaveFamily::Gen2Crystal,
            gs.clone(),
        ),
        (
            "parse Gen III save (420 Pokémon)",
            SaveFamily::Gen3Emerald,
            em.clone(),
        ),
        (
            "parse Gen IV save (540 Pokémon)",
            SaveFamily::Gen4Platinum,
            pt.clone(),
        ),
        (
            "parse Gen V save (720 Pokémon)",
            SaveFamily::Gen5BlackWhite,
            bw.clone(),
        ),
        (
            "parse Gen VI save (930 Pokémon)",
            SaveFamily::Gen6XY,
            xy.clone(),
        ),
    ] {
        time(label, || {
            pokemon_center_lib::pokemon::formats::parse_save(bytes, fam).unwrap()
        });
    }

    let r = time("first library scan (hash + identify 300 ROMs)", || {
        run_scan(&state).unwrap()
    });
    assert_eq!(r.total, 300);
    time("rescan, nothing changed", || run_scan(&state).unwrap());
    time("list games (300)", || {
        repo::list_games(&state.db()).unwrap()
    });

    {
        let conn = state.db();
        boxes::ensure_default(&conn).unwrap();
        for i in 0..1000u32 {
            let n = NativePokemon {
                format: NativeFormat::Pk3,
                bytes: make(&MonSpec {
                    pid: 0x5000_0000 + i,
                    species_internal: 1 + (i % 251) as u16,
                    ..Default::default()
                })
                .to_vec(),
            };
            storage::insert(&conn, &n, None, None, None).unwrap();
        }
    }
    time("list Vault (1000 Pokémon, decode all)", || {
        storage::list(&state.db(), None).unwrap()
    });
    let col = time("build collection (1 save + 1000 Vault) — 1st", || {
        pokedex::build(&state.db(), &p).unwrap()
    });
    time("build collection — 2nd (unchanged)", || {
        pokedex::build(&state.db(), &p).unwrap()
    });
    println!("collection size: {} Pokémon", col.stats.total_pokemon);

    let game = repo::list_games(&state.db())
        .unwrap()
        .into_iter()
        .find(|g| g.file_name == "rom-000.gba")
        .unwrap();
    let target = SaveTarget {
        game_id: game.id.clone(),
        title: game.title.clone(),
        family: game.save_family.unwrap(),
        path: p.saves.join("Game Boy Advance/rom-000.srm"),
        has_save_states: false,
        hack: None,
        read_only: None,
    };
    let mon = EditableSave::open(em.clone(), SaveFamily::Gen3Emerald)
        .unwrap()
        .read_slot(SlotRef::Box {
            box_index: 5,
            slot: 5,
        })
        .unwrap()
        .unwrap();
    let fp = pokemon_center_lib::pokemon::formats::decode_native(&mon)
        .unwrap()
        .fingerprint;
    let src = Side::Save {
        target,
        slot: Some(SlotRef::Box {
            box_index: 5,
            slot: 5,
        }),
    };
    let dst = Side::Vault {
        pokemon_id: None,
        box_id: None,
    };
    time("transfer preview (save → Vault)", || {
        engine::preview(&state.db(), &src, &dst, &fp).unwrap()
    });
    time("transfer execute (backup, journal, write, verify)", || {
        engine::execute(&mut state.db(), &p, &src, &dst, &fp).unwrap()
    });
    let db = fs::metadata(&p.db).map(|m| m.len()).unwrap_or(0);
    println!("database file size: {} KiB", db / 1024);
}
