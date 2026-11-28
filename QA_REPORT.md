# Pokémon Center — QA Report

Audit date: 2026-11-26 · Version 0.1.0 · Development host: macOS (Intel), Linux
verification in an Ubuntu 22.04 x86_64 container. **No physical Steam Deck was
available.** Everything that needs one is marked **UNVERIFIED** below and has an
on-device procedure in §6.

Legend: ✅ verified here · ⚠️ verified with a limitation (stated) · ❌ failed ·
🔲 UNVERIFIED (needs a Steam Deck)

## 1. Quality gates

All commands were run on the final tree after every fix in this audit.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | ✅ clean (the first run flagged formatting in `examples/bench.rs`; fixed with `cargo fmt`) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | ✅ 0 warnings |
| `cargo check --workspace --all-targets` | ✅ |
| `cargo test --workspace --all-features` | ✅ **83 passed**, 0 failed (lib 69 · end_to_end 2 · integrity 11 · real_vectors 1, which skips without `PC_VECTORS`) |
| `cargo nextest run --workspace --all-features` | ✅ 83/83 passed (16.9 s) |
| `cargo audit` | ✅ 0 vulnerabilities after upgrading rusqlite (see SECURITY_AUDIT.md S1); 6 accepted transitive warnings |
| `cargo deny check` | ✅ advisories ok, bans ok, licenses ok, sources ok |
| `cargo outdated` | ℹ️ 5 major updates available, none security-relevant; deliberately not taken |
| `npm run typecheck` (tsc strict) | ✅ |
| `npm run build` (Vite production) | ✅ JS 441 KB (131 KB gzipped), CSS 53 KB |
| `npm audit` | ✅ 0 vulnerabilities |
| `shellcheck` (install/uninstall/add-to-steam/build scripts) | see §2 |
| Miri / ASan / TSan | n/a: no `unsafe` code; SQLite C code and file I/O are not Miri-compatible; sanitizers need nightly. Concurrency is covered by the integrity and stress tests |
| Real Pokémon files (`PC_VECTORS` → public PKHeX test vectors kept outside the repo) | ✅ 119/121 decode. The 2 failures are **Japanese** Gen I/II files (different byte length), which are reported as not supported yet: a known limitation, not a crash |

## 2. Release build and package (Linux container)

* ✅ Optimized release AppImage built in Ubuntu 22.04 x86_64 (`scripts/build-steamdeck-release.sh`): `release/PokemonCenter-0.1.0-steamdeck.tar.gz` (80 MiB AppImage, installer, uninstaller, add-to-steam, desktop entry, icon, `SHA256SUMS`). Release profile: LTO, 1 codegen unit, stripped, `panic = "unwind"`.
* ✅ `shellcheck` on all four scripts: clean (after fixing two info-level notes in the build script).
* ✅ **Container install check** (Ubuntu 22.04 x86_64, throwaway HOME, Xvfb 1280×800 + D-Bus). The procedure lives in the git-ignored `release/verify/verify.sh`:
  * `SHA256SUMS` verifies; `PokemonCenter.AppImage --version` → `Pokémon Center 0.1.0`;
  * `install.sh --no-steam` installs the AppImage, icon (hicolor 512) and `com.pokemoncenter.app.desktop` (`Exec` quoted, `Terminal=false`, `Categories=Game`);
  * on launch, `~/Documents/Pokemon Center/` is created in **0.5 s**; `settings.json` is mode **600**; the startup scan runs; no errors in the log;
  * idle after 30 s: **0.2 % of one core**; **382 MB** total RSS (web process 186 MB, app 147 MB, network process 56 MB);
  * `uninstall.sh` removes the app and menu entry and **keeps the data folder**;
  * installing to `My Apps & $tuff/PC` produces a correctly escaped `Exec`;
  * `add-to-steam.sh` without Steam prints the manual Non-Steam steps.
  
  ⚠️ This is not a Steam Deck: there is no gamescope, no GPU and no FUSE (the AppImage ran via `APPIMAGE_EXTRACT_AND_RUN`, which explains Tauri's harmless "APPDIR … not detected as an AppImage" warning). The AT-SPI warning comes from the container having no accessibility bus.

## 3. Data integrity — transfer scenarios

All tests use **synthetic, disposable saves** generated in temp folders
(`src-tauri/tests/integrity.rs`). No real ROM or save was written at any point in
this audit. After each test, the harness checks that the source save, the
destination save and the Vault together hold **exactly one** copy of the moved
Pokémon (`count_everywhere`), and that both files still parse.

| # | Scenario (from the brief) | Test | Result |
|---|---|---|---|
| 1 | Transfer succeeds normally | `scenario_1_success_moves_exactly_once` | ✅ moved once; both saves verified by re-parsing; journal `done` |
| 2 | Destination save is invalid | `scenario_2_invalid_destination_is_refused_untouched` | ✅ refused at preview; both files byte-identical |
| 3 | Source save is invalid | `scenario_3_invalid_source_is_refused_untouched` | ✅ refused; byte-identical |
| 4 | Application crashes during transfer | `scenario_4_and_10_crash_after_destination_write_recovers_both_files` | ✅ the crash is simulated after the destination is written and before the source is. Recovery on next start restores both from the pre-transfer backups; exactly one copy remains |
| 5 | Disk becomes full | `scenario_5_6_9_unwritable_destination_changes_nothing` | ⚠️ simulated with an unwritable directory (the write fails before rename, the same code path as `ENOSPC`). A real full disk was not created. Atomic writes never truncate the original |
| 6 | Permission denied | same test | ✅ refused with an error; both files unchanged; no `.tmp` left |
| 7 | Destination Pokémon already exists | `scenario_7_existing_pokemon_is_refused` | ✅ duplicate fingerprint refused |
| 8 | Database transaction fails | `scenario_8_database_failure_writes_nothing` | ✅ `transfers` table dropped mid-session: operation fails **before** any save is touched |
| 9 | Save write fails | `scenario_9_source_write_fails_after_destination_written_restores_destination` (+ 5/6/9 test) | ✅ destination is rolled back from its verified backup; error reported, never "success" |
| 10 | User closes the app during transfer | same as 4 (the journal is the same whether the process died or was closed) | ✅ |
| — | Stress | `stress_round_trips_never_duplicate`: 25 save ↔ Vault round trips | ✅ count stays exactly 1; no temp files left |

Other integrity checks:

* **Scanner:** stable on rescans; unreadable files are skipped with a notice
  instead of aborting (`scanner_is_stable_and_skips_unreadable_files`).
* **Library → collection → transfer:** covered end to end
  (`end_to_end::library_to_collection_to_transfer`).
* **ROM hacks:** read-only by default (`end_to_end::rom_hacks_are_detected_and_protected`).

The other areas the brief lists are covered by lib unit tests:

* save detection and backups (create, verify, prune, restore);
* Pokémon parse/serialize round trips for Gen 1–6, plus Gen 7 read-only;
* Vault operations and database migrations;
* config tolerance (broken settings are kept aside, never lost).

## 4. Bugs found and fixed in this audit

| # | Area | Bug | Fix |
|---|---|---|---|
| B1 | Library | The DB lock was held during hashing, so every other command blocked while a scan ran (UI freeze on big libraries) | Scan split into prepare (no lock) and apply (one transaction) |
| B2 | Frontend | Gamepad `requestAnimationFrame` loop ran forever, even with no controller and while hidden | Runs only when a pad is connected and the window is visible |
| B3 | Frontend | Dialog focus effect re-ran on every render; initial focus landed on the close button instead of the dialog's main field | Effect keyed on `open`; `data-autofocus`, then content controls, then buttons |
| B4 | Frontend | The focus ring disappeared whenever the **window** lost focus (Steam overlay, on-screen keyboard), because `:focus` stops matching | A `data-nav-current` marker draws the ring regardless of window focus (verified in an unfocused preview) |
| B5 | Frontend | Failed fire-and-forget actions (open folder, links) were silent | Global `unhandledrejection` turns into an error toast |
| B6 | Launcher | A full backup was made on **every** launch even when the save hadn't changed | Skipped if the SHA-256 matches the latest backup |
| B7 | Artwork | Missing art was re-fetched on every render (request storm offline) | 10-minute failure cache |
| B8 | Pokédex | All seen-Pokémon rows were rewritten on every collection build | Only changes are written |
| B9 | Errors | Network errors could log the RA API key (URL query) | `without_url()` |
| B10 | Import | `import_save_file` could block forever on a FIFO/device or load a huge file | Regular files ≤ 16 MiB only |
| B11 | Release | `panic = "abort"`: any panic crashed the whole app | `panic = "unwind"` |
| B12 | Installer | Install paths containing `&`, `|`, `"`, `$` or spaces produced a broken desktop entry; the Steam URL encoder mis-encoded non-ASCII | Escaped for sed and the Desktop Entry `Exec` rules; byte-wise percent-encoding |
| B13 | Steam Deck | No Game Mode awareness; blank-window risk with WebKitGTK DMA-BUF under gamescope | Fullscreen in gamescope; `WEBKIT_DISABLE_DMABUF_RENDERER=1` unless set |
| B14 | Desktop | No keyboard equivalent for L1/R1 section switching | `[` `]` and `q` `e` |
| B15 | Security | Asset protocol, webview opener, missing CSP, vulnerable SQLite, settings briefly world-readable | See SECURITY_AUDIT.md S1–S8 |

## 5. UI at 1280 × 800 (browser preview with synthetic fixtures)

Verified in the built-in browser preview with the viewport emulated at 1280×800,
using fixture data (no Tauri backend):

* ✅ **27 routes** rendered: no crash, no blank screen, no horizontal overflow, no
  console errors.
* ✅ No interactive target smaller than 32 px.
* ✅ **Keyboard/D-pad path:**
  * arrows move focus spatially;
  * Enter activates;
  * Escape goes back, or closes a dialog;
  * `]` / `[` cycle sections (/games → /pokedex → back);
  * dialogs trap focus;
  * typing in a field keeps focus (arrows don't steal it).
* ✅ Focus ring visible while the document is unfocused (B4).
* ⚠️ The Gamepad API path (real `navigator.getGamepads()` input) could not be
  driven in the preview. The code shares the same handlers as the keys.
  🔲 Needs the device.
* 🔲 Touchscreen: elements are sized for touch and pointer input hides the focus
  ring. Real touch was not tested.

## 6. Steam Deck — what is unverified and how to test it

🔲 **UNVERIFIED on hardware:** Game Mode, Steam Input, gamescope fullscreen,
touch, suspend/resume, RetroArch launch on SteamOS, microSD libraries, real
idle power. The procedure below takes about 20 minutes. Use **copies** of saves,
or let the app's backups protect them: the app backs up before every write.

**A. Install (Desktop Mode)**

1. Copy `PokemonCenter-0.1.0-steamdeck.tar.gz` to the Deck, right-click →
   *Extract here*.
2. Double-click **Install Pokémon Center**. If KDE asks, choose *Execute*/*Continue*.
   * Expect: a dialog "Installed Pokémon Center 0.1.0 …", then "sent to Steam".
   * Check: *Application Launcher → Games → Pokémon Center* exists with an icon.
3. Launch it from the menu.
   * Expect: a window opens maximized; `~/Documents/Pokemon Center/` is created
     with Games, Saves, Backups, Vault, Settings, Logs.

**B. Library and saves**

4. Put ROMs in `~/Documents/Pokemon Center/Games/` (or use *Add folder*).
   * Expect: the games appear within a few seconds (file watcher), with box art if online.
5. Open a game with an existing save.
   * Expect: trainer, party and boxes shown.
   * Check: *Saves & backups* lists the save.

**C. Game Mode**

6. Return to Gaming Mode → Library → Non-Steam → Pokémon Center → Play.
   * Expect: fullscreen 1280×800, no black/blank window. If it's blank, add launch
     option `WEBKIT_DISABLE_COMPOSITING_MODE=1 %command%` and report it.
7. With the default *Gamepad* template:
   * D-pad and left stick move a **red focus ring**;
   * A opens; B goes back; L1/R1 switch sections; L2/R2 page.
   * Check: the ring is visible on every screen and never disappears.
8. Press the **STEAM** button (overlay), then return.
   * Expect: the focus ring is still visible and input still works (B4).
9. Tap cards with a finger.
   * Expect: they open; the focus ring hides while using touch.
10. Focus any text field (e.g. Settings → RetroAchievements username).
    Press STEAM+X for the keyboard.
    * Expect: typed text lands in the field.

**D. Emulator round trip**

11. Install RetroArch + mGBA (Discover).
    Settings → Emulators should detect it (Flatpak or Steam).
12. Play a GBA game from Pokémon Center.
    * Expect: RetroArch opens fullscreen; Pokémon Center shows "Playing".
    * Save in game, quit RetroArch.
    * Expect: "Welcome back!" and the party/boxes update.

**E. Transfer (on copies)**

13. Move one Pokémon from a save to the Vault and back.
    * Expect: a success screen only after verification.
    * Check: the Pokémon is in exactly one place; *Backups* has pre-transfer backups.

**F. Suspend and resume**

14. With the app open (and once while a game runs), press the power button to
    suspend, wait 1 min, then resume.
    * Expect: the UI responds immediately; no error toast; the playing state is still
      correct; after quitting RetroArch, the session is recorded.

**G. Idle cost**

15. Leave it on Home for 5 minutes in Game Mode.
    * Check: the performance overlay (level 3) shows CPU near idle for the app.
    * Optionally run the `ps`/`pidstat` commands in PERFORMANCE_REPORT.md §5 from Desktop Mode.

**H. Shutdown and uninstall**

16. Close with STEAM → Exit game (Game Mode) or the window's close button (Desktop Mode).
    * Expect: no "application not responding"; relaunch works.
17. Run `~/Applications/PokemonCenter/uninstall.sh`.
    * Expect: the app and menu entry are removed; `~/Documents/Pokemon Center` is
      **kept**; remove the Steam shortcut manually (Steam → Manage → Remove).

Report any failure with `~/Documents/Pokemon Center/Logs/` attached (the logs
contain no API key or save data).

## 7. Known limitations (not bugs)

* Gen VII (Sun/Moon/USUM) saves are read-only (signature not reproduced).
* Japanese Gen I/II `.pk1`/`.pk2` files are not imported yet.
* Loading an emulator **save state** after a transfer reverts the in-game save.
  The UI warns about this.
* Flatpak was not chosen: launching a host RetroArch from a sandbox needs
  `flatpak-spawn --host` and broad filesystem access, which removes the sandbox's
  value. AppImage + per-user installer is simpler and updates by replacing one file.
