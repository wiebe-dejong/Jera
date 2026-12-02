#!/bin/sh
# Installeert Jera @VERSIE@ in /Applications. Daarna haalt Jera elke nieuwe versie zelf.
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh
# In een andere map:
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh -s -- ~/Applications
#
# `uitbrengen.sh` vult de versie en het controlegetal in en zet dit bestand bij de release.
set -e

# In een functie, zodat een half opgehaald script niets doet.
installeer() {
  versie=@VERSIE@
  sha256=@SHA256@
  map="${1:-/Applications}"
  pakket="jera-$versie-aarch64-apple-darwin.tar.gz"

  [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] || { echo "Jera needs a Mac with Apple silicon." >&2; exit 1; }
  [ -d "$map" ] && [ -w "$map" ] || { echo "Cannot write to $map. Name another folder: ... | sh -s -- ~/Applications" >&2; exit 1; }

  tmp="$(mktemp -d)"
  trap 'rm -rf "$tmp"' EXIT
  curl -fsSL --proto '=https' --tlsv1.2 -o "$tmp/$pakket" \
    "https://github.com/wiebe-dejong/Jera/releases/download/v$versie/$pakket"
  echo "$sha256  $tmp/$pakket" | shasum -a 256 -c - >/dev/null 2>&1 ||
    { echo "The download does not match its checksum. Nothing was installed." >&2; exit 1; }
  tar -xzf "$tmp/$pakket" -C "$tmp"
  rm -rf "$map/Jera.app"
  mv "$tmp/Jera.app" "$map/Jera.app"
  open "$map/Jera.app"
}

installeer "$@"
