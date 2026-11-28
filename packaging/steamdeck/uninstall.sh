#!/usr/bin/env bash
# Removes the Pokémon Center program files. Your games, saves, Vault and backups in
# ~/Documents/Pokemon Center/ are NOT removed.
set -euo pipefail
APP_ID="com.pokemoncenter.app"
DEST="${POKEMON_CENTER_INSTALL_DIR:-$HOME/Applications/PokemonCenter}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"

rm -f "$DATA_HOME/applications/$APP_ID.desktop"
rm -f "$DATA_HOME/icons/hicolor/512x512/apps/$APP_ID.png"
if [ -d "$DEST" ]; then
  rm -f "$DEST/PokemonCenter.AppImage" "$DEST/icon.png" "$DEST/VERSION" "$DEST/README.md" "$DEST/add-to-steam.sh" "$DEST/uninstall.sh"
  rmdir "$DEST" 2>/dev/null || true
fi
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$DATA_HOME/applications" >/dev/null 2>&1 || true

MSG="Pokémon Center was removed.

Your data was kept: $HOME/Documents/Pokemon Center
If you added it to Steam, remove that shortcut in Steam (right-click → Manage → Remove non-Steam game)."
if [ ! -t 1 ] && command -v kdialog >/dev/null 2>&1; then kdialog --title "Pokémon Center" --msgbox "$MSG" || true; else printf '%s\n' "$MSG"; fi
