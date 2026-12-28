# Welke bron de status van een sessie bepaalt

## Context

De status komt per programma ergens anders vandaan: uit een bestand, uit de stuurcode OSC 7501, uit de titel of van de laptop. Bronnen kunnen ontbreken of achterlopen. `SPEC.md` zegt welke statussen er zijn en wat het vangnet is; hier staat waarom de code ze zo kiest.

## Besluit

- **Claude Code** (`venster/volgen.rs`, `zet_status`): het sessiebestand gaat voor, omdat het ook van agents en teamleden weet. Zonder bestand telt wat Claude zelf meldt.
- **Nog geen bestand en geen melding** (`venster.rs`, `START_DUUR`): na 3 seconden staat Claude Code op een scherm bij de start, zoals de vraag of ik de map vertrouw, en wordt de status "wacht op toestemming". Daarvoor is het nog aan het starten.
- **Antigravity en Gebo** (`venster/volgen.rs`, `zet_status`): zonder statusmelding blijft de sessie op idle.
- **Op de laptop** (`venster/volgen.rs`, `zet_status`): zolang de laptop niet bereikbaar is, blijft de laatste status staan.
- **Net naar de laptop** (`venster/naar_laptop.rs`, `zet_terminal`): `laptop_standen` krijgt een lege stand als die er niet is, want de laptop was er net nog. Zo staat er niet meteen "geen verbinding".
- **Wachten op de installatie van Claude Code** (`venster/volgen.rs`, `zet_status`): zo'n sessie staat stil op idle. De lijst op haar plek zegt al waarom.
- **Opstarten is geen werk** (`venster.rs`, `Sessie::opgestart`): pas als Claude een keer klaar was, telt bezig als werk. Anders zou elke nieuwe sessie na het opstarten "net klaar" worden.
- **Een sessie op de laptop liep al** (`venster/volgen.rs`, `volg_wachten`): Jera kijkt daar alleen mee, dus is ze bezig en bereikbaar, dan telt ze voor de meldingen als opgestart.
- **Agents van een idle sessie** (`venster/volgen.rs`, `zet_status`): een idle sessie heeft geen agent meer aan het werk. Een agent die nog bezig lijkt, is gestopt en gaat uit de lijst.
- **Terug naar ongelezen** (`venster/sessielijst.rs`, `zet_ongelezen`): de status wordt opnieuw nagekeken, want de sessie kan weer aan het werk zijn gegaan terwijl het menu openstond.
- **De dringendste status** (`venster/titelbalk.rs`, `thuis_tab` en `project_tab`; `venster/kolom.rs`, `kolom`): `min()` geeft de status die het dringendst op mij wacht, voor de tab en voor de stip op Sessies: rood boven geel boven groen. Dat hangt aan de volgorde van `Status` in `status.rs`.
- **Het gesprek volgen** (`venster/volgen.rs`, `zet_gesprekken`): het id kan veranderen, zoals na `/clear`. Zegt een programma er niets over, dan blijft het laatste staan. Het startcommando van de terminal verandert mee, zodat `opnieuw` na een fout verdergaat in dit gesprek.
- **De titel op de laptop** (`venster/sessielijst.rs`, `titel`): die komt uit `Weg`, want door tmux komt de titel van Claude niet mee.
- **De titel van een terminal** (`venster/sessielijst.rs`, `titel`): die blijft het woord `terminal`. De titel van een shell is zijn map, en die staat al boven de sessies.

## Gevolgen

- Verander de volgorde van `Status` niet zonder de tabs en de stip na te lopen.
- Een andere bron voor laten gaan bij Claude Code kost de agents en teamleden in de lijst.
