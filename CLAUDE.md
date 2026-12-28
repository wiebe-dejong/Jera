# Jera

Mac-app om Claude Code-sessies in te draaien en te overzien: sessies met status, bestanden, poorten en git in één venster. Geen browser, geen IDE.

Wat besloten is, staat in `SPEC.md`; "ik" is daar en in `stijl/` de maker van Jera. Bouwen, testen en bijdragen staat in `CONTRIBUTING.md`, wat er per versie verandert in `CHANGELOG.md`. Waarom de code is zoals ze is, staat in `docs/adr/`: lees de ADR van een onderdeel voor je het verandert.

## Stack

GPUI met GPUI Kit (Rust), en `alacritty_terminal` als kern van een zelfgetekende terminal. De feiten staan in `research/native.md`. De versie van Rust staat vast in `app/rust-toolchain.toml`.

## Starten

- `cargo run --manifest-path app/Cargo.toml -- [map ...]` start een debug-build. Elke map krijgt een Claude-sessie, tenzij er na een herstart al een in terugkwam.
- Een debug-build is de test-Jera: `test` op het Dock-icoon (`test 2` als er twee sessies wachten), de gegevens in `~/Library/Application Support/Jera-test`, en hij werkt zichzelf niet bij.
- `app/test.sh [map ...]` start hem opnieuw zodra de code verandert (vraagt `watchexec`).
- `JERA_GEGEVENS=<absoluut pad>` verlegt de gegevensmap in elke build en zet de updater uit. `--gegevens` noemt de map die een build gebruikt, `--version` zijn versie.
- Er draait één Jera per gegevensmap: een tweede start geeft zijn mappen door en stopt.

## Proberen en testen

`app/proef/` raakt je eigen gegevens niet:

- `maak.sh <lege map>` maakt een thuismap met verzonnen projecten en een nagespeelde `claude` en `gh` (`--kaal`: zonder), `start.sh <map>` start daarin een debug-build.
- `lege-mac.sh <lege map>` loopt elke staat van de eerste start na, `test-sessies.sh <lege map>` het afsluiten, omvallen en terugkomen van sessies, en waar de toetsen heen gaan als er iets over de terminal ligt. Allebei met een echt venster en een build met `schermafdruk`.
- `meet.sh` meet Jera zelf (starten, typen, tekenen, geheugen, wat een oude git-repo kost), met een release-build met `schermafdruk`.
- `film/maak.sh <lege werkmap> <map voor de film>` maakt de demofilm opnieuw. Tekst, camera en tijden staan in `film/regie.py`, muis en toetsen in `film/ochtend.txt`. Verandert het hoofdvenster zichtbaar, dan ook de film en de beelden in `docs/`.
- `test-installeren.sh` en `test-updaten.sh` beproeven installeren, verwijderen en de updater met een nagemaakte release (vragen `zipsign`). `test-updaten.sh --venster` doet het ook met een venster.

Met `--features schermafdruk`:

- `JERA_SHOT=<pad>` bewaart het venster elke seconde als afbeelding, `JERA_THEMA=donker|licht` kiest het thema, `JERA_TYPE='stap|stap'` speelt invoer na, ook toetsen en in een ander venster; `boom <pad>` bewaart wat een schermlezer ziet. De stappen staan in `docs/adr/0055-testhulp-stappen.md`.
- `JERA_SVG=<pad>` schrijft het git-paneel van de eerste map als SVG, zonder venster.
- `JERA_DOC=pad|pad` opent bestanden in Documenten, `JERA_DOC_SHOT` bewaart dat venster; `JERA_DOC_TAB`, `_SCROLL`, `_TYP` en `_BEWAAR` doen er iets in.

`updateproef` is alleen voor `test-updaten.sh`: de updater neemt dan zijn bron en sleutel uit de omgeving. `uitbrengen.sh` weigert zo'n build.

## Bouwen en uitbrengen

- `app/bundel.sh [map]` bouwt Jera.app met het icoon, zonder map in `/Applications`. Hij ondertekent met een certificaat `Jera` in de sleutelhanger, en anders ad hoc.
- `app/uitbrengen.sh 0.2.0` zet het versienummer, bouwt, ondertekent en zet de release op GitHub, met de notities uit `CHANGELOG.md` en met `installeer.sh` en `verwijder.sh` erbij. Alleen voor de beheerder: het vraagt de privésleutel die bij `app/update.pub` hoort.
- `app/licenties.sh` maakt `app/LICENTIES.html`. Draai het na een wijziging in `Cargo.lock` of de iconen; CI kijkt of het klopt.

## Code

Alles staat in `app/src/`.

Geen commentaar in code, ook geen `///` of docstring. Een reden die de code niet laat zien komt in `docs/adr/`. `app/commentaar.py` controleert het, `/delete-comment` ruimt het op.

**Venster**
- `main.rs`: de start, de gegevensmap en het Dock-icoon. `enkel.rs`: één Jera per gegevensmap.
- `venster.rs` en `venster/`: `titelbalk` (de tabs), `kolom` (de linkerkolom), `sessielijst`, `bestandsboom`, `naamveld`, `naast` (de tweede terminal), `render_regel`, `poortenpaneel` (de teller en de lade), `update_regel`, `eerste_start`, `naar_laptop`, `afsluiten` (de vraag bij het stoppen), `herstel` (tabs en sessies terugzetten en bewaren), `volgen` (wat Jera steeds opnieuw leest) en `onderdelen`.
- De vaste eerste tab (het teken, met de tooltip `kernel`) is de Jera-sessie: Claude in de thuismap. `open_thuis` in `venster.rs` start haar.
- `venster/toetsenbord.rs`: ⌘J, de pijlen door de lijsten en de menu's, en waar de focus heen gaat als er iets opengaat of verdwijnt.
- `toegankelijk.rs`, voor elk venster: met `Bedien` krijgt wat te klikken is een rol, een naam, Tab en de ring van de focus; `knop`, `tekenknop` en `kruis` hebben dat al. `dialoog.rs`: elke vraag midden in een venster.
- `thema.rs`: kleuren en maten, overgenomen uit `stijl/design-system/tokens.json`.
- `taal.rs`: elke tekst in beeld gaat door `taal::t("nl", "en")`.
- `instellingen.rs`: de menubalk, de sneltoetsen en `instellingen.json`; het venster Sneltoetsen staat in `instellingen/`.

**Sessies**
- `venster/soort.rs`: wat er in een sessie draait (Claude Code, een terminal, Codex, Antigravity of Gebo) en het startcommando per soort. `start_regels` in `venster/sessielijst.rs` toont ze in het menu, `vervang_sessie` in `venster.rs` wisselt een sessie waarin nog niets getypt is.
- `status.rs` leest de status uit het sessiebestand van Claude Code, `osc7501.rs` wat een programma zelf meldt. Welke bron per soort voorgaat staat in `zet_status` in `venster/volgen.rs`, het id van het gesprek in `zet_gesprekken` daar.
- `claude.rs`: waar Claude Code zijn bestanden bewaart, ook met `CLAUDE_CONFIG_DIR`. `codex.rs`, `antigravity.rs` en `gebo.rs` lezen de terminaltitel van die programma's. Gebo is een fork van OpenCode (https://github.com/wiebe-dejong/gebo).
- `agents.rs` (subagents en teamleden), `oud.rs` (oude sessies), `artifacts.rs`, `buiten.rs` (sessies van buiten Jera en ze overnemen), `poorten.rs` (poorten en agent-browsers; elke terminal krijgt `JERA_SESSIE` mee) en `laptop.rs` (naar een tweede Mac en terug, met ssh, git, rsync en tmux).
- `herstart.rs` leest en schrijft `sessies.json`.

**Terminal**: `terminal.rs` en `terminal/`
- `shell` (de pty, en OSC 7501 uit de uitvoer), `invoer` (toetsen, plakken, en de muis: `wiel_bytes` voor het wieltje, `sleep_bytes` voor slepen in een programma dat zelf selecteert), `link` (⌘-klik), `tekenen` en `tekens` (lijnen en blokken die Jera zelf tekent). Vanzelf scrollen tijdens selecteren is `rol_tik` in `terminal.rs`.

**Git**
- `git.rs` en `git/`: `lezen` en `graaf` (de branches en commits), `acties` (commit, push, update, checkout, verwijderen), `bericht` (het commitbericht van Claude), `draai` (git starten en zijn fouten duiden) en `vertrouw` (of een repo vanzelf gelezen mag worden).
- `gitpaneel.rs` en `gitpaneel/`: `indeling` en `tekening` (de graaf), `menu` (het menu van een branch), `commit` (de commit view) en `staten` (wat er mis of nog niet klaar is).

**Bestanden**
- `documenten.rs` en `documenten/`: het venster Documenten, met per soort een bestand en `bewerk` voor de editor. Een klik op een bestand gaat altijd door `documenten/pad.rs`: wat Documenten niet toont gaat naar de standaard-app, en wat iets kan starten alleen naar Finder.
- `bewerk.rs`: wat het menu en het slepen in Bestanden met bestanden doen. `bestandsicoon.rs`: welk bestand welk icoon krijgt.
- `openen.rs`: het scherm Openen, klonen en een nieuw project.

**Rondom**
- `update.rs`: de updater. Hij haalt een release op de achtergrond op en controleert hem, plaatst hem bij de volgende start voor het venster opent, en gaat terug naar de vorige versie als de nieuwe niet tot een venster komt.
- `klaar.rs`: wat er op deze Mac staat van wat Jera gebruikt. `programma.rs`: het PATH uit de eigen shell, en git zonder het nepprogramma van macOS te starten.
- `logboek.rs` (fouten, zonder geheimen), `melden.rs` (de regels onderaan en Probleem melden), `meldingen.rs` (meldingen van macOS) en `crash.rs`.
- `render.rs`: de services bij Render. De sleutel staat in de sleutelhanger van macOS.
- `opslag.rs`: bestanden in één keer schrijven, en een kapot bestand opzij zetten.

## Gegevensmap

`~/Library/Application Support/Jera`:

| Bestand | Wat |
|---|---|
| `sessies.json`, `sessies.vorige.json` | De tabs en sessies voor na een herstart, en die van de vorige start |
| `instellingen.json` | De keuzes uit de menubalk, de breedtes en de lettergrootte. Met de hand: `laptop`, `laptop_tmux` en `laptop_map`, zie Naar laptop in `SPEC.md` |
| `recent.json` | De mappen die het laatst geopend zijn |
| `laptop.json` | De sessies die op de laptop staan |
| `github.json` | De eigenaars waaronder een repo op GitHub kan |
| `claude-map.txt` | De map van Claude Code die de shell de vorige keer noemde |
| `logboek/`, `crash.txt`, `loopt.json` | Het logboek, het verslag van een crash, en de markering dat Jera draait |
| `update/` | Het pakket dat klaarstaat en waar de updater is |
| `jera.slot`, `jera.sock` | Eén Jera per gegevensmap |

## Iconen en letter

- JetBrains Mono staat in `app/fonts/` (OFL).
- `app/iconen/`: de eigen iconen, `gitlab/` (bestanden in kleur), `catppuccin/` (mappen in kleur), `zwartwit/` (de standaard, uit Lucide en Catppuccin en eigen tekeningen, met `HERKOMST.md`) en `merk/` (Claude, Codex en Antigravity uit LobeHub). Elke set heeft zijn licentie erbij. In `instellingen.json` heet zwartwit nog `zed`.
- Het Dock-icoon is `dock.png` of `dock-licht.png`, met de hoeken en rand die macOS eraan geeft. `dock-vol.png`, hetzelfde als vol vierkant, is het icoon van Jera.app. Links in de titelbalk staat `jera.svg`.

## Andere mappen

- `stijl/design-system/`: het design system, en de bron voor kleuren, maten (`tokens.json`) en onderdelen (`components/`). Lees `README.md` daar voordat je een scherm of onderdeel ontwerpt of bouwt.
- `stijl/`: verder de keuzeborden met wat er gekozen is, en in `icoon/` het icoon van Jera als vol vierkant.
- `indeling/editor.html`: de editor waarin de indeling getekend is. Het is een Claude-artifact: het bewaart zijn varianten in de opslag daarvan.
- `research/`: het onderzoek met bronnen. De datum zegt wanneer het gemeten is.
  - `native.md` (2026-11-14): GPUI met GPUI Kit, Swift, Rune en andere native app-bases, en de terminalpakketten voor GPUI.
  - `agents.md` (2026-11-14): subagents en teamleden van een sessie, waar ze staan en hoe hun stand af te lezen is.
  - `sessies.md` (2026-11-14): hoe Jera van buiten ziet wat een Claude Code-sessie doet: het sessiebestand, hooks, oude sessies.
  - `poorten.md` (2026-12-24): welke sessie een poort of agent-browser startte, waar elk programma zijn artifacts bewaart, en de bestanden van agent-browser.
  - `codex-antigravity.md` (2026-12-25): wat Jera van een Codex- of Antigravity-sessie kan zien.
  - `osc-7501.md` (2026-12-01): de stuurcode waarmee programma's zelf hun status melden.
  - `opencode.md` (2026-12-24): wat Jera van een OpenCode- of Gebo-sessie kan zien.
