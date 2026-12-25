#!/bin/sh
# Removes Jera. Asks what may go; everything goes to the Trash. Never touches ~/.claude.
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/verwijder.sh | sh
# Without questions, with your tabs, settings and log:
#   curl -fsSL https://github.com/wiebe-dejong/Jera/releases/latest/download/verwijder.sh | sh -s -- --alles
# If Jera is not in /Applications or ~/Applications, name the folder it is in.

stop() { echo "$1" >&2; exit 1; }

# Het antwoord komt van het toetsenbord, want de invoer is dit script zelf.
vraag() {
  printf '%s [y/N] ' "$1" >/dev/tty
  read -r antwoord </dev/tty || return 1
  case "$antwoord" in [yY]*) ;; *) return 1 ;; esac
}

weg() {
  if command -v trash >/dev/null; then
    trash "$1"
  else
    mkdir -p "$HOME/.Trash" && mv "$1" "$HOME/.Trash/$(basename "$1") $(date '+%Y-%m-%d %H.%M.%S')"
  fi || stop "Could not move $1 to the Trash."
  echo "Moved to the Trash: $1"
}

verwijder() {
  alles=
  map=
  for woord in "$@"; do
    case "$woord" in
      --alles) alles=1 ;;
      -*) stop "Usage: verwijder.sh [--alles] [folder]" ;;
      *) map="$woord" ;;
    esac
  done
  [ -n "$HOME" ] && [ -d "$HOME" ] || stop "HOME is not set."
  ! ps -axo comm= | grep -q '/Jera\.app/Contents/MacOS/Jera$' || stop "Jera is still open. Quit it first."
  [ -n "$alles" ] || { : </dev/tty; } 2>/dev/null || stop "No terminal to ask in. Use --alles to remove everything."

  gevonden=
  if [ -n "$map" ]; then set -- "$map"; else set -- /Applications "$HOME/Applications"; fi
  for plek in "$@"; do
    [ -d "$plek/Jera.app" ] || continue
    gevonden=1
    [ -n "$alles" ] || vraag "Remove $plek/Jera.app?" || continue
    weg "$plek/Jera.app"
    # De vorige versie, die Jera bewaarde om naar terug te kunnen.
    rm -rf "$plek/.Jera-update"
  done
  [ -n "$gevonden" ] || echo "No Jera.app found."

  gegevens="$HOME/Library/Application Support/Jera"
  if [ -d "$gegevens" ]; then
    if [ -n "$alles" ] || vraag "Also remove your tabs, settings and log?"; then
      weg "$gegevens"
      voorkeuren="$HOME/Library/Preferences/local.jera.plist"
      [ ! -f "$voorkeuren" ] || weg "$voorkeuren"
    else
      echo "Kept: $gegevens"
    fi
  fi
}

verwijder "$@"
