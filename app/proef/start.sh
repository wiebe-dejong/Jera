#!/bin/sh
# Start een debug-build van Jera in een proefomgeving van maak.sh, los van de echte Jera.
# Gebruik: app/proef/start.sh <map> [map van een project ...]     JERA_BIN kiest een andere build.
set -e
app="$(cd "$(dirname "$0")/.." && pwd)"
map="$(cd "$1" && pwd)"; shift
[ -d "$map/thuis/.proef" ] || { echo "$map is geen proefomgeving." >&2; exit 1; }
bin="${JERA_BIN:-$app/target/debug/jera}"
# Een schone omgeving, zoals een app uit Finder die krijgt; alleen wat met JERA_ begint gaat mee.
exec env -i HOME="$map/thuis" USER="$(id -un)" SHELL="${PROEF_SHELL:-/bin/zsh}" TMPDIR="${TMPDIR:-/tmp}" \
  PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=en_US.UTF-8 JERA_GEGEVENS="$map/gegevens" \
  $(env | grep -E '^JERA_(SHOT|THEMA|START|GROOTTE|SVG|DOC)[A-Z_]*=' | grep -v ' ' || true) \
  ${JERA_TYPE:+"JERA_TYPE=$JERA_TYPE"} "$bin" "$@"
