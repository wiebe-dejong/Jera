#!/bin/sh
# Bewijst elke staat van de eerste start op een lege Mac: een kale thuismap zonder claude, login, git
# en projecten. De knoppen draaien de echte commando's, met een nagespeelde curl en xcode-select, dus
# er wordt niets gedownload en macOS vraagt niets.
# Gebruik: app/proef/lege-mac.sh <lege map>     De beelden komen in <map>/beelden.
# Nodig: cargo build --features schermafdruk    JERA_BIN kiest een andere build.
set -e
hier="$(cd "$(dirname "$0")" && pwd)"
[ -n "$1" ] || { echo "Gebruik: app/proef/lege-mac.sh <lege map>" >&2; exit 1; }
mkdir -p "$1"
basis="$(cd "$1" && pwd)"
[ -z "$(ls -A "$basis")" ] || { echo "$basis is niet leeg." >&2; exit 1; }
mkdir "$basis/beelden"
fout=0
pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true' EXIT INT TERM

# Een kale map met de naam $1. `.local/bin` staat bewust niet in het PATH: daar zet het
# installatiescript van Claude Code het neer voordat de shell dat weet.
kaal() {
  map="$basis/$1"
  "$hier/maak.sh" "$map" --kaal > /dev/null
  thuis="$map/thuis"
  mkdir -p "$thuis/nep" "$thuis/project"
  printf 'export PATH="$HOME/nep:/usr/bin:/bin:/usr/sbin:/sbin"\nPROMPT="%%1~ $ "\n' > "$thuis/.zshrc"
  touch "$thuis/.proef/zonder-git" "$thuis/.proef/uitgelogd"
  # claude: de nagespeelde, met een login die lukt.
  cat > "$map/claude" <<NEP
#!/bin/sh
if [ "\$1 \$2" = "auth login" ]; then sleep 6; rm -f "\$HOME/.proef/uitgelogd"; echo "Logged in."; exit; fi
[ "\$1 \$2" != "auth status" ] || [ ! -e "\$HOME/.proef/hangt" ] || exec sleep 60
exec "$hier/bin/claude" "\$@"
NEP
  # curl: geeft een installatiescript; zonder internet een fout.
  cat > "$thuis/nep/curl" <<NEP
#!/bin/sh
[ "\$*" = "-fsSL https://claude.ai/install.sh" ] || { echo "onverwacht: curl \$*" >&2; exit 9; }
[ ! -e "\$HOME/.proef/offline" ] || { rm "\$HOME/.proef/offline"; echo "curl: (6) Could not resolve host: claude.ai" >&2; exit 6; }
echo 'echo "Setting up Claude Code..."; sleep 6; mkdir -p ~/.local/bin; cp "$map/claude" ~/.local/bin/claude; echo "Installation complete!"'
NEP
  printf '#!/bin/sh\necho "xcode-select: note: install requested for command line developer tools"\n(sleep 20; rm -f "$HOME/.proef/zonder-git") >/dev/null 2>&1 &\n' > "$thuis/nep/xcode-select"
  chmod +x "$map/claude" "$thuis/nep/curl" "$thuis/nep/xcode-select"
}
installeer() { mkdir -p "$thuis/.local/bin"; cp "$map/claude" "$thuis/.local/bin/claude"; }

# Draait de stappen in $2 voor de kale map $1, en bewaart bij elke `@staat` een beeld.
draai() {
  naam="$1"
  JERA_SHOT="$map/shot.png" JERA_TYPE="$2|@staat einde" "$hier/start.sh" "$map" > "$map/log" 2>&1 &
  pid=$!
  gezien=0
  for _ in $(seq 1 3000); do
    kill -0 "$pid" 2>/dev/null || break
    nu="$(grep -c '^staat ' "$map/log" || true)"
    if [ "$nu" -gt "$gezien" ]; then
      gezien=$nu
      woord="$(grep '^staat ' "$map/log" | tail -1 | sed 's/^staat \([^:]*\):.*/\1/')"
      # Het volgende beeld: het vorige kan van voor deze stap zijn.
      touch "$map/merk"
      for _ in $(seq 1 50); do [ "$map/shot.png" -nt "$map/merk" ] && break; sleep 0.1; done
      [ ! -e "$map/shot.png" ] || cp "$map/shot.png" "$basis/beelden/$naam-$woord${JERA_THEMA:+-$JERA_THEMA}.png"
      [ "$woord" != einde ] || break
    fi
    sleep 0.1
  done
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  pid=
}
# In de staat $1 hoort de tekst $2 te staan.
klopt() {
  regel="$(grep "^staat $1:" "$map/log" || true)"
  case "$regel" in
    *"$2"*) echo "goed   $naam / $1: $2" ;;
    *) echo "FOUT   $naam / $1: $2"; echo "       ${regel:-geen antwoord}"; fout=1 ;;
  esac
}
w='@wacht|@wacht|@wacht|@wacht|@wacht|@wacht'

kaal leeg
touch "$thuis/.proef/offline"
draai leeg "@staat niets|@doe claude|@wacht|@wacht|@wacht|@wacht|@wacht|@staat mislukt|@doe claude|@staat bezig|$w|$w|@staat claude|@doe login|@staat inloggen|$w|$w|@staat login|@doe git|@wacht|@wacht|@wacht|@wacht|@staat gevraagd|$w|$w|$w|@staat git|@map $thuis/project|@wacht|@wacht|@wacht|@staat project"
klopt niets "lijst=true claude=Ontbreekt login=Onbekend git=Ontbreekt hulp=geen tabs=0 sessies=0 openen=false"
klopt mislukt "claude=Ontbreekt login=Onbekend git=Ontbreekt hulp=af"
klopt bezig "claude=Ontbreekt login=Onbekend git=Ontbreekt hulp=loopt"
klopt claude "lijst=true claude=Er login=Ontbreekt git=Ontbreekt hulp=geen"
klopt inloggen "claude=Er login=Ontbreekt git=Ontbreekt hulp=loopt"
klopt login "lijst=true claude=Er login=Er git=Ontbreekt hulp=geen"
klopt gevraagd "lijst=true claude=Er login=Er git=Ontbreekt hulp=af"
klopt git "lijst=true claude=Er login=Er git=Er hulp=geen tabs=0"
klopt project "lijst=false claude=Er login=Er git=Er hulp=geen tabs=1 sessies=1"

# Een project openen zonder claude: de sessie wacht, en start vanzelf als claude er is.
kaal wacht
rm "$thuis/.proef/uitgelogd"
draai wacht "@map $thuis/project|@wacht|@wacht|@wacht|@staat wacht|@doe claude|$w|$w|@wacht|@staat gestart"
klopt wacht "lijst=true claude=Ontbreekt login=Onbekend git=Ontbreekt hulp=geen tabs=1 sessies=1"
klopt gestart "lijst=false claude=Er login=Er git=Ontbreekt hulp=geen tabs=1 sessies=1"
[ -n "$(ls "$thuis/.claude/sessions" 2>/dev/null)$(ls "$thuis/.claude/projects")" ] || { echo "FOUT   wacht: claude is niet gestart"; fout=1; }

# Zonder git en zonder login start een sessie gewoon.
kaal zondergit
installeer
draai zondergit "@map $thuis/project|@wacht|@wacht|@wacht|@staat sessie"
klopt sessie "lijst=false claude=Er login=Ontbreekt git=Ontbreekt hulp=geen tabs=1 sessies=1"

# Wat niet te controleren is, houdt niemand tegen: de login antwoordt niet.
kaal hangt
installeer
rm "$thuis/.proef/zonder-git"; touch "$thuis/.proef/hangt"
draai hangt "$w|$w|$w|@staat onbekend"
klopt onbekend "lijst=false claude=Er login=Onbekend git=Er hulp=geen tabs=0 sessies=0 openen=true"

# Wie alles heeft, ziet de lijst niet. Codex en Gebo staan in het menu zodra ze er zijn.
kaal alles
installeer
rm "$thuis/.proef/zonder-git" "$thuis/.proef/uitgelogd"
cp /usr/bin/true "$thuis/nep/codex"
printf 'gebo() { true; }\n' >> "$thuis/.zshrc"
draai alles "@staat alles"
klopt alles "lijst=false claude=Er login=Er git=Er hulp=geen tabs=0 sessies=0 openen=true menu=claude code,terminal,codex"
case "$regel" in *gebo*) echo "goed   alles: gebo als functie in de shell" ;; *) echo "FOUT   alles: gebo"; fout=1 ;; esac

[ "$fout" = 0 ] && echo "Alles klopt. Beelden: $basis/beelden"
exit "$fout"
