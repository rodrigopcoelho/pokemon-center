//! End-to-end: library scan → save discovery → collection → transfers.
use std::fs;

use pokemon_center_lib::app::state::AppState;
use pokemon_center_lib::database::repository as repo;
use pokemon_center_lib::library::scanner;
use pokemon_center_lib::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};
use pokemon_center_lib::pokemon::formats::gen3::save::{fixtures::blank_save, Gen3Game, Gen3Save};
use pokemon_center_lib::pokemon::formats::{EditableSave, SlotRef};
use pokemon_center_lib::pokemon::pokedex;
use pokemon_center_lib::saves::manager;
use pokemon_center_lib::transfer::engine::{self, SaveTarget, Side};
use pokemon_center_lib::vault::{boxes, storage};

fn gba_stub(code: &[u8; 4]) -> Vec<u8> {
    let mut rom = vec![0u8; 0x200];
    rom[0xAC..0xB0].copy_from_slice(code);
    rom
}

#[test]
fn library_to_collection_to_transfer() {
    let tmp = tempfile::tempdir().unwrap();
    let state = AppState::init_at(tmp.path().join("Pokemon Center")).unwrap();
    let p = &state.paths;
    // Fresh layout and default files exist.
    assert!(p.settings_file.is_file() && p.emulator_config_file.is_file() && p.db.is_file());

    fs::write(p.games.join("Other/emerald.gba"), gba_stub(b"BPEE")).unwrap();
    fs::write(
        p.games.join("Game Boy Advance/leafgreen.gba"),
        gba_stub(b"BPGE"),
    )
    .unwrap();
    let mut em = Gen3Save::parse(blank_save(Gen3Game::Emerald, 3, None), None).unwrap();
    let pika = make(&MonSpec {
        pid: 0xFEED_BEEF,
        ..Default::default()
    });
    em.set_box_slot(0, 3, Some(&pika)).unwrap();
    // Save placed next to the ROM: the scanner must move it into Saves/.
    fs::write(p.games.join("Other/emerald.sav"), em.bytes()).unwrap();
    fs::write(
        p.saves.join("Game Boy Advance/leafgreen.srm"),
        blank_save(Gen3Game::FireRedLeafGreen, 1, None),
    )
    .unwrap();

    let conn = state.db();
    let report = scanner::scan(&conn, p, true).unwrap();
    assert_eq!(report.added.len(), 2);
    let games = repo::list_games(&conn).unwrap();
    let emerald = games
        .iter()
        .find(|g| g.catalog_key.as_deref() == Some("emerald"))
        .unwrap()
        .clone();
    let leaf = games
        .iter()
        .find(|g| g.catalog_key.as_deref() == Some("leafgreen"))
        .unwrap()
        .clone();
    assert!(
        manager::find_save(p, &emerald).is_some(),
        "save organized into Saves/"
    );

    let col = pokedex::build(&conn, p).unwrap();
    // One box Pokémon + the fixture's party Pokémon in each save.
    assert_eq!(col.stats.total_pokemon, 3);
    assert_eq!(col.stats.unique_species, 1, "all fixtures are Pikachu");

    boxes::ensure_default(&conn).unwrap();
    drop(conn);
    let target = |g: &pokemon_center_lib::library::game::Game| SaveTarget {
        game_id: g.id.clone(),
        title: g.title.clone(),
        family: g.save_family.unwrap(),
        path: manager::find_save(p, g).unwrap().path.into(),
        has_save_states: false,
        hack: None,
        read_only: None,
    };
    let fp = pokemon_center_lib::pokemon::formats::gen3::pk3::Pk3::from_bytes(&pika)
        .unwrap()
        .fingerprint();
    let mut conn = state.db();
    engine::execute(
        &mut conn,
        p,
        &Side::Save {
            target: target(&emerald),
            slot: Some(SlotRef::Box {
                box_index: 0,
                slot: 3,
            }),
        },
        &Side::Vault {
            pokemon_id: None,
            box_id: None,
        },
        &fp,
    )
    .unwrap();
    let v = storage::list(&conn, None).unwrap();
    assert_eq!(v.len(), 1);
    engine::execute(
        &mut conn,
        p,
        &Side::Vault {
            pokemon_id: Some(v[0].id.clone()),
            box_id: None,
        },
        &Side::Save {
            target: target(&leaf),
            slot: None,
        },
        &fp,
    )
    .unwrap();
    let lg = EditableSave::open(
        fs::read(manager::find_save(p, &leaf).unwrap().path).unwrap(),
        leaf.save_family.unwrap(),
    )
    .unwrap();
    assert_eq!(
        lg.find_fingerprint(&fp),
        Some(SlotRef::Box {
            box_index: 0,
            slot: 0
        })
    );
    let col = pokedex::build(&conn, p).unwrap();
    assert_eq!(col.stats.total_pokemon, 3, "moved, not duplicated");
    assert_eq!(
        col.pokemon
            .iter()
            .filter(|o| o.pokemon.fingerprint == fp)
            .count(),
        1
    );
}

#[test]
fn rom_hacks_are_detected_and_protected() {
    use pokemon_center_lib::library::hacks;
    let tmp = tempfile::tempdir().unwrap();
    let state = AppState::init_at(tmp.path().join("Pokemon Center")).unwrap();
    let p = &state.paths;
    // Radical Red keeps FireRed's header code; Emerald Kaizo keeps Emerald's.
    fs::write(
        p.games
            .join("Game Boy Advance/Pokemon Radical Red v4.1.gba"),
        gba_stub(b"BPRE"),
    )
    .unwrap();
    fs::write(
        p.games.join("Game Boy Advance/Pokemon Emerald Kaizo.gba"),
        gba_stub(b"BPEE"),
    )
    .unwrap();
    let conn = state.db();
    scanner::scan(&conn, p, true).unwrap();
    let games = repo::list_games(&conn).unwrap();
    let rr = games
        .iter()
        .find(|g| g.hack.as_deref() == Some("Pokémon Radical Red"))
        .expect("Radical Red detected");
    assert_eq!(
        rr.catalog_key.as_deref(),
        Some("firered"),
        "launches and parses as its base game"
    );
    assert_eq!(rr.base_title.as_deref(), Some("Pokémon FireRed"));
    assert!(hacks::save_write_block(rr)
        .unwrap()
        .contains("change the save format"));
    let kaizo = games
        .iter()
        .find(|g| g.hack.as_deref() == Some("Pokémon Emerald Kaizo"))
        .unwrap();
    assert!(
        hacks::save_write_block(kaizo)
            .unwrap()
            .contains("Transfers are off"),
        "opt-in required"
    );

    // A Kaizo save in vanilla Emerald format passes the base-format check.
    let mut em = Gen3Save::parse(blank_save(Gen3Game::Emerald, 3, None), None).unwrap();
    em.set_box_slot(0, 0, Some(&make(&MonSpec::default())))
        .unwrap();
    let parsed = pokemon_center_lib::pokemon::formats::parse_save(
        em.bytes().to_vec(),
        kaizo.save_family.unwrap(),
    )
    .unwrap();
    assert!(hacks::check_save(kaizo, &parsed).matches_base_format);
    assert!(
        !hacks::check_save(rr, &parsed).matches_base_format,
        "known-modified hacks never qualify"
    );
}
