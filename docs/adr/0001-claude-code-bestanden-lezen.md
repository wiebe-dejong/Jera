# De stand van Claude Code uit zijn eigen bestanden lezen

## Context

Jera leest sessies, agents en gesprekken uit `~/.claude`. Het formaat staat niet in de documentatie van Claude Code en kan per versie veranderen; de metingen staan in `docs/onderzoek/sessies.md` en `docs/onderzoek/agents.md`. Een gesprek kan tientallen MB zijn en Jera leest de status twee keer per seconde.

## Besluit

- **Map van een project** (`claude.rs`, `projectcode`): Claude Code zet in de naam onder `~/.claude/projects` een streepje voor elk ander teken dan een letter of cijfer. Dat is niet terug te rekenen, dus de echte map komt uit `cwd` in het gesprek.
- **Submappen vinden** (`oud.rs`, `van_claude`): de naam van de map van een submap begint met die van `root`. Dat is alleen een eerste zeef; de map in het gesprek beslist.
- **Alleen het begin van een gesprek** (`claude.rs`, `KOP`): voor de titel en de map leest Jera hoogstens de eerste 2 MB, omdat een gesprek tientallen MB kan zijn.
- **Titel en map onthouden** (`oud.rs`, `kop`): eenmaal gevonden veranderen ze niet meer. Een gesprek zonder titel leest Jera pas opnieuw als het gegroeid is, en niet meer als het voorbij `claude::KOP` groeit, want daar leest Jera toch niet.
- **Eerst zoeken, dan JSON** (`claude.rs`, `kop`; `artifacts.rs`, `Gesprek::voeg_toe`): een regel gaat pas door de JSON-lezer als de tekst erin kan staan. De meeste regels zijn niet nodig en kunnen groot zijn.
- **Achtergebleven sessiebestanden** (`claude.rs`, `sessies_in`): een sessie die crashte laat haar bestand staan. Kreeg een ander proces daarna haar pid, dan begon dat pas na de laatste keer dat het bestand geschreven is. Daarom telt een bestand alleen als het proces begon voor die tijd, met 1 seconde speling.
- **Een sessiebestand onthouden** (`claude.rs`, `sessies`): de status, de poorten, de artifacts en de sessies van buiten lezen elk dezelfde bestanden. Jera onthoudt daarom de inhoud met de tijd en de grootte van het bestand, en leest alleen opnieuw als die anders zijn. Of het proces nog draait vraagt Jera elke keer.
- **Vers voor wie iets stopt** (`claude.rs`, `sessies_vers`): `buiten::stop` en `laptop::voorbereid` lezen de bestanden zelf, want zij beslissen over een proces.
- **Sleutel van een sessie** (`status.rs`, `Lezer::lees`): het pid van de ouder van Claude, niet dat van Claude zelf. Bij een sessie van Jera is dat de shell die de terminal start.
- **Onbekende status** (`status.rs`, `gelezen`): die telt als bezig. Dan doet Jera niets waar een sessie last van heeft.
- **Subagent of teamlid** (`agents.rs`, `lees`): ook een subagent kan een naam hebben, dus een teamlid is te herkennen aan `teamName`. Een teamlid dat gestopt is, staat niet meer in `config.json` van het team.
- **Meer dan één team** (`agents.rs`, `lees`): een sessie kan naast haar eigen team een ander team hebben. De leden worden daarom per team gelezen.
- **Subagent klaar** (`agents.rs`, `lees`): alleen met `finished`. Een subagent kan zijn beurt afsluiten terwijl zijn eigen achtergrondtaak nog loopt.
- **Klare subagents overslaan** (`agents.rs`, `KLAAR`): een lange sessie heeft er honderden en Jera kijkt twee keer per seconde. Van een klare subagent onthoudt Jera `meta.json` met de tijd waarop die geschreven is.
- **Volgorde van starten** (`agents.rs`, `lees`): die komt uit de aanmaaktijd van het gesprek, want dat groeit alleen aan. `meta.json` schrijft Claude Code opnieuw als een agent klaar is.
- **Stand uit de laatste regel** (`agents.rs`, `laatste`): die zoekt in tekst en niet in JSON, omdat de regel langer kan zijn dan de 16 KB van `STAART`. `type` en `stop_reason` staan aan het eind van de regel.
- **Een gesprek van een agent onthouden** (`agents.rs`, `gelezen`): de stand en de laatste tool veranderen alleen als het gesprek groeit, dus ook die onthoudt Jera met de tijd en de grootte van het bestand.
- **Laatste tool** (`agents.rs`, `STAART_TOOL` en `tool`): hiervoor leest Jera 64 KB, omdat een regel met een tool die een bestand schrijft lang kan zijn. Een regel die ook daar niet helemaal in past, wordt overgeslagen.
- **Kleur van een teamlid** (`agents.rs`, `KLEUREN`): de namen zijn die van Claude Code, in dezelfde volgorde als `Thema::team`. De plek in de ene lijst is de plek in de andere.
- **Artifacts in `toolUseResult`** (`artifacts.rs`, `Gesprek::voeg_toe`): bij publiceren en openen staan er `url` en `title`, bij lezen alleen de link. Daaraan ziet Jera dat een gelezen artifact niet meetelt.

## Gevolgen

- Na een nieuwe versie van Claude Code kan elk van deze regels breken; meet opnieuw en werk `docs/onderzoek/` bij.
- Verander je de volgorde van `KLEUREN` of van `Thema::team`, verander dan ook de andere.
- Wie een proces stopt of verhuist, gebruikt `sessies_vers` en niet `sessies`.
- Een titel die pas na de eerste 2 MB van een gesprek komt, vindt Jera niet.
