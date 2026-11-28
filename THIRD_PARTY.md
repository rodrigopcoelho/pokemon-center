# Third-party components

All dependencies are permissively licensed and compatible with MIT distribution.

## Rust (src-tauri/Cargo.toml)
| Crate | License | Purpose |
|---|---|---|
| tauri, tauri-build, tauri-plugin-dialog, tauri-plugin-opener | MIT / Apache-2.0 | Desktop shell, file dialogs, open folders/links (opener is used only from validated Rust commands) |
| serde, serde_json | MIT / Apache-2.0 | Serialization |
| rusqlite (bundled SQLite) | MIT (SQLite: public domain) | Database |
| notify | CC0-1.0 / Artistic-2.0 | File watching |
| tokio | MIT | Async runtime |
| reqwest + rustls | MIT / Apache-2.0 (rustls: Apache-2.0 / ISC / MIT) | HTTPS |
| sha2, md-5, hex | MIT / Apache-2.0 | Hashing |
| uuid, dirs, log, fern, urlencoding | MIT / Apache-2.0 | Utilities |
| tempfile (dev) | MIT / Apache-2.0 | Tests |

## Frontend (package.json)
| Package | License |
|---|---|
| react, react-dom, react-router-dom | MIT |
| @tauri-apps/api, @tauri-apps/plugin-dialog, @tauri-apps/cli | MIT / Apache-2.0 |
| tailwindcss, @tailwindcss/vite | MIT |
| lucide-react | ISC |
| clsx, tailwind-merge | MIT |
| @fontsource-variable/nunito (Nunito font) | OFL-1.1 (font), MIT (package) |
| vite, @vitejs/plugin-react, typescript | MIT / Apache-2.0 |

## Data
* `src-tauri/data/pokedata.json` — generated from PokéAPI CSV data (BSD-3-Clause).
* `src-tauri/src/pokemon/formats/gen3/charmap.rs` — character table derived from pret/pokeemerald `charmap.txt`.
* `src-tauri/src/pokemon/charmaps.rs` — Gen I/II/IV glyph tables extracted from PKHeX's string converters (factual font mappings; PKHeX is GPL-3.0, no PKHeX source code is included).
* Save/Pokémon layouts were implemented from the pret decompilations and PKHeX's documented offsets.

## Runtime services (not bundled)
* PokéAPI sprites (GitHub raw) — Pokémon images, cached in the user's Documents folder.
* libretro-thumbnails (GitHub) — box art, cached locally.
* RetroAchievements Web API — with the user's own API key.
