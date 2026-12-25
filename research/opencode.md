# OpenCode van buiten gelezen (2026-12-21)

Wat Jera van een OpenCode-sessie kan zien, naast wat het van Claude Code, Codex en Antigravity leest (`sessies.md`, `codex-antigravity.md`, `osc-7501.md`).

**Legenda:**
- ✓ = gemeten op deze Mac op 2026-12-21, met OpenCode 2.6.6 (`npm install -g @opencode/cli`, `/opt/homebrew/bin/opencode`; npm sloeg het `postinstall`-script over, de TUI werkte toch). Elke proef liep in een eigen pty in een lege map, met `TERM=xterm-256color`, `COLORTERM=truecolor` en zonder `TERM_PROGRAM`, achter een meethulp die de vraag naar OSC 7501 beantwoordde zoals Jera, typte volgens een draaiboek en de titels en meldingen met hun tijd opschreef. Twaalf korte proeven, niet ingelogd, met de gratis modellen Big Pickle en Flint 1.1 Free.
- (b) = gelezen in de bron: OpenCode tag `v2.6.6` (https://github.com/anomalyco/opencode, `packages/tui`, `packages/core`, `packages/util`, `packages/cli`) en OpenTUI op `main` (https://github.com/anomalyco/opentui, `packages/native`, `packages/core`).
- (d) = uit de documentatie van OpenCode 2.6.6 (`services/site/src/docs/content` in dezelfde repo, ook op https://opencode.ai/docs/) of OpenTUI, niet gemeten.

## Wat het is

- OpenCode 2.6.6 (2026-12-20), MIT. Het programma heet `opencode` ✓. De binary staat in het npm-pakket zelf (`bin/opencode.exe`, 235 MB) ✓.
- De schermlaag is OpenTUI, de TUI is geschreven in TypeScript (`packages/tui`) (b). Er wordt aan een Rust-versie gewerkt (`packages/cli-rs`), die zit niet in het npm-pakket (b).
- **Eén server voor alles** ✓: de eerste `opencode` start `opencode.exe serve --service`, los van de terminal (ouder pid 1, geen launchd-dienst), en die start `opencode-pty daemon` in `~/.cache/opencode/bin/opencode-pty/`. Elke volgende `opencode` gebruikt dezelfde server; adres en pid staan in `~/.local/state/opencode/service.json`. De server blijft draaien als de TUI dicht is; `opencode service stop` stopt hem ✓. Met `--standalone` krijgt een TUI een eigen server (d).
- **Na het sluiten** ✓ (2026-12-24): de gedeelde server werkt door aan de beurt van een gesloten sessie. Met `--standalone` krijgt de sessie een eigen server, die met haar stopt; zo start Jera Gebo.
- **Commando's draaien onder de server** ✓: de `sleep` van een beurt had als ouder `opencode-pty daemon`, met als ouder de server, niet de shell van de pty.
- **De omgeving** van de server is die van wie hem het eerst startte: in de proef stond `AI_AGENT` van mijn eigen sessie ook in de commando's van OpenCode ✓ (`AI_AGENT ||= "opencode"` (b)).
- **Tabs** ✓: OpenCode heeft tabs met de sessies van deze map. Een nieuwe `opencode` in dezelfde map opent met alle tabs van eerdere sessies daar, op het beginscherm (`tabs.scope` is standaard `cwd`) (d).

## Status: OSC 7501

OpenCode roept `renderer.setProgramStatus` aan in `packages/tui/src/context/program-status.ts`, gevoed door `session-tabs.tsx` (b).

- **De vraag** ✓: `ESC ] 7501 ; ? ESC \` komt 0,1 s na de start, binnen een milliseconde gevolgd door `state=idle:app=opencode`. Volgens de bron stuurt OpenTUI de meldingen ook zonder antwoord (b, d); niet gemeten, de meethulp antwoordde altijd.
- **Vorm** ✓: `ESC ] 7501 ; state=… : id=… : kind=… : app=opencode : title=<base64> : msg=<base64> ESC \`, in die volgorde, lege velden weggelaten. Het einde is altijd `ESC \`.
- **De melding zonder `id`** is de stand van alle sessies die ik in deze terminal opende (b) ✓. Een tab uit een eerdere `opencode` die nog op toestemming wachtte, telde niet mee zolang ik hem niet opende ✓.
- **Met een `id`** ✓: bij elke melding zonder `id` komt dezelfde met `id=<sessie-id>` (`ses_d67e613dbffe6BYR7bV3Ntyre3`). Is de sessie weer in rust, dan `state=clear:id=…` en daarna `state=idle` zonder `id`.
- **Subagents** krijgen geen eigen melding ✓: met een subagent die `sleep 15` draaide bleef het 29 s `working` op de sessie, zonder melding met een ander `id`. De subagent is een eigen sessie in de database, met `parent_id` ✓.
- **`done` en `error`** komen alleen met het experiment `"terminal-results": true` in `cli.json` (b, d). Zonder: van `working` meteen naar `idle` ✓. Jera heeft `done` niet nodig: het ziet zelf dat een sessie werkte en nu in rust is (net klaar).
- **De naam** zit in `title` zolang de sessie bezig is of wacht ✓; eerst `New session - <tijd>`, na 4 tot 13 s de naam die OpenCode bedacht.

| Stand | Melding zonder `id` ✓ | Titel ✓ |
|---|---|---|
| Net gestart | `idle` | `OpenCode` |
| Bezig | `working`, `title` | `OpenCode`, dan `OC \| <naam>` |
| Wacht op toestemming | `blocked`, `kind=permission`, `msg` "Permission needs input" | `OC \| <naam>` |
| Een vraag aan mij | `blocked`, `kind=question`, `msg` "Input needs response" | `OC \| <naam>` |
| Klaar | `idle` | `OC \| <naam>` |
| Toestemming geweigerd | `working`, na 0,03 s `idle` | `OC \| <naam>` |
| Afgebroken (twee keer Escape) | `idle`, 0,07 s na de tweede Escape | `OC \| <naam>` |
| Gratis limiet op | `working`, na 0,2 s `idle` | `OpenCode` |
| Afgesloten (Ctrl+C) | `clear` | leeg |

- **Toestemming:** standaard vraagt OpenCode bijna nergens om (d: alleen wat geen regel heeft, en de standaardregels laten veel toe). In de proef las het `/etc/hosts` en draaide het `touch` zonder te vragen ✓. Met `{ "action": "shell", "resource": "*", "effect": "ask" }` in `opencode.jsonc` in de proefmap kwam "Permission required" met `Allow once`, `Always allow`, `Reject` ✓.
- **Een vraag:** "Questions" met keuzes; Enter kiest ✓.

## Titel en naam

- De titels in volgorde ✓: `OpenCode` bij de start en in de eerste seconden van een beurt, `OC | <naam>` zodra OpenCode de naam bedacht (4 tot 13 s na de eerste opdracht, soms pas na de beurt), en leeg bij het afsluiten.
- Gemeten namen: "Run sleep 20 command", "Create proef.txt file", "Red or blue preference", "Subagent running sleep 15" ✓. Een naam boven 40 tekens kapt OpenCode af tot 37 met `…` (b); niet gemeten.
- In een scherm van een plugin is de titel `OC | <naam van de plugin>` (b).
- Uit te zetten met `"terminal": { "title": false }` of in het menu (b). Dan heeft Jera geen naam.
- De volledige naam (tot 192 bytes) staat ook in `title` van de OSC 7501-melding, zolang de sessie bezig is of wacht ✓.

## Schermen bij de start ✓

- Geen: niet inloggen, geen vertrouwensscherm, geen keuze van een model. OpenCode opent meteen op het beginscherm met "Ask anything…" en `Build · Big Pickle`.
- Bij een nieuwere versie komt een melding om bij te werken (b); niet gezien, 2.6.6 is de nieuwste.

## Het model

- **Zonder inloggen** ✓: Big Pickle is het standaardmodel. `opencode models` toont tien gratis modellen van de provider `opencode` (`big-pickle`, `flint-v1.1-free` en andere). Na acht korte beurten met Big Pickle kwam "Free limit reached · You've used today's free messages" ✓; met Flint 1.1 Free ging het daarna verder.
- **Kiezen** ✓: `/models`, typen om te zoeken, Enter. Ook Ctrl+X dan M, en F2 voor de laatst gebruikte (d).
- **Onthouden** ✓: na de keuze schreef OpenCode `~/.local/state/opencode/model.json`: `{"recent":[{"providerID":"opencode","modelID":"flint-v1.1-free"}],"favorite":[],"variant":{}}`. De volgende `opencode` begon met Flint 1.1 Free. Een `"model"` in `opencode.json` gaat daar voor (b); de keuze verandert `opencode.json` niet (d).
- Per sessie staat het model in de database, kolom `model` van `session_v2`: `{"id":"flint-v1.1-free","providerID":"opencode"}` ✓.

## Wat er verder is

Gebouwd zijn sindsdien, voor Gebo: oude sessies, voortzetten, poorten en artifacts.

- **Sessies** ✓: in SQLite, `~/.local/share/opencode/opencode.db` (`opencode debug paths db`), tabel `session_v2` met onder meer `id`, `parent_id`, `title`, `directory`, `model`, `agent`, `time_busy`, `time_idle`, `idle_outcome` (`succeeded`, `failed`). 79 migraties: het schema verandert vaak. `opencode session list --format json` en `opencode session export <id>` (d).
- **Voortzetten:** `opencode --session <id>` of `-c` voor de laatste (`opencode --help`) ✓; in de TUI `/sessions` of Ctrl+O (d).
- **Na een herstart van Jera** ✓ (2026-12-24, Gebo 2.6.6-fork.2): `gebo --standalone --session <id>` opent het gesprek en wacht. Het id komt uit de melding met `id` van OSC 7501, dus van het gesprek waarin deze terminal het laatst werkte; na `/new` komt het nieuwe id bij de eerste opdracht. Een gesprek dat ik alleen bekeek, meldt Gebo niet.
- **Zelf het id kiezen** ✓: `opencode --session ses_jera0proef0001` in een map zonder die sessie maakte bij de eerste opdracht een sessie met precies dat id, in de database en in de OSC 7501-melding met `id`. Het id moet met `ses` beginnen (b).
- **Poorten** ✓: een commando van OpenCode krijgt `OPENCODE_SESSION_ID=<sessie-id>`, `OPENCODE=1`, `OPENCODE_TERMINAL=1` en `AGENT=1`. De keten van `poorten.md` (poort → pid → omgeving → sessie-id) werkt dus, maar het proces hangt onder de achtergrondserver, niet onder de pty van Jera. De omgeving van een ander proces was hier met `ps -E` niet te lezen; het commando schreef haar zelf weg.
- **Subagents** ✓: kindsessies met `parent_id` in `session_v2`.
- **De server:** een HTTP-API op `127.0.0.1` met een wachtwoord in `service.json` ✓, met gebeurtenissen (`opencode api`) (d).
- **Plugins:** `~/.config/opencode/plugins/` en `.opencode/plugins/`, met hooks op gebeurtenissen (d).
- **Program resume (OSC 7577):** OpenCode haalt het token van de terminal weg en meldt niets (b).

## Hoe Jera het gebruikt

- **Status:** alleen de melding zonder `id`, zoals bij Antigravity (`zet_status` in `app/src/venster/volgen.rs`). Zolang er geen is, staat de sessie op idle. `osc7501.rs` laat de meldingen met `id` liggen, ook `clear` met `id`; de `clear` zonder `id` bij het afsluiten maakt de stand leeg, en dan staat de sessie op idle. Gemeten ✓: alle reeksen van de proef geven in `osc7501.rs` de stand uit de tabel hierboven (`osc7501::tests::opencode`).
- **Naam:** `app/src/gebo.rs` haalt hem uit de titel `Gebo | <naam>`; `Gebo` en een lege titel geven het woord `gebo`.
- **Starten:** `gebo --standalone` via de shell, met `--session <id>` om verder te gaan. In het menu staat het alleen als Jera het vindt.

## De fork Gebo (2026-12-21)

Jera start sinds 2026-12-21 Gebo in plaats van OpenCode: een fork om de naam, het logo en de titel, niet om wat Jera kan zien. Gemeten met Gebo 2.6.6-fork.1 ✓:

- De titels zijn `Gebo` en `Gebo | <naam>`. OSC 7501 is gelijk, ook `app=opencode`.
- Gebo heeft een eigen server (`service-fork.json`) en database (`opencode-fork.db`) naast die van OpenCode, en deelt de instellingen in `~/.config/opencode`.

## Wat zou een fork toevoegen?

Wat Jera van Claude Code en Codex wel ziet en van OpenCode nog niet, en hoe dat zonder fork kan:

| | Claude Code / Codex | OpenCode zonder fork | Fork nodig? |
|---|---|---|---|
| Status | sessiebestand, OSC 7501 / OSC 7501, titel | OSC 7501, met vraag en toestemming apart ✓ | nee |
| Naam | titel | titel `OC \| …` ✓, volledig in `title` van OSC 7501 ✓ | nee |
| Oude sessies | `projects/…/*.jsonl` / `threads` | `session_v2` in de database ✓, of `opencode session list --format json` (d) | nee |
| Voortzetten | `--resume` / `codex resume` | `opencode --session <id>` ✓ | nee |
| Welke sessie in deze terminal | het pid | Jera kiest het id zelf: `opencode --session ses_…` ✓ | nee |
| Poorten | sessie-id in de omgeving | `OPENCODE_SESSION_ID` ✓; het proces hangt onder de achtergrondserver ✓ | nee, wel zoeken over alle processen van de server |
| Agents | `subagents/` / `thread_spawn_edges` | kindsessies met `parent_id` ✓; hun stand in `time_busy`/`time_idle` (niet gemeten) of de API | nee |
| Model | het gesprek / `threads.model` | `session_v2.model` ✓ | nee |

- **De database** is te lezen zonder iets bij OpenCode te veranderen, maar het schema verandert vaak; Jera moet dan meegroeien.
- **De server** geeft alles live, met het adres en wachtwoord uit `service.json`, maar dat is een API die Jera erbij moet leren.
- **Een plugin** in `.opencode/plugins/` zou bij elke gebeurtenis iets kunnen wegschrijven, zoals het sessiebestand van Claude Code. Daar moet iets in de projectmap of de instellingen van de gebruiker bij, en volgens de meting is het niet nodig.
- **Volgens de meting voegt een fork niets toe.** Status en naam komen uit de terminal. Met een zelfgekozen `--session ses_…` weet Jera welke sessie in de terminal draait, en dan staan oude sessies, agents en het model onder dat id in de database. Het enige wat anders is dan bij Claude Code: de processen van een sessie hangen onder de gedeelde server, dus de poorten vindt Jera via `OPENCODE_SESSION_ID` over alle processen van die server, niet via de pty.

## Bronnen

- OpenCode: https://github.com/anomalyco/opencode (tag `v2.6.6`: `packages/tui/src/context/program-status.ts`, `packages/tui/src/context/session-tabs.tsx`, `packages/tui/src/app.tsx`, `packages/tui/src/context/local.tsx`, `packages/util/src/global-roots.ts`, `packages/util/src/session-title-fallback.ts`, `packages/core/src/tool/plugin/shell.ts`, `packages/cli/src/index.ts`, `packages/cli/src/commands/handlers/default.ts`) · https://opencode.ai/docs/ (`cli/index`, `cli/commands`, `cli/config`, `cli/tui`, `models`, `console/models`, `permissions`)
- OpenTUI: https://github.com/anomalyco/opentui (`packages/native/src/session.zig`, `packages/native/src/ansi.zig`, `packages/native/src/terminal.zig`) · https://opentui.com/docs/application-apis/program-status · https://opentui.com/docs/application-apis/program-resume
