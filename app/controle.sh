#!/bin/sh
set -e
cd "$(dirname "$0")"
cargo="$(command -v cargo || echo "$HOME/.cargo/bin/cargo")"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

stap() { printf '\n== %s\n' "$*"; "$@"; }
for f in *.sh proef/*.sh proef/bin/gh; do sh -n "$f"; done
python3 -I -c 'import ast; ast.parse(open("proef/bin/claude", encoding="utf-8").read())'
stap ./commentaar.py
stap ./licenties.sh "$tmp/LICENTIES.html"
cmp "$tmp/LICENTIES.html" LICENTIES.html
stap "$cargo" test --locked
stap "$cargo" clippy --locked --all-targets --all-features -- -D warnings
stap "$cargo" build --locked
stap proef/test-installeren.sh
stap proef/test-updaten.sh
