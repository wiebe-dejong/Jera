#!/bin/sh
hier="$(cd "$(dirname "$0")" && pwd)"
[ -n "$1" ] || { echo "Gebruik: app/proef/meet.sh <lege map>" >&2; exit 1; }
bin="${JERA_BIN:-$hier/../target/release/jera}"
[ -x "$bin" ] || { echo "Geen build: cargo build --release --features schermafdruk" >&2; exit 1; }

belasting() { uptime | sed 's/.*averages*: //; s/[ ,].*//'; }
druk="$(belasting)"
if [ -z "$MEET_DRUK" ] && [ "${druk%%.*}" -ge 12 ]; then
  echo "De Mac heeft het te druk om te meten: belasting $druk, en het moet onder de 12 zijn." >&2
  exit 2
fi

pid=
trap '[ -z "$pid" ] || kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 1' HUP INT TERM

map="$("$hier/maak.sh" "$1" | tail -1)"
[ -d "$map/thuis/.proef" ] || exit 1
schoon() { env -i HOME="$map/thuis" USER="$(id -un)" SHELL=/bin/zsh TMPDIR="${TMPDIR:-/tmp}" PATH=/usr/bin:/bin:/usr/sbin:/sbin LANG=en_US.UTF-8 JERA_GEGEVENS="$map/gegevens" "$@"; }

zegt="$(schoon "$bin" --gegevens 2>/dev/null </dev/null)"
[ "$zegt" = "$map/gegevens
updater: uit" ] || { echo "Deze build bewaart zijn gegevens niet in de proefmap, of werkt zichzelf bij: $zegt" >&2; exit 1; }

python3 "$hier/grote-repo.py" "$map/thuis/Projects/big-repo" || exit 1
git init -q "$map/thuis/Projects/tide-app"
python3 - "$map" <<'EINDE_PY' || exit 1
import json, os, re, sys, uuid
map_ = sys.argv[1]
thuis = f"{map_}/thuis"
tabs = []
for naam in ["big-repo", "orbit-web", "harbor-api", "field-notes", "tide-app"]:
    root = f"{thuis}/Projects/{naam}"
    gesprekken = f"{thuis}/.claude/projects/" + re.sub(r"[^A-Za-z0-9]", "-", root)
    os.makedirs(gesprekken)
    def gesprek(regels):
        id_ = str(uuid.uuid4())
        with open(f"{gesprekken}/{id_}.jsonl", "w") as f:
            f.write(json.dumps({"type": "user", "cwd": root, "sessionId": id_}) + "\n")
            f.write(json.dumps({"type": "ai-title", "aiTitle": "Fix the upload queue", "sessionId": id_}) + "\n")
            regel = json.dumps({"type": "assistant", "message": {"content": [{"type": "text", "text": "x" * 2000}]}}) + "\n"
            f.write(regel * regels)
        return id_
    for _ in range(40):
        gesprek(5)
    sessies = [{"map": root, "soort": "claude", "gesprek": gesprek(2500), "naam": None} for _ in range(2)]
    sessies += [{"map": root, "soort": "terminal", "gesprek": None, "naam": None} for _ in range(2)]
    tabs.append({"root": root, "gekozen": 2, "sessies": sessies})
os.makedirs(f"{map_}/gegevens")
json.dump({"actief": 0, "tabs": tabs}, open(f"{map_}/gegevens/sessies.json", "w"))
with open(f"{map_}/klein.md", "w") as f:
    f.write("# Klein\n")
with open(f"{map_}/groot.md", "w") as f:
    f.writelines(f"## Deel {i}\n\nEen alinea met **nadruk**, `code` en een [link](https://example.com/{i}).\n\n- een\n- twee\n\n" for i in range(5000))
with open(f"{map_}/groot.json", "w") as f:
    json.dump([{"id": i, "naam": f"rij {i}", "delen": [i, i + 1], "aan": i % 2 == 0} for i in range(25000)], f)
with open(f"{map_}/groot.csv", "w") as f:
    f.writelines(f"{i},naam {i},{i * 7},een stuk tekst\n" for i in range(100000))
with open(f"{map_}/log", "w") as f:
    for i in range(10000):
        f.write(f"\x1b[2m12:{i // 60 % 60:02}:{i % 60:02}\x1b[0m \x1b[3{i % 6 + 1}m{['info', 'warn', 'build'][i % 3]}\x1b[0m src/part{i % 200}/file{i}.ts \x1b[1m{i * 7} ms\x1b[0m compiled with {i % 9} notes\n")
EINDE_PY

schoon JERA_MEET="$map" "$bin" >"$map/uit" 2>"$map/fout" &
pid=$!
python3 - "$pid" "$map/uit" <<'EINDE_PY' || exit 1
import select, sys, time
kijk = select.kqueue()
weg = select.kevent(int(sys.argv[1]), select.KQ_FILTER_PROC, select.KQ_EV_ADD, select.KQ_NOTE_EXIT)
if not kijk.control([weg], 1, 240):
    sys.exit("Na vier minuten nog niet klaar.")
einde = time.time()
regels = [regel.split() for regel in open(sys.argv[2])]
begin = [float(regel[2]) for regel in regels if regel[:2] == ["meet", "sluiten_begin"]]
if begin:
    print("meet sluiten", (einde - begin[0]) * 1000, file=open(sys.argv[2], "a"))
EINDE_PY
grep '^meet:' "$map/fout" >&2
if ! grep -q '^meet klaar' "$map/uit"; then
  cat "$map/uit" "$map/fout" >&2
  exit 1
fi
pid=

python3 - "$map/uit" <<'EINDE_PY'
import sys
GRENZEN = """
start | 1500 | ms | start tot het eerste beeld | langer voelt als wachten
start_typen | 2500 | ms | start tot een getypte letter | dan staan twintig sessies terug
git_eerste_keer | 3000 | ms | git-paneel, eerste keer lezen | op de achtergrond, klaar voor iemand het opent
geheugen_start | 400 | MB | geheugen na de start | twintig lege sessies
rust_voor | 3 | % | rekentijd in rust, vooraan | een accu merkt meer
rust_voor_gewekt | 100 | /s | wakker worden in rust, vooraan | vaker, en de processor slaapt niet meer
rust_voor_beelden | 3 | /s | beelden in rust, vooraan | alleen de cursor knippert, twee keer per seconde
bezig | 5 | % | rekentijd terwijl Claude bezig is | alleen het boogje draait
rust_achter | 1.5 | % | rekentijd in rust, op de achtergrond | niemand kijkt
rust_achter_gewekt | 50 | /s | wakker worden in rust, achtergrond | de helft van vooraan
rust_achter_beelden | 1 | /s | beelden in rust, op de achtergrond | er verandert niets
typen | 16 | ms | toets tot beeld, vijf sessies druk | twee beelden: niet te merken
typen_p95 | 33 | ms | toets tot beeld, traagste 5% | vier beelden: net niet te merken
typen_beelden | 45 | /s | beelden bij vijf drukke sessies | twee per toets; uitvoer buiten beeld tekent niet
typen_belasting | 30 | % | rekentijd bij vijf drukke sessies | 2 MB uitvoer per seconde, een derde van een kern
wissel_kies | 16 | ms | andere sessie | twee beelden
wissel_tab | 16 | ms | andere tab | twee beelden
scrollen | 8.3 | ms | beeld bij scrollen in 10.000 regels | een beeld, anders hapert het
uitvoer_100mb | 10000 | ms | 100 MB uitvoer | een terminal mag een build niet ophouden
geheugen_100mb | 500 | MB | geheugen na 100 MB uitvoer | de geschiedenis houdt 10.000 regels vast
stroom | 8.3 | ms | beeld tijdens yes | een beeld
stroom_stop | 500 | ms | Ctrl-C tot yes weg is | langer lijkt vastgelopen
git_openen | 33 | ms | git-paneel openen | vier beelden
git_lezen | 1000 | ms | git-paneel opnieuw lezen | 20.000 commits, 200 branches, 20.000 bestanden
git_scrollen | 8.3 | ms | beeld bij scrollen in het git-paneel | een beeld
map_openen | 16 | ms | map openen in Bestanden, 1.200 regels | twee beelden
open_venster | 300 | ms | Documenten openen, klein bestand | een nieuw venster
open_markdown | 300 | ms | markdown van 0,5 MB openen | langer voelt als wachten
open_json | 300 | ms | json van 1,5 MB openen | langer voelt als wachten
open_tabel | 500 | ms | csv van 100.000 rijen openen | langer voelt als wachten
sluiten | 500 | ms | stoppen tot het proces weg is | twintig sessies stoppen mee
"""
gemeten = dict(regel.split()[1:3] for regel in open(sys.argv[1]) if regel.startswith("meet "))
boven = 0
print(f"{'':42}{'gemeten':>10}{'grens':>8}")
for regel in GRENZEN.strip().splitlines():
    naam, grens, eenheid, wat, reden = [deel.strip() for deel in regel.split("|")]
    nu = float(gemeten.get(naam, "nan"))
    goed = nu <= float(grens)
    boven += not goed
    print(f"{wat:42}{nu:>10.1f}{grens:>8} {eenheid:3}{'' if goed else '  TE HOOG  ' + reden}")
print("Het scherm", "stond aan: GPUI tekende zelf." if gemeten.get("zichtbaar") == "1" else "toonde het venster niet: de meting tekende zelf.")
sys.exit(boven > 0)
EINDE_PY
uitkomst=$?
echo "Belasting van de Mac: $druk voor de meting, $(belasting) erna."
exit $uitkomst
