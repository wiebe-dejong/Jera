#!/bin/sh
# Installs Jera @VERSIE@ in /Applications, or in ~/Applications if you cannot write there.
# After that Jera keeps itself up to date.
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh
# In another folder:
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/installeer.sh | sh -s -- ~/Tools
#
# `uitbrengen.sh` vult de versie, het controlegetal en de laagste macOS in en zet dit bij de release.

stop() { echo "$1" >&2; exit 1; }

# Of er een Jera draait uit deze app. `ps` noemt het volle pad van het programma.
draait() { ps -axo comm= | grep -qxF "$1/Contents/MacOS/Jera"; }

ruim_op() {
  # Staat de oude app nog opzij, dan gaat die eerst terug.
  [ ! -d "$tmp/oud/Jera.app" ] || [ -e "$app" ] || mv "$tmp/oud/Jera.app" "$app" ||
    stop "Could not put the old Jera back. It is in $tmp/oud."
  rm -rf "$tmp"
}

# In een functie, en de aanroep op de laatste regel: een half opgehaald script doet niets.
installeer() {
  versie=@VERSIE@
  sha256=@SHA256@
  macos=@MACOS@
  pakket="jera-$versie-aarch64-apple-darwin.tar.gz"

  [ "$(uname -s)" = Darwin ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] ||
    stop "Jera needs a Mac with Apple silicon."
  hier="$(sw_vers -productVersion)"
  [ "$(printf '%s\n' "$macos" "$hier" | sort -V | head -1)" = "$macos" ] ||
    stop "Jera needs macOS $macos or later. This Mac has $hier."
  for nodig in curl tar shasum codesign; do
    command -v "$nodig" >/dev/null || stop "Jera needs $nodig to install."
  done

  if [ -n "$1" ]; then
    map="$1"
  elif [ -w /Applications ] && { [ -e /Applications/Jera.app ] || [ ! -e "$HOME/Applications/Jera.app" ]; }; then
    map=/Applications
  else
    map="$HOME/Applications"
  fi
  mkdir -p "$map" 2>/dev/null && [ -w "$map" ] ||
    stop "Cannot write to $map. Name another folder: ... | sh -s -- ~/Applications"
  map="$(cd "$map" && pwd -P)"
  app="$map/Jera.app"
  [ ! -e "$app" ] || [ -w "$app" ] || stop "Cannot replace $app: it belongs to another user."
  [ "$(df -Pk "$map" | awk 'NR == 2 { print $4 }')" -ge 153600 ] ||
    stop "Not enough disk space: Jera needs 150 MB in $map."

  # Naast het doel, dus op hetzelfde volume: wisselen is dan alleen een andere naam.
  tmp="$(mktemp -d "$map/.Jera-install.XXXXXX")" || stop "Cannot write to $map."
  trap ruim_op EXIT
  trap 'exit 1' HUP INT TERM
  echo "Downloading Jera $versie"
  curl -fsSL --proto '=https' --tlsv1.2 -o "$tmp/$pakket" \
    "https://github.com/wiebe-dejong/Jera/releases/download/v$versie/$pakket" ||
    stop "The download failed. Nothing was installed."
  echo "$sha256  $tmp/$pakket" | shasum -a 256 -c - >/dev/null 2>&1 ||
    stop "The download does not match its checksum. Nothing was installed."
  tar -xzf "$tmp/$pakket" -C "$tmp" && codesign --verify --deep --strict "$tmp/Jera.app" 2>/dev/null &&
    [ "$("$tmp/Jera.app/Contents/MacOS/Jera" --version)" = "$versie" ] ||
    stop "The new Jera does not run on this Mac. Nothing was installed."

  mkdir "$tmp/oud"
  [ ! -e "$app" ] || mv "$app" "$tmp/oud/Jera.app" || stop "Cannot replace $app. Nothing was installed."
  mv "$tmp/Jera.app" "$app" || stop "Could not put the new Jera in $map. Nothing was installed."

  if draait "$app"; then
    echo "Jera $versie is installed in $map. Restart Jera to use it."
  elif ps -axo comm= | grep -q '/Jera\.app/Contents/MacOS/Jera$'; then
    echo "Jera $versie is installed in $map. Another Jera is still open, so this one was not started."
  else
    echo "Jera $versie is installed in $map."
    open "$app"
  fi
}

installeer "$@"
