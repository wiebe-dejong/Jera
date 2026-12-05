# Jera op een andere computer (2026-12-05)

Wat Jera nodig heeft om sessies op de always on laptop te tonen alsof ze op deze Mac draaien. Gemeten vanaf deze Mac over Tailscale en SSH, op de always on laptop (`macbook-pro-2`) met Claude Code 2.1.337. Wat nog niet gemeten is, staat onderaan.

## Besloten vooraf

Op 2026-12-05 koos ik: dezelfde Jera draait op de andere computer zonder venster. Die Jera beheert daar de terminals en leest daar de status, oude sessies, agents, git, bestanden en poorten met de code die er al is. Jera op deze Mac praat ermee over Tailscale. Niet gekozen: alles via SSH, met tmux voor sessies die blijven draaien.

## Waarom niet alles via SSH

- De status komt uit `~/.claude/sessions/<pid>.json`, gekoppeld via het pid van de shell in de pty (`status.rs`). Een pid van een andere computer zegt deze Mac niets; de koppeling moet daar gebeuren.
- Jera leest dat bestand elke 500 ms. Eén SSH-aanroep (`git status` in een repo) kostte gemeten 0,21 tot 0,31 s, de verbinding opbouwen inbegrepen. Met een gedeelde verbinding is dat minder, maar elke lezing blijft een rondgang over het netwerk.
- Een sessie die moet doorlopen als deze Mac dicht is, heeft daar een eigenaar van de pty nodig. Met SSH is dat tmux. Volgens `sessies.md` haalt tmux de synchronized output weg, en tmux stuurt onbekende stuurcodes zoals OSC 7501 niet zonder meer door.
- Met Jera daar is de eigenaar van de pty Jera zelf, en blijven de pid-koppeling en de 500 ms lokaal.

## De andere computer

- macOS 26.6.2, Apple silicon, gebruiker `wiebedejong`, met de GUI ingelogd (`/dev/console` is van `wiebedejong`). Computer use heeft die ingelogde sessie nodig.
- Geen Rust. Jera wordt hier gebouwd en als app gekopieerd; zelfde chip.
- Op de netstroom niet gemeten: op 2026-12-05 liep hij op de batterij (77 %, ontladend). `sleep` staat aan maar wordt tegengehouden door powerd.
- Repo's staan in `~/PycharmProjects`, niet in `~/Downloads/code`. `~/.claude/projects` heeft daar dezelfde opbouw als hier.
- Er draait al een sessie die Jera niet startte: de hoofdsessie van Hidde, in tmux (`tmux` in het sessiebestand: `hidde:@0.%0`), gestart door de LaunchAgent `nl.hiddenharvest.hidde-start`. Het sessiebestand heeft `status` en `name` zoals hier.

## Toegang en rechten

- SSH: aan sinds 2026-12-05 (Externe login), met de sleutel van deze Mac. Over SSH mogen `~/Downloads`, `~/Documents` en `~/Desktop` gelezen worden.
- Een script uit launchd mocht daar op 2026-12-04 niet in `~/Downloads` lezen ("Operation not permitted"). Jera zonder venster moet dus als app in de ingelogde gebruiker draaien, of de mappen waar het werkt mogen niet beschermd zijn. `~/PycharmProjects` is geen beschermde map.
- Een macOS-vraag om toestemming verschijnt op het scherm daar, waar niemand zit. Elke toestemming die Jera daar nodig heeft, moet een keer vooraf gegeven worden.

## Netwerk

- Tailscale direct over het lokale netwerk (`direct 192.168.178.154`).
- Ping over Tailscale, 5 keer: gemiddeld 55 ms, 6 tot 161 ms. 20 keer, even later: gemiddeld 170 ms, 9 tot 397 ms. Erg wisselend; de terminal moet daar tegen kunnen (typen niet laten wachten op het antwoord).

## De eerste proef (2026-12-05, gemeten)

Met de test-build: `jera --dienst` op de always on laptop, gestart door `jera --koppel` via launchd in `gui/501` (`local.jera-test.dienst`), en Jera hier met `jera macbook-pro-2:/pad`.

- Een terminal start in precies de gevraagde map (`pwd` gaf `/Users/wiebedejong/PycharmProjects`). Een map die er niet is, wordt de thuismap; dat meldt Jera nog niet.
- Lijn verbreken: de terminal loopt door. Opnieuw koppelen geeft eerst de bewaarde uitvoer en daarna wat er intussen kwam (`NA-SLAAP`, 15 s na de start).
- Typen gaat over de lijn (`echo GETYPT-$((6*7))` gaf `GETYPT-42`). Stop sluit de terminal daar, en Jera hier hoort het einde.
- Claude Code 2.1.337 draaide in `~/PycharmProjects/hidde-harness` daar en stond in het venster hier, met de status via OSC 7501.
- Stopt Jera hier, dan draait de sessie daar door, ook zonder dat er iemand gekoppeld is. Zonder een lijst van wat de dienst draait, kan Jera hier er niet meer bij: die lijst hoort bij de eerste stap na deze proef.

## Gebouwd: de wisselaar (2026-12-05)

Gekozen op het bord: A, de kernel-tab wisselt (https://claude.ai/artifact/QVCeDQGfum9xzU2jbvymsn). Gemeten met de test-build:

- De kernel-tab heet naar de computer, met ▾ naar het menu: elke computer met zijn slechtste status en het aantal sessies, en `+ computer`. De computers staan in `computers.json` in de gegevensmap.
- De dienst beantwoordt vragen in json over dezelfde lijn: `lijst` (wat er draait, en de thuismap) en `mappen` (de mappen in een pad).
- Jera vraagt elke 10 s per computer wat er draait en koppelt aan wat het nog niet heeft. Na een herstart van Jera stond de sessie in `hidde-harness` er weer, met haar scherm.
- `+ map` bladert op de andere computer door de mappen daar: `open ~` voor de map waar ik ben, `map hoger`, zoeken in de map.
- Lijn weg (`jera --koppel` daar gestopt): het laatste beeld gedempt met `Geen verbinding met macbook-pro-2. Staat hij aan?`, na 3 s opnieuw gekoppeld en het scherm weer zoals het was.
- Bij opnieuw koppelen start een sessie die daar weg is niet opnieuw: een Start zonder map is alleen koppelen.
- Het teken van een andere computer in de kernel-tab is gebouwd, maar nog niet in beeld gezien met een sessie die daar wacht.

## Gebouwd: Bestanden, git en Documenten (2026-12-05)

Een pad op een andere computer staat in Jera als `/@computer/pad` (`plek.rs`); een tab daar heeft zo'n pad als hoofdmap. Wat zo'n pad leest of verandert, doet de dienst daar met dezelfde functies (`git::beantwoord`, `bewerk::beantwoord`, `plek::beantwoord`): één rondgang per handeling.

- De bestandsboom van `hidde-harness` daar, met mappen open en dicht, en het git-paneel met `main`, de commits en `fetched` (opgehaald op de andere computer).
- Bestand maken, hernoemen en naar de prullenmand gezet op de andere computer. `trash` daar doet er een paar seconden over.
- `CLAUDE.md` van daar opent in Documenten; bewaren schrijft daar terug. Een pdf of werkboek leest Jera uit een kopie in de gegevensmap.
- Commit, wijzigingen en `heeft_remote` gemeten tegen een wegwerp-repo in `/tmp` daar. Push, update, checkout en verwijderen gaan langs dezelfde weg, maar zijn niet apart gemeten.
- Plakken uit Finder in een map daar zet de bestanden en mappen over de lijn neer. Kopiëren naar Finder en openen in een andere app kunnen niet voor een bestand daar.
- Wat nog wacht op de lijn in plaats van ernaast: een map openklikken en de boom verversen lezen op de hoofddraad; bij een trage lijn hapert het venster even.
- `op GitHub zetten` in het git-paneel gebruikt `gh` hier en werkt niet voor een repo daar.

## Gebouwd: oude sessies, status, agents en poorten (2026-12-05)

- De dienst beantwoordt `oud` (met `oud::lees` daar) en `staat`: per sessie het pid van de shell daar, de stand uit het sessiebestand en de agents (`lees_sessies` daar). Met `"poorten": true` ook `poorten::lees()` daar. Jera vraagt dat elke seconde per computer, de poorten elke derde keer.
- In beeld met `hidde-harness` daar: `old 4` met de titels van daar, en `ports 2` (8787 en 8788 van `server.mjs`, bij de sessie `hidde-harness-14` die Jera niet startte).
- De stand van een sessie die Jera daar startte, kwam als `Klaar` terug. Agents gaan langs dezelfde weg, maar zijn niet gezien: er draaide daar geen sessie met agents.
- Stoppen en Sluiten doet de dienst daar. Openen legt een SSH-tunnel van het nummer hier naar `localhost` daar en opent `localhost:<nummer>`; is het nummer hier bezet, dan opent Jera `http://<computer>:<nummer>`. Gemeten: 8787 gaf via de tunnel hetzelfde antwoord als daar (403). Een tunnel blijft open zolang Jera draait en gaat dicht als Jera stopt (gemeten met `stop jera`). Wordt Jera hard gestopt, dan blijft hij staan.
- Een plaatje van een agent-browser daar maakt Jera niet.

## Uitgebracht: 0.3.0 (2026-12-05)

- Versie 0.3.0 staat als release op GitHub; Jera op deze Mac haalt hem bij de volgende start.
- Op de always on laptop staat Jera.app 0.3.0 zonder het installatiescript, dat Jera.app aan het eind opent: zelf gedownload, het controlegetal uit `installeer.sh` nagekeken en in `/Applications` gezet. Zo ging er geen venster open op het scherm daar.
- De eerste `jera --koppel` met Jera.app startte de dienst als `local.jera.dienst` in `gui/501`. Jera hier zonder `JERA_DAAR` startte er Claude in `~/PycharmProjects`; de stand kwam als `Klaar` terug, een paar seconden na de start.
- De test-dienst (`local.jera-test.dienst`) is uit launchd gehaald en zijn plist weg. De test-build staat nog in `Application Support/Jera-test` daar, voor een volgende proef met `JERA_DAAR`.
- Na een update moet de dienst daar opnieuw starten om de nieuwe code te draaien, en dat stopt de sessies die hij vasthoudt. Jera.app daar haalt een update alleen bij een start met venster, en daar opent niemand een venster: een nieuwe versie zet ik er nu met de hand neer.
- Eén keer, in de eerste run met het venster, stond de sessie na 25 s niet meer in de lijst. Bij de tweede run bleef ze staan. Waarom de eerste verdween, weet ik niet.

## Nog te meten

- Of Jera zonder venster als app in de ingelogde gebruiker de pty's houdt als deze Mac weg is, en wat er gebeurt bij slaap van de andere computer.
- Hoe een sessie die Jera niet startte (de hoofdsessie in tmux) in de lijst komt.
- Wie verbindt: de kop die `tailscale serve` meestuurt (zoals de pagina van Hidde), of de identiteit via `tailscale whois`.
- Snelheid van een terminal over de verbinding: tekens heen en terug, en een grote uitvoer.

## 0.3.1 op de always on laptop (2026-12-05)

- Zoals 0.3.0: zelf gedownload, het controlegetal uit `installeer.sh` nagekeken en in `/Applications` gezet, zonder venster.
- De dienst hield geen sessies vast en is met `launchctl kickstart -k gui/501/local.jera.dienst` opnieuw gestart; hij draait nu 0.3.1.

## 0.3.3 op de always on laptop (2026-12-05)

- Zoals 0.3.1: zelf gedownload, het controlegetal uit `installeer.sh` nagekeken en in `/Applications` gezet, zonder venster.
- De dienst hield geen sessies vast en is met `launchctl kickstart -k gui/501/local.jera.dienst` opnieuw gestart; hij draait nu 0.3.3.
