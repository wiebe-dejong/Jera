# Gedeeld door test-installeren.sh en test-updaten.sh: een nagemaakte release op deze computer, met een
# eigen sleutel. Alles staat in een tijdelijke map, met een eigen thuismap; de echte Jera, zijn
# gegevens en zijn sleutel komen er niet aan te pas.
proef="$(cd "$(dirname "$0")" && pwd)"
app_map="$(dirname "$proef")"
tmp="$(cd "$(mktemp -d "${TMPDIR:-/tmp}/jera-proef.XXXXXX")" && pwd -P)"
web="$tmp/web"
releases="$web/repos/wiebe-dejong/Jera/releases"
thuis="$tmp/thuis"
mkdir -p "$releases/tags" "$web/pakket" "$thuis" "$tmp/bouw" "$tmp/basis"
server=
fouten=0
begin="$(date +%s)"

opruimen() {
  [ -z "$server" ] || kill "$server" 2>/dev/null
  type netjes >/dev/null 2>&1 && netjes
  chmod -R u+w "$tmp" 2>/dev/null
  rm -rf "$tmp"
}
trap opruimen EXIT
trap 'exit 1' HUP INT TERM

stop() { echo "$1" >&2; exit 1; }
# goed <wat> <uitkomst> <patroon>: de uitkomst moet het patroon (van case) hebben.
goed() {
  # shellcheck disable=SC2254
  case "$2" in
    $3) echo "ok    $1" ;;
    *) echo "FOUT  $1: '$2', verwacht '$3'"; fouten=$((fouten + 1)) ;;
  esac
}
# tot <seconden> <commando ...>: wacht tot het commando lukt.
tot() {
  n=$(($1 * 5)); shift
  while [ $n -gt 0 ] && ! "$@" >/dev/null 2>&1; do n=$((n - 1)); sleep 0.2; done
}
klaar() {
  echo "$(($(date +%s) - begin)) s, $fouten fout"
  [ "$fouten" = 0 ]
}
noemt() { env -i HOME="$thuis" "$1/Contents/MacOS/Jera" --version 2>&1; }

# Een debug-build met de proefbron, in Jera.app gezet door de echte bundel.sh, ad hoc ondertekend.
bouw() {
  ~/.cargo/bin/cargo build -q --manifest-path "$app_map/Cargo.toml" --features updateproef,schermafdruk || exit 1
  cp "$app_map/target/debug/jera" "$tmp/bouw/jera"
  strip -x "$tmp/bouw/jera" 2>/dev/null
  codesign --force --sign - "$tmp/bouw/jera" 2>/dev/null
  JERA_BIN="$tmp/bouw/jera" JERA_ONDERTEKEN=- "$app_map/bundel.sh" "$tmp/basis" >/dev/null 2>&1 || stop "bundel.sh mislukt"
  begin="$(date +%s)" # Het bouwen telt niet mee.
}

# maak_app <versie> <map>: de proef-app die deze versie noemt.
maak_app() {
  mkdir -p "$2" && rm -rf "$2/Jera.app" && cp -cR "$tmp/basis/Jera.app" "$2/Jera.app"
  echo "$1" > "$2/Jera.app/Contents/Resources/proefversie"
  plutil -replace CFBundleShortVersionString -string "$1" "$2/Jera.app/Contents/Info.plist"
  codesign --force --sign - "$2/Jera.app" 2>/dev/null
}

# pak_in <map met Jera.app> <versie> [sleutel]: het ondertekende pakket, zoals uitbrengen.sh het maakt.
pak_in() {
  p="$web/pakket/jera-$2-aarch64-apple-darwin.tar.gz"
  COPYFILE_DISABLE=1 tar -c -C "$1" Jera.app | gzip -1 > "$p"
  ~/.cargo/bin/zipsign sign tar "$p" "${3:-$tmp/priv.key}" >/dev/null || stop "zipsign mislukt"
  meld "$2"
}

# meld <versie>: het antwoord van GitHub op de vraag naar deze release.
meld() {
  p="jera-$1-aarch64-apple-darwin.tar.gz"
  printf '{"tag_name":"v%s","name":"%s","created_at":"2026-12-25T00:00:00Z","body":"","assets":[{"name":"%s","url":"%s/pakket/%s","digest":"sha256:%s"}]}' \
    "$1" "$1" "$p" "$bron" "$p" "$(shasum -a 256 "$web/pakket/$p" | cut -d' ' -f1)" > "$releases/tags/v$1"
}
# nieuwste <versie>: dit is nu de laatste release.
nieuwste() { cp "$releases/tags/v$1" "$releases/latest"; }

# Een server die een bestand gewoon geeft; staat er `<bestand>.half` naast, dan breekt hij halverwege
# af, en met `<bestand>.traag` doet hij er een paar seconden over.
start_server() {
  cat > "$tmp/server.py" <<'EINDE'
import http.server, os, sys, time
class Server(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        pad = self.translate_path(self.path)
        if not os.path.isfile(pad): return self.send_error(404)
        data = open(pad, 'rb').read()
        self.send_response(200)
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        if os.path.exists(pad + '.half'): data = data[:len(data) // 2]
        deel = len(data) // 20 + 1
        try:
            for i in range(0, len(data), deel):
                if os.path.exists(pad + '.traag'): time.sleep(0.15)
                self.wfile.write(data[i:i + deel])
        except OSError: pass
os.chdir(sys.argv[1])
server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Server)
open(sys.argv[2], 'w').write(str(server.server_port))
server.serve_forever()
EINDE
  python3 "$tmp/server.py" "$web" "$tmp/poort" & server=$!
  while [ ! -s "$tmp/poort" ]; do sleep 0.05; done
  bron="http://127.0.0.1:$(cat "$tmp/poort")"
}

sleutels() {
  ~/.cargo/bin/zipsign gen-key "$tmp/priv.key" "$tmp/pub.key" >/dev/null &&
    ~/.cargo/bin/zipsign gen-key "$tmp/vals.key" "$tmp/vals.pub" >/dev/null || stop "zipsign mislukt"
}
