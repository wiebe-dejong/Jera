#!/usr/bin/env python3
import ast, io, json, os, re, subprocess, sys, tokenize

APP = os.path.dirname(os.path.abspath(__file__))
WORTEL = os.path.dirname(APP)
STAND = os.path.join(APP, "commentaar.json")
GEBRUIK = """Gebruik: app/commentaar.py              faalt als een bestand meer commentaar heeft dan in commentaar.json
         app/commentaar.py --lijst [pad ...]     toont elk commentaar
         app/commentaar.py --verwijder pad ...   haalt al het commentaar uit deze bestanden
         app/commentaar.py --bijwerken           zet commentaar.json lager, nooit hoger"""

RUST = re.compile(
    r"""(?P<regel>//[^\n]*)
      | (?P<blok>/\*)
      | \b(?:b|c)?r(?P<hek>\#*)".*?"(?P=hek)
      | "(?:\\.|[^"\\])*"
      | '(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\\n])'
    """,
    re.X | re.S,
)
HEREDOC = re.compile(r"<<(-?)\s*(['\"]?)(\w+)\2")
VRIJ = re.compile(r"#!|#\s*shellcheck\s|#\s*v\d+(\.\d+)*\s*$")


def rust(tekst):
    plek = 0
    while m := RUST.search(tekst, plek):
        plek = m.end()
        if m["blok"]:
            diep = 1
            while diep and (n := re.compile(r"/\*|\*/").search(tekst, plek)):
                diep += 1 if n[0] == "/*" else -1
                plek = n.end()
        if m["blok"] or m["regel"]:
            yield m.start(), plek


def python(tekst):
    begin = [0]
    for regel in tekst.splitlines(True):
        begin.append(begin[-1] + len(regel))
    for t in tokenize.generate_tokens(io.StringIO(tekst).readline):
        if t.type == tokenize.COMMENT:
            yield begin[t.start[0] - 1] + t.start[1], begin[t.end[0] - 1] + t.end[1]
    regels = tekst.splitlines(True)
    plek = lambda rij, kolom: begin[rij - 1] + len(regels[rij - 1].encode()[:kolom].decode())
    for knoop in ast.walk(ast.parse(tekst)):
        if isinstance(knoop, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            if ast.get_docstring(knoop, clean=False) is not None:
                d = knoop.body[0]
                yield plek(d.lineno, d.col_offset), plek(d.end_lineno, d.end_col_offset)


def hekje(tekst, shell):
    plek, quote, wacht = 0, None, []
    while plek < len(tekst):
        c = tekst[plek]
        if quote:
            if c == "\\" and quote == '"':
                plek += 1
            elif c == quote:
                quote = None
        elif c == "\\":
            plek += 1
        elif c in "'\"":
            quote = c
        elif c == "#" and (plek == 0 or tekst[plek - 1] in " \t\n;("):
            eind = tekst.find("\n", plek)
            eind = len(tekst) if eind < 0 else eind
            yield plek, eind
            plek = eind
            continue
        elif shell and c == "<" and (m := HEREDOC.match(tekst, plek)):
            wacht.append((m[3], tekst[tekst.rfind("\n", 0, plek) + 1 : plek]))
            plek = m.end()
            continue
        elif c == "\n" and wacht:
            for woord, ervoor in wacht:
                eind = re.compile(rf"^\t*{woord}$", re.M).search(tekst, plek + 1)
                if "python3" in ervoor:
                    for a, b in python(tekst[plek + 1 : eind.start()]):
                        yield plek + 1 + a, plek + 1 + b
                plek = eind.end() - 1
            wacht = []
        plek += 1


def soort(pad, tekst):
    if pad.endswith(".rs"):
        return rust
    if pad.endswith(".py") or re.match(r"#!.*python", tekst):
        return python
    if pad.endswith(".sh") or re.match(r"#!.*sh\b", tekst):
        return lambda t: hekje(t, True)
    if pad.endswith((".toml", ".yml", ".yaml")):
        return lambda t: hekje(t, False)


def commentaar(pad):
    try:
        with open(os.path.join(WORTEL, pad), encoding="utf-8", newline="") as f:
            tekst = f.read()
    except UnicodeDecodeError:
        return "", []
    lees = soort(pad, tekst)
    if not lees:
        return tekst, []
    return tekst, sorted((a, b) for a, b in lees(tekst) if not VRIJ.match(tekst[a:b]))


def zonder(tekst, gevonden):
    for a, b in reversed(gevonden):
        begin = tekst.rfind("\n", 0, a) + 1
        eind = tekst.find("\n", b)
        eind = len(tekst) if eind < 0 else eind
        if tekst[begin:a].strip() or tekst[b:eind].strip():
            voor = tekst[:a] if tekst[b:eind].strip() else tekst[:a].rstrip(" ")
            tekst = voor + tekst[b:]
            continue
        voor, na = tekst[:begin], tekst[eind + 1 :]
        if (not voor or voor.endswith(("\n\n", "{\n", ":\n"))) and na.startswith("\n"):
            na = na[1:]
        tekst = voor + na
    return tekst


def bestanden():
    uit = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", "app", ".github"],
        cwd=WORTEL, check=True, capture_output=True, text=True,
    ).stdout
    return sorted(p for p in set(uit.split("\0")) if p and os.path.isfile(os.path.join(WORTEL, p)))


def main(args):
    if args[:1] == ["--lijst"]:
        for pad in [os.path.relpath(os.path.abspath(p), WORTEL) for p in args[1:]] or bestanden():
            tekst, gevonden = commentaar(pad)
            for a, b in gevonden:
                print(f"{pad}:{tekst.count(chr(10), 0, a) + 1}: {tekst[a:b]}")
        return 0
    if args[:1] == ["--verwijder"] and args[1:]:
        for pad in args[1:]:
            tekst, gevonden = commentaar(os.path.abspath(pad))
            if gevonden:
                with open(pad, "w", encoding="utf-8", newline="") as f:
                    f.write(zonder(tekst, gevonden))
        return 0
    if args not in ([], ["--bijwerken"]):
        print(GEBRUIK, file=sys.stderr)
        return 2
    nu = {pad: n for pad in bestanden() if (n := len(commentaar(pad)[1]))}
    eerst = not os.path.exists(STAND)
    oud = {}
    if not eerst:
        with open(STAND, encoding="utf-8") as f:
            oud = json.load(f)
    erbij = [] if eerst and args else [p for p, n in nu.items() if n > oud.get(p, 0)]
    eraf = [p for p, n in oud.items() if nu.get(p, 0) < n]
    for p in erbij:
        print(f"{p}: {nu[p]} keer commentaar, {oud.get(p, 0)} mag. Haal het weg, of zet het besluit in docs/adr/.")
    if erbij:
        return 1
    if args:
        with open(STAND, "w", encoding="utf-8") as f:
            json.dump(nu, f, indent=2, sort_keys=True)
            f.write("\n")
    elif eraf:
        print("Minder commentaar dan in commentaar.json: " + ", ".join(eraf))
        print("Draai app/commentaar.py --bijwerken en commit commentaar.json.")
        return 1
    print(f"{sum(nu.values())} keer commentaar in {len(nu)} bestanden")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
