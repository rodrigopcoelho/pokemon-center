//! Transfer compatibility rules. Every check produces a human explanation;
//! blocking checks prevent the transfer.
//!
//! Same-format transfers move native bytes verbatim, so a Pokémon is never
//! altered. The checks make sure it can exist in the destination game and that
//! the data is intact. Full encounter-level legality analysis is out of scope.

use serde::Serialize;

use crate::pokemon::data::data;
use crate::pokemon::formats::gen3::pk3::Pk3;
use crate::pokemon::formats::{decode_native, SaveFamily, SlotRef};
use crate::pokemon::model::{NativeFormat, NativePokemon, Pokemon};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub label: String,
    pub ok: bool,
    /// When false and `ok` is false, this is a warning rather than a blocker.
    pub blocking: bool,
    pub detail: String,
}

impl Check {
    pub fn pass(label: &str, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ok: true,
            blocking: true,
            detail: detail.into(),
        }
    }
    pub fn fail(label: &str, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ok: false,
            blocking: true,
            detail: detail.into(),
        }
    }
    pub fn warn(label: &str, detail: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ok: false,
            blocking: false,
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Context {
    pub source_family: Option<SaveFamily>,
    pub source_slot: Option<SlotRef>,
    /// None = Vault.
    pub dest_family: Option<SaveFamily>,
    pub dest_format: NativeFormat,
    /// Name of the ROM hack the Pokémon comes from / goes to, if any.
    pub source_hack: Option<String>,
    pub dest_hack: Option<String>,
}

fn frlg_or_emerald(f: Option<SaveFamily>) -> bool {
    matches!(
        f,
        Some(SaveFamily::Gen3Emerald) | Some(SaveFamily::Gen3FireRedLeafGreen)
    )
}

pub fn evaluate(native: &NativePokemon, ctx: &Context) -> Vec<Check> {
    let mut checks = Vec::new();

    if let Some(SlotRef::Party { .. }) = ctx.source_slot {
        checks.push(Check::fail(
            "Storage location",
            "This Pokémon is in the party. Deposit it into a PC box in-game and save, then transfer it from the box. \
             (Writing party data would require recalculating stats and compacting the party, which is not implemented yet.)",
        ));
    } else {
        checks.push(Check::pass("Storage location", "Stored in a PC box."));
    }

    if native.format != ctx.dest_format {
        checks.push(Check::fail(
            "Generation compatibility",
            format!(
                "Moving a Generation {} Pokémon into a Generation {} game requires a format conversion (like Pal Park or Poké Transfer) that has not been implemented and tested yet.",
                native.format.generation(),
                ctx.dest_format.generation()
            ),
        ));
        return checks;
    }
    checks.push(Check::pass(
        "Generation compatibility",
        format!(
            "Generation {} → Generation {}: the data is moved verbatim, nothing is converted.",
            native.format.generation(),
            ctx.dest_format.generation()
        ),
    ));

    let pokemon = match decode_native(native) {
        Ok(p) => p,
        Err(e) => {
            checks.push(Check::fail("Data integrity", e.message));
            return checks;
        }
    };
    if pokemon.checksum_valid {
        checks.push(Check::pass("Data integrity", "Data verified."));
    } else {
        checks.push(Check::fail(
            "Data integrity",
            "The Pokémon's data is corrupted (checksum or species invalid).",
        ));
    }
    if native.format == NativeFormat::Pk3 {
        if let Some(pk) = Pk3::from_bytes(&native.bytes) {
            if pk.is_bad_egg() {
                checks.push(Check::fail("Bad Egg", "Bad Eggs cannot be traded."));
            }
            if pk.national_species() == 0 {
                checks.push(Check::fail(
                    "Species",
                    format!(
                        "Internal species #{} does not exist in Generation III.",
                        pk.species_internal()
                    ),
                ));
            }
        }
    }

    for (label, family) in [
        ("Source", ctx.source_family),
        ("Destination", ctx.dest_family),
    ] {
        if let Some(f) = family {
            evaluate_game(&pokemon, f, label, &mut checks);
        }
    }
    if ctx.dest_family.is_none() {
        evaluate_moves_items(&pokemon, native.format.generation(), None, &mut checks);
        if pokemon.species == 0 {
            checks.push(Check::fail("Species", "Unknown species."));
        }
    }

    // FireRed/LeafGreen and Emerald refuse to trade Mew or Deoxys unless they
    // carry the event ("fateful encounter") flag.
    if native.format == NativeFormat::Pk3
        && (pokemon.species == 151 || pokemon.species == 386)
        && !pokemon.fateful_encounter
        && (frlg_or_emerald(ctx.source_family) || frlg_or_emerald(ctx.dest_family))
    {
        checks.push(Check::fail(
            "Event Pokémon",
            format!(
                "{} without the event flag cannot be traded to or from FireRed, LeafGreen or Emerald.",
                pokemon.species_name
            ),
        ));
    }

    if native.format.generation() >= 3 && pokemon.evs.total() > 510 {
        checks.push(Check::warn(
            "Effort values",
            format!(
                "EV total is {} (the games cap at 510). It is moved unchanged.",
                pokemon.evs.total()
            ),
        ));
    }
    if pokemon.is_egg {
        checks.push(Check::warn(
            "Egg",
            "This is an Egg. It will hatch with its original trainer's data intact.",
        ));
    }
    if let Some(h) = &ctx.source_hack {
        checks.push(Check::warn(
            "ROM hack",
            format!("This Pokémon comes from the ROM hack \"{h}\". It may have stats, moves or data that the official games never produce."),
        ));
    }
    if let Some(h) = &ctx.dest_hack {
        checks.push(Check::warn(
            "ROM hack",
            format!("The destination is the ROM hack \"{h}\". Hacks can change game data; the Pokémon is written exactly as it is."),
        ));
    }
    checks
}

/// Species / move / item / form limits of one specific game.
fn evaluate_game(p: &Pokemon, family: SaveFamily, side: &str, checks: &mut Vec<Check>) {
    let lim = family.limits();
    let game = family.label();
    if p.species == 0 || p.species > lim.max_species {
        checks.push(Check::fail(
            "Species",
            format!("{} does not exist in {game}.", p.species_name),
        ));
    } else if side == "Destination" {
        checks.push(Check::pass(
            "Species",
            format!("{} exists in {game}.", p.species_name),
        ));
    }
    evaluate_moves_items(p, family.generation(), Some(family), checks);
    let form = p
        .form
        .as_deref()
        .and_then(|f| f.strip_prefix("Form "))
        .and_then(|n| n.parse::<u8>().ok())
        .unwrap_or(0);
    if form != 0 {
        let blocked = match family {
            SaveFamily::Gen4DiamondPearl => matches!(p.species, 479 | 487 | 492),
            SaveFamily::Gen5BlackWhite => matches!(p.species, 641 | 642 | 645 | 646),
            SaveFamily::Gen6XY => p.species == 25,
            _ => false,
        };
        if blocked {
            checks.push(Check::fail(
                "Form",
                format!("{} in this form does not exist in {game}.", p.species_name),
            ));
        }
    }
}

fn evaluate_moves_items(
    p: &Pokemon,
    generation: u8,
    family: Option<SaveFamily>,
    checks: &mut Vec<Check>,
) {
    let d = data();
    // Without a destination game (Vault), use the widest game of the generation.
    let gen_max_move = match generation {
        1 => 165,
        2 => 251,
        3 => 354,
        4 => 467,
        5 => 559,
        6 => 621,
        _ => 728,
    };
    let max_move = family.map(|f| f.limits().max_move).unwrap_or(gen_max_move);
    let game = family.map(|f| f.label()).unwrap_or("the destination");
    let ids: Vec<u16> = p.moves.iter().map(|m| m.id).collect();
    let mut dedup = ids.clone();
    dedup.sort();
    dedup.dedup();
    if ids.is_empty() {
        checks.push(Check::fail("Moves", "The Pokémon knows no moves."));
    } else if let Some(m) = p.moves.iter().find(|m| m.id > max_move) {
        checks.push(Check::fail(
            "Moves",
            format!("It knows {}, which does not exist in {game}.", m.name),
        ));
    } else if dedup.len() != ids.len() {
        checks.push(Check::fail("Moves", "It knows the same move twice."));
    } else if family.is_some() && !checks.iter().any(|c| c.label == "Moves") {
        checks.push(Check::pass("Moves", format!("All moves exist in {game}.")));
    }

    if generation < 2 || checks.iter().any(|c| c.label == "Held item") {
        return;
    }
    let max_item = family.map(|f| f.limits().max_item).unwrap_or(u16::MAX);
    match &p.held_item {
        None => checks.push(Check::pass("Held item", "No held item.")),
        Some(it) => match d.item(generation, it.id) {
            Some(i) if i.key => checks.push(Check::fail(
                "Held item",
                format!("{} is a Key Item and cannot be held or traded.", i.name),
            )),
            Some(i) if it.id <= max_item => checks.push(Check::pass(
                "Held item",
                format!("{} exists in {game}.", i.name),
            )),
            _ => checks.push(Check::fail(
                "Held item",
                format!("{} does not exist in {game}.", it.name),
            )),
        },
    }
}

pub fn blockers(checks: &[Check]) -> Vec<String> {
    checks
        .iter()
        .filter(|c| !c.ok && c.blocking)
        .map(|c| format!("{}: {}", c.label, c.detail))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pokemon::formats::gen3::pk3::fixtures::{make, MonSpec};

    fn ctx(dest: Option<SaveFamily>) -> Context {
        Context {
            source_family: None,
            source_slot: Some(SlotRef::Box {
                box_index: 0,
                slot: 0,
            }),
            dest_family: dest,
            dest_format: NativeFormat::Pk3,
            ..Default::default()
        }
    }

    fn native(spec: MonSpec) -> NativePokemon {
        NativePokemon {
            format: NativeFormat::Pk3,
            bytes: make(&spec).to_vec(),
        }
    }

    #[test]
    fn normal_pokemon_passes() {
        let c = evaluate(
            &native(MonSpec::default()),
            &ctx(Some(SaveFamily::Gen3Emerald)),
        );
        assert!(blockers(&c).is_empty(), "{c:?}");
    }

    #[test]
    fn blocks_key_items_bad_moves_party_and_event_mew() {
        let c = evaluate(
            &native(MonSpec {
                item: 259,
                ..Default::default()
            }),
            &ctx(None),
        ); // Mach Bike
        assert_eq!(blockers(&c).len(), 1);
        let c = evaluate(
            &native(MonSpec {
                moves: [84, 84, 0, 0],
                ..Default::default()
            }),
            &ctx(None),
        );
        assert_eq!(blockers(&c).len(), 1);
        let c = evaluate(
            &native(MonSpec {
                moves: [400, 0, 0, 0],
                ..Default::default()
            }),
            &ctx(None),
        );
        assert_eq!(blockers(&c).len(), 1);
        let mut cx = ctx(None);
        cx.source_slot = Some(SlotRef::Party { index: 0 });
        assert_eq!(
            blockers(&evaluate(&native(MonSpec::default()), &cx)).len(),
            1
        );
        let mew = MonSpec {
            species_internal: 151,
            ..Default::default()
        };
        assert_eq!(
            blockers(&evaluate(
                &native(mew),
                &ctx(Some(SaveFamily::Gen3FireRedLeafGreen))
            ))
            .len(),
            1
        );
        let mew_event = MonSpec {
            species_internal: 151,
            ribbons: 1 << 31,
            ..Default::default()
        };
        assert!(blockers(&evaluate(
            &native(mew_event),
            &ctx(Some(SaveFamily::Gen3Emerald))
        ))
        .is_empty());
        let mew = MonSpec {
            species_internal: 151,
            ..Default::default()
        };
        assert!(blockers(&evaluate(
            &native(mew),
            &ctx(Some(SaveFamily::Gen3RubySapphire))
        ))
        .is_empty());
    }

    #[test]
    fn blocks_corruption() {
        let mut n = native(MonSpec::default());
        n.bytes[0x40] ^= 0xFF;
        assert!(!blockers(&evaluate(&n, &ctx(None))).is_empty());
    }

    #[test]
    fn cross_generation_and_game_specific_limits() {
        use crate::pokemon::formats::gen45::pk::{encrypt45, fixtures::make as make45};
        let pk4 = NativePokemon {
            format: NativeFormat::Pk4,
            bytes: encrypt45(&make45(4, 1, 25, "")),
        };
        let mut c = ctx(Some(SaveFamily::Gen3Emerald));
        assert!(
            !blockers(&evaluate(&pk4, &c)).is_empty(),
            "Gen IV into Gen III is not possible"
        );
        c.dest_format = NativeFormat::Pk4;
        c.dest_family = Some(SaveFamily::Gen4DiamondPearl);
        assert!(blockers(&evaluate(&pk4, &c)).is_empty());
        // Rotom forms only exist from Platinum on.
        let mut rotom = make45(4, 7, 479, "");
        rotom[0x40] = 2 << 3;
        let c2 = crate::pokemon::formats::common::sum16(&rotom[8..136]);
        rotom[6..8].copy_from_slice(&c2.to_le_bytes());
        let rotom = NativePokemon {
            format: NativeFormat::Pk4,
            bytes: encrypt45(&rotom),
        };
        assert_eq!(blockers(&evaluate(&rotom, &c)).len(), 1);
        c.dest_family = Some(SaveFamily::Gen4Platinum);
        assert!(blockers(&evaluate(&rotom, &c)).is_empty());
    }

    #[test]
    fn hack_sources_warn() {
        let mut c = ctx(Some(SaveFamily::Gen3Emerald));
        c.source_hack = Some("Emerald Kaizo".into());
        let checks = evaluate(&native(MonSpec::default()), &c);
        assert!(blockers(&checks).is_empty());
        assert!(checks
            .iter()
            .any(|x| x.label == "ROM hack" && !x.ok && !x.blocking));
    }
}
