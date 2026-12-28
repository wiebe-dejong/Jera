#!/bin/sh
set -e
cd "$(dirname "$0")"

versie="$1"
sleutel="$HOME/.config/jera/update.key"
pakket="jera-$versie-aarch64-apple-darwin.tar.gz"
oud="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

stop() { echo "$1" >&2; exit 1; }
echo "$versie" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || stop "Gebruik: app/uitbrengen.sh 0.2.0"
[ "$versie" != "$oud" ] && [ "$(printf '%s\n' "$oud" "$versie" | sort -V | tail -1)" = "$versie" ] ||
  stop "$versie is niet hoger dan $oud."
notities="$(awk -v kop="## [$versie]" 'index($0, "## ") == 1 { aan = index($0, kop) == 1; next } aan' ../CHANGELOG.md)"
echo "$notities" | grep -q '^- ' || stop "In CHANGELOG.md staat niets onder ## [$versie]."
[ -f "$sleutel" ] || stop "De sleutel $sleutel ontbreekt."
gh auth status >/dev/null 2>&1 || stop "gh is niet ingelogd: gh auth login"
[ -z "$(git status --porcelain)" ] || stop "Er staat werk dat niet gecommit is."
git fetch -q origin main
[ "$(git branch --show-current)" = main ] && [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] ||
  stop "Deze map staat niet op main, of loopt niet gelijk met GitHub."
[ "$(gh run list --workflow ci.yml --commit "$(git rev-parse HEAD)" --limit 1 --json conclusion --jq '.[0].conclusion')" = success ] ||
  stop "De tests op GitHub zijn niet groen voor deze commit."

tmp="$(mktemp -d)"
trap '[ -n "$gecommit" ] || git checkout -q Cargo.toml Cargo.lock ../CHANGELOG.md; rm -rf "$tmp"' EXIT

sed -i '' "1,/^version = /s/^version = .*/version = \"$versie\"/" Cargo.toml
sed -i '' "s/^## \[$versie\] - Unreleased\$/## [$versie] - $(date +%Y-%m-%d)/" ../CHANGELOG.md
env -u JERA_BIN ./bundel.sh "$tmp" >/dev/null
! grep -q JERA_UPDATE_BRON "$tmp/Jera.app/Contents/MacOS/Jera" || stop "Dit is een proefbuild."
! codesign -dv "$tmp/Jera.app" 2>&1 | grep -q 'Signature=adhoc' || stop "Het certificaat ontbreekt: zie bundel.sh."
[ "$("$tmp/Jera.app/Contents/MacOS/Jera" --version)" = "$versie" ] || stop "De build noemt een andere versie dan $versie."
COPYFILE_DISABLE=1 tar -czf "$tmp/$pakket" -C "$tmp" Jera.app
~/.cargo/bin/zipsign sign tar "$tmp/$pakket" "$sleutel"
sha256="$(shasum -a 256 "$tmp/$pakket" | cut -d' ' -f1)"
macos="$(plutil -extract LSMinimumSystemVersion raw "$tmp/Jera.app/Contents/Info.plist")"
sed -e "s/@VERSIE@/$versie/g" -e "s/@SHA256@/$sha256/" -e "s/@MACOS@/$macos/" installeer.sh > "$tmp/installeer.sh"
sh -n "$tmp/installeer.sh"
echo "$notities" > "$tmp/notities.md"

git commit -qam "Versie $versie"
gecommit=1
git push -q origin main
gh release create "v$versie" "$tmp/$pakket" "$tmp/installeer.sh" verwijder.sh \
  --target "$(git rev-parse HEAD)" --title "$versie" --notes-file "$tmp/notities.md"
