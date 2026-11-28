# Installing Pokémon Center on Steam Deck

Pokémon Center ships as a single **AppImage** plus a small per-user installer.
Nothing is installed system-wide, SteamOS is not modified, and no terminal is needed.

* Program: `~/Applications/PokemonCenter/PokemonCenter.AppImage`
* Menu entry: `~/.local/share/applications/com.pokemoncenter.app.desktop`
* **Your data:** `~/Documents/Pokemon Center/` (created on first launch; never removed by the uninstaller)

## 1. Install (Desktop Mode)

1. Press **Steam → Power → Switch to Desktop**.
2. Download [`PokemonCenter-steamdeck.tar.gz`](https://github.com/rodrigopcoelho/pokemon-center/releases/latest/download/PokemonCenter-steamdeck.tar.gz)
   from the latest GitHub release in the Deck's browser (sign in to GitHub first: the repository is private), or copy
   it to the Deck (e.g. `~/Downloads`).
3. In **Dolphin**, right-click the file → **Extract → Extract archive here**.
4. Open the extracted folder and double-click **Install Pokémon Center**.
   If KDE asks, choose **Execute**. A dialog confirms the installation and, if
   Steam is running, Pokémon Center is added to Steam automatically.
   *(Alternative: right-click `install.sh` → Run In Konsole.)*

Pokémon Center now appears in the application menu under **Games**.

## 2. Add to Steam (if it was not added automatically)

Option A — one click: in `~/Applications/PokemonCenter/`, double-click **add-to-steam.sh**
(or right-click → Run In Konsole). It uses SteamOS's built-in `steamos-add-to-steam`.

Option B — manually:
1. Open **Steam** in Desktop Mode.
2. **Games → Add a Non-Steam Game to My Library… → Browse…**
3. Select `/home/deck/Applications/PokemonCenter/PokemonCenter.AppImage` → **Add Selected Programs**.

Set the icon (optional): right-click **PokemonCenter.AppImage** in your Steam library →
**Properties → Shortcut**, rename it to *Pokémon Center*, click the icon and choose
`~/Applications/PokemonCenter/icon.png`.

## 3. Play in Game Mode

1. **Return to Gaming Mode** (desktop shortcut).
2. **Library → Non-Steam** → **Pokémon Center** → **Play**.
   In Game Mode the app opens full screen.

### Controls

| Steam Deck | Action |
|---|---|
| D-pad / left stick | Move between buttons, cards and fields |
| **A** | Select |
| **B** | Back / close dialog |
| **L1 / R1** | Previous / next section (Home, Games, Pokédex, Vault, …) |
| **L2 / R2** | Scroll a page up / down |
| Right stick | Scroll |
| Touchscreen | Tap anything; all buttons are touch-sized |
| **Steam + X** | On-screen keyboard for text fields |

Recommended Steam Input layout: **Gamepad** (the default for non-Steam games).
Pokémon Center reads the controller directly. If your WebKit build does not expose
the controller, switch the layout to **Keyboard (WASD) and Mouse** and map:
D-pad → arrow keys, A → Enter, B → Escape, L1 → `[`, R1 → `]`, L2/R2 → Page Up/Down.

## 4. Put your games and saves in place

* ROMs: `~/Documents/Pokemon Center/Games/` (any platform folder; they are sorted automatically).
* Saves: `~/Documents/Pokemon Center/Saves/<Platform>/` (RetroArch is pointed there when you press PLAY).
  Existing `.sav` files placed next to a ROM are moved into `Saves/` automatically.
* RetroArch: install from **Discover** (Flatpak) or Steam, then add cores via
  *Online Updater → Core Downloader* (mGBA, Gambatte, melonDS DS).

## Update

Extract the new release and run the installer again. It replaces only the program;
your data stays untouched.

## Uninstall

Run `~/Applications/PokemonCenter/uninstall.sh` (double-click or Run In Konsole), then
remove the shortcut from Steam (right-click → Manage → Remove non-Steam game).
`~/Documents/Pokemon Center/` is kept — delete it yourself only if you want to erase your data.

## Troubleshooting

* **Blank or black window in Game Mode** — Pokémon Center already sets
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`. If it persists, open the game's **Properties →
  Launch Options** and enter: `WEBKIT_DISABLE_COMPOSITING_MODE=1 %command%`.
* **Does not start** — run `~/Applications/PokemonCenter/PokemonCenter.AppImage --version`
  in Konsole; logs are in `~/Documents/Pokemon Center/Data/logs/pokemon-center.log`.
* **AppImage needs FUSE** — SteamOS includes it. On other distributions without FUSE:
  `PokemonCenter.AppImage --appimage-extract-and-run`.

## What was verified where

See `QA_REPORT.md`. In short: the package was built and smoke-tested on x86_64 Linux
(Ubuntu 22.04 container under Xvfb); behaviour on real Steam Deck hardware — Game Mode,
Steam Input, suspend/resume — must be confirmed on the device with the checklist in
`QA_REPORT.md`.
