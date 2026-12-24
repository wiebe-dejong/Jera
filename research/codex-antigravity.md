# Codex en Antigravity van buiten gelezen (2026-12-01)

Wat Jera van een Codex- of Antigravity-sessie kan zien, naast wat het van Claude Code leest (`sessies.md`, `agents.md`, `poorten.md`).

**Legenda:**
- ✓ = gemeten op deze Mac op 2026-12-01, met codex-cli 0.154.0 (via npm, `/opt/homebrew/bin/codex`). Een interactieve proefsessie in tmux, in een lege map, met drie beurten: een commando van 25 s, een commando zonder toestemming, en een verzoek om toestemming dat ik weigerde. De ruwe uitvoer van de terminal is meegeschreven.
- ✓ 0.172.0 = opnieuw gemeten op dezelfde dag, nadat Codex zichzelf had bijgewerkt: één beurt met een verzoek om toestemming dat ik weigerde.
- (g) = gezien in bestaande bestanden van eerdere sessies, niet zelf uitgelokt.
- (b) = gelezen in de bron van Codex, tag `rust-v0.154.0`.
- (d) = uit de documentatie, niet gemeten.
- Antigravity staat niet op deze Mac. Alles daarover is (d) of komt uit meldingen van gebruikers.

## Codex

### Status

| Stand | Terminaltitel (OSC 0) ✓ | `thread_turns.status` ✓ | Sessiebestand ✓ |
|---|---|---|---|
| Net gestart, nog geen opdracht | `proef` (de mapnaam) | geen regel | bestaat nog niet |
| Bezig | `⠹ <naam> \| proef`: een braille-teken voorop dat draait | `inProgress` | `task_started` zonder einde |
| Wacht op toestemming | `[ ! ] Action Required \| <naam> \| proef`, wisselt met `[ . ]` | blijft `inProgress` | geen regel erbij |
| Klaar | `<naam> \| proef` | `completed` | `task_complete` |
| Afgebroken | `<naam> \| proef` | `interrupted` | `turn_aborted` met `reason: interrupted` |

- **De titel is de enige plek waar toestemming van buiten te zien is zonder iets in te stellen.** Jera leest de titel van elke terminal al (`TerminalEvent::Titel`).
- In 0.172.0 zijn de titels dezelfde ✓ 0.172.0. `src/codex.rs` leest de stand en de naam hieruit.
- In de eerste seconden van de eerste beurt staat er `⠙ renaming... ⠙ | proef`: Codex bedenkt dan de naam ✓. In 0.172.0 staat daar het begin van de opdracht, afgekapt met `...` ✓ 0.172.0.
- De standaard is `tui.terminal_title = ["activity", "thread-name", "project-name"]` (b). Het is in `config.toml` te wijzigen; Jera kan het per start vastzetten met `-c`. Andere onderdelen die erin kunnen (b): `run-state` (Starting, Ready, Working, Waiting, Thinking), `thread-id`, `model`, `model-with-reasoning`, `git-branch`.
- Een vraag aan mij (`request_user_input`, alleen in plan mode) en een vraag van een MCP-server geven dezelfde titel `Action Required` (b). Niet gemeten. Aan de titel is dus niet te zien of het een vraag of een verzoek om toestemming is. In de standaardmodus stelt Codex geen aparte vraag: hij eindigt zijn beurt, en dat is klaar.
- De bestanden: `~/.codex/sessions/JJJJ/MM/DD/rollout-<tijd>-<id>.jsonl` (het sessiebestand) en `~/.codex/thread_history_1.sqlite` (tabel `thread_turns`) ✓.
- **Meldingen:** geen OSC 9 in tmux ✓. Wel een losse bel bij klaar en bij toestemming, nadat ik de focus had weggehaald (`ESC [ O`) ✓. Codex vraagt focusmeldingen aan (`ESC [ ? 1004 h`) ✓ en meldt standaard alleen zonder focus (b). `tui.notification_method = auto` kiest OSC 9 alleen in Ghostty, iTerm2, Kitty, Warp en WezTerm, anders een bel (b).
- **OSC 7501:** niet in 0.154.0, niet in de uitvoer ✓ en niet in de bron (b). Wel in 0.172.0 ✓ 0.172.0, zonder dat de terminal erom vraagt. Jera leest de stand daar eerst uit en valt terug op de titel; de meting staat in `osc-7501.md`.
- **Hooks:** twaalf, gezien in `/hooks` ✓: PreToolUse, PermissionRequest, PostToolUse, PreCompact, PostCompact, SessionStart, SessionEnd, UserPromptSubmit, SubagentStart, SubagentStop, Stop, Interrupt.
  - PermissionRequest loopt voordat het verzoek in beeld komt (b). Er is geen hook voor een vraag (b).
  - Elke hook krijgt `session_id`, `cwd`, `transcript_path` en `model` op stdin (b).
  - Ze staan in `~/.codex/hooks.json`, `<repo>/.codex/hooks.json` of `[hooks]` in `config.toml` (d).
  - Een nieuwe of gewijzigde hook draait niet tot ik haar in Codex vertrouw ✓: bij de start kwam "Hooks need review" voor de hook van de PostHog-plugin.
- **`notify`** in `config.toml` vuurt alleen bij klaar (`agent-turn-complete`) (d).
- **App-server:** `thread/status/changed` geeft `active` met `waitingOnApproval` of `waitingOnUserInput` (d). Een gewone `codex` heeft geen socket; dat werkt alleen met de daemon (`codex app-server daemon start`, experimenteel) (b).
- **Na het sluiten** ✓ 0.180.0 (2026-12-24): draait de daemon in dezelfde versie, dan werkt hij door aan de beurt van een gesloten sessie. Met `--no-daemon` stopt de beurt mee; zo start Jera Codex.

### Schermen bij de start ✓

- In een nieuwe map vraagt Codex of ik de map vertrouw. De standaardkeuze is "Yes, continue". Bevestigen schrijft `[projects."<map>"] trust_level = "trusted"` in `~/.codex/config.toml`.
- Daarna, als er een nieuwe hook is: "Hooks need review".
- Tijdens die schermen zet Codex geen titel en bestaat er nog geen thread.
- Is er een nieuwere versie, dan komt eerst "Update available", met "Update now" als standaardkeuze ✓ 0.172.0: Enter draait `npm install -g @openai/codex` en sluit Codex daarna af. Zo ging deze Mac van 0.154.0 naar 0.172.0.
- In 0.172.0 heet het vertrouwensscherm "Folder access", met "Trust and continue" als standaardkeuze; bij "Hooks need review" slaat Escape het over ✓ 0.172.0.

### Van terminal naar sessie

- Het proces houdt zijn sessiebestand open: `lsof -p <pid>` toont het pad, met het sessie-id in de naam ✓.
- `~/.codex/logs_2.sqlite`, tabel `logs`: `process_uuid` is `pid:<pid>:<uuid>`, met `thread_id` erbij ✓.
- De keten is shell → `node …/bin/codex` → `codex` ✓: met de installatie via npm zit er een proces tussen de shell en Codex.
- **Het id in de titel** ✓ 0.179.0 (2026-12-24): met `-c 'tui.terminal_title=["activity","thread-name","project-name","thread-id"]'` staat het achteraan, afgekapt na 29 tekens: `Antwoord alleen met ja | hidde-harness | 01a2a8cf-9da8-78d3-ba9e-10ca8...`. Het staat er al voor de eerste opdracht, en wisselt meteen bij `/new`. Zo weet Jera welk gesprek in welke sessie loopt; het hele id staat in de naam van het sessiebestand, dat pas bij de eerste opdracht komt.
- **Open bestanden zijn niet genoeg** ✓ 0.179.0: na `/new` houdt het proces ook het vorige sessiebestand open, en dat van een subagent staat ernaast. De eerste regel van dat van een subagent heeft `source.subagent`, en in `session_id` het id van de hoofdsessie.

### Naam, model, oude sessies

- `~/.codex/state_5.sqlite`, tabel `threads` ✓: `id`, `cwd`, `name`, `title`, `model`, `reasoning_effort`, `source`, `rollout_path`, `updated_at`.
  - `name` is de naam: Codex bedenkt hem na de eerste opdracht ("Voer shell-commando uit") ✓, hoogstens 36 tekens (b), of ik zet hem met `/rename` (d).
  - `title` is de eerste opdracht, niet de naam ✓.
  - `source` is `cli` voor een interactieve sessie ✓ en `exec` voor `codex exec` (g). Mijn 164 eerdere sessies zijn bijna allemaal `exec`, zonder naam (g).
  - `model` en `reasoning_effort`: `gpt-6-astra`, `low` ✓. Het model staat ook per beurt in `turn_context` in het sessiebestand ✓.
- `~/.codex/session_index.jsonl`: per naam een regel `{id, thread_name, updated_at}` ✓.
- `codex resume <id of naam>` zet een sessie voort. ✓ 0.179.0: `codex --no-daemon -c … resume <id>` opent het hele gesprek en wacht; twee tegelijk in dezelfde map houden elk hun eigen gesprek.

### Poorten

- Een commando dat Codex draait, krijgt in zijn omgeving ✓: `CODEX_THREAD_ID`, `CODEX_SESSION_ID`, `CODEX_SANDBOX=seatbelt`, `CODEX_SANDBOX_NETWORK_DISABLED=1`, `CODEX_PERMISSION_PROFILE=:workspace`, `CODEX_CI=1`, `CODEX_VERSION`.
- `CODEX_SESSION_ID` is het id van de hoofdsessie, ook in een subagent; `CODEX_THREAD_ID` is de thread die het commando draaide (b). In de proef waren ze gelijk ✓.
- De keten van `poorten.md` werkt dus ook hier: poort → pid → omgeving → sessie-id.
- Niet gemeten: een server die Codex start. In de standaard-sandbox staat het netwerk uit.

### Subagents

- Elke subagent is een eigen thread met een eigen sessiebestand (g).
- `state_5.sqlite`, tabel `thread_spawn_edges`: `parent_thread_id`, `child_thread_id`, `status` (`open` of `closed`) (g, drie uit oktober). In `threads` staan `agent_nickname`, `agent_role` en `agent_path` (g).
- Of een subagent bezig is, volgt uit zijn eigen `thread_turns`. Niet gemeten.

### Artifacts

- Bestaan niet in de CLI. De vlag `artifact` is in ontwikkeling en wordt in 0.154.0 nergens gebruikt (b).

## Antigravity (alleen de start gemeten)

- **Er is een terminal-versie:** Antigravity CLI, commando `agy`. Het is de opvolger van Gemini CLI, die op 2026-06-18 stopte voor Google AI Pro en Ultra (d).
- **Geïnstalleerd** op 2026-12-01 met `brew install --cask antigravity-cli`: 1.5.20, in `/opt/homebrew/bin/agy` ✓. Niet ingelogd: `agy` toont "You are currently not signed in" en meldt `blocked` met `kind=auth` ✓ (`osc-7501.md`). Verder is er niets gemeten.
- **Starten en voortzetten:** `agy` in de map; `agy --resume <id>` zet een gesprek voort (d).
- **Status:** OSC 7501 in de uitvoer van de terminal, sinds 1.4.0 (d): `state=idle|working|blocked|done|error`, met bij `blocked` `kind=permission|question|auth`.
  - `agy` stuurt het alleen als de terminal antwoordt op de vraag `OSC 7501 ; ? ST`, of met `AGY_CLI_OSC7501=on` in de omgeving.
  - Bekende fouten: blijft op `working` hangen met achtergrondtaken (issue 1915), valse `blocked` (issue 1765).
- **Titel:** zonder eigen `title`-commando zet `agy` geen terminaltitel (d). De naam van het gesprek staat in de JSON van `statusLine` en in `agy conversations list` (d).
- **Titel per sessie, gemeten op 2026-12-21 met 1.5.20, ingelogd:** `agy --settings '{"title":{"type":"command","command":"…"}}'` werkt voor alleen die sessie; `settings.json` blijft zoals hij is (d). Het commando krijgt de sessie als JSON op stdin en wat het print komt als `OSC 2` naar de terminal.
  - Een hervat gesprek: `conversation_title` staat in de JSON en de titel komt binnen 0,4 s.
  - Een nieuw gesprek: `conversation_title` ontbreekt, ook na een tweede opdracht, terwijl de naam wel in `annotations/<id>.pbtxt` en `conversation_summaries.db` staat. Het changelog noemt dit als fout, opgelost in 1.5.28.
  - Een nieuw gesprek met 1.6.1, gemeten op 2026-12-21: de titel komt 1,4 s na het begin van de eerste opdracht, nog voor het antwoord klaar is. OSC 7501 stuurt de naam dan ook, in `title` (base64); Jera gebruikt die niet.
  - Het id, gemeten op 2026-12-24 met 1.6.1: `conversation_id` staat in dezelfde JSON. Leeg in de eerste 0,3 s, ook bij een hervat gesprek, en zonder gesprek tot de eerste opdracht; na `/clear` meteen het nieuwe. Jera zet het voor de naam in de titel. `agy --settings … --resume <id>` opent het gesprek en wacht, ook een leeg gesprek na `/clear` ✓. Het bestand is `~/.gemini/antigravity-cli/conversations/<id>.db` ✓.
- **`statusLine`-commando:** krijgt bij elke wijziging JSON met `conversation_id`, `conversation_title`, `cwd`, `model`, `agent_state`, `tool_confirmation_pending` en `subagents` (d). Het staat alleen in `~/.gemini/antigravity-cli/settings.json`: Jera zou dan mijn instellingen moeten wijzigen.
- **Hooks:** SessionStart, PreToolUse, PostToolUse, PreInvocation, PostInvocation, Stop. Geen hook voor toestemming (d).
- **Oude sessies:** `agy conversations list` (tekst, geen JSON); de gesprekken staan in `~/.gemini/antigravity-cli/conversations` (d).
  - Gemeten op 2026-12-25: `~/.gemini/antigravity-cli/conversation_summaries.db`, tabel `conversation_summaries` ✓: `conversation_id`, `title`, `workspace_uris` (JSON met `file://`-links), `last_modified_time`, `parent_conversation_id`. Van mijn 347 gesprekken hebben er 20 een titel; de andere lijken van `agy -p` te zijn.
  - De database staat in de stand WAL. Na netjes afsluiten is er geen `-wal`, en dan opent `sqlite3 -readonly` hem niet (fout 14); met `file:…?immutable=1` wel ✓.
- **Poorten:** `ANTIGRAVITY_CONVERSATION_ID` in de omgeving van een commando, gemeten op 2026-12-24 met 1.6.1 (`poorten.md`).
- **Artifacts:** bestanden in de map van het gesprek, gemeten op 2026-12-24 (`poorten.md`).

## Naast elkaar

| | Claude Code | Codex | Antigravity |
|---|---|---|---|
| Bezig, klaar | sessiebestand, OSC 7501 ✓ | OSC 7501 ✓, terminaltitel ✓ | OSC 7501 (d) |
| Wacht op toestemming | sessiebestand, OSC 7501 ✓ | OSC 7501 ✓, terminaltitel ✓ | OSC 7501 (d) |
| Wacht op antwoord | sessiebestand, OSC 7501 ✓ | alleen in plan mode; in de titel hetzelfde als toestemming (b) | OSC 7501 (d) |
| OSC 7501 | vanaf 2.1.295 (`sessies.md`) | vanaf een versie tussen 0.154.0 en 0.172.0 ✓ | vanaf 1.4.0 (d) |
| Naam | terminaltitel | terminaltitel ✓, `threads.name` ✓ | `agy conversations list` (d) |
| Model | het gesprek (`message.model`) ✓ | `threads.model` ✓ | `statusLine` (d) |
| Oude sessies | `projects/…/<id>.jsonl` | `threads` ✓ | `conversation_summaries.db` ✓ |
| Voortzetten | `claude --resume <id>` | `codex resume <id>` | `agy --resume <id>` (d) |
| Poorten | `CLAUDE_CODE_SESSION_ID` | `CODEX_SESSION_ID` ✓ | `ANTIGRAVITY_CONVERSATION_ID` (`poorten.md`) |
| Subagents | `subagents/` | `thread_spawn_edges` (g) | `statusLine` (d) |
| Artifacts | het gesprek | alleen via een MCP-server | bestanden (`poorten.md`) |

## Bronnen

- **Codex:** https://learn.chatgpt.com/docs/hooks · https://learn.chatgpt.com/docs/config-file/config-advanced · https://learn.chatgpt.com/docs/app-server · https://github.com/openai/codex/tree/rust-v0.154.0/codex-rs (`tui/src/terminal_title.rs`, `tui/src/chatwidget/status_surfaces.rs`, `core/src/exec_env.rs`, `protocol/src/protocol.rs`)
- **Antigravity:** https://developers.googleblog.com/en/an-important-update-transitioning-gemini-cli-to-antigravity-cli/ · https://antigravity.google/docs/cli/reference · https://antigravity.google/docs/cli/statusline · https://antigravity.google/docs/cli/conversations · https://antigravity.google/docs/hooks · https://github.com/google-antigravity/antigravity-cli/blob/main/CHANGELOG.md · https://control-codes.page/proposals/osc-7501/
