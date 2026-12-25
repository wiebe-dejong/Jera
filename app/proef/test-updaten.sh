#!/bin/sh
# Beproeft de updater met een nagemaakte release: ophalen, plaatsen, terugzetten en alles wat mis kan
# gaan. Raakt de echte Jera niet. Gebruik: app/proef/test-updaten.sh [--venster]
#   --venster: ook met een echt venster, dat even vooraan komt
. "$(dirname "$0")/test-hulp.sh"
netjes() {
  [ -z "$volumes" ] || for v in $volumes; do hdiutil detach -force "$v" >/dev/null 2>&1; done
  [ -z "$pid" ] || kill $pid 2>/dev/null
}
bouw; start_server; sleutels
echo "bouwen en inpakken"
gegevens="$tmp/gegevens"
apps="$tmp/Mijn programma's"
app="$apps/Jera.app"
pid= volumes=
stand="$gegevens/update/stand.json"

for v in 0.9.0 0.9.1 0.9.2; do maak_app $v "$tmp/klaar/$v"; done
pak_in "$tmp/klaar/0.9.1" 0.9.1
pak_in "$tmp/klaar/0.9.2" 0.9.2 "$tmp/vals.key"
# Een build die niet draait, en een oud pakket onder een nieuwe naam.
mkdir -p "$tmp/klaar/kapot/Jera.app/Contents/MacOS"
printf '#!/bin/sh\nexit 1\n' > "$tmp/klaar/kapot/Jera.app/Contents/MacOS/Jera"
chmod +x "$tmp/klaar/kapot/Jera.app/Contents/MacOS/Jera"
pak_in "$tmp/klaar/kapot" 0.9.3
cp "$web/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz" "$web/pakket/jera-0.9.4-aarch64-apple-darwin.tar.gz"; meld 0.9.4
cp "$releases/tags/v0.9.1" "$tmp/goed.json"

# Een schone Jera 0.9.0 en een lege gegevensmap.
vers() {
  chmod -R u+w "$apps" 2>/dev/null; rm -rf "$apps" "$gegevens"; mkdir -p "$apps"
  cp -cR "$tmp/klaar/0.9.0/Jera.app" "$app"
  rm -f "$web/pakket/"*.half "$web/pakket/"*.traag
  nieuwste "${1:-0.9.1}"
}
jera() { # jera [NAAM=waarde ...]: start de app zonder venster en noem de staat
  env -i HOME="$thuis" PATH=/usr/bin:/bin TMPDIR="$tmp" JERA_GEGEVENS="$gegevens" JERA_UPDATE_BRON="$bron" \
    JERA_UPDATE_SLEUTEL="$tmp/pub.key" JERA_PROEF_KIJK=1 "$@" "$app/Contents/MacOS/Jera" 2>>"$tmp/fouten.log"
}

vers
goed "nieuwe versie staat klaar" "$(jera)" '0.9.0 *staat=Klaar("0.9.1")*'
goed "de app is nog de oude" "$(noemt "$app")" 0.9.0
goed "volgende start plaatst hem" "$(jera)" '0.9.1 *staat=Rust*'
goed "de vorige blijft als reserve" "$(noemt "$apps/.Jera-update/vorige/Jera.app")" 0.9.0
goed "de nieuwe is goedgekeurd" "$(cat "$stand")" '*"proef":null*'
goed "het pakket is opgeruimd" "$(ls "$gegevens/update")" "slot
stand.json"
echo '{"tag_name":"v0.8.0","name":"x","created_at":"x","assets":[]}' > "$releases/latest"
goed "nooit naar een oudere release" "$(jera)" '0.9.1 *staat=Rust*'

vers; jera >/dev/null; rm -rf "$app"; cp -cR "$tmp/klaar/0.9.2/Jera.app" "$app"
goed "wat klaarstaat is ouder dan de app" "$(jera)" '0.9.2 *staat=Rust*'

vers 0.9.2
goed "andere sleutel" "$(jera)" '0.9.0 *Mislukt("0.9.2", Handtekening)*'
vers 0.9.4
goed "oud pakket onder een nieuwe naam" "$(jera)" '0.9.0 *Mislukt("0.9.4", Handtekening)*'
vers; sed -i '' 's/sha256:..../sha256:0000/' "$releases/latest" "$releases/tags/v0.9.1"
goed "verkeerd controlegetal" "$(jera)" '0.9.0 *Mislukt("0.9.1", Handtekening)*'
cp "$tmp/goed.json" "$releases/tags/v0.9.1"
vers; jera >/dev/null
printf X | dd of="$gegevens/update/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz" bs=1 seek=5000 conv=notrunc 2>/dev/null
goed "pakket veranderd na het klaarzetten" "$(jera)" '0.9.0 start=Mislukt("0.9.1", Handtekening)*Klaar("0.9.1")*'

vers; touch "$web/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz.half"
goed "verbinding valt halverwege weg" "$(jera)" '0.9.0 *Mislukt("0.9.1", Verbinding)*'
goed "er blijft geen half pakket" "$(ls "$gegevens/update/pakket")" ""
rm "$web/pakket/"*.half
goed "daarna lukt het" "$(jera)" '0.9.0 *Klaar("0.9.1")*'
vers
goed "geen internet" "$(jera JERA_UPDATE_BRON=http://127.0.0.1:1)" '0.9.0 *staat=Rust*gevraagd=Some(false)*'

vers 0.9.3
goed "build die niet draait" "$(jera)" '0.9.0 *Mislukt("0.9.3", StartNiet)*'
goed "en die komt niet nog eens" "$(jera)" '0.9.0 *staat=Rust*'

vers; jera >/dev/null
for n in 1 2; do jera JERA_PROEF_STUK=0.9.1; goed "de nieuwe valt om, keer $n" "$? $(noemt "$app")" '3 0.9.1'; done
goed "Jera gaat terug" "$(jera JERA_PROEF_STUK=0.9.1)" '0.9.0 start=Mislukt("0.9.1", StartNiet)*'
goed "en probeert die versie niet weer" "$(jera)" '0.9.0 start=Rust staat=Rust*'

vers; jera >/dev/null; chmod a-w "$apps"
goed "geen schrijfrecht bij het plaatsen" "$(jera)" '0.9.0 start=Mislukt("0.9.1", Rechten)*'
goed "de app staat er nog" "$(noemt "$app")" 0.9.0
vers; chmod a-w "$apps"
goed "geen schrijfrecht bij het ophalen" "$(jera)" '0.9.0 *Mislukt("0.9.1", Rechten)*'
goed "en dan haalt hij niets op" "$(ls "$gegevens/update")" "slot
stand.json"

# Twee tegelijk: de tweede wacht op het slot van de gegevensmap en plaatst dan wat de eerste ophaalde.
vers; touch "$web/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz.traag"
jera > "$tmp/een" & een=$!
sleep 1.5
goed "tweede Jera tijdens het ophalen" "$(jera)" '0.9.1 *staat=Rust gevraagd=Some(true)*'
wait $een
goed "de eerste gaat door" "$(cat "$tmp/een")" '0.9.0 *Klaar("0.9.1")*'
# Hard gestopt tijdens het ophalen.
vers; touch "$web/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz.traag"
env -i HOME="$thuis" TMPDIR="$tmp" JERA_GEGEVENS="$gegevens" JERA_UPDATE_BRON="$bron" JERA_UPDATE_SLEUTEL="$tmp/pub.key" \
  JERA_PROEF_KIJK=1 "$app/Contents/MacOS/Jera" 2>/dev/null & een=$!
sleep 1.5; kill -9 $een; wait $een 2>/dev/null
rm "$web/pakket/"*.traag
goed "na een harde stop" "$(jera) $(jera)" '0.9.0 *Klaar("0.9.1")* 0.9.1 *'

# Een alleen-lezen volume, zoals App Translocation, en een volume zonder ruimte.
vers
hdiutil create -quiet -srcfolder "$apps" -volname JeraProef -format UDRO "$tmp/vol.dmg"
mkdir "$tmp/lees"; hdiutil attach -quiet -nobrowse -readonly -mountpoint "$tmp/lees" "$tmp/vol.dmg"; volumes="$tmp/lees"
app="$tmp/lees/Jera.app"
goed "alleen-lezen plek" "$(jera)" '0.9.0 *Mislukt("0.9.1", AlleenLezen)*'
hdiutil create -quiet -size 160m -fs APFS -volname JeraVol "$tmp/klein.dmg"
mkdir "$tmp/klein"; hdiutil attach -quiet -nobrowse -mountpoint "$tmp/klein" "$tmp/klein.dmg"; volumes="$volumes $tmp/klein"
cp -R "$tmp/klaar/0.9.0/Jera.app" "$tmp/klein/"
app="$tmp/klein/Jera.app"; rm -rf "$gegevens"
goed "volle schijf" "$(jera)" '0.9.0 *Mislukt("0.9.1", Vol)*'
goed "en de app werkt nog" "$(noemt "$app")" 0.9.0
app="$apps/Jera.app"

# De overgang: de updater van 0.5.10 zelf, alleen met een andere bron en sleutel, neemt deze release aan.
git -C "$app_map" show 3606c39:app/src/update.rs > "$tmp/oud.rs" || stop "commit 3606c39 ontbreekt"
mkdir -p "$app_map/target/proef-0510/src"
sed -e "s|\.\./update\.pub|$app_map/target/proef-0510/update.pub|" -e 's|cfg!(debug_assertions)|false|' \
  -e 's|\.repo_owner("wiebe-dejong")|.api_base_url(std::env::var("JERA_UPDATE_BRON").unwrap()).repo_owner("wiebe-dejong")|' \
  "$tmp/oud.rs" > "$app_map/target/proef-0510/src/update.rs"
cp "$tmp/pub.key" "$app_map/target/proef-0510/update.pub"
cp "$app_map/Cargo.lock" "$app_map/target/proef-0510/"
cat > "$app_map/target/proef-0510/src/main.rs" <<'EINDE'
mod update;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") { return println!("{}", update::VERSIE); }
    update::bij_start();
    println!("0.5.10 draait door");
}
EINDE
{ printf '[package]\nname = "jera"\nversion = "0.5.10"\nedition = "2024"\n[workspace]\n[dependencies]\n'; grep '^self_update' "$app_map/Cargo.toml"; } > "$app_map/target/proef-0510/Cargo.toml"
~/.cargo/bin/cargo build -q --offline --manifest-path "$app_map/target/proef-0510/Cargo.toml" || stop "0.5.10 bouwt niet"
vers
cp "$app_map/target/proef-0510/target/debug/jera" "$app/Contents/MacOS/Jera"
rm "$app/Contents/Resources/proefversie"; codesign --force --sign - "$app" 2>/dev/null
goed "dit is 0.5.10" "$(noemt "$app")" 0.5.10
mkdir -p "$gegevens" "$thuis/project"
# Zoals 0.5.10 ze schrijft.
printf '{"actief":0,"tabs":[{"root":"%s","gekozen":0,"sessies":[{"map":"%s","soort":"terminal","gesprek":null,"naam":"mijn sessie"}]}]}' \
  "$thuis/project" "$thuis/project" > "$gegevens/sessies.json"
printf '{"breedte_kolom":333.0,"breedte_git":null,"iconen":"kleur","taal":"en"}' > "$gegevens/instellingen.json"
goed "0.5.10 neemt de nieuwe release aan" "$(jera)" '0.9.1 *'
goed "en de app is vervangen" "$(noemt "$app")" 0.9.1

if [ "$1" = --venster ]; then
  # Met een venster: de bestanden van 0.5.10 worden gelezen, en herstarten plaatst de update, zonder
  # nog een vraag over het programma dat in de terminal draait.
  rm -rf "$app" "$gegevens/update"; cp -cR "$tmp/klaar/0.9.0/Jera.app" "$app"
  env -i HOME="$thuis" SHELL=/bin/zsh PATH=/usr/bin:/bin TMPDIR="$tmp" JERA_GEGEVENS="$gegevens" JERA_UPDATE_BRON="$bron" \
    JERA_UPDATE_SLEUTEL="$tmp/pub.key" JERA_SHOT="${JERA_SHOT:-$tmp/beeld.png}" JERA_TYPE='cat\r|@wacht|@wacht|@wacht|@wacht|@wacht|@update herstart' \
    "$app/Contents/MacOS/Jera" 2>>"$tmp/fouten.log" & een=$!
  pid=$een
  tot 60 grep -q '"klaar":"0.9.1"' "$stand"
  goed "het pakket staat klaar met het venster open" "$(cat "$stand")" '*"klaar":"0.9.1"*'
  tot 60 sh -c "! kill -0 $een"
  goed "Jera stopt voor de herstart" "$(kill -0 $een 2>/dev/null && echo draait nog)" ""
  tot 60 grep -q '"proef":{' "$stand"; tot 60 grep -q '"proef":null' "$stand"
  pid="$(ps -axo pid=,comm= | grep -F "$app/Contents/MacOS/Jera" | awk '{ print $1 }')"
  goed "Jera is opnieuw gestart, een keer" "$(echo "$pid" | grep -c .)" 1
  goed "als de nieuwe versie, en die is goed" "$(noemt "$app") $(cat "$stand")" '0.9.1 *"proef":null*'
  goed "de sessies van 0.5.10 zijn er nog" "$(cat "$gegevens/sessies.json")" '*"soort":"terminal"*"naam":"mijn sessie"*'
  goed "niets is kapot verklaard" "$(ls "$gegevens" | grep -c kapot)" 0
  goed "de instellingen ook" "$(cat "$gegevens/instellingen.json")" '*333.0*"kleur"*"en"*'
fi

klaar || { cat "$tmp/fouten.log"; exit 1; }
