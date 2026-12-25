# Poorten, agent-browser en artifacts per sessie (2026-11-15, elke soort 2026-12-24)

Hoe Jera ziet welke sessie een server of agent-browser startte. De metingen zijn gedaan met `lsof` en `ps`; de app vraagt hetzelfde zonder die programma's rechtstreeks aan macOS (`app/src/poorten.rs`). Gemeten op deze Mac met Claude Code 2.1.325 en agent-browser 0.27.0, met een proefbrowser die vanuit een sessie werd gestart en daarna gesloten.

## Van poort naar sessie

- Een proces dat Claude start, krijgt in zijn omgeving onder meer `CLAUDE_PID` (het pid van de sessie) en `CLAUDE_CODE_SESSION_ID`. Ook gezien: `CLAUDECODE=1`, `CLAUDE_CODE_CHILD_SESSION=1`.
- Die variabelen blijven staan als het proces loskomt van Claude. De daemon van agent-browser had ppid 1 en toch `CLAUDE_PID` en `CLAUDE_CODE_SESSION_ID`. Via de procesboom is de sessie dus niet te vinden, via de omgeving wel.
- `ps -E -ww -o command= -p <pid>` toont de omgeving van een eigen proces.
- De keten: `lsof -nP -iTCP -sTCP:LISTEN` geeft poort en pid → de omgeving geeft `CLAUDE_CODE_SESSION_ID` → het sessiebestand in `~/.claude/sessions/` met dat `sessionId` is de sessie. Draait geen sessie met dat id, dan is het proces een wees.
- Jera koppelt op het sessie-id, niet op `CLAUDE_PID`. Gemeten op 2026-11-15: `claude --resume <id>` houdt hetzelfde sessie-id, maar krijgt een nieuw pid. Na een herstart van Jera, of als ik een oude sessie hervat, horen de servers zo nog bij hun gesprek.
- Gemeten: een proces dat zijn naam overschrijft (`process.title` in Node, zoals `next-server`) wist ook zijn omgeving; `ps -E` toont dan geen sessie-id. Jera kijkt daarom ook bij de ouders van het proces.
- Gemeten: een app die vanuit een sessie is geopend erft het sessienummer ook. Zo'n app had het sessie-id van een sessie die niet meer draaide en zou dan een wees zijn. Jera telt een proces met een `.app/Contents/` in zijn keten niet als server van een sessie.
- Niet gemeten, wel te verwachten: processen in Docker luisteren via `com.docker.backend` en hebben geen `CLAUDE_PID`. Een agent-browser die twee sessies delen, hoort bij de sessie die hem startte.

## Elke soort sessie (2026-12-24)

Gemeten met codex-cli 0.179.0 (`codex exec`), Gebo 2.6.6-fork.2 (`gebo run --standalone`) en `agy` 1.6.1 (`agy -p`). Elk kreeg `JERA_SESSIE=99-1` in zijn omgeving en de opdracht om een `node`-proces los te starten; daarna las `ps -E` de omgeving van dat proces.

| | `JERA_SESSIE` komt aan | Eigen gesprek-id | Na de sessie |
|---|---|---|---|
| Codex | ja | `CODEX_SESSION_ID` | Codex stopt het proces zelf |
| Gebo | ja, met een eigen server (`--standalone`) | `OPENCODE_SESSION_ID` | draait door, ouder 1 |
| Antigravity | ja | `ANTIGRAVITY_CONVERSATION_ID` | draait door, ouder 1 |
| agent-browser (de daemon) | ja, ouder 1 | dat van wie hem startte | draait door |

- **Jera geeft elke terminal een eigen `JERA_SESSIE` mee:** `<pid van Jera>-<volgnummer>:<map>`, met `%20` voor een spatie. Dat werkt voor alle soorten en houdt twee sessies in dezelfde map uit elkaar. De map staat erin omdat die van een gestopte Codex-, Gebo-, Antigravity- of terminalsessie anders niet te vinden is; de daemon van agent-browser draait zelf in `/`.
- **De volgorde:** eerst een terminal die nu draait, dan een gesprek-id van een sessie die nu draait (zo hoort een server na een herstart van Jera weer bij zijn hervatte gesprek), anders een gestopte sessie. Is het pid van Jera in het kenmerk een andere Jera die nog draait, dan zegt Jera niet dat de sessie gestopt is.
- **De omgeving ontbreekt** bij een proces dat zijn naam overschrijft, en ook bij programma's van macOS zelf: `ps -E` toont die van `/bin/zsh` en `/bin/sleep` niet, die van `/usr/bin/python3` en Homebrew wel. Dan telt de eerste ouder die wel iets zegt, tot en met de shell van de terminal. Is het proces ook losgekomen, dan is de sessie niet te weten.
- **Python:** `ps` toont een server in Python als `…/Python.framework/…/Python.app/Contents/MacOS/Python`. Dat is geen app; tot 2026-12-24 hoorde zo'n server daardoor nooit bij een sessie.
- **Eigen poorten** op 127.0.0.1 hebben `codex`, `gebo serve`, `opencode serve` en `antigravity`. Jera laat ze weg op de naam van het programma.
- **Niet gemeten:** een Codex waarin `shell_environment_policy` de omgeving filtert (dan tellen de ouders), en een server op een poort vanuit Codex: de standaard-sandbox zet het netwerk uit. Gemeten is daar een proces zonder poort.

## Artifacts (2026-12-24)

- **Claude Code, tool Artifact:** `toolUseResult` met `url`, `title` en `artifact_id`.
- **Claude Code, MCP-server claude-artifacts:** `toolUseResult` is dan een lijst met tekst. De aanroep staat in een `tool_use` (`mcp__claude-artifacts__publish_files`, ook `publish_version`, `edit_version` en `create_from_type`), het resultaat in het `tool_result` met hetzelfde id: JSON met `slug`, `url` en meestal `title`. Een mislukte aanroep geeft tekst. `delete_artifact` geeft `{"deleted":true,"slug":…}`. In alle gesprekken op deze Mac vond de oude lezer 25 artifacts, met de MCP-server erbij zijn het er 93.
- **Codex:** heeft er zelf geen. Een MCP-aanroep staat in het gesprek als `item_completed` met `item.type = "McpToolCall"`, met `tool`, `arguments` en `result.content[].text`. Die vorm is gezien bij andere servers; claude-artifacts is in Codex hier niet ingesteld, dus een echte publicatie is niet gemeten.
- **Gebo:** achter het experiment `artifacts`. De tabel `artifact` in `opencode-fork.db` heeft `session_id`, `title` en `url` (schema gelezen in de database, werking in de bron; de tabel is hier leeg). De provider `local` geeft een link zonder adres, achter het wachtwoord van de server; Jera toont die niet. Wat Gebo via een MCP-server publiceert leest Jera niet.
- **Antigravity:** een artifact is een bestand in `~/.gemini/antigravity-cli/brain/<gesprek-id>/` met `<naam>.metadata.json` ernaast: `summary`, `updatedAt` en `userFacing`. Gemeten met een proefgesprek dat `walkthrough.md` maakte.

## agent-browser

- Per draaiende browser staan in `~/.agent-browser/` de bestanden `<naam>.pid` (pid van de daemon), `<naam>.sock`, `<naam>.engine` (`chrome`), `<naam>.version` en `<naam>.stream`.
- `<naam>.stream` bevat een poort. `agent-browser --session <naam> stream status` toont daar `ws://127.0.0.1:<poort>`, een WebSocket voor het beeld van de browser. Het formaat van die stream is niet nagekeken; Jera maakt het plaatje met `agent-browser --session <naam> screenshot`.
- Die stream-poort staat in `lsof` als luisterende poort van `agent-browser-darwin-arm64`. Die hoort niet in de lijst met poorten.
- De daemon start Chrome for Testing uit `~/.agent-browser/browsers/` als kindproces, met `--remote-debugging-port=0`.
- `agent-browser --session <naam> close` sluit de browser; daarna zijn de bestanden weg. `agent-browser session list` toont de draaiende sessies.
- `~/.agent-browser/sessions/` bevat opgeslagen cookies per naam, ook van browsers die niet draaien. Dat zegt niets over wat er draait.

## Wat er op 2026-11-15 luisterde

- 3× Claude Code zelf (procesnaam `2.1.325`, op 127.0.0.1);
- ControlCenter op 5000 en 7000 (AirPlay);
- een app uit Applications (`node`, werkmap `/`);
- rapportd.

Geen van die processen had een sessie gestart.
