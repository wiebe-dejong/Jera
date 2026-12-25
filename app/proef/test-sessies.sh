#!/bin/sh
# Beproeft in een echt venster wat er met lopende sessies gebeurt: de vraag bij het afsluiten, een
# programma dat omvalt en opnieuw start, een tweede Jera met dezelfde gegevens, een tikfout in
# instellingen.json, en wat er na het afsluiten bewaard is.
# Gebruik: app/proef/test-sessies.sh <lege map>
# Nodig: cargo build --features schermafdruk    JERA_BIN kiest een andere build.
hier="$(cd "$(dirname "$0")" && pwd)"
[ -n "$1" ] || { echo "Gebruik: app/proef/test-sessies.sh <lege map>" >&2; exit 1; }
map="$("$hier/maak.sh" "$1" | tail -1)"
[ -d "$map/thuis/.proef" ] || exit 1
thuis="$map/thuis"; gegevens="$map/gegevens"; projecten="$thuis/Projects"
fout=0
pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 1' INT TERM

# Claude doet er zo lang over om te starten als er in ~/.proef/traag staat.
mv "$thuis/.local/bin/claude" "$thuis/.local/bin/claude-echt"
printf '#!/bin/sh\nsleep "$(cat "$HOME/.proef/traag" 2>/dev/null || echo 0)"\nexec "$HOME/.local/bin/claude-echt" "$@"\n' > "$thuis/.local/bin/claude"
chmod +x "$thuis/.local/bin/claude"
echo '[{"stand":"busy","wacht":14},{"stand":"idle"}]' > "$thuis/.proef/scenario/bezig.json"
echo '[{"stand":"shell"}]' > "$thuis/.proef/scenario/shell.json"

goed() { # goed <wat> <uitkomst> <patroon>
  # shellcheck disable=SC2254
  case "$2" in $3) echo "goed   $1" ;; *) echo "FOUT   $1: '$2', verwacht '$3'"; fout=1 ;; esac
}
start() { # start <stappen> [map ...]
  stappen="$1"; shift
  JERA_SHOT="$map/shot.png" JERA_TYPE="$stappen" "$hier/start.sh" "$map" "$@" > "$map/log" 2>&1 &
  pid=$!
}
staat() { # staat <woord>: wacht tot die stap er was, en geeft hem
  n=600
  while [ $n -gt 0 ] && ! grep "^staat $1:" "$map/log" && draait; do n=$((n - 1)); sleep 0.1; done
}
wacht_op() { # wacht_op <seconden> <commando ...>
  n=$(($1 * 5)); shift
  while [ $n -gt 0 ] && ! "$@" >/dev/null 2>&1; do n=$((n - 1)); sleep 0.2; done
}
draait() { kill -0 "$pid" 2>/dev/null; }
weg() { ! draait; }
klaar() { wacht_op 40 weg; draait && { echo "FOUT   $1: Jera stopt niet"; fout=1; kill "$pid"; }; wait "$pid" 2>/dev/null; pid=; }
w='@wacht|@wacht|@wacht'

# De sessie wordt klaar terwijl de stopvraag er staat: die gaat weg, en de toetsen gaan weer naar de sessie.
echo bezig > "$thuis/.proef/rij"
start "@stop|@staat vraag|$w|$w|$w|$w|@staat klaar|toets h|toets o|toets i|toets enter|$w|@staat getypt|@stop" "$projecten/orbit-web"
goed "een bezige sessie: Jera vraagt het" "$(staat vraag)" "*standen=Bezig vraag=true"
goed "ze is klaar: de vraag is weg" "$(staat klaar)" "*vraag=false"
goed "Enter sluit Jera niet" "$(staat getypt)" "*tabs=1 sessies=1*vraag=false"
goed "en wat ik typ komt aan" "$(cat "$thuis/.claude/projects/"*/*.jsonl)" '*"aiTitle": "hoi"*'
klaar "zonder bezige sessie"
goed "de sessie is bewaard, met haar gesprek" "$(cat "$gegevens/sessies.json")" '*orbit-web*"gesprek":"*'
rm -f "$gegevens/sessies.json"

# Een commando van Claude op de achtergrond, en een programma in een gewone terminal.
echo shell > "$thuis/.proef/rij"
start "@stop|@staat shell|toets escape|@staat gebleven" "$projecten/orbit-web"
goed "Claude heeft nog een commando lopen: Jera vraagt het" "$(staat shell)" "*standen=Idle vraag=true"
goed "Escape: Jera blijft" "$(staat gebleven)" "*vraag=false"
kill "$pid"; klaar "shell"
rm -f "$gegevens/sessies.json"
start "@terminal|$w|$w|$w|cat\\r|$w|@stop|@staat loopt|toets escape|@wacht|toets ctrl-c|$w|@kies 0|@staat om|$w|@opnieuw opnieuw|$w|$w|@staat terug|$w|$w|$w|@en|@wacht|@staat taal|$w|@tab 1|@stop" "$projecten/orbit-web"
goed "een programma in een terminal: Jera vraagt het" "$(staat loopt)" "*standen=Idle,Idle vraag=true"

# Claude valt om, en start opnieuw. Dat duurt even: tot dan is de sessie bezig, ze wacht niet op mij.
staat om >/dev/null
echo 2.5 > "$thuis/.proef/traag"
kill -9 "$(sed 's/.*"pid": \([0-9]*\).*/\1/' "$thuis/.claude/sessions/"*.json | head -1)"
goed "opnieuw: de sessie start, ze wacht niet op mij" "$(staat opnieuw)" "*standen=Bezig,*"
goed "daarna is ze klaar" "$(staat terug)" "*standen=Idle,*"
rm "$thuis/.proef/traag"

# Een tweede Jera met dezelfde gegevens.
draait || { echo "FOUT   de eerste Jera draait niet meer"; exit 1; }
begin="$(date +%s)"
uit="$("$hier/start.sh" "$map" "$projecten/harbor-api" 2>&1)"; code=$?
goed "een tweede Jera stopt meteen" "$code $(($(date +%s) - begin)) $uit" "0 [0-5] "
wacht_op 10 grep -q harbor-api "$gegevens/sessies.json"
goed "zijn map staat open in de eerste" "$(cat "$gegevens/sessies.json")" '*orbit-web*harbor-api*'

# Een tikfout in instellingen.json: het bestand blijft staan tot Jera er zelf overheen schrijft.
printf '{"iconen":"kleur","breedte_kolom":300,}' > "$gegevens/instellingen.json"
sleep 4
staat terug >/dev/null
goed "een tikfout blijft staan" "$(cat "$gegevens/instellingen.json")" '{"iconen":"kleur","breedte_kolom":300,}'
staat taal >/dev/null
goed "Jera schrijft: het goede bestand" "$(cat "$gegevens/instellingen.json")" '{"taal":"en"}'
goed "en het mijne staat apart" "$(cat "$gegevens/"instellingen.json.kapot-*)" '{"iconen":"kleur","breedte_kolom":300,}'
klaar "aan het eind"
goed "de laatste stand is bewaard" "$(cat "$gegevens/sessies.json")" '{"actief":1,*orbit-web*"soort":"terminal"*harbor-api*'

[ "$fout" = 0 ] && echo "Alles klopt."
exit "$fout"
