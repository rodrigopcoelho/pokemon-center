#!/usr/bin/env bash
# Build the Steam Deck release (x86_64 AppImage + installer) inside Docker.
# Usage: scripts/build-steamdeck-release.sh        → release/PokemonCenter-<version>-steamdeck/
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="$(node -p "require('$ROOT/package.json').version")"
IMAGE=pokemon-center-build:ubuntu22
OUT="$ROOT/release/PokemonCenter-$VERSION-steamdeck"

docker build --platform linux/amd64 -t "$IMAGE" "$ROOT/packaging/linux"
mkdir -p "$ROOT/release"
docker run --rm --platform linux/amd64 \
  -v "$ROOT":/src:ro \
  -v pokemon-center-cargo:/usr/local/cargo/registry \
  -v pokemon-center-target:/target \
  -v "$ROOT/release":/out \
  -e CARGO_TARGET_DIR=/target \
  -e VERSION="$VERSION" \
  "$IMAGE" bash -euo pipefail -c '
    rsync -a --delete --exclude node_modules --exclude src-tauri/target --exclude release --exclude dist /src/ /build/
    cd /build
    npm ci --no-audit --no-fund
    npx tauri build --bundles appimage
    cp /target/release/bundle/appimage/*_"$VERSION"_amd64.AppImage /out/PokemonCenter-"$VERSION".AppImage
  '
APPIMAGE="$ROOT/release/PokemonCenter-$VERSION.AppImage"
rm -rf "$OUT" && mkdir -p "$OUT"
cp "$APPIMAGE" "$OUT/PokemonCenter.AppImage"
chmod +x "$OUT/PokemonCenter.AppImage"
cp "$ROOT"/packaging/steamdeck/*.sh "$OUT/"
cp "$ROOT/packaging/steamdeck/com.pokemoncenter.app.desktop.in" "$OUT/"
cp "$ROOT/packaging/steamdeck/Install Pokémon Center.desktop" "$OUT/"
cp "$ROOT/src-tauri/icons/icon.png" "$OUT/com.pokemoncenter.app.png"
cp "$ROOT/STEAM_DECK_INSTALL.md" "$OUT/README.md"
echo "$VERSION" > "$OUT/VERSION"
if command -v sha256sum >/dev/null 2>&1; then
  (cd "$OUT" && sha256sum PokemonCenter.AppImage > SHA256SUMS)
else
  (cd "$OUT" && shasum -a 256 PokemonCenter.AppImage > SHA256SUMS)
fi
# COPYFILE_DISABLE: no macOS ._ metadata files in the archive.
COPYFILE_DISABLE=1 tar -C "$ROOT/release" -czf "$ROOT/release/PokemonCenter-$VERSION-steamdeck.tar.gz" "$(basename "$OUT")"
# Stable name for GitHub releases (the README links to releases/latest/download/PokemonCenter-steamdeck.tar.gz).
cp "$ROOT/release/PokemonCenter-$VERSION-steamdeck.tar.gz" "$ROOT/release/PokemonCenter-steamdeck.tar.gz"
echo "Release ready: $ROOT/release/PokemonCenter-$VERSION-steamdeck.tar.gz"
echo "Publish: gh release create v$VERSION \"$ROOT/release/PokemonCenter-steamdeck.tar.gz\""
