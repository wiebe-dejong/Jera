"""Zet een proefomgeving van `maak.sh` klaar voor de film: de geschiedenis van de projecten, vijf
gesprekken met hun scenario, en de tabs van Jera. Gebruik: thuis.py <proefmap>"""
import json, os, shutil, subprocess, sys
from datetime import datetime, timedelta

hier = os.path.dirname(os.path.abspath(__file__))
proef = os.path.abspath(sys.argv[1])
thuis = f"{proef}/thuis"
projecten = f"{thuis}/Projects"
nu = datetime.now().replace(microsecond=0)

# De projecten


def git(project, *args, tijd=None):
    env = {"HOME": thuis, "PATH": "/usr/bin:/bin", "GIT_CONFIG_NOSYSTEM": "1"}
    if tijd:
        env["GIT_AUTHOR_DATE"] = env["GIT_COMMITTER_DATE"] = tijd.isoformat()
    subprocess.run(["git", "-C", f"{projecten}/{project}", *args], env=env, check=True, capture_output=True)


def zet(project, pad, tekst):
    pad = f"{projecten}/{project}/{pad}"
    os.makedirs(os.path.dirname(pad), exist_ok=True)
    with open(pad, "w") as f:
        f.write(tekst)


def commit(project, bericht, tijd):
    git(project, "add", "-A")
    git(project, "commit", "-qm", bericht, tijd=tijd)


def dag(terug, uur, minuut=0):
    return (nu - timedelta(days=terug)).replace(hour=uur, minute=minuut, second=0)


UPLOAD = '''import { retry } from "./retry";

export const upload = (file: File) => retry(() => send(file));

async function send(file: File) {
  await fetch("/upload", { method: "POST", body: file });
}
'''
PLAN = '''# New checkout

One page instead of four. Riders pay in under a minute.

## Steps

1. Pick up the dates from the bike page
2. Show the price per day, with the total
3. Pay with card or Apple Pay
4. Send the rental code by email

## What changes

| Part | Now | New |
|---|---|---|
| Pages | 4 | 1 |
| Fields | 17 | 6 |
| Payment | card | card, Apple Pay |

## Price

```ts
const days = countDays(from, to);
const total = days * bike.pricePerDay;
```

A day counts from ten in the morning.

## Done when

- [x] The old page stays up for a week
- [x] The total is right in every time zone
- [ ] A rider can pay without an account
- [ ] The rental code arrives within a minute

## Later

- Pay with a gift card
- Book for a group
'''

p = "orbit-web"
git(p, "stash", "-q")
git(p, "switch", "-q", "main")
for n, (pad, tekst, bericht, tijd) in enumerate([
    ("src/bikes.ts", "export type Bike = { id: string; pricePerDay: number };\n", "List the bikes", dag(3, 10, 5)),
    ("src/search.ts", "export const search = (term: string) => term.trim();\n", "Search by name", dag(3, 14, 20)),
    ("src/dates.ts", "export const days = (from: Date, to: Date) => (+to - +from) / 864e5;\n", "Count the rental days", dag(2, 9, 40)),
]):
    zet(p, pad, tekst)
    commit(p, bericht, tijd)
git(p, "switch", "-q", "-c", "date-picker")
zet(p, "src/picker.ts", "export const picker = () => null;\n")
commit(p, "Add a date picker", dag(2, 15))
zet(p, "src/picker.ts", "export const picker = () => [];\n")
commit(p, "Start the week on Monday", dag(1, 9, 10))
git(p, "switch", "-q", "main")
zet(p, "src/email.ts", "export const email = 'hello';\n")
commit(p, "Send the rental code by email", dag(1, 11, 30))
git(p, "push", "-q", "origin", "main", "date-picker")
git(p, "branch", "-D", "upload-queue")
git(p, "switch", "-q", "-c", "upload-queue")
zet(p, "src/upload.ts", UPLOAD)
commit(p, "Upload photos one by one", dag(1, 16, 45))
zet(p, "src/limits.ts", "export const maxPhotos = 3;\n")
commit(p, "Limit to three photos", nu - timedelta(minutes=35))
git(p, "stash", "drop", "-q")
zet(p, "docs/checkout.md", PLAN)
zet(p, "docs/brand.md", "# Brand\n\nCalm, clear, a bit of salt.\n")
commit(p, "Write down the checkout plan", nu - timedelta(minutes=20))
# Nog niet gecommit: het werk van de eerste sessie.
zet(p, "src/upload.ts", UPLOAD.replace("export const upload = (file: File) => retry(() => send(file));",
    'import { queue } from "./queue";\n\nexport const upload = (file: File) => queue.add(() => retry(() => send(file)));'))
zet(p, "src/queue.ts", "export const queue = { add: async <T>(job: () => Promise<T>) => job() };\n")
zet(p, "test/upload.test.ts", 'test("keeps the order", () => {});\n')

# De gesprekken: per stap wat de nagespeelde claude tekent. Geen regel is breder dan het smalste vak.

ORANJE, GROEN, GRIJS, VET, UIT = "\x1b[38;2;215;119;87m", "\x1b[32m", "\x1b[2m", "\x1b[1m", "\x1b[0m"
ERBIJ, ERAF = "\x1b[48;2;27;50;42m", "\x1b[48;2;58;36;37m"
VOET = f"\n{GRIJS}❯{UIT} \x1b[7m \x1b[0m\n\n  {GRIJS}? for shortcuts{UIT}"


class Gesprek:
    """Onderaan staat altijd de invoer; wat er bijkomt, komt erboven."""

    def __init__(self, titel, map_, opdracht, einde):
        # Eerst even idle: pas daarna telt Jera een sessie als opgestart, met een vinkje als ze klaar is.
        self.stappen = [{"wis": True, "titel": titel, "stand": "idle", "druk": "\x1b[?25l"}]
        self.voet = 0
        self.tijd = 0.0
        self.druk(f"{ORANJE}✻{UIT} {VET}Claude Code{UIT} {GRIJS}v2.1.400{UIT}\n  {GRIJS}~/Projects/{map_}{UIT}\n\n{VET}❯ {opdracht}{UIT}\n\n")
        if not einde:
            self.stappen += [{"wacht": 1.5}, {"stand": "busy"}]

    def druk(self, tekst, onder=VOET, **meer):
        weg = f"\r\x1b[{self.voet}A\x1b[J" if self.voet else "\r\x1b[J"
        self.stappen.append({"druk": weg + tekst + onder, **meer})
        self.voet = onder.count("\n")

    def wacht(self, seconden):
        self.stappen.append({"wacht": round(seconden, 3)})
        self.tijd += seconden

    def bezig(self, seconden, woord):
        """Het teken en de seconden lopen door zolang Claude werkt."""
        tot = self.tijd + seconden
        while self.tijd < tot - 0.01:
            teken = "·✢✳✶✻✽✻✶✳✢"[int(self.tijd / 0.15) % 10]
            self.druk("", f"{ORANJE}{teken} {woord}…{UIT} {GRIJS}({int(self.tijd) + 48}s · esc to interrupt){UIT}\n" + VOET)
            self.wacht(min(0.15, tot - self.tijd))

    def zeg(self, tekst):
        self.druk(f"⏺ {tekst}\n\n")

    def doe(self, wat, uitkomst):
        regels = "\n".join(("  ⎿  " if n == 0 else "     ") + r for n, r in enumerate(uitkomst))
        self.druk(f"{GROEN}⏺{UIT} {VET}{wat.split('(')[0]}{UIT}({wat.split('(', 1)[1]}\n{regels}\n\n")

    def klaar(self):
        self.druk("", stand="idle")
        self.stappen.append({"toets": True})


def grijs(s):
    return f"{GRIJS}{s}{UIT}"


def erbij(n, s):
    return f"{ERBIJ}{n:>3} + {s:<42}{UIT}"


def eraf(n, s):
    return f"{ERAF}{n:>3} - {s:<42}{UIT}"


def foto(einde):
    g = Gesprek("Upload photos in a queue", p, "Photos fail on slow wifi. Send them in a queue.", einde)
    g.zeg("I'll put each photo in a queue and retry it.")
    g.doe("Read(src/upload.ts)", [grijs("Read 7 lines")])
    if not einde:
        g.bezig(8.2, "Queueing")
    g.doe("Update(src/upload.ts)", [grijs("Added 1 line, removed 1 line"), eraf(5, "retry(() => send(file));"), erbij(5, "queue.add(() => retry(() => send(file)));")])
    if not einde:
        g.bezig(1.8, "Queueing")
    g.doe("Write(src/queue.ts)", [grijs("Wrote 24 lines")])
    if not einde:
        g.bezig(16, "Queueing")
    g.doe("Bash(npm test -- upload)", [f"{GROEN}✓{UIT} sends one photo at a time", f"{GROEN}✓{UIT} tries again when the wifi drops", f"{GROEN}✓{UIT} keeps the order", grijs("3 passed")])
    if not einde:
        g.bezig(3, "Checking")
    g.zeg("Photos go one by one now. None get lost.")
    g.klaar()
    return g


def datum(einde):
    g = Gesprek("Fix the date picker", p, "The week should start on Monday.", einde)
    g.doe("Read(src/picker.ts)", [grijs("Read 31 lines")])
    if not einde:
        g.bezig(12, "Counting days")
    g.doe("Update(src/picker.ts)", [grijs("Added 1 line, removed 1 line"), eraf(12, "const first = 0;"), erbij(12, "const first = 1; // Monday")])
    if not einde:
        g.bezig(5, "Counting days")
    g.doe("Bash(npm test -- picker)", [f"{GROEN}✓{UIT} starts on Monday", f"{GROEN}✓{UIT} counts a leap day", grijs("2 passed")])
    g.zeg("The week starts on Monday, also in leap years.")
    g.klaar()
    return g


def plan(einde):
    g = Gesprek("Plan the new checkout", p, "Plan a checkout on one page.", einde)
    g.doe("Read(src/bikes.ts)", [grijs("Read 18 lines")])
    if not einde:
        g.bezig(15, "Planning")
    g.doe("Write(docs/checkout.md)", [grijs("Wrote 47 lines")])
    if not einde:
        g.bezig(11, "Planning")
    g.zeg("The plan is in docs/checkout.md.")
    g.klaar()
    return g


def haven(einde):
    h = "harbor-api"
    g = Gesprek("Add a cancel endpoint", h, "Let guests cancel a booking.", einde)
    g.doe("Write(src/cancel.ts)", [grijs("Wrote 38 lines")])
    if not einde:
        g.bezig(9, "Mooring")
        vraag = (
            f"{VET}Bash command{UIT}\n\n  npm test -- cancel\n  {grijs('Run the tests for cancelling')}\n\n"
            f"Do you want to proceed?\n{ORANJE}❯ 1. Yes{UIT}\n  2. No, tell Claude what to do differently\n\n{grijs('Enter to confirm · Esc to cancel')}"
        )
        g.druk("", vraag, stand="permission")
        g.stappen.append({"toets": True})
        g.stappen.append({"stand": "busy"})
        g.bezig(1.3, "Testing")
    g.doe("Bash(npm test -- cancel)", [f"{GROEN}✓{UIT} cancels a booking", f"{GROEN}✓{UIT} refunds within 24 hours", f"{GROEN}✓{UIT} frees the berth", grijs("3 passed")])
    if not einde:
        g.bezig(1.6, "Testing")
    g.zeg("Guests can cancel, and the berth is free again.")
    g.klaar()
    return g


def zoek(einde):
    g = Gesprek("Speed up search", "field-notes", "Search feels slow with 5,000 notes.", einde)
    g.doe("Read(src/index.ts)", [grijs("Read 12 lines")])
    if not einde:
        g.bezig(48, "Indexing")
    g.doe("Bash(npm test -- search)", [f"{GROEN}✓{UIT} finds a note in 4 ms", grijs("1 passed")])
    g.zeg("Search now uses an index. 5,000 notes take 4 ms.")
    g.klaar()
    return g


SESSIES = [
    ("a1000000-0000-4000-8000-000000000001", p, foto),
    ("a1000000-0000-4000-8000-000000000002", p, datum),
    ("a1000000-0000-4000-8000-000000000003", p, plan),
    ("a1000000-0000-4000-8000-000000000004", "harbor-api", haven),
    ("a1000000-0000-4000-8000-000000000005", "field-notes", zoek),
]
tabs = {}
for id_, project, maak in SESSIES:
    map_ = f"{projecten}/{project}"
    eigen = f"{thuis}/.proef/per/{id_}"
    os.makedirs(f"{eigen}/.proef/scenario")
    os.symlink(f"{thuis}/.claude", f"{eigen}/.claude")
    for naam, einde in (("ochtend", False), ("klaar", True)):
        gesprek = maak(einde)
        with open(f"{eigen}/.proef/scenario/{naam}.json", "w") as f:
            json.dump(gesprek.stappen, f)
    # De eerste start speelt de ochtend, elke volgende laat het gesprek zien zoals het eindigde.
    with open(f"{eigen}/.proef/rij", "w") as f:
        f.write("ochtend\n" + "klaar\n" * 8)
    code = "".join(c if c.isascii() and c.isalnum() else "-" for c in map_)
    os.makedirs(f"{thuis}/.claude/projects/{code}", exist_ok=True)
    titel = gesprek.stappen[0]["titel"]
    with open(f"{thuis}/.claude/projects/{code}/{id_}.jsonl", "w") as f:
        f.write(json.dumps({"type": "user", "cwd": map_, "sessionId": id_}) + "\n")
        f.write(json.dumps({"type": "ai-title", "aiTitle": titel, "sessionId": id_}) + "\n")
    tab = tabs.setdefault(project, {"root": map_, "gekozen": 0, "sessies": []})
    tab["sessies"].append({"map": map_, "soort": "claude", "gesprek": id_, "naam": None})

os.rename(f"{thuis}/.local/bin/claude", f"{thuis}/.local/bin/claude-nagespeeld")
shutil.copy(f"{hier}/claude", f"{thuis}/.local/bin/claude")
with open(f"{thuis}/.proef/commitbericht", "w") as f:
    f.write("Send photos through a queue\n")
os.makedirs(f"{proef}/gegevens")
with open(f"{proef}/gegevens/sessies.json", "w") as f:
    json.dump({"actief": 0, "tabs": list(tabs.values())}, f)
with open(f"{proef}/gegevens/instellingen.json", "w") as f:
    json.dump({"taal": "en", "breedte_kolom": 268.0}, f)
