#!/bin/sh
# Maakt LICENTIES.html: van alles wat in de Mac-build zit de naam, de licentie en de tekst.
# De pakketten komen uit `cargo metadata`, hun teksten uit de registry van cargo.
# Draai dit opnieuw als `Cargo.lock` of een icoonset verandert.
# Gebruik: app/licenties.sh [bestand]
set -e
map="$(cd "$(dirname "$0")" && pwd)"
uit="${1:-$map/LICENTIES.html}"
cargo="$(command -v cargo || echo "$HOME/.cargo/bin/cargo")"
meta="$(mktemp)"
trap 'rm -f "$meta"' EXIT
"$cargo" metadata --format-version 1 --locked --filter-platform aarch64-apple-darwin \
  --manifest-path "$map/Cargo.toml" > "$meta"

python3 -I - "$meta" "$map" "$uit" <<'PY'
import hashlib, html, json, os, re, sys

meta, app, uit = sys.argv[1:]
m = json.load(open(meta, encoding="utf-8"))
pakketten = {p["id"]: p for p in m["packages"]}
knopen = {n["id"]: n for n in m["resolve"]["nodes"]}
wortel = m["resolve"]["root"]

# Alleen gewone afhankelijkheden: build- en dev-pakketten zitten niet in de app.
in_build, stapel = set(), [wortel]
while stapel:
    i = stapel.pop()
    if i not in in_build:
        in_build.add(i)
        stapel += [d["pkg"] for d in knopen[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
in_build.discard(wortel)
rijen = sorted((pakketten[i] for i in in_build), key=lambda p: (p["name"], p["version"]))


def lees(pad):
    with open(pad, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").strip("\n")


teksten = {}  # sleutel -> [tekst, bestandsnaam, pakketten]


def bewaar(tekst, naam, wie):
    sleutel = hashlib.sha256(" ".join(tekst.split()).encode()).hexdigest()[:12]
    teksten.setdefault(sleutel, [tekst, naam, []])[2].append(wie)
    return sleutel


NAMEN = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE")
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""

apache = None
zonder = []
tabel = []
for p in rijen:
    wie = f'{p["name"]} {p["version"]}'
    d = os.path.dirname(p["manifest_path"])
    bestanden = sorted(f for f in os.listdir(d) if f.upper().startswith(NAMEN) and os.path.isfile(os.path.join(d, f)))
    if p["license_file"] and os.path.basename(p["license_file"]) not in bestanden:
        bestanden.append(p["license_file"])
    sleutels = []
    for f in bestanden:
        tekst = lees(os.path.join(d, f))
        sleutels.append((os.path.basename(f), bewaar(tekst, os.path.basename(f), wie)))
        if apache is None and "Apache License" in tekst[:300] and "END OF TERMS AND CONDITIONS" in tekst:
            apache = tekst
    if not p["license"] and not sleutels:
        sys.exit(f"{wie}: geen licentie gevonden")
    if not sleutels:
        zonder.append((p, wie, sleutels))
    tabel.append((p, sleutels))

# Een pakket zonder tekstbestand krijgt de standaardtekst van een licentie die het aanbiedt.
for p, wie, sleutels in zonder:
    licentie = p["license"]
    if "Apache-2.0" in licentie and apache:
        sleutels.append(("Apache-2.0", bewaar(apache, "Apache-2.0", wie)))
    elif re.search(r"\bMIT\b", licentie):
        houders = ", ".join(a.split(" <")[0] for a in p["authors"]) or f'the {p["name"]} authors'
        sleutels.append(("MIT", bewaar(f"MIT License\n\nCopyright (c) {houders}\n\n{MIT}", "MIT", wie)))
    else:
        sys.exit(f"{wie}: geen tekstbestand en geen standaardtekst voor {licentie}")

MATERIAAL_PKIEF = """The MIT License (MIT)
Copyright (c) 2025 Material Extensions

""" + MIT


def iconen(pad):
    return lees(os.path.join(app, "iconen", pad, "LICENSE"))


# De licenties van Lucide en Catppuccin staan onder elkaar in één bestand.
LUCIDE, CATPPUCCIN = iconen("zwartwit").split("\n\n---\n\nCatppuccin Icons ")
CATPPUCCIN = "Catppuccin Icons " + CATPPUCCIN


# naam, herkomst, licentie, teksten
materiaal = [
    ("JetBrains Mono (font)", "https://github.com/JetBrains/JetBrainsMono", "OFL-1.1",
     [lees(os.path.join(app, "fonts", "OFL.txt"))]),
    ("File icons, monochrome, from Lucide", "https://github.com/lucide-icons/lucide/tree/1.96.0",
     "ISC, and MIT for the icons from Feather", [LUCIDE]),
    ("File icons, monochrome, from Catppuccin", "https://github.com/catppuccin/vscode-icons/tree/v1.26.0", "MIT",
     [CATPPUCCIN]),
    ("File icons, colour, from GitLab SVGs", "https://gitlab.com/gitlab-org/gitlab-svgs", "MIT", [iconen("gitlab")]),
    ("Material Icon Theme, on which the GitLab file icons are based",
     "https://github.com/material-extensions/vscode-material-icon-theme", "MIT", [MATERIAAL_PKIEF]),
    ("Folder icons from Catppuccin", "https://github.com/catppuccin/vscode-icons", "MIT", [iconen("catppuccin")]),
    ("Claude, Codex and Antigravity marks, from LobeHub Icons", "https://github.com/lobehub/lobe-icons", "MIT",
     [iconen("merk")]),
]

e = html.escape


def link(url):
    return f'<a href="{e(url)}">{e(url.split("://", 1)[-1])}</a>' if url and url.startswith("http") else ""


regels = []
for p, sleutels in tabel:
    bron = (f'https://crates.io/crates/{p["name"]}/{p["version"]}'
            if (p["source"] or "").startswith("registry+") else p["repository"])
    verwijzingen = " ".join(f'<a href="#t{s}">{e(n)}</a>' for n, s in sleutels)
    regels.append(f'<tr><td><a href="{e(bron or "")}">{e(p["name"])}</a></td><td>{e(p["version"])}</td>'
                  f'<td>{e(p["license"] or "see file")}</td><td>{verwijzingen}</td></tr>')

blokken = []
for s, (tekst, naam, wie) in sorted(teksten.items(), key=lambda kv: (kv[1][2][0], kv[1][1], kv[0])):
    meer = f" and {len(wie) - 1} more" if len(wie) > 1 else ""
    blokken.append(f'<details id="t{s}"><summary>{e(naam)}: {e(wie[0])}{meer}</summary>'
                   f'<p>Used by: {e(", ".join(wie))}</p><pre>{e(tekst)}</pre></details>')

onderdelen = []
for naam, url, licentie, tekstenm in materiaal:
    pres = "".join(f"<pre>{e(t)}</pre>" for t in tekstenm)
    onderdelen.append(f"<details><summary>{e(naam)} ({e(licentie)})</summary><p>{link(url)}</p>{pres}</details>")

mpl = ", ".join(f'{link("https://crates.io/crates/" + p["name"] + "/" + p["version"])}'
                for p, _ in tabel if "MPL" in (p["license"] or "") and " OR " not in p["license"])
mpl = f"<p>Source code of the components under the Mozilla Public License 2.0, used unmodified: {mpl}</p>" if mpl else ""

pagina = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Jera: third-party licenses</title>
<style>
:root{{color-scheme:light dark}}
body{{margin:0 auto;max-width:60rem;padding:1.5rem;font:14px/1.5 ui-monospace,Menlo,monospace}}
h1,h2{{font-size:1rem;margin:2rem 0 .5rem}}
table{{border-collapse:collapse;width:100%}}
th,td{{text-align:left;vertical-align:top;padding:.2rem .75rem .2rem 0;border-bottom:1px solid color-mix(in srgb,currentColor 20%,transparent);overflow-wrap:anywhere}}
summary{{cursor:pointer;padding:.2rem 0}}
pre{{white-space:pre-wrap;overflow-wrap:anywhere;font-size:12px;border-left:1px solid color-mix(in srgb,currentColor 30%,transparent);padding-left:1rem}}
</style>
</head>
<body>
<h1>Jera: third-party licenses</h1>
<p>Jera itself is released under the MIT License, Copyright (c) 2026 Wiebe de Jong. It includes the work below, each under its own license.</p>
<h2>Fonts and icons</h2>
{"".join(onderdelen)}
<p>Product names, logos and file type marks are trademarks of their owners. They identify the program or file type and imply no endorsement. Claude is a trademark of Anthropic, Codex of OpenAI, Antigravity of Google, GitLab of GitLab Inc.</p>
<h2>Rust packages ({len(tabel)})</h2>
<p>Jera is also built with the Rust standard library ({link("https://github.com/rust-lang/rust")}), MIT or Apache-2.0.</p>
{mpl}
<table>
<tr><th>Package</th><th>Version</th><th>License</th><th>Text</th></tr>
{chr(10).join(regels)}
</table>
<h2>License texts</h2>
{chr(10).join(blokken)}
<script>
function openen(){{var d=document.getElementById(location.hash.slice(1));if(d&&d.tagName==="DETAILS"){{d.open=true;d.scrollIntoView()}}}}
addEventListener("hashchange",openen);openen();
</script>
</body>
</html>
"""
with open(uit, "w", encoding="utf-8") as f:
    f.write(pagina)
print(f"{uit}: {len(tabel)} pakketten, {len(teksten)} teksten, {len(zonder)} zonder eigen tekstbestand")
PY
