#!/bin/sh
# Beproeft installeer.sh en verwijder.sh met een nagemaakte release. `open`, `ps`, `trash` en
# `security` zijn nagespeeld, dus er start niets en de prullenmand en sleutelhanger van deze Mac
# blijven zoals ze zijn.
. "$(dirname "$0")/test-hulp.sh"
bouw; start_server; sleutels
maak_app 0.9.1 "$tmp/klaar"
pak_in "$tmp/klaar" 0.9.1
maak_app 0.9.0 "$tmp/oud"
pakket="$web/pakket/jera-0.9.1-aarch64-apple-darwin.tar.gz"

# Het script zoals uitbrengen.sh het invult, met alleen het adres veranderd.
maak_script() {
  sed -e "s/@VERSIE@/0.9.1/g" -e "s/@SHA256@/$(shasum -a 256 "$pakket" | cut -d' ' -f1)/" -e "s/@MACOS@/${1:-12.0}/" \
    -e "s|https://github.com/wiebe-dejong/Jera/releases/download/v\$versie|$bron/pakket|" -e "s/'=https'/'=http'/" \
    "$app_map/installeer.sh" > "$tmp/installeer.sh"
}
nep="$tmp/nep"; mkdir "$nep"
printf '#!/bin/sh\necho "$@" >> "%s/geopend"\n' "$tmp" > "$nep/open"
printf '#!/bin/sh\ncat "%s/draait"\n' "$tmp" > "$nep/ps"
printf '#!/bin/sh\nmkdir -p "$HOME/.Trash" && mv "$1" "$HOME/.Trash/"\n' > "$nep/trash"
printf '#!/bin/sh\necho "$@" >> "%s/sleutelhanger"\nexit "$(cat "%s/sleutelcode")"\n' "$tmp" "$tmp" > "$nep/security"
chmod +x "$nep"/*
map="$tmp/Mijn apps"; app="$map/Jera.app"
vers() { chmod -R u+w "$map" 2>/dev/null; rm -rf "$map" "$thuis"; mkdir -p "$map" "$thuis"; : > "$tmp/geopend"; : > "$tmp/draait"; : > "$tmp/sleutelhanger"; echo 0 > "$tmp/sleutelcode"; }
met_oud() { vers; cp -cR "$tmp/oud/Jera.app" "$app"; }
doe() { env -i HOME="$thuis" TMPDIR="$tmp" PATH="${pad:-$nep:/usr/bin:/bin:/usr/sbin:/sbin}" sh "$@" 2>&1 </dev/null; }
rest() { ls -A "$map" | tr '\n' ' '; }

maak_script
vers
goed "eerste keer" "$(doe "$tmp/installeer.sh" "$map")" "*Jera 0.9.1 is installed in $map."
goed "de app staat er en opent" "$(noemt "$app") $(cat "$tmp/geopend")" "0.9.1 $app"
goed "er blijft niets naast staan" "$(rest)" "Jera.app "
met_oud; doe "$tmp/installeer.sh" "$map" >/dev/null
goed "over een oude versie" "$(noemt "$app") $(rest)" "0.9.1 Jera.app "
vers; cat "$tmp/installeer.sh" | env -i HOME="$thuis" PATH="$nep:/usr/bin:/bin:/usr/sbin:/sbin" sh -s -- "$map" >/dev/null 2>&1
goed "via curl | sh" "$(noemt "$app")" 0.9.1

# Een half opgehaald script, op elke regel afgebroken, doet niets.
met_oud; n=0; half=heel
while [ $n -lt "$(($(wc -l < "$tmp/installeer.sh") - 1))" ]; do
  n=$((n + 1)); head -$n "$tmp/installeer.sh" > "$tmp/half.sh"
  doe "$tmp/half.sh" "$map" >/dev/null
  [ "$(rest)" = "Jera.app " ] && [ ! -s "$tmp/geopend" ] || half="regel $n"
done
goed "half opgehaald script, $n keer" "$half $(noemt "$app")" "heel 0.9.0"

met_oud; echo "$app/Contents/MacOS/Jera" > "$tmp/draait"
goed "Jera draait uit deze map" "$(doe "$tmp/installeer.sh" "$map")" "*Restart Jera to use it."
goed "gewisseld, niet nog een geopend" "$(noemt "$app") $(cat "$tmp/geopend")" "0.9.1 "
vers; echo "/Applications/Jera.app/Contents/MacOS/Jera" > "$tmp/draait"
goed "een andere Jera draait" "$(doe "$tmp/installeer.sh" "$map") $(cat "$tmp/geopend")" "*was not started. "

# Wat mis kan gaan: de oude app blijft, en er blijft niets naast staan.
mis() { # mis <wat> <verwachte melding>
  goed "$1" "$(doe "$tmp/installeer.sh" "$map")" "$2"
  goed "  de oude app staat er nog" "$(noemt "$app") $(rest) $(cat "$tmp/geopend")" "0.9.0 Jera.app  "
}
met_oud; touch "$pakket.half"; mis "verbinding valt weg" "*download failed*"; rm "$pakket.half"
met_oud; cp "$pakket" "$tmp/goed.tgz"; printf X | dd of="$pakket" bs=1 seek=5000 conv=notrunc 2>/dev/null
mis "verkeerd controlegetal" "*does not match its checksum*"; cp "$tmp/goed.tgz" "$pakket"
met_oud; mkdir -p "$tmp/stuk"; cp -cR "$tmp/klaar/Jera.app" "$tmp/stuk/"; echo x > "$tmp/stuk/Jera.app/Contents/Resources/proefversie"
COPYFILE_DISABLE=1 tar -c -C "$tmp/stuk" Jera.app | gzip -1 > "$pakket"; maak_script
mis "app veranderd na het ondertekenen" "*does not run on this Mac*"; cp "$tmp/goed.tgz" "$pakket"
maak_script 99.0; met_oud; mis "te oude macOS" "Jera needs macOS 99.0 or later*"; maak_script
# De tweede mv (de nieuwe op zijn plek) mislukt: de oude komt terug.
met_oud; mkdir "$tmp/nepmv"
printf '#!/bin/sh\ncase "$1" in *Jera-install.??????/Jera.app) exit 1 ;; esac\nexec /bin/mv "$@"\n' > "$tmp/nepmv/mv"; chmod +x "$tmp/nepmv/mv"
pad="$tmp/nepmv:$nep:/usr/bin:/bin:/usr/sbin:/sbin"; mis "wisselen mislukt halverwege" "*Could not put the new Jera*"; pad=
printf '#!/bin/sh\ncase "$1" in *Jera-install.??????/Jera.app) kill -TERM $PPID; exit 1 ;; esac\nexec /bin/mv "$@"\n' > "$tmp/nepmv/mv"
met_oud; pad="$tmp/nepmv:$nep:/usr/bin:/bin:/usr/sbin:/sbin"; mis "gestopt halverwege het wisselen" "*"; pad=
printf '#!/bin/sh\necho "Filesystem 1024-blocks Used Available"\necho "x 1 1 1000"\n' > "$tmp/nepmv/df"; chmod +x "$tmp/nepmv/df"
met_oud; pad="$tmp/nepmv:$nep:/usr/bin:/bin:/usr/sbin:/sbin"; mis "volle schijf" "Not enough disk space*"; pad=
met_oud; chmod a-w "$map"
goed "geen schrijfrecht" "$(doe "$tmp/installeer.sh" "$map") $(noemt "$app")" "Cannot write to *0.9.0"
# Zonder rechten in /Applications: het script zoekt een andere plek. /Applications is hier een eigen map.
vers; mkdir "$tmp/Applications"; chmod a-w "$tmp/Applications"
sed "s|/Applications/Jera|$tmp/Applications/Jera|g; s|-w /Applications|-w $tmp/Applications|; s|map=/Applications|map=$tmp/Applications|; s|\$HOME$tmp|\$HOME|g" "$tmp/installeer.sh" > "$tmp/anders.sh"
goed "zonder rechten naar ~/Applications" "$(doe "$tmp/anders.sh") $(noemt "$thuis/Applications/Jera.app")" "*installed in $thuis/Applications.*0.9.1"
chmod u+w "$tmp/Applications"
goed "staat hij daar al, dan blijft hij daar" "$(doe "$tmp/anders.sh") $(ls "$tmp/Applications")" "*installed in $thuis/Applications. "

# Verwijderen.
gegevens="$thuis/Library/Application Support/Jera"
gevuld() { met_oud; mkdir -p "$gegevens/logboek" "$thuis/.claude/projects" "$map/.Jera-update/vorige"; echo x > "$gegevens/sessies.json"; echo x > "$thuis/.claude/projects/a"; }
claude() { cat "$thuis/.claude/projects/a"; }
gevuld; echo "$app/Contents/MacOS/Jera" > "$tmp/draait"
goed "verwijderen terwijl Jera draait" "$(doe "$app_map/verwijder.sh" --alles "$map") $(noemt "$app") $(ls "$gegevens" | wc -l | tr -d ' ')" "Jera is still open*0.9.0 2"
gevuld
goed "verwijderen met alles" "$(doe "$app_map/verwijder.sh" --alles "$map")" "*Trash: $app*Trash: $gegevens*Removed your Render API key*"
goed "ook de sleutel van Render" "$(cat "$tmp/sleutelhanger")" "delete-generic-password -a api -s Jera: Render"
goed "alles ligt in de prullenmand" "$(rest)$(ls "$thuis/.Trash" | tr '\n' ' ')$(cat "$thuis/.Trash/Jera/sessies.json") $(claude)" "Jera Jera.app x x"
gevuld; echo 44 > "$tmp/sleutelcode"
goed "zonder sleutel van Render" "$(doe "$app_map/verwijder.sh" --alles "$map")" "*Trash: $gegevens"
gevuld; echo 1 > "$tmp/sleutelcode"
goed "de sleutelhanger weigert" "$(doe "$app_map/verwijder.sh" --alles "$map")" "*Could not remove your Render API key*"
# Met vragen: een echt toetsenbord nadoen met een pty.
antwoord() {
  env -i HOME="$thuis" PATH="$nep:/usr/bin:/bin:/usr/sbin:/sbin" python3 - "$app_map/verwijder.sh" "$map" "$@" <<'EINDE'
import os, pty, sys
script, plek, *woorden = sys.argv[1:]
pid, fd = pty.fork()
if pid == 0: os.execv('/bin/sh', ['sh', script, plek])
uit = b''
while True:
    try: deel = os.read(fd, 1024)
    except OSError: break
    if not deel: break
    uit += deel
    while uit.count(b'[y/N] ') and woorden:
        os.write(fd, (woorden.pop(0) + '\n').encode()); uit = uit.replace(b'[y/N] ', b'', 1)
os.waitpid(pid, 0)
print(uit.decode().replace('\r', ''))
EINDE
}
gevuld; antwoord y n >/dev/null
goed "alleen de app" "$(rest)$(cat "$gegevens/sessies.json") $(claude)$(cat "$tmp/sleutelhanger")" "x x"
gevuld; antwoord n n >/dev/null
goed "niets" "$(noemt "$app") $(cat "$gegevens/sessies.json")" "0.9.0 x"
# Zonder toetsenbord en zonder --alles doet hij niets.
gevuld
python3 -c 'import os,sys; os.setsid(); os.execvp(sys.argv[1], sys.argv[1:])' /usr/bin/env -i HOME="$thuis" PATH="$nep:/usr/bin:/bin" sh "$app_map/verwijder.sh" "$map" >"$tmp/uit" 2>&1 </dev/null
goed "zonder toetsenbord" "$(cat "$tmp/uit") $(noemt "$app")" "No terminal*0.9.0"
klaar
