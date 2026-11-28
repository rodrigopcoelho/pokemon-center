//! "My Pokédex": aggregates every individual Pokémon across all supported saves
//! and the Vault, and derives collection statistics.
//!
//! Individuals and species are counted separately: three Pikachu are three
//! Pokémon but one collected species. Eggs count as individuals but not as
//! collected species.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{params, Connection};
use serde::Serialize;

use super::data::{data, NATIONAL_DEX_MAX};
use super::formats::{parse_save, ParsedSave, SlotRef, TrainerSummary};
use super::model::Pokemon;
use crate::app::paths::Paths;
use crate::database::repository::{self as repo, now};
use crate::error::Result;
use crate::library::game::Game;
use crate::saves::manager;
use crate::vault::storage;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedLocation {
    /// "save" | "vault"
    pub kind: String,
    pub game_id: Option<String>,
    pub game_title: Option<String>,
    pub label: String,
    pub slot: Option<SlotRef>,
    pub vault_id: Option<String>,
    pub vault_box: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnedPokemon {
    /// Unique key for this record within the collection.
    pub key: String,
    pub pokemon: Pokemon,
    pub location: OwnedLocation,
    pub first_seen_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveStatus {
    pub game_id: String,
    pub title: String,
    /// ok | missing | unsupported | error
    pub status: String,
    pub message: Option<String>,
    pub trainer: Option<TrainerSummary>,
    pub count: usize,
    pub dex_owned: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CollectionStats {
    pub total_pokemon: usize,
    pub unique_species: usize,
    pub shiny_pokemon: usize,
    pub shiny_species: usize,
    pub eggs: usize,
    pub in_vault: usize,
    pub in_saves: usize,
    pub national_dex_size: u16,
    pub completion_percent: f32,
    pub by_generation: BTreeMap<u8, GenerationStat>,
    pub by_game: Vec<GameStat>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GenerationStat {
    pub pokemon: usize,
    pub species: usize,
    pub species_total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStat {
    pub label: String,
    pub game_id: Option<String>,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub pokemon: Vec<OwnedPokemon>,
    pub saves: Vec<SaveStatus>,
    pub stats: CollectionStats,
    pub collected_species: Vec<u16>,
    pub shiny_species: Vec<u16>,
    pub generated_at: String,
}

/// Parse a game's save, if it has a supported format and a save file.
#[allow(clippy::result_large_err)]
pub fn load_game_save(
    paths: &Paths,
    game: &Game,
) -> std::result::Result<(ParsedSave, String), SaveStatus> {
    let status = |s: &str, m: Option<String>| SaveStatus {
        game_id: game.id.clone(),
        title: game.title.clone(),
        status: s.into(),
        message: m,
        trainer: None,
        count: 0,
        dex_owned: 0,
    };
    let Some(family) = game.save_family else {
        return Err(status(
            "unsupported",
            Some(format!(
                "Save reading for {} is not supported yet.",
                game.title
            )),
        ));
    };
    let Some(save) = manager::find_save(paths, game) else {
        return Err(status(
            "missing",
            Some("No save file yet. Play the game and save in-game.".into()),
        ));
    };
    let bytes = match std::fs::read(&save.path) {
        Ok(b) => b,
        Err(e) => return Err(status("error", Some(e.to_string()))),
    };
    match parse_save(bytes, family) {
        Ok(p) => Ok((p, save.path)),
        Err(e) => Err(status("error", Some(e.message))),
    }
}

pub fn build(conn: &Connection, paths: &Paths) -> Result<Collection> {
    let games = repo::list_games(conn)?;
    let mut owned = Vec::new();
    let mut saves = Vec::new();

    for g in games.iter().filter(|g| !g.missing) {
        if g.save_family.is_none() {
            continue;
        }
        match load_game_save(paths, g) {
            Ok((parsed, _)) => {
                let mut count = 0;
                for m in parsed.all_mons() {
                    count += 1;
                    owned.push(OwnedPokemon {
                        key: format!("save:{}:{}", g.id, slot_key(&m.location)),
                        pokemon: m.pokemon.clone(),
                        location: OwnedLocation {
                            kind: "save".into(),
                            game_id: Some(g.id.clone()),
                            game_title: Some(g.title.clone()),
                            label: m.location_label.clone(),
                            slot: Some(m.location),
                            vault_id: None,
                            vault_box: None,
                        },
                        first_seen_at: None,
                    });
                }
                saves.push(SaveStatus {
                    game_id: g.id.clone(),
                    title: g.title.clone(),
                    status: "ok".into(),
                    message: (!parsed.warnings.is_empty()).then(|| parsed.warnings.join(" ")),
                    trainer: Some(parsed.trainer.clone()),
                    count,
                    dex_owned: parsed.pokedex_owned.len(),
                });
            }
            Err(s) => saves.push(s),
        }
    }

    let boxes: HashMap<i64, String> = crate::vault::boxes::list(conn)?
        .into_iter()
        .map(|b| (b.id, b.name))
        .collect();
    for v in storage::list(conn, None)? {
        owned.push(OwnedPokemon {
            key: format!("vault:{}", v.id),
            pokemon: v.pokemon,
            location: OwnedLocation {
                kind: "vault".into(),
                game_id: None,
                game_title: None,
                label: format!(
                    "Vault · {} · slot {}",
                    boxes.get(&v.box_id).cloned().unwrap_or_default(),
                    v.slot + 1
                ),
                slot: None,
                vault_id: Some(v.id),
                vault_box: Some(v.box_id),
            },
            first_seen_at: None,
        });
    }

    update_log(conn, &mut owned)?;
    let (stats, collected, shiny) = statistics(&owned);
    Ok(Collection {
        pokemon: owned,
        saves,
        stats,
        collected_species: collected,
        shiny_species: shiny,
        generated_at: now(),
    })
}

fn slot_key(s: &SlotRef) -> String {
    match s {
        SlotRef::Party { index } => format!("p{index}"),
        SlotRef::Box { box_index, slot } => format!("b{box_index}s{slot}"),
    }
}

/// Record first/last sighting per fingerprint (drives "Recently collected").
fn update_log(conn: &Connection, owned: &mut [OwnedPokemon]) -> Result<()> {
    // Read the whole log once; write only new Pokémon or ones that moved, so an
    // unchanged collection costs no disk writes on every refresh.
    let mut known: HashMap<String, (String, String, String)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT fingerprint, first_seen_at, last_location, nickname FROM collection_log",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?)))
        })?;
        for r in rows {
            let (fp, v) = r?;
            known.insert(fp, v);
        }
    }
    let t = now();
    let mut pending = Vec::new();
    for o in owned.iter_mut() {
        match known.get(&o.pokemon.fingerprint) {
            Some((first, loc, nick)) => {
                o.first_seen_at = Some(first.clone());
                if *loc != o.location.label || *nick != o.pokemon.nickname {
                    pending.push(&*o);
                }
            }
            None => {
                o.first_seen_at = Some(t.clone());
                pending.push(&*o);
            }
        }
    }
    if pending.is_empty() {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    for o in pending {
        tx.execute(
            "INSERT INTO collection_log (fingerprint, species, nickname, shiny, first_seen_at, last_seen_at, last_location)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5, ?6)
             ON CONFLICT(fingerprint) DO UPDATE SET species=excluded.species, nickname=excluded.nickname,
                last_seen_at=excluded.last_seen_at, last_location=excluded.last_location",
            params![o.pokemon.fingerprint, o.pokemon.species, o.pokemon.nickname, o.pokemon.shiny, t, o.location.label],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn statistics(owned: &[OwnedPokemon]) -> (CollectionStats, Vec<u16>, Vec<u16>) {
    let d = data();
    let mut species = BTreeSet::new();
    let mut shiny_species = BTreeSet::new();
    let mut by_gen: BTreeMap<u8, (usize, BTreeSet<u16>)> = BTreeMap::new();
    let mut by_game: BTreeMap<String, (Option<String>, usize)> = BTreeMap::new();
    let mut stats = CollectionStats {
        national_dex_size: NATIONAL_DEX_MAX,
        ..Default::default()
    };
    for o in owned {
        let p = &o.pokemon;
        stats.total_pokemon += 1;
        if o.location.kind == "vault" {
            stats.in_vault += 1;
        } else {
            stats.in_saves += 1;
        }
        let game_label = o
            .location
            .game_title
            .clone()
            .unwrap_or_else(|| "Pokémon Vault".into());
        let e = by_game
            .entry(game_label)
            .or_insert((o.location.game_id.clone(), 0));
        e.1 += 1;
        if p.is_egg {
            stats.eggs += 1;
            continue;
        }
        if p.shiny {
            stats.shiny_pokemon += 1;
            shiny_species.insert(p.species);
        }
        species.insert(p.species);
        let gen = d.species(p.species).map(|s| s.gen).unwrap_or(0);
        let g = by_gen.entry(gen).or_default();
        g.0 += 1;
        g.1.insert(p.species);
    }
    for s in &d.species {
        by_gen.entry(s.gen).or_default();
    }
    stats.by_generation = by_gen
        .into_iter()
        .filter(|(g, _)| *g > 0)
        .map(|(g, (n, set))| {
            (
                g,
                GenerationStat {
                    pokemon: n,
                    species: set.len(),
                    species_total: d.species.iter().filter(|s| s.gen == g).count(),
                },
            )
        })
        .collect();
    stats.unique_species = species.len();
    stats.shiny_species = shiny_species.len();
    stats.completion_percent = species.len() as f32 * 100.0 / NATIONAL_DEX_MAX as f32;
    let mut games: Vec<GameStat> = by_game
        .into_iter()
        .map(|(label, (id, count))| GameStat {
            label,
            game_id: id,
            count,
        })
        .collect();
    games.sort_by_key(|g| std::cmp::Reverse(g.count));
    stats.by_game = games;
    (
        stats,
        species.into_iter().collect(),
        shiny_species.into_iter().collect(),
    )
}

/// Is a fingerprint present in any library save? Returns where.
pub fn locate_in_saves(
    conn: &Connection,
    paths: &Paths,
    fingerprint: &str,
) -> Result<Option<String>> {
    for g in repo::list_games(conn)?
        .iter()
        .filter(|g| g.save_family.is_some() && !g.missing)
    {
        if let Ok((parsed, _)) = load_game_save(paths, g) {
            if let Some(m) = parsed
                .all_mons()
                .find(|m| m.pokemon.fingerprint == fingerprint)
            {
                return Ok(Some(format!("{} ({})", g.title, m.location_label)));
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::formats::gen3::pk3::{fixtures::*, Pk3};

    fn owned(pid: u32, species_internal: u16, egg: bool, vault: bool) -> OwnedPokemon {
        let raw = make(&MonSpec {
            pid,
            species_internal,
            ivs: if egg { 1 << 30 } else { 0 },
            ..Default::default()
        });
        OwnedPokemon {
            key: pid.to_string(),
            pokemon: Pk3::from_bytes(&raw).unwrap().to_canonical(),
            location: OwnedLocation {
                kind: if vault { "vault" } else { "save" }.into(),
                game_id: (!vault).then(|| "g".into()),
                game_title: (!vault).then(|| "Pokémon Emerald".into()),
                label: String::new(),
                slot: None,
                vault_id: None,
                vault_box: None,
            },
            first_seen_at: None,
        }
    }

    #[test]
    fn individuals_vs_species() {
        let list = vec![
            owned(1, 25, false, false),
            owned(2, 25, false, false),
            owned(3, 25, false, true),
            owned(4, 280, false, true),
            owned(5, 280, true, true),
        ];
        let (s, species, _) = statistics(&list);
        assert_eq!(s.total_pokemon, 5);
        assert_eq!(
            s.unique_species, 2,
            "three Pikachu are one species; eggs don't count"
        );
        assert_eq!(s.eggs, 1);
        assert_eq!(s.in_vault, 3);
        assert_eq!(species, vec![25, 255]);
        assert_eq!(s.by_generation[&1].pokemon, 3);
        assert_eq!(s.by_generation[&1].species, 1);
        assert_eq!(s.by_generation[&3].species, 1);
        assert_eq!(s.by_generation[&1].species_total, 151);
    }
}
