# Pokémon Center — Security Audit

Audit date: 2026-11-26 · Version 0.1.0 · Scope: Rust backend (`src-tauri/`), React
frontend (`src/`), Tauri configuration, packaging scripts, dependencies, repository.

Pokémon Center is a single-user, offline-first desktop app. Its threat model:

* **Untrusted input:** ROM files, save files, `.pk*` files and file names, plus
  network responses (sprites, box art, RetroAchievements).
* **The webview:** treated as less trusted than the backend. A bug or compromised
  script in it must not reach arbitrary files, processes or the network.
* **User data:** saves, ROMs, the Vault and the RA API key must never be lost,
  leaked to logs or uploaded.

## 1. Findings fixed in this audit

| # | Severity | Finding | Fix |
|---|---|---|---|
| S1 | **High** | `libsqlite3-sys 0.30.1` (bundled SQLite) affected by **RUSTSEC-2026-0459** (found by `cargo audit`). | Upgraded `rusqlite` to **0.43** (`libsqlite3-sys` 0.30.1 → 0.40). All tests pass unchanged. |
| S2 | Medium | Tauri **asset protocol** was enabled with a scope of `$DOCUMENT/Pokemon Center/**`, so the webview could read any file in the library (saves, Vault, database, settings with the API key) via `asset://`. | Asset protocol **removed** (`tauri = { features = [] }`, no `assetProtocol` in `tauri.conf.json`). Images are served through the custom `pcart:` protocol, which answers only `sprite|art/<national dex number>` and `game/<game id looked up in the DB>`, and only from app-owned artwork folders or a user cover. |
| S3 | Medium | Webview had `opener:allow-open-path`, `opener:allow-open-url` and `opener:allow-reveal-item-in-dir`. A compromised script could open any URL or launch any file through the desktop's handler. | JS opener plugin removed. Replaced by three Rust commands (`commands/app.rs`): `open_folder` and `reveal_path` canonicalize the path and require it to be **inside the Pokémon Center root or a detected emulator folder** (error code `forbidden` otherwise; tested by `paths_outside_the_library_are_refused`). `open_external` accepts only `https://retroachievements.org` / `www.retroachievements.org`. |
| S4 | Medium | `reqwest` errors include the full request URL. RetroAchievements URLs carry the API key in the `y=` query parameter, so a network error could put the key in `logs/` and in error toasts. | `From<reqwest::Error>` now uses `e.without_url()` (`error.rs`). The key is never formatted into any log message (verified by grep). |
| S5 | Low | `settings.json` (holds the RA API key) was written with the default umask and then `chmod 0600`, so it was briefly world-readable. | New `atomic_write_private` creates the temp file with mode **0600** before the rename. A unit test checks the final mode. |
| S6 | Low | `import_save_file` read whatever path it was given. A FIFO/device (`/dev/zero`) would block forever or exhaust memory. | Only **regular files ≤ 16 MiB** are accepted. The content must still parse as a valid save for the game. |
| S7 | Low | No Content Security Policy. | Strict CSP (below). No `unsafe-eval`, no remote scripts, no framing, no forms. |
| S8 | Info | Capability file listed unused permissions. | Reduced to `core:default` and `dialog:allow-open` (see §2). |

## 2. Tauri configuration (least privilege)

`src-tauri/capabilities/default.json`:

```json
"permissions": ["core:default", "dialog:allow-open"]
```

* **No `fs:` plugin.** The webview cannot read or write files. All file access is
  in Rust command handlers that validate their inputs.
* **No `shell:` plugin.** The webview cannot start processes. RetroArch is started
  only by `emulator::launcher::spawn_process` (see §4).
* **No `opener:` permission** and **no asset protocol** (S2, S3).
* `dialog:allow-open` is required for the folder, executable and save-file pickers.
  The dialog returns a path the *user* chose.
* Identifier: `com.pokemoncenter.app`.

CSP (`tauri.conf.json → app.security.csp`):

```
default-src 'self'; img-src 'self' data: pcart: http://pcart.localhost https://media.retroachievements.org;
style-src 'self' 'unsafe-inline'; connect-src 'self' ipc: http://ipc.localhost; font-src 'self' data:;
object-src 'none'; base-uri 'none'; form-action 'none'
```

`style-src 'unsafe-inline'` is needed for React `style={}` attributes (progress
bars, type colours). There is no inline script.

## 3. Command surface

49 commands are registered in `commands/mod.rs`. Review of every command that
takes a path, URL or free-form identifier:

| Command | Input | Validation |
|---|---|---|
| `open_folder`, `reveal_path` | path | canonicalized; must be under the library root or an emulator folder |
| `open_external` | URL | parsed; `https` only; host allow-list |
| `import_save_file` | path from the file dialog | regular file, ≤ 16 MiB, must parse as the game's save format; existing save backed up first; atomic write |
| `set_library_location` | path from the folder dialog | user-chosen; only creates the folder layout, moves nothing |
| `save_emulator_config` | RetroArch path / core dir | stored as data. Used only as the `program` of `Command::new`, never through a shell |
| game, save, Pokémon, backup ids | string ids | looked up in SQLite with **bound parameters only** (the only `format!` in SQL interpolates constant column lists; values are always `?N` parameters) |
| `pcart:` protocol | route | `sprite`/`art` + numeric dex (1…max) or `game` + DB id; files only from `Artwork/`; no path component is taken from the URL |

Backup restore/delete look up the stored path by id. A path is never taken from the webview.

## 4. Process execution

* `emulator/launcher.rs::spawn_process(program, args, log)` uses
  `std::process::Command::new(program).args(args)`, with **no shell, no string
  concatenation**. ROM paths, core paths and RetroArch config overrides are each a
  separate `argv` element.
* Integration test `launcher_passes_arguments_without_a_shell` starts a fake
  emulator with a ROM named `Pokémon $(rm -rf ~) "quoted" ; echo pwned.gba`. The
  name arrives byte-for-byte as one argument, and nothing is executed.
* The only other process is `pgrep -i -x retroarch` (non-Linux fallback, constant
  arguments). On Linux, running-state detection reads `/proc`.
* Packaging scripts (`install.sh`, `uninstall.sh`, `add-to-steam.sh`) quote every
  expansion. The Steam URL is percent-encoded and passed as a single argument.
  Run `shellcheck` on them (§8).

## 5. Credentials and personal data

* The RetroAchievements username and API key live only in
  `~/Documents/Pokemon Center/Settings/settings.json`, mode **0600** (S5).
  They are sent only to `retroachievements.org` over HTTPS.
* `get_settings` returns the key to the app's own webview so the Settings form can
  edit it. It is not exposed to any other origin (CSP, no remote content).
* Logs (`Logs/pokemon-center-*.log`) contain no URLs with query strings (S4), no
  API key and no Pokémon data. They do contain local file paths.
* **Nothing is uploaded.** Outbound requests:

  | Host | Purpose | Data sent |
  |---|---|---|
  | raw.githubusercontent.com (PokeAPI sprites) | sprites | species number |
  | api.github.com, raw.githubusercontent.com (libretro-thumbnails) | box art | No-Intro title |
  | retroachievements.org | achievements | username, API key, ROM **MD5 hash** (not the ROM) |

  ROMs, saves, `.pk*` files and Vault contents never leave the machine. No telemetry.
* All user data lives under `~/Documents/Pokemon Center/` (or a user-chosen root).
  The uninstaller **keeps** it.

## 6. Data-integrity controls (security-relevant)

* Saves are written only by `saves::atomic` (temp file → fsync → rename → dir
  fsync), after a **verified backup** (SHA-256 re-read).
* Transfers use a journal table plus content-hash verification. Recovery on start
  restores both files if a crash happened mid-transfer. Covered by
  `tests/integrity.rs` (see QA_REPORT.md §3).
* Gen VII saves are **read-only** (MemeCrypto signature not reproduced). The
  engine refuses to write them.
* ROM hacks: unknown or modified ROMs are read-only unless the user opts in per
  game. The save must pass the base game's strict format check.

## 7. Dependencies

| Tool | Result |
|---|---|
| `cargo audit` | **0 vulnerabilities** after S1. 6 warnings (5 unmaintained, 1 unsound), all transitive through Tauri/GTK/zbus. Listed below |
| `cargo deny check` | `advisories ok, bans ok, licenses ok, sources ok` (`src-tauri/deny.toml`) |
| `npm audit` | **0 vulnerabilities** |
| `cargo outdated` | `dirs 7`, `md-5 0.11`, `notify 9`, `reqwest 0.13`, `sha2 0.11` available. None has an advisory. Not upgraded in this audit to avoid API churn in a stability pass |

Accepted advisories (each with a reason in `deny.toml`):

| ID | Crate | Kind | Why accepted |
|---|---|---|---|
| RUSTSEC-2024-0429 | glib 0.18.5 | unsound (`VariantStrIter`) | API not used by us; version pinned by tauri/wry's gtk-rs 0.18 |
| RUSTSEC-2024-0370 | proc-macro-error | unmaintained | build-time only (gtk-rs macros) |
| RUSTSEC-2026-0370/0371/0372 | zvariant, zbus_names, zvariant_derive | unmaintained | transitive via zbus (D-Bus portal for file dialogs) |
| RUSTSEC-2026-0543 | chrono | unmaintained | **removed as a direct dependency** (replaced by the 158-line `time.rs`); still pulled in transitively |

These clear when Tauri moves to gtk-rs ≥ 0.20 / zbus 5.x.

## 8. Repository hygiene

* `git ls-files`: the repository has **no commits yet**.
* `git add -n .` (what would be committed) lists 138 files: source, docs, icons,
  generated `pokedata.json`, lockfiles. A scan of that list found:
  * no ROM, save, state, `.pk*`, database, backup, archive or AppImage files;
  * no `.env` or `settings.local.json`;
  * no credential-like strings and no absolute home-directory paths.
* `.gitignore` covers ROM, save and state extensions, `*.pk[1-9]`, SQLite files and
  journals, `backups/`, `Pokemon Center/`, `.env*`, `credentials*.json`,
  `settings.local.json`, the preview fixtures and `release/`.
* Test fixtures are **synthetic**: generated at test time in temp folders.
  Real-file tests (`real_vectors`) read from a path outside the repo given by
  `PC_VECTORS`.

## 9. Tools that do not apply

* **Miri / sanitizers (ASan/TSan):** the crate has **no `unsafe` code**
  (`grep -rn unsafe src-tauri/src` finds only the `unsafe_op` error helper). Miri can't run the SQLite C code or
  file I/O, and the sanitizers need nightly. The concurrency-sensitive parts (DB
  mutex, transfer write lock, scan without the lock) are covered by the integrity
  and stress tests instead.
* **shellcheck:** not installed on the macOS host. It was run in the Linux build
  container; see QA_REPORT.md §2 for the result.

## 10. Residual risks

* A compromised webview could still call any of the 49 commands, for example to
  delete a backup by id or move a Pokémon. Every such action goes through the same
  backup + journal path, so data is recoverable from `Backups/`.
* The RA API key is stored unencrypted (0600). SteamOS has no unlocked keyring in
  Game Mode, and RA keys are low-value, read-only web API keys. Accepted.
* Box art and sprites come from GitHub over HTTPS. Downloaded box art is checked
  for the PNG signature before it is cached. It is rendered as an `<img>`, never
  executed.
