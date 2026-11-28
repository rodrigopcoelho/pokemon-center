# Pokémon Center — Roadmap

Status legend: ✅ done & tested · 🟡 partial (see notes) · ⬜ not started

## Phase 1 — Foundation
- ✅ Rust / Tauri 2 application, React + TS + Tailwind frontend
- ✅ `~/Documents/Pokemon Center/` layout created on first launch
- ✅ settings.json (versioned) and SQLite DB with migrations
- ✅ Persistent sidebar navigation, Pokémon-Center design system
- ✅ Home page ("Welcome back, Trainer!")
- ✅ Linux CI build (AppImage / .deb) workflow

## Phase 2 — Game Library
- ✅ ROM scanning (GB, GBC, GBA, NDS headers; 3DS/Switch by filename)
- ✅ Catalog of mainline games (title, year, generation, platform, developer, region)
- ✅ Auto-organization: ROMs dropped in the wrong platform folder are moved (never modified, never overwritten)
- ✅ File watcher + manual rescan
- ✅ Manual metadata correction (per-game overrides)
- ✅ Release-year grouping, search, filters, sort, favorites, grid/list
- ✅ Game page with stats and PLAY GAME
- ✅ RetroArch detection (Flatpak, Steam, system, custom), cores, per-platform core choice
- ✅ Launch with centralized save/state directories, launch history & playtime tracking
- ✅ Box art from libretro-thumbnails (cached), user override via `Artwork/Games/<id>.png`

## Phase 3 — Pokémon Collection
- ✅ Save discovery (`Saves/<Platform>/<rom>.srm|.sav`, saves beside ROMs are organized)
- ✅ Save parsing for every generation up to Ultra Sun / Ultra Moon:
  Gen I (RBY), Gen II (GSC), Gen III (RSE, FRLG), Gen IV (DP, Pt, HGSS), Gen V (BW, B2W2), Gen VI (XY, ORAS), Gen VII (SM, USUM)
- ✅ Validated against 119 real Pokémon files (Gen I–VII) and a real Sun/Moon save (`tests/real_vectors.rs`, data not in repo)
- ✅ Canonical Pokémon model + native bytes
- ✅ Global Pokédex: National view (collected/missing/shiny), My Pokémon, Statistics
- ✅ Pokémon detail page
- ⬜ Japanese / Korean Gen I–II saves
- ⬜ In-game Pokédex counts for Gen IV+

## Phase 4 — Vault
- ✅ Vault storage (SQLite, native bytes preserved), boxes (create/rename/delete-empty/move)
- ✅ Export and import `.pk1`–`.pk7` (PKHeX-compatible decrypted files for Gen III+) with duplicate detection

## Phase 5 — Transfers
- ✅ Same-generation transfers (save ⇄ Vault ⇄ save) for Gen I, II, III, IV, V and VI
- 🟡 Gen VII is read-only (saves are signed with a key Pokémon Center does not include)
- ✅ Compatibility validation per game (species, moves, items, forms) with explanations
- ✅ Write-ahead journal, verified backups, atomic writes, rollback, crash recovery
- ✅ Transfer history
- 🟡 PC boxes only. Party slots are read-only (party compaction + stat recalculation not yet implemented); deposit in-game first.
- ⬜ Pokédex "caught" flag registration in the destination save (games register traded Pokémon; we currently do not touch Pokédex flags)
- ⬜ Cross-generation conversions (Time Capsule I⇄II, Pal Park III→IV, Poké Transfer IV→V, Transporter V→VI, I/II→VII)

## ROM hacks
- ✅ Catalog of popular hacks (Radical Red, Unbound, Emerald Kaizo, Crystal Clear, Renegade Platinum, Blaze Black 2 …), detected by file name
- ✅ Any game can be marked as a hack manually (name + base game)
- ✅ Launch with the base game's core; generated covers; "ROM hacks" filter and section
- ✅ Saves read with the base layout; hacks known to change the format are always read-only
- ✅ Transfers only after a strict base-format check **and** an explicit per-game opt-in
- ⬜ Native support for expanded engines (CFRU, pokeemerald-expansion, Polished Crystal)

## Phase 6 — Achievements & Polish
- ✅ RetroAchievements: credentials, connection test, game identification by ROM MD5 (GB/GBC/GBA), progress
- ✅ Controller navigation (Gamepad API + keyboard spatial navigation), large focus rings
- ✅ Animations (page transitions, cards, transfer), skeleton loaders, reduced-motion support
- ⬜ NDS RetroAchievements hashing (RA uses a custom NDS hash)
- ⬜ Localization (UI strings are centralized for later i18n; English only today)
- ⬜ Flatpak packaging (AppImage chosen: a Flatpak sandbox would need `--filesystem=xdg-documents` and `flatpak-spawn --host` to launch RetroArch, which removes most of its isolation)

## Phase 7 — Quality audit & Steam Deck release
- ✅ Least-privilege Tauri config (no asset protocol, no webview opener; validated Rust commands), strict CSP
- ✅ Library scan no longer holds the database lock while hashing; idle gamepad polling removed; Pokédex log writes only changes; artwork failure cache
- ✅ Data-integrity scenario tests (crash mid-transfer, failed writes, corrupted DB, duplicates, 25-round stress)
- ✅ Release AppImage built in Ubuntu 22.04, installer/uninstaller, desktop entry, Steam Non-Steam registration without editing `shortcuts.vdf`, Game Mode fullscreen
- ⬜ Verification on a physical Steam Deck (procedure in QA_REPORT.md)

## Known limitations (by design)
- Switch titles are listed in the library but cannot be launched through RetroArch (no libretro core). 3DS games need a 3DS core or a standalone emulator; their saves are found in Saves/Nintendo 3DS or in Citra/Azahar/Lime3DS folders.
- Loading an old emulator **save state** after a transfer reverts the in-game save; the UI warns about this.
- Legality checking validates structure and game rules, not encounter-level legality. Pokémon are moved, never edited.
