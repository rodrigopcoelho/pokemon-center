#!/usr/bin/env bash
# Adds Pokémon Center to Steam as a Non-Steam Game using Steam's own mechanisms:
#   1. SteamOS's `steamos-add-to-steam` (what Dolphin's "Add to Steam" uses), or
#   2. the `steam://addnonsteamgame/<path>` link.
# Steam's shortcuts.vdf is never edited directly.
set -euo pipefail
DEST="${POKEMON_CENTER_INSTALL_DIR:-$HOME/Applications/PokemonCenter}"
APP="$DEST/PokemonCenter.AppImage"
[ -x "$APP" ] || { echo "Pokémon Center is not installed at $DEST. Run install.sh first."; exit 1; }

notify() {
  if [ ! -t 1 ] && command -v kdialog >/dev/null 2>&1; then kdialog --title "Pokémon Center" --msgbox "$1" || true; else printf '%s\n' "$1"; fi
}

urlencode() {
  # Byte-wise (C locale) so non-ASCII path characters become %XX UTF-8 bytes.
  local LC_ALL=C s="$1" out="" c i
  for (( i=0; i<${#s}; i++ )); do
    c="${s:i:1}"
    case "$c" in [a-zA-Z0-9.~_/-]) out+="$c" ;; *) out+=$(printf '%%%02X' "'$c") ;; esac
  done
  printf '%s' "$out"
}

if command -v steamos-add-to-steam >/dev/null 2>&1; then
  steamos-add-to-steam "$APP"
  notify "Pokémon Center was sent to Steam. Look for it under Library → Non-Steam in Game Mode."
elif command -v steam >/dev/null 2>&1 && pgrep -x steam >/dev/null 2>&1; then
  steam "steam://addnonsteamgame/$(urlencode "$APP")" >/dev/null 2>&1 &
  notify "Pokémon Center was sent to Steam. If Steam asks, confirm adding it."
else
  notify "Steam is not running, so Pokémon Center could not be added automatically.

Open Steam (Desktop Mode) → Games → Add a Non-Steam Game to My Library… → Browse…
and choose:
$APP"
fi
echo "Icon for Steam (Properties → Shortcut → icon): $DEST/icon.png"
