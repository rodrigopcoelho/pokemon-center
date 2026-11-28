#!/usr/bin/env python3
"""Generate src-tauri/data/pokedata.json from PokeAPI CSV files.

PokeAPI (https://github.com/PokeAPI/pokeapi) data is BSD-3-Clause licensed.
Only factual reference data (names, numbers, types, index tables) is extracted.
No artwork is bundled; sprites are downloaded at runtime into the user's
Documents folder and are never committed to the repository.

Usage:
    python3 -I scripts/gen_pokedata.py <csv_dir> <output.json>

Fetch the CSVs from:
    https://github.com/PokeAPI/pokeapi/tree/master/data/v2/csv
"""
import csv
import json
import os
import sys

EN = 9
GEN3_VERSIONS = {"ruby": 7, "sapphire": 8, "emerald": 9, "firered": 10, "leafgreen": 11}


def rows(csv_dir, name):
    with open(os.path.join(csv_dir, name + ".csv"), newline="", encoding="utf-8") as fh:
        yield from csv.DictReader(fh)


def names(csv_dir, name, key):
    out = {}
    for r in rows(csv_dir, name):
        if int(r["local_language_id"]) == EN:
            out[int(r[key])] = r["name"]
    return out


def main(csv_dir, out_path):
    species_names = names(csv_dir, "pokemon_species_names", "pokemon_species_id")
    type_names = names(csv_dir, "type_names", "type_id")
    move_names = names(csv_dir, "move_names", "move_id")
    ability_names = names(csv_dir, "ability_names", "ability_id")
    item_names = names(csv_dir, "item_names", "item_id")
    nature_names = names(csv_dir, "nature_names", "nature_id")
    location_names = names(csv_dir, "location_names", "location_id")

    # Default pokemon id for each species (pokemon.id == species id for defaults).
    default_pokemon = {}
    for r in rows(csv_dir, "pokemon"):
        if r["is_default"] == "1":
            default_pokemon[int(r["species_id"])] = int(r["id"])

    types_by_pokemon = {}
    for r in rows(csv_dir, "pokemon_types"):
        types_by_pokemon.setdefault(int(r["pokemon_id"]), []).append((int(r["slot"]), int(r["type_id"])))

    # Current abilities by slot, then apply Gen III historical overrides.
    abilities_now = {}
    for r in rows(csv_dir, "pokemon_abilities"):
        abilities_now.setdefault(int(r["pokemon_id"]), {})[int(r["slot"])] = int(r["ability_id"])
    past = {}
    for r in rows(csv_dir, "pokemon_abilities_past"):
        gen = int(r["generation_id"])
        if gen < 3:
            continue
        pid, slot = int(r["pokemon_id"]), int(r["slot"])
        cur = past.setdefault(pid, {}).get(slot)
        if cur is None or gen < cur[0]:
            past[pid][slot] = (gen, int(r["ability_id"]) if r["ability_id"] else None)

    species = []
    for r in rows(csv_dir, "pokemon_species"):
        sid = int(r["id"])
        pid = default_pokemon.get(sid, sid)
        t = [type_names[tid] for _, tid in sorted(types_by_pokemon.get(pid, []))]
        abil = dict(abilities_now.get(pid, {}))
        for slot, (_, aid) in past.get(pid, {}).items():
            if aid is None:
                abil.pop(slot, None)
            else:
                abil[slot] = aid
        gen3_abilities = [abil.get(1, 0), abil.get(2, 0)] if sid <= 386 else []
        species.append({
            "dex": sid,
            "name": species_names.get(sid, r["identifier"]),
            "gen": int(r["generation_id"]),
            "types": t,
            "genderRate": int(r["gender_rate"]),
            "growthRate": int(r["growth_rate_id"]),
            "legendary": r["is_legendary"] == "1",
            "mythical": r["is_mythical"] == "1",
            "gen3Abilities": gen3_abilities,
        })
    species.sort(key=lambda s: s["dex"])

    moves = {}
    for r in rows(csv_dir, "moves"):
        mid = int(r["id"])
        if mid > 10000:
            continue
        moves[mid] = {
            "name": move_names.get(mid, r["identifier"]),
            "type": type_names.get(int(r["type_id"]), "?") if r["type_id"] else "?",
            "pp": int(r["pp"]) if r["pp"] else 0,
            "gen": int(r["generation_id"]),
        }

    abilities = {aid: n for aid, n in ability_names.items() if aid < 10000}

    pocket_by_category = {int(r["id"]): int(r["pocket_id"]) for r in rows(csv_dir, "item_categories")}
    item_pocket = {}
    item_ident = {}
    for r in rows(csv_dir, "items"):
        iid = int(r["id"])
        item_ident[iid] = r["identifier"]
        item_pocket[iid] = pocket_by_category.get(int(r["category_id"]), 0) if r["category_id"] else 0
    # Held-item tables per generation (2..7): game index -> name / key-item flag.
    items_by_gen = {g: {} for g in range(2, 8)}
    for r in rows(csv_dir, "item_game_indices"):
        gen = int(r["generation_id"])
        if gen not in items_by_gen:
            continue
        iid, idx = int(r["item_id"]), int(r["game_index"])
        items_by_gen[gen][idx] = {
            "name": item_names.get(iid, item_ident.get(iid, str(iid))),
            "key": item_pocket.get(iid) == 8,
        }

    natures = [None] * 25
    for r in rows(csv_dir, "natures"):
        natures[int(r["game_index"])] = nature_names[int(r["id"])]

    growth = {}
    for r in rows(csv_dir, "experience"):
        growth.setdefault(int(r["growth_rate_id"]), [0] * 100)[int(r["level"]) - 1] = int(r["experience"])

    # Gen III internal species index -> national dex number.
    gen3_index = {}
    for r in rows(csv_dir, "pokemon_game_indices"):
        if int(r["version_id"]) == GEN3_VERSIONS["emerald"]:
            pid = int(r["pokemon_id"])
            if pid <= 386:
                gen3_index[int(r["game_index"])] = pid
    internal_to_national = [0] * 440
    for idx, dex in gen3_index.items():
        if idx < len(internal_to_national):
            internal_to_national[idx] = dex

    # Gen I internal species index -> national dex (Red/Blue order).
    gen1_internal_to_national = [0] * 256
    for r in rows(csv_dir, "pokemon_game_indices"):
        if int(r["version_id"]) == 1 and int(r["pokemon_id"]) <= 151:
            gen1_internal_to_national[int(r["game_index"])] = int(r["pokemon_id"])

    # Met-location names per generation (2..7).
    locations_by_gen = {g: {} for g in range(2, 8)}
    for r in rows(csv_dir, "location_game_indices"):
        gen = int(r["generation_id"])
        if gen in locations_by_gen:
            lid = int(r["location_id"])
            locations_by_gen[gen].setdefault(int(r["game_index"]), location_names.get(lid, str(lid)))

    data = {
        "source": "PokeAPI (BSD-3-Clause) - generated by scripts/gen_pokedata.py",
        "species": species,
        "moves": moves,
        "abilities": abilities,
        "itemsByGen": items_by_gen,
        "natures": natures,
        "growth": growth,
        "gen3InternalToNational": internal_to_national,
        "locationsByGen": locations_by_gen,
        "gen1InternalToNational": gen1_internal_to_national,
    }
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(data, fh, ensure_ascii=False, separators=(",", ":"))
    print(f"species={len(species)} moves={len(moves)} "
          f"items/gen={ {g: len(v) for g, v in items_by_gen.items()} } "
          f"locations/gen={ {g: len(v) for g, v in locations_by_gen.items()} } "
          f"gen1 mapped={sum(1 for x in gen1_internal_to_national if x)}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    main(sys.argv[1], sys.argv[2])
