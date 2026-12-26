#!/bin/sh
# Maakt de film opnieuw: neemt een nagespeelde ochtend op met de echte app, en monteert die met
# beelden, tekst en geluid. Vraagt ffmpeg (met libwebp), uv en macOS. Raakt je eigen Jera niet.
# Gebruik: app/proef/film/maak.sh <lege werkmap> <map voor de film>
#   JERA_BIN    een release-build met `--features schermafdruk`; zonder bouwt dit script hem
#   ZWAAR       een commando voor elke zware stap, bijvoorbeeld `nice -n 10`
#   OPNAME      een werkmap van een vorige keer: alleen opnieuw monteren
set -e
hier="$(cd "$(dirname "$0")" && pwd)"
app="$(cd "$hier/../.." && pwd)"
[ -n "$2" ] || { echo "Gebruik: app/proef/film/maak.sh <lege werkmap> <map voor de film>" >&2; exit 1; }
[ ! -e "$1" ] || [ -z "$(ls -A "$1")" ] || { echo "$1 is niet leeg." >&2; exit 1; }
mkdir -p "$1" "$2"
werk="$(cd "$1" && pwd)"
uit="$(cd "$2" && pwd)"
py="uv run -q --with pillow==13.0.0 --with numpy==2.5.5 python -B"

if [ -n "$OPNAME" ]; then
  opname="$(cd "$OPNAME" && pwd)"
else
  opname="$werk"
  if [ -z "$JERA_BIN" ]; then
    $ZWAAR cargo build --release --features schermafdruk --manifest-path "$app/Cargo.toml"
    JERA_BIN="$app/target/release/jera"
  fi
  export JERA_BIN
  "$app/proef/maak.sh" "$werk/proef" >/dev/null
  # Pas verder als deze build zijn gegevens echt in de proefmap zet.
  JERA_GEGEVENS="$werk/proef/gegevens" "$JERA_BIN" --gegevens | grep -x "$werk/proef/gegevens" >/dev/null
  python3 "$hier/thuis.py" "$werk/proef"
  # De ochtend eindigt met stoppen; daarna start Jera met dezelfde gegevens nog een keer.
  $ZWAAR "$hier/neem.sh" "$werk/proef" "$hier/ochtend.txt" "$werk/ochtend"
  $ZWAAR "$hier/neem.sh" "$werk/proef" "$hier/terug.txt" "$werk/terug"
fi

$ZWAAR $py "$hier/monteer.py" "$opname" "$werk/beeld.mp4"
$py "$hier/geluid.py" "$opname" "$werk/geluid.wav"
ffmpeg -v error -y -i "$werk/beeld.mp4" -c copy -movflags +faststart "$uit/jera-film-stil.mp4"
ffmpeg -v error -y -i "$werk/beeld.mp4" -i "$werk/geluid.wav" -c:v copy -af loudnorm=I=-20:TP=-2:LRA=9 -ar 48000 -c:a aac -b:a 160k \
  -shortest -movflags +faststart "$uit/jera-film.mp4"
# Het posterbeeld: twee sessies naast elkaar.
ffmpeg -v error -y -ss 21.6 -i "$werk/beeld.mp4" -frames:v 1 -q:v 2 "$uit/jera-film-poster.jpg"
# Voor de README: van vijf sessies tot en met twee naast elkaar.
$ZWAAR ffmpeg -v error -y -ss 0 -t 22.6 -i "$werk/beeld.mp4" -vf "fps=20,scale=1200:-2:flags=lanczos" \
  -c:v libwebp_anim -quality 90 -compression_level 6 -loop 0 "$app/../docs/jera.webp"
ls -l "$uit" "$app/../docs/jera.webp"
