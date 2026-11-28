# Pokémon Center

A personal Pokémon game library, Pokédex, Vault and trading hub — built in Rust
(Tauri 2) for the Steam Deck.

* **Game library** — drop your own ROM dumps into `~/Documents/Pokemon Center/Games/`
  and they are identified from their cartridge headers, sorted into the right
  platform folder and shown on a shelf grouped by release year.
* **Play** — launches RetroArch (Flatpak, Steam, system or custom) with the right
  core, and keeps every save in `~/Documents/Pokemon Center/Saves/`.
* **My Pokédex** — every individual Pokémon across your saves and the Vault, the
  National Dex (collected / missing / shiny) and collection statistics.
* **Pokémon Vault** — boxes of Pokémon stored outside any game, preserving their
  original data byte-for-byte.
* **Transfers** — move a Pokémon between compatible saves and the Vault like a real
  trade: validated, backed up, atomic, journaled and never duplicated.
* **ROM hacks** — popular hacks are recognized by file name (or marked by hand), launch
  with their base game's core and show up in the Pokédex. Their saves stay read-only
  unless they match the base game's format exactly and you opt in.
* **RetroAchievements** — progress per game via the official Web API.

## Download

**[⬇ Download Pokémon Center for Steam Deck](https://github.com/rodrigopcoelho/pokemon-center/releases/latest/download/PokemonCenter-steamdeck.tar.gz)**
(x86_64 Linux / SteamOS, latest release) · [all releases](https://github.com/rodrigopcoelho/pokemon-center/releases)

Extract it on your Deck in Desktop Mode and double-click **Install Pokémon Center**.
See [Install on Steam Deck](#install-on-steam-deck).

> Pokémon Center is an unofficial fan project. Pokémon and all related names are
> trademarks of Nintendo, Game Freak and Creatures Inc. This project contains no
> game code, ROMs, BIOS files or game artwork. Use it only with games you own.

## What works today

| Area | Status |
|---|---|
| Library: GB, GBC, GBA, NDS (header ID), 3DS (header/filename), Switch (filename) | ✅ |
| Launch via RetroArch with centralized saves | ✅ (not Switch) |
| Save reading: **every main game from Red/Blue to Ultra Sun/Ultra Moon** | ✅ party + PC boxes |
| Transfers within a generation (save ⇄ Vault ⇄ save), PC boxes | ✅ Gen I–VI · Gen VII read-only |
| ROM hacks: detection, launching, read-only saves, opt-in transfers after a format check | ✅ |
| Cross-generation transfers (Pal Park, Poké Transfer, …) | ⬜ not yet |
| Japanese/Korean Gen I–II saves | ⬜ not yet |

See [ROADMAP.md](ROADMAP.md) for the full list and known limitations, and
[ARCHITECTURE.md](ARCHITECTURE.md) for how data safety is guaranteed.

## Your data

Everything personal lives in **`~/Documents/Pokemon Center/`**, created on first launch:

```
Games/<Platform>/     ROMs (never modified)
Saves/<Platform>/     battery saves (.srm) and save states written by RetroArch
Vault/Pokemon/        drop .pk3 files here to import; exports land in Exported/
Vault/Transfers/      transfer journals (crash recovery)
Data/                 pokemon-center.db, backups/, metadata/, logs/
Artwork/              cached sprites and box art; put your own covers in Artwork/Games/<game-id or key>.png
Settings/             settings.json, emulator-config.json
```

The repository never contains ROMs, saves, databases or credentials (see `.gitignore`).

## Install on Steam Deck

Full guide, including Game Mode controls, troubleshooting and uninstall:
**[STEAM_DECK_INSTALL.md](STEAM_DECK_INSTALL.md)**. In short:

1. In Desktop Mode, install **RetroArch** (Discover or Steam) and the mGBA,
   Gambatte and melonDS DS cores (Online Updater → Core Downloader).
2. [Download](https://github.com/rodrigopcoelho/pokemon-center/releases/latest/download/PokemonCenter-steamdeck.tar.gz)
   and extract `PokemonCenter-steamdeck.tar.gz`, then double-click
   **Install Pokémon Center**. It installs to `~/Applications/PokemonCenter`, adds a
   menu entry and offers to add itself to Steam as a Non-Steam Game.
3. Put ROMs in `~/Documents/Pokemon Center/Games/`. Switch to Game Mode and launch
   it from your library: it opens fullscreen and is fully controller-driven.

## Develop

Requirements: Rust (stable), Node 20+, and on Linux the Tauri prerequisites
(`webkit2gtk-4.1`, `libsoup3`, `librsvg`, …; see https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev                 # run the app (uses ~/Documents/Pokemon Center)
cd src-tauri && cargo test --all-features   # 83 unit, integration, integrity and stress tests
```

Work against a sandbox instead of your real Documents folder:

```bash
cd src-tauri && cargo run --example make_demo --features testkit -- /tmp/pc-demo
POKEMON_CENTER_ROOT=/tmp/pc-demo npm run tauri dev
```

The demo creates header-only ROM stubs (not playable) and synthetic Gen III saves.

Check the decoders against real Pokémon files (kept outside the repo):

```bash
cd src-tauri && PC_VECTORS=/path/to/pkm-files cargo test --test real_vectors -- --nocapture
```

Inspect a real save without modifying it:

```bash
cd src-tauri && cargo run --bin pc-inspect -- "/path/to/save.sav" emerald   # rby gs crystal rs emerald frlg dp pt hgss bw b2w2 xy oras sm usum
```

Measure performance on a synthetic library (300 ROMs, 1000 Vault Pokémon, full saves):

```bash
cd src-tauri && cargo run --release --example bench --features testkit
```

Build the optimized Steam Deck release (needs Docker; builds in Ubuntu 22.04 for
SteamOS glibc compatibility). Output: `release/PokemonCenter-<version>-steamdeck.tar.gz`
with the AppImage, installer, uninstaller and `SHA256SUMS`:

```bash
scripts/build-steamdeck-release.sh
```

Quality reports: [QA_REPORT.md](QA_REPORT.md), [SECURITY_AUDIT.md](SECURITY_AUDIT.md),
[PERFORMANCE_REPORT.md](PERFORMANCE_REPORT.md).

## Third-party data and services

* Pokémon names, types, moves, abilities, items and index tables: generated from
  [PokéAPI](https://github.com/PokeAPI/pokeapi) CSVs (BSD-3-Clause) by
  `scripts/gen_pokedata.py`.
* Save and Pokémon formats: researched from the [pret](https://github.com/pret)
  decompilation projects and the [PKHeX](https://github.com/kwsch/PKHeX) documentation
  of block layouts; the Gen I/II/IV glyph tables are generated from PKHeX's string
  converters (`scripts/gen_charmaps.py`). No PKHeX code is included.
* Sprites are downloaded at runtime from PokéAPI's sprite repository, box art from
  [libretro-thumbnails](https://github.com/libretro-thumbnails); both are cached
  locally and never committed.
* Dependency licenses: [THIRD_PARTY.md](THIRD_PARTY.md).

## License

MIT — see [LICENSE](LICENSE).
