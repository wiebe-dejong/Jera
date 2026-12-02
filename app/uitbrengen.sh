#!/bin/sh
# Brengt een versie van Jera uit: zet het versienummer, bouwt en ondertekent Jera.app en zet hem
# als release op GitHub. Wie Jera heeft, krijgt hem bij de volgende start (`src/update.rs`).
# Gebruik: app/uitbrengen.sh 0.2.0
#
# De sleutel staat in ~/.config/jera/update.key, zijn publieke helft in `update.pub`. Zonder die
# sleutel neemt geen Jera die er al staat nog een update aan: bewaar er een kopie van.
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
[ -f "$sleutel" ] || stop "De sleutel $sleutel ontbreekt."
gh auth status >/dev/null 2>&1 || stop "gh is niet ingelogd: gh auth login"
[ -z "$(git status --porcelain)" ] || stop "Er staat werk dat niet gecommit is."
git fetch -q origin main
[ "$(git branch --show-current)" = main ] && [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] ||
  stop "Deze map staat niet op main, of loopt niet gelijk met GitHub."

tmp="$(mktemp -d)"
# Mislukt het voor de commit, dan staat het oude versienummer er weer.
trap '[ -n "$gecommit" ] || git checkout -q Cargo.toml Cargo.lock; rm -rf "$tmp"' EXIT

sed -i '' "1,/^version = /s/^version = .*/version = \"$versie\"/" Cargo.toml
./bundel.sh "$tmp" >/dev/null
[ "$("$tmp/Jera.app/Contents/MacOS/Jera" --version)" = "$versie" ] || stop "De build noemt een andere versie dan $versie."
COPYFILE_DISABLE=1 tar -czf "$tmp/$pakket" -C "$tmp" Jera.app
~/.cargo/bin/zipsign sign tar "$tmp/$pakket" "$sleutel"
sha256="$(shasum -a 256 "$tmp/$pakket" | cut -d' ' -f1)"
sed -e "s/@VERSIE@/$versie/g" -e "s/@SHA256@/$sha256/" installeer.sh > "$tmp/installeer.sh"

git commit -qam "Versie $versie"
gecommit=1
git push -q origin main
gh release create "v$versie" "$tmp/$pakket" "$tmp/installeer.sh" \
  --target "$(git rev-parse HEAD)" --title "$versie" --generate-notes
