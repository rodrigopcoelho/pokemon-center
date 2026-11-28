//! Dump real backend responses for a library root as JSON, keyed by command
//! name. Used by the browser preview (`src/dev/mockIpc.ts`) to review the UI
//! without the Tauri shell:
//!
//!   cargo run --example dump_fixtures --features testkit -- /tmp/pc-demo ../src/dev/fixtures.json

use serde_json::{json, Map, Value};

use pokemon_center_lib::app::state::AppState;
use pokemon_center_lib::commands::{library, pokemon as pk};
use pokemon_center_lib::database::repository as repo;
use pokemon_center_lib::library::catalog::CATALOG;
use pokemon_center_lib::pokemon::{data::data, formats::capabilities, pokedex};
use pokemon_center_lib::transfer::{engine, transaction};
use pokemon_center_lib::vault::{boxes, storage};

fn main() {
    let mut args = std::env::args().skip(1);
    let root = args.next().expect("root");
    let out = args.next().expect("out file");
    let state = AppState::init_at(root.into()).unwrap();
    library::run_scan(&state).unwrap();
    let mut m = Map::new();
    let games = repo::list_games(&state.db()).unwrap();
    boxes::ensure_default(&state.db()).unwrap();
    m.insert("get_app_info".into(), json!({"version": env!("CARGO_PKG_VERSION"), "os": "linux", "paths": state.paths, "firstRun": false, "notices": []}));
    m.insert(
        "get_settings".into(),
        serde_json::to_value(state.settings()).unwrap(),
    );
    m.insert(
        "get_emulator_config".into(),
        serde_json::to_value(state.emulator_config()).unwrap(),
    );
    m.insert("list_games".into(), serde_json::to_value(&games).unwrap());
    m.insert(
        "list_catalog".into(),
        serde_json::to_value(CATALOG.to_vec()).unwrap(),
    );
    m.insert(
        "get_species_list".into(),
        serde_json::to_value(&data().species).unwrap(),
    );
    m.insert(
        "get_collection".into(),
        serde_json::to_value(pokedex::build(&state.db(), &state.paths).unwrap()).unwrap(),
    );
    m.insert(
        "get_emulator_status".into(),
        serde_json::to_value(library::emulator_status(&state).unwrap()).unwrap(),
    );
    m.insert(
        "list_vault_boxes".into(),
        serde_json::to_value(boxes::list(&state.db()).unwrap()).unwrap(),
    );
    m.insert(
        "list_vault_pokemon".into(),
        serde_json::to_value(storage::list(&state.db(), None).unwrap()).unwrap(),
    );
    m.insert(
        "list_transfers".into(),
        serde_json::to_value(transaction::list_records(&state.db(), 50).unwrap()).unwrap(),
    );
    m.insert("list_backups".into(), json!([]));
    m.insert("get_cached_achievements".into(), json!({}));
    m.insert("get_running_game".into(), Value::Null);
    m.insert("get_diagnostics".into(), json!({"capabilities": capabilities(), "storage": [], "logTail": ["(browser preview)"], "databaseVersion": 1, "retroarchRunning": false, "counts": {"games": games.len()}}));
    for g in &games {
        m.insert(
            format!("get_game_detail:{}", g.id),
            serde_json::to_value(library::game_detail(&state, &g.id).unwrap()).unwrap(),
        );
        if let Ok(sc) = pk::save_contents(&state, g.id.clone()) {
            // A preview for the first box Pokémon → Vault.
            if let Some(mon) = sc
                .save
                .boxes
                .iter()
                .flat_map(|b| b.slots.iter().flatten())
                .next()
            {
                let src = pk::resolve(
                    &state,
                    &pk::EndpointDto::Save {
                        game_id: g.id.clone(),
                        slot: Some(mon.location),
                    },
                )
                .unwrap();
                let dst = pk::resolve(
                    &state,
                    &pk::EndpointDto::Vault {
                        pokemon_id: None,
                        box_id: None,
                    },
                )
                .unwrap();
                let p = engine::preview(&state.db(), &src, &dst, &mon.pokemon.fingerprint).unwrap();
                m.insert(
                    format!("preview_transfer:{}", mon.pokemon.fingerprint),
                    serde_json::to_value(p).unwrap(),
                );
            }
            m.insert(
                format!("get_save_contents:{}", g.id),
                serde_json::to_value(sc).unwrap(),
            );
        }
    }
    std::fs::write(&out, serde_json::to_vec(&Value::Object(m)).unwrap()).unwrap();
    println!("wrote {out}");
}
