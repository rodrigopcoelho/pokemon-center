# Pokémon Center — Performance Report

Audit date: 2026-11-26 · Version 0.1.0

## 1. Method

`src-tauri/examples/bench.rs` builds a **synthetic** library in a temp folder (no
real ROMs or saves are touched) and times the operations users wait on:

* 300 ROM files with distinct content, 40 of them 4 MiB (so hashing cost is visible);
* full saves for Gen II, III, IV, V and VI (280–930 Pokémon each);
* a Vault with 1000 Pokémon;
* a full transfer (preview + execute with backup, journal, write and verify).

```bash
cd src-tauri && cargo run --release --example bench --features testkit
```

Host: Intel Core i5-1038NG7 (4C/8T, 2.0 GHz), macOS, APFS SSD, release profile
(`lto`, `codegen-units = 1`, `opt-level = "s"`). The Steam Deck (Zen 2 4C/8T,
NVMe or microSD) should land in the same order of magnitude. Running from a
**microSD card** makes the first scan and transfers I/O-bound; see §5.

## 2. Results (milliseconds)

"After" is the median of 4 runs. Runs 2–4 were taken while a Docker build was
compiling in the background, so they are pessimistic.

| Operation | Before | After (median, range) | Change |
|---|---:|---:|---:|
| App init (folder layout, settings, migrations) | 104 | 95 | −9 % |
| **First library scan** (hash + identify 300 ROMs) | **1533** | **614** (549–637) | **−60 %** |
| **Rescan, nothing changed** | **151** | **41** (30–46) | **−73 %** |
| List games (300) | 2.5 | 1.6 | — |
| List Vault (1000 Pokémon, decode all) | 5.9 | 4.4 (3.3–4.8) | −25 % |
| **Build collection, first** (1 save + 1000 Vault) | **123** | **35** (24–39) | **−72 %** |
| **Build collection, again (unchanged)** | **109** | **18** (13–22) | **−83 %** |
| Transfer preview | 1.5 | 1.1 | — |
| Transfer execute | 218 | 207 (200–213) | — (intentional, see below) |
| Save parsing, Gen II–VI | 1.5–26.6 | 0.9–4.8 | not attributed |

* **Save parsing:** the decoders were not changed. The "before" Gen VI figure
  (26.6 ms) was a single cold run, so this row is treated as noise, not an improvement.
* **Transfer execute** is dominated by `fsync`: verified backup, atomic save
  write (file + directory sync), SQLite `synchronous=FULL` commit, and re-reading
  the result to verify it. That cost is **deliberately kept**: save integrity ranks
  above speed.

Raw outputs are in the audit scratch logs. Rerun the command above to reproduce.

## 3. What changed and why

| Area | Problem found | Fix | Effect |
|---|---|---|---|
| Library scan (`library/scanner.rs`, `commands/library.rs`) | Each new/changed ROM was written in its own transaction; with `synchronous=FULL` every row cost an fsync. The DB mutex was also **held while hashing**, blocking every other command (UI froze during a scan). | Split into `known_files` → `prepare` (filesystem + hashing, **no lock**) → `apply` (one transaction). Unchanged files (same size + mtime) are not rehashed. | First scan −60 %, rescan −73 %, and the UI stays responsive during scans. |
| Pokédex log (`pokemon/pokedex.rs`) | `update_log` re-upserted every seen Pokémon (1421 rows) on every collection build. | Loads the log once into a `HashMap` and writes only new rows or rows whose location/nickname changed. | Collection build −72 % / −83 %. |
| Gamepad polling (`lib/nav/spatial.ts`) | A `requestAnimationFrame` loop polled `navigator.getGamepads()` **60×/s forever**, even with no controller and while hidden. | Polls only while a pad is connected **and** the document is visible; starts on `gamepadconnected` / `visibilitychange`. | Zero JS work per frame at idle (§4). |
| Pre-launch backup (`emulator/launcher.rs`) | A full backup of the save was copied, fsynced and verified **every launch**, even if the save had not changed since the last backup. | Skipped when the save's SHA-256 equals the latest backup's. | Faster launches, and the backup folder no longer fills with identical copies. |
| Artwork (`artwork.rs`) | A missing sprite/cover (offline, or no box art) was re-requested from the network on **every render** of a card. | Failures are remembered for 10 min (bounded at 4096 entries). | No request storms when offline. |
| `chrono` | Full date/time crate used only for timestamps. | Replaced by `time.rs` (UTC formatting/parsing, tested). | Smaller dependency tree; removes an unmaintained-advisory crate from our direct deps. |
| Dialog focus (`components/ui/index.tsx`) | The focus effect re-ran on every parent render (callback in its deps), stealing focus while the user typed. | Effect depends only on `open`; the close handler is kept in a ref. | No redundant DOM work; correct focus. |
| Panic strategy (`Cargo.toml`) | `panic = "abort"`: any unexpected panic in a command killed the app. | `panic = "unwind"`. Tauri/tokio contain a panic to the failing request (poisoned mutexes are already recovered). | Stability over a slightly larger binary. |

## 4. Memory, CPU, startup and size (Linux AppImage)

Measured on the release AppImage in an Ubuntu 22.04 x86_64 container under
Xvfb, with an empty library. See §6 for the numbers and how they were taken.

## 5. Steam Deck expectations and on-device procedure

Not measured on a physical Deck (this environment is not a Steam Deck). To
measure on device, in Desktop Mode:

```bash
# start, then after 60 s idle on the Home screen:
pid=$(pgrep -f PokemonCenter | head -1)
ps -o rss=,pcpu= -p "$pid"                     # RSS in KiB, CPU %
pidstat -p "$pid" 5 6                          # if sysstat is installed
for c in $(pgrep -P "$pid"); do ps -o rss=,comm= -p "$c"; done   # WebKit helper processes
```

Expected: a few % CPU at most when idle (no polling without a controller; with a
controller connected the gamepad loop runs at display rate but does no work
unless input changes). For the Deck's 16 GB, the WebKitGTK web process dominates
memory. Steam's performance overlay (… button → battery icon, level 3+) shows
CPU/GPU and power while in Game Mode.

**microSD libraries:** the first scan reads every ROM once to hash it (a 4 MiB
ROM takes ~40 ms at typical card speeds). Later scans only `stat` files.

## 6. Container measurements

Release AppImage in Ubuntu 22.04 x86_64 (Docker on the Intel host), Xvfb 1280×800, empty library:

| Metric | Value |
|---|---:|
| AppImage size | 80 MiB (bundles WebKitGTK and GTK libraries for SteamOS compatibility) |
| Launch → data folder initialised | 0.52 s |
| Idle CPU (30 s after start, sampled over 20 s; all processes) | 0.040 CPU-s in 20 s = **0.2 % of one core** |
| Resident memory | **382 MB** total: WebKitWebProcess 186 MB, app 147 MB, WebKitNetworkProcess 56 MB |

Software rendering under Xvfb inflates the web process slightly compared with a GPU-backed Deck. Confirm on the device with §5.
