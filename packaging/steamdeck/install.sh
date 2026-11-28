#!/usr/bin/env bash
# Pokémon Center installer for Steam Deck / Linux (per-user, no root, no system changes).
#
# Installs to   ~/Applications/PokemonCenter/
# Adds          ~/.local/share/applications/com.pokemoncenter.app.desktop  (+ icon)
# Your data     ~/Documents/Pokemon Center/   (created on first launch, never touched here)
set -euo pipefail

APP_ID="com.pokemoncenter.app"
SRC_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="${POKEMON_CENTER_INSTALL_DIR:-$HOME/Applications/PokemonCenter}"
DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
APPS_DIR="$DATA_HOME/applications"
ICON_DIR="$DATA_HOME/icons/hicolor/512x512/apps"

say() {
  if [ ! -t 1 ] && command -v kdialog >/dev/null 2>&1; then
    kdialog --title "Pokémon Center" --msgbox "$1" || true
  else
    printf '%s\n' "$1"
  fi
}

[ -f "$SRC_DIR/PokemonCenter.AppImage" ] || { say "PokemonCenter.AppImage was not found next to install.sh."; exit 1; }
case "$(uname -m)" in x86_64) ;; *) say "Pokémon Center requires an x86_64 system (like the Steam Deck)."; exit 1 ;; esac

mkdir -p "$DEST" "$APPS_DIR" "$ICON_DIR"
# Copy to a temporary name first so an interrupted install never leaves a broken AppImage.
cp "$SRC_DIR/PokemonCenter.AppImage" "$DEST/.PokemonCenter.AppImage.new"
chmod 755 "$DEST/.PokemonCenter.AppImage.new"
mv -f "$DEST/.PokemonCenter.AppImage.new" "$DEST/PokemonCenter.AppImage"
for f in uninstall.sh add-to-steam.sh VERSION README.md; do
  [ -f "$SRC_DIR/$f" ] && cp "$SRC_DIR/$f" "$DEST/"
done
chmod 755 "$DEST"/*.sh 2>/dev/null || true
cp "$SRC_DIR/$APP_ID.png" "$DEST/icon.png"
cp "$SRC_DIR/$APP_ID.png" "$ICON_DIR/$APP_ID.png"

# Desktop entry: absolute paths, no terminal, user's home as working directory.
# Escape characters that are special in a sed replacement (\ & and the | delimiter),
# and inside the quoted Exec value (" ` $ \ per the Desktop Entry spec).
sed_escape() { printf '%s' "$1" | sed -e 's/[\\&|]/\\&/g'; }
exec_escape() { printf '%s' "$1" | sed -e 's/[\\"`$]/\\&/g'; }
EXEC_VALUE="$(sed_escape "$(exec_escape "$DEST/PokemonCenter.AppImage")")"
WORKDIR_VALUE="$(sed_escape "$HOME")"
sed -e "s|@EXEC@|$EXEC_VALUE|g" -e "s|@WORKDIR@|$WORKDIR_VALUE|g" \
  "$SRC_DIR/$APP_ID.desktop.in" > "$APPS_DIR/$APP_ID.desktop"
chmod 644 "$APPS_DIR/$APP_ID.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true

VERSION="$("$DEST/PokemonCenter.AppImage" --version 2>/dev/null || cat "$DEST/VERSION" 2>/dev/null || echo "Pokémon Center")"
say "Installed $VERSION to $DEST.

It is in your application menu now. To use it in Game Mode, run 'Add to Steam' (add-to-steam.sh in that folder), or in Steam: Games → Add a Non-Steam Game → Pokémon Center."

# Offer to add to Steam right away when run interactively.
if [ "${1:-}" != "--no-steam" ] && [ -t 0 ]; then
  read -r -p "Add Pokémon Center to Steam now? [Y/n] " ans || true
  case "${ans:-y}" in [Yy]*|"") "$DEST/add-to-steam.sh" || true ;; esac
fi
