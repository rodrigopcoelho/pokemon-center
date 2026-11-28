# Contributing

## Ground rules
1. **Never commit personal data**: ROMs, saves, `.pk*` files, databases, credentials. `.gitignore` blocks the common extensions; check `git status` anyway.
2. **Data safety first.** Anything that writes a save must go through `transfer::engine` (or reuse its pattern): verified backup → in-memory image → verification → atomic write → re-hash. No silent overwrites.
3. **Don't claim support you haven't tested.** Update `pokemon::formats::capabilities()` only together with tests.
4. Business logic lives in Rust; React components call `src/lib/api.ts` only.

## Adding a save format (e.g. Gen I/II)
1. `src-tauri/src/pokemon/formats/genN/` with a parser, a native Pokémon type and a slot writer.
2. A `SaveFamily` variant, wired into `EditableSave` and `catalog.rs` entries.
3. Unit tests with synthetic fixtures (behind the `testkit` feature) covering checksums, round trips and slot writes.
4. Compatibility rules in `transfer/compatibility.rs`, then flip the capability row.

## Checks before a PR
```bash
cd src-tauri && cargo fmt && cargo clippy --all-targets && cargo test
cd .. && npm run typecheck && npm run build
```

## Regenerating reference data
Download PokéAPI CSVs (`data/v2/csv`) and run
`python3 -I scripts/gen_pokedata.py <csv_dir> src-tauri/data/pokedata.json`.
