# Pokémon Center — Architecture

This document records how Pokémon Center is built and *why*. It is the reference
for anyone (including future me) extending the app.

## 1. Goals that drive every decision

1. **Save files are precious.** No code path may silently overwrite, truncate or
   duplicate user data. Every destructive operation is preceded by a verified
   backup and is either fully applied or fully rolled back.
2. **Personal data never lives in the repository.** All user data lives under
   `~/Documents/Pokemon Center/`. The repo holds only source, docs and
   factual reference tables.
3. **Honesty about support.** A game format is only marked as supported once
   parsing, serialization and transfer are implemented *and* tested. The
   capability matrix lives in code (`pokemon::formats::capabilities()`) and is
   rendered in Settings → Advanced, so the UI can never claim more than the
   code does.
4. **Steam Deck first.** 1280×800, touch, D-pad/stick navigation, no hover-only
   affordances, readable at arm's length.

## 2. Technology stack and evaluation

| Layer | Choice | Why |
|---|---|---|
| App shell | **Tauri 2** | Native Rust backend, small binary (~10 MB vs ~150 MB Electron), uses the system WebKitGTK on Linux. |
| Business logic | **Rust** (2021 edition) | All parsing, transfers, file IO, DB and process control. The frontend never touches files directly. |
| Async | **Tokio** (via `tauri::async_runtime`) | Background scanning, HTTP, file watching. |
| Database | **SQLite via rusqlite (bundled)** | Synchronous, zero external deps, and — importantly — real ACID transactions that we can hold open while a save file is written. SQLx's async pool adds complexity without benefit for a single-user local DB. |
| Serialization | Serde / serde_json | Settings, IPC payloads, canonical Pokémon JSON. |
| HTTP | reqwest + rustls | Metadata, artwork and RetroAchievements. rustls avoids depending on the host's OpenSSL ABI (SteamOS is read-only and updated independently). |
| File watching | notify | inotify on Linux, FSEvents on macOS (dev). |
| UI | React 19 + TypeScript + Vite | |
| Styling | Tailwind CSS 4 | Design tokens declared once in `src/styles/index.css` (`@theme`). |
| Components | Hand-written shadcn-style primitives (`src/components/ui`) | shadcn/ui is a code generator, not a dependency; we keep the same pattern (local, owned components) without pulling Radix for every widget. |
| Motion | CSS keyframes/transitions (no JS animation library) | Framer Motion was tried first, but its `requestAnimationFrame`-driven animations can stall when the compositor throttles frames (observed in testing; gamescope can do the same), leaving pages or dialogs invisible. CSS animations are lighter and fail safe. All ≤ 250 ms, respect `prefers-reduced-motion` and the in-app "Reduce motion" setting. |
| Icons | lucide-react | ISC licensed. |

### Alternatives considered

* **Electron** — rejected: size, memory on a 16 GB handheld, and Rust would be a sidecar rather than the core.
* **Pure-Rust UI (egui / iced / Slint)** — viable and lighter, but the requested
  premium, animated, Pokémon-Center look is far cheaper to achieve and iterate
  with web tech. Rust remains the place for all logic, so this is a presentation
  choice only.
* **SQLx** — rejected in favour of rusqlite; see table.

## 3. Platform notes: SteamOS / Linux

* **Runtime dependency**: Tauri on Linux needs `webkit2gtk-4.1`. SteamOS 3.x
  ships it in the base image (it is used by Steam's own tooling); the AppImage
  bundles the rest.
* **Read-only root filesystem**: SteamOS resets `/usr` on updates, so we do
  **not** distribute via pacman. Distribution targets are:
  1. **AppImage** (primary) — built in Ubuntu 22.04 (glibc 2.35, older than
     SteamOS) by `scripts/build-steamdeck-release.sh`, installed by
     `packaging/steamdeck/install.sh` into `~/Applications/PokemonCenter`, with a
     desktop entry (`com.pokemoncenter.app`) and Steam registration through
     `steamos-add-to-steam` / `steam://addnonsteamgame` (never by editing
     `shortcuts.vdf`).
  2. Flatpak (future) — would require `--filesystem=xdg-documents` and
     `flatpak-spawn --host` to launch a host RetroArch.
* **RetroArch installs on SteamOS**, all detected, none assumed
  (`emulator/retroarch.rs`):
  * Flatpak `org.libretro.RetroArch` (Discover store, EmuDeck) — launched with
    `flatpak run org.libretro.RetroArch`, cores in
    `~/.var/app/org.libretro.RetroArch/config/retroarch/cores`.
  * Steam RetroArch (app 1118310) — binary in
    `~/.local/share/Steam/steamapps/common/RetroArch/`, cores in its `cores/`.
  * System / AppImage / custom — `retroarch` on `$PATH` or a user-configured path.
* **Game Mode**: Tauri windows run fine under gamescope. The app detects
  gamescope (`SteamGamepadUI`, `GAMESCOPE_WAYLAND_DISPLAY`,
  `XDG_CURRENT_DESKTOP=gamescope`) and goes fullscreen; otherwise it starts
  maximized. `WEBKIT_DISABLE_DMABUF_RENDERER=1` is set (unless already set) to
  avoid blank windows with WebKitGTK on some Mesa/gamescope combinations; Steam Input's default "Gamepad" template delivers both Gamepad API
  events (WebKitGTK ≥ 2.40 with libmanette) and, as a fallback, keyboard
  arrows/Enter/Escape. The UI handles both (see §8).
* **Development host**: the app is developed on macOS and built for Linux in
  CI (`.github/workflows/linux.yml`). All path logic goes through `dirs` and
  is platform-neutral; Linux-only code paths (`/proc`, Flatpak) are
  `cfg`-gated and degrade gracefully elsewhere.

## 4. Data layout (user side)

```
~/Documents/Pokemon Center/            (overridable: Settings → General)
├── Games/<Platform>/        ROMs, never modified. Auto-organized by platform.
├── Saves/<Platform>/        RetroArch savefile_directory / savestate_directory
├── Vault/
│   ├── Pokemon/             Drop .pk3 files here to import; exports land here
│   └── Transfers/           Write-ahead journals of in-flight transfers
├── Data/
│   ├── pokemon-center.db    SQLite: library, vault, transfer history, backups
│   ├── metadata/            Cached RetroAchievements / metadata JSON
│   ├── backups/<game>/      Timestamped save backups (+ sha256 in DB)
│   └── logs/
├── Artwork/{Games,Pokemon,Avatars}/   Downloaded / user-provided art cache
└── Settings/
    ├── settings.json
    └── emulator-config.json + retroarch-append.cfg (generated)
```

The location of the root is resolved once (`app/paths.rs`) from
`dirs::document_dir()`; a small bootstrap file in the OS config dir
(`~/.config/pokemon-center/location.json`) is used only if the user moves the
library elsewhere.

## 5. Backend module map (`src-tauri/src`)

```
app/         paths.rs (directory layout), config.rs (settings.json), state.rs (AppState)
database/    schema.rs (versioned migrations), repository.rs (typed queries), models.rs
library/     catalog.rs (known games), rom.rs (header identification),
             scanner.rs (scan + organize), watcher.rs (notify), metadata.rs (artwork)
emulator/    retroarch.rs (detection), cores.rs (core table), launcher.rs (process)
saves/       manager.rs (discovery), backup.rs (backups/restores), atomic.rs (fsync+rename)
pokemon/     data.rs (embedded reference tables), model.rs (canonical Pokémon),
             charmaps.rs (Gen I/II/IV glyph tables),
             formats/ — SaveImage trait + one module per generation:
               common.rs (CRCs, LCRNG crypt, block shuffle, UTF-16)
               gen12/ (PK1/PK2, packed box lists)   gen3/ (PK3, sector saves)
               gen45/ (PK4/PK5, DS saves)            gen67/ (PK6/PK7, 3DS block table)
             pokedex.rs (collection aggregation)
vault/       storage.rs (vault Pokémon), boxes.rs
transfer/    compatibility.rs (rules), transaction.rs (journal + recovery), engine.rs
achievements/retroachievements.rs
commands/    Tauri command handlers — thin; validate input, call services, map errors
artwork.rs   `pcart://` URI scheme: serves cached sprites/covers, fetching on miss
```

Commands are the only IPC surface. They return `Result<T, CommandError>` where
`CommandError` is a serializable `{ code, message }` so the UI can show precise,
human messages.

## 6. Pokémon data model

`pokemon::model::Pokemon` is the **canonical** representation used by the UI,
Pokédex and compatibility checks: species (national dex), nickname, OT, IDs,
PID, nature, ability, IVs/EVs, moves+PP, item, ribbons, markings, contest
stats, origin game, met data, ball, language, shiny, gender, egg status…

Alongside it, every stored Pokémon keeps its **native bytes** (`format` +
`raw`), e.g. the 80-byte encrypted PK3. Rationale:

* Conversion back into a game must be lossless. Re-encoding a canonical struct
  would risk dropping fields we do not model (unused bits, padding, Colosseum
  flags). Same-generation transfers therefore move native bytes **verbatim**.
* Cross-generation conversion (future) will be an explicit, tested
  `convert(from: Format, to: Format)` step that produces new native bytes and
  is shown to the user before committing.

The vault stores `raw`, `format`, a canonical JSON snapshot (for search) and a
`fingerprint` = `format:pid:otid` used for duplicate detection.

## 7. Transfer engine — safety design

Transfers move a Pokémon between **(save, box, slot)** and the **Vault** or
between two saves. The engine is a small state machine with a write-ahead
journal:

```
validate ─► journal(PREPARED) ─► backup(src,dst; sha256 verified)
        ─► build new save images in memory ─► re-parse & verify images
        ─► BEGIN sqlite tx (vault insert/delete + history row)
        ─► write dst atomically ─► write src atomically ─► re-read & hash-check
        ─► COMMIT ─► journal(COMMITTED) ─► done
   on any error: restore files from backups, ROLLBACK, journal(ROLLED_BACK)
```

* **Atomic writes**: write to `file.tmp-<txid>` in the same directory, `fsync`,
  `rename`, `fsync` the directory.
* **Verification of images** before writing: the new image must parse; every
  section checksum must be valid; the moved slot must be empty/filled as
  intended; *every other Pokémon slot must be byte-identical*.
* **Crash recovery**: on start-up, `transfer::transaction::recover()` reads any
  journal not marked final. If the DB row says COMMITTED the journal is
  finalized; otherwise every touched save whose hash equals its "after" hash is
  restored from the backup. Result: either the whole transfer happened, or none
  of it did.
* **Emulator guard**: a transfer is refused while RetroArch is running
  (detected via our own child process and `/proc` on Linux), because the
  emulator would overwrite the save from memory on exit.
* **Save-state caveat**: loading a save state created *before* a transfer
  restores the old in-game memory. The UI warns about this whenever save states
  exist for the game. This is a physical limitation, not something software can
  prevent.

### Formats per generation

| Gen | Stored form | Save integrity handled |
|---|---|---|
| I | list entry: species + 33-byte struct + OT + nickname | main checksum, bank checksums; uninitialized boxes are never written |
| II | list entry (0xFD = egg) + 32-byte struct + OT + nickname | banked boxes are authoritative; current-box copy kept in sync |
| III | 80-byte encrypted PK3 | per-sector checksums in the active slot |
| IV | 136-byte encrypted PK4 | newest valid partition per block, CRC-16 footer, HGSS box-change flags |
| V | 136-byte encrypted PK5 | per-box CRC, mirrored checksum table + its CRC |
| VI | 232-byte encrypted PK6 | BEEF block table CRC-16 |
| VII | 232-byte encrypted PK7 | read-only (RSA-signed checksum table) |

Gen I/II boxes are packed lists, so transfer verification compares box *contents*
(old list ± the moved Pokémon) instead of byte positions.

### ROM hacks

Hacks inherit the base game's save family. `library/hacks.rs` lists known hacks and
whether they are known to change the save format. A hack's save is written only if
(1) it is not known to change the format, (2) every Pokémon in it passes a strict
base-format check, and (3) the user enabled transfers for that game. Otherwise the
engine reports a blocking "read-only" check.

### Compatibility rules

Same-generation transfers keep the PK3 bytes untouched, so a Pokémon that was
legitimate in its source stays exactly as legitimate. Checks performed:

* PK3 checksum valid, not a Bad Egg, species present and in range.
* Moves in range 1–354, no duplicates; held item exists in Gen III and is not a
  Key Item; ability slot valid for the species.
* Mew and Deoxys must carry the "fateful encounter" (obedience) bit, mirroring
  the in-game trade restriction in FRLG/Emerald.
* Destination must have a free PC box slot (party writes are not performed —
  see Roadmap; party Pokémon must be deposited in-game first).

Full encounter-level legality analysis (à la PKHeX) is explicitly **out of
scope**; we never *alter* a Pokémon, we only move it.

## 8. Frontend architecture (`src/`)

```
lib/api.ts        typed wrappers around every Tauri command (single IPC surface)
lib/types.ts      TS mirrors of the Rust DTOs
lib/nav/          spatial navigation + Gamepad API bridge
components/ui/    Button, Card, Badge, Input, Select, Dialog, Tabs, Skeleton…
components/       Sidebar, GameCard, PokemonCard, PokemonSprite, …
pages/            Home, Games, GameDetail, Pokedex, PokemonDetail, Vault, Transfer,
                  Achievements, Settings
```

* No business logic in components: anything that touches data goes through
  `lib/api.ts`.
* **Controller navigation**: a geometry-based spatial navigator moves focus
  between `[data-nav]`/focusable elements with arrows/D-pad; A/Enter activates;
  B/Escape goes back; L1/R1 (or `[`/`]`, `q`/`e`) cycle sidebar sections. The
  Gamepad API is polled only while a pad is connected and the window is
  visible (zero idle CPU otherwise). Focus rings are large and high-contrast
  and are drawn from a `data-nav-current` marker, so they stay visible when the
  window itself loses focus (Steam overlay, on-screen keyboard).
* **Least privilege**: the webview has only `core:default` and
  `dialog:allow-open`. There is no asset protocol and no opener permission;
  opening folders and links goes through Rust commands (`open_folder`,
  `reveal_path`, `open_external`) that only accept paths inside the library or
  emulator folders and `https://retroachievements.org` links. A strict CSP is set
  in `tauri.conf.json`.

## 9. External services

| Service | Used for | Data sent |
|---|---|---|
| raw.githubusercontent.com (PokeAPI sprites) | Pokémon sprites | species number only |
| api.github.com, raw.githubusercontent.com (libretro-thumbnails) | Box art | No-Intro game title only |
| retroachievements.org | Achievement data | RA username + API key (user supplied), ROM MD5 for identification |

Nothing else leaves the machine. No telemetry. Every download can be disabled
(Settings → General → Automatic metadata retrieval).
