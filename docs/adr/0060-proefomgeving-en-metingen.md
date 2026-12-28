# De proefomgeving, de metingen en de film

## Context

`app/proef/` beproeft de echte app zonder account, zonder netwerk en zonder je eigen gegevens te raken. `claude` en `gh` zijn nagespeeld en worden met bestanden in `~/.proef` van de proefmap gestuurd.

## Besluit

- **De nagespeelde claude** (`bin/claude`): schrijft hetzelfde sessiebestand en gesprek als Claude Code (`docs/onderzoek/sessies.md`) en speelt een scenario, een lijst stappen uit `~/.proef/scenario/<naam>.json`. Welk scenario een sessie krijgt, staat per start op de eerste regel van `~/.proef/rij`; is die leeg, dan wacht de sessie op een opdracht. Een stap is een object met een of meer van: `wacht` (seconden), `stand` (`busy`, `idle`, `permission` of `question`), `titel` (tekst), `druk` (tekst, ANSI mag), `typ` (tekst, teken voor teken), `toets: true` (wacht op een toets; Enter gaat door) en `wis: true` (leeg scherm).
- **Bestanden die een storing naspelen** (`bin/claude`, `bin/gh`): claude is uitgelogd zolang `~/.proef/uitgelogd` bestaat, gh is niet ingelogd zolang `~/.proef/gh-uit` bestaat en kapot zolang `~/.proef/gh-stuk` bestaat.
- **Een Mac zonder git** (`programma.rs`, `vind`; `lege-mac.sh`): zolang `~/.proef/zonder-git` bestaat, vindt een build met `schermafdruk` geen git. Dat staat alleen in `vind`, zodat heel Jera hetzelfde ziet.
- **Installeren haalt niets op** (`maak.sh`): de knop Installeren draait `curl … | bash`; in een proef is `curl` daarom nagespeeld.
- **Een schone omgeving** (`start.sh`): Jera start zoals een app uit Finder; alleen variabelen die met `JERA_` beginnen gaan mee.
- **Eerst de gegevensmap controleren** (`meet.sh`, `film/maak.sh`): een build die de proefmap niet kent, zou bij de echte gegevens komen. Noemt `--gegevens` niet de proefmap, dan start hij niet.
- **`.local/bin` staat niet in het PATH** (`lege-mac.sh`): daar zet het installatiescript van Claude Code het neer voordat de shell dat weet.
- **Op het volgende beeld wachten** (`lege-mac.sh`): het vorige kan van voor de stap zijn.
- **De sessie van buiten** (`test-sessies.sh`): start los van het script, anders hoort ze bij de Jera waarin het script draait.
- **De server van de updateproef** (`test-hulp.sh`): staat er `<bestand>.half` naast een bestand, dan breekt hij halverwege af; met `<bestand>.traag` doet hij er een paar seconden over.
- **De overgang van 0.5.10** (`test-updaten.sh`): de updater van 0.5.10 zelf, alleen met een andere bron en sleutel, moet de nieuwe release aannemen.
- **Wat een meting betekent** (`meet.sh`): een beeld op een scherm van 120 Hz duurt 8,3 ms. Slaapt het scherm, dan tekent de meting zelf; het laatste stuk, van de videokaart naar het scherm, zit er nooit in. `MEET_DRUK=1` meet ook als de Mac het druk heeft.
- **De film opnieuw maken** (`film/maak.sh`): vraagt ffmpeg met libwebp, uv en macOS. `JERA_BIN` is een release-build met `--features schermafdruk`, `ZWAAR` een commando voor elke zware stap, zoals `nice -n 10`, en `OPNAME` een werkmap van een vorige keer om alleen opnieuw te monteren.
- **Gesprekken in de film** (`film/thuis.py`): geen regel is breder dan het smalste vak. Een sessie is eerst even idle: pas daarna telt Jera haar als opgestart, met een vinkje als ze klaar is.
- **Inzoomen in de film** (`film/regie.py`): de maat verandert als factor, zodat inzoomen even snel oogt als uitzoomen.

## Gevolgen

- Verandert Claude Code zijn sessiebestand, dan verandert `bin/claude` mee.
- Een nieuw proefscript controleert eerst met `--gegevens` waar de build schrijft.
